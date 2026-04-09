use crate::{
    error::{ApiError, ApiResult},
    guards::AuthenticatedActor,
    models::{
        IntentAnalysisApiResponse, ProductReindexApiResponse, RecommendationApiResponse,
        SemanticSearchApiResponse, SemanticSearchQuery,
    },
    services::ai::AiPublicService,
    services::security::enforce_ai_bucket,
    state::ApiState,
};
use rocket::{serde::json::Json, State};
use std::sync::Arc;
use uuid::Uuid;

#[get("/ai/conversations/<conversation_id>/suggestions")]
pub async fn suggestions(
    state: &State<ApiState>,
    actor: AuthenticatedActor,
    conversation_id: String,
) -> ApiResult<Json<RecommendationApiResponse>> {
    enforce_ai_bucket(state.inner(), &actor).await?;
    let ai_service = ai_service(state)?;
    let conversation_id = parse_uuid_param(&conversation_id, "conversation_id")?;
    let result = ai_service
        .conversation_suggestions(&actor, conversation_id)
        .await?;
    Ok(Json(result.into()))
}

#[get("/ai/widget/session-recommendations")]
pub async fn widget_session_recommendations(
    state: &State<ApiState>,
    actor: AuthenticatedActor,
) -> ApiResult<Json<RecommendationApiResponse>> {
    enforce_ai_bucket(state.inner(), &actor).await?;
    let ai_service = ai_service(state)?;
    let result = ai_service.widget_session_recommendations(&actor).await?;
    Ok(Json(result.into()))
}

#[get("/ai/products/semantic-search?<query..>")]
pub async fn semantic_search(
    state: &State<ApiState>,
    actor: AuthenticatedActor,
    query: SemanticSearchQuery,
) -> ApiResult<Json<SemanticSearchApiResponse>> {
    enforce_ai_bucket(state.inner(), &actor).await?;
    let ai_service = ai_service(state)?;
    let result = ai_service
        .semantic_search(&actor, query.into_request(actor.shop_id)?)
        .await?;
    Ok(Json(result.into()))
}

#[get("/ai/conversations/<conversation_id>/intent")]
pub async fn intent(
    state: &State<ApiState>,
    actor: AuthenticatedActor,
    conversation_id: String,
) -> ApiResult<Json<IntentAnalysisApiResponse>> {
    enforce_ai_bucket(state.inner(), &actor).await?;
    let ai_service = ai_service(state)?;
    let conversation_id = parse_uuid_param(&conversation_id, "conversation_id")?;
    let result = ai_service
        .conversation_intent(&actor, conversation_id)
        .await?;
    Ok(Json(result.into()))
}

#[post("/ai/reindex/product/<product_id>")]
pub async fn reindex_product(
    state: &State<ApiState>,
    actor: AuthenticatedActor,
    product_id: String,
) -> ApiResult<Json<ProductReindexApiResponse>> {
    enforce_ai_bucket(state.inner(), &actor).await?;
    let ai_service = ai_service(state)?;
    let product_id = parse_uuid_param(&product_id, "product_id")?;
    let result = ai_service.reindex_product(&actor, product_id).await?;
    Ok(Json(result.into()))
}

fn ai_service(state: &State<ApiState>) -> ApiResult<&Arc<dyn AiPublicService>> {
    state.ai_public_service.as_ref().ok_or_else(|| {
        ApiError::DependencyUnavailable("AI public service not initialized".to_owned())
    })
}

fn parse_uuid_param(value: &str, field: &str) -> ApiResult<Uuid> {
    value
        .parse::<Uuid>()
        .map_err(|_| ApiError::validation(format!("invalid {field}")))
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use async_trait::async_trait;
    use rocket::{
        http::{Header, Status},
        local::asynchronous::Client,
    };
    use shared_ai_clients::{
        ExtractedSignals, IntentAnalysisResponse, RecommendationItem, RecommendationResponse,
        SemanticSearchItem, SemanticSearchRequest, SemanticSearchResponse,
    };
    use shared_domain::{AiRequest, AiRequestStatus};
    use uuid::Uuid;

    use crate::{
        build_test_rocket_with_ai,
        error::ApiResult,
        guards::AuthenticatedActor,
        services::ai::{
            AiPublicService, IntentOrchestrationResult, ProductReindexOrchestrationResult,
            RecommendationOrchestrationResult, SemanticSearchOrchestrationResult,
        },
    };

    #[derive(Default)]
    struct FakeAiPublicService;

    #[async_trait]
    impl AiPublicService for FakeAiPublicService {
        async fn semantic_search(
            &self,
            _actor: &AuthenticatedActor,
            request: SemanticSearchRequest,
        ) -> ApiResult<SemanticSearchOrchestrationResult> {
            Ok(SemanticSearchOrchestrationResult {
                ai_request: test_ai_request("semantic_search"),
                response: SemanticSearchResponse {
                    query_text: request.query_text.unwrap_or_else(|| "runner".to_owned()),
                    items: vec![SemanticSearchItem {
                        product_id: Uuid::new_v4().to_string(),
                        shopify_product_id: "gid://shopify/Product/1".to_owned(),
                        title: "Air Runner".to_owned(),
                        handle: Some("air-runner".to_owned()),
                        vendor: Some("Vendor".to_owned()),
                        category: Some("Shoes".to_owned()),
                        available_for_sale: true,
                        price_min_amount: Some(89.0),
                        price_max_amount: Some(99.0),
                        currency_code: Some("EUR".to_owned()),
                        image_url: None,
                        online_store_url: None,
                        tags: vec!["runner".to_owned()],
                        similarity_score: 0.9,
                        ranking_score: 0.95,
                        match_reason: "semantic".to_owned(),
                    }],
                    top_k: 1,
                },
            })
        }

        async fn conversation_intent(
            &self,
            _actor: &AuthenticatedActor,
            _conversation_id: Uuid,
        ) -> ApiResult<IntentOrchestrationResult> {
            Ok(IntentOrchestrationResult {
                ai_request: test_ai_request("intent_analysis"),
                response: IntentAnalysisResponse {
                    primary_intent: "size_request".to_owned(),
                    confidence: 0.91,
                    normalized_text: "need size 42".to_owned(),
                    ranked_intents: vec![],
                    extracted_signals: ExtractedSignals::default(),
                },
            })
        }

        async fn conversation_suggestions(
            &self,
            _actor: &AuthenticatedActor,
            _conversation_id: Uuid,
        ) -> ApiResult<RecommendationOrchestrationResult> {
            Ok(RecommendationOrchestrationResult {
                ai_request: test_ai_request("recommendations"),
                response: RecommendationResponse {
                    conversation_id: Some(Uuid::new_v4().to_string()),
                    shop_id: Uuid::new_v4().to_string(),
                    primary_intent: "generic_product_discovery".to_owned(),
                    intent_confidence: 0.8,
                    query_text: "runner".to_owned(),
                    recommendations: vec![RecommendationItem {
                        product_id: Uuid::new_v4().to_string(),
                        shopify_product_id: Some("gid://shopify/Product/2".to_owned()),
                        title: "Air Runner".to_owned(),
                        handle: Some("air-runner".to_owned()),
                        image_url: None,
                        online_store_url: None,
                        available_for_sale: true,
                        price_min_amount: Some(99.0),
                        price_max_amount: Some(99.0),
                        currency_code: Some("EUR".to_owned()),
                        score: 0.88,
                        source: "semantic_search".to_owned(),
                        reasons: vec!["matched style".to_owned()],
                        matched_signals: vec!["runner".to_owned()],
                        primary_variant_id: None,
                    }],
                },
            })
        }

        async fn widget_session_recommendations(
            &self,
            _actor: &AuthenticatedActor,
        ) -> ApiResult<RecommendationOrchestrationResult> {
            Ok(RecommendationOrchestrationResult {
                ai_request: test_ai_request("session_recommendations"),
                response: RecommendationResponse {
                    conversation_id: None,
                    shop_id: Uuid::new_v4().to_string(),
                    primary_intent: "generic_product_discovery".to_owned(),
                    intent_confidence: 0.72,
                    query_text: "viewed product air runner".to_owned(),
                    recommendations: vec![RecommendationItem {
                        product_id: Uuid::new_v4().to_string(),
                        shopify_product_id: Some("gid://shopify/Product/3".to_owned()),
                        title: "Session Runner".to_owned(),
                        handle: Some("session-runner".to_owned()),
                        image_url: None,
                        online_store_url: None,
                        available_for_sale: true,
                        price_min_amount: Some(119.0),
                        price_max_amount: Some(119.0),
                        currency_code: Some("EUR".to_owned()),
                        score: 0.91,
                        source: "session_events".to_owned(),
                        reasons: vec!["recent storefront actions".to_owned()],
                        matched_signals: vec!["runner".to_owned()],
                        primary_variant_id: None,
                    }],
                },
            })
        }

        async fn reindex_product(
            &self,
            _actor: &AuthenticatedActor,
            product_id: Uuid,
        ) -> ApiResult<ProductReindexOrchestrationResult> {
            Ok(ProductReindexOrchestrationResult {
                ai_request: test_ai_request("product_reindex"),
                product_id,
                model_name: "hash-v1".to_owned(),
                embedding_dimension: 2,
                latency_ms: 12,
            })
        }
    }

    fn test_ai_request(request_type: &str) -> AiRequest {
        AiRequest {
            id: Uuid::new_v4(),
            shop_id: Uuid::new_v4(),
            conversation_id: None,
            message_id: None,
            customer_id: None,
            requested_by_operator_id: None,
            service_name: "test".to_owned(),
            request_type: request_type.to_owned(),
            status: AiRequestStatus::Succeeded,
            model_name: None,
            idempotency_key: None,
            input_payload: serde_json::json!({}),
            output_payload: serde_json::json!({}),
            error_payload: serde_json::json!({}),
            error_message: None,
            latency_ms: Some(10),
            created_at: chrono::Utc::now(),
            updated_at: chrono::Utc::now(),
            completed_at: Some(chrono::Utc::now()),
        }
    }

    fn operator_headers(
        mut request: rocket::local::asynchronous::LocalRequest<'_>,
    ) -> rocket::local::asynchronous::LocalRequest<'_> {
        request.add_header(Header::new("x-shop-id", Uuid::new_v4().to_string()));
        request.add_header(Header::new("x-actor-type", "operator"));
        request
    }

    fn widget_headers(
        mut request: rocket::local::asynchronous::LocalRequest<'_>,
    ) -> rocket::local::asynchronous::LocalRequest<'_> {
        request.add_header(Header::new("x-shop-id", Uuid::new_v4().to_string()));
        request.add_header(Header::new("x-actor-type", "widget"));
        request.add_header(Header::new(
            "x-widget-session-token",
            "widget-session-token",
        ));
        request
    }

    #[rocket::async_test]
    async fn semantic_search_endpoint_uses_ai_service() {
        let rocket = build_test_rocket_with_ai(Arc::new(FakeAiPublicService));
        let client = Client::tracked(rocket).await.expect("client");

        let response =
            operator_headers(client.get("/ai/products/semantic-search?query_text=runner"))
                .dispatch()
                .await;

        assert_eq!(response.status(), Status::Ok);
        let body = response.into_string().await.expect("body");
        assert!(body.contains("\"query_text\":\"runner\""));
        assert!(body.contains("\"ai_request_id\""));
    }

    #[rocket::async_test]
    async fn intent_endpoint_uses_ai_service() {
        let rocket = build_test_rocket_with_ai(Arc::new(FakeAiPublicService));
        let client = Client::tracked(rocket).await.expect("client");
        let conversation_id = Uuid::new_v4();

        let response =
            operator_headers(client.get(format!("/ai/conversations/{conversation_id}/intent")))
                .dispatch()
                .await;

        assert_eq!(response.status(), Status::Ok);
        let body = response.into_string().await.expect("body");
        assert!(body.contains("\"primary_intent\":\"size_request\""));
    }

    #[rocket::async_test]
    async fn widget_can_access_intent_endpoint() {
        let rocket = build_test_rocket_with_ai(Arc::new(FakeAiPublicService));
        let client = Client::tracked(rocket).await.expect("client");
        let conversation_id = Uuid::new_v4();

        let response =
            widget_headers(client.get(format!("/ai/conversations/{conversation_id}/intent")))
                .dispatch()
                .await;

        assert_eq!(response.status(), Status::Ok);
        let body = response.into_string().await.expect("body");
        assert!(body.contains("\"primary_intent\":\"size_request\""));
    }

    #[rocket::async_test]
    async fn widget_can_access_suggestions_endpoint() {
        let rocket = build_test_rocket_with_ai(Arc::new(FakeAiPublicService));
        let client = Client::tracked(rocket).await.expect("client");
        let conversation_id = Uuid::new_v4();

        let response =
            widget_headers(client.get(format!("/ai/conversations/{conversation_id}/suggestions")))
                .dispatch()
                .await;

        assert_eq!(response.status(), Status::Ok);
        let body = response.into_string().await.expect("body");
        assert!(body.contains("\"primary_intent\":\"generic_product_discovery\""));
    }

    #[rocket::async_test]
    async fn widget_can_access_session_recommendations_endpoint() {
        let rocket = build_test_rocket_with_ai(Arc::new(FakeAiPublicService));
        let client = Client::tracked(rocket).await.expect("client");

        let response = widget_headers(client.get("/ai/widget/session-recommendations"))
            .dispatch()
            .await;

        assert_eq!(response.status(), Status::Ok);
        let body = response.into_string().await.expect("body");
        assert!(body.contains("\"source\":\"session_events\""));
        assert!(body.contains("\"title\":\"Session Runner\""));
    }
}
