from __future__ import annotations

from typing import Annotated, Literal

from pydantic import AliasChoices, BaseModel, ConfigDict, Field, model_validator


class ComponentStatus(BaseModel):
    name: str
    ok: bool
    detail: str | None = None


class LiveHealthResponse(BaseModel):
    status: Literal["ok"]
    service: str
    environment: str


class ReadyHealthResponse(BaseModel):
    status: Literal["ready", "degraded"]
    service: str
    environment: str
    checks: list[ComponentStatus]


class ExtractionOptions(BaseModel):
    prefer_ocr: bool = False
    ocr_language_hint: str | None = None


class InlineDocumentSource(BaseModel):
    source_type: Literal["inline"]
    file_name: str | None = None
    mime_type: str | None = None
    text_content: str | None = None
    base64_content: str | None = None
    encoding: str | None = None

    @model_validator(mode="after")
    def validate_payload(self) -> "InlineDocumentSource":
        if bool(self.text_content) == bool(self.base64_content):
            raise ValueError(
                "inline source requires exactly one of text_content or base64_content",
            )
        return self


class StorageDocumentSource(BaseModel):
    source_type: Literal["storage"]
    bucket: str | None = None
    path: str
    file_name: str | None = None
    mime_type: str | None = None
    local_file_path: str | None = None


DocumentSource = Annotated[
    InlineDocumentSource | StorageDocumentSource,
    Field(discriminator="source_type"),
]


class ExtractDocumentRequest(BaseModel):
    model_config = ConfigDict(populate_by_name=True, extra="ignore")

    document_id: str | None = Field(
        default=None,
        validation_alias=AliasChoices("document_id", "attachment_id"),
    )
    source: DocumentSource | None = None
    file_name: str | None = None
    mime_type: str | None = None
    text_content: str | None = None
    base64_content: str | None = None
    encoding: str | None = None
    bucket: str | None = None
    path: str | None = Field(
        default=None,
        validation_alias=AliasChoices("path", "storage_path"),
    )
    local_file_path: str | None = None
    options: ExtractionOptions = Field(default_factory=ExtractionOptions)

    @model_validator(mode="after")
    def normalize_source(self) -> "ExtractDocumentRequest":
        if self.source is not None:
            return self

        if self.path:
            self.source = StorageDocumentSource(
                source_type="storage",
                bucket=self.bucket,
                path=self.path,
                file_name=self.file_name,
                mime_type=self.mime_type,
                local_file_path=self.local_file_path,
            )
            return self

        if self.text_content is not None or self.base64_content is not None:
            self.source = InlineDocumentSource(
                source_type="inline",
                file_name=self.file_name,
                mime_type=self.mime_type,
                text_content=self.text_content,
                base64_content=self.base64_content,
                encoding=self.encoding,
            )
            return self

        raise ValueError(
            "request must include source or a compatible legacy inline/storage payload",
        )


class ExtractionSourceInfo(BaseModel):
    source_type: Literal["inline", "storage"]
    file_name: str | None = None
    mime_type: str | None = None
    bucket: str | None = None
    path: str | None = None
    resolved_via: Literal["inline", "local_file", "supabase_storage"] | None = None


class ExtractionMetadata(BaseModel):
    content_bytes: int
    extracted_text_length: int
    normalized_text_length: int
    extraction_method: str
    used_ocr: bool
    sha256: str


class ExtractDocumentResponse(BaseModel):
    document_id: str | None = None
    status: Literal["success", "partial"]
    source: ExtractionSourceInfo
    extracted_text: str
    normalized_text: str
    warnings: list[str] = Field(default_factory=list)
    metadata: ExtractionMetadata
