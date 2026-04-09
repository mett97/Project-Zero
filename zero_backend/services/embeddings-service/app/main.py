from __future__ import annotations

from contextlib import asynccontextmanager
import logging

import sentry_sdk
import uvicorn
from fastapi import Depends, FastAPI
from fastapi.responses import JSONResponse

from app.auth import require_internal_bearer
from app.config import Settings, get_settings
from app.dependencies import get_embedding_service
from app.logging_config import configure_logging
from app.models import (
    HealthResponse,
    ProductEmbeddingBatchRequest,
    ProductEmbeddingBatchResponse,
    QueryEmbeddingRequest,
    QueryEmbeddingResponse,
    WorkerEmbeddingRequest,
    WorkerEmbeddingResponse,
)
from app.providers import EmbeddingProviderError
from app.service import EmbeddingService

LOGGER = logging.getLogger(__name__)


def init_sentry(settings: Settings) -> None:
    if not settings.sentry_dsn:
        LOGGER.info("Sentry disabled for %s", settings.service_name)
        return

    sentry_sdk.init(
        dsn=settings.sentry_dsn,
        environment=settings.service_env,
        release=settings.service_version,
        traces_sample_rate=settings.sentry_traces_sample_rate,
    )
    LOGGER.info("Sentry initialized for %s", settings.service_name)


def create_app() -> FastAPI:
    settings = get_settings()
    configure_logging(settings.service_log_level)
    init_sentry(settings)

    @asynccontextmanager
    async def lifespan(app: FastAPI):
        LOGGER.info(
            "Starting %s in %s with provider %s",
            settings.service_name,
            settings.service_env,
            settings.embedding_provider,
        )
        yield
        LOGGER.info("Stopping %s", settings.service_name)

    app = FastAPI(
        title=settings.service_name,
        version=settings.service_version,
        lifespan=lifespan,
    )

    @app.exception_handler(ValueError)
    async def handle_value_error(_request, error: ValueError) -> JSONResponse:
        return JSONResponse(status_code=400, content={"detail": str(error)})

    @app.exception_handler(EmbeddingProviderError)
    async def handle_provider_error(
        _request,
        error: EmbeddingProviderError,
    ) -> JSONResponse:
        return JSONResponse(status_code=502, content={"detail": str(error)})

    def get_service() -> EmbeddingService:
        return get_embedding_service()

    @app.get("/health/live", tags=["health"], response_model=HealthResponse)
    async def health_live() -> HealthResponse:
        return HealthResponse(status="ok", service=settings.service_name)

    @app.get("/health/ready", tags=["health"], response_model=HealthResponse)
    async def health_ready(
        service: EmbeddingService = Depends(get_service),
    ) -> HealthResponse:
        _ = service.provider_name
        return HealthResponse(
            status="ready",
            service=settings.service_name,
            environment=settings.service_env,
        )

    @app.post(
        "/embed/products",
        tags=["embeddings"],
        response_model=ProductEmbeddingBatchResponse,
        dependencies=[Depends(require_internal_bearer)],
    )
    async def embed_products(
        request: ProductEmbeddingBatchRequest,
        service: EmbeddingService = Depends(get_service),
    ) -> ProductEmbeddingBatchResponse:
        return service.embed_products(request)

    @app.post(
        "/embed/query",
        tags=["embeddings"],
        response_model=QueryEmbeddingResponse,
        dependencies=[Depends(require_internal_bearer)],
    )
    async def embed_query(
        request: QueryEmbeddingRequest,
        service: EmbeddingService = Depends(get_service),
    ) -> QueryEmbeddingResponse:
        return service.embed_query(request)

    @app.post(
        "/v1/embeddings/generate",
        tags=["compatibility"],
        response_model=WorkerEmbeddingResponse,
        dependencies=[Depends(require_internal_bearer)],
    )
    async def compatibility_generate_embeddings(
        request: WorkerEmbeddingRequest,
        service: EmbeddingService = Depends(get_service),
    ) -> WorkerEmbeddingResponse:
        return service.embed_source_text(request)

    return app


app = create_app()


if __name__ == "__main__":
    settings = get_settings()
    uvicorn.run(
        app,
        host=settings.service_host,
        port=settings.service_port,
        log_config=None,
    )
