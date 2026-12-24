mod routes;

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
}

impl ApiError {
    fn status(&self) -> u16 {
        match self {
            ApiError::NotFound => 404,
            ApiError::MethodNotAllowed => 405,
            ApiError::InvalidParameter(_) => 400,
        }
    }
    fn code(&self) -> &'static str {
        match self {
            ApiError::NotFound => "NOT_FOUND",
            ApiError::MethodNotAllowed => "METHOD_NOT_ALLOWED",
            ApiError::InvalidParameter(_) => "INVALID_PARAMETER",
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
    ];

    let result: Result<Value, ApiError> = match (path.as_str(), &method) {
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
        (p, _) if GET_ROUTES.contains(&p) => Err(ApiError::MethodNotAllowed),
        _ => Err(ApiError::NotFound),
    };

    match result {
        Ok(data) => json_response(ok_body(data), 200, origin),
        Err(e) => json_response(e.body(), e.status(), origin),
    }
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
