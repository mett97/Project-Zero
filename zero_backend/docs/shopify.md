# Shopify App Foundation

## Obiettivo

Questo step implementa la base dell'app Shopify nel backend Rust:

- install flow OAuth
- validazione `state`
- validazione HMAC callback
- exchange `code -> access token`
- persistenza shop e token cifrato
- registrazione webhook
- receiver webhook con verifica firma e queue async Redis

## Progetto Shopify CLI

Il repository contiene anche lo shell completo del progetto Shopify CLI:

- `shopify.app.toml`
- `shopify.web.toml`
- `package.json`
- `scripts/shopify-dev.sh`
- `scripts/shopify-build.sh`
- `extensions/zero-chat-widget/`

Scelte implementative:

- backend unico in Rust, senza frontend Node dedicato
- `shopify.web.toml` dichiara un singolo processo con ruoli `frontend` + `backend`
- Shopify CLI passa `HOST`/`APP_URL`, `PORT` e `SCOPES`; gli script li rimappano verso:
  - `SHOPIFY_APP_BASE_URL`
  - `API_PORT`
  - `SHOPIFY_SCOPES`
- OAuth mantenuto in modalita' legacy per restare compatibile con le route gia' esistenti:
  - `/auth/shopify/install`
  - `/auth/shopify/callback`

Bootstrap locale minimo:

1. collega il progetto all'app Shopify:
   - `npm run config:link`
2. scarica le env dell'app se le usi:
   - `npm run env:pull`
3. completa `.env` locale con Redis, Postgres, Supabase e chiave cifratura token
4. avvia l'app:
   - `npm run dev`

Per sviluppo integrato app embedded + theme app extension non ancora deployata:

- `npm run dev:linked`

Questo comando:

- avvia in Docker i servizi di supporto:
  - Redis
  - `backend-worker`
  - servizi AI
- ferma automaticamente `backend-api` in Docker, cosi' la porta resta libera per `shopify app dev`
- lascia a `shopify app dev` il processo web dell'app Rust e il live reload della theme app extension
- evita il conflitto di porta con `backend-api` in Compose

Deploy:

- `npm run deploy`

Nota importante:

- l'estensione chat e' solo un `app embed`, non esiste piu' una variante `section block`
- nel Theme Editor compare in:
  - `Theme settings > App embeds`
- non compare nella lista blocchi se stai cercando in `Add block`

## Docker Compose bootstrap

`docker-compose.yml` inizializza automaticamente il bootstrap dell'embedded chat nel servizio
`backend-api`.

Effetti:

- se `SHOPIFY_APP_BASE_URL` manca, usa `http://localhost:8000`
- se `SHOPIFY_AUTO_ACTIVATE_THEME_EMBED=true`, il container forza il redirect post-install verso:
  - `/auth/shopify/theme-editor/app-embed`
- se vuoi mantenere il redirect classico dell'app:
  - `SHOPIFY_AUTO_ACTIVATE_THEME_EMBED=false`
- calcola `SHOPIFY_WEBHOOK_BASE_URL` dal valore di `SHOPIFY_APP_BASE_URL` quando non esplicitato
- stampa nei log container i link rapidi per:
  - attivazione post-install dell'app embed
  - embedded admin
  - widget browser
  - sorgente embed del tema

Quindi con:

```bash
docker compose up --build
```

ottieni subito in locale:

- `http://localhost:8000/auth/shopify/theme-editor/app-embed?shop={shop}.myshopify.com`
- `http://localhost:8000/app`
- `http://localhost:8000/widget/chat`
- `http://localhost:8000/widget/chat?embed=1`

## Env richieste

- `SHOPIFY_API_KEY`
- `SHOPIFY_API_SECRET`
- `SHOPIFY_SCOPES`
- `SHOPIFY_APP_BASE_URL`
- `SHOPIFY_THEME_EMBED_HANDLE`
- `SHOPIFY_THEME_EXTENSION_ID`
- `SHOPIFY_ADMIN_API_VERSION`
- `SHOPIFY_AUTH_STATE_TTL_SECONDS`
- `SHOPIFY_WEBHOOK_QUEUE_NAME`
- `SHOPIFY_WEBHOOK_BASE_URL`
- `SHOPIFY_ACCESS_TOKEN_ENCRYPTION_KEY_BASE64`
- `SHOPIFY_POST_INSTALL_REDIRECT_PATH`
- `SHOPIFY_ADMIN_RETRY_MAX_ATTEMPTS`
- `SHOPIFY_ADMIN_RETRY_BASE_DELAY_MS`
- `SHOPIFY_ADMIN_REQUEST_TIMEOUT_MS`

## Redirect URLs

Configura nell'app Shopify:

- App URL:
  - `{SHOPIFY_APP_BASE_URL}`
- Allowed redirection URL:
  - `{SHOPIFY_APP_BASE_URL}/auth/shopify/callback`
- Handle del theme app embed:
  - `SHOPIFY_THEME_EMBED_HANDLE`
- ID dell'estensione opzionale per deep link robusti:
  - `SHOPIFY_THEME_EXTENSION_ID`

Esempio:

- App URL:
  - `https://your-public-app-url.example.com`
- Allowed redirection URL:
  - `https://your-public-app-url.example.com/auth/shopify/callback`

Se il Theme Editor mostra `app not found` sul redirect automatico:

- verifica che l'embed deployato abbia davvero l'handle indicato in `SHOPIFY_THEME_EMBED_HANDLE`
- se necessario imposta `SHOPIFY_THEME_EXTENSION_ID` con l'id reale della theme app extension deployata
- il backend usera' `SHOPIFY_THEME_EXTENSION_ID/SHOPIFY_THEME_EMBED_HANDLE` invece di `SHOPIFY_API_KEY/SHOPIFY_THEME_EMBED_HANDLE`

## Scopes richiesti

Gli scope vengono letti da `SHOPIFY_SCOPES`.
Per il foundation corrente il minimo pratico e':

- `read_products`
- `write_products`
- `read_customers`

Se il processing successivo richiedera' più capability, aggiorna `SHOPIFY_SCOPES` senza cambiare il flow.

## Install flow

1. Il merchant apre:
   - `GET /auth/shopify/install?shop={shop}.myshopify.com`
2. Il backend:
   - valida il dominio shop
   - opzionalmente valida l'HMAC della query iniziale se presente
   - genera `state`
   - salva `state` su Redis con TTL
   - costruisce l'URL OAuth Shopify
3. Shopify redirige su:
   - `GET /auth/shopify/callback`
4. Il backend:
   - valida `hmac`
   - valida `state`
   - scambia `code` con access token
   - cifra il token
   - persiste/aggiorna `shops`
   - marca lo shop come `active`
   - registra i webhook richiesti
   - redirige su `SHOPIFY_POST_INSTALL_REDIRECT_PATH`

## Token storage

Il token viene persistito in `shops.access_token_encrypted`.

Strategia:

- interfaccia `AccessTokenCipher`
- implementazione `AesGcmAccessTokenCipher`
- algoritmo: AES-256-GCM
- chiave caricata da env
- nessun segreto hardcoded

Payload cifrato:

- `base64(nonce || ciphertext)`

Questo mantiene compatibilità con una futura rotazione chiavi via key versioning, senza cambiare le route.

## Webhook registrati

Registrazione automatica al termine dell'installazione:

- `app/uninstalled`
- `products/create`
- `products/update`
- `products/delete`
- `customers/create`
- `customers/update`

La registrazione avviene via Admin GraphQL `webhookSubscriptionCreate`.

## Webhook receiver

Route:

- `POST /auth/shopify/webhooks/<topic>`

Topic attesi:

- `/auth/shopify/webhooks/app/uninstalled`
- `/auth/shopify/webhooks/products/create`
- `/auth/shopify/webhooks/products/update`
- `/auth/shopify/webhooks/products/delete`
- `/auth/shopify/webhooks/customers/create`
- `/auth/shopify/webhooks/customers/update`

Comportamento:

- verifica `x-shopify-hmac-sha256`
- verifica `x-shopify-shop-domain`
- verifica topic header se presente
- `app/uninstalled` e' idempotente: se lo shop non esiste piu' nel DB locale, il receiver risponde comunque `200`
- deduplica via `webhook_events(shop_id, topic, webhook_id)`
- salva audit completo in `webhook_events`
- enqueue su Redis per processing async
- ritorna risposta rapida `200`

## Queue async Redis

La queue usata per i webhook e':

- `SHOPIFY_WEBHOOK_QUEUE_NAME`

Payload accodato:

- `job_type`
- `shop_id`
- `shop_domain`
- `webhook_event_id`
- `topic`
- `webhook_id`
- `enqueued_at`

Il worker consumer verra' agganciato nello step successivo senza cambiare il receiver.

## Retry e resilienza client Shopify

Il client Admin interno applica:

- versioning API da config
- timeout da config
- retry con backoff base
- retry su `429` e `5xx`
- gestione errori tipizzata

## File coinvolti

- `crates/shared-shopify`
- `crates/shared-redis`
- `crates/shared-config`
- `apps/backend-api-rust/src/routes/shopify.rs`
- `apps/backend-api-rust/src/services/shopify_auth.rs`
- `apps/backend-api-rust/src/services/webhooks.rs`
- `apps/backend-api-rust/src/repositories/shops.rs`
- `apps/backend-api-rust/src/repositories/webhooks.rs`

## Riferimenti

- OAuth authorization code grant Shopify:
  - <https://shopify.dev/apps/build/authentication-authorization/access-tokens/authorization-code-grant>
- HTTPS webhook verification Shopify:
  - <https://shopify.dev/docs/apps/build/webhooks/subscribe/https>
- GraphQL webhook subscription create:
  - <https://shopify.dev/docs/api/admin-graphql/latest/mutations/webhookSubscriptionCreate>
