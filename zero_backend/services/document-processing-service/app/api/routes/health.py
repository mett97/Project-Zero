from __future__ import annotations

from typing import TYPE_CHECKING

from fastapi import APIRouter, Request

from app.models.api import ComponentStatus, LiveHealthResponse, ReadyHealthResponse

if TYPE_CHECKING:
    from app.bootstrap import ServiceContainer

router = APIRouter(tags=["health"])


def get_container(request: Request) -> "ServiceContainer":
    return request.app.state.container


@router.get("/health/live", response_model=LiveHealthResponse)
async def health_live(request: Request) -> LiveHealthResponse:
    container = get_container(request)
    return LiveHealthResponse(
        status="ok",
        service=container.settings.service_name,
        environment=container.settings.service_env,
    )


@router.get("/health/ready", response_model=ReadyHealthResponse)
async def health_ready(request: Request) -> ReadyHealthResponse:
    container = get_container(request)
    readiness = container.document_processing.readiness()
    return readiness
