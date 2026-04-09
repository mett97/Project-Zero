# AI Services

## Obiettivo

Questo step completa i cinque microservizi Python AI con contratti stabili e semplici da consumare dal backend Rust e dal worker.

Tutti i servizi condividono:

- FastAPI
- config typed via env
- Sentry init
- logging JSON strutturato
- auth interna bearer `Authorization: Bearer <INTERNAL_AI_AUTH_TOKEN>`
- endpoint health
- alias di compatibilita' per il worker Rust

## Embeddings service

Percorso: `services/embeddings-service`

Endpoint pubblici:

- `GET /health/live`
- `GET /health/ready`
- `POST /embed/products`
- `POST /embed/query`

Alias compatibilita':

- `POST /v1/embeddings/generate`

Responsabilita':

- costruzione testo canonico prodotto
- batch embedding per prodotti
- embedding query
- provider astratto via env

Provider iniziale:

- `EMBEDDING_PROVIDER=local-hash`
- vettore deterministico locale, utile per sviluppo e test

Nota:

- il default `EMBEDDING_DIMENSION=1536` e' allineato con `pgvector vector(1536)` del database

## Semantic search service

Percorso: `services/semantic-search-service`

Endpoint pubblici:

- `GET /health/live`
- `GET /health/ready`
- `POST /semantic-search/products`

Alias compatibilita':

- `POST /v1/search/semantic`

Responsabilita':

- query semantica su `product_embeddings`
- interrogazione pgvector su Supabase/Postgres
- filtri strutturati: category, collection, price, availability, tag, sku, title, metafield
- ranking base combinando similarita' vettoriale e segnali lessicali

Comportamento:

- se `query_text` manca, prova a derivarlo da `conversation_id`, `message_id`, `customer_id`
- usa `embeddings-service` per generare il vettore query

## Intent service

Percorso: `services/intent-service`

Endpoint pubblici:

- `GET /health/live`
- `GET /health/ready`
- `POST /intent/analyze`

Alias compatibilita':

- `POST /v1/intents/predict`

Intent supportati:

- `size_request`
- `material_question`
- `gift_search`
- `generic_product_discovery`
- `availability_question`
- `product_comparison`

Responsabilita':

- classificazione rule-based pulita ed estendibile
- estrazione segnali strutturati
- supporto sia input diretto (`message`, `messages`) sia contesto da DB (`shop_id`, `conversation_id`, `message_id`, `customer_id`)

## Recommendation service

Percorso: `services/recommendation-service`

Endpoint pubblici:

- `GET /health/live`
- `GET /health/ready`
- `POST /recommendations/conversation/{id}`

Alias compatibilita':

- `POST /v1/recommendations/top-3`

Responsabilita':

- carica ultimi messaggi conversazione e contesto customer/shop
- usa `intent-service` per l'intent
- usa `semantic-search-service` per i candidati
- esegue reranking leggero
- restituisce top 3 prodotti con explainability basilare

Output:

- `primary_intent`
- `intent_confidence`
- `query_text`
- `recommendations[]` con `score`, `source`, `reasons`, `matched_signals`

## Document processing service

Percorso: `services/document-processing-service`

Endpoint pubblici:

- `GET /health/live`
- `GET /health/ready`
- `POST /documents/extract`

Alias compatibilita':

- `POST /v1/attachments/process`

Responsabilita':

- estrazione testo da inline content o Supabase Storage
- supporto `text/plain`, `application/json`, `text/html`, `application/pdf`, immagini
- OCR opzionale
- normalizzazione testo

Comportamento:

- se il payload e' legacy, normalizza `attachment_id -> document_id` e `storage_path -> path`
- se OCR non e' disponibile su immagini, risponde con `status=partial` e warning coerente

## Contratti Rust <-> Python

Il worker Rust usa gli alias compatibili:

- `document-processing-service`: `POST /v1/attachments/process`
- `embeddings-service`: `POST /v1/embeddings/generate`
- `intent-service`: `POST /v1/intents/predict`
- `semantic-search-service`: `POST /v1/search/semantic`
- `recommendation-service`: `POST /v1/recommendations/top-3`

Le API pubbliche restano piu' descrittive e stabili per uso futuro diretto.

## Auth interna

Tutte le chiamate applicative tra backend/worker e servizi Python usano:

```http
Authorization: Bearer <INTERNAL_AI_AUTH_TOKEN>
```

## Stato integrazione

- `embeddings-service` e `semantic-search-service` sono integrati fra loro
- `recommendation-service` chiama davvero `intent-service` e `semantic-search-service`
- `document-processing-service` e' compatibile con il worker attachment processing
- `intent-service` puo' lavorare sia su testo esplicito sia su contesto derivato dal DB

## Payload Rust -> Python

Gli esempi sotto riflettono i payload realmente serializzati dal crate `shared-ai-clients`.

### embeddings-service

Path:

- pubblico: `POST /embed/products`
- alias worker: `POST /v1/embeddings/generate`

Esempio request batch:

```json
{
  "products": [
    {
      "product_id": "8c5815d2-10d1-4eca-9e82-4d82b81d4c9d",
      "shop_id": "3c43fbe8-0fc2-4fbb-9d7b-28e55d0ca4d6",
      "title": "Air Runner",
      "handle": "air-runner",
      "body_html": "<p>Scarpa running leggera.</p>",
      "vendor": "Demo Vendor",
      "product_type": "Shoes",
      "category": "running",
      "tags": ["runner", "lightweight"],
      "metafields": {
        "material": "mesh"
      },
      "variants": [
        {
          "id": "12e6ea67-195a-4c38-95c8-f62d09f5b509",
          "title": "42",
          "sku": "RUN-42",
          "available_for_sale": true,
          "price_amount": 99.0,
          "currency_code": "EUR",
          "metafields": {
            "size_system": "EU"
          }
        }
      ]
    }
  ],
  "model_name": "hash-v1"
}
```

### semantic-search-service

Path:

- pubblico: `POST /semantic-search/products`
- alias worker/backend: `POST /v1/search/semantic`

Esempio request:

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

### intent-service

Path:

- pubblico: `POST /intent/analyze`
- alias worker/backend: `POST /v1/intents/predict`

Esempio request:

```json
{
  "conversation_id": "b7f1fcb0-f82a-4da4-83f2-df3bdc54b3d4",
  "shop_id": "3c43fbe8-0fc2-4fbb-9d7b-28e55d0ca4d6",
  "customer_id": "2f816ed9-2a18-49d4-90e5-f6d8d8e9f85f",
  "message_id": null,
  "message": null,
  "messages": [
    {
      "sender_type": "customer",
      "message_type": "text",
      "body_text": "Cerco una scarpa leggera da regalare",
      "payload": {}
    }
  ],
  "locale": "it"
}
```

### recommendation-service

Path:

- pubblico: `POST /recommendations/conversation/{id}`
- alias worker/backend: `POST /v1/recommendations/top-3`

Esempio request:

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

### document-processing-service

Path:

- pubblico: `POST /documents/extract`
- alias worker/backend: `POST /v1/attachments/process`

Esempio request:

```json
{
  "document_id": "5a55785e-c97d-4955-b4c6-69025a6f9fa0",
  "source": {
    "source_type": "storage",
    "bucket": "chat-attachments",
    "path": "shops/3c43fbe8-0fc2-4fbb-9d7b-28e55d0ca4d6/conversations/b7f1fcb0-f82a-4da4-83f2-df3bdc54b3d4/messages/d84170d8-e617-4f5f-a787-50fa24a4b269/label.jpg",
    "file_name": "label.jpg",
    "mime_type": "image/jpeg",
    "local_file_path": null
  },
  "file_name": null,
  "mime_type": null,
  "text_content": null,
  "base64_content": null,
  "encoding": null,
  "bucket": null,
  "path": null,
  "local_file_path": null
}
```

## Response shape attesa lato Rust

Il backend Rust si aspetta:

- embeddings
  - vettore `embedding`
  - `model_name`
  - `dimension`
- semantic search
  - `query_text`
  - `items[]`
  - `top_k`
- intent
  - `primary_intent`
  - `confidence`
  - `ranked_intents`
  - `extracted_signals`
- recommendations
  - `primary_intent`
  - `intent_confidence`
  - `query_text`
  - `recommendations[]`
- document processing
  - `status`
  - `extracted_text`
  - `normalized_text`
  - `warnings[]`
  - `metadata`
