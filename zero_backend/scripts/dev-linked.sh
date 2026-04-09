#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"

bash "$ROOT_DIR/scripts/dev-support.sh"

echo "[dev-linked] avvio Shopify CLI in dev mode per app + theme app extension"
exec shopify app dev "$@"
