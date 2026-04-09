from __future__ import annotations

from fastapi import APIRouter, Depends

from app.api.deps import get_intent_analyzer
from app.core.auth import require_internal_auth
from app.models.health import HealthLiveResponse, HealthReadyCheck, HealthReadyResponse
from app.models.intent import IntentAnalysisRequest, IntentAnalysisResponse
from app.services.intent_analyzer import IntentAnalyzer


def build_router(service_name: str, service_env: str) -> APIRouter:
    router = APIRouter()

    @router.get("/health/live", response_model=HealthLiveResponse, tags=["health"])
    async def health_live() -> HealthLiveResponse:
        return HealthLiveResponse(status="ok", service=service_name)

    @router.get("/health/ready", response_model=HealthReadyResponse, tags=["health"])
    async def health_ready(
        analyzer: IntentAnalyzer = Depends(get_intent_analyzer),
    ) -> HealthReadyResponse:
        context_store_ready = await analyzer.ready()
        status_value = "ready" if context_store_ready else "degraded"
        return HealthReadyResponse(
            status=status_value,
            service=service_name,
            environment=service_env,
            checks=[
                HealthReadyCheck(name="intent_rules", ok=True, detail=None),
                HealthReadyCheck(
                    name="postgres_context",
                    ok=context_store_ready,
                    detail=None if context_store_ready else "SUPABASE_DB_URL not configured or database not reachable",
                ),
            ],
        )

    @router.post(
        "/intent/analyze",
        response_model=IntentAnalysisResponse,
        dependencies=[Depends(require_internal_auth)],
        tags=["intent"],
    )
    async def analyze_intent(
        request: IntentAnalysisRequest,
        analyzer: IntentAnalyzer = Depends(get_intent_analyzer),
    ) -> IntentAnalysisResponse:
        return await analyzer.analyze(request)

    @router.post(
        "/v1/intents/predict",
        response_model=IntentAnalysisResponse,
        dependencies=[Depends(require_internal_auth)],
        tags=["intent"],
    )
    async def predict_intent_alias(
        request: IntentAnalysisRequest,
        analyzer: IntentAnalyzer = Depends(get_intent_analyzer),
    ) -> IntentAnalysisResponse:
        return await analyzer.analyze(request)

    return router
