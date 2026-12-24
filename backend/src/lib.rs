use serde_json::{json, Value};
use worker::*;

#[derive(Debug, thiserror::Error)]
pub enum ApiError {
    #[error("not found")]
    NotFound,
    #[error("method not allowed")]
    MethodNotAllowed,
}

impl ApiError {
    fn status(&self) -> u16 {
        match self {
            ApiError::NotFound => 404,
            ApiError::MethodNotAllowed => 405,
        }
    }
    fn code(&self) -> &'static str {
        match self {
            ApiError::NotFound => "NOT_FOUND",
            ApiError::MethodNotAllowed => "METHOD_NOT_ALLOWED",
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

    let result: Result<Value, ApiError> = match (path.as_str(), &method) {
        ("/api/v1/health", Method::Get) => Ok(json!({"status": "ok"})),
        ("/api/v1/version", Method::Get) => Ok(json!({
            "name": "edge-toolbox",
            "version": env!("CARGO_PKG_VERSION"),
        })),
        ("/api/v1/health" | "/api/v1/version", _) => Err(ApiError::MethodNotAllowed),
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
