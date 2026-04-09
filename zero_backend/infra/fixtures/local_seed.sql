BEGIN;

-- Minimal local fixture for manual development and API smoke tests.
-- Assumes migrations 0001..0005 are already applied.
-- The Shopify access token below is a placeholder and is not valid for real sync calls.

INSERT INTO public.shops (
    id,
    shop_domain,
    shopify_shop_id,
    status,
    shop_name,
    shop_email,
    shop_owner_name,
    timezone,
    currency_code,
    locale,
    shopify_plan_name,
    access_token_encrypted,
    scopes,
    installation_payload,
    settings,
    installed_at,
    last_catalog_sync_at,
    last_customer_sync_at
)
VALUES (
    '3c43fbe8-0fc2-4fbb-9d7b-28e55d0ca4d6',
    'demo-shop.myshopify.com',
    'gid://shopify/Shop/1001',
    'active'::shop_status,
    'Demo Shop',
    'owner@demo-shop.test',
    'Demo Owner',
    'Europe/Rome',
    'EUR',
    'it',
    'basic',
    'seed-placeholder-token',
    ARRAY['read_products', 'read_customers', 'write_customers'],
    '{"seeded": true, "installed_via": "fixture"}'::jsonb,
    '{"chat_widget": {"enabled": true}, "branding": {"name": "Demo Shop"}}'::jsonb,
    now(),
    now(),
    now()
)
ON CONFLICT (shop_domain) DO UPDATE
SET
    shop_name = EXCLUDED.shop_name,
    shop_email = EXCLUDED.shop_email,
    updated_at = now();

INSERT INTO public.operators (
    id,
    shop_id,
    supabase_user_id,
    email,
    full_name,
    role_name,
    is_active,
    last_seen_at
)
VALUES (
    '9c1d0f60-f07d-4fa4-a2db-b19f6eb71009',
    '3c43fbe8-0fc2-4fbb-9d7b-28e55d0ca4d6',
    '11111111-1111-1111-1111-111111111111',
    'operator@demo-shop.test',
    'Demo Operator',
    'agent',
    TRUE,
    now()
)
ON CONFLICT (shop_id, email) DO UPDATE
SET
    full_name = EXCLUDED.full_name,
    is_active = EXCLUDED.is_active,
    updated_at = now();

INSERT INTO public.customers (
    id,
    shop_id,
    shopify_customer_id,
    email,
    first_name,
    last_name,
    phone,
    accepts_marketing,
    tags,
    default_address,
    customer_payload,
    order_count,
    total_spent_amount,
    total_spent_currency_code,
    shopify_updated_at,
    last_seen_at
)
VALUES (
    '2f816ed9-2a18-49d4-90e5-f6d8d8e9f85f',
    '3c43fbe8-0fc2-4fbb-9d7b-28e55d0ca4d6',
    'gid://shopify/Customer/2001',
    'customer@demo-shop.test',
    'Anna',
    'Rossi',
    '+393331112233',
    TRUE,
    ARRAY['vip', 'newsletter'],
    '{"city": "Milano", "country": "IT"}'::jsonb,
    '{"seeded": true, "source": "fixture"}'::jsonb,
    3,
    249.00,
    'EUR',
    now(),
    now()
)
ON CONFLICT (shop_id, shopify_customer_id) DO UPDATE
SET
    email = EXCLUDED.email,
    first_name = EXCLUDED.first_name,
    last_name = EXCLUDED.last_name,
    phone = EXCLUDED.phone,
    tags = EXCLUDED.tags,
    updated_at = now();

INSERT INTO public.conversations (
    id,
    shop_id,
    customer_id,
    assigned_operator_id,
    status,
    channel,
    subject,
    priority,
    last_message_at,
    conversation_payload
)
VALUES (
    'b7f1fcb0-f82a-4da4-83f2-df3bdc54b3d4',
    '3c43fbe8-0fc2-4fbb-9d7b-28e55d0ca4d6',
    '2f816ed9-2a18-49d4-90e5-f6d8d8e9f85f',
    '9c1d0f60-f07d-4fa4-a2db-b19f6eb71009',
    'assigned'::conversation_status,
    'web_widget',
    'Need help with sizing',
    1,
    now(),
    '{"source": "storefront", "widget_session_token": "7fbc23cbfcbc43188587d9fcf3293184"}'::jsonb
)
ON CONFLICT (id) DO UPDATE
SET
    subject = EXCLUDED.subject,
    assigned_operator_id = EXCLUDED.assigned_operator_id,
    updated_at = now();

INSERT INTO public.messages (
    id,
    shop_id,
    conversation_id,
    customer_id,
    operator_id,
    sender_type,
    message_type,
    body_text,
    payload,
    metadata,
    sent_at
)
VALUES
(
    '3c5fd001-ef64-4dfe-8fdf-f3a9d1a4b75b',
    '3c43fbe8-0fc2-4fbb-9d7b-28e55d0ca4d6',
    'b7f1fcb0-f82a-4da4-83f2-df3bdc54b3d4',
    '2f816ed9-2a18-49d4-90e5-f6d8d8e9f85f',
    NULL,
    'customer'::sender_type,
    'text'::message_type,
    'Cerco una scarpa leggera da regalare.',
    '{}'::jsonb,
    '{"seeded": true}'::jsonb,
    now() - interval '2 minutes'
),
(
    'e8023ff6-4fa4-4756-a5c0-f4c20da0eb7f',
    '3c43fbe8-0fc2-4fbb-9d7b-28e55d0ca4d6',
    'b7f1fcb0-f82a-4da4-83f2-df3bdc54b3d4',
    NULL,
    '9c1d0f60-f07d-4fa4-a2db-b19f6eb71009',
    'operator'::sender_type,
    'product_cards'::message_type,
    'Ti lascio due opzioni simili disponibili ora.',
    '{"kind": "product_cards", "items": []}'::jsonb,
    '{"seeded": true}'::jsonb,
    now() - interval '1 minute'
)
ON CONFLICT (id) DO UPDATE
SET
    body_text = EXCLUDED.body_text,
    updated_at = now();

INSERT INTO public.product_collections (
    id,
    shop_id,
    shopify_collection_id,
    collection_type,
    handle,
    title,
    description_html,
    image_url,
    rules,
    metafields
)
VALUES (
    'd9d88d70-2d71-4f2f-9b65-5b95d96e1457',
    '3c43fbe8-0fc2-4fbb-9d7b-28e55d0ca4d6',
    'gid://shopify/Collection/3001',
    'smart',
    'sneakers',
    'Sneakers',
    '<p>Sneakers collection</p>',
    NULL,
    '{}'::jsonb,
    '{"seeded": true}'::jsonb
)
ON CONFLICT (shop_id, shopify_collection_id) DO UPDATE
SET
    title = EXCLUDED.title,
    updated_at = now();

INSERT INTO public.products (
    id,
    shop_id,
    shopify_product_id,
    handle,
    title,
    body_html,
    vendor,
    product_type,
    category,
    status,
    available_for_sale,
    price_min_amount,
    price_max_amount,
    currency_code,
    image_url,
    online_store_url,
    tags,
    metafields,
    source_text,
    product_payload,
    shopify_updated_at
)
VALUES
(
    '8c5815d2-10d1-4eca-9e82-4d82b81d4c9d',
    '3c43fbe8-0fc2-4fbb-9d7b-28e55d0ca4d6',
    'gid://shopify/Product/1001',
    'air-runner',
    'Air Runner',
    '<p>Scarpa running leggera in mesh.</p>',
    'Demo Vendor',
    'Shoes',
    'running',
    'active',
    TRUE,
    99.00,
    99.00,
    'EUR',
    'https://cdn.example.test/air-runner.jpg',
    'https://demo-shop.myshopify.com/products/air-runner',
    ARRAY['runner', 'lightweight'],
    '{"material": "mesh", "gender": "unisex"}'::jsonb,
    'Air Runner Demo Vendor running runner lightweight mesh',
    '{"seeded": true}'::jsonb,
    now()
),
(
    'd71253c8-0ac5-40c4-a56f-6e1c7eb2d22a',
    '3c43fbe8-0fc2-4fbb-9d7b-28e55d0ca4d6',
    'gid://shopify/Product/1002',
    'city-sneaker',
    'City Sneaker',
    '<p>Sneaker lifestyle leggera.</p>',
    'Demo Vendor',
    'Shoes',
    'lifestyle',
    'active',
    TRUE,
    79.00,
    89.00,
    'EUR',
    'https://cdn.example.test/city-sneaker.jpg',
    'https://demo-shop.myshopify.com/products/city-sneaker',
    ARRAY['giftable', 'sneaker'],
    '{"material": "suede"}'::jsonb,
    'City Sneaker Demo Vendor lifestyle giftable sneaker suede',
    '{"seeded": true}'::jsonb,
    now()
)
ON CONFLICT (shop_id, shopify_product_id) DO UPDATE
SET
    title = EXCLUDED.title,
    available_for_sale = EXCLUDED.available_for_sale,
    price_min_amount = EXCLUDED.price_min_amount,
    price_max_amount = EXCLUDED.price_max_amount,
    updated_at = now();

INSERT INTO public.product_variants (
    id,
    shop_id,
    product_id,
    shopify_variant_id,
    title,
    sku,
    barcode,
    option_values,
    price_amount,
    compare_at_amount,
    currency_code,
    available_for_sale,
    inventory_quantity,
    image_url,
    metafields
)
VALUES
(
    '12e6ea67-195a-4c38-95c8-f62d09f5b509',
    '3c43fbe8-0fc2-4fbb-9d7b-28e55d0ca4d6',
    '8c5815d2-10d1-4eca-9e82-4d82b81d4c9d',
    'gid://shopify/ProductVariant/2001',
    '42',
    'RUN-42',
    '1234567890123',
    '{"size": "42"}'::jsonb,
    99.00,
    119.00,
    'EUR',
    TRUE,
    8,
    'https://cdn.example.test/air-runner-42.jpg',
    '{"size_system": "EU"}'::jsonb
),
(
    '87d63890-4e55-4dbc-82aa-bd5b68c884fd',
    '3c43fbe8-0fc2-4fbb-9d7b-28e55d0ca4d6',
    'd71253c8-0ac5-40c4-a56f-6e1c7eb2d22a',
    'gid://shopify/ProductVariant/2002',
    '41',
    'CITY-41',
    '1234567890456',
    '{"size": "41"}'::jsonb,
    79.00,
    NULL,
    'EUR',
    TRUE,
    5,
    'https://cdn.example.test/city-sneaker-41.jpg',
    '{"size_system": "EU"}'::jsonb
)
ON CONFLICT (shop_id, shopify_variant_id) DO UPDATE
SET
    title = EXCLUDED.title,
    sku = EXCLUDED.sku,
    price_amount = EXCLUDED.price_amount,
    available_for_sale = EXCLUDED.available_for_sale,
    updated_at = now();

INSERT INTO public.product_collection_links (
    id,
    shop_id,
    product_id,
    collection_id,
    position
)
VALUES
(
    'd1ad1a95-b1a2-4eb6-bb38-bcbc44b6c847',
    '3c43fbe8-0fc2-4fbb-9d7b-28e55d0ca4d6',
    '8c5815d2-10d1-4eca-9e82-4d82b81d4c9d',
    'd9d88d70-2d71-4f2f-9b65-5b95d96e1457',
    1
),
(
    '2f22e1d8-e4e8-48fc-a10a-b9aa5a9718f2',
    '3c43fbe8-0fc2-4fbb-9d7b-28e55d0ca4d6',
    'd71253c8-0ac5-40c4-a56f-6e1c7eb2d22a',
    'd9d88d70-2d71-4f2f-9b65-5b95d96e1457',
    2
)
ON CONFLICT (shop_id, product_id, collection_id) DO UPDATE
SET
    position = EXCLUDED.position;

INSERT INTO public.product_embeddings (
    product_id,
    shop_id,
    source_text,
    embedding,
    model_name,
    content_hash,
    generated_at
)
VALUES
(
    '8c5815d2-10d1-4eca-9e82-4d82b81d4c9d',
    '3c43fbe8-0fc2-4fbb-9d7b-28e55d0ca4d6',
    'Air Runner Demo Vendor running runner lightweight mesh',
    NULL,
    'seed-placeholder',
    'seed-air-runner',
    now()
),
(
    'd71253c8-0ac5-40c4-a56f-6e1c7eb2d22a',
    '3c43fbe8-0fc2-4fbb-9d7b-28e55d0ca4d6',
    'City Sneaker Demo Vendor lifestyle giftable sneaker suede',
    NULL,
    'seed-placeholder',
    'seed-city-sneaker',
    now()
)
ON CONFLICT (product_id) DO UPDATE
SET
    source_text = EXCLUDED.source_text,
    updated_at = now();

INSERT INTO public.webhook_events (
    id,
    shop_id,
    topic,
    webhook_id,
    status,
    headers,
    payload,
    received_at,
    processed_at,
    attempts
)
VALUES (
    'c5a4ebec-f32f-4d56-8367-71e398f90ad4',
    '3c43fbe8-0fc2-4fbb-9d7b-28e55d0ca4d6',
    'products/update',
    'seed-webhook-1',
    'processed'::webhook_status,
    '{"x-shopify-topic": "products/update"}'::jsonb,
    '{"id": "gid://shopify/Product/1001", "seeded": true}'::jsonb,
    now() - interval '10 minutes',
    now() - interval '10 minutes',
    1
)
ON CONFLICT (shop_id, topic, webhook_id) DO UPDATE
SET
    status = EXCLUDED.status,
    updated_at = now();

INSERT INTO public.ai_requests (
    id,
    shop_id,
    conversation_id,
    customer_id,
    requested_by_operator_id,
    service_name,
    request_type,
    status,
    model_name,
    input_payload,
    output_payload,
    error_payload,
    error_message,
    latency_ms,
    completed_at
)
VALUES (
    '25faef42-4bfb-44a1-b4b1-f0fe9759df6e',
    '3c43fbe8-0fc2-4fbb-9d7b-28e55d0ca4d6',
    'b7f1fcb0-f82a-4da4-83f2-df3bdc54b3d4',
    '2f816ed9-2a18-49d4-90e5-f6d8d8e9f85f',
    '9c1d0f60-f07d-4fa4-a2db-b19f6eb71009',
    'recommendation-service',
    'recommendations',
    'succeeded'::ai_request_status,
    'hash-v1',
    '{"query_text": "lightweight running shoes"}'::jsonb,
    '{"recommendations": [{"product_id": "8c5815d2-10d1-4eca-9e82-4d82b81d4c9d"}]}'::jsonb,
    '{}'::jsonb,
    NULL,
    47,
    now() - interval '30 seconds'
)
ON CONFLICT (id) DO UPDATE
SET
    status = EXCLUDED.status,
    output_payload = EXCLUDED.output_payload,
    updated_at = now();

COMMIT;
