use std::{
    collections::HashMap,
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    sync::Mutex,
    thread,
    time::Duration,
};

use serde::Serialize;
use serde_json::json;
use tauri::{App, AppHandle, Manager, State};

use crate::{
    domain::IngestionDropPayload,
    storage::{self, StorageState},
    system_shell,
};

const API_TOKEN_ENV: &str = "AGENTRAIL_API_TOKEN";
const BIND_ADDRESS: &str = "127.0.0.1";
const MAX_API_BODY_BYTES: usize = 64 * 1024;
const MAX_HEADER_BYTES: usize = 8 * 1024;

pub struct LocalApiState {
    status: Mutex<LocalApiStatus>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalApiStatus {
    pub server_running: bool,
    pub bind_address: String,
    pub port: u16,
    pub token_configured: bool,
    pub token_env_var: String,
    pub max_body_bytes: usize,
    pub last_error: Option<String>,
}

struct HttpRequest {
    method: String,
    path: String,
    headers: HashMap<String, String>,
    body: Vec<u8>,
}

#[derive(Debug, PartialEq, Eq)]
struct HttpResponse {
    status_code: u16,
    reason: &'static str,
    body: serde_json::Value,
}

pub fn setup_local_api(app: &mut App) -> Result<(), Box<dyn std::error::Error>> {
    let token = configured_token();
    let listener = TcpListener::bind((BIND_ADDRESS, 0))?;
    let port = listener.local_addr()?.port();
    let status = LocalApiStatus {
        server_running: true,
        bind_address: BIND_ADDRESS.into(),
        port,
        token_configured: token.is_some(),
        token_env_var: API_TOKEN_ENV.into(),
        max_body_bytes: MAX_API_BODY_BYTES,
        last_error: None,
    };

    app.manage(LocalApiState {
        status: Mutex::new(status),
    });

    let handle = app.handle().clone();
    thread::spawn(move || {
        for stream in listener.incoming() {
            match stream {
                Ok(stream) => handle_stream(stream, handle.clone(), token.as_deref()),
                Err(error) => record_local_api_error(&handle, error.to_string()),
            }
        }
    });

    Ok(())
}

#[tauri::command]
pub fn get_local_api_status(state: State<'_, LocalApiState>) -> Result<LocalApiStatus, String> {
    state
        .status
        .lock()
        .map_err(|error| error.to_string())
        .map(|status| status.clone())
}

fn configured_token() -> Option<String> {
    std::env::var(API_TOKEN_ENV)
        .ok()
        .map(|token| token.trim().to_string())
        .filter(|token| !token.is_empty())
}

fn handle_stream(mut stream: TcpStream, app: AppHandle, token: Option<&str>) {
    let response = match read_http_request(&mut stream) {
        Ok(request) => handle_request(request, &app, token),
        Err(response) => response,
    };

    if let Err(error) = write_http_response(&mut stream, response) {
        record_local_api_error(&app, error);
    }
}

fn handle_request(request: HttpRequest, app: &AppHandle, token: Option<&str>) -> HttpResponse {
    if !request.path.starts_with("/api/") {
        return json_response(404, "Not Found", json!({ "error": "not_found" }));
    }

    if token.is_none() {
        return json_response(
            503,
            "Service Unavailable",
            json!({ "error": "api_token_not_configured", "tokenEnvVar": API_TOKEN_ENV }),
        );
    }

    if !is_authorized(&request.headers, token.unwrap_or_default()) {
        return json_response(401, "Unauthorized", json!({ "error": "unauthorized" }));
    }

    match (request.method.as_str(), request.path.as_str()) {
        ("GET", "/api/ingestion/status") => ingestion_status_response(app),
        ("POST", "/api/followups") => create_followup_response(app, &request.body),
        _ => json_response(404, "Not Found", json!({ "error": "not_found" })),
    }
}

fn ingestion_status_response(app: &AppHandle) -> HttpResponse {
    let storage_state = app.state::<StorageState>();
    let local_api_state = app.state::<LocalApiState>();
    let local_api = match local_api_state.status.lock() {
        Ok(status) => status.clone(),
        Err(error) => {
            return json_response(
                500,
                "Internal Server Error",
                json!({ "error": "local_api_status_unavailable", "message": error.to_string() }),
            )
        }
    };

    match storage::ingestion_health_for_app(app, &storage_state) {
        Ok(ingestion) => json_response(
            200,
            "OK",
            json!({ "localApi": local_api, "ingestion": ingestion }),
        ),
        Err(error) => json_response(
            500,
            "Internal Server Error",
            json!({ "error": "ingestion_status_unavailable", "message": error }),
        ),
    }
}

fn create_followup_response(app: &AppHandle, body: &[u8]) -> HttpResponse {
    if system_shell::ingestion_paused(app).unwrap_or(false) {
        return json_response(409, "Conflict", json!({ "error": "ingestion_paused" }));
    }

    let payload = match serde_json::from_slice::<IngestionDropPayload>(body) {
        Ok(payload) => payload,
        Err(error) => {
            return json_response(
                400,
                "Bad Request",
                json!({ "error": "invalid_json", "message": error.to_string() }),
            )
        }
    };
    let id_seed = payload
        .dedupe_key
        .as_deref()
        .or(payload.source_thread_id.as_deref())
        .unwrap_or("http")
        .to_string();
    let storage_state = app.state::<StorageState>();

    match storage::import_ingestion_payload(&storage_state, payload, &id_seed) {
        Ok(result) => {
            let status_code = if result.outcome == "deduped" {
                200
            } else {
                201
            };
            let reason = if result.outcome == "deduped" {
                "OK"
            } else {
                "Created"
            };
            json_response(status_code, reason, json!(result))
        }
        Err(error) => json_response(
            400,
            "Bad Request",
            json!({ "error": "invalid_payload", "message": error }),
        ),
    }
}

fn read_http_request(stream: &mut TcpStream) -> Result<HttpRequest, HttpResponse> {
    stream
        .set_read_timeout(Some(Duration::from_secs(3)))
        .map_err(|error| {
            json_response(
                500,
                "Internal Server Error",
                json!({ "error": "read_timeout_setup_failed", "message": error.to_string() }),
            )
        })?;

    let mut buffer = Vec::new();
    let mut chunk = [0; 1024];

    loop {
        let read = stream.read(&mut chunk).map_err(|error| {
            json_response(
                400,
                "Bad Request",
                json!({ "error": "request_read_failed", "message": error.to_string() }),
            )
        })?;

        if read == 0 {
            break;
        }

        buffer.extend_from_slice(&chunk[..read]);
        if buffer.len() > MAX_HEADER_BYTES + MAX_API_BODY_BYTES {
            return Err(json_response(
                413,
                "Payload Too Large",
                json!({ "error": "payload_too_large", "maxBodyBytes": MAX_API_BODY_BYTES }),
            ));
        }

        if let Some((header_end, content_length)) = request_body_bounds(&buffer)? {
            if content_length > MAX_API_BODY_BYTES {
                return Err(json_response(
                    413,
                    "Payload Too Large",
                    json!({ "error": "payload_too_large", "maxBodyBytes": MAX_API_BODY_BYTES }),
                ));
            }

            if buffer.len() >= header_end + content_length {
                return parse_http_request(&buffer[..header_end + content_length]);
            }
        }
    }

    parse_http_request(&buffer)
}

fn request_body_bounds(buffer: &[u8]) -> Result<Option<(usize, usize)>, HttpResponse> {
    let Some(header_end) = find_header_end(buffer) else {
        if buffer.len() > MAX_HEADER_BYTES {
            return Err(json_response(
                431,
                "Request Header Fields Too Large",
                json!({ "error": "headers_too_large" }),
            ));
        }

        return Ok(None);
    };

    let headers = String::from_utf8_lossy(&buffer[..header_end]);
    let content_length = header_value(&headers, "content-length")
        .map(|value| value.parse::<usize>())
        .transpose()
        .map_err(|error| {
            json_response(
                400,
                "Bad Request",
                json!({ "error": "invalid_content_length", "message": error.to_string() }),
            )
        })?
        .unwrap_or(0);

    if content_length > MAX_API_BODY_BYTES {
        return Err(json_response(
            413,
            "Payload Too Large",
            json!({ "error": "payload_too_large", "maxBodyBytes": MAX_API_BODY_BYTES }),
        ));
    }

    Ok(Some((header_end + 4, content_length)))
}

fn parse_http_request(buffer: &[u8]) -> Result<HttpRequest, HttpResponse> {
    let header_end = find_header_end(buffer)
        .ok_or_else(|| json_response(400, "Bad Request", json!({ "error": "missing_headers" })))?;
    let header_text = String::from_utf8_lossy(&buffer[..header_end]);
    let mut lines = header_text.lines();
    let request_line = lines.next().ok_or_else(|| {
        json_response(
            400,
            "Bad Request",
            json!({ "error": "missing_request_line" }),
        )
    })?;
    let mut request_parts = request_line.split_whitespace();
    let method = request_parts.next().unwrap_or_default().to_string();
    let path = request_parts.next().unwrap_or_default().to_string();

    if method.is_empty() || path.is_empty() {
        return Err(json_response(
            400,
            "Bad Request",
            json!({ "error": "invalid_request_line" }),
        ));
    }

    let headers = lines
        .filter_map(|line| line.split_once(':'))
        .map(|(key, value)| (key.trim().to_ascii_lowercase(), value.trim().to_string()))
        .collect::<HashMap<_, _>>();
    let body_start = header_end + 4;
    let body = buffer
        .get(body_start..)
        .map(|value| value.to_vec())
        .unwrap_or_default();

    Ok(HttpRequest {
        method,
        path,
        headers,
        body,
    })
}

fn is_authorized(headers: &HashMap<String, String>, token: &str) -> bool {
    headers
        .get("authorization")
        .and_then(|value| value.strip_prefix("Bearer "))
        .is_some_and(|value| value == token)
        || headers
            .get("x-agentrail-token")
            .is_some_and(|value| value == token)
}

fn header_value<'a>(headers: &'a str, name: &str) -> Option<&'a str> {
    headers.lines().find_map(|line| {
        let (key, value) = line.split_once(':')?;
        if key.trim().eq_ignore_ascii_case(name) {
            Some(value.trim())
        } else {
            None
        }
    })
}

fn find_header_end(buffer: &[u8]) -> Option<usize> {
    buffer.windows(4).position(|window| window == b"\r\n\r\n")
}

fn write_http_response(stream: &mut TcpStream, response: HttpResponse) -> Result<(), String> {
    let body = serde_json::to_string(&response.body).map_err(|error| error.to_string())?;
    write!(
        stream,
        "HTTP/1.1 {} {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        response.status_code,
        response.reason,
        body.len(),
        body
    )
    .map_err(|error| error.to_string())
}

fn json_response(status_code: u16, reason: &'static str, body: serde_json::Value) -> HttpResponse {
    HttpResponse {
        status_code,
        reason,
        body,
    }
}

fn record_local_api_error(app: &AppHandle, error: String) {
    let state = app.state::<LocalApiState>();
    let status_result = state.status.lock();
    if let Ok(mut status) = status_result {
        status.last_error = Some(error);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn is_authorized_should_accept_bearer_or_header_token() {
        let mut bearer = HashMap::new();
        bearer.insert("authorization".into(), "Bearer test-token".into());
        let mut header = HashMap::new();
        header.insert("x-agentrail-token".into(), "test-token".into());

        assert!(is_authorized(&bearer, "test-token"));
        assert!(is_authorized(&header, "test-token"));
        assert!(!is_authorized(&header, "other-token"));
    }

    #[test]
    fn parse_http_request_should_extract_headers_and_body() {
        let raw = b"POST /api/followups HTTP/1.1\r\nContent-Length: 15\r\nX-AgenTrail-Token: test\r\n\r\n{\"title\":\"x\"}";
        let request = parse_http_request(raw).expect("request");

        assert_eq!(request.method, "POST");
        assert_eq!(request.path, "/api/followups");
        assert_eq!(
            request.headers.get("x-agentrail-token").map(String::as_str),
            Some("test")
        );
        assert_eq!(request.body, b"{\"title\":\"x\"}");
    }

    #[test]
    fn request_body_bounds_should_reject_large_body() {
        let raw = b"POST /api/followups HTTP/1.1\r\nContent-Length: 999999\r\n\r\n";
        let error = request_body_bounds(raw).expect_err("large body rejected");

        assert_eq!(error.status_code, 413);
    }
}
