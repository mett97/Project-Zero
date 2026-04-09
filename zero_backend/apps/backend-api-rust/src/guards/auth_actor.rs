use rocket::{
    http::Status,
    request::{FromRequest, Outcome, Request},
};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub enum ActorKind {
    Operator {
        operator_id: Option<Uuid>,
    },
    Widget {
        customer_id: Option<Uuid>,
        session_token: Option<String>,
    },
}

#[derive(Debug, Clone)]
pub struct AuthenticatedActor {
    pub shop_id: Uuid,
    pub kind: ActorKind,
}

impl AuthenticatedActor {
    pub fn operator_id(&self) -> Option<Uuid> {
        match &self.kind {
            ActorKind::Operator { operator_id } => *operator_id,
            ActorKind::Widget { .. } => None,
        }
    }

    pub fn customer_id(&self) -> Option<Uuid> {
        match &self.kind {
            ActorKind::Widget { customer_id, .. } => *customer_id,
            ActorKind::Operator { .. } => None,
        }
    }

    pub fn session_token(&self) -> Option<&str> {
        match &self.kind {
            ActorKind::Widget { session_token, .. } => session_token.as_deref(),
            ActorKind::Operator { .. } => None,
        }
    }

    pub fn is_operator(&self) -> bool {
        matches!(self.kind, ActorKind::Operator { .. })
    }

    pub fn is_widget(&self) -> bool {
        matches!(self.kind, ActorKind::Widget { .. })
    }
}

#[rocket::async_trait]
impl<'r> FromRequest<'r> for AuthenticatedActor {
    type Error = &'static str;

    async fn from_request(request: &'r Request<'_>) -> Outcome<Self, Self::Error> {
        let headers = request.headers();

        // ── Strategy 1: Bearer JWT session token (standalone dashboard) ──
        if let Some(auth_header) = headers.get_one("authorization") {
            if let Some(token) = auth_header.strip_prefix("Bearer ") {
                let session_service = request
                    .rocket()
                    .state::<crate::state::ApiState>()
                    .and_then(|state| state.services.as_ref())
                    .map(|services| &services.sessions);

                if let Some(session_service) = session_service {
                    match session_service.verify_session_token(token) {
                        Ok(claims) => {
                            return Outcome::Success(Self {
                                shop_id: claims.shop_id,
                                kind: ActorKind::Operator {
                                    operator_id: Some(claims.sub),
                                },
                            });
                        }
                        Err(_) => {
                            // Token invalid/expired – fall through to header-based auth
                        }
                    }
                }
            }
        }

        // ── Strategy 2: x-* header based auth (embedded app) ──
        let Some(shop_id) = headers.get_one("x-shop-id") else {
            return Outcome::Error((Status::Unauthorized, "missing x-shop-id"));
        };
        let Ok(shop_id) = shop_id.parse::<Uuid>() else {
            return Outcome::Error((Status::Unauthorized, "invalid x-shop-id"));
        };

        let Some(actor_type) = headers.get_one("x-actor-type") else {
            return Outcome::Error((Status::Unauthorized, "missing x-actor-type"));
        };

        match actor_type {
            "operator" => {
                let operator_id = match headers.get_one("x-operator-id") {
                    Some(value) => match value.parse::<Uuid>() {
                        Ok(parsed) => Some(parsed),
                        Err(_) => {
                            return Outcome::Error((Status::Unauthorized, "invalid x-operator-id"))
                        }
                    },
                    None => None,
                };

                Outcome::Success(Self {
                    shop_id,
                    kind: ActorKind::Operator { operator_id },
                })
            }
            "widget" => {
                let customer_id = match headers.get_one("x-customer-id") {
                    Some(value) => match value.parse::<Uuid>() {
                        Ok(parsed) => Some(parsed),
                        Err(_) => {
                            return Outcome::Error((Status::Unauthorized, "invalid x-customer-id"))
                        }
                    },
                    None => None,
                };

                Outcome::Success(Self {
                    shop_id,
                    kind: ActorKind::Widget {
                        customer_id,
                        session_token: headers.get_one("x-widget-session-token").map(str::to_owned),
                    },
                })
            }
            _ => Outcome::Error((Status::Unauthorized, "unsupported x-actor-type")),
        }
    }
}
