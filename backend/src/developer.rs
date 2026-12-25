use crate::ApiError;
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use base64::Engine;
use percent_encoding::{percent_decode_str, utf8_percent_encode, AsciiSet, CONTROLS};
use qrcode::render::svg;
use qrcode::QrCode;
use serde_json::{json, Value};
use uuid::Uuid;
use worker::Headers;

pub const MAX_BODY_BYTES: usize = 64 * 1024;

const FRAGMENT: &AsciiSet = &CONTROLS
    .add(b' ')
    .add(b'"')
    .add(b'<')
    .add(b'>')
    .add(b'`')
    .add(b'#')
    .add(b'%')
    .add(b'&')
    .add(b'+')
    .add(b'=');

pub async fn read_body(req: &mut worker::Request, limit: usize) -> Result<String, ApiError> {
    if let Some(len) = req.headers().get("Content-Length").ok().flatten() {
        if len.parse::<usize>().unwrap_or(usize::MAX) > limit {
            return Err(ApiError::PayloadTooLarge);
        }
    }
    let bytes = req
        .bytes()
        .await
        .map_err(|_| ApiError::InvalidParameter("could not read body".into()))?;
    if bytes.len() > limit {
        return Err(ApiError::PayloadTooLarge);
    }
    String::from_utf8(bytes.to_vec())
        .map_err(|_| ApiError::InvalidParameter("body must be UTF-8".into()))
}

pub fn base64_encode(input: &str, url_safe: bool) -> String {
    if url_safe {
        URL_SAFE_NO_PAD.encode(input.as_bytes())
    } else {
        STANDARD.encode(input.as_bytes())
    }
}

pub fn base64_decode(input: &str, url_safe: bool) -> Result<String, ApiError> {
    let bytes = if url_safe {
        URL_SAFE_NO_PAD.decode(input)
    } else {
        STANDARD.decode(input)
    }
    .map_err(|_| ApiError::InvalidParameter("invalid base64".into()))?;
    String::from_utf8(bytes)
        .map_err(|_| ApiError::InvalidParameter("decoded bytes are not UTF-8".into()))
}

pub fn url_encode(input: &str) -> String {
    utf8_percent_encode(input, FRAGMENT).to_string()
}

pub fn url_decode(input: &str) -> Result<String, ApiError> {
    percent_decode_str(input)
        .decode_utf8()
        .map(|s| s.into_owned())
        .map_err(|_| ApiError::InvalidParameter("invalid UTF-8 percent encoding".into()))
}

fn random_u32() -> u32 {
    getrandom::u32().expect("CSPRNG unavailable")
}

fn secure_range(min: i64, max: i64) -> Result<i64, ApiError> {
    let span = max as u128 - min as u128 + 1;
    let threshold = (u32::MAX as u128 + 1) - ((u32::MAX as u128 + 1) % span);
    loop {
        let v = random_u32() as u128;
        if v < threshold {
            return Ok((min as u128 + v % span) as i64);
        }
    }
}

pub fn random_data(min: i64, max: i64) -> Result<Value, ApiError> {
    if min > max {
        return Err(ApiError::InvalidParameter("min must be <= max".into()));
    }
    let n = secure_range(min, max)?;
    let mut b = [0u8; 16];
    getrandom::fill(&mut b).expect("CSPRNG unavailable");
    Ok(json!({
        "number": n,
        "hex": b.iter().map(|x| format!("{x:02x}")).collect::<String>(),
    }))
}

const LOWER: &[u8] = b"abcdefghijklmnopqrstuvwxyz";
const UPPER: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ";
const DIGITS: &[u8] = b"0123456789";
const SYMBOLS: &[u8] = b"!@#$%^&*()-_=+[]{}?";

pub fn generate_password(
    len: usize,
    upper: bool,
    digits: bool,
    symbols: bool,
) -> Result<String, ApiError> {
    if !(8..=128).contains(&len) {
        return Err(ApiError::InvalidParameter(
            "length must be between 8 and 128".into(),
        ));
    }
    let mut sets: Vec<&[u8]> = vec![LOWER];
    if upper {
        sets.push(UPPER);
    }
    if digits {
        sets.push(DIGITS);
    }
    if symbols {
        sets.push(SYMBOLS);
    }
    let all: Vec<u8> = sets.iter().flat_map(|s| s.iter().copied()).collect();
    let mut chars: Vec<u8> = Vec::with_capacity(len);
    for s in &sets {
        chars.push(s[secure_range(0, s.len() as i64 - 1)? as usize]);
    }
    while chars.len() < len {
        chars.push(all[secure_range(0, all.len() as i64 - 1)? as usize]);
    }
    for i in (1..chars.len()).rev() {
        let j = secure_range(0, i as i64)? as usize;
        chars.swap(i, j);
    }
    Ok(String::from_utf8(chars).unwrap())
}

pub fn uuid_v4() -> String {
    Uuid::new_v4().to_string()
}

pub fn qr_svg(input: &str) -> Result<String, ApiError> {
    if input.is_empty() || input.len() > 1024 {
        return Err(ApiError::InvalidParameter(
            "text must be 1..=1024 bytes".into(),
        ));
    }
    let code = QrCode::new(input)
        .map_err(|_| ApiError::InvalidParameter("text too long for QR".into()))?;
    let svg = code
        .render::<svg::Color>()
        .min_dimensions(200, 200)
        .max_dimensions(512, 512)
        .dark_color(svg::Color("#000000"))
        .light_color(svg::Color("#ffffff"))
        .build();
    Ok(svg)
}

pub fn http_status_data(code: u16) -> Result<Value, ApiError> {
    const STATUSES: &[(u16, &str)] = &[
        (100, "Continue"),
        (101, "Switching Protocols"),
        (102, "Processing"),
        (200, "OK"),
        (201, "Created"),
        (202, "Accepted"),
        (204, "No Content"),
        (206, "Partial Content"),
        (301, "Moved Permanently"),
        (302, "Found"),
        (304, "Not Modified"),
        (307, "Temporary Redirect"),
        (308, "Permanent Redirect"),
        (400, "Bad Request"),
        (401, "Unauthorized"),
        (403, "Forbidden"),
        (404, "Not Found"),
        (405, "Method Not Allowed"),
        (408, "Request Timeout"),
        (409, "Conflict"),
        (410, "Gone"),
        (413, "Payload Too Large"),
        (415, "Unsupported Media Type"),
        (418, "I'm a teapot"),
        (422, "Unprocessable Content"),
        (429, "Too Many Requests"),
        (500, "Internal Server Error"),
        (501, "Not Implemented"),
        (502, "Bad Gateway"),
        (503, "Service Unavailable"),
        (504, "Gateway Timeout"),
    ];
    let reason = STATUSES
        .iter()
        .find(|(c, _)| *c == code)
        .map(|(_, r)| *r)
        .ok_or_else(|| ApiError::InvalidParameter("unknown HTTP status code".into()))?;
    Ok(json!({"code": code, "reason": reason}))
}

pub fn echo_data(body: &str, headers: &Headers) -> Result<Value, ApiError> {
    let content_type = headers
        .get("Content-Type")
        .ok()
        .flatten()
        .unwrap_or_default();
    let data = if content_type.contains("json") {
        serde_json::from_str::<Value>(body)
            .map_err(|_| ApiError::InvalidParameter("malformed JSON".into()))?
    } else {
        Value::String(body.to_string())
    };
    Ok(json!({"body": data, "content_type": content_type}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_roundtrip() {
        assert_eq!(base64_encode("hello", false), "aGVsbG8=");
        assert_eq!(base64_decode("aGVsbG8=", false).unwrap(), "hello");
        assert_eq!(base64_decode("!!!", false).unwrap_err().status(), 400);
        assert_eq!(base64_encode("hi!", true), "aGkh");
    }

    #[test]
    fn url_roundtrip_utf8() {
        let e = url_encode("a b&c=é");
        assert!(!e.contains(' '));
        assert_eq!(url_decode(&e).unwrap(), "a b&c=é");
    }

    #[test]
    fn password_constraints() {
        let p = generate_password(16, true, true, true).unwrap();
        assert_eq!(p.len(), 16);
        assert!(p.chars().any(|c| c.is_ascii_lowercase()));
        assert!(p.chars().any(|c| c.is_ascii_uppercase()));
        assert!(p.chars().any(|c| c.is_ascii_digit()));
        assert!(generate_password(4, false, false, false).is_err());
    }

    #[test]
    fn random_and_uuid() {
        let v = random_data(10, 20).unwrap();
        assert!((10..=20).contains(&v["number"].as_i64().unwrap()));
        assert!(random_data(20, 10).is_err());
        assert_eq!(uuid_v4().len(), 36);
    }

    #[test]
    fn qr_and_status() {
        let s = qr_svg("hello").unwrap();
        assert!(s.contains("<svg"));
        assert!(qr_svg("").is_err());
        assert_eq!(http_status_data(404).unwrap()["reason"], "Not Found");
        assert!(http_status_data(999).is_err());
    }
}
