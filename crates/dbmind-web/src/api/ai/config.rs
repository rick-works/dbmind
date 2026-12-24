//! AI 模型配置与调用客户端（**OpenAI 兼容**协议）。
//!
//! ## 配置存在哪、长什么样
//!
//! 存在主库 `~/.dbmind/dbmind.db` 的 `ai_settings`（单行设置）+ `ai_models`（模型端点，按序）
//! 两张表里；老版本的 `ai-config.json` 由 `migrate` 模块一次性导进来后挪走。
//! 对外的 JSON 形状**一字未变**（`enabled` / `privacyMode` / `auditEnabled` / `models[]`）：
//!
//! ```json
//! { "enabled": true, "privacyMode": "allow", "auditEnabled": false,
//!   "models": [ { "id": "m1", "name": "DeepSeek", "baseUrl": "https://api.deepseek.com/v1",
//!                 "apiKey": "sk-…", "model": "deepseek-chat", "maxTokens": 0, "embedding": false } ] }
//! ```
//!
//! ## 三个决定
//!
//! 1. **密钥明文落盘，并且不假装它被加密了**。上游用 Base64+XOR 存（`enc:` 前缀）——
//!    那不是加密，只是让人误以为安全。这里老实写明：密钥保存在本机用户目录下的配置文件里，
//!    要更强的话应该接系统密钥串（Windows DPAPI / macOS Keychain），那是另一件事。
//! 2. **读取时绝不回显密钥**，只给 `hasKey`（布尔）。提交时留空 = 沿用旧值 ——
//!    界面上那个密码框是空的时候，用户的意图是「不改」，不是「清空」。
//! 3. **隐私模式真的拦**：`privacyMode=localOnly` 时，只要 baseUrl 不是本机地址就直接拒绝，
//!    并说明拦的是哪个 host。给了开关却只在文档里生效，等于没有这个功能。
//!
//! ##上游协议（三家都兼容 OpenAI 的这一套）
//!
//! - 对话：`POST {baseUrl}/chat/completions`，`Authorization: Bearer <key>`，body
//!   `{model, messages, temperature, stream, max_tokens?}`；
//! - 向量：`POST {baseUrl}/embeddings`，body `{model, input:[...]}`（**每批 10 条**）。

use std::collections::HashSet;
use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::api::error::{XError, XResult};

/// 一次 embed 请求最多带多少条文本（与上游一致：批次太大容易被上游拒）。
const EMBED_BATCH: usize = 10;
/// 单次请求超时。
const TIMEOUT: Duration = Duration::from_secs(300);

#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(rename_all = "camelCase")]
pub struct ModelEntry {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub base_url: String,
    #[serde(default)]
    pub api_key: String,
    #[serde(default)]
    pub model: String,
    #[serde(default)]
    pub max_tokens: u64,
    /// 这个模型能不能用来做向量化（`/embeddings`）
    #[serde(default)]
    pub embedding: bool,
    /// 采样温度（0 = 不发送该参数，跟随服务端默认）。
    /// 数据库场景要的是「稳」，默认 0.2；个别模型（如 kimi-k3）不收该参数，
    /// 遇到 400 会自动去掉重试（见 post_chat），这里配 0 可以一劳永逸。
    #[serde(default = "default_temperature")]
    pub temperature: f64,
}

fn default_temperature() -> f64 {
    0.2
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct AiSettings {
    #[serde(default)]
    pub enabled: bool,
    /// `allow` | `localOnly`
    #[serde(default = "default_privacy")]
    pub privacy_mode: String,
    #[serde(default)]
    pub audit_enabled: bool,
    /// 上下文窗口（tokens，0 = 按模型自动）。界面「设置 → AI 服务 → 基础」可改。
    #[serde(default)]
    pub context_window: u64,
    #[serde(default)]
    pub models: Vec<ModelEntry>,
}

fn default_privacy() -> String {
    "allow".to_string()
}

impl Default for AiSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            privacy_mode: default_privacy(),
            audit_enabled: false,
            context_window: 0,
            models: Vec::new(),
        }
    }
}

/// AI 设置存在主库里（`~/.dbmind/dbmind.db` 的 ai_settings + ai_models 两张表）。
///
/// 这里仍然给界面回显一个路径：以前指向 ai-config.json，现在指向**库文件** ——
/// 用户问「我的配置在哪」时，答案从「那个 json」变成「那个库」。
pub fn config_path() -> PathBuf {
    dbmind_core::paths::default_store_path()
}

/// 主库行 → 设置对象。`load()` 与旧文件导入共用这一份映射：
/// 字段只在这里写一遍，加字段时不会出现"保存带了新字段、读取忘了带"的半对不上。
pub fn from_row(row: dbmind_core::AiSettingsRow) -> AiSettings {
    AiSettings {
        enabled: row.enabled,
        privacy_mode: row.privacy_mode,
        audit_enabled: row.audit_enabled,
        context_window: row.context_window,
        models: row
            .models
            .into_iter()
            .map(|model| ModelEntry {
                id: model.id,
                name: model.name,
                base_url: model.base_url,
                api_key: model.api_key,
                model: model.model,
                max_tokens: model.max_tokens,
                embedding: model.embedding,
                temperature: model.temperature,
            })
            .collect(),
    }
}

/// 设置对象 → 主库行（同一份映射的另一半）。
pub fn to_row(settings: &AiSettings) -> dbmind_core::AiSettingsRow {
    dbmind_core::AiSettingsRow {
        enabled: settings.enabled,
        privacy_mode: settings.privacy_mode.clone(),
        audit_enabled: settings.audit_enabled,
        context_window: settings.context_window,
        models: settings
            .models
            .iter()
            .map(|model| dbmind_core::AiModelRow {
                id: model.id.clone(),
                name: model.name.clone(),
                base_url: model.base_url.clone(),
                api_key: model.api_key.clone(),
                model: model.model.clone(),
                max_tokens: model.max_tokens,
                embedding: model.embedding,
                temperature: model.temperature,
            })
            .collect(),
    }
}

/// 读设置。没装全局库（单测、纯内核形态）或库里从没配过 → 默认值。
pub fn load() -> AiSettings {
    let Some(store) = dbmind_core::global_store() else {
        return AiSettings::default();
    };
    match store.ai_settings() {
        Ok(Some(row)) => from_row(row),
        _ => AiSettings::default(),
    }
}

pub fn save(settings: &AiSettings) -> XResult<()> {
    let Some(store) = dbmind_core::global_store() else {
        return Err(XError::internal("主库未就绪，AI 设置无法保存"));
    };
    store
        .save_ai_settings(&to_row(settings))
        .map_err(|e| XError::internal(format!("写入主库失败：{e}")))
}

/// `GET /api/ai/config` —— 界面看到的样子（**密钥只给 hasKey**）。
pub fn view() -> Value {
    let settings = load();
    let models: Vec<Value> = settings
        .models
        .iter()
        .map(|model| {
            json!({
                "id": model.id,
                "name": model.name,
                "baseUrl": model.base_url,
                "apiKey": "",
                "hasKey": !model.api_key.trim().is_empty(),
                "supportEmbedding": model.embedding,
                "embedding": model.embedding,
                "model": model.model,
                "maxTokens": model.max_tokens,
                "temperature": if model.temperature.is_finite() {
                    model.temperature.clamp(0.0, 2.0)
                } else {
                    default_temperature()
                },
            })
        })
        .collect();
    let configured = settings.models.iter().any(|model| usable(model).is_some());
    json!({
        "enabled": settings.enabled,
        "models": models,
        "privacyMode": if settings.privacy_mode.is_empty() { default_privacy() } else { settings.privacy_mode },
        "auditEnabled": settings.audit_enabled,
        "contextWindow": settings.context_window,
        "configured": configured,
        "path": config_path().display().to_string(),
    })
}

/// `POST /api/ai/config` —— 保存（apiKey 留空 = 沿用旧值）。
pub fn apply(body: &Value) -> XResult<Value> {
    let mut settings = load();
    if let Some(enabled) = body.get("enabled").and_then(Value::as_bool) {
        settings.enabled = enabled;
    }
    if let Some(mode) = body.get("privacyMode").and_then(Value::as_str) {
        settings.privacy_mode = mode.to_string();
    }
    if let Some(audit) = body.get("auditEnabled").and_then(Value::as_bool) {
        settings.audit_enabled = audit;
    }
    if let Some(window) = body.get("contextWindow").and_then(Value::as_u64) {
        settings.context_window = window.min(2_000_000);
    }
    if let Some(models) = body.get("models").and_then(Value::as_array) {
        let old = settings.models.clone();
        let mut next: Vec<ModelEntry> = Vec::new();
        for (index, item) in models.iter().enumerate() {
            let mut id = item.get("id").and_then(Value::as_str).unwrap_or("").to_string();
            if id.is_empty() {
                id = format!("m{}", index + 1);
            }
            let api_key = item
                .get("apiKey")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            // 空 = 沿用旧值（见文件头第 2 条）
            let api_key = if api_key.trim().is_empty() {
                old.iter()
                    .find(|model| model.id == id)
                    .map(|model| model.api_key.clone())
                    .unwrap_or_default()
            } else {
                api_key
            };
            // 温度先算出来（要用 id 查旧值），再构造结构体 —— id 马上要被 move 进去了
            let temperature = item
                .get("temperature")
                .and_then(Value::as_f64)
                // 没传 = 沿用旧值（老配置里没有这个字段，别把它抹成 0）
                .unwrap_or_else(|| {
                    old.iter()
                        .find(|old_model| old_model.id == id)
                        .map(|old_model| old_model.temperature)
                        .unwrap_or_else(default_temperature)
                })
                .clamp(0.0, 2.0);
            next.push(ModelEntry {
                id,
                name: item.get("name").and_then(Value::as_str).unwrap_or("").to_string(),
                base_url: item
                    .get("baseUrl")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .trim()
                    .to_string(),
                api_key,
                model: item
                    .get("model")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string(),
                max_tokens: item.get("maxTokens").and_then(Value::as_u64).unwrap_or(0),
                embedding: item
                    .get("embedding")
                    .and_then(Value::as_bool)
                    .or_else(|| item.get("supportEmbedding").and_then(Value::as_bool))
                    .unwrap_or(false),
                temperature,
            });
        }
        settings.models = next;
    }
    save(&settings)?;
    Ok(view())
}

fn usable(model: &ModelEntry) -> Option<&ModelEntry> {
    if model.base_url.trim().is_empty() || model.model.trim().is_empty() {
        return None;
    }
    // 本地模型（Ollama 之类）常常不需要 key：只要求「配了 key」会把它们挡在门外
    Some(model)
}

/// 「仅本地模型」模式下，这个地址算不算"自己人"。
///
/// 以前只认 `localhost` / `127.0.0.1` / `[::1]` 三个**字符串**，两个方向都错：
///
/// - **误杀**：用户在内网起的 Ollama / vLLM / Xinference 是 `http://192.168.1.20:11434`
///   或 `http://llm.corp.local`，全被当成"外部模型"拒掉 —— 隐私模式等于不能用，
///   用户只能把开关关掉，而关掉之后**真的**什么都往外发。
/// - **碰巧拦住**：公网域名只是因为字符串没命中才被拦，属于"碰巧安全"。
///
/// 现在按 host 判：回环、IPv4 私有段（10/172.16-31/192.168/169.254）、IPv6 唯一本地
/// （fc00::/7）、`.local/.internal/.lan/.corp/.intra` 后缀，以及 `DBMIND_AI_LOCAL_HOSTS`
/// 里逗号分隔的自定义后缀（公司内网域名，如 `.corp.example.com`）。
fn is_local(url: &str) -> bool {
    host_of(url).is_some_and(|host| is_local_host(&host))
}

/// 从 URL 里取 host（去掉 scheme / user:pass@ / 端口 / 路径，IPv6 去方括号）。
fn host_of(url: &str) -> Option<String> {
    let rest = url.split("//").nth(1).unwrap_or(url);
    let authority = rest.split('/').next().unwrap_or("");
    let authority = authority.rsplit('@').next().unwrap_or(authority);
    if let Some(stripped) = authority.strip_prefix('[') {
        return stripped.split(']').next().map(|host| host.to_ascii_lowercase());
    }
    let host = authority.split(':').next().unwrap_or("").to_ascii_lowercase();
    Some(host).filter(|host| !host.is_empty())
}

fn is_local_host(host: &str) -> bool {
    if host == "localhost" || host.ends_with(".localhost") {
        return true;
    }
    if host == "host.docker.internal" || host == "0.0.0.0" {
        return true;
    }
    for suffix in [".local", ".internal", ".lan", ".corp", ".intra"] {
        if host.ends_with(suffix) {
            return true;
        }
    }
    // 公司内网域名千奇百怪（llm.a.b.com 这种），给一个显式白名单
    if let Ok(extra) = std::env::var("DBMIND_AI_LOCAL_HOSTS") {
        for item in extra.split(',') {
            let item = item.trim().trim_start_matches('*').to_ascii_lowercase();
            if item.is_empty() {
                continue;
            }
            let bare = item.trim_start_matches('.');
            if host == bare || host.ends_with(&format!(".{bare}")) {
                return true;
            }
        }
    }
    match host.parse::<std::net::IpAddr>() {
        Ok(std::net::IpAddr::V4(ip)) => ip.is_loopback() || ip.is_private() || ip.is_link_local(),
        Ok(std::net::IpAddr::V6(ip)) => {
            ip.is_loopback() || (ip.segments()[0] & 0xfe00) == 0xfc00 // fc00::/7
        }
        Err(_) => false,
    }
}

/// 选模型：给了 modelId 就用它，否则挑第一个可用的。
pub fn resolve(model_id: Option<&str>) -> XResult<ModelEntry> {
    let settings = load();
    if !settings.enabled {
        return Err(XError::bad_request("请先在「设置」中启用并配置 AI 服务"));
    }
    let wanted = model_id.unwrap_or("").trim();
    let model = if wanted.is_empty() || wanted == "auto" {
        settings
            .models
            .iter()
            .find(|model| usable(model).is_some())
            .cloned()
    } else {
        settings
            .models
            .iter()
            .find(|model| model.id == wanted)
            .cloned()
            .filter(|model| usable(model).is_some())
    };
    let model = model.ok_or_else(|| {
        XError::bad_request("请先在「设置」中配置 AI 模型（接口地址 / API Key / 模型名称需填写完整）")
    })?;
    if settings.privacy_mode == "localOnly" && !is_local(&model.base_url) {
        let host = model
            .base_url
            .split("//")
            .nth(1)
            .unwrap_or(&model.base_url)
            .split('/')
            .next()
            .unwrap_or("")
            .to_string();
        return Err(XError::bad_request(format!(
            "当前为「仅本地模型」隐私模式，已阻止调用外部模型：{host}"
        )));
    }
    Ok(model)
}

/// 消息体（对话历史与当前提问共用）。
#[derive(Serialize, Deserialize, Clone)]
pub struct Msg {
    pub role: String,
    pub content: String,
}

fn endpoint(base: &str, path: &str) -> String {
    let base = base.trim().trim_end_matches('/');
    // 有人会把完整地址填进来（含 /chat/completions）；那样就别再拼一次
    if base.ends_with(path) {
        base.to_string()
    } else {
        format!("{base}{path}")
    }
}

fn status_error(code: u16, body: String) -> XError {
    let detail = serde_json::from_str::<Value>(&body)
        .ok()
        .and_then(|value| {
            value
                .get("error")
                .and_then(|error| error.get("message"))
                .and_then(Value::as_str)
                .map(str::to_string)
                .or_else(|| value.get("message").and_then(Value::as_str).map(str::to_string))
        })
        .unwrap_or_else(|| body.chars().take(300).collect());
    XError::internal(format!("模型服务返回 {code}：{detail}"))
}

fn describe(err: ureq::Error) -> XError {
    match err {
        ureq::Error::Status(code, response) => {
            let body = response.into_string().unwrap_or_default();
            status_error(code, body)
        }
        ureq::Error::Transport(err) => {
            XError::internal(format!("连不上模型服务：{err}（检查「设置」里的接口地址与网络）"))
        }
    }
}

/// 已确认不支持 `temperature` 参数的模型（`baseUrl|model`）。
///
/// 某些模型（如 DashScope 上的 kimi-k3）不接受 temperature，直接 400：
/// `Parameter 'temperature'=0.2 is not supported for kimi-k3 model`。
/// 记住这个事实之后，后续请求一开始就不带该参数 —— 免得每次都白失败一趟。
static NO_TEMPERATURE: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();

fn no_temperature_models() -> &'static Mutex<HashSet<String>> {
    NO_TEMPERATURE.get_or_init(|| Mutex::new(HashSet::new()))
}

/// 上游错误是不是在说「temperature 参数不收」。判断放宽些：各家措辞不一
/// （not supported / unsupported / does not support），但都会点名 temperature。
fn temperature_rejected(message: &str) -> bool {
    message.to_lowercase().contains("temperature")
}

/// 发送一次 chat/completions 请求，带 temperature 智能容错。
///
/// 第一次发仍带 temperature（大多数模型都认，压低温度对稳定输出有价值）；
/// 若被上游 400 且错误提到 temperature，则去掉该参数**原地重试一次**，
/// 并把该模型记进进程内黑名单，之后再发就直接省掉它。
fn post_chat(
    kind: &'static str,
    url: &str,
    model: &ModelEntry,
    body: &mut Value,
    accept: &str,
) -> XResult<ureq::Response> {
    // 快照要在**重试循环之前**记：容错重试只是把 temperature 摘掉，
    // 用户想看的是「这次到底发了什么」，记一次就够，别记成两条。
    record_sent(kind, body);
    let key = format!("{}|{}", model.base_url.trim_end_matches('/'), model.model);
    let mut strip = no_temperature_models()
        .lock()
        .ok()
        .map(|set| set.contains(&key))
        .unwrap_or(false);
    let mut last_error: Option<XError> = None;
    for _ in 0..2 {
        if strip {
            if let Some(object) = body.as_object_mut() {
                object.remove("temperature");
            }
        }
        match ureq::post(url)
            .timeout(TIMEOUT)
            .set("Content-Type", "application/json")
            .set("Accept", accept)
            .set("Authorization", &format!("Bearer {}", model.api_key))
            .send_string(&body.to_string())
        {
            Ok(response) => return Ok(response),
            Err(ureq::Error::Status(code, response)) => {
                let text = response.into_string().unwrap_or_default();
                let err = status_error(code, text.clone());
                if code == 400 && !strip && temperature_rejected(&text) {
                    strip = true;
                    if let Ok(mut set) = no_temperature_models().lock() {
                        set.insert(key.clone());
                    }
                    last_error = Some(err);
                    continue;
                }
                return Err(err);
            }
            Err(err) => return Err(describe(err)),
        }
    }
    Err(last_error.unwrap_or_else(|| XError::internal("模型服务请求失败（重试后仍无响应）")))
}

// ---------------------------------------------------------------------------
// 请求快照：每次真正发给模型的 body 落一份进库（最近 200 条，重启不丢）
// ---------------------------------------------------------------------------

/// 列表最多取多少条（与 `dbmind_core::storage::AI_REQUEST_KEEP` 一致：库里也只留这么多）。
const SENT_LIMIT: u64 = 200;

/// 记一条快照。
///
/// 以前只留在进程内存里、重启就没了；用户要的是「重启后还能回看这次到底发了什么」，
/// 所以落库（`ai_requests`，写入时按 `AI_REQUEST_KEEP` 裁剪）。
/// 正文含完整库结构与历史 —— 界面写明「注意别外传」，
/// 「清空记录」（`DELETE /api/ai/requests`）是它的出口。
fn record_sent(kind: &'static str, body: &Value) {
    let Some(store) = dbmind_core::global_store() else {
        return;
    };
    let messages = body.get("messages").cloned().unwrap_or_else(|| json!([]));
    let system = messages
        .as_array()
        .and_then(|list| list.first())
        .filter(|m| m.get("role").and_then(Value::as_str) == Some("system"))
        .and_then(|m| m.get("content"))
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    let tools = body.get("tools").filter(|t| !t.is_null()).cloned();
    let messages_text = messages.to_string();
    let tools_text = tools.as_ref().map(|t| t.to_string());
    // 字符数与条数在写入时算好存下来：列表页不该为了显示「8 条消息」
    // 去把几十 KB 的 JSON 再解析一遍
    let chars = messages_text.chars().count()
        + tools_text.as_deref().map(|t| t.chars().count()).unwrap_or(0);
    let tokens = crate::api::ai::context::estimate_tokens(&messages_text);
    let msgs = messages.as_array().map(|a| a.len()).unwrap_or(0);
    let model = body.get("model").and_then(Value::as_str).unwrap_or_default();
    let _ = store.insert_ai_request(
        kind,
        model,
        &system,
        &messages_text,
        tools_text.as_deref(),
        chars as u64,
        tokens as u64,
        msgs as u64,
    );
}

/// 列表（不带正文）：前端那一列只看时间/类型/模型/体量。
pub fn sent_list() -> Value {
    let Some(store) = dbmind_core::global_store() else {
        return json!([]);
    };
    json!(store
        .ai_requests(SENT_LIMIT)
        .unwrap_or_default()
        .into_iter()
        .map(|r| json!({
            "id": r.id, "ts": r.ts, "kind": r.kind, "model": r.model,
            "chars": r.chars, "tokens": r.tokens,
            "system": r.sys_chars,
            "messages": r.msgs,
            "tools": r.has_tools,
        }))
        .collect::<Vec<_>>())
}

/// 单条全文：system + 完整 messages（智能体还带工具定义）。
pub fn sent_one(id: i64) -> Value {
    let Some(store) = dbmind_core::global_store() else {
        return Value::Null;
    };
    let Some(full) = store.ai_request_one(id).unwrap_or_default() else {
        return Value::Null;
    };
    // 库里存的是 JSON 文本：在这里解析回结构，前端不用关心存储格式
    let messages: Value = serde_json::from_str(&full.messages).unwrap_or_else(|_| json!([]));
    let tools: Value = match full.tools.as_deref() {
        Some(text) if !text.trim().is_empty() => {
            serde_json::from_str(text).unwrap_or(Value::Null)
        }
        _ => Value::Null,
    };
    json!({
        "id": full.row.id, "ts": full.row.ts, "kind": full.row.kind, "model": full.row.model,
        "chars": full.row.chars, "tokens": full.row.tokens,
        "system": full.system, "messages": messages, "tools": tools,
    })
}

pub fn sent_clear() {
    if let Some(store) = dbmind_core::global_store() {
        let _ = store.clear_ai_requests();
    }
}

/// 读响应体（`into_string` 给的是 `io::Error`，与 ureq 的错误不是一回事）。
fn read_body(response: ureq::Response) -> XResult<String> {
    response
        .into_string()
        .map_err(|e| XError::internal(format!("读取模型响应失败：{e}")))
}

fn messages_json(system: &str, messages: &[Msg]) -> Value {
    let mut out: Vec<Value> = Vec::new();
    let system = system.trim();
    if !system.is_empty() {
        out.push(json!({ "role": "system", "content": system }));
    }
    for message in messages {
        if message.content.trim().is_empty() {
            continue;
        }
        out.push(json!({ "role": message.role, "content": message.content }));
    }
    Value::Array(out)
}

fn request_body(model: &ModelEntry, messages: Value, stream: bool) -> Value {
    let mut body = json!({
        "model": model.model,
        "messages": messages,
        "stream": stream,
    });
    // 数据库场景要的是「稳」，不是「有创意」——默认温度压到 0.2；
    // 用户在设置里配了温度就用他的；配 0 = 不带该参数（跟随服务端默认，
    // 也绕开个别模型「不支持 temperature」的 400）
    let temperature = if model.temperature.is_finite() {
        model.temperature.clamp(0.0, 2.0)
    } else {
        default_temperature()
    };
    if temperature > 0.0 {
        body["temperature"] = json!(temperature);
    }
    if model.max_tokens > 0 {
        body["max_tokens"] = json!(model.max_tokens);
    }
    body
}

///上游返回的 token 用量（OpenAI 兼容的 `usage` 字段）。
#[derive(Serialize, Clone, Copy, Default)]
#[serde(rename_all = "camelCase")]
pub struct TokenUsage {
    #[serde(default)]
    pub prompt_tokens: u64,
    #[serde(default)]
    pub completion_tokens: u64,
    #[serde(default)]
    pub total_tokens: u64,
}

/// 从上游响应（或流式分片）里取 `usage`。
///
/// **取不到就返回 `None`** —— 不估算、不按字数折算：界面上要显示的是"实际花了多少"，
/// 编一个近似值还不如不显示（那会让人误以为成本可预期）。不少兼容实现压根不回
/// `usage`，也不支持流式里的 `include_usage`。
fn parse_usage(value: &Value) -> Option<TokenUsage> {
    let usage = value.get("usage")?.as_object()?;
    let number = |key: &str| usage.get(key).and_then(Value::as_u64).unwrap_or(0);
    let parsed = TokenUsage {
        prompt_tokens: number("prompt_tokens"),
        completion_tokens: number("completion_tokens"),
        total_tokens: number("total_tokens"),
    };
    // 三个字段全是 0 =上游只放了个空壳对象，当作没给
    if parsed.prompt_tokens == 0 && parsed.completion_tokens == 0 && parsed.total_tokens == 0 {
        return None;
    }
    Some(parsed)
}

/// 一次同步对话，返回完整回复。
pub fn chat(model: &ModelEntry, system: &str, messages: &[Msg]) -> XResult<String> {
    chat_with_usage(model, system, messages).map(|(content, _)| content)
}

/// 同 [`chat`]，但把 token 用量一并带出来（`None` =上游没给）。
pub fn chat_with_usage(
    model: &ModelEntry,
    system: &str,
    messages: &[Msg],
) -> XResult<(String, Option<TokenUsage>)> {
    let url = endpoint(&model.base_url, "/chat/completions");
    let mut body = request_body(model, messages_json(system, messages), false);
    let response = post_chat("对话", &url, model, &mut body, "application/json")?;
    let text = read_body(response)?;
    let value: Value = serde_json::from_str(&text).map_err(|e| {
        XError::internal(format!(
            "模型返回的不是 JSON：{e}（前 200 字：{}）",
            text.chars().take(200).collect::<String>()
        ))
    })?;
    let content = value
        .get("choices")
        .and_then(Value::as_array)
        .and_then(|choices| choices.first())
        .and_then(|choice| choice.get("message"))
        .and_then(|message| message.get("content"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    if content.trim().is_empty() {
        return Err(XError::internal(format!(
            "模型没有返回内容（原始响应前 300 字：{}）",
            text.chars().take(300).collect::<String>()
        )));
    }
    let usage = parse_usage(&value);
    record_usage(model, usage);
    Ok((content, usage))
}

/// 带工具定义的一次对话：返回 assistant 的 **message 对象**（含 `content` 与 `tool_calls`）。
///
/// 与 `chat` 的三点不同，都是为智能体循环准备的：
/// 1. 消息收 `Vec<Value>` 而不是 `Msg` —— 循环里要原样回填 assistant 的 `tool_calls`
///    和 `role:"tool"` 的回执，`Msg { role, content }` 装不下。
/// 2. **不因为 `content` 为空就报错** —— 「这一轮只调用工具、不说话」是完全合法的回复。
/// 3. 返回原始 message 而不是字符串 —— 调用方要自己判断是「继续调工具」还是「给最终答案」。
pub fn chat_tools(model: &ModelEntry, system: &str, messages: &[Value], tools: &Value) -> XResult<Value> {
    let url = endpoint(&model.base_url, "/chat/completions");
    let mut all: Vec<Value> = Vec::new();
    let system = system.trim();
    if !system.is_empty() {
        all.push(json!({ "role": "system", "content": system }));
    }
    all.extend(messages.iter().cloned());
    let mut body = request_body(model, Value::Array(all), false);
    if !tools.is_null() {
        body["tools"] = tools.clone();
        body["tool_choice"] = json!("auto");
    }
    let response = post_chat("智能体", &url, model, &mut body, "application/json")?;
    let text = read_body(response)?;
    let value: Value = serde_json::from_str(&text).map_err(|e| {
        XError::internal(format!(
            "模型返回的不是 JSON：{e}（前 200 字：{}）",
            text.chars().take(200).collect::<String>()
        ))
    })?;
    let message = value
        .get("choices")
        .and_then(Value::as_array)
        .and_then(|choices| choices.first())
        .and_then(|choice| choice.get("message"))
        .cloned();
    let Some(message) = message else {
        return Err(XError::internal(format!(
            "模型没有返回 message（原始响应前 300 字：{}）",
            text.chars().take(300).collect::<String>()
        )));
    };
    let has_content = message
        .get("content")
        .and_then(Value::as_str)
        .map(|text| !text.trim().is_empty())
        .unwrap_or(false);
    let has_calls = message
        .get("tool_calls")
        .and_then(Value::as_array)
        .map(|calls| !calls.is_empty())
        .unwrap_or(false);
    if !has_content && !has_calls {
        return Err(XError::internal(format!(
            "模型既没有内容也没有工具调用（原始响应前 300 字：{}）",
            text.chars().take(300).collect::<String>()
        )));
    }
    // 工具循环里**每一轮**都会记一次（那是真实的模型调用次数）；token 取本轮响应的 usage
    record_usage(model, parse_usage(&value));
    Ok(message)
}

/// 带工具定义的**流式**对话：文本增量实时走 `on_delta`，返回值与 [`chat_tools`] 同形
/// （assistant 的 message 对象：`content` + `tool_calls`）。
///
/// <p>为什么要自己把 `tool_calls` 拼起来：流式协议里它是按 `index` 分包下发的
/// （`name` 先到、`arguments` 逐段拼），按普通 JSON 取只能拿到半截。
///
/// SSE 一帧可能由多个 `data:` 行组成（折行 / pretty-print JSON）：按空行收帧，
/// 同帧各行用换行拼接后再解析。返回 None 表示当前没有完整帧。
fn take_sse_frame(lines: &mut Vec<String>) -> Option<String> {
    if lines.is_empty() { return None }
    let joined = lines.join("\n");
    lines.clear();
    Some(joined.trim().to_string())
}

/// 从一帧里取普通对话的文本增量；解析失败记日志而不是静默吞。
fn chat_frame_text(payload: &str) -> Option<String> {
    let value: Value = match serde_json::from_str(payload) {
        Ok(v) => v,
        Err(e) => {
            tracing::warn!("模型流里有一帧不是合法 JSON，已跳过：{e}；原文={}", &payload[..payload.len().min(500)]);
            return None;
        }
    };
    value.get("choices")
        .and_then(Value::as_array)
        .and_then(|c| c.first())
        .and_then(|c| c.get("delta"))
        .and_then(|d| d.get("content"))
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

fn parse_usage_str(payload: &str) -> Option<TokenUsage> {
    serde_json::from_str::<Value>(payload).ok().and_then(|v| parse_usage(&v))
}

/// <p>智能体要「深度思考过程可见」就靠它：模型的每一段话边说边到界面，
/// 工具调用照样能在循环里拿到完整参数。
/// on_delta 返回 false 表示客户端已断开、要求中止：回调里检测 SSE 发送失败后返回
/// false，本函数立即停止读上游，避免"用户早就关了页面，后端还在烧 token 读完整段"。
pub fn chat_tools_stream(
    model: &ModelEntry,
    system: &str,
    messages: &[Value],
    tools: &Value,
    mut on_delta: impl FnMut(&str) -> bool,
    mut on_reason: impl FnMut(&str) -> bool,
) -> XResult<Value> {
    let url = endpoint(&model.base_url, "/chat/completions");
    let mut all: Vec<Value> = Vec::new();
    let system = system.trim();
    if !system.is_empty() {
        all.push(json!({ "role": "system", "content": system }));
    }
    all.extend(messages.iter().cloned());
    let mut body = request_body(model, Value::Array(all), true);
    if !tools.is_null() {
        body["tools"] = tools.clone();
        body["tool_choice"] = json!("auto");
    }
    body["stream_options"] = json!({ "include_usage": true });
    let response = post_chat("智能体", &url, model, &mut body, "text/event-stream")?;

    let reader = BufReader::new(response.into_reader());
    let mut content = String::new();
    let mut usage: Option<TokenUsage> = None;
    // index -> (id, name, arguments)：同一轮里可能并列多个工具调用
    let mut calls: Vec<(String, String, String)> = Vec::new();
    // SSE 规范允许一个事件用多个 data: 行（长行折行 / pretty-print JSON）：
    // 按行逐条 from_str 会把每一段都当半截 JSON 丢掉。按空行分帧、同帧 data 行拼接。
    let mut sse_data: Vec<String> = Vec::new();
    for line in reader.lines() {
        let line = line.map_err(|e| XError::internal(format!("读取模型流失败：{e}")))?;
        let line = line.trim_end_matches(['\r', '\n']);
        if line.is_empty() {
            if let Some(payload) = take_sse_frame(&mut sse_data) {
                if payload == "[DONE]" { break }
                if !handle_sse_payload(&payload, &mut content, &mut usage, &mut calls, &mut on_delta, &mut on_reason)? { break }
            }
            continue;
        }
        if let Some(rest) = line.strip_prefix("data:") {
            sse_data.push(rest.trim_start().to_string());
        }
        // 其他行（event:/id:/: 注释）按规范忽略
    }
    // 流结束可能没有末尾空行，把残留的一帧也处理掉
    if let Some(payload) = take_sse_frame(&mut sse_data) {
        if payload != "[DONE]" {
            let _ = handle_sse_payload(&payload, &mut content, &mut usage, &mut calls, &mut on_delta, &mut on_reason)?;
        }
    }

    fn handle_sse_payload(
        payload: &str,
        content: &mut String,
        usage: &mut Option<TokenUsage>,
        calls: &mut Vec<(String, String, String)>,
        on_delta: &mut impl FnMut(&str) -> bool,
        on_reason: &mut impl FnMut(&str) -> bool,
    ) -> XResult<bool> {
        let value: Value = match serde_json::from_str(payload) {
            Ok(value) => value,
            Err(e) => {
                // 解析失败不能静默吞：记下原文，方便排查网关返回的怪帧
                tracing::warn!("模型流里有一帧不是合法 JSON，已跳过：{e}；原文={}", &payload[..payload.len().min(500)]);
                return Ok(true);
            }
        };
        if let Some(seen) = parse_usage(&value) {
            *usage = Some(seen);
        }
        let Some(delta) = value
            .get("choices")
            .and_then(Value::as_array)
            .and_then(|choices| choices.first())
            .and_then(|choice| choice.get("delta"))
        else {
            return Ok(true);
        };
        // 推理模型的「思考过程」：DeepSeek 用 reasoning_content，部分网关用 reasoning。
        // 单独走 on_reason 推送（前端渲染进深度思考块），绝不混进正文 content。
        if let Some(think) = delta
            .get("reasoning_content")
            .or_else(|| delta.get("reasoning"))
            .and_then(Value::as_str)
        {
            if !think.is_empty() && !on_reason(think) {
                return Ok(false);
            }
        }
        if let Some(text) = delta.get("content").and_then(Value::as_str) {
            if !text.is_empty() {
                content.push_str(text);
                if !on_delta(text) { return Ok(false) }
            }
        }
        if let Some(items) = delta.get("tool_calls").and_then(Value::as_array) {
            for item in items {
                // 兼容不带 index 的 OpenAI 兼容网关：优先按 id 定位同一个调用。
                // 原来一律 unwrap_or(0)，多次调用全挤进 slot 0，name/args 被拼成一坨。
                let id = item.get("id").and_then(Value::as_str).filter(|s| !s.is_empty());
                let index = item
                    .get("index")
                    .and_then(Value::as_u64)
                    .map(|n| n as usize)
                    .or_else(|| id.and_then(|id| calls.iter().position(|c| c.0 == id)))
                    .unwrap_or_else(|| {
                        // 既无 index 也无 id：找第一个还没拿到名字的空槽，按到达顺序排
                        calls.iter().position(|c| c.1.is_empty()).unwrap_or(calls.len())
                    });
                while calls.len() <= index {
                    calls.push((String::new(), String::new(), String::new()));
                }
                let slot = &mut calls[index];
                if let Some(id) = id {
                    slot.0 = id.to_string();
                }
                if let Some(function) = item.get("function") {
                    if let Some(name) = function.get("name").and_then(Value::as_str) {
                        if !name.is_empty() {
                            slot.1.push_str(name);
                        }
                    }
                    if let Some(args) = function.get("arguments").and_then(Value::as_str) {
                        slot.2.push_str(args);
                    }
                }
            }
        }
        Ok(true)
    }
    if content.trim().is_empty() && calls.iter().all(|(_, name, _)| name.is_empty()) {
        return Err(XError::internal("模型既没有内容也没有工具调用（流式响应为空）"));
    }
    let tool_calls: Vec<Value> = calls
        .into_iter()
        .filter(|(_, name, _)| !name.is_empty())
        .enumerate()
        .map(|(index, (id, name, args))| {
            json!({
                "id": if id.is_empty() { format!("call_{index}") } else { id },
                "type": "function",
                "function": {
                    "name": name,
                    "arguments": if args.trim().is_empty() { "{}".to_string() } else { args },
                }
            })
        })
        .collect();
    record_usage(model, usage);
    Ok(json!({
        "role": "assistant",
        "content": content,
        "tool_calls": tool_calls,
        // 用量随消息带回去：智能体一轮多调几次模型，汇总由调用方自己算
        "usage": usage,
    }))
}

/// 流式对话：每收到一个增量就回调一次（**阻塞**，调用方负责放到 blocking 线程里）。
/// on_delta 返回 false 表示客户端断开，立即停止读上游（不再白烧 token）。
pub fn chat_stream(
    model: &ModelEntry,
    system: &str,
    messages: &[Msg],
    mut on_delta: impl FnMut(&str) -> bool,
) -> XResult<Option<TokenUsage>> {
    let url = endpoint(&model.base_url, "/chat/completions");
    let mut body = request_body(model, messages_json(system, messages), true);
    // 让上游在**流末尾**追加一个只含 usage 的分片（OpenAI 兼容协议）。
    // 不认这个字段的服务端会忽略它 —— 那时就只有调用次数、没有 token 数（如实显示"未提供"）。
    body["stream_options"] = json!({ "include_usage": true });
    let response = post_chat("对话", &url, model, &mut body, "text/event-stream")?;

    let reader = BufReader::new(response.into_reader());
    let mut produced = false;
    // 流末那一帧的 usage（见上面的 stream_options）
    let mut usage: Option<TokenUsage> = None;
    // 与 chat_tools_stream 同口径：按空行分帧、同帧多行 data 拼接，
    // 别把 SSE 折行产生的半截 JSON 静默丢掉（token 计数也会跟着偏少）。
    let mut sse_data: Vec<String> = Vec::new();
    let mut cancelled = false;
    for line in reader.lines() {
        let line = line.map_err(|e| XError::internal(format!("读取模型流失败：{e}")))?;
        let line = line.trim_end_matches(['\r', '\n']);
        if line.is_empty() {
            if let Some(payload) = take_sse_frame(&mut sse_data) {
                if payload == "[DONE]" { break }
                if let Some(text) = chat_frame_text(&payload) {
                    produced = true;
                    if !on_delta(&text) { cancelled = true; break }
                }
                if let Some(seen) = parse_usage_str(&payload) { usage = Some(seen) }
            }
            continue;
        }
        if let Some(rest) = line.strip_prefix("data:") {
            sse_data.push(rest.trim_start().to_string());
        }
    }
    if let Some(payload) = take_sse_frame(&mut sse_data) {
        if payload != "[DONE]" {
            if let Some(text) = chat_frame_text(&payload) {
                produced = true;
                if !on_delta(&text) { cancelled = true }
            }
            if let Some(seen) = parse_usage_str(&payload) { usage = Some(seen) }
        }
    }
    if cancelled {
        // 客户端已断开：不再 record_usage（那半截回答用户没看到，不计入用量明细也无所谓）；
        // 返回 Ok(usage) 让调用方按正常收尾，但调用方应通过自己回调里的断开标志跳过落库。
        return Ok(usage);
    }
    if !produced {
        return Err(XError::internal("模型没有返回任何内容（流式响应为空）"));
    }
    record_usage(model, usage);
    Ok(usage)
}

/// 向量化（知识库用）。返回与输入一一对应的向量。
pub fn embed(model: &ModelEntry, texts: &[String]) -> XResult<Vec<Vec<f32>>> {
    if texts.is_empty() {
        return Ok(Vec::new());
    }
    // 兜底：即使调用方绕过了 embedding_model() 的过滤，隐私模式下也不许把文档发出去。
    // 知识库文档走 /embeddings 出门，性质与对话完全一样 —— 这条以前是缺的。
    if load().privacy_mode == "localOnly" && !is_local(&model.base_url) {
        return Err(XError::bad_request(format!(
            "当前为「仅本地模型」隐私模式，已阻止把知识库文档发给外部向量服务：{}",
            model.base_url
        )));
    }
    let url = endpoint(&model.base_url, "/embeddings");
    let mut out: Vec<Vec<f32>> = Vec::with_capacity(texts.len());
    for chunk in texts.chunks(EMBED_BATCH) {
        let body = json!({ "model": model.model, "input": chunk });
        let response = ureq::post(&url)
            .timeout(TIMEOUT)
            .set("Content-Type", "application/json")
            .set("Authorization", &format!("Bearer {}", model.api_key))
            .send_string(&body.to_string())
            .map_err(describe)?;
        let text = read_body(response)?;
        let value: Value = serde_json::from_str(&text)
            .map_err(|e| XError::internal(format!("向量服务返回的不是 JSON：{e}")))?;
        let data = value.get("data").and_then(Value::as_array).ok_or_else(|| {
            XError::internal(format!(
                "向量服务返回里没有 data 字段（原始响应前 300 字：{}）",
                text.chars().take(300).collect::<String>()
            ))
        })?;
        for item in data {
            let vector = item
                .get("embedding")
                .and_then(Value::as_array)
                .map(|values| {
                    values
                        .iter()
                        .map(|value| value.as_f64().unwrap_or(0.0) as f32)
                        .collect::<Vec<f32>>()
                })
                .unwrap_or_default();
            out.push(vector);
        }
    }
    Ok(out)
}

/// 有没有能向量化的模型（知识库的「向量模式」要用）。
pub fn embedding_model(preferred: Option<&str>) -> Option<ModelEntry> {
    let settings = load();
    // 隐私模式对向量模型同样生效：知识库文档走 /embeddings 出去也是数据出境。
    // 以前这里完全没看 privacy_mode —— 开着「仅本地模型」照样把文档发给云端。
    let local_only = settings.privacy_mode == "localOnly";
    let allowed = |model: &ModelEntry| !local_only || is_local(&model.base_url);
    if let Some(id) = preferred.filter(|id| !id.trim().is_empty()) {
        if let Some(model) = settings
            .models
            .iter()
            .find(|model| model.id == id && usable(model).is_some() && allowed(model))
        {
            return Some(model.clone());
        }
    }
    settings
        .models
        .iter()
        .find(|model| usable(model).is_some() && model.embedding && allowed(model))
        .cloned()
}

// ------------------------------------------------------------------ 用量

/// 账本里「今天」的键：本地日期串（与老文件里的键格式一致，导入时对得上）。
fn usage_day() -> String {
    chrono::Local::now().format("%Y-%m-%d").to_string()
}

/// 用量账本里「按模型」的键：优先 API 的 `model` 串（那才是真正发出去的名字），
/// 空则退回配置里的展示名，都没有就给个占位。
fn usage_model_key(model: &ModelEntry) -> String {
    let api = model.model.trim();
    if !api.is_empty() {
        return api.to_string();
    }
    let name = model.name.trim();
    if !name.is_empty() {
        return name.to_string();
    }
    "未命名模型".to_string()
}

/// 记一次调用。失败不影响主流程 —— 用量统计不该把一次回答搞失败。
///
/// 两级计数（当天 / 当天+模型）现在是两张表，各自一句 UPSERT；
/// token 只在上游回了 usage 时才累加 —— 没回就只累加次数，绝不按字数估算。
fn record_usage(model: &ModelEntry, usage: Option<TokenUsage>) {
    let Some(store) = dbmind_core::global_store() else {
        return;
    };
    let (prompt_tokens, completion_tokens, total_tokens) = match usage {
        Some(usage) => (usage.prompt_tokens, usage.completion_tokens, usage.total_tokens),
        None => (0, 0, 0),
    };
    let _ = store.bump_ai_usage(
        &usage_model_key(model),
        &usage_day(),
        prompt_tokens,
        completion_tokens,
        total_tokens,
    );
}

/// `GET /api/ai/usage?days=30` —— 按天的调用次数 + 同窗口的模型汇总。
///
/// 模型维度现在是 SQL 里的 GROUP BY（总 token 降序、并列按次数降序），
/// 以前要在内存里把「模型 → 日期 → 计数」两层对象整个遍历一遍才算得出来。
pub fn usage(days: u64) -> Value {
    let limit = days.clamp(1, 365);
    let today = chrono::Local::now().date_naive();
    let from = (today - chrono::Duration::days(limit as i64 - 1))
        .format("%Y-%m-%d")
        .to_string();

    let Some(store) = dbmind_core::global_store() else {
        return empty_usage(limit);
    };
    let recorded: std::collections::HashMap<String, u64> = store
        .ai_usage_days(&from)
        .unwrap_or_default()
        .into_iter()
        .collect();

    // 逐天补齐：没有记录的日子也要给 0 —— 界面画的是一条连续的曲线，
    // 缺天补 0 与「这天真的一次都没调」在图上本来就该长得一样。
    let mut series: Vec<Value> = Vec::new();
    let mut total = 0u64;
    for offset in (0..limit).rev() {
        let key = (today - chrono::Duration::days(offset as i64))
            .format("%Y-%m-%d")
            .to_string();
        let calls = recorded.get(&key).copied().unwrap_or(0);
        total += calls;
        series.push(json!({ "date": key, "calls": calls }));
    }

    let models: Vec<Value> = store
        .ai_usage_models(&from)
        .unwrap_or_default()
        .into_iter()
        .filter(|row| row.calls > 0 || row.total_tokens > 0)
        .map(|row| {
            json!({
                "model": row.model_key,
                "calls": row.calls,
                // 前端「日均调用」= calls / activeDays（活跃天为 0 时由前端显示 —）
                "activeDays": row.active_days,
                "promptTokens": row.prompt_tokens,
                "completionTokens": row.completion_tokens,
                "totalTokens": row.total_tokens,
            })
        })
        .collect();

    json!({ "days": series, "total": total, "window": limit, "models": models })
}

/// 没有主库时的形状：与有主库时**完全一致**，只是全是 0（界面不用分情况处理）。
fn empty_usage(limit: u64) -> Value {
    let today = chrono::Local::now().date_naive();
    let mut series: Vec<Value> = Vec::new();
    for offset in (0..limit).rev() {
        let key = (today - chrono::Duration::days(offset as i64))
            .format("%Y-%m-%d")
            .to_string();
        series.push(json!({ "date": key, "calls": 0 }));
    }
    json!({ "days": series, "total": 0, "window": limit, "models": [] })
}

/// 追加一条审计记录（`auditEnabled` 打开时）。
// ---------------------------------------------------------------- 月度预算

/// 预算闸门的结论 —— 三种结果对应三种产品行为：照常 / 降级 / 拒绝。
///
/// 「看得见」和「管得住」是两件事：`/api/ai/usage` 一直在报数字，但调用链上
/// 没有任何一处读它，于是超了预算照样全量跑（还带着表结构 + 记忆 + 知识库）。
/// 这个闸门就是那个缺失的读取点。
pub enum BudgetGate {
    Ok,
    /// 超了但允许降级：不注入上下文（可选换便宜模型）继续回答
    Downgrade {
        used: u64,
        limit: u64,
    },
    /// 超了且不允许降级：直接报错，把选择权交回用户
    Blocked {
        used: u64,
        limit: u64,
    },
}

#[derive(Clone, Default)]
pub struct BudgetInfo {
    pub used: u64,
    /// 0 = 不限
    pub limit: u64,
    pub downgrade: bool,
    pub cheap_model: Option<String>,
}

/// 预算与本月用量（界面展示与闸门共用同一份口径，避免两处算法各说各话）。
pub fn budget_info() -> BudgetInfo {
    let Some(store) = dbmind_core::global_store() else {
        return BudgetInfo::default();
    };
    BudgetInfo {
        used: store.ai_usage_month_tokens().unwrap_or(0),
        limit: store
            .get_usize_setting(dbmind_core::Store::KEY_AI_BUDGET_MONTHLY, 0)
            .unwrap_or(0) as u64,
        // 默认允许降级：宁可回答得糙一点，也别在月中直接把人挡在门外
        downgrade: store
            .get_bool_setting(dbmind_core::Store::KEY_AI_BUDGET_DOWNGRADE, true)
            .unwrap_or(true),
        cheap_model: store
            .get_setting(dbmind_core::Store::KEY_AI_BUDGET_CHEAP_MODEL)
            .ok()
            .flatten()
            .filter(|value| !value.trim().is_empty()),
    }
}

pub fn budget_gate() -> BudgetGate {
    let info = budget_info();
    if info.limit == 0 || info.used < info.limit {
        return BudgetGate::Ok;
    }
    if info.downgrade {
        BudgetGate::Downgrade {
            used: info.used,
            limit: info.limit,
        }
    } else {
        BudgetGate::Blocked {
            used: info.used,
            limit: info.limit,
        }
    }
}

/// 预算闸门 + 模型选择：降级时优先用「便宜模型」，配错了就退回 auto。
///
/// 为什么不直接返回错误：`cheapModel` 是用户手填的 id，删掉那个模型之后
/// 整个 AI 会突然不可用 —— 宁可退回 auto，也不让一个配置残渣造成全站故障。
pub fn resolve_with_budget(wanted: Option<&str>, downgraded: bool) -> XResult<ModelEntry> {
    if downgraded {
        if let Some(cheap) = budget_info().cheap_model {
            if let Ok(model) = resolve(Some(&cheap)) {
                return Ok(model);
            }
        }
        return resolve(None);
    }
    resolve(wanted)
}

/// 预算超限的拒绝文案（前端会原样展示，所以写清楚「去哪儿改」）。
pub fn budget_block_message(used: u64, limit: u64) -> String {
    format!(
        "本月 AI 用量已达上限（{used} / {limit} tokens）。可在「设置 → 安全与会话 → \
         AI 月度 token 上限」调高上限，或把「超限后怎么处理」改为降级回答。"
    )
}

pub fn audit(kind: &str, prompt: &str) {
    let Some(store) = dbmind_core::global_store() else {
        return;
    };
    if !load().audit_enabled {
        return;
    }
    let text: String = prompt.chars().take(4000).collect();
    let _ = store.insert_ai_audit(kind, &text);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_hosts_cover_lan_not_just_loopback() {
        // 自己内网起的模型必须放行 —— 以前只认 localhost/127.0.0.1，这些全被误杀
        for url in [
            "http://localhost:11434/v1",
            "http://127.0.0.1:8000/v1",
            "http://[::1]:8000/v1",
            "http://192.168.1.20:11434",
            "http://10.1.2.3:8000/v1",
            "http://172.20.0.5:8000",
            "http://llm.corp.local/v1",
            "http://ai.internal",
            "http://host.docker.internal:11434",
        ] {
            assert!(is_local(url), "{url} 应当算本地/内网");
        }
    }

    #[test]
    fn public_hosts_are_not_local() {
        for url in [
            "https://api.deepseek.com/v1",
            "https://api.openai.com/v1",
            "http://8.8.8.8:8000",
            // 关键回归：以前写成 contains("127.0.0.1")，这种域名会被误判成本地
            "https://evil.example.com/?u=127.0.0.1",
        ] {
            assert!(!is_local(url), "{url} 不该被当成内网");
        }
    }

    #[test]
    fn host_is_parsed_not_substring_matched() {
        assert_eq!(
            host_of("http://user:pass@10.0.0.2:8080/v1").as_deref(),
            Some("10.0.0.2")
        );
        assert_eq!(host_of("http://[::1]:9000").as_deref(), Some("::1"));
        // 端口不能混进 host，否则 "127.0.0.1:80" 会解析失败
        assert_eq!(host_of("127.0.0.1:8080").as_deref(), Some("127.0.0.1"));
    }
}
