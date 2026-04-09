from __future__ import annotations

import base64
from pathlib import Path

from fastapi.testclient import TestClient

from app.config import get_settings
from app.main import create_app


def build_client(monkeypatch, **overrides: str) -> TestClient:
    base_env = {
        "SERVICE_ENV": "test",
        "INTERNAL_AI_AUTH_TOKEN": "test-token",
        "OCR_PROVIDER": "disabled",
        "SUPABASE_STORAGE_BUCKET": "chat-attachments",
    }
    base_env.update(overrides)

    for key, value in base_env.items():
        monkeypatch.setenv(key, value)

    get_settings.cache_clear()
    return TestClient(create_app())


def auth_headers() -> dict[str, str]:
    return {"Authorization": "Bearer test-token"}


def test_health_endpoints(monkeypatch) -> None:
    client = build_client(monkeypatch)

    live = client.get("/health/live")
    ready = client.get("/health/ready")

    assert live.status_code == 200
    assert live.json()["status"] == "ok"
    assert ready.status_code == 200
    assert ready.json()["status"] == "ready"


def test_documents_extract_requires_bearer_token(monkeypatch) -> None:
    client = build_client(monkeypatch)

    response = client.post(
        "/documents/extract",
        json={
            "source": {
                "source_type": "inline",
                "text_content": "hello",
                "file_name": "note.txt",
            }
        },
    )

    assert response.status_code == 401
    assert response.json()["code"] == "unauthorized"


def test_inline_text_extraction(monkeypatch) -> None:
    client = build_client(monkeypatch)

    response = client.post(
        "/documents/extract",
        headers=auth_headers(),
        json={
            "document_id": "doc-1",
            "source": {
                "source_type": "inline",
                "text_content": "Hello   world\\n\\nSecond line",
                "file_name": "note.txt",
                "mime_type": "text/plain",
            }
        },
    )

    assert response.status_code == 200
    payload = response.json()
    assert payload["document_id"] == "doc-1"
    assert payload["status"] == "success"
    assert payload["normalized_text"] == "Hello world\n\nSecond line"
    assert payload["metadata"]["extraction_method"] == "text"


def test_json_extraction_compatibility_alias(monkeypatch) -> None:
    client = build_client(monkeypatch)

    response = client.post(
        "/v1/attachments/process",
        headers=auth_headers(),
        json={
            "attachment_id": "att-1",
            "text_content": '{"customer":{"email":"demo@example.com"},"tags":["vip","repeat"]}',
            "file_name": "customer.json",
            "mime_type": "application/json",
        },
    )

    assert response.status_code == 200
    payload = response.json()
    assert payload["document_id"] == "att-1"
    assert "customer.email: demo@example.com" in payload["normalized_text"]
    assert "tags[0]: vip" in payload["normalized_text"]


def test_html_extraction(monkeypatch) -> None:
    client = build_client(monkeypatch)

    response = client.post(
        "/documents/extract",
        headers=auth_headers(),
        json={
            "source": {
                "source_type": "inline",
                "text_content": "<html><body><h1>Title</h1><p>Hello <b>world</b></p></body></html>",
                "file_name": "page.html",
                "mime_type": "text/html",
            }
        },
    )

    assert response.status_code == 200
    payload = response.json()
    assert payload["normalized_text"] == "Title\n\nHello world"
    assert payload["metadata"]["extraction_method"] == "html"


def test_storage_local_file_extraction(monkeypatch, tmp_path: Path) -> None:
    local_file = tmp_path / "sample.txt"
    local_file.write_text("Local file content\n\nWith spacing", encoding="utf-8")
    client = build_client(monkeypatch)

    response = client.post(
        "/documents/extract",
        headers=auth_headers(),
        json={
            "bucket": "chat-attachments",
            "path": "shops/shop-a/sample.txt",
            "local_file_path": str(local_file),
            "file_name": "sample.txt",
            "mime_type": "text/plain",
        },
    )

    assert response.status_code == 200
    payload = response.json()
    assert payload["source"]["resolved_via"] == "local_file"
    assert payload["normalized_text"] == "Local file content\n\nWith spacing"


def test_image_without_ocr_returns_partial(monkeypatch) -> None:
    image_bytes = base64.b64encode(b"\x89PNG\r\n\x1a\nnot-a-real-image").decode("ascii")
    client = build_client(monkeypatch)

    response = client.post(
        "/documents/extract",
        headers=auth_headers(),
        json={
            "source": {
                "source_type": "inline",
                "base64_content": image_bytes,
                "file_name": "image.png",
                "mime_type": "image/png",
            }
        },
    )

    assert response.status_code == 200
    payload = response.json()
    assert payload["status"] == "partial"
    assert payload["warnings"]
