use rocket::{
    fairing::{Fairing, Info, Kind},
    http::Header,
    Request, Response,
};
use shared_config::CorsConfig;

#[derive(Clone)]
pub struct CorsFairing {
    config: CorsConfig,
}

impl CorsFairing {
    pub fn new(config: CorsConfig) -> Self {
        Self { config }
    }

    fn is_widget_event_request(request: &Request<'_>) -> bool {
        request.uri().path().as_str() == "/widget/events"
    }

    fn is_dynamic_widget_origin_allowed(origin: &str, request: &Request<'_>) -> bool {
        Self::is_widget_event_request(request)
            && (origin.starts_with("https://") || origin.starts_with("http://"))
    }

    fn allowed_origin<'a>(&self, request: &'a Request<'_>) -> Option<&'a str> {
        let origin = request.headers().get_one("Origin")?;
        let origin_allowed = self
            .config
            .allowed_origins
            .iter()
            .any(|candidate| candidate == "*" || candidate == origin);

        (origin_allowed || Self::is_dynamic_widget_origin_allowed(origin, request))
            .then_some(origin)
    }
}

#[rocket::async_trait]
impl Fairing for CorsFairing {
    fn info(&self) -> Info {
        Info {
            name: "cors",
            kind: Kind::Response,
        }
    }

    async fn on_response<'r>(&self, request: &'r Request<'_>, response: &mut Response<'r>) {
        let Some(origin) = self.allowed_origin(request) else {
            return;
        };

        response.set_header(Header::new(
            "Access-Control-Allow-Origin",
            origin.to_owned(),
        ));
        response.set_header(Header::new("Vary", "Origin"));
        response.set_header(Header::new(
            "Access-Control-Allow-Methods",
            self.config.allowed_methods.join(", "),
        ));
        response.set_header(Header::new(
            "Access-Control-Allow-Headers",
            self.config.allowed_headers.join(", "),
        ));
        response.set_header(Header::new(
            "Access-Control-Expose-Headers",
            self.config.exposed_headers.join(", "),
        ));
        response.set_header(Header::new(
            "Access-Control-Max-Age",
            self.config.max_age_seconds.to_string(),
        ));
        response.set_header(Header::new("X-Content-Type-Options", "nosniff"));
        response.set_header(Header::new("Referrer-Policy", "same-origin"));

        if self.config.allow_credentials {
            response.set_header(Header::new("Access-Control-Allow-Credentials", "true"));
        }
    }
}
