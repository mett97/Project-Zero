from __future__ import annotations

from collections.abc import Sequence
from dataclasses import dataclass
import re
from typing import Protocol
from uuid import UUID

import asyncpg

ATTACHMENT_CONTEXT_FETCH_LIMIT = 4
ATTACHMENT_CONTEXT_MAX_CHARS = 1600
SEARCH_TOKEN_PATTERN = re.compile(r"[a-z0-9]+")
SEARCH_STOPWORDS = {
    "a",
    "an",
    "and",
    "added",
    "cart",
    "chat",
    "collection",
    "for",
    "page",
    "product",
    "products",
    "searched",
    "the",
    "to",
    "viewed",
    "visited",
    "website",
}

from app.models.recommendation import (
    ConversationContext,
    ConversationMessageInput,
    CustomerContext,
    ProductCandidate,
    SessionContext,
    ShopContext,
    coerce_json_object,
)


@dataclass(frozen=True)
class SessionProductLookup:
    by_shopify_product_id: dict[str, UUID]
    by_handle: dict[str, UUID]
    by_title: dict[str, UUID]


class RecommendationContextStore(Protocol):
    async def ready(self) -> bool: ...

    async def load_conversation_context(
        self,
        conversation_id: UUID,
        max_messages: int,
    ) -> ConversationContext | None: ...

    async def load_products_by_ids(
        self,
        shop_id: UUID,
        product_ids: Sequence[UUID],
    ) -> list[ProductCandidate]: ...

    async def search_products(
        self,
        shop_id: UUID,
        query: str,
        limit: int,
    ) -> list[ProductCandidate]: ...

    async def list_recent_products(
        self,
        shop_id: UUID,
        limit: int,
    ) -> list[ProductCandidate]: ...

    async def load_session_context(
        self,
        shop_id: UUID,
        session_token: str,
        max_events: int,
        customer_id: UUID | None = None,
    ) -> SessionContext | None: ...

    async def load_conversation_context_by_session_token(
        self,
        shop_id: UUID,
        session_token: str,
        max_messages: int,
    ) -> ConversationContext | None: ...


class AsyncpgRecommendationContextStore:
    def __init__(self, pool: asyncpg.Pool | None) -> None:
        self._pool = pool

    async def ready(self) -> bool:
        if self._pool is None:
            return False

        async with self._pool.acquire() as connection:
            await connection.fetchval("SELECT 1")
        return True

    async def load_conversation_context(
        self,
        conversation_id: UUID,
        max_messages: int,
    ) -> ConversationContext | None:
        if self._pool is None:
            return None

        async with self._pool.acquire() as connection:
            conversation = await connection.fetchrow(
                """
                SELECT id, shop_id, customer_id, subject, status::text AS status, conversation_payload
                FROM public.conversations
                WHERE id = $1
                """,
                conversation_id,
            )
            if conversation is None:
                return None

            return await self._hydrate_conversation_context(connection, conversation, max_messages)

    async def load_conversation_context_by_session_token(
        self,
        shop_id: UUID,
        session_token: str,
        max_messages: int,
    ) -> ConversationContext | None:
        if self._pool is None:
            return None

        async with self._pool.acquire() as connection:
            conversation = await connection.fetchrow(
                """
                SELECT id, shop_id, customer_id, subject, status::text AS status, conversation_payload
                FROM public.conversations
                WHERE shop_id = $1
                  AND conversation_payload ->> 'widget_session_token' = $2
                ORDER BY updated_at DESC, created_at DESC
                LIMIT 1
                """,
                shop_id,
                session_token,
            )
            if conversation is None:
                return None

            return await self._hydrate_conversation_context(connection, conversation, max_messages)

    async def _hydrate_conversation_context(
        self,
        connection: asyncpg.Connection,
        conversation: asyncpg.Record,
        max_messages: int,
    ) -> ConversationContext:
        messages = await connection.fetch(
            """
            SELECT sender_type::text AS sender_type, message_type::text AS message_type, body_text, payload, metadata, sent_at
            FROM public.messages
            WHERE conversation_id = $1
              AND shop_id = $2
              AND deleted_at IS NULL
            ORDER BY sent_at DESC
            LIMIT $3
            """,
            conversation["id"],
            conversation["shop_id"],
            max_messages,
        )
        ordered_messages = [
            ConversationMessageInput(
                sender_type=message["sender_type"],
                message_type=message["message_type"],
                body_text=message["body_text"],
                payload=self._coerce_json_object(message["payload"]),
                metadata=self._coerce_json_object(message["metadata"]),
                sent_at=message["sent_at"],
            )
            for message in reversed(messages)
        ]

        customer_context = None
        if conversation["customer_id"] is not None:
            customer = await connection.fetchrow(
                """
                SELECT id, email, first_name, last_name, tags, customer_payload
                FROM public.customers
                WHERE id = $1
                  AND shop_id = $2
                """,
                conversation["customer_id"],
                conversation["shop_id"],
            )
            if customer is not None:
                customer_context = CustomerContext(
                    id=customer["id"],
                    email=customer["email"],
                    first_name=customer["first_name"],
                    last_name=customer["last_name"],
                    tags=list(customer["tags"] or []),
                    preferences=self._coerce_json_object(customer["customer_payload"]),
                )

        shop = await connection.fetchrow(
            """
            SELECT id, shop_domain, shop_name, currency_code, locale, settings
            FROM public.shops
            WHERE id = $1
            """,
            conversation["shop_id"],
        )
        shop_context = ShopContext(
            id=shop["id"],
            shop_domain=shop["shop_domain"],
            shop_name=shop["shop_name"],
            currency_code=shop["currency_code"],
            locale=shop["locale"],
            settings=self._coerce_json_object(shop["settings"]),
        )

        attachment_text = await self._load_attachment_text(
            connection,
            conversation["shop_id"],
            conversation["id"],
        )
        if attachment_text:
            ordered_messages.append(
                ConversationMessageInput(
                    sender_type="system",
                    message_type="attachment",
                    body_text=attachment_text,
                )
            )

        return ConversationContext(
            conversation_id=conversation["id"],
            shop_id=conversation["shop_id"],
            customer_id=conversation["customer_id"],
            subject=conversation["subject"],
            status=conversation["status"],
            conversation_payload=self._coerce_json_object(conversation["conversation_payload"]),
            messages=ordered_messages,
            customer_context=customer_context,
            shop_context=shop_context,
        )

    async def load_session_context(
        self,
        shop_id: UUID,
        session_token: str,
        max_events: int,
        customer_id: UUID | None = None,
    ) -> SessionContext | None:
        if self._pool is None:
            return None

        async with self._pool.acquire() as connection:
            rows = await connection.fetch(
                """
                SELECT
                    customer_id,
                    product_id,
                    event_type,
                    page_url,
                    referrer_url,
                    search_query,
                    event_payload,
                    created_at
                FROM public.storefront_session_events
                WHERE shop_id = $1
                  AND widget_session_token = $2
                ORDER BY created_at DESC
                LIMIT $3
                """,
                shop_id,
                session_token,
                max_events,
            )
            if not rows:
                return None

            resolved_customer_id = customer_id
            if resolved_customer_id is None:
                for row in rows:
                    if row["customer_id"] is not None:
                        resolved_customer_id = row["customer_id"]
                        break

            customer_context = None
            if resolved_customer_id is not None:
                customer = await connection.fetchrow(
                    """
                    SELECT id, email, first_name, last_name, tags, customer_payload
                    FROM public.customers
                    WHERE id = $1
                      AND shop_id = $2
                    """,
                    resolved_customer_id,
                    shop_id,
                )
                if customer is not None:
                    customer_context = CustomerContext(
                        id=customer["id"],
                        email=customer["email"],
                        first_name=customer["first_name"],
                        last_name=customer["last_name"],
                        tags=list(customer["tags"] or []),
                        preferences=self._coerce_json_object(customer["customer_payload"]),
                    )

            shop = await connection.fetchrow(
                """
                SELECT id, shop_domain, shop_name, currency_code, locale, settings
                FROM public.shops
                WHERE id = $1
                """,
                shop_id,
            )
            if shop is None:
                return None

            shop_context = ShopContext(
                id=shop["id"],
                shop_domain=shop["shop_domain"],
                shop_name=shop["shop_name"],
                currency_code=shop["currency_code"],
                locale=shop["locale"],
                settings=self._coerce_json_object(shop["settings"]),
            )

            session_product_lookup = await self._load_session_product_lookup(
                connection,
                shop_id,
                rows,
            )
            ordered_rows = list(reversed(rows))
            messages: list[ConversationMessageInput] = []
            product_ids: list[UUID] = []
            seen_product_ids: set[UUID] = set()
            for row in ordered_rows:
                payload = self._coerce_json_object(row["event_payload"])
                event_type = str(row["event_type"] or "page_view")
                body_text = self._session_event_body_text(event_type, payload, row["search_query"])
                if body_text:
                    messages.append(
                        ConversationMessageInput(
                            sender_type="system",
                            message_type="system_event",
                            body_text=body_text,
                            payload=payload,
                            metadata={
                                "event_type": event_type,
                                "page_url": row["page_url"],
                                "referrer_url": row["referrer_url"],
                                "search_query": row["search_query"],
                            },
                            sent_at=row["created_at"],
                        )
                    )
                product_id = self._resolve_session_product_id(
                    row["product_id"],
                    payload,
                    session_product_lookup,
                )
                if product_id is not None and product_id not in seen_product_ids:
                    seen_product_ids.add(product_id)
                    product_ids.append(product_id)

            return SessionContext(
                shop_id=shop_id,
                session_token=session_token,
                customer_id=resolved_customer_id,
                messages=messages,
                product_ids=product_ids,
                customer_context=customer_context,
                shop_context=shop_context,
            )

    async def _load_session_product_lookup(
        self,
        connection: asyncpg.Connection,
        shop_id: UUID,
        rows: Sequence[asyncpg.Record],
    ) -> SessionProductLookup:
        shopify_product_ids: set[str] = set()
        handles: set[str] = set()
        titles: set[str] = set()

        for row in rows:
            if row["product_id"] is not None:
                continue
            payload = row["event_payload"] or {}
            shopify_product_id = self._normalized_lookup_value(payload.get("shopify_product_id"))
            if shopify_product_id:
                shopify_product_ids.add(shopify_product_id)
            handle = self._normalized_lookup_value(payload.get("product_handle"))
            if handle:
                handles.add(handle)
            title = self._normalized_lookup_value(payload.get("product_title"))
            if title:
                titles.add(title)

        if not shopify_product_ids and not handles and not titles:
            return SessionProductLookup({}, {}, {})

        rows = await connection.fetch(
            """
            SELECT id, shopify_product_id, handle, title
            FROM public.products
            WHERE shop_id = $1
              AND archived_at IS NULL
              AND (
                lower(shopify_product_id) = ANY($2::text[])
                OR lower(handle) = ANY($3::text[])
                OR lower(title) = ANY($4::text[])
              )
            """,
            shop_id,
            list(shopify_product_ids),
            list(handles),
            list(titles),
        )

        by_shopify_product_id: dict[str, UUID] = {}
        by_handle: dict[str, UUID] = {}
        by_title: dict[str, UUID] = {}
        for row in rows:
            product_id = row["id"]
            shopify_product_id = self._normalized_lookup_value(row["shopify_product_id"])
            if shopify_product_id:
                by_shopify_product_id[shopify_product_id] = product_id
            handle = self._normalized_lookup_value(row["handle"])
            if handle:
                by_handle[handle] = product_id
            title = self._normalized_lookup_value(row["title"])
            if title:
                by_title[title] = product_id

        return SessionProductLookup(by_shopify_product_id, by_handle, by_title)

    async def load_products_by_ids(
        self,
        shop_id: UUID,
        product_ids: Sequence[UUID],
    ) -> list[ProductCandidate]:
        if self._pool is None or not product_ids:
            return []

        async with self._pool.acquire() as connection:
            rows = await connection.fetch(
                """
                SELECT
                    p.id,
                    p.shopify_product_id,
                    p.handle,
                    p.title,
                    p.vendor,
                    p.product_type,
                    p.category,
                    p.available_for_sale,
                    p.price_min_amount::double precision AS price_min_amount,
                    p.price_max_amount::double precision AS price_max_amount,
                    p.currency_code,
                    p.image_url,
                    p.online_store_url,
                    p.tags,
                    p.metafields,
                    p.product_payload,
                    pv.shopify_variant_id AS primary_variant_id
                FROM public.products p
                LEFT JOIN LATERAL (
                    SELECT shopify_variant_id
                    FROM public.product_variants pv
                    WHERE pv.shop_id = p.shop_id
                      AND pv.product_id = p.id
                      AND pv.archived_at IS NULL
                    ORDER BY pv.available_for_sale DESC, pv.inventory_quantity DESC NULLS LAST, pv.price_amount ASC NULLS LAST
                    LIMIT 1
                ) pv ON TRUE
                WHERE p.shop_id = $1
                  AND p.archived_at IS NULL
                  AND p.id = ANY($2::uuid[])
                """,
                shop_id,
                list(product_ids),
            )
            return [self._row_to_product(row) for row in rows]

    async def search_products(
        self,
        shop_id: UUID,
        query: str,
        limit: int,
    ) -> list[ProductCandidate]:
        if self._pool is None or not query.strip():
            return []

        terms = self._keyword_terms(query)
        if not terms:
            return await self.list_recent_products(shop_id, limit)

        ts_query = " | ".join(terms)
        async with self._pool.acquire() as connection:
            rows = await connection.fetch(
                """
                SELECT
                    p.id,
                    p.shopify_product_id,
                    p.handle,
                    p.title,
                    p.vendor,
                    p.product_type,
                    p.category,
                    p.available_for_sale,
                    p.price_min_amount::double precision AS price_min_amount,
                    p.price_max_amount::double precision AS price_max_amount,
                    p.currency_code,
                    p.image_url,
                    p.online_store_url,
                    p.tags,
                    p.metafields,
                    p.product_payload,
                    pv.shopify_variant_id AS primary_variant_id,
                    (
                        CASE
                            WHEN $2 <> '' AND p.search_document @@ to_tsquery('simple', $2) THEN 1
                            ELSE 0
                        END
                        + COALESCE(
                            (
                                SELECT count(DISTINCT term)
                                FROM unnest($3::text[]) AS term
                                WHERE lower(
                                    coalesce(p.title, '') || ' ' ||
                                    coalesce(p.category, '') || ' ' ||
                                    coalesce(p.handle, '') || ' ' ||
                                    array_to_string(COALESCE(p.tags, ARRAY[]::text[]), ' ')
                                ) LIKE '%' || term || '%'
                            ),
                            0
                        )
                    )::double precision AS keyword_rank
                FROM public.products p
                LEFT JOIN LATERAL (
                    SELECT shopify_variant_id
                    FROM public.product_variants pv
                    WHERE pv.shop_id = p.shop_id
                      AND pv.product_id = p.id
                      AND pv.archived_at IS NULL
                    ORDER BY pv.available_for_sale DESC, pv.inventory_quantity DESC NULLS LAST, pv.price_amount ASC NULLS LAST
                    LIMIT 1
                ) pv ON TRUE
                WHERE p.shop_id = $1
                  AND p.archived_at IS NULL
                  AND (
                    ($2 <> '' AND p.search_document @@ to_tsquery('simple', $2))
                    OR EXISTS (
                        SELECT 1
                        FROM unnest($3::text[]) AS term
                        WHERE lower(
                            coalesce(p.title, '') || ' ' ||
                            coalesce(p.category, '') || ' ' ||
                            coalesce(p.handle, '') || ' ' ||
                            array_to_string(COALESCE(p.tags, ARRAY[]::text[]), ' ')
                        ) LIKE '%' || term || '%'
                    )
                  )
                ORDER BY keyword_rank DESC NULLS LAST, p.available_for_sale DESC, p.updated_at DESC
                LIMIT $4
                """,
                shop_id,
                ts_query,
                terms,
                limit,
            )
            results = []
            for row in rows:
                product = self._row_to_product(row)
                product.semantic_score = float(row["keyword_rank"] or 0.0)
                results.append(product)
            return results

    async def list_recent_products(
        self,
        shop_id: UUID,
        limit: int,
    ) -> list[ProductCandidate]:
        if self._pool is None or limit <= 0:
            return []

        async with self._pool.acquire() as connection:
            rows = await connection.fetch(
                """
                SELECT
                    p.id,
                    p.shopify_product_id,
                    p.handle,
                    p.title,
                    p.vendor,
                    p.product_type,
                    p.category,
                    p.available_for_sale,
                    p.price_min_amount::double precision AS price_min_amount,
                    p.price_max_amount::double precision AS price_max_amount,
                    p.currency_code,
                    p.image_url,
                    p.online_store_url,
                    p.tags,
                    p.metafields,
                    p.product_payload,
                    pv.shopify_variant_id AS primary_variant_id
                FROM public.products p
                LEFT JOIN LATERAL (
                    SELECT shopify_variant_id
                    FROM public.product_variants pv
                    WHERE pv.shop_id = p.shop_id
                      AND pv.product_id = p.id
                      AND pv.archived_at IS NULL
                    ORDER BY pv.available_for_sale DESC, pv.inventory_quantity DESC NULLS LAST, pv.price_amount ASC NULLS LAST
                    LIMIT 1
                ) pv ON TRUE
                WHERE p.shop_id = $1
                  AND p.archived_at IS NULL
                ORDER BY p.available_for_sale DESC, p.updated_at DESC
                LIMIT $2
                """,
                shop_id,
                limit,
            )
            return [self._row_to_product(row) for row in rows]

    @staticmethod
    def _coerce_json_object(value: object) -> dict:
        return coerce_json_object(value)

    @staticmethod
    def _row_to_product(row: asyncpg.Record) -> ProductCandidate:
        return ProductCandidate(
            id=row["id"],
            shopify_product_id=row["shopify_product_id"],
            handle=row["handle"],
            title=row["title"],
            vendor=row["vendor"],
            product_type=row["product_type"],
            category=row["category"],
            available_for_sale=row["available_for_sale"],
            price_min_amount=row["price_min_amount"],
            price_max_amount=row["price_max_amount"],
            currency_code=row["currency_code"],
            image_url=row["image_url"],
            online_store_url=row["online_store_url"],
            tags=list(row["tags"] or []),
            metafields=AsyncpgRecommendationContextStore._coerce_json_object(row["metafields"]),
            product_payload=AsyncpgRecommendationContextStore._coerce_json_object(row["product_payload"]),
            primary_variant_id=row["primary_variant_id"],
        )

    async def _load_attachment_text(
        self,
        connection: asyncpg.Connection,
        shop_id: UUID,
        conversation_id: UUID,
    ) -> str:
        rows = await connection.fetch(
            """
            SELECT attachment_payload->'processing'->'response'->>'normalized_text' AS normalized_text
            FROM public.attachments
            WHERE shop_id = $1
              AND conversation_id = $2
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

    @staticmethod
    def _session_event_body_text(
        event_type: str,
        payload: dict,
        search_query: str | None,
    ) -> str:
        product_title = str(payload.get("product_title") or "").strip()
        product_handle = str(payload.get("product_handle") or "").strip()
        page_type = str(payload.get("page_type") or "").strip()
        query = str(search_query or payload.get("search_query") or "").strip()

        if event_type == "product_view":
            return "viewed product " + " ".join(
                segment for segment in [product_title, product_handle] if segment
            )
        if event_type == "add_to_cart":
            return "added to cart " + " ".join(
                segment for segment in [product_title, product_handle] if segment
            )
        if event_type == "search" and query:
            return f"searched for {query}"
        if page_type == "collection":
            collection_title = str(payload.get("collection_title") or "").strip()
            return "visited collection " + " ".join(
                segment for segment in [collection_title, query] if segment
            )
        if page_type and page_type != "index":
            return f"visited {page_type} page"
        return query

    @staticmethod
    def _resolve_session_product_id(
        product_id: UUID | None,
        payload: dict,
        lookup: SessionProductLookup,
    ) -> UUID | None:
        if product_id is not None:
            return product_id

        shopify_product_id = AsyncpgRecommendationContextStore._normalized_lookup_value(
            payload.get("shopify_product_id")
        )
        if shopify_product_id and shopify_product_id in lookup.by_shopify_product_id:
            return lookup.by_shopify_product_id[shopify_product_id]

        handle = AsyncpgRecommendationContextStore._normalized_lookup_value(payload.get("product_handle"))
        if handle and handle in lookup.by_handle:
            return lookup.by_handle[handle]

        title = AsyncpgRecommendationContextStore._normalized_lookup_value(payload.get("product_title"))
        if title and title in lookup.by_title:
            return lookup.by_title[title]

        return None

    @staticmethod
    def _normalized_lookup_value(value: object) -> str:
        return str(value or "").strip().lower()

    @staticmethod
    def _keyword_terms(query: str) -> list[str]:
        terms: list[str] = []
        seen: set[str] = set()
        for token in SEARCH_TOKEN_PATTERN.findall(query.lower()):
            if len(token) < 3 or token in SEARCH_STOPWORDS or token in seen:
                continue
            seen.add(token)
            terms.append(token)
            if len(terms) >= 8:
                break
        return terms
