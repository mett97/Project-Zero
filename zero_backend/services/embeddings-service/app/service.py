from __future__ import annotations

from app.config import Settings
from app.models import (
    EmbeddedProduct,
    ProductEmbeddingBatchRequest,
    ProductEmbeddingBatchResponse,
    QueryEmbeddingRequest,
    QueryEmbeddingResponse,
    WorkerEmbeddingRequest,
    WorkerEmbeddingResponse,
)
from app.providers import EmbeddingProvider
from app.text_builder import build_canonical_product_text


class EmbeddingService:
    def __init__(self, settings: Settings, provider: EmbeddingProvider) -> None:
        self._settings = settings
        self._provider = provider

    @property
    def provider_name(self) -> str:
        return self._provider.provider_name

    def embed_products(
        self,
        request: ProductEmbeddingBatchRequest,
    ) -> ProductEmbeddingBatchResponse:
        if len(request.products) > self._settings.embedding_batch_limit:
            raise ValueError(
                f"batch size exceeds limit {self._settings.embedding_batch_limit}"
            )

        items = []
        for product in request.products:
            canonical_text = build_canonical_product_text(product)[
                : self._settings.embedding_max_text_length
            ]
            embedding = self._provider.embed_text(canonical_text, request.model_name)
            items.append(
                EmbeddedProduct(
                    product_id=product.product_id,
                    canonical_text=canonical_text,
                    embedding=embedding,
                    dimension=len(embedding),
                    model_name=request.model_name or self._provider.default_model_name,
                    provider=self._provider.provider_name,
                )
            )

        return ProductEmbeddingBatchResponse(items=items)

    def embed_query(self, request: QueryEmbeddingRequest) -> QueryEmbeddingResponse:
        normalized_query = request.query.strip()[: self._settings.embedding_max_text_length]
        embedding = self._provider.embed_text(normalized_query, request.model_name)
        return QueryEmbeddingResponse(
            query=normalized_query,
            embedding=embedding,
            dimension=len(embedding),
            model_name=request.model_name or self._provider.default_model_name,
            provider=self._provider.provider_name,
        )

    def embed_source_text(
        self,
        request: WorkerEmbeddingRequest,
    ) -> WorkerEmbeddingResponse:
        source_text = request.source_text.strip()[: self._settings.embedding_max_text_length]
        embedding = self._provider.embed_text(source_text, request.model_name)
        return WorkerEmbeddingResponse(
            embedding=embedding,
            model_name=request.model_name or self._provider.default_model_name,
        )
