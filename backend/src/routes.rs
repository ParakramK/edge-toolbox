use crate::ApiError;
use chrono::{DateTime, Offset, TimeZone, Utc};
use serde_json::{json, Map, Value};
use std::str::FromStr;

pub fn is_sensitive_header(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    matches!(
        n.as_str(),
        "authorization" | "cookie" | "set-cookie" | "proxy-authorization"
    ) || n.contains("api-key")
        || n.contains("apikey")
        || n.contains("token")
        || n.contains("secret")
        || n.contains("password")
}

pub fn redacted_headers(entries: impl Iterator<Item = (String, String)>) -> Map<String, Value> {
    let mut out = Map::new();
    for (k, v) in entries {
        let val = if is_sensitive_header(&k) {
            "[redacted]".to_string()
        } else {
            v
        };
        out.insert(k, Value::String(val));
    }
    out
}

pub fn parse_user_agent(ua: &str) -> Value {
    let browser = if ua.contains("Edg/") {
        "Edge"
    } else if ua.contains("OPR/") || ua.contains("Opera") {
        "Opera"
    } else if ua.contains("Chrome/") {
        "Chrome"
    } else if ua.contains("Firefox/") {
        "Firefox"
    } else if ua.contains("Safari/") {
        "Safari"
    } else {
        "Unknown"
    };
    let os = if ua.contains("Windows NT") {
        "Windows"
    } else if ua.contains("iPhone") || ua.contains("iPad") {
        "iOS"
    } else if ua.contains("Android") {
        "Android"
    } else if ua.contains("Mac OS X") {
        "macOS"
    } else if ua.contains("Linux") {
        "Linux"
    } else {
        "Unknown"
    };
    let device = if ua.contains("iPad")
        || ua.contains("Tablet")
        || (ua.contains("Android") && !ua.contains("Mobile"))
    {
        "tablet"
    } else if ua.contains("Mobile") || ua.contains("iPhone") || ua.contains("Android") {
        "mobile"
    } else if browser == "Unknown" && os == "Unknown" {
        "unknown"
    } else {
        "desktop"
    };
    json!({"raw": ua, "browser": browser, "operating_system": os, "device": device})
}

pub fn now_millis() -> i64 {
    js_sys::Date::now() as i64
}

fn dt_from_millis(ms: i64) -> Result<DateTime<Utc>, ApiError> {
    DateTime::from_timestamp_millis(ms)
        .ok_or(ApiError::InvalidParameter("timestamp out of range".into()))
}

pub fn time_data(millis: i64, tz_name: Option<&str>) -> Result<Value, ApiError> {
    let utc = dt_from_millis(millis)?;
    match tz_name {
        None => Ok(json!({
            "iso8601": utc.format("%Y-%m-%dT%H:%M:%S%.3fZ").to_string(),
            "unix_seconds": millis.div_euclid(1000),
            "unix_millis": millis,
            "timezone": "UTC",
        })),
        Some(name) => {
            let tz = chrono_tz::Tz::from_str(name)
                .map_err(|_| ApiError::InvalidParameter(format!("unknown timezone: {name}")))?;
            let local = tz.from_utc_datetime(&utc.naive_utc());
            Ok(json!({
                "iso8601": local.format("%Y-%m-%dT%H:%M:%S%.3f%:z").to_string(),
                "unix_seconds": millis.div_euclid(1000),
                "unix_millis": millis,
                "timezone": name,
                "utc_offset_seconds": local.offset().fix().local_minus_utc() as i64,
            }))
        }
    }
}

pub fn timezone_data(millis: i64, tz_name: &str) -> Result<Value, ApiError> {
    let tz = chrono_tz::Tz::from_str(tz_name)
        .map_err(|_| ApiError::InvalidParameter(format!("unknown timezone: {tz_name}")))?;
    let utc = dt_from_millis(millis)?;
    let local = tz.from_utc_datetime(&utc.naive_utc());
    let is_dst = chrono_tz::OffsetComponents::dst_offset(local.offset()).num_seconds() != 0;
    Ok(json!({
        "timezone": tz_name,
        "utc_offset_seconds": local.offset().fix().local_minus_utc() as i64,
        "is_dst": is_dst,
        "iso8601": local.format("%Y-%m-%dT%H:%M:%S%.3f%:z").to_string(),
        "unix_millis": millis,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redacts_sensitive() {
        assert!(is_sensitive_header("Authorization"));
        assert!(is_sensitive_header("X-Api-Key"));
        assert!(is_sensitive_header("cookie"));
        assert!(!is_sensitive_header("Accept"));
        let m = redacted_headers(
            vec![
                ("Authorization".into(), "Bearer s".into()),
                ("Accept".into(), "text/html".into()),
            ]
            .into_iter(),
        );
        assert_eq!(m["Authorization"], "[redacted]");
        assert_eq!(m["Accept"], "text/html");
    }

    #[test]
    fn parses_ua() {
        let v = parse_user_agent(
            "Mozilla/5.0 (Windows NT 10.0) AppleWebKit/537.36 Chrome/120 Safari/537.36",
        );
        assert_eq!(v["browser"], "Chrome");
        assert_eq!(v["operating_system"], "Windows");
        assert_eq!(v["device"], "desktop");
        let m = parse_user_agent("Mozilla/5.0 (iPhone; CPU iPhone OS 17_0) Mobile Safari/605");
        assert_eq!(m["operating_system"], "iOS");
        assert_eq!(m["device"], "mobile");
    }

    #[test]
    fn time_known_epoch() {
        let v = time_data(0, None).unwrap();
        assert_eq!(v["iso8601"], "1970-01-01T00:00:00.000Z");
        assert_eq!(v["unix_seconds"], 0);
        let kt = time_data(0, Some("Asia/Kathmandu")).unwrap();
        assert_eq!(kt["utc_offset_seconds"], 19800); // +05:30 in 1970; +05:45 since 1986
        assert_eq!(kt["iso8601"], "1970-01-01T05:30:00.000+05:30");
        assert!(matches!(
            time_data(0, Some("Mars/Olympus")),
            Err(ApiError::InvalidParameter(_))
        ));
    }

    #[test]
    fn timezone_offset() {
        let v = timezone_data(0, "UTC").unwrap();
        assert_eq!(v["utc_offset_seconds"], 0);
        assert!(timezone_data(0, "Nope/Nope").is_err());
    }
}
