@echo off
cd /d "%~dp0.."
docker compose stop backend-api >nul 2>&1
docker compose up -d redis backend-worker embeddings-service semantic-search-service intent-service recommendation-service document-processing-service

echo [dev-support] servizi supporto attivi:
echo   - redis
echo   - backend-worker
echo   - embeddings-service
echo   - semantic-search-service
echo   - intent-service
echo   - recommendation-service
echo   - document-processing-service
echo [dev-support] backend-api Docker fermato per lasciare la porta a 'shopify app dev'
echo [dev-support] il processo web resta a carico di 'shopify app dev'
