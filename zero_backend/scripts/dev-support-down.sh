#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"

SERVICES=(
  backend-worker
  document-processing-service
  recommendation-service
  intent-service
  semantic-search-service
  embeddings-service
  redis
)

docker compose stop "${SERVICES[@]}"

echo "[dev-support] servizi supporto fermati"
