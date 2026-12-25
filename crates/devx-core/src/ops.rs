//! 平台运维底座（服务器主机 / SSH 执行 / AI 操作计划 / 审计）。
//!
//! 这一层刻意只放在内核：存储（`ops_*` 表）、SSH 执行、风险判定、AI 计划解析全是
//! 「逻辑」，未来桌面 / CLI / Web 壳共用同一份行为 —— 否则各壳对「哪条命令算高风险」
//! 会有各自的理解。
//!
//! ## 三条护栏
//!
//! 1. **AI 只生成计划，不直接执行**。每条步骤落库为 `pending`，只有用户明确确认后
//!    web 层才会调用 [`exec_on_host`]。计划里声明的风险等级由 [`classify_risk`]
//!    用命令本身重新判定一遍 —— 模型把 `rm -rf` 标成「只读」也不会被放过。
//! 2. **主机口令/私钥口令复用连接口令的落盘加密**（`secret::encode`），列表接口永远只给
//!    `has_password` / `has_passphrase`，明文只在真正建连的一瞬间从库里解出来。
//! 3. **审计只追加**：建主机、测试连接、AI 生成计划、每步确认/拒绝/执行、手动终端
//!    全部写进 `ops_audit`，界面删主机也不会把它抹掉。

use std::collections::HashMap;
use std::io::{Read, Write};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use base64::Engine as _;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::error::{DevXError, ErrorCode, Result};
use crate::storage::{now_iso, Store};
use crate::tunnel::{self, SshAuth};

/// 只读步骤自动执行的开关（默认关闭：每一步都要用户确认）。
pub const SETTING_READONLY_AUTORUN: &str = "ops.readOnlyAutoRun";
/// 服务器主机分组：纯分组路径列表（没有主机归属的目录也要留在树上）。
pub const SETTING_HOST_GROUPS: &str = "ops.hostGroups";
/// 服务器主机分组置顶列表（顺序即置顶优先级）。
pub const SETTING_HOST_PINS: &str = "ops.hostPins";

/// 单次命令/脚本输出上限（超出截断，避免 `cat` 大文件把内存和界面拖死）。
const MAX_OUTPUT_BYTES: usize = 512 * 1024;
/// 单个文件上传/下载上限（在线文件管理走内存缓冲，避免把大文件拖垮内核）。
pub const OPS_FILE_TRANSFER_LIMIT: u64 = 64 * 1024 * 1024;
/// 默认与最大命令超时。
const DEFAULT_TIMEOUT_MS: u64 = 60_000;
const MAX_TIMEOUT_MS: u64 = 300_000;
/// 一次 AI 计划最多接受多少步（模型偶尔会列十几步，超过的直接截掉）。
const MAX_PLAN_STEPS: usize = 12;

// ------------------------------------------------------------------ 数据模型

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct OpsHost {
    pub id: String,
    pub name: String,
    pub host: String,
    pub port: u16,
    pub username: String,
    pub auth_type: String,
    pub key_path: String,
    pub os: String,
    pub note: String,
    /// 环境标识：`DEV` / `TEST` / `PROD`（默认 `DEV`）。
    pub env: String,
    /// 所属分组路径（`公司/研发`；空串表示未分组）。
    pub group: String,
    /// SSH 连接/握手超时（秒）。
    pub connect_timeout_secs: u32,
    /// SSH TCP 保活探测间隔（秒；0 = 关闭）。
    pub keepalive_secs: u32,
    /// 是否启用 SSH 压缩。
    pub compress: bool,
    /// 跳板机/代理配置（通过它转到目标主机）；空串 = 直连。
    pub jump_host: String,
    pub jump_port: u16,
    pub jump_user: String,
    pub jump_auth_type: String,
    pub jump_key_path: String,
    pub has_jump_password: bool,
    pub has_jump_passphrase: bool,
    /// 代理方式：none / ssh / socks5 / http（旧数据为空时按 jump_host 推断）。
    #[serde(default)]
    pub proxy_type: String,
    pub created_at: String,
    pub updated_at: String,
    pub has_password: bool,
    pub has_passphrase: bool,
    /// RDP 显示与重定向预设（JSON 对象；空对象表示用默认预设）。
    #[serde(default)]
    pub rdp_options: Value,
}

/// 新建 / 编辑主机时前端提交的字段。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OpsHostInput {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub host: String,
    #[serde(default)]
    pub port: Option<u16>,
    #[serde(default)]
    pub username: String,
    #[serde(default)]
    pub auth_type: Option<String>,
    #[serde(default)]
    pub password: Option<String>,
    #[serde(default)]
    pub key_path: Option<String>,
    #[serde(default)]
    pub passphrase: Option<String>,
    #[serde(default)]
    pub os: Option<String>,
    #[serde(default)]
    pub note: Option<String>,
    /// 环境标识：`DEV` / `TEST` / `PROD`；不传/留空 = 新增默认 `DEV`、编辑沿用旧值。
    #[serde(default)]
    pub env: Option<String>,
    /// 所属分组；不传 = 编辑时沿用旧值。
    #[serde(default)]
    pub group: Option<String>,
    /// SSH 连接超时（秒）；不传 = 沿旧值 / 默认 10。
    #[serde(default)]
    pub connect_timeout_secs: Option<u32>,
    /// SSH 保活间隔（秒，0 = 关闭）；不传 = 沿旧值 / 默认 30。
    #[serde(default)]
    pub keepalive_secs: Option<u32>,
    /// 是否启用 SSH 压缩；不传 = 沿旧值 / 默认关闭。
    #[serde(default)]
    pub compress: Option<bool>,
    /// 代理方式：`none` / `ssh` / `socks5` / `http`；不传 = 按旧逻辑推断。
    #[serde(default)]
    pub proxy_type: Option<String>,
    /// 跳板机/代理配置：`jumpHost` 为空串 = 关闭代理并清空其凭据；不传 = 沿旧值。
    #[serde(default)]
    pub jump_host: Option<String>,
    #[serde(default)]
    pub jump_port: Option<u16>,
    #[serde(default)]
    pub jump_user: Option<String>,
    #[serde(default)]
    pub jump_auth_type: Option<String>,
    #[serde(default)]
    pub jump_password: Option<String>,
    #[serde(default)]
    pub jump_key_path: Option<String>,
    #[serde(default)]
    pub jump_passphrase: Option<String>,
    /// RDP 显示与重定向预设；不传 = 编辑时沿用旧值。
    #[serde(default)]
    pub rdp_options: Option<Value>,
}

/// 只在建连时使用的明文凭据（不序列化给前端）。
#[derive(Debug, Clone, Default)]
pub struct OpsHostSecret {
    pub id: String,
    pub name: String,
    pub host: String,
    pub port: u16,
    pub username: String,
    pub auth_type: String,
    pub password: String,
    pub key_path: String,
    pub passphrase: String,
    pub os: String,
    pub connect_timeout_secs: u32,
    pub keepalive_secs: u32,
    pub compress: bool,
    /// 跳板机/代理（空串 = 直连）；密码/口令短语已解密，只在建连时短暂使用。
    pub proxy_type: String,
    pub jump_host: String,
    pub jump_port: u16,
    pub jump_user: String,
    pub jump_auth_type: String,
    pub jump_password: String,
    pub jump_key_path: String,
    pub jump_passphrase: String,
    /// 已持久化的 RDP 预设（JSON 对象）。
    pub rdp_options: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct OpsStepDraft {
    pub title: String,
    pub command: String,
    pub risk: String,
    pub explain: String,
    pub verify_command: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct OpsStep {
    pub id: String,
    pub run_id: String,
    pub seq: i64,
    pub title: String,
    pub command: String,
    pub risk: String,
    pub explain: String,
    pub verify_command: String,
    pub status: String,
    pub stdout: String,
    pub stderr: String,
    pub exit_code: Option<i32>,
    pub error: String,
    pub approved_at: String,
    pub started_at: String,
    pub finished_at: String,
}

/// AI 问答时执行的只读探测（命令 + 输出）。
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct OpsAskProbe {
    pub command: String,
    pub stdout: String,
    pub ok: bool,
    /// 命令执行耗时（毫秒）；老记录没有该字段，反序列化为 0
    #[serde(default)]
    pub duration_ms: u64,
}

/// 一次运行累计的 token 用量（问答多轮调用按轮相加；上游未提供时为 None）。
#[derive(Debug, Clone, Copy, Serialize, Deserialize, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct OpsUsage {
    #[serde(default)]
    pub prompt_tokens: u64,
    #[serde(default)]
    pub completion_tokens: u64,
    #[serde(default)]
    pub total_tokens: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct OpsRun {
    pub id: String,
    pub host_id: String,
    pub host_name: String,
    pub goal: String,
    pub status: String,
    pub summary: String,
    pub created_at: String,
    pub finished_at: String,
    /// 'act'=执行计划 / 'ask'=问答对话
    pub kind: String,
    /// 问答的最终自然语言回答（kind='ask' 时有值）
    pub answer: String,
    /// 问答中 AI 跑过的只读探测
    pub probes: Vec<OpsAskProbe>,
    /// 是否自动执行非高风险步骤（kind='act'）
    pub auto_run: bool,
    /// AI 分析过程（问答的中间推理 / 规划阶段的简短分析），界面可折叠展示
    #[serde(default)]
    pub analysis: String,
    /// 整次运行累计的 token 用量（上游未返回 usage 时为 None）
    #[serde(default)]
    pub usage: Option<OpsUsage>,
    pub steps: Vec<OpsStep>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct OpsAudit {
    pub id: i64,
    pub ts: String,
    pub actor: String,
    pub action: String,
    pub target: String,
    pub detail: String,
    pub ok: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct OpsExecResult {
    pub stdout: String,
    pub stderr: String,
    pub exit_code: i32,
    pub duration_ms: u64,
    pub truncated: bool,
    /// 命令结束后的远端工作目录（Linux 终端命令回传；其它场景为 None）。
    pub cwd: Option<String>,
    /// 远端用户主目录（用于把 `/home/<user>` 显示成 `~`）。
    pub home: Option<String>,
}

/// 终端 Tab 补全候选项：`value` 为替换当前词的完整文本（目录已带末尾 `/`）。
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct OpsCompletionItem {
    pub value: String,
    pub is_dir: bool,
}

/// 终端 Tab 补全结果。
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct OpsCompletion {
    pub candidates: Vec<OpsCompletionItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct OpsDisk {
    pub mount: String,
    pub total: u64,
    pub used: u64,
    pub avail: u64,
    pub use_pct: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct OpsOverview {
    pub hostname: String,
    pub user: String,
    pub os: String,
    pub kernel: String,
    pub arch: String,
    pub cpu_model: String,
    pub uptime: String,
    pub cpu_cores: u64,
    pub load: String,
    /// 实时 CPU 使用率（0–100），采样失败时为 None。
    pub cpu_percent: Option<f64>,
    /// 进程总数，读取失败时为 None。
    pub process_count: Option<u64>,
    pub mem_total: u64,
    pub mem_used: u64,
    pub mem_avail: u64,
    pub swap_total: u64,
    pub swap_used: u64,
    pub disks: Vec<OpsDisk>,
    pub addresses: Vec<String>,
    pub disk_total: u64,
    pub disk_used: u64,
    pub disk_avail: u64,
    pub disk_use_pct: String,
    pub collected_at: String,
}

/// 概览趋势采样的单点数据（CPU 使用率 + 内存使用率）。
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct OpsTrend {
    pub cpu_percent: f64,
    pub mem_percent: f64,
    pub mem_used: u64,
    pub mem_total: u64,
    pub collected_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct OpsProcess {
    pub pid: u32,
    pub user: String,
    pub cpu: f64,
    pub mem: f64,
    pub rss_kb: u64,
    /// 进程所属服务名（systemd unit 或容器名；无归属时为空）。
    pub service: String,
    pub command: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct OpsService {
    pub unit: String,
    pub load: String,
    pub active: String,
    pub sub: String,
    pub description: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct OpsHostPort {
    pub proto: String,
    pub state: String,
    pub local: String,
    pub peer: String,
    pub process: String,
}

/// 远程文件/目录条目（SFTP）。
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct OpsFileEntry {
    pub name: String,
    /// 远端完整路径（统一用 `/` 分隔，Windows 远程主机同样可被 SFTP 接受）。
    pub path: String,
    pub is_dir: bool,
    pub size: u64,
    /// 修改时间（Unix 秒；0 表示未知）。
    pub modified: u64,
}

/// 目录列表响应：规范化后的当前路径、上级路径（无上级时为 `null`）与条目。
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct OpsFileList {
    pub path: String,
    pub parent: Option<String>,
    pub entries: Vec<OpsFileEntry>,
}

// ------------------------------------------------------------------ 表结构

/// 建表（幂等）。由 `Store::from_connection` 在打开库时调用。
pub fn ensure_schema(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS ops_host (
            id TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            host TEXT NOT NULL,
            port INTEGER NOT NULL DEFAULT 22,
            username TEXT NOT NULL,
            auth_type TEXT NOT NULL DEFAULT 'password',
            password_enc TEXT NOT NULL DEFAULT '',
            key_path TEXT NOT NULL DEFAULT '',
            passphrase_enc TEXT NOT NULL DEFAULT '',
            os TEXT NOT NULL DEFAULT '',
            note TEXT NOT NULL DEFAULT '',
            env TEXT NOT NULL DEFAULT 'DEV',
            group_name TEXT NOT NULL DEFAULT '',
            connect_timeout_secs INTEGER NOT NULL DEFAULT 10,
            keepalive_secs INTEGER NOT NULL DEFAULT 30,
            compress INTEGER NOT NULL DEFAULT 0,
            jump_host TEXT NOT NULL DEFAULT '',
            jump_port INTEGER NOT NULL DEFAULT 22,
            jump_user TEXT NOT NULL DEFAULT '',
            jump_auth_type TEXT NOT NULL DEFAULT 'password',
            jump_password_enc TEXT NOT NULL DEFAULT '',
            jump_key_path TEXT NOT NULL DEFAULT '',
            jump_passphrase_enc TEXT NOT NULL DEFAULT '',
            rdp_json TEXT NOT NULL DEFAULT '',
            proxy_type TEXT NOT NULL DEFAULT '',
            created_at TEXT NOT NULL,
            updated_at TEXT NOT NULL
        );
        CREATE TABLE IF NOT EXISTS ops_run (
            id TEXT PRIMARY KEY,
            host_id TEXT NOT NULL,
            host_name TEXT NOT NULL DEFAULT '',
            goal TEXT NOT NULL DEFAULT '',
            status TEXT NOT NULL DEFAULT 'planned',
            summary TEXT NOT NULL DEFAULT '',
            created_at TEXT NOT NULL,
            finished_at TEXT NOT NULL DEFAULT '',
            kind TEXT NOT NULL DEFAULT 'act',
            answer TEXT NOT NULL DEFAULT '',
            probes_json TEXT NOT NULL DEFAULT '',
            auto_run INTEGER NOT NULL DEFAULT 0,
            analysis TEXT NOT NULL DEFAULT '',
            usage_json TEXT NOT NULL DEFAULT ''
        );
        CREATE TABLE IF NOT EXISTS ops_step (
            id TEXT PRIMARY KEY,
            run_id TEXT NOT NULL,
            seq INTEGER NOT NULL,
            title TEXT NOT NULL DEFAULT '',
            command TEXT NOT NULL DEFAULT '',
            risk TEXT NOT NULL DEFAULT 'change',
            explain TEXT NOT NULL DEFAULT '',
            verify_cmd TEXT NOT NULL DEFAULT '',
            status TEXT NOT NULL DEFAULT 'pending',
            stdout TEXT NOT NULL DEFAULT '',
            stderr TEXT NOT NULL DEFAULT '',
            exit_code INTEGER,
            error TEXT NOT NULL DEFAULT '',
            approved_at TEXT NOT NULL DEFAULT '',
            started_at TEXT NOT NULL DEFAULT '',
            finished_at TEXT NOT NULL DEFAULT ''
        );
        CREATE INDEX IF NOT EXISTS idx_ops_step_run ON ops_step(run_id, seq);
        CREATE TABLE IF NOT EXISTS ops_audit (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            ts TEXT NOT NULL,
            actor TEXT NOT NULL DEFAULT 'local',
            action TEXT NOT NULL,
            target TEXT NOT NULL DEFAULT '',
            detail TEXT NOT NULL DEFAULT '',
            ok INTEGER NOT NULL DEFAULT 1
        );",
    )?;
    // 旧库补列（幂等）：分组、环境与 SSH 选项是后加的。
    for (col, ddl) in [
        ("env", "TEXT NOT NULL DEFAULT 'DEV'"),
        ("group_name", "TEXT NOT NULL DEFAULT ''"),
        ("connect_timeout_secs", "INTEGER NOT NULL DEFAULT 10"),
        ("keepalive_secs", "INTEGER NOT NULL DEFAULT 30"),
        ("compress", "INTEGER NOT NULL DEFAULT 0"),
        ("jump_host", "TEXT NOT NULL DEFAULT ''"),
        ("jump_port", "INTEGER NOT NULL DEFAULT 22"),
        ("jump_user", "TEXT NOT NULL DEFAULT ''"),
        ("jump_auth_type", "TEXT NOT NULL DEFAULT 'password'"),
        ("jump_password_enc", "TEXT NOT NULL DEFAULT ''"),
        ("jump_key_path", "TEXT NOT NULL DEFAULT ''"),
        ("jump_passphrase_enc", "TEXT NOT NULL DEFAULT ''"),
        ("rdp_json", "TEXT NOT NULL DEFAULT ''"),
        ("proxy_type", "TEXT NOT NULL DEFAULT ''"),
    ] {
        let exists: i64 = conn.query_row(
            &format!(
                "SELECT COUNT(*) FROM pragma_table_info('ops_host') WHERE name = '{}'",
                col
            ),
            [],
            |row| row.get(0),
        )?;
        if exists == 0 {
            conn.execute(
                &format!("ALTER TABLE ops_host ADD COLUMN {} {}", col, ddl),
                [],
            )?;
        }
    }
    // 旧库补列（幂等）：AI 问答与自动执行是后加的。
    for (col, ddl) in [
        ("kind", "TEXT NOT NULL DEFAULT 'act'"),
        ("answer", "TEXT NOT NULL DEFAULT ''"),
        ("probes_json", "TEXT NOT NULL DEFAULT ''"),
        ("auto_run", "INTEGER NOT NULL DEFAULT 0"),
        ("analysis", "TEXT NOT NULL DEFAULT ''"),
        ("usage_json", "TEXT NOT NULL DEFAULT ''"),
    ] {
        let exists: i64 = conn.query_row(
            &format!(
                "SELECT COUNT(*) FROM pragma_table_info('ops_run') WHERE name = '{}'",
                col
            ),
            [],
            |row| row.get(0),
        )?;
        if exists == 0 {
            conn.execute(
                &format!("ALTER TABLE ops_run ADD COLUMN {} {}", col, ddl),
                [],
            )?;
        }
    }
    Ok(())
}

fn new_id(prefix: &str) -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let seq = SEQ.fetch_add(1, Ordering::Relaxed);
    format!("{prefix}_{nanos:x}_{seq:x}")
}

fn ops_err(message: impl Into<String>) -> DevXError {
    DevXError::new(ErrorCode::ConnInvalid, message.into())
}

// ------------------------------------------------------------------ 存储：主机

/// 规范化分组路径：按 `/` 拆段、去空白、丢弃空段；`a / b` → `a/b`。
pub fn normalize_group_path(raw: &str) -> String {
    raw.split('/')
        .map(str::trim)
        .filter(|seg| !seg.is_empty())
        .collect::<Vec<_>>()
        .join("/")
}

/// 规范化主机系统类型：只区分 `windows` 与 `linux`（默认）。
fn normalize_host_os(raw: &str) -> String {
    if raw.trim().eq_ignore_ascii_case("windows") {
        "windows".to_string()
    } else {
        "linux".to_string()
    }
}

/// 规范化主机环境标识：只接受 `DEV` / `TEST` / `PROD`（大小写不敏感），空串回落 `DEV`。
fn normalize_host_env(raw: &str) -> Result<String> {
    let value = raw.trim().to_ascii_uppercase();
    if value.is_empty() {
        return Ok("DEV".to_string());
    }
    match value.as_str() {
        "DEV" | "TEST" | "PROD" => Ok(value),
        _ => Err(ops_err("环境只能是 DEV、TEST 或 PROD")),
    }
}

/// 解析后的代理配置（明文，仅保存前/建连前短暂存在）。
#[derive(Debug, Clone)]
struct JumpPlain {
    proxy_type: String,
    host: String,
    port: u16,
    user: String,
    auth_type: String,
    password: String,
    key_path: String,
    passphrase: String,
}

fn empty_jump() -> JumpPlain {
    JumpPlain {
        proxy_type: "none".to_string(),
        host: String::new(),
        port: 22,
        user: String::new(),
        auth_type: "password".to_string(),
        password: String::new(),
        key_path: String::new(),
        passphrase: String::new(),
    }
}

/// 归一化代理方式：空值/未知值按旧数据语义回落（有 jump_host = ssh，没有 = none）。
pub fn normalize_proxy_type(raw: &str, jump_host: &str) -> String {
    match raw.trim().to_ascii_lowercase().as_str() {
        "none" => "none".to_string(),
        "ssh" => "ssh".to_string(),
        "socks5" => "socks5".to_string(),
        "http" => "http".to_string(),
        _ => {
            if jump_host.trim().is_empty() {
                "none".to_string()
            } else {
                "ssh".to_string()
            }
        }
    }
}

fn default_proxy_port(kind: &str) -> u16 {
    match kind {
        "socks5" => 1080,
        "http" => 8080,
        _ => 22,
    }
}

/// 表单里的代理字段 → 合法配置：`proxyType = none` 或旧式 `jumpHost` 空串 = 关闭并清空凭据；
/// 不传 = 沿用旧值，口令/口令短语留空时沿用已存值（与主认证方式口径一致）。
fn resolve_jump(input: &OpsHostInput, existing: Option<&OpsHostSecret>) -> Result<JumpPlain> {
    let existing_kind = existing
        .map(|e| normalize_proxy_type(&e.proxy_type, &e.jump_host))
        .unwrap_or_else(|| "none".to_string());
    let explicit = input
        .proxy_type
        .as_deref()
        .map(str::trim)
        .filter(|v| !v.is_empty());
    let kind: String = match explicit {
        Some(raw) => {
            let lower = raw.to_ascii_lowercase();
            if !matches!(lower.as_str(), "none" | "ssh" | "socks5" | "http") {
                return Err(ops_err("代理方式只能是 none / ssh / socks5 / http"));
            }
            lower
        }
        None => match input.jump_host.as_deref().map(str::trim) {
            Some("") => "none".to_string(),
            Some(_) => "ssh".to_string(),
            None => existing_kind,
        },
    };
    if kind == "none" {
        return Ok(empty_jump());
    }
    // 只有「同一种代理方式」才沿用已存的代理凭据/地址；从 SSH 切到 SOCKS5 不能把 SSH 口令当代理口令
    let existing_same = existing.filter(|e| {
        normalize_proxy_type(&e.proxy_type, &e.jump_host) == kind
            && !e.jump_host.trim().is_empty()
    });
    let host = match input.jump_host.as_deref().map(str::trim) {
        Some(v) if !v.is_empty() => v.to_string(),
        Some(_) => return Err(ops_err("请填写代理服务器地址")),
        None => existing_same
            .map(|e| e.jump_host.clone())
            .filter(|h| !h.trim().is_empty())
            .ok_or_else(|| ops_err("请填写代理服务器地址"))?,
    };
    let port = match input.jump_port {
        Some(0) => return Err(ops_err("代理端口必须在 1~65535 之间")),
        Some(p) => p,
        None => match existing_same {
            Some(e) if e.jump_port != 0 => e.jump_port,
            _ => default_proxy_port(&kind),
        },
    };
    if port == 0 {
        return Err(ops_err("代理端口必须在 1~65535 之间"));
    }

    if kind == "ssh" {
        let user = match input.jump_user.as_deref() {
            Some(v) => v.trim().to_string(),
            None => existing_same
                .map(|e| e.jump_user.clone())
                .unwrap_or_default(),
        };
        if user.is_empty() {
            return Err(ops_err("请填写 SSH 代理用户"));
        }
        let auth_type = match input
            .jump_auth_type
            .as_deref()
            .map(str::trim)
            .filter(|v| !v.is_empty())
        {
            Some(v) => v.to_ascii_lowercase(),
            None => existing_same
                .map(|e| e.jump_auth_type.clone())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| "password".to_string()),
        };
        if auth_type != "password" && auth_type != "key" {
            return Err(ops_err("SSH 代理认证方式只能是密码或私钥"));
        }
        let password = if auth_type == "password" {
            input
                .jump_password
                .as_deref()
                .filter(|p| !p.is_empty())
                .map(str::to_string)
                .or_else(|| {
                    existing_same
                        .map(|e| e.jump_password.clone())
                        .filter(|p| !p.is_empty())
                })
                .ok_or_else(|| ops_err("请填写 SSH 代理密码"))?
        } else {
            String::new()
        };
        let key_path = if auth_type == "key" {
            let path = input
                .jump_key_path
                .as_deref()
                .map(str::trim)
                .filter(|p| !p.is_empty())
                .map(str::to_string)
                .or_else(|| {
                    existing_same
                        .map(|e| e.jump_key_path.clone())
                        .filter(|p| !p.trim().is_empty())
                })
                .unwrap_or_default();
            if path.is_empty() {
                return Err(ops_err("请填写 SSH 代理私钥路径"));
            }
            path
        } else {
            String::new()
        };
        let passphrase = if auth_type == "key" {
            input
                .jump_passphrase
                .as_deref()
                .filter(|p| !p.is_empty())
                .map(str::to_string)
                .or_else(|| existing_same.map(|e| e.jump_passphrase.clone()))
                .unwrap_or_default()
        } else {
            String::new()
        };
        return Ok(JumpPlain {
            proxy_type: "ssh".to_string(),
            host,
            port,
            user,
            auth_type,
            password,
            key_path,
            passphrase,
        });
    }

    // SOCKS5 / HTTP：用户名与密码均可选（内网无认证代理很常见）
    let user = match input.jump_user.as_deref() {
        Some(v) => v.trim().to_string(),
        None => existing_same
            .map(|e| e.jump_user.clone())
            .unwrap_or_default(),
    };
    let password = input
        .jump_password
        .as_deref()
        .filter(|p| !p.is_empty())
        .map(str::to_string)
        .or_else(|| {
            existing_same
                .map(|e| e.jump_password.clone())
                .filter(|p| !p.is_empty())
        })
        .unwrap_or_default();
    Ok(JumpPlain {
        proxy_type: kind,
        host,
        port,
        user,
        auth_type: "password".to_string(),
        password,
        key_path: String::new(),
        passphrase: String::new(),
    })
}

fn parse_rdp_json(raw: &str) -> Value {
    serde_json::from_str::<Value>(raw.trim())
        .ok()
        .filter(|v| v.is_object())
        .unwrap_or_else(|| serde_json::json!({}))
}

fn host_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<OpsHost> {
    let password_enc: String = row.get(11)?;
    let passphrase_enc: String = row.get(12)?;
    let env: String = row.get(24)?;
    let rdp_raw: String = row.get::<_, Option<String>>(25)?.unwrap_or_default();
    let jump_host: String = row.get(17)?;
    let proxy_raw: String = row.get::<_, Option<String>>(26)?.unwrap_or_default();
    Ok(OpsHost {
        id: row.get(0)?,
        name: row.get(1)?,
        host: row.get(2)?,
        port: row.get::<_, i64>(3)? as u16,
        username: row.get(4)?,
        auth_type: row.get(5)?,
        key_path: row.get(6)?,
        os: row.get(7)?,
        note: row.get(8)?,
        env: if env.trim().is_empty() {
            "DEV".to_string()
        } else {
            env.trim().to_ascii_uppercase()
        },
        group: row.get(13)?,
        connect_timeout_secs: row.get::<_, i64>(14)?.clamp(1, 120) as u32,
        keepalive_secs: row.get::<_, i64>(15)?.clamp(0, 3600) as u32,
        compress: row.get::<_, i64>(16)? != 0,
        created_at: row.get(9)?,
        updated_at: row.get(10)?,
        has_password: !password_enc.is_empty(),
        has_passphrase: !passphrase_enc.is_empty(),
        proxy_type: normalize_proxy_type(&proxy_raw, &jump_host),
        jump_host,
        jump_port: row.get::<_, i64>(18)?.clamp(1, 65535) as u16,
        jump_user: row.get(19)?,
        jump_auth_type: row.get(20)?,
        jump_key_path: row.get(21)?,
        has_jump_password: !row.get::<_, String>(22)?.is_empty(),
        has_jump_passphrase: !row.get::<_, String>(23)?.is_empty(),
        rdp_options: parse_rdp_json(&rdp_raw),
    })
}

impl Store {
    pub fn ops_list_hosts(&self) -> Result<Vec<OpsHost>> {
        let conn = self.lock();
        let mut stmt = conn.prepare(
            "SELECT id, name, host, port, username, auth_type, key_path, os, note, \
                    created_at, updated_at, password_enc, passphrase_enc, group_name, \
                    connect_timeout_secs, keepalive_secs, compress, \
                    jump_host, jump_port, jump_user, jump_auth_type, jump_key_path, \
                    jump_password_enc, jump_passphrase_enc, env, rdp_json, proxy_type \
             FROM ops_host ORDER BY updated_at DESC, name COLLATE NOCASE ASC",
        )?;
        let rows = stmt
            .query_map([], host_from_row)?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }

    pub fn ops_get_host(&self, id: &str) -> Result<Option<OpsHost>> {
        let conn = self.lock();
        let host = conn
            .query_row(
                "SELECT id, name, host, port, username, auth_type, key_path, os, note, \
                        created_at, updated_at, password_enc, passphrase_enc, group_name, \
                        connect_timeout_secs, keepalive_secs, compress, \
                        jump_host, jump_port, jump_user, jump_auth_type, jump_key_path, \
                        jump_password_enc, jump_passphrase_enc, env, rdp_json, proxy_type \
                 FROM ops_host WHERE id = ?1",
                params![id],
                host_from_row,
            )
            .optional()?;
        Ok(host)
    }

    /// 仅更新主机的 RDP 显示/重定向预设（详情面板「保存预设」用），不动连接信息与凭据。
    pub fn ops_set_rdp_options(&self, id: &str, rdp_options: &Value) -> Result<OpsHost> {
        if !rdp_options.is_object() {
            return Err(ops_err("RDP 设置格式不正确"));
        }
        {
            let conn = self.lock();
            let changed = conn.execute(
                "UPDATE ops_host SET rdp_json = ?2, updated_at = ?3 WHERE id = ?1",
                params![id, rdp_options.to_string(), now_iso()],
            )?;
            if changed == 0 {
                return Err(DevXError::new(ErrorCode::ConnNotFound, "主机不存在"));
            }
        }
        self.ops_get_host(id)?
            .ok_or_else(|| DevXError::new(ErrorCode::ConnNotFound, "主机不存在"))
    }

    /// 解出连接所需的明文凭据（只在建连时短暂使用）。
    pub fn ops_get_host_secret(&self, id: &str) -> Result<Option<OpsHostSecret>> {
        let key = self.secret_key();
        let conn = self.lock();
        let row: Option<(
            String,
            String,
            String,
            i64,
            String,
            String,
            String,
            String,
            String,
            String,
            i64,
            i64,
            i64,
            String,
            i64,
            String,
            String,
            String,
            String,
            String,
            String,
            String,
        )> = conn
            .query_row(
                "SELECT id, name, host, port, username, auth_type, password_enc, key_path, \
                        passphrase_enc, os, connect_timeout_secs, keepalive_secs, compress, \
                        jump_host, jump_port, jump_user, jump_auth_type, jump_password_enc, \
                        jump_key_path, jump_passphrase_enc, rdp_json, proxy_type \
                 FROM ops_host WHERE id = ?1",
                params![id],
                |row| {
                    Ok((
                        row.get(0)?,
                        row.get(1)?,
                        row.get(2)?,
                        row.get(3)?,
                        row.get(4)?,
                        row.get(5)?,
                        row.get(6)?,
                        row.get(7)?,
                        row.get(8)?,
                        row.get(9)?,
                        row.get(10)?,
                        row.get(11)?,
                        row.get(12)?,
                        row.get(13)?,
                        row.get(14)?,
                        row.get(15)?,
                        row.get(16)?,
                        row.get(17)?,
                        row.get(18)?,
                        row.get(19)?,
                        row.get::<_, Option<String>>(20)?.unwrap_or_default(),
                        row.get::<_, Option<String>>(21)?.unwrap_or_default(),
                    ))
                },
            )
            .optional()?;
        Ok(row.map(
            |(
                id,
                name,
                host,
                port,
                username,
                auth_type,
                password_enc,
                key_path,
                passphrase_enc,
                os,
                connect_timeout_secs,
                keepalive_secs,
                compress,
                jump_host,
                jump_port,
                jump_user,
                jump_auth_type,
                jump_password_enc,
                jump_key_path,
                jump_passphrase_enc,
                rdp_json,
                proxy_raw,
            )| OpsHostSecret {
                id,
                name,
                host,
                port: port as u16,
                username,
                auth_type,
                password: crate::secret::decode_or_plain(&password_enc, &key),
                key_path,
                passphrase: crate::secret::decode_or_plain(&passphrase_enc, &key),
                os,
                connect_timeout_secs: connect_timeout_secs.clamp(1, 120) as u32,
                keepalive_secs: keepalive_secs.clamp(0, 3600) as u32,
                compress: compress != 0,
                proxy_type: normalize_proxy_type(&proxy_raw, &jump_host),
                jump_host,
                jump_port: jump_port.clamp(1, 65535) as u16,
                jump_user,
                jump_auth_type: if jump_auth_type.is_empty() {
                    "password".to_string()
                } else {
                    jump_auth_type
                },
                jump_password: crate::secret::decode_or_plain(&jump_password_enc, &key),
                jump_key_path,
                jump_passphrase: crate::secret::decode_or_plain(&jump_passphrase_enc, &key),
                rdp_options: parse_rdp_json(&rdp_json),
            },
        ))
    }

    /// 按表单输入拼出建连凭据（用于「测试连接」未保存的主机；`id` 非空时沿用已存口令/私钥）。
    pub fn ops_secret_for_input(&self, input: &OpsHostInput, id: Option<&str>) -> Result<OpsHostSecret> {
        let existing = match id {
            Some(existing_id) if !existing_id.is_empty() => self.ops_get_host_secret(existing_id)?,
            _ => None,
        };
        let host = input.host.trim().to_string();
        let username = input.username.trim().to_string();
        if host.is_empty() {
            return Err(ops_err("请填写主机地址"));
        }
        if username.is_empty() {
            return Err(ops_err("请填写用户名"));
        }
        let port = input.port.unwrap_or(22);
        if port == 0 {
            return Err(ops_err("端口必须在 1~65535 之间"));
        }
        let auth_type = input
            .auth_type
            .as_deref()
            .unwrap_or("password")
            .trim()
            .to_ascii_lowercase();
        if auth_type != "password" && auth_type != "key" {
            return Err(ops_err("认证方式只能是密码或私钥"));
        }
        let password = if auth_type == "password" {
            input
                .password
                .as_deref()
                .filter(|p| !p.is_empty())
                .map(str::to_string)
                .or_else(|| existing.as_ref().map(|e| e.password.clone()).filter(|p| !p.is_empty()))
                .ok_or_else(|| ops_err("请填写登录密码"))?
        } else {
            String::new()
        };
        let key_path = input
            .key_path
            .as_deref()
            .map(str::trim)
            .filter(|p| !p.is_empty())
            .map(str::to_string)
            .or_else(|| existing.as_ref().map(|e| e.key_path.clone()).filter(|p| !p.is_empty()))
            .unwrap_or_default();
        if auth_type == "key" && key_path.is_empty() {
            return Err(ops_err("请填写私钥文件路径"));
        }
        let passphrase = if auth_type == "key" {
            input
                .passphrase
                .as_deref()
                .filter(|p| !p.is_empty())
                .map(str::to_string)
                .or_else(|| existing.as_ref().map(|e| e.passphrase.clone()))
                .unwrap_or_default()
        } else {
            String::new()
        };
        let name = input
            .name
            .trim()
            .to_string();
        let name = if name.is_empty() {
            existing
                .as_ref()
                .map(|e| e.name.clone())
                .filter(|n| !n.is_empty())
                .unwrap_or_else(|| host.clone())
        } else {
            name
        };
        let os_raw = input
            .os
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .or_else(|| {
                existing
                    .as_ref()
                    .map(|e| e.os.trim())
                    .filter(|s| !s.is_empty())
            })
            .unwrap_or("linux");
        let os = normalize_host_os(os_raw);
        let connect_timeout_secs = input
            .connect_timeout_secs
            .unwrap_or_else(|| existing.as_ref().map(|e| e.connect_timeout_secs).unwrap_or(10))
            .clamp(1, 120);
        let keepalive_secs = input
            .keepalive_secs
            .unwrap_or_else(|| existing.as_ref().map(|e| e.keepalive_secs).unwrap_or(30))
            .min(3600);
        let compress = input
            .compress
            .unwrap_or_else(|| existing.as_ref().map(|e| e.compress).unwrap_or(false));
        let jump = resolve_jump(input, existing.as_ref())?;
        Ok(OpsHostSecret {
            id: id.unwrap_or("").to_string(),
            name,
            host,
            port,
            username,
            auth_type,
            password,
            key_path,
            passphrase,
            os,
            connect_timeout_secs,
            keepalive_secs,
            compress,
            proxy_type: jump.proxy_type,
            jump_host: jump.host,
            jump_port: jump.port,
            jump_user: jump.user,
            jump_auth_type: jump.auth_type,
            jump_password: jump.password,
            jump_key_path: jump.key_path,
            jump_passphrase: jump.passphrase,
            rdp_options: input
                .rdp_options
                .clone()
                .filter(|v| v.is_object())
                .or_else(|| existing.as_ref().map(|e| e.rdp_options.clone()))
                .unwrap_or_else(|| serde_json::json!({})),
        })
    }

    /// 新建（`id = None`）或更新主机；口令留空 = 沿用旧值（仅编辑时）。
    pub fn ops_save_host(&self, input: &OpsHostInput, id: Option<&str>) -> Result<OpsHost> {
        let name = input.name.trim().to_string();
        let host = input.host.trim().to_string();
        let username = input.username.trim().to_string();
        if name.is_empty() || host.is_empty() || username.is_empty() {
            return Err(ops_err("请填写名称、主机地址和用户名"));
        }
        let port = input.port.unwrap_or(22);
        if port == 0 {
            return Err(ops_err("端口必须在 1~65535 之间"));
        }
        let auth_type = input
            .auth_type
            .as_deref()
            .unwrap_or("password")
            .trim()
            .to_ascii_lowercase();
        if auth_type != "password" && auth_type != "key" {
            return Err(ops_err("认证方式只能是密码或私钥"));
        }
        let key = self.secret_key();
        let now = now_iso();
        let existing_secret = match id {
            Some(existing_id) => self.ops_get_host_secret(existing_id)?,
            None => None,
        };
        let jump = resolve_jump(input, existing_secret.as_ref())?;
        let jump_password_enc = if jump.auth_type == "password" && !jump.password.is_empty() {
            crate::secret::encode(&jump.password, &key)
        } else {
            String::new()
        };
        let jump_passphrase_enc = if jump.auth_type == "key" && !jump.passphrase.is_empty() {
            crate::secret::encode(&jump.passphrase, &key)
        } else {
            String::new()
        };

        let saved_id = {
            let conn = self.lock();
            let existing: (String, String, String, String, String, String, String, i64, i64, i64, String, String) = match id {
                Some(existing_id) => conn
                    .query_row(
                        "SELECT password_enc, passphrase_enc, key_path, os, note, name, group_name, \
                                connect_timeout_secs, keepalive_secs, compress, env, rdp_json \
                         FROM ops_host WHERE id = ?1",
                        params![existing_id],
                        |row| {
                            Ok((
                                row.get(0)?,
                                row.get(1)?,
                                row.get(2)?,
                                row.get(3)?,
                                row.get(4)?,
                                row.get(5)?,
                                row.get(6)?,
                                row.get(7)?,
                                row.get(8)?,
                                row.get(9)?,
                                row.get(10)?,
                                row.get::<_, Option<String>>(11)?.unwrap_or_default(),
                            ))
                        },
                    )
                    .optional()?
                    .ok_or_else(|| DevXError::new(ErrorCode::ConnNotFound, "主机不存在"))?,
                None => (
                    String::new(),
                    String::new(),
                    String::new(),
                    String::new(),
                    String::new(),
                    String::new(),
                    String::new(),
                    10,
                    30,
                    0,
                    String::new(),
                    String::new(),
                ),
            };
            let rdp_json = match input.rdp_options.as_ref().filter(|v| v.is_object()) {
                Some(v) => v.to_string(),
                None => existing.11.clone(),
            };
            // 重名检查：同名会让左侧列表与 AI 上下文说不清是哪台
            let duplicate: Option<String> = conn
                .query_row(
                    "SELECT id FROM ops_host WHERE name = ?1 AND id <> ?2 LIMIT 1",
                    params![name, id.unwrap_or("")],
                    |row| row.get(0),
                )
                .optional()?;
            if duplicate.is_some() {
                return Err(ops_err(format!("名称为「{name}」的主机已存在")));
            }

            let key_path = input
                .key_path
                .as_deref()
                .map(str::trim)
                .map(str::to_string)
                .unwrap_or_else(|| existing.2.clone());
            let os_raw = input
                .os
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| {
                    if existing.3.trim().is_empty() {
                        "linux"
                    } else {
                        existing.3.as_str()
                    }
                });
            let os = normalize_host_os(os_raw);
            let note = input.note.clone().unwrap_or_else(|| existing.4.clone());
            let group = input
                .group
                .as_deref()
                .map(normalize_group_path)
                .unwrap_or_else(|| normalize_group_path(&existing.6));
            if group.chars().count() > 200 {
                return Err(ops_err("分组路径太长（最多 200 个字符）"));
            }
            let env = match input.env.as_deref().map(str::trim).filter(|v| !v.is_empty()) {
                Some(raw) => normalize_host_env(raw)?,
                None if existing.10.trim().is_empty() => "DEV".to_string(),
                None => normalize_host_env(&existing.10)?,
            };
            let connect_timeout_secs = input
                .connect_timeout_secs
                .map(|v| v as i64)
                .unwrap_or(existing.7)
                .clamp(1, 120);
            let keepalive_secs = input
                .keepalive_secs
                .map(|v| v as i64)
                .unwrap_or(existing.8)
                .clamp(0, 3600);
            let compress = input.compress.unwrap_or(existing.9 != 0) as i64;

            let password_enc = if auth_type == "key" {
                String::new()
            } else if let Some(plain) = input.password.as_deref().filter(|p| !p.is_empty()) {
                crate::secret::encode(plain, &key)
            } else {
                existing.0.clone()
            };
            if auth_type == "password" && password_enc.is_empty() {
                return Err(ops_err("请填写登录密码"));
            }
            if auth_type == "key" && key_path.is_empty() {
                return Err(ops_err("请填写私钥文件路径"));
            }
            let passphrase_enc = if auth_type != "key" {
                String::new()
            } else if let Some(plain) = input.passphrase.as_deref().filter(|p| !p.is_empty()) {
                crate::secret::encode(plain, &key)
            } else {
                existing.1.clone()
            };

            let final_id = id.map(str::to_string).unwrap_or_else(|| new_id("host"));
            if id.is_some() {
                conn.execute(
                    "UPDATE ops_host SET name = ?2, host = ?3, port = ?4, username = ?5, \
                        auth_type = ?6, password_enc = ?7, key_path = ?8, passphrase_enc = ?9, \
                        os = ?10, note = ?11, group_name = ?12, connect_timeout_secs = ?13, \
                        keepalive_secs = ?14, compress = ?15, jump_host = ?16, jump_port = ?17, \
                        jump_user = ?18, jump_auth_type = ?19, jump_password_enc = ?20, \
                        jump_key_path = ?21, jump_passphrase_enc = ?22, env = ?23, rdp_json = ?24, \
                        proxy_type = ?26, updated_at = ?25 \
                     WHERE id = ?1",
                    params![
                        final_id, name, host, port as i64, username, auth_type, password_enc,
                        key_path, passphrase_enc, os, note, group, connect_timeout_secs,
                        keepalive_secs, compress, jump.host, jump.port as i64, jump.user,
                        jump.auth_type, jump_password_enc, jump.key_path, jump_passphrase_enc,
                        env, rdp_json, now, jump.proxy_type
                    ],
                )?;
            } else {
                conn.execute(
                    "INSERT INTO ops_host (id, name, host, port, username, auth_type, password_enc, \
                        key_path, passphrase_enc, os, note, group_name, connect_timeout_secs, \
                        keepalive_secs, compress, jump_host, jump_port, jump_user, jump_auth_type, \
                        jump_password_enc, jump_key_path, jump_passphrase_enc, env, rdp_json, \
                        proxy_type, created_at, updated_at) \
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, \
                             ?18, ?19, ?20, ?21, ?22, ?23, ?24, ?25, ?26, ?26)",
                    params![
                        final_id, name, host, port as i64, username, auth_type, password_enc,
                        key_path, passphrase_enc, os, note, group, connect_timeout_secs,
                        keepalive_secs, compress, jump.host, jump.port as i64, jump.user,
                        jump.auth_type, jump_password_enc, jump.key_path, jump_passphrase_enc,
                        env, rdp_json, jump.proxy_type, now
                    ],
                )?;
            }
            final_id
        };
        self.ops_get_host(&saved_id)?
            .ok_or_else(|| DevXError::new(ErrorCode::StorageFailed, "主机保存后读取失败"))
    }

    pub fn ops_delete_host(&self, id: &str) -> Result<bool> {
        let conn = self.lock();
        let n = conn.execute("DELETE FROM ops_host WHERE id = ?1", params![id])?;
        Ok(n > 0)
    }

    // -------------------------------------------------------------- 存储：运行/步骤

    pub fn ops_create_run(&self, host: &OpsHost, goal: &str, steps: &[OpsStepDraft]) -> Result<OpsRun> {
        self.ops_create_run_auto(host, goal, steps, false)
    }

    /// 同 `ops_create_run`，但可标记「自动执行非高风险步骤」。
    pub fn ops_create_run_auto(
        &self,
        host: &OpsHost,
        goal: &str,
        steps: &[OpsStepDraft],
        auto_run: bool,
    ) -> Result<OpsRun> {
        let now = now_iso();
        let run_id = new_id("run");
        let mut built_steps = Vec::with_capacity(steps.len());
        {
            let mut conn = self.lock();
            let tx = conn.transaction()?;
            tx.execute(
                "INSERT INTO ops_run (id, host_id, host_name, goal, status, summary, created_at, finished_at, kind, auto_run) \
                 VALUES (?1, ?2, ?3, ?4, 'planned', '', ?5, '', 'act', ?6)",
                params![run_id, host.id, host.name, goal, now, auto_run as i64],
            )?;
            for (i, step) in steps.iter().enumerate() {
                let step_id = new_id("step");
                let seq = (i + 1) as i64;
                tx.execute(
                    "INSERT INTO ops_step (id, run_id, seq, title, command, risk, explain, verify_cmd, status) \
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 'pending')",
                    params![
                        step_id, run_id, seq, step.title, step.command, step.risk, step.explain,
                        step.verify_command
                    ],
                )?;
                built_steps.push(OpsStep {
                    id: step_id,
                    run_id: run_id.clone(),
                    seq,
                    title: step.title.clone(),
                    command: step.command.clone(),
                    risk: step.risk.clone(),
                    explain: step.explain.clone(),
                    verify_command: step.verify_command.clone(),
                    status: "pending".to_string(),
                    ..Default::default()
                });
            }
            tx.commit()?;
        }
        Ok(OpsRun {
            id: run_id,
            host_id: host.id.clone(),
            host_name: host.name.clone(),
            goal: goal.to_string(),
            status: "planned".to_string(),
            summary: String::new(),
            created_at: now,
            finished_at: String::new(),
            kind: "act".to_string(),
            answer: String::new(),
            probes: Vec::new(),
            auto_run,
            analysis: String::new(),
            usage: None,
            steps: built_steps,
        })
    }

    /// 写入运行的分析过程与 token 用量（建 run 之后由 web 层补写）。
    pub fn ops_set_run_meta(&self, run_id: &str, analysis: &str, usage: Option<OpsUsage>) -> Result<()> {
        let usage_json = usage
            .and_then(|u| serde_json::to_string(&u).ok())
            .unwrap_or_default();
        let conn = self.lock();
        conn.execute(
            "UPDATE ops_run SET analysis = ?2, usage_json = ?3 WHERE id = ?1",
            params![run_id, analysis, usage_json],
        )?;
        Ok(())
    }

    /// 保存一次 AI 问答（只读排查 + 自然语言回答），与执行计划共用同一条时间线。
    pub fn ops_create_ask_run(
        &self,
        host: &OpsHost,
        question: &str,
        answer: &str,
        probes: &[OpsAskProbe],
        analysis: &str,
        usage: Option<OpsUsage>,
    ) -> Result<OpsRun> {
        let now = now_iso();
        let run_id = new_id("run");
        let probes_json = serde_json::to_string(probes).unwrap_or_else(|_| "[]".into());
        let usage_json = usage
            .and_then(|u| serde_json::to_string(&u).ok())
            .unwrap_or_default();
        let summary: String = answer.chars().take(120).collect();
        {
            let conn = self.lock();
            conn.execute(
                "INSERT INTO ops_run (id, host_id, host_name, goal, status, summary, created_at, finished_at, kind, answer, probes_json, auto_run, analysis, usage_json) \
                 VALUES (?1, ?2, ?3, ?4, 'completed', ?5, ?6, ?6, 'ask', ?7, ?8, 0, ?9, ?10)",
                params![run_id, host.id, host.name, question, summary, now, answer, probes_json, analysis, usage_json],
            )?;
        }
        Ok(OpsRun {
            id: run_id,
            host_id: host.id.clone(),
            host_name: host.name.clone(),
            goal: question.to_string(),
            status: "completed".to_string(),
            summary,
            created_at: now.clone(),
            finished_at: now,
            kind: "ask".to_string(),
            answer: answer.to_string(),
            probes: probes.to_vec(),
            auto_run: false,
            analysis: analysis.to_string(),
            usage,
            steps: Vec::new(),
        })
    }

    pub fn ops_get_run(&self, id: &str) -> Result<Option<OpsRun>> {
        let conn = self.lock();
        let run = conn
            .query_row(
                "SELECT id, host_id, host_name, goal, status, summary, created_at, finished_at, \
                        kind, answer, probes_json, auto_run, analysis, usage_json \
                 FROM ops_run WHERE id = ?1",
                params![id],
                run_from_row,
            )
            .optional()?;
        Ok(match run {
            Some(mut run) => {
                run.steps = load_steps(&conn, &run.id)?;
                Some(run)
            }
            None => None,
        })
    }

    /// 某台主机（或全部）的最近运行；每条的步骤都带上（界面展开即可看详情）。
    pub fn ops_list_runs(&self, host_id: Option<&str>, limit: usize) -> Result<Vec<OpsRun>> {
        let limit = limit.clamp(1, 200) as i64;
        let conn = self.lock();
        let mut runs: Vec<OpsRun> = match host_id.map(str::trim).filter(|s| !s.is_empty()) {
            Some(hid) => {
                let mut stmt = conn.prepare(
                    "SELECT id, host_id, host_name, goal, status, summary, created_at, finished_at, \
                            kind, answer, probes_json, auto_run, analysis, usage_json \
                     FROM ops_run WHERE host_id = ?1 ORDER BY created_at DESC LIMIT ?2",
                )?;
                let rows = stmt
                    .query_map(params![hid, limit], run_from_row)?
                    .collect::<rusqlite::Result<Vec<_>>>()?;
                rows
            }
            None => {
                let mut stmt = conn.prepare(
                    "SELECT id, host_id, host_name, goal, status, summary, created_at, finished_at, \
                            kind, answer, probes_json, auto_run, analysis, usage_json \
                     FROM ops_run ORDER BY created_at DESC LIMIT ?1",
                )?;
                let rows = stmt
                    .query_map(params![limit], run_from_row)?
                    .collect::<rusqlite::Result<Vec<_>>>()?;
                rows
            }
        };
        for run in &mut runs {
            run.steps = load_steps(&conn, &run.id)?;
        }
        Ok(runs)
    }

    /// 删除一条运行记录及其步骤（审计日志保留，不随记录删除）。
    pub fn ops_delete_run(&self, id: &str) -> Result<bool> {
        let mut conn = self.lock();
        let tx = conn.transaction()?;
        tx.execute("DELETE FROM ops_step WHERE run_id = ?1", params![id])?;
        let n = tx.execute("DELETE FROM ops_run WHERE id = ?1", params![id])?;
        tx.commit()?;
        Ok(n > 0)
    }

    /// 清空运行记录及其步骤；`host_id` 为空 = 清空所有主机。返回删除的 run 条数。
    pub fn ops_clear_runs(&self, host_id: Option<&str>) -> Result<usize> {
        let mut conn = self.lock();
        let tx = conn.transaction()?;
        let n = match host_id.map(str::trim).filter(|s| !s.is_empty()) {
            Some(hid) => {
                tx.execute(
                    "DELETE FROM ops_step WHERE run_id IN (SELECT id FROM ops_run WHERE host_id = ?1)",
                    params![hid],
                )?;
                tx.execute("DELETE FROM ops_run WHERE host_id = ?1", params![hid])?
            }
            None => {
                tx.execute("DELETE FROM ops_step", [])?;
                tx.execute("DELETE FROM ops_run", [])?
            }
        };
        tx.commit()?;
        Ok(n)
    }

    pub fn ops_mark_step_running(&self, step_id: &str) -> Result<()> {
        let now = now_iso();
        let conn = self.lock();
        conn.execute(
            "UPDATE ops_step SET status = 'running', approved_at = ?2, started_at = ?2, \
                finished_at = '' WHERE id = ?1",
            params![step_id, now],
        )?;
        Ok(())
    }

    pub fn ops_finish_step(
        &self,
        step_id: &str,
        status: &str,
        stdout: &str,
        exit_code: Option<i32>,
        error: &str,
    ) -> Result<()> {
        let now = now_iso();
        let conn = self.lock();
        conn.execute(
            "UPDATE ops_step SET status = ?2, stdout = ?3, exit_code = ?4, error = ?5, finished_at = ?6 \
             WHERE id = ?1",
            params![step_id, status, stdout, exit_code, error, now],
        )?;
        Ok(())
    }

    /// 自动修复重试时更新当前步骤的命令（以及原本缺失的验证命令）。
    pub fn ops_update_step_command(
        &self,
        step_id: &str,
        command: &str,
        verify_command: Option<&str>,
    ) -> Result<()> {
        let conn = self.lock();
        match verify_command {
            Some(verify) => conn.execute(
                "UPDATE ops_step SET command = ?2, verify_cmd = ?3 WHERE id = ?1",
                params![step_id, command, verify],
            )?,
            None => conn.execute(
                "UPDATE ops_step SET command = ?2 WHERE id = ?1",
                params![step_id, command],
            )?,
        };
        Ok(())
    }

    pub fn ops_reject_step(&self, step_id: &str) -> Result<()> {
        let now = now_iso();
        let conn = self.lock();
        conn.execute(
            "UPDATE ops_step SET status = 'rejected', finished_at = ?2 WHERE id = ?1",
            params![step_id, now],
        )?;
        Ok(())
    }

    pub fn ops_set_run_status(&self, run_id: &str, status: &str, summary: &str) -> Result<()> {
        let finished = matches!(status, "completed" | "failed" | "cancelled");
        let now = now_iso();
        let conn = self.lock();
        conn.execute(
            "UPDATE ops_run SET status = ?2, summary = ?3, finished_at = CASE WHEN ?4 THEN ?5 ELSE finished_at END \
             WHERE id = ?1",
            params![run_id, status, summary, finished, now],
        )?;
        Ok(())
    }

    // -------------------------------------------------------------- 存储：审计/设置

    pub fn ops_audit_add(&self, action: &str, target: &str, detail: &str, ok: bool) -> Result<()> {
        let conn = self.lock();
        conn.execute(
            "INSERT INTO ops_audit (ts, actor, action, target, detail, ok) VALUES (?1, 'local', ?2, ?3, ?4, ?5)",
            params![now_iso(), action, target, detail, if ok { 1 } else { 0 }],
        )?;
        Ok(())
    }

    pub fn ops_audit_list(&self, limit: usize) -> Result<Vec<OpsAudit>> {
        let limit = limit.clamp(1, 500) as i64;
        let conn = self.lock();
        let mut stmt = conn.prepare(
            "SELECT id, ts, actor, action, target, detail, ok FROM ops_audit ORDER BY id DESC LIMIT ?1",
        )?;
        let rows = stmt
            .query_map(params![limit], |row| {
                Ok(OpsAudit {
                    id: row.get(0)?,
                    ts: row.get(1)?,
                    actor: row.get(2)?,
                    action: row.get(3)?,
                    target: row.get(4)?,
                    detail: row.get(5)?,
                    ok: row.get::<_, i64>(6)? != 0,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }

    pub fn ops_auto_run_readonly(&self) -> Result<bool> {
        self.get_bool_setting(SETTING_READONLY_AUTORUN, false)
    }

    pub fn ops_set_auto_run_readonly(&self, enabled: bool) -> Result<()> {
        self.set_setting(SETTING_READONLY_AUTORUN, if enabled { "1" } else { "0" })
    }

    // -------------------------------------------------------------- 存储：主机分组

    fn read_path_list(&self, key: &str) -> Result<Vec<String>> {
        let raw = self.get_setting(key)?.unwrap_or_default();
        if raw.trim().is_empty() {
            return Ok(Vec::new());
        }
        let list: Vec<String> = serde_json::from_str(&raw).unwrap_or_default();
        let mut out = Vec::new();
        for item in list {
            let path = normalize_group_path(&item);
            if !path.is_empty() && !out.contains(&path) {
                out.push(path);
            }
        }
        Ok(out)
    }

    fn write_path_list(&self, key: &str, items: &[String]) -> Result<Vec<String>> {
        let mut out = Vec::new();
        for item in items {
            let path = normalize_group_path(item);
            if !path.is_empty() && !out.contains(&path) {
                out.push(path);
            }
        }
        let raw = serde_json::to_string(&out)
            .map_err(|err| DevXError::new(ErrorCode::StorageFailed, err.to_string()))?;
        self.set_setting(key, &raw)?;
        Ok(out)
    }

    /// 纯分组（没有主机归属的目录也要保留在树上）。
    pub fn ops_host_groups(&self) -> Result<Vec<String>> {
        self.read_path_list(SETTING_HOST_GROUPS)
    }

    pub fn ops_set_host_groups(&self, groups: &[String]) -> Result<Vec<String>> {
        self.write_path_list(SETTING_HOST_GROUPS, groups)
    }

    /// 置顶分组（按列表顺序优先）。
    pub fn ops_host_pins(&self) -> Result<Vec<String>> {
        self.read_path_list(SETTING_HOST_PINS)
    }

    pub fn ops_set_host_pins(&self, pins: &[String]) -> Result<Vec<String>> {
        self.write_path_list(SETTING_HOST_PINS, pins)
    }

    /// 把单台主机移到指定分组（空串 = 未分组）。
    pub fn ops_move_host_group(&self, id: &str, group: &str) -> Result<OpsHost> {
        let group = normalize_group_path(group);
        if group.chars().count() > 200 {
            return Err(ops_err("分组路径太长（最多 200 个字符）"));
        }
        {
            let conn = self.lock();
            let changed = conn.execute(
                "UPDATE ops_host SET group_name = ?2 WHERE id = ?1",
                params![id, group],
            )?;
            if changed == 0 {
                return Err(DevXError::new(ErrorCode::ConnNotFound, "主机不存在"));
            }
        }
        self.ops_get_host(id)?
            .ok_or_else(|| DevXError::new(ErrorCode::ConnNotFound, "主机不存在"))
    }

    /// 重命名分组（含子分组）：主机归属、纯分组与置顶路径一起改。返回受影响主机数。
    pub fn ops_rename_host_group(&self, from: &str, to: &str) -> Result<usize> {
        let from = normalize_group_path(from);
        let to = normalize_group_path(to);
        if from.is_empty() || to.is_empty() {
            return Err(ops_err("分组名不能为空"));
        }
        if from == to {
            return Ok(0);
        }
        if to == from || to.starts_with(&format!("{from}/")) {
            return Err(ops_err("不能把分组移动到它自己下面"));
        }
        if to.chars().count() > 200 {
            return Err(ops_err("分组路径太长（最多 200 个字符）"));
        }
        let map_path = |g: &str| -> Option<String> {
            if g == from {
                Some(to.clone())
            } else {
                g.strip_prefix(&format!("{from}/"))
                    .map(|rest| format!("{to}/{rest}"))
            }
        };
        let mut moved = 0usize;
        {
            let mut conn = self.lock();
            let tx = conn.transaction()?;
            let rows: Vec<(String, String)> = {
                let mut stmt = tx.prepare(
                    "SELECT id, group_name FROM ops_host \
                     WHERE group_name = ?1 OR substr(group_name, 1, length(?1) + 1) = ?1 || '/'",
                )?;
                let iter = stmt.query_map(params![from], |row| {
                    Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
                })?;
                iter.collect::<rusqlite::Result<Vec<_>>>()?
            };
            for (id, g) in rows {
                if let Some(next) = map_path(&g) {
                    tx.execute(
                        "UPDATE ops_host SET group_name = ?2 WHERE id = ?1",
                        params![id, next],
                    )?;
                    moved += 1;
                }
            }
            tx.commit()?;
        }
        let next_groups = self.mapped_path_list(self.ops_host_groups()?, |g| map_path(g))?;
        self.ops_set_host_groups(&next_groups)?;
        let next_pins = self.mapped_path_list(self.ops_host_pins()?, |p| map_path(p))?;
        self.ops_set_host_pins(&next_pins)?;
        Ok(moved)
    }

    fn mapped_path_list(
        &self,
        items: Vec<String>,
        map: impl Fn(&str) -> Option<String>,
    ) -> Result<Vec<String>> {
        let mut out = Vec::new();
        for item in items {
            let next = map(&item).unwrap_or(item);
            let next = normalize_group_path(&next);
            if !next.is_empty() && !out.contains(&next) {
                out.push(next);
            }
        }
        Ok(out)
    }

    /// 删除分组（含子分组）的目录记录；组内主机保留并移回未分组。返回被移出的主机数。
    pub fn ops_delete_host_group(&self, path: &str) -> Result<usize> {
        let path = normalize_group_path(path);
        if path.is_empty() {
            return Err(ops_err("默认分组不能删除"));
        }
        let moved = {
            let conn = self.lock();
            conn.execute(
                "UPDATE ops_host SET group_name = '' \
                 WHERE group_name = ?1 OR substr(group_name, 1, length(?1) + 1) = ?1 || '/'",
                params![path],
            )?
        };
        let prefix = format!("{path}/");
        let groups: Vec<String> = self
            .ops_host_groups()?
            .into_iter()
            .filter(|g| g != &path && !g.starts_with(&prefix))
            .collect();
        self.ops_set_host_groups(&groups)?;
        let pins: Vec<String> = self
            .ops_host_pins()?
            .into_iter()
            .filter(|p| p != &path && !p.starts_with(&prefix))
            .collect();
        self.ops_set_host_pins(&pins)?;
        Ok(moved)
    }
}

fn run_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<OpsRun> {
    let probes_json: String = row.get(10)?;
    let probes: Vec<OpsAskProbe> =
        serde_json::from_str(&probes_json).unwrap_or_default();
    let usage_json: String = row.get(13)?;
    let usage: Option<OpsUsage> = if usage_json.trim().is_empty() {
        None
    } else {
        serde_json::from_str(&usage_json).ok()
    };
    Ok(OpsRun {
        id: row.get(0)?,
        host_id: row.get(1)?,
        host_name: row.get(2)?,
        goal: row.get(3)?,
        status: row.get(4)?,
        summary: row.get(5)?,
        created_at: row.get(6)?,
        finished_at: row.get(7)?,
        kind: row.get::<_, String>(8)?.if_empty("act"),
        answer: row.get(9)?,
        probes,
        auto_run: row.get::<_, i64>(11)? != 0,
        analysis: row.get(12)?,
        usage,
        steps: Vec::new(),
    })
}

trait IfEmpty {
    fn if_empty(self, fallback: &str) -> String;
}
impl IfEmpty for String {
    fn if_empty(self, fallback: &str) -> String {
        if self.trim().is_empty() { fallback.to_string() } else { self }
    }
}

fn load_steps(conn: &Connection, run_id: &str) -> rusqlite::Result<Vec<OpsStep>> {
    let mut stmt = conn.prepare(
        "SELECT id, run_id, seq, title, command, risk, explain, verify_cmd, status, stdout, stderr, \
                exit_code, error, approved_at, started_at, finished_at \
         FROM ops_step WHERE run_id = ?1 ORDER BY seq ASC",
    )?;
    let rows = stmt
        .query_map(params![run_id], |row| {
            Ok(OpsStep {
                id: row.get(0)?,
                run_id: row.get(1)?,
                seq: row.get(2)?,
                title: row.get(3)?,
                command: row.get(4)?,
                risk: row.get(5)?,
                explain: row.get(6)?,
                verify_command: row.get(7)?,
                status: row.get(8)?,
                stdout: row.get(9)?,
                stderr: row.get(10)?,
                exit_code: row.get(11)?,
                error: row.get(12)?,
                approved_at: row.get(13)?,
                started_at: row.get(14)?,
                finished_at: row.get(15)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows)
}

// ------------------------------------------------------------------ SSH 执行

/// 系统类型是否为 Windows（其余一律按 Linux 处理）。
pub fn is_windows_os(os: &str) -> bool {
    os.trim().eq_ignore_ascii_case("windows")
}

fn is_windows_host(host: &OpsHostSecret) -> bool {
    is_windows_os(&host.os)
}

/// 测试连接用的探针命令：Windows 走 PowerShell，Linux 走 sh。
pub fn test_probe_command(os: &str) -> &'static str {
    if is_windows_os(os) {
        "Write-Output 'devx-ok'"
    } else {
        "printf 'devx-ok\\n'"
    }
}

/// 把脚本文本编码成 `powershell -EncodedCommand` 需要的 UTF-16LE Base64。
fn encode_powershell(script: &str) -> String {
    let mut bytes = Vec::with_capacity(script.len() * 2);
    for unit in script.encode_utf16() {
        bytes.extend_from_slice(&unit.to_le_bytes());
    }
    base64::engine::general_purpose::STANDARD.encode(bytes)
}

/// 生成通过 SSH exec 交给 Windows 默认 shell 的 PowerShell 命令行。
///
/// 用 `-EncodedCommand` 而不是拼接引号：脚本里可能带中文、单双引号与换行，编码后
/// 不依赖远端默认 shell 的转义规则；统一把输出编码设成 UTF-8，避免中文乱码。
fn powershell_command(script: &str) -> String {
    let full = format!(
        "$ProgressPreference='SilentlyContinue';[Console]::OutputEncoding=[Text.Encoding]::UTF8;$OutputEncoding=[Text.Encoding]::UTF8;\n{script}"
    );
    format!(
        "powershell -NoProfile -NonInteractive -ExecutionPolicy Bypass -EncodedCommand {}",
        encode_powershell(&full)
    )
}

/// 用户命令的 PowerShell 包装：合并 stdout/stderr/错误流、保留非零退出码。
///
/// 经 SSH exec 只读 stdout，所以 PowerShell 的 error 流必须显式并入 stdout 才能
/// 被上层拿到（Linux 分支靠 shell 的 `2>&1`）。
fn windows_exec_script(command: &str) -> String {
    let body = command.replace("\r\n", "\n");
    format!(
        "$global:LASTEXITCODE = $null\n\
         $global:__devxErr = $false\n\
         $ErrorActionPreference = 'Continue'\n\
         try {{\n\
         & {{\n{body}\n}} *>&1 | ForEach-Object {{\n\
         if ($_ -is [System.Management.Automation.ErrorRecord]) {{ $global:__devxErr = $true; Write-Output ($_.Exception.Message) }}\n\
         else {{ Write-Output $_ }}\n\
         }}\n\
         if ($null -ne $LASTEXITCODE -and $LASTEXITCODE -ne 0) {{ exit $LASTEXITCODE }}\n\
         if ($null -ne $LASTEXITCODE) {{ exit 0 }}\n\
         if ($global:__devxErr) {{ exit 1 }}\n\
         }} catch {{\n\
         Write-Output $_.Exception.Message\n\
         exit 1\n\
         }}"
    )
}

fn open_session(host: &OpsHostSecret) -> Result<ssh2::Session> {
    if crate::ops_rdp::is_rdp_host(host) {
        return Err(DevXError::new(
            ErrorCode::ConnConnectFailed,
            "该主机为 RDP 桌面连接，不支持 SSH 终端 / 文件 / 运维命令",
        )
        .with_detail(
            "请在主机页签点击「连接桌面」打开远程桌面；如需 SSH 运维，请另建 SSH 主机或把端口改为 22。",
        ));
    }
    let auth = if host.auth_type == "key" {
        SshAuth::Key {
            path: host.key_path.clone(),
            passphrase: if host.passphrase.is_empty() { None } else { Some(host.passphrase.clone()) },
        }
    } else {
        SshAuth::Password(host.password.clone())
    };
    let proxy_type = normalize_proxy_type(&host.proxy_type, &host.jump_host);
    let result = if proxy_type == "socks5" || proxy_type == "http" {
        let proxy = if proxy_type == "socks5" {
            tunnel::ProxySpec::Socks5 {
                host: host.jump_host.clone(),
                port: host.jump_port,
                user: host.jump_user.clone(),
                password: host.jump_password.clone(),
            }
        } else {
            tunnel::ProxySpec::Http {
                host: host.jump_host.clone(),
                port: host.jump_port,
                user: host.jump_user.clone(),
                password: host.jump_password.clone(),
            }
        };
        tunnel::open_ssh_session_with_proxy(
            &proxy,
            &host.host,
            host.port,
            &host.username,
            auth,
            host.connect_timeout_secs,
            host.keepalive_secs,
            host.compress,
        )
    } else if proxy_type == "ssh" && !host.jump_host.trim().is_empty() {
        let jump_auth = if host.jump_auth_type == "key" {
            SshAuth::Key {
                path: host.jump_key_path.clone(),
                passphrase: if host.jump_passphrase.is_empty() {
                    None
                } else {
                    Some(host.jump_passphrase.clone())
                },
            }
        } else {
            SshAuth::Password(host.jump_password.clone())
        };
        tunnel::open_ssh_session_via(
            &host.jump_host,
            host.jump_port,
            &host.jump_user,
            jump_auth,
            &host.host,
            host.port,
            &host.username,
            auth,
            host.connect_timeout_secs,
            host.keepalive_secs,
            host.compress,
        )
    } else {
        tunnel::open_ssh_session_with(
            &host.host,
            host.port,
            &host.username,
            auth,
            host.connect_timeout_secs,
            host.keepalive_secs,
            host.compress,
        )
    };
    let jumping = proxy_type != "none"
        && !host.jump_host.trim().is_empty();
    result.map_err(|err| {
        // 直连复用隧道模块的报错里写的是「跳板机」，换成主机语境；走跳板机时保留
        // 「跳板机 / 目标主机」的原始区分，避免用户看糊涂。
        let remap = |text: String| {
            if jumping {
                text
            } else {
                text.replace("跳板机", "主机")
            }
        };
        let mut mapped = DevXError::new(ErrorCode::ConnConnectFailed, remap(err.message));
        if let Some(detail) = err.detail {
            mapped = mapped.with_detail(remap(detail));
        }
        mapped
    })
}

fn sh_quote(text: &str) -> String {
    format!("'{}'", text.replace('\'', "'\\''"))
}

fn ps_quote(text: &str) -> String {
    format!("'{}'", text.replace('\'', "''"))
}

/// 终端命令结束时回传工作目录的标记：`\x1e@@DEVX_CWD@@<pwd>\t<home>\x1f@@\x1e`。
const CWD_MARK_START: &str = "\u{1e}@@DEVX_CWD@@";
const CWD_MARK_END: &str = "\u{1f}@@\u{1e}";

/// 交互式 bash 启动时补齐常用便捷 alias（CentOS/RHEL 默认 `~/.bashrc` 没有 `ll`），
/// 仅当用户未自定义时设置，避免覆盖个人 alias。非交互命令（sh -lc）不使用。
const TERMINAL_ALIAS_INIT: &str =
    "alias ll >/dev/null 2>&1 || alias ll='ls -l'; \
     alias la >/dev/null 2>&1 || alias la='ls -A'; \
     alias l >/dev/null 2>&1 || alias l='ls -CF'";

/// 交互式终端的脚本：先切到上次记录的目录，再执行命令，结束时把 `$PWD` / `$HOME` 打回尾部，
/// 由 [`split_terminal_cwd`] 剥掉并回传 —— 每次 SSH exec 都是新进程，不靠这个 cwd 记不住 `cd`。
fn terminal_script(command: &str, cwd: Option<&str>) -> String {
    let body = command.replace("\r\n", "\n");
    let change_dir = match cwd.map(str::trim).filter(|s| !s.is_empty()) {
        Some(dir) => format!("cd -- {} 2>/dev/null || true; ", sh_quote(dir)),
        None => String::new(),
    };
    format!(
        "exec 2>&1; {}; {}{{ {} ; }}; __devx_rc=$?; printf '\\036@@DEVX_CWD@@%s\\t%s\\037@@\\036' \"$PWD\" \"$HOME\"; (exit $__devx_rc)",
        TERMINAL_ALIAS_INIT, change_dir, body
    )
}

/// 构造 Linux 侧经 `sh -lc` 执行的远程命令。
///
/// `terminal = true` 时改用交互式 bash：加载 `~/.bashrc`，`ll`/`la` 等 alias、
/// shell 函数与提示符配好的环境都可用；启动阶段（无 tty 的作业控制提示）的
/// stderr 丢弃，随后 `exec 2>&1` 把命令自身的 stderr 并回 stdout。
/// 终端命令还会在 `cwd` 指定的目录下执行，并在输出末尾附带工作目录标记。
fn shell_wrapped_command(command: &str, terminal: bool, cwd: Option<&str>) -> String {
    let body = command.replace("\r\n", "\n");
    if terminal {
        let script = terminal_script(command, cwd);
        format!(
            "sh -lc {}",
            sh_quote(&format!(
                "if command -v bash >/dev/null 2>&1; then bash -ic {} 2>/dev/null; else {}; fi",
                sh_quote(&script),
                script
            ))
        )
    } else {
        format!("sh -lc {}", sh_quote(&format!("{{ {} ; }} 2>&1", body)))
    }
}

/// 从终端命令输出里剥掉尾部工作目录标记，返回（干净输出、cwd、home）。
fn split_terminal_cwd(stdout: String) -> (String, Option<String>, Option<String>) {
    if let Some(start) = stdout.rfind(CWD_MARK_START) {
        let payload_start = start + CWD_MARK_START.len();
        if let Some(rel_end) = stdout[payload_start..].find(CWD_MARK_END) {
            let payload_end = payload_start + rel_end;
            let payload = &stdout[payload_start..payload_end];
            let mut parts = payload.splitn(2, '\t');
            let cwd = parts.next().filter(|s| !s.is_empty()).map(str::to_string);
            let home = parts.next().filter(|s| !s.is_empty()).map(str::to_string);
            let mut clean = String::with_capacity(stdout.len());
            clean.push_str(&stdout[..start]);
            clean.push_str(&stdout[payload_end + CWD_MARK_END.len()..]);
            return (clean, cwd, home);
        }
    }
    (stdout, None, None)
}

/// 在主机上执行一条命令（非交互；stderr 合并进 stdout；退出码单独返回）。
pub fn exec_on_host(host: &OpsHostSecret, command: &str, timeout_ms: Option<u64>) -> Result<OpsExecResult> {
    exec_on_host_with(host, command, timeout_ms, false, None, None)
}

fn exec_on_host_with_stdin(
    host: &OpsHostSecret,
    command: &str,
    timeout_ms: Option<u64>,
    stdin: Option<&str>,
) -> Result<OpsExecResult> {
    exec_on_host_with(host, command, timeout_ms, false, None, stdin)
}

/// 终端手动输入命令：Linux 走常驻的交互式 bash 会话（保留 cwd、`ll` 等 alias），
/// 每次 SSH 重连/起 bash 需要 400ms+，常驻会话能把普通命令压到几十毫秒；
/// Windows 仍走非交互 PowerShell。
pub fn exec_terminal_command(
    host: &OpsHostSecret,
    command: &str,
    cwd: Option<&str>,
    timeout_ms: Option<u64>,
) -> Result<OpsExecResult> {
    let command = command.trim();
    if command.is_empty() {
        return Err(ops_err("命令不能为空"));
    }
    if is_windows_host(host) {
        return exec_on_host_with(host, command, timeout_ms, false, None, None);
    }
    exec_terminal_persistent(host, command, cwd, timeout_ms)
}

fn exec_on_host_with(
    host: &OpsHostSecret,
    command: &str,
    timeout_ms: Option<u64>,
    terminal: bool,
    cwd: Option<&str>,
    stdin: Option<&str>,
) -> Result<OpsExecResult> {
    let command = command.trim();
    if command.is_empty() {
        return Err(ops_err("命令不能为空"));
    }
    let timeout = timeout_ms.unwrap_or(DEFAULT_TIMEOUT_MS).clamp(1_000, MAX_TIMEOUT_MS);
    let started = Instant::now();
    let session = open_session(host)?;
    session.set_timeout(timeout.min(u32::MAX as u64) as u32);
    let windows = is_windows_host(host);
    let mut channel = session
        .channel_session()
        .map_err(|err| DevXError::new(ErrorCode::ConnConnectFailed, "无法打开 SSH 会话通道").with_detail(err.to_string()))?;
    let wrapped = if windows {
        let script = windows_exec_script(command);
        powershell_command(&script)
    } else {
        shell_wrapped_command(command, terminal, cwd)
    };
    channel
        .exec(&wrapped)
        .map_err(|err| DevXError::new(ErrorCode::ConnConnectFailed, "SSH 命令启动失败").with_detail(err.to_string()))?;
    if let Some(input) = stdin {
        // 仅用于把凭据经 stdin 交给远端命令（如 sudo -S），避免出现在命令行/进程列表里
        let _ = channel.write_all(input.as_bytes());
        let _ = channel.flush();
        let _ = channel.send_eof();
    }

    let mut out: Vec<u8> = Vec::new();
    let mut buf = [0u8; 8192];
    let mut truncated = false;
    let deadline = Instant::now() + Duration::from_millis(timeout);
    let mut timed_out = false;
    loop {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            timed_out = true;
            break;
        }
        session.set_timeout(remaining.as_millis().clamp(1, u32::MAX as u128) as u32);
        match channel.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => {
                if out.len() >= MAX_OUTPUT_BYTES {
                    truncated = true;
                    continue;
                }
                let room = MAX_OUTPUT_BYTES - out.len();
                let take = n.min(room);
                out.extend_from_slice(&buf[..take]);
                if take < n {
                    truncated = true;
                }
            }
            Err(err) if err.kind() == std::io::ErrorKind::WouldBlock => {
                timed_out = true;
                break;
            }
            Err(err) => {
                return Err(DevXError::new(ErrorCode::ConnConnectFailed, "读取 SSH 命令输出失败")
                    .with_detail(err.to_string()));
            }
        }
    }
    if timed_out {
        return Err(DevXError::new(
            ErrorCode::ConnConnectFailed,
            format!("命令执行超时（{} 秒）", timeout / 1000),
        )
        .with_detail(format!("主机：{}@{}:{}", host.username, host.host, host.port)));
    }
    session.set_timeout(3_000);
    let _ = channel.wait_close();
    let exit_code = channel.exit_status().unwrap_or(-1);
    let raw_stdout = String::from_utf8_lossy(&out).to_string();
    let (clean_stdout, cwd_after, home) = if terminal && !windows {
        split_terminal_cwd(raw_stdout)
    } else {
        (raw_stdout, None, None)
    };
    let mut stdout = clean_stdout;
    if truncated {
        stdout.push_str("\n...（输出过长，已截断）");
    }
    Ok(OpsExecResult {
        stdout,
        stderr: String::new(),
        exit_code,
        duration_ms: started.elapsed().as_millis() as u64,
        truncated,
        cwd: cwd_after,
        home,
    })
}

// ------------------------------------------------------------------ 终端 Tab 补全

/// 单次补全最多返回的候选数（太多时界面提示面板会滚不完，也避免一次回传过大）。
const MAX_COMPLETION_ITEMS: usize = 200;

fn unescape_shell_token(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            if let Some(next) = chars.next() {
                out.push(next);
            }
        } else {
            out.push(ch);
        }
    }
    out
}

fn completion_escape_name(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    for ch in name.chars() {
        if ch.is_alphanumeric() || matches!(ch, '_' | '-' | '.' | '/' | '@' | '%' | '+' | ':' | ',' | '=') {
            out.push(ch);
        } else {
            out.push('\\');
            out.push(ch);
        }
    }
    out
}

fn join_completion_dir(base: &str, rel: &str) -> String {
    let rel = rel.trim_matches('/');
    if rel.is_empty() {
        return base.to_string();
    }
    if base.is_empty() || base == "." {
        return rel.to_string();
    }
    if base == "/" {
        format!("/{rel}")
    } else {
        format!("{}/{}", base.trim_end_matches('/'), rel)
    }
}

/// 命令清单缓存：远端 `compgen -c/-a/-b` 自身就要 ~100ms（PATH 目录多），
/// 而命令名几乎不变，缓存 30 秒让连按 Tab 时后续补全瞬间返回。
const COMMAND_CACHE_TTL: Duration = Duration::from_secs(30);

struct CommandNamesCache {
    fingerprint: String,
    fetched: Instant,
    names: Vec<String>,
}

fn command_names_cache() -> &'static Mutex<HashMap<String, CommandNamesCache>> {
    static CACHE: OnceLock<Mutex<HashMap<String, CommandNamesCache>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

fn load_completion_command_names(host: &OpsHostSecret) -> Result<Vec<String>> {
    let fingerprint = host_terminal_fingerprint(host);
    {
        let cache = command_names_cache().lock().unwrap_or_else(|e| e.into_inner());
        if let Some(entry) = cache.get(&host.id) {
            if entry.fingerprint == fingerprint && entry.fetched.elapsed() < COMMAND_CACHE_TTL {
                return Ok(entry.names.clone());
            }
        }
    }
    let mut stdout = String::new();
    if !is_windows_host(host) {
        if let Ok(out) = exec_terminal_persistent(
            host,
            "command -v compgen >/dev/null 2>&1 && { compgen -c; compgen -a; compgen -b; } 2>/dev/null",
            None,
            Some(10_000),
        ) {
            stdout = out.stdout;
        }
    }
    if stdout.trim().is_empty() {
        let out = exec_on_host(host, "bash -ic 'compgen -c; compgen -a; compgen -b' 2>/dev/null", Some(10_000))?;
        stdout = out.stdout;
    }
    let mut seen = std::collections::BTreeSet::new();
    let mut names: Vec<String> = Vec::new();
    for line in stdout.lines() {
        let name = line.trim();
        if name.is_empty() || name.contains('/') {
            continue;
        }
        if seen.insert(name.to_string()) {
            names.push(name.to_string());
        }
    }
    names.sort_by(|a, b| {
        a.to_ascii_lowercase()
            .cmp(&b.to_ascii_lowercase())
            .then_with(|| a.cmp(b))
    });
    let mut cache = command_names_cache().lock().unwrap_or_else(|e| e.into_inner());
    cache.insert(
        host.id.clone(),
        CommandNamesCache {
            fingerprint,
            fetched: Instant::now(),
            names: names.clone(),
        },
    );
    Ok(names)
}

/// 命令名补全：优先在常驻交互式 bash 里跑 `compgen`（热态几十毫秒，且清单有短缓存），
/// 不可用（非 bash 兜底 shell / Windows）再回落到临时 SSH 会话。
fn complete_commands(host: &OpsHostSecret, token: &str) -> Result<OpsCompletion> {
    if token.is_empty() {
        return Ok(OpsCompletion::default());
    }
    let mut names: Vec<String> = load_completion_command_names(host)?
        .into_iter()
        .filter(|name| name.starts_with(token))
        .collect();
    names.truncate(MAX_COMPLETION_ITEMS);
    Ok(OpsCompletion {
        candidates: names
            .into_iter()
            .map(|value| OpsCompletionItem { value, is_dir: false })
            .collect(),
    })
}

struct CompletionSftp {
    fingerprint: String,
    session: ssh2::Session,
    sftp: ssh2::Sftp,
}

impl CompletionSftp {
    fn open(host: &OpsHostSecret, fingerprint: String) -> Result<Self> {
        let session = open_session(host)?;
        session.set_timeout(30_000);
        let sftp = session.sftp().map_err(|err| {
            DevXError::new(
                ErrorCode::ConnConnectFailed,
                "无法启动 SFTP 文件传输（远端未开启 SFTP 子系统）",
            )
            .with_detail(err.to_string())
        })?;
        Ok(Self {
            fingerprint,
            session,
            sftp,
        })
    }

    fn discard(self) {
        let _ = self.session.set_blocking(false);
        drop(self.sftp);
        drop(self.session);
    }
}

fn completion_sftp_slot(host_id: &str) -> Arc<Mutex<Option<CompletionSftp>>> {
    static SLOTS: OnceLock<Mutex<HashMap<String, Arc<Mutex<Option<CompletionSftp>>>>>> = OnceLock::new();
    let slots = SLOTS.get_or_init(|| Mutex::new(HashMap::new()));
    let mut slots = slots.lock().unwrap_or_else(|e| e.into_inner());
    Arc::clone(
        slots
            .entry(host_id.to_string())
            .or_insert_with(|| Arc::new(Mutex::new(None))),
    )
}

/// 路径 / 目录名补全（走 SFTP 列目录，不拼 shell 引号，远程文件名有空格/特殊字符也稳）。
/// 复用每主机同一条 SFTP 会话，避免每次按 Tab 都重新 SSH 握手。
fn complete_path(
    host: &OpsHostSecret,
    token: &str,
    cwd: Option<&str>,
    home: Option<&str>,
    dirs_only: bool,
) -> Result<OpsCompletion> {
    if token == "~" {
        return Ok(OpsCompletion {
            candidates: vec![OpsCompletionItem {
                value: "~/".to_string(),
                is_dir: true,
            }],
        });
    }
    let fingerprint = host_terminal_fingerprint(host);
    let slot = completion_sftp_slot(&host.id);
    for _ in 0..2 {
        let mut guard = slot.lock().unwrap_or_else(|e| e.into_inner());
        if guard
            .as_ref()
            .map(|s| s.fingerprint != fingerprint)
            .unwrap_or(false)
        {
            if let Some(old) = guard.take() {
                old.discard();
            }
        }
        let reused = guard.is_some();
        if !reused {
            match CompletionSftp::open(host, fingerprint.clone()) {
                Ok(shell) => *guard = Some(shell),
                Err(_) => return Ok(OpsCompletion::default()),
            }
        }
        let (result, retry) = {
            let shell = guard.as_ref().expect("completion sftp initialized");
            let result = complete_path_on_sftp(&shell.sftp, token, cwd, home, dirs_only);
            // 复用的旧连接可能已被服务端空闲回收：失败时丢弃并重连一次，
            // 新建连接上的失败（通常是目录不存在）直接按无候选返回。
            let retry = result.is_err() && reused;
            (result, retry)
        };
        match result {
            Ok(completion) => return Ok(completion),
            Err(_) if !retry => return Ok(OpsCompletion::default()),
            Err(_) => {
                if let Some(old) = guard.take() {
                    old.discard();
                }
            }
        }
    }
    Ok(OpsCompletion::default())
}

fn complete_path_on_sftp(
    sftp: &ssh2::Sftp,
    token: &str,
    cwd: Option<&str>,
    home: Option<&str>,
    dirs_only: bool,
) -> std::result::Result<OpsCompletion, ssh2::Error> {
    let (display_dir, raw_base) = match token.rfind('/') {
        Some(idx) => (&token[..=idx], &token[idx + 1..]),
        None => ("", token),
    };
    let base = unescape_shell_token(raw_base);
    let resolve_home = || -> Option<String> {
        if let Some(h) = home.map(str::trim).filter(|s| !s.is_empty()) {
            return Some(normalize_remote_path(h));
        }
        sftp.realpath(Path::new("."))
            .ok()
            .map(|p| normalize_remote_path(&p.to_string_lossy()))
    };
    let raw_lookup = if display_dir.is_empty() {
        match cwd.map(str::trim).filter(|s| !s.is_empty()) {
            Some(dir) => normalize_remote_path(dir),
            None => resolve_home().unwrap_or_else(|| ".".to_string()),
        }
    } else if display_dir == "~/" {
        resolve_home().unwrap_or_else(|| ".".to_string())
    } else if let Some(rest) = display_dir.strip_prefix("~/") {
        match resolve_home() {
            Some(h) => join_completion_dir(&h, &unescape_shell_token(rest)),
            None => return Ok(OpsCompletion::default()),
        }
    } else if display_dir.starts_with('/') {
        display_dir.to_string()
    } else {
        let base_dir = match cwd.map(str::trim).filter(|s| !s.is_empty()) {
            Some(dir) => normalize_remote_path(dir),
            None => resolve_home().unwrap_or_else(|| ".".to_string()),
        };
        join_completion_dir(&base_dir, &unescape_shell_token(display_dir))
    };
    let real = normalize_remote_path(&sftp.realpath(Path::new(&raw_lookup))?.to_string_lossy());
    let entries = sftp.readdir(Path::new(&real))?;
    let mut candidates: Vec<OpsCompletionItem> = Vec::new();
    for (entry_path, stat) in entries {
        let name = entry_path.file_name().and_then(|s| s.to_str()).unwrap_or("");
        if name.is_empty() || name == "." || name == ".." {
            continue;
        }
        if name.starts_with('.') && !base.starts_with('.') {
            continue;
        }
        if !name.starts_with(&base) {
            continue;
        }
        let mut is_dir = stat.is_dir();
        // readdir 给的是 lstat：`/bin -> usr/bin` 这类目录软链要再看一眼目标，否则 `cd /bi<Tab>` 补不出来
        if !is_dir && stat.file_type().is_symlink() {
            if let Ok(target) = sftp.stat(Path::new(&entry_path)) {
                is_dir = target.is_dir();
            }
        }
        if dirs_only && !is_dir {
            continue;
        }
        let mut value = format!("{}{}", display_dir, completion_escape_name(name));
        if is_dir {
            value.push('/');
        }
        candidates.push(OpsCompletionItem { value, is_dir });
    }
    candidates.sort_by(|a, b| {
        b.is_dir
            .cmp(&a.is_dir)
            .then_with(|| a.value.to_ascii_lowercase().cmp(&b.value.to_ascii_lowercase()))
            .then_with(|| a.value.cmp(&b.value))
    });
    candidates.truncate(MAX_COMPLETION_ITEMS);
    Ok(OpsCompletion { candidates })
}

/// 终端 Tab 补全入口。
///
/// `command` 为空（正在输入第一个词，即命令名）时按命令补全；
/// 否则按路径补全（`cd` / `pushd` 只补目录）。`token` 为光标前正在补全的那个词。
pub fn complete_terminal(
    host: &OpsHostSecret,
    token: &str,
    command: Option<&str>,
    cwd: Option<&str>,
    home: Option<&str>,
) -> Result<OpsCompletion> {
    let command = command.map(str::trim).unwrap_or("");
    if command.is_empty() {
        return complete_commands(host, token);
    }
    let dirs_only = matches!(command, "cd" | "pushd");
    complete_path(host, token, cwd, home, dirs_only)
}

// ------------------------------------------------------------------ 常驻终端会话（手感提速）

/// 交互式 bash 常驻循环：从 SSH 通道 stdin 每次读一行协议请求并 `eval`，
/// 同一进程保留 cwd / 环境变量 / alias；请求行自带结束标记用于同步返回。
///
/// 启动时应发行版差异补上常用便捷 alias（`ll` / `la` / `l`）：CentOS/RHEL 默认
/// `~/.bashrc` 里没有 `ll`，而用户习惯把它当标准命令用。只在用户未自定义时补，
/// 不覆盖个人 alias。
const TERMINAL_LOOP_SCRIPT: &str = concat!(
    "exec 2>&1; PS1=; PS2=; ",
    "alias ll >/dev/null 2>&1 || alias ll='ls -l'; ",
    "alias la >/dev/null 2>&1 || alias la='ls -A'; ",
    "alias l >/dev/null 2>&1 || alias l='ls -CF'; ",
    "while IFS= read -r __devx_line; do eval \"$__devx_line\"; done"
);

const TERMINAL_END_PREFIX: &str = "\u{1e}@@DEVX_END@@";
const TERMINAL_END_SUFFIX: &str = "\u{1f}@@\u{1e}";

struct TerminalShell {
    fingerprint: String,
    session: ssh2::Session,
    channel: ssh2::Channel,
}

impl TerminalShell {
    fn start(host: &OpsHostSecret, fingerprint: String) -> Result<Self> {
        let session = open_session(host)?;
        let mut channel = session
            .channel_session()
            .map_err(|err| DevXError::new(ErrorCode::ConnConnectFailed, "无法打开 SSH 会话通道").with_detail(err.to_string()))?;
        let inner = format!(
            "if command -v bash >/dev/null 2>&1; then exec bash -ic {} 2>/dev/null; else exec sh -c {}; fi",
            sh_quote(TERMINAL_LOOP_SCRIPT),
            sh_quote(TERMINAL_LOOP_SCRIPT)
        );
        let cmd = format!("sh -lc {}", sh_quote(&inner));
        channel
            .exec(&cmd)
            .map_err(|err| DevXError::new(ErrorCode::ConnConnectFailed, "SSH 命令启动失败").with_detail(err.to_string()))?;
        Ok(Self { fingerprint, session, channel })
    }

    fn finish(&mut self) {
        // 远端还在跑长命令时，阻塞式的 channel.close 会等到命令结束（实测约 3 秒），
        // 超时/出错要立刻释放就把会话切成非阻塞，丢包即可。
        let _ = self.session.set_blocking(false);
        let _ = self.channel.close();
    }

    fn run(
        &mut self,
        host: &OpsHostSecret,
        command: &str,
        cwd: Option<&str>,
        timeout: u64,
    ) -> Result<OpsExecResult> {
        let started = Instant::now();
        let token = next_terminal_token();
        let line = terminal_request_line(command, cwd, &token);
        let marker_start = format!("{TERMINAL_END_PREFIX}{token}@@");
        self.session.set_timeout(timeout.min(u32::MAX as u64) as u32);
        if let Err(err) = self.channel.write_all(line.as_bytes()).and_then(|_| self.channel.flush()) {
            return Err(
                DevXError::new(ErrorCode::ConnConnectFailed, "SSH 命令发送失败").with_detail(err.to_string())
            );
        }
        let deadline = started + Duration::from_millis(timeout);
        let mut kept: Vec<u8> = Vec::new();
        let mut tail: Vec<u8> = Vec::new();
        let mut total_read: u64 = 0;
        let mut truncated = false;
        let mut buf = [0u8; 8192];
        const TAIL_CAP: usize = 16 * 1024;
        loop {
            if let Some((start_idx, end_idx, payload)) =
                find_terminal_marker(&tail, marker_start.as_bytes(), TERMINAL_END_SUFFIX.as_bytes())
            {
                let marker_abs_start = total_read.saturating_sub(tail.len() as u64) + start_idx as u64;
                let kept_len = kept.len() as u64;
                let mut stdout_bytes = kept;
                if marker_abs_start < kept_len {
                    stdout_bytes.truncate(marker_abs_start as usize);
                } else if marker_abs_start > kept_len {
                    truncated = true;
                }
                let mut stdout = String::from_utf8_lossy(&stdout_bytes).to_string();
                if truncated {
                    stdout.push_str("\n...（输出过长，已截断）");
                }
                let _ = end_idx;
                let payload_text = String::from_utf8_lossy(&payload);
                let mut parts = payload_text.splitn(3, '\t');
                let exit_code = parts.next().and_then(|v| v.trim().parse::<i32>().ok()).unwrap_or(-1);
                let cwd_after = parts.next().filter(|s| !s.is_empty()).map(str::to_string);
                let home = parts.next().filter(|s| !s.is_empty()).map(str::to_string);
                return Ok(OpsExecResult {
                    stdout,
                    stderr: String::new(),
                    exit_code,
                    duration_ms: started.elapsed().as_millis() as u64,
                    truncated,
                    cwd: cwd_after,
                    home,
                });
            }
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return Err(terminal_timeout_err(host, timeout));
            }
            self.session.set_timeout(remaining.as_millis().clamp(1, u32::MAX as u128) as u32);
            match self.channel.read(&mut buf) {
                Ok(0) => {
                    return Err(
                        DevXError::new(ErrorCode::ConnConnectFailed, "终端会话已断开")
                            .with_detail(format!("主机：{}@{}:{}", host.username, host.host, host.port)),
                    );
                }
                Ok(n) => {
                    let chunk = &buf[..n];
                    if kept.len() < MAX_OUTPUT_BYTES {
                        let room = MAX_OUTPUT_BYTES - kept.len();
                        let take = room.min(n);
                        kept.extend_from_slice(&chunk[..take]);
                        if take < n {
                            truncated = true;
                        }
                    } else {
                        truncated = true;
                    }
                    tail.extend_from_slice(chunk);
                    if tail.len() > TAIL_CAP {
                        let drop = tail.len() - TAIL_CAP;
                        tail.drain(..drop);
                    }
                    total_read += n as u64;
                }
                Err(err)
                    if matches!(
                        err.kind(),
                        std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                    ) =>
                {
                    return Err(terminal_timeout_err(host, timeout));
                }
                Err(err) => {
                    return Err(DevXError::new(ErrorCode::ConnConnectFailed, "读取 SSH 命令输出失败")
                        .with_detail(err.to_string()));
                }
            }
        }
    }
}

fn terminal_timeout_err(host: &OpsHostSecret, timeout: u64) -> DevXError {
    DevXError::new(ErrorCode::ConnConnectFailed, format!("命令执行超时（{} 秒）", timeout / 1000))
        .with_detail(format!("主机：{}@{}:{}", host.username, host.host, host.port))
}

fn host_terminal_fingerprint(host: &OpsHostSecret) -> String {
    use std::hash::{Hash, Hasher};
    // 含口令/口令短语的哈希（不保存明文）：凭据或连接配置变了必须重建常驻会话。
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    host.host.hash(&mut hasher);
    host.port.hash(&mut hasher);
    host.username.hash(&mut hasher);
    host.auth_type.hash(&mut hasher);
    host.key_path.hash(&mut hasher);
    host.password.hash(&mut hasher);
    host.passphrase.hash(&mut hasher);
    host.proxy_type.hash(&mut hasher);
    host.jump_host.hash(&mut hasher);
    host.jump_port.hash(&mut hasher);
    host.jump_user.hash(&mut hasher);
    host.jump_auth_type.hash(&mut hasher);
    host.jump_key_path.hash(&mut hasher);
    host.jump_password.hash(&mut hasher);
    host.jump_passphrase.hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}

/// 主机被修改/删除时丢弃它的常驻终端和补全会话，避免继续复用旧凭据的连接。
pub fn forget_terminal_sessions(host_id: &str) {
    forget_pty_sessions(host_id);
    let terminal = terminal_slot(host_id);
    let mut guard = terminal.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(mut old) = guard.take() {
        old.finish();
    }
    let sftp = completion_sftp_slot(host_id);
    let mut guard = sftp.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(old) = guard.take() {
        old.discard();
    }
    let mut cache = command_names_cache().lock().unwrap_or_else(|e| e.into_inner());
    cache.remove(host_id);
}

fn terminal_slot(host_id: &str) -> Arc<Mutex<Option<TerminalShell>>> {
    static SLOTS: OnceLock<Mutex<HashMap<String, Arc<Mutex<Option<TerminalShell>>>>>> = OnceLock::new();
    let slots = SLOTS.get_or_init(|| Mutex::new(HashMap::new()));
    let mut slots = slots.lock().unwrap_or_else(|e| e.into_inner());
    Arc::clone(
        slots
            .entry(host_id.to_string())
            .or_insert_with(|| Arc::new(Mutex::new(None))),
    )
}

fn next_terminal_token() -> String {
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let seq = SEQ.fetch_add(1, Ordering::Relaxed);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    format!("{nanos:x}{seq:x}")
}

/// 单行协议请求：先对齐前端记住的 cwd（会话重建后也能回到原目录），再把命令 base64
/// 解码后 `eval`（保持列/引号/多行原样，且命令 stdin 接 /dev/null 防止吞掉协议输入），
/// 最后打印带本次 token 的结束标记回传退出码、PWD、HOME。
fn terminal_request_line(command: &str, cwd: Option<&str>, token: &str) -> String {
    let encoded = base64::engine::general_purpose::STANDARD.encode(command.as_bytes());
    let mut line = String::new();
    if let Some(dir) = cwd.map(str::trim).filter(|s| !s.is_empty()) {
        line.push_str("cd -- ");
        line.push_str(&sh_quote(dir));
        line.push_str(" 2>/dev/null || true; ");
    }
    line.push_str("eval \"$(printf %s '");
    line.push_str(&encoded);
    line.push_str("' | base64 -d)\" </dev/null; __devx_rc=$?; printf '\\036@@DEVX_END@@");
    line.push_str(token);
    line.push_str("@@%s\\t%s\\t%s\\037@@\\036' \"$__devx_rc\" \"$PWD\" \"$HOME\"\n");
    line
}

fn find_bytes(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || haystack.len() < needle.len() {
        return None;
    }
    haystack.windows(needle.len()).position(|w| w == needle)
}

/// 在最近收到的数据尾部找结束标记，返回（标记在 tail 中起点、终点之后下标、载荷）。
fn find_terminal_marker(
    tail: &[u8],
    marker_start: &[u8],
    marker_end: &[u8],
) -> Option<(usize, usize, Vec<u8>)> {
    let start = find_bytes(tail, marker_start)?;
    let payload_start = start + marker_start.len();
    let rel_end = find_bytes(&tail[payload_start..], marker_end)?;
    let payload_end = payload_start + rel_end;
    let end = payload_end + marker_end.len();
    Some((start, end, tail[payload_start..payload_end].to_vec()))
}

fn exec_terminal_persistent(
    host: &OpsHostSecret,
    command: &str,
    cwd: Option<&str>,
    timeout_ms: Option<u64>,
) -> Result<OpsExecResult> {
    let timeout = timeout_ms.unwrap_or(DEFAULT_TIMEOUT_MS).clamp(1_000, MAX_TIMEOUT_MS);
    let fingerprint = host_terminal_fingerprint(host);
    let slot = terminal_slot(&host.id);
    let mut guard = slot.lock().unwrap_or_else(|e| e.into_inner());
    if guard.as_ref().map(|s| s.fingerprint != fingerprint).unwrap_or(false) {
        if let Some(mut old) = guard.take() {
            old.finish();
        }
    }
    if guard.is_none() {
        let shell = TerminalShell::start(host, fingerprint)?;
        *guard = Some(shell);
    }
    let result = {
        let shell = guard.as_mut().expect("terminal shell initialized");
        shell.run(host, command, cwd, timeout)
    };
    if result.is_err() {
        if let Some(mut old) = guard.take() {
            old.finish();
        }
    }
    result
}

// ------------------------------------------------------------------ 真 PTY 交互终端（XShell 风格）

/// 一次 WebSocket 连接挂到常驻 PTY 上拿到的双向通道。
/// 输入是前端敲的原始字节（含 Ctrl+C / 方向键 / UTF-8），输出是远端 shell 经 PTY
/// 产生的原始字节（含 ANSI 转义、光标定位、ls 多列与着色），交给 xterm.js 渲染。
pub struct PtyAttached {
    pub input_tx: std::sync::mpsc::Sender<Vec<u8>>,
    pub output_rx: std::sync::mpsc::Receiver<Vec<u8>>,
    pub resize_tx: std::sync::mpsc::Sender<(u32, u32)>,
    pub alive: Arc<std::sync::atomic::AtomicBool>,
    /// 是否复用了常驻会话：新建会话远端会自己打印 PS1，**不能再补回车**，
    /// 否则首屏会堆叠出多余的空提示符（用户反馈的「第几次连接上都显示好几个空提示符」）。
    pub reused: bool,
}

struct PtySession {
    fingerprint: String,
    input_tx: std::sync::mpsc::Sender<Vec<u8>>,
    resize_tx: std::sync::mpsc::Sender<(u32, u32)>,
    outputs: Arc<Mutex<Vec<std::sync::mpsc::Sender<Vec<u8>>>>>,
    alive: Arc<std::sync::atomic::AtomicBool>,
}

impl PtySession {
    fn attach(&self, reused: bool) -> PtyAttached {
        let (out_tx, out_rx) = std::sync::mpsc::channel();
        self.outputs
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(out_tx);
        PtyAttached {
            input_tx: self.input_tx.clone(),
            output_rx: out_rx,
            resize_tx: self.resize_tx.clone(),
            alive: Arc::clone(&self.alive),
            reused,
        }
    }
}

fn pty_slot(host_id: &str) -> Arc<Mutex<Option<PtySession>>> {
    static SLOTS: OnceLock<Mutex<HashMap<String, Arc<Mutex<Option<PtySession>>>>>> = OnceLock::new();
    let slots = SLOTS.get_or_init(|| Mutex::new(HashMap::new()));
    let mut slots = slots.lock().unwrap_or_else(|e| e.into_inner());
    Arc::clone(
        slots
            .entry(host_id.to_string())
            .or_insert_with(|| Arc::new(Mutex::new(None))),
    )
}

fn is_pty_would_block(err: &std::io::Error) -> bool {
    matches!(
        err.kind(),
        std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
    )
}

/// 启动（或复用）某主机的交互式 PTY 会话并挂上一条前端连接。
///
/// 关键：**真 PTY**（`channel.request_pty("xterm-256color", ...)`）—— 没有它，远端
/// `ls` 的 stdout 不是 tty，GNU ls 会退化成 `-1` 竖排；有了它，ls 自动按窗口宽度多列
/// + 着色，bash 的 readline / 命令历史 / Ctrl+C / 方向键 / Tab 补全全部原生生效，
/// 与 XShell 行为一致。SSH 的 Session/Channel 不是 Send，因此整个会话在一条专用线程里
/// 创建并常驻，主线程只通过 std::sync::mpsc 收发原始字节。
pub fn open_ops_pty(host: &OpsHostSecret, cols: u32, rows: u32) -> Result<PtyAttached> {
    let fingerprint = host_terminal_fingerprint(host);
    let slot = pty_slot(&host.id);
    let mut guard = slot.lock().unwrap_or_else(|e| e.into_inner());
    let need_restart = guard
        .as_ref()
        .map(|s| s.fingerprint != fingerprint || !s.alive.load(Ordering::SeqCst))
        .unwrap_or(true);
    let reused = !need_restart;
    if need_restart {
        *guard = None;
        let session = PtySession::start(host, fingerprint.clone(), cols, rows)?;
        *guard = Some(session);
    }
    Ok(guard.as_ref().expect("pty session initialized").attach(reused))
}

impl PtySession {
    fn start(host: &OpsHostSecret, fingerprint: String, cols: u32, rows: u32) -> Result<Self> {
        let (input_tx, input_rx) = std::sync::mpsc::channel::<Vec<u8>>();
        let (resize_tx, resize_rx) = std::sync::mpsc::channel::<(u32, u32)>();
        let (ready_tx, ready_rx) = std::sync::mpsc::sync_channel::<Result<()>>(1);
        let outputs: Arc<Mutex<Vec<std::sync::mpsc::Sender<Vec<u8>>>>> =
            Arc::new(Mutex::new(Vec::new()));
        let alive = Arc::new(std::sync::atomic::AtomicBool::new(true));
        let outs_thread = Arc::clone(&outputs);
        let alive_thread = Arc::clone(&alive);
        let host_owned = host.clone();
        let cols0 = cols.clamp(20, 400);
        let rows0 = rows.clamp(5, 200);

        std::thread::spawn(move || {
            let run = || -> Result<(ssh2::Session, ssh2::Channel)> {
                let session = open_session(&host_owned)?;
                let mut channel = session.channel_session().map_err(|err| {
                    DevXError::new(ErrorCode::ConnConnectFailed, "无法打开 SSH 会话通道")
                        .with_detail(err.to_string())
                })?;
                // 请求真 PTY：TERM=xterm-256color 让远端启用颜色与全屏转义，
                // (cols, rows) 决定 ls 的分列宽度；bash -i 会自动给 PS1、读 ~/.bashrc。
                channel.request_pty("xterm-256color", None, Some((cols0, rows0, 0, 0))).map_err(|err| {
                    DevXError::new(ErrorCode::ConnConnectFailed, "SSH 请求终端 PTY 失败")
                        .with_detail(err.to_string())
                })?;
                let cmd = if is_windows_host(&host_owned) {
                    "powershell.exe -NoLogo"
                } else {
                    "if command -v bash >/dev/null 2>&1; then exec bash -i; else exec sh -i; fi"
                };
                channel.exec(cmd).map_err(|err| {
                    DevXError::new(ErrorCode::ConnConnectFailed, "SSH 启动交互 shell 失败")
                        .with_detail(err.to_string())
                })?;
                // 阻塞 + 短超时（50ms）：单线程轮询「远端输出」与「前端输入 / 窗口尺寸变更」。
                // 刻意不用 set_blocking(false)：libssh2 非阻塞下 write 只塞进内部缓冲、需要
                // 反复 flush 才能发出，极易出现「回显正常但命令不执行」的幽灵问题；
                // 短超时的阻塞 read 让 write_all 直接同步发出，简单可靠。
                session.set_timeout(50);
                Ok((session, channel))
            };
            // session 必须活到循环结束（drop 会拆掉底层 SSH 连接），用 _session 保活
            let (_session, mut channel) = match run() {
                Ok(pair) => {
                    let _ = ready_tx.send(Ok(()));
                    pair
                }
                Err(err) => {
                    let _ = ready_tx.send(Err(err));
                    alive_thread.store(false, Ordering::SeqCst);
                    return;
                }
            };
            let mut buf = [0u8; 8192];
            loop {
                // 1) 读远端输出（50ms 超时），广播给所有挂在本会话上的前端连接
                match channel.read(&mut buf) {
                    Ok(0) => break,
                    Ok(n) => {
                        let chunk = buf[..n].to_vec();
                        let mut outs = outs_thread.lock().unwrap_or_else(|e| e.into_inner());
                        outs.retain(|tx| tx.send(chunk.clone()).is_ok());
                    }
                    Err(err) if is_pty_would_block(&err) => {}
                    Err(err) => { tracing::warn!("pty read err: {} ({:?})", err, err.raw_os_error()); break; }
                }
                // 2) 收前端敲的键，同步写入远端 PTY stdin
                while let Ok(data) = input_rx.try_recv() {
                    if channel.write_all(&data).is_err() || channel.flush().is_err() {
                        break;
                    }
                }
                // 3) 窗口尺寸变更（xterm FitAddon 算出行列数后同步给远端）
                while let Ok((c, r)) = resize_rx.try_recv() {
                    let _ = channel.request_pty_size(c.clamp(20, 400), r.clamp(5, 200), None, None);
                }
            }
            let _ = channel.close();
            alive_thread.store(false, Ordering::SeqCst);
            outs_thread.lock().unwrap_or_else(|e| e.into_inner()).clear();
        });

        ready_rx
            .recv_timeout(Duration::from_secs(30))
            .map_err(|_| {
                DevXError::new(ErrorCode::ConnConnectFailed, "SSH 交互终端启动超时")
            })??;
        Ok(Self {
            fingerprint,
            input_tx,
            resize_tx,
            outputs,
            alive,
        })
    }
}

/// 主机被修改/删除时一并丢弃 PTY 会话（与 forget_terminal_sessions 同步调用）。
pub fn forget_pty_sessions(host_id: &str) {
    let slot = pty_slot(host_id);
    let mut guard = slot.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(old) = guard.take() {
        old.alive.store(false, Ordering::SeqCst);
        // 投递一个退出信号：input_tx drop 后后台线程不再收到输入，但为了立刻断开
        // 远端 shell，这里发 Ctrl+D（EOF）—— 它会让 bash 退出、channel.read 返回 0。
        let _ = old.input_tx.send(vec![0x04]);
        old.outputs.lock().unwrap_or_else(|e| e.into_inner()).clear();
    }
}

// ------------------------------------------------------------------ 状态总览

const OVERVIEW_SCRIPT: &str = r#"printf '@@hostname=%s\n' "$(hostname 2>/dev/null)"
printf '@@user=%s\n' "$(id -un 2>/dev/null)"
printf '@@os=%s\n' "$(. /etc/os-release 2>/dev/null && printf '%s' "$PRETTY_NAME")"
printf '@@kernel=%s\n' "$(uname -srm 2>/dev/null)"
printf '@@arch=%s\n' "$(uname -m 2>/dev/null)"
printf '@@cpu_model=%s\n' "$(awk -F': ' '/^model name/{print $2; exit}' /proc/cpuinfo 2>/dev/null)"
printf '@@uptime=%s\n' "$(uptime -p 2>/dev/null || uptime 2>/dev/null)"
printf '@@cpu=%s\n' "$(nproc 2>/dev/null || getconf _NPROCESSORS_ONLN 2>/dev/null)"
printf '@@load=%s\n' "$(cut -d' ' -f1-3 /proc/loadavg 2>/dev/null)"
printf '@@mem=%s\n' "$(awk '/^MemTotal:/{t=$2} /^MemAvailable:/{a=$2} END{if(t>0) printf "%d %d %d", t*1024, (t-a)*1024, a*1024}' /proc/meminfo 2>/dev/null)"
printf '@@swap=%s\n' "$(awk '/^SwapTotal:/{t=$2} /^SwapFree:/{f=$2} END{if(t>0) printf "%d %d", t*1024, (t-f)*1024}' /proc/meminfo 2>/dev/null)"
printf '@@disk=%s\n' "$(df -P -B1 / 2>/dev/null | awk 'NR==2{print $2" "$3" "$4" "$5}')"
printf '@@disks=%s\n' "$(df -P -B1 2>/dev/null | awk 'NR>1 && $6 ~ /^\// {printf "%s|%s|%s|%s|%s;", $6,$2,$3,$4,$5}')"
printf '@@addrs=%s\n' "$(hostname -I 2>/dev/null)"
printf '@@procs=%s\n' "$(ps -e --no-headers 2>/dev/null | wc -l | tr -d ' ')"
_c1=$(awk '/^cpu /{print $2+$3+$4+$5+$6+$7+$8+$9, $5+$6}' /proc/stat 2>/dev/null)
sleep 0.3
_c2=$(awk '/^cpu /{print $2+$3+$4+$5+$6+$7+$8+$9, $5+$6}' /proc/stat 2>/dev/null)
printf '@@cpu_pct=%s\n' "$(awk -v a="$_c1" -v b="$_c2" 'BEGIN{split(a,x," ");split(b,y," ");t=y[1]-x[1];i=y[2]-x[2];if(t>0){p=(t-i)*100/t;if(p<0)p=0;if(p>100)p=100;printf "%.2f",p}else printf "0"}')"
printf '@@done=1\n'
"#;

/// 解析 [`OVERVIEW_SCRIPT`] 的 `@@key=value` 输出（拆成纯函数便于单测）。
pub fn parse_overview(raw: &str) -> OpsOverview {
    let mut map = std::collections::HashMap::new();
    for line in raw.lines() {
        let line = line.trim_end_matches('\r').trim();
        if let Some(rest) = line.strip_prefix("@@") {
            if let Some((key, value)) = rest.split_once('=') {
                map.insert(key.to_string(), value.to_string());
            }
        }
    }
    let get = |key: &str| map.get(key).cloned().unwrap_or_default();
    let nums = |key: &str| -> Vec<u64> {
        get(key)
            .split_whitespace()
            .filter_map(|part| part.parse::<u64>().ok())
            .collect()
    };
    let mem = nums("mem");
    let swap = nums("swap");
    let disk = nums("disk");
    let disk_pct = get("disk")
        .split_whitespace()
        .nth(3)
        .unwrap_or("")
        .to_string();
    let disks = get("disks")
        .split(';')
        .filter_map(|item| {
            let mut parts = item.split('|');
            let mount = parts.next()?.trim();
            let total = parts.next()?.trim().parse::<u64>().ok()?;
            let used = parts.next()?.trim().parse::<u64>().ok()?;
            let avail = parts.next()?.trim().parse::<u64>().ok()?;
            let use_pct = parts.next()?.trim().to_string();
            if mount.is_empty() {
                return None;
            }
            Some(OpsDisk {
                mount: mount.to_string(),
                total,
                used,
                avail,
                use_pct,
            })
        })
        .collect();
    let addresses = get("addrs")
        .split_whitespace()
        .map(str::to_string)
        .filter(|s| !s.is_empty())
        .collect();
    OpsOverview {
        hostname: get("hostname"),
        user: get("user"),
        os: get("os"),
        kernel: get("kernel"),
        arch: get("arch"),
        cpu_model: get("cpu_model"),
        uptime: get("uptime"),
        cpu_cores: nums("cpu").first().copied().unwrap_or(0),
        load: get("load"),
        cpu_percent: get("cpu_pct").trim().parse::<f64>().ok().map(|v| v.clamp(0.0, 100.0)),
        process_count: get("procs").trim().parse::<u64>().ok(),
        mem_total: mem.first().copied().unwrap_or(0),
        mem_used: mem.get(1).copied().unwrap_or(0),
        mem_avail: mem.get(2).copied().unwrap_or(0),
        swap_total: swap.first().copied().unwrap_or(0),
        swap_used: swap.get(1).copied().unwrap_or(0),
        disks,
        addresses,
        disk_total: disk.first().copied().unwrap_or(0),
        disk_used: disk.get(1).copied().unwrap_or(0),
        disk_avail: disk.get(2).copied().unwrap_or(0),
        disk_use_pct: disk_pct,
        collected_at: now_iso(),
    }
}

/// Windows 概览脚本：同样输出 `@@key=value` 方便复用 [`parse_overview`]。
const WINDOWS_OVERVIEW_SCRIPT: &str = r#"
$ErrorActionPreference = 'SilentlyContinue'
function Emit([string]$k, [string]$v) {
  $flat = [string]$v
  $flat = ($flat -replace '[\r\n]+', ' ').Trim()
  Write-Output ("@@{0}={1}" -f $k, $flat)
}
$os = Get-CimInstance Win32_OperatingSystem -ErrorAction SilentlyContinue
$cpu = Get-CimInstance Win32_Processor -ErrorAction SilentlyContinue | Select-Object -First 1
Emit 'hostname' $env:COMPUTERNAME
Emit 'user' $env:USERNAME
if ($os) {
  Emit 'os' $os.Caption
  Emit 'kernel' ("{0} (Build {1})" -f $os.Version, $os.BuildNumber)
  $boot = $os.LastBootUpTime
  if ($boot) {
    $up = (Get-Date) - $boot
    if ($up.TotalDays -ge 1) { Emit 'uptime' ("{0} 天 {1} 小时 {2} 分钟" -f [int]$up.Days, $up.Hours, $up.Minutes) }
    else { Emit 'uptime' ("{0} 小时 {1} 分钟" -f $up.Hours, $up.Minutes) }
  }
  $totalKb = [double]$os.TotalVisibleMemorySize
  $freeKb = [double]$os.FreePhysicalMemory
  $totalB = [uint64]($totalKb * 1024)
  $freeB = [uint64]($freeKb * 1024)
  if ($totalB -ge $freeB) { Emit 'mem' ("{0} {1} {2}" -f $totalB, ($totalB - $freeB), $freeB) }
  else { Emit 'mem' ("{0} 0 {1}" -f $totalB, $freeB) }
  $swapTotalKb = [double]$os.TotalVirtualMemorySize - $totalKb
  $swapFreeKb = [double]$os.FreeVirtualMemory - $freeKb
  if ($swapTotalKb -gt 0) {
    $st = [uint64]($swapTotalKb * 1024)
    $sf = [uint64]([math]::Max(0, $swapFreeKb) * 1024)
    $su = if ($st -ge $sf) { $st - $sf } else { [uint64]0 }
    Emit 'swap' ("{0} {1}" -f $st, $su)
  } else {
    Emit 'swap' '0 0'
  }
}
Emit 'arch' $env:PROCESSOR_ARCHITECTURE
if ($cpu) { Emit 'cpu_model' $cpu.Name.Trim() }
Emit 'cpu' $env:NUMBER_OF_PROCESSORS
Emit 'load' ''
$diskLines = @()
$sysDisk = ''
Get-CimInstance Win32_LogicalDisk -Filter "DriveType=3" -ErrorAction SilentlyContinue | ForEach-Object {
  $tot = [uint64]$_.Size
  $free = [uint64]$_.FreeSpace
  $used = if ($tot -ge $free) { $tot - $free } else { [uint64]0 }
  $pct = if ($tot -gt 0) { [string][math]::Round($used * 100.0 / $tot, 0) + '%' } else { '0%' }
  $mount = [string]$_.DeviceID + '\'
  $diskLines += ("{0}|{1}|{2}|{3}|{4}" -f $mount, $tot, $used, $free, $pct)
  if (-not $sysDisk -or $_.DeviceID -eq $env:SystemDrive) { $sysDisk = ("{0} {1} {2} {3}" -f $tot, $used, $free, $pct) }
}
if ($sysDisk) { Emit 'disk' $sysDisk }
Emit 'disks' ($diskLines -join ';')
$addrs = @()
Get-NetIPAddress -AddressFamily IPv4 -ErrorAction SilentlyContinue | Where-Object { $_.IPAddress -notlike '127.*' -and $_.IPAddress -notlike '169.254.*' } | ForEach-Object { $addrs += $_.IPAddress }
Emit 'addrs' ($addrs -join ' ')
$perf = Get-CimInstance Win32_PerfFormattedData_PerfOS_Processor -Filter "Name='_Total'" -ErrorAction SilentlyContinue | Select-Object -First 1
if ($perf) { Emit 'cpu_pct' ([string]$perf.PercentProcessorTime) }
Emit 'procs' ([string](Get-Process -ErrorAction SilentlyContinue).Count)
Emit 'done' '1'
"#;

/// 趋势采样脚本（Linux）：只取 CPU 使用率与内存用量，尽量轻量。
const OVERVIEW_TREND_SCRIPT: &str = r#"
_c1=$(awk '/^cpu /{print $2+$3+$4+$5+$6+$7+$8+$9, $5+$6}' /proc/stat 2>/dev/null)
sleep 0.3
_c2=$(awk '/^cpu /{print $2+$3+$4+$5+$6+$7+$8+$9, $5+$6}' /proc/stat 2>/dev/null)
printf '@@cpu_pct=%s\n' "$(awk -v a="$_c1" -v b="$_c2" 'BEGIN{split(a,x," ");split(b,y," ");t=y[1]-x[1];i=y[2]-x[2];if(t>0){p=(t-i)*100/t;if(p<0)p=0;if(p>100)p=100;printf "%.2f",p}else printf "0"}')"
printf '@@mem=%s\n' "$(awk '/^MemTotal:/{t=$2} /^MemAvailable:/{a=$2} END{if(t>0) printf "%d %d", (t-a)*1024, t*1024}' /proc/meminfo 2>/dev/null)"
"#;

/// 趋势采样脚本（Windows PowerShell）。
const WINDOWS_TREND_SCRIPT: &str = r#"
$ErrorActionPreference = 'SilentlyContinue'
$p = Get-CimInstance Win32_PerfFormattedData_PerfOS_Processor -Filter "Name='_Total'" | Select-Object -First 1
if ($p) { Write-Output ("@@cpu_pct={0}" -f $p.PercentProcessorTime) }
$os = Get-CimInstance Win32_OperatingSystem
if ($os) {
  $t = [double]$os.TotalVisibleMemorySize
  $f = [double]$os.FreePhysicalMemory
  $u = [math]::Max(0, $t - $f)
  Write-Output ("@@mem={0} {1}" -f [uint64]($u * 1024), [uint64]($t * 1024))
}
"#;

/// 解析趋势采样脚本的 `@@key=value` 输出（拆成纯函数便于单测）。
pub fn parse_trend(raw: &str) -> OpsTrend {
    let mut map = std::collections::HashMap::new();
    for line in raw.lines() {
        let line = line.trim_end_matches('\r').trim();
        if let Some(rest) = line.strip_prefix("@@") {
            if let Some((key, value)) = rest.split_once('=') {
                map.insert(key.to_string(), value.to_string());
            }
        }
    }
    let get = |key: &str| map.get(key).cloned().unwrap_or_default();
    let cpu_percent = get("cpu_pct").trim().parse::<f64>().unwrap_or(0.0).clamp(0.0, 100.0);
    let nums: Vec<u64> = get("mem").split_whitespace().filter_map(|p| p.parse::<u64>().ok()).collect();
    let mem_used = nums.first().copied().unwrap_or(0);
    let mem_total = nums.get(1).copied().unwrap_or(0);
    let mem_percent = if mem_total > 0 {
        (mem_used as f64 / mem_total as f64 * 100.0).clamp(0.0, 100.0)
    } else {
        0.0
    };
    OpsTrend {
        cpu_percent,
        mem_percent,
        mem_used,
        mem_total,
        collected_at: now_iso(),
    }
}

pub fn trend_of_host(host: &OpsHostSecret) -> Result<OpsTrend> {
    let script = if is_windows_host(host) { WINDOWS_TREND_SCRIPT } else { OVERVIEW_TREND_SCRIPT };
    let result = exec_on_host(host, script, Some(10_000))?;
    if result.exit_code != 0 && !result.stdout.contains("@@cpu_pct=") && !result.stdout.contains("@@mem=") {
        return Err(DevXError::new(
            ErrorCode::ConnConnectFailed,
            format!("读取主机趋势失败（退出码 {}）", result.exit_code),
        )
        .with_detail(result.stdout));
    }
    Ok(parse_trend(&result.stdout))
}

pub fn overview_of_host(host: &OpsHostSecret) -> Result<OpsOverview> {
    let script = if is_windows_host(host) { WINDOWS_OVERVIEW_SCRIPT } else { OVERVIEW_SCRIPT };
    let result = exec_on_host(host, script, Some(20_000))?;
    if result.exit_code != 0 && !result.stdout.contains("@@hostname=") {
        return Err(DevXError::new(
            ErrorCode::ConnConnectFailed,
            format!("读取主机状态失败（退出码 {}）", result.exit_code),
        )
        .with_detail(result.stdout));
    }
    let overview = parse_overview(&result.stdout);
    if overview.hostname.is_empty() && overview.os.is_empty() {
        return Err(DevXError::new(
            ErrorCode::ConnConnectFailed,
            "无法识别主机系统：仅支持 Linux / Windows（SSH）主机",
        )
        .with_detail(result.stdout.chars().take(400).collect::<String>()));
    }
    Ok(overview)
}

// ------------------------------------------------------------------ 进程 / 服务 / 端口 / 日志

fn clip_text(text: &str, max_chars: usize) -> String {
    let flat = text.replace(['\r', '\n'], " ");
    if flat.chars().count() <= max_chars {
        flat
    } else {
        let mut out: String = flat.chars().take(max_chars).collect();
        out.push('…');
        out
    }
}

fn first_nonempty_line(text: &str) -> String {
    text.lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or("")
        .to_string()
}

fn remote_failure(message: impl Into<String>, output: &str) -> DevXError {
    let detail = clip_text(output.trim(), 400);
    let err = DevXError::new(ErrorCode::ConnConnectFailed, message.into());
    if detail.trim().is_empty() {
        err
    } else {
        err.with_detail(detail)
    }
}

pub fn parse_ps_processes(raw: &str) -> Vec<OpsProcess> {
    let mut out = Vec::new();
    for line in raw.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let mut it = line.split_whitespace();
        let Some(pid) = it.next().and_then(|s| s.parse::<u32>().ok()) else {
            continue;
        };
        let Some(user) = it.next() else { continue };
        let cpu = it.next().and_then(|s| s.parse::<f64>().ok()).unwrap_or(0.0);
        let mem = it.next().and_then(|s| s.parse::<f64>().ok()).unwrap_or(0.0);
        let rss_kb = it.next().and_then(|s| s.parse::<u64>().ok()).unwrap_or(0);
        let service = it
            .next()
            .filter(|s| !s.is_empty() && *s != "-")
            .unwrap_or("")
            .to_string();
        let command = it.collect::<Vec<_>>().join(" ");
        out.push(OpsProcess {
            pid,
            user: user.to_string(),
            cpu,
            mem,
            rss_kb,
            service,
            command: if command.is_empty() { "-".to_string() } else { command },
        });
    }
    out
}

/// Windows 进程列表脚本（`__SORTKEY__` / `__LIMIT__` 运行时替换）。
const WINDOWS_PROCESS_SCRIPT: &str = r#"
$ErrorActionPreference = 'SilentlyContinue'
$cores = [Environment]::ProcessorCount
if (-not $cores -or $cores -lt 1) { $cores = 1 }
$os = Get-CimInstance Win32_OperatingSystem -ErrorAction SilentlyContinue
$totalKb = 1.0
if ($os -and $os.TotalVisibleMemorySize -gt 0) { $totalKb = [double]$os.TotalVisibleMemorySize }
$inv = [Globalization.CultureInfo]::InvariantCulture
$perf = @{}
Get-CimInstance Win32_PerfFormattedData_PerfProc_Process -ErrorAction SilentlyContinue | ForEach-Object {
  $perf[[int]$_.IDProcess] = [double]$_.PercentProcessorTime
}
$svcMap = @{}
Get-CimInstance Win32_Service -ErrorAction SilentlyContinue | ForEach-Object {
  if ($_.ProcessId -and [int]$_.ProcessId -gt 0) { $svcMap[[int]$_.ProcessId] = [string]$_.Name }
}
$rows = @()
Get-CimInstance Win32_Process -ErrorAction SilentlyContinue | ForEach-Object {
  $procId = [int]$_.ProcessId
  $cpuRaw = 0.0
  if ($perf.ContainsKey($procId)) { $cpuRaw = [double]$perf[$procId] }
  $cpu = [math]::Round($cpuRaw / $cores, 1)
  $rss = [double]$_.WorkingSetSize
  $rssKb = [uint64]($rss / 1024)
  $memPct = [math]::Round($rss / 1024.0 / $totalKb * 100.0, 1)
  $cmd = ''
  if ($_.CommandLine) { $cmd = $_.CommandLine } else { $cmd = $_.Name }
  $cmd = ([string]$cmd -replace '[\r\n]+', ' ').Trim()
  $rows += [pscustomobject]@{ ProcId = $procId; Cpu = $cpu; Mem = $memPct; RssKb = $rssKb; Cmd = $cmd; Cim = $_ }
}
$top = @($rows | Sort-Object -Property @{ Expression = { __SORTKEY__ }; Descending = $true }, ProcId | Select-Object -First __LIMIT__)
foreach ($r in $top) {
  $user = ''
  try {
    $owner = Invoke-CimMethod -InputObject $r.Cim -MethodName GetOwner -ErrorAction Stop
    if ($owner.ReturnValue -eq 0 -and $owner.User) {
      if ($owner.Domain) { $user = $owner.Domain + '\' + $owner.User } else { $user = $owner.User }
    }
  } catch {}
  if (-not $user) { $user = $env:USERNAME }
  $user = ([string]$user -replace '\s+', '_')
  $cpuText = ([double]$r.Cpu).ToString('0.0', $inv)
  $memText = ([double]$r.Mem).ToString('0.0', $inv)
  $svc = '-'
  if ($svcMap.ContainsKey([int]$r.ProcId)) { $svc = [string]$svcMap[[int]$r.ProcId] }
  if (-not $svc) { $svc = '-' }
  Write-Output ("{0} {1} {2} {3} {4} {5} {6}" -f $r.ProcId, $user, $cpuText, $memText, $r.RssKb, $svc, $r.Cmd)
}
"#;

const WINDOWS_SERVICES_SCRIPT: &str = r#"
$ErrorActionPreference = 'SilentlyContinue'
Get-Service | Sort-Object Status, Name | ForEach-Object {
  $st = $_.Status.ToString()
  $active = 'inactive'
  if ($st -eq 'Running') { $active = 'active' }
  elseif ($st -ne 'Stopped') { $active = 'active' }
  $desc = ([string]$_.DisplayName -replace '[\r\n|]+', ' ').Trim()
  Write-Output ("{0}|{1}|{2}|{3}|{4}" -f $_.Name, 'loaded', $active, $st, $desc)
}
"#;

const WINDOWS_PORTS_SCRIPT: &str = r#"
$ErrorActionPreference = 'Continue'
try {
  Get-NetTCPConnection -ErrorAction Stop | Where-Object { $_.State -eq 'Listen' -or $_.State -eq 'Established' } | ForEach-Object {
    $procName = ''
    try { $procName = (Get-Process -Id $_.OwningProcess -ErrorAction Stop).ProcessName } catch {}
    $la = [string]$_.LocalAddress
    if ($la -match ':') { $la = '[' + $la + ']' }
    $ra = [string]$_.RemoteAddress
    if ($ra -match ':') { $ra = '[' + $ra + ']' }
    Write-Output ("tcp|{0}|{1}:{2}|{3}:{4}|{5}" -f $_.State.ToString().ToUpper(), $la, $_.LocalPort, $ra, $_.RemotePort, $procName)
  }
  Get-NetUDPEndpoint -ErrorAction SilentlyContinue | ForEach-Object {
    $procName = ''
    try { $procName = (Get-Process -Id $_.OwningProcess -ErrorAction Stop).ProcessName } catch {}
    $la = [string]$_.LocalAddress
    if ($la -match ':') { $la = '[' + $la + ']' }
    Write-Output ("udp|UNCONN|{0}:{1}|*:*|{2}" -f $la, $_.LocalPort, $procName)
  }
} catch {
  Write-Output ('读取监听端口失败：' + $_.Exception.Message)
  exit 1
}
"#;

const WINDOWS_LOGS_SCRIPT: &str = r#"
$ErrorActionPreference = 'Stop'
$events = @()
try {
  $events = Get-WinEvent -FilterHashtable @{ LogName = 'System', 'Application' } -MaxEvents __N__ -ErrorAction Stop
} catch {
  $errText = [string]$_.Exception.Message
  if ($errText -notmatch 'No events|没有|未找到|找不到') {
    Write-Output ('读取 Windows 事件日志失败：' + $errText)
    exit 1
  }
}
$events | Sort-Object TimeCreated | ForEach-Object {
  $msg = ''
  if ($_.Message) { $msg = ([string]$_.Message -replace '[\r\n]+', ' ').Trim() }
  if ($msg.Length -gt 300) { $msg = $msg.Substring(0, 300) + '...' }
  $lvl = $_.LevelDisplayName
  if (-not $lvl) { $lvl = 'Information' }
  Write-Output ("{0} [{1}] {2}: {3}" -f $_.TimeCreated.ToString('yyyy-MM-dd HH:mm:ss'), $lvl, $_.ProviderName, $msg)
}
"#;

const LINUX_PROCESS_SCRIPT: &str = r#"
docker_loaded=0
docker_map=''
ps -eo pid=,user=,pcpu=,pmem=,rss=,args= --sort=__SORT__ 2>/dev/null | head -n __LIMIT__ | while read -r pid user cpu mem rss args; do
  svc='-'
  if [ -r "/proc/$pid/cgroup" ]; then
    while IFS= read -r line; do
      case "$line" in
        *.service)
          svc="${line##*/}"
          break
          ;;
        *docker-*.scope)
          cid="${line##*docker-}"
          cid="${cid%.scope}"
          if [ "$docker_loaded" -eq 0 ]; then
            docker_map=$(timeout 2 docker ps --no-trunc --format '{{.ID}} {{.Names}}' 2>/dev/null)
            docker_loaded=1
          fi
          if [ -n "$docker_map" ]; then
            while read -r mid mname; do
              if [ "$mid" = "$cid" ]; then
                svc="$mname"
                break
              fi
            done <<EOF
$docker_map
EOF
            if [ "$svc" != '-' ]; then break; fi
          fi
          ;;
      esac
    done < "/proc/$pid/cgroup"
  fi
  printf '%s %s %s %s %s %s %s\n' "$pid" "$user" "$cpu" "$mem" "$rss" "$svc" "$args"
done
"#;

pub fn list_processes(host: &OpsHostSecret, sort_by: &str, limit: usize) -> Result<Vec<OpsProcess>> {
    let limit = limit.clamp(1, 100);
    let sort_mem = sort_by.eq_ignore_ascii_case("mem") || sort_by.eq_ignore_ascii_case("memory");
    let cmd = if is_windows_host(host) {
        WINDOWS_PROCESS_SCRIPT
            .replace("__SORTKEY__", if sort_mem { "$_.Mem" } else { "$_.Cpu" })
            .replace("__LIMIT__", &limit.to_string())
    } else {
        let sort = if sort_mem { "-%mem" } else { "-%cpu" };
        LINUX_PROCESS_SCRIPT
            .replace("__SORT__", sort)
            .replace("__LIMIT__", &limit.to_string())
    };
    let out = exec_on_host(host, &cmd, Some(15_000))?;
    if out.exit_code != 0 && out.stdout.trim().is_empty() {
        return Err(remote_failure(
            format!("读取进程列表失败（退出码 {}）", out.exit_code),
            &out.stdout,
        ));
    }
    Ok(parse_ps_processes(&out.stdout))
}

pub fn kill_process(host: &OpsHostSecret, pid: u32, signal: &str) -> Result<(bool, String)> {
    if pid <= 1 {
        return Err(ops_err("不能结束系统 init 进程"));
    }
    let signal = signal.trim().to_ascii_uppercase();
    if !matches!(signal.as_str(), "TERM" | "KILL") {
        return Err(ops_err("仅支持 TERM 或 KILL 信号"));
    }
    let windows = is_windows_host(host);
    let cmd = if windows {
        let force = if signal == "KILL" { " -Force" } else { "" };
        format!("Stop-Process -Id {pid}{force} -ErrorAction Stop")
    } else {
        format!("kill -{signal} {pid}")
    };
    let out = exec_on_host(host, &cmd, Some(10_000))?;
    let ok = out.exit_code == 0;
    let message = if ok {
        if windows {
            format!("已结束进程 {pid}")
        } else {
            format!("已向进程 {pid} 发送 SIG{signal}")
        }
    } else {
        let text = clip_text(out.stdout.trim(), 400);
        if text.is_empty() {
            format!("结束进程失败（退出码 {}）", out.exit_code)
        } else {
            text
        }
    };
    Ok((ok, message))
}

pub fn parse_services(raw: &str) -> Vec<OpsService> {
    let mut out = Vec::new();
    for line in raw.lines().take(500) {
        let line = line.trim().trim_start_matches(['●', '*']).trim();
        if line.is_empty() {
            continue;
        }
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() < 4 || !parts[0].contains('.') {
            continue;
        }
        let description = if parts.len() > 4 { parts[4..].join(" ") } else { String::new() };
        out.push(OpsService {
            unit: parts[0].to_string(),
            load: parts[1].to_string(),
            active: parts[2].to_string(),
            sub: parts[3].to_string(),
            description,
        });
    }
    out
}

/// 解析 Windows `Get-Service` 输出（`name|load|active|sub|description`）。
pub fn parse_windows_services(raw: &str) -> Vec<OpsService> {
    let mut out = Vec::new();
    for line in raw.lines().take(1000) {
        let line = line.trim_end_matches('\r').trim();
        if line.is_empty() || !line.contains('|') {
            continue;
        }
        let parts: Vec<&str> = line.splitn(5, '|').collect();
        if parts.len() < 4 || parts[0].trim().is_empty() {
            continue;
        }
        out.push(OpsService {
            unit: parts[0].trim().to_string(),
            load: parts[1].trim().to_string(),
            active: parts[2].trim().to_string(),
            sub: parts[3].trim().to_string(),
            description: parts.get(4).map(|s| s.trim().to_string()).unwrap_or_default(),
        });
    }
    out
}

pub fn list_services(host: &OpsHostSecret) -> Result<Vec<OpsService>> {
    if is_windows_host(host) {
        let out = exec_on_host(host, WINDOWS_SERVICES_SCRIPT, Some(20_000))?;
        if out.exit_code != 0 {
            return Err(remote_failure(
                "读取系统服务失败（需要 PowerShell Get-Service）",
                &out.stdout,
            ));
        }
        return Ok(parse_windows_services(&out.stdout));
    }
    let out = exec_on_host(
        host,
        "systemctl list-units --type=service --all --no-legend --no-pager",
        Some(20_000),
    )?;
    if out.exit_code != 0 {
        return Err(remote_failure("读取系统服务失败（需要 systemd / systemctl）", &out.stdout));
    }
    Ok(parse_services(&out.stdout))
}

pub fn service_action(host: &OpsHostSecret, unit: &str, action: &str) -> Result<(bool, String)> {
    let action = action.trim().to_ascii_lowercase();
    if !matches!(action.as_str(), "start" | "stop" | "restart" | "reload" | "enable" | "disable") {
        return Err(ops_err("不支持的服务操作"));
    }
    let raw = unit.trim();
    if raw.is_empty()
        || raw.len() > 128
        || !raw.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '@' | '-' | ':'))
    {
        return Err(ops_err("服务名称不合法"));
    }
    if is_windows_host(host) {
        if action == "reload" {
            return Err(ops_err("Windows 服务不支持 reload 操作"));
        }
        let name = ps_quote(raw);
        let cmd = match action.as_str() {
            "start" => format!("Start-Service -Name {name} -ErrorAction Stop"),
            "stop" => format!("Stop-Service -Name {name} -Force -ErrorAction Stop"),
            "restart" => format!("Restart-Service -Name {name} -Force -ErrorAction Stop"),
            "enable" => format!("Set-Service -Name {name} -StartupType Automatic -ErrorAction Stop"),
            "disable" => format!("Set-Service -Name {name} -StartupType Disabled -ErrorAction Stop"),
            _ => return Err(ops_err("不支持的服务操作")),
        };
        let out = exec_on_host(host, &cmd, Some(20_000))?;
        let ok = out.exit_code == 0;
        let message = if ok {
            let line = first_nonempty_line(&out.stdout);
            if line.is_empty() {
                format!("服务 {raw} 已执行 {action}")
            } else {
                line
            }
        } else {
            let text = clip_text(out.stdout.trim(), 500);
            if text.is_empty() {
                format!("服务操作失败（退出码 {}）", out.exit_code)
            } else {
                text
            }
        };
        return Ok((ok, message));
    }
    let unit = if raw.contains('.') { raw.to_string() } else { format!("{raw}.service") };
    let cmd = format!("systemctl --no-pager --no-ask-password {action} {unit}");
    let out = exec_on_host(host, &cmd, Some(20_000))?;
    let ok = out.exit_code == 0;
    let message = if ok {
        let line = first_nonempty_line(&out.stdout);
        if line.is_empty() {
            format!("服务 {unit} 已执行 {action}")
        } else {
            line
        }
    } else {
        let text = clip_text(out.stdout.trim(), 500);
        if text.is_empty() {
            format!("服务操作失败（退出码 {}）", out.exit_code)
        } else {
            text
        }
    };
    Ok((ok, message))
}

fn normalize_ss_process(raw: &str) -> String {
    let text = raw.trim();
    if text.is_empty() || text == "-" {
        return String::new();
    }
    if !text.contains("users:(") {
        return text.to_string();
    }
    let mut items: Vec<String> = Vec::new();
    let mut rest = text;
    while let Some(pos) = rest.find("(\"") {
        let after_quote = &rest[pos + 2..];
        let Some(end) = after_quote.find('"') else { break };
        let name = &after_quote[..end];
        let tail = &after_quote[end + 1..];
        let pid = tail
            .find("pid=")
            .map(|pid_pos| {
                tail[pid_pos + 4..]
                    .chars()
                    .take_while(|c| c.is_ascii_digit())
                    .collect::<String>()
            })
            .filter(|s| !s.is_empty());
        if !name.is_empty() {
            let item = match pid {
                Some(p) => format!("{name} ({p})"),
                None => name.to_string(),
            };
            if !items.contains(&item) {
                items.push(item);
            }
        }
        rest = tail;
    }
    if items.is_empty() {
        text.to_string()
    } else {
        items.join(", ")
    }
}

pub fn parse_ss_ports(raw: &str) -> Vec<OpsHostPort> {
    const STATES: &[&str] = &["LISTEN", "UNCONN", "ESTAB", "ESTABLISHED", "TIME-WAIT"];
    let mut out = Vec::new();
    for line in raw.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() < 5 {
            continue;
        }
        let proto = parts[0];
        if !proto.starts_with("tcp") && !proto.starts_with("udp") {
            continue;
        }
        // 兼容两种输出：
        //  ss -H -tulpn   : proto state recv-q send-q local peer [process...]
        //  netstat -tulpn : proto recv-q send-q local peer [state] [pid/program]
        let (state, local_idx, process) = if STATES.contains(&parts[1]) {
            if parts.len() < 6 {
                continue;
            }
            let proc = if parts.len() > 6 { parts[6..].join(" ") } else { String::new() };
            (parts[1].to_string(), 4usize, proc)
        } else if parts[1].parse::<u64>().is_ok() && parts.len() >= 5 {
            let (state, proc) = if parts.len() > 5 && STATES.contains(&parts[5]) {
                let proc = if parts.len() > 6 { parts[6..].join(" ") } else { String::new() };
                (parts[5].to_string(), proc)
            } else if proto.starts_with("udp") {
                let proc = if parts.len() > 5 { parts[5..].join(" ") } else { String::new() };
                ("UNCONN".to_string(), proc)
            } else {
                continue;
            };
            (state, 3usize, proc)
        } else {
            continue;
        };
        let process = if process.trim() == "-" {
            String::new()
        } else {
            normalize_ss_process(&process)
        };
        out.push(OpsHostPort {
            proto: proto.to_string(),
            state,
            local: parts[local_idx].to_string(),
            peer: parts[local_idx + 1].to_string(),
            process,
        });
    }
    out
}

/// 解析 Windows 端口脚本输出（`proto|state|local|peer|process`）。
pub fn parse_windows_ports(raw: &str) -> Vec<OpsHostPort> {
    let mut out = Vec::new();
    for line in raw.lines() {
        let line = line.trim_end_matches('\r').trim();
        if line.is_empty() || !line.contains('|') {
            continue;
        }
        let parts: Vec<&str> = line.splitn(5, '|').collect();
        if parts.len() < 4 {
            continue;
        }
        let proto = parts[0].trim().to_ascii_lowercase();
        if proto != "tcp" && proto != "udp" {
            continue;
        }
        let process = parts
            .get(4)
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty() && s != "-")
            .unwrap_or_default();
        out.push(OpsHostPort {
            proto,
            state: parts[1].trim().to_string(),
            local: parts[2].trim().to_string(),
            peer: parts[3].trim().to_string(),
            process,
        });
    }
    out
}

/// 返回解析后的监听端口 + 原始输出（解析为空时前端可展示原始文本）。
pub fn host_ports(host: &OpsHostSecret) -> Result<(Vec<OpsHostPort>, String)> {
    if is_windows_host(host) {
        let out = exec_on_host(host, WINDOWS_PORTS_SCRIPT, Some(15_000))?;
        if out.exit_code != 0 {
            return Err(remote_failure(
                "读取监听端口失败（需要 PowerShell NetTCPIP 模块）",
                &out.stdout,
            ));
        }
        let ports = parse_windows_ports(&out.stdout);
        return Ok((ports, out.stdout));
    }
    let probe = "ss -H -tulpn 2>/dev/null || ss -tulpn 2>/dev/null || netstat -tulpn 2>/dev/null";
    let has_password = host.auth_type.eq_ignore_ascii_case("password") && !host.password.is_empty();
    // 非 root 的 ss -p 会隐藏其他用户的进程；有登录口令时经 stdin 尝试 sudo -S，
    // 失败（无 sudo/免密/口令不同）自动回退到当前用户权限。口令绝不出现在命令行里。
    let cmd = if has_password {
        format!("sudo -S -p '' sh -c '{}' 2>/dev/null || sh -c '{}'", probe, probe)
    } else {
        format!("sh -c '{}'", probe)
    };
    let sudo_input = if has_password {
        Some(format!("{}\n", host.password))
    } else {
        None
    };
    let out = exec_on_host_with_stdin(host, &cmd, Some(15_000), sudo_input.as_deref())?;
    if out.exit_code != 0 && out.stdout.trim().is_empty() {
        return Err(remote_failure("读取监听端口失败（需要 ss 或 netstat）", &out.stdout));
    }
    let ports = parse_ss_ports(&out.stdout);
    Ok((ports, out.stdout))
}

pub fn logs_of_host(host: &OpsHostSecret, lines: usize) -> Result<String> {
    let n = lines.clamp(20, 1000);
    if is_windows_host(host) {
        let script = WINDOWS_LOGS_SCRIPT.replace("__N__", &n.to_string());
        let out = exec_on_host(host, &script, Some(20_000))?;
        if out.exit_code != 0 {
            return Err(remote_failure("读取系统日志失败", &out.stdout));
        }
        return Ok(out.stdout);
    }
    let cmd = format!(
        "journalctl -n {n} --no-pager -o short-iso 2>/dev/null || tail -n {n} /var/log/syslog 2>/dev/null || tail -n {n} /var/log/messages 2>/dev/null"
    );
    let out = exec_on_host(host, &cmd, Some(20_000))?;
    if out.exit_code != 0 && out.stdout.trim().is_empty() {
        return Err(remote_failure("读取系统日志失败", &out.stdout));
    }
    Ok(out.stdout)
}

// ------------------------------------------------------------------ 远程文件管理（SFTP）

/// 规范化远程路径：反斜杠转 `/`、折叠重复分隔符、消解 `.` / `..`；
/// Windows 盘符路径（`C:/x`）补前导 `/` 以匹配 OpenSSH SFTP 的虚拟根。
pub fn normalize_remote_path(raw: &str) -> String {
    let text = raw.trim().replace('\\', "/");
    if text.is_empty() {
        return String::new();
    }
    let absolute = text.starts_with('/');
    let mut parts: Vec<&str> = Vec::new();
    for seg in text.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            other => parts.push(other),
        }
    }
    let joined = parts.join("/");
    let bytes = joined.as_bytes();
    let drive = bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':';
    if absolute || drive {
        format!("/{joined}")
    } else if joined.is_empty() {
        ".".to_string()
    } else {
        joined
    }
}

fn is_windows_drive_root(path: &str) -> bool {
    let p = path.trim_end_matches('/');
    let b = p.as_bytes();
    (p.len() == 2 && b[0].is_ascii_alphabetic() && b[1] == b':')
        || (p.len() == 3 && b[0] == b'/' && b[1].is_ascii_alphabetic() && b[2] == b':')
}

/// 计算上级远程路径；根目录（含 Windows 盘符根）返回 `None`。
pub fn parent_remote_path(path: &str) -> Option<String> {
    let trimmed = path.trim_end_matches('/');
    if trimmed.is_empty() || trimmed == "/" || is_windows_drive_root(trimmed) {
        return None;
    }
    let idx = trimmed.rfind('/')?;
    let parent = &trimmed[..idx];
    if parent.is_empty() {
        Some("/".to_string())
    } else if is_windows_drive_root(parent) {
        Some(parent.to_string())
    } else {
        Some(parent.to_string())
    }
}

fn join_remote_path(dir: &str, name: &str) -> String {
    if dir == "/" {
        format!("/{name}")
    } else {
        format!("{}/{}", dir.trim_end_matches('/'), name)
    }
}

fn open_sftp(host: &OpsHostSecret) -> Result<(ssh2::Session, ssh2::Sftp)> {
    let session = open_session(host)?;
    session.set_timeout(30_000);
    let sftp = session.sftp().map_err(|err| {
        DevXError::new(
            ErrorCode::ConnConnectFailed,
            "无法启动 SFTP 文件传输（远端未开启 SFTP 子系统）",
        )
        .with_detail(err.to_string())
    })?;
    Ok((session, sftp))
}

fn sftp_op_err(message: &str, path: &str, err: ssh2::Error) -> DevXError {
    DevXError::new(ErrorCode::ConnConnectFailed, format!("{message}：{path}"))
        .with_detail(err.to_string())
}

fn file_entry_from_stat(path: &str, stat: ssh2::FileStat) -> OpsFileEntry {
    let name = path
        .trim_end_matches('/')
        .rsplit('/')
        .next()
        .unwrap_or(path)
        .to_string();
    OpsFileEntry {
        name,
        path: path.to_string(),
        is_dir: stat.is_dir(),
        size: stat.size.unwrap_or(0),
        modified: stat.mtime.unwrap_or(0),
    }
}

fn transfer_limit_exceeded() -> DevXError {
    ops_err(format!(
        "文件超过 {} MB 上限，暂不支持在线传输",
        OPS_FILE_TRANSFER_LIMIT / 1024 / 1024
    ))
}

/// 列出远程目录（目录在前，其余按名称不区分大小写排序）。
pub fn list_host_files(host: &OpsHostSecret, path: &str) -> Result<OpsFileList> {
    let raw = path.trim();
    let lookup = if raw.is_empty() { ".".to_string() } else { raw.replace('\\', "/") };
    let (_session, sftp) = open_sftp(host)?;
    let real = sftp.realpath(Path::new(&lookup)).map_err(|err| {
        DevXError::new(
            ErrorCode::ConnConnectFailed,
            format!("无法打开远程目录：{}", if raw.is_empty() { "." } else { raw }),
        )
        .with_detail(err.to_string())
    })?;
    let mut base = normalize_remote_path(&real.to_string_lossy());
    if base.is_empty() {
        base = ".".to_string();
    }
    let items = sftp
        .readdir(Path::new(&base))
        .map_err(|err| sftp_op_err("读取远程目录失败", &base, err))?;
    let mut entries = Vec::new();
    for (entry_path, stat) in items {
        let name = entry_path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_string();
        if name.is_empty() || name == "." || name == ".." {
            continue;
        }
        entries.push(OpsFileEntry {
            path: join_remote_path(&base, &name),
            name,
            is_dir: stat.is_dir(),
            size: stat.size.unwrap_or(0),
            modified: stat.mtime.unwrap_or(0),
        });
    }
    entries.sort_by(|a, b| {
        b.is_dir
            .cmp(&a.is_dir)
            .then_with(|| a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()))
    });
    Ok(OpsFileList {
        parent: parent_remote_path(&base),
        path: base,
        entries,
    })
}

/// 读取远程文件（受 [`OPS_FILE_TRANSFER_LIMIT`] 限制）。
pub fn read_host_file(host: &OpsHostSecret, path: &str) -> Result<Vec<u8>> {
    let target = normalize_remote_path(path);
    if target.is_empty() || target == "." {
        return Err(ops_err("文件路径不能为空"));
    }
    let (_session, sftp) = open_sftp(host)?;
    let stat = sftp
        .stat(Path::new(&target))
        .map_err(|err| sftp_op_err("无法读取远程文件", &target, err))?;
    if stat.is_dir() {
        return Err(ops_err("目标路径是目录，不能按文件读取"));
    }
    if let Some(size) = stat.size {
        if size > OPS_FILE_TRANSFER_LIMIT {
            return Err(ops_err(format!(
                "文件超过 {} MB 上限，暂不支持在线传输",
                OPS_FILE_TRANSFER_LIMIT / 1024 / 1024
            )));
        }
    }
    let mut file = sftp
        .open(Path::new(&target))
        .map_err(|err| sftp_op_err("无法打开远程文件", &target, err))?;
    let mut data = Vec::new();
    let mut buf = [0u8; 32 * 1024];
    loop {
        let n = file.read(&mut buf).map_err(|err| {
            DevXError::new(ErrorCode::ConnConnectFailed, format!("读取远程文件数据失败：{target}"))
                .with_detail(err.to_string())
        })?;
        if n == 0 {
            break;
        }
        if data.len() as u64 + n as u64 > OPS_FILE_TRANSFER_LIMIT {
            return Err(transfer_limit_exceeded());
        }
        data.extend_from_slice(&buf[..n]);
    }
    Ok(data)
}

/// 上传/覆盖远程文件（在线编辑或上传）。
pub fn write_host_file(host: &OpsHostSecret, path: &str, data: &[u8]) -> Result<OpsFileEntry> {
    let target = normalize_remote_path(path);
    if target.is_empty() || target == "." {
        return Err(ops_err("文件路径不能为空"));
    }
    if target == "/" || is_windows_drive_root(&target) {
        return Err(ops_err("目标路径不合法"));
    }
    if data.len() as u64 > OPS_FILE_TRANSFER_LIMIT {
        return Err(transfer_limit_exceeded());
    }
    let (_session, sftp) = open_sftp(host)?;
    if let Ok(stat) = sftp.stat(Path::new(&target)) {
        if stat.is_dir() {
            return Err(ops_err("目标路径是目录，不能写入文件"));
        }
    }
    let flags = ssh2::OpenFlags::WRITE | ssh2::OpenFlags::CREATE | ssh2::OpenFlags::TRUNCATE;
    let mut file = sftp
        .open_mode(Path::new(&target), flags, 0o644, ssh2::OpenType::File)
        .map_err(|err| sftp_op_err("无法写入远程文件", &target, err))?;
    file.write_all(data).map_err(|err| {
        DevXError::new(ErrorCode::ConnConnectFailed, format!("写入远程文件失败：{target}"))
            .with_detail(err.to_string())
    })?;
    let _ = file.close();
    drop(file);
    let stat = sftp
        .stat(Path::new(&target))
        .map_err(|err| sftp_op_err("无法读取远程文件状态", &target, err))?;
    Ok(file_entry_from_stat(&target, stat))
}

/// 新建远程目录（单级；父目录需已存在）。
pub fn make_host_dir(host: &OpsHostSecret, path: &str) -> Result<OpsFileEntry> {
    let target = normalize_remote_path(path);
    if target.is_empty() || target == "." || target == "/" || is_windows_drive_root(&target) {
        return Err(ops_err("目录路径不合法"));
    }
    let (_session, sftp) = open_sftp(host)?;
    sftp.mkdir(Path::new(&target), 0o755)
        .map_err(|err| sftp_op_err("创建远程目录失败", &target, err))?;
    let stat = sftp
        .stat(Path::new(&target))
        .map_err(|err| sftp_op_err("无法读取远程目录状态", &target, err))?;
    Ok(file_entry_from_stat(&target, stat))
}

/// 重命名/移动远程文件或目录。
pub fn rename_host_path(host: &OpsHostSecret, from: &str, to: &str) -> Result<OpsFileEntry> {
    let src = normalize_remote_path(from);
    let dst = normalize_remote_path(to);
    if src.is_empty() || src == "." || src == "/" || is_windows_drive_root(&src) {
        return Err(ops_err("源路径不合法"));
    }
    if dst.is_empty() || dst == "." || dst == "/" || is_windows_drive_root(&dst) {
        return Err(ops_err("目标路径不合法"));
    }
    let (_session, sftp) = open_sftp(host)?;
    if src == dst {
        let stat = sftp
            .stat(Path::new(&src))
            .map_err(|err| sftp_op_err("无法读取远程路径状态", &src, err))?;
        return Ok(file_entry_from_stat(&src, stat));
    }
    sftp.rename(Path::new(&src), Path::new(&dst), Some(ssh2::RenameFlags::OVERWRITE))
        .map_err(|err| sftp_op_err("重命名远程路径失败", &src, err))?;
    let stat = sftp
        .stat(Path::new(&dst))
        .map_err(|err| sftp_op_err("无法读取远程路径状态", &dst, err))?;
    Ok(file_entry_from_stat(&dst, stat))
}

/// 删除远程文件或空目录。
pub fn delete_host_path(host: &OpsHostSecret, path: &str) -> Result<bool> {
    let target = normalize_remote_path(path);
    if target.is_empty() || target == "." || target == "/" || is_windows_drive_root(&target) {
        return Err(ops_err("不能删除该路径"));
    }
    let (_session, sftp) = open_sftp(host)?;
    let stat = sftp
        .lstat(Path::new(&target))
        .map_err(|err| sftp_op_err("无法读取待删除路径", &target, err))?;
    if stat.is_dir() {
        sftp.rmdir(Path::new(&target))
            .map_err(|err| sftp_op_err("删除远程目录失败（目录需为空）", &target, err))?;
    } else {
        sftp.unlink(Path::new(&target))
            .map_err(|err| sftp_op_err("删除远程文件失败", &target, err))?;
    }
    Ok(true)
}

// ------------------------------------------------------------------ 风险判定

const READONLY_HEADS: &[&str] = &[
    "ls", "cat", "head", "tail", "grep", "egrep", "fgrep", "find", "ps", "df", "du", "free",
    "uptime", "uname", "hostname", "whoami", "id", "ip", "ifconfig", "ss", "netstat", "lsblk",
    "stat", "file", "lsof", "dmesg", "date", "echo", "printf", "wc", "sort", "uniq", "cut", "awk",
    "sed", "journalctl", "systemctl", "service", "docker", "podman", "which", "env", "printenv",
    "getent", "ping", "nslookup", "dig", "mount", "last", "w", "who", "uptime", "vmstat", "iostat",
    "sar", "nproc", "getconf", "test", "[", "true", "false",
    // Windows / PowerShell 只读命令与 cmdlet
    "dir", "type", "findstr", "tasklist", "ipconfig", "systeminfo", "tracert", "ver", "chcp",
    "quser", "query", "wmic", "get-process", "get-service", "get-childitem", "get-content",
    "get-item", "get-itemproperty", "get-location", "get-date", "get-command", "get-member",
    "get-help", "get-eventlog", "get-winevent", "get-ciminstance", "get-wmiobject",
    "get-computerinfo", "get-volume", "get-disk", "get-partition", "get-netipaddress",
    "get-nettcpconnection", "get-netudpendpoint", "get-netadapter", "get-netroute",
    "get-dnsserver", "get-localuser", "get-localgroup", "get-scheduledtask", "get-netshfirewallrule",
    "get-netfirewallrule", "test-path", "test-netconnection", "test-connection", "resolve-dnsname",
    "measure-object", "select-object", "where-object", "sort-object", "group-object",
    "format-table", "format-list", "format-wide", "out-string", "out-null", "convertto-json",
    "convertfrom-json", "write-output", "write-host", "start-sleep", "get-executionpolicy",
    "get-host", "get-psdrive", "get-module", "get-filehash", "get-acl", "get-culture",
    "get-timezone", "get-hotfix", "get-package",
];

/// 明显会造成数据丢失 / 中断服务的危险特征（同时覆盖 Linux shell 与 Windows PowerShell）。
const DESTRUCTIVE_PATTERNS: &[&str] = &[
    "rm -rf", "rm -fr", "rm -r", "rm -f", "mkfs", "dd if=", "dd of=", "shutdown", "reboot",
    "poweroff", "halt", "init 0", "init 6", "systemctl stop", "systemctl disable", "systemctl mask",
    "systemctl poweroff", "systemctl reboot", "kill -9", "killall", "pkill", "docker rm", "docker rmi",
    "docker kill", "docker system prune", "docker volume rm", "docker network rm", "docker prune",
    "iptables", "ufw disable", "userdel", "passwd", "visudo", "chmod -r 777", "truncate ",
    "> /dev/", ">/dev/", "drop database", "drop table", "truncate table", "delete from", "shred ",
    "wipefs", "crontab -r", "mv /*", "chown -r", "exportfs", "swapoff", "lvremove", "vgremove",
    "pvremove", "mdadm", "fdisk", "parted", "sfdisk", "gdisk",
    "remove-item", "remove-partition", "remove-volume", "clear-disk", "format-volume",
    "stop-service", "restart-service", "set-service", "stop-process", "taskkill",
    "restart-computer", "stop-computer", "clear-eventlog", "remove-localuser", "remove-localgroup",
    "remove-netfirewallrule", "disable-netfirewallrule", "set-netfirewallprofile",
    "netsh advfirewall set", "reg delete", "sc delete", "sc.exe delete", "sc stop", "sc.exe stop",
    "del /q", "del /f", "del /s", "rd /s", "rmdir /s", "remove-smbshare", "remove-vm",
];

fn split_shell_segments(command: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut chars = command.chars().peekable();
    while let Some(c) = chars.next() {
        if c == ';' {
            out.push(std::mem::take(&mut cur));
            continue;
        }
        if c == '&' || c == '|' {
            // 跳过 && / || / &
            if chars.peek() == Some(&c) {
                chars.next();
            } else if c == '|' && chars.peek() == Some(&'&') {
                chars.next();
            }
            out.push(std::mem::take(&mut cur));
            continue;
        }
        cur.push(c);
    }
    out.push(cur);
    out.into_iter().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect()
}

fn segment_is_readonly(seg: &str) -> bool {
    // 任意重定向 / 命令替换 / 反引号都当写操作处理（保守）
    if seg.contains('>') || seg.contains("$(") || seg.contains('`') || seg.contains("<(") {
        return false;
    }
    let mut words = seg.split_whitespace().peekable();
    let Some(head) = words.next() else { return false };
    // 去掉 sudo / env / nohup 之类前缀：带 sudo 的写操作不可能是只读
    if matches!(head.to_ascii_lowercase().as_str(), "sudo" | "su" | "doas" | "nohup" | "timeout" | "watch" | "xargs") {
        return false;
    }
    let head_lower = head.to_ascii_lowercase();
    let head_no_ext = head_lower.strip_suffix(".exe").unwrap_or(&head_lower);
    let head_base = head_no_ext.rsplit(['/', '\\']).next().unwrap_or(head_no_ext);
    let args: Vec<&str> = words.collect();
    match head_base {
        "systemctl" | "service" => matches!(
            args.first().copied().unwrap_or(""),
            "status" | "is-active" | "is-enabled" | "is-failed" | "list-units" | "list-unit-files"
                | "show" | "cat" | "list-dependencies" | "show-environment"
        ),
        "sc" => matches!(
            args.first().copied().unwrap_or("").to_ascii_lowercase().as_str(),
            "query" | "queryex" | "qc" | "qdescription" | "enumdepend" | "getdisplayname" | "getkeyname"
        ),
        "docker" | "podman" => match args.first().copied().unwrap_or("") {
            "ps" | "images" | "logs" | "inspect" | "stats" | "version" | "info" | "top" | "port"
            | "history" | "diff" | "events" => true,
            "system" => matches!(
                args.get(1).copied().unwrap_or(""),
                "df" | "info" | "events"
            ),
            "container" | "image" => matches!(
                args.get(1).copied().unwrap_or(""),
                "ls" | "list" | "ps" | "inspect" | "stats" | "top" | "port" | "diff" | "logs" | "history"
            ),
            "compose" => matches!(
                args.get(1).copied().unwrap_or(""),
                "ps" | "ls" | "logs" | "config" | "top"
            ),
            "network" | "volume" => matches!(
                args.get(1).copied().unwrap_or(""),
                "ls" | "list" | "inspect"
            ),
            _ => false,
        },
        "sed" => !args.iter().any(|a| a.starts_with("-i") || *a == "--in-place"),
        "mount" => args.is_empty(),
        "get-content" | "gc" | "select-string" | "get-childitem" | "gci" | "get-item" | "gi"
        | "get-process" | "gps" | "get-service" | "gsv" => true,
        _ => READONLY_HEADS.contains(&head_base) && head_base != "sed" && head_base != "mount",
    }
}

/// 结合模型声明与命令本身重新判定风险：
/// - 命中危险特征 → `destructive`（模型标成只读也不放过）；
/// - 命令确实是只读白名单（且没有重定向/命令替换）→ `read`（除非模型标了 destructive）；
/// - 其余 → `change`（模型标 `read` 但命令并不只读，按变更处理）。
pub fn classify_risk(declared: &str, command: &str) -> &'static str {
    let declared = declared.trim().to_ascii_lowercase();
    // 只读命令里的常见重定向先剥离，避免被误伤：
    // - `2>&1` / `>&2` 里的 `&` 会被当成分隔符拆坏只读判定；
    // - `2>/dev/null` / `>/dev/null` 是丢弃输出，不是写设备；不剥离会命中 `>/dev/` 危险特征。
    let normalized = command
        .trim()
        .replace("2>/dev/null", "")
        .replace("2> /dev/null", "")
        .replace("&>/dev/null", "")
        .replace("&> /dev/null", "")
        .replace(">/dev/null", "")
        .replace("> /dev/null", "")
        .replace("2>&1", "")
        .replace(">&2", "");
    let stripped = normalized.trim();
    let lower = stripped.to_ascii_lowercase();
    let segments = split_shell_segments(stripped);
    let dangerous = DESTRUCTIVE_PATTERNS.iter().any(|p| lower.contains(p))
        || segments.iter().any(|seg| {
            let mut words = seg.split_whitespace();
            let first = words.next().unwrap_or("").to_ascii_lowercase();
            let first = first.strip_suffix(".exe").unwrap_or(first.as_str());
            let first = first.rsplit(['/', '\\']).next().unwrap_or(first);
            matches!(
                first,
                "rm" | "rmdir" | "rd" | "del" | "erase" | "remove-item" | "ri" | "format-volume"
                    | "clear-disk" | "stop-service" | "restart-computer" | "stop-computer"
                    | "restart-service" | "set-service" | "stop-process" | "taskkill"
            )
        });
    if dangerous {
        return "destructive";
    }
    let readonly = !segments.is_empty() && segments.iter().all(|seg| segment_is_readonly(seg));
    if readonly {
        if declared == "destructive" {
            "destructive"
        } else {
            "read"
        }
    } else if declared == "destructive" {
        "destructive"
    } else {
        "change"
    }
}

// ------------------------------------------------------------------ AI 计划解析

/// 从模型回复里解析步骤数组（容忍 ```json 围栏、前后解释文字；非法项丢弃）。
///
/// 只做「结构 + 命令非空」校验；风险等级一定再过一遍 [`classify_risk`]。
pub fn parse_plan_json(text: &str) -> std::result::Result<Vec<OpsStepDraft>, String> {
    let raw = text.trim();
    let body = if let Some(fence_start) = raw.find("```") {
        let after = &raw[fence_start + 3..];
        let after = after.trim_start_matches(|c: char| c.is_ascii_alphabetic() || c.is_whitespace());
        match after.find("```") {
            Some(end) => after[..end].trim(),
            None => after.trim(),
        }
    } else {
        raw
    };
    let json_text = if let (Some(start), Some(end)) = (body.find('['), body.rfind(']')) {
        &body[start..=end]
    } else if let (Some(start), Some(end)) = (body.find('{'), body.rfind('}')) {
        &body[start..=end]
    } else {
        body
    };
    let value: Value = serde_json::from_str(json_text)
        .map_err(|err| format!("AI 返回的不是合法 JSON：{err}"))?;
    let arr = if let Some(items) = value.as_array() {
        items
    } else if let Some(items) = value.get("steps").and_then(Value::as_array) {
        items
    } else {
        return Err("AI 返回的 JSON 里没有步骤数组".to_string());
    };
    let mut steps = Vec::new();
    for item in arr {
        let Some(command) = item
            .get("command")
            .or_else(|| item.get("cmd"))
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
        else {
            continue;
        };
        let title = item
            .get("title")
            .or_else(|| item.get("name"))
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| format!("步骤 {}", steps.len() + 1));
        let declared = item
            .get("risk")
            .and_then(Value::as_str)
            .unwrap_or("change");
        let explain = item
            .get("explain")
            .or_else(|| item.get("reason"))
            .or_else(|| item.get("description"))
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim()
            .to_string();
        let verify_command = item
            .get("verify")
            .or_else(|| item.get("verifyCommand"))
            .or_else(|| item.get("verify_command"))
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim()
            .to_string();
        steps.push(OpsStepDraft {
            title,
            command: command.to_string(),
            risk: classify_risk(declared, command).to_string(),
            explain,
            verify_command,
        });
        if steps.len() >= MAX_PLAN_STEPS {
            break;
        }
    }
    if steps.is_empty() {
        return Err("AI 没有返回任何可执行步骤".to_string());
    }
    Ok(steps)
}

/// 按已有步骤推导整条运行的状态。
pub fn derive_run_status(steps: &[OpsStep]) -> &'static str {
    if steps.iter().any(|s| s.status == "running") {
        return "running";
    }
    if steps.iter().any(|s| s.status == "failed") {
        return "failed";
    }
    if steps.iter().any(|s| s.status == "rejected") {
        return "cancelled";
    }
    if steps.iter().any(|s| s.status == "pending") {
        if steps.iter().any(|s| s.status == "success") {
            return "running";
        }
        return "planned";
    }
    if steps.iter().any(|s| s.status == "success") {
        "completed"
    } else {
        "planned"
    }
}

// ------------------------------------------------------------------ 测试

#[cfg(test)]
mod tests {
    use super::*;

    fn test_host_input() -> OpsHostInput {
        OpsHostInput {
            name: "lab-1".into(),
            host: "192.0.2.10".into(),
            port: Some(22),
            username: "root".into(),
            auth_type: Some("password".into()),
            password: Some("s3cret".into()),
            ..Default::default()
        }
    }

    #[test]
    fn host_crud_keeps_secret_and_blank_update() {
        let store = Store::open_in_memory().unwrap();
        let host = store.ops_save_host(&test_host_input(), None).unwrap();
        assert!(host.has_password);
        assert!(!host.has_passphrase);
        let secret = store.ops_get_host_secret(&host.id).unwrap().unwrap();
        assert_eq!(secret.password, "s3cret");
        // 不给明文密码 = 沿用旧值
        let updated = store
            .ops_save_host(
                &OpsHostInput {
                    name: "lab-1-renamed".into(),
                    host: "192.0.2.10".into(),
                    username: "root".into(),
                    note: Some("test note".into()),
                    ..Default::default()
                },
                Some(&host.id),
            )
            .unwrap();
        assert_eq!(updated.name, "lab-1-renamed");
        assert!(updated.has_password);
        assert_eq!(store.ops_get_host_secret(&host.id).unwrap().unwrap().password, "s3cret");
        // 切换到私钥会清掉口令
        let keyed = store
            .ops_save_host(
                &OpsHostInput {
                    name: "lab-1-renamed".into(),
                    host: "192.0.2.10".into(),
                    username: "root".into(),
                    auth_type: Some("key".into()),
                    key_path: Some("/home/me/.ssh/id_ed25519".into()),
                    ..Default::default()
                },
                Some(&host.id),
            )
            .unwrap();
        assert!(!keyed.has_password);
        assert_eq!(keyed.key_path, "/home/me/.ssh/id_ed25519");
        assert!(store.ops_delete_host(&host.id).unwrap());
        assert!(store.ops_get_host(&host.id).unwrap().is_none());
    }

    #[test]
    fn runs_and_steps_persist_in_order() {
        let store = Store::open_in_memory().unwrap();
        let host = store.ops_save_host(&test_host_input(), None).unwrap();
        let drafts = vec![
            OpsStepDraft {
                title: "查看 nginx 状态".into(),
                command: "systemctl status nginx".into(),
                risk: "read".into(),
                explain: "先看服务是否在运行".into(),
                verify_command: String::new(),
            },
            OpsStepDraft {
                title: "重启 nginx".into(),
                command: "systemctl restart nginx".into(),
                risk: "change".into(),
                explain: "重载配置".into(),
                verify_command: "systemctl is-active nginx".into(),
            },
        ];
        let run = store.ops_create_run(&host, "排查 502", &drafts).unwrap();
        assert_eq!(run.status, "planned");
        assert_eq!(run.steps.len(), 2);
        assert_eq!(run.steps[0].seq, 1);
        assert_eq!(run.steps[1].seq, 2);
        store.ops_mark_step_running(&run.steps[1].id).unwrap();
        store
            .ops_finish_step(&run.steps[1].id, "success", "ok\n", Some(0), "")
            .unwrap();
        store.ops_reject_step(&run.steps[0].id).unwrap();
        let loaded = store.ops_get_run(&run.id).unwrap().unwrap();
        assert_eq!(loaded.steps[0].status, "rejected");
        assert_eq!(loaded.steps[1].status, "success");
        assert_eq!(loaded.steps[1].exit_code, Some(0));
        assert_eq!(derive_run_status(&loaded.steps), "cancelled");
        let listed = store.ops_list_runs(Some(&host.id), 10).unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].steps.len(), 2);
    }

    #[test]
    fn auto_run_and_ask_runs_roundtrip() {
        let store = Store::open_in_memory().unwrap();
        let host = store.ops_save_host(&test_host_input(), None).unwrap();
        let drafts = vec![OpsStepDraft {
            title: "安装 nginx".into(),
            command: "apt-get install -y nginx".into(),
            risk: "change".into(),
            explain: String::new(),
            verify_command: String::new(),
        }];
        let run = store.ops_create_run_auto(&host, "安装 nginx", &drafts, true).unwrap();
        assert_eq!(run.kind, "act");
        assert!(run.auto_run);
        assert!(run.answer.is_empty());
        assert!(run.probes.is_empty());

        let probes = vec![OpsAskProbe {
            command: "df -h".into(),
            stdout: "/dev/sda1 50G".into(),
            ok: true,
            duration_ms: 0,
        }];
        let ask = store
            .ops_create_ask_run(
                &host,
                "磁盘还剩多少",
                "还剩 30G",
                &probes,
                "先看磁盘占用",
                Some(OpsUsage {
                    prompt_tokens: 120,
                    completion_tokens: 30,
                    total_tokens: 150,
                }),
            )
            .unwrap();
        assert_eq!(ask.kind, "ask");
        assert_eq!(ask.answer, "还剩 30G");
        assert_eq!(ask.probes.len(), 1);
        assert_eq!(ask.probes[0].command, "df -h");
        assert_eq!(ask.analysis, "先看磁盘占用");
        assert_eq!(
            ask.usage,
            Some(OpsUsage {
                prompt_tokens: 120,
                completion_tokens: 30,
                total_tokens: 150,
            })
        );
        assert!(!ask.auto_run);

        let loaded = store.ops_get_run(&ask.id).unwrap().unwrap();
        assert_eq!(loaded.kind, "ask");
        assert_eq!(loaded.probes[0].stdout, "/dev/sda1 50G");
        assert_eq!(loaded.analysis, "先看磁盘占用");
        assert_eq!(loaded.usage.map(|u| u.total_tokens), Some(150));
        // 计划 run 创建后补写分析/用量
        store
            .ops_set_run_meta(
                &run.id,
                "规划安装 nginx",
                Some(OpsUsage {
                    prompt_tokens: 80,
                    completion_tokens: 20,
                    total_tokens: 100,
                }),
            )
            .unwrap();
        let loaded_act = store.ops_get_run(&run.id).unwrap().unwrap();
        assert_eq!(loaded_act.analysis, "规划安装 nginx");
        assert_eq!(loaded_act.usage.map(|u| u.prompt_tokens), Some(80));
        let listed = store.ops_list_runs(Some(&host.id), 10).unwrap();
        assert_eq!(listed.len(), 2);
        assert!(listed.iter().any(|r| r.kind == "ask" && r.auto_run == false));
        assert!(listed.iter().any(|r| r.kind == "act" && r.auto_run));
        assert!(listed.iter().all(|r| r.usage.is_some()));

        // 删除单条 + 清空全部
        assert!(store.ops_delete_run(&ask.id).unwrap());
        assert!(store.ops_get_run(&ask.id).unwrap().is_none());
        assert!(!store.ops_delete_run(&ask.id).unwrap());
        assert_eq!(store.ops_list_runs(Some(&host.id), 10).unwrap().len(), 1);
        assert_eq!(store.ops_clear_runs(Some(&host.id)).unwrap(), 1);
        assert!(store.ops_list_runs(Some(&host.id), 10).unwrap().is_empty());
        let again = store
            .ops_create_ask_run(&host, "内存多少", "还剩 8G", &[], "", None)
            .unwrap();
        assert_eq!(store.ops_clear_runs(None).unwrap(), 1);
        assert!(store.ops_get_run(&again.id).unwrap().is_none());
    }

    #[test]
    fn host_groups_and_moves_roundtrip() {
        let store = Store::open_in_memory().unwrap();
        let mut input = test_host_input();
        input.group = Some(" 公司 / 研发 ".into());
        let host = store.ops_save_host(&input, None).unwrap();
        assert_eq!(host.group, "公司/研发");
        assert!(store.ops_host_groups().unwrap().is_empty());

        let groups = store
            .ops_set_host_groups(&["公司".into(), "公司/研发".into(), "实验室".into(), "  ".into()])
            .unwrap();
        assert_eq!(groups, vec!["公司", "公司/研发", "实验室"]);
        let pins = store.ops_set_host_pins(&["实验室".into(), "公司".into()]).unwrap();
        assert_eq!(pins, vec!["实验室", "公司"]);

        // 重命名父分组：主机归属、纯分组和置顶路径一起迁移
        let moved = store.ops_rename_host_group("公司", "集团").unwrap();
        assert_eq!(moved, 1);
        assert_eq!(store.ops_get_host(&host.id).unwrap().unwrap().group, "集团/研发");
        assert_eq!(
            store.ops_host_groups().unwrap(),
            vec!["集团", "集团/研发", "实验室"]
        );
        assert_eq!(store.ops_host_pins().unwrap(), vec!["实验室", "集团"]);
        assert!(store.ops_rename_host_group("集团", "集团/子组").is_err());

        // 单台主机移动
        let moved_host = store.ops_move_host_group(&host.id, " 实验室 ").unwrap();
        assert_eq!(moved_host.group, "实验室");
        // 更新主机时不给 group 就沿用旧分组；显式空串 = 未分组
        let kept = store
            .ops_save_host(
                &OpsHostInput {
                    name: "lab-1".into(),
                    host: "192.0.2.10".into(),
                    username: "root".into(),
                    note: Some("keep group".into()),
                    ..Default::default()
                },
                Some(&host.id),
            )
            .unwrap();
        assert_eq!(kept.group, "实验室");
        let cleared = store
            .ops_save_host(
                &OpsHostInput {
                    name: "lab-1".into(),
                    host: "192.0.2.10".into(),
                    username: "root".into(),
                    group: Some(String::new()),
                    ..Default::default()
                },
                Some(&host.id),
            )
            .unwrap();
        assert_eq!(cleared.group, "");

        // 删除分组：组内主机保留并移回未分组，目录与置顶一起清理
        assert!(store.ops_delete_host_group("").is_err());
        assert_eq!(store.ops_delete_host_group("实验室").unwrap(), 0);
        assert_eq!(store.ops_host_groups().unwrap(), vec!["集团", "集团/研发"]);
        assert_eq!(store.ops_host_pins().unwrap(), vec!["集团"]);

        store.ops_move_host_group(&host.id, "集团/研发").unwrap();
        let moved = store.ops_delete_host_group("集团").unwrap();
        assert_eq!(moved, 1);
        assert_eq!(store.ops_get_host(&host.id).unwrap().unwrap().group, "");
        assert!(store.ops_host_groups().unwrap().is_empty());
        assert!(store.ops_host_pins().unwrap().is_empty());
        assert!(store.ops_move_host_group("missing", "x").is_err());
    }

    #[test]
    fn audit_and_setting_roundtrip() {
        let store = Store::open_in_memory().unwrap();
        store.ops_audit_add("host.create", "lab-1", "192.0.2.10:22", true).unwrap();
        store.ops_audit_add("host.test", "lab-1", "connection refused", false).unwrap();
        let list = store.ops_audit_list(10).unwrap();
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].action, "host.test");
        assert!(!list[0].ok);
        assert!(!store.ops_auto_run_readonly().unwrap());
        store.ops_set_auto_run_readonly(true).unwrap();
        assert!(store.ops_auto_run_readonly().unwrap());
    }

    #[test]
    fn risk_classification_never_trusts_model_read_claim() {
        assert_eq!(classify_risk("read", "df -h"), "read");
        assert_eq!(classify_risk("read", "systemctl status nginx"), "read");
        assert_eq!(classify_risk("read", "journalctl -u nginx -n 50 --no-pager"), "read");
        assert_eq!(classify_risk("read", "ls -la /var/log | tail -20"), "read");
        // 模型说是只读，但命令会写盘/重启服务 → 必须升级
        assert_eq!(classify_risk("read", "systemctl restart nginx"), "change");
        assert_eq!(classify_risk("read", "echo x > /tmp/a"), "change");
        assert_eq!(classify_risk("read", "rm -f /tmp/a.log"), "destructive");
        assert_eq!(classify_risk("change", "curl -X POST http://x"), "change");
        assert_eq!(classify_risk("destructive", "ls"), "destructive");
        assert_eq!(classify_risk("read", "systemctl stop nginx"), "destructive");
        assert_eq!(classify_risk("read", "docker ps"), "read");
        assert_eq!(classify_risk("read", "docker system df 2>&1 | head -10"), "read");
        assert_eq!(classify_risk("read", "docker ps -a -q 2>/dev/null | wc -l"), "read");
        assert_eq!(classify_risk("read", "docker container ls -a | head -30"), "read");
        assert_eq!(classify_risk("read", "docker compose ps"), "read");
        assert_eq!(classify_risk("read", "docker rm web"), "destructive");
        assert_eq!(classify_risk("read", "docker system prune -f"), "destructive");
        // 丢弃输出不改变只读性质，但真正写设备仍然是 destructive
        assert_eq!(classify_risk("read", "cat /etc/hosts >/dev/null"), "read");
        assert_eq!(classify_risk("read", "cat /etc/hosts > /dev/sda"), "destructive");
        assert_eq!(classify_risk("read", "sed -i 's/a/b/' /etc/nginx/nginx.conf"), "change");
    }

    #[test]
    fn plan_json_tolerates_fences_and_reclassifies_risk() {
        let reply = r#"可以先这样：
```json
[
  {"title":"看状态","command":"systemctl status nginx","risk":"read","explain":"检查服务"},
  {"title":"清理旧文件","command":"rm -rf /tmp/old","risk":"read","explain":"模型误标只读"},
  {"title":"","command":"  "}
]
```
以上。"#;
        let steps = parse_plan_json(reply).unwrap();
        assert_eq!(steps.len(), 2);
        assert_eq!(steps[0].risk, "read");
        assert_eq!(steps[1].risk, "destructive");
        assert_eq!(steps[1].title, "清理旧文件");
        // 对象包裹 steps 也认
        let wrapped = r#"{"steps":[{"title":"列出目录","command":"ls /"}]}"#;
        let steps2 = parse_plan_json(wrapped).unwrap();
        assert_eq!(steps2.len(), 1);
        assert_eq!(steps2[0].risk, "read");
        assert!(parse_plan_json("好的，没问题").is_err());
    }

    #[test]
    fn overview_parser_reads_markers() {
        let raw = "@@hostname=web-01\n@@user=root\n@@os=Ubuntu 24.04.1 LTS\n@@kernel=Linux 6.8 x86_64\n@@arch=x86_64\n@@cpu_model=Intel(R) Xeon(R) CPU\n@@uptime=up 3 days\n@@cpu=8\n@@load=0.10 0.20 0.30\n@@mem=8589934592 4294967296 4294967296\n@@swap=2147483648 1073741824\n@@disk=107374182400 53687091200 53687091200 50%\n@@disks=/|107374182400|53687091200|53687091200|50%;/data|214748364800|107374182400|107374182400|50%;\n@@addrs=192.0.2.10 10.0.0.5\n@@procs=186\n@@cpu_pct=37.5\n@@done=1\n";
        let ov = parse_overview(raw);
        assert_eq!(ov.hostname, "web-01");
        assert_eq!(ov.os, "Ubuntu 24.04.1 LTS");
        assert_eq!(ov.arch, "x86_64");
        assert_eq!(ov.cpu_model, "Intel(R) Xeon(R) CPU");
        assert_eq!(ov.cpu_cores, 8);
        assert_eq!(ov.cpu_percent, Some(37.5));
        assert_eq!(ov.process_count, Some(186));
        assert_eq!(ov.mem_total, 8_589_934_592);
        assert_eq!(ov.mem_used, 4_294_967_296);
        assert_eq!(ov.swap_total, 2_147_483_648);
        assert_eq!(ov.swap_used, 1_073_741_824);
        assert_eq!(ov.disk_total, 107_374_182_400);
        assert_eq!(ov.disk_use_pct, "50%");
        assert_eq!(ov.disks.len(), 2);
        assert_eq!(ov.disks[0].mount, "/");
        assert_eq!(ov.disks[1].mount, "/data");
        assert_eq!(ov.disks[1].total, 214_748_364_800);
        assert_eq!(ov.disks[1].use_pct, "50%");
        assert_eq!(ov.addresses, vec!["192.0.2.10", "10.0.0.5"]);
    }

    #[test]
    fn trend_parser_reads_cpu_and_memory() {
        let t = parse_trend("@@cpu_pct=12.5\n@@mem=4294967296 8589934592\n");
        assert!((t.cpu_percent - 12.5).abs() < 0.001);
        assert!((t.mem_percent - 50.0).abs() < 0.001);
        assert_eq!(t.mem_used, 4_294_967_296);
        assert_eq!(t.mem_total, 8_589_934_592);
        let clamped = parse_trend("@@cpu_pct=150\n@@mem=100 0\n");
        assert!((clamped.cpu_percent - 100.0).abs() < 0.001);
        assert_eq!(clamped.mem_percent, 0.0);
    }

    #[test]
    fn terminal_command_wraps_interactive_bash_quietly() {
        let wrapped = shell_wrapped_command("ll", true, None);
        assert!(wrapped.starts_with("sh -lc "));
        assert!(wrapped.contains("bash -ic"));
        assert!(wrapped.contains("exec 2>&1"));
        assert!(wrapped.contains("2>/dev/null"));
        assert!(wrapped.contains("DEVX_CWD"));
        let plain = shell_wrapped_command("ll", false, None);
        assert!(!plain.contains("bash -ic"));
        assert!(plain.contains("{ ll ; } 2>&1"));
        let script = terminal_script("pwd", Some("/home/rick"));
        assert!(script.contains("cd -- '/home/rick' 2>/dev/null || true;"));
        assert!(script.contains("{ pwd ; }"));
        assert!(script.contains("DEVX_CWD"));
        assert!(script.contains("alias ll >/dev/null 2>&1 || alias ll='ls -l'"));
        assert!(TERMINAL_LOOP_SCRIPT.contains("alias ll >/dev/null 2>&1 || alias ll='ls -l'"));
    }

    #[test]
    fn terminal_cwd_marker_is_stripped_from_output() {
        let raw = format!("hello\n{}/home/rick\t/home/rick{}", CWD_MARK_START, CWD_MARK_END);
        let (clean, cwd, home) = split_terminal_cwd(raw);
        assert_eq!(clean, "hello\n");
        assert_eq!(cwd.as_deref(), Some("/home/rick"));
        assert_eq!(home.as_deref(), Some("/home/rick"));
        let (unchanged, none_cwd, none_home) = split_terminal_cwd("plain\n".to_string());
        assert_eq!(unchanged, "plain\n");
        assert!(none_cwd.is_none());
        assert!(none_home.is_none());
        assert_eq!(unescape_shell_token("a\\ b"), "a b");
        assert_eq!(completion_escape_name("a b"), "a\\ b");
    }

    #[test]
    fn terminal_request_line_encodes_command_and_guards_cwd() {
        let line = terminal_request_line("echo 'a b'\necho 你好", Some("/tmp/it's"), "tok123");
        assert!(line.ends_with('\n'));
        assert_eq!(line.matches('\n').count(), 1);
        assert!(line.starts_with("cd -- '/tmp/it'\\''s' 2>/dev/null || true; "));
        let encoded = base64::engine::general_purpose::STANDARD.encode("echo 'a b'\necho 你好".as_bytes());
        assert!(line.contains(&format!("printf %s '{encoded}' | base64 -d")));
        assert!(line.contains("\\036@@DEVX_END@@tok123@@%s\\t%s\\t%s\\037@@\\036"));
        let no_cwd = terminal_request_line("pwd", None, "t2");
        assert!(!no_cwd.contains("cd -- "));
        assert!(no_cwd.starts_with("eval \"$(printf %s '"));
    }

    #[test]
    fn terminal_marker_is_found_in_recent_tail() {
        let marker_start = b"\x1e@@DEVX_END@@tok@@";
        let end = b"\x1f@@\x1e";
        let mut tail = b"hello\n".to_vec();
        tail.extend_from_slice(marker_start);
        tail.extend_from_slice(b"0\t/tmp\t/home/rick");
        let marker_end = tail.len();
        tail.extend_from_slice(end);
        tail.extend_from_slice(b"trailing");
        let (start, stop, payload) = find_terminal_marker(&tail, marker_start, end).unwrap();
        assert_eq!(start, 6);
        assert_eq!(payload, b"0\t/tmp\t/home/rick");
        assert_eq!(stop, marker_end + end.len());
        assert!(find_terminal_marker(b"no marker", marker_start, end).is_none());
        let mut partial = b"data".to_vec();
        partial.extend_from_slice(marker_start);
        partial.extend_from_slice(b"0\t/tmp");
        assert!(find_terminal_marker(&partial, marker_start, end).is_none());
    }

    #[test]
    fn process_parser_skips_bad_lines() {
        let raw = "  102 root 12.5 3.1 102400 ssh.service /usr/sbin/sshd -D\nbad line\n  205 www-data 0.3 1.0 51200 nginx.service nginx: worker process\n  300 root 0.1 0.2 1000 - /usr/local/bin/tool --flag\n";
        let list = parse_ps_processes(raw);
        assert_eq!(list.len(), 3);
        assert_eq!(list[0].pid, 102);
        assert_eq!(list[0].user, "root");
        assert_eq!(list[0].cpu, 12.5);
        assert_eq!(list[0].mem, 3.1);
        assert_eq!(list[0].rss_kb, 102_400);
        assert_eq!(list[0].service, "ssh.service");
        assert_eq!(list[0].command, "/usr/sbin/sshd -D");
        assert_eq!(list[1].pid, 205);
        assert_eq!(list[1].service, "nginx.service");
        assert_eq!(list[1].command, "nginx: worker process");
        assert_eq!(list[2].service, "");
        assert_eq!(list[2].command, "/usr/local/bin/tool --flag");
    }

    #[test]
    fn service_parser_reads_units() {
        let raw = "● nginx.service loaded failed failed A high performance web server\n  ssh.service loaded active running OpenBSD Secure Shell server\n\nnot-a-unit loaded active exited x\n";
        let list = parse_services(raw);
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].unit, "nginx.service");
        assert_eq!(list[0].load, "loaded");
        assert_eq!(list[0].active, "failed");
        assert_eq!(list[0].sub, "failed");
        assert_eq!(list[0].description, "A high performance web server");
        assert_eq!(list[1].unit, "ssh.service");
        assert_eq!(list[1].description, "OpenBSD Secure Shell server");
    }

    #[test]
    fn ss_and_netstat_ports_parse() {
        let ss_raw = "tcp   LISTEN 0      128    0.0.0.0:22      0.0.0.0:*       users:((\"sshd\",pid=88,fd=3))\nudp   UNCONN 0      0      0.0.0.0:68      0.0.0.0:*       users:((\"dhclient\",pid=90,fd=6))\nNetid State Recv-Q Send-Q Local Peer Process\n";
        let ports = parse_ss_ports(ss_raw);
        assert_eq!(ports.len(), 2);
        assert_eq!(ports[0].proto, "tcp");
        assert_eq!(ports[0].state, "LISTEN");
        assert_eq!(ports[0].local, "0.0.0.0:22");
        assert_eq!(ports[0].peer, "0.0.0.0:*");
        assert_eq!(ports[0].process, "sshd (88)");
        assert_eq!(ports[1].proto, "udp");
        assert_eq!(ports[1].local, "0.0.0.0:68");
        assert_eq!(ports[1].process, "dhclient (90)");

        let multi_raw = "tcp LISTEN 0 4096 0.0.0.0:80 0.0.0.0:* users:((\"nginx\",pid=10,fd=6),(\"nginx\",pid=11,fd=6))\n";
        let multi = parse_ss_ports(multi_raw);
        assert_eq!(multi.len(), 1);
        assert_eq!(multi[0].process, "nginx (10), nginx (11)");

        let netstat_raw = "Active Internet connections (only servers)\nProto Recv-Q Send-Q Local Address Foreign Address State PID/Program name\ntcp        0      0 0.0.0.0:22 0.0.0.0:* LISTEN 88/sshd\nudp        0      0 0.0.0.0:68 0.0.0.0:* 90/dhclient\n";
        let ports2 = parse_ss_ports(netstat_raw);
        assert_eq!(ports2.len(), 2);
        assert_eq!(ports2[0].local, "0.0.0.0:22");
        assert_eq!(ports2[0].state, "LISTEN");
        assert_eq!(ports2[0].process, "88/sshd");
        assert_eq!(ports2[1].proto, "udp");
        assert_eq!(ports2[1].local, "0.0.0.0:68");
        assert_eq!(ports2[1].process, "90/dhclient");
    }

    #[test]
    fn ssh_options_persist_and_inherit_on_edit() {
        let store = Store::open_in_memory().unwrap();
        let input = OpsHostInput {
            name: "web-1".into(),
            host: "192.0.2.10".into(),
            username: "root".into(),
            password: Some("secret".into()),
            connect_timeout_secs: Some(5),
            keepalive_secs: Some(0),
            compress: Some(true),
            ..Default::default()
        };
        let host = store.ops_save_host(&input, None).unwrap();
        assert_eq!(host.connect_timeout_secs, 5);
        assert_eq!(host.keepalive_secs, 0);
        assert!(host.compress);

        // 编辑时没带这三个字段 = 沿用旧值；口令留空也沿用
        let patch = OpsHostInput {
            name: "web-1".into(),
            host: "192.0.2.11".into(),
            username: "root".into(),
            ..Default::default()
        };
        let updated = store.ops_save_host(&patch, Some(&host.id)).unwrap();
        assert_eq!(updated.connect_timeout_secs, 5);
        assert_eq!(updated.keepalive_secs, 0);
        assert!(updated.compress);
        assert_eq!(host.host, "192.0.2.10");
        assert_eq!(updated.host, "192.0.2.11");

        let secret = store.ops_get_host_secret(&host.id).unwrap().unwrap();
        assert_eq!(secret.password, "secret");
        assert_eq!(secret.connect_timeout_secs, 5);
        assert_eq!(secret.keepalive_secs, 0);
        assert!(secret.compress);

        // 越界值夹到合法区间
        let clamped = OpsHostInput {
            name: "web-1".into(),
            host: "192.0.2.11".into(),
            username: "root".into(),
            connect_timeout_secs: Some(0),
            keepalive_secs: Some(9999),
            ..Default::default()
        };
        let updated = store.ops_save_host(&clamped, Some(&host.id)).unwrap();
        assert_eq!(updated.connect_timeout_secs, 1);
        assert_eq!(updated.keepalive_secs, 3600);
    }

    #[test]
    fn secret_for_input_test_uses_draft_and_stored_password() {
        let store = Store::open_in_memory().unwrap();
        let saved = store
            .ops_save_host(
                &OpsHostInput {
                    name: "web-1".into(),
                    host: "192.0.2.10".into(),
                    port: Some(2222),
                    username: "root".into(),
                    password: Some("stored".into()),
                    connect_timeout_secs: Some(15),
                    compress: Some(true),
                    ..Default::default()
                },
                None,
            )
            .unwrap();
        // 新草稿：用表单里的口令和选项，不落库
        let draft = store
            .ops_secret_for_input(
                &OpsHostInput {
                    host: "192.0.2.20".into(),
                    username: "ops".into(),
                    password: Some("plain".into()),
                    connect_timeout_secs: Some(7),
                    ..Default::default()
                },
                None,
            )
            .unwrap();
        assert_eq!(draft.host, "192.0.2.20");
        assert_eq!(draft.port, 22);
        assert_eq!(draft.password, "plain");
        assert_eq!(draft.connect_timeout_secs, 7);
        assert!(!draft.compress);

        // 编辑场景：口令留空沿用已存口令，其余选项可覆盖
        let merged = store
            .ops_secret_for_input(
                &OpsHostInput {
                    name: "web-1".into(),
                    host: "192.0.2.10".into(),
                    port: Some(2222),
                    username: "root".into(),
                    keepalive_secs: Some(60),
                    ..Default::default()
                },
                Some(&saved.id),
            )
            .unwrap();
        assert_eq!(merged.password, "stored");
        assert_eq!(merged.connect_timeout_secs, 15);
        assert_eq!(merged.keepalive_secs, 60);
        assert!(merged.compress);

        assert!(store
            .ops_secret_for_input(
                &OpsHostInput {
                    host: "192.0.2.10".into(),
                    username: "root".into(),
                    ..Default::default()
                },
                None,
            )
            .is_err());
    }

    #[test]
    fn jump_host_persists_and_keeps_secrets_on_edit() {
        let store = Store::open_in_memory().unwrap();
        let saved = store
            .ops_save_host(
                &OpsHostInput {
                    name: "via-jump".into(),
                    host: "10.0.0.5".into(),
                    username: "root".into(),
                    password: Some("pw".into()),
                    jump_host: Some("jump.example.com".into()),
                    jump_port: Some(2222),
                    jump_user: Some("ops".into()),
                    jump_auth_type: Some("password".into()),
                    jump_password: Some("jump-pw".into()),
                    ..Default::default()
                },
                None,
            )
            .unwrap();
        assert_eq!(saved.jump_host, "jump.example.com");
        assert_eq!(saved.jump_port, 2222);
        assert_eq!(saved.jump_user, "ops");
        assert_eq!(saved.jump_auth_type, "password");
        assert!(saved.has_jump_password);
        assert!(!saved.has_jump_passphrase);

        let secret = store.ops_get_host_secret(&saved.id).unwrap().unwrap();
        assert_eq!(secret.jump_host, "jump.example.com");
        assert_eq!(secret.jump_port, 2222);
        assert_eq!(secret.jump_user, "ops");
        assert_eq!(secret.jump_password, "jump-pw");

        // 编辑时不传 jumpHost / 口令留空：沿用已存跳板机配置
        let edited = store
            .ops_save_host(
                &OpsHostInput {
                    name: "via-jump".into(),
                    host: "10.0.0.5".into(),
                    username: "root".into(),
                    ..Default::default()
                },
                Some(&saved.id),
            )
            .unwrap();
        assert_eq!(edited.jump_host, "jump.example.com");
        assert_eq!(edited.jump_port, 2222);
        assert!(edited.has_jump_password);

        // 草稿测试连接：未填跳板机口令时沿用已存那份
        let draft = store
            .ops_secret_for_input(
                &OpsHostInput {
                    host: "10.0.0.5".into(),
                    username: "root".into(),
                    password: Some("pw".into()),
                    jump_host: Some("jump.example.com".into()),
                    jump_user: Some("ops".into()),
                    ..Default::default()
                },
                Some(&saved.id),
            )
            .unwrap();
        assert_eq!(draft.jump_password, "jump-pw");

        // 跳板机切私钥：密码被清掉，口令短语加密保存
        assert!(store
            .ops_save_host(
                &OpsHostInput {
                    name: "via-jump".into(),
                    host: "10.0.0.5".into(),
                    username: "root".into(),
                    password: Some("pw".into()),
                    jump_host: Some("jump.example.com".into()),
                    jump_user: Some("ops".into()),
                    jump_auth_type: Some("key".into()),
                    ..Default::default()
                },
                Some(&saved.id),
            )
            .is_err());
        let keyed = store
            .ops_save_host(
                &OpsHostInput {
                    name: "via-jump".into(),
                    host: "10.0.0.5".into(),
                    username: "root".into(),
                    password: Some("pw".into()),
                    jump_host: Some("jump.example.com".into()),
                    jump_user: Some("ops".into()),
                    jump_auth_type: Some("key".into()),
                    jump_key_path: Some("/tmp/id_ed25519".into()),
                    jump_passphrase: Some("kp".into()),
                    ..Default::default()
                },
                Some(&saved.id),
            )
            .unwrap();
        assert_eq!(keyed.jump_auth_type, "key");
        assert_eq!(keyed.jump_key_path, "/tmp/id_ed25519");
        assert!(!keyed.has_jump_password);
        assert!(keyed.has_jump_passphrase);
        let keyed_secret = store.ops_get_host_secret(&keyed.id).unwrap().unwrap();
        assert_eq!(keyed_secret.jump_password, "");
        assert_eq!(keyed_secret.jump_passphrase, "kp");

        // jumpHost 传空串 = 关闭跳板机并清空其字段与凭据
        let disabled = store
            .ops_save_host(
                &OpsHostInput {
                    name: "via-jump".into(),
                    host: "10.0.0.5".into(),
                    username: "root".into(),
                    password: Some("pw".into()),
                    jump_host: Some("".into()),
                    ..Default::default()
                },
                Some(&saved.id),
            )
            .unwrap();
        assert_eq!(disabled.jump_host, "");
        assert_eq!(disabled.jump_port, 22);
        assert_eq!(disabled.jump_user, "");
        assert_eq!(disabled.jump_auth_type, "password");
        assert!(!disabled.has_jump_password);
        assert!(!disabled.has_jump_passphrase);

        assert!(store
            .ops_save_host(
                &OpsHostInput {
                    name: "bad-jump".into(),
                    host: "10.0.0.5".into(),
                    username: "root".into(),
                    password: Some("pw".into()),
                    jump_host: Some("jump.example.com".into()),
                    jump_user: Some("ops".into()),
                    jump_port: Some(0),
                    jump_password: Some("p".into()),
                    ..Default::default()
                },
                None,
            )
            .is_err());
    }

    #[test]
    fn host_env_defaults_persists_and_validates() {
        let store = Store::open_in_memory().unwrap();
        // 新增不传 env：默认 DEV
        let saved = store.ops_save_host(&test_host_input(), None).unwrap();
        assert_eq!(saved.env, "DEV");

        // 保存 TEST，列表与详情都能读回
        let updated = store
            .ops_save_host(
                &OpsHostInput {
                    name: "lab-1".into(),
                    host: "192.0.2.10".into(),
                    username: "root".into(),
                    env: Some("test".into()),
                    ..Default::default()
                },
                Some(&saved.id),
            )
            .unwrap();
        assert_eq!(updated.env, "TEST");
        assert_eq!(store.ops_get_host(&saved.id).unwrap().unwrap().env, "TEST");
        assert_eq!(store.ops_list_hosts().unwrap()[0].env, "TEST");

        // 编辑不传 env：沿用旧值，不被重置
        let kept = store
            .ops_save_host(
                &OpsHostInput {
                    name: "lab-1".into(),
                    host: "192.0.2.10".into(),
                    username: "root".into(),
                    note: Some("n".into()),
                    ..Default::default()
                },
                Some(&saved.id),
            )
            .unwrap();
        assert_eq!(kept.env, "TEST");

        // 非法环境值拒绝
        assert!(store
            .ops_save_host(
                &OpsHostInput {
                    name: "lab-1".into(),
                    host: "192.0.2.10".into(),
                    username: "root".into(),
                    env: Some("BOGUS".into()),
                    ..Default::default()
                },
                Some(&saved.id),
            )
            .is_err());
    }

    #[test]
    fn set_rdp_options_only_touches_rdp_preset() {
        let store = Store::open_in_memory().unwrap();
        let saved = store.ops_save_host(&test_host_input(), None).unwrap();
        let preset = serde_json::json!({"fullScreen": false, "width": 1280, "height": 720, "smartSizing": true});
        let updated = store.ops_set_rdp_options(&saved.id, &preset).unwrap();
        assert_eq!(updated.name, saved.name);
        assert_eq!(updated.host, saved.host);
        assert_eq!(updated.username, saved.username);
        assert_eq!(updated.rdp_options, preset);
        // 口令与其余连接信息保持不变
        let secret = store.ops_get_host_secret(&saved.id).unwrap().unwrap();
        assert_eq!(secret.password, "s3cret");
        assert_eq!(secret.host, saved.host);
        // 只带 RDP 设置也能再次保存
        let again = store
            .ops_set_rdp_options(&saved.id, &serde_json::json!({"experience": "quality"}))
            .unwrap();
        assert_eq!(again.rdp_options["experience"], "quality");
        assert_eq!(
            store.ops_get_host(&saved.id).unwrap().unwrap().rdp_options["experience"],
            "quality"
        );
        // 非对象拒绝；不存在的主机报错
        assert!(store.ops_set_rdp_options(&saved.id, &serde_json::json!([1, 2])).is_err());
        assert!(store.ops_set_rdp_options("missing", &serde_json::json!({})).is_err());
    }

    #[test]
    fn windows_commands_use_encoded_powershell_and_merge_error_stream() {
        assert!(is_windows_os("Windows"));
        assert!(is_windows_os(" windows "));
        assert!(!is_windows_os("linux"));
        assert_eq!(test_probe_command("linux"), "printf 'devx-ok\\n'");
        assert_eq!(test_probe_command("windows"), "Write-Output 'devx-ok'");

        let wrapped = windows_exec_script("Get-Service | Select-Object -First 3");
        assert!(wrapped.contains("*>&1"));
        assert!(wrapped.contains("Get-Service | Select-Object -First 3"));
        assert!(wrapped.contains("ErrorRecord"));
        assert!(wrapped.contains("exit $LASTEXITCODE"));

        let cmd = powershell_command("Write-Output '中文'");
        assert!(cmd.starts_with("powershell -NoProfile -NonInteractive -ExecutionPolicy Bypass -EncodedCommand "));
        let encoded = cmd.split_whitespace().last().unwrap();
        let bytes = base64::engine::general_purpose::STANDARD.decode(encoded).unwrap();
        let units: Vec<u16> = bytes
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        let decoded = String::from_utf16(&units).unwrap();
        assert!(decoded.contains("[Console]::OutputEncoding=[Text.Encoding]::UTF8"));
        assert!(decoded.contains("Write-Output '中文'"));
        // 单引号转义防止服务名注入 PowerShell
        assert_eq!(ps_quote("a'b"), "'a''b'");
    }

    #[test]
    fn windows_parsers_read_services_ports_and_processes() {
        let svc_raw = "Spooler|loaded|active|Running|Print Spooler\nwuauserv|loaded|inactive|Stopped|Windows Update\r\n";
        let svcs = parse_windows_services(svc_raw);
        assert_eq!(svcs.len(), 2);
        assert_eq!(svcs[0].unit, "Spooler");
        assert_eq!(svcs[0].active, "active");
        assert_eq!(svcs[0].sub, "Running");
        assert_eq!(svcs[0].description, "Print Spooler");
        assert_eq!(svcs[1].active, "inactive");

        let port_raw = "tcp|LISTEN|0.0.0.0:3389|0.0.0.0:0|TermService\ntcp|ESTABLISHED|[::1]:445|[::1]:5000|System\nudp|UNCONN|[::]:5353|*:*|\n";
        let ports = parse_windows_ports(port_raw);
        assert_eq!(ports.len(), 3);
        assert_eq!(ports[0].proto, "tcp");
        assert_eq!(ports[0].state, "LISTEN");
        assert_eq!(ports[0].local, "0.0.0.0:3389");
        assert_eq!(ports[0].process, "TermService");
        assert_eq!(ports[1].local, "[::1]:445");
        assert_eq!(ports[2].proto, "udp");
        assert_eq!(ports[2].state, "UNCONN");
        assert!(ports[2].process.is_empty());

        let proc_raw = "4 SYSTEM 0.0 0.1 2048 - Registry\n1200 DOMAIN\\alice 12.5 3.2 102400 WSearch powershell.exe -NoProfile";
        let procs = parse_ps_processes(proc_raw);
        assert_eq!(procs.len(), 2);
        assert_eq!(procs[0].service, "");
        assert_eq!(procs[1].user, "DOMAIN\\alice");
        assert_eq!(procs[1].cpu, 12.5);
        assert_eq!(procs[1].rss_kb, 102_400);
        assert_eq!(procs[1].service, "WSearch");
        assert_eq!(procs[1].command, "powershell.exe -NoProfile");
    }

    #[test]
    fn risk_classification_covers_powershell_commands() {
        assert_eq!(classify_risk("read", "Get-Service | Where-Object { $_.Status -eq 'Running' }"), "read");
        assert_eq!(classify_risk("read", "Get-Process | Sort-Object CPU -Descending | Select-Object -First 5"), "read");
        assert_eq!(classify_risk("read", "Get-Content C:\\Windows\\win.ini"), "read");
        assert_eq!(classify_risk("read", "sc.exe query wuauserv"), "read");
        assert_eq!(classify_risk("read", "Stop-Service -Name Spooler"), "destructive");
        assert_eq!(classify_risk("read", "Remove-Item -Recurse C:\\Temp\\a"), "destructive");
        assert_eq!(classify_risk("read", "Restart-Computer -Force"), "destructive");
        assert_eq!(classify_risk("read", "Stop-Process -Id 1234 -Force"), "destructive");
        assert_eq!(classify_risk("read", "New-Item -ItemType File -Path C:\\Temp\\a.txt"), "change");
        assert_eq!(classify_risk("read", "Set-Content -Path C:\\Temp\\a.txt -Value 1"), "change");
    }

    #[test]
    fn remote_paths_normalize_and_compute_parent() {
        assert_eq!(normalize_remote_path(""), "");
        assert_eq!(normalize_remote_path("."), ".");
        assert_eq!(normalize_remote_path("/"), "/");
        assert_eq!(normalize_remote_path("/var//log/./nginx/"), "/var/log/nginx");
        assert_eq!(normalize_remote_path("/var/log/../tmp"), "/var/tmp");
        assert_eq!(normalize_remote_path("C:\\Users\\admin"), "/C:/Users/admin");
        assert_eq!(normalize_remote_path("/C:/Users/admin/"), "/C:/Users/admin");

        assert_eq!(parent_remote_path("/"), None);
        assert_eq!(parent_remote_path("/var"), Some("/".to_string()));
        assert_eq!(parent_remote_path("/var/log"), Some("/var".to_string()));
        assert_eq!(parent_remote_path("/C:"), None);
        assert_eq!(parent_remote_path("C:"), None);
        assert_eq!(parent_remote_path("/C:/Users"), Some("/C:".to_string()));
        assert_eq!(parent_remote_path("/C:/Users/admin"), Some("/C:/Users".to_string()));
    }

    #[test]
    fn proxy_type_persists_switches_and_does_not_mix_secrets() {
        let store = Store::open_in_memory().unwrap();
        let base = |proxy_type: &str, extra: OpsHostInput| OpsHostInput {
            name: "proxy-host".into(),
            host: "10.0.0.8".into(),
            port: Some(3389),
            username: "Administrator".into(),
            os: Some("windows".into()),
            password: Some("winpwd".into()),
            proxy_type: Some(proxy_type.into()),
            ..extra
        };
        // 新建 SOCKS5：端口缺省 1080，无认证也允许
        let socks = store
            .ops_save_host(
                &base(
                    "socks5",
                    OpsHostInput {
                        jump_host: Some("proxy.lab".into()),
                        ..Default::default()
                    },
                ),
                None,
            )
            .unwrap();
        assert_eq!(socks.proxy_type, "socks5");
        assert_eq!(socks.jump_port, 1080);
        assert!(socks.has_jump_password == false);
        let sec = store.ops_get_host_secret(&socks.id).unwrap().unwrap();
        assert_eq!(sec.proxy_type, "socks5");
        assert_eq!(sec.jump_host, "proxy.lab");
        assert_eq!(sec.jump_port, 1080);

        // 同类型编辑留空口令 = 沿用旧代理密码
        let socks_auth = store
            .ops_save_host(
                &base(
                    "socks5",
                    OpsHostInput {
                        jump_host: Some("proxy.lab".into()),
                        jump_port: Some(1081),
                        jump_user: Some("pu".into()),
                        jump_password: Some("pp".into()),
                        ..Default::default()
                    },
                ),
                Some(&socks.id),
            )
            .unwrap();
        assert_eq!(socks_auth.jump_port, 1081);
        assert!(socks_auth.has_jump_password);
        let kept = store
            .ops_save_host(
                &base(
                    "socks5",
                    OpsHostInput {
                        jump_host: Some("proxy.lab".into()),
                        ..Default::default()
                    },
                ),
                Some(&socks.id),
            )
            .unwrap();
        assert_eq!(kept.jump_port, 1081);
        let sec = store.ops_get_host_secret(&socks.id).unwrap().unwrap();
        assert_eq!(sec.jump_password, "pp");

        // 切到 HTTP：端口默认 8080，不能把 SOCKS5 的密码当 HTTP 密码沿用
        let http = store
            .ops_save_host(
                &base(
                    "http",
                    OpsHostInput {
                        jump_host: Some("proxy.lab".into()),
                        ..Default::default()
                    },
                ),
                Some(&socks.id),
            )
            .unwrap();
        assert_eq!(http.proxy_type, "http");
        assert_eq!(http.jump_port, 8080);
        assert!(!http.has_jump_password);
        let sec = store.ops_get_host_secret(&socks.id).unwrap().unwrap();
        assert_eq!(sec.jump_password, "");

        // 关闭代理：清空代理字段与凭据
        let off = store
            .ops_save_host(
                &base(
                    "none",
                    OpsHostInput {
                        jump_port: Some(9999),
                        ..Default::default()
                    },
                ),
                Some(&socks.id),
            )
            .unwrap();
        assert_eq!(off.proxy_type, "none");
        assert_eq!(off.jump_host, "");
        assert_eq!(off.jump_port, 22);
        assert!(!off.has_jump_password);

        // 旧式输入（不传 proxyType，只给 jumpHost）仍按 SSH 代理处理
        let legacy = store
            .ops_save_host(
                &OpsHostInput {
                    name: "legacy-jump".into(),
                    host: "10.0.0.9".into(),
                    username: "root".into(),
                    password: Some("pw".into()),
                    jump_host: Some("jump.lab".into()),
                    jump_user: Some("ops".into()),
                    jump_password: Some("jp".into()),
                    ..Default::default()
                },
                None,
            )
            .unwrap();
        assert_eq!(legacy.proxy_type, "ssh");
        assert_eq!(legacy.jump_port, 22);
        assert!(legacy.has_jump_password);
        let sec = store.ops_get_host_secret(&legacy.id).unwrap().unwrap();
        assert_eq!(sec.proxy_type, "ssh");
        assert_eq!(sec.jump_password, "jp");
    }
}
