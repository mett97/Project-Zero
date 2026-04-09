from __future__ import annotations

import asyncio
import logging
from pathlib import Path
import shutil
import subprocess
import tempfile

from app.config import Settings

LOGGER = logging.getLogger(__name__)


class OCRUnavailableError(RuntimeError):
    """Raised when OCR is requested but unavailable."""


class OCRProvider:
    provider_name = "disabled"

    def readiness(self) -> tuple[bool, str]:
        return True, "ocr disabled"

    async def extract_text(
        self,
        *,
        content_bytes: bytes,
        mime_type: str,
        file_name: str,
        language_hint: str | None,
    ) -> str:
        raise OCRUnavailableError("ocr provider is disabled")


class TesseractOCRProvider(OCRProvider):
    provider_name = "tesseract_cli"

    def __init__(self, settings: Settings) -> None:
        self._settings = settings

    def readiness(self) -> tuple[bool, str]:
        tesseract_path = shutil.which(self._settings.ocr_tesseract_bin)
        if tesseract_path is None:
            return False, f"{self._settings.ocr_tesseract_bin} not found"

        return True, f"using {tesseract_path}"

    async def extract_text(
        self,
        *,
        content_bytes: bytes,
        mime_type: str,
        file_name: str,
        language_hint: str | None,
    ) -> str:
        return await asyncio.to_thread(
            self._extract_text_blocking,
            content_bytes,
            mime_type,
            file_name,
            language_hint or self._settings.ocr_language,
        )

    def _extract_text_blocking(
        self,
        content_bytes: bytes,
        mime_type: str,
        file_name: str,
        language: str,
    ) -> str:
        if shutil.which(self._settings.ocr_tesseract_bin) is None:
            raise OCRUnavailableError(
                f"{self._settings.ocr_tesseract_bin} is not available",
            )

        suffix = Path(file_name).suffix or _suffix_for_mime_type(mime_type)
        with tempfile.TemporaryDirectory(prefix="docproc-ocr-") as temp_dir_name:
            temp_dir = Path(temp_dir_name)
            input_path = temp_dir / f"input{suffix}"
            input_path.write_bytes(content_bytes)

            if mime_type == "application/pdf":
                return self._extract_pdf_via_tesseract(temp_dir, input_path, language)

            return self._run_tesseract(input_path, language)

    def _extract_pdf_via_tesseract(
        self,
        temp_dir: Path,
        input_path: Path,
        language: str,
    ) -> str:
        if shutil.which(self._settings.ocr_pdftoppm_bin) is None:
            raise OCRUnavailableError(
                f"{self._settings.ocr_pdftoppm_bin} is required for PDF OCR",
            )

        output_prefix = temp_dir / "page"
        command = [
            self._settings.ocr_pdftoppm_bin,
            "-png",
            str(input_path),
            str(output_prefix),
        ]
        LOGGER.info("Running PDF rasterization command: %s", command)
        subprocess.run(
            command,
            check=True,
            capture_output=True,
            timeout=self._settings.ocr_timeout_seconds,
        )

        page_images = sorted(temp_dir.glob("page-*.png"))
        if not page_images:
            raise OCRUnavailableError("PDF OCR produced no rasterized pages")

        page_texts = [
            self._run_tesseract(page_image, language)
            for page_image in page_images
        ]
        return "\n\n".join(text for text in page_texts if text.strip())

    def _run_tesseract(self, input_path: Path, language: str) -> str:
        command = [
            self._settings.ocr_tesseract_bin,
            str(input_path),
            "stdout",
            "-l",
            language,
        ]
        LOGGER.info("Running OCR command: %s", command)
        completed = subprocess.run(
            command,
            check=True,
            capture_output=True,
            text=True,
            timeout=self._settings.ocr_timeout_seconds,
        )
        return completed.stdout


def build_ocr_provider(settings: Settings) -> OCRProvider:
    if settings.ocr_provider == "tesseract_cli":
        return TesseractOCRProvider(settings)
    return OCRProvider()


def _suffix_for_mime_type(mime_type: str) -> str:
    return {
        "application/pdf": ".pdf",
        "image/jpeg": ".jpg",
        "image/png": ".png",
        "image/webp": ".webp",
        "image/tiff": ".tiff",
    }.get(mime_type, ".bin")
