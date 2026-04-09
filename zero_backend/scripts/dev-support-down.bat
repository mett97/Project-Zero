@echo off
cd /d "%~dp0.."
docker compose stop backend-worker document-processing-service recommendation-service intent-service semantic-search-service embeddings-service redis
echo [dev-support] servizi supporto fermati
