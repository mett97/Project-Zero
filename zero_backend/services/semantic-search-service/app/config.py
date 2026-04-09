from __future__ import annotations

from functools import lru_cache

from pydantic_settings import BaseSettings, SettingsConfigDict


class Settings(BaseSettings):
    service_name: str = "semantic-search-service"
    service_env: str = "development"
    service_host: str = "0.0.0.0"
    service_port: int = 8080
    service_version: str = "0.1.0"
    service_log_level: str = "INFO"
    internal_ai_auth_token: str | None = None
    supabase_db_url: str = "postgresql://localhost/postgres"
    embeddings_service_url: str = "http://embeddings-service:8080"
    search_default_top_k: int = 3
    search_max_top_k: int = 20
    search_candidate_limit: int = 50
    search_context_message_limit: int = 5
    search_http_timeout_seconds: float = 10.0
    sentry_dsn: str | None = None
    sentry_traces_sample_rate: float = 0.0

    model_config = SettingsConfigDict(
        env_file=".env",
        env_file_encoding="utf-8",
        case_sensitive=False,
        extra="ignore",
    )


@lru_cache
def get_settings() -> Settings:
    return Settings()
