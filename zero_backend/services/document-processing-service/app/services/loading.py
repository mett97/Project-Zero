from __future__ import annotations

from base64 import b64decode
from dataclasses import dataclass
import hashlib
import mimetypes
from pathlib import Path
from urllib.parse import quote

import httpx

from app.config import Settings
from app.errors import ServiceError
from app.models.api import InlineDocumentSource, StorageDocumentSource


@dataclass(slots=True)
class LoadedDocument:
    source_type: str
    file_name: str
    mime_type: str
    content_bytes: bytes
    source_bucket: str | None
    source_path: str | None
    resolved_via: str
    sha256: str


class DocumentLoader:
    def __init__(self, settings: Settings) -> None:
        self._settings = settings

    async def load_inline(self, source: InlineDocumentSource) -> LoadedDocument:
        if source.text_content is not None:
            encoding = source.encoding or "utf-8"
            try:
                content_bytes = source.text_content.encode(encoding)
            except UnicodeEncodeError as error:
                raise ServiceError(
                    status_code=422,
                    code="invalid_inline_encoding",
                    message=f"unable to encode inline text using {encoding}: {error}",
                ) from error
        else:
            try:
                content_bytes = b64decode(source.base64_content or "", validate=True)
            except ValueError as error:
                raise ServiceError(
                    status_code=422,
                    code="invalid_base64",
                    message="base64_content is not valid base64",
                ) from error

        self._enforce_size_limit(len(content_bytes))

        file_name = resolve_file_name(source.file_name, None, "inline-document")
        mime_type = infer_mime_type(source.mime_type, file_name)
        return LoadedDocument(
            source_type="inline",
            file_name=file_name,
            mime_type=mime_type,
            content_bytes=content_bytes,
            source_bucket=None,
            source_path=None,
            resolved_via="inline",
            sha256=hashlib.sha256(content_bytes).hexdigest(),
        )

    async def load_storage(self, source: StorageDocumentSource) -> LoadedDocument:
        file_name = resolve_file_name(source.file_name, source.path, "stored-document")
        mime_type = infer_mime_type(source.mime_type, file_name)
        bucket = source.bucket or self._settings.supabase_storage_bucket
        if not bucket:
            raise ServiceError(
                status_code=422,
                code="missing_storage_bucket",
                message="storage source requires bucket or SUPABASE_STORAGE_BUCKET",
            )

        if source.local_file_path:
            path = Path(source.local_file_path)
            if not path.exists() or not path.is_file():
                raise ServiceError(
                    status_code=404,
                    code="local_file_not_found",
                    message=f"local file not found: {source.local_file_path}",
                )

            content_bytes = path.read_bytes()
            self._enforce_size_limit(len(content_bytes))
            return LoadedDocument(
                source_type="storage",
                file_name=file_name,
                mime_type=mime_type,
                content_bytes=content_bytes,
                source_bucket=bucket,
                source_path=source.path,
                resolved_via="local_file",
                sha256=hashlib.sha256(content_bytes).hexdigest(),
            )

        if not self._settings.storage_fetch_enabled:
            raise ServiceError(
                status_code=503,
                code="storage_fetch_unavailable",
                message=(
                    "storage fetch requires SUPABASE_PROJECT_URL, "
                    "SUPABASE_SERVICE_ROLE_KEY and SUPABASE_STORAGE_BUCKET"
                ),
            )

        content_bytes = await self._download_supabase_object(bucket=bucket, path=source.path)
        self._enforce_size_limit(len(content_bytes))
        return LoadedDocument(
            source_type="storage",
            file_name=file_name,
            mime_type=mime_type,
            content_bytes=content_bytes,
            source_bucket=bucket,
            source_path=source.path,
            resolved_via="supabase_storage",
            sha256=hashlib.sha256(content_bytes).hexdigest(),
        )

    async def _download_supabase_object(self, *, bucket: str, path: str) -> bytes:
        object_path = quote(path, safe="/")
        url = (
            f"{self._settings.supabase_project_url.rstrip('/')}/storage/v1/object/"
            f"authenticated/{bucket}/{object_path}"
        )
        headers = {
            "Authorization": f"Bearer {self._settings.supabase_service_role_key}",
            "apikey": self._settings.supabase_service_role_key or "",
        }

        async with httpx.AsyncClient(
            timeout=self._settings.storage_request_timeout_seconds,
        ) as client:
            response = await client.get(url, headers=headers)

        if response.status_code == 404:
            raise ServiceError(
                status_code=404,
                code="storage_object_not_found",
                message=f"storage object not found: {bucket}/{path}",
            )

        if response.status_code >= 400:
            raise ServiceError(
                status_code=502,
                code="storage_fetch_failed",
                message=(
                    "failed to fetch object from Supabase Storage "
                    f"(status {response.status_code})"
                ),
            )

        return response.content

    def _enforce_size_limit(self, size: int) -> None:
        if size > self._settings.extraction_max_bytes:
            raise ServiceError(
                status_code=413,
                code="payload_too_large",
                message=(
                    "document exceeds extraction size limit "
                    f"({self._settings.extraction_max_bytes} bytes)"
                ),
            )


def infer_mime_type(provided_mime_type: str | None, file_name: str) -> str:
    if provided_mime_type and provided_mime_type.strip():
        return provided_mime_type.strip().lower()

    guessed_type, _ = mimetypes.guess_type(file_name)
    return (guessed_type or "application/octet-stream").lower()


def resolve_file_name(
    provided_file_name: str | None,
    path_hint: str | None,
    default_name: str,
) -> str:
    candidate = provided_file_name or (Path(path_hint).name if path_hint else None) or default_name
    return candidate.strip() or default_name
