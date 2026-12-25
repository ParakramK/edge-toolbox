use crate::ApiError;
use serde_json::{json, Value};
use worker::{Fetch, Method, Request};

const MAX_NAME: usize = 253;
const ALLOWED_TYPES: &[&str] = &["A", "AAAA", "TXT", "MX", "NS", "CNAME"];
const TIMEOUT_MS: u32 = 5000;

pub fn validate_query(name: &str, kind: &str) -> Result<(String, String), ApiError> {
    let kind = kind.to_ascii_uppercase();
    if !ALLOWED_TYPES.contains(&kind.as_str()) {
        return Err(ApiError::InvalidParameter("unsupported DNS type".into()));
    }
    if name.is_empty() || name.len() > MAX_NAME {
        return Err(ApiError::InvalidParameter("invalid domain name".into()));
    }
    let stripped = name.trim_end_matches('.');
    if stripped.contains(':') {
        return Err(ApiError::InvalidParameter("invalid domain name".into()));
    }
    let labels: Vec<&str> = stripped.split('.').collect();
    if labels.len() == 4 && labels.iter().all(|l| l.parse::<u8>().is_ok()) {
        return Err(ApiError::InvalidParameter(
            "IP addresses are not allowed".into(),
        ));
    }
    if labels.iter().any(|label| {
        label.is_empty()
            || label.len() > 63
            || !label
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-')
            || label.starts_with('-')
            || label.ends_with('-')
    }) {
        return Err(ApiError::InvalidParameter("invalid domain name".into()));
    }
    Ok((stripped.to_ascii_lowercase(), kind))
}

pub async fn lookup(name: &str, kind: &str, endpoint: &str) -> Result<worker::Response, ApiError> {
    let (name, kind) = validate_query(name, kind)?;
    let url = format!("{endpoint}?name={name}&type={kind}");
    let mut req = Request::new(&url, Method::Get).map_err(|_| ApiError::UpstreamError)?;
    req.headers_mut()
        .map_err(|_| ApiError::UpstreamError)?
        .set("Accept", "application/dns-json")
        .map_err(|_| ApiError::UpstreamError)?;

    let signal = web_sys::AbortSignal::timeout_with_u32(TIMEOUT_MS).into();
    let mut res = Fetch::Request(req)
        .send_with_signal(&signal)
        .await
        .map_err(|_| ApiError::UpstreamError)?;
    if res.status_code() != 200 {
        return Err(ApiError::UpstreamError);
    }
    let body: Value = res.json().await.map_err(|_| ApiError::UpstreamError)?;
    if !body.get("Status").and_then(Value::as_i64).is_some() {
        return Err(ApiError::UpstreamError);
    }
    let filtered = json!({
        "Status": body.get("Status"),
        "Question": body.get("Question"),
        "Answer": body.get("Answer"),
    });
    let body = json!({"success": true, "data": filtered});
    let mut out = worker::Response::from_json(&body).map_err(|_| ApiError::UpstreamError)?;
    out.headers_mut()
        .set("Cache-Control", "public, max-age=60")
        .map_err(|_| ApiError::UpstreamError)?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_domain_and_type() {
        assert_eq!(
            validate_query("Example.COM.", "a").unwrap(),
            ("example.com".into(), "A".into())
        );
        assert!(validate_query("", "A").is_err());
        assert!(validate_query("127.0.0.1", "A").is_err());
        assert!(validate_query("https://example.com", "A").is_err());
        assert!(validate_query("a..b", "A").is_err());
        assert!(validate_query("-bad.example", "A").is_err());
        assert!(validate_query("example.com", "ANY").is_err());
    }
}
