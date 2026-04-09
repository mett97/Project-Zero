from __future__ import annotations

from uuid import UUID

from fastapi import APIRouter, Depends, HTTPException, status

from app.api.deps import get_recommendation_engine
from app.clients.context_store import AsyncpgRecommendationContextStore
from app.core.auth import require_internal_auth
from app.models.health import HealthLiveResponse, HealthReadyCheck, HealthReadyResponse
from app.models.recommendation import (
    RecommendationRequest,
    RecommendationResponse,
    SessionRecommendationRequest,
)
from app.services.recommendation_engine import RecommendationEngine


def build_router(service_name: str, service_env: str) -> APIRouter:
    router = APIRouter()

    @router.get("/health/live", response_model=HealthLiveResponse, tags=["health"])
    async def health_live() -> HealthLiveResponse:
        return HealthLiveResponse(status="ok", service=service_name)

    @router.get("/health/ready", response_model=HealthReadyResponse, tags=["health"])
    async def health_ready(
        engine: RecommendationEngine = Depends(get_recommendation_engine),
    ) -> HealthReadyResponse:
        db_ready = await engine.ready()
        status_value = "ready" if db_ready else "degraded"
        return HealthReadyResponse(
            status=status_value,
            service=service_name,
            environment=service_env,
            checks=[HealthReadyCheck(name="postgres", ok=db_ready, detail=None if db_ready else "database not ready")],
        )

    @router.post(
        "/recommendations/conversation/{conversation_id}",
        response_model=RecommendationResponse,
        dependencies=[Depends(require_internal_auth)],
        tags=["recommendations"],
    )
    async def recommendations_for_conversation(
        conversation_id: UUID,
        request: RecommendationRequest,
        engine: RecommendationEngine = Depends(get_recommendation_engine),
    ) -> RecommendationResponse:
        try:
            return await engine.recommend(conversation_id, request)
        except ValueError as error:
            raise HTTPException(status_code=status.HTTP_400_BAD_REQUEST, detail=str(error)) from error

    @router.post(
        "/recommendations/session",
        response_model=RecommendationResponse,
        dependencies=[Depends(require_internal_auth)],
        tags=["recommendations"],
    )
    async def recommendations_for_session(
        request: SessionRecommendationRequest,
        engine: RecommendationEngine = Depends(get_recommendation_engine),
    ) -> RecommendationResponse:
        try:
            return await engine.recommend_for_session(request)
        except ValueError as error:
            raise HTTPException(status_code=status.HTTP_400_BAD_REQUEST, detail=str(error)) from error

    @router.post(
        "/v1/recommendations/top-3",
        response_model=RecommendationResponse,
        dependencies=[Depends(require_internal_auth)],
        tags=["recommendations"],
    )
    async def recommendations_alias(
        request: RecommendationRequest,
        engine: RecommendationEngine = Depends(get_recommendation_engine),
    ) -> RecommendationResponse:
        try:
            return await engine.recommend(request.conversation_id, request)
        except ValueError as error:
            raise HTTPException(status_code=status.HTTP_400_BAD_REQUEST, detail=str(error)) from error

    return router
