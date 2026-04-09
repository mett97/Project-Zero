from __future__ import annotations

from contextlib import asynccontextmanager
import logging

import asyncpg
import sentry_sdk
import uvicorn
from fastapi import FastAPI

from app.api.routes import build_router
from app.clients.context_store import AsyncpgIntentContextStore
from app.config import Settings, get_settings
from app.logging_config import configure_logging
from app.services.intent_analyzer import IntentAnalyzer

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


def create_app(settings: Settings | None = None) -> FastAPI:
    settings = settings or get_settings()
    configure_logging(settings.service_log_level)
    init_sentry(settings)

    @asynccontextmanager
    async def lifespan(app: FastAPI):
        pool = None
        if settings.supabase_db_url:
            pool = await asyncpg.create_pool(settings.supabase_db_url, min_size=1, max_size=4)

        app.state.intent_pool = pool
        app.state.intent_analyzer = IntentAnalyzer(
            settings,
            AsyncpgIntentContextStore(pool),
        )
        LOGGER.info("Starting %s in %s", settings.service_name, settings.service_env)
        try:
            yield
        finally:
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
