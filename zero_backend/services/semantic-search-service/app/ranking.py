from __future__ import annotations

from dataclasses import dataclass
import re

from app.models import SemanticSearchProduct

TOKEN_RE = re.compile(r"[a-zA-Z0-9_]+")


@dataclass(slots=True)
class SearchCandidate:
    product_id: str
    shopify_product_id: str
    title: str
    handle: str | None
    vendor: str | None
    category: str | None
    available_for_sale: bool
    price_min_amount: float | None
    price_max_amount: float | None
    currency_code: str | None
    image_url: str | None
    online_store_url: str | None
    tags: list[str]
    distance: float


def rank_candidate(query_text: str, candidate: SearchCandidate) -> SemanticSearchProduct:
    similarity_score = max(0.0, 1.0 - candidate.distance)
    query_tokens = set(TOKEN_RE.findall(query_text.lower()))
    title_tokens = set(TOKEN_RE.findall(candidate.title.lower()))
    tag_tokens = {token.lower() for token in candidate.tags}

    lexical_overlap = len(query_tokens & title_tokens)
    tag_overlap = len(query_tokens & tag_tokens)
    availability_boost = 0.05 if candidate.available_for_sale else 0.0
    lexical_boost = min(0.1, lexical_overlap * 0.02 + tag_overlap * 0.01)
    ranking_score = round(similarity_score + availability_boost + lexical_boost, 6)

    if lexical_overlap:
        match_reason = "title overlap with semantic match"
    elif tag_overlap:
        match_reason = "tag overlap with semantic match"
    elif candidate.available_for_sale:
        match_reason = "semantic match and in stock"
    else:
        match_reason = "semantic match"

    return SemanticSearchProduct(
        product_id=candidate.product_id,
        shopify_product_id=candidate.shopify_product_id,
        title=candidate.title,
        handle=candidate.handle,
        vendor=candidate.vendor,
        category=candidate.category,
        available_for_sale=candidate.available_for_sale,
        price_min_amount=candidate.price_min_amount,
        price_max_amount=candidate.price_max_amount,
        currency_code=candidate.currency_code,
        image_url=candidate.image_url,
        online_store_url=candidate.online_store_url,
        tags=candidate.tags,
        similarity_score=round(similarity_score, 6),
        ranking_score=ranking_score,
        match_reason=match_reason,
    )
