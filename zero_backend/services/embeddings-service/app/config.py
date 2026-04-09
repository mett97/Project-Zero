from __future__ import annotations

from functools import lru_cache

from pydantic import field_validator
from pydantic_settings import BaseSettings, SettingsConfigDict


class Settings(BaseSettings):
    service_name: str = "embeddings-service"
    service_env: str = "development"
    service_host: str = "0.0.0.0"
    service_port: int = 8080
    service_version: str = "0.1.0"
    service_log_level: str = "INFO"
    internal_ai_auth_token: str | None = None
    embedding_provider: str = "local-hash"
    embedding_dimension: int = 1536
    embedding_batch_limit: int = 64
    embedding_max_text_length: int = 4000
    embedding_model_name: str = "local-hash-v1"
    sentry_dsn: str | None = None
    sentry_traces_sample_rate: float = 0.0

    model_config = SettingsConfigDict(
        env_file=".env",
        env_file_encoding="utf-8",
        case_sensitive=False,
        extra="ignore",
    )

    @field_validator("embedding_provider")
    @classmethod
    def validate_embedding_provider(cls, value: str) -> str:
        normalized = value.strip().lower()
        if normalized != "local-hash":
            raise ValueError(
                "EMBEDDING_PROVIDER must be `local-hash`; external embedding providers are not supported"
            )
        return normalized


@lru_cache
def get_settings() -> Settings:
    return Settings()
