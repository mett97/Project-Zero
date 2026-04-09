from __future__ import annotations

import unittest

try:
    from pydantic import ValidationError
    from app.config import Settings
    from app.models import (
        ProductEmbeddingBatchRequest,
        ProductEmbeddingInput,
        QueryEmbeddingRequest,
    )
    from app.providers import LocalHashEmbeddingProvider
    from app.service import EmbeddingService
except ModuleNotFoundError as import_error:  # pragma: no cover - environment dependent
    ValidationError = None
    Settings = None
    ProductEmbeddingBatchRequest = None
    ProductEmbeddingInput = None
    QueryEmbeddingRequest = None
    LocalHashEmbeddingProvider = None
    EmbeddingService = None
    IMPORT_ERROR = import_error
else:
    IMPORT_ERROR = None


@unittest.skipIf(IMPORT_ERROR is not None, f"missing dependency: {IMPORT_ERROR}")
class EmbeddingServiceTests(unittest.TestCase):
    def setUp(self) -> None:
        settings = Settings(
            embedding_dimension=12,
            embedding_batch_limit=4,
            embedding_model_name="local-hash-test",
        )
        provider = LocalHashEmbeddingProvider(
            dimension=settings.embedding_dimension,
            default_model_name=settings.embedding_model_name,
        )
        self.service = EmbeddingService(settings=settings, provider=provider)

    def test_embed_products_builds_canonical_text_and_embeddings(self) -> None:
        response = self.service.embed_products(
            ProductEmbeddingBatchRequest(
                products=[
                    ProductEmbeddingInput(
                        product_id="p-1",
                        title="Air Runner",
                        vendor="Acme",
                        category="Running",
                        tags=["sport", "lightweight"],
                    )
                ]
            )
        )

        self.assertEqual(len(response.items), 1)
        self.assertEqual(response.items[0].product_id, "p-1")
        self.assertIn("title: Air Runner", response.items[0].canonical_text)
        self.assertEqual(len(response.items[0].embedding), 12)

    def test_embed_query_is_deterministic(self) -> None:
        first = self.service.embed_query(QueryEmbeddingRequest(query="need a gift"))
        second = self.service.embed_query(QueryEmbeddingRequest(query="need a gift"))

        self.assertEqual(first.embedding, second.embedding)

    def test_external_embedding_providers_are_rejected(self) -> None:
        with self.assertRaises(ValidationError):
            Settings(embedding_provider="openai")


if __name__ == "__main__":
    unittest.main()
