from __future__ import annotations

import json
from datetime import datetime
from typing import Annotated, Any, Literal
from uuid import UUID

from pydantic import BaseModel, BeforeValidator, Field


def coerce_json_object(value: Any) -> dict:
    if value is None:
        return {}

    if isinstance(value, dict):
        return value

    if isinstance(value, str):
        candidate = value.strip()
        if not candidate:
            return {}
        try:
            parsed = json.loads(candidate)
        except json.JSONDecodeError:
            return {}
        return parsed if isinstance(parsed, dict) else {}

    return {}


JsonObject = Annotated[dict, BeforeValidator(coerce_json_object)]


class ConversationMessageInput(BaseModel):
    sender_type: Literal["customer", "operator", "system", "ai"] = "customer"
    message_type: Literal["text", "attachment", "product_cards", "system_event"] = "text"
    body_text: str | None = None
    payload: JsonObject = Field(default_factory=dict)
    metadata: JsonObject = Field(default_factory=dict)
    sent_at: datetime | None = None


class CustomerContext(BaseModel):
    id: UUID | None = None
    email: str | None = None
    first_name: str | None = None
    last_name: str | None = None
    tags: list[str] = Field(default_factory=list)
    preferences: JsonObject = Field(default_factory=dict)


class ShopContext(BaseModel):
    id: UUID | None = None
    shop_domain: str | None = None
    shop_name: str | None = None
    currency_code: str | None = None
    locale: str | None = None
    settings: JsonObject = Field(default_factory=dict)


class ProductCandidate(BaseModel):
    id: UUID
    shopify_product_id: str | None = None
    handle: str | None = None
    title: str
    vendor: str | None = None
    product_type: str | None = None
    category: str | None = None
    available_for_sale: bool = False
    price_min_amount: float | None = None
    price_max_amount: float | None = None
    currency_code: str | None = None
    image_url: str | None = None
    online_store_url: str | None = None
    tags: list[str] = Field(default_factory=list)
    metafields: JsonObject = Field(default_factory=dict)
    product_payload: JsonObject = Field(default_factory=dict)
    semantic_score: float | None = None
    primary_variant_id: str | None = None


class RecommendationRequest(BaseModel):
    conversation_id: UUID | None = None
    shop_id: UUID | None = None
    customer_id: UUID | None = None
    messages: list[ConversationMessageInput] = Field(default_factory=list)
    customer_context: CustomerContext | None = None
    shop_context: ShopContext | None = None
    candidate_products: list[ProductCandidate] = Field(default_factory=list)
    product_ids: list[UUID] = Field(default_factory=list)
    top_k: int = Field(default=3, ge=1, le=10)


class SessionRecommendationRequest(BaseModel):
    shop_id: UUID
    session_token: str = Field(min_length=12, max_length=128)
    customer_id: UUID | None = None
    top_k: int = Field(default=6, ge=1, le=10)


class SemanticSearchMatch(BaseModel):
    product_id: UUID
    score: float


class IntentAnalysisSummary(BaseModel):
    primary_intent: str = "generic_product_discovery"
    confidence: float = 0.25
    extracted_signals: dict = Field(default_factory=dict)


class ConversationContext(BaseModel):
    conversation_id: UUID | None = None
    shop_id: UUID
    customer_id: UUID | None = None
    subject: str | None = None
    status: str | None = None
    conversation_payload: JsonObject = Field(default_factory=dict)
    messages: list[ConversationMessageInput] = Field(default_factory=list)
    customer_context: CustomerContext | None = None
    shop_context: ShopContext | None = None


class SessionContext(BaseModel):
    shop_id: UUID
    session_token: str
    customer_id: UUID | None = None
    messages: list[ConversationMessageInput] = Field(default_factory=list)
    product_ids: list[UUID] = Field(default_factory=list)
    customer_context: CustomerContext | None = None
    shop_context: ShopContext | None = None


class RecommendationItem(BaseModel):
    product_id: UUID
    shopify_product_id: str | None = None
    title: str
    handle: str | None = None
    image_url: str | None = None
    online_store_url: str | None = None
    available_for_sale: bool
    price_min_amount: float | None = None
    price_max_amount: float | None = None
    currency_code: str | None = None
    score: float
    source: str
    reasons: list[str] = Field(default_factory=list)
    matched_signals: list[str] = Field(default_factory=list)
    primary_variant_id: str | None = None


class RecommendationResponse(BaseModel):
    conversation_id: UUID | None = None
    shop_id: UUID
    primary_intent: str
    intent_confidence: float
    query_text: str
    recommendations: list[RecommendationItem]
