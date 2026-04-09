#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"

docker compose stop backend-api >/dev/null 2>&1 || true

SERVICES=(
  redis
  backend-worker
  embeddings-service
  semantic-search-service
  intent-service
  recommendation-service
  document-processing-service
)

wait_for_tcp() {
  local name="$1"
  local host="$2"
  local port="$3"
  local attempts="${4:-30}"

  for ((attempt = 1; attempt <= attempts; attempt++)); do
    if (echo >"/dev/tcp/${host}/${port}") >/dev/null 2>&1; then
      echo "[dev-support] ${name} ready on ${host}:${port}"
      return 0
    fi
    sleep 1
  done

  echo "[dev-support] ${name} non raggiungibile su ${host}:${port}" >&2
  return 1
}

wait_for_http_ready() {
  local name="$1"
  local url="$2"
  local attempts="${3:-45}"

  for ((attempt = 1; attempt <= attempts; attempt++)); do
    if curl -fsS --max-time 2 "$url" >/dev/null; then
      echo "[dev-support] ${name} healthy: ${url}"
      return 0
    fi
    sleep 2
  done

  echo "[dev-support] ${name} non healthy su ${url}" >&2
  return 1
}

docker compose up -d "${SERVICES[@]}"

wait_for_tcp redis 127.0.0.1 6379
wait_for_http_ready embeddings-service http://127.0.0.1:8101/health/ready
wait_for_http_ready semantic-search-service http://127.0.0.1:8102/health/ready
wait_for_http_ready intent-service http://127.0.0.1:8103/health/ready
wait_for_http_ready recommendation-service http://127.0.0.1:8104/health/ready
wait_for_http_ready document-processing-service http://127.0.0.1:8105/health/ready

echo "[dev-support] servizi supporto attivi:"
echo "  - redis"
echo "  - backend-worker"
echo "  - embeddings-service"
echo "  - semantic-search-service"
echo "  - intent-service"
echo "  - recommendation-service"
echo "  - document-processing-service"
echo "[dev-support] backend-api Docker fermato per lasciare la porta a 'shopify app dev'"
echo "[dev-support] il processo web resta a carico di 'shopify app dev'"
