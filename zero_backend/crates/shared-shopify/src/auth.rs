use anyhow::Result;
use base64::{engine::general_purpose::STANDARD, Engine as _};
use hmac::{Hmac, Mac};
use sha2::Sha256;
use std::collections::BTreeMap;
use url::form_urlencoded::Serializer;
use uuid::Uuid;

type HmacSha256 = Hmac<Sha256>;

pub fn validate_shop_domain(shop_domain: &str) -> bool {
    let normalized = shop_domain.trim().to_ascii_lowercase();
    if !normalized.ends_with(".myshopify.com") {
        return false;
    }

    normalized
        .chars()
        .all(|character| character.is_ascii_alphanumeric() || character == '-' || character == '.')
}

pub fn generate_state_token() -> String {
    Uuid::new_v4().simple().to_string()
}

pub fn build_authorize_url(
    shop_domain: &str,
    api_key: &str,
    scopes: &[String],
    redirect_uri: &str,
    state: &str,
) -> String {
    let mut serializer = Serializer::new(String::new());
    serializer.append_pair("client_id", api_key);
    serializer.append_pair("scope", &scopes.join(","));
    serializer.append_pair("redirect_uri", redirect_uri);
    serializer.append_pair("state", state);

    format!(
        "https://{shop_domain}/admin/oauth/authorize?{}",
        serializer.finish()
    )
}

pub fn extract_query_value(raw_query: &str, key: &str) -> Option<String> {
    raw_query.split('&').find_map(|segment| {
        let (segment_key, segment_value) = segment.split_once('=')?;
        (segment_key == key).then(|| segment_value.to_owned())
    })
}

pub fn normalize_query_for_hmac(raw_query: &str) -> String {
    let mut params = vec![];

    for segment in raw_query.split('&').filter(|segment| !segment.is_empty()) {
        let Some((key, value)) = segment.split_once('=') else {
            continue;
        };

        if key == "hmac" || key == "signature" {
            continue;
        }

        params.push((key.to_owned(), value.to_owned()));
    }

    params.sort_by(|left, right| left.cmp(right));

    params
        .into_iter()
        .map(|(key, value)| format!("{key}={value}"))
        .collect::<Vec<_>>()
        .join("&")
}

pub fn verify_query_hmac(api_secret: &str, raw_query: &str, provided_hmac: &str) -> Result<bool> {
    let normalized = normalize_query_for_hmac(raw_query);
    let mut mac = HmacSha256::new_from_slice(api_secret.as_bytes())?;
    mac.update(normalized.as_bytes());
    let computed = hex::encode(mac.finalize().into_bytes());

    Ok(constant_time_eq(
        computed.as_bytes(),
        provided_hmac.to_ascii_lowercase().as_bytes(),
    ))
}

pub fn verify_webhook_hmac(
    api_secret: &str,
    raw_body: &[u8],
    provided_signature: &str,
) -> Result<bool> {
    let provided = STANDARD.decode(provided_signature)?;
    let mut mac = HmacSha256::new_from_slice(api_secret.as_bytes())?;
    mac.update(raw_body);
    let computed = mac.finalize().into_bytes();
    Ok(constant_time_eq(computed.as_slice(), provided.as_slice()))
}

fn constant_time_eq(left: &[u8], right: &[u8]) -> bool {
    if left.len() != right.len() {
        return false;
    }

    left.iter()
        .zip(right.iter())
        .fold(0_u8, |accumulator, (lhs, rhs)| accumulator | (lhs ^ rhs))
        == 0
}

#[allow(dead_code)]
pub fn parse_query_map(raw_query: &str) -> BTreeMap<String, String> {
    raw_query
        .split('&')
        .filter_map(|segment| segment.split_once('='))
        .map(|(key, value)| (key.to_owned(), value.to_owned()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{normalize_query_for_hmac, verify_query_hmac, verify_webhook_hmac};
    use base64::Engine as _;
    use hmac::{Hmac, Mac};
    use sha2::Sha256;

    #[test]
    fn verifies_query_hmac() {
        let raw_query =
            "code=test-code&host=test-host&shop=test-shop.myshopify.com&state=abc123&timestamp=1";
        let normalized = normalize_query_for_hmac(raw_query);
        let mut mac = Hmac::<Sha256>::new_from_slice(b"secret").expect("mac");
        mac.update(normalized.as_bytes());
        let provided = hex::encode(mac.finalize().into_bytes());

        let valid = verify_query_hmac("secret", raw_query, &provided).expect("verified");

        assert!(valid);
    }

    #[test]
    fn verifies_webhook_signature() {
        let body = br#"{"id":1,"topic":"products/create"}"#;
        let mut mac = Hmac::<Sha256>::new_from_slice(b"secret").expect("mac");
        mac.update(body);
        let signature =
            base64::engine::general_purpose::STANDARD.encode(mac.finalize().into_bytes());

        let valid = verify_webhook_hmac("secret", body, &signature).expect("valid");

        assert!(valid);
    }
}
