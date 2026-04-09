use rocket::{
    fairing::{Fairing, Info, Kind},
    http::Header,
    Data, Request, Response,
};
use uuid::Uuid;

pub struct RequestIdFairing;

pub fn current_request_id(request: &Request<'_>) -> String {
    request.local_cache(|| Uuid::new_v4().to_string()).clone()
}

#[rocket::async_trait]
impl Fairing for RequestIdFairing {
    fn info(&self) -> Info {
        Info {
            name: "request-id",
            kind: Kind::Request | Kind::Response,
        }
    }

    async fn on_request(&self, request: &mut Request<'_>, _data: &mut Data<'_>) {
        let request_id = request
            .headers()
            .get_one("x-request-id")
            .map(str::to_owned)
            .unwrap_or_else(|| Uuid::new_v4().to_string());

        tracing::info!(
            request_id = %request_id,
            method = %request.method(),
            path = %request.uri().path(),
            "request started"
        );

        request.local_cache(|| request_id);
    }

    async fn on_response<'r>(&self, request: &'r Request<'_>, response: &mut Response<'r>) {
        let request_id = current_request_id(request);
        response.set_header(Header::new("x-request-id", request_id.clone()));

        tracing::info!(
            request_id = %request_id,
            method = %request.method(),
            path = %request.uri().path(),
            status = response.status().code,
            "request completed"
        );
    }
}
