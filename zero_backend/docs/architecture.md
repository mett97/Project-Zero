# Architecture

## Obiettivo

Questo repository implementa il backend completo di una piattaforma multi-tenant di conversational commerce per Shopify con separazione netta tra:

- API pubbliche e business logic in Rust
- job processing e sync asincroni in Rust
- AI in microservizi Python indipendenti
- persistenza e realtime delegati a Supabase

## Componenti runtime

```mermaid
flowchart LR
    Shopify["Shopify Admin API + Webhooks"] --> API["backend-api-rust"]
    Widget["Widget Chat"] --> API
    Dashboard["Operator Dashboard"] --> API
    API --> PG["Supabase Postgres + pgvector"]
    API --> Storage["Supabase Storage"]
    API --> Redis["Redis"]
    API --> Realtime["Supabase Realtime"]
    API --> WorkerQueue["Redis Queues"]
    Worker["backend-worker-rust"] --> Redis
    Worker --> PG
    Worker --> Shopify
    Worker --> Embeddings["embeddings-service"]
    Worker --> Semantic["semantic-search-service"]
    Worker --> Intent["intent-service"]
    Worker --> Reco["recommendation-service"]
    Worker --> Docs["document-processing-service"]
    Dashboard -. "postgres_changes / presence / broadcast" .-> Realtime
    Widget -. "postgres_changes / presence / broadcast" .-> Realtime
```

## Boundary principali

### API Rust

Responsabilita':

- autenticazione e autorizzazione
- validazione input
- orchestration applicativa
- salvataggio audit e `ai_requests`
- access control multi-tenant
- enqueue di job su Redis

Non fa:

- websocket custom
- AI direttamente in-process
- business logic pesante nelle route

### Worker Rust

Responsabilita':

- consumo job Redis
- retry/backoff/dead-letter
- webhook processing
- Shopify catalog/customer sync
- attachment processing
- orchestration AI e reindex embeddings

### Servizi Python AI

Responsabilita':

- embeddings
- semantic search su `pgvector`
- intent analysis
- top-3 recommendations
- document extraction / normalization

Tutti i servizi sono raggiunti solo via HTTP interno con bearer token.

## Monorepo layout

Directory operative:

- `apps/backend-api-rust`
- `apps/backend-worker-rust`
- `crates/shared-*`
- `services/*`
- `migrations`
- `docs`
- `infra/fixtures`

Nota:

- `ai_service/` a root e' un residuo del bootstrap iniziale e non partecipa al runtime attuale.

## Dati e persistenza

Stack dati:

- Supabase Postgres
  - entita' core
  - webhook audit
  - `ai_requests`
  - `realtime_events`
- `pgvector`
  - `product_embeddings`
- Supabase Storage
  - attachment file
- Redis
  - cache
  - queue
  - OAuth state
  - idempotency

## Sicurezza e multi-tenancy

Isolamento:

- ogni tabella business usa `shop_id`
- FK composite `(shop_id, id)` per evitare leakage cross-tenant
- RLS attiva per letture client-side shop-scoped
- mutazioni sensibili sempre lato backend Rust

Attori supportati:

- operatore dashboard
  - header/claim `shop_id`
  - header/claim `operator_id`
- widget storefront
  - `shop_id`
  - `widget_session_token`
  - `customer_id` opzionale

## Realtime

Supabase Realtime e' l'unico canale realtime applicativo.

Uso:

- `postgres_changes`
  - `conversations`
  - `messages`
  - `attachments`
  - `ai_requests`
  - `realtime_events`
- `presence`
  - operator presence
  - widget presence
- `broadcast`
  - typing indicator

Canali:

- `shop:{shop_id}:conversations`
- `conversation:{conversation_id}`
- `conversation:{conversation_id}:presence`

## Cache

Redis caching attivo su:

- shop config
- product detail
- product search

Pattern:

- cache versioning per shop
- invalidazione tramite version bump
- nessuno scan Redis massivo

## Jobs

Job types:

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

Envelope comune:

- `job_id`
- `request_id`
- `correlation_id`
- `idempotency_key`
- `attempt`
- `max_attempts`
- `not_before`
- `timeout_ms`

## Flussi principali

### Shopify install

1. merchant apre `/auth/shopify/install`
2. API genera `state`, valida HMAC se presente, salva state su Redis
3. callback OAuth valida `state` + `hmac`
4. API cifra il token e persiste `shops`
5. API registra webhook Shopify

### Messaggio chat

1. widget/dashboard chiama API
2. API valida tenant/attore
3. API salva `messages` e aggiorna `conversations`
4. Supabase Realtime propaga il cambiamento
5. opzionalmente viene accodato lavoro asincrono

### Recommendation request

1. dashboard chiama `/ai/conversations/:id/suggestions`
2. API crea audit `ai_requests`
3. backend chiama `recommendation-service`
4. il servizio recommendation usa `intent-service` + `semantic-search-service`
5. la risposta torna all'API
6. audit `ai_requests` marcato `success` o `failed`

## Bootstrap locale

Sequenza consigliata:

1. `cp .env.example .env`
2. compilare le env Supabase/Shopify/Sentry
3. `make migrate`
4. `make seed`
5. `make up-build`

Dettagli operativi:

- bootstrap e comandi: [`README.md`](/Users/alessio.ciccola/Downloads/zero_backend/README.md)
- schema e RLS: [`docs/database.md`](/Users/alessio.ciccola/Downloads/zero_backend/docs/database.md)
- realtime chat: [`docs/chat.md`](/Users/alessio.ciccola/Downloads/zero_backend/docs/chat.md)
- catalog sync e cache: [`docs/catalog-sync.md`](/Users/alessio.ciccola/Downloads/zero_backend/docs/catalog-sync.md)
- worker lifecycle: [`docs/worker.md`](/Users/alessio.ciccola/Downloads/zero_backend/docs/worker.md)
- contratti AI: [`docs/ai-services.md`](/Users/alessio.ciccola/Downloads/zero_backend/docs/ai-services.md)
