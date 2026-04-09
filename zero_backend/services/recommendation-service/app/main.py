from __future__ import annotations

from contextlib import asynccontextmanager
import json
import logging

import asyncpg
import httpx
import sentry_sdk
import uvicorn
from fastapi import FastAPI

from app.api.routes import build_router
from app.clients.context_store import AsyncpgRecommendationContextStore
from app.clients.intent_client import IntentServiceClient
from app.clients.semantic_search_client import SemanticSearchClient
from app.config import Settings, get_settings
from app.logging_config import configure_logging
from app.services.recommendation_engine import RecommendationEngine

LOGGER = logging.getLogger(__name__)


async def configure_asyncpg_connection(connection: asyncpg.Connection) -> None:
    for type_name in ("json", "jsonb"):
        await connection.set_type_codec(
            type_name,
            schema="pg_catalog",
            encoder=json.dumps,
            decoder=json.loads,
            format="text",
        )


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


def create_app(
    settings: Settings | None = None,
    engine: RecommendationEngine | None = None,
) -> FastAPI:
    settings = settings or get_settings()
    configure_logging(settings.service_log_level)
    init_sentry(settings)

    @asynccontextmanager
    async def lifespan(app: FastAPI):
        if engine is not None:
            app.state.recommendation_engine = engine
            LOGGER.info("Starting %s in %s", settings.service_name, settings.service_env)
            yield
            LOGGER.info("Stopping %s", settings.service_name)
            return

        pool = None
        if settings.supabase_db_url:
            pool = await asyncpg.create_pool(
                settings.supabase_db_url,
                min_size=1,
                max_size=4,
                init=configure_asyncpg_connection,
            )

        http_client = httpx.AsyncClient(
            timeout=httpx.Timeout(settings.recommendation_request_timeout_seconds),
            headers={"Authorization": f"Bearer {settings.internal_ai_auth_token}"},
        )
        context_store = AsyncpgRecommendationContextStore(pool)
        recommendation_engine = RecommendationEngine(
            settings=settings,
            context_store=context_store,
            intent_client=IntentServiceClient(http_client, settings.intent_service_url),
            semantic_search_client=SemanticSearchClient(http_client, settings.semantic_search_service_url),
        )
        app.state.recommendation_engine = recommendation_engine

        LOGGER.info("Starting %s in %s", settings.service_name, settings.service_env)
        try:
            yield
        finally:
            await http_client.aclose()
            if pool is not None:
                await pool.close()
            LOGGER.info("Stopping %s", settings.service_name)

    app = FastAPI(
        title=settings.service_name,
        version=settings.service_version,
        lifespan=lifespan,
    )
    app.include_router(build_router(settings.service_name, settings.service_env))
    return app


app = create_app()


if __name__ == "__main__":
    runtime_settings = get_settings()
    uvicorn.run(
        "app.main:app",
        host=runtime_settings.service_host,
        port=runtime_settings.service_port,
        log_config=None,
    )
