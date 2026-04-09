from __future__ import annotations

import httpx


class EmbeddingsClient:
    def __init__(self, base_url: str, token: str | None, timeout_seconds: float) -> None:
        headers = {}
        if token:
            headers["Authorization"] = f"Bearer {token}"
        self._client = httpx.AsyncClient(
            base_url=base_url.rstrip("/"),
            headers=headers,
            timeout=timeout_seconds,
        )

    async def embed_query(self, query_text: str) -> list[float]:
        response = await self._client.post(
            "/embed/query",
            json={"query": query_text},
        )
        response.raise_for_status()
        payload = response.json()
        return payload["embedding"]

    async def readiness(self) -> None:
        response = await self._client.get("/health/ready")
        response.raise_for_status()

    async def close(self) -> None:
        await self._client.aclose()
