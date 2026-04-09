@echo off
cd /d "%~dp0.."

if "%API_HOST%"=="" set API_HOST=0.0.0.0

if /I "%REDIS_URL%"=="redis://redis:6379/0" set REDIS_URL=redis://127.0.0.1:6379/0

if /I "%EMBEDDINGS_SERVICE_URL%"=="http://embeddings-service:8080" set EMBEDDINGS_SERVICE_URL=http://127.0.0.1:8101
if /I "%SEMANTIC_SEARCH_SERVICE_URL%"=="http://semantic-search-service:8080" set SEMANTIC_SEARCH_SERVICE_URL=http://127.0.0.1:8102
if /I "%INTENT_SERVICE_URL%"=="http://intent-service:8080" set INTENT_SERVICE_URL=http://127.0.0.1:8103
if /I "%RECOMMENDATION_SERVICE_URL%"=="http://recommendation-service:8080" set RECOMMENDATION_SERVICE_URL=http://127.0.0.1:8104
if /I "%DOCUMENT_PROCESSING_SERVICE_URL%"=="http://document-processing-service:8080" set DOCUMENT_PROCESSING_SERVICE_URL=http://127.0.0.1:8105

if "%API_PORT%"=="" set API_PORT=8000

if not "%PORT%"=="" set SHOPIFY_PROXY_PORT=%PORT%
if not "%SERVER_PORT%"=="" set SHOPIFY_PROXY_PORT=%SERVER_PORT%

if not "%HOST%"=="" set SHOPIFY_APP_BASE_URL=%HOST%
if not "%APP_URL%"=="" set SHOPIFY_APP_BASE_URL=%APP_URL%

if not "%SCOPES%"=="" set SHOPIFY_SCOPES=%SCOPES%

if not "%SHOPIFY_APP_BASE_URL%"=="" if "%SHOPIFY_WEBHOOK_BASE_URL%"=="" set SHOPIFY_WEBHOOK_BASE_URL=%SHOPIFY_APP_BASE_URL%

if not "%SHOPIFY_PROXY_PORT%"=="" if not "%SHOPIFY_PROXY_PORT%"=="%API_PORT%" (
    echo [shopify-dev] backend-api static port: %API_PORT%
    echo [shopify-dev] Shopify CLI port proxy: %SHOPIFY_PROXY_PORT% -^> %API_PORT%
    
    start /B cargo run --locked -p backend-api-rust
    
    node ".\scripts\shopify-port-proxy.mjs"
    exit /b %ERRORLEVEL%
)

cargo run --locked -p backend-api-rust
