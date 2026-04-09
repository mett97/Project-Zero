from __future__ import annotations

from fastapi import Depends
from fastapi.security import HTTPAuthorizationCredentials, HTTPBearer

from app.config import Settings, get_settings
from app.errors import ServiceError

http_bearer = HTTPBearer(auto_error=False)


async def require_internal_bearer(
    credentials: HTTPAuthorizationCredentials | None = Depends(http_bearer),
    settings: Settings = Depends(get_settings),
) -> None:
    if not settings.auth_enabled:
        raise ServiceError(
            status_code=503,
            code="auth_not_configured",
            message="internal bearer auth is not configured",
        )

    if credentials is None or credentials.scheme.lower() != "bearer":
        raise ServiceError(
            status_code=401,
            code="unauthorized",
            message="missing bearer token",
        )

    if credentials.credentials != settings.internal_ai_auth_token:
        raise ServiceError(
            status_code=401,
            code="unauthorized",
            message="invalid bearer token",
        )
