from __future__ import annotations

from typing import Any

from pydantic import BaseModel, Field


class HealthResponse(BaseModel):
    status: str
    service: str
    environment: str | None = None


class SearchFilters(BaseModel):
    category: str | None = None
    collection_id: str | None = None
    collection_handle: str | None = None
    min_price: float | None = None
    max_price: float | None = None
    available: bool | None = None
    tag: str | None = None
    sku: str | None = None
    title: str | None = None
    metafield_key: str | None = None
    metafield_value: str | None = None


class SemanticSearchRequest(BaseModel):
    shop_id: str
    query_text: str | None = None
    conversation_id: str | None = None
    message_id: str | None = None
    customer_id: str | None = None
    top_k: int | None = None
    filters: SearchFilters = Field(default_factory=SearchFilters)


class SemanticSearchProduct(BaseModel):
    product_id: str
    shopify_product_id: str
    title: str
    handle: str | None = None
    vendor: str | None = None
    category: str | None = None
    available_for_sale: bool
    price_min_amount: float | None = None
    price_max_amount: float | None = None
    currency_code: str | None = None
    image_url: str | None = None
    online_store_url: str | None = None
    tags: list[str] = Field(default_factory=list)
    similarity_score: float
    ranking_score: float
    match_reason: str


class SemanticSearchResponse(BaseModel):
    query_text: str
    items: list[SemanticSearchProduct]
    top_k: int

