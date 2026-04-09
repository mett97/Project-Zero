from __future__ import annotations

import logging

import httpx

from app.models.recommendation import (
    ConversationMessageInput,
    IntentAnalysisSummary,
)

LOGGER = logging.getLogger(__name__)


class IntentServiceClient:
    def __init__(self, http_client: httpx.AsyncClient | None, base_url: str | None) -> None:
        self._http_client = http_client
        self._base_url = base_url.rstrip("/") if base_url else None

    async def analyze(
        self,
        *,
        conversation_id,
        shop_id,
        customer_id,
        messages: list[ConversationMessageInput],
        query_text: str,
    ) -> IntentAnalysisSummary:
        if self._http_client is None or self._base_url is None:
            return IntentAnalysisSummary()

        payload = {
            "conversation_id": str(conversation_id) if conversation_id else None,
            "shop_id": str(shop_id) if shop_id else None,
            "customer_id": str(customer_id) if customer_id else None,
            "message": query_text,
            "messages": [message.model_dump(mode="json") for message in messages],
        }
        try:
            response = await self._http_client.post(
                f"{self._base_url}/v1/intents/predict",
                json=payload,
            )
            response.raise_for_status()
            return IntentAnalysisSummary.model_validate(response.json())
        except Exception:
            LOGGER.exception("Intent service request failed; using generic fallback")
            return IntentAnalysisSummary()
