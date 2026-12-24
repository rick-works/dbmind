//! 本地抓包代理：HTTP / HTTPS（MITM）抓包，供「接口测试 → 抓包」使用。
//!
//! 工作方式：
//! - 在本机 `127.0.0.1:<port>` 启动一个 HTTP 代理。把浏览器 / 系统的 HTTP 代理指到它，
//!   经过的请求就会被记录（方法、URL、请求头、请求体、状态码、耗时、响应头、响应体预览）。
//! - 普通 HTTP：按绝对 URI 转发到上游，原样把状态行 / 响应头 / 响应体流回客户端。
//! - HTTPS：处理 `CONNECT host:port`，用本地动态生成的 CA 现场签发该主机的证书完成 TLS
//!   终结（MITM），再把明文 HTTP 请求转发到上游 HTTPS；客户端必须信任本机 CA（页面里可一键弹出系统安装向导）。
//!   握手失败（未安装 CA）时记录一条 CONNECT 失败样本，提示用户安装证书。
//! - 抓包记录保存在内存里（最多 500 条，请求/响应体各截断预览），不写数据库。
//!
//! 证书生成只依赖已经随 `ureq` 引入的 `rustls` / `ring`，不新增第三方 crate：
//! CA 与叶子证书都是手工拼的最小 DER 结构（ECDSA P-256 + SHA-256）。

use std::collections::HashMap;
use std::fs;
use std::io::{self, Read, Write};
use std::net::{IpAddr, SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;
use std::time::{Duration, Instant};

use axum::extract::Query;
use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response as AxumResponse};
use axum::routing::{get, post};
use axum::{Json, Router};
use base64::Engine;
use ring::rand::{SecureRandom, SystemRandom};
use ring::signature::{EcdsaKeyPair, KeyPair, ECDSA_P256_SHA256_ASN1_SIGNING};
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};
use rustls::ServerConfig;
use serde::Deserialize;
use serde_json::{json, Value};

use crate::api::apitest::describe_transport;
use crate::api::error::{XError, XResult};
use crate::AppState;

const MAX_ENTRIES: usize = 500;
const MAX_CAPTURE_BODY: usize = 512 * 1024;
const MAX_REQUEST_BODY: usize = 16 * 1024 * 1024;
const DEFAULT_CAPTURE_PORT: u16 = 8899;
const UPSTREAM_TIMEOUT_SECS: u64 = 30;
const IO_TIMEOUT_SECS: u64 = 60;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/apitest/capture/start", post(capture_start))
        .route("/api/apitest/capture/stop", post(capture_stop))
        .route("/api/apitest/capture/list", get(capture_list))
        .route("/api/apitest/capture/clear", post(capture_clear))
        .route("/api/apitest/capture/ca", get(capture_ca))
        .route("/api/apitest/capture/ca/install", post(capture_ca_install))
}

// ------------------------------------------------------------------ 记录与状态

struct CaptureEntry {
    id: u64,
    time_ms: i64,
    scheme: &'static str,
    method: String,
    url: String,
    host: String,
    client: String,
    duration_ms: u64,
    status: Option<u16>,
    status_text: String,
    request_headers: Vec<(String, String)>,
    request_body: String,
    request_body_size: usize,
    response_headers: Vec<(String, String)>,
    response_body: String,
    response_body_size: usize,
    response_truncated: bool,
    error: Option<String>,
}

impl CaptureEntry {
    fn blank(scheme: &'static str, method: &str, url: &str, client: &str) -> Self {
        Self {
            id: 0,
            time_ms: chrono::Utc::now().timestamp_millis(),
            scheme,
            method: method.to_string(),
            url: url.to_string(),
            host: url_host(url),
            client: client.to_string(),
            duration_ms: 0,
            status: None,
            status_text: String::new(),
            request_headers: Vec::new(),
            request_body: String::new(),
            request_body_size: 0,
            response_headers: Vec::new(),
            response_body: String::new(),
            response_body_size: 0,
            response_truncated: false,
            error: None,
        }
    }

    fn to_json(&self) -> Value {
        json!({
            "id": self.id,
            "timeMs": self.time_ms,
            "scheme": self.scheme,
            "method": self.method,
            "url": self.url,
            "host": self.host,
            "client": self.client,
            "durationMs": self.duration_ms,
            "status": self.status,
            "statusText": self.status_text,
            "requestHeaders": headers_json(&self.request_headers),
            "requestBody": self.request_body,
            "requestBodySize": self.request_body_size,
            "responseHeaders": headers_json(&self.response_headers),
            "responseBody": self.response_body,
            "responseBodySize": self.response_body_size,
            "responseTruncated": self.response_truncated,
            "error": self.error,
        })
    }
}

fn headers_json(headers: &[(String, String)]) -> Vec<Value> {
    headers
        .iter()
        .map(|(name, value)| json!({ "name": name, "value": value }))
        .collect()
}

struct CaptureState {
    running: bool,
    port: u16,
    entries: Vec<CaptureEntry>,
    next_id: u64,
    stop: Arc<AtomicBool>,
    accept_thread: Option<thread::JoinHandle<()>>,
}

fn state() -> &'static Mutex<CaptureState> {
    static STATE: OnceLock<Mutex<CaptureState>> = OnceLock::new();
    STATE.get_or_init(|| {
        Mutex::new(CaptureState {
            running: false,
            port: DEFAULT_CAPTURE_PORT,
            entries: Vec::new(),
            next_id: 0,
            stop: Arc::new(AtomicBool::new(false)),
            accept_thread: None,
        })
    })
}

fn lock_state() -> std::sync::MutexGuard<'static, CaptureState> {
    match state().lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    }
}

fn push_entry(mut entry: CaptureEntry) {
    let mut st = lock_state();
    st.next_id += 1;
    entry.id = st.next_id;
    st.entries.push(entry);
    if st.entries.len() > MAX_ENTRIES {
        let overflow = st.entries.len() - MAX_ENTRIES;
        st.entries.drain(0..overflow);
    }
}

fn url_host(url: &str) -> String {
    let rest = url.split_once("://").map(|(_, r)| r).unwrap_or(url);
    rest.split(['/', '?', '#']).next().unwrap_or("").to_string()
}

fn preview_bytes(bytes: &[u8], limit: usize) -> (String, bool) {
    let truncated = bytes.len() > limit;
    let slice = &bytes[..bytes.len().min(limit)];
    (String::from_utf8_lossy(slice).to_string(), truncated)
}

// ------------------------------------------------------------------ 代理线程

fn accept_loop(listener: TcpListener, stop: Arc<AtomicBool>) {
    loop {
        if stop.load(Ordering::Relaxed) {
            break;
        }
        match listener.accept() {
            Ok((stream, peer)) => {
                thread::spawn(move || {
                    let _ = handle_connection(stream, peer);
                });
            }
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                thread::sleep(Duration::from_millis(25));
            }
            Err(_) => thread::sleep(Duration::from_millis(50)),
        }
    }
}

fn handle_connection(stream: TcpStream, peer: SocketAddr) -> io::Result<()> {
    // Windows 上 accept 出来的 socket 会继承监听 socket 的非阻塞属性，这里显式恢复阻塞模式，
    // 否则 TLS 握手读取会报 WouldBlock (os error 10035)
    let _ = stream.set_nonblocking(false);
    let _ = stream.set_read_timeout(Some(Duration::from_secs(IO_TIMEOUT_SECS)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(IO_TIMEOUT_SECS)));
    let _ = stream.set_nodelay(true);
    let client = peer.to_string();
    let mut conn = HttpConn::new(stream);
    let req = match conn.read_request(MAX_REQUEST_BODY) {
        Ok(Some(req)) => req,
        Ok(None) => return Ok(()),
        Err(e) => {
            let _ = write_simple_error(&mut conn, 400, &format!("bad request: {e}"));
            let _ = conn.flush();
            return Ok(());
        }
    };
    if req.method.eq_ignore_ascii_case("CONNECT") {
        let (host, port) = split_host_port(&req.target);
        if host.is_empty() {
            let _ = write_simple_error(&mut conn, 400, "bad CONNECT target");
            let _ = conn.flush();
            return Ok(());
        }
        let _ = conn.write_all(b"HTTP/1.1 200 Connection Established\r\nProxy-Agent: DBMind-Capture/1.0\r\n\r\n");
        let _ = conn.flush();
        // 拿到原始 TcpStream 做 TLS 服务端握手
        let tcp = conn.into_inner();
        handle_https_tunnel(tcp, &host, port, &client);
        return Ok(());
    }
    let url = resolve_proxy_url(&req.target, &req.headers);
    proxy_exchange(&mut conn, "http", &req.method, &url, &req.headers, &req.body, &client);
    let _ = conn.flush();
    Ok(())
}

fn handle_https_tunnel(stream: TcpStream, host: &str, port: u16, client: &str) {
    let cfg = match leaf_config(host) {
        Ok(cfg) => cfg,
        Err(e) => {
            let mut entry = CaptureEntry::blank("connect", "CONNECT", &format!("https://{host}:{port}"), client);
            entry.error = Some(format!("生成抓包证书失败：{e}"));
            push_entry(entry);
            return;
        }
    };
    let conn = match rustls::ServerConnection::new(cfg) {
        Ok(c) => c,
        Err(e) => {
            let mut entry = CaptureEntry::blank("connect", "CONNECT", &format!("https://{host}:{port}"), client);
            entry.error = Some(format!("TLS 初始化失败：{e}"));
            push_entry(entry);
            return;
        }
    };
    let mut tls = HttpConn::new(rustls::StreamOwned::new(conn, stream));
    let req = match tls.read_request(MAX_REQUEST_BODY) {
        Ok(Some(req)) => req,
        Ok(None) => return,
        Err(e) => {
            let mut entry = CaptureEntry::blank("connect", "CONNECT", &format!("https://{host}:{port}"), client);
            entry.error = Some(format!("HTTPS 握手失败，请先安装并信任抓包 CA 证书（{e}）"));
            push_entry(entry);
            return;
        }
    };
    let authority = req
        .headers
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case("host"))
        .map(|(_, v)| v.clone())
        .unwrap_or_else(|| {
            if port == 443 {
                host.to_string()
            } else {
                format!("{host}:{port}")
            }
        });
    let url = if req.target.starts_with("http://") || req.target.starts_with("https://") {
        req.target.clone()
    } else {
        format!("https://{authority}{}", req.target)
    };
    proxy_exchange(&mut tls, "https", &req.method, &url, &req.headers, &req.body, client);
    let _ = tls.flush();
}

fn resolve_proxy_url(target: &str, headers: &[(String, String)]) -> String {
    if target.starts_with("http://") || target.starts_with("https://") {
        return target.to_string();
    }
    let host = headers
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case("host"))
        .map(|(_, v)| v.clone())
        .unwrap_or_default();
    if host.is_empty() {
        format!("http://{target}")
    } else {
        format!("http://{host}{target}")
    }
}

fn split_host_port(target: &str) -> (String, u16) {
    // 支持 host:port 与 [::1]:port
    if let Some(rest) = target.strip_prefix('[') {
        if let Some((host, port_part)) = rest.split_once("]:") {
            return (host.to_string(), port_part.parse::<u16>().unwrap_or(443));
        }
        return (rest.trim_end_matches(']').to_string(), 443);
    }
    match target.rsplit_once(':') {
        Some((h, p)) if p.chars().all(|c| c.is_ascii_digit()) && !p.is_empty() => {
            (h.to_string(), p.parse::<u16>().unwrap_or(443))
        }
        _ => (target.to_string(), 443),
    }
}

/// 转发上游并把响应写回客户端，同时生成一条抓包记录。
fn proxy_exchange<W: Write>(
    client: &mut W,
    scheme: &'static str,
    method: &str,
    url: &str,
    req_headers: &[(String, String)],
    req_body: &[u8],
    client_addr: &str,
) {
    let started = Instant::now();
    let mut entry = CaptureEntry::blank(scheme, method, url, client_addr);
    entry.request_headers = req_headers
        .iter()
        .filter(|(k, _)| !k.eq_ignore_ascii_case("proxy-connection"))
        .cloned()
        .collect();
    let (body_preview, body_trunc) = preview_bytes(req_body, MAX_CAPTURE_BODY);
    entry.request_body = body_preview;
    entry.request_body_size = req_body.len();
    if body_trunc {
        entry.request_body.push_str("\n…（请求体过大，已截断）");
    }

    if !(url.starts_with("http://") || url.starts_with("https://")) {
        let msg = "只支持 http:// 与 https:// 地址";
        let _ = write_simple_error(client, 400, msg);
        entry.status = Some(400);
        entry.status_text = "Bad Request".to_string();
        entry.duration_ms = started.elapsed().as_millis() as u64;
        entry.error = Some(msg.to_string());
        push_entry(entry);
        return;
    }

    let agent = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(UPSTREAM_TIMEOUT_SECS))
        .redirects(0)
        .build();
    // 显式要 identity：避免 ureq 自动加 gzip 后抓包预览变成压缩二进制
    let mut request = agent.request(method, url).set("Accept-Encoding", "identity");
    for (k, v) in &entry.request_headers {
        let lower = k.to_ascii_lowercase();
        if matches!(
            lower.as_str(),
            "proxy-connection" | "connection" | "keep-alive" | "content-length" | "transfer-encoding"
                | "accept-encoding" | "proxy-authorization" | "upgrade" | "te" | "trailer"
        ) {
            continue;
        }
        request = request.set(k, v);
    }
    let no_body = req_body.is_empty() || matches!(method.to_ascii_uppercase().as_str(), "GET" | "HEAD");
    let result = if no_body {
        request.call()
    } else {
        request.send_bytes(req_body)
    };
    let (status, response) = match result {
        Ok(r) => (r.status(), r),
        Err(ureq::Error::Status(code, r)) => (code, r),
        Err(err) => {
            let msg = describe_transport(&err);
            let text = format!("Proxy error: {msg}");
            let _ = write_simple_error(client, 502, &text);
            entry.duration_ms = started.elapsed().as_millis() as u64;
            entry.status = Some(502);
            entry.status_text = "Bad Gateway".to_string();
            entry.error = Some(msg);
            push_entry(entry);
            return;
        }
    };
    let status_text = {
        let raw = response.status_text().to_string();
        if raw.is_empty() {
            reason_phrase(status).to_string()
        } else {
            raw
        }
    };
    let mut resp_headers: Vec<(String, String)> = Vec::new();
    for name in response.headers_names() {
        if matches!(
            name.to_ascii_lowercase().as_str(),
            "connection" | "keep-alive" | "transfer-encoding" | "content-length" | "te" | "trailer"
                | "proxy-authenticate" | "upgrade"
        ) {
            continue;
        }
        for value in response.all(&name) {
            resp_headers.push((name.clone(), value.to_string()));
        }
    }
    entry.status = Some(status);
    entry.status_text = status_text.clone();
    entry.response_headers = resp_headers.clone();

    // 写响应状态行与头部（Connection: close，流式回写响应体）
    let mut head = format!("HTTP/1.1 {status} {status_text}\r\n");
    for (name, value) in &resp_headers {
        head.push_str(&format!("{name}: {value}\r\n"));
    }
    head.push_str("Connection: close\r\n\r\n");
    if client.write_all(head.as_bytes()).is_err() {
        entry.duration_ms = started.elapsed().as_millis() as u64;
        push_entry(entry);
        return;
    }
    let mut reader = response.into_reader();
    let mut buf = [0u8; 16 * 1024];
    let mut captured: Vec<u8> = Vec::new();
    let mut total: usize = 0;
    loop {
        match reader.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => {
                total += n;
                if captured.len() < MAX_CAPTURE_BODY {
                    let keep = (MAX_CAPTURE_BODY - captured.len()).min(n);
                    captured.extend_from_slice(&buf[..keep]);
                    if keep < n {
                        entry.response_truncated = true;
                    }
                } else {
                    entry.response_truncated = true;
                }
                if client.write_all(&buf[..n]).is_err() {
                    break;
                }
            }
            Err(e) => {
                entry.error = Some(format!("读取上游响应失败：{e}"));
                break;
            }
        }
    }
    let _ = client.flush();
    entry.response_body = String::from_utf8_lossy(&captured).to_string();
    entry.response_body_size = total;
    entry.duration_ms = started.elapsed().as_millis() as u64;
    push_entry(entry);
}

fn reason_phrase(code: u16) -> &'static str {
    match code {
        200 => "OK",
        201 => "Created",
        202 => "Accepted",
        204 => "No Content",
        206 => "Partial Content",
        301 => "Moved Permanently",
        302 => "Found",
        303 => "See Other",
        304 => "Not Modified",
        307 => "Temporary Redirect",
        308 => "Permanent Redirect",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        408 => "Request Timeout",
        409 => "Conflict",
        413 => "Payload Too Large",
        415 => "Unsupported Media Type",
        429 => "Too Many Requests",
        500 => "Internal Server Error",
        502 => "Bad Gateway",
        503 => "Service Unavailable",
        504 => "Gateway Timeout",
        _ => "",
    }
}

fn write_simple_error<W: Write>(client: &mut W, code: u16, msg: &str) -> io::Result<()> {
    let text = format!("{code} {msg}");
    let resp = format!(
        "HTTP/1.1 {code} {}\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        reason_phrase(code),
        text.len(),
        text
    );
    client.write_all(resp.as_bytes())?;
    client.flush()
}

// ------------------------------------------------------------------ HTTP/1.1 连接读取

struct HttpReq {
    method: String,
    target: String,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
}

struct HttpConn<S> {
    stream: S,
    buf: Vec<u8>,
}

impl<S: Read + Write> Write for HttpConn<S> {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        self.stream.write(data)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.stream.flush()
    }
}

impl<S: Read + Write> HttpConn<S> {
    fn new(stream: S) -> Self {
        Self {
            stream,
            buf: Vec::new(),
        }
    }

    fn into_inner(self) -> S {
        self.stream
    }

    fn write_all(&mut self, data: &[u8]) -> io::Result<()> {
        self.stream.write_all(data)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.stream.flush()
    }

    fn fill(&mut self) -> io::Result<usize> {
        let mut tmp = [0u8; 16 * 1024];
        let n = self.stream.read(&mut tmp)?;
        if n > 0 {
            self.buf.extend_from_slice(&tmp[..n]);
        }
        Ok(n)
    }

    fn read_line(&mut self) -> io::Result<Option<Vec<u8>>> {
        loop {
            if let Some(pos) = self.buf.iter().position(|&b| b == b'\n') {
                let line: Vec<u8> = self.buf.drain(..=pos).collect();
                return Ok(Some(line));
            }
            if self.buf.len() > 128 * 1024 {
                return Err(io::Error::new(io::ErrorKind::InvalidData, "header too large"));
            }
            if self.fill()? == 0 {
                if self.buf.is_empty() {
                    return Ok(None);
                }
                let line = std::mem::take(&mut self.buf);
                return Ok(Some(line));
            }
        }
    }

    fn read_exact_n(&mut self, n: usize) -> io::Result<Vec<u8>> {
        let mut out: Vec<u8> = Vec::with_capacity(n.min(1024 * 1024));
        let take = n.min(self.buf.len());
        out.extend(self.buf.drain(..take));
        while out.len() < n {
            let want = (n - out.len()).min(64 * 1024);
            let mut tmp = vec![0u8; want];
            let got = self.stream.read(&mut tmp)?;
            if got == 0 {
                return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "unexpected eof in body"));
            }
            out.extend_from_slice(&tmp[..got]);
        }
        Ok(out)
    }

    fn read_request(&mut self, max_body: usize) -> io::Result<Option<HttpReq>> {
        let first = loop {
            match self.read_line()? {
                None => return Ok(None),
                Some(line) => {
                    let s = String::from_utf8_lossy(&line);
                    let trimmed = s.trim_end_matches(['\r', '\n']);
                    if trimmed.is_empty() {
                        continue;
                    }
                    break trimmed.to_string();
                }
            }
        };
        let mut parts = first.split_whitespace();
        let method = parts.next().unwrap_or("").to_string();
        let target = parts.next().unwrap_or("").to_string();
        if method.is_empty() || target.is_empty() {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "bad request line"));
        }
        let mut headers: Vec<(String, String)> = Vec::new();
        loop {
            let line = match self.read_line()? {
                Some(l) => l,
                None => break,
            };
            let s = String::from_utf8_lossy(&line);
            let trimmed = s.trim_end_matches(['\r', '\n']);
            if trimmed.is_empty() {
                break;
            }
            if headers.len() > 200 {
                return Err(io::Error::new(io::ErrorKind::InvalidData, "too many headers"));
            }
            if let Some((k, v)) = trimmed.split_once(':') {
                headers.push((k.trim().to_string(), v.trim().to_string()));
            }
        }
        let header = |name: &str| {
            headers
                .iter()
                .find(|(k, _)| k.eq_ignore_ascii_case(name))
                .map(|(_, v)| v.clone())
        };
        if header("expect")
            .map(|v| v.to_ascii_lowercase().contains("100-continue"))
            .unwrap_or(false)
        {
            let _ = self.stream.write_all(b"HTTP/1.1 100 Continue\r\n\r\n");
            let _ = self.stream.flush();
        }
        let mut body = Vec::new();
        let chunked = header("transfer-encoding")
            .map(|v| v.to_ascii_lowercase().contains("chunked"))
            .unwrap_or(false);
        if chunked {
            loop {
                let line = self
                    .read_line()?
                    .ok_or_else(|| io::Error::new(io::ErrorKind::UnexpectedEof, "chunked eof"))?;
                let s = String::from_utf8_lossy(&line);
                let hex = s.trim().split(';').next().unwrap_or("").trim();
                let size = usize::from_str_radix(hex, 16)
                    .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "bad chunk size"))?;
                if size == 0 {
                    // 丢弃 trailer 直到空行
                    loop {
                        match self.read_line()? {
                            None => break,
                            Some(l) => {
                                let t = String::from_utf8_lossy(&l);
                                if t.trim().is_empty() {
                                    break;
                                }
                            }
                        }
                    }
                    break;
                }
                if body.len() + size > max_body {
                    return Err(io::Error::new(io::ErrorKind::InvalidData, "request body too large"));
                }
                let chunk = self.read_exact_n(size)?;
                body.extend_from_slice(&chunk);
                let _ = self.read_line()?;
            }
        } else if let Some(cl) = header("content-length").and_then(|v| v.trim().parse::<usize>().ok()) {
            if cl > max_body {
                return Err(io::Error::new(io::ErrorKind::InvalidData, "request body too large"));
            }
            if cl > 0 {
                body = self.read_exact_n(cl)?;
            }
        }
        Ok(Some(HttpReq {
            method,
            target,
            headers,
            body,
        }))
    }
}

// ------------------------------------------------------------------ 证书（ECDSA P-256 / DER）

const OID_CN: [u8; 3] = [0x55, 0x04, 0x03];
const OID_ORG: [u8; 3] = [0x55, 0x04, 0x0a];
const OID_EC_PUBLIC_KEY: [u8; 7] = [0x2a, 0x86, 0x48, 0xce, 0x3d, 0x02, 0x01];
const OID_P256: [u8; 8] = [0x2a, 0x86, 0x48, 0xce, 0x3d, 0x03, 0x01, 0x07];
const OID_ECDSA_SHA256: [u8; 8] = [0x2a, 0x86, 0x48, 0xce, 0x3d, 0x04, 0x03, 0x02];
const OID_BASIC_CONSTRAINTS: [u8; 3] = [0x55, 0x1d, 0x13];
const OID_KEY_USAGE: [u8; 3] = [0x55, 0x1d, 0x0f];
const OID_EXT_KEY_USAGE: [u8; 3] = [0x55, 0x1d, 0x25];
const OID_SERVER_ALT_NAME: [u8; 3] = [0x55, 0x1d, 0x11];
const OID_SUBJECT_KEY_ID: [u8; 3] = [0x55, 0x1d, 0x0e];
const OID_AUTHORITY_KEY_ID: [u8; 3] = [0x55, 0x1d, 0x23];
const OID_SERVER_AUTH: [u8; 8] = [0x2b, 0x06, 0x01, 0x05, 0x05, 0x07, 0x03, 0x01];

fn der_tlv(tag: u8, content: &[u8]) -> Vec<u8> {
    let mut out = vec![tag];
    let len = content.len();
    if len < 0x80 {
        out.push(len as u8);
    } else {
        let bytes = len.to_be_bytes();
        let first = bytes.iter().position(|&b| b != 0).unwrap_or(bytes.len() - 1);
        out.push(0x80 | (bytes.len() - first) as u8);
        out.extend_from_slice(&bytes[first..]);
    }
    out.extend_from_slice(content);
    out
}

fn der_seq(parts: &[Vec<u8>]) -> Vec<u8> {
    let mut content = Vec::new();
    for p in parts {
        content.extend_from_slice(p);
    }
    der_tlv(0x30, &content)
}

fn der_set(parts: &[Vec<u8>]) -> Vec<u8> {
    let mut content = Vec::new();
    for p in parts {
        content.extend_from_slice(p);
    }
    der_tlv(0x31, &content)
}

fn der_oid(bytes: &[u8]) -> Vec<u8> {
    der_tlv(0x06, bytes)
}

fn der_boolean(v: bool) -> Vec<u8> {
    der_tlv(0x01, &[if v { 0xff } else { 0x00 }])
}

fn der_octet_string(bytes: &[u8]) -> Vec<u8> {
    der_tlv(0x04, bytes)
}

fn der_bit_string(bytes: &[u8], unused: u8) -> Vec<u8> {
    let mut content = Vec::with_capacity(bytes.len() + 1);
    content.push(unused);
    content.extend_from_slice(bytes);
    der_tlv(0x03, &content)
}

fn der_integer_raw(bytes: &[u8]) -> Vec<u8> {
    der_tlv(0x02, bytes)
}

fn der_integer_positive(bytes: &[u8]) -> Vec<u8> {
    let mut content: Vec<u8> = Vec::with_capacity(bytes.len() + 1);
    let mut i = 0;
    while i + 1 < bytes.len() && bytes[i] == 0 {
        i += 1;
    }
    let trimmed = &bytes[i..];
    if trimmed[0] & 0x80 != 0 {
        content.push(0);
    }
    content.extend_from_slice(trimmed);
    der_tlv(0x02, &content)
}

fn der_name(cn: &str, org: Option<&str>) -> Vec<u8> {
    let mut rdns: Vec<Vec<u8>> = Vec::new();
    if let Some(o) = org {
        rdns.push(der_set(&[der_seq(&[
            der_oid(&OID_ORG),
            der_tlv(0x0c, o.as_bytes()),
        ])]));
    }
    rdns.push(der_set(&[der_seq(&[
        der_oid(&OID_CN),
        der_tlv(0x0c, cn.as_bytes()),
    ])]));
    der_seq(&rdns)
}

fn der_alg_ecdsa_sha256() -> Vec<u8> {
    der_seq(&[der_oid(&OID_ECDSA_SHA256)])
}

fn der_spki(point: &[u8]) -> Vec<u8> {
    der_seq(&[
        der_seq(&[der_oid(&OID_EC_PUBLIC_KEY), der_oid(&OID_P256)]),
        der_bit_string(point, 0),
    ])
}

fn der_ext(oid: &[u8], critical: bool, value_der: Vec<u8>) -> Vec<u8> {
    let mut parts = vec![der_oid(oid)];
    if critical {
        parts.push(der_boolean(true));
    }
    parts.push(der_octet_string(&value_der));
    der_seq(&parts)
}

fn der_san(host: &str) -> Vec<u8> {
    if let Ok(ip) = host.parse::<IpAddr>() {
        let bytes = match ip {
            IpAddr::V4(v4) => v4.octets().to_vec(),
            IpAddr::V6(v6) => v6.octets().to_vec(),
        };
        der_seq(&[der_tlv(0x87, &bytes)])
    } else {
        der_seq(&[der_tlv(0x82, host.as_bytes())])
    }
}

#[allow(clippy::too_many_arguments)]
fn der_tbs(
    serial: &[u8],
    alg: &[u8],
    issuer: &[u8],
    subject: &[u8],
    not_before: &str,
    not_after: &str,
    point: &[u8],
    exts: &[u8],
) -> Vec<u8> {
    der_seq(&[
        der_tlv(0xa0, &der_integer_raw(&[2])), // version v3
        der_integer_positive(serial),
        alg.to_vec(),
        issuer.to_vec(),
        der_seq(&[
            der_tlv(0x17, not_before.as_bytes()),
            der_tlv(0x17, not_after.as_bytes()),
        ]),
        subject.to_vec(),
        der_spki(point),
        der_tlv(0xa3, exts),
    ])
}

fn random_serial(rng: &SystemRandom) -> Result<Vec<u8>, String> {
    let mut buf = [0u8; 16];
    rng.fill(&mut buf).map_err(|_| "随机数生成失败".to_string())?;
    buf[0] &= 0x7f;
    if buf[0] == 0 {
        buf[0] = 1;
    }
    Ok(buf.to_vec())
}

struct Ca {
    cert_der: Vec<u8>,
    name_der: Vec<u8>,
    ski: Vec<u8>,
    key_pair: EcdsaKeyPair,
    pkcs8: Vec<u8>,
}

impl Ca {
    fn generate() -> Result<Self, String> {
        let rng = SystemRandom::new();
        let pkcs8 = EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, &rng)
            .map_err(|e| e.to_string())?;
        let pkcs8_bytes = pkcs8.as_ref().to_vec();
        let key_pair = EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, &pkcs8_bytes, &rng)
            .map_err(|e| e.to_string())?;
        let point = key_pair.public_key().as_ref().to_vec();
        let ski = ring::digest::digest(&ring::digest::SHA1_FOR_LEGACY_USE_ONLY, &point)
            .as_ref()
            .to_vec();
        let name_der = der_name("DBMind Capture CA", Some("DBMind"));
        let serial = random_serial(&rng)?;
        let now = chrono::Utc::now();
        let not_before = (now - chrono::Duration::days(1))
            .format("%y%m%d%H%M%SZ")
            .to_string();
        let not_after = (now + chrono::Duration::days(3650))
            .format("%y%m%d%H%M%SZ")
            .to_string();
        let alg = der_alg_ecdsa_sha256();
        let exts = der_seq(&[
            der_ext(&OID_BASIC_CONSTRAINTS, true, der_seq(&[der_boolean(true)])),
            der_ext(&OID_KEY_USAGE, true, der_bit_string(&[0x06], 1)),
            der_ext(&OID_SUBJECT_KEY_ID, false, der_octet_string(&ski)),
        ]);
        let tbs = der_tbs(
            &serial,
            &alg,
            &name_der,
            &name_der,
            &not_before,
            &not_after,
            &point,
            &exts,
        );
        let sig = key_pair.sign(&rng, &tbs).map_err(|e| e.to_string())?;
        let cert_der = der_seq(&[tbs, alg, der_bit_string(sig.as_ref(), 0)]);
        Ok(Self {
            cert_der,
            name_der,
            ski,
            key_pair,
            pkcs8: pkcs8_bytes,
        })
    }

    /// 从磁盘加载持久化的 CA；证书与私钥不匹配或文件损坏时返回 None（由调用方重新生成）
    fn load_from_dir(dir: &Path) -> Option<Self> {
        let cert_der = fs::read(dir.join(CA_CERT_FILE)).ok()?;
        let pkcs8 = fs::read(dir.join(CA_KEY_FILE)).ok()?;
        let rng = SystemRandom::new();
        let key_pair = EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, &pkcs8, &rng).ok()?;
        let point = key_pair.public_key().as_ref().to_vec();
        // 证书 SPKI 里包含公钥点；找不到说明证书与私钥不是同一对
        if cert_der.first() != Some(&0x30)
            || !cert_der.windows(point.len()).any(|w| w == point.as_slice())
        {
            return None;
        }
        let ski = ring::digest::digest(&ring::digest::SHA1_FOR_LEGACY_USE_ONLY, &point)
            .as_ref()
            .to_vec();
        let name_der = der_name("DBMind Capture CA", Some("DBMind"));
        Some(Self {
            cert_der,
            name_der,
            ski,
            key_pair,
            pkcs8,
        })
    }

    fn persist_to_dir(&self, dir: &Path) -> io::Result<()> {
        fs::create_dir_all(dir)?;
        fs::write(dir.join(CA_CERT_FILE), &self.cert_der)?;
        fs::write(dir.join(CA_KEY_FILE), &self.pkcs8)?;
        Ok(())
    }

    fn sign_leaf(&self, host: &str) -> Result<(Vec<u8>, Vec<u8>), String> {
        let rng = SystemRandom::new();
        let pkcs8 = EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, &rng)
            .map_err(|e| e.to_string())?;
        let pkcs8_bytes = pkcs8.as_ref().to_vec();
        let leaf_key = EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, &pkcs8_bytes, &rng)
            .map_err(|e| e.to_string())?;
        let point = leaf_key.public_key().as_ref().to_vec();
        let serial = random_serial(&rng)?;
        let now = chrono::Utc::now();
        let not_before = (now - chrono::Duration::days(1))
            .format("%y%m%d%H%M%SZ")
            .to_string();
        let not_after = (now + chrono::Duration::days(365))
            .format("%y%m%d%H%M%SZ")
            .to_string();
        let subject = der_name(host, None);
        let alg = der_alg_ecdsa_sha256();
        let aki = der_seq(&[der_tlv(0x80, &self.ski)]);
        let exts = der_seq(&[
            der_ext(&OID_BASIC_CONSTRAINTS, true, der_seq(&[])),
            der_ext(&OID_KEY_USAGE, true, der_bit_string(&[0x80], 7)),
            der_ext(
                &OID_EXT_KEY_USAGE,
                false,
                der_seq(&[der_oid(&OID_SERVER_AUTH)]),
            ),
            der_ext(&OID_SERVER_ALT_NAME, false, der_san(host)),
            der_ext(&OID_AUTHORITY_KEY_ID, false, aki),
        ]);
        let tbs = der_tbs(
            &serial,
            &alg,
            &self.name_der,
            &subject,
            &not_before,
            &not_after,
            &point,
            &exts,
        );
        let sig = self.key_pair.sign(&rng, &tbs).map_err(|e| e.to_string())?;
        let cert = der_seq(&[tbs, alg, der_bit_string(sig.as_ref(), 0)]);
        Ok((cert, pkcs8_bytes))
    }
}

const CA_CERT_FILE: &str = "ca.cer";
const CA_KEY_FILE: &str = "ca.key";

/// CA 落盘目录：让「安装一次，重启后继续有效」，避免每次启动都生成新 CA 导致已安装的证书失效
fn ca_store_dir() -> PathBuf {
    dbmind_core::paths::home_dir().join("capture-ca")
}

fn ca() -> Result<Arc<Ca>, String> {
    static CA: OnceLock<Result<Arc<Ca>, String>> = OnceLock::new();
    CA.get_or_init(|| {
        let dir = ca_store_dir();
        if let Some(saved) = Ca::load_from_dir(&dir) {
            return Ok(Arc::new(saved));
        }
        let generated = Ca::generate()?;
        if let Err(e) = generated.persist_to_dir(&dir) {
            eprintln!("保存抓包 CA 证书失败（本次将使用临时 CA）：{e}");
        }
        Ok(Arc::new(generated))
    })
    .clone()
}

fn pem_encode(der: &[u8]) -> String {
    let b64 = base64::engine::general_purpose::STANDARD.encode(der);
    let mut out = String::from("-----BEGIN CERTIFICATE-----\n");
    for chunk in b64.as_bytes().chunks(64) {
        out.push_str(std::str::from_utf8(chunk).unwrap_or(""));
        out.push('\n');
    }
    out.push_str("-----END CERTIFICATE-----\n");
    out
}

fn build_server_config(cert_der: Vec<u8>, key_pkcs8: Vec<u8>) -> Result<Arc<ServerConfig>, String> {
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let mut cfg = ServerConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(|e| format!("TLS 协议配置失败：{e}"))?
        .with_no_client_auth()
        .with_single_cert(
            vec![CertificateDer::from(cert_der)],
            PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(key_pkcs8)),
        )
        .map_err(|e| format!("TLS 证书加载失败：{e}"))?;
    cfg.alpn_protocols = vec![b"http/1.1".to_vec()];
    Ok(Arc::new(cfg))
}

fn leaf_config(host: &str) -> Result<Arc<ServerConfig>, String> {
    static CACHE: OnceLock<Mutex<HashMap<String, Arc<ServerConfig>>>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    let key = host.to_ascii_lowercase();
    {
        let map = cache.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(cfg) = map.get(&key) {
            return Ok(cfg.clone());
        }
    }
    let authority = ca()?;
    let (cert, key_der) = authority.sign_leaf(&key)?;
    let cfg = build_server_config(cert, key_der)?;
    let mut map = cache.lock().unwrap_or_else(|e| e.into_inner());
    map.insert(key, cfg.clone());
    Ok(cfg)
}

// ------------------------------------------------------------------ 接口

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct StartReq {
    #[serde(default)]
    port: Option<u16>,
}

async fn capture_start(Json(req): Json<StartReq>) -> XResult<Json<Value>> {
    let port = req.port.unwrap_or(DEFAULT_CAPTURE_PORT);
    if port == 0 {
        return Err(XError::bad_request("端口需在 1-65535 之间"));
    }
    {
        let st = lock_state();
        if st.running {
            return Err(XError::bad_request(format!(
                "抓包代理已在运行（127.0.0.1:{}），请先停止",
                st.port
            )));
        }
    }
    // 预热 CA，避免首个 HTTPS 请求时才发现证书生成失败
    ca().map_err(XError::internal)?;
    let listener = TcpListener::bind(("127.0.0.1", port))
        .map_err(|e| XError::bad_request(format!("端口 {port} 绑定失败：{e}")))?;
    listener
        .set_nonblocking(true)
        .map_err(|e| XError::internal(format!("监听端口失败：{e}")))?;
    let stop = Arc::new(AtomicBool::new(false));
    let stop_for_thread = stop.clone();
    let handle = thread::spawn(move || accept_loop(listener, stop_for_thread));
    {
        let mut st = lock_state();
        st.running = true;
        st.port = port;
        st.entries.clear();
        st.stop = stop;
        st.accept_thread = Some(handle);
    }
    Ok(Json(json!({ "ok": true, "running": true, "port": port })))
}

async fn capture_stop() -> XResult<Json<Value>> {
    let (stop, handle, port) = {
        let mut st = lock_state();
        if !st.running {
            return Ok(Json(json!({ "ok": true, "running": false, "port": st.port })));
        }
        st.running = false;
        (
            st.stop.clone(),
            st.accept_thread.take(),
            st.port,
        )
    };
    stop.store(true, Ordering::Relaxed);
    if let Some(handle) = handle {
        let _ = tokio::task::spawn_blocking(move || {
            let _ = handle.join();
        })
        .await;
    }
    Ok(Json(json!({ "ok": true, "running": false, "port": port })))
}

#[derive(Deserialize)]
struct ListQuery {
    #[serde(default)]
    since: u64,
}

async fn capture_list(Query(q): Query<ListQuery>) -> XResult<Json<Value>> {
    let st = lock_state();
    let entries: Vec<Value> = st
        .entries
        .iter()
        .filter(|e| e.id > q.since)
        .map(|e| e.to_json())
        .collect();
    Ok(Json(json!({
        "ok": true,
        "running": st.running,
        "port": st.port,
        "count": st.entries.len(),
        "entries": entries,
    })))
}

async fn capture_clear() -> XResult<Json<Value>> {
    let mut st = lock_state();
    st.entries.clear();
    Ok(Json(json!({ "ok": true })))
}

async fn capture_ca() -> AxumResponse {
    let pem = match ca() {
        Ok(authority) => pem_encode(&authority.cert_der),
        Err(e) => format!("生成 CA 证书失败：{e}"),
    };
    (
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, "application/x-pem-file; charset=utf-8"),
            (
                header::CONTENT_DISPOSITION,
                "attachment; filename=\"dbmind-capture-ca.pem\"",
            ),
        ],
        pem,
    )
        .into_response()
}

/// 弹出系统证书安装向导，把抓包 CA 安装到当前用户的信任区
async fn capture_ca_install() -> XResult<Json<Value>> {
    let authority = ca().map_err(XError::internal)?;
    let cert_path = std::env::temp_dir().join("dbmind-capture-ca.cer");
    fs::write(&cert_path, &authority.cert_der)
        .map_err(|e| XError::internal(format!("写入临时证书失败：{e}")))?;
    let mut cmd = ca_install_command(&cert_path).map_err(XError::internal)?;
    cmd.spawn()
        .map_err(|e| XError::internal(format!("无法启动系统证书安装程序：{e}")))?;
    Ok(Json(json!({ "ok": true, "platform": std::env::consts::OS })))
}

fn ca_install_command(cert_path: &Path) -> Result<Command, String> {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        let mut cmd = Command::new("rundll32.exe");
        // CryptExtAddCER 由 cryptext.dll 提供，弹出系统「证书导入向导」（默认存储可自动选到受信任的根证书颁发机构）
        cmd.arg("cryptext.dll,CryptExtAddCER")
            .arg(cert_path)
            .creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        Ok(cmd)
    }
    #[cfg(target_os = "macos")]
    {
        let login_keychain = dbmind_core::paths::user_home()
            .join("Library")
            .join("Keychains")
            .join("login.keychain-db");
        let mut cmd = Command::new("security");
        cmd.arg("add-trusted-cert")
            .arg("-r")
            .arg("trustRoot")
            .arg("-k")
            .arg(login_keychain)
            .arg(cert_path);
        Ok(cmd)
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let escaped = cert_path.to_string_lossy().replace('\'', "'\\''");
        let mut cmd = Command::new("pkexec");
        cmd.arg("sh")
            .arg("-c")
            .arg(format!(
                "cp '{escaped}' /usr/local/share/ca-certificates/dbmind-capture-ca.crt && update-ca-certificates"
            ));
        Ok(cmd)
    }
    #[cfg(not(any(unix, target_os = "windows")))]
    {
        let _ = cert_path;
        Err("当前系统不支持自动安装证书".to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn host_port_split() {
        assert_eq!(split_host_port("example.com:8443"), ("example.com".into(), 8443));
        assert_eq!(split_host_port("example.com"), ("example.com".into(), 443));
        assert_eq!(split_host_port("[::1]:9000"), ("::1".into(), 9000));
    }

    #[test]
    fn der_length_encoding() {
        assert_eq!(der_tlv(0x04, b"abc")[..2], [0x04, 3]);
        let long = der_tlv(0x04, &[0u8; 200]);
        assert_eq!(long[..3], [0x04, 0x81, 0xc8]);
    }

    #[test]
    fn ca_and_leaf_certificates_build() {
        let authority = Ca::generate().expect("generate CA");
        let (leaf, key) = authority.sign_leaf("example.com").expect("sign leaf");
        assert!(leaf.starts_with(&[0x30]));
        assert!(key.len() > 32);
        assert!(pem_encode(&authority.cert_der).starts_with("-----BEGIN CERTIFICATE-----"));
        let cfg = build_server_config(leaf.clone(), key.clone());
        assert!(cfg.is_ok());
        // IP 主机名走 iPAddress SAN
        let (ip_leaf, _) = authority.sign_leaf("127.0.0.1").expect("sign ip leaf");
        assert!(ip_leaf.starts_with(&[0x30]));
    }

    #[test]
    fn install_command_opens_system_certificate_ui() {
        let path = Path::new("dbmind-capture-ca.cer");
        let cmd = ca_install_command(path).expect("install command");
        #[cfg(target_os = "windows")]
        {
            assert_eq!(cmd.get_program().to_string_lossy().to_ascii_lowercase(), "rundll32.exe");
            let args: Vec<String> = cmd
                .get_args()
                .map(|a| a.to_string_lossy().to_string())
                .collect();
            assert_eq!(args[0], "cryptext.dll,CryptExtAddCER");
            assert_eq!(args[1], "dbmind-capture-ca.cer");
        }
        #[cfg(target_os = "macos")]
        {
            assert_eq!(cmd.get_program(), "security");
        }
        #[cfg(all(unix, not(target_os = "macos")))]
        {
            assert_eq!(cmd.get_program(), "pkexec");
        }
        #[cfg(not(any(unix, target_os = "windows")))]
        {
            let _ = cmd;
        }
    }

    #[test]
    fn persisted_ca_reloads_same_certificate() {
        let authority = Ca::generate().expect("generate CA");
        let tag = chrono::Utc::now().timestamp_nanos_opt().unwrap_or_default();
        let dir = std::env::temp_dir().join(format!("dbmind-ca-test-{}-{tag}", std::process::id()));
        authority.persist_to_dir(&dir).expect("persist CA");
        let loaded = Ca::load_from_dir(&dir).expect("reload CA");
        assert_eq!(loaded.cert_der, authority.cert_der);
        // 重新加载的 CA 仍能为新主机签发叶子证书
        let (leaf, _key) = loaded.sign_leaf("example.org").expect("sign leaf");
        assert!(leaf.starts_with(&[0x30]));
        let _ = fs::remove_dir_all(&dir);
    }
}
