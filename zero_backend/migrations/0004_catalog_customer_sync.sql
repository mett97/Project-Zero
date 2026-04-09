ALTER TABLE public.customers
    ADD COLUMN IF NOT EXISTS order_count INTEGER NOT NULL DEFAULT 0,
    ADD COLUMN IF NOT EXISTS total_spent_amount NUMERIC(12, 2),
    ADD COLUMN IF NOT EXISTS total_spent_currency_code TEXT,
    ADD COLUMN IF NOT EXISTS shopify_updated_at TIMESTAMPTZ;

CREATE INDEX IF NOT EXISTS idx_customers_shop_updated_at
    ON public.customers (shop_id, updated_at DESC)
    WHERE deleted_at IS NULL;

CREATE INDEX IF NOT EXISTS idx_customers_shop_shopify_updated_at
    ON public.customers (shop_id, shopify_updated_at DESC NULLS LAST)
    WHERE deleted_at IS NULL;

CREATE INDEX IF NOT EXISTS idx_product_collections_shop_title
    ON public.product_collections (shop_id, lower(title))
    WHERE archived_at IS NULL;

CREATE INDEX IF NOT EXISTS idx_products_shop_title
    ON public.products (shop_id, lower(title))
    WHERE archived_at IS NULL;
