//! 接口测试（Postman / ApiPost 风格）的 HTTP 代理与压测端点。
//!
//! 浏览器里直接 `fetch` 任意地址会撞 CORS，所以真正的请求由壳层代为发出；
//! 压测也放在后端线程里跑 —— 浏览器对同一源有 ~6 个 HTTP/1.1 连接上限，
//! 前端并发发本地请求会被浏览器排队，测出来的并发与耗时都不准。
//!
//! 约定：
//! - `/api/apitest/send`：单次请求。上游 4xx/5xx 也属于「拿到了响应」，照样回
//!   `ok: true` + 状态码 + 响应体；只有连不上 / 超时这类传输层失败才是 `ok: false`。
//!   响应体最多回传 2 MB，超出截断并标 `truncated: true`。
//! - `/api/apitest/load/start|status/{id}|stop/{id}`：后台压测任务。压测只取状态码、
//!   不下载响应体（避免大响应把「测接口」变成「测带宽」），统计指标由前端轮询拉取。
//! - 不读系统代理（内网 / 本机接口直连才符合预期）。

use std::collections::{BTreeMap, HashMap};
use std::io::Read;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;
use std::time::{Duration, Instant};

use base64::Engine as _;
use axum::extract::{DefaultBodyLimit, Path};
use axum::http::StatusCode;
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{json, Value};

use crate::api::error::{XError, XResult};
use crate::AppState;

/// 单次响应最多回传的字节数（预览用，够看 JSON / 文本，又不至于拖垮界面）。
const MAX_RESPONSE_BYTES: usize = 2 * 1024 * 1024;
const DEFAULT_TIMEOUT_MS: u64 = 30_000;
const MAX_TIMEOUT_MS: u64 = 300_000;
const MAX_CONCURRENCY: usize = 100;
const MAX_TOTAL: usize = 100_000;
const MAX_DURATION_MS: u64 = 600_000;
const MAX_ERROR_SAMPLES: usize = 10;
const MAX_ASSERT_BODY: usize = 256 * 1024;
const MAX_TARGET_RPS: u64 = 100_000;
/// 单次请求 / 压测载荷上限：文件上传的 multipart 以 base64 随 JSON 传入，需放大默认 2 MB 的限制
const MAX_SEND_BODY_BYTES: usize = 64 * 1024 * 1024;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/apitest/send", post(send))
        .route("/api/apitest/load/start", post(load_start))
        .route("/api/apitest/load/status/{id}", get(load_status))
        .route("/api/apitest/load/stop/{id}", post(load_stop))
        .layer(DefaultBodyLimit::max(MAX_SEND_BODY_BYTES))
        .merge(crate::api::apitest_capture::routes())
}

fn default_true() -> bool {
    true
}

fn default_method() -> String {
    "GET".to_string()
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct HeaderItem {
    #[serde(default)]
    key: String,
    #[serde(default)]
    value: String,
    #[serde(default = "default_true")]
    enabled: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SendReq {
    #[serde(default = "default_method")]
    method: String,
    #[serde(default)]
    url: String,
    #[serde(default)]
    headers: Vec<HeaderItem>,
    #[serde(default)]
    body: Option<String>,
    #[serde(default)]
    body_base64: Option<String>,
    #[serde(default)]
    timeout_ms: Option<u64>,
    #[serde(default = "default_true")]
    follow_redirects: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct LoadReq {
    #[serde(default = "default_method")]
    method: String,
    #[serde(default)]
    url: String,
    #[serde(default)]
    headers: Vec<HeaderItem>,
    #[serde(default)]
    body: Option<String>,
    #[serde(default)]
    body_base64: Option<String>,
    #[serde(default)]
    timeout_ms: Option<u64>,
    #[serde(default = "default_true")]
    follow_redirects: bool,
    #[serde(default)]
    concurrency: Option<usize>,
    #[serde(default)]
    total: Option<usize>,
    #[serde(default)]
    duration_ms: Option<u64>,
    #[serde(default)]
    ramp_ms: Option<u64>,
    #[serde(default)]
    target_rps: Option<u64>,
    #[serde(default)]
    expect_status: Option<String>,
    #[serde(default)]
    expect_body: Option<String>,
}

/// 状态码断言：`200` 精确匹配，`2xx` 按百位段匹配。
#[derive(Clone, Debug)]
enum StatusExpect {
    Exact(u16),
    Range(u8),
}

impl StatusExpect {
    fn matches(&self, code: u16) -> bool {
        match self {
            StatusExpect::Exact(c) => *c == code,
            StatusExpect::Range(d) => (code / 100) as u8 == *d,
        }
    }
}

fn parse_status_expect(raw: &str) -> Result<Vec<StatusExpect>, String> {
    let text = raw.trim();
    if text.is_empty() {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    for token in text.split(|c: char| c == ',' || c == ';' || c.is_whitespace()) {
        let t = token.trim();
        if t.is_empty() {
            continue;
        }
        if t.len() == 3 && (t.ends_with("xx") || t.ends_with("XX")) {
            let first = t.as_bytes()[0];
            if (b'1'..=b'5').contains(&first) {
                out.push(StatusExpect::Range(first - b'0'));
                continue;
            }
            return Err(format!("状态码断言不合法：{t}（示例：2xx、200、200,201）"));
        }
        if t.len() == 3 && t.bytes().all(|b| b.is_ascii_digit()) {
            let code: u16 = t
                .parse()
                .map_err(|_| format!("状态码断言不合法：{t}"))?;
            if (100..=599).contains(&code) {
                out.push(StatusExpect::Exact(code));
                continue;
            }
        }
        return Err(format!("状态码断言不合法：{t}（示例：2xx、200、200,201）"));
    }
    if out.is_empty() {
        return Ok(Vec::new());
    }
    Ok(out)
}

struct SecBucket {
    count: usize,
    total_ms: u64,
}

impl Default for SecBucket {
    fn default() -> Self {
        Self {
            count: 0,
            total_ms: 0,
        }
    }
}

fn normalize_method(raw: &str) -> Result<String, String> {
    let method = raw.trim().to_ascii_uppercase();
    if method.is_empty() {
        return Ok("GET".to_string());
    }
    if !method
        .bytes()
        .all(|b| b.is_ascii_uppercase() || b == b'-')
    {
        return Err(format!("请求方法不合法：{raw}"));
    }
    Ok(method)
}

fn normalize_url(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("请求 URL 不能为空".to_string());
    }
    let url = if trimmed.contains("://") {
        trimmed.to_string()
    } else {
        format!("http://{trimmed}")
    };
    if !(url.starts_with("http://") || url.starts_with("https://")) {
        return Err("只支持 http:// 和 https:// 地址".to_string());
    }
    if url.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err("URL 不能包含空白或控制字符".to_string());
    }
    let rest = url.split_once("://").map(|(_, r)| r).unwrap_or("");
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    if authority.is_empty() {
        return Err("URL 缺少主机名".to_string());
    }
    Ok(url)
}

fn valid_header_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&b))
}

fn collect_headers(items: &[HeaderItem]) -> Result<Vec<(String, String)>, String> {
    let mut headers: Vec<(String, String)> = Vec::new();
    for item in items {
        if !item.enabled {
            continue;
        }
        let key = item.key.trim();
        if key.is_empty() {
            continue;
        }
        if !valid_header_name(key) {
            return Err(format!("请求头名称不合法：{key}"));
        }
        if item.value.contains(['\r', '\n']) {
            return Err(format!("请求头 {key} 的值包含换行"));
        }
        headers.push((key.to_string(), item.value.clone()));
    }
    Ok(headers)
}

fn clamp_timeout(raw: Option<u64>) -> u64 {
    raw.unwrap_or(DEFAULT_TIMEOUT_MS).clamp(100, MAX_TIMEOUT_MS)
}

/// 请求体优先用 base64（支持文件上传的二进制 multipart），否则按 UTF-8 文本处理
fn decode_body(body: Option<String>, body_base64: Option<String>) -> Result<Vec<u8>, String> {
    if let Some(encoded) = body_base64 {
        let encoded = encoded.trim();
        if !encoded.is_empty() {
            return base64::engine::general_purpose::STANDARD
                .decode(encoded)
                .map_err(|_| "请求体 base64 解码失败".to_string());
        }
    }
    Ok(body.unwrap_or_default().into_bytes())
}

pub(crate) fn describe_transport(err: &ureq::Error) -> String {
    match err {
        ureq::Error::Status(code, _) => format!("HTTP {code}"),
        ureq::Error::Transport(transport) => {
            let text = transport.to_string();
            // ureq 的 Display 会把完整 URL 拼在前面，只留原因本身更易读
            match text.split_once(": ") {
                Some((head, tail)) if head.starts_with("http://") || head.starts_with("https://") => {
                    tail.to_string()
                }
                _ => text,
            }
        }
    }
}

// ------------------------------------------------------------------ 单次请求

fn send_blocking(
    method: &str,
    url: &str,
    headers: &[(String, String)],
    body: &[u8],
    timeout_ms: u64,
    follow_redirects: bool,
) -> Value {
    let started = Instant::now();
    let agent = ureq::AgentBuilder::new()
        .timeout(Duration::from_millis(timeout_ms))
        .redirects(if follow_redirects { 5 } else { 0 })
        .build();
    let mut request = agent.request(method, url);
    for (key, value) in headers {
        request = request.set(key, value);
    }
    // GET/HEAD 不带请求体；其余方法在 body 非空时按原始字节发出（不擅自改 Content-Type）。
    let no_body = body.is_empty() || matches!(method, "GET" | "HEAD");
    let result = if no_body {
        request.call()
    } else {
        request.send_bytes(body)
    };
    match result {
        Ok(response) => collect_response(response, started),
        // ureq 对 >=400 返回 Err(Status)，但响应本身是完整的测试结果
        Err(ureq::Error::Status(_, response)) => collect_response(response, started),
        Err(err) => json!({
            "ok": false,
            "status": 0,
            "statusText": "",
            "timeMs": started.elapsed().as_millis() as u64,
            "size": 0,
            "truncated": false,
            "contentType": "",
            "headers": [],
            "body": "",
            "error": describe_transport(&err),
        }),
    }
}

/// 响应内容是否属于二进制（图片 / 音视频 / PDF / 压缩包等）—— 这类响应不做 UTF-8 解码，
/// 而是把原始字节 base64 回传给前端做预览或下载，避免中文乱码。
fn is_binary_content_type(content_type: &str) -> bool {
    let ct = content_type.to_ascii_lowercase();
    let mime = ct.split(';').next().unwrap_or("").trim().to_string();
    mime.starts_with("image/")
        || mime.starts_with("audio/")
        || mime.starts_with("video/")
        || mime.starts_with("font/")
        || matches!(
            mime.as_str(),
            "application/pdf"
                | "application/octet-stream"
                | "application/zip"
                | "application/gzip"
                | "application/x-tar"
                | "application/wasm"
                | "application/msword"
                | "application/vnd.ms-excel"
                | "application/vnd.ms-powerpoint"
        )
        || mime.starts_with("application/vnd.openxmlformats-")
        || (mime.starts_with("application/")
            && (mime.ends_with("+zip") || mime.ends_with("+protobuf") || mime.ends_with("+msgpack")))
}

fn collect_response(response: ureq::Response, started: Instant) -> Value {
    let status = response.status();
    let status_text = response.status_text().to_string();
    let content_type = response.header("content-type").unwrap_or("").to_string();
    let mut headers: Vec<Value> = Vec::new();
    // 同名头（Set-Cookie 等）会出现多次：headers_names() 可能重复列出同一个名字，
    // 用 all(name) 展开前先按小写名去重，否则 Set-Cookie 这种会被整组重复一遍。
    let mut seen_names: std::collections::HashSet<String> = std::collections::HashSet::new();
    for name in response.headers_names() {
        if !seen_names.insert(name.to_ascii_lowercase()) {
            continue;
        }
        for value in response.all(&name) {
            headers.push(json!({ "name": name, "value": value }));
        }
    }

    let mut reader = response.into_reader();
    let mut buf = vec![0u8; 64 * 1024];
    let mut bytes: Vec<u8> = Vec::new();
    let mut truncated = false;
    loop {
        match reader.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => {
                if bytes.len() + n > MAX_RESPONSE_BYTES {
                    let keep = MAX_RESPONSE_BYTES.saturating_sub(bytes.len());
                    bytes.extend_from_slice(&buf[..keep]);
                    truncated = true;
                    break;
                }
                bytes.extend_from_slice(&buf[..n]);
            }
            Err(err) => {
                if bytes.is_empty() {
                    return json!({
                        "ok": false,
                        "status": 0,
                        "statusText": "",
                        "timeMs": started.elapsed().as_millis() as u64,
                        "size": 0,
                        "truncated": false,
                        "contentType": content_type,
                        "headers": headers,
                        "body": "",
                        "error": format!("读取响应失败：{err}"),
                    });
                }
                break;
            }
        }
    }

    let binary = is_binary_content_type(&content_type);
    let body = if binary {
        String::new()
    } else {
        String::from_utf8_lossy(&bytes).to_string()
    };
    let mut value = json!({
        "ok": true,
        "status": status,
        "statusText": status_text,
        "timeMs": started.elapsed().as_millis() as u64,
        "size": bytes.len(),
        "truncated": truncated,
        "contentType": content_type,
        "headers": headers,
        "body": body,
        "binary": binary,
    });
    if binary {
        value["bodyBase64"] = json!(base64::engine::general_purpose::STANDARD.encode(&bytes));
    }
    value
}


async fn send(Json(req): Json<SendReq>) -> XResult<Json<Value>> {
    let method = normalize_method(&req.method).map_err(XError::bad_request)?;
    let url = normalize_url(&req.url).map_err(XError::bad_request)?;
    let timeout_ms = clamp_timeout(req.timeout_ms);
    let headers = collect_headers(&req.headers).map_err(XError::bad_request)?;
    let body = decode_body(req.body, req.body_base64).map_err(XError::bad_request)?;
    let follow = req.follow_redirects;

    let result = tokio::task::spawn_blocking(move || {
        send_blocking(&method, &url, &headers, &body, timeout_ms, follow)
    })
    .await
    .map_err(|e| XError::internal(format!("工作线程异常：{e}")))?;

    Ok(Json(result))
}

// ------------------------------------------------------------------ 压测任务

struct LoadJob {
    method: String,
    url: String,
    headers: Vec<(String, String)>,
    body: Arc<Vec<u8>>,
    timeout_ms: u64,
    follow_redirects: bool,
    concurrency: usize,
    total: Option<usize>,
    duration_ms: Option<u64>,
    ramp_ms: u64,
    target_rps: u64,
    expect_status: Vec<StatusExpect>,
    expect_status_text: String,
    expect_body: String,
    stop: Arc<AtomicBool>,
    started: Instant,
    ended: Option<Instant>,
    running: bool,
    times: Vec<u64>,
    success: usize,
    failed: usize,
    assert_failed: usize,
    total_bytes: u64,
    statuses: BTreeMap<String, usize>,
    sec_buckets: Vec<SecBucket>,
    errors: Vec<Value>,
}

type JobHandle = Arc<Mutex<LoadJob>>;

fn jobs() -> &'static Mutex<HashMap<String, JobHandle>> {
    static JOBS: OnceLock<Mutex<HashMap<String, JobHandle>>> = OnceLock::new();
    JOBS.get_or_init(|| Mutex::new(HashMap::new()))
}

fn lock_job(job: &JobHandle) -> std::sync::MutexGuard<'_, LoadJob> {
    match job.lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    }
}

enum LoadOutcome {
    Response {
        code: u16,
        body: Option<Vec<u8>>,
        bytes: u64,
    },
    Error(String),
}

fn load_send_once(
    agent: &ureq::Agent,
    method: &str,
    url: &str,
    headers: &[(String, String)],
    body: &[u8],
    need_body: bool,
) -> LoadOutcome {
    let mut request = agent.request(method, url);
    for (key, value) in headers {
        request = request.set(key, value);
    }
    let no_body = body.is_empty() || matches!(method, "GET" | "HEAD");
    let result = if no_body {
        request.call()
    } else {
        request.send_bytes(body)
    };
    let (code, response) = match result {
        Ok(response) => (response.status(), response),
        Err(ureq::Error::Status(code, response)) => (code, response),
        Err(err) => return LoadOutcome::Error(describe_transport(&err)),
    };
    let mut bytes = response
        .header("content-length")
        .and_then(|v| v.trim().parse::<u64>().ok())
        .unwrap_or(0);
    let body_bytes = if need_body {
        // 断言场景才读响应体（最多 256 KB），避免大响应拖慢压测
        let mut reader = response.into_reader();
        let mut buf = vec![0u8; 16 * 1024];
        let mut collected: Vec<u8> = Vec::new();
        loop {
            match reader.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => {
                    let remain = MAX_ASSERT_BODY.saturating_sub(collected.len());
                    if remain == 0 {
                        break;
                    }
                    collected.extend_from_slice(&buf[..n.min(remain)]);
                }
                Err(_) => break,
            }
        }
        if bytes == 0 {
            bytes = collected.len() as u64;
        }
        Some(collected)
    } else {
        None
    };
    LoadOutcome::Response {
        code,
        body: body_bytes,
        bytes,
    }
}

fn claim_total(next: &AtomicUsize, limit: usize) -> bool {
    if limit == usize::MAX {
        return true;
    }
    loop {
        let cur = next.load(Ordering::Relaxed);
        if cur >= limit {
            return false;
        }
        if next
            .compare_exchange_weak(cur, cur + 1, Ordering::Relaxed, Ordering::Relaxed)
            .is_ok()
        {
            return true;
        }
    }
}

fn sleep_interruptible(duration: Duration, stop: &AtomicBool, deadline: Option<Instant>) -> bool {
    let end = Instant::now() + duration;
    loop {
        if stop.load(Ordering::Relaxed) {
            return false;
        }
        if let Some(d) = deadline {
            if Instant::now() >= d {
                return false;
            }
        }
        let now = Instant::now();
        if now >= end {
            return true;
        }
        let remain = end - now;
        thread::sleep(remain.min(Duration::from_millis(25)));
    }
}

fn wait_rate_slot(
    limiter: &Mutex<Instant>,
    interval: Duration,
    stop: &AtomicBool,
    deadline: Option<Instant>,
) -> bool {
    let slot = {
        let mut next = limiter.lock().unwrap_or_else(|e| e.into_inner());
        let now = Instant::now();
        if *next < now {
            *next = now;
        }
        let slot = *next;
        *next += interval;
        slot
    };
    let now = Instant::now();
    if slot > now {
        sleep_interruptible(slot - now, stop, deadline)
    } else {
        if stop.load(Ordering::Relaxed) {
            return false;
        }
        deadline.map(|d| Instant::now() < d).unwrap_or(true)
    }
}

fn describe_expect(expect: &[StatusExpect], raw: &str) -> String {
    if expect.is_empty() {
        "2xx/3xx".to_string()
    } else {
        raw.to_string()
    }
}

fn run_load(
    job: JobHandle,
    concurrency: usize,
    total: Option<usize>,
    duration_ms: Option<u64>,
) {
    let (
        method,
        url,
        headers,
        body,
        timeout_ms,
        follow,
        stop,
        ramp_ms,
        target_rps,
        expect_status,
        expect_status_text,
        expect_body,
        run_started,
    ) = {
        let state = lock_job(&job);
        (
            state.method.clone(),
            state.url.clone(),
            state.headers.clone(),
            state.body.clone(),
            state.timeout_ms,
            state.follow_redirects,
            state.stop.clone(),
            state.ramp_ms,
            state.target_rps,
            state.expect_status.clone(),
            state.expect_status_text.clone(),
            state.expect_body.clone(),
            state.started,
        )
    };
    let deadline = duration_ms.map(|ms| run_started + Duration::from_millis(ms));
    let limit = total.unwrap_or(usize::MAX);
    let next = Arc::new(AtomicUsize::new(0));
    let limiter = Arc::new(Mutex::new(Instant::now()));
    let rate_interval = if target_rps > 0 {
        Some(Duration::from_nanos(1_000_000_000 / target_rps.max(1)))
    } else {
        None
    };
    let worker_count = concurrency
        .min(total.unwrap_or(concurrency).max(1))
        .clamp(1, MAX_CONCURRENCY);

    let mut handles = Vec::new();
    for idx in 0..worker_count {
        let job = job.clone();
        let stop = stop.clone();
        let next = next.clone();
        let limiter = limiter.clone();
        let method = method.clone();
        let url = url.clone();
        let headers = headers.clone();
        let body = body.clone();
        let expect_status = expect_status.clone();
        let expect_status_text = expect_status_text.clone();
        let expect_body = expect_body.clone();
        handles.push(thread::spawn(move || {
            // 爬坡：第 i 个 worker 延后 ramp * i / n 启动，并发逐步拉起
            if ramp_ms > 0 && worker_count > 1 && idx > 0 {
                let delay = Duration::from_millis((ramp_ms as u128 * idx as u128 / worker_count as u128) as u64);
                if !sleep_interruptible(delay, &stop, deadline) {
                    return;
                }
            }
            let agent = ureq::AgentBuilder::new()
                .timeout(Duration::from_millis(timeout_ms))
                .redirects(if follow { 5 } else { 0 })
                .build();
            let need_body = !expect_body.is_empty();
            while !stop.load(Ordering::Relaxed) {
                if let Some(deadline) = deadline {
                    if Instant::now() >= deadline {
                        break;
                    }
                }
                if let Some(interval) = rate_interval {
                    if !wait_rate_slot(&limiter, interval, &stop, deadline) {
                        break;
                    }
                }
                if !claim_total(&next, limit) {
                    break;
                }
                let t0 = Instant::now();
                let outcome = load_send_once(&agent, &method, &url, &headers, body.as_slice(), need_body);
                let elapsed = t0.elapsed().as_millis() as u64;
                let sec = run_started.elapsed().as_secs() as usize;
                let mut state = lock_job(&job);
                state.times.push(elapsed);
                if state.sec_buckets.len() <= sec {
                    state.sec_buckets.resize_with(sec + 1, SecBucket::default);
                }
                let bucket = &mut state.sec_buckets[sec];
                bucket.count += 1;
                bucket.total_ms += elapsed;
                match outcome {
                    LoadOutcome::Response { code, body: resp_body, bytes } => {
                        state.total_bytes += bytes;
                        *state.statuses.entry(code.to_string()).or_insert(0) += 1;
                        let status_ok = if expect_status.is_empty() {
                            (200..400).contains(&code)
                        } else {
                            expect_status.iter().any(|m| m.matches(code))
                        };
                        let body_ok = if expect_body.is_empty() {
                            true
                        } else {
                            resp_body
                                .as_ref()
                                .map(|b| {
                                    String::from_utf8_lossy(b).contains(expect_body.as_str())
                                })
                                .unwrap_or(false)
                        };
                        if status_ok && body_ok {
                            state.success += 1;
                        } else {
                            state.failed += 1;
                            state.assert_failed += 1;
                            if state.errors.len() < MAX_ERROR_SAMPLES {
                                let msg = if !status_ok {
                                    format!(
                                        "断言失败：期望状态码 {}，实际 {code}",
                                        describe_expect(&expect_status, &expect_status_text)
                                    )
                                } else {
                                    format!("断言失败：响应体不包含「{expect_body}」")
                                };
                                state.errors.push(json!({ "timeMs": elapsed, "error": msg }));
                            }
                        }
                    }
                    LoadOutcome::Error(message) => {
                        state.failed += 1;
                        *state.statuses.entry("ERR".to_string()).or_insert(0) += 1;
                        if state.errors.len() < MAX_ERROR_SAMPLES {
                            state
                                .errors
                                .push(json!({ "timeMs": elapsed, "error": message }));
                        }
                    }
                }
            }
        }));
    }
    for handle in handles {
        let _ = handle.join();
    }
    let mut state = lock_job(&job);
    state.running = false;
    state.ended = Some(Instant::now());
}

fn percentile(sorted: &[u64], p: f64) -> u64 {
    if sorted.is_empty() {
        return 0;
    }
    if sorted.len() == 1 {
        return sorted[0];
    }
    let rank = (p / 100.0) * (sorted.len() as f64 - 1.0);
    let idx = rank.round() as usize;
    sorted[idx.min(sorted.len() - 1)]
}

fn histogram_json(sorted: &[u64]) -> Vec<Value> {
    const BOUNDS: [u64; 5] = [10, 50, 100, 300, 1000];
    const LABELS: [&str; 6] = ["≤10ms", "10-50ms", "50-100ms", "100-300ms", "300ms-1s", ">1s"];
    let mut counts = [0usize; 6];
    for &t in sorted {
        let idx = BOUNDS.iter().position(|&b| t <= b).unwrap_or(5);
        counts[idx] += 1;
    }
    LABELS
        .iter()
        .zip(counts)
        .map(|(label, count)| json!({ "label": label, "count": count }))
        .collect()
}

fn job_json(job: &JobHandle) -> Value {
    let state = lock_job(job);
    let now = state.ended.unwrap_or_else(Instant::now);
    let elapsed = now.duration_since(state.started);
    let elapsed_ms = elapsed.as_millis() as u64;
    let completed = state.times.len();
    let mut sorted = state.times.clone();
    sorted.sort_unstable();
    let min_ms = sorted.first().copied().unwrap_or(0);
    let max_ms = sorted.last().copied().unwrap_or(0);
    let avg_ms = if sorted.is_empty() {
        0.0
    } else {
        sorted.iter().sum::<u64>() as f64 / sorted.len() as f64
    };
    let rps = if elapsed.as_secs_f64() > 0.0 {
        (completed as f64 / elapsed.as_secs_f64() * 100.0).round() / 100.0
    } else {
        0.0
    };
    let statuses: Vec<Value> = state
        .statuses
        .iter()
        .map(|(code, count)| json!({ "code": code, "count": count }))
        .collect();
    let timeline: Vec<Value> = state
        .sec_buckets
        .iter()
        .enumerate()
        .map(|(sec, b)| {
            json!({
                "sec": sec,
                "count": b.count,
                "avgMs": if b.count > 0 { b.total_ms / b.count as u64 } else { 0 },
            })
        })
        .collect();
    json!({
        "ok": true,
        "running": state.running,
        "stopped": state.stop.load(Ordering::Relaxed),
        "elapsedMs": elapsed_ms,
        "completed": completed,
        "success": state.success,
        "failed": state.failed,
        "assertFailed": state.assert_failed,
        "rps": rps,
        "minMs": min_ms,
        "maxMs": max_ms,
        "avgMs": avg_ms.round() as u64,
        "p50Ms": percentile(&sorted, 50.0),
        "p90Ms": percentile(&sorted, 90.0),
        "p95Ms": percentile(&sorted, 95.0),
        "p99Ms": percentile(&sorted, 99.0),
        "total": state.total,
        "durationMs": state.duration_ms,
        "concurrency": state.concurrency,
        "rampMs": state.ramp_ms,
        "targetRps": state.target_rps,
        "expectStatus": state.expect_status_text,
        "expectBody": state.expect_body,
        "totalBytes": state.total_bytes,
        "timeline": timeline,
        "histogram": histogram_json(&sorted),
        "statuses": statuses,
        "errors": state.errors,
    })
}

async fn load_start(Json(req): Json<LoadReq>) -> XResult<Json<Value>> {
    let method = normalize_method(&req.method).map_err(XError::bad_request)?;
    let url = normalize_url(&req.url).map_err(XError::bad_request)?;
    let headers = collect_headers(&req.headers).map_err(XError::bad_request)?;
    let timeout_ms = clamp_timeout(req.timeout_ms);
    let body = Arc::new(decode_body(req.body, req.body_base64).map_err(XError::bad_request)?);
    let follow = req.follow_redirects;

    let concurrency = req.concurrency.unwrap_or(1);
    if !(1..=MAX_CONCURRENCY).contains(&concurrency) {
        return Err(XError::bad_request(format!(
            "并发数需在 1-{MAX_CONCURRENCY} 之间"
        )));
    }
    let total = match req.total {
        Some(0) | None => None,
        Some(n) => {
            if n > MAX_TOTAL {
                return Err(XError::bad_request(format!(
                    "总请求数不能超过 {MAX_TOTAL}"
                )));
            }
            Some(n)
        }
    };
    let duration_ms = match req.duration_ms {
        Some(0) | None => None,
        Some(ms) => {
            if ms > MAX_DURATION_MS {
                return Err(XError::bad_request(format!(
                    "持续时间不能超过 {} 秒",
                    MAX_DURATION_MS / 1000
                )));
            }
            Some(ms)
        }
    };
    if total.is_none() && duration_ms.is_none() {
        return Err(XError::bad_request("请填写总请求数或持续时间"));
    }
    let ramp_ms = req.ramp_ms.unwrap_or(0);
    if ramp_ms > MAX_DURATION_MS {
        return Err(XError::bad_request(format!(
            "爬坡时间不能超过 {} 秒",
            MAX_DURATION_MS / 1000
        )));
    }
    let target_rps = req.target_rps.unwrap_or(0);
    if target_rps > MAX_TARGET_RPS {
        return Err(XError::bad_request(format!(
            "目标 RPS 不能超过 {MAX_TARGET_RPS}"
        )));
    }
    let expect_status_text = req.expect_status.unwrap_or_default().trim().to_string();
    let expect_status =
        parse_status_expect(&expect_status_text).map_err(XError::bad_request)?;
    let expect_body = req.expect_body.unwrap_or_default();
    if expect_body.chars().count() > 1024 {
        return Err(XError::bad_request("响应包含断言文本不能超过 1024 个字符"));
    }

    static SEQ: AtomicUsize = AtomicUsize::new(0);
    let id = format!(
        "lt-{}-{}",
        chrono::Utc::now().timestamp_millis(),
        SEQ.fetch_add(1, Ordering::Relaxed)
    );
    let stop = Arc::new(AtomicBool::new(false));
    let job: JobHandle = Arc::new(Mutex::new(LoadJob {
        method,
        url,
        headers,
        body,
        timeout_ms,
        follow_redirects: follow,
        concurrency,
        total,
        duration_ms,
        ramp_ms,
        target_rps,
        expect_status,
        expect_status_text,
        expect_body,
        stop,
        started: Instant::now(),
        ended: None,
        running: true,
        times: Vec::new(),
        success: 0,
        failed: 0,
        assert_failed: 0,
        total_bytes: 0,
        statuses: BTreeMap::new(),
        sec_buckets: Vec::new(),
        errors: Vec::new(),
    }));
    {
        let mut map = jobs().lock().unwrap_or_else(|e| e.into_inner());
        // 只保留仍在跑的任务，已结束的快照随下次启动清理，避免 times 长期占内存
        map.retain(|_, handle| lock_job(handle).running);
        map.insert(id.clone(), job.clone());
    }
    let worker_job = job.clone();
    thread::spawn(move || run_load(worker_job, concurrency, total, duration_ms));
    Ok(Json(json!({ "id": id, "ok": true })))
}

async fn load_status(Path(id): Path<String>) -> XResult<Json<Value>> {
    let job = {
        let map = jobs().lock().unwrap_or_else(|e| e.into_inner());
        map.get(&id).cloned()
    }
    .ok_or_else(|| XError::new(StatusCode::NOT_FOUND, "压测任务不存在或已过期"))?;
    Ok(Json(job_json(&job)))
}

async fn load_stop(Path(id): Path<String>) -> XResult<Json<Value>> {
    let job = {
        let map = jobs().lock().unwrap_or_else(|e| e.into_inner());
        map.get(&id).cloned()
    }
    .ok_or_else(|| XError::new(StatusCode::NOT_FOUND, "压测任务不存在或已过期"))?;
    {
        let state = lock_job(&job);
        state.stop.store(true, Ordering::Relaxed);
    }
    Ok(Json(job_json(&job)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn binary_content_type_detection() {
        assert!(is_binary_content_type("image/png"));
        assert!(is_binary_content_type("image/svg+xml; charset=utf-8"));
        assert!(is_binary_content_type("application/pdf"));
        assert!(is_binary_content_type("application/octet-stream"));
        assert!(is_binary_content_type("application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"));
        assert!(!is_binary_content_type("application/json"));
        assert!(!is_binary_content_type("text/html; charset=utf-8"));
        assert!(!is_binary_content_type(""));
    }

    #[test]
    fn url_and_method_normalize() {
        assert_eq!(normalize_method(" post ").unwrap(), "POST");
        assert_eq!(
            normalize_url("127.0.0.1:8080/health").unwrap(),
            "http://127.0.0.1:8080/health"
        );
        assert!(normalize_url("ftp://x").is_err());
        assert!(normalize_url("https://").is_err());
        assert!(normalize_url("").is_err());
    }

    #[test]
    fn header_name_validation() {
        assert!(valid_header_name("X-Test_1"));
        assert!(!valid_header_name("Bad Header"));
        assert!(!valid_header_name(""));
    }

    #[test]
    fn percentiles_are_sane() {
        let values = vec![1, 2, 3, 4, 5, 6, 7, 8, 9, 10];
        assert_eq!(percentile(&values, 50.0), 6);
        assert_eq!(percentile(&values, 100.0), 10);
        assert_eq!(percentile(&[], 95.0), 0);
    }

    #[test]
    fn status_expect_parsing() {
        assert!(parse_status_expect("").unwrap().is_empty());
        let list = parse_status_expect("2xx, 201;404").unwrap();
        assert!(list[0].matches(204));
        assert!(!list[0].matches(301));
        assert!(list[1].matches(201));
        assert!(list[2].matches(404));
        assert!(parse_status_expect("200,abc").is_err());
        assert!(parse_status_expect("6xx").is_err());
        assert!(parse_status_expect("99").is_err());
    }

    #[test]
    fn body_base64_decoding() {
        let b64 = base64::engine::general_purpose::STANDARD.encode([0u8, 159, 146, 150]);
        let decoded = decode_body(Some("ignored".into()), Some(b64)).unwrap();
        assert_eq!(decoded, vec![0u8, 159, 146, 150]);
        assert_eq!(decode_body(Some("hello".into()), None).unwrap(), b"hello".to_vec());
        assert_eq!(decode_body(None, Some("  ".into())).unwrap(), Vec::<u8>::new());
        assert!(decode_body(None, Some("@@@".into())).is_err());
    }

    #[test]
    fn histogram_buckets() {
        let h = histogram_json(&[1, 10, 11, 50, 1000, 5000]);
        assert_eq!(h.len(), 6);
        assert_eq!(h[0]["count"], 2); // ≤10ms: 1, 10
        assert_eq!(h[1]["count"], 2); // 10-50ms: 11, 50
        assert_eq!(h[4]["count"], 1); // 300ms-1s: 1000
        assert_eq!(h[5]["count"], 1); // >1s: 5000
    }
}
