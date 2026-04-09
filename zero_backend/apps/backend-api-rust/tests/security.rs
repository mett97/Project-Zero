use rocket::{
    http::{Header, Status},
    local::asynchronous::Client,
};

#[rocket::async_test]
async fn cors_preflight_returns_configured_headers() {
    let client = Client::tracked(backend_api_rust::build_test_rocket())
        .await
        .expect("rocket client");

    let response = client
        .options("/products/search")
        .header(Header::new("Origin", "http://localhost:3000"))
        .header(Header::new("Access-Control-Request-Method", "GET"))
        .dispatch()
        .await;

    assert_eq!(response.status(), Status::NoContent);
    assert_eq!(
        response.headers().get_one("Access-Control-Allow-Origin"),
        Some("http://localhost:3000")
    );
    assert_eq!(
        response
            .headers()
            .get_one("Access-Control-Allow-Credentials"),
        Some("true")
    );
    assert_eq!(
        response.headers().get_one("Access-Control-Expose-Headers"),
        Some("x-request-id")
    );
}

#[rocket::async_test]
async fn widget_events_preflight_allows_dynamic_storefront_origins() {
    let client = Client::tracked(backend_api_rust::build_test_rocket())
        .await
        .expect("rocket client");

    let response = client
        .options("/widget/events")
        .header(Header::new("Origin", "https://demo-shop.myshopify.com"))
        .header(Header::new("Access-Control-Request-Method", "POST"))
        .dispatch()
        .await;

    assert_eq!(response.status(), Status::NoContent);
    assert_eq!(
        response.headers().get_one("Access-Control-Allow-Origin"),
        Some("https://demo-shop.myshopify.com")
    );
    assert_eq!(
        response.headers().get_one("Access-Control-Allow-Methods"),
        Some("GET, POST, PATCH, OPTIONS")
    );
}

#[rocket::async_test]
async fn auth_route_is_rate_limited_in_test_runtime() {
    let client = Client::tracked(backend_api_rust::build_test_rocket())
        .await
        .expect("rocket client");
    let shop_domain = format!("test-shop-{}.myshopify.com", uuid::Uuid::new_v4());
    let path = format!("/auth/shopify/install?shop={shop_domain}");

    let first = client.get(&path).dispatch().await;
    let second = client.get(&path).dispatch().await;
    let third = client.get(&path).dispatch().await;

    assert_eq!(first.status(), Status::ServiceUnavailable);
    assert_eq!(second.status(), Status::ServiceUnavailable);
    assert_eq!(third.status(), Status::TooManyRequests);
}
