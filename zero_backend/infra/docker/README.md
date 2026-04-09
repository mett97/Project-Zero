# Docker Notes

Il `docker-compose.yml` di root usa Supabase cloud come default:

- non avvia un Postgres locale
- si aspetta una `.env` con `SUPABASE_DB_URL`, `SUPABASE_PROJECT_URL`, chiavi Supabase, Redis e AI internal token

Stack locale avviato:

- `redis`
- `backend-api`
- `backend-worker`
- `embeddings-service`
- `semantic-search-service`
- `intent-service`
- `recommendation-service`
- `document-processing-service`

Comandi consigliati:

```bash
make up-build
make logs
make down
```

Porte host:

- `8000` -> backend API Rust
- `8101` -> embeddings-service
- `8102` -> semantic-search-service
- `8103` -> intent-service
- `8104` -> recommendation-service
- `8105` -> document-processing-service
- `6379` -> Redis

Note:

- il runtime locale non sostituisce Supabase Storage/Realtime/Postgres; li usa come servizi cloud
- prima di avviare Compose conviene eseguire `make migrate`
- il seed locale opzionale e' in `infra/fixtures/local_seed.sql`
