CREATE TABLE IF NOT EXISTS public.storefront_session_events (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    shop_id UUID NOT NULL REFERENCES public.shops(id) ON DELETE CASCADE,
    conversation_id UUID,
    customer_id UUID,
    product_id UUID,
    widget_session_token TEXT NOT NULL,
    event_type TEXT NOT NULL,
    page_url TEXT,
    referrer_url TEXT,
    search_query TEXT,
    variant_reference TEXT,
    event_payload JSONB NOT NULL DEFAULT '{}'::jsonb,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (shop_id, id),
    CONSTRAINT storefront_session_events_conversation_same_shop_fk
        FOREIGN KEY (shop_id, conversation_id)
        REFERENCES public.conversations(shop_id, id)
        ON DELETE SET NULL,
    CONSTRAINT storefront_session_events_customer_same_shop_fk
        FOREIGN KEY (shop_id, customer_id)
        REFERENCES public.customers(shop_id, id)
        ON DELETE SET NULL,
    CONSTRAINT storefront_session_events_product_same_shop_fk
        FOREIGN KEY (shop_id, product_id)
        REFERENCES public.products(shop_id, id)
        ON DELETE SET NULL
);

CREATE INDEX IF NOT EXISTS idx_storefront_session_events_shop_session_created
    ON public.storefront_session_events (shop_id, widget_session_token, created_at DESC);

CREATE INDEX IF NOT EXISTS idx_storefront_session_events_shop_product_created
    ON public.storefront_session_events (shop_id, product_id, created_at DESC)
    WHERE product_id IS NOT NULL;
