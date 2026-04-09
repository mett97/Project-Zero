from __future__ import annotations

from fastapi import Request

from app.services.recommendation_engine import RecommendationEngine


def get_recommendation_engine(request: Request) -> RecommendationEngine:
    return request.app.state.recommendation_engine
