from __future__ import annotations

import re
from collections.abc import Iterable

from app.models import ProductEmbeddingInput, VariantEmbeddingInput

HTML_RE = re.compile(r"<[^>]+>")
SPACE_RE = re.compile(r"\s+")


def build_canonical_product_text(product: ProductEmbeddingInput) -> str:
    sections: list[str] = []

    sections.extend(
        _labelled_values(
            [
                ("title", product.title),
                ("handle", product.handle),
                ("vendor", product.vendor),
                ("product_type", product.product_type),
                ("category", product.category),
                ("description", _normalize_html(product.body_html)),
            ]
        )
    )

    if product.tags:
        sections.append(f"tags: {', '.join(_clean_values(product.tags))}")

    metafield_lines = _metafield_lines(product.metafields)
    if metafield_lines:
        sections.append("product_metafields: " + " | ".join(metafield_lines))

    variant_lines = [_variant_line(variant) for variant in product.variants]
    variant_lines = [line for line in variant_lines if line]
    if variant_lines:
        sections.append("variants: " + " || ".join(variant_lines))

    canonical_text = " \n".join(section for section in sections if section)
    return SPACE_RE.sub(" ", canonical_text).strip()


def _variant_line(variant: VariantEmbeddingInput) -> str:
    sections = _labelled_values(
        [
            ("title", variant.title),
            ("sku", variant.sku),
            ("available", str(variant.available_for_sale).lower() if variant.available_for_sale is not None else None),
            ("price", _format_price(variant.price_amount, variant.currency_code)),
        ]
    )
    metafield_lines = _metafield_lines(variant.metafields)
    if metafield_lines:
        sections.append("metafields: " + " | ".join(metafield_lines))
    return " ; ".join(sections)


def _format_price(amount: float | None, currency_code: str | None) -> str | None:
    if amount is None:
        return None
    if currency_code:
        return f"{amount:.2f} {currency_code}"
    return f"{amount:.2f}"


def _labelled_values(values: Iterable[tuple[str, str | None]]) -> list[str]:
    parts: list[str] = []
    for label, value in values:
        normalized = _normalize_text(value)
        if normalized:
            parts.append(f"{label}: {normalized}")
    return parts


def _metafield_lines(metafields: dict[str, object]) -> list[str]:
    lines: list[str] = []
    for key in sorted(metafields.keys()):
        value = metafields.get(key)
        normalized = _normalize_text(_flatten_value(value))
        if normalized:
            lines.append(f"{key}={normalized}")
    return lines


def _flatten_value(value: object) -> str | None:
    if value is None:
        return None
    if isinstance(value, dict):
        if "value" in value:
            return _flatten_value(value["value"])
        return " ".join(
            filter(
                None,
                (_flatten_value(item_value) for item_value in value.values()),
            )
        )
    if isinstance(value, (list, tuple, set)):
        return " ".join(filter(None, (_flatten_value(item) for item in value)))
    return str(value)


def _normalize_html(value: str | None) -> str | None:
    if not value:
        return None
    return _normalize_text(HTML_RE.sub(" ", value))


def _normalize_text(value: str | None) -> str | None:
    if value is None:
        return None
    normalized = SPACE_RE.sub(" ", value).strip()
    return normalized or None


def _clean_values(values: Iterable[str]) -> list[str]:
    return [clean for clean in (_normalize_text(value) for value in values) if clean]
