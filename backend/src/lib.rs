mod developer;
mod dns;
mod routes;
mod storage;

use serde_json::{json, Map, Value};
use worker::*;

#[derive(Debug, thiserror::Error)]
pub enum ApiError {
    #[error("not found")]
    NotFound,
    #[error("method not allowed")]
    MethodNotAllowed,
    #[error("{0}")]
    InvalidParameter(String),
    #[error("payload too large")]
    PayloadTooLarge,
    #[error("storage unavailable")]
    StorageUnavailable,
    #[error("rate limit exceeded")]
    RateLimited,
    #[error("upstream request failed")]
    UpstreamError,
}

impl ApiError {
    fn status(&self) -> u16 {
        match self {
            ApiError::NotFound => 404,
            ApiError::MethodNotAllowed => 405,
            ApiError::InvalidParameter(_) => 400,
            ApiError::PayloadTooLarge => 413,
            ApiError::StorageUnavailable => 503,
            ApiError::RateLimited => 429,
            ApiError::UpstreamError => 502,
        }
    }
    fn code(&self) -> &'static str {
        match self {
            ApiError::NotFound => "NOT_FOUND",
            ApiError::MethodNotAllowed => "METHOD_NOT_ALLOWED",
            ApiError::InvalidParameter(_) => "INVALID_PARAMETER",
            ApiError::PayloadTooLarge => "PAYLOAD_TOO_LARGE",
            ApiError::StorageUnavailable => "STORAGE_UNAVAILABLE",
            ApiError::RateLimited => "RATE_LIMITED",
            ApiError::UpstreamError => "UPSTREAM_ERROR",
        }
    }
    fn body(&self) -> Value {
        json!({"success": false, "error": {"code": self.code(), "message": self.to_string()}})
    }
}

fn ok_body(data: Value) -> Value {
    json!({"success": true, "data": data})
}

fn allowed_origin<'a>(req: &'a Request, env: &'a Env) -> Option<String> {
    let origin = req.headers().get("Origin").ok()??;
    let list = env
        .var("ALLOWED_ORIGINS")
        .ok()
        .map(|v| v.to_string())
        .unwrap_or_default();
    list.split(',')
        .any(|o| o.trim() == origin)
        .then_some(origin)
}

fn with_cors(mut res: Response, origin: Option<String>) -> Result<Response> {
    if let Some(o) = origin {
        let h = res.headers_mut();
        h.set("Access-Control-Allow-Origin", &o)?;
        h.set("Vary", "Origin")?;
    }
    Ok(res)
}

fn json_response(body: Value, status: u16, origin: Option<String>) -> Result<Response> {
    let mut res = Response::from_json(&body)?.with_status(status);
    res.headers_mut().set("Content-Type", "application/json")?;
    res.headers_mut().set("Cache-Control", "no-store")?;
    with_cors(res, origin)
}

#[event(fetch)]
pub async fn main(req: Request, env: Env, _ctx: Context) -> Result<Response> {
    let origin = allowed_origin(&req, &env);
    let path = req.path();
    let method = req.method();

    if method == Method::Options {
        let mut res = Response::empty()?;
        if let Some(o) = &origin {
            let h = res.headers_mut();
            h.set("Access-Control-Allow-Origin", o)?;
            h.set("Access-Control-Allow-Methods", "GET, POST, OPTIONS")?;
            h.set("Access-Control-Allow-Headers", "Content-Type")?;
            h.set("Vary", "Origin")?;
        }
        return Ok(res);
    }

    let query: Map<String, Value> = req
        .url()
        .ok()
        .map(|u| {
            u.query_pairs()
                .map(|(k, v)| (k.into_owned(), json!(v.into_owned())))
                .collect()
        })
        .unwrap_or_default();
    let q = |k: &str| query.get(k).and_then(Value::as_str).map(str::to_owned);
    let ip = req.headers().get("CF-Connecting-IP").ok().flatten();
    let ua = req
        .headers()
        .get("User-Agent")
        .ok()
        .flatten()
        .unwrap_or_default();

    let geo = |req: &Request| -> Map<String, Value> {
        let mut m = Map::new();
        if let Some(cf) = req.cf() {
            if let Some(v) = cf.country() {
                m.insert("country".into(), json!(v));
            }
            if let Some(v) = cf.city() {
                m.insert("city".into(), json!(v));
            }
            if let Some(v) = cf.region() {
                m.insert("region".into(), json!(v));
            }
            if let Some(v) = cf.postal_code() {
                m.insert("postal_code".into(), json!(v));
            }
            if let Some((lat, lon)) = cf.coordinates() {
                m.insert("latitude".into(), json!(lat));
                m.insert("longitude".into(), json!(lon));
            }
            if let Some(v) = cf.timezone_name() {
                m.insert("timezone".into(), json!(v));
            }
            if let Some(v) = cf.asn() {
                m.insert("asn".into(), json!(v));
            }
            if let Some(v) = cf.as_organization() {
                m.insert("as_organization".into(), json!(v));
            }
        }
        m
    };

    const GET_ROUTES: &[&str] = &[
        "/api/v1/health",
        "/api/v1/version",
        "/api/v1/whoami",
        "/api/v1/ip",
        "/api/v1/geo",
        "/api/v1/headers",
        "/api/v1/user-agent",
        "/api/v1/time",
        "/api/v1/timestamp",
        "/api/v1/timezone",
        "/api/v1/uuid",
        "/api/v1/ulid",
        "/api/v1/otp",
        "/api/v1/random",
        "/api/v1/password",
        "/api/v1/http-status",
        "/api/v1/cidr",
        "/api/v1/semver",
        "/api/v1/color",
        "/api/v1/chmod",
        "/api/v1/cron",
        "/api/v1/qr",
        "/api/v1/shorten",
        "/api/v1/paste",
        "/api/v1/dns",
    ];
    const POST_ROUTES: &[&str] = &[
        "/api/v1/echo",
        "/api/v1/json",
        "/api/v1/equation-solve",
        "/api/v1/log-analyze",
        "/api/v1/csv-process",
        "/api/v1/fingerprint",
        "/api/v1/regex-test",
        "/api/v1/certificate",
        "/api/v1/sql-format",
        "/api/v1/base64",
        "/api/v1/url-encode",
        "/api/v1/url-decode",
        "/api/v1/shorten",
        "/api/v1/paste",
    ];

    if let Some(id) = path.strip_prefix("/view-paste/") {
        if method != Method::Get {
            let e = ApiError::MethodNotAllowed;
            return json_response(e.body(), e.status(), origin);
        }
        if id.len() != 16
            || !id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        {
            let e = ApiError::NotFound;
            return json_response(e.body(), e.status(), origin);
        }
        let assets = env.assets("ASSETS")?;
        let res = assets.fetch("https://assets.local/view/", None).await?;
        return with_cors(res, origin);
    }

    if matches!(
        path.as_str(),
        "/api/v1/shorten" | "/api/v1/paste" | "/api/v1/qr" | "/api/v1/password" | "/api/v1/random"
    ) {
        if let Ok(limiter) = env.rate_limiter("ABUSE_LIMITER") {
            let key = req
                .headers()
                .get("CF-Connecting-IP")
                .ok()
                .flatten()
                .unwrap_or_else(|| "unknown".into());
            if let Ok(outcome) = limiter.limit(key).await {
                if !outcome.success {
                    let e = ApiError::RateLimited;
                    return json_response(e.body(), e.status(), origin);
                }
            }
        }
    }

    let kv = env.kv("STORAGE").ok();

    if let Some(id) = storage::short_path(&req) {
        if method != Method::Get {
            let e = ApiError::MethodNotAllowed;
            return json_response(e.body(), e.status(), origin);
        }
        let Some(kv) = &kv else {
            let e = ApiError::StorageUnavailable;
            return json_response(e.body(), e.status(), origin);
        };
        return match storage::redirect(kv, &id).await {
            Ok(res) => with_cors(res, origin),
            Err(e) => json_response(e.body(), e.status(), origin),
        };
    }
    if let Some(id) = storage::paste_path(&req) {
        if method != Method::Get {
            let e = ApiError::MethodNotAllowed;
            return json_response(e.body(), e.status(), origin);
        }
        let Some(kv) = &kv else {
            let e = ApiError::StorageUnavailable;
            return json_response(e.body(), e.status(), origin);
        };
        return match storage::get_paste(kv, &id).await {
            Ok(res) => with_cors(res, origin),
            Err(e) => json_response(e.body(), e.status(), origin),
        };
    }

    if path == "/swagger" {
        if method != Method::Get {
            let e = ApiError::MethodNotAllowed;
            return json_response(e.body(), e.status(), origin);
        }
        let html = r##"<!doctype html><html lang="en"><head><meta charset="utf-8"><title>Edge Toolbox API reference</title><link rel="stylesheet" href="https://unpkg.com/swagger-ui-dist/swagger-ui.css"></head><body><div id="swagger-ui"></div><script src="https://unpkg.com/swagger-ui-dist/swagger-ui-bundle.js"></script><script>window.onload=function(){window.ui=SwaggerUIBundle({url:"/openapi.json",dom_id:"#swagger-ui"});};</script></body></html>"##;
        let mut res = Response::from_html(html)?;
        res.headers_mut().set("Cache-Control", "no-store")?;
        return with_cors(res, origin);
    }

    if path == "/api/v1/dns" {
        if method != Method::Get {
            let e = ApiError::MethodNotAllowed;
            return json_response(e.body(), e.status(), origin);
        }
        let name = match q("name") {
            Some(n) => n,
            None => {
                let e = ApiError::InvalidParameter("missing name".into());
                return json_response(e.body(), e.status(), origin);
            }
        };
        let kind = q("type").unwrap_or_else(|| "A".into());
        let endpoint = env
            .var("DNS_ENDPOINT")
            .map(|v| v.to_string())
            .unwrap_or_else(|_| "https://cloudflare-dns.com/dns-query".into());
        return match dns::lookup(&name, &kind, &endpoint).await {
            Ok(res) => with_cors(res, origin),
            Err(e) => json_response(e.body(), e.status(), origin),
        };
    }

    if path == "/api/v1/qr" {
        if method != Method::Get {
            let e = ApiError::MethodNotAllowed;
            return json_response(e.body(), e.status(), origin);
        }
        let svg = match q("text")
            .ok_or_else(|| ApiError::InvalidParameter("missing text".into()))
            .and_then(|t| developer::qr_svg(&t))
        {
            Ok(s) => s,
            Err(e) => return json_response(e.body(), e.status(), origin),
        };
        let mut res = Response::from_bytes(svg.into_bytes())?;
        res.headers_mut()
            .set("Content-Type", "image/svg+xml; charset=utf-8")?;
        res.headers_mut().set("Cache-Control", "no-store")?;
        return with_cors(res, origin);
    }

    let result: Result<Value, ApiError> = async {
        match (path.as_str(), &method) {
        ("/api/v1/health", Method::Get) => Ok(json!({"status": "ok"})),
        ("/api/v1/version", Method::Get) => Ok(json!({
            "name": "edge-toolbox",
            "version": env!("CARGO_PKG_VERSION"),
        })),
        ("/api/v1/ip", Method::Get) => Ok(json!({"ip": ip})),
        ("/api/v1/geo", Method::Get) => Ok(Value::Object(geo(&req))),
        ("/api/v1/headers", Method::Get) => Ok(Value::Object(routes::redacted_headers(
            req.headers().entries(),
        ))),
        ("/api/v1/user-agent", Method::Get) => Ok(routes::parse_user_agent(&ua)),
        ("/api/v1/whoami", Method::Get) => {
            let mut m = geo(&req);
            m.insert("ip".into(), json!(ip));
            if let Some(cf) = req.cf() {
                m.insert("http_protocol".into(), json!(cf.http_protocol()));
            }
            m.insert("method".into(), json!(method.to_string()));
            m.insert("url".into(), json!(path));
            Ok(Value::Object(m))
        }
        ("/api/v1/time" | "/api/v1/timestamp", Method::Get) => {
            routes::time_data(routes::now_millis(), q("tz").as_deref())
        }
        ("/api/v1/timezone", Method::Get) => {
            let tz = q("tz")
                .or_else(|| req.cf().and_then(|cf| cf.timezone_name()))
                .unwrap_or_else(|| "UTC".into());
            routes::timezone_data(routes::now_millis(), &tz)
        }
        ("/api/v1/uuid", Method::Get) => Ok(json!({"uuid": developer::uuid_v4()})),
        ("/api/v1/ulid", Method::Get) => Ok(json!({"ulid": developer::ulid()})),
        ("/api/v1/otp", Method::Get) => developer::otp_data(q("secret").as_deref()),
        ("/api/v1/random", Method::Get) => {
            let min = q("min")
                .unwrap_or_else(|| "0".into())
                .parse::<i64>()
                .map_err(|_| ApiError::InvalidParameter("invalid min".into()))?;
            let max = q("max")
                .unwrap_or_else(|| "100".into())
                .parse::<i64>()
                .map_err(|_| ApiError::InvalidParameter("invalid max".into()))?;
            developer::random_data(min, max)
        }
        ("/api/v1/password", Method::Get) => {
            let len = q("length")
                .unwrap_or_else(|| "16".into())
                .parse::<usize>()
                .map_err(|_| ApiError::InvalidParameter("invalid length".into()))?;
            let flag = |k: &str, default: bool| match q(k).as_deref() {
                Some("true" | "1") => Ok(true),
                Some("false" | "0") => Ok(false),
                Some(_) => Err(ApiError::InvalidParameter(format!("invalid {k}"))),
                None => Ok(default),
            };
            let p = developer::generate_password(
                len,
                flag("uppercase", true)?,
                flag("numbers", true)?,
                flag("symbols", true)?,
            )?;
            Ok(json!({"password": p, "length": p.len()}))
        }
        ("/api/v1/http-status", Method::Get) => {
            let code = q("code")
                .ok_or_else(|| ApiError::InvalidParameter("missing code".into()))?
                .parse::<u16>()
                .map_err(|_| ApiError::InvalidParameter("invalid code".into()))?;
            developer::http_status_data(code)
        }
        ("/api/v1/cidr", Method::Get) => {
            let c = q("cidr").ok_or_else(|| ApiError::InvalidParameter("missing cidr".into()))?;
            developer::cidr_data(&c)
        }
        ("/api/v1/semver", Method::Get) => {
            let a = q("a").ok_or_else(|| ApiError::InvalidParameter("missing a".into()))?;
            let b = q("b").ok_or_else(|| ApiError::InvalidParameter("missing b".into()))?;
            developer::semver_compare(&a, &b)
        }
        ("/api/v1/color", Method::Get) => {
            let c = q("color").ok_or_else(|| ApiError::InvalidParameter("missing color".into()))?;
            developer::color_convert(&c)
        }
        ("/api/v1/chmod", Method::Get) => {
            let m = q("mode").ok_or_else(|| ApiError::InvalidParameter("missing mode".into()))?;
            developer::chmod_data(&m)
        }
        ("/api/v1/cron", Method::Get) => {
            let expr = q("expression").ok_or_else(|| ApiError::InvalidParameter("missing expression".into()))?;
            let after: i64 = q("after")
                .map(|s| s.parse::<i64>().map_err(|_| ApiError::InvalidParameter("invalid after (epoch ms)".into())))
                .transpose()?
                .unwrap_or_else(routes::now_millis);
            let count: usize = q("count")
                .map(|s| s.parse::<usize>().map_err(|_| ApiError::InvalidParameter("invalid count".into())))
                .transpose()?
                .unwrap_or(5)
                .min(20);
            developer::cron_next(&expr, after, count)
        }
        ("/api/v1/regex-test", Method::Post) => {
            let mut req = req;
            let body = developer::read_body(&mut req, developer::MAX_BODY_BYTES).await?;
            let parsed: Value = serde_json::from_str(&body).map_err(|_| ApiError::InvalidParameter("body must be JSON {pattern, text}".into()))?;
            let pattern = parsed.get("pattern").and_then(Value::as_str).ok_or_else(|| ApiError::InvalidParameter("missing pattern".into()))?;
            let text = parsed.get("text").and_then(Value::as_str).ok_or_else(|| ApiError::InvalidParameter("missing text".into()))?;
            developer::regex_test(pattern, text)
        }
        ("/api/v1/certificate", Method::Post) => {
            let mut req = req;
            let body = developer::read_body(&mut req, developer::MAX_BODY_BYTES).await?;
            developer::certificate_info(&body)
        }
        ("/api/v1/sql-format", Method::Post) => {
            let mut req = req;
            let body = developer::read_body(&mut req, developer::MAX_BODY_BYTES).await?;
            developer::sql_format(&body)
        }
        ("/api/v1/echo", Method::Post) => {
            let mut req = req;
            developer::echo_data(
                &developer::read_body(&mut req, developer::MAX_BODY_BYTES).await?,
                req.headers(),
            )
        }
        ("/api/v1/json", Method::Post) => {
            let mut req = req;
            let body = developer::read_body(&mut req, developer::MAX_BODY_BYTES).await?;
            Ok(serde_json::from_str::<Value>(&body)
                .map_err(|_| ApiError::InvalidParameter("malformed JSON".into()))?)
        }
        ("/api/v1/equation-solve", Method::Post) => {
            let mut req = req;
            let body = developer::read_body(&mut req, developer::MAX_BODY_BYTES).await?;
            let parsed: Value = serde_json::from_str(&body)
                .map_err(|_| ApiError::InvalidParameter("coefficients must be a JSON array".into()))?;
            let coeffs = parsed
                .get("coefficients")
                .unwrap_or(&parsed)
                .as_array()
                .ok_or_else(|| ApiError::InvalidParameter("coefficients must be a JSON array".into()))?
                .iter()
                .map(|v| v.as_f64().ok_or_else(|| ApiError::InvalidParameter("coefficients must be numbers".into())))
                .collect::<Result<Vec<f64>, _>>()?;
            developer::equation_solve(&coeffs)
        }
        ("/api/v1/log-analyze", Method::Post) => {
            let mut req = req;
            let body = developer::read_body(&mut req, developer::MAX_BODY_BYTES).await?;
            developer::log_analyze(&body)
        }
        ("/api/v1/csv-process", Method::Post) => {
            let mut req = req;
            let body = developer::read_body(&mut req, developer::MAX_BODY_BYTES).await?;
            developer::csv_process(&body, q("filter").as_deref())
        }
        ("/api/v1/fingerprint", Method::Post) => {
            let mut req = req;
            let bytes = developer::read_bytes(&mut req, developer::MAX_BODY_BYTES).await?;
            developer::fingerprint_data(&bytes, q("algorithm").as_deref().unwrap_or("sha256"))
        }
        ("/api/v1/base64", Method::Post) => {
            let mut req = req;
            let body = developer::read_body(&mut req, developer::MAX_BODY_BYTES).await?;
            let url_safe = q("url_safe").as_deref() == Some("true");
            let action = q("action").unwrap_or_else(|| "encode".into());
            let result = match action.as_str() {
                "encode" => developer::base64_encode(&body, url_safe),
                "decode" => developer::base64_decode(&body, url_safe)?,
                _ => Err(ApiError::InvalidParameter("invalid action".into()))?,
            };
            Ok(json!({"result": result}))
        }
        ("/api/v1/url-encode", Method::Post) => {
            let mut req = req;
            Ok(
                json!({"result": developer::url_encode(&developer::read_body(&mut req, developer::MAX_BODY_BYTES).await?)}),
            )
        }
        ("/api/v1/url-decode", Method::Post) => {
            let mut req = req;
            Ok(
                json!({"result": developer::url_decode(&developer::read_body(&mut req, developer::MAX_BODY_BYTES).await?)?}),
            )
        }
        ("/api/v1/shorten", Method::Post) => {
            let Some(kv) = &kv else { return Err(ApiError::StorageUnavailable) };
            let mut req = req;
            storage::shorten(&mut req, kv).await
        }
        ("/api/v1/paste", Method::Post) => {
            let Some(kv) = &kv else { return Err(ApiError::StorageUnavailable) };
            let mut req = req;
            storage::create_paste(&mut req, kv).await
        }
        (p, _) if GET_ROUTES.contains(&p) || POST_ROUTES.contains(&p) => {
            Err(ApiError::MethodNotAllowed)
        }
        _ => Err(ApiError::NotFound),
        }
    }
    .await;

    let (body, status) = match result {
        Ok(data) => (ok_body(data), 200),
        Err(e) => (e.body(), e.status()),
    };
    json_response(body, status, origin)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn envelope_shape() {
        assert_eq!(
            ok_body(json!({"a": 1})),
            json!({"success": true, "data": {"a": 1}})
        );
        let e = ApiError::NotFound.body();
        assert_eq!(e["success"], false);
        assert_eq!(e["error"]["code"], "NOT_FOUND");
        assert_eq!(ApiError::MethodNotAllowed.status(), 405);
    }

    #[test]
    fn uuid_v4_shape() {
        let u = uuid::Uuid::new_v4().to_string();
        assert_eq!(u.len(), 36);
        assert_eq!(&u[14..15], "4");
    }
}
