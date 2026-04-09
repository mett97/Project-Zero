from __future__ import annotations

from abc import ABC, abstractmethod
import hashlib
import math
import re

from app.config import Settings

TOKEN_RE = re.compile(r"[a-zA-Z0-9_]+")


class EmbeddingProviderError(RuntimeError):
    pass


class EmbeddingProvider(ABC):
    @property
    @abstractmethod
    def provider_name(self) -> str:
        raise NotImplementedError

    @property
    @abstractmethod
    def default_model_name(self) -> str:
        raise NotImplementedError

    @abstractmethod
    def embed_text(self, text: str, model_name: str | None = None) -> list[float]:
        raise NotImplementedError


class LocalHashEmbeddingProvider(EmbeddingProvider):
    def __init__(self, dimension: int, default_model_name: str) -> None:
        if dimension <= 0:
            raise ValueError("embedding dimension must be positive")
        self._dimension = dimension
        self._default_model_name = default_model_name

    @property
    def provider_name(self) -> str:
        return "local-hash"

    @property
    def default_model_name(self) -> str:
        return self._default_model_name

    def embed_text(self, text: str, model_name: str | None = None) -> list[float]:
        vector = [0.0] * self._dimension
        normalized_text = text.strip()
        if not normalized_text:
            return vector

        tokens = TOKEN_RE.findall(normalized_text.lower())
        if not tokens:
            tokens = [normalized_text.lower()]

        for token in tokens:
            digest = hashlib.sha256(token.encode("utf-8")).digest()
            index = int.from_bytes(digest[:4], "big") % self._dimension
            sign = 1.0 if digest[4] % 2 == 0 else -1.0
            magnitude = 1.0 + (digest[5] / 255.0)
            vector[index] += sign * magnitude

        norm = math.sqrt(sum(component * component for component in vector))
        if norm == 0.0:
            return vector

        return [round(component / norm, 8) for component in vector]


def build_provider(settings: Settings) -> EmbeddingProvider:
    return LocalHashEmbeddingProvider(
        dimension=settings.embedding_dimension,
        default_model_name=settings.embedding_model_name,
    )
