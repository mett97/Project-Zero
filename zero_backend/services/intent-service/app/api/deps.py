from __future__ import annotations

from fastapi import Request

from app.services.intent_analyzer import IntentAnalyzer


def get_intent_analyzer(request: Request) -> IntentAnalyzer:
    return request.app.state.intent_analyzer
