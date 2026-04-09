use rocket::{http::Status, local::asynchronous::Client};

#[rocket::async_test]
async fn theme_editor_app_embed_route_redirects_to_shopify_customize() {
    let client = Client::tracked(backend_api_rust::build_test_rocket())
        .await
        .expect("rocket client");

    let response = client
        .get("/auth/shopify/theme-editor/app-embed?shop=test-shop.myshopify.com")
        .dispatch()
        .await;

    assert_eq!(response.status(), Status::SeeOther);
    assert_eq!(
        response.headers().get_one("Location"),
        Some(
            "https://test-shop.myshopify.com/admin/themes/current/editor?context=apps&template=index&activateAppId=shopify-key%2Fzero_chat_embed",
        )
    );
}

#[rocket::async_test]
async fn theme_editor_app_embed_route_rejects_invalid_shop() {
    let client = Client::tracked(backend_api_rust::build_test_rocket())
        .await
        .expect("rocket client");

    let response = client
        .get("/auth/shopify/theme-editor/app-embed?shop=invalid-shop.example.com")
        .dispatch()
        .await;

    assert_eq!(response.status(), Status::BadRequest);
}

#[rocket::async_test]
async fn webhook_root_route_is_mounted_for_shopify_cli_dev() {
    let client = Client::tracked(backend_api_rust::build_test_rocket())
        .await
        .expect("rocket client");

    let response = client
        .post("/auth/shopify/webhooks")
        .header(rocket::http::Header::new(
            "x-shopify-hmac-sha256",
            "invalid",
        ))
        .header(rocket::http::Header::new(
            "x-shopify-shop-domain",
            "test-shop.myshopify.com",
        ))
        .header(rocket::http::Header::new(
            "x-shopify-topic",
            "APP_UNINSTALLED",
        ))
        .body("{}")
        .dispatch()
        .await;

    assert_ne!(response.status(), Status::NotFound);
}
