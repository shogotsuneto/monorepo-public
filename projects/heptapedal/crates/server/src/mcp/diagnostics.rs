//! Logging for requests the MCP transport refuses.
//!
//! rmcp answers a request it can't use with a bare 4xx and logs nothing, so a
//! client that gets the protocol wrong (or speaks a version rmcp parses
//! differently) leaves no trace beyond the status code. [`log_rejections`]
//! records what was sent, without its content: the JSON-RPC `method`, the MCP
//! headers (2026-07-28's `Mcp-Method` / `Mcp-Name` among them), and the body's *shape* (keys and value types, see [`shape`]).
//! Values are replaced by their type, so tool arguments (the user's text)
//! never reach the log. The few protocol strings that explain a mismatch
//! (`jsonrpc`, `method`, `protocolVersion`) are kept.

use axum::{
    body::{Body, to_bytes},
    extract::Request,
    http::{HeaderMap, header},
    middleware::Next,
    response::{IntoResponse, Response},
};
use serde_json::{Map, Value};

/// Larger bodies are passed through unread (and so unlogged). MCP requests are
/// a few KiB; this only bounds the copy.
const MAX_BODY_BYTES: usize = 1 << 20;
/// rmcp's error bodies are one line.
const MAX_ERROR_BYTES: usize = 4096;
/// Deeper JSON is summarised as `"…"`.
const MAX_DEPTH: usize = 6;
/// String values kept verbatim: protocol identifiers, not user content.
const KEPT_STRINGS: &[&str] = &["jsonrpc", "method", "protocolVersion"];

/// Buffer the request body; if the response is a 4xx, log the request's
/// shape and rmcp's error text. Runs after [`super::token_gate`], so only
/// authenticated requests are read.
pub async fn log_rejections(req: Request, next: Next) -> Response {
    let (parts, body) = req.into_parts();
    let Ok(bytes) = to_bytes(body, MAX_BODY_BYTES).await else {
        return (
            axum::http::StatusCode::PAYLOAD_TOO_LARGE,
            "request body too large",
        )
            .into_response();
    };
    let headers = parts.headers.clone();
    let method = parts.method.clone();
    let resp = next
        .run(Request::from_parts(parts, Body::from(bytes.clone())))
        .await;
    let status = resp.status();
    if !status.is_client_error() {
        return resp;
    }
    let (resp_parts, resp_body) = resp.into_parts();
    let error = to_bytes(resp_body, MAX_ERROR_BYTES)
        .await
        .unwrap_or_default();
    let body_shape = match serde_json::from_slice::<Value>(&bytes) {
        Ok(v) => shape(&v, None, 0).to_string(),
        Err(_) if bytes.is_empty() => "(empty)".to_string(),
        Err(_) => format!("(not JSON, {} bytes)", bytes.len()),
    };
    tracing::warn!(
        status = status.as_u16(),
        http_method = %method,
        rpc_method = rpc_method(&bytes),
        has_session = headers.contains_key("mcp-session-id"),
        protocol_version = header_str(&headers, "mcp-protocol-version"),
        mcp_method_header = header_str(&headers, "mcp-method"),
        mcp_name_header = header_str(&headers, "mcp-name"),
        accept = header_str(&headers, header::ACCEPT.as_str()),
        content_type = header_str(&headers, header::CONTENT_TYPE.as_str()),
        body = body_shape,
        error = %String::from_utf8_lossy(&error),
        "MCP request refused by the transport"
    );
    Response::from_parts(resp_parts, Body::from(error))
}

fn header_str<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    headers.get(name).and_then(|v| v.to_str().ok())
}

/// The JSON-RPC `method`, or each one's in a batch.
fn rpc_method(body: &[u8]) -> Option<String> {
    let method = |v: &Value| v.get("method").and_then(Value::as_str).map(str::to_owned);
    match serde_json::from_slice::<Value>(body).ok()? {
        Value::Array(items) => Some(
            items
                .iter()
                .map(|v| method(v).unwrap_or_else(|| "?".into()))
                .collect::<Vec<_>>()
                .join(","),
        ),
        v => method(&v),
    }
}

/// `v` with every value replaced by its type, keeping keys, `null`, booleans,
/// and the [`KEPT_STRINGS`]. An array shows its length and its first item.
fn shape(v: &Value, key: Option<&str>, depth: usize) -> Value {
    if depth > MAX_DEPTH {
        return Value::from("…");
    }
    match v {
        Value::Null | Value::Bool(_) => v.clone(),
        Value::Number(_) => Value::from("<number>"),
        Value::String(_) if key.is_some_and(|k| KEPT_STRINGS.contains(&k)) => v.clone(),
        Value::String(s) => Value::from(format!("<string:{}>", s.chars().count())),
        Value::Array(items) => {
            let mut out = vec![Value::from(format!("<array:{}>", items.len()))];
            out.extend(items.first().map(|i| shape(i, None, depth + 1)));
            Value::Array(out)
        }
        Value::Object(map) => Value::Object(
            map.iter()
                .map(|(k, v)| (k.clone(), shape(v, Some(k), depth + 1)))
                .collect::<Map<_, _>>(),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn shape_keeps_structure_and_protocol_strings_only() {
        let v = json!({
            "jsonrpc": "2.0",
            "id": 0,
            "method": "tools/call",
            "params": {
                "name": "add_story",
                "arguments": {"body": "a private story", "tags": ["x", "y"]},
                "_meta": {"progressToken": null, "flag": true},
                "protocolVersion": "2025-06-18"
            }
        });
        assert_eq!(
            shape(&v, None, 0),
            json!({
                "jsonrpc": "2.0",
                "id": "<number>",
                "method": "tools/call",
                "params": {
                    "name": "<string:9>",
                    "arguments": {"body": "<string:15>", "tags": ["<array:2>", "<string:1>"]},
                    "_meta": {"progressToken": null, "flag": true},
                    "protocolVersion": "2025-06-18"
                }
            })
        );
    }

    #[test]
    fn shape_is_depth_limited() {
        let v = json!({"a": {"b": {"c": {"d": {"e": {"f": {"g": {"h": 1}}}}}}}});
        assert!(shape(&v, None, 0).to_string().contains('…'));
    }

    #[test]
    fn rpc_method_reads_single_and_batch() {
        assert_eq!(
            rpc_method(br#"{"method":"initialize"}"#).as_deref(),
            Some("initialize")
        );
        assert_eq!(
            rpc_method(br#"[{"method":"a"},{"id":1}]"#).as_deref(),
            Some("a,?")
        );
        assert_eq!(rpc_method(b"nope"), None);
    }
}
