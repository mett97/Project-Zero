from __future__ import annotations

from app.models import SemanticSearchProduct, SemanticSearchRequest, SemanticSearchResponse
from app.ranking import rank_candidate
from app.repository import SemanticSearchRepository
from app.embeddings_client import EmbeddingsClient


class SemanticSearchService:
    def __init__(
        self,
        repository: SemanticSearchRepository,
        embeddings_client: EmbeddingsClient,
        default_top_k: int,
        max_top_k: int,
        candidate_limit: int,
        context_message_limit: int,
    ) -> None:
        self._repository = repository
        self._embeddings_client = embeddings_client
        self._default_top_k = default_top_k
        self._max_top_k = max_top_k
        self._candidate_limit = candidate_limit
        self._context_message_limit = context_message_limit

    async def readiness(self) -> None:
        await self._repository.readiness()
        await self._embeddings_client.readiness()

    async def search(self, request: SemanticSearchRequest) -> SemanticSearchResponse:
        top_k = request.top_k or self._default_top_k
        if top_k <= 0 or top_k > self._max_top_k:
            raise ValueError(f"top_k must be between 1 and {self._max_top_k}")

        query_text = (request.query_text or "").strip()
        if not query_text:
            query_text = await self._repository.load_query_context(
                shop_id=request.shop_id,
                conversation_id=request.conversation_id,
                message_id=request.message_id,
                customer_id=request.customer_id,
                message_limit=self._context_message_limit,
            )

        if not query_text:
            raise ValueError("query_text is required when no conversation context can be resolved")

        embedding = await self._embeddings_client.embed_query(query_text)
        candidates = await self._repository.search_products(
            shop_id=request.shop_id,
            embedding=embedding,
            filters=request.filters,
            candidate_limit=max(top_k, self._candidate_limit),
        )

        ranked_items = sorted(
            (rank_candidate(query_text, candidate) for candidate in candidates),
            key=lambda item: item.ranking_score,
            reverse=True,
        )[:top_k]

        return SemanticSearchResponse(
            query_text=query_text,
            items=ranked_items,
            top_k=top_k,
        )
