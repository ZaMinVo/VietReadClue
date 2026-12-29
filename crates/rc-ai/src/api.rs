//! Engine dùng khóa API của người lớn: `POST /v1/messages`, HTTP thuần.
//! Khóa chỉ đi trong header `x-api-key`; lỗi trả về không mang chữ nào của máy chủ.

use std::sync::{Arc, Mutex, PoisonError, mpsc};
use std::thread;
use std::time::Duration;

use rc_contract::ErrorKind;
use secrecy::ExposeSecret;
use serde_json::{Value, json};
use ureq::http::HeaderValue;

use crate::secrets::SecretStore;
use crate::{AiFailure, AiRequest, CancelFlag, Engine, failure};

pub const MODEL: &str = "claude-opus-5-6";
const BASE_URL: &str = "https://api.anthropic.com";
const MAX_TOKENS: u32 = 16_000;
const MAX_KEY_BYTES: usize = 512;

pub struct ApiEngine {
    secrets: Arc<dyn SecretStore>,
    base: String,
    answered_by: Mutex<Option<String>>,
}

/// Câu trả lời và tên mô hình đã viết nó.
type Answer = (String, Option<String>);

/// Tên mô hình đi vào file `.readclue`, nên chỉ nhận chuỗi ngắn, in được.
const MAX_MODEL_BYTES: usize = 100;

impl ApiEngine {
    pub fn new(secrets: Arc<dyn SecretStore>) -> Self {
        Self {
            secrets,
            base: BASE_URL.into(),
            answered_by: Mutex::default(),
        }
    }

    /// Chỉ test đổi được địa chỉ, nên khóa không thể bị gửi tới máy chủ khác.
    #[cfg(test)]
    fn at(secrets: Arc<dyn SecretStore>, base: &str) -> Self {
        Self {
            secrets,
            base: base.into(),
            answered_by: Mutex::default(),
        }
    }
}

/// Khóa dùng được trong một header: ASCII in được, không khoảng trắng.
pub fn usable_key(key: &str) -> bool {
    !key.is_empty() && key.len() <= MAX_KEY_BYTES && key.bytes().all(|b| b.is_ascii_graphic())
}

/// Bỏ các ràng buộc API không nhận; `rc-core` vẫn kiểm đầu ra theo luật của app.
fn supported_schema(schema: &mut Value) {
    match schema {
        Value::Object(object) => {
            for key in [
                "minimum",
                "maximum",
                "multipleOf",
                "minLength",
                "maxLength",
                "maxItems",
            ] {
                object.remove(key);
            }
            if object.get("minItems").and_then(Value::as_u64) > Some(1) {
                object.remove("minItems");
            }
            for (key, value) in object {
                // Tên thuộc tính không phải từ khóa.
                match value {
                    Value::Object(named) if key == "properties" || key == "$defs" => {
                        named.values_mut().for_each(supported_schema);
                    }
                    _ => supported_schema(value),
                }
            }
        }
        Value::Array(items) => items.iter_mut().for_each(supported_schema),
        _ => {}
    }
}

fn transport_error(error: ureq::Error) -> AiFailure {
    use std::io::ErrorKind as Io;
    match error {
        ureq::Error::Timeout(_) => failure(ErrorKind::TimedOut, true),
        ureq::Error::Io(io) if io.kind() == Io::TimedOut => failure(ErrorKind::TimedOut, true),
        ureq::Error::Io(_)
        | ureq::Error::HostNotFound
        | ureq::Error::ConnectionFailed
        | ureq::Error::Tls(_)
        | ureq::Error::Rustls(_) => failure(ErrorKind::Offline, true),
        _ => failure(ErrorKind::EngineCrashed, false),
    }
}

fn send(url: &str, key: HeaderValue, body: &Value, timeout: Duration) -> Result<Answer, AiFailure> {
    let agent = ureq::Agent::new_with_config(
        ureq::Agent::config_builder()
            .http_status_as_error(false)
            .max_redirects(0)
            .proxy(None)
            .timeout_global(Some(timeout))
            .build(),
    );
    let mut response = agent
        .post(url)
        .header("x-api-key", key)
        .header("anthropic-version", "2026-10-21")
        .header("anthropic-beta", "server-side-fallback-2026-07-01")
        .send_json(body)
        .map_err(transport_error)?;
    let status = response.status().as_u16();
    let kind = match status {
        200 => {
            let text = response
                .body_mut()
                .read_to_string()
                .map_err(transport_error)?;
            return answer(&text);
        }
        401 | 403 => (ErrorKind::NotSignedIn, false),
        408 | 504 => (ErrorKind::TimedOut, true),
        429 => {
            let retry_after_s = response
                .headers()
                .get("retry-after")
                .and_then(|v| v.to_str().ok())
                .and_then(|v| v.parse().ok());
            (ErrorKind::RateLimited { retry_after_s }, true)
        }
        500.. => (ErrorKind::EngineCrashed, true),
        _ => (ErrorKind::EngineCrashed, false),
    };
    Err(failure(kind.0, kind.1))
}

/// Ghép các khối chữ; nếu máy chủ đổi mô hình giữa chừng thì chỉ lấy phần sau.
fn answer(body: &str) -> Result<Answer, AiFailure> {
    let bad = || failure(ErrorKind::BadModelOutput, true);
    let message: Value = serde_json::from_str(body).map_err(|_| bad())?;
    match message["stop_reason"].as_str() {
        Some("end_turn") => {}
        Some("refusal") => return Err(failure(ErrorKind::Refused, false)),
        _ => return Err(bad()),
    }
    let mut text = String::new();
    for block in message["content"].as_array().ok_or_else(bad)? {
        match block["type"].as_str() {
            Some("text") => text.push_str(block["text"].as_str().ok_or_else(bad)?),
            Some("fallback") => text.clear(),
            _ => {}
        }
    }
    if text.is_empty() {
        return Err(bad());
    }
    // `model` ở đầu phản hồi là mô hình đã trả lời, kể cả khi là mô hình dự phòng.
    let model = message["model"]
        .as_str()
        .filter(|m| m.len() <= MAX_MODEL_BYTES && m.bytes().all(|b| b.is_ascii_graphic()))
        .filter(|m| !m.is_empty())
        .map(str::to_owned);
    Ok((text, model))
}

impl Engine for ApiEngine {
    fn answered_by(&self) -> Option<String> {
        self.answered_by
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn complete(&self, req: &AiRequest, cancel: &CancelFlag) -> Result<String, AiFailure> {
        let signed_out = || failure(ErrorKind::NotSignedIn, false);
        let secret = self.secrets.load()?.ok_or_else(signed_out)?;
        if !usable_key(secret.expose_secret()) {
            return Err(signed_out());
        }
        let mut key = HeaderValue::from_str(secret.expose_secret()).map_err(|_| signed_out())?;
        key.set_sensitive(true);

        let mut schema: Value = serde_json::from_str(req.schema)
            .map_err(|_| failure(ErrorKind::EngineCrashed, false))?;
        supported_schema(&mut schema);
        let body = json!({
            "model": MODEL,
            "max_tokens": MAX_TOKENS,
            "system": req.instructions,
            "messages": [{"role": "user", "content": req.passage}],
            "output_config": {
                "effort": "medium",
                "format": {"type": "json_schema", "schema": schema},
            },
            "fallbacks": "default",
        });

        if cancel.is_cancelled() {
            return Err(AiFailure::Cancelled);
        }
        let url = format!("{}/v1/messages", self.base);
        let timeout = req.timeout;
        let (done, result) = mpsc::channel();
        // Hủy thì bỏ rơi luồng này; nó tự dừng khi hết hạn.
        thread::Builder::new()
            .name("rc-api".into())
            .spawn(move || {
                let _ = done.send(send(&url, key, &body, timeout));
            })
            .map_err(|_| failure(ErrorKind::EngineCrashed, true))?;
        loop {
            if cancel.is_cancelled() {
                return Err(AiFailure::Cancelled);
            }
            match result.recv_timeout(Duration::from_millis(25)) {
                Ok(result) => {
                    let (text, model) = result?;
                    *self
                        .answered_by
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner) = model;
                    return Ok(text);
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => {
                    return Err(failure(ErrorKind::EngineCrashed, true));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::TcpListener;
    use std::sync::{Arc, mpsc};
    use std::thread;
    use std::time::{Duration, Instant};

    use rc_contract::{AppError, ErrorKind};
    use serde_json::{Value, json};

    use super::*;
    use crate::secrets::{MemoryStore, SecretStore};
    use crate::{AiFailure, AiRequest, CancelFlag, Engine};

    const KEY: &str = "sk-test-bi-mat-123";

    struct Sent {
        head: String,
        body: Value,
    }

    /// Máy chủ giả trên 127.0.0.1: nhận một yêu cầu, trả đúng một đáp án.
    fn server(status: &str, headers: &str, body: String) -> (String, mpsc::Receiver<Sent>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let (send, sent) = mpsc::channel();
        let response = format!(
            "HTTP/1.1 {status}\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n{headers}\r\n{body}",
            body.len()
        );
        let hold = status.is_empty();
        thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            let mut reader = BufReader::new(stream);
            let mut head = String::new();
            let mut length = 0;
            loop {
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                if let Some(value) = line.to_lowercase().strip_prefix("content-length:") {
                    length = value.trim().parse().unwrap();
                }
                if line == "\r\n" {
                    break;
                }
                head.push_str(&line.to_lowercase());
            }
            let mut body = vec![0; length];
            reader.read_exact(&mut body).unwrap();
            let body = serde_json::from_slice(&body).unwrap();
            let _ = send.send(Sent { head, body });
            if hold {
                thread::sleep(Duration::from_secs(20));
            } else {
                let _ = reader.get_mut().write_all(response.as_bytes());
            }
        });
        (base, sent)
    }

    fn message(stop_reason: &str, content: Value) -> String {
        json!({"type": "message", "stop_reason": stop_reason, "content": content}).to_string()
    }

    fn engine(base: &str) -> ApiEngine {
        let store = Arc::new(MemoryStore::default());
        store.save(KEY.into()).unwrap();
        ApiEngine::at(store, base)
    }

    fn request(timeout: Duration) -> AiRequest {
        AiRequest {
            instructions: "Làm theo mẫu.".into(),
            passage: "{\"passage\":\"Bà Tư ra chợ.\"}".into(),
            schema: r#"{"type":"object","additionalProperties":false,"required":["minimum"],
                "properties":{"minimum":{"type":"array","minItems":4,"maxItems":4,
                    "items":{"type":"integer","minimum":0,"maximum":3}},
                  "s":{"type":"string","minLength":1,"maxLength":9},
                  "a":{"type":"array","minItems":1,"items":{"type":"string"}}}}"#,
            timeout,
        }
    }

    fn run(engine: &ApiEngine) -> Result<String, AiFailure> {
        engine.complete(&request(Duration::from_secs(5)), &CancelFlag::default())
    }

    fn kind(result: Result<String, AiFailure>) -> AppError {
        let failure = result.unwrap_err();
        assert!(!format!("{failure:?}").contains(KEY), "lỗi lộ khóa");
        match failure {
            AiFailure::App(error) => error,
            AiFailure::Cancelled => panic!("bị hủy"),
        }
    }

    #[test]
    fn api_sends_the_key_in_a_header_and_returns_the_text_blocks() {
        let content = json!([
            {"type": "thinking", "thinking": "", "signature": "x"},
            {"type": "text", "text": "{\"ok\":"},
            {"type": "text", "text": "true}"}
        ]);
        let (base, sent) = server("200 OK", "", message("end_turn", content));
        assert_eq!(run(&engine(&base)).unwrap(), "{\"ok\":true}");

        let sent = sent.recv().unwrap();
        assert!(sent.head.starts_with("post /v1/messages "));
        assert!(sent.head.contains(&format!("x-api-key: {KEY}")));
        assert!(sent.head.contains("anthropic-version: 2026-10-21"));
        assert!(!sent.body.to_string().contains(KEY));
        assert_eq!(sent.body["model"], MODEL);
        assert_eq!(sent.body["system"], "Làm theo mẫu.");
        assert_eq!(
            sent.body["messages"],
            json!([{"role": "user", "content": "{\"passage\":\"Bà Tư ra chợ.\"}"}])
        );
        assert!(sent.body.get("temperature").is_none());
        // API không nhận một số ràng buộc; tên thuộc tính trùng từ khóa thì giữ.
        assert_eq!(
            sent.body["output_config"]["format"]["schema"],
            json!({"type":"object","additionalProperties":false,"required":["minimum"],
                "properties":{"minimum":{"type":"array","items":{"type":"integer"}},
                  "s":{"type":"string"},
                  "a":{"type":"array","minItems":1,"items":{"type":"string"}}}})
        );
    }

    #[test]
    fn api_reports_the_model_that_answered() {
        let body = json!({
            "stop_reason": "end_turn",
            "model": "claude-opus-4-8",
            "content": [
                {"type": "fallback", "from": {"model": MODEL}, "to": {"model": "claude-opus-4-8"}},
                {"type": "text", "text": "{}"}
            ]
        });
        let (base, _sent) = server("200 OK", "", body.to_string());
        let engine = engine(&base);
        assert_eq!(engine.answered_by(), None);
        assert_eq!(run(&engine).unwrap(), "{}");
        assert_eq!(engine.answered_by().as_deref(), Some("claude-opus-4-8"));
    }

    #[test]
    fn api_maps_stop_reasons() {
        for (stop, expected) in [
            ("refusal", ErrorKind::Refused),
            ("max_tokens", ErrorKind::BadModelOutput),
        ] {
            let content = json!([{"type": "text", "text": "dở dang"}]);
            let (base, _sent) = server("200 OK", "", message(stop, content));
            assert_eq!(kind(run(&engine(&base))).kind, expected);
        }
        let (base, _sent) = server("200 OK", "", "không phải JSON".into());
        assert_eq!(kind(run(&engine(&base))).kind, ErrorKind::BadModelOutput);
    }

    #[test]
    fn api_maps_http_errors_without_echoing_the_server_or_the_key() {
        // Máy chủ cố tình nhắc lại khóa trong thân lỗi.
        for (status, headers, expected, retryable) in [
            ("401 Unauthorized", "", ErrorKind::NotSignedIn, false),
            ("403 Forbidden", "", ErrorKind::NotSignedIn, false),
            (
                "429 Too Many Requests",
                "retry-after: 7\r\n",
                ErrorKind::RateLimited {
                    retry_after_s: Some(7),
                },
                true,
            ),
            ("529 Overloaded", "", ErrorKind::EngineCrashed, true),
            ("400 Bad Request", "", ErrorKind::EngineCrashed, false),
        ] {
            let body = json!({"error": {"message": format!("bad key {KEY}")}}).to_string();
            let (base, _sent) = server(status, headers, body);
            let error = kind(run(&engine(&base)));
            assert_eq!(
                (error.kind, error.retryable),
                (expected, retryable),
                "{status}"
            );
        }
    }

    #[test]
    fn api_does_not_follow_redirects() {
        let (other, other_sent) = server("200 OK", "", message("end_turn", json!([])));
        let location = format!("location: {other}/v1/messages\r\n");
        let (base, _sent) = server("307 Temporary Redirect", &location, String::new());
        assert_eq!(kind(run(&engine(&base))).kind, ErrorKind::EngineCrashed);
        assert!(other_sent.recv_timeout(Duration::from_millis(200)).is_err());
    }

    #[test]
    fn api_reports_offline_and_timeout() {
        let closed = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", closed.local_addr().unwrap());
        drop(closed);
        assert_eq!(kind(run(&engine(&base))).kind, ErrorKind::Offline);

        let (base, _sent) = server("", "", String::new());
        let result =
            engine(&base).complete(&request(Duration::from_millis(300)), &CancelFlag::default());
        assert_eq!(kind(result).kind, ErrorKind::TimedOut);
    }

    #[test]
    fn api_cancel_returns_quickly() {
        let (base, sent) = server("", "", String::new());
        let cancel = CancelFlag::default();
        let engine = engine(&base);
        let canceller = cancel.clone();
        thread::spawn(move || {
            sent.recv().unwrap();
            canceller.cancel();
        });
        let start = Instant::now();
        assert_eq!(
            engine.complete(&request(Duration::from_secs(30)), &cancel),
            Err(AiFailure::Cancelled)
        );
        assert!(start.elapsed() < Duration::from_secs(2));
    }

    #[test]
    fn api_without_a_usable_key_sends_nothing() {
        let (base, sent) = server("200 OK", "", message("end_turn", json!([])));
        let store = Arc::new(MemoryStore::default());
        let engine = ApiEngine::at(store.clone(), &base);
        assert_eq!(kind(run(&engine)).kind, ErrorKind::NotSignedIn);
        store.save("sk\r\nx-evil: 1".into()).unwrap();
        assert_eq!(kind(run(&engine)).kind, ErrorKind::NotSignedIn);
        assert!(sent.recv_timeout(Duration::from_millis(200)).is_err());
    }
}
