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

const CROCKFORD: &[u8] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";

pub fn ulid() -> String {
    ulid_at(routes_now_ms())
}

fn routes_now_ms() -> u128 {
    crate::routes::now_millis().max(0) as u128
}

fn ulid_at(ms: u128) -> String {
    let mut rnd = [0u8; 10];
    getrandom::fill(&mut rnd).expect("CSPRNG unavailable");
    let mut out = String::with_capacity(26);
    for i in (0..10).rev() {
        out.push(CROCKFORD[((ms >> (i * 5)) & 31) as usize] as char);
    }
    // 80-bit randomness as 16 base32 chars (low 80 bits of the random bytes).
    let mut v: u128 = 0;
    for b in rnd {
        v = (v << 8) | b as u128;
    }
    for i in (0..16).rev() {
        out.push(CROCKFORD[((v >> (i * 5)) & 31) as usize] as char);
    }
    out
}

const BASE32: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";

fn base32_encode(data: &[u8]) -> String {
    let mut out = String::new();
    for chunk in data.chunks(5) {
        let mut buf = [0u8; 5];
        buf[..chunk.len()].copy_from_slice(chunk);
        let n = u64::from_be_bytes([0, 0, 0, buf[0], buf[1], buf[2], buf[3], buf[4]]);
        let chars = (chunk.len() * 8) / 5 + if (chunk.len() * 8) % 5 > 0 { 1 } else { 0 };
        for i in 0..chars {
            out.push(BASE32[((n >> (35 - i * 5)) & 31) as usize] as char);
        }
    }
    out
}

fn base32_decode(s: &str) -> Result<Vec<u8>, ApiError> {
    let clean: String = s
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '=')
        .collect::<String>()
        .to_uppercase();
    let mut out = Vec::new();
    let mut acc: u32 = 0;
    let mut bits = 0;
    for c in clean.bytes() {
        let v = BASE32
            .iter()
            .position(|&b| b == c)
            .ok_or_else(|| ApiError::InvalidParameter("invalid base32 secret".into()))?
            as u32;
        acc = (acc << 5) | v;
        bits += 5;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
        }
    }
    Ok(out)
}

fn sha1(data: &[u8]) -> [u8; 20] {
    let mut h: [u32; 5] = [0x67452301, 0xEFCDAB89, 0x98BADCFE, 0x10325476, 0xC3D2E1F0];
    let bitlen = (data.len() as u64) * 8;
    let mut msg = data.to_vec();
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bitlen.to_be_bytes());
    for chunk in msg.as_chunks::<64>().0 {
        let mut w = [0u32; 80];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[i * 4],
                chunk[i * 4 + 1],
                chunk[i * 4 + 2],
                chunk[i * 4 + 3],
            ]);
        }
        for i in 16..80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
        }
        let (mut a, mut b, mut c, mut d, mut e) = (h[0], h[1], h[2], h[3], h[4]);
        for (i, &wi) in w.iter().enumerate() {
            let (f, k) = match i {
                0..=19 => ((b & c) | (!b & d), 0x5A827999u32),
                20..=39 => (b ^ c ^ d, 0x6ED9EBA1),
                40..=59 => ((b & c) | (b & d) | (c & d), 0x8F1BBCDC),
                _ => (b ^ c ^ d, 0xCA62C1D6),
            };
            let tmp = a
                .rotate_left(5)
                .wrapping_add(f)
                .wrapping_add(e)
                .wrapping_add(k)
                .wrapping_add(wi);
            e = d;
            d = c;
            c = b.rotate_left(30);
            b = a;
            a = tmp;
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
    }
    let mut out = [0u8; 20];
    for (i, v) in h.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&v.to_be_bytes());
    }
    out
}

fn hmac_sha1(key: &[u8], msg: &[u8]) -> [u8; 20] {
    let mut k = [0u8; 64];
    if key.len() > 64 {
        k[..20].copy_from_slice(&sha1(key));
    } else {
        k[..key.len()].copy_from_slice(key);
    }
    let mut inner: Vec<u8> = k.iter().map(|b| b ^ 0x36).collect();
    inner.extend_from_slice(msg);
    let inner_hash = sha1(&inner);
    let mut outer: Vec<u8> = k.iter().map(|b| b ^ 0x5c).collect();
    outer.extend_from_slice(&inner_hash);
    sha1(&outer)
}

fn hotp(secret: &[u8], counter: u64) -> String {
    let mac = hmac_sha1(secret, &counter.to_be_bytes());
    let offset = (mac[19] & 0x0f) as usize;
    let code = (u32::from_be_bytes([
        mac[offset] & 0x7f,
        mac[offset + 1],
        mac[offset + 2],
        mac[offset + 3],
    ]) % 1_000_000) as u64;
    format!("{code:06}")
}

pub fn otp_data(secret: Option<&str>) -> Result<Value, ApiError> {
    otp_data_at(secret, routes_now_ms())
}

fn otp_data_at(secret: Option<&str>, now_ms: u128) -> Result<Value, ApiError> {
    let (secret_b32, key) = match secret {
        Some(s) if !s.trim().is_empty() => (s.trim().to_uppercase(), base32_decode(s)?),
        _ => {
            let mut b = [0u8; 20];
            getrandom::fill(&mut b).expect("CSPRNG unavailable");
            (base32_encode(&b), b.to_vec())
        }
    };
    if key.is_empty() {
        return Err(ApiError::InvalidParameter("invalid base32 secret".into()));
    }
    let now_secs = (now_ms / 1000) as u64;
    let counter = now_secs / 30;
    Ok(json!({
        "secret": secret_b32,
        "code": hotp(&key, counter),
        "counter": counter,
        "valid_for_seconds": 30 - (now_secs % 30),
        "digits": 6,
        "algorithm": "HMAC-SHA1 (TOTP)",
    }))
}

pub async fn read_bytes(req: &mut worker::Request, limit: usize) -> Result<Vec<u8>, ApiError> {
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
    Ok(bytes.to_vec())
}

pub fn fingerprint_data(bytes: &[u8], algorithm: &str) -> Result<Value, ApiError> {
    use sha2::Digest;
    let hex = |d: Vec<u8>| d.iter().map(|b| format!("{b:02x}")).collect::<String>();
    let (name, digest) = match algorithm {
        "sha256" => ("SHA-256", hex(sha2::Sha256::digest(bytes).to_vec())),
        "sha512" => ("SHA-512", hex(sha2::Sha512::digest(bytes).to_vec())),
        _ => {
            return Err(ApiError::InvalidParameter(
                "algorithm must be sha256 or sha512".into(),
            ))
        }
    };
    Ok(json!({"algorithm": name, "hex": digest, "size": bytes.len()}))
}

pub fn parse_csv(text: &str) -> Vec<Vec<String>> {
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut row: Vec<String> = Vec::new();
    let mut field = String::new();
    let mut quoted = false;
    let normalized = text.replace("\r\n", "\n");
    let mut chars = normalized.chars().peekable();
    while let Some(c) = chars.next() {
        if quoted {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    field.push('"');
                    chars.next();
                } else {
                    quoted = false;
                }
            } else {
                field.push(c);
            }
        } else if c == '"' {
            quoted = true;
        } else if c == ',' {
            row.push(std::mem::take(&mut field));
        } else if c == '\n' {
            row.push(std::mem::take(&mut field));
            rows.push(std::mem::take(&mut row));
        } else {
            field.push(c);
        }
    }
    if !field.is_empty() || !row.is_empty() {
        row.push(field);
        rows.push(row);
    }
    rows.into_iter()
        .filter(|r| r.iter().any(|c| !c.is_empty()))
        .collect()
}

fn csv_escape(c: &str) -> String {
    if c.contains([',', '"', '\n']) {
        format!("\"{}\"", c.replace('"', "\"\""))
    } else {
        c.to_string()
    }
}

pub fn csv_process(text: &str, filter: Option<&str>) -> Result<Value, ApiError> {
    let rows = parse_csv(text);
    if rows.is_empty() {
        return Err(ApiError::InvalidParameter("no CSV rows".into()));
    }
    let (header, data): (Vec<String>, Vec<Vec<String>>) = if rows.len() > 1 {
        (rows[0].clone(), rows[1..].to_vec())
    } else {
        (Vec::new(), rows.clone())
    };
    let width = if !header.is_empty() {
        header.len()
    } else {
        data.first().map(|r| r.len()).unwrap_or(0)
    };
    let needle = filter.unwrap_or("").trim().to_lowercase();
    let kept: Vec<Vec<String>> = data
        .iter()
        .filter(|r| needle.is_empty() || r.iter().any(|c| c.to_lowercase().contains(&needle)))
        .cloned()
        .collect();
    let mut sums = Vec::new();
    for ci in 0..width {
        let mut sum = 0.0f64;
        let mut any = false;
        for r in &kept {
            if let Some(cell) = r.get(ci) {
                if !cell.trim().is_empty() {
                    if let Ok(n) = cell.trim().parse::<f64>() {
                        sum += n;
                        any = true;
                    }
                }
            }
        }
        if any {
            let label = header
                .get(ci)
                .cloned()
                .unwrap_or_else(|| format!("col{}", ci + 1));
            sums.push(json!({"column": label, "sum": sum}));
        }
    }
    let mut out_rows: Vec<String> = Vec::new();
    if !header.is_empty() {
        out_rows.push(
            header
                .iter()
                .map(|c| csv_escape(c))
                .collect::<Vec<_>>()
                .join(","),
        );
    }
    for r in &kept {
        out_rows.push(
            r.iter()
                .map(|c| csv_escape(c))
                .collect::<Vec<_>>()
                .join(","),
        );
    }
    Ok(
        json!({"rows": data.len(), "kept": kept.len(), "columns": width, "sums": sums, "csv": out_rows.join("\n")}),
    )
}

fn normalize_log_line(line: &str) -> String {
    let mut out = String::new();
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        if c.is_ascii_digit() {
            while matches!(chars.peek(), Some(d) if d.is_ascii_digit() || *d == ':' || *d == '.' || *d == '-')
            {
                chars.next();
            }
            out.push_str("<n>");
        } else {
            out.push(c);
        }
    }
    out.chars().take(160).collect()
}

pub fn log_analyze(text: &str) -> Result<Value, ApiError> {
    let lines: Vec<&str> = text.lines().filter(|l| !l.is_empty()).collect();
    if lines.is_empty() {
        return Err(ApiError::InvalidParameter("no log lines".into()));
    }
    let mut levels = serde_json::Map::new();
    let mut messages: std::collections::HashMap<String, u64> = std::collections::HashMap::new();
    let mut errors: Vec<String> = Vec::new();
    for line in &lines {
        let upper = line.to_uppercase();
        let level = ["TRACE", "DEBUG", "INFO", "WARN", "ERROR", "FATAL"]
            .iter()
            .find(|l| upper.contains(**l))
            .copied()
            .unwrap_or("UNKNOWN");
        *levels.entry(level.to_string()).or_insert(json!(0)) =
            json!(levels.get(level).and_then(Value::as_u64).unwrap_or(0) + 1);
        *messages.entry(normalize_log_line(line)).or_insert(0) += 1;
        if (level == "ERROR" || level == "FATAL") && errors.len() < 20 {
            errors.push(line.to_string());
        }
    }
    let mut top: Vec<(String, u64)> = messages.into_iter().collect();
    top.sort_by_key(|x| std::cmp::Reverse(x.1));
    Ok(json!({
        "lines": lines.len(),
        "levels": levels,
        "top_messages": top.iter().take(10).map(|(m, c)| json!({"count": c, "message": m})).collect::<Vec<_>>(),
        "errors": errors,
    }))
}

#[derive(Clone, Copy)]
struct Cplx {
    re: f64,
    im: f64,
}

fn c_eval(coeffs: &[f64], x: Cplx) -> Cplx {
    coeffs
        .iter()
        .fold(Cplx { re: 0.0, im: 0.0 }, |acc, &c| Cplx {
            re: acc.re * x.re - acc.im * x.im + c,
            im: acc.re * x.im + acc.im * x.re,
        })
}

pub fn equation_solve(coeffs_in: &[f64]) -> Result<Value, ApiError> {
    if coeffs_in.len() < 2 || coeffs_in.len() > 11 || coeffs_in.iter().any(|c| !c.is_finite()) {
        return Err(ApiError::InvalidParameter(
            "coefficients must be 2..=11 finite numbers, highest degree first".into(),
        ));
    }
    let mut coeffs = coeffs_in.to_vec();
    while coeffs.len() > 1 && coeffs[0] == 0.0 {
        coeffs.remove(0);
    }
    if coeffs.len() < 2 {
        return Err(ApiError::InvalidParameter(
            "leading coefficients must not all be zero".into(),
        ));
    }
    let degree = coeffs.len() - 1;
    if degree == 1 {
        let root = -coeffs[1] / coeffs[0];
        return Ok(json!({"degree": 1, "roots": [{"real": root, "imaginary": 0.0}]}));
    }
    let mut roots: Vec<Cplx> = (0..degree)
        .map(|i| {
            let ang = 2.0 * std::f64::consts::PI * i as f64 / degree as f64 + 0.4;
            Cplx {
                re: ang.cos(),
                im: ang.sin(),
            }
        })
        .collect();
    for _ in 0..200 {
        for i in 0..degree {
            let mut denom = Cplx { re: 1.0, im: 1.0 };
            for j in 0..degree {
                if j == i {
                    continue;
                }
                let dr = roots[i].re - roots[j].re;
                let di = roots[i].im - roots[j].im;
                denom = Cplx {
                    re: denom.re * dr - denom.im * di,
                    im: denom.re * di + denom.im * dr,
                };
            }
            let p = c_eval(&coeffs, roots[i]);
            let det = denom.re * denom.re + denom.im * denom.im;
            if det == 0.0 {
                continue;
            }
            roots[i].re -= (p.re * denom.re + p.im * denom.im) / det;
            roots[i].im -= (p.im * denom.re - p.re * denom.im) / det;
        }
    }
    Ok(json!({
        "degree": degree,
        "roots": roots.iter().map(|r| json!({"real": r.re, "imaginary": r.im})).collect::<Vec<_>>(),
    }))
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
    fn ulid_and_otp() {
        let u = ulid_at(1_700_000_000_000);
        assert_eq!(u.len(), 26);
        assert!(u.bytes().all(|b| CROCKFORD.contains(&b)));
        assert_eq!(
            base32_encode(b"12345678901234567890"),
            "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ"
        );
        assert_eq!(
            base32_decode("GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ").unwrap(),
            b"12345678901234567890"
        );
        // RFC 4226 HOTP test vectors, secret ASCII "12345678901234567890".
        let expected = [
            "755224", "287082", "359152", "969429", "338314", "254676", "287922", "162583",
            "399871", "520489",
        ];
        for (i, e) in expected.iter().enumerate() {
            assert_eq!(hotp(b"12345678901234567890", i as u64), *e);
        }
        let v = otp_data_at(Some("GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ"), 59_000).unwrap();
        assert_eq!(v["secret"], "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ");
        assert_eq!(v["code"], "287082");
        assert_eq!(v["code"].as_str().unwrap().len(), 6);
        assert!(otp_data_at(Some("not-base32!"), 0).is_err());
        let g = otp_data_at(None, 0).unwrap();
        assert_eq!(g["secret"].as_str().unwrap().len(), 32);
    }

    #[test]
    fn solver_csv_log_fingerprint() {
        let v = equation_solve(&[1.0, -3.0, 2.0]).unwrap();
        let mut reals: Vec<f64> = v["roots"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| (r["real"].as_f64().unwrap() * 1000.0).round() / 1000.0)
            .collect();
        reals.sort_by(|a, b| a.partial_cmp(b).unwrap());
        assert_eq!(reals, vec![1.0, 2.0]);
        assert!(equation_solve(&[1.0]).is_err());

        let c = csv_process("name,score\na,3\nb,4", None).unwrap();
        assert_eq!(c["sums"][0]["column"], "score");
        assert_eq!(c["sums"][0]["sum"], 7.0);
        assert_eq!(c["kept"], 2);

        let l = log_analyze("2026-01-01 INFO ok\n2026-01-01 ERROR bad 42\n2026-01-01 ERROR bad 43")
            .unwrap();
        assert_eq!(l["levels"]["ERROR"], 2);
        assert_eq!(l["errors"].as_array().unwrap().len(), 2);

        let f = fingerprint_data(b"abc", "sha256").unwrap();
        assert_eq!(
            f["hex"],
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert!(fingerprint_data(b"abc", "md5").is_err());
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
