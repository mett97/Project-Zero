from __future__ import annotations

import unittest

try:
    from app.ranking import SearchCandidate, rank_candidate
except ModuleNotFoundError as import_error:  # pragma: no cover - environment dependent
    SearchCandidate = None
    rank_candidate = None
    IMPORT_ERROR = import_error
else:
    IMPORT_ERROR = None


@unittest.skipIf(IMPORT_ERROR is not None, f"missing dependency: {IMPORT_ERROR}")
class SemanticSearchTests(unittest.TestCase):
    def test_ranking_prefers_lexical_and_available_matches(self) -> None:
        candidate = SearchCandidate(
            product_id="p-1",
            shopify_product_id="gid://shopify/Product/1",
            title="Air Runner",
            handle="air-runner",
            vendor="Acme",
            category="Running",
            available_for_sale=True,
            price_min_amount=89.0,
            price_max_amount=99.0,
            currency_code="EUR",
            image_url=None,
            online_store_url=None,
            tags=["sport", "runner"],
            distance=0.2,
        )

        ranked = rank_candidate("runner shoes", candidate)

        self.assertGreater(ranked.ranking_score, ranked.similarity_score)
        self.assertEqual(ranked.match_reason, "title overlap with semantic match")


if __name__ == "__main__":
    unittest.main()
