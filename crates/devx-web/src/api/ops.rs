//! 平台「运维 → 服务器」HTTP 接口（`/api/ops/*`）。
//!
//! 设计要点：
//! - 所有 SQLite / SSH 阻塞操作都进 blocking 线程池（与项目内其它接口一致）；
//! - AI 只负责出计划（`POST /hosts/{id}/plans`），每一条步骤落库为 `pending`，
//!   必须由用户调 `.../steps/{sid}/approve` 才会真正执行 —— 默认没有任何
//!   「AI 直接跑命令」的通道；
//! - 手动终端（`/exec`）是用户自己的操作，但同样写审计。

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Instant;

use axum::body::{Body, Bytes};
use axum::extract::ws::{Message, WebSocket};
use axum::extract::{DefaultBodyLimit, Path, Query, State, WebSocketUpgrade};
use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use futures_util::{SinkExt, StreamExt};
use devx_core::ops::{
    classify_risk, complete_terminal, delete_host_path, exec_on_host, exec_terminal_command, forget_terminal_sessions, host_ports, is_windows_os, kill_process, list_host_files,
    list_processes, list_services, logs_of_host, make_host_dir, normalize_group_path,
    normalize_remote_path, open_ops_pty, overview_of_host, parse_plan_json, read_host_file, rename_host_path,
    service_action, test_probe_command, trend_of_host, write_host_file, OpsAskProbe, OpsCompletion, OpsExecResult, OpsHost, OpsHostInput,
    OpsHostSecret, OpsRun, OpsStep, OpsStepDraft, OpsUsage, OPS_FILE_TRANSFER_LIMIT,
};
use devx_core::ops_metrics::metrics_of_host;
use devx_core::ops_rdp::{cleanup_rdp, diagnose_credssp, is_rdp_host, options_from_value, probe_rdp, start_rdp};
use devx_core::{DevXEngine, DevXError, ErrorCode};
use serde::Deserialize;
use serde_json::{json, Value};

use crate::api::ai::{config, run_blocking};
use crate::api::blocking;
use crate::api::error::{XError, XResult};
use crate::AppState;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/ops/hosts", get(list_hosts).post(create_host))
        .route(
            "/api/ops/hosts/{id}",
            get(get_host).put(update_host).delete(delete_host),
        )
        .route("/api/ops/hosts/test", post(test_host_draft))
        .route("/api/ops/hosts/{id}/test", post(test_host))
        .route("/api/ops/hosts/{id}/group", put(host_move_group))
        .route("/api/ops/groups/rename", post(host_group_rename))
        .route("/api/ops/groups/delete", post(host_group_delete))
        .route("/api/ops/hosts/{id}/rdp", post(start_rdp_session))
        .route("/api/ops/hosts/{id}/rdp/cleanup", post(cleanup_rdp_session))
        .route("/api/ops/hosts/{id}/rdp/options", put(set_rdp_options))
        .route("/api/ops/hosts/{id}/rdp/web", post(crate::api::rdp_web::web_info))
        .route("/api/ops/hosts/{id}/rdp/ws", get(crate::api::rdp_web::web_ws))
        .route("/api/ops/hosts/{id}/rdp/credssp", get(crate::api::rdp_web::credssp_status))
        .route("/api/ops/hosts/{id}/overview", get(overview_host))
        .route("/api/ops/hosts/{id}/trend", get(trend_host))
        .route("/api/ops/hosts/{id}/metrics", get(host_metrics))
        .route("/api/ops/hosts/{id}/exec", post(exec_command))
        .route("/api/ops/hosts/{id}/pty", get(pty_ws))
        .route("/api/ops/hosts/{id}/complete", post(complete_command))
        .route("/api/ops/hosts/{id}/processes", get(host_processes))
        .route("/api/ops/hosts/{id}/processes/kill", post(host_kill_process))
        .route("/api/ops/hosts/{id}/services", get(host_services))
        .route("/api/ops/hosts/{id}/services/action", post(host_service_action))
        .route("/api/ops/hosts/{id}/ports", get(host_listening_ports))
        .route("/api/ops/hosts/{id}/logs", get(host_logs))
        .route("/api/ops/hosts/{id}/plans", post(create_plan))
        .route("/api/ops/hosts/{id}/plans/stream", post(create_plan_stream))
        .route("/api/ops/hosts/{id}/ask", post(ask_host))
        .route(
            "/api/ops/hosts/{id}/files",
            get(host_file_list)
                .delete(host_file_delete)
                .layer(DefaultBodyLimit::max(FILE_BODY_LIMIT)),
        )
        .route(
            "/api/ops/hosts/{id}/files/content",
            get(host_file_read)
                .put(host_file_write)
                .layer(DefaultBodyLimit::max(FILE_BODY_LIMIT)),
        )
        .route("/api/ops/hosts/{id}/files/download", get(host_file_download))
        .route("/api/ops/hosts/{id}/files/mkdir", post(host_file_mkdir))
        .route("/api/ops/hosts/{id}/files/rename", post(host_file_rename))
        .route("/api/ops/runs", get(list_runs).delete(clear_runs))
        .route("/api/ops/runs/{id}", get(get_run).delete(delete_run))
        .route(
            "/api/ops/runs/{id}/steps/{step_id}/approve",
            post(approve_step),
        )
        .route(
            "/api/ops/runs/{id}/steps/{step_id}/reject",
            post(reject_step),
        )
        .route("/api/ops/audit", get(list_audit))
        .route("/api/ops/settings", get(get_settings).put(put_settings))
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct RunQuery {
    host_id: Option<String>,
    limit: Option<usize>,
}

#[derive(Deserialize, Default)]
struct AuditQuery {
    limit: Option<usize>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct FileQuery {
    path: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct FilePathReq {
    path: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct FileRenameReq {
    from: String,
    to: String,
}

/// 文件上传/在线写入的请求体上限（正文上限 = 文件上限 + 余量）。
const FILE_BODY_LIMIT: usize = OPS_FILE_TRANSFER_LIMIT as usize + 64 * 1024;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ExecReq {
    command: String,
    timeout_ms: Option<u64>,
    #[serde(default)]
    cwd: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CompleteReq {
    #[serde(default)]
    token: String,
    #[serde(default)]
    command: Option<String>,
    #[serde(default)]
    cwd: Option<String>,
    #[serde(default)]
    home: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PlanReq {
    goal: String,
    lang: Option<String>,
    /// 自动执行非高风险步骤，遇到 destructive 停下等用户「允许/拒绝」。
    #[serde(default)]
    auto_run: Option<bool>,
    /// 指定模型 id；空 / "auto" 由后端自动挑选。
    #[serde(default)]
    model_id: Option<String>,
    /// 之前的对话轮次（`[{role, content}]`）：服务器 AI 多轮续聊
    #[serde(default)]
    history: Vec<config::Msg>,
    /// 更早对话的压缩摘要
    #[serde(default)]
    summary: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AskReq {
    question: String,
    lang: Option<String>,
    /// 指定模型 id；空 / "auto" 由后端自动挑选。
    #[serde(default)]
    model_id: Option<String>,
    #[serde(default)]
    history: Vec<config::Msg>,
    #[serde(default)]
    summary: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct ProcessQuery {
    sort: Option<String>,
    limit: Option<usize>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct LogQuery {
    lines: Option<usize>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct KillProcessReq {
    pid: u32,
    signal: Option<String>,
}

#[derive(Deserialize)]
struct ServiceActionReq {
    unit: String,
    action: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct HostGroupReq {
    group: String,
}

#[derive(Deserialize)]
struct GroupRenameReq {
    from: String,
    to: String,
}

#[derive(Deserialize)]
struct GroupDeleteReq {
    path: String,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct SettingsPatch {
    read_only_auto_run: Option<bool>,
    host_groups: Option<Vec<String>>,
    host_pins: Option<Vec<String>>,
}

fn not_found_host() -> DevXError {
    DevXError::new(ErrorCode::ConnNotFound, "主机不存在")
}

fn truncate_text(text: &str, max_chars: usize) -> String {
    let flat = text.replace(['\r', '\n'], " ");
    if flat.chars().count() <= max_chars {
        flat
    } else {
        let mut out: String = flat.chars().take(max_chars).collect();
        out.push('…');
        out
    }
}

fn host_secret(engine: &DevXEngine, id: &str) -> devx_core::Result<OpsHostSecret> {
    engine
        .store()
        .ops_get_host_secret(id)?
        .ok_or_else(not_found_host)
}

// ------------------------------------------------------------------ 主机

async fn list_hosts(State(state): State<AppState>) -> XResult<Json<Value>> {
    let engine = state.engine();
    let hosts: Vec<OpsHost> = blocking(move || engine.store().ops_list_hosts()).await?;
    Ok(Json(serde_json::to_value(hosts)?))
}

async fn get_host(State(state): State<AppState>, Path(id): Path<String>) -> XResult<Json<Value>> {
    let engine = state.engine();
    let host = blocking(move || {
        engine
            .store()
            .ops_get_host(&id)?
            .ok_or_else(not_found_host)
    })
    .await?;
    Ok(Json(serde_json::to_value(host)?))
}

async fn create_host(
    State(state): State<AppState>,
    Json(input): Json<OpsHostInput>,
) -> XResult<Json<Value>> {
    let engine = state.engine();
    let host = blocking(move || {
        let store = engine.store();
        let host = store.ops_save_host(&input, None)?;
        let _ = store.ops_audit_add(
            "host.create",
            &host.name,
            &format!("{}@{}:{}", host.username, host.host, host.port),
            true,
        );
        Ok(host)
    })
    .await?;
    Ok(Json(serde_json::to_value(host)?))
}

async fn update_host(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(input): Json<OpsHostInput>,
) -> XResult<Json<Value>> {
    let engine = state.engine();
    let host = blocking(move || {
        let store = engine.store();
        let host = store.ops_save_host(&input, Some(&id))?;
        forget_terminal_sessions(&host.id);
        let _ = store.ops_audit_add(
            "host.update",
            &host.name,
            &format!("{}@{}:{}", host.username, host.host, host.port),
            true,
        );
        Ok(host)
    })
    .await?;
    Ok(Json(serde_json::to_value(host)?))
}

async fn delete_host(State(state): State<AppState>, Path(id): Path<String>) -> XResult<Json<Value>> {
    let engine = state.engine();
    let deleted = blocking(move || {
        let store = engine.store();
        let name = store
            .ops_get_host(&id)?
            .map(|h| h.name)
            .unwrap_or_else(|| id.clone());
        let ok = store.ops_delete_host(&id)?;
        if ok {
            forget_terminal_sessions(&id);
            let _ = store.ops_audit_add("host.delete", &name, &format!("id={id}"), true);
        }
        Ok(ok)
    })
    .await?;
    Ok(Json(json!({ "ok": deleted })))
}

async fn host_move_group(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(req): Json<HostGroupReq>,
) -> XResult<Json<Value>> {
    let engine = state.engine();
    let group = normalize_group_path(&req.group);
    let host = blocking(move || {
        let store = engine.store();
        let host = store.ops_move_host_group(&id, &group)?;
        let _ = store.ops_audit_add(
            "host.group.move",
            &host.name,
            &format!("=> {}", if host.group.is_empty() { "未分组" } else { &host.group }),
            true,
        );
        Ok(host)
    })
    .await?;
    Ok(Json(serde_json::to_value(host)?))
}

async fn host_group_rename(
    State(state): State<AppState>,
    Json(req): Json<GroupRenameReq>,
) -> XResult<Json<Value>> {
    let engine = state.engine();
    let from_resp = normalize_group_path(&req.from);
    let to_resp = normalize_group_path(&req.to);
    let from = from_resp.clone();
    let to = to_resp.clone();
    let (moved, groups, pins) = blocking(move || {
        let store = engine.store();
        let moved = store.ops_rename_host_group(&from, &to)?;
        let _ = store.ops_audit_add(
            "host.group.rename",
            &from,
            &format!("=> {to}（{moved} 台主机）"),
            true,
        );
        Ok((moved, store.ops_host_groups()?, store.ops_host_pins()?))
    })
    .await?;
    Ok(Json(json!({
        "ok": true,
        "from": from_resp,
        "to": to_resp,
        "moved": moved,
        "hostGroups": groups,
        "hostPins": pins
    })))
}

async fn host_group_delete(
    State(state): State<AppState>,
    Json(req): Json<GroupDeleteReq>,
) -> XResult<Json<Value>> {
    let engine = state.engine();
    let path_resp = normalize_group_path(&req.path);
    let path = path_resp.clone();
    let (moved, groups, pins) = blocking(move || {
        let store = engine.store();
        let moved = store.ops_delete_host_group(&path)?;
        let _ = store.ops_audit_add(
            "host.group.delete",
            &path,
            &format!("{moved} 台主机移至未分组"),
            true,
        );
        Ok((moved, store.ops_host_groups()?, store.ops_host_pins()?))
    })
    .await?;
    Ok(Json(json!({
        "ok": true,
        "path": path_resp,
        "moved": moved,
        "hostGroups": groups,
        "hostPins": pins
    })))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct HostTestDraftReq {
    /// 编辑已有主机时传：表单里留空的口令/私钥沿用库内那份
    id: Option<String>,
    #[serde(flatten)]
    input: OpsHostInput,
}

/// 用表单草稿测连（不落库）：`host/test` 与 `hosts/{id}/test` 共用。
fn run_host_test(engine: &DevXEngine, secret: &OpsHostSecret) -> Value {
    let store = engine.store();
    // RDP 主机走 TCP / X.224 探测，不能拿 SSH banner 去连 3389
    if is_rdp_host(secret) {
        let mut result = match probe_rdp(secret) {
            Ok(p) => json!({
                "ok": p.ok, "message": p.message,
                "viaJump": p.via_jump, "rdpConfirmed": p.rdp_confirmed
            }),
            Err(e) => {
                let mut message = e.message.clone();
                if let Some(detail) = e.detail.as_deref().filter(|d| !d.trim().is_empty()) {
                    message.push('\n');
                    message.push_str(detail);
                }
                json!({ "ok": false, "message": message, "viaJump": false, "rdpConfirmed": false })
            }
        };
        // 探测能连通不代表认证能过：把 Windows 最近因旧版 CredSSP 拦截该主机的原因直接带出来
        if let Some(diag) = diagnose_credssp(secret) {
            if let Some(obj) = result.as_object_mut() {
                obj.insert("warning".into(), json!(diag.message));
                obj.insert(
                    "credssp".into(),
                    json!({
                        "detected": true,
                        "policy": diag.policy,
                        "eventAt": diag.event_at,
                    }),
                );
            }
        }
        let ok = result.get("ok").and_then(Value::as_bool).unwrap_or(false);
        let msg = result.get("message").and_then(Value::as_str).unwrap_or("");
        let _ = store.ops_audit_add(
            "host.test",
            &secret.name,
            &format!("RDP {}@{}:{} => {}", secret.username, secret.host, secret.port, truncate_text(msg, 240)),
            ok,
        );
        return result;
    }
    let exec = exec_on_host(secret, test_probe_command(&secret.os), Some(8_000));
    match exec {
        Ok(out) => {
            let ok = out.exit_code == 0 && out.stdout.contains("devx-ok");
            let message = if ok {
                "连接成功".to_string()
            } else {
                format!("命令返回退出码 {}：{}", out.exit_code, truncate_text(&out.stdout, 200))
            };
            let _ = store.ops_audit_add(
                "host.test",
                &secret.name,
                &format!("{}@{}:{} => {}", secret.username, secret.host, secret.port, message),
                ok,
            );
            json!({ "ok": ok, "message": message })
        }
        Err(err) => {
            let mut message = err.message.clone();
            if let Some(detail) = err.detail.as_deref().filter(|d| !d.trim().is_empty()) {
                message.push('\n');
                message.push_str(detail);
            }
            let _ = store.ops_audit_add(
                "host.test",
                &secret.name,
                &format!("{}@{}:{} => {}", secret.username, secret.host, secret.port, truncate_text(&message, 240)),
                false,
            );
            json!({ "ok": false, "message": message })
        }
    }
}

async fn test_host(State(state): State<AppState>, Path(id): Path<String>) -> XResult<Json<Value>> {
    let engine = state.engine();
    let started = Instant::now();
    let result = blocking(move || {
        let secret = host_secret(&engine, &id)?;
        let mut value = run_host_test(&engine, &secret);
        if let Some(obj) = value.as_object_mut() {
            obj.insert("durationMs".to_string(), json!(started.elapsed().as_millis() as u64));
        }
        Ok(value)
    })
    .await?;
    Ok(Json(result))
}

async fn test_host_draft(
    State(state): State<AppState>,
    Json(req): Json<HostTestDraftReq>,
) -> XResult<Json<Value>> {
    let engine = state.engine();
    let started = Instant::now();
    let result = blocking(move || {
        let store = engine.store();
        let existing_id = req.id.as_deref().map(str::trim).filter(|s| !s.is_empty());
        let secret = store.ops_secret_for_input(&req.input, existing_id)?;
        let mut value = run_host_test(&engine, &secret);
        if let Some(obj) = value.as_object_mut() {
            obj.insert("durationMs".to_string(), json!(started.elapsed().as_millis() as u64));
        }
        Ok(value)
    })
    .await?;
    Ok(Json(result))
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct RdpStartReq {
    /// 临时覆盖主机已保存的 RDP 显示预设（只传需要覆盖的字段即可）。
    options: Option<Value>,
}

async fn start_rdp_session(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(req): Json<RdpStartReq>,
) -> XResult<Json<Value>> {
    let engine = state.engine();
    let result = blocking(move || {
        let secret = host_secret(&engine, &id)?;
        if !is_rdp_host(&secret) {
            return Err(DevXError::new(ErrorCode::ConnInvalid, "该主机不是 RDP 桌面连接"));
        }
        let mut merged = secret.rdp_options.clone();
        if !merged.is_object() {
            merged = json!({});
        }
        if let (Some(map), Some(patch)) = (merged.as_object_mut(), req.options.as_ref().and_then(Value::as_object)) {
            for (k, v) in patch {
                map.insert(k.clone(), v.clone());
            }
        }
        let opts = options_from_value(Some(&merged));
        let session = start_rdp(&secret, &opts)?;
        let _ = engine.store().ops_audit_add(
            "host.rdp",
            &secret.name,
            &format!("RDP {}@{}:{} => {}", secret.username, secret.host, secret.port, session.message),
            true,
        );
        Ok(serde_json::to_value(session)?)
    })
    .await?;
    Ok(Json(result))
}

async fn cleanup_rdp_session(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> XResult<Json<Value>> {
    let engine = state.engine();
    let result = blocking(move || {
        let secret = host_secret(&engine, &id)?;
        let message = cleanup_rdp(&secret)?;
        Ok(json!({ "ok": true, "message": message }))
    })
    .await?;
    Ok(Json(result))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RdpOptionsReq {
    rdp_options: Value,
}

/// 只保存主机的 RDP 显示/重定向预设，避免详情面板为了存设置去重发整份主机表单。
async fn set_rdp_options(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(req): Json<RdpOptionsReq>,
) -> XResult<Json<Value>> {
    let engine = state.engine();
    let host = blocking(move || {
        let store = engine.store();
        let host = store.ops_set_rdp_options(&id, &req.rdp_options)?;
        let _ = store.ops_audit_add("host.rdp.options", &host.name, "更新 RDP 显示与重定向设置", true);
        Ok(host)
    })
    .await?;
    Ok(Json(serde_json::to_value(host)?))
}

async fn overview_host(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> XResult<Json<Value>> {
    let engine = state.engine();
    let overview = blocking(move || {
        let secret = host_secret(&engine, &id)?;
        overview_of_host(&secret)
    })
    .await?;
    Ok(Json(serde_json::to_value(overview)?))
}

async fn trend_host(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> XResult<Json<Value>> {
    let engine = state.engine();
    let trend = blocking(move || {
        let secret = host_secret(&engine, &id)?;
        trend_of_host(&secret)
    })
    .await?;
    Ok(Json(serde_json::to_value(trend)?))
}

#[derive(Deserialize)]
struct MetricsQuery {
    kind: String,
}

async fn host_metrics(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(q): Query<MetricsQuery>,
) -> XResult<Json<Value>> {
    let kind = q.kind.trim().to_lowercase();
    if !["cpu", "memory", "network", "disk", "gpu"].contains(&kind.as_str()) {
        return Err(XError::bad_request("kind 必须为 cpu / memory / network / disk / gpu"));
    }
    let engine = state.engine();
    let value = blocking(move || {
        let secret = host_secret(&engine, &id)?;
        if is_rdp_host(&secret) {
            return Err(DevXError::new(
                ErrorCode::ConnInvalid,
                "该主机为 RDP 桌面连接，不支持 SSH 指标采集",
            ));
        }
        metrics_of_host(&secret, &kind)
    })
    .await?;
    Ok(Json(value))
}

async fn exec_command(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(req): Json<ExecReq>,
) -> XResult<Json<Value>> {
    let command = req.command.trim().to_string();
    if command.is_empty() {
        return Err(XError::bad_request("命令不能为空"));
    }
    let timeout_ms = req.timeout_ms;
    let cwd = req.cwd;
    let engine = state.engine();
    let result: OpsExecResult = blocking(move || {
        let store = engine.store();
        let secret = host_secret(&engine, &id)?;
        match exec_terminal_command(&secret, &command, cwd.as_deref(), timeout_ms) {
            Ok(out) => {
                let _ = store.ops_audit_add(
                    "host.exec",
                    &secret.name,
                    &format!(
                        "{} => exit {} ({} ms)",
                        truncate_text(&command, 180),
                        out.exit_code,
                        out.duration_ms
                    ),
                    out.exit_code == 0,
                );
                Ok(out)
            }
            Err(err) => {
                let detail = err
                    .detail
                    .as_deref()
                    .map(|d| format!("{}\n{}", err.message, d))
                    .unwrap_or_else(|| err.message.clone());
                let _ = store.ops_audit_add(
                    "host.exec",
                    &secret.name,
                    &format!("{} => {}", truncate_text(&command, 180), truncate_text(&detail, 240)),
                    false,
                );
                Err(err)
            }
        }
    })
    .await?;
    Ok(Json(serde_json::to_value(result)?))
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct PtyQuery {
    cols: Option<u32>,
    rows: Option<u32>,
    /// 1 = 丢弃缓存的常驻 PTY 会话，重新建一条 SSH 会话（页签右键「重新连接」）
    fresh: Option<u8>,
}

/// XShell 风格交互式终端：WebSocket 双向透传原始字节到远端真 PTY。
/// 前端用 xterm.js 渲染输出、把击键原样发来；服务端不解释任何 ANSI，只做转发。
async fn pty_ws(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(q): Query<PtyQuery>,
    ws: WebSocketUpgrade,
) -> Response {
    let engine = state.engine();
    let cols = q.cols.unwrap_or(120);
    let rows = q.rows.unwrap_or(32);
    let fresh = q.fresh.unwrap_or(0) != 0;
    ws.on_upgrade(move |socket| async move {
        if let Err(err) = serve_pty(socket, engine, id, cols, rows, fresh).await {
            tracing::warn!("pty websocket: {}", err);
        }
    })
}

async fn serve_pty(
    socket: WebSocket,
    engine: Arc<DevXEngine>,
    id: String,
    cols: u32,
    rows: u32,
    fresh: bool,
) -> Result<(), String> {
    if fresh {
        devx_core::ops::forget_pty_sessions(&id);
    }
    let attached = blocking({
        let engine = Arc::clone(&engine);
        let id = id.clone();
        move || {
            let secret = host_secret(&engine, &id)?;
            let attached = open_ops_pty(&secret, cols, rows)?;
            let _ = engine
                .store()
                .ops_audit_add("host.terminal", &secret.name, "打开交互式终端", true);
            Ok::<_, devx_core::DevXError>(attached)
        }
    })
    .await
    .map_err(|e| format!("{:?}", e))?;

    let devx_core::ops::PtyAttached {
        input_tx,
        output_rx,
        resize_tx,
        alive,
        reused,
    } = attached;
    // 输出是 std::sync::mpsc::Receiver（同步阻塞），放到 blocking 线程里收，再通过
    // tokio unbounded channel 转给异步的 WS 写半边。
    // 前端 banner 以 writeln 结束、光标停在行首；远端 bash 首帧（尤其复用会话补 \r
    // 后）常以 \r\n 开头，会让提示符和 banner 之间多出一条空行（「留缝隙」）。
    // 剥掉输出流最开头的一个 \r\n / \n，让 PS1 紧贴 banner 显示。
    let (out_tx, mut out_rx) = tokio::sync::mpsc::unbounded_channel::<Vec<u8>>();
    tokio::task::spawn_blocking(move || {
        let mut lead_buf: Vec<u8> = Vec::new();
        let mut strip_lead = true;
        while let Ok(chunk) = output_rx.recv() {
            let mut chunk = chunk;
            if strip_lead {
                lead_buf.extend_from_slice(&chunk);
                // 只有首字节是 \r 且还不足以判断时继续攒，避免跨帧的 \r\n 被拆开
                if lead_buf.len() < 2 && lead_buf.first() == Some(&b'\r') {
                    continue;
                }
                if lead_buf.starts_with(b"\r\n") {
                    lead_buf.drain(..2);
                } else if lead_buf.starts_with(b"\n") {
                    lead_buf.drain(..1);
                }
                strip_lead = false;
                chunk = std::mem::take(&mut lead_buf);
            }
            if chunk.is_empty() {
                continue;
            }
            if out_tx.send(chunk).is_err() {
                break;
            }
        }
    });

    // 只在**复用**常驻 PTY 会话时补一个回车让 bash 重显提示符（远端不会重发 PS1，
    // 否则切走再切回终端页会看到一片空白）；首次新建会话 bash -i 自己就会打印
    // PS1，再补回车会多出一行空提示符 —— 这正是用户反馈的「连上好几个空提示符」。
    if reused {
        let kick_tx = input_tx.clone();
        tokio::spawn(async move {
            tokio::time::sleep(std::time::Duration::from_millis(150)).await;
            let _ = kick_tx.send(vec![b'\r']);
        });
    }

    let (mut ws_tx, mut ws_rx) = socket.split();
    let writer = tokio::spawn(async move {
        while let Some(chunk) = out_rx.recv().await {
            if ws_tx.send(Message::Binary(chunk.into())).await.is_err() {
                break;
            }
        }
    });

    while let Some(frame) = ws_rx.next().await {
        match frame {
            Ok(Message::Binary(data)) => {
                if input_tx.send(data.to_vec()).is_err() {
                    break;
                }
            }
            Ok(Message::Text(text)) => {
                // xterm.js 的 onData 发的是 Text 帧（命令行字节原样当字符串），
                // 只有我们自己的 resize 控制帧才是 JSON；其余一律当键盘输入透传。
                let ctrl = serde_json::from_str::<Value>(&text).ok();
                if ctrl.as_ref().and_then(|v| v.get("type").and_then(|x| x.as_str())) == Some("resize") {
                    let c = ctrl.as_ref().and_then(|v| v.get("cols").and_then(|x| x.as_u64())).unwrap_or(cols as u64) as u32;
                    let r = ctrl.as_ref().and_then(|v| v.get("rows").and_then(|x| x.as_u64())).unwrap_or(rows as u64) as u32;
                    let _ = resize_tx.send((c, r));
                } else if input_tx.send(text.as_bytes().to_vec()).is_err() {
                    break;
                }
            }
            Ok(Message::Close(_)) | Err(_) => break,
            _ => {}
        }
    }
    // 前端断开：丢掉输入发送端；常驻 PTY 会话按主机缓存保留（cwd/history 不丢）。
    drop(input_tx);
    drop(resize_tx);
    let _ = alive;
    writer.abort();
    Ok(())
}

async fn complete_command(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(req): Json<CompleteReq>,
) -> XResult<Json<Value>> {
    let engine = state.engine();
    let completion: OpsCompletion = blocking(move || {
        let secret = host_secret(&engine, &id)?;
        complete_terminal(
            &secret,
            &req.token,
            req.command.as_deref(),
            req.cwd.as_deref(),
            req.home.as_deref(),
        )
    })
    .await?;
    Ok(Json(serde_json::to_value(completion)?))
}

// ------------------------------------------------------------------ 进程 / 服务 / 端口 / 日志

async fn host_processes(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(query): Query<ProcessQuery>,
) -> XResult<Json<Value>> {
    let engine = state.engine();
    let sort = query.sort.unwrap_or_else(|| "cpu".to_string());
    let limit = query.limit.unwrap_or(20);
    let sort2 = sort.clone();
    let items = blocking(move || {
        let secret = host_secret(&engine, &id)?;
        list_processes(&secret, &sort2, limit)
    })
    .await?;
    Ok(Json(json!({ "items": items, "sort": sort })))
}

async fn host_kill_process(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(req): Json<KillProcessReq>,
) -> XResult<Json<Value>> {
    let pid = req.pid;
    let signal = req.signal.unwrap_or_else(|| "TERM".to_string());
    let signal2 = signal.clone();
    let engine = state.engine();
    let (ok, message) = blocking(move || {
        let store = engine.store();
        let secret = host_secret(&engine, &id)?;
        match kill_process(&secret, pid, &signal2) {
            Ok((ok, message)) => {
                let _ = store.ops_audit_add(
                    "host.process.kill",
                    &secret.name,
                    &format!(
                        "pid={pid} signal={signal2} => {}",
                        truncate_text(&message, 220)
                    ),
                    ok,
                );
                Ok((ok, message))
            }
            Err(err) => {
                let _ = store.ops_audit_add(
                    "host.process.kill",
                    &secret.name,
                    &format!(
                        "pid={pid} signal={signal2} => {}",
                        truncate_text(&err.message, 220)
                    ),
                    false,
                );
                Err(err)
            }
        }
    })
    .await?;
    Ok(Json(json!({
        "ok": ok,
        "message": message,
        "pid": pid,
        "signal": signal
    })))
}

async fn host_services(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> XResult<Json<Value>> {
    let engine = state.engine();
    let items = blocking(move || {
        let secret = host_secret(&engine, &id)?;
        list_services(&secret)
    })
    .await?;
    Ok(Json(json!({ "items": items })))
}

async fn host_service_action(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(req): Json<ServiceActionReq>,
) -> XResult<Json<Value>> {
    let unit = req.unit;
    let action = req.action;
    let unit2 = unit.clone();
    let action2 = action.clone();
    let engine = state.engine();
    let (ok, message) = blocking(move || {
        let store = engine.store();
        let secret = host_secret(&engine, &id)?;
        let detail = format!(
            "systemctl {action2} {unit2} => ",
        );
        match service_action(&secret, &unit2, &action2) {
            Ok((ok, message)) => {
                let _ = store.ops_audit_add(
                    "host.service",
                    &secret.name,
                    &format!("{detail}{}", truncate_text(&message, 220)),
                    ok,
                );
                Ok((ok, message))
            }
            Err(err) => {
                let _ = store.ops_audit_add(
                    "host.service",
                    &secret.name,
                    &format!("{detail}{}", truncate_text(&err.message, 220)),
                    false,
                );
                Err(err)
            }
        }
    })
    .await?;
    Ok(Json(json!({
        "ok": ok,
        "unit": unit,
        "action": action,
        "message": message
    })))
}

async fn host_listening_ports(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> XResult<Json<Value>> {
    let engine = state.engine();
    let (ports, raw) = blocking(move || {
        let secret = host_secret(&engine, &id)?;
        host_ports(&secret)
    })
    .await?;
    Ok(Json(json!({ "ports": ports, "raw": raw })))
}

async fn host_logs(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(query): Query<LogQuery>,
) -> XResult<Json<Value>> {
    let engine = state.engine();
    let lines = query.lines.unwrap_or(200);
    let text = blocking(move || {
        let secret = host_secret(&engine, &id)?;
        logs_of_host(&secret, lines)
    })
    .await?;
    Ok(Json(json!({ "text": text, "lines": lines })))
}

// ------------------------------------------------------------------ 远程文件管理（SFTP）

async fn host_file_list(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(query): Query<FileQuery>,
) -> XResult<Json<Value>> {
    let path = query.path.unwrap_or_default();
    let engine = state.engine();
    let list = blocking(move || {
        let secret = host_secret(&engine, &id)?;
        list_host_files(&secret, &path)
    })
    .await?;
    Ok(Json(serde_json::to_value(list)?))
}

async fn host_file_read(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(query): Query<FileQuery>,
) -> XResult<Json<Value>> {
    let requested = query.path.unwrap_or_default();
    if requested.trim().is_empty() {
        return Err(XError::bad_request("缺少文件路径"));
    }
    let engine = state.engine();
    let (path, bytes) = blocking(move || {
        let secret = host_secret(&engine, &id)?;
        let bytes = read_host_file(&secret, &requested)?;
        Ok((normalize_remote_path(&requested), bytes))
    })
    .await?;
    let size = bytes.len();
    let content = String::from_utf8(bytes)
        .map_err(|_| XError::bad_request("该文件不是 UTF-8 文本，暂不支持在线编辑；请下载后查看"))?;
    Ok(Json(json!({ "path": path, "size": size, "content": content })))
}

async fn host_file_download(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(query): Query<FileQuery>,
) -> XResult<Response> {
    let requested = query.path.unwrap_or_default();
    if requested.trim().is_empty() {
        return Err(XError::bad_request("缺少文件路径"));
    }
    let engine = state.engine();
    let (path, bytes) = blocking(move || {
        let secret = host_secret(&engine, &id)?;
        let bytes = read_host_file(&secret, &requested)?;
        Ok((normalize_remote_path(&requested), bytes))
    })
    .await?;
    let name = path
        .rsplit('/')
        .next()
        .filter(|s| !s.is_empty())
        .unwrap_or("download.bin");
    let disposition = format!(
        "attachment; filename=\"{}\"; filename*=UTF-8''{}",
        ascii_filename(name),
        percent_encode_filename(name)
    );
    let headers = [
        (header::CONTENT_TYPE, "application/octet-stream".to_string()),
        (header::CONTENT_DISPOSITION, disposition),
        (header::CONTENT_LENGTH, bytes.len().to_string()),
    ];
    Ok((headers, bytes).into_response())
}

fn ascii_filename(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_graphic() && c != '"' && c != '\\' {
                c
            } else {
                '_'
            }
        })
        .collect();
    if cleaned.trim_matches('_').is_empty() {
        "download.bin".to_string()
    } else {
        cleaned
    }
}

fn percent_encode_filename(name: &str) -> String {
    let mut out = String::new();
    for b in name.as_bytes() {
        if b.is_ascii_alphanumeric() || matches!(*b, b'-' | b'_' | b'.' | b'~') {
            out.push(*b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

async fn host_file_write(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(query): Query<FileQuery>,
    body: Bytes,
) -> XResult<Json<Value>> {
    let path = query.path.unwrap_or_default();
    if path.trim().is_empty() {
        return Err(XError::bad_request("缺少文件路径"));
    }
    let size = body.len();
    let engine = state.engine();
    let entry = blocking(move || {
        let store = engine.store();
        let secret = host_secret(&engine, &id)?;
        match write_host_file(&secret, &path, &body) {
            Ok(entry) => {
                let _ = store.ops_audit_add(
                    "host.file.write",
                    &secret.name,
                    &format!("{}（{} B）", truncate_text(&entry.path, 220), size),
                    true,
                );
                Ok(entry)
            }
            Err(err) => {
                let _ = store.ops_audit_add(
                    "host.file.write",
                    &secret.name,
                    &format!(
                        "{}（{} B）=> {}",
                        truncate_text(&path, 180),
                        size,
                        truncate_text(&err.message, 180)
                    ),
                    false,
                );
                Err(err)
            }
        }
    })
    .await?;
    Ok(Json(json!({ "ok": true, "entry": entry })))
}

async fn host_file_mkdir(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(req): Json<FilePathReq>,
) -> XResult<Json<Value>> {
    let path = req.path;
    if path.trim().is_empty() {
        return Err(XError::bad_request("缺少目录路径"));
    }
    let engine = state.engine();
    let entry = blocking(move || {
        let store = engine.store();
        let secret = host_secret(&engine, &id)?;
        match make_host_dir(&secret, &path) {
            Ok(entry) => {
                let _ = store.ops_audit_add(
                    "host.file.mkdir",
                    &secret.name,
                    &truncate_text(&entry.path, 240),
                    true,
                );
                Ok(entry)
            }
            Err(err) => {
                let _ = store.ops_audit_add(
                    "host.file.mkdir",
                    &secret.name,
                    &format!(
                        "{} => {}",
                        truncate_text(&path, 180),
                        truncate_text(&err.message, 180)
                    ),
                    false,
                );
                Err(err)
            }
        }
    })
    .await?;
    Ok(Json(json!({ "ok": true, "entry": entry })))
}

async fn host_file_rename(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(req): Json<FileRenameReq>,
) -> XResult<Json<Value>> {
    let from = req.from;
    let to = req.to;
    if from.trim().is_empty() || to.trim().is_empty() {
        return Err(XError::bad_request("缺少源路径或目标路径"));
    }
    let engine = state.engine();
    let entry = blocking(move || {
        let store = engine.store();
        let secret = host_secret(&engine, &id)?;
        match rename_host_path(&secret, &from, &to) {
            Ok(entry) => {
                let _ = store.ops_audit_add(
                    "host.file.rename",
                    &secret.name,
                    &format!("{} => {}", truncate_text(&from, 160), truncate_text(&to, 160)),
                    true,
                );
                Ok(entry)
            }
            Err(err) => {
                let _ = store.ops_audit_add(
                    "host.file.rename",
                    &secret.name,
                    &format!(
                        "{} => {}：{}",
                        truncate_text(&from, 120),
                        truncate_text(&to, 120),
                        truncate_text(&err.message, 160)
                    ),
                    false,
                );
                Err(err)
            }
        }
    })
    .await?;
    Ok(Json(json!({ "ok": true, "entry": entry })))
}

async fn host_file_delete(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(query): Query<FileQuery>,
) -> XResult<Json<Value>> {
    let path = query.path.unwrap_or_default();
    if path.trim().is_empty() {
        return Err(XError::bad_request("缺少文件路径"));
    }
    let engine = state.engine();
    let deleted = blocking(move || {
        let store = engine.store();
        let secret = host_secret(&engine, &id)?;
        match delete_host_path(&secret, &path) {
            Ok(ok) => {
                let _ = store.ops_audit_add(
                    "host.file.delete",
                    &secret.name,
                    &truncate_text(&path, 240),
                    true,
                );
                Ok(ok)
            }
            Err(err) => {
                let _ = store.ops_audit_add(
                    "host.file.delete",
                    &secret.name,
                    &format!(
                        "{} => {}",
                        truncate_text(&path, 180),
                        truncate_text(&err.message, 180)
                    ),
                    false,
                );
                Err(err)
            }
        }
    })
    .await?;
    Ok(Json(json!({ "ok": deleted })))
}

// ------------------------------------------------------------------ AI 计划 + 逐步确认

/// 把全局记忆追加到系统提示词末尾；没有记忆时原样返回。
fn with_server_memory(system: String) -> String {
    let mem = crate::api::ai::teammate::global_memory_context();
    if mem.trim().is_empty() {
        system
    } else {
        format!("{system}\n\n{mem}")
    }
}

fn plan_system_prompt(lang: &str, windows: bool) -> String {
    let english = lang.eq_ignore_ascii_case("en");
    if english {
        if windows {
            r#"You are DevX's Windows server operations planner. The target host is reached over SSH and commands run non-interactively via PowerShell (`powershell -EncodedCommand`).
First write a brief analysis (2-4 plain sentences, no list): the key risks and why these steps are needed. Then output the plan as a single fenced ```json code block containing ONLY a JSON array. Each item must be:
{"title":"short step title","command":"exact PowerShell command","risk":"read"|"change"|"destructive","explain":"why this step","verify":"verification command"}
Rules:
- Start with read-only diagnostics (Get-Service, Get-Process, Get-WinEvent, Get-PSDrive, Get-NetTCPConnection, Test-NetConnection), then propose the smallest change that addresses the goal.
- One simple command per step; avoid chaining with `;` / `&&` and avoid redirections so risk can be classified accurately.
- Every step MUST include a read-only "verify" command that exits 0 only when the step truly succeeded; a step is only done after its verify passes.
- Steps run strictly in order: a failed step must be fixed and verified before the next step runs.
- Use PowerShell cmdlets and non-interactive flags (for example -NoProfile, -ErrorAction Stop). Avoid cmd.exe-only syntax and never launch interactive tools (notepad, more, mstsc, etc.).
- Never rely on interactive credential prompts. Avoid commands that prompt for confirmation.
- Mark anything that deletes data, stops/restarts services, restarts the host, changes firewall/users/permissions or overwrites files as "destructive"; ordinary writes/config changes are "change".
- Keep it to at most 8 steps; omit steps that cannot be justified. Put user-facing text in English."#
                .to_string()
        } else {
            r#"You are DevX's Linux server operations planner. The target host is reached over SSH; the backend already wraps each command in `sh -lc`, so `command` MUST be a single bare shell command — do NOT wrap it in `sh -lc '...'` yourself.
First write a brief analysis (2-4 plain sentences, no list): the key risks and why these steps are needed. Then output the plan as a single fenced ```json code block containing ONLY a JSON array. Each item must be:
{"title":"short step title","command":"exact shell command","risk":"read"|"change"|"destructive","explain":"why this step","verify":"verification command"}
Rules:
- Start with read-only diagnostics (status/logs/disk/network), then propose the smallest change that addresses the goal.
- One simple command per step; avoid chaining with `;`, `&&` or `|` and avoid redirections, so each step's risk can be classified accurately. Use non-interactive flags such as `--no-pager` or `-y`.
- Every step MUST include a read-only "verify" command that exits 0 only when the step truly succeeded; a step is only done after its verify passes.
- Steps run strictly in order: a failed step must be fixed and verified before the next step runs.
- Never use interactive commands (vim, top, less, nano, watch, passwd, ssh login, etc.).
- Never rely on interactive sudo password prompts. Avoid sudo unless strictly necessary.
- Mark anything that deletes data, stops services, restarts the host, changes firewall/users/permissions or overwrites files as "destructive"; ordinary writes/config changes are "change"; pure inspection commands are "read".
- Keep it to at most 8 steps; omit steps that cannot be justified. Put user-facing text in English."#
                .to_string()
        }
    } else if windows {
        r#"你是 DevX 的 Windows 服务器运维规划助手。目标主机通过 SSH 访问，命令以 PowerShell（`powershell -EncodedCommand`）非交互方式执行。
先用 2-4 句纯文本简短分析（不要列表）：关键风险与思路；然后只用一个 ```json 代码块输出 JSON 数组，不要在代码块外输出其它内容。每个元素格式：
{"title":"步骤标题","command":"要执行的确切 PowerShell 命令","risk":"read"|"change"|"destructive","explain":"为什么做这一步","verify":"验证命令"}
规则：
- 先只读排查（Get-Service、Get-Process、Get-WinEvent、Get-PSDrive、Get-NetTCPConnection、Test-NetConnection 等），再给出解决问题所需的最小变更。
- 每一步只写一条简单命令，尽量不拼接多条命令或用重定向，以便准确判定风险等级。
- 每一步都必须给出只读的 verify 验证命令：只有真正成功时退出码才为 0；验证通过才算这一步完成。
- 使用 PowerShell cmdlet 与非交互参数（如 -NoProfile、-ErrorAction Stop）；不要用 cmd.exe 专有语法，禁止交互式命令（notepad、more、mstsc 等）。
- 不要依赖交互式凭据或确认提示。
- 删除数据、停止/重启服务、重启主机、改防火墙/用户/权限、覆盖文件等标为 "destructive"；普通写入与配置变更为 "change"。
- 最多 8 步；只输出有必要的步骤。面向用户的 title/explain 用中文。"#
            .to_string()
    } else {
        r#"你是 DevX 的 Linux 服务器运维规划助手。目标主机通过 SSH 访问，后端会自动把每条命令包进 `sh -lc` 执行，因此 `command` 必须是**单条裸命令**，不要自己再套 `sh -lc '...'`。
先用 2-4 句纯文本简短分析（不要列表）：关键风险与思路；然后只用一个 ```json 代码块输出 JSON 数组，不要在代码块外输出其它内容。每个元素格式：
{"title":"步骤标题","command":"要执行的确切 shell 命令","risk":"read"|"change"|"destructive","explain":"为什么做这一步","verify":"验证命令"}
规则：
- 先只读排查（状态/日志/磁盘/网络），再给出解决问题所需的最小变更。
- 每一步只写一条简单命令，尽量不用 `;`、`&&`、`|` 拼接，也不要重定向，以便准确判定风险等级；需要时用 `--no-pager`、`-y` 等非交互参数。
- 每一步都必须给出只读的 verify 验证命令：只有真正成功时退出码才为 0；验证通过才算这一步完成。
- 禁止交互式命令（vim、top、less、nano、watch、passwd、需要回车确认的 ssh 等）。
- 不要依赖交互式 sudo 输入密码；非必要不要用 sudo。
- 纯查看类命令标为 "read"；删除数据、停止服务、重启主机、改防火墙/用户/权限、覆盖文件等标为 "destructive"；普通写入与配置变更为 "change"。
- 最多 8 步；只输出有必要的步骤。面向用户的 title/explain 用中文。"#
            .to_string()
    }
}

fn plan_user_prompt(host: &OpsHost, goal: &str, english: bool) -> String {
    let os = if host.os.trim().is_empty() {
        "Linux"
    } else if is_windows_os(&host.os) {
        "Windows（PowerShell）"
    } else {
        host.os.trim()
    };
    if english {
        format!(
            "Host context:\n- Name: {}\n- Address: {}@{}:{}\n- OS hint: {}\n- Note: {}\n\nGoal:\n{}",
            host.name,
            host.username,
            host.host,
            host.port,
            os,
            if host.note.trim().is_empty() { "(none)" } else { host.note.trim() },
            goal
        )
    } else {
        format!(
            "主机信息：\n- 名称：{}\n- 地址：{}@{}:{}\n- 系统提示：{}\n- 备注：{}\n\n用户目标：\n{}",
            host.name,
            host.username,
            host.host,
            host.port,
            os,
            if host.note.trim().is_empty() { "（无）" } else { host.note.trim() },
            goal
        )
    }
}

/// 单步自动处理的尝试上限：首次执行 + 最多 4 次 AI 修复重试。
const STEP_MAX_ATTEMPTS: usize = 5;

#[derive(Debug, Clone)]
struct StepAttempt {
    command: String,
    stdout: String,
    exit_code: Option<i32>,
    status: &'static str,
    error: String,
}

/// 前一步是否已完成到可以继续下一步：成功，或只读诊断命令正常返回了非零退出码
/// （例如 `which nginx` 未安装；这类输出本身是信息，不阻塞后续步骤）。
fn step_progress_ok(step: &OpsStep) -> bool {
    step.status == "success"
        || (step.risk == "read"
            && step.status == "failed"
            && step.exit_code.is_some()
            && step.error.starts_with("命令退出码 "))
}

/// 执行一次命令并在主命令成功时跑验证命令，返回本次尝试的完整结果。
fn exec_step_attempt(secret: &OpsHostSecret, command: &str, verify_cmd: &str) -> StepAttempt {
    let mut attempt = StepAttempt {
        command: command.to_string(),
        stdout: String::new(),
        exit_code: None,
        status: "success",
        error: String::new(),
    };
    match exec_on_host(secret, command, None) {
        Ok(result) => {
            attempt.stdout = result.stdout;
            attempt.exit_code = Some(result.exit_code);
            if result.exit_code == 0 {
                let verify = verify_cmd.trim();
                if !verify.is_empty() {
                    match exec_on_host(secret, verify, Some(30_000)) {
                        Ok(checked) => {
                            attempt
                                .stdout
                                .push_str(&format!("\n\n[verify] {}\n{}", verify, checked.stdout));
                            if checked.exit_code != 0 {
                                attempt.status = "failed";
                                attempt.error =
                                    format!("验证命令未通过（退出码 {}）", checked.exit_code);
                            }
                        }
                        Err(err) => {
                            attempt.status = "failed";
                            attempt.error = format!("验证命令执行失败：{}", err.message);
                        }
                    }
                }
            } else {
                attempt.status = "failed";
                attempt.error = format!("命令退出码 {}", result.exit_code);
            }
        }
        Err(err) => {
            attempt.status = "failed";
            let mut message = err.message.clone();
            if let Some(detail) = err.detail.as_deref().filter(|d| !d.trim().is_empty()) {
                message.push('\n');
                message.push_str(detail);
            }
            attempt.error = message;
        }
    }
    attempt
}

fn repair_system_prompt(windows: bool) -> String {
    if windows {
        "你是 DevX 的 Windows 服务器运维排障助手。当前步骤执行失败或验证未通过，请分析失败原因并给出下一条修复命令，让这一步最终成功（成功之后才会继续后续步骤）。\n\
         只输出一个 JSON 数组，且只包含 1 个元素，不要输出 JSON 之外的任何文字：\n\
         [{\"title\":\"步骤标题\",\"command\":\"要执行的确切 PowerShell 命令\",\"risk\":\"read\"|\"change\"|\"destructive\",\"explain\":\"为什么这样做\",\"verify\":\"验证命令（退出码 0 表示成功）\"}]\n\
         规则：\n\
         - 命令通过 PowerShell 非交互执行；禁止交互式命令和需要人工确认的提示。\n\
         - 不要重复之前已经失败的命令；根据错误输出调整方案（处理依赖/冲突、补充参数、创建缺失目录等）。\n\
         - 只给一条命令，不要加 `powershell -Command` 之类的包装；尽量缩小改动范围。\n\
         - 删除数据、停止/重启服务、改防火墙/用户/权限等操作标为 \"destructive\"。\n\
         - title/explain 用中文，verify 必须是只读检查命令。".to_string()
    } else {
        "你是 DevX 的 Linux 服务器运维排障助手。当前步骤执行失败或验证未通过，请分析失败原因并给出下一条修复命令，让这一步最终成功（成功之后才会继续后续步骤）。\n\
         只输出一个 JSON 数组，且只包含 1 个元素，不要输出 JSON 之外的任何文字：\n\
         [{\"title\":\"步骤标题\",\"command\":\"要执行的确切 shell 命令\",\"risk\":\"read\"|\"change\"|\"destructive\",\"explain\":\"为什么这样做\",\"verify\":\"验证命令（退出码 0 表示成功）\"}]\n\
         规则：\n\
         - 后端已把命令包进 `sh -lc`，command 必须是单条裸命令，不要自己再套 `sh -lc`；禁止交互式命令和需要确认的提示（使用 -y 等非交互参数）。\n\
         - 不要重复之前已经失败的命令；根据错误输出调整方案（处理依赖/冲突、补充参数、创建缺失目录等）。\n\
         - 只给一条命令，尽量缩小改动范围，不要无意义地破坏数据或重启主机。\n\
         - 删除数据、停止/重启服务、改防火墙/用户/权限等操作标为 \"destructive\"。\n\
         - title/explain 用中文，verify 必须是只读检查命令。".to_string()
    }
}

fn repair_user_prompt(host: &OpsHost, run: &OpsRun, step: &OpsStep, attempts: &[StepAttempt]) -> String {
    let os = if host.os.trim().is_empty() {
        "Linux"
    } else if is_windows_os(&host.os) {
        "Windows（PowerShell）"
    } else {
        host.os.trim()
    };
    let mut text = format!(
        "主机信息：\n- 名称：{}\n- 地址：{}@{}:{}\n- 系统：{}\n\n用户目标：\n{}\n\n当前步骤（第 {} 步）：{}\n步骤说明：{}\n原始命令：{}\n原始验证命令：{}\n",
        host.name,
        host.username,
        host.host,
        host.port,
        os,
        run.goal,
        step.seq,
        step.title,
        if step.explain.trim().is_empty() { "（无）" } else { step.explain.trim() },
        step.command,
        if step.verify_command.trim().is_empty() {
            "（无）"
        } else {
            step.verify_command.trim()
        }
    );
    text.push_str("\n之前的执行记录：\n");
    for (i, a) in attempts.iter().enumerate() {
        let out = if a.stdout.trim().is_empty() {
            "（无输出）".to_string()
        } else {
            clip_text(a.stdout.trim(), 1800)
        };
        text.push_str(&format!(
            "\n--- 第 {} 次 ---\n命令：{}\n退出码：{}\n结果：{}\n错误：{}\n输出：\n{}\n",
            i + 1,
            a.command,
            a.exit_code
                .map(|c| c.to_string())
                .unwrap_or_else(|| "-".to_string()),
            a.status,
            if a.error.trim().is_empty() { "（无）" } else { a.error.trim() },
            out
        ));
    }
    text.push_str("\n请给出下一条修复命令（只输出 JSON 数组，1 个元素）。");
    text
}

fn request_step_repair(
    host: &OpsHost,
    run: &OpsRun,
    step: &OpsStep,
    attempts: &[StepAttempt],
) -> std::result::Result<OpsStepDraft, String> {
    let model = config::resolve(None).map_err(|e| e.message)?;
    let system = repair_system_prompt(is_windows_os(&host.os));
    let user = repair_user_prompt(host, run, step, attempts);
    let messages = vec![config::Msg {
        role: "user".to_string(),
        content: user,
    }];
    let (reply, _usage) =
        config::chat_with_usage(&model, &system, &messages).map_err(|e| e.message)?;
    let drafts = parse_plan_json(&reply)?;
    drafts
        .into_iter()
        .next()
        .ok_or_else(|| "AI 没有返回修复命令".to_string())
}

/// 执行一个 pending 步骤（确认后执行；验证命令跑在主命令成功之后）。
/// 失败（命令非零退出或验证未通过）时会调用模型分析原因并自动执行修复命令重试，
/// 直到成功或达到尝试上限；只有成功才允许继续后面的步骤。
/// 同步函数：调用方保证在 blocking 线程里。
fn run_step_blocking(engine: &DevXEngine, run_id: &str, step_id: &str) -> devx_core::Result<OpsRun> {
    let store = engine.store();
    let run = store
        .ops_get_run(run_id)?
        .ok_or_else(|| DevXError::new(ErrorCode::ConnNotFound, "运行记录不存在"))?;
    let step = run
        .steps
        .iter()
        .find(|s| s.id == step_id)
        .cloned()
        .ok_or_else(|| DevXError::new(ErrorCode::ConnNotFound, "步骤不存在"))?;
    if step.status != "pending" {
        return Err(DevXError::new(ErrorCode::ConnInvalid, "该步骤已经处理过了"));
    }
    // 严格按顺序：前面的步骤还没成功（失败 / 待确认 / 已拒绝）时不允许执行后面的步骤
    if let Some(prev) = run
        .steps
        .iter()
        .filter(|s| s.seq < step.seq && !step_progress_ok(s))
        .min_by_key(|s| s.seq)
    {
        return Err(DevXError::new(
            ErrorCode::ConnInvalid,
            format!("第 {} 步尚未成功，请先处理完成后再继续后面的步骤", prev.seq),
        ));
    }
    let secret = host_secret(engine, &run.host_id)?;
    let host = store
        .ops_get_host(&run.host_id)?
        .ok_or_else(not_found_host)?;
    store.ops_mark_step_running(step_id)?;

    let mut attempts: Vec<StepAttempt> = Vec::new();
    let mut current_cmd = step.command.clone();
    let mut verify_cmd = step.verify_command.trim().to_string();
    let mut extra_note = String::new();
    loop {
        let outcome = exec_step_attempt(&secret, &current_cmd, &verify_cmd);
        let failed = outcome.status != "success";
        // 只读诊断命令以非零退出码返回的是「状态信息」（如未安装），不自动修复
        let can_repair = step.risk != "read" || !outcome.error.starts_with("命令退出码 ");
        let attempt_no = attempts.len() + 1;
        if failed && step.risk != "read" {
            let _ = store.ops_audit_add(
                "run.step.retry",
                &secret.name,
                &format!(
                    "run={run_id} step={step_id} 第 {attempt_no} 次失败：{} => {}",
                    truncate_text(&current_cmd, 120),
                    truncate_text(&outcome.error, 140)
                ),
                false,
            );
        }
        attempts.push(outcome);
        if !failed {
            break;
        }
        if !can_repair {
            break;
        }
        if attempts.len() >= STEP_MAX_ATTEMPTS {
            extra_note = format!("自动处理已达上限（共尝试 {} 次）", attempts.len());
            break;
        }
        match request_step_repair(&host, &run, &step, &attempts) {
            Ok(draft) => {
                // 安全边界：模型新生成的破坏性命令不自动执行，留给用户人工确认
                if draft.risk == "destructive" {
                    extra_note = format!(
                        "AI 建议的修复命令属于高风险操作，未自动执行：{}",
                        truncate_text(&draft.command, 160)
                    );
                    break;
                }
                let new_verify = if verify_cmd.is_empty() && !draft.verify_command.trim().is_empty()
                {
                    Some(draft.verify_command.trim().to_string())
                } else {
                    None
                };
                if draft.command != current_cmd || new_verify.is_some() {
                    let _ = store.ops_update_step_command(
                        step_id,
                        &draft.command,
                        new_verify.as_deref(),
                    );
                }
                current_cmd = draft.command;
                if let Some(v) = new_verify {
                    verify_cmd = v;
                }
            }
            Err(msg) => {
                extra_note = format!("未获取到修复方案：{msg}");
                break;
            }
        }
    }
    let last = attempts.last().cloned().unwrap_or(StepAttempt {
        command: step.command.clone(),
        stdout: String::new(),
        exit_code: None,
        status: "failed",
        error: "步骤未执行".to_string(),
    });
    let status = last.status;
    let exit_code = last.exit_code;
    let mut error = last.error.clone();
    if status != "success" {
        if attempts.len() > 1 {
            error = format!("{}（共尝试 {} 次）", error, attempts.len());
        }
        if !extra_note.is_empty() {
            if !error.is_empty() {
                error.push('；');
            }
            error.push_str(&extra_note);
        }
    } else {
        error.clear();
    }
    let final_stdout = if attempts.len() == 1 {
        attempts[0].stdout.clone()
    } else {
        let mut s = String::new();
        for (i, a) in attempts.iter().enumerate() {
            if i > 0 {
                s.push_str("\n\n");
            }
            s.push_str(&format!("[尝试 {}] 命令：{}\n", i + 1, a.command));
            s.push_str(a.stdout.trim_end());
            if !a.error.trim().is_empty() {
                s.push_str(&format!("\n[尝试 {} 失败] {}", i + 1, a.error.trim()));
            }
        }
        s
    };
    store.ops_finish_step(step_id, status, &final_stdout, exit_code, &error)?;
    let mut updated = store
        .ops_get_run(run_id)?
        .ok_or_else(|| DevXError::new(ErrorCode::ConnNotFound, "运行记录不存在"))?;
    let run_status = devx_core::ops::derive_run_status(&updated.steps);
    let ok_count = updated.steps.iter().filter(|s| s.status == "success").count();
    let total = updated.steps.len();
    let summary = format!("{ok_count}/{total} 步已成功");
    store.ops_set_run_status(run_id, run_status, &summary)?;
    updated.status = run_status.to_string();
    updated.summary = summary;
    let detail = format!(
        "{} => {}{}",
        truncate_text(&current_cmd, 180),
        status,
        exit_code.map(|c| format!(" (exit {c})")).unwrap_or_default()
    );
    let _ = store.ops_audit_add(
        "run.step.approve",
        &secret.name,
        &format!("run={run_id} step={step_id} {}", truncate_text(&detail, 260)),
        status == "success",
    );
    Ok(updated)
}

/// 送给模型的单条只读命令输出上限（字符）。输出越大越烧 prompt token，且容易冲掉上下文。
const ASK_TOOL_OUTPUT_CHARS: usize = 2500;

/// 截断长文本并标注原始长度（省 token 的同时让模型知道被截过）。
fn clip_text(text: &str, limit: usize) -> String {
    let count = text.chars().count();
    if count <= limit {
        return text.to_string();
    }
    let mut out: String = text.chars().take(limit).collect();
    out.push_str(&format!("\n…（共 {count} 字符，已截断）"));
    out
}

fn usage_from_token(u: config::TokenUsage) -> OpsUsage {
    OpsUsage {
        prompt_tokens: u.prompt_tokens,
        completion_tokens: u.completion_tokens,
        total_tokens: u.total_tokens,
    }
}

/// 把一轮模型调用返回的 usage（camelCase `promptTokens`/`completionTokens`/`totalTokens`）累加进总计。
fn usage_merge(total: &mut Option<OpsUsage>, raw: &Value) {
    let Some(obj) = raw.as_object() else { return };
    let num = |key: &str| obj.get(key).and_then(Value::as_u64).unwrap_or(0);
    let one = OpsUsage {
        prompt_tokens: num("promptTokens"),
        completion_tokens: num("completionTokens"),
        total_tokens: num("totalTokens"),
    };
    if one.prompt_tokens == 0 && one.completion_tokens == 0 && one.total_tokens == 0 {
        return;
    }
    let acc = total.get_or_insert_with(OpsUsage::default);
    acc.prompt_tokens += one.prompt_tokens;
    acc.completion_tokens += one.completion_tokens;
    acc.total_tokens += one.total_tokens;
}

/// 从规划模型的输出里拆出 JSON 之前的分析文字（提示词要求先写简短分析，再给 ```json 代码块）。
fn split_plan_analysis(text: &str) -> String {
    let trimmed = text.trim();
    let cut = if let Some(i) = trimmed.find("```") {
        Some(i)
    } else if trimmed.starts_with('[') {
        Some(0)
    } else if let Some(i) = trimmed.find("\n[") {
        Some(i + 1)
    } else {
        trimmed.find('[')
    };
    match cut {
        Some(i) => trimmed[..i].trim().to_string(),
        None => String::new(),
    }
}

async fn create_plan(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(req): Json<PlanReq>,
) -> XResult<Json<Value>> {
    let goal = req.goal.trim().to_string();
    if goal.is_empty() {
        return Err(XError::bad_request("请描述你想完成的运维目标"));
    }
    if goal.chars().count() > 2000 {
        return Err(XError::bad_request("描述太长了，请控制在 2000 字以内"));
    }
    let english = req.lang.as_deref().map(|l| l.to_ascii_lowercase().starts_with("en")).unwrap_or(false);

    let engine = state.engine();
    let host: OpsHost = blocking({
        let engine = engine.clone();
        let id = id.clone();
        move || engine.store().ops_get_host(&id)?.ok_or_else(not_found_host)
    })
    .await?;

    let system = with_server_memory(plan_system_prompt(
        if english { "en" } else { "zh" },
        is_windows_os(&host.os),
    ));
    let user = plan_user_prompt(&host, &goal, english);
    let model = config::resolve(req.model_id.as_deref())?;
    let messages = vec![config::Msg {
        role: "user".to_string(),
        content: user,
    }];
    let (reply, token_usage) =
        run_blocking(move || config::chat_with_usage(&model, &system, &messages)).await?;
    let steps: Vec<OpsStepDraft> = parse_plan_json(&reply).map_err(|err| {
        XError::new(
            StatusCode::BAD_GATEWAY,
            format!("AI 返回的执行计划无法解析：{err}"),
        )
    })?;
    let analysis = split_plan_analysis(&reply);
    let usage = token_usage.map(usage_from_token);

    let auto_run = req.auto_run.unwrap_or(false);
    let engine2 = state.engine();
    let host_id = id.clone();
    let goal2 = goal.clone();
    let analysis2 = analysis.clone();
    let run: OpsRun = blocking(move || {
        let store = engine2.store();
        let host = store.ops_get_host(&host_id)?.ok_or_else(not_found_host)?;
        let auto_readonly = store.ops_auto_run_readonly()?;
        let mut run = store.ops_create_run_auto(&host, &goal2, &steps, auto_run)?;
        if !analysis2.is_empty() || usage.is_some() {
            store.ops_set_run_meta(&run.id, &analysis2, usage)?;
            run.analysis = analysis2;
            run.usage = usage;
        }
        let _ = store.ops_audit_add(
            "ai.plan",
            &host.name,
            &format!(
                "run={} {} 步：{}",
                run.id,
                run.steps.len(),
                truncate_text(&goal2, 160)
            ),
            true,
        );
        if auto_run {
            // 自动执行模式：安全步骤自动跑，遇到 destructive 停下等用户允许/拒绝。
            return run_auto_blocking(&engine2, &run.id);
        }
        if auto_readonly {
            let read_ids: Vec<String> = run
                .steps
                .iter()
                .filter(|s| s.risk == "read" && s.status == "pending")
                .map(|s| s.id.clone())
                .collect();
            for sid in read_ids {
                let _ = run_step_blocking(&engine2, &run.id, &sid);
            }
            if let Some(latest) = store.ops_get_run(&run.id)? {
                return Ok(latest);
            }
        }
        Ok(run)
    })
    .await?;
    Ok(Json(serde_json::to_value(run)?))
}

/// 流式规划（SSE）：模型的分析文字逐字推送，计划解析后先返回一次 `run` 事件，
/// 自动执行过程中每完成一步再推一次 `run`，最后 `done` 带最终结果（含 usage）。
async fn create_plan_stream(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(req): Json<PlanReq>,
) -> Response {
    let goal = req.goal.trim().to_string();
    if goal.is_empty() {
        return (StatusCode::BAD_REQUEST, "请描述你想完成的运维目标").into_response();
    }
    if goal.chars().count() > 2000 {
        return (StatusCode::BAD_REQUEST, "描述太长了，请控制在 2000 字以内").into_response();
    }
    let english = req.lang.as_deref().map(|l| l.to_ascii_lowercase().starts_with("en")).unwrap_or(false);
    let model_id = req.model_id.clone();
    let auto_run = req.auto_run.unwrap_or(false);
    // 会话历史与压缩摘要：会话本身由前端持久化，这里只随每次请求带上
    let history = req.history.clone();
    let summary = req.summary.clone();

    let (emit_tx, emit_rx) = tokio::sync::mpsc::unbounded_channel::<Result<String, std::io::Error>>();
    let emit_event = {
        let tx = emit_tx.clone();
        move |payload: Value| {
            let _ = tx.send(Ok(format!("data:{payload}\n\n")));
        }
    };

    let engine = state.engine();
    tokio::spawn(async move {
        let result = blocking({
            let engine = engine.clone();
            let id = id.clone();
            move || engine.store().ops_get_host(&id)?.ok_or_else(not_found_host)
        })
        .await;
        let host: OpsHost = match result {
            Ok(h) => h,
            Err(err) => {
                emit_event(json!({ "t": "error", "message": err.message }));
                return;
            }
        };
        let model = match config::resolve(model_id.as_deref()) {
            Ok(m) => m,
            Err(err) => {
                emit_event(json!({ "t": "error", "message": err.message }));
                return;
            }
        };
        let window = crate::api::ai::budget::window_for_model(&model);
        let system = crate::api::ai::budget::summary_system(
            with_server_memory(plan_system_prompt(
                if english { "en" } else { "zh" },
                is_windows_os(&host.os),
            )),
            summary.as_deref(),
        );
        let user = plan_user_prompt(&host, &goal, english);
        let system_tokens = crate::api::ai::context::estimate_tokens(&system);
        let user_tokens = crate::api::ai::context::estimate_tokens(&user);
        let context = crate::api::ai::budget::usage_json(
            window,
            system_tokens,
            0,
            crate::api::ai::budget::msgs_tokens(&history) + user_tokens,
            0,
            0,
        );
        emit_event(json!({ "t": "context", "context": context }));
        // 历史按窗口预算裁剪（完整历史只用于上面的用量快照）
        let reserve = (window / 4).max(1024);
        let history_budget = window
            .saturating_sub(system_tokens + user_tokens + reserve)
            .max(512);
        let past = crate::api::ai::budget::fit_history(&history, 16, history_budget, 3000);
        let mut messages: Vec<Value> = past
            .iter()
            .map(|msg| json!({ "role": msg.role, "content": msg.content }))
            .collect();
        messages.push(json!({ "role": "user", "content": user }));
        let disconnected = Arc::new(AtomicBool::new(false));
        let disc = disconnected.clone();
        let tx = emit_tx.clone();
        let call = run_blocking(move || {
            let mut full = String::new();
            // 进入 JSON 代码块（或数组）后不再把原始 JSON 当「分析」推给界面
            let mut json_started = false;
            let res = config::chat_tools_stream(
                &model,
                &system,
                &messages,
                &Value::Null,
                |delta| {
                    full.push_str(delta);
                    if !json_started {
                        let head = full.trim_start();
                        if head.starts_with('[') || full.contains("```") {
                            json_started = true;
                        }
                    }
                    if !json_started {
                        let frame = format!("data:{}\n\n", json!({ "t": "delta", "text": delta }));
                        if tx.send(Ok(frame)).is_err() {
                            disc.store(true, Ordering::Relaxed);
                            return false;
                        }
                    }
                    true
                },
                // 推理模型的思考过程单走 think 帧（与正文分开）
                |think| {
                    let frame = format!("data:{}\n\n", json!({ "t": "think", "text": think }));
                    if tx.send(Ok(frame)).is_err() {
                        disc.store(true, Ordering::Relaxed);
                        return false;
                    }
                    true
                },
            );
            Ok::<_, XError>((res, full))
        })
        .await;
        let (res, full) = match call {
            Ok(pair) => pair,
            Err(err) => {
                emit_event(json!({ "t": "error", "message": err.message }));
                return;
            }
        };
        if disconnected.load(Ordering::Relaxed) {
            return;
        }
        let message = match res {
            Ok(m) => m,
            Err(err) => {
                emit_event(json!({ "t": "error", "message": err.message }));
                return;
            }
        };
        let mut usage: Option<OpsUsage> = None;
        usage_merge(&mut usage, message.get("usage").unwrap_or(&Value::Null));
        let steps: Vec<OpsStepDraft> = match parse_plan_json(&full) {
            Ok(s) => s,
            Err(err) => {
                emit_event(json!({
                    "t": "error",
                    "message": format!("AI 返回的执行计划无法解析：{err}")
                }));
                return;
            }
        };
        let analysis = split_plan_analysis(&full);
        let engine2 = engine.clone();
        let host_id = host.id.clone();
        let goal2 = goal.clone();
        let analysis2 = analysis.clone();
        let emit_run = emit_tx.clone();
        let executed = blocking(move || {
            let store = engine2.store();
            let host = store.ops_get_host(&host_id)?.ok_or_else(not_found_host)?;
            let auto_readonly = store.ops_auto_run_readonly()?;
            let mut run = store.ops_create_run_auto(&host, &goal2, &steps, auto_run)?;
            if !analysis2.is_empty() || usage.is_some() {
                store.ops_set_run_meta(&run.id, &analysis2, usage)?;
                run.analysis = analysis2.clone();
                run.usage = usage;
            }
            let _ = store.ops_audit_add(
                "ai.plan",
                &host.name,
                &format!(
                    "run={} {} 步：{}",
                    run.id,
                    run.steps.len(),
                    truncate_text(&goal2, 160)
                ),
                true,
            );
            let send_run = |r: &OpsRun| {
                let _ = emit_run.send(Ok(format!(
                    "data:{}\n\n",
                    json!({ "t": "run", "run": r })
                )));
            };
            send_run(&run);
            if auto_run {
                return run_auto_blocking_with(&engine2, &run.id, &send_run);
            }
            if auto_readonly {
                let read_ids: Vec<String> = run
                    .steps
                    .iter()
                    .filter(|s| s.risk == "read" && s.status == "pending")
                    .map(|s| s.id.clone())
                    .collect();
                for sid in read_ids {
                    if let Ok(updated) = run_step_blocking(&engine2, &run.id, &sid) {
                        send_run(&updated);
                    }
                }
                if let Some(latest) = store.ops_get_run(&run.id)? {
                    return Ok(latest);
                }
            }
            Ok(run)
        })
        .await;
        match executed {
            Ok(run) => emit_event(json!({ "t": "done", "run": run })),
            Err(err) => emit_event(json!({ "t": "error", "message": err.message })),
        }
    });

    let stream = tokio_stream::wrappers::UnboundedReceiverStream::new(emit_rx);
    (
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, "text/event-stream; charset=utf-8"),
            (header::CACHE_CONTROL, "no-cache, no-transform"),
            (header::CONNECTION, "keep-alive"),
        ],
        Body::from_stream(stream),
    )
        .into_response()
}

/// 自动执行一个计划里所有非高风险步骤（按 seq 顺序）。
/// 遇到 destructive 步骤或执行失败即停下，剩下的保持 pending 交回用户决定。
/// 同步函数：调用方保证在 blocking 线程里。
fn run_auto_blocking(engine: &DevXEngine, run_id: &str) -> devx_core::Result<OpsRun> {
    run_auto_blocking_with(engine, run_id, &|_| {})
}

/// 同 `run_auto_blocking`，每执行完一步把最新 run 交给回调（流式端点用来实时推送进度）。
fn run_auto_blocking_with(
    engine: &DevXEngine,
    run_id: &str,
    on_update: &dyn Fn(&OpsRun),
) -> devx_core::Result<OpsRun> {
    let store = engine.store();
    loop {
        let run = store
            .ops_get_run(run_id)?
            .ok_or_else(|| DevXError::new(ErrorCode::ConnNotFound, "运行记录不存在"))?;
        // 严格按 seq 顺序：遇到任何 pending 的 destructive 就停下，等用户允许/拒绝，
        // 不跳过它去执行后面的步骤（后面的步骤可能依赖它）。
        let next = run.steps.iter().find(|s| s.status == "pending").cloned();
        let Some(step) = next else {
            return Ok(run);
        };
        // 前面的步骤尚未成功（失败 / 被拒绝）时，绝不越过它继续执行后面的步骤
        if run
            .steps
            .iter()
            .any(|s| s.seq < step.seq && !step_progress_ok(s))
        {
            return Ok(run);
        }
        if step.risk == "destructive" {
            return Ok(run);
        }
        let updated = run_step_blocking(engine, run_id, &step.id)?;
        on_update(&updated);
        let outcome = updated.steps.iter().find(|s| s.id == step.id);
        // 成功（或只读诊断正常返回非零退出码）才继续下一步；其余情况停下等处理
        if !outcome.is_some_and(step_progress_ok) {
            return Ok(updated);
        }
    }
}

fn ask_tools() -> Value {
    json!([{
        "type": "function",
        "function": {
            "name": "run_readonly_command",
            "description": "在目标主机上执行一条只读命令并拿回输出，用来了解服务器真实状态（如查进程、磁盘、日志、配置、服务状态、nginx -t 等）。只能执行只读命令，任何写入/修改/删除/重启都会被服务端拒绝。",
            "parameters": {
                "type": "object",
                "properties": {
                    "command": { "type": "string", "description": "只读 shell / PowerShell 命令" }
                },
                "required": ["command"]
            }
        }
    }])
}

fn ask_system_prompt(english: bool, windows: bool) -> String {
    if english {
        format!(
            "You are DevX's server Q&A assistant. Answer the user's question about the target host accurately based on real data.\n\
             You may call `run_readonly_command` to inspect the host (processes, disk, memory, logs, config, service status, etc.) before answering.\n\
             Only strictly read-only commands are allowed; the server rejects any command that writes, modifies, deletes, restarts or changes state.\n\
             Shell: {}. Never use interactive commands. Prefer one simple read-only command per tool call (avoid chaining with ; or &&, avoid echo/redirections) so the read-only check passes; avoid commands producing huge output (pipe to head/tail when possible).\n\
             Keep going with read-only checks as long as they are needed; once you have enough evidence, stop calling tools and give the final answer directly. If a command output is truncated or a command is rejected, do not retry the same thing—use a narrower command or answer from what you already have.\n\
             Keep any text before a tool call to one short sentence (it is shown as the analysis process). Do not repeat command output.\n\
             Answer in the same language as the user, concise and evidence-based, using Markdown: give the conclusion first, then key findings or next steps.\n\
             If the user actually wants to perform a change/installation, explain what should be done and tell them to switch to the \"Agent\" mode where dangerous commands require their approval.",
            if windows { "PowerShell" } else { "sh -lc" }
        )
    } else if windows {
        "你是 DevX 的服务器问答助手。基于目标主机的真实状态准确回答用户问题。\n\
         你可以调用 `run_readonly_command` 执行只读 PowerShell 命令排查（进程、磁盘、内存、日志、配置、服务状态等），再给出回答。\n\
         只允许严格只读命令，任何写入/修改/删除/重启/变更状态的命令都会被服务端拒绝。\n\
         每次只调用一条简单的只读命令（不要用 ; 或 && 拼接、不要用 echo 或重定向），以免被只读校验拒绝；避免输出过大（尽量接 Select-Object -First / -Last）；禁止交互式命令。\n\
         需要排查就继续调用只读命令；信息足够后不要再调用工具，直接给出最终结论；命令输出被截断或命令被拒绝时不要反复重试同一命令，换更窄的查询或基于已有信息作答。\n\
         调用工具前只说一句简短的分析（会显示在「分析过程」里），不要复述命令输出。\n\
         用与用户相同的语言、Markdown 格式简洁作答：先给结论，再列关键依据或建议。\n\
         如果用户其实想安装软件或做变更，请说明该怎么做，并提示切换到「Agent」模式（危险命令会先经用户允许）。".to_string()
    } else {
        "你是 DevX 的服务器问答助手。基于目标主机的真实状态准确回答用户问题。\n\
         你可以调用 `run_readonly_command` 执行只读 shell 命令排查（进程、磁盘、内存、日志、配置、服务状态等），再给出回答。\n\
         只允许严格只读命令，任何写入/修改/删除/重启/变更状态的命令都会被服务端拒绝。\n\
         每次只调用一条简单的只读命令（不要用 ; 或 && 拼接、不要用 echo 或重定向），以免被只读校验拒绝；避免输出过大（尽量接 head/tail/grep）；禁止交互式命令（vim/top/less 等），需要时加 --no-pager 等非交互参数。\n\
         需要排查就继续调用只读命令；信息足够后不要再调用工具，直接给出最终结论；命令输出被截断或命令被拒绝时不要反复重试同一命令，换更窄的查询或基于已有信息作答。\n\
         调用工具前只说一句简短的分析（会显示在「分析过程」里），不要复述命令输出。\n\
         用与用户相同的语言、Markdown 格式简洁作答：先给结论，再列关键依据或建议。\n\
         如果用户其实想安装软件或做变更，请说明该怎么做，并提示切换到「Agent」模式（危险命令会先经用户允许）。".to_string()
    }
}

/// AI 问答（只读排查 + 自然语言回答），SSE 流式推送分析、探测与回答。
/// 与执行计划严格隔离：这里只通过 `classify_risk == "read"` 的命令，永不改动主机。
async fn ask_host(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(req): Json<AskReq>,
) -> Response {
    let question = req.question.trim().to_string();
    if question.is_empty() {
        return (StatusCode::BAD_REQUEST, "请描述你想问的问题").into_response();
    }
    if question.chars().count() > 2000 {
        return (StatusCode::BAD_REQUEST, "问题太长了，请控制在 2000 字以内").into_response();
    }
    let english = req
        .lang
        .as_deref()
        .map(|l| l.to_ascii_lowercase().starts_with("en"))
        .unwrap_or(false);
    let model_id = req.model_id.clone();
    let history = req.history.clone();
    let summary = req.summary.clone();

    let (emit_tx, emit_rx) = tokio::sync::mpsc::unbounded_channel::<Result<String, std::io::Error>>();
    let emit_event = {
        let tx = emit_tx.clone();
        move |payload: Value| {
            let _ = tx.send(Ok(format!("data:{payload}\n\n")));
        }
    };

    let engine = state.engine();
    tokio::spawn(async move {
        let result = blocking({
            let engine = engine.clone();
            let id = id.clone();
            move || engine.store().ops_get_host(&id)?.ok_or_else(not_found_host)
        })
        .await;
        let host: OpsHost = match result {
            Ok(h) => h,
            Err(err) => {
                emit_event(json!({ "t": "error", "message": err.message }));
                return;
            }
        };
        let secret = match host_secret(&engine, &host.id) {
            Ok(s) => s,
            Err(err) => {
                emit_event(json!({ "t": "error", "message": err.message }));
                return;
            }
        };
        let model = match config::resolve(model_id.as_deref()) {
            Ok(m) => m,
            Err(err) => {
                emit_event(json!({ "t": "error", "message": err.message }));
                return;
            }
        };
        let window = crate::api::ai::budget::window_for_model(&model);
        let system = crate::api::ai::budget::summary_system(
            with_server_memory(ask_system_prompt(english, is_windows_os(&host.os))),
            summary.as_deref(),
        );
        let tools = ask_tools();
        let system_tokens = crate::api::ai::context::estimate_tokens(&system);
        let tools_tokens = crate::api::ai::context::estimate_tokens(&tools.to_string());
        let question_tokens = crate::api::ai::context::estimate_tokens(&question);
        let context = crate::api::ai::budget::usage_json(
            window,
            system_tokens,
            tools_tokens,
            crate::api::ai::budget::msgs_tokens(&history) + question_tokens,
            0,
            0,
        );
        emit_event(json!({ "t": "context", "context": context }));
        // 历史按窗口预算裁剪：摘要 + system + 工具定义 + 提问 + 预留输出先扣掉
        let reserve = (window / 4).max(1024);
        let history_budget = window
            .saturating_sub(system_tokens + tools_tokens + question_tokens + reserve)
            .max(512);
        let past = crate::api::ai::budget::fit_history(&history, 16, history_budget, 3000);
        let mut messages: Vec<Value> = past
            .iter()
            .map(|msg| json!({ "role": msg.role, "content": msg.content }))
            .collect();
        messages.push(json!({ "role": "user", "content": question }));
        let context_limit = (window * 70 / 100).max(2048);
        let mut probes: Vec<OpsAskProbe> = Vec::new();
        let mut analysis_parts: Vec<String> = Vec::new();
        let mut answer = String::new();
        let mut usage: Option<OpsUsage> = None;
        let disconnected = Arc::new(AtomicBool::new(false));

        // 模型还在调工具就继续排查，直到它不再调工具、给出正式回答才收尾。
        // 原先是写死的 5 轮，模型排查到一半就被掐断，只剩一句「没能给出结论」。
        // 这里只保留一个很高的安全上限防死循环；真到顶了下面会禁用工具强制它收尾。
        const ASK_MAX_ROUNDS: usize = 24;
        for _round in 0..ASK_MAX_ROUNDS {
            if disconnected.load(Ordering::Relaxed) {
                return;
            }
            let model_c = model.clone();
            let system_c = system.clone();
            let tools_c = tools.clone();
            let messages_c = messages.clone();
            let frames = emit_tx.clone();
            let frames_t = emit_tx.clone();
            let disc = disconnected.clone();
            let disc_t = disconnected.clone();
            // 流式调用：模型的叙述边说边推；工具调用参数在流末尾拼齐
            let message = match run_blocking(move || {
                config::chat_tools_stream(
                    &model_c,
                    &system_c,
                    &messages_c,
                    &tools_c,
                    move |delta| {
                        let frame = format!("data:{}\n\n", json!({ "t": "delta", "text": delta }));
                        if frames.send(Ok(frame)).is_err() {
                            // 客户端已断开：立即停止读上游，不再烧 token
                            disc.store(true, Ordering::Relaxed);
                            return false;
                        }
                        true
                    },
                    // 推理模型的思考过程单走 think 帧：前端渲染进「深度思考」块
                    move |think| {
                        let frame = format!("data:{}\n\n", json!({ "t": "think", "text": think }));
                        if frames_t.send(Ok(frame)).is_err() {
                            disc_t.store(true, Ordering::Relaxed);
                            return false;
                        }
                        true
                    },
                )
            })
            .await
            {
                Ok(m) => m,
                Err(err) => {
                    if !disconnected.load(Ordering::Relaxed) {
                        emit_event(json!({ "t": "error", "message": err.message }));
                    }
                    return;
                }
            };
            if disconnected.load(Ordering::Relaxed) {
                return;
            }
            usage_merge(&mut usage, message.get("usage").unwrap_or(&Value::Null));
            let content = message
                .get("content")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim()
                .to_string();
            let calls = message
                .get("tool_calls")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            // 标记本轮结束：前端据此把已流出的文字归为「分析过程」（calls>0）还是最终回答
            emit_event(json!({ "t": "round", "calls": calls.len() }));
            // 回填 assistant 消息时只带 role/content/tool_calls（去掉 usage 等扩展字段）
            let mut reply = json!({ "role": "assistant", "content": content });
            if !calls.is_empty() {
                reply["tool_calls"] = Value::Array(calls.clone());
            }
            messages.push(reply);
            if calls.is_empty() {
                answer = content;
                break;
            }
            if !content.is_empty() {
                analysis_parts.push(content);
            }
            for call in calls {
                let name = call.get("function").and_then(|f| f.get("name")).and_then(Value::as_str).unwrap_or("");
                let args = match call.get("function").and_then(|f| f.get("arguments")) {
                    Some(Value::String(text)) => serde_json::from_str::<Value>(text).unwrap_or_else(|_| json!({})),
                    Some(value @ Value::Object(_)) => value.clone(),
                    _ => json!({}),
                };
                let call_id = call.get("id").and_then(Value::as_str).unwrap_or("call").to_string();
                let command = args.get("command").and_then(Value::as_str).unwrap_or("").trim().to_string();
                let tool_content = if name != "run_readonly_command" {
                    json!({ "ok": false, "error": "未知工具" }).to_string()
                } else if command.is_empty() {
                    json!({ "ok": false, "error": "命令为空" }).to_string()
                } else if classify_risk("read", &command) != "read" {
                    // 服务端硬闸门：问答模式只允许严格只读命令
                    let msg = if english {
                        "This command is not strictly read-only and was blocked. Only read-only commands are allowed in Ask mode; switch to Agent mode for changes."
                    } else {
                        "该命令不是严格只读命令，已被拒绝。Ask 模式只允许只读排查；如需变更请切换到「Agent」模式。"
                    };
                    // 被拒绝的尝试也落进 probes，刷新/重载会话后活动流与现场一致
                    probes.push(OpsAskProbe { command: command.clone(), stdout: msg.to_string(), ok: false, duration_ms: 0 });
                    emit_event(json!({ "t": "probe", "command": command, "stdout": msg, "ok": false, "durationMs": 0 }));
                    json!({ "ok": false, "error": msg }).to_string()
                } else {
                    let started = Instant::now();
                    let (stdout, ok) = match exec_on_host(&secret, &command, Some(20_000)) {
                        Ok(res) => {
                            let mut out = res.stdout;
                            if !res.stderr.trim().is_empty() {
                                out.push_str("\n[stderr] ");
                                out.push_str(&res.stderr);
                            }
                            (clip_text(&out, ASK_TOOL_OUTPUT_CHARS), res.exit_code == 0)
                        }
                        Err(err) => {
                            let mut detail = err.message;
                            if let Some(d) = err.detail.as_deref().filter(|d| !d.trim().is_empty()) {
                                detail.push('\n');
                                detail.push_str(d);
                            }
                            (clip_text(&detail, 1200), false)
                        }
                    };
                    let duration_ms = started.elapsed().as_millis() as u64;
                    probes.push(OpsAskProbe { command: command.clone(), stdout: stdout.clone(), ok, duration_ms });
                    emit_event(json!({ "t": "probe", "command": command, "stdout": stdout, "ok": ok, "durationMs": duration_ms }));
                    json!({ "ok": ok, "stdout": stdout }).to_string()
                };
                messages.push(json!({
                    "role": "tool",
                    "tool_call_id": call_id,
                    "name": name,
                    "content": tool_content,
                }));
            }
            // 工具输出累积超过窗口上限七成就裁掉较早的消息（固定保留本轮提问）
            if crate::api::ai::budget::values_tokens(&messages) > context_limit {
                let keep_budget = context_limit * 80 / 100;
                let mut trimmed = crate::api::ai::budget::fit_values(&messages, keep_budget);
                let first_user = messages
                    .iter()
                    .find(|m| m.get("role").and_then(Value::as_str) == Some("user"))
                    .cloned();
                if let Some(user) = first_user {
                    if trimmed
                        .first()
                        .and_then(|m| m.get("role"))
                        .and_then(Value::as_str)
                        != Some("user")
                    {
                        trimmed.insert(0, user);
                    }
                }
                if !trimmed.is_empty() {
                    messages = trimmed;
                }
            }
        }
        if answer.is_empty() {
            // 工具调用达到轮次上限仍没给出正文：禁用工具再要一次结论，
            // 否则界面只剩一句「没能给出结论」，前面几轮排查白做。
            messages.push(json!({
                "role": "user",
                "content": if english {
                    "You have reached the inspection round limit. Based on the command outputs already collected above, write the final answer to the user's question now. Do not call any tools."
                } else {
                    "已达到排查轮次上限。请只根据上面已经拿到的命令输出，直接给出对用户问题的最终结论，不要再调用工具。"
                }
            }));
            let model_c = model.clone();
            let system_c = system.clone();
            let messages_c = messages.clone();
            let frames_c = emit_tx.clone();
            let frames_t = emit_tx.clone();
            let disc = disconnected.clone();
            let disc_t = disconnected.clone();
            let forced = run_blocking(move || {
                let mut text = String::new();
                let res = config::chat_tools_stream(
                    &model_c,
                    &system_c,
                    &messages_c,
                    &Value::Null,
                    |delta| {
                        text.push_str(delta);
                        let frame = format!("data:{}\n\n", json!({ "t": "delta", "text": delta }));
                        if frames_c.send(Ok(frame)).is_err() {
                            disc.store(true, Ordering::Relaxed);
                            return false;
                        }
                        true
                    },
                    |think| {
                        let frame = format!("data:{}\n\n", json!({ "t": "think", "text": think }));
                        if frames_t.send(Ok(frame)).is_err() {
                            disc_t.store(true, Ordering::Relaxed);
                            return false;
                        }
                        true
                    },
                );
                Ok::<_, XError>((res, text))
            })
            .await;
            if disconnected.load(Ordering::Relaxed) {
                return;
            }
            if let Ok((Ok(message), streamed)) = forced {
                usage_merge(&mut usage, message.get("usage").unwrap_or(&Value::Null));
                let content = message
                    .get("content")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .trim()
                    .to_string();
                answer = if !content.is_empty() { content } else { streamed.trim().to_string() };
            }
        }
        if answer.is_empty() {
            answer = if english {
                "I ran the checks above but couldn't produce a final answer. Please try rephrasing your question."
            } else {
                "已执行上面的只读排查，但没能给出结论，请换个说法再问一次。"
            }
            .to_string();
            // 没流式吐出过回答时补推一次，保证界面有内容
            emit_event(json!({ "t": "delta", "text": answer }));
        }
        // 保存问答到统一时间线（含只读探测、分析过程与 token 用量）
        let analysis = analysis_parts.join("\n\n");
        let question2 = question.clone();
        let answer2 = answer.clone();
        let probes2 = probes.clone();
        let analysis2 = analysis.clone();
        let saved = blocking(move || {
            let store = engine.store();
            let run = store.ops_create_ask_run(
                &host,
                &question2,
                &answer2,
                &probes2,
                &analysis2,
                usage,
            )?;
            let _ = store.ops_audit_add(
                "ai.ask",
                &host.name,
                &format!("{} 步只读排查：{}", probes2.len(), truncate_text(&question2, 160)),
                true,
            );
            Ok::<_, devx_core::DevXError>(run)
        })
        .await;
        match saved {
            Ok(run) => emit_event(json!({ "t": "done", "run": run })),
            Err(err) => emit_event(json!({ "t": "error", "message": err.message })),
        }
    });

    let stream = tokio_stream::wrappers::UnboundedReceiverStream::new(emit_rx);
    (
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, "text/event-stream; charset=utf-8"),
            (header::CACHE_CONTROL, "no-cache, no-transform"),
            (header::CONNECTION, "keep-alive"),
        ],
        Body::from_stream(stream),
    )
        .into_response()
}

async fn list_runs(
    State(state): State<AppState>,
    Query(query): Query<RunQuery>,
) -> XResult<Json<Value>> {
    let engine = state.engine();
    let limit = query.limit.unwrap_or(30);
    let runs = blocking(move || engine.store().ops_list_runs(query.host_id.as_deref(), limit)).await?;
    Ok(Json(serde_json::to_value(runs)?))
}

async fn get_run(State(state): State<AppState>, Path(id): Path<String>) -> XResult<Json<Value>> {
    let engine = state.engine();
    let run = blocking(move || {
        engine
            .store()
            .ops_get_run(&id)?
            .ok_or_else(|| DevXError::new(ErrorCode::ConnNotFound, "运行记录不存在"))
    })
    .await?;
    Ok(Json(serde_json::to_value(run)?))
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct ClearRunsQuery {
    host_id: Option<String>,
}

async fn delete_run(State(state): State<AppState>, Path(id): Path<String>) -> XResult<Json<Value>> {
    let engine = state.engine();
    let deleted = blocking(move || {
        let store = engine.store();
        let run = store.ops_get_run(&id)?;
        let ok = store.ops_delete_run(&id)?;
        if ok {
            let host_name = run.as_ref().map(|r| r.host_name.clone()).unwrap_or_default();
            let goal = run.as_ref().map(|r| r.goal.clone()).unwrap_or_default();
            let _ = store.ops_audit_add(
                "run.delete",
                &host_name,
                &format!("run={id} {}", truncate_text(&goal, 160)),
                true,
            );
        }
        Ok(ok)
    })
    .await?;
    Ok(Json(json!({ "deleted": deleted })))
}

async fn clear_runs(
    State(state): State<AppState>,
    Query(query): Query<ClearRunsQuery>,
) -> XResult<Json<Value>> {
    let engine = state.engine();
    let host_id = query.host_id.clone().filter(|s| !s.trim().is_empty());
    let deleted = blocking(move || {
        let store = engine.store();
        let n = store.ops_clear_runs(host_id.as_deref())?;
        if n > 0 {
            let actor = match host_id.as_deref() {
                Some(hid) => store
                    .ops_get_host(hid)?
                    .map(|h| h.name)
                    .unwrap_or_else(|| hid.to_string()),
                None => String::new(),
            };
            let _ = store.ops_audit_add("run.clear", &actor, &format!("清空 {n} 条运行记录"), true);
        }
        Ok(n)
    })
    .await?;
    Ok(Json(json!({ "deleted": deleted })))
}

async fn approve_step(
    State(state): State<AppState>,
    Path((run_id, step_id)): Path<(String, String)>,
) -> XResult<Json<Value>> {
    let engine = state.engine();
    let run = blocking(move || {
        let updated = run_step_blocking(&engine, &run_id, &step_id)?;
        // 自动执行模式下，用户允许了高风险步骤后继续把后面的安全步骤跑完
        if updated.auto_run {
            return run_auto_blocking(&engine, &run_id);
        }
        Ok(updated)
    })
    .await?;
    Ok(Json(serde_json::to_value(run)?))
}

async fn reject_step(
    State(state): State<AppState>,
    Path((run_id, step_id)): Path<(String, String)>,
) -> XResult<Json<Value>> {
    let engine = state.engine();
    let run = blocking(move || {
        let store = engine.store();
        let run = store
            .ops_get_run(&run_id)?
            .ok_or_else(|| DevXError::new(ErrorCode::ConnNotFound, "运行记录不存在"))?;
        let step: OpsStep = run
            .steps
            .iter()
            .find(|s| s.id == step_id)
            .cloned()
            .ok_or_else(|| DevXError::new(ErrorCode::ConnNotFound, "步骤不存在"))?;
        if step.status != "pending" {
            return Err(DevXError::new(ErrorCode::ConnInvalid, "该步骤已经处理过了"));
        }
        store.ops_reject_step(&step_id)?;
        let mut updated = store
            .ops_get_run(&run_id)?
            .ok_or_else(|| DevXError::new(ErrorCode::ConnNotFound, "运行记录不存在"))?;
        let status = devx_core::ops::derive_run_status(&updated.steps);
        let ok_count = updated.steps.iter().filter(|s| s.status == "success").count();
        let summary = format!("{ok_count}/{} 步已成功", updated.steps.len());
        store.ops_set_run_status(&run_id, status, &summary)?;
        updated.status = status.to_string();
        updated.summary = summary;
        let _ = store.ops_audit_add(
            "run.step.reject",
            &run.host_name,
            &format!("run={run_id} step={step_id} {}", truncate_text(&step.command, 180)),
            true,
        );
        Ok(updated)
    })
    .await?;
    Ok(Json(serde_json::to_value(run)?))
}

async fn list_audit(
    State(state): State<AppState>,
    Query(query): Query<AuditQuery>,
) -> XResult<Json<Value>> {
    let engine = state.engine();
    let limit = query.limit.unwrap_or(100);
    let rows = blocking(move || engine.store().ops_audit_list(limit)).await?;
    Ok(Json(serde_json::to_value(rows)?))
}

async fn get_settings(State(state): State<AppState>) -> XResult<Json<Value>> {
    let engine = state.engine();
    let (auto_run, groups, pins) = blocking(move || {
        let store = engine.store();
        Ok((
            store.ops_auto_run_readonly()?,
            store.ops_host_groups()?,
            store.ops_host_pins()?,
        ))
    })
    .await?;
    Ok(Json(json!({
        "readOnlyAutoRun": auto_run,
        "hostGroups": groups,
        "hostPins": pins
    })))
}

async fn put_settings(
    State(state): State<AppState>,
    Json(patch): Json<SettingsPatch>,
) -> XResult<Json<Value>> {
    let engine = state.engine();
    let (auto_run, groups, pins) = blocking(move || {
        let store = engine.store();
        if let Some(value) = patch.read_only_auto_run {
            store.ops_set_auto_run_readonly(value)?;
        }
        if let Some(list) = patch.host_groups {
            store.ops_set_host_groups(&list)?;
        }
        if let Some(list) = patch.host_pins {
            store.ops_set_host_pins(&list)?;
        }
        Ok((
            store.ops_auto_run_readonly()?,
            store.ops_host_groups()?,
            store.ops_host_pins()?,
        ))
    })
    .await?;
    Ok(Json(json!({
        "readOnlyAutoRun": auto_run,
        "hostGroups": groups,
        "hostPins": pins
    })))
}
