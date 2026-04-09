from __future__ import annotations

from typing import Any

from pydantic import BaseModel, Field


class HealthResponse(BaseModel):
    status: str
    service: str
    environment: str | None = None


class VariantEmbeddingInput(BaseModel):
    id: str | None = None
    title: str | None = None
    sku: str | None = None
    available_for_sale: bool | None = None
    price_amount: float | None = None
    currency_code: str | None = None
    metafields: dict[str, Any] = Field(default_factory=dict)


class ProductEmbeddingInput(BaseModel):
    product_id: str | None = None
    shop_id: str | None = None
    title: str
    handle: str | None = None
    body_html: str | None = None
    vendor: str | None = None
    product_type: str | None = None
    category: str | None = None
    tags: list[str] = Field(default_factory=list)
    metafields: dict[str, Any] = Field(default_factory=dict)
    variants: list[VariantEmbeddingInput] = Field(default_factory=list)


class ProductEmbeddingBatchRequest(BaseModel):
    products: list[ProductEmbeddingInput]
    model_name: str | None = None


class EmbeddedProduct(BaseModel):
    product_id: str | None = None
    canonical_text: str
    embedding: list[float]
    dimension: int
    model_name: str
    provider: str


class ProductEmbeddingBatchResponse(BaseModel):
    items: list[EmbeddedProduct]


class QueryEmbeddingRequest(BaseModel):
    query: str
    model_name: str | None = None
    context: dict[str, Any] = Field(default_factory=dict)


class QueryEmbeddingResponse(BaseModel):
    query: str
    embedding: list[float]
    dimension: int
    model_name: str
    provider: str


class WorkerEmbeddingRequest(BaseModel):
    shop_id: str
    product_id: str
    source_text: str
    model_name: str | None = None


class WorkerEmbeddingResponse(BaseModel):
    embedding: list[float]
    model_name: str
