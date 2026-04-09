from __future__ import annotations

from contextlib import asynccontextmanager
import logging

import sentry_sdk
import uvicorn
from fastapi import Depends, FastAPI
from fastapi.responses import JSONResponse

from app.auth import require_internal_bearer
from app.config import Settings, get_settings
from app.db import create_pool
from app.dependencies import build_embeddings_client, build_service
from app.logging_config import configure_logging
from app.models import HealthResponse, SemanticSearchRequest, SemanticSearchResponse
from app.service import SemanticSearchService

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
        LOGGER.info("Starting %s in %s", settings.service_name, settings.service_env)
        pool = await create_pool(settings.supabase_db_url)
        embeddings_client = build_embeddings_client(settings)
        app.state.pool = pool
        app.state.embeddings_client = embeddings_client
        app.state.search_service = build_service(pool, embeddings_client)
        yield
        await app.state.embeddings_client.close()
        await app.state.pool.close()
        LOGGER.info("Stopping %s", settings.service_name)

    app = FastAPI(
        title=settings.service_name,
        version=settings.service_version,
        lifespan=lifespan,
    )

    @app.exception_handler(ValueError)
    async def handle_value_error(_request, error: ValueError) -> JSONResponse:
        return JSONResponse(status_code=400, content={"detail": str(error)})

    def get_search_service() -> SemanticSearchService:
        return app.state.search_service

    @app.get("/health/live", tags=["health"], response_model=HealthResponse)
    async def health_live() -> HealthResponse:
        return HealthResponse(status="ok", service=settings.service_name)

    @app.get("/health/ready", tags=["health"], response_model=HealthResponse)
    async def health_ready() -> HealthResponse:
        await get_search_service().readiness()
        return HealthResponse(
            status="ready",
            service=settings.service_name,
            environment=settings.service_env,
        )

    @app.post(
        "/semantic-search/products",
        tags=["semantic-search"],
        response_model=SemanticSearchResponse,
        dependencies=[Depends(require_internal_bearer)],
    )
    async def semantic_search_products(
        request: SemanticSearchRequest,
        service: SemanticSearchService = Depends(get_search_service),
    ) -> SemanticSearchResponse:
        return await service.search(request)

    @app.post(
        "/v1/search/semantic",
        tags=["compatibility"],
        response_model=SemanticSearchResponse,
        dependencies=[Depends(require_internal_bearer)],
    )
    async def compatibility_semantic_search(
        request: SemanticSearchRequest,
        service: SemanticSearchService = Depends(get_search_service),
    ) -> SemanticSearchResponse:
        return await service.search(request)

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
