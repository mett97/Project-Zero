# Worker Runtime

## Obiettivo

Questo step introduce il worker Rust reale con:

- polling Redis su piu' queue
- dispatch per `job_type`
- retry con exponential backoff
- dead letter queue
- idempotency key e processing lock
- tracing e Sentry
- orchestrazione pronta per i microservizi AI Python

## Queue model

Queue attive:

- `shopify-webhooks`
- `shopify-sync`
- `document-processing`
- `ai-refresh`

Per ogni queue il worker usa anche:

- delayed queue:
  - `queue:{queue_name}:delayed`
- dead letter queue:
  - `queue:{queue_name}:dead-letter`

## Job types

- `webhook_processing`
- `full_catalog_sync`
- `incremental_product_sync`
- `customer_sync`
- `attachment_processing`
- `embedding_generation_request`
- `vector_reindex`
- `ai_suggestion_refresh`
- `cache_invalidation`
- `cleanup_job`

## Envelope e correlation

Ogni job e' serializzato come `BackgroundJobEnvelope` con:

- `job_id`
- `correlation_id`
- `request_id`
- `idempotency_key`
- `attempt`
- `max_attempts`
- `timeout_ms`
- `enqueued_at`
- `not_before`
- `payload`

Questo consente:

- tracing coerente tra API e worker
- retry senza perdere contesto
- dedupe idempotente su Redis

## Retry e dead letter

Strategia:

- il worker prova a consumare fino a `WORKER_MAX_JOBS_PER_TICK` per tick
- prima di ogni tick promuove i job scaduti dalle delayed queue
- per errori retryable:
  - incrementa `attempt`
  - calcola il backoff esponenziale
  - ripubblica il job nella delayed queue
- quando `attempt >= max_attempts`:
  - il job finisce nella dead letter queue della queue sorgente

Config:

- `WORKER_RETRY_BASE_DELAY_MS`
- `WORKER_RETRY_MAX_DELAY_MS`
- `WORKER_DELAYED_PROMOTION_BATCH_SIZE`
- `WORKER_DEAD_LETTER_MAX_ENTRIES`

## Idempotency

Chiavi Redis:

- job completati:
  - `worker:idempotency:done:{idempotency_key}`
- lock in processing:
  - `worker:idempotency:lock:{idempotency_key}`

Strategia:

- se la chiave `done` esiste, il job viene saltato
- se il lock non puo' essere acquisito, il job viene ripianificato senza incrementare il tentativo
- al completamento viene scritto il marker `done` con TTL

Config:

- `WORKER_IDEMPOTENCY_TTL_SECONDS`
- `WORKER_PROCESSING_LOCK_TTL_SECONDS`

## Telemetria

Ogni esecuzione usa span strutturati con:

- `queue_name`
- `job_id`
- `job_type`
- `attempt`
- `max_attempts`
- `correlation_id`
- `request_id`
- `idempotency_key`

Error handling:

- warning Sentry per errori retryable
- error Sentry per fatal/dead-letter
- nessun panic silenzioso
- loop principale resiliente: un tick fallito non ferma il processo

## Lifecycle webhook

1. Shopify chiama il receiver HTTP
2. l'API valida HMAC e salva `webhook_events`
3. l'API accoda `webhook_processing`
4. il worker:
   - carica `webhook_events`
   - marca `processing`
   - dispatcha per topic
5. per topic supportati:
   - `products/create|update` => enqueue `incremental_product_sync`
   - `products/delete` => archival immediato
   - `customers/create|update` => enqueue `customer_sync`
   - `app/uninstalled` => marca shop `uninstalled`
6. al termine:
   - `processed` oppure `failed`

## Lifecycle product reindex

1. `POST /products/reindex/:product_id` accoda `vector_reindex`
2. il worker carica i candidati embedding dal database
3. per ciascun candidato:
   - fa `touch_reindex`
   - accoda `embedding_generation_request`
4. il processor embedding:
   - chiama `embeddings-service`
   - fa upsert su `product_embeddings`
   - registra `ai_requests`

## Lifecycle AI request

1. un job `ai_suggestion_refresh` entra in queue
2. il worker chiama in sequenza:
   - `intent-service`
   - `semantic-search-service`
   - `recommendation-service`
3. per ogni chiamata:
   - misura latenza
   - serializza input/output
   - persiste `ai_requests`
4. se una chiamata fallisce:
   - il job diventa retryable o fatal in base al codice HTTP/errore
   - il worker applica backoff o dead letter

## Attachment processing

1. upload attachment via API
2. persistenza `messages` + `attachments`
3. enqueue `attachment_processing`
4. il worker chiama `document-processing-service`
5. il payload di `attachments.attachment_payload` viene arricchito con l'esito

## Contratti AI attesi

Endpoint attesi dal worker:

- `POST /v1/attachments/process`
- `POST /v1/embeddings/generate`
- `POST /v1/intents/predict`
- `POST /v1/search/semantic`
- `POST /v1/recommendations/top-3`

Stato attuale:

- i microservizi Python implementano ora tutti gli endpoint sopra
- ogni servizio espone anche gli endpoint pubblici di dominio, oltre agli alias compatibili con il worker
- dettagli dei contratti AI in `docs/ai-services.md`
