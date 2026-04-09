CREATE OR REPLACE FUNCTION app.capture_realtime_event()
RETURNS trigger
LANGUAGE plpgsql
AS $$
DECLARE
    row_payload JSONB;
    shop_value UUID;
    conversation_value UUID;
    message_value UUID;
    primary_channel_value TEXT;
    secondary_channel_value TEXT;
BEGIN
    IF TG_OP = 'DELETE' THEN
        row_payload := to_jsonb(OLD);
    ELSE
        row_payload := to_jsonb(NEW);
    END IF;

    shop_value := NULLIF(row_payload ->> 'shop_id', '')::uuid;

    IF TG_TABLE_NAME = 'conversations' THEN
        conversation_value := NULLIF(row_payload ->> 'id', '')::uuid;
    ELSE
        conversation_value := NULLIF(row_payload ->> 'conversation_id', '')::uuid;
    END IF;

    IF TG_TABLE_NAME = 'messages' THEN
        message_value := NULLIF(row_payload ->> 'id', '')::uuid;
    ELSIF row_payload ? 'message_id' THEN
        message_value := NULLIF(row_payload ->> 'message_id', '')::uuid;
    END IF;

    IF shop_value IS NULL THEN
        RETURN COALESCE(NEW, OLD);
    END IF;

    primary_channel_value := format('shop:%s:conversations', shop_value);

    IF conversation_value IS NOT NULL THEN
        secondary_channel_value := format('conversation:%s', conversation_value);
    END IF;

    INSERT INTO public.realtime_events (
        shop_id,
        conversation_id,
        message_id,
        source_table,
        operation,
        primary_channel,
        secondary_channel,
        payload
    )
    VALUES (
        shop_value,
        conversation_value,
        message_value,
        TG_TABLE_NAME,
        TG_OP,
        primary_channel_value,
        secondary_channel_value,
        jsonb_build_object(
            'table', TG_TABLE_NAME,
            'operation', TG_OP,
            'record', row_payload
        )
    );

    RETURN COALESCE(NEW, OLD);
EXCEPTION
    WHEN OTHERS THEN
        RETURN COALESCE(NEW, OLD);
END;
$$;

ALTER TABLE public.shops ENABLE ROW LEVEL SECURITY;
ALTER TABLE public.operators ENABLE ROW LEVEL SECURITY;
ALTER TABLE public.customers ENABLE ROW LEVEL SECURITY;
ALTER TABLE public.conversations ENABLE ROW LEVEL SECURITY;
ALTER TABLE public.messages ENABLE ROW LEVEL SECURITY;
ALTER TABLE public.attachments ENABLE ROW LEVEL SECURITY;
ALTER TABLE public.products ENABLE ROW LEVEL SECURITY;
ALTER TABLE public.product_variants ENABLE ROW LEVEL SECURITY;
ALTER TABLE public.product_collections ENABLE ROW LEVEL SECURITY;
ALTER TABLE public.product_collection_links ENABLE ROW LEVEL SECURITY;
ALTER TABLE public.product_embeddings ENABLE ROW LEVEL SECURITY;
ALTER TABLE public.webhook_events ENABLE ROW LEVEL SECURITY;
ALTER TABLE public.ai_requests ENABLE ROW LEVEL SECURITY;
ALTER TABLE public.realtime_events ENABLE ROW LEVEL SECURITY;
ALTER TABLE public.worker_job_runs ENABLE ROW LEVEL SECURITY;

DROP POLICY IF EXISTS shops_same_shop_select ON public.shops;
CREATE POLICY shops_same_shop_select
    ON public.shops
    FOR SELECT
    TO authenticated
    USING (id = (SELECT app.current_shop_id()));

DROP POLICY IF EXISTS operators_same_shop_select ON public.operators;
CREATE POLICY operators_same_shop_select
    ON public.operators
    FOR SELECT
    TO authenticated
    USING (shop_id = (SELECT app.current_shop_id()));

DROP POLICY IF EXISTS customers_same_shop_select ON public.customers;
CREATE POLICY customers_same_shop_select
    ON public.customers
    FOR SELECT
    TO authenticated
    USING (shop_id = (SELECT app.current_shop_id()));

DROP POLICY IF EXISTS conversations_same_shop_select ON public.conversations;
CREATE POLICY conversations_same_shop_select
    ON public.conversations
    FOR SELECT
    TO authenticated
    USING (shop_id = (SELECT app.current_shop_id()));

DROP POLICY IF EXISTS messages_same_shop_select ON public.messages;
CREATE POLICY messages_same_shop_select
    ON public.messages
    FOR SELECT
    TO authenticated
    USING (shop_id = (SELECT app.current_shop_id()));

DROP POLICY IF EXISTS attachments_same_shop_select ON public.attachments;
CREATE POLICY attachments_same_shop_select
    ON public.attachments
    FOR SELECT
    TO authenticated
    USING (shop_id = (SELECT app.current_shop_id()));

DROP POLICY IF EXISTS products_same_shop_select ON public.products;
CREATE POLICY products_same_shop_select
    ON public.products
    FOR SELECT
    TO authenticated
    USING (shop_id = (SELECT app.current_shop_id()));

DROP POLICY IF EXISTS product_variants_same_shop_select ON public.product_variants;
CREATE POLICY product_variants_same_shop_select
    ON public.product_variants
    FOR SELECT
    TO authenticated
    USING (shop_id = (SELECT app.current_shop_id()));

DROP POLICY IF EXISTS product_collections_same_shop_select ON public.product_collections;
CREATE POLICY product_collections_same_shop_select
    ON public.product_collections
    FOR SELECT
    TO authenticated
    USING (shop_id = (SELECT app.current_shop_id()));

DROP POLICY IF EXISTS product_collection_links_same_shop_select ON public.product_collection_links;
CREATE POLICY product_collection_links_same_shop_select
    ON public.product_collection_links
    FOR SELECT
    TO authenticated
    USING (shop_id = (SELECT app.current_shop_id()));

DROP POLICY IF EXISTS product_embeddings_same_shop_select ON public.product_embeddings;
CREATE POLICY product_embeddings_same_shop_select
    ON public.product_embeddings
    FOR SELECT
    TO authenticated
    USING (shop_id = (SELECT app.current_shop_id()));

DROP POLICY IF EXISTS webhook_events_same_shop_select ON public.webhook_events;
CREATE POLICY webhook_events_same_shop_select
    ON public.webhook_events
    FOR SELECT
    TO authenticated
    USING (shop_id = (SELECT app.current_shop_id()));

DROP POLICY IF EXISTS ai_requests_same_shop_select ON public.ai_requests;
CREATE POLICY ai_requests_same_shop_select
    ON public.ai_requests
    FOR SELECT
    TO authenticated
    USING (shop_id = (SELECT app.current_shop_id()));

DROP POLICY IF EXISTS realtime_events_same_shop_select ON public.realtime_events;
CREATE POLICY realtime_events_same_shop_select
    ON public.realtime_events
    FOR SELECT
    TO authenticated
    USING (shop_id = (SELECT app.current_shop_id()));

DROP POLICY IF EXISTS worker_job_runs_same_shop_select ON public.worker_job_runs;
CREATE POLICY worker_job_runs_same_shop_select
    ON public.worker_job_runs
    FOR SELECT
    TO authenticated
    USING (tenant_shop_id = (SELECT app.current_shop_id()));

GRANT SELECT ON public.shops TO authenticated;
GRANT SELECT ON public.operators TO authenticated;
GRANT SELECT ON public.customers TO authenticated;
GRANT SELECT ON public.conversations TO authenticated;
GRANT SELECT ON public.messages TO authenticated;
GRANT SELECT ON public.attachments TO authenticated;
GRANT SELECT ON public.products TO authenticated;
GRANT SELECT ON public.product_variants TO authenticated;
GRANT SELECT ON public.product_collections TO authenticated;
GRANT SELECT ON public.product_collection_links TO authenticated;
GRANT SELECT ON public.product_embeddings TO authenticated;
GRANT SELECT ON public.webhook_events TO authenticated;
GRANT SELECT ON public.ai_requests TO authenticated;
GRANT SELECT ON public.realtime_events TO authenticated;
GRANT SELECT ON public.worker_job_runs TO authenticated;

ALTER TABLE public.conversations REPLICA IDENTITY FULL;
ALTER TABLE public.messages REPLICA IDENTITY FULL;
ALTER TABLE public.attachments REPLICA IDENTITY FULL;
ALTER TABLE public.ai_requests REPLICA IDENTITY FULL;
ALTER TABLE public.realtime_events REPLICA IDENTITY FULL;

DROP TRIGGER IF EXISTS trg_conversations_capture_realtime_event ON public.conversations;
CREATE TRIGGER trg_conversations_capture_realtime_event
    AFTER INSERT OR UPDATE OR DELETE ON public.conversations
    FOR EACH ROW
    EXECUTE FUNCTION app.capture_realtime_event();

DROP TRIGGER IF EXISTS trg_messages_capture_realtime_event ON public.messages;
CREATE TRIGGER trg_messages_capture_realtime_event
    AFTER INSERT OR UPDATE OR DELETE ON public.messages
    FOR EACH ROW
    EXECUTE FUNCTION app.capture_realtime_event();

DROP TRIGGER IF EXISTS trg_attachments_capture_realtime_event ON public.attachments;
CREATE TRIGGER trg_attachments_capture_realtime_event
    AFTER INSERT OR UPDATE OR DELETE ON public.attachments
    FOR EACH ROW
    EXECUTE FUNCTION app.capture_realtime_event();

DROP TRIGGER IF EXISTS trg_ai_requests_capture_realtime_event ON public.ai_requests;
CREATE TRIGGER trg_ai_requests_capture_realtime_event
    AFTER INSERT OR UPDATE OR DELETE ON public.ai_requests
    FOR EACH ROW
    EXECUTE FUNCTION app.capture_realtime_event();

DO $$
BEGIN
    IF EXISTS (SELECT 1 FROM pg_publication WHERE pubname = 'supabase_realtime') THEN
        BEGIN
            ALTER PUBLICATION supabase_realtime ADD TABLE public.conversations;
        EXCEPTION
            WHEN duplicate_object THEN NULL;
        END;

        BEGIN
            ALTER PUBLICATION supabase_realtime ADD TABLE public.messages;
        EXCEPTION
            WHEN duplicate_object THEN NULL;
        END;

        BEGIN
            ALTER PUBLICATION supabase_realtime ADD TABLE public.attachments;
        EXCEPTION
            WHEN duplicate_object THEN NULL;
        END;

        BEGIN
            ALTER PUBLICATION supabase_realtime ADD TABLE public.ai_requests;
        EXCEPTION
            WHEN duplicate_object THEN NULL;
        END;

        BEGIN
            ALTER PUBLICATION supabase_realtime ADD TABLE public.realtime_events;
        EXCEPTION
            WHEN duplicate_object THEN NULL;
        END;
    END IF;
END
$$;
