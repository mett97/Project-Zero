# Database Design

## ERD testuale

- `shops`
  - 1:N `operators`
  - 1:N `customers`
  - 1:N `conversations`
  - 1:N `products`
  - 1:N `product_collections`
  - 1:N `webhook_events`
  - 1:N `ai_requests`
  - 1:N `realtime_events`
- `conversations`
  - N:1 `customers`
  - N:1 `operators` come `assigned_operator_id`
  - 1:N `messages`
- `messages`
  - N:1 `customers` opzionale
  - N:1 `operators` opzionale
  - 1:N `attachments`
- `products`
  - 1:N `product_variants`
  - N:N `product_collections` tramite `product_collection_links`
  - 1:1 `product_embeddings`

## Tabelle principali

- `shops`: installazione Shopify, token cifrato, scope, stato shop, payload installazione e sync timestamps.
- `operators`: utenti del dashboard operatore collegati a `supabase_user_id`.
- `customers`: record cliente sincronizzati da Shopify con `order_count`, `total_spent_amount`, `total_spent_currency_code` e `shopify_updated_at`.
- `conversations`: stato della chat, assegnazione, unread counters e preview ultimo messaggio.
- `messages`: messaggi della chat con `sender_type`, `message_type`, testo e `payload`.
- `attachments`: metadati file per Supabase Storage.
- `products`: snapshot prodotto Shopify con campi di ricerca, `source_text`, `search_document` e archivazione soft tramite `archived_at`.
- `product_variants`: varianti, prezzi, availability e inventario.
- `product_collections`: collezioni Shopify.
- `product_collection_links`: join table prodotto-collezione.
- `product_embeddings`: `source_text` e vettore `vector(1536)` per semantic search.
- `webhook_events`: deduplica e audit dei webhook Shopify.
- `ai_requests`: audit applicativo per chiamate ai microservizi AI con payload input/output, `status`, `latency_ms` ed `error_message`.
- `realtime_events`: audit/debug dei payload realtime normalizzati.

## Strategia multi-tenant

- Ogni tabella tenant-scoped usa `shop_id`.
- Le foreign key composite `(shop_id, id)` evitano referenze cross-tenant tra conversazioni, messaggi, clienti, operatori e catalogo.
- Le policy leggono `shop_id` e `operator_id` dal JWT o dal contesto SQL:
  - `request.jwt.claims`
  - `app.current_shop_id`
  - `app.current_operator_id`
- Il backend Rust continua a usare credenziali server-side e puo' anche impostare `SET LOCAL app.current_shop_id = '<uuid>'` quando vuole eseguire query tenant-scoped esplicite.

## Strategia RLS

Base implementata:

- `ENABLE ROW LEVEL SECURITY` su tutte le tabelle nel `public` schema usate dal prodotto.
- Policy `FOR SELECT TO authenticated` su tabelle operatore e realtime.
- Nessuna policy write dal client in questo step.

Approccio frontend:

- Dashboard operatore:
  - usa JWT firmato dal backend Rust con claim `shop_id`, `operator_id` e ruolo `authenticated`
  - puo' leggere direttamente da Supabase per list/detail/realtime senza leakage cross-tenant
- Widget customer:
  - in questo step passa dal backend Rust
  - un eventuale accesso diretto futuro richiedera' JWT customer-scoped con claim conversazione o customer dedicati

## Strategia realtime

Tabelle aggiunte a `supabase_realtime`:

- `conversations`
- `messages`
- `attachments`
- `ai_requests`
- `realtime_events`

### Postgres Changes

Uso previsto:

- Channel `shop:{shop_id}:conversations`
  - tabella `conversations`
  - eventi `INSERT`, `UPDATE`
- Channel `conversation:{conversation_id}`
  - tabella `messages`
  - tabella `attachments`
  - opzionalmente `ai_requests` se la UI mostra stato suggerimenti AI legati alla chat

Filtri tipici:

- `shop_id=eq.<shop_id>`
- `conversation_id=eq.<conversation_id>`

### Presence / Broadcast

Uso previsto, non persistito:

- Channel `conversation:{conversation_id}:presence`
  - presenza operatori online
  - typing indicator customer/operator

Questi eventi non passano da tabelle SQL; usano Supabase Realtime `presence` e `broadcast`.

### Audit / debug

La funzione `app.capture_realtime_event()` normalizza i trigger di:

- `conversations`
- `messages`
- `attachments`
- `ai_requests`

e inserisce un record in `realtime_events` con:

- tabella origine
- operazione `INSERT|UPDATE|DELETE`
- `primary_channel`
- `secondary_channel`
- payload normalizzato

## Note sugli indici

- Dashboard conversazioni:
  - `idx_conversations_shop_status_last_message`
  - `idx_conversations_shop_assigned_status`
  - `idx_conversations_shop_unread_operator`
- Timeline messaggi:
  - `idx_messages_shop_conversation_sent_at`
  - `idx_attachments_shop_conversation_created_at`
- Product search:
  - `idx_products_shop_availability_price`
  - `idx_products_tags`
  - `idx_products_metafields`
  - `idx_products_search_document`
- Vector search:
  - `idx_product_embeddings_embedding_cosine`
  - `idx_product_embeddings_shop`
- Webhook dedup:
  - `idx_webhook_events_dedup`

## Applicazione migrations

Esegui in ordine:

```bash
psql "$SUPABASE_DB_URL" -v ON_ERROR_STOP=1 \
  -f migrations/0001_init.sql \
  -f migrations/0002_conversational_commerce_schema.sql \
  -f migrations/0003_supabase_rls_realtime.sql \
  -f migrations/0004_catalog_customer_sync.sql \
  -f migrations/0005_ai_requests_error_message.sql
```

Se il catalogo cresce molto, dopo bulk sync embeddings conviene eseguire anche:

```sql
ANALYZE public.product_embeddings;
```
