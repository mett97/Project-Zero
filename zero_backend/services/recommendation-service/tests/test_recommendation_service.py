from __future__ import annotations

import os
import unittest
from uuid import uuid4

os.environ.setdefault("INTERNAL_AI_AUTH_TOKEN", "recommendation-test-token")

from fastapi.testclient import TestClient

from app.clients.context_store import AsyncpgRecommendationContextStore, SessionProductLookup
from app.config import get_settings
from app.main import create_app
from app.models.recommendation import (
    ConversationContext,
    ConversationMessageInput,
    CustomerContext,
    IntentAnalysisSummary,
    ProductCandidate,
    RecommendationRequest,
    ShopContext,
    SessionContext,
)
from app.services.recommendation_engine import RecommendationEngine


class FakeContextStore:
    def __init__(
        self,
        context: ConversationContext | None,
        candidates: list[ProductCandidate],
        *,
        session_context: SessionContext | None = None,
        session_conversation_context: ConversationContext | None = None,
        search_candidates: list[ProductCandidate] | None = None,
        recent_candidates: list[ProductCandidate] | None = None,
    ) -> None:
        self._context = context
        self._candidates = candidates
        self._session_context = session_context
        self._session_conversation_context = session_conversation_context
        self._search_candidates = search_candidates
        self._recent_candidates = recent_candidates

    async def ready(self) -> bool:
        return True

    async def load_conversation_context(self, conversation_id, max_messages):
        return self._context

    async def load_conversation_context_by_session_token(self, shop_id, session_token, max_messages):
        return self._session_conversation_context

    async def load_products_by_ids(self, shop_id, product_ids):
        return [candidate for candidate in self._candidates if candidate.id in set(product_ids)]

    async def search_products(self, shop_id, query, limit):
        source = self._search_candidates if self._search_candidates is not None else self._candidates
        return source[:limit]

    async def list_recent_products(self, shop_id, limit):
        source = self._recent_candidates if self._recent_candidates is not None else self._candidates
        return source[:limit]

    async def load_session_context(self, shop_id, session_token, max_events, customer_id=None):
        return self._session_context


class FakeIntentClient:
    async def analyze(self, **kwargs):
        return IntentAnalysisSummary(
            primary_intent="gift_search",
            confidence=0.81,
            extracted_signals={"gift_terms": ["gift"], "recipient_terms": ["mom"]},
        )


class FakeSemanticSearchClient:
    async def search(self, **kwargs):
        return []


class RecommendationServiceTestCase(unittest.TestCase):
    def setUp(self) -> None:
        os.environ["INTERNAL_AI_AUTH_TOKEN"] = "recommendation-test-token"
        get_settings.cache_clear()

        shop_id = uuid4()
        conversation_id = uuid4()
        customer_id = uuid4()
        first_product_id = uuid4()
        second_product_id = uuid4()

        self.context = ConversationContext(
            conversation_id=conversation_id,
            shop_id=shop_id,
            customer_id=customer_id,
            messages=[
                ConversationMessageInput(
                    sender_type="customer",
                    body_text="I need a gift for my mom, maybe something soft and elegant.",
                )
            ],
            customer_context=CustomerContext(id=customer_id, tags=["gift-buyer", "premium"]),
        )
        self.products = [
            ProductCandidate(
                id=first_product_id,
                title="Soft cashmere scarf gift set",
                category="accessories",
                tags=["gift-buyer", "soft", "premium"],
                available_for_sale=True,
                online_store_url="https://shop.example/scarf",
            ),
            ProductCandidate(
                id=second_product_id,
                title="Basic cotton socks",
                category="basics",
                tags=["cotton"],
                available_for_sale=True,
            ),
        ]
        self.engine = RecommendationEngine(
            settings=get_settings(),
            context_store=FakeContextStore(self.context, self.products),
            intent_client=FakeIntentClient(),
            semantic_search_client=FakeSemanticSearchClient(),
        )
        self.client = TestClient(create_app(engine=self.engine))
        self.conversation_id = conversation_id
        self.shop_id = shop_id

    def tearDown(self) -> None:
        get_settings.cache_clear()

    def test_health_endpoints(self) -> None:
        self.assertEqual(self.client.get("/health/live").status_code, 200)
        ready = self.client.get("/health/ready")
        self.assertEqual(ready.status_code, 200)
        self.assertEqual(ready.json()["status"], "ready")

    def test_recommendations_returns_ranked_products(self) -> None:
        response = self.client.post(
            f"/recommendations/conversation/{self.conversation_id}",
            headers={"Authorization": "Bearer recommendation-test-token"},
            json={"top_k": 3},
        )

        self.assertEqual(response.status_code, 200)
        payload = response.json()
        self.assertEqual(payload["primary_intent"], "gift_search")
        self.assertEqual(len(payload["recommendations"]), 2)
        self.assertEqual(payload["recommendations"][0]["title"], "Soft cashmere scarf gift set")

    def test_alias_supports_candidate_products(self) -> None:
        response = self.client.post(
            "/v1/recommendations/top-3",
            headers={"Authorization": "Bearer recommendation-test-token"},
            json=RecommendationRequest(
                conversation_id=self.conversation_id,
                shop_id=self.shop_id,
                candidate_products=self.products,
            ).model_dump(mode="json"),
        )

        self.assertEqual(response.status_code, 200)
        self.assertEqual(response.json()["recommendations"][0]["source"], "provided_candidates")

    def test_recommendations_fallback_to_recent_products(self) -> None:
        engine = RecommendationEngine(
            settings=get_settings(),
            context_store=FakeContextStore(
                self.context,
                [],
                search_candidates=[],
                recent_candidates=self.products,
            ),
            intent_client=FakeIntentClient(),
            semantic_search_client=FakeSemanticSearchClient(),
        )
        client = TestClient(create_app(engine=engine))

        response = client.post(
            f"/recommendations/conversation/{self.conversation_id}",
            headers={"Authorization": "Bearer recommendation-test-token"},
            json={"top_k": 3},
        )

        self.assertEqual(response.status_code, 200)
        payload = response.json()
        self.assertEqual(payload["recommendations"][0]["title"], "Soft cashmere scarf gift set")

    def test_session_recommendations_fallback_to_conversation_context(self) -> None:
        engine = RecommendationEngine(
            settings=get_settings(),
            context_store=FakeContextStore(
                self.context,
                self.products,
                session_context=None,
                session_conversation_context=self.context,
            ),
            intent_client=FakeIntentClient(),
            semantic_search_client=FakeSemanticSearchClient(),
        )
        client = TestClient(create_app(engine=engine))

        response = client.post(
            "/recommendations/session",
            headers={"Authorization": "Bearer recommendation-test-token"},
            json={
                "shop_id": str(self.shop_id),
                "session_token": "1234567890ab",
                "top_k": 6,
            },
        )

        self.assertEqual(response.status_code, 200)
        payload = response.json()
        self.assertEqual(payload["primary_intent"], "gift_search")
        self.assertEqual(payload["recommendations"][0]["title"], "Soft cashmere scarf gift set")

    def test_session_recommendations_merge_conversation_and_storefront_context(self) -> None:
        session_context = SessionContext(
            shop_id=self.shop_id,
            session_token="1234567890ab",
            customer_id=self.context.customer_id,
            messages=[
                ConversationMessageInput(
                    sender_type="system",
                    message_type="system_event",
                    body_text="viewed product trail beanie",
                )
            ],
        )
        engine = RecommendationEngine(
            settings=get_settings(),
            context_store=FakeContextStore(
                self.context,
                self.products,
                session_context=session_context,
                session_conversation_context=self.context,
            ),
            intent_client=FakeIntentClient(),
            semantic_search_client=FakeSemanticSearchClient(),
        )
        client = TestClient(create_app(engine=engine))

        response = client.post(
            "/recommendations/session",
            headers={"Authorization": "Bearer recommendation-test-token"},
            json={
                "shop_id": str(self.shop_id),
                "session_token": "1234567890ab",
                "top_k": 6,
            },
        )

        self.assertEqual(response.status_code, 200)
        payload = response.json()
        self.assertIn("gift for my mom", payload["query_text"])
        self.assertIn("viewed product trail beanie", payload["query_text"])

    def test_session_recommendations_return_empty_payload_without_context(self) -> None:
        engine = RecommendationEngine(
            settings=get_settings(),
            context_store=FakeContextStore(
                None,
                [],
                session_context=None,
                session_conversation_context=None,
            ),
            intent_client=FakeIntentClient(),
            semantic_search_client=FakeSemanticSearchClient(),
        )
        client = TestClient(create_app(engine=engine))

        response = client.post(
            "/recommendations/session",
            headers={"Authorization": "Bearer recommendation-test-token"},
            json={
                "shop_id": str(self.shop_id),
                "session_token": "1234567890ab",
                "top_k": 6,
            },
        )

        self.assertEqual(response.status_code, 200)
        payload = response.json()
        self.assertEqual(payload["query_text"], "")
        self.assertEqual(payload["recommendations"], [])
        self.assertEqual(payload["intent_confidence"], 0.0)

    def test_query_builder_prioritizes_customer_context_and_ignores_noise(self) -> None:
        context = ConversationContext(
            conversation_id=self.conversation_id,
            shop_id=self.shop_id,
            customer_id=self.context.customer_id,
            subject="Website chat",
            messages=[
                ConversationMessageInput(
                    sender_type="customer",
                    message_type="text",
                    body_text="I need a warm winter accessory for running.",
                ),
                ConversationMessageInput(
                    sender_type="operator",
                    message_type="product_cards",
                    body_text="Here are some products for you.",
                ),
                ConversationMessageInput(
                    sender_type="operator",
                    message_type="text",
                    body_text="Do you prefer wool or technical fabric?",
                ),
            ],
        )

        query_text = self.engine._build_query_text(context)

        self.assertIn("warm winter accessory for running", query_text)
        self.assertIn("prefer wool or technical fabric", query_text)
        self.assertNotIn("website chat", query_text)
        self.assertNotIn("here are some products", query_text)

    def test_query_builder_keeps_earlier_customer_context_in_long_conversation(self) -> None:
        noisy_messages = [
            ConversationMessageInput(
                sender_type="operator",
                message_type="text",
                body_text=f"Noise message {index}",
            )
            for index in range(20)
        ]
        context = ConversationContext(
            conversation_id=self.conversation_id,
            shop_id=self.shop_id,
            customer_id=self.context.customer_id,
            messages=[
                ConversationMessageInput(
                    sender_type="customer",
                    message_type="text",
                    body_text="I am looking for a winter running accessory.",
                ),
                *noisy_messages,
                ConversationMessageInput(
                    sender_type="customer",
                    message_type="text",
                    body_text="It should also be waterproof and reflective.",
                ),
            ],
        )

        query_text = self.engine._build_query_text(context)

        self.assertIn("winter running accessory", query_text)
        self.assertIn("waterproof and reflective", query_text)

    def test_shop_context_accepts_legacy_json_string_settings(self) -> None:
        context = ShopContext(
            shop_domain="example.myshopify.com",
            settings='{"assistant":{"enabled":true}}',
        )

        self.assertEqual(context.settings, {"assistant": {"enabled": True}})

    def test_context_store_coerces_stringified_json_fields(self) -> None:
        self.assertEqual(
            AsyncpgRecommendationContextStore._coerce_json_object('{"assistant":{"enabled":true}}'),
            {"assistant": {"enabled": True}},
        )
        self.assertEqual(AsyncpgRecommendationContextStore._coerce_json_object("{}"), {})
        self.assertEqual(AsyncpgRecommendationContextStore._coerce_json_object("not-json"), {})

    def test_row_to_product_accepts_stringified_json_fields(self) -> None:
        product = AsyncpgRecommendationContextStore._row_to_product(
            {
                "id": uuid4(),
                "shopify_product_id": "gid://shopify/Product/123",
                "handle": "soft-cashmere-scarf",
                "title": "Soft cashmere scarf",
                "vendor": "Zero",
                "product_type": "accessories",
                "category": "winter",
                "available_for_sale": True,
                "price_min_amount": 39.0,
                "price_max_amount": 49.0,
                "currency_code": "EUR",
                "image_url": "https://cdn.example/scarf.png",
                "online_store_url": "https://shop.example/scarf",
                "tags": ["gift"],
                "metafields": '{"material":"cashmere"}',
                "product_payload": '{"assistant":{"featured":true}}',
                "primary_variant_id": "gid://shopify/ProductVariant/456",
            }
        )

        self.assertEqual(product.metafields, {"material": "cashmere"})
        self.assertEqual(product.product_payload, {"assistant": {"featured": True}})

    def test_session_product_lookup_uses_shopify_id_handle_and_title(self) -> None:
        resolved_id = uuid4()
        lookup = SessionProductLookup(
            by_shopify_product_id={"gid://shopify/product/123": resolved_id},
            by_handle={"soft-cashmere-scarf": resolved_id},
            by_title={"soft cashmere scarf": resolved_id},
        )

        self.assertEqual(
            AsyncpgRecommendationContextStore._resolve_session_product_id(
                None,
                {"shopify_product_id": "gid://shopify/Product/123"},
                lookup,
            ),
            resolved_id,
        )
        self.assertEqual(
            AsyncpgRecommendationContextStore._resolve_session_product_id(
                None,
                {"product_handle": "soft-cashmere-scarf"},
                lookup,
            ),
            resolved_id,
        )
        self.assertEqual(
            AsyncpgRecommendationContextStore._resolve_session_product_id(
                None,
                {"product_title": "Soft Cashmere Scarf"},
                lookup,
            ),
            resolved_id,
        )


if __name__ == "__main__":
    unittest.main()
