use crate::developer::read_body;
use crate::ApiError;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use serde_json::{json, Value};
use url::Url;
use worker::kv::KvStore;

const MAX_PASTE_BYTES: usize = 64 * 1024;
const MIN_TTL_SECONDS: u64 = 60;
const MAX_TTL_SECONDS: u64 = 30 * 24 * 3600;
const ID_BYTES: usize = 12;

fn new_id() -> String {
    let mut b = [0u8; ID_BYTES];
    getrandom::fill(&mut b).expect("CSPRNG unavailable");
    URL_SAFE_NO_PAD.encode(b)
}

fn parse_ttl(value: Option<String>) -> Result<u64, ApiError> {
    let ttl = value
        .unwrap_or_else(|| "86400".into())
        .parse::<u64>()
        .map_err(|_| ApiError::InvalidParameter("invalid expires_in".into()))?;
    if !(MIN_TTL_SECONDS..=MAX_TTL_SECONDS).contains(&ttl) {
        return Err(ApiError::InvalidParameter(
            "expires_in must be between 60 and 2592000 seconds".into(),
        ));
    }
    Ok(ttl)
}

fn validate_target(raw: &str) -> Result<String, ApiError> {
    let u = Url::parse(raw).map_err(|_| ApiError::InvalidParameter("invalid url".into()))?;
    if !matches!(u.scheme(), "http" | "https") || !u.has_host() {
        return Err(ApiError::InvalidParameter(
            "url must be http or https".into(),
        ));
    }
    if !u.username().is_empty() || u.password().is_some() {
        return Err(ApiError::InvalidParameter(
            "credentials in url are not allowed".into(),
        ));
    }
    Ok(u.to_string())
}

pub async fn shorten(req: &mut worker::Request, kv: &KvStore) -> Result<Value, ApiError> {
    let body = read_body(req, MAX_PASTE_BYTES).await?;
    let v: Value = serde_json::from_str(&body)
        .map_err(|_| ApiError::InvalidParameter("malformed JSON".into()))?;
    let url = v["url"]
        .as_str()
        .ok_or_else(|| ApiError::InvalidParameter("missing url".into()))?;
    let target = validate_target(url)?;
    let ttl = parse_ttl(v["expires_in"].as_u64().map(|n| n.to_string()))?;
    let id = new_id();
    kv.put(&format!("link:{id}"), target)
        .map_err(|_| ApiError::StorageUnavailable)?
        .expiration_ttl(ttl)
        .execute()
        .await
        .map_err(|_| ApiError::StorageUnavailable)?;
    Ok(json!({"id": id, "expires_in": ttl}))
}

pub async fn redirect(kv: &KvStore, id: &str) -> Result<worker::Response, ApiError> {
    if id.len() != 16
        || !id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    {
        return Err(ApiError::NotFound);
    }
    let target = kv
        .get(&format!("link:{id}"))
        .text()
        .await
        .map_err(|_| ApiError::StorageUnavailable)?
        .ok_or(ApiError::NotFound)?;
    let mut res = worker::Response::empty()
        .map_err(|_| ApiError::StorageUnavailable)?
        .with_status(302);
    res.headers_mut()
        .set("Location", &target)
        .and_then(|_| res.headers_mut().set("Cache-Control", "no-store"))
        .map_err(|_| ApiError::StorageUnavailable)?;
    Ok(res)
}

pub async fn create_paste(req: &mut worker::Request, kv: &KvStore) -> Result<Value, ApiError> {
    let body = read_body(req, MAX_PASTE_BYTES).await?;
    let v: Value = serde_json::from_str(&body)
        .map_err(|_| ApiError::InvalidParameter("malformed JSON".into()))?;
    let content = v["content"]
        .as_str()
        .ok_or_else(|| ApiError::InvalidParameter("missing content".into()))?;
    if content.is_empty() || content.len() > MAX_PASTE_BYTES {
        return Err(ApiError::InvalidParameter(
            "content must be 1..=65536 bytes".into(),
        ));
    }
    let ttl = parse_ttl(v["expires_in"].as_u64().map(|n| n.to_string()))?;
    let id = new_id();
    kv.put(&format!("paste:{id}"), content)
        .map_err(|_| ApiError::StorageUnavailable)?
        .expiration_ttl(ttl)
        .execute()
        .await
        .map_err(|_| ApiError::StorageUnavailable)?;
    Ok(json!({"id": id, "expires_in": ttl}))
}

pub async fn get_paste(kv: &KvStore, id: &str) -> Result<worker::Response, ApiError> {
    if id.len() != 16
        || !id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    {
        return Err(ApiError::NotFound);
    }
    let content = kv
        .get(&format!("paste:{id}"))
        .text()
        .await
        .map_err(|_| ApiError::StorageUnavailable)?
        .ok_or(ApiError::NotFound)?;
    let mut res = worker::Response::from_bytes(content.into_bytes())
        .map_err(|_| ApiError::StorageUnavailable)?;
    let h = res.headers_mut();
    h.set("Content-Type", "text/plain; charset=utf-8")
        .and_then(|_| h.set("X-Content-Type-Options", "nosniff"))
        .and_then(|_| h.set("Content-Security-Policy", "default-src 'none'; sandbox"))
        .and_then(|_| h.set("Cache-Control", "no-store"))
        .map_err(|_| ApiError::StorageUnavailable)?;
    Ok(res)
}

pub fn paste_path(req: &worker::Request) -> Option<String> {
    let path = req.path();
    path.strip_prefix("/api/v1/paste/").map(str::to_owned)
}

pub fn short_path(req: &worker::Request) -> Option<String> {
    let path = req.path();
    path.strip_prefix("/s/").map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_target_url() {
        assert!(validate_target("https://example.com/a?b=1").is_ok());
        assert!(validate_target("http://example.com").is_ok());
        assert!(validate_target("javascript:alert(1)").is_err());
        assert!(validate_target("https://user:pass@example.com").is_err());
    }

    #[test]
    fn ttl_bounds_and_ids() {
        assert_eq!(parse_ttl(None).unwrap(), 86400);
        assert!(parse_ttl(Some("10".into())).is_err());
        assert!(parse_ttl(Some("999999999".into())).is_err());
        assert_eq!(new_id().len(), 16);
    }
}
