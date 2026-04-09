CREATE SCHEMA IF NOT EXISTS app;

DO $$
BEGIN
    IF NOT EXISTS (SELECT 1 FROM pg_type WHERE typname = 'conversation_status') THEN
        CREATE TYPE conversation_status AS ENUM ('waiting', 'assigned', 'closed');
    END IF;

    IF NOT EXISTS (SELECT 1 FROM pg_type WHERE typname = 'sender_type') THEN
        CREATE TYPE sender_type AS ENUM ('customer', 'operator', 'system', 'ai');
    END IF;

    IF NOT EXISTS (SELECT 1 FROM pg_type WHERE typname = 'message_type') THEN
        CREATE TYPE message_type AS ENUM ('text', 'attachment', 'product_cards', 'system_event');
    END IF;

    IF NOT EXISTS (SELECT 1 FROM pg_type WHERE typname = 'shop_status') THEN
        CREATE TYPE shop_status AS ENUM ('installing', 'active', 'suspended', 'uninstalled');
    END IF;

    IF NOT EXISTS (SELECT 1 FROM pg_type WHERE typname = 'webhook_status') THEN
        CREATE TYPE webhook_status AS ENUM ('received', 'processing', 'processed', 'failed', 'ignored');
    END IF;

    IF NOT EXISTS (SELECT 1 FROM pg_type WHERE typname = 'ai_request_status') THEN
        CREATE TYPE ai_request_status AS ENUM ('queued', 'processing', 'succeeded', 'failed', 'cancelled');
    END IF;
END
$$;

CREATE OR REPLACE FUNCTION app.current_jwt_claims()
RETURNS JSONB
LANGUAGE sql
STABLE
AS $$
    SELECT COALESCE(
        NULLIF(current_setting('request.jwt.claims', true), '')::jsonb,
        '{}'::jsonb
    );
$$;

CREATE OR REPLACE FUNCTION app.current_shop_id()
RETURNS uuid
LANGUAGE plpgsql
STABLE
AS $$
DECLARE
    setting_value TEXT;
    claim_value TEXT;
    claims JSONB;
BEGIN
    setting_value := NULLIF(current_setting('app.current_shop_id', true), '');
    IF setting_value IS NOT NULL THEN
        RETURN setting_value::uuid;
    END IF;

    claims := app.current_jwt_claims();
    claim_value := NULLIF(claims ->> 'shop_id', '');

    IF claim_value IS NULL THEN
        claim_value := NULLIF(claims -> 'app_metadata' ->> 'shop_id', '');
    END IF;

    IF claim_value IS NULL THEN
        RETURN NULL;
    END IF;

    RETURN claim_value::uuid;
EXCEPTION
    WHEN OTHERS THEN
        RETURN NULL;
END;
$$;

CREATE OR REPLACE FUNCTION app.current_operator_id()
RETURNS uuid
LANGUAGE plpgsql
STABLE
AS $$
DECLARE
    setting_value TEXT;
    claim_value TEXT;
    claims JSONB;
BEGIN
    setting_value := NULLIF(current_setting('app.current_operator_id', true), '');
    IF setting_value IS NOT NULL THEN
        RETURN setting_value::uuid;
    END IF;

    claims := app.current_jwt_claims();
    claim_value := NULLIF(claims ->> 'operator_id', '');

    IF claim_value IS NULL THEN
        claim_value := NULLIF(claims -> 'app_metadata' ->> 'operator_id', '');
    END IF;

    IF claim_value IS NULL THEN
        RETURN NULL;
    END IF;

    RETURN claim_value::uuid;
EXCEPTION
    WHEN OTHERS THEN
        RETURN NULL;
END;
$$;

CREATE OR REPLACE FUNCTION app.touch_updated_at()
RETURNS trigger
LANGUAGE plpgsql
AS $$
BEGIN
    NEW.updated_at := now();
    RETURN NEW;
END;
$$;

CREATE OR REPLACE FUNCTION app.sync_product_search_fields()
RETURNS trigger
LANGUAGE plpgsql
AS $$
DECLARE
    normalized_body TEXT;
    normalized_tags TEXT;
BEGIN
    normalized_body := regexp_replace(COALESCE(NEW.body_html, ''), '<[^>]+>', ' ', 'g');
    normalized_tags := COALESCE(array_to_string(NEW.tags, ' '), '');

    IF NULLIF(btrim(COALESCE(NEW.source_text, '')), '') IS NULL THEN
        NEW.source_text := btrim(
            concat_ws(
                ' ',
                NEW.title,
                NEW.vendor,
                NEW.product_type,
                NEW.category,
                normalized_body,
                normalized_tags
            )
        );
    END IF;

    NEW.search_document := to_tsvector(
        'simple',
        concat_ws(
            ' ',
            COALESCE(NEW.title, ''),
            COALESCE(NEW.handle, ''),
            COALESCE(NEW.vendor, ''),
            COALESCE(NEW.product_type, ''),
            COALESCE(NEW.category, ''),
            normalized_body,
            normalized_tags,
            COALESCE(NEW.source_text, '')
        )
    );

    RETURN NEW;
END;
$$;

CREATE OR REPLACE FUNCTION app.sync_conversation_from_message()
RETURNS trigger
LANGUAGE plpgsql
AS $$
BEGIN
    UPDATE public.conversations
    SET
        last_message_at = GREATEST(COALESCE(last_message_at, NEW.sent_at), NEW.sent_at),
        last_customer_message_at = CASE
            WHEN NEW.sender_type = 'customer' THEN NEW.sent_at
            ELSE last_customer_message_at
        END,
        last_operator_message_at = CASE
            WHEN NEW.sender_type IN ('operator', 'ai') THEN NEW.sent_at
            ELSE last_operator_message_at
        END,
        last_message_preview = CASE NEW.message_type
            WHEN 'text' THEN LEFT(COALESCE(NEW.body_text, ''), 160)
            WHEN 'attachment' THEN '[attachment]'
            WHEN 'product_cards' THEN '[product_cards]'
            ELSE '[system_event]'
        END,
        unread_count_operator = CASE
            WHEN NEW.sender_type = 'customer' THEN unread_count_operator + 1
            ELSE unread_count_operator
        END,
        unread_count_customer = CASE
            WHEN NEW.sender_type IN ('operator', 'ai') THEN unread_count_customer + 1
            ELSE unread_count_customer
        END,
        status = CASE
            WHEN status = 'closed' THEN status
            WHEN NEW.sender_type = 'customer' AND assigned_operator_id IS NULL THEN 'waiting'::conversation_status
            WHEN NEW.sender_type IN ('operator', 'ai') AND assigned_operator_id IS NOT NULL THEN 'assigned'::conversation_status
            ELSE status
        END,
        updated_at = now()
    WHERE id = NEW.conversation_id
      AND shop_id = NEW.shop_id;

    RETURN NEW;
END;
$$;

ALTER TABLE public.shops
    ADD COLUMN IF NOT EXISTS shopify_shop_id TEXT,
    ADD COLUMN IF NOT EXISTS status shop_status NOT NULL DEFAULT 'installing',
    ADD COLUMN IF NOT EXISTS shop_name TEXT,
    ADD COLUMN IF NOT EXISTS shop_email TEXT,
    ADD COLUMN IF NOT EXISTS shop_owner_name TEXT,
    ADD COLUMN IF NOT EXISTS timezone TEXT,
    ADD COLUMN IF NOT EXISTS currency_code TEXT,
    ADD COLUMN IF NOT EXISTS locale TEXT,
    ADD COLUMN IF NOT EXISTS shopify_plan_name TEXT,
    ADD COLUMN IF NOT EXISTS access_token_encrypted TEXT,
    ADD COLUMN IF NOT EXISTS scopes TEXT[] NOT NULL DEFAULT '{}',
    ADD COLUMN IF NOT EXISTS installation_payload JSONB NOT NULL DEFAULT '{}'::jsonb,
    ADD COLUMN IF NOT EXISTS settings JSONB NOT NULL DEFAULT '{}'::jsonb,
    ADD COLUMN IF NOT EXISTS last_catalog_sync_at TIMESTAMPTZ,
    ADD COLUMN IF NOT EXISTS last_customer_sync_at TIMESTAMPTZ;

DO $$
BEGIN
    IF NOT EXISTS (
        SELECT 1
        FROM pg_constraint
        WHERE conname = 'shops_active_access_token_required'
    ) THEN
        ALTER TABLE public.shops
            ADD CONSTRAINT shops_active_access_token_required
            CHECK (status <> 'active' OR access_token_encrypted IS NOT NULL);
    END IF;
END
$$;

CREATE UNIQUE INDEX IF NOT EXISTS idx_shops_shopify_shop_id
    ON public.shops (shopify_shop_id)
    WHERE shopify_shop_id IS NOT NULL;

CREATE INDEX IF NOT EXISTS idx_shops_status
    ON public.shops (status, updated_at DESC);

CREATE TABLE IF NOT EXISTS public.operators (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    shop_id UUID NOT NULL REFERENCES public.shops(id) ON DELETE CASCADE,
    supabase_user_id UUID,
    email TEXT NOT NULL,
    full_name TEXT,
    role_name TEXT NOT NULL DEFAULT 'agent',
    is_active BOOLEAN NOT NULL DEFAULT TRUE,
    last_seen_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (shop_id, id),
    UNIQUE (shop_id, email)
);

CREATE UNIQUE INDEX IF NOT EXISTS idx_operators_shop_supabase_user
    ON public.operators (shop_id, supabase_user_id)
    WHERE supabase_user_id IS NOT NULL;

CREATE INDEX IF NOT EXISTS idx_operators_shop_active_last_seen
    ON public.operators (shop_id, is_active, last_seen_at DESC);

CREATE TABLE IF NOT EXISTS public.customers (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    shop_id UUID NOT NULL REFERENCES public.shops(id) ON DELETE CASCADE,
    shopify_customer_id TEXT NOT NULL,
    email TEXT,
    first_name TEXT,
    last_name TEXT,
    phone TEXT,
    accepts_marketing BOOLEAN NOT NULL DEFAULT FALSE,
    tags TEXT[] NOT NULL DEFAULT '{}',
    default_address JSONB NOT NULL DEFAULT '{}'::jsonb,
    customer_payload JSONB NOT NULL DEFAULT '{}'::jsonb,
    last_seen_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    deleted_at TIMESTAMPTZ,
    UNIQUE (shop_id, id),
    UNIQUE (shop_id, shopify_customer_id)
);

CREATE INDEX IF NOT EXISTS idx_customers_shop_email
    ON public.customers (shop_id, lower(email))
    WHERE email IS NOT NULL;

CREATE INDEX IF NOT EXISTS idx_customers_shop_phone
    ON public.customers (shop_id, phone)
    WHERE phone IS NOT NULL;

CREATE INDEX IF NOT EXISTS idx_customers_tags
    ON public.customers USING GIN (tags);

CREATE TABLE IF NOT EXISTS public.conversations (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    shop_id UUID NOT NULL REFERENCES public.shops(id) ON DELETE CASCADE,
    customer_id UUID REFERENCES public.customers(id) ON DELETE SET NULL,
    assigned_operator_id UUID REFERENCES public.operators(id) ON DELETE SET NULL,
    status conversation_status NOT NULL DEFAULT 'waiting',
    channel TEXT NOT NULL DEFAULT 'web_widget',
    subject TEXT,
    last_message_preview TEXT,
    priority SMALLINT NOT NULL DEFAULT 0,
    unread_count_operator INTEGER NOT NULL DEFAULT 0,
    unread_count_customer INTEGER NOT NULL DEFAULT 0,
    last_message_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    last_customer_message_at TIMESTAMPTZ,
    last_operator_message_at TIMESTAMPTZ,
    conversation_payload JSONB NOT NULL DEFAULT '{}'::jsonb,
    closed_at TIMESTAMPTZ,
    archived_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (shop_id, id),
    CONSTRAINT conversations_customer_same_shop_fk
        FOREIGN KEY (shop_id, customer_id)
        REFERENCES public.customers(shop_id, id)
        ON DELETE SET NULL,
    CONSTRAINT conversations_assigned_operator_same_shop_fk
        FOREIGN KEY (shop_id, assigned_operator_id)
        REFERENCES public.operators(shop_id, id)
        ON DELETE SET NULL
);

CREATE INDEX IF NOT EXISTS idx_conversations_shop_status_last_message
    ON public.conversations (shop_id, status, last_message_at DESC)
    WHERE archived_at IS NULL;

CREATE INDEX IF NOT EXISTS idx_conversations_shop_assigned_status
    ON public.conversations (shop_id, assigned_operator_id, status, last_message_at DESC)
    WHERE archived_at IS NULL;

CREATE INDEX IF NOT EXISTS idx_conversations_shop_customer
    ON public.conversations (shop_id, customer_id, last_message_at DESC);

CREATE INDEX IF NOT EXISTS idx_conversations_shop_unread_operator
    ON public.conversations (shop_id, unread_count_operator DESC, last_message_at DESC)
    WHERE archived_at IS NULL;

CREATE TABLE IF NOT EXISTS public.messages (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    shop_id UUID NOT NULL REFERENCES public.shops(id) ON DELETE CASCADE,
    conversation_id UUID NOT NULL REFERENCES public.conversations(id) ON DELETE CASCADE,
    customer_id UUID REFERENCES public.customers(id) ON DELETE SET NULL,
    operator_id UUID REFERENCES public.operators(id) ON DELETE SET NULL,
    sender_type sender_type NOT NULL,
    message_type message_type NOT NULL,
    body_text TEXT,
    payload JSONB NOT NULL DEFAULT '{}'::jsonb,
    metadata JSONB NOT NULL DEFAULT '{}'::jsonb,
    client_message_id UUID,
    sent_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    edited_at TIMESTAMPTZ,
    deleted_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (shop_id, id),
    CONSTRAINT messages_conversation_same_shop_fk
        FOREIGN KEY (shop_id, conversation_id)
        REFERENCES public.conversations(shop_id, id)
        ON DELETE CASCADE,
    CONSTRAINT messages_customer_same_shop_fk
        FOREIGN KEY (shop_id, customer_id)
        REFERENCES public.customers(shop_id, id)
        ON DELETE SET NULL,
    CONSTRAINT messages_operator_same_shop_fk
        FOREIGN KEY (shop_id, operator_id)
        REFERENCES public.operators(shop_id, id)
        ON DELETE SET NULL
);

CREATE UNIQUE INDEX IF NOT EXISTS idx_messages_shop_client_message_id
    ON public.messages (shop_id, client_message_id)
    WHERE client_message_id IS NOT NULL;

CREATE INDEX IF NOT EXISTS idx_messages_shop_conversation_sent_at
    ON public.messages (shop_id, conversation_id, sent_at DESC)
    WHERE deleted_at IS NULL;

CREATE INDEX IF NOT EXISTS idx_messages_shop_created_at
    ON public.messages (shop_id, created_at DESC);

CREATE TABLE IF NOT EXISTS public.attachments (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    shop_id UUID NOT NULL REFERENCES public.shops(id) ON DELETE CASCADE,
    conversation_id UUID NOT NULL REFERENCES public.conversations(id) ON DELETE CASCADE,
    message_id UUID NOT NULL REFERENCES public.messages(id) ON DELETE CASCADE,
    storage_provider TEXT NOT NULL DEFAULT 'supabase',
    storage_bucket TEXT NOT NULL,
    storage_path TEXT NOT NULL,
    public_url TEXT,
    file_name TEXT NOT NULL,
    mime_type TEXT NOT NULL,
    size_bytes BIGINT NOT NULL CHECK (size_bytes >= 0),
    width_px INTEGER,
    height_px INTEGER,
    checksum_sha256 TEXT,
    attachment_payload JSONB NOT NULL DEFAULT '{}'::jsonb,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (shop_id, id),
    UNIQUE (shop_id, storage_bucket, storage_path),
    CONSTRAINT attachments_conversation_same_shop_fk
        FOREIGN KEY (shop_id, conversation_id)
        REFERENCES public.conversations(shop_id, id)
        ON DELETE CASCADE,
    CONSTRAINT attachments_message_same_shop_fk
        FOREIGN KEY (shop_id, message_id)
        REFERENCES public.messages(shop_id, id)
        ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS idx_attachments_shop_conversation_created_at
    ON public.attachments (shop_id, conversation_id, created_at DESC);

CREATE INDEX IF NOT EXISTS idx_attachments_shop_message_id
    ON public.attachments (shop_id, message_id);

CREATE TABLE IF NOT EXISTS public.products (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    shop_id UUID NOT NULL REFERENCES public.shops(id) ON DELETE CASCADE,
    shopify_product_id TEXT NOT NULL,
    handle TEXT,
    title TEXT NOT NULL,
    body_html TEXT NOT NULL DEFAULT '',
    vendor TEXT,
    product_type TEXT,
    category TEXT,
    status TEXT NOT NULL DEFAULT 'draft',
    available_for_sale BOOLEAN NOT NULL DEFAULT FALSE,
    price_min_amount NUMERIC(12, 2),
    price_max_amount NUMERIC(12, 2),
    currency_code TEXT,
    image_url TEXT,
    online_store_url TEXT,
    tags TEXT[] NOT NULL DEFAULT '{}',
    metafields JSONB NOT NULL DEFAULT '{}'::jsonb,
    source_text TEXT NOT NULL DEFAULT '',
    search_document TSVECTOR NOT NULL DEFAULT ''::tsvector,
    product_payload JSONB NOT NULL DEFAULT '{}'::jsonb,
    shopify_updated_at TIMESTAMPTZ,
    archived_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (shop_id, id),
    UNIQUE (shop_id, shopify_product_id)
);

CREATE INDEX IF NOT EXISTS idx_products_shop_live_updated
    ON public.products (shop_id, updated_at DESC)
    WHERE archived_at IS NULL;

CREATE INDEX IF NOT EXISTS idx_products_shop_availability_price
    ON public.products (shop_id, available_for_sale, price_min_amount, price_max_amount)
    WHERE archived_at IS NULL;

CREATE INDEX IF NOT EXISTS idx_products_tags
    ON public.products USING GIN (tags);

CREATE INDEX IF NOT EXISTS idx_products_metafields
    ON public.products USING GIN (metafields jsonb_path_ops);

CREATE INDEX IF NOT EXISTS idx_products_search_document
    ON public.products USING GIN (search_document);

CREATE TABLE IF NOT EXISTS public.product_variants (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    shop_id UUID NOT NULL REFERENCES public.shops(id) ON DELETE CASCADE,
    product_id UUID NOT NULL REFERENCES public.products(id) ON DELETE CASCADE,
    shopify_variant_id TEXT NOT NULL,
    title TEXT NOT NULL,
    sku TEXT,
    barcode TEXT,
    option_values JSONB NOT NULL DEFAULT '{}'::jsonb,
    price_amount NUMERIC(12, 2),
    compare_at_amount NUMERIC(12, 2),
    currency_code TEXT,
    available_for_sale BOOLEAN NOT NULL DEFAULT FALSE,
    inventory_quantity INTEGER,
    image_url TEXT,
    metafields JSONB NOT NULL DEFAULT '{}'::jsonb,
    archived_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (shop_id, id),
    UNIQUE (shop_id, shopify_variant_id),
    CONSTRAINT product_variants_product_same_shop_fk
        FOREIGN KEY (shop_id, product_id)
        REFERENCES public.products(shop_id, id)
        ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS idx_product_variants_shop_product_live
    ON public.product_variants (shop_id, product_id, available_for_sale, price_amount)
    WHERE archived_at IS NULL;

CREATE INDEX IF NOT EXISTS idx_product_variants_shop_sku
    ON public.product_variants (shop_id, sku)
    WHERE sku IS NOT NULL;

CREATE TABLE IF NOT EXISTS public.product_collections (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    shop_id UUID NOT NULL REFERENCES public.shops(id) ON DELETE CASCADE,
    shopify_collection_id TEXT NOT NULL,
    collection_type TEXT NOT NULL,
    handle TEXT,
    title TEXT NOT NULL,
    description_html TEXT NOT NULL DEFAULT '',
    image_url TEXT,
    rules JSONB NOT NULL DEFAULT '{}'::jsonb,
    metafields JSONB NOT NULL DEFAULT '{}'::jsonb,
    archived_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (shop_id, id),
    UNIQUE (shop_id, shopify_collection_id)
);

CREATE UNIQUE INDEX IF NOT EXISTS idx_product_collections_shop_handle
    ON public.product_collections (shop_id, handle)
    WHERE handle IS NOT NULL;

CREATE INDEX IF NOT EXISTS idx_product_collections_shop_live
    ON public.product_collections (shop_id, updated_at DESC)
    WHERE archived_at IS NULL;

CREATE TABLE IF NOT EXISTS public.product_collection_links (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    shop_id UUID NOT NULL REFERENCES public.shops(id) ON DELETE CASCADE,
    product_id UUID NOT NULL REFERENCES public.products(id) ON DELETE CASCADE,
    collection_id UUID NOT NULL REFERENCES public.product_collections(id) ON DELETE CASCADE,
    position INTEGER,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (shop_id, product_id, collection_id),
    CONSTRAINT product_collection_links_product_same_shop_fk
        FOREIGN KEY (shop_id, product_id)
        REFERENCES public.products(shop_id, id)
        ON DELETE CASCADE,
    CONSTRAINT product_collection_links_collection_same_shop_fk
        FOREIGN KEY (shop_id, collection_id)
        REFERENCES public.product_collections(shop_id, id)
        ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS idx_product_collection_links_shop_collection
    ON public.product_collection_links (shop_id, collection_id, position);

CREATE INDEX IF NOT EXISTS idx_product_collection_links_shop_product
    ON public.product_collection_links (shop_id, product_id);

CREATE TABLE IF NOT EXISTS public.product_embeddings (
    product_id UUID PRIMARY KEY REFERENCES public.products(id) ON DELETE CASCADE,
    shop_id UUID NOT NULL REFERENCES public.shops(id) ON DELETE CASCADE,
    source_text TEXT NOT NULL,
    embedding vector(1536),
    model_name TEXT,
    content_hash TEXT,
    generated_at TIMESTAMPTZ,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (shop_id, product_id),
    CONSTRAINT product_embeddings_product_same_shop_fk
        FOREIGN KEY (shop_id, product_id)
        REFERENCES public.products(shop_id, id)
        ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS idx_product_embeddings_shop
    ON public.product_embeddings (shop_id, updated_at DESC);

CREATE INDEX IF NOT EXISTS idx_product_embeddings_embedding_cosine
    ON public.product_embeddings
    USING ivfflat (embedding vector_cosine_ops)
    WITH (lists = 100)
    WHERE embedding IS NOT NULL;

CREATE TABLE IF NOT EXISTS public.webhook_events (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    shop_id UUID NOT NULL REFERENCES public.shops(id) ON DELETE CASCADE,
    topic TEXT NOT NULL,
    webhook_id TEXT,
    status webhook_status NOT NULL DEFAULT 'received',
    headers JSONB NOT NULL DEFAULT '{}'::jsonb,
    payload JSONB NOT NULL DEFAULT '{}'::jsonb,
    received_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    processed_at TIMESTAMPTZ,
    attempts INTEGER NOT NULL DEFAULT 0,
    error_message TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (shop_id, id)
);

CREATE UNIQUE INDEX IF NOT EXISTS idx_webhook_events_dedup
    ON public.webhook_events (shop_id, topic, webhook_id)
    WHERE webhook_id IS NOT NULL;

CREATE INDEX IF NOT EXISTS idx_webhook_events_shop_status_received
    ON public.webhook_events (shop_id, status, received_at DESC);

CREATE TABLE IF NOT EXISTS public.ai_requests (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    shop_id UUID NOT NULL REFERENCES public.shops(id) ON DELETE CASCADE,
    conversation_id UUID REFERENCES public.conversations(id) ON DELETE SET NULL,
    message_id UUID REFERENCES public.messages(id) ON DELETE SET NULL,
    customer_id UUID REFERENCES public.customers(id) ON DELETE SET NULL,
    requested_by_operator_id UUID REFERENCES public.operators(id) ON DELETE SET NULL,
    service_name TEXT NOT NULL,
    request_type TEXT NOT NULL,
    status ai_request_status NOT NULL DEFAULT 'queued',
    model_name TEXT,
    idempotency_key TEXT,
    input_payload JSONB NOT NULL DEFAULT '{}'::jsonb,
    output_payload JSONB NOT NULL DEFAULT '{}'::jsonb,
    error_payload JSONB NOT NULL DEFAULT '{}'::jsonb,
    latency_ms INTEGER,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    completed_at TIMESTAMPTZ,
    UNIQUE (shop_id, id),
    CONSTRAINT ai_requests_conversation_same_shop_fk
        FOREIGN KEY (shop_id, conversation_id)
        REFERENCES public.conversations(shop_id, id)
        ON DELETE SET NULL,
    CONSTRAINT ai_requests_message_same_shop_fk
        FOREIGN KEY (shop_id, message_id)
        REFERENCES public.messages(shop_id, id)
        ON DELETE SET NULL,
    CONSTRAINT ai_requests_customer_same_shop_fk
        FOREIGN KEY (shop_id, customer_id)
        REFERENCES public.customers(shop_id, id)
        ON DELETE SET NULL,
    CONSTRAINT ai_requests_operator_same_shop_fk
        FOREIGN KEY (shop_id, requested_by_operator_id)
        REFERENCES public.operators(shop_id, id)
        ON DELETE SET NULL
);

CREATE UNIQUE INDEX IF NOT EXISTS idx_ai_requests_idempotency
    ON public.ai_requests (shop_id, idempotency_key)
    WHERE idempotency_key IS NOT NULL;

CREATE INDEX IF NOT EXISTS idx_ai_requests_shop_status_created
    ON public.ai_requests (shop_id, status, created_at DESC);

CREATE INDEX IF NOT EXISTS idx_ai_requests_shop_conversation
    ON public.ai_requests (shop_id, conversation_id, created_at DESC)
    WHERE conversation_id IS NOT NULL;

CREATE TABLE IF NOT EXISTS public.realtime_events (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    shop_id UUID NOT NULL REFERENCES public.shops(id) ON DELETE CASCADE,
    conversation_id UUID,
    message_id UUID,
    source_table TEXT NOT NULL,
    operation TEXT NOT NULL,
    primary_channel TEXT NOT NULL,
    secondary_channel TEXT,
    payload JSONB NOT NULL DEFAULT '{}'::jsonb,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (shop_id, id)
);

CREATE INDEX IF NOT EXISTS idx_realtime_events_shop_created
    ON public.realtime_events (shop_id, created_at DESC);

CREATE INDEX IF NOT EXISTS idx_realtime_events_conversation_created
    ON public.realtime_events (shop_id, conversation_id, created_at DESC)
    WHERE conversation_id IS NOT NULL;

CREATE INDEX IF NOT EXISTS idx_realtime_events_message_created
    ON public.realtime_events (shop_id, message_id, created_at DESC)
    WHERE message_id IS NOT NULL;

DROP TRIGGER IF EXISTS trg_shops_touch_updated_at ON public.shops;
CREATE TRIGGER trg_shops_touch_updated_at
    BEFORE UPDATE ON public.shops
    FOR EACH ROW
    EXECUTE FUNCTION app.touch_updated_at();

DROP TRIGGER IF EXISTS trg_operators_touch_updated_at ON public.operators;
CREATE TRIGGER trg_operators_touch_updated_at
    BEFORE UPDATE ON public.operators
    FOR EACH ROW
    EXECUTE FUNCTION app.touch_updated_at();

DROP TRIGGER IF EXISTS trg_customers_touch_updated_at ON public.customers;
CREATE TRIGGER trg_customers_touch_updated_at
    BEFORE UPDATE ON public.customers
    FOR EACH ROW
    EXECUTE FUNCTION app.touch_updated_at();

DROP TRIGGER IF EXISTS trg_conversations_touch_updated_at ON public.conversations;
CREATE TRIGGER trg_conversations_touch_updated_at
    BEFORE UPDATE ON public.conversations
    FOR EACH ROW
    EXECUTE FUNCTION app.touch_updated_at();

DROP TRIGGER IF EXISTS trg_messages_touch_updated_at ON public.messages;
CREATE TRIGGER trg_messages_touch_updated_at
    BEFORE UPDATE ON public.messages
    FOR EACH ROW
    EXECUTE FUNCTION app.touch_updated_at();

DROP TRIGGER IF EXISTS trg_attachments_touch_updated_at ON public.attachments;
CREATE TRIGGER trg_attachments_touch_updated_at
    BEFORE UPDATE ON public.attachments
    FOR EACH ROW
    EXECUTE FUNCTION app.touch_updated_at();

DROP TRIGGER IF EXISTS trg_products_touch_updated_at ON public.products;
CREATE TRIGGER trg_products_touch_updated_at
    BEFORE UPDATE ON public.products
    FOR EACH ROW
    EXECUTE FUNCTION app.touch_updated_at();

DROP TRIGGER IF EXISTS trg_products_sync_search_fields ON public.products;
CREATE TRIGGER trg_products_sync_search_fields
    BEFORE INSERT OR UPDATE OF title, handle, body_html, vendor, product_type, category, tags, source_text
    ON public.products
    FOR EACH ROW
    EXECUTE FUNCTION app.sync_product_search_fields();

DROP TRIGGER IF EXISTS trg_product_variants_touch_updated_at ON public.product_variants;
CREATE TRIGGER trg_product_variants_touch_updated_at
    BEFORE UPDATE ON public.product_variants
    FOR EACH ROW
    EXECUTE FUNCTION app.touch_updated_at();

DROP TRIGGER IF EXISTS trg_product_collections_touch_updated_at ON public.product_collections;
CREATE TRIGGER trg_product_collections_touch_updated_at
    BEFORE UPDATE ON public.product_collections
    FOR EACH ROW
    EXECUTE FUNCTION app.touch_updated_at();

DROP TRIGGER IF EXISTS trg_product_embeddings_touch_updated_at ON public.product_embeddings;
CREATE TRIGGER trg_product_embeddings_touch_updated_at
    BEFORE UPDATE ON public.product_embeddings
    FOR EACH ROW
    EXECUTE FUNCTION app.touch_updated_at();

DROP TRIGGER IF EXISTS trg_webhook_events_touch_updated_at ON public.webhook_events;
CREATE TRIGGER trg_webhook_events_touch_updated_at
    BEFORE UPDATE ON public.webhook_events
    FOR EACH ROW
    EXECUTE FUNCTION app.touch_updated_at();

DROP TRIGGER IF EXISTS trg_ai_requests_touch_updated_at ON public.ai_requests;
CREATE TRIGGER trg_ai_requests_touch_updated_at
    BEFORE UPDATE ON public.ai_requests
    FOR EACH ROW
    EXECUTE FUNCTION app.touch_updated_at();

DROP TRIGGER IF EXISTS trg_worker_job_runs_touch_updated_at ON public.worker_job_runs;
CREATE TRIGGER trg_worker_job_runs_touch_updated_at
    BEFORE UPDATE ON public.worker_job_runs
    FOR EACH ROW
    EXECUTE FUNCTION app.touch_updated_at();

DROP TRIGGER IF EXISTS trg_messages_sync_conversation ON public.messages;
CREATE TRIGGER trg_messages_sync_conversation
    AFTER INSERT ON public.messages
    FOR EACH ROW
    EXECUTE FUNCTION app.sync_conversation_from_message();
