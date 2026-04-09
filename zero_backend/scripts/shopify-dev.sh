#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"

export API_HOST="${API_HOST:-0.0.0.0}"
export API_PORT="${API_PORT:-8000}"

# When Shopify CLI runs the Rust web process on the host, Docker service DNS names
# from `.env` are not resolvable. Remap the support services to the published local ports.
if [[ "${REDIS_URL:-}" == "redis://redis:6379/0" ]]; then
  export REDIS_URL="redis://127.0.0.1:6379/0"
fi

if [[ "${EMBEDDINGS_SERVICE_URL:-}" == "http://embeddings-service:8080" ]]; then
  export EMBEDDINGS_SERVICE_URL="http://127.0.0.1:8101"
fi

if [[ "${SEMANTIC_SEARCH_SERVICE_URL:-}" == "http://semantic-search-service:8080" ]]; then
  export SEMANTIC_SEARCH_SERVICE_URL="http://127.0.0.1:8102"
fi

if [[ "${INTENT_SERVICE_URL:-}" == "http://intent-service:8080" ]]; then
  export INTENT_SERVICE_URL="http://127.0.0.1:8103"
fi

if [[ "${RECOMMENDATION_SERVICE_URL:-}" == "http://recommendation-service:8080" ]]; then
  export RECOMMENDATION_SERVICE_URL="http://127.0.0.1:8104"
fi

if [[ "${DOCUMENT_PROCESSING_SERVICE_URL:-}" == "http://document-processing-service:8080" ]]; then
  export DOCUMENT_PROCESSING_SERVICE_URL="http://127.0.0.1:8105"
fi

SHOPIFY_PROXY_PORT="${PORT:-${SERVER_PORT:-}}"
export SHOPIFY_PROXY_PORT

if [[ -n "${HOST:-}" ]]; then
  export SHOPIFY_APP_BASE_URL="$HOST"
elif [[ -n "${APP_URL:-}" ]]; then
  export SHOPIFY_APP_BASE_URL="$APP_URL"
fi

if [[ -n "${SCOPES:-}" ]]; then
  export SHOPIFY_SCOPES="$SCOPES"
fi

if [[ -n "${SHOPIFY_APP_BASE_URL:-}" ]] && [[ -z "${SHOPIFY_WEBHOOK_BASE_URL:-}" ]]; then
  export SHOPIFY_WEBHOOK_BASE_URL="$SHOPIFY_APP_BASE_URL"
fi

if [[ -n "${SHOPIFY_PROXY_PORT:-}" ]] && [[ "${SHOPIFY_PROXY_PORT}" != "${API_PORT}" ]]; then
  echo "[shopify-dev] backend-api static port: ${API_PORT}"
  echo "[shopify-dev] Shopify CLI port proxy: ${SHOPIFY_PROXY_PORT} -> ${API_PORT}"

  cargo run --locked -p backend-api-rust &
  BACKEND_PID=$!

  cleanup() {
    if [[ -n "${BACKEND_PID:-}" ]] && kill -0 "${BACKEND_PID}" >/dev/null 2>&1; then
      kill "${BACKEND_PID}" >/dev/null 2>&1 || true
      wait "${BACKEND_PID}" >/dev/null 2>&1 || true
    fi
  }

  trap cleanup EXIT INT TERM

  node "$ROOT_DIR/scripts/shopify-port-proxy.mjs"
  exit $?
fi

exec cargo run --locked -p backend-api-rust
