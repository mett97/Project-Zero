from __future__ import annotations

import asyncpg

from app.config import Settings, get_settings
from app.embeddings_client import EmbeddingsClient
from app.repository import SemanticSearchRepository
from app.service import SemanticSearchService


def build_embeddings_client(settings: Settings) -> EmbeddingsClient:
    return EmbeddingsClient(
        base_url=settings.embeddings_service_url,
        token=settings.internal_ai_auth_token,
        timeout_seconds=settings.search_http_timeout_seconds,
    )


def build_service(pool: asyncpg.Pool, embeddings_client: EmbeddingsClient) -> SemanticSearchService:
    settings = get_settings()
    return SemanticSearchService(
        repository=SemanticSearchRepository(pool),
        embeddings_client=embeddings_client,
        default_top_k=settings.search_default_top_k,
        max_top_k=settings.search_max_top_k,
        candidate_limit=settings.search_candidate_limit,
        context_message_limit=settings.search_context_message_limit,
    )
