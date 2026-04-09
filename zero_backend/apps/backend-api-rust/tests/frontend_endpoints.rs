use rocket::{
    http::{ContentType, Header, Status},
    local::asynchronous::{Client, LocalRequest},
};
use uuid::Uuid;

fn operator_headers<'c>(
    mut request: LocalRequest<'c>,
    shop_id: Uuid,
    operator_id: Uuid,
) -> LocalRequest<'c> {
    request.add_header(Header::new("x-shop-id", shop_id.to_string()));
    request.add_header(Header::new("x-actor-type", "operator"));
    request.add_header(Header::new("x-operator-id", operator_id.to_string()));
    request
}

#[rocket::async_test]
async fn conversation_status_route_is_mounted() {
    let client = Client::tracked(backend_api_rust::build_test_rocket())
        .await
        .expect("rocket client");
    let conversation_id = Uuid::new_v4();

    let response = operator_headers(
        client.post(format!("/conversations/{conversation_id}/status")),
        Uuid::new_v4(),
        Uuid::new_v4(),
    )
    .header(ContentType::JSON)
    .body(r#"{"status":"maybe"}"#)
    .dispatch()
    .await;

    assert_eq!(response.status(), Status::BadRequest);
}

#[rocket::async_test]
async fn text_message_alias_route_is_mounted() {
    let client = Client::tracked(backend_api_rust::build_test_rocket())
        .await
        .expect("rocket client");
    let conversation_id = Uuid::new_v4();

    let response = operator_headers(
        client.post(format!("/conversations/{conversation_id}/messages/text")),
        Uuid::new_v4(),
        Uuid::new_v4(),
    )
    .header(ContentType::JSON)
    .body(r#"{"body_text":"ciao dashboard"}"#)
    .dispatch()
    .await;

    assert_eq!(response.status(), Status::ServiceUnavailable);
}

#[rocket::async_test]
async fn product_search_post_route_is_mounted() {
    let client = Client::tracked(backend_api_rust::build_test_rocket())
        .await
        .expect("rocket client");

    let response = operator_headers(
        client.post("/products/search"),
        Uuid::new_v4(),
        Uuid::new_v4(),
    )
    .header(ContentType::JSON)
    .body(
        r#"{
                "query": "runner",
                "title": "Air",
                "sku": "SKU-42",
                "category": "Shoes",
                "collection_handle": "summer",
                "min_price": 10.0,
                "max_price": 50.0,
                "available": true,
                "tag": "sport",
                "metafield_key": "custom.material",
                "metafield_value": "leather",
                "sort": "price_desc",
                "limit": 12
            }"#,
    )
    .dispatch()
    .await;

    assert_eq!(response.status(), Status::ServiceUnavailable);
}

#[rocket::async_test]
async fn customer_search_post_route_is_mounted() {
    let client = Client::tracked(backend_api_rust::build_test_rocket())
        .await
        .expect("rocket client");

    let response = operator_headers(
        client.post("/customers/search"),
        Uuid::new_v4(),
        Uuid::new_v4(),
    )
    .header(ContentType::JSON)
    .body(r#"{"limit":12}"#)
    .dispatch()
    .await;

    assert_eq!(response.status(), Status::ServiceUnavailable);
}

#[rocket::async_test]
async fn customer_lookup_post_route_is_mounted() {
    let client = Client::tracked(backend_api_rust::build_test_rocket())
        .await
        .expect("rocket client");

    let response = operator_headers(
        client.post("/customers/lookup"),
        Uuid::new_v4(),
        Uuid::new_v4(),
    )
    .header(ContentType::JSON)
    .body(r#"{"customer_reference":"not-a-customer"}"#)
    .dispatch()
    .await;

    assert_eq!(response.status(), Status::BadRequest);
}

#[rocket::async_test]
async fn customer_sync_post_route_is_mounted() {
    let client = Client::tracked(backend_api_rust::build_test_rocket())
        .await
        .expect("rocket client");

    let response = operator_headers(
        client.post("/customers/sync"),
        Uuid::new_v4(),
        Uuid::new_v4(),
    )
    .header(ContentType::JSON)
    .body(r#"{}"#)
    .dispatch()
    .await;

    assert_eq!(response.status(), Status::ServiceUnavailable);
}
