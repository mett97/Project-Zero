from __future__ import annotations

from contextlib import asynccontextmanager
from dataclasses import dataclass
import logging

import sentry_sdk
from fastapi import FastAPI

from app.api.routes.documents import router as documents_router
from app.api.routes.health import router as health_router
from app.config import Settings, get_settings
from app.errors import install_exception_handlers
from app.logging_config import configure_logging
from app.services.documents import DocumentProcessingService
from app.services.extraction import TextExtractionService
from app.services.loading import DocumentLoader
from app.services.ocr import build_ocr_provider

LOGGER = logging.getLogger(__name__)


@dataclass(slots=True)
class ServiceContainer:
    settings: Settings
    document_processing: DocumentProcessingService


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


def build_container(settings: Settings) -> ServiceContainer:
    ocr_provider = build_ocr_provider(settings)
    loader = DocumentLoader(settings)
    extractor = TextExtractionService(settings, ocr_provider)
    service = DocumentProcessingService(settings, loader, extractor)
    return ServiceContainer(settings=settings, document_processing=service)


def create_app() -> FastAPI:
    settings = get_settings()
    configure_logging(settings.service_log_level)
    init_sentry(settings)
    container = build_container(settings)

    @asynccontextmanager
    async def lifespan(app: FastAPI):
        app.state.container = container
        LOGGER.info(
            "Starting %s in %s",
            settings.service_name,
            settings.service_env,
        )
        yield
        LOGGER.info("Stopping %s", settings.service_name)

    app = FastAPI(
        title=settings.service_name,
        version=settings.service_version,
        lifespan=lifespan,
    )
    install_exception_handlers(app)
    app.include_router(health_router)
    app.include_router(documents_router)
    return app
