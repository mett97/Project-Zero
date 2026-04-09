@echo off
cd /d "%~dp0.."
call .\scripts\dev-support.bat
echo [dev-linked] avvio Shopify CLI in dev mode per app + theme app extension
npx shopify app dev %*
