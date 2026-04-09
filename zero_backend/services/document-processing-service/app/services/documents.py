from __future__ import annotations

from app.config import Settings
from app.models.api import (
    ComponentStatus,
    ExtractDocumentRequest,
    ExtractDocumentResponse,
    ExtractionMetadata,
    ExtractionSourceInfo,
    ReadyHealthResponse,
)
from app.services.extraction import TextExtractionService
from app.services.loading import DocumentLoader


class DocumentProcessingService:
    def __init__(
        self,
        settings: Settings,
        loader: DocumentLoader,
        extractor: TextExtractionService,
    ) -> None:
        self._settings = settings
        self._loader = loader
        self._extractor = extractor

    def readiness(self) -> ReadyHealthResponse:
        ocr_ok, ocr_detail = self._extractor.readiness()
        checks = [
            ComponentStatus(
                name="internal_bearer_auth",
                ok=self._settings.auth_enabled,
                detail=None
                if self._settings.auth_enabled
                else "INTERNAL_AI_AUTH_TOKEN is not configured",
            ),
            ComponentStatus(
                name="supabase_storage_fetch",
                ok=True,
                detail="enabled"
                if self._settings.storage_fetch_enabled
                else "disabled; local_file_path fallback only",
            ),
            ComponentStatus(
                name="ocr_provider",
                ok=ocr_ok,
                detail=ocr_detail,
            ),
        ]
        status = "ready" if all(check.ok for check in checks[:1] + checks[2:3]) else "degraded"

        return ReadyHealthResponse(
            status=status,
            service=self._settings.service_name,
            environment=self._settings.service_env,
            checks=checks,
        )

    async def process(self, request: ExtractDocumentRequest) -> ExtractDocumentResponse:
        source = request.source
        assert source is not None

        if source.source_type == "inline":
            loaded = await self._loader.load_inline(source)
        else:
            loaded = await self._loader.load_storage(source)

        outcome = await self._extractor.extract(loaded, request.options)

        return ExtractDocumentResponse(
            document_id=request.document_id,
            status=outcome.status,
            source=ExtractionSourceInfo(
                source_type=loaded.source_type,
                file_name=loaded.file_name,
                mime_type=loaded.mime_type,
                bucket=loaded.source_bucket,
                path=loaded.source_path,
                resolved_via=loaded.resolved_via,
            ),
            extracted_text=outcome.extracted_text,
            normalized_text=outcome.normalized_text,
            warnings=outcome.warnings,
            metadata=ExtractionMetadata(
                content_bytes=len(loaded.content_bytes),
                extracted_text_length=len(outcome.extracted_text),
                normalized_text_length=len(outcome.normalized_text),
                extraction_method=outcome.extraction_method,
                used_ocr=outcome.used_ocr,
                sha256=loaded.sha256,
            ),
        )
