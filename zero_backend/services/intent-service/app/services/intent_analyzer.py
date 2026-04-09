from __future__ import annotations

import re
from collections import defaultdict

from app.clients.context_store import IntentContextStore
from app.config import Settings
from app.models.intent import (
    ExtractedSignals,
    IntentAnalysisRequest,
    IntentAnalysisResponse,
    IntentLabel,
    IntentScore,
)

SIZE_TOKENS = {
    "size",
    "small",
    "medium",
    "large",
    "xl",
    "xxl",
    "xs",
    "fit",
    "fitting",
    "waist",
    "chest",
    "shoulder",
    "inseam",
    "cm",
    "inch",
    "inches",
}
MATERIAL_TOKENS = {
    "cotton",
    "linen",
    "wool",
    "silk",
    "leather",
    "cashmere",
    "polyester",
    "denim",
    "fabric",
    "material",
    "suede",
    "nylon",
}
GIFT_TOKENS = {"gift", "present", "surprise", "birthday", "anniversary", "christmas", "holiday"}
RECIPIENT_TOKENS = {"mom", "mother", "dad", "father", "wife", "husband", "boyfriend", "girlfriend", "friend", "kids", "child", "children", "sister", "brother"}
OCCASION_TOKENS = {"birthday", "anniversary", "wedding", "christmas", "holiday", "graduation", "babyshower"}
AVAILABILITY_TOKENS = {"available", "availability", "stock", "instock", "restock", "restocked", "shipping", "delivery", "ship", "arrive"}
COMPARISON_TOKENS = {"compare", "comparison", "difference", "versus", "better", "best", "vs"}
DISCOVERY_TOKENS = {"looking", "find", "show", "recommend", "search", "browse", "need", "want"}
QUESTION_TOKENS = {"what", "which", "is", "are", "does", "do", "can", "could", "how"}
ENTITY_PATTERN = re.compile(r"\b[a-z0-9][a-z0-9\-]{2,}\b")
NUMERIC_SIZE_PATTERN = re.compile(r"\b(?:[0-9]{2}|[0-9]{1,2}(?:cm|mm|in|inch|inches))\b")
CLOTHING_SIZE_PATTERN = re.compile(r"\b(?:xxs|xs|s|m|l|xl|xxl|xxxl)\b")


class IntentAnalyzer:
    def __init__(
        self,
        settings: Settings,
        context_store: IntentContextStore | None = None,
    ) -> None:
        self._settings = settings
        self._context_store = context_store

    async def ready(self) -> bool:
        if self._context_store is None:
            return False
        return await self._context_store.ready()

    async def analyze(self, request: IntentAnalysisRequest) -> IntentAnalysisResponse:
        normalized_text = await self._normalize_text(request)
        signals = self._extract_signals(normalized_text)
        scores = self._score_intents(normalized_text, signals)
        ranked = self._build_ranked_scores(scores, signals)
        primary = ranked[0]

        return IntentAnalysisResponse(
            primary_intent=primary.intent,
            confidence=round(primary.confidence, 4),
            normalized_text=normalized_text,
            ranked_intents=ranked,
            extracted_signals=signals,
        )

    async def _normalize_text(self, request: IntentAnalysisRequest) -> str:
        segments: list[str] = []
        if request.message:
            segments.append(request.message)

        for message in request.messages[-self._settings.intent_max_messages :]:
            if message.body_text:
                segments.append(message.body_text)
            if isinstance(message.payload, dict):
                title = message.payload.get("title")
                if isinstance(title, str):
                    segments.append(title)

        if self._context_store is not None:
            if not segments:
                context_text = await self._context_store.load_context_text(
                    shop_id=str(request.shop_id) if request.shop_id else None,
                    conversation_id=str(request.conversation_id)
                    if request.conversation_id
                    else None,
                    message_id=str(request.message_id) if request.message_id else None,
                    customer_id=str(request.customer_id) if request.customer_id else None,
                    message_limit=self._settings.intent_max_messages,
                )
                if context_text:
                    segments.append(context_text)
            if request.shop_id and request.conversation_id:
                attachment_text = await self._context_store.load_attachment_text(
                    shop_id=str(request.shop_id),
                    conversation_id=str(request.conversation_id),
                )
                if attachment_text:
                    segments.append(attachment_text)

        merged = " ".join(segment.strip() for segment in segments if segment and segment.strip())
        collapsed = re.sub(r"\s+", " ", merged.lower()).strip()
        return collapsed[: self._settings.intent_max_text_chars]

    def _extract_signals(self, text: str) -> ExtractedSignals:
        words = ENTITY_PATTERN.findall(text)
        unique_words = set(words)
        numeric_sizes = NUMERIC_SIZE_PATTERN.findall(text)
        clothing_sizes = CLOTHING_SIZE_PATTERN.findall(text)
        size_tokens = sorted((unique_words & SIZE_TOKENS) | set(numeric_sizes) | set(clothing_sizes))
        material_tokens = sorted(unique_words & MATERIAL_TOKENS)
        gift_terms = sorted(unique_words & GIFT_TOKENS)
        recipient_terms = sorted(unique_words & RECIPIENT_TOKENS)
        occasion_terms = sorted(unique_words & OCCASION_TOKENS)
        availability_terms = sorted(unique_words & AVAILABILITY_TOKENS)
        comparison_terms = sorted(unique_words & COMPARISON_TOKENS)
        discovery_terms = sorted(unique_words & DISCOVERY_TOKENS)
        question_terms = sorted(unique_words & QUESTION_TOKENS)
        mentioned_entities = sorted(word for word in unique_words if len(word) > 3)[:12]

        return ExtractedSignals(
            size_tokens=size_tokens,
            material_tokens=material_tokens,
            gift_terms=gift_terms,
            recipient_terms=recipient_terms,
            occasion_terms=occasion_terms,
            availability_terms=availability_terms,
            comparison_terms=comparison_terms,
            discovery_terms=discovery_terms,
            question_terms=question_terms,
            mentioned_entities=mentioned_entities,
        )

    def _score_intents(self, text: str, signals: ExtractedSignals) -> dict[IntentLabel, float]:
        scores: dict[IntentLabel, float] = defaultdict(float)
        question_like = "?" in text or bool(signals.question_terms)

        scores["generic_product_discovery"] = 0.18
        scores["generic_product_discovery"] += 0.08 * len(signals.discovery_terms)
        if "looking for" in text or "show me" in text or "recommend" in text:
            scores["generic_product_discovery"] += 0.2

        scores["size_request"] += 0.16 * len(signals.size_tokens)
        if "fit" in text or "size" in text:
            scores["size_request"] += 0.22
        if question_like and signals.size_tokens:
            scores["size_request"] += 0.08

        scores["material_question"] += 0.17 * len(signals.material_tokens)
        if "made of" in text or "material" in text or "fabric" in text:
            scores["material_question"] += 0.22
        if question_like and signals.material_tokens:
            scores["material_question"] += 0.07

        scores["gift_search"] += 0.18 * len(signals.gift_terms)
        scores["gift_search"] += 0.13 * len(signals.recipient_terms)
        scores["gift_search"] += 0.11 * len(signals.occasion_terms)
        if "for my" in text or "gift for" in text:
            scores["gift_search"] += 0.2

        scores["availability_question"] += 0.17 * len(signals.availability_terms)
        if "in stock" in text or "available" in text or "restock" in text:
            scores["availability_question"] += 0.24
        if question_like and signals.availability_terms:
            scores["availability_question"] += 0.06

        scores["product_comparison"] += 0.21 * len(signals.comparison_terms)
        if " vs " in text or "versus" in text or "difference between" in text:
            scores["product_comparison"] += 0.26

        if max(scores.values(), default=0.0) < 0.35:
            scores["generic_product_discovery"] += 0.12

        return scores

    def _build_ranked_scores(
        self,
        scores: dict[IntentLabel, float],
        signals: ExtractedSignals,
    ) -> list[IntentScore]:
        ranked_pairs = sorted(scores.items(), key=lambda item: item[1], reverse=True)
        total = sum(score for _, score in ranked_pairs) or 1.0
        top_score = ranked_pairs[0][1]
        second_score = ranked_pairs[1][1] if len(ranked_pairs) > 1 else 0.0
        margin = max(top_score - second_score, 0.0)

        ranked: list[IntentScore] = []
        for intent, score in ranked_pairs:
            relative = score / total
            intent_confidence = min(0.99, 0.3 + relative * 0.55 + margin * 0.15)
            ranked.append(
                IntentScore(
                    intent=intent,
                    score=round(score, 4),
                    confidence=round(intent_confidence, 4),
                    matched_signals=self._matched_signals(intent, signals),
                )
            )

        return ranked

    def _matched_signals(self, intent: IntentLabel, signals: ExtractedSignals) -> list[str]:
        mapping = {
            "size_request": signals.size_tokens,
            "material_question": signals.material_tokens,
            "gift_search": signals.gift_terms + signals.recipient_terms + signals.occasion_terms,
            "generic_product_discovery": signals.discovery_terms or signals.mentioned_entities[:3],
            "availability_question": signals.availability_terms,
            "product_comparison": signals.comparison_terms,
        }
        return list(dict.fromkeys(mapping[intent]))[:6]
