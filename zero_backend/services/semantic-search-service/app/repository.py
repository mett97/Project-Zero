from __future__ import annotations

from typing import Any

import asyncpg

ATTACHMENT_CONTEXT_FETCH_LIMIT = 4
ATTACHMENT_CONTEXT_MAX_CHARS = 1600

from app.models import SearchFilters
from app.ranking import SearchCandidate


class SemanticSearchRepository:
    def __init__(self, pool: asyncpg.Pool) -> None:
        self._pool = pool

    async def readiness(self) -> None:
        async with self._pool.acquire() as connection:
            await connection.execute("SELECT 1")

    async def load_query_context(
        self,
        shop_id: str,
        conversation_id: str | None,
        message_id: str | None,
        customer_id: str | None,
        message_limit: int,
    ) -> str:
        parts: list[str] = []

        async with self._pool.acquire() as connection:
            if message_id:
                row = await connection.fetchrow(
                    """
                    SELECT body_text
                    FROM public.messages
                    WHERE shop_id = $1::uuid
                      AND id = $2::uuid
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
                    SELECT
                        email,
                        first_name,
                        last_name,
                        tags
                    FROM public.customers
                    WHERE shop_id = $1::uuid
                      AND id = $2::uuid
                    """,
                    shop_id,
                    customer_id,
                )
                if row:
                    customer_parts = [
                        row["email"],
                        row["first_name"],
                        row["last_name"],
                    ]
                    if row["tags"]:
                        customer_parts.append(", ".join(row["tags"]))
                    flattened = " ".join(value for value in customer_parts if value)
                    if flattened:
                        parts.append(flattened)

            if conversation_id:
                attachment_context = await self._load_attachment_context_text(
                    connection,
                    shop_id,
                    conversation_id,
                )
                if attachment_context:
                    parts.append(attachment_context)

        return " ".join(parts).strip()

    async def _load_attachment_context_text(
        self,
        connection: asyncpg.Connection,
        shop_id: str,
        conversation_id: str,
    ) -> str:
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

    async def search_products(
        self,
        shop_id: str,
        embedding: list[float],
        filters: SearchFilters,
        candidate_limit: int,
    ) -> list[SearchCandidate]:
        vector_literal = _vector_literal(embedding)
        conditions = ["p.shop_id = $1::uuid", "p.archived_at IS NULL", "pe.embedding IS NOT NULL"]
        args: list[Any] = [shop_id, vector_literal]
        index = 3

        if filters.category:
            conditions.append(f"p.category = ${index}")
            args.append(filters.category)
            index += 1
        if filters.available is not None:
            conditions.append(f"p.available_for_sale = ${index}")
            args.append(filters.available)
            index += 1
        if filters.tag:
            conditions.append(f"${index} = ANY(p.tags)")
            args.append(filters.tag)
            index += 1
        if filters.title:
            conditions.append(f"p.title ILIKE ${index}")
            args.append(f"%{filters.title}%")
            index += 1
        if filters.min_price is not None:
            conditions.append(f"p.price_max_amount >= ${index}")
            args.append(filters.min_price)
            index += 1
        if filters.max_price is not None:
            conditions.append(f"p.price_min_amount <= ${index}")
            args.append(filters.max_price)
            index += 1
        if filters.collection_id:
            conditions.append(
                "EXISTS (SELECT 1 FROM public.product_collection_links pcl WHERE pcl.shop_id = p.shop_id AND pcl.product_id = p.id AND pcl.collection_id = "
                f"${index}::uuid)"
            )
            args.append(filters.collection_id)
            index += 1
        if filters.collection_handle:
            conditions.append(
                "EXISTS (SELECT 1 FROM public.product_collection_links pcl "
                "JOIN public.product_collections pc ON pc.id = pcl.collection_id AND pc.shop_id = pcl.shop_id "
                "WHERE pcl.shop_id = p.shop_id AND pcl.product_id = p.id AND pc.handle = "
                f"${index})"
            )
            args.append(filters.collection_handle)
            index += 1
        if filters.sku:
            conditions.append(
                "EXISTS (SELECT 1 FROM public.product_variants pv WHERE pv.shop_id = p.shop_id AND pv.product_id = p.id AND pv.sku = "
                f"${index})"
            )
            args.append(filters.sku)
            index += 1
        if filters.metafield_key and filters.metafield_value:
            conditions.append(
                f"COALESCE(p.metafields -> ${index} ->> 'value', p.metafields ->> ${index}) ILIKE ${index + 1}"
            )
            args.extend([filters.metafield_key, f"%{filters.metafield_value}%"])
            index += 2

        sql = f"""
            SELECT
                p.id::text AS product_id,
                p.shopify_product_id,
                p.title,
                p.handle,
                p.vendor,
                p.category,
                p.available_for_sale,
                p.price_min_amount::double precision AS price_min_amount,
                p.price_max_amount::double precision AS price_max_amount,
                p.currency_code,
                p.image_url,
                p.online_store_url,
                p.tags,
                (pe.embedding <=> $2::vector) AS distance
            FROM public.product_embeddings pe
            JOIN public.products p
              ON p.id = pe.product_id
             AND p.shop_id = pe.shop_id
            WHERE {' AND '.join(conditions)}
            ORDER BY distance ASC, p.updated_at DESC
            LIMIT {candidate_limit}
        """

        async with self._pool.acquire() as connection:
            rows = await connection.fetch(sql, *args)

        return [
            SearchCandidate(
                product_id=row["product_id"],
                shopify_product_id=row["shopify_product_id"],
                title=row["title"],
                handle=row["handle"],
                vendor=row["vendor"],
                category=row["category"],
                available_for_sale=row["available_for_sale"],
                price_min_amount=row["price_min_amount"],
                price_max_amount=row["price_max_amount"],
                currency_code=row["currency_code"],
                image_url=row["image_url"],
                online_store_url=row["online_store_url"],
                tags=row["tags"] or [],
                distance=float(row["distance"] or 1.0),
            )
            for row in rows
        ]


def _vector_literal(embedding: list[float]) -> str:
    return "[" + ",".join(f"{component:.8f}" for component in embedding) + "]"
