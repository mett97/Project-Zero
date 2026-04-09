from __future__ import annotations

from functools import lru_cache

from pydantic import Field
from pydantic_settings import BaseSettings, SettingsConfigDict


class Settings(BaseSettings):
    service_name: str = "intent-service"
    service_env: str = "development"
    service_host: str = "0.0.0.0"
    service_port: int = 8080
    service_version: str = "0.1.0"
    service_log_level: str = "INFO"
    internal_ai_auth_token: str = Field(min_length=8)
    supabase_db_url: str | None = None
    sentry_dsn: str | None = None
    sentry_traces_sample_rate: float = 0.0
    intent_max_messages: int = 12
    intent_max_text_chars: int = 4000

    model_config = SettingsConfigDict(
        env_file=".env",
        env_file_encoding="utf-8",
        case_sensitive=False,
        extra="ignore",
    )


@lru_cache
def get_settings() -> Settings:
    return Settings()
