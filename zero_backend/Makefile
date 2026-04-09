SHELL := /bin/bash
.DEFAULT_GOAL := help

MIGRATIONS := \
	migrations/0001_init.sql \
	migrations/0002_conversational_commerce_schema.sql \
	migrations/0003_supabase_rls_realtime.sql \
	migrations/0004_catalog_customer_sync.sql \
	migrations/0005_ai_requests_error_message.sql

PYTHON_TEST_DIRS := \
	services/embeddings-service/tests \
	services/semantic-search-service/tests \
	services/intent-service/tests \
	services/recommendation-service/tests \
	services/document-processing-service/tests

.PHONY: help bootstrap env migrate seed up up-build down logs ps api worker fmt test test-rust test-python python-compile curl-examples dev-support dev-linked dev-support-down

help: ## Show available commands
	@grep -E '^[a-zA-Z0-9_.-]+:.*?## ' $(MAKEFILE_LIST) | sort | awk 'BEGIN {FS = ":.*?## "}; {printf "  %-18s %s\n", $$1, $$2}'

bootstrap: env ## Prepare a local bootstrap starting point
	@mkdir -p infra/fixtures
	@echo "Bootstrap ready."
	@echo "Next steps:"
	@echo "  1. Review .env"
	@echo "  2. make migrate"
	@echo "  3. make seed   # optional"
	@echo "  4. make up-build"

env: ## Create .env from .env.example if missing
	@if [ ! -f .env ]; then cp .env.example .env; fi
	@echo ".env is present"

migrate: ## Apply all SQL migrations to SUPABASE_DB_URL
	@set -a; [ -f .env ] && source .env; set +a; \
	if [ -z "$$SUPABASE_DB_URL" ]; then echo "SUPABASE_DB_URL is required"; exit 1; fi; \
	psql "$$SUPABASE_DB_URL" -v ON_ERROR_STOP=1 $(foreach migration,$(MIGRATIONS),-f $(migration))

seed: ## Load the minimal local fixture into SUPABASE_DB_URL
	@set -a; [ -f .env ] && source .env; set +a; \
	if [ -z "$$SUPABASE_DB_URL" ]; then echo "SUPABASE_DB_URL is required"; exit 1; fi; \
	psql "$$SUPABASE_DB_URL" -v ON_ERROR_STOP=1 -f infra/fixtures/local_seed.sql

up: ## Start the local stack in detached mode
	docker compose up -d

up-build: ## Build and start the local stack in detached mode
	docker compose up --build -d

down: ## Stop the local stack
	docker compose down

logs: ## Tail local stack logs
	docker compose logs -f --tail=200

ps: ## Show docker compose service status
	docker compose ps

dev-support: ## Start only support services for Shopify CLI dev mode
	bash ./scripts/dev-support.sh

dev-linked: ## Start support services, then launch Shopify app dev
	bash ./scripts/dev-linked.sh

dev-support-down: ## Stop support services used by Shopify CLI dev mode
	bash ./scripts/dev-support-down.sh

api: ## Run backend API locally
	cargo run -p backend-api-rust

worker: ## Run backend worker locally
	cargo run -p backend-worker-rust

fmt: ## Format Rust sources
	cargo fmt --all

test: ## Run the main local verification suite
	$(MAKE) test-rust
	$(MAKE) python-compile

test-rust: ## Run Rust workspace tests
	cargo test --workspace

test-python: ## Run Python service unit tests from the host environment
	@set -e; \
	for dir in $(PYTHON_TEST_DIRS); do \
		echo "Running tests in $$dir"; \
		python3 -m unittest discover -s "$$dir" -p 'test_*.py'; \
	done

python-compile: ## Compile-check all Python services
	PYTHONPYCACHEPREFIX=/tmp/python-pyc python3 -m compileall services

curl-examples: ## Print a few ready-to-use curl examples
	@echo "Semantic search:"
	@echo "curl -s -H 'x-shop-id: <shop-id>' -H 'x-actor-type: operator' 'http://localhost:8000/ai/products/semantic-search?query_text=runner&available=true&top_k=5'"
	@echo
	@echo "Conversation list:"
	@echo "curl -s -H 'x-shop-id: <shop-id>' -H 'x-actor-type: operator' 'http://localhost:8000/conversations?limit=20'"
	@echo
	@echo "Webhook smoke:"
	@echo "curl -i -X POST -H 'x-shopify-hmac-sha256: invalid' -H 'x-shopify-shop-domain: demo-shop.myshopify.com' -H 'x-shopify-topic: products/update' -d '{\"id\":\"gid://shopify/Product/1\"}' http://localhost:8000/auth/shopify/webhooks/products/update"
