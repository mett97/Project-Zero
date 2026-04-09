# Chat API

## Obiettivo

Questo step implementa il dominio chat lato `backend-api-rust` con:

- CRUD essenziale conversazioni
- messaggi testuali
- product push strutturato
- upload attachment via backend su Supabase Storage
- read receipts basilari
- typing event compatibile con Supabase Realtime
- access control rigoroso multi-tenant per operatori e widget

## Header di accesso

Tutte le route chat richiedono:

- `x-shop-id`
- `x-actor-type`

Per operatore:

- `x-actor-type: operator`
- `x-operator-id: <uuid>` opzionale

Nota:

- il backend non richiede piu' `x-operator-id` per autenticare le route operatore
- alcune operazioni che devono associare l'azione a un operatore specifico possono ancora usarlo o richiederne un equivalente nel payload

Per widget:

- `x-actor-type: widget`
- `x-widget-session-token: <opaque-token>`
- `x-customer-id: <uuid>` opzionale

Regole:

- l'operatore puo' accedere a tutte le conversazioni del proprio `shop_id`
- il widget puo' accedere solo alla conversazione del proprio `shop_id` con `widget_session_token` coerente
- se `customer_id` e' presente sia nell'header sia nella conversazione, devono combaciare

## Endpoint conversations

- `POST /conversations`
- `GET /conversations`
- `GET /conversations/<conversation_id>`
- `PATCH /conversations/<conversation_id>`
- `POST /conversations/<conversation_id>/assign`
- `POST /conversations/<conversation_id>/close`
- `POST /conversations/<conversation_id>/reopen`

### Create conversation

Request:

```http
POST /conversations
x-shop-id: 3c43fbe8-0fc2-4fbb-9d7b-28e55d0ca4d6
x-actor-type: widget
Content-Type: application/json

{
  "customer_id": "2f816ed9-2a18-49d4-90e5-f6d8d8e9f85f",
  "subject": "Need help with sizing",
  "conversation_payload": {
    "source": "storefront",
    "landing_page": "/products/air-runner"
  }
}
```

Response:

```json
{
  "conversation": {
    "id": "b7f1fcb0-f82a-4da4-83f2-df3bdc54b3d4",
    "shop_id": "3c43fbe8-0fc2-4fbb-9d7b-28e55d0ca4d6",
    "customer_id": "2f816ed9-2a18-49d4-90e5-f6d8d8e9f85f",
    "assigned_operator_id": null,
    "status": "waiting",
    "channel": "web_widget",
    "subject": "Need help with sizing",
    "last_message_preview": null,
    "unread_count_operator": 0,
    "unread_count_customer": 0,
    "last_message_at": "2026-03-10T10:15:00Z",
    "closed_at": null,
    "conversation_payload": {
      "source": "storefront",
      "landing_page": "/products/air-runner",
      "created_via": "api"
    },
    "realtime": {
      "shop_conversations_channel": "shop:3c43fbe8-0fc2-4fbb-9d7b-28e55d0ca4d6:conversations",
      "conversation_channel": "conversation:b7f1fcb0-f82a-4da4-83f2-df3bdc54b3d4",
      "presence_channel": "conversation:b7f1fcb0-f82a-4da4-83f2-df3bdc54b3d4:presence",
      "typing_event": "typing"
    },
    "created_at": "2026-03-10T10:15:00Z",
    "updated_at": "2026-03-10T10:15:00Z"
  },
  "widget_session_token": "7fbc23cbfcbc43188587d9fcf3293184"
}
```

Note:

- per actor `widget`, il backend forza `channel=web_widget`
- il backend genera o riusa solo il `widget_session_token` del contesto attore; non prende un token arbitrario dal body
- per actor `operator`, `priority` e `assigned_operator_id` possono essere valorizzati

### Assign conversation

Request:

```http
POST /conversations/b7f1fcb0-f82a-4da4-83f2-df3bdc54b3d4/assign
x-shop-id: 3c43fbe8-0fc2-4fbb-9d7b-28e55d0ca4d6
x-actor-type: operator
x-operator-id: 9c1d0f60-f07d-4fa4-a2db-b19f6eb71009
Content-Type: application/json

{
  "operator_id": "9c1d0f60-f07d-4fa4-a2db-b19f6eb71009"
}
```

Response: `200 OK` con `ConversationResponse` e `status: "assigned"`.

### Close conversation

Request:

```http
POST /conversations/b7f1fcb0-f82a-4da4-83f2-df3bdc54b3d4/close
x-shop-id: 3c43fbe8-0fc2-4fbb-9d7b-28e55d0ca4d6
x-actor-type: operator
x-operator-id: 9c1d0f60-f07d-4fa4-a2db-b19f6eb71009
```

Response: `200 OK` con `status: "closed"` e `closed_at` valorizzato.

### Reopen conversation

Request:

```http
POST /conversations/b7f1fcb0-f82a-4da4-83f2-df3bdc54b3d4/reopen
x-shop-id: 3c43fbe8-0fc2-4fbb-9d7b-28e55d0ca4d6
x-actor-type: operator
x-operator-id: 9c1d0f60-f07d-4fa4-a2db-b19f6eb71009
```

Response:

- `status: "assigned"` se `assigned_operator_id` e' presente
- `status: "waiting"` altrimenti

## Endpoint messages

- `GET /conversations/<conversation_id>/messages`
- `POST /conversations/<conversation_id>/messages`
- `POST /conversations/<conversation_id>/read`
- `POST /conversations/<conversation_id>/typing`
- `POST /conversations/<conversation_id>/messages/product-push`
- `POST /conversations/<conversation_id>/messages/attachment`

### Create text message

Request:

```http
POST /conversations/b7f1fcb0-f82a-4da4-83f2-df3bdc54b3d4/messages
x-shop-id: 3c43fbe8-0fc2-4fbb-9d7b-28e55d0ca4d6
x-actor-type: operator
x-operator-id: 9c1d0f60-f07d-4fa4-a2db-b19f6eb71009
Content-Type: application/json

{
  "body_text": "Ti consiglio il numero 42, veste regolare.",
  "metadata": {
    "source": "dashboard"
  },
  "client_message_id": "7644d8b4-e7e9-4ca2-8fc2-e1647817c0f2"
}
```

Response:

```json
{
  "id": "3c5fd001-ef64-4dfe-8fdf-f3a9d1a4b75b",
  "shop_id": "3c43fbe8-0fc2-4fbb-9d7b-28e55d0ca4d6",
  "conversation_id": "b7f1fcb0-f82a-4da4-83f2-df3bdc54b3d4",
  "customer_id": null,
  "operator_id": "9c1d0f60-f07d-4fa4-a2db-b19f6eb71009",
  "sender_type": "operator",
  "message_type": "text",
  "body_text": "Ti consiglio il numero 42, veste regolare.",
  "payload": {},
  "metadata": {
    "source": "dashboard"
  },
  "client_message_id": "7644d8b4-e7e9-4ca2-8fc2-e1647817c0f2",
  "sent_at": "2026-03-10T10:18:00Z",
  "attachments": [],
  "created_at": "2026-03-10T10:18:00Z",
  "updated_at": "2026-03-10T10:18:00Z"
}
```

### Product push

Request:

```http
POST /conversations/b7f1fcb0-f82a-4da4-83f2-df3bdc54b3d4/messages/product-push
x-shop-id: 3c43fbe8-0fc2-4fbb-9d7b-28e55d0ca4d6
x-actor-type: operator
x-operator-id: 9c1d0f60-f07d-4fa4-a2db-b19f6eb71009
Content-Type: application/json

{
  "product_ids": [
    "8c5815d2-10d1-4eca-9e82-4d82b81d4c9d",
    "d71253c8-0ac5-40c4-a56f-6e1c7eb2d22a"
  ],
  "body_text": "Ti lascio due opzioni simili disponibili ora."
}
```

Response:

```json
{
  "id": "e8023ff6-4fa4-4756-a5c0-f4c20da0eb7f",
  "shop_id": "3c43fbe8-0fc2-4fbb-9d7b-28e55d0ca4d6",
  "conversation_id": "b7f1fcb0-f82a-4da4-83f2-df3bdc54b3d4",
  "customer_id": null,
  "operator_id": "9c1d0f60-f07d-4fa4-a2db-b19f6eb71009",
  "sender_type": "operator",
  "message_type": "product_cards",
  "body_text": "Ti lascio due opzioni simili disponibili ora.",
  "payload": {
    "kind": "product_cards",
    "items": [
      {
        "product_id": "8c5815d2-10d1-4eca-9e82-4d82b81d4c9d",
        "shopify_product_id": "gid://shopify/Product/1001",
        "title": "Air Runner",
        "view_product_url": "https://demo-shop.myshopify.com/products/air-runner",
        "add_to_cart": {
          "shopify_variant_id": "gid://shopify/ProductVariant/2001",
          "variant_id": "12e6ea67-195a-4c38-95c8-f62d09f5b509",
          "quantity": 1
        }
      }
    ]
  },
  "metadata": {},
  "client_message_id": null,
  "sent_at": "2026-03-10T10:20:00Z",
  "attachments": [],
  "created_at": "2026-03-10T10:20:00Z",
  "updated_at": "2026-03-10T10:20:00Z"
}
```

Caratteristiche:

- il backend salva uno snapshot prodotto nel `payload` del messaggio
- ogni item include `view_product_url`
- se esiste una variante disponibile, include `add_to_cart`

### Attachment upload

Request:

```http
POST /conversations/b7f1fcb0-f82a-4da4-83f2-df3bdc54b3d4/messages/attachment
x-shop-id: 3c43fbe8-0fc2-4fbb-9d7b-28e55d0ca4d6
x-actor-type: widget
x-widget-session-token: 7fbc23cbfcbc43188587d9fcf3293184
Content-Type: multipart/form-data
```

Multipart fields:

- `file`
- `file_name` opzionale
- `mime_type` opzionale
- `body_text` opzionale
- `client_message_id` opzionale

Response:

```json
{
  "id": "d84170d8-e617-4f5f-a787-50fa24a4b269",
  "shop_id": "3c43fbe8-0fc2-4fbb-9d7b-28e55d0ca4d6",
  "conversation_id": "b7f1fcb0-f82a-4da4-83f2-df3bdc54b3d4",
  "customer_id": "2f816ed9-2a18-49d4-90e5-f6d8d8e9f85f",
  "operator_id": null,
  "sender_type": "customer",
  "message_type": "attachment",
  "body_text": "Ti allego la foto dell'etichetta.",
  "payload": {
    "attachments": [
      {
        "file_name": "label.jpg",
        "mime_type": "image/jpeg",
        "size_bytes": 231231,
        "storage_bucket": "chat-attachments",
        "storage_path": "shops/.../messages/.../label.jpg"
      }
    ]
  },
  "metadata": {},
  "client_message_id": null,
  "sent_at": "2026-03-10T10:22:00Z",
  "attachments": [
    {
      "id": "5a55785e-c97d-4955-b4c6-69025a6f9fa0",
      "storage_bucket": "chat-attachments",
      "storage_path": "shops/.../messages/.../label.jpg",
      "file_name": "label.jpg",
      "mime_type": "image/jpeg",
      "size_bytes": 231231,
      "public_url": "https://<project-ref>.supabase.co/storage/v1/object/authenticated/chat-attachments/shops/.../label.jpg",
      "signed_download_url": "https://<project-ref>.supabase.co/storage/v1/object/sign/chat-attachments/shops/.../label.jpg?token=...",
      "created_at": "2026-03-10T10:22:00Z"
    }
  ],
  "created_at": "2026-03-10T10:22:00Z",
  "updated_at": "2026-03-10T10:22:00Z"
}
```

### Read receipt

Request:

```http
POST /conversations/b7f1fcb0-f82a-4da4-83f2-df3bdc54b3d4/read
x-shop-id: 3c43fbe8-0fc2-4fbb-9d7b-28e55d0ca4d6
x-actor-type: operator
x-operator-id: 9c1d0f60-f07d-4fa4-a2db-b19f6eb71009
Content-Type: application/json

{
  "last_read_message_id": "3c5fd001-ef64-4dfe-8fdf-f3a9d1a4b75b"
}
```

Effetto:

- `unread_count_operator` oppure `unread_count_customer` viene azzerato
- `conversation_payload` viene aggiornato con timestamp e ultimo messaggio letto

### Typing

Request:

```http
POST /conversations/b7f1fcb0-f82a-4da4-83f2-df3bdc54b3d4/typing
x-shop-id: 3c43fbe8-0fc2-4fbb-9d7b-28e55d0ca4d6
x-actor-type: widget
x-widget-session-token: 7fbc23cbfcbc43188587d9fcf3293184
Content-Type: application/json

{
  "is_typing": true
}
```

Response:

```json
{
  "accepted": true,
  "expires_at": "2026-03-10T10:23:10Z",
  "realtime": {
    "shop_conversations_channel": "shop:3c43fbe8-0fc2-4fbb-9d7b-28e55d0ca4d6:conversations",
    "conversation_channel": "conversation:b7f1fcb0-f82a-4da4-83f2-df3bdc54b3d4",
    "presence_channel": "conversation:b7f1fcb0-f82a-4da4-83f2-df3bdc54b3d4:presence",
    "typing_event": "typing"
  }
}
```

## Attachment validation

Config:

- `ATTACHMENT_MAX_SIZE_BYTES`
- `ATTACHMENT_ALLOWED_MIME_TYPES`
- `ATTACHMENT_SIGNED_URL_TTL_SECONDS`

Validazioni applicate:

- file non vuoto
- size <= limite configurato
- mime type dentro la allowlist

## Realtime design

### Conversazioni e messaggi persistiti

Le mutazioni di:

- `conversations`
- `messages`
- `attachments`

sono propagate con Supabase Realtime `postgres_changes` tramite le tabelle gia' pubblicate in `supabase_realtime`.

Channel naming:

- `shop:{shop_id}:conversations`
- `conversation:{conversation_id}`

Uso consigliato:

- dashboard operatore:
  - subscribe a `conversations` filtrando `shop_id=eq.<shop_id>`
  - subscribe a `messages` filtrando `conversation_id=eq.<conversation_id>`
- widget:
  - subscribe a `messages` filtrando `conversation_id=eq.<conversation_id>`

### Typing e presence

Non viene creato alcun websocket custom nel backend Rust.

Strategia:

- il backend espone `presence_channel` e `typing_event` nei payload REST
- i client usano Supabase Realtime `presence` o `broadcast` sul channel:
  - `conversation:{conversation_id}:presence`
- l'endpoint REST `/typing` salva anche un audit leggero in `realtime_events` per debug e fallback operazionale

### Payload coerenti

Il backend costruisce metadata coerenti in risposta:

- `shop_conversations_channel`
- `conversation_channel`
- `presence_channel`
- `typing_event`

Questi campi permettono al frontend di evitare logica duplicata di naming.

## Storage design

Upload:

- il file passa dal backend Rust
- il backend usa la service role key Supabase Storage
- il file viene salvato nel bucket `SUPABASE_STORAGE_BUCKET`
- il path e' deterministico:
  - `shops/{shop_id}/conversations/{conversation_id}/messages/{message_id}/{file_name}`

Persistenza metadata:

- `messages` contiene snapshot attachment nel payload
- `attachments` contiene metadata, checksum, bucket, path e URL

Download:

- `public_url` usa l'endpoint authenticated
- `signed_download_url` viene generato dal backend con TTL configurabile

## Sicurezza

- accesso sempre vincolato a `shop_id`
- operatori solo nel proprio tenant
- widget solo sulla propria conversazione tramite `widget_session_token`
- il widget non puo' assegnare operatori, forzare status o caricare dati cross-tenant
- le mutazioni importanti restano server-side, con Supabase service role confinata al backend Rust
