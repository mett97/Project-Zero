from __future__ import annotations

from functools import lru_cache
from typing import Literal

from pydantic import field_validator
from pydantic_settings import BaseSettings, SettingsConfigDict


class Settings(BaseSettings):
    service_name: str = "document-processing-service"
    service_env: str = "development"
    service_host: str = "0.0.0.0"
    service_port: int = 8080
    service_version: str = "0.1.0"
    service_log_level: str = "INFO"
    internal_ai_auth_token: str | None = None
    sentry_dsn: str | None = None
    sentry_traces_sample_rate: float = 0.0
    extraction_max_bytes: int = 20 * 1024 * 1024
    storage_request_timeout_seconds: float = 15.0
    supabase_project_url: str | None = None
    supabase_service_role_key: str | None = None
    supabase_storage_bucket: str | None = None
    ocr_provider: Literal["disabled", "tesseract_cli"] = "disabled"
    ocr_language: str = "eng"
    ocr_timeout_seconds: int = 30
    ocr_tesseract_bin: str = "tesseract"
    ocr_pdftoppm_bin: str = "pdftoppm"

    model_config = SettingsConfigDict(
        env_file=".env",
        env_file_encoding="utf-8",
        case_sensitive=False,
        extra="ignore",
    )

    @field_validator("service_log_level")
    @classmethod
    def normalize_log_level(cls, value: str) -> str:
        return value.upper()

    @property
    def auth_enabled(self) -> bool:
        return bool(self.internal_ai_auth_token and self.internal_ai_auth_token.strip())

    @property
    def storage_fetch_enabled(self) -> bool:
        return bool(
            self.supabase_project_url
            and self.supabase_service_role_key
            and self.supabase_storage_bucket
        )


@lru_cache
def get_settings() -> Settings:
    return Settings()
