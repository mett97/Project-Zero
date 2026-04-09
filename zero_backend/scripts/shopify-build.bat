@echo off
cd /d "%~dp0.."
cargo build --locked -p backend-api-rust
