use rocket::{http::Status, local::asynchronous::Client};

#[rocket::async_test]
async fn live_health_endpoint_exists() {
    let client = Client::tracked(backend_api_rust::build_test_rocket())
        .await
        .expect("rocket client");

    let response = client.get("/health/live").dispatch().await;
    assert_eq!(response.status(), Status::Ok);
}

#[rocket::async_test]
async fn ready_health_reports_missing_db_and_redis() {
    let client = Client::tracked(backend_api_rust::build_test_rocket())
        .await
        .expect("rocket client");

    let response = client.get("/health/ready").dispatch().await;
    assert_eq!(response.status(), Status::ServiceUnavailable);

    let body = response.into_string().await.expect("ready body");
    assert!(body.contains("\"name\":\"postgres\""));
    assert!(body.contains("\"name\":\"redis\""));
    assert!(body.contains("\"status\":\"degraded\""));
}
