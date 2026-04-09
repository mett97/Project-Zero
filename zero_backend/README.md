# Conversational Commerce Backend Monorepo

Piattaforma backend multi-tenant per Shopify conversational commerce con:

- API REST in Rust (`Rocket.rs`)
- worker Rust per code Redis e orchestrazione asincrona
- Supabase Postgres + `pgvector` + Storage + Realtime
- Redis per cache, queue, retry e idempotency
- microservizi Python FastAPI per embeddings, semantic search, intent, recommendation e document processing
- integrazione Shopify OAuth + Admin API + Webhooks
- telemetria con tracing strutturato e Sentry

Il runtime attivo usa Supabase cloud come default. Il `docker-compose.yml` locale avvia Redis, backend API, worker e servizi Python; non crea un Postgres locale.

## Architettura generale

Componenti principali:

- `backend-api-rust`
  - espone le API pubbliche e interne
  - gestisce auth/access control, validazione, business logic, audit `ai_requests`
  - carica e salva su Supabase/Postgres
  - accoda job su Redis
- `backend-worker-rust`
  - consuma queue Redis
  - applica retry, backoff, dead letter, idempotency
  - processa webhook, sync catalog/customer, reindex e orchestrazione AI
- `services/*`
  - microservizi AI separati, chiamati solo via HTTP service-to-service
- Supabase
  - Postgres + `pgvector`
  - Storage per attachment
  - Realtime via `postgres_changes`, `presence`, `broadcast`
- Redis
  - caching
  - queue job
  - delayed retry
  - idempotency
  - OAuth state Shopify

Flusso ad alto livello:

1. Shopify, widget chat o dashboard operatore chiamano `backend-api-rust`.
2. L'API valida il tenant, scrive su Postgres e, quando serve, pubblica lavoro su Redis.
3. `backend-worker-rust` consuma il job, parla con Shopify o con i servizi Python AI e aggiorna il database.
4. Il frontend riceve aggiornamenti via Supabase Realtime, non via websocket custom del backend Rust.

## Struttura repo

Tree logico principale:

- `apps/backend-api-rust`
  - API Rocket, route, services, repositories, fairings
- `apps/backend-worker-rust`
  - runtime worker, dispatcher job, processor, retry/dead-letter
- `crates/shared-config`
  - configurazione typed via env
- `crates/shared-db`
  - bootstrap SQLx
- `crates/shared-redis`
  - wrapper Redis comune
- `crates/shared-domain`
  - entity e model condivisi
- `crates/shared-shopify`
  - helper OAuth, HMAC, client Admin API
- `crates/shared-ai-clients`
  - client Rust robusti per i servizi Python
- `services/embeddings-service`
- `services/semantic-search-service`
- `services/intent-service`
- `services/recommendation-service`
- `services/document-processing-service`
- `migrations`
  - schema Postgres/Supabase
- `docs`
  - handoff tecnico, architettura, RLS, realtime, jobs, AI contracts
- `infra/fixtures/local_seed.sql`
  - fixture minima idempotente per sviluppo locale

Nota:

- La cartella `ai_service/` a root e' legacy bootstrap e non fa parte dello stack attivo descritto qui. Lo stack corrente usa esclusivamente `services/*`.

## Prerequisiti

- Rust stable toolchain
- Python 3.12
- Docker + Docker Compose
- `psql` disponibile localmente per applicare migration e seed
- progetto Supabase
- app Shopify Partner configurabile

## Setup locale rapido

Bootstrap consigliato:

```bash
cp .env.example .env
make bootstrap
```

Workflow minimo:

```bash
make migrate
make seed
make up-build
```

Servizi esposti in locale:

- API Rust: `http://localhost:8000`
- embeddings-service: `http://localhost:8101`
- semantic-search-service: `http://localhost:8102`
- intent-service: `http://localhost:8103`
- recommendation-service: `http://localhost:8104`
- document-processing-service: `http://localhost:8105`
- Redis: `redis://localhost:6379/0`

## Makefile

Comandi principali:

- `make help`
- `make bootstrap`
- `make env`
- `make migrate`
- `make seed`
- `make up`
- `make up-build`
- `make down`
- `make logs`
- `make ps`
- `make api`
- `make worker`
- `make test-rust`
- `make test-python`
- `make python-compile`

## Variabili ambiente

Riferimento completo: [`.env.example`](/Users/alessio.ciccola/Downloads/zero_backend/.env.example)

### Core runtime

- `APP_ENV`
- `APP_LOG_LEVEL`
- `API_HOST`
- `API_PORT`

### Worker runtime

- `WORKER_QUEUE_NAMES`
- `WORKER_POLL_INTERVAL_MS`
- `WORKER_MAX_JOBS_PER_TICK`
- `WORKER_DELAYED_PROMOTION_BATCH_SIZE`
- `WORKER_RETRY_BASE_DELAY_MS`
- `WORKER_RETRY_MAX_DELAY_MS`
- `WORKER_IDEMPOTENCY_TTL_SECONDS`
- `WORKER_PROCESSING_LOCK_TTL_SECONDS`
- `WORKER_DEAD_LETTER_MAX_ENTRIES`

### Supabase

- `SUPABASE_DB_URL`
- `SUPABASE_DB_MAX_CONNECTIONS`
- `SUPABASE_PROJECT_URL`
- `SUPABASE_ANON_KEY`
- `SUPABASE_SERVICE_ROLE_KEY`
- `SUPABASE_STORAGE_BUCKET`
- `ATTACHMENT_MAX_SIZE_BYTES`
- `ATTACHMENT_ALLOWED_MIME_TYPES`
- `ATTACHMENT_SIGNED_URL_TTL_SECONDS`
- `SUPABASE_REALTIME_URL`
- `SUPABASE_REALTIME_API_KEY`
- `SUPABASE_REALTIME_ENABLED`

### Redis

- `REDIS_URL`

### Shopify

- `SHOPIFY_API_KEY`
- `SHOPIFY_API_SECRET`
- `SHOPIFY_SCOPES`
- `SHOPIFY_APP_BASE_URL`
- `SHOPIFY_THEME_EMBED_HANDLE`
- `SHOPIFY_THEME_EXTENSION_ID`
- `SHOPIFY_ADMIN_API_VERSION`
- `SHOPIFY_AUTH_STATE_TTL_SECONDS`
- `SHOPIFY_WEBHOOK_QUEUE_NAME`
- `SHOPIFY_SYNC_QUEUE_NAME`
- `SHOPIFY_WEBHOOK_BASE_URL`
- `SHOPIFY_ACCESS_TOKEN_ENCRYPTION_KEY_BASE64`
- `SHOPIFY_POST_INSTALL_REDIRECT_PATH`
- `SHOPIFY_ADMIN_RETRY_MAX_ATTEMPTS`
- `SHOPIFY_ADMIN_RETRY_BASE_DELAY_MS`
- `SHOPIFY_ADMIN_REQUEST_TIMEOUT_MS`

### AI service-to-service

- `INTERNAL_AI_AUTH_TOKEN`
- `EMBEDDINGS_SERVICE_URL`
- `SEMANTIC_SEARCH_SERVICE_URL`
- `INTENT_SERVICE_URL`
- `RECOMMENDATION_SERVICE_URL`
- `DOCUMENT_PROCESSING_SERVICE_URL`

### Sentry

- `SENTRY_DSN`

## Setup Supabase

Checklist minima:

1. Crea un progetto Supabase.
2. Recupera:
   - `SUPABASE_DB_URL`
   - `SUPABASE_PROJECT_URL`
   - `SUPABASE_ANON_KEY`
   - `SUPABASE_SERVICE_ROLE_KEY`
3. Crea il bucket Storage configurato in `SUPABASE_STORAGE_BUCKET`.
4. Applica le migration SQL.
5. Verifica che la publication `supabase_realtime` includa:
   - `conversations`
   - `messages`
   - `attachments`
   - `ai_requests`
   - `realtime_events`

Migration complete:

```bash
psql "$SUPABASE_DB_URL" -v ON_ERROR_STOP=1 \
  -f migrations/0001_init.sql \
  -f migrations/0002_conversational_commerce_schema.sql \
  -f migrations/0003_supabase_rls_realtime.sql \
  -f migrations/0004_catalog_customer_sync.sql \
  -f migrations/0005_ai_requests_error_message.sql
```

Fixture locale opzionale:

```bash
psql "$SUPABASE_DB_URL" -v ON_ERROR_STOP=1 \
  -f infra/fixtures/local_seed.sql
```

Nota:

- Il seed usa un token Shopify placeholder solo per rendere leggibili dati e relazioni locali. Non abilita sync reali da Shopify finché non installi davvero l'app e non salvi un token cifrato valido.

## Setup Supabase Realtime

Canali convenzionali:

- `shop:{shop_id}:conversations`
- `conversation:{conversation_id}`
- `conversation:{conversation_id}:presence`

Uso previsto:

- `postgres_changes`
  - `conversations`
  - `messages`
  - `attachments`
  - `ai_requests`
  - `realtime_events`
- `presence`
  - presenza operatore/widget
- `broadcast`
  - typing indicator o eventi effimeri non persistiti

Esempio subscription dashboard:

```javascript
const channel = supabase
  .channel(`shop:${shopId}:conversations`)
  .on(
    "postgres_changes",
    {
      event: "*",
      schema: "public",
      table: "conversations",
      filter: `shop_id=eq.${shopId}`,
    },
    (payload) => console.log(payload),
  )
  .subscribe();
```

Esempio payload `postgres_changes` per un messaggio:

```json
{
  "schema": "public",
  "table": "messages",
  "eventType": "INSERT",
  "new": {
    "id": "3c5fd001-ef64-4dfe-8fdf-f3a9d1a4b75b",
    "shop_id": "3c43fbe8-0fc2-4fbb-9d7b-28e55d0ca4d6",
    "conversation_id": "b7f1fcb0-f82a-4da4-83f2-df3bdc54b3d4",
    "sender_type": "operator",
    "message_type": "text",
    "body_text": "Ti consiglio il numero 42."
  }
}
```

Esempio payload `broadcast` typing:

```json
{
  "event": "typing",
  "payload": {
    "conversation_id": "b7f1fcb0-f82a-4da4-83f2-df3bdc54b3d4",
    "shop_id": "3c43fbe8-0fc2-4fbb-9d7b-28e55d0ca4d6",
    "actor_type": "operator",
    "operator_id": "9c1d0f60-f07d-4fa4-a2db-b19f6eb71009",
    "is_typing": true,
    "expires_at": "2026-03-10T10:23:10Z"
  }
}
```

## Setup Redis

Per sviluppo locale:

- `docker compose` avvia Redis `7.4-alpine`
- DSN standard: `redis://redis:6379/0` dentro Compose, `redis://localhost:6379/0` da host

Usi principali:

- queue job
- delayed retry
- dead letter queue
- cache catalog/shop
- OAuth state Shopify
- idempotency e processing lock del worker

## Security hardening

Hardening applicato nello stack:

- rate limiting Redis-backed sugli endpoint sensibili:
  - auth Shopify
  - webhook receiver
  - AI endpoints
  - write chat
  - sync manuali
- CORS configurabile via env con allowlist origin, headers, methods, credentials e max-age
- request size limits Rocket configurabili per:
  - JSON
  - form
  - string payload
  - multipart/form-data
  - file upload
- logging secret-safe:
  - nessun token Shopify o bearer AI nei log applicativi
  - payload sensibili ridotti ai soli metadata necessari per audit/debug
- access control multi-tenant:
  - operatori vincolati a `shop_id`
  - widget vincolati a `shop_id + widget_session_token`
  - RLS Supabase come ulteriore boundary di lettura

Env principali di hardening:

- `CORS_ALLOWED_ORIGINS`
- `CORS_ALLOW_CREDENTIALS`
- `CORS_ALLOWED_METHODS`
- `CORS_ALLOWED_HEADERS`
- `CORS_EXPOSED_HEADERS`
- `CORS_MAX_AGE_SECONDS`
- `REQUEST_JSON_LIMIT_BYTES`
- `REQUEST_FORM_LIMIT_BYTES`
- `REQUEST_STRING_LIMIT_BYTES`
- `REQUEST_DATA_FORM_LIMIT_BYTES`
- `REQUEST_FILE_LIMIT_BYTES`
- `RATE_LIMIT_AUTH_WINDOW_SECONDS`
- `RATE_LIMIT_AUTH_MAX_REQUESTS`
- `RATE_LIMIT_WEBHOOK_WINDOW_SECONDS`
- `RATE_LIMIT_WEBHOOK_MAX_REQUESTS`
- `RATE_LIMIT_AI_WINDOW_SECONDS`
- `RATE_LIMIT_AI_MAX_REQUESTS`
- `RATE_LIMIT_CHAT_WRITE_WINDOW_SECONDS`
- `RATE_LIMIT_CHAT_WRITE_MAX_REQUESTS`
- `RATE_LIMIT_SYNC_WINDOW_SECONDS`
- `RATE_LIMIT_SYNC_MAX_REQUESTS`

## Setup Shopify app

Configura l'app Shopify con:

- App URL:
  - `SHOPIFY_APP_BASE_URL`
- Allowed redirection URL:
  - `{SHOPIFY_APP_BASE_URL}/auth/shopify/callback`
- Theme app embed handle:
  - `SHOPIFY_THEME_EMBED_HANDLE`
- Theme app extension id opzionale:
  - `SHOPIFY_THEME_EXTENSION_ID`
- Admin API version:
  - `SHOPIFY_ADMIN_API_VERSION`
- Scopes:
  - `SHOPIFY_SCOPES`

Webhook registrati automaticamente:

- `app/uninstalled`
- `products/create`
- `products/update`
- `products/delete`
- `customers/create`
- `customers/update`

Install URL pubblico:

```bash
GET {SHOPIFY_APP_BASE_URL}/auth/shopify/install?shop={shop}.myshopify.com
```

Per generare una chiave valida per `SHOPIFY_ACCESS_TOKEN_ENCRYPTION_KEY_BASE64`:

```bash
python3 - <<'PY'
import base64, secrets
print(base64.b64encode(secrets.token_bytes(32)).decode())
PY
```

## Setup Sentry

Tutti i servizi supportano `SENTRY_DSN`.

Comportamento:

- tagging con `environment`
- tagging con `release`
- propagazione `request_id` o `job_id` nel contesto di errore
- capture warning/error nei client AI e nel worker

Per disabilitare Sentry in locale:

- lascia `SENTRY_DSN` vuoto

## Correlation ID e tracing

API e worker propagano metadati di correlazione per troubleshooting:

- `x-request-id`
- `correlation_id`
- `job_id`
- `idempotency_key`

Effetti pratici:

- l'API ritorna `x-request-id` in response
- i job Redis mantengono `request_id` e `correlation_id`
- tracing e Sentry taggano richieste e job con gli stessi identificatori

## Avvio backend API

```bash
cargo run -p backend-api-rust
```

Health:

- `GET http://localhost:8000/health/live`
- `GET http://localhost:8000/health/ready`

## Avvio worker

```bash
cargo run -p backend-worker-rust
```

Queue principali:

- `shopify-webhooks`
- `shopify-sync`
- `document-processing`
- `ai-refresh`

Queue tecniche:

- `queue:{queue_name}:delayed`
- `queue:{queue_name}:dead-letter`

## Avvio servizi Python

Con Docker:

```bash
docker compose up --build
```

Per lavorare in dev mode con Shopify CLI e theme app extension non ancora deployata:

```bash
npm run dev:linked
```

Questo workflow:

- avvia in Docker solo Redis, worker e servizi AI di supporto
- ferma automaticamente `backend-api` Docker se era attivo, per evitare conflitti con la porta del web process Shopify CLI
- lascia il processo web a `shopify app dev`
- consente ad app embedded e theme app extension di girare insieme in dev

Comandi utili:

- `npm run dev:support`
- `npm run dev:linked`
- `npm run dev:support:down`

Bootstrap automatico embedded chat nel servizio `backend-api`:

- default locale `SHOPIFY_APP_BASE_URL=http://localhost:8000` se non fornito
- `SHOPIFY_AUTO_ACTIVATE_THEME_EMBED=true` in Compose
- con quel flag attivo il container forza il redirect post-install verso:
  - `/auth/shopify/theme-editor/app-embed`
- se vuoi disattivarlo:
  - `SHOPIFY_AUTO_ACTIVATE_THEME_EMBED=false`
- log iniziali con i link utili:
  - attivazione post-install nel Customize: `http://localhost:8000/auth/shopify/theme-editor/app-embed?shop={shop}.myshopify.com`
  - embedded admin: `http://localhost:8000/app`
  - widget browser: `http://localhost:8000/widget/chat`
  - sorgente embed tema: `http://localhost:8000/widget/chat?embed=1`

Oppure singolarmente, esempio `intent-service`:

```bash
cd services/intent-service
python3.12 -m venv .venv
source .venv/bin/activate
pip install -r requirements.txt
uvicorn app.main:app --host 0.0.0.0 --port 8080
```

Health endpoints:

- embeddings: `GET http://localhost:8101/health/live`
- semantic search: `GET http://localhost:8102/health/live`
- intent: `GET http://localhost:8103/health/live`
- recommendation: `GET http://localhost:8104/health/live`
- document processing: `GET http://localhost:8105/health/live`

## Endpoint principali

### Chat

- `POST /conversations`
- `GET /conversations`
- `GET /conversations/:id`
- `PATCH /conversations/:id`
- `POST /conversations/:id/assign`
- `POST /conversations/:id/close`
- `POST /conversations/:id/reopen`
- `GET /conversations/:id/messages`
- `POST /conversations/:id/messages`
- `POST /conversations/:id/read`
- `POST /conversations/:id/typing`
- `POST /conversations/:id/messages/product-push`
- `POST /conversations/:id/messages/attachment`

### Catalog / customer

- `GET /products`
- `GET /products/search`
- `GET /products/:id`
- `POST /products/sync/full`
- `POST /products/sync/:product_reference`
- `POST /products/reindex/:id`
- `GET /customers`
- `GET /customers/:id`
- `POST /customers/sync/full`
- `POST /customers/sync/:customer_reference`

### AI pubbliche

- `GET /ai/conversations/:id/suggestions`
- `GET /ai/products/semantic-search`
- `GET /ai/conversations/:id/intent`
- `POST /ai/reindex/product/:id`

### Shopify

- `GET /auth/shopify/install`
- `GET /auth/shopify/callback`
- `POST /auth/shopify/webhooks/<topic>`

## Esempi request/response

### Create conversation

```http
POST /conversations
x-shop-id: 3c43fbe8-0fc2-4fbb-9d7b-28e55d0ca4d6
x-actor-type: widget
Content-Type: application/json

{
  "customer_id": "2f816ed9-2a18-49d4-90e5-f6d8d8e9f85f",
  "subject": "Need help with sizing",
  "conversation_payload": {
    "source": "storefront"
  }
}
```

```json
{
  "conversation": {
    "id": "b7f1fcb0-f82a-4da4-83f2-df3bdc54b3d4",
    "status": "waiting",
    "channel": "web_widget",
    "realtime": {
      "shop_conversations_channel": "shop:3c43fbe8-0fc2-4fbb-9d7b-28e55d0ca4d6:conversations",
      "conversation_channel": "conversation:b7f1fcb0-f82a-4da4-83f2-df3bdc54b3d4",
      "presence_channel": "conversation:b7f1fcb0-f82a-4da4-83f2-df3bdc54b3d4:presence",
      "typing_event": "typing"
    }
  },
  "widget_session_token": "7fbc23cbfcbc43188587d9fcf3293184"
}
```

### Product search

```http
GET /products/search?query=runner&collection_handle=sneakers&available=true&min_price=50&max_price=150&sort=relevance&limit=20
x-shop-id: 3c43fbe8-0fc2-4fbb-9d7b-28e55d0ca4d6
x-actor-type: operator
x-operator-id: 9c1d0f60-f07d-4fa4-a2db-b19f6eb71009
```

```json
{
  "items": [
    {
      "id": "8c5815d2-10d1-4eca-9e82-4d82b81d4c9d",
      "title": "Air Runner",
      "handle": "air-runner",
      "available_for_sale": true,
      "price_min_amount": 99.0,
      "currency_code": "EUR"
    }
  ],
  "next_cursor": "eyJ1cGRhdGVkX2F0IjoiMjAyNi0wMy0xMFQxMDowMDowMFoiLCJwcm9kdWN0X2lkIjoiLi4uIn0="
}
```

### AI suggestions

```http
GET /ai/conversations/b7f1fcb0-f82a-4da4-83f2-df3bdc54b3d4/suggestions
x-shop-id: 3c43fbe8-0fc2-4fbb-9d7b-28e55d0ca4d6
x-actor-type: operator
x-operator-id: 9c1d0f60-f07d-4fa4-a2db-b19f6eb71009
```

```json
{
  "ai_request_id": "25faef42-4bfb-44a1-b4b1-f0fe9759df6e",
  "result": {
    "primary_intent": "generic_product_discovery",
    "intent_confidence": 0.83,
    "query_text": "lightweight running shoes",
    "recommendations": [
      {
        "product_id": "8c5815d2-10d1-4eca-9e82-4d82b81d4c9d",
        "title": "Air Runner",
        "score": 0.91,
        "source": "semantic_search",
        "reasons": ["matched style", "available now"]
      }
    ]
  }
}
```

## Payload Rust -> Python

Contratti completi in [`docs/ai-services.md`](docs/ai-services.md).

Esempio Rust -> semantic-search-service:

```json
{
  "shop_id": "3c43fbe8-0fc2-4fbb-9d7b-28e55d0ca4d6",
  "query_text": "scarpe running leggere",
  "conversation_id": null,
  "message_id": null,
  "customer_id": null,
  "top_k": 10,
  "filters": {
    "category": "running",
    "collection_id": null,
    "collection_handle": "sneakers",
    "min_price": 50.0,
    "max_price": 150.0,
    "available": true,
    "tag": null,
    "sku": null,
    "title": null,
    "metafield_key": null,
    "metafield_value": null
  }
}
```

Esempio Rust -> recommendation-service:

```json
{
  "conversation_id": "b7f1fcb0-f82a-4da4-83f2-df3bdc54b3d4",
  "shop_id": "3c43fbe8-0fc2-4fbb-9d7b-28e55d0ca4d6",
  "customer_id": "2f816ed9-2a18-49d4-90e5-f6d8d8e9f85f",
  "messages": [
    {
      "sender_type": "customer",
      "message_type": "text",
      "body_text": "Cerco una scarpa leggera da regalare",
      "payload": {},
      "metadata": {},
      "sent_at": "2026-03-10T10:30:00Z"
    }
  ],
  "customer_context": {
    "id": "2f816ed9-2a18-49d4-90e5-f6d8d8e9f85f",
    "email": "customer@example.com",
    "first_name": "Anna",
    "last_name": "Rossi",
    "tags": ["vip"],
    "preferences": {}
  },
  "shop_context": {
    "id": "3c43fbe8-0fc2-4fbb-9d7b-28e55d0ca4d6",
    "shop_domain": "demo-shop.myshopify.com",
    "shop_name": "Demo Shop",
    "currency_code": "EUR",
    "locale": "it",
    "settings": {}
  },
  "candidate_products": [],
  "product_ids": [],
  "top_k": 3
}
```

## Multi-tenancy

Isolamento tenant:

- tutte le entity operative espongono `shop_id`
- FK composite evitano referenze cross-tenant
- cache e queue includono sempre `shop_id`
- frontend operatore usa claim `shop_id`
- widget usa `shop_id + widget_session_token` per la singola conversazione

## RLS

Strategia:

- `ENABLE ROW LEVEL SECURITY` sulle tabelle `public`
- policy `SELECT` per ruolo `authenticated`
- accesso client-side diretto consentito solo dove la query resta shop-scoped
- tutte le mutazioni sensibili restano server-side

## Cache

Chiavi principali:

- `cache:shop:id:{shop_id}`
- `cache:shop:domain:{shop_domain}`
- `cache:catalog:version:{shop_id}`
- `cache:product:detail:{shop_id}:{version}:{product_id}`
- `cache:product:search:{shop_id}:{version}:{hash}`

TTL:

- shop config: `300s`
- product detail: `300s`
- product search: `60s`

Invalidazione:

- sync catalogo
- sync singolo prodotto
- webhook `products/delete`

Strategia:

- bump di `cache:catalog:version:{shop_id}`
- nessuno `SCAN` distruttivo

## Jobs

Job types implementati:

- `full_catalog_sync`
- `incremental_product_sync`
- `customer_sync`
- `webhook_processing`
- `attachment_processing`
- `embedding_generation_request`
- `vector_reindex`
- `ai_suggestion_refresh`
- `cache_invalidation`
- `cleanup_job`

Caratteristiche:

- envelope con `job_id`, `request_id`, `correlation_id`, `idempotency_key`
- retry con exponential backoff
- delayed queue
- dead letter queue
- idempotency Redis
- processing lock Redis

## Test

Rust:

```bash
cargo test --workspace
```

Python:

```bash
python3 -m unittest discover -s services/intent-service/tests -p 'test_*.py'
```

Check sintassi Python:

```bash
PYTHONPYCACHEPREFIX=/tmp/python-pyc python3 -m compileall services
```

## Casi d'uso utili via curl

Semantic search:

```bash
curl -s \
  -H "x-shop-id: 3c43fbe8-0fc2-4fbb-9d7b-28e55d0ca4d6" \
  -H "x-actor-type: operator" \
  -H "x-operator-id: 9c1d0f60-f07d-4fa4-a2db-b19f6eb71009" \
  "http://localhost:8000/ai/products/semantic-search?query_text=runner&available=true&top_k=5"
```

Webhook verification smoke:

```bash
curl -i \
  -X POST \
  -H "x-shopify-hmac-sha256: invalid" \
  -H "x-shopify-shop-domain: demo-shop.myshopify.com" \
  -H "x-shopify-topic: products/update" \
  -d '{"id":"gid://shopify/Product/1"}' \
  http://localhost:8000/auth/shopify/webhooks/products/update
```

## Documentazione aggiuntiva

- [`docs/architecture.md`](/Users/alessio.ciccola/Downloads/zero_backend/docs/architecture.md)
- [`docs/database.md`](/Users/alessio.ciccola/Downloads/zero_backend/docs/database.md)
- [`docs/chat.md`](/Users/alessio.ciccola/Downloads/zero_backend/docs/chat.md)
- [`docs/shopify.md`](/Users/alessio.ciccola/Downloads/zero_backend/docs/shopify.md)
- [`docs/catalog-sync.md`](/Users/alessio.ciccola/Downloads/zero_backend/docs/catalog-sync.md)
- [`docs/worker.md`](/Users/alessio.ciccola/Downloads/zero_backend/docs/worker.md)
- [`docs/ai-services.md`](/Users/alessio.ciccola/Downloads/zero_backend/docs/ai-services.md)
