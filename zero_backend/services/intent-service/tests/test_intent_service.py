from __future__ import annotations

import asyncio
import os
import unittest
from uuid import uuid4

os.environ.setdefault("INTERNAL_AI_AUTH_TOKEN", "test-token-value")

from fastapi.testclient import TestClient

from app.config import get_settings
from app.main import create_app
from app.models.intent import IntentAnalysisRequest
from app.services.intent_analyzer import IntentAnalyzer


class FakeContextStore:
    async def ready(self) -> bool:
        return True

    async def load_context_text(
        self,
        *,
        shop_id,
        conversation_id,
        message_id,
        customer_id,
        message_limit,
    ) -> str:
        return "is this available in stock for size m?"


class IntentServiceTestCase(unittest.TestCase):
    def setUp(self) -> None:
        os.environ["INTERNAL_AI_AUTH_TOKEN"] = "test-token-value"
        os.environ.pop("SUPABASE_DB_URL", None)
        get_settings.cache_clear()
        self.client = TestClient(create_app())

    def tearDown(self) -> None:
        get_settings.cache_clear()

    def test_health_endpoints(self) -> None:
        live = self.client.get("/health/live")
        ready = self.client.get("/health/ready")

        self.assertEqual(live.status_code, 200)
        self.assertEqual(ready.status_code, 200)
        self.assertEqual(ready.json()["status"], "degraded")

    def test_analyze_intent_detects_size_request(self) -> None:
        response = self.client.post(
            "/intent/analyze",
            headers={"Authorization": "Bearer test-token-value"},
            json={
                "message": "What size should I choose if I usually wear M and need a relaxed fit?",
            },
        )

        self.assertEqual(response.status_code, 200)
        payload = response.json()
        self.assertEqual(payload["primary_intent"], "size_request")
        self.assertGreater(payload["confidence"], 0.5)
        self.assertIn("m", payload["extracted_signals"]["size_tokens"])

    def test_predict_alias_detects_product_comparison(self) -> None:
        response = self.client.post(
            "/v1/intents/predict",
            headers={"Authorization": "Bearer test-token-value"},
            json={
                "messages": [
                    {"body_text": "Can you compare the linen shirt vs the cotton shirt?"}
                ]
            },
        )

        self.assertEqual(response.status_code, 200)
        self.assertEqual(response.json()["primary_intent"], "product_comparison")

    def test_analyzer_can_resolve_context_when_only_ids_are_provided(self) -> None:
        analyzer = IntentAnalyzer(get_settings(), FakeContextStore())

        result = asyncio.run(
            analyzer.analyze(
                IntentAnalysisRequest(
                    shop_id=uuid4(),
                    conversation_id=uuid4(),
                )
            )
        )

        self.assertEqual(result.primary_intent, "availability_question")
        self.assertIn("stock", result.extracted_signals.availability_terms)


if __name__ == "__main__":
    unittest.main()
