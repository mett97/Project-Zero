use rocket::request::{FromRequest, Outcome, Request};

#[derive(Debug, Clone)]
pub struct RawQueryString(pub String);

#[rocket::async_trait]
impl<'r> FromRequest<'r> for RawQueryString {
    type Error = ();

    async fn from_request(request: &'r Request<'_>) -> Outcome<Self, Self::Error> {
        let value = request
            .uri()
            .query()
            .map(|query| query.to_string())
            .unwrap_or_default();

        Outcome::Success(Self(value))
    }
}
