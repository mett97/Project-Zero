CREATE OR REPLACE FUNCTION app.current_actor_type()
RETURNS TEXT
LANGUAGE plpgsql
STABLE
AS $$
DECLARE
    claims JSONB;
    claim_value TEXT;
BEGIN
    claims := app.current_jwt_claims();
    claim_value := NULLIF(claims ->> 'actor_type', '');

    IF claim_value IS NULL THEN
        claim_value := NULLIF(claims -> 'app_metadata' ->> 'actor_type', '');
    END IF;

    RETURN claim_value;
END;
$$;

CREATE OR REPLACE FUNCTION app.current_customer_id()
RETURNS uuid
LANGUAGE plpgsql
STABLE
AS $$
DECLARE
    claim_value TEXT;
    claims JSONB;
BEGIN
    claims := app.current_jwt_claims();
    claim_value := NULLIF(claims ->> 'customer_id', '');

    IF claim_value IS NULL THEN
        claim_value := NULLIF(claims -> 'app_metadata' ->> 'customer_id', '');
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

CREATE OR REPLACE FUNCTION app.current_conversation_id()
RETURNS uuid
LANGUAGE plpgsql
STABLE
AS $$
DECLARE
    claim_value TEXT;
    claims JSONB;
BEGIN
    claims := app.current_jwt_claims();
    claim_value := NULLIF(claims ->> 'conversation_id', '');

    IF claim_value IS NULL THEN
        claim_value := NULLIF(claims -> 'app_metadata' ->> 'conversation_id', '');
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

CREATE OR REPLACE FUNCTION app.current_widget_session_token()
RETURNS TEXT
LANGUAGE plpgsql
STABLE
AS $$
DECLARE
    claim_value TEXT;
    claims JSONB;
BEGIN
    claims := app.current_jwt_claims();
    claim_value := NULLIF(claims ->> 'widget_session_token', '');

    IF claim_value IS NULL THEN
        claim_value := NULLIF(claims -> 'app_metadata' ->> 'widget_session_token', '');
    END IF;

    RETURN claim_value;
END;
$$;

CREATE OR REPLACE FUNCTION app.is_operator_actor()
RETURNS BOOLEAN
LANGUAGE sql
STABLE
AS $$
    SELECT app.current_actor_type() = 'operator';
$$;

CREATE OR REPLACE FUNCTION app.is_widget_actor()
RETURNS BOOLEAN
LANGUAGE sql
STABLE
AS $$
    SELECT app.current_actor_type() = 'widget';
$$;

CREATE OR REPLACE FUNCTION app.widget_can_access_conversation(
    conversation_id_value UUID,
    shop_id_value UUID,
    customer_id_value UUID,
    conversation_payload_value JSONB
)
RETURNS BOOLEAN
LANGUAGE plpgsql
STABLE
AS $$
DECLARE
    actor_customer_id UUID;
    actor_conversation_id UUID;
    actor_session_token TEXT;
BEGIN
    IF NOT app.is_widget_actor() THEN
        RETURN FALSE;
    END IF;

    IF shop_id_value IS DISTINCT FROM app.current_shop_id() THEN
        RETURN FALSE;
    END IF;

    actor_conversation_id := app.current_conversation_id();
    IF actor_conversation_id IS NOT NULL AND actor_conversation_id <> conversation_id_value THEN
        RETURN FALSE;
    END IF;

    actor_session_token := NULLIF(app.current_widget_session_token(), '');
    IF actor_session_token IS NULL THEN
        RETURN FALSE;
    END IF;

    IF COALESCE(conversation_payload_value ->> 'widget_session_token', '') <> actor_session_token THEN
        RETURN FALSE;
    END IF;

    actor_customer_id := app.current_customer_id();
    IF actor_customer_id IS NOT NULL
       AND customer_id_value IS NOT NULL
       AND actor_customer_id <> customer_id_value THEN
        RETURN FALSE;
    END IF;

    RETURN TRUE;
END;
$$;

DROP POLICY IF EXISTS shops_same_shop_select ON public.shops;
CREATE POLICY shops_operator_scoped_select
    ON public.shops
    FOR SELECT
    TO authenticated
    USING (app.is_operator_actor() AND id = (SELECT app.current_shop_id()));

DROP POLICY IF EXISTS operators_same_shop_select ON public.operators;
CREATE POLICY operators_operator_scoped_select
    ON public.operators
    FOR SELECT
    TO authenticated
    USING (app.is_operator_actor() AND shop_id = (SELECT app.current_shop_id()));

DROP POLICY IF EXISTS customers_same_shop_select ON public.customers;
CREATE POLICY customers_operator_scoped_select
    ON public.customers
    FOR SELECT
    TO authenticated
    USING (app.is_operator_actor() AND shop_id = (SELECT app.current_shop_id()));

DROP POLICY IF EXISTS conversations_same_shop_select ON public.conversations;
CREATE POLICY conversations_actor_scoped_select
    ON public.conversations
    FOR SELECT
    TO authenticated
    USING (
        (app.is_operator_actor() AND shop_id = (SELECT app.current_shop_id()))
        OR app.widget_can_access_conversation(id, shop_id, customer_id, conversation_payload)
    );

DROP POLICY IF EXISTS messages_same_shop_select ON public.messages;
CREATE POLICY messages_actor_scoped_select
    ON public.messages
    FOR SELECT
    TO authenticated
    USING (
        (app.is_operator_actor() AND shop_id = (SELECT app.current_shop_id()))
        OR EXISTS (
            SELECT 1
            FROM public.conversations
            WHERE public.conversations.shop_id = public.messages.shop_id
              AND public.conversations.id = public.messages.conversation_id
              AND app.widget_can_access_conversation(
                    public.conversations.id,
                    public.conversations.shop_id,
                    public.conversations.customer_id,
                    public.conversations.conversation_payload
                )
        )
    );

DROP POLICY IF EXISTS attachments_same_shop_select ON public.attachments;
CREATE POLICY attachments_actor_scoped_select
    ON public.attachments
    FOR SELECT
    TO authenticated
    USING (
        (app.is_operator_actor() AND shop_id = (SELECT app.current_shop_id()))
        OR EXISTS (
            SELECT 1
            FROM public.conversations
            WHERE public.conversations.shop_id = public.attachments.shop_id
              AND public.conversations.id = public.attachments.conversation_id
              AND app.widget_can_access_conversation(
                    public.conversations.id,
                    public.conversations.shop_id,
                    public.conversations.customer_id,
                    public.conversations.conversation_payload
                )
        )
    );

DROP POLICY IF EXISTS products_same_shop_select ON public.products;
CREATE POLICY products_operator_scoped_select
    ON public.products
    FOR SELECT
    TO authenticated
    USING (app.is_operator_actor() AND shop_id = (SELECT app.current_shop_id()));

DROP POLICY IF EXISTS product_variants_same_shop_select ON public.product_variants;
CREATE POLICY product_variants_operator_scoped_select
    ON public.product_variants
    FOR SELECT
    TO authenticated
    USING (app.is_operator_actor() AND shop_id = (SELECT app.current_shop_id()));

DROP POLICY IF EXISTS product_collections_same_shop_select ON public.product_collections;
CREATE POLICY product_collections_operator_scoped_select
    ON public.product_collections
    FOR SELECT
    TO authenticated
    USING (app.is_operator_actor() AND shop_id = (SELECT app.current_shop_id()));

DROP POLICY IF EXISTS product_collection_links_same_shop_select ON public.product_collection_links;
CREATE POLICY product_collection_links_operator_scoped_select
    ON public.product_collection_links
    FOR SELECT
    TO authenticated
    USING (app.is_operator_actor() AND shop_id = (SELECT app.current_shop_id()));

DROP POLICY IF EXISTS product_embeddings_same_shop_select ON public.product_embeddings;
CREATE POLICY product_embeddings_operator_scoped_select
    ON public.product_embeddings
    FOR SELECT
    TO authenticated
    USING (app.is_operator_actor() AND shop_id = (SELECT app.current_shop_id()));

DROP POLICY IF EXISTS webhook_events_same_shop_select ON public.webhook_events;
CREATE POLICY webhook_events_operator_scoped_select
    ON public.webhook_events
    FOR SELECT
    TO authenticated
    USING (app.is_operator_actor() AND shop_id = (SELECT app.current_shop_id()));

DROP POLICY IF EXISTS ai_requests_same_shop_select ON public.ai_requests;
CREATE POLICY ai_requests_operator_scoped_select
    ON public.ai_requests
    FOR SELECT
    TO authenticated
    USING (app.is_operator_actor() AND shop_id = (SELECT app.current_shop_id()));

DROP POLICY IF EXISTS realtime_events_same_shop_select ON public.realtime_events;
CREATE POLICY realtime_events_operator_scoped_select
    ON public.realtime_events
    FOR SELECT
    TO authenticated
    USING (app.is_operator_actor() AND shop_id = (SELECT app.current_shop_id()));

DROP POLICY IF EXISTS worker_job_runs_same_shop_select ON public.worker_job_runs;
CREATE POLICY worker_job_runs_operator_scoped_select
    ON public.worker_job_runs
    FOR SELECT
    TO authenticated
    USING (app.is_operator_actor() AND tenant_shop_id = (SELECT app.current_shop_id()));
