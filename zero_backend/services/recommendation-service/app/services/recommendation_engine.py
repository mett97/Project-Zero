from __future__ import annotations

from collections.abc import Sequence
import logging
import re
from uuid import UUID

from app.clients.context_store import RecommendationContextStore
from app.clients.intent_client import IntentServiceClient
from app.clients.semantic_search_client import SemanticSearchClient
from app.config import Settings
from app.models.recommendation import (
    ConversationContext,
    ConversationMessageInput,
    IntentAnalysisSummary,
    ProductCandidate,
    RecommendationItem,
    RecommendationRequest,
    RecommendationResponse,
    SessionRecommendationRequest,
    SessionContext,
)

LOGGER = logging.getLogger(__name__)
TOKEN_PATTERN = re.compile(r"[a-z0-9]+")


class RecommendationEngine:
    def __init__(
        self,
        settings: Settings,
        context_store: RecommendationContextStore,
        intent_client: IntentServiceClient,
        semantic_search_client: SemanticSearchClient,
    ) -> None:
        self._settings = settings
        self._context_store = context_store
        self._intent_client = intent_client
        self._semantic_search_client = semantic_search_client

    async def ready(self) -> bool:
        return await self._context_store.ready()

    async def recommend(
        self,
        conversation_id: UUID | None,
        request: RecommendationRequest,
    ) -> RecommendationResponse:
        resolved_conversation_id = conversation_id or request.conversation_id
        context = await self._resolve_context(resolved_conversation_id, request)
        query_text = self._build_query_text(context)
        if not query_text:
            raise ValueError("unable to build recommendation query from conversation context")

        intent = await self._intent_client.analyze(
            conversation_id=context.conversation_id,
            shop_id=context.shop_id,
            customer_id=context.customer_id,
            messages=context.messages,
            query_text=query_text,
        )

        candidates, source = await self._resolve_candidates(context, request, query_text)
        recommendations = self._rank_candidates(
            candidates=candidates,
            source=source,
            query_text=query_text,
            intent=intent,
            customer_context=context.customer_context,
            top_k=request.top_k,
        )
        LOGGER.info(
            "conversation recommendations resolved messages=%s candidates=%s recommendations=%s source=%s",
            len(context.messages),
            len(candidates),
            len(recommendations),
            source,
        )

        return RecommendationResponse(
            conversation_id=context.conversation_id,
            shop_id=context.shop_id,
            primary_intent=intent.primary_intent,
            intent_confidence=round(intent.confidence, 4),
            query_text=query_text,
            recommendations=recommendations,
        )

    async def recommend_for_session(
        self,
        request: SessionRecommendationRequest,
    ) -> RecommendationResponse:
        session_context = await self._context_store.load_session_context(
            request.shop_id,
            request.session_token,
            self._settings.recommendation_max_session_events,
            request.customer_id,
        )
        conversation_context = await self._context_store.load_conversation_context_by_session_token(
            request.shop_id,
            request.session_token,
            self._settings.recommendation_max_context_messages,
        )
        context = self._merge_session_and_conversation_context(
            session_context,
            conversation_context,
            request.session_token,
        )

        if context is None:
            return self._empty_session_response(request.shop_id)

        query_text = self._build_query_text(context)
        if not query_text:
            return self._empty_session_response(request.shop_id)

        intent = await self._intent_client.analyze(
            conversation_id=None,
            shop_id=context.shop_id,
            customer_id=context.customer_id,
            messages=context.messages,
            query_text=query_text,
        )

        session_product_ids = session_context.product_ids if session_context is not None else []
        session_candidates = await self._context_store.load_products_by_ids(
            context.shop_id,
            session_product_ids,
        )
        source = "session_events"
        if session_candidates:
            candidates = session_candidates
        else:
            candidates, source = await self._resolve_candidates(
                context,
                RecommendationRequest(
                    conversation_id=None,
                    shop_id=context.shop_id,
                    customer_id=context.customer_id,
                    top_k=request.top_k,
                ),
                query_text,
            )

        recommendations = self._rank_candidates(
            candidates=candidates,
            source=source,
            query_text=query_text,
            intent=intent,
            customer_context=context.customer_context,
            top_k=request.top_k,
        )
        LOGGER.info(
            "session recommendations resolved messages=%s product_ids=%s candidates=%s recommendations=%s source=%s",
            len(context.messages),
            len(session_product_ids),
            len(candidates),
            len(recommendations),
            source,
        )

        return RecommendationResponse(
            conversation_id=None,
            shop_id=context.shop_id,
            primary_intent=intent.primary_intent,
            intent_confidence=round(intent.confidence, 4),
            query_text=query_text,
            recommendations=recommendations,
        )

    @staticmethod
    def _empty_session_response(shop_id: UUID) -> RecommendationResponse:
        return RecommendationResponse(
            conversation_id=None,
            shop_id=shop_id,
            primary_intent="generic_product_discovery",
            intent_confidence=0.0,
            query_text="",
            recommendations=[],
        )

    async def _resolve_context(
        self,
        conversation_id: UUID | None,
        request: RecommendationRequest,
    ) -> ConversationContext:
        if conversation_id is not None:
            loaded = await self._context_store.load_conversation_context(
                conversation_id,
                self._settings.recommendation_max_context_messages,
            )
            if loaded is None:
                raise ValueError(f"conversation `{conversation_id}` not found")
            if request.messages:
                loaded.messages = request.messages
            if request.customer_context is not None:
                loaded.customer_context = request.customer_context
            if request.shop_context is not None:
                loaded.shop_context = request.shop_context
            return loaded

        if request.shop_id is None:
            raise ValueError("shop_id is required when conversation_id is not provided")

        return ConversationContext(
            conversation_id=request.conversation_id,
            shop_id=request.shop_id,
            customer_id=request.customer_id or (request.customer_context.id if request.customer_context else None),
            messages=request.messages,
            customer_context=request.customer_context,
            shop_context=request.shop_context,
        )

    async def _resolve_candidates(
        self,
        context: ConversationContext,
        request: RecommendationRequest,
        query_text: str,
    ) -> tuple[list[ProductCandidate], str]:
        if request.candidate_products:
            return request.candidate_products, "provided_candidates"

        if request.product_ids:
            products = await self._context_store.load_products_by_ids(context.shop_id, request.product_ids)
            return products, "database_lookup"

        semantic_matches = await self._semantic_search_client.search(
            shop_id=context.shop_id,
            query=query_text,
            limit=self._settings.recommendation_fallback_candidate_limit,
        )
        if semantic_matches:
            products = await self._context_store.load_products_by_ids(
                context.shop_id,
                [match.product_id for match in semantic_matches],
            )
            score_map = {match.product_id: match.score for match in semantic_matches}
            for product in products:
                product.semantic_score = score_map.get(product.id)
            if products:
                return products, "semantic_search"

        fallback_products = await self._context_store.search_products(
            context.shop_id,
            query_text,
            self._settings.recommendation_fallback_candidate_limit,
        )
        if fallback_products:
            return fallback_products, "fallback_keyword"

        recent_products = await self._context_store.list_recent_products(
            context.shop_id,
            self._settings.recommendation_fallback_candidate_limit,
        )
        return recent_products, "fallback_recent_products"

    def _build_query_text(self, context: ConversationContext) -> str:
        primary_segments: list[str] = []
        secondary_segments: list[str] = []

        for message in context.messages:
            segment = self._message_segment(message)
            if not segment:
                continue

            if message.sender_type == "customer":
                primary_segments.append(segment)
            else:
                secondary_segments.append(segment)

        subject = self._normalized_subject(context.subject)
        if subject:
            secondary_segments.append(subject)

        message_segments = self._dedupe_segments(primary_segments + secondary_segments)
        return " ".join(message_segments).strip().lower()

    def _rank_candidates(
        self,
        *,
        candidates: Sequence[ProductCandidate],
        source: str,
        query_text: str,
        intent: IntentAnalysisSummary,
        customer_context,
        top_k: int,
    ) -> list[RecommendationItem]:
        if not candidates:
            return []

        query_tokens = set(TOKEN_PATTERN.findall(query_text.lower()))
        intent_signals = self._flatten_signals(intent.extracted_signals)
        ranked: list[RecommendationItem] = []

        for candidate in candidates:
            haystack = self._candidate_haystack(candidate)
            matched_query_tokens = sorted(token for token in query_tokens if token in haystack)
            matched_signals = sorted(signal for signal in intent_signals if signal in haystack)
            keyword_score = min(0.45, 0.06 * len(matched_query_tokens))
            semantic_score = min(0.45, candidate.semantic_score or 0.0)
            availability_score = 0.12 if candidate.available_for_sale else -0.1
            intent_boost = self._intent_boost(intent.primary_intent, haystack, matched_signals)
            customer_boost = self._customer_boost(customer_context.tags if customer_context else [], candidate)

            total_score = max(
                0.0,
                0.2 + keyword_score + semantic_score + availability_score + intent_boost + customer_boost,
            )
            reasons = []
            if matched_query_tokens:
                reasons.append(f"keyword match: {', '.join(matched_query_tokens[:4])}")
            if matched_signals:
                reasons.append(f"intent signals: {', '.join(matched_signals[:4])}")
            if candidate.available_for_sale:
                reasons.append("currently available for sale")
            if customer_boost > 0:
                reasons.append("aligned with customer tags or preferences")
            if not reasons:
                reasons.append("best fallback match for recent conversation context")

            ranked.append(
                RecommendationItem(
                    product_id=candidate.id,
                    shopify_product_id=candidate.shopify_product_id,
                    title=candidate.title,
                    handle=candidate.handle,
                    image_url=candidate.image_url,
                    online_store_url=candidate.online_store_url,
                    available_for_sale=candidate.available_for_sale,
                    price_min_amount=candidate.price_min_amount,
                    price_max_amount=candidate.price_max_amount,
                    currency_code=candidate.currency_code,
                    score=round(total_score, 4),
                    source=source,
                    reasons=reasons,
                    matched_signals=matched_signals[:6],
                    primary_variant_id=candidate.primary_variant_id,
                )
            )

        ranked.sort(key=lambda item: item.score, reverse=True)
        return ranked[:top_k]

    @staticmethod
    def _merge_session_and_conversation_context(
        session_context: SessionContext | None,
        conversation_context: ConversationContext | None,
        session_token: str,
    ) -> ConversationContext | None:
        if session_context is None and conversation_context is None:
            return None

        merged_messages = RecommendationEngine._merge_context_messages(
            conversation_context.messages if conversation_context is not None else [],
            session_context.messages if session_context is not None else [],
        )
        return ConversationContext(
            conversation_id=conversation_context.conversation_id if conversation_context else None,
            shop_id=conversation_context.shop_id if conversation_context else session_context.shop_id,
            customer_id=(
                conversation_context.customer_id
                if conversation_context and conversation_context.customer_id is not None
                else session_context.customer_id if session_context else None
            ),
            subject=conversation_context.subject if conversation_context else None,
            status=conversation_context.status if conversation_context else "session",
            conversation_payload={
                "widget_session_token": session_token,
                **(
                    conversation_context.conversation_payload
                    if conversation_context and conversation_context.conversation_payload
                    else {}
                ),
            },
            messages=merged_messages,
            customer_context=(
                conversation_context.customer_context
                if conversation_context and conversation_context.customer_context is not None
                else session_context.customer_context if session_context else None
            ),
            shop_context=(
                conversation_context.shop_context
                if conversation_context and conversation_context.shop_context is not None
                else session_context.shop_context if session_context else None
            ),
        )

    @staticmethod
    def _merge_context_messages(
        conversation_messages: Sequence[ConversationMessageInput],
        session_messages: Sequence[ConversationMessageInput],
    ) -> list[ConversationMessageInput]:
        merged: list[ConversationMessageInput] = []
        seen: set[tuple[str, str, str]] = set()
        for message in [*conversation_messages, *session_messages]:
            fingerprint = (
                str(message.sender_type or "").strip().lower(),
                str(message.message_type or "").strip().lower(),
                str(message.body_text or "").strip().lower(),
            )
            if fingerprint in seen:
                continue
            seen.add(fingerprint)
            merged.append(message)
        return merged

    @staticmethod
    def _message_segment(message: ConversationMessageInput) -> str:
        if not message.body_text or not message.body_text.strip():
            return ""
        if message.message_type == "product_cards":
            return ""
        if message.sender_type == "ai":
            return ""
        if message.sender_type == "system" and message.message_type not in {"attachment", "system_event"}:
            return ""
        collapsed = re.sub(r"\s+", " ", message.body_text).strip()
        return collapsed[:240]

    @staticmethod
    def _normalized_subject(subject: str | None) -> str:
        normalized = re.sub(r"\s+", " ", str(subject or "")).strip()
        if normalized.lower() in {"website chat", "browser widget"}:
            return ""
        return normalized

    @staticmethod
    def _dedupe_segments(segments: Sequence[str]) -> list[str]:
        deduped: list[str] = []
        seen: set[str] = set()
        for segment in segments:
            normalized = segment.strip()
            if not normalized:
                continue
            lowered = normalized.lower()
            if lowered in seen:
                continue
            seen.add(lowered)
            deduped.append(normalized)
        return deduped

    @staticmethod
    def _candidate_haystack(candidate: ProductCandidate) -> set[str]:
        segments = [
            candidate.title or "",
            candidate.vendor or "",
            candidate.product_type or "",
            candidate.category or "",
            candidate.handle or "",
            " ".join(candidate.tags),
            " ".join(f"{key} {value}" for key, value in (candidate.metafields or {}).items()),
            " ".join(f"{key} {value}" for key, value in (candidate.product_payload or {}).items() if isinstance(value, (str, int, float))),
        ]
        return set(TOKEN_PATTERN.findall(" ".join(segments).lower()))

    @staticmethod
    def _flatten_signals(signals: dict) -> set[str]:
        flattened: set[str] = set()
        for value in signals.values():
            if isinstance(value, list):
                flattened.update(str(item).lower() for item in value)
        return flattened

    @staticmethod
    def _intent_boost(primary_intent: str, haystack: set[str], matched_signals: list[str]) -> float:
        if primary_intent == "size_request" and matched_signals:
            return 0.16
        if primary_intent == "material_question" and matched_signals:
            return 0.15
        if primary_intent == "gift_search" and ("gift" in haystack or "holiday" in haystack):
            return 0.14
        if primary_intent == "availability_question" and ("stock" in haystack or "available" in haystack):
            return 0.16
        if primary_intent == "product_comparison" and matched_signals:
            return 0.1
        if primary_intent == "generic_product_discovery" and matched_signals:
            return 0.08
        return 0.0

    @staticmethod
    def _customer_boost(customer_tags: Sequence[str], candidate: ProductCandidate) -> float:
        if not customer_tags:
            return 0.0
        candidate_tokens = {token.lower() for token in candidate.tags}
        overlap = candidate_tokens & {tag.lower() for tag in customer_tags}
        return min(0.12, 0.05 * len(overlap))
