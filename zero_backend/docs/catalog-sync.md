# Catalog Sync and Customer Sync

## Obiettivo

Questo step introduce:

- full sync catalogo da Shopify Admin GraphQL
- sync incrementale prodotto/cliente guidato da webhook
- ricerca prodotti avanzata con filtri, sorting e cursor pagination
- caching Redis reale per shop config, product detail e product search
- worker Rust che consuma le queue Redis e applica il sync

## Flusso di sync catalogo

### Full sync prodotti

1. `POST /products/sync/full` accoda `BackgroundJob::FullCatalogSync`
2. `backend-worker-rust` consuma il job dalla queue `shopify-sync`
3. il worker:
   - carica lo shop dal database
   - decripta `shops.access_token_encrypted`
   - pagina `products(first: 50, after: ...)` su Shopify Admin GraphQL
   - fa upsert di:
     - `products`
     - `product_variants`
     - `product_collections`
     - `product_collection_links`
   - archivia i prodotti non più presenti via `archived_at`
   - aggiorna `shops.last_catalog_sync_at`
   - incrementa `cache:catalog:version:{shop_id}`

### Sync incrementale prodotti

Trigger:

- `products/create`
- `products/update`
- `products/delete`
- `POST /products/sync/<product_reference>`

Strategia:

- create/update:
  - risoluzione del reference a GID Shopify
  - fetch singolo prodotto via GraphQL
  - upsert idempotente
- delete:
  - estrazione `id` o `admin_graphql_api_id` dal webhook payload
  - soft delete via `archived_at`

## Flusso di sync customer

### Full sync clienti

1. `POST /customers/sync/full` accoda `BackgroundJob::CustomerSync { customer_reference: None }`
2. il worker pagina `customers(first: 100, after: ...)`
3. per ogni customer salva:
   - `email`
   - `first_name`
   - `last_name`
   - `phone`
   - `tags`
   - `order_count`
   - `total_spent_amount`
   - `total_spent_currency_code`
   - `default_address`
   - `customer_payload`
   - `shopify_updated_at`
4. aggiorna `shops.last_customer_sync_at`

### Sync incrementale clienti

Trigger:

- `customers/create`
- `customers/update`
- `POST /customers/sync/<customer_reference>`

Strategia:

- risolve UUID interno, GID Shopify o numeric ID
- fetch singolo customer via GraphQL
- upsert idempotente
- tenta il linking con `conversations` usando email/phone nel `conversation_payload`

## Mapping prodotto

Campi persistiti:

- prodotto:
  - `title`
  - `handle`
  - `body_html`
  - `vendor`
  - `product_type`
  - `category`
  - `status`
  - `available_for_sale`
  - `price_min_amount`
  - `price_max_amount`
  - `currency_code`
  - `image_url`
  - `online_store_url`
  - `tags`
  - `metafields`
  - `source_text`
  - `product_payload`
- variante:
  - `title`
  - `sku`
  - `barcode`
  - `option_values`
  - `price_amount`
  - `compare_at_amount`
  - `available_for_sale`
  - `inventory_quantity`
  - `image_url`
  - `metafields`
- collezione:
  - `title`
  - `handle`
  - `description_html`
  - `image_url`
  - `rules`
  - `metafields`

## Search strategy

Endpoint:

- `GET /products`
- `GET /products/search`

Filtri supportati:

- `query`
- `title`
- `sku`
- `category`
- `collection_id`
- `collection_handle`
- `min_price`
- `max_price`
- `available`
- `tag`
- `metafield_key`
- `metafield_value`

Sorting:

- `relevance`
- `newest`
- `price_asc`
- `price_desc`

Paginazione:

- cursor-based
- il backend ritorna `next_cursor`
- il cursor encoda:
  - `updated_at`
  - `price_min_amount`
  - `product_id`

## Cache strategy

### Chiavi

- shop config:
  - `cache:shop:id:{shop_id}`
  - `cache:shop:domain:{shop_domain}`
- catalog version:
  - `cache:catalog:version:{shop_id}`
- product detail:
  - `cache:product:detail:{shop_id}:{version}:{product_id}`
- product search:
  - `cache:product:search:{shop_id}:{version}:{hash}`

### TTL

- shop config: `300s`
- product detail: `300s`
- product search: `60s`

### Invalidazione

- full sync prodotto
- single product sync
- delete prodotto da webhook

tutte queste operazioni incrementano `cache:catalog:version:{shop_id}`.

Questo approccio:

- evita `SCAN`/delete massivi in Redis
- rende atomica l'invalidazione logica di detail e search
- mantiene semplici i lookup lato API

## Idempotency

### Prodotti

- `products`: `UNIQUE (shop_id, shopify_product_id)`
- `product_variants`: `UNIQUE (shop_id, shopify_variant_id)`
- `product_collections`: `UNIQUE (shop_id, shopify_collection_id)`
- `product_collection_links`: `UNIQUE (shop_id, product_id, collection_id)`

Il sync quindi è ripetibile senza duplicati.

### Clienti

- `customers`: `UNIQUE (shop_id, shopify_customer_id)`

### Webhook

- `webhook_events`: dedupe su `(shop_id, topic, webhook_id)`
- receiver rapido + enqueue async
- worker aggiorna `status` a:
  - `processing`
  - `processed`
  - `failed`

## Worker strategy

Queue consumate:

- `shopify-webhooks`
- `shopify-sync`

Dispatch:

- `webhook_processing`
- `full_catalog_sync`
- `incremental_product_sync`
- `vector_reindex`
- `customer_sync`
- `cache_invalidation`
- `cleanup_job`

## Esempi

Nota:

- per actor `operator`, l'header `x-operator-id` e' opzionale per invocare gli endpoint di sync e search
- quando presente, viene usato come metadato applicativo; non e' piu' richiesto dal guard di autenticazione

### Full sync prodotti

```http
POST /products/sync/full
x-shop-id: 3c43fbe8-0fc2-4fbb-9d7b-28e55d0ca4d6
x-actor-type: operator
x-operator-id: 9c1d0f60-f07d-4fa4-a2db-b19f6eb71009
```

Response:

```json
{
  "job_id": "88b03c84-5405-42fd-90a8-29c158444af4",
  "queue_name": "shopify-sync",
  "job_type": "full_catalog_sync",
  "correlation_id": "full-catalog-sync:3c43fbe8-0fc2-4fbb-9d7b-28e55d0ca4d6",
  "enqueued_at": "2026-03-10T13:00:00Z"
}
```

### Search prodotti

```http
GET /products/search?query=runner&available=true&tag=sport&sort=price_asc&limit=20
x-shop-id: 3c43fbe8-0fc2-4fbb-9d7b-28e55d0ca4d6
x-actor-type: operator
x-operator-id: 9c1d0f60-f07d-4fa4-a2db-b19f6eb71009
```

Response:

```json
{
  "items": [
    {
      "id": "8c5815d2-10d1-4eca-9e82-4d82b81d4c9d",
      "shop_id": "3c43fbe8-0fc2-4fbb-9d7b-28e55d0ca4d6",
      "shopify_product_id": "gid://shopify/Product/1001",
      "handle": "air-runner",
      "title": "Air Runner",
      "vendor": "Acme",
      "product_type": "Shoes",
      "category": "Running",
      "status": "active",
      "available_for_sale": true,
      "price_min_amount": 89.0,
      "price_max_amount": 99.0,
      "currency_code": "EUR",
      "image_url": "https://cdn.shopify.com/...",
      "online_store_url": "https://demo-shop.myshopify.com/products/air-runner",
      "tags": ["sport", "running"],
      "metafields": {
        "custom.material": {
          "value": "mesh"
        }
      },
      "archived_at": null,
      "created_at": "2026-03-10T12:40:00Z",
      "updated_at": "2026-03-10T12:55:00Z"
    }
  ],
  "next_cursor": "eyJ1cGRhdGVkX2F0IjoiMjAyNi0wMy0xMFQxMjo1NTowMFoiLCJwcmljZV9taW5fYW1vdW50Ijo4OS4wLCJwcm9kdWN0X2lkIjoiOGM1ODE1ZDItMTBkMS00ZWNhLTllODItNGQ4MmI4MWQ0YzlkIn0"
}
```

### Full sync clienti

```http
POST /customers/sync/full
x-shop-id: 3c43fbe8-0fc2-4fbb-9d7b-28e55d0ca4d6
x-actor-type: operator
x-operator-id: 9c1d0f60-f07d-4fa4-a2db-b19f6eb71009
```

Response:

```json
{
  "job_id": "d08e8e74-0f6f-4f3a-85dd-bad7b05a7f0e",
  "queue_name": "shopify-sync",
  "job_type": "customer_sync",
  "correlation_id": "customer-sync:3c43fbe8-0fc2-4fbb-9d7b-28e55d0ca4d6:full",
  "enqueued_at": "2026-03-10T13:05:00Z"
}
```
