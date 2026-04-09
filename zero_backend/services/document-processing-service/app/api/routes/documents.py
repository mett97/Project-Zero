from __future__ import annotations

from typing import TYPE_CHECKING

from fastapi import APIRouter, Depends, Request

from app.models.api import ExtractDocumentRequest, ExtractDocumentResponse
from app.security import require_internal_bearer

if TYPE_CHECKING:
    from app.bootstrap import ServiceContainer

router = APIRouter(tags=["documents"])


def get_container(request: Request) -> "ServiceContainer":
    return request.app.state.container


@router.post(
    "/documents/extract",
    response_model=ExtractDocumentResponse,
    dependencies=[Depends(require_internal_bearer)],
)
async def extract_document(
    payload: ExtractDocumentRequest,
    request: Request,
) -> ExtractDocumentResponse:
    container = get_container(request)
    return await container.document_processing.process(payload)


@router.post(
    "/v1/attachments/process",
    response_model=ExtractDocumentResponse,
    dependencies=[Depends(require_internal_bearer)],
)
async def process_attachment_alias(
    payload: ExtractDocumentRequest,
    request: Request,
) -> ExtractDocumentResponse:
    container = get_container(request)
    return await container.document_processing.process(payload)
