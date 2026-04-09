from __future__ import annotations

from pydantic import BaseModel


class HealthLiveResponse(BaseModel):
    status: str
    service: str


class HealthReadyCheck(BaseModel):
    name: str
    ok: bool
    detail: str | None = None


class HealthReadyResponse(BaseModel):
    status: str
    service: str
    environment: str
    checks: list[HealthReadyCheck]
