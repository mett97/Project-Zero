use rocket::{http::Status, local::asynchronous::Client};

#[rocket::async_test]
async fn root_path_serves_embedded_shopify_frontend() {
    let client = Client::tracked(backend_api_rust::build_test_rocket())
        .await
        .expect("rocket client");

    let response = client
        .get("/?embedded=1&host=YWRtaW4uc2hvcGlmeS5jb20&shop=test-shop.myshopify.com&id_token=test")
        .dispatch()
        .await;
    assert_eq!(response.status(), Status::Ok);
    assert_eq!(
        response.content_type(),
        Some(rocket::http::ContentType::HTML)
    );
    assert_eq!(
        response.headers().get_one("Content-Security-Policy"),
        Some("frame-ancestors *;")
    );
    assert_eq!(response.headers().get_one("X-Frame-Options"), None);
}

#[rocket::async_test]
async fn app_home_serves_embedded_shopify_frontend() {
    let client = Client::tracked(backend_api_rust::build_test_rocket())
        .await
        .expect("rocket client");

    let response = client
        .get("/app?shop=test-shop.myshopify.com")
        .dispatch()
        .await;
    assert_eq!(response.status(), Status::Ok);
    assert_eq!(
        response.content_type(),
        Some(rocket::http::ContentType::HTML)
    );
    assert_eq!(
        response.headers().get_one("Content-Security-Policy"),
        Some("frame-ancestors *;")
    );
    assert_eq!(response.headers().get_one("X-Frame-Options"), None);

    let body = response.into_string().await.expect("app body");
    assert!(body.contains("content=\"shopify-key\""));
    assert!(body.contains("cdn.shopify.com/shopifycloud/app-bridge.js"));
    assert!(body.contains("cdn.shopify.com/shopifycloud/polaris.js"));
    assert!(body.contains("Console conversazioni"));
    assert!(body.contains("Inbox conversazioni"));
    assert!(body.contains("Catalogo live"));
    assert!(body.contains("Mirror widget"));
    assert!(body.contains("AI copilota"));
    assert!(body.contains("Ricerca AI"));
    assert!(body.contains("/widget/chat"));
}

#[rocket::async_test]
async fn customer_sync_route_serves_embedded_shopify_frontend() {
    let client = Client::tracked(backend_api_rust::build_test_rocket())
        .await
        .expect("rocket client");

    let response = client
        .get("/app/customer-sync?shop=test-shop.myshopify.com")
        .dispatch()
        .await;
    assert_eq!(response.status(), Status::Ok);
    assert_eq!(
        response.content_type(),
        Some(rocket::http::ContentType::HTML)
    );

    let body = response.into_string().await.expect("app body");
    assert!(body.contains("Sync clienti"));
    assert!(body.contains("/customers/sync/full"));
}
