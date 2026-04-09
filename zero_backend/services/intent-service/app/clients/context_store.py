from __future__ import annotations

from typing import Protocol

import asyncpg

ATTACHMENT_CONTEXT_FETCH_LIMIT = 4
ATTACHMENT_CONTEXT_MAX_CHARS = 1600


class IntentContextStore(Protocol):
    async def ready(self) -> bool: ...

    async def load_context_text(
        self,
        *,
        shop_id: str | None,
        conversation_id: str | None,
        message_id: str | None,
        customer_id: str | None,
        message_limit: int,
    ) -> str: ...

    async def load_attachment_text(
        self,
        *,
        shop_id: str,
        conversation_id: str,
    ) -> str: ...


class AsyncpgIntentContextStore:
    def __init__(self, pool: asyncpg.Pool | None) -> None:
        self._pool = pool

    async def ready(self) -> bool:
        if self._pool is None:
            return False

        async with self._pool.acquire() as connection:
            await connection.fetchval("SELECT 1")
        return True

    async def load_context_text(
        self,
        *,
        shop_id: str | None,
        conversation_id: str | None,
        message_id: str | None,
        customer_id: str | None,
        message_limit: int,
    ) -> str:
        if self._pool is None or shop_id is None:
            return ""

        parts: list[str] = []

        async with self._pool.acquire() as connection:
            if message_id:
                row = await connection.fetchrow(
                    """
                    SELECT body_text
                    FROM public.messages
                    WHERE shop_id = $1::uuid
                      AND id = $2::uuid
                      AND deleted_at IS NULL
                    """,
                    shop_id,
                    message_id,
                )
                if row and row["body_text"]:
                    parts.append(row["body_text"])

            if not parts and conversation_id:
                rows = await connection.fetch(
                    """
                    SELECT body_text
                    FROM public.messages
                    WHERE shop_id = $1::uuid
                      AND conversation_id = $2::uuid
                      AND deleted_at IS NULL
                      AND body_text IS NOT NULL
                    ORDER BY sent_at DESC
                    LIMIT $3
                    """,
                    shop_id,
                    conversation_id,
                    message_limit,
                )
                parts.extend(
                    row["body_text"].strip()
                    for row in rows
                    if row["body_text"] and row["body_text"].strip()
                )

            if customer_id:
                row = await connection.fetchrow(
                    """
                    SELECT email, first_name, last_name, tags
                    FROM public.customers
                    WHERE shop_id = $1::uuid
                      AND id = $2::uuid
                    """,
                    shop_id,
                    customer_id,
                )
                if row is not None:
                    customer_parts = [row["email"], row["first_name"], row["last_name"]]
                    if row["tags"]:
                        customer_parts.append(", ".join(row["tags"]))
                    flattened = " ".join(value for value in customer_parts if value)
                    if flattened:
                        parts.append(flattened)

        return " ".join(parts).strip()

    async def load_attachment_text(
        self,
        *,
        shop_id: str,
        conversation_id: str,
    ) -> str:
        if self._pool is None:
            return ""

        async with self._pool.acquire() as connection:
            rows = await connection.fetch(
                """
                SELECT attachment_payload->'processing'->'response'->>'normalized_text' AS normalized_text
                FROM public.attachments
                WHERE shop_id = $1::uuid
                  AND conversation_id = $2::uuid
                  AND attachment_payload->'processing'->>'status' = 'completed'
                  AND attachment_payload->'processing'->'response'->>'normalized_text' IS NOT NULL
                ORDER BY created_at DESC
                LIMIT $3
                """,
                shop_id,
                conversation_id,
                ATTACHMENT_CONTEXT_FETCH_LIMIT,
            )

        segments: list[str] = []
        total = 0
        for row in rows:
            normalized = (row["normalized_text"] or "").strip()
            if not normalized:
                continue
            remaining = ATTACHMENT_CONTEXT_MAX_CHARS - total
            if remaining <= 0:
                break
            fragment = normalized[:remaining]
            segments.append(fragment)
            total += len(fragment)
            if total >= ATTACHMENT_CONTEXT_MAX_CHARS:
                break

        return " ".join(segments)
