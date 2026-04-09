from __future__ import annotations

from dataclasses import dataclass
import io
import json

from app.config import Settings
from app.models.api import ExtractionOptions
from app.services.html_text import strip_html_to_text
from app.services.loading import LoadedDocument
from app.services.normalization import normalize_text
from app.services.ocr import OCRProvider, OCRUnavailableError


@dataclass(slots=True)
class ExtractionOutcome:
    status: str
    extracted_text: str
    normalized_text: str
    warnings: list[str]
    extraction_method: str
    used_ocr: bool


class TextExtractionService:
    def __init__(self, settings: Settings, ocr_provider: OCRProvider) -> None:
        self._settings = settings
        self._ocr_provider = ocr_provider

    def readiness(self) -> tuple[bool, str]:
        return self._ocr_provider.readiness()

    async def extract(
        self,
        document: LoadedDocument,
        options: ExtractionOptions,
    ) -> ExtractionOutcome:
        warnings: list[str] = []
        extracted_text = ""
        extraction_method = "unsupported"
        document_kind = classify_document(document.file_name, document.mime_type)

        if document_kind == "text":
            extracted_text = decode_text_bytes(document.content_bytes)
            extraction_method = "text"
        elif document_kind == "json":
            extracted_text = extract_json_text(document.content_bytes)
            extraction_method = "json"
        elif document_kind == "html":
            extracted_text = extract_html_text(document.content_bytes)
            extraction_method = "html"
        elif document_kind == "pdf":
            extracted_text, pdf_warnings = extract_pdf_text(document.content_bytes)
            warnings.extend(pdf_warnings)
            extraction_method = "pdf"
        else:
            maybe_text = try_decode_text(document.content_bytes)
            if maybe_text is not None:
                extracted_text = maybe_text
                extraction_method = "text_fallback"

        normalized = normalize_text(extracted_text)
        used_ocr = False

        if not normalized and should_attempt_ocr(document_kind, options):
            try:
                extracted_text = await self._ocr_provider.extract_text(
                    content_bytes=document.content_bytes,
                    mime_type=document.mime_type,
                    file_name=document.file_name,
                    language_hint=options.ocr_language_hint,
                )
                normalized = normalize_text(extracted_text)
                extraction_method = "ocr"
                used_ocr = True
            except OCRUnavailableError as error:
                warnings.append(str(error))

        if not normalized and document_kind in {"image", "pdf"} and not warnings:
            warnings.append("document requires OCR but no text could be extracted")
        elif not normalized and document_kind == "binary":
            warnings.append("unsupported binary document format")

        status = "success" if normalized else "partial"
        return ExtractionOutcome(
            status=status,
            extracted_text=extracted_text,
            normalized_text=normalized,
            warnings=warnings,
            extraction_method=extraction_method,
            used_ocr=used_ocr,
        )


def classify_document(file_name: str, mime_type: str) -> str:
    lower_name = file_name.lower()
    lower_mime = mime_type.lower()

    if lower_mime in {"text/plain", "text/markdown", "text/csv"} or lower_name.endswith(
        (".txt", ".md", ".csv", ".log"),
    ):
        return "text"
    if lower_mime == "application/json" or lower_name.endswith(".json"):
        return "json"
    if lower_mime in {"text/html", "application/xhtml+xml"} or lower_name.endswith(
        (".html", ".htm"),
    ):
        return "html"
    if lower_mime == "application/pdf" or lower_name.endswith(".pdf"):
        return "pdf"
    if lower_mime.startswith("image/"):
        return "image"
    return "binary"


def decode_text_bytes(content_bytes: bytes) -> str:
    for encoding in ("utf-8", "utf-16", "latin-1"):
        try:
            return content_bytes.decode(encoding)
        except UnicodeDecodeError:
            continue
    return content_bytes.decode("utf-8", errors="replace")


def try_decode_text(content_bytes: bytes) -> str | None:
    decoded = content_bytes.decode("utf-8", errors="ignore")
    if not decoded:
        return None

    printable = sum(1 for character in decoded if character.isprintable() or character.isspace())
    if printable / max(len(decoded), 1) < 0.85:
        return None

    return decoded


def extract_json_text(content_bytes: bytes) -> str:
    loaded = json.loads(content_bytes.decode("utf-8"))
    chunks: list[str] = []
    _append_json_chunks(loaded, chunks, prefix=None)
    return "\n".join(chunks)


def _append_json_chunks(
    value: object,
    chunks: list[str],
    *,
    prefix: str | None,
) -> None:
    if isinstance(value, dict):
        for key, child in value.items():
            child_prefix = f"{prefix}.{key}" if prefix else str(key)
            _append_json_chunks(child, chunks, prefix=child_prefix)
        return

    if isinstance(value, list):
        for index, child in enumerate(value):
            child_prefix = f"{prefix}[{index}]" if prefix else f"[{index}]"
            _append_json_chunks(child, chunks, prefix=child_prefix)
        return

    if value is None:
        return

    rendered = str(value)
    chunks.append(f"{prefix}: {rendered}" if prefix else rendered)


def extract_html_text(content_bytes: bytes) -> str:
    return strip_html_to_text(decode_text_bytes(content_bytes))


def extract_pdf_text(content_bytes: bytes) -> tuple[str, list[str]]:
    try:
        from pypdf import PdfReader
    except ImportError:
        return "", ["pypdf is not installed; PDF text extraction unavailable"]

    reader = PdfReader(io.BytesIO(content_bytes))
    page_text = [page.extract_text() or "" for page in reader.pages]
    return "\n\n".join(page_text), []


def should_attempt_ocr(document_kind: str, options: ExtractionOptions) -> bool:
    return options.prefer_ocr or document_kind in {"image", "pdf"}
