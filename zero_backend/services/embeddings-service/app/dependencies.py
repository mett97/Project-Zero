from __future__ import annotations

from functools import lru_cache

from app.config import Settings, get_settings
from app.providers import EmbeddingProvider, build_provider
from app.service import EmbeddingService


@lru_cache
def get_provider() -> EmbeddingProvider:
    return build_provider(get_settings())


@lru_cache
def get_embedding_service() -> EmbeddingService:
    settings: Settings = get_settings()
    return EmbeddingService(settings=settings, provider=get_provider())
