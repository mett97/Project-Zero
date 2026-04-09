use rocket::{http::Status, local::asynchronous::Client};

#[rocket::async_test]
async fn widget_chat_route_serves_browser_widget() {
    let client = Client::tracked(backend_api_rust::build_test_rocket())
        .await
        .expect("rocket client");

    let response = client
        .get("/widget/chat?shop=test-shop.myshopify.com")
        .dispatch()
        .await;
    assert_eq!(response.status(), Status::Ok);
    assert_eq!(
        response.content_type(),
        Some(rocket::http::ContentType::HTML)
    );
    assert_eq!(response.headers().get_one("X-Frame-Options"), None);

    let body = response.into_string().await.expect("widget body");
    assert!(body.contains("Zero chat widget"));
    assert!(body.contains("Widget chat browser"));
    assert!(body.contains("Aggiungi al carrello"));
    assert!(body.contains("AI radar"));
    assert!(body.contains("Invia file"));
    assert!(body.contains("localStorage"));
    assert!(body.contains("conversation_id"));
}

#[rocket::async_test]
async fn widget_chat_route_supports_embed_mode() {
    let client = Client::tracked(backend_api_rust::build_test_rocket())
        .await
        .expect("rocket client");

    let response = client
        .get("/widget/chat?shop=test-shop.myshopify.com&embed=1")
        .dispatch()
        .await;
    assert_eq!(response.status(), Status::Ok);

    let body = response.into_string().await.expect("widget body");
    assert!(body.contains("class=\"widget-page embed-mode\""));
    assert!(body.contains("\"embed\":true"));
}
