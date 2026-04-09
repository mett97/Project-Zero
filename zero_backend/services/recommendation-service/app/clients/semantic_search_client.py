from __future__ import annotations

import logging
from uuid import UUID

import httpx

from app.models.recommendation import SemanticSearchMatch

LOGGER = logging.getLogger(__name__)


class SemanticSearchClient:
    def __init__(self, http_client: httpx.AsyncClient | None, base_url: str | None) -> None:
        self._http_client = http_client
        self._base_url = base_url.rstrip("/") if base_url else None

    async def search(self, *, shop_id: UUID, query: str, limit: int) -> list[SemanticSearchMatch]:
        if self._http_client is None or self._base_url is None or not query.strip():
            return []

        candidate_paths = (
            "/v1/search/semantic",
            "/semantic-search/products",
        )
        payload = {"shop_id": str(shop_id), "query_text": query, "top_k": limit}

        for path in candidate_paths:
            try:
                response = await self._http_client.post(f"{self._base_url}{path}", json=payload)
                if response.status_code == 404:
                    continue
                response.raise_for_status()
                data = response.json()
                items = data.get("items") or data.get("results") or data.get("products") or []
                matches: list[SemanticSearchMatch] = []
                for item in items:
                    raw_product_id = item.get("product_id") or item.get("id")
                    if raw_product_id is None:
                        continue
                    try:
                        matches.append(
                            SemanticSearchMatch(
                                product_id=UUID(str(raw_product_id)),
                                score=float(
                                    item.get(
                                        "ranking_score",
                                        item.get(
                                            "similarity_score",
                                            item.get("score", 0.0),
                                        ),
                                    )
                                ),
                            )
                        )
                    except Exception:
                        continue
                return matches
            except Exception:
                LOGGER.exception("Semantic search request failed on %s", path)
                break

        return []
