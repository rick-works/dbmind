//! `/api/backup/*` —— 备份 / 还原（21 个端点）。
//!
//! ## 两条执行路线
//!
//!上游的备份/还原刻意做了「**优先本机命令行工具，装不上就回退内置引擎**」：
//!
//! | 引擎 | 做法 | 好处 / 代价 |
//! |---|---|---|
//! | `cli` | 调 `mysqldump` / `pg_dump` / `sqlcmd` / `sqlite3` | 与原生工具结果一致（含二进制备份），但要求本机装了客户端 |
//! | `builtin` | 内核读元数据 + 读数据，自己拼 SQL 转储 | 零依赖、任何平台都能用，但只覆盖表/视图，且是文本导出 |
//! | `auto` | 有工具走 `cli`，没有就问你一句，再没有就用 `builtin` | 界面上那三选（自动安装 / 我已装好 / 跳过）就是为它准备的 |
//!
//! 所以这一层真正的难点不是「跑命令」，而是**任务中途要能停下来等人做决定**：
//! 没有这个等待机制，界面上那三个按钮就只是三个没人等的按钮
//! （见 `tasks::Task::await_install_decision`）。
//!
//! ## 三个决定
//!
//! 1. **口令绝不进命令行参数**（走 `MYSQL_PWD` / `PGPASSWORD` 环境变量）。
//!    命令行参数在多数系统上对所有本机进程可见（`ps`、任务管理器），
//!    把口令写进去等于把它贴在了公告板上。
//! 2. **等待有超时**，超时按「跳过」处理：没人理的弹窗不该把任务永久挂住。
//! 3. **内置引擎的边界要写清楚**：表（结构 + 数据）、视图、函数 / 存储过程 / 触发器 / 事件
//!    （定义来自 `object_source`，方言拿不到的会**逐类**写进日志）——
//!    每一类导出了多少、缺了什么，都要出现在任务的日志与结果说明里，
//!    绝不能让用户以为「备份完整」。

use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::{Path as FsPath, PathBuf};
use std::process::Command;

use axum::extract::{Multipart, Path, RawQuery, State};
use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use dbmind_core::{ArgStyle, CellValue, ConnectionKind, TableKind};
use serde::Deserialize;
use serde_json::{json, Map, Value};

use crate::api::dialect::{Dialect, Meta};
use crate::api::error::{XError, XResult};
use crate::api::export::{ddl_of, sql_literal};
use crate::api::meta::pick_ddl;
use crate::api::meta::{rows_of, run_sql_in, run_sql_in_background};
use crate::api::tasks::{self, Artifact, Task};
use crate::api::{blocking, require_record, Params};
use crate::AppState;

/// 等用户做决定最多多久（超时按「跳过」处理）。
const INSTALL_WAIT: std::time::Duration = std::time::Duration::from_secs(300);
/// 命令行工具目录的环境变量（允许用户把工具装到非 PATH 目录里）。
const TOOL_DIR_ENVS: &[&str] = &["DBMIND_TOOL_DIR"];

// ------------------------------------------------------------------ 命令行引擎表

/// 命令行备份/还原规格：来自 `plugins/connection-types/*.yaml` 的 `backup:` 段，
/// 由 `dbmind-core/build.rs` 生成；同族品牌按 `dialect` 自动继承族代表那一段。
///
/// 这里留一层别名只是为了让下面几个函数（`cli_command` / `install_command` /
/// `install_guidance`）不用关心来源 —— 字段与原来自带的结构完全一致。
type CliSpec = dbmind_core::BackupCli;

fn cli_spec(kind: ConnectionKind) -> Option<CliSpec> {
    // 没有 `backup:` 段的类型（H2 / Derby / DB2 / ClickHouse …）如实返回 None：
    // 它们的正路是内置引擎，界面显示「请改用内置引擎」——
    // 原先这张表手写在 Rust 里，漏一个类型的表现就是这句话，界面上看不出是漏配。
    kind.backup_cli()
}


/// 在 PATH（以及 `DBMIND_TOOL_DIR`）里找一个可执行文件。
fn find_tool(names: &[&str]) -> Option<PathBuf> {
    let mut dirs: Vec<PathBuf> = Vec::new();
    for key in TOOL_DIR_ENVS {
        if let Some(value) = std::env::var_os(key) {
            dirs.extend(std::env::split_paths(&value));
        }
    }
    if let Some(path) = std::env::var_os("PATH") {
        dirs.extend(std::env::split_paths(&path));
    }
    // Windows 的可执行文件要带后缀才认（PATHEXT 就是干这个的）
    let suffixes: Vec<String> = if cfg!(windows) {
        std::env::var("PATHEXT")
            .unwrap_or_else(|_| ".COM;.EXE;.BAT;.CMD".to_string())
            .split(';')
            .map(|item| item.trim().to_ascii_lowercase())
            .filter(|item| !item.is_empty())
            .collect()
    } else {
        vec![String::new()]
    };
    for dir in dirs {
        for name in names {
            for suffix in &suffixes {
                let candidate = dir.join(format!("{name}{suffix}"));
                if candidate.is_file() {
                    return Some(candidate);
                }
            }
        }
    }
    None
}

/// 本机能不能自动安装（以及用什么命令装）。
///
/// Windows 一律返回 None：没有「一处命令装遍所有包管理器」的共识，
/// 与其猜一个（winget? choco? scoop?）不如老实告诉用户手动装。
fn install_command(spec: CliSpec, restore: bool) -> Option<String> {
    let tool = if restore { spec.restore_tool } else { spec.tool };
    if cfg!(windows) {
        return None;
    }
    if cfg!(target_os = "macos") {
        if find_tool(&["brew"]).is_some() {
            return Some(format!("brew install {}", spec.package));
        }
        return None;
    }
    for (manager, flag) in [
        ("apt-get", "install -y"),
        ("dnf", "install -y"),
        ("yum", "install -y"),
    ] {
        if find_tool(&[manager]).is_some() {
            return Some(format!("sudo -n {manager} {flag} {}", spec.package));
        }
    }
    let _ = tool;
    None
}

/// 「没有可自动安装」时给出的可操作说明。
fn install_guidance(spec: CliSpec, tool: &str) -> String {
    if cfg!(windows) {
        format!(
            "当前系统为 Windows，命令行工具的安装方式因来源而异，无法替你决定，故不自动执行安装命令。\n\
             请手动安装 {tool}（例如 `winget install {package}`，或从官网下载客户端），\n\
             装好后点「我已手动装好，重新检测」；也可以点「跳过」用内置引擎完成本次操作。",
            package = spec.package
        )
    } else if cfg!(target_os = "macos") {
        format!(
            "本机为 macOS，但未检测到 Homebrew，无法自动安装 {tool}。\n\
             请先安装 Homebrew，或手动安装 {tool} 后点「我已手动装好，重新检测」；\
             也可以点「跳过」用内置引擎完成本次操作。"
        )
    } else {
        format!(
            "本机为 Linux 但未检测到 apt/dnf/yum 包管理器，无法自动安装 {tool}。\n\
             请手动安装 {tool} 后点「我已手动装好，重新检测」；\
             也可以点「跳过」用内置引擎完成本次操作。"
        )
    }
}

// ------------------------------------------------------------------ 请求

#[derive(Deserialize, Default, Clone)]
#[serde(rename_all = "camelCase")]
pub struct BackupRequest {
    #[serde(default)]
    connection_id: String,
    #[serde(default)]
    database: Option<String>,
    #[serde(default)]
    target_dir: Option<String>,
    #[serde(default)]
    engine: Option<String>,
    #[serde(default)]
    cli: Option<CliTarget>,
    #[serde(default)]
    tables: Vec<String>,
    #[serde(default)]
    views: Vec<String>,
    #[serde(default)]
    functions: Vec<String>,
    #[serde(default)]
    procedures: Vec<String>,
    #[serde(default)]
    triggers: Vec<String>,
    #[serde(default)]
    events: Vec<String>,
    #[serde(default)]
    options: Option<BackupOptions>,
}

#[derive(Deserialize, Default, Clone)]
#[serde(rename_all = "camelCase")]
struct CliTarget {
    #[serde(default)]
    host: Option<String>,
    #[serde(default)]
    port: Option<u16>,
    #[serde(default)]
    username: Option<String>,
    #[serde(default)]
    password: Option<String>,
}

#[derive(Deserialize, Default, Clone)]
#[serde(rename_all = "camelCase")]
struct BackupOptions {
    #[serde(default = "yes")]
    include_drop: bool,
    #[serde(default = "yes")]
    include_data: bool,
    #[serde(default = "yes")]
    include_views: bool,
    #[serde(default)]
    include_procedures: bool,
    #[serde(default)]
    include_triggers: bool,
    #[serde(default)]
    include_events: bool,
    #[serde(default)]
    batch_size: Option<u64>,
}

fn yes() -> bool {
    true
}

#[derive(Deserialize, Default, Clone)]
#[serde(rename_all = "camelCase")]
pub struct RestoreRequest {
    #[serde(default)]
    connection_id: String,
    #[serde(default)]
    database: Option<String>,
    #[serde(default)]
    file_path: Option<String>,
    #[serde(default)]
    engine: Option<String>,
    #[serde(default)]
    cli: Option<CliTarget>,
}

// ------------------------------------------------------------------ 任务视图

/// 任务快照 →上游的备份/还原视图。
fn task_view(task: &Task, restore: bool) -> Value {
    let done = task.done();
    let total = task.snapshot()["total"].as_i64().unwrap_or(0);
    let progress = if total > 0 {
        ((done as f64 / total as f64) * 100.0).round().min(100.0) as i64
    } else {
        0
    };
    let snapshot = task.snapshot();
    let status = snapshot["status"].clone();
    let message = snapshot["message"].clone();
    let mut view = Map::new();
    view.insert("taskId".to_string(), snapshot["taskId"].clone());
    view.insert("status".to_string(), status.clone());
    view.insert("progress".to_string(), json!(progress));
    view.insert("message".to_string(), message.clone());
    view.insert(
        "error".to_string(),
        if status == json!("error") {
            message
        } else {
            Value::Null
        },
    );
    let artifact = task.artifact();
    view.insert(
        "fileName".to_string(),
        artifact
            .as_ref()
            .map(|artifact| json!(artifact.filename))
            .unwrap_or(Value::Null),
    );
    if let Some(result) = task.result() {
        view.insert(
            "resultDetail".to_string(),
            result.get("detail").cloned().unwrap_or(Value::Null),
        );
        view.insert("result".to_string(), result);
    }
    view.insert(
        "install".to_string(),
        task.install_prompt().unwrap_or(Value::Null),
    );
    // **过程日志**必须下发：没有它，界面上的日志框只剩「开始任务 / 备份完成 / 汇总」三两行，
    // 每张表导了多少行、视图与例程有没有在内，全都无从对账（实机撞到过）。
    view.insert("logs".to_string(), json!(task.logs()));
    view.insert("logsSeq".to_string(), json!(task.logs_seq()));
    // **耗时与墙钟**：任务中心（顶栏时钟图标）要显示开始/结束/耗时，字段口径与
    // `tasks::Task::snapshot` 完全一致（elapsedMs 终态冻结、起止是后端的权威墙钟）。
    // 不补这三个字段的话，备份/还原在任务中心里开始时间空、耗时恒为「—」。
    for key in ["elapsedMs", "startedAtWall", "finishedAtWall"] {
        view.insert(key.to_string(), snapshot[key].clone());
    }
    if restore {
        view.insert("mode".to_string(), json!("restore"));
    }
    Value::Object(view)
}

// ------------------------------------------------------------------ 文件系统类端点

/// `GET /api/backup/default-dir` —— 默认备份目录。
pub async fn default_dir() -> XResult<Json<Value>> {
    let dir = default_backup_dir()?;
    Ok(Json(json!({ "dir": dir.display().to_string() })))
}

fn default_backup_dir() -> XResult<PathBuf> {
    let dir = dbmind_core::paths::home_dir().join("backups");
    dbmind_core::paths::ensure_dir(&dir)?;
    Ok(dir)
}

/// `POST /api/backup/check-dir` —— 目录可用性校验。
pub async fn check_dir(Json(body): Json<Value>) -> XResult<Json<Value>> {
    let raw = body
        .get("dir")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_string();
    if raw.is_empty() {
        return Ok(Json(json!({
            "dir": raw,
            "exists": false,
            "writable": false,
            "message": "请填写备份目录",
        })));
    }
    let dir = PathBuf::from(&raw);
    let exists = dir.is_dir();
    // 「能不能写」要真的写一下才知道：只判断目录存在，会在只读目录/无权限目录上放行
    let writable = if exists {
        let probe = dir.join(format!(".dbmind-write-test-{}", tasks::stamp()));
        std::fs::write(&probe, b"ok").is_ok() && std::fs::remove_file(&probe).is_ok()
    } else {
        dbmind_core::paths::ensure_dir(&dir).is_ok()
    };
    let message = if !exists {
        if writable {
            "目录不存在，将自动创建".to_string()
        } else {
            "目录不存在，且无法创建（父目录不可写？）".to_string()
        }
    } else if writable {
        "目录可用".to_string()
    } else {
        "目录存在但没有写权限".to_string()
    };
    Ok(Json(json!({
        "dir": raw,
        "exists": exists,
        "writable": writable,
        "message": message,
    })))
}

/// `GET /api/backup/browse-dirs` / `browse-files` —— 目录浏览。
///
/// 返回形状由界面定：`path` / `parent` / `dirs[]` / `files[]` / `exists` / `home`。
/// `path` 为空 = 磁盘根列表（Windows 的「此电脑」），此时 `parent` 也为空 ——
/// 界面据此显示「.. 返回上级」是否可用。
pub async fn browse_dirs(RawQuery(raw): RawQuery) -> XResult<Json<Value>> {
    browse(raw, false).await
}

pub async fn browse_files(RawQuery(raw): RawQuery) -> XResult<Json<Value>> {
    browse(raw, true).await
}

async fn browse(raw: Option<String>, file_mode: bool) -> XResult<Json<Value>> {
    let params = Params::parse(raw.as_deref());
    let path = params.get("path").unwrap_or_default();
    let home = std::env::var("USERPROFILE")
        .ok()
        .filter(|value| !value.trim().is_empty())
        .or_else(|| {
            std::env::var("HOME")
                .ok()
                .filter(|value| !value.trim().is_empty())
        })
        .unwrap_or_default();

    if path.trim().is_empty() {
        // 磁盘根列表（Windows 的「此电脑」；类 Unix 就是 /）
        let dirs = if cfg!(windows) {
            (b'A'..=b'Z')
                .map(|letter| format!("{}:\\", letter as char))
                .filter(|root| PathBuf::from(root).is_dir())
                .collect::<Vec<_>>()
        } else {
            vec!["/".to_string()]
        };
        return Ok(Json(json!({
            "path": "",
            "parent": Value::Null,
            "dirs": dirs,
            "files": [],
            "exists": true,
            "home": home,
        })));
    }

    let dir = PathBuf::from(path.trim());
    if !dir.is_dir() {
        return Ok(Json(json!({
            "path": path,
            "parent": Value::Null,
            "dirs": [],
            "files": [],
            "exists": false,
            "home": home,
        })));
    }
    let mut dirs: Vec<String> = Vec::new();
    let mut files: Vec<String> = Vec::new();
    if let Ok(entries) = std::fs::read_dir(&dir) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            // 只跳过字面上的 "." 与 ".." —— 它们本来也不会被 read_dir 返回。
            // 这里**不能**按"点开头"过滤：那会连真实存在的目录一起吞掉，
            // 例如 `.dbmind`（本项目的数据目录，用户选库文件时正需要它）、
            // `.ssh`、`.config`、`.vscode` …（实测就是它们全都列不出来）。
            if name == "." || name == ".." {
                continue;
            }
            match entry.file_type() {
                Ok(kind) if kind.is_dir() => dirs.push(name),
                Ok(_) => {
                    if file_mode {
                        files.push(name);
                    }
                }
                Err(_) => {}
            }
        }
    }
    dirs.sort_by_key(|name| name.to_ascii_lowercase());
    files.sort_by_key(|name| name.to_ascii_lowercase());
    files.truncate(2000);

    // parent：盘符根（D:\）没有上级 —— 界面此时把「返回上级」当成「回到磁盘列表」
    let parent = dir.parent().map(|parent| {
        if parent.as_os_str().is_empty() {
            String::new()
        } else {
            parent.display().to_string()
        }
    });

    Ok(Json(json!({
        "path": dir.display().to_string(),
        "parent": parent,
        "dirs": dirs,
        "files": files,
        "exists": true,
        "home": home,
    })))
}

// ------------------------------------------------------------------ CLI 能力

/// `GET /api/backup/cli-guide` —— 命令行能力与命令参考。
pub async fn cli_guide(State(state): State<AppState>, RawQuery(raw): RawQuery) -> XResult<Json<Value>> {
    let conn = Params::parse(raw.as_deref())
        .get("connectionId")
        .ok_or_else(|| XError::bad_request("缺少 connectionId 参数"))?;
    let record = require_record(&state, &conn).await?;
    let kind = record.kind();
    let type_code = kind.key().to_ascii_uppercase();
    let base = json!({
        "connectionType": type_code,
        "connectionLabel": kind.key(),
        "connectionId": record.id,
        "host": record.config.host.clone().unwrap_or_default(),
        "port": record.config.port,
        "username": record.config.username.clone().unwrap_or_default(),
        "sqliteFile": record.config.file_path.clone().unwrap_or_default(),
        "database": record.config.database.clone().unwrap_or_default(),
        // 走 SSH 隧道时要如实告诉界面：命令行工具（mysqldump / pg_dump …）连的是记录里的
        // **真实**数据库地址，不会经过内核的隧道层 —— 派它去跑只会得到一句「连不上」。
        // 界面文案正是据此建议改用「内置引擎」（那条路会经过隧道）。
        "isSsh": dbmind_core::tunnel::tunnel_key(&record.config).is_some(),
    });
    let Some(spec) = cli_spec(kind) else {
        let mut view = base;
        view["cliSupported"] = json!(false);
        view["toolDisplay"] = Value::Null;
        view["dumpHint"] = Value::Null;
        view["restoreHint"] = Value::Null;
        view["note"] = json!(format!(
            "当前类型（{type_code}）没有可直接调用的本机命令行引擎，请使用「内置引擎」或「自动」。"
        ));
        return Ok(Json(view));
    };
    let mut view = base;
    view["cliSupported"] = json!(true);
    view["toolDisplay"] = json!(spec.tool);
    view["engineDisplay"] = json!(spec.engine);
    view["dumpHint"] = json!(spec.dump_hint);
    view["restoreHint"] = json!(spec.restore_hint);
    view["note"] = json!(format!(
        "将调用本机 {} 执行，复用已保存的连接信息；口令通过环境变量注入，不出现在命令里。",
        spec.tool
    ));
    Ok(Json(view))
}

/// `GET /api/backup/cli-tool-status` —— 工具是否可用（向导第 2 步的预检）。
pub async fn cli_tool_status(State(state): State<AppState>, RawQuery(raw): RawQuery) -> XResult<Json<Value>> {
    let params = Params::parse(raw.as_deref());
    let conn = params
        .get("connectionId")
        .ok_or_else(|| XError::bad_request("缺少 connectionId 参数"))?;
    let restore = params.get("mode").as_deref() == Some("restore");
    let record = require_record(&state, &conn).await?;
    let kind = record.kind();
    let Some(spec) = cli_spec(kind) else {
        return Ok(Json(json!({
            "cliSupported": false,
            "connectionLabel": kind.key(),
            "engineDisplay": Value::Null,
            "tool": Value::Null,
            "toolNames": [],
            "present": false,
            "canAutoInstall": false,
            "installCommand": Value::Null,
            "message": format!(
                "当前类型（{}）没有可直接调用的本机命令行引擎，请使用「内置引擎」或「自动」。",
                kind.key().to_ascii_uppercase()
            ),
        })));
    };
    let tool = if restore { spec.restore_tool } else { spec.tool };
    let mut names: Vec<&str> = vec![tool];
    if !restore {
        names.extend_from_slice(spec.aliases);
    }
    let found = find_tool(&names);
    let command = install_command(spec, restore);
    let message = if found.is_some() {
        format!("已检测到 {tool}")
    } else {
        let mut text = format!(
            "当前「{}」操作优先使用命令行工具 {tool}（{} 官方客户端），以获得与原生工具一致的结果，\
             但本机未检测到该工具。",
            if restore { "还原" } else { "备份" },
            spec.engine
        );
        text.push('\n');
        text.push_str(&install_guidance(spec, tool));
        text
    };
    Ok(Json(json!({
        "cliSupported": true,
        "connectionLabel": kind.key(),
        "engineDisplay": spec.engine,
        "tool": tool,
        "toolNames": names,
        "present": found.is_some(),
        "toolPath": found.map(|path| path.display().to_string()),
        "canAutoInstall": command.is_some(),
        "installCommand": command,
        "message": message,
    })))
}

/// `POST /api/backup/cli-tool-install` —— 自动安装（尽力而为）。
pub async fn cli_tool_install(
    State(state): State<AppState>,
    RawQuery(raw): RawQuery,
) -> XResult<Json<Value>> {
    let params = Params::parse(raw.as_deref());
    let conn = params
        .get("connectionId")
        .ok_or_else(|| XError::bad_request("缺少 connectionId 参数"))?;
    let restore = params.get("mode").as_deref() == Some("restore");
    let record = require_record(&state, &conn).await?;
    let kind = record.kind();
    let Some(spec) = cli_spec(kind) else {
        return Err(XError::bad_request(format!(
            "当前类型（{}）没有命令行引擎，无需安装",
            kind.key().to_ascii_uppercase()
        )));
    };
    let tool = if restore { spec.restore_tool } else { spec.tool };
    let Some(command) = install_command(spec, restore) else {
        return Ok(Json(json!({
            "success": false,
            "present": false,
            "tool": tool,
            "detail": install_guidance(spec, tool),
        })));
    };
    let output = run_shell(&command)?;
    let names: Vec<&str> = vec![tool];
    let present = find_tool(&names).is_some();
    Ok(Json(json!({
        "success": present || output.0 == 0,
        "present": present,
        "tool": tool,
        "installCommand": command,
        "detail": format!("执行 `{command}`（退出码 {}）\n{}", output.0, output.1),
    })))
}

/// 跑一条 shell 命令，返回 (退出码, 输出)。
fn run_shell(command: &str) -> XResult<(i32, String)> {
    if cfg!(windows) {
        return Err(XError::bad_request(
            "Windows 上不自动执行安装命令：安装方式因来源而异，请手动安装后重试",
        ));
    }
    let output = Command::new("sh")
        .arg("-c")
        .arg(command)
        .output()
        .map_err(|err| XError::internal(format!("执行安装命令失败：{err}")))?;
    let mut text = String::from_utf8_lossy(&output.stdout).to_string();
    text.push_str(&String::from_utf8_lossy(&output.stderr));
    Ok((output.status.code().unwrap_or(-1), text.trim().to_string()))
}

// ------------------------------------------------------------------ 备份

/// `POST /api/backup/start` —— 备份（异步任务）。
pub async fn start(State(state): State<AppState>, Json(body): Json<BackupRequest>) -> XResult<Json<Value>> {
    if body.connection_id.trim().is_empty() {
        return Err(XError::bad_request("缺少 connectionId 参数"));
    }
    let record = require_record(&state, &body.connection_id).await?;
    let kind = record.kind();
    let database = body
        .database
        .clone()
        .filter(|value| !value.trim().is_empty())
        .or_else(|| record.config.database.clone())
        .unwrap_or_default();
    if database.trim().is_empty() && kind.key() != "sqlite" {
        return Err(XError::bad_request("缺少 database 参数：备份需要明确备份哪个库"));
    }
    let target_dir = match body.target_dir.clone().filter(|value| !value.trim().is_empty()) {
        Some(dir) => PathBuf::from(dir),
        None => default_backup_dir()?,
    };
    dbmind_core::paths::ensure_dir(&target_dir)?;

    let engine = body.engine.clone().unwrap_or_else(|| "auto".to_string());
    let options = body.options.clone().unwrap_or_default();
    let spec = cli_spec(kind);
    // 命令行连接参数覆盖（界面允许为命令行单独填一套连接信息）
    let cli_override = body.cli.clone();

    // 命令行是否真的能用（决定 auto 是走 cli 还是问用户/回退内置）
    let cli_available = spec
        .map(|spec| find_tool(&[spec.tool]).is_some())
        .unwrap_or(false);
    let use_cli = match engine.as_str() {
        "cli" => true,
        "builtin" => false,
        // auto：有工具就走命令行（更接近原生），没有则由任务去问用户
        _ => cli_available,
    };

    let registry = state.tasks.clone();
    let task = registry.spawn("backup", "backup_", move |task| {
        let state = state.clone();
        async move {
            task.set_total(100);
            let file_name = format!(
                "{}_{}.sql",
                if database.trim().is_empty() {
                    "sqlite".to_string()
                } else {
                    safe_name(&database)
                },
                tasks::stamp()
            );
            let path = target_dir.join(&file_name);
            let label = record.config.name.clone();

            if use_cli {
                if let Some(spec) = spec {
                    match run_cli_backup(
                        &state,
                        task.clone(),
                        &record.id,
                        &spec,
                        &path,
                        &database,
                        cli_override.as_ref(),
                    )
                    .await
                    {
                        Ok(log) => {
                            task.step(log);
                            task.set_done(100);
                            let detail = format!("命令行备份完成（{}）", spec.tool);
                            task.set_message(format!("备份完成：{}", path.display()));
                            task.set_result(json!({ "detail": detail }));
                            task.set_artifact(Artifact {
                                path,
                                media_type: "text/plain; charset=UTF-8".to_string(),
                                filename: file_name,
                            });
                            return Ok(Some(json!({ "detail": detail })));
                        }
                        Err(err) => {
                            task.log(format!("命令行备份失败：{}", err.message));
                            // 允许回退（auto）时继续走内置；明确选了 cli 就直接失败
                            if engine != "auto" {
                                return Err(err.message);
                            }
                            task.step("命令行不可用，改用内置引擎");
                        }
                    }
                }
            } else if spec.is_some() && engine != "builtin" {
                // 类型支持命令行但本机没有工具 ⇒ 问用户（界面上的三选）
                if let Some(spec) = spec {
                    let command = install_command(spec, false);
                    let prompt = json!({
                        "engineDisplay": spec.engine,
                        "tool": spec.tool,
                        "canAutoInstall": command.is_some(),
                        "installCommand": command,
                        "message": install_guidance(spec, spec.tool),
                    });
                    task.set_install_prompt(prompt);
                    task.step(format!("等待确认：本机未检测到 {}", spec.tool));
                    let decision = task.await_install_decision(INSTALL_WAIT).await;
                    task.clear_install_prompt();
                    match decision.as_str() {
                        "confirm" => {
                            if let Some(command) = command {
                                match run_shell(&command) {
                                    Ok((code, text)) => {
                                        task.log(format!("执行 `{command}`（退出码 {code}）"));
                                        if !text.is_empty() {
                                            task.log(text);
                                        }
                                    }
                                    Err(err) => task.log(format!("安装失败：{}", err.message)),
                                }
                            }
                            if find_tool(&[spec.tool]).is_some() {
                                task.step("工具已就绪，改用命令行");
                                match run_cli_backup(
                                    &state,
                                    task.clone(),
                                    &record.id,
                                    &spec,
                                    &path,
                                    &database,
                                    cli_override.as_ref(),
                                )
                                .await
                                {
                                    Ok(log) => {
                                        task.step(log);
                                        task.set_done(100);
                                        let detail = format!("命令行备份完成（{}）", spec.tool);
                                        task.set_message(format!("备份完成：{}", path.display()));
                                        task.set_result(json!({ "detail": detail }));
                                        task.set_artifact(Artifact {
                                            path,
                                            media_type: "text/plain; charset=UTF-8".to_string(),
                                            filename: file_name,
                                        });
                                        return Ok(Some(json!({ "detail": detail })));
                                    }
                                    Err(err) => {
                                        task.log(format!("命令行备份失败：{}，回退内置引擎", err.message));
                                    }
                                }
                            } else {
                                task.log("安装后仍未检测到工具，回退内置引擎");
                            }
                        }
                        "manual" => {
                            if find_tool(&[spec.tool]).is_some() {
                                task.step("已检测到工具，改用命令行");
                                match run_cli_backup(
                                    &state,
                                    task.clone(),
                                    &record.id,
                                    &spec,
                                    &path,
                                    &database,
                                    cli_override.as_ref(),
                                )
                                .await
                                {
                                    Ok(log) => {
                                        task.step(log);
                                        task.set_done(100);
                                        let detail = format!("命令行备份完成（{}）", spec.tool);
                                        task.set_message(format!("备份完成：{}", path.display()));
                                        task.set_result(json!({ "detail": detail }));
                                        task.set_artifact(Artifact {
                                            path,
                                            media_type: "text/plain; charset=UTF-8".to_string(),
                                            filename: file_name,
                                        });
                                        return Ok(Some(json!({ "detail": detail })));
                                    }
                                    Err(err) => {
                                        task.log(format!("命令行备份失败：{}，回退内置引擎", err.message))
                                    }
                                }
                            } else {
                                task.log("仍未检测到工具，回退内置引擎");
                            }
                        }
                        "cancel" => return Err("任务已取消".to_string()),
                        // 跳过 / 超时
                        _ => task.step("改用内置引擎"),
                    }
                }
            }

            // 内置引擎
            let summary = builtin_backup(
                &state,
                task.clone(),
                &record.id,
                &database,
                &body,
                &options,
                &path,
                &file_name,
            )
            .await
            .map_err(|err| err.message)?;
            // 汇总里把每一类对象都摆出来（表/数据行/视图/例程/文件大小）——
            // 「就 6 张表吗？视图存储过程函数呢？」这类疑问靠它对账
            let detail = summary.detail(&label);
            for notice in &summary.notices {
                task.log(notice.clone());
            }
            task.set_done(100);
            task.set_message(format!("备份完成：{}", path.display()));
            task.set_result(json!({ "detail": detail, "notices": summary.notices }));
            task.set_artifact(Artifact {
                path,
                media_type: "text/plain; charset=UTF-8".to_string(),
                filename: file_name,
            });
            Ok(Some(json!({ "detail": detail })))
        }
    });

    Ok(Json(task_view(&task, false)))
}

fn safe_name(name: &str) -> String {
    // 实现见 crate::api::safe_file_name（备份与导出共用一份，避免两处逻辑再漂移）
    crate::api::safe_file_name(name, "backup")
}

/// 拼一条命令行工具的调用（备份 / 还原共用）。
///
/// 两个必须守住的东西：
/// - **口令走环境变量**，绝不进 argv（argv 对本机所有进程可见）；
/// - **导出类工具的 stdout 必须重定向进文件**。早先的实现把 stdout 当日志收走了 ——
///   结果是「命令成功、日志漂亮、备份文件永远是空的」，这种错最难发现。
fn cli_command(
    kind: ConnectionKind,
    spec: &CliSpec,
    restore: bool,
    host: &str,
    port: u16,
    user: &str,
    password: &str,
    database: &str,
    file_path: &str,
    sqlite_file: &str,
) -> XResult<Command> {
    if kind.key() == "sqlite" {
        // SQLite 的备份/还原就是「整个文件 ↔ SQL 文本」，shell 重定向最直接
        let template = if restore {
            spec.restore_hint
        } else {
            spec.dump_hint
        };
        let line = template
            .replace("{sqliteFile}", sqlite_file)
            .replace("{filePath}", file_path);
        let mut command = Command::new("sh");
        command.arg("-c").arg(line);
        return Ok(command);
    }
    let tool_name = if restore { spec.restore_tool } else { spec.tool };
    let tool =
        find_tool(&[tool_name]).ok_or_else(|| XError::internal(format!("未找到命令行工具 {tool_name}")))?;
    let mut command = Command::new(tool);
    // 按**参数形状**分派，不认品牌名 —— 形状写在 YAML 的 `backup.argStyle` 里，
    // 同族新品牌（GreatSQL / StarRocks / HighGo …）自动继承，不再需要改这里。
    match spec.arg_style {
        ArgStyle::Mysql => {
            command
                .arg(format!("-h{host}"))
                .arg(format!("-P{port}"))
                .arg(format!("-u{user}"));
            if !password.is_empty() {
                command.env("MYSQL_PWD", password);
            }
            if restore {
                command.arg(database);
                command.stdin(
                    std::fs::File::open(file_path)
                        .map_err(|err| XError::internal(format!("打开备份文件失败：{err}")))?,
                );
            } else {
                command.arg("--databases").arg(database);
                command.stdout(
                    std::fs::File::create(file_path)
                        .map_err(|err| XError::internal(format!("创建备份文件失败：{err}")))?,
                );
            }
        }
        ArgStyle::Postgres => {
            command
                .arg("-h")
                .arg(host)
                .arg("-p")
                .arg(port.to_string())
                .arg("-U")
                .arg(user)
                .arg("-f")
                .arg(file_path)
                .arg(database);
            if !password.is_empty() {
                command.env("PGPASSWORD", password);
            }
        }
        ArgStyle::Sqlcmd => {
            let statement = if restore {
                format!("RESTORE DATABASE [{database}] FROM DISK = N'{file_path}' WITH REPLACE")
            } else {
                format!("BACKUP DATABASE [{database}] TO DISK = N'{file_path}' WITH FORMAT")
            };
            command
                .arg("-S")
                .arg(format!("{host},{port}"))
                .arg("-U")
                .arg(user)
                .arg("-Q")
                .arg(statement);
            if !password.is_empty() {
                command.env("SQLCMDPASSWORD", password);
            }
        }
        // sqliteFile 走的是上面那段 shell 重定向，走不到这里；
        // None = YAML 登记了工具名（用于「是否就绪」探测），但内核还没实现这种形状的拼装。
        ArgStyle::SqliteFile | ArgStyle::None => {
            return Err(XError::internal(format!(
                "命令行拼接还不支持 {}（请改用内置引擎）",
                kind.key()
            )))
        }
    }
    Ok(command)
}

/// 等任务被取消（用户点「取消」/ 看门狗判定超时）。
///
/// CLI 子进程一跑就是几十分钟，中途必须能被打断：在 `select!` 里跟它赛跑，
/// 取消这一路胜出时 `wait_with_output` 的 future 被丢掉 → `kill_on_drop` 终止子进程。
async fn wait_canceled(task: &Task) {
    while !task.is_canceled() {
        tokio::time::sleep(std::time::Duration::from_millis(250)).await;
    }
}
/// 用命令行工具备份。
async fn run_cli_backup(
    state: &AppState,
    task: std::sync::Arc<Task>,
    conn: &str,
    spec: &CliSpec,
    path: &FsPath,
    database: &str,
    over: Option<&CliTarget>,
) -> XResult<String> {
    let record = require_record(state, conn).await?;
    let kind = record.kind();
    let host = resolve_cli(over.and_then(|o| o.host.clone()), record.config.host.clone())
        .unwrap_or_else(|| "127.0.0.1".to_string());
    let port = over.and_then(|o| o.port).or(record.config.port).unwrap_or(0);
    let user = resolve_cli(
        over.and_then(|o| o.username.clone()),
        record.config.username.clone(),
    )
    .unwrap_or_default();
    let password = resolve_cli(
        over.and_then(|o| o.password.clone()),
        record.config.password.clone(),
    )
    .unwrap_or_default();
    let file_path = path.display().to_string();
    let sqlite_file = record.config.file_path.clone().unwrap_or_default();

    let command = cli_command(
        kind,
        spec,
        false,
        &host,
        port,
        &user,
        &password,
        database,
        &file_path,
        &sqlite_file,
    )?;
    let tool = if kind.key() == "sqlite" {
        "sqlite3"
    } else {
        spec.tool
    };
    task.step(format!("执行 {tool}（备份到 {}）", path.display()));
    // 自己 spawn 再等：**光落取消标志位不够** —— .output().await 期间打断不了，
    // 用户点了取消、界面写着"已取消"，mysqldump 其实还在后台跑完并写文件。
    // 这里 select 一个「取消轮询」，取消时丢掉 wait 的 future → kill_on_drop 杀掉子进程。
    let child = tokio::process::Command::from(command)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .map_err(|err| XError::internal(format!("执行 {tool} 失败：{err}")))?;
    let output = tokio::select! {
        out = child.wait_with_output() => {
            out.map_err(|err| XError::internal(format!("等待 {tool} 结束失败：{err}")))?
        }
        _ = wait_canceled(&task) => {
            return Err(XError::bad_request(format!("任务已取消：已终止 {tool} 进程")));
        }
    };
    let mut text = String::from_utf8_lossy(&output.stderr).trim().to_string();
    if text.is_empty() {
        text = String::from_utf8_lossy(&output.stdout).trim().to_string();
    }
    if !output.status.success() {
        return Err(XError::internal(format!(
            "{tool} 退出码 {}：{text}",
            output.status.code().unwrap_or(-1)
        )));
    }
    let size = std::fs::metadata(path).map(|meta| meta.len()).unwrap_or(0);
    if size == 0 {
        return Err(XError::internal(format!(
            "{tool} 执行成功但备份文件是空的（0 字节），请检查账号权限"
        )));
    }
    Ok(format!("已用 {tool} 备份到 {}（{size} 字节）", path.display()))
}

/// 用命令行工具还原。
async fn run_cli_restore(
    state: &AppState,
    task: std::sync::Arc<Task>,
    conn: &str,
    spec: &CliSpec,
    path: &FsPath,
    database: &str,
    over: Option<&CliTarget>,
) -> XResult<String> {
    let record = require_record(state, conn).await?;
    let kind = record.kind();
    let host = resolve_cli(over.and_then(|o| o.host.clone()), record.config.host.clone())
        .unwrap_or_else(|| "127.0.0.1".to_string());
    let port = over.and_then(|o| o.port).or(record.config.port).unwrap_or(0);
    let user = resolve_cli(
        over.and_then(|o| o.username.clone()),
        record.config.username.clone(),
    )
    .unwrap_or_default();
    let password = resolve_cli(
        over.and_then(|o| o.password.clone()),
        record.config.password.clone(),
    )
    .unwrap_or_default();
    let file_path = path.display().to_string();
    let sqlite_file = record.config.file_path.clone().unwrap_or_default();
    let command = cli_command(
        kind,
        spec,
        true,
        &host,
        port,
        &user,
        &password,
        database,
        &file_path,
        &sqlite_file,
    )?;
    let tool = if kind.key() == "sqlite" {
        "sqlite3"
    } else {
        spec.restore_tool
    };
    task.step(format!("执行 {tool} 还原 {}", path.display()));
    // 还原（psql/mysql/sqlcmd）同样能跑几分钟：用 tokio 的异步子进程，别占着 tokio worker。
    // 自己 spawn 再等：**光落取消标志位不够** —— .output().await 期间打断不了，
    // 用户点了取消、界面写着"已取消"，mysqldump 其实还在后台跑完并写文件。
    // 这里 select 一个「取消轮询」，取消时丢掉 wait 的 future → kill_on_drop 杀掉子进程。
    let child = tokio::process::Command::from(command)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .map_err(|err| XError::internal(format!("执行 {tool} 失败：{err}")))?;
    let output = tokio::select! {
        out = child.wait_with_output() => {
            out.map_err(|err| XError::internal(format!("等待 {tool} 结束失败：{err}")))?
        }
        _ = wait_canceled(&task) => {
            return Err(XError::bad_request(format!("任务已取消：已终止 {tool} 进程")));
        }
    };
    let mut text = String::from_utf8_lossy(&output.stderr).trim().to_string();
    if text.is_empty() {
        text = String::from_utf8_lossy(&output.stdout).trim().to_string();
    }
    if !output.status.success() {
        return Err(XError::internal(format!(
            "{tool} 退出码 {}：{text}",
            output.status.code().unwrap_or(-1)
        )));
    }
    Ok(format!("已用 {tool} 还原完成（{}）", path.display()))
}

/// 命令行参数覆盖：请求里给了就用请求的，没给就用连接里存的。
fn resolve_cli(over: Option<String>, stored: Option<String>) -> Option<String> {
    over.filter(|value| !value.trim().is_empty()).or(stored)
}

struct BuiltinSummary {
    tables: u64,
    rows: u64,
    views: u64,
    functions: u64,
    procedures: u64,
    triggers: u64,
    events: u64,
    bytes: u64,
    notices: Vec<String>,
}

impl BuiltinSummary {
    /// 界面上那行**能对账**的总结：每类对象各多少、数据多少行、文件多大。
    ///
    /// 以前只有「N 张表 / M 行」，用户的第一反应是「就 6 张表吗？视图/存储过程/函数呢？」
    /// —— 没说的部分只能靠猜。这里把每一类都摆出来；例程只在真的导出了时才列
    /// （0 个不是信息，是噪音），没导数据、缺了什么由 notices 单独说。
    fn detail(&self, label: &str) -> String {
        let data = if self.rows > 0 {
            format!("数据 {} 行", self.rows)
        } else {
            "未导出数据".to_string()
        };
        let mut parts = vec![format!("表 {} 张 / {}", self.tables, data)];
        parts.push(format!("视图 {} 个", self.views));
        if self.functions + self.procedures > 0 {
            parts.push(format!("函数 {} · 存储过程 {}", self.functions, self.procedures));
        }
        if self.triggers + self.events > 0 {
            parts.push(format!("触发器 {} · 事件 {}", self.triggers, self.events));
        }
        parts.push(human_size(self.bytes));
        format!("内置引擎备份完成：{}（连接 {label}）", parts.join(" · "))
    }
}

/// 字节数 → 人话（备份文件多大，用户得知道）。
fn human_size(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut value = bytes as f64;
    let mut unit = 0usize;
    while value >= 1024.0 && unit + 1 < UNITS.len() {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} B")
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

/// 一条 INSERT 里最多塞多少行。
///
/// SQL Server 的多行 `VALUES` 有 **1000 行的解析器硬限制**（sync 那边真机踩过），
/// 备份文件要能被**任何环境**还原，所以统一按最严的那档来 —— 1000 行一条已经
/// 1000 倍的摊薄，再多省下的往返次数可忽略。
const INSERT_ROWS_CAP: usize = 1000;

/// 一条 INSERT 的字节上限（1 MB）。
///
/// 按最保守的环境取：MySQL 的 `max_allowed_packet` 很多发行版默认只有 1 MB / 4 MB，
/// 单条语句超过它就整批失败。备份文件不该背上「还原到哪都要先调参数」的脾气。
const INSERT_BYTES_CAP: usize = 1024 * 1024;

/// 该方言是否支持多行 `VALUES`（`insert into t values (..),(..)`）。
///
/// Oracle / 达梦不认这个形状（要 `insert all`），只能逐行写一条。
/// 判断收在 `DialectOps::supports_multi_row_insert()` —— 这里原来是「非 oracle/dm」
/// 的黑名单，而导入侧是 20 个品牌的白名单、造数侧是 13 个，三份口径互不相同。
fn supports_multi_row_insert(kind_key: &str) -> bool {
    dbmind_core::ConnectionKind::from_key(kind_key)
        .map(|kind| Dialect::new(kind).supports_multi_row_insert())
        // 认不出的 key 走保守路径：逐行一条 INSERT，只影响文件大小，不会写错
        .unwrap_or(false)
}

/// 把一批行写成 INSERT 语句。
///
/// **以前是「一行一条 INSERT」**：20 万行的表写出 20 万条语句（13.8 MB 的文件里
/// 20 万条 `insert into`），还原时就得一条一条走内核 —— 每条都要解析作用域、
/// 过闸门、跨进程调宿主，实测要跑十几分钟。多值 INSERT 把这几笔固定开销摊到
/// 1000 行上，语句数少三个数量级，文件也跟着小了。
fn write_insert_rows<W: Write>(
    out: &mut W,
    table: &str,
    column_list: &str,
    rows: &[Vec<CellValue>],
    dialect: Dialect,
    batch: usize,
) -> std::io::Result<()> {
    let multi = supports_multi_row_insert(dialect.kind.key());
    // 不支持多值的方言每行一条；支持的按 batch 行合并（再受硬上限约束）
    let per_stmt = if multi { batch.clamp(1, INSERT_ROWS_CAP) } else { 1 };
    let prefix = format!("insert into {} ({}) values ", dialect.quote(table), column_list);
    let mut tuples: Vec<String> = Vec::new();
    let mut bytes = 0usize;
    for row in rows {
        let values: Vec<String> = row.iter().map(|cell| sql_literal(cell, dialect)).collect();
        let tuple = format!("({})", values.join(", "));
        // 单行就超上限的宽行照样写（拆不开）：只在**已有内容**时才提前收口
        let too_many = tuples.len() >= per_stmt;
        let too_big = !tuples.is_empty() && bytes + tuple.len() + 2 > INSERT_BYTES_CAP;
        if too_many || too_big {
            writeln!(out, "{prefix}{};", tuples.join(", "))?;
            tuples.clear();
            bytes = 0;
        }
        bytes += tuple.len() + 2;
        tuples.push(tuple);
    }
    if !tuples.is_empty() {
        writeln!(out, "{prefix}{};", tuples.join(", "))?;
    }
    Ok(())
}

/// 找出 `values` 关键字的位置（跳过字符串/引号标识符里的同名文本）。
///
/// 逐字符扫而不是 `find(" values ")`：字面量里出现 `' values '` 会把切点算错，
/// 而切错位置意味着把一条 INSERT 改坏 —— 还原路径上不能靠运气。
fn find_values_keyword(text: &str) -> Option<usize> {
    let mut quote: Option<char> = None;
    let mut iter = text.char_indices().peekable();
    while let Some((index, c)) = iter.next() {
        if let Some(q) = quote {
            if c == '\\' {
                // MySQL 的转义：反斜杠后的字符一律不算引号
                iter.next();
                continue;
            }
            if c == q {
                // `''` 双写表示一个引号，不是结束
                if matches!(iter.peek(), Some((_, next)) if *next == q) {
                    iter.next();
                    continue;
                }
                quote = None;
            }
            continue;
        }
        match c {
            '\'' | '"' | '`' => quote = Some(c),
            _ if c.is_ascii_alphabetic() => {
                let mut end = index + c.len_utf8();
                while let Some((i, ch)) = iter.peek().copied() {
                    if ch.is_ascii_alphanumeric() || ch == '_' {
                        end = i + ch.len_utf8();
                        iter.next();
                    } else {
                        break;
                    }
                }
                let word = &text[index..end];
                // 前面必须是空白：`insert into t values (…)`；`t.values` 这种不是关键字
                let spaced = text[..index]
                    .chars()
                    .last()
                    .map(|prev| prev.is_whitespace())
                    .unwrap_or(false);
                if spaced && word.eq_ignore_ascii_case("values") {
                    return Some(index);
                }
            }
            _ => {}
        }
    }
    None
}

/// 校验 `values` 之后是「一串 `(...)` 元组、逗号分隔、别无他物」，并数出元组个数。
///
/// 这是合并单行 INSERT 的**安全闸门**：`on duplicate key update …`、`returning …`、
/// `values (…) , (…) on conflict …` 这些带后缀的形状一概不认（返回 None），
/// 调用方原样执行。返回 (元组数, 字节数)。
fn parse_tuple_list(text: &str) -> Option<(usize, usize)> {
    let mut depth = 0i32;
    let mut tuples = 0usize;
    let mut quote: Option<char> = None;
    let mut last_significant: Option<char> = None;
    let mut iter = text.chars().peekable();
    while let Some(c) = iter.next() {
        if let Some(q) = quote {
            if c == '\\' {
                iter.next();
                continue;
            }
            if c == q {
                if matches!(iter.peek(), Some(next) if *next == q) {
                    iter.next();
                    continue;
                }
                quote = None;
            }
            continue;
        }
        match c {
            '\'' | '"' | '`' => quote = Some(c),
            '(' => {
                // `(…)(…)` 不是合法的元组列表：两个元组之间必须有逗号
                if depth == 0 && last_significant == Some(')') {
                    return None;
                }
                depth += 1;
                if depth == 1 {
                    tuples += 1;
                }
            }
            ')' => {
                depth -= 1;
                if depth < 0 {
                    return None;
                }
            }
            ',' => {
                if depth == 0 && last_significant != Some(')') {
                    return None; // 空元组 / 开头就是逗号
                }
            }
            _ if c.is_whitespace() => {}
            _ => {
                if depth == 0 {
                    return None; // 元组外出现别的字符 ⇒ 有后缀，不能合并
                }
            }
        }
        if !c.is_whitespace() {
            last_significant = Some(c);
        }
    }
    if quote.is_some() || depth != 0 || tuples == 0 {
        return None;
    }
    Some((tuples, text.len()))
}

/// 把一条「简单 INSERT」拆成 (前缀, 元组列表文本)。
fn split_simple_insert(sql: &str) -> Option<(String, String)> {
    let text = sql.trim();
    if text.len() < 12 || !text[..11].eq_ignore_ascii_case("insert into") {
        return None;
    }
    let keyword = find_values_keyword(text)?;
    let prefix = format!("{} ", &text[..keyword + "values".len()]);
    let tuples = text[keyword + "values".len()..].trim().to_string();
    parse_tuple_list(&tuples)?;
    Some((prefix, tuples))
}

/// 把相邻的**同前缀**单行 INSERT 合并成多值语句（还原旧文件用）。
///
/// 旧版本的内置备份一行写一条 `insert`（mysqldump 加 `--skip-extended-insert`、
/// 不少第三方导出工具也一样）。这类文件在还原时是**灾难**：20 万行 = 20 万条语句，
/// 每条都要一次内核→宿主→数据库的往返，实测只有 33 条/秒，跑完要一个半小时。
/// 这里在**执行前**把连续的 `insert into 同一张表(同一列) values (…)` 攒成多值语句
/// （同样受 1000 行 / 1MB 约束），语句数少三个数量级，文件本身不用动。
///
/// 只合并严格可识别的形状：带 `on duplicate key update` 之类的原样放过；
/// `insert … select` 没有 `values`，自然不会命中。Oracle / 达梦不支持多行 values，
/// 直接原样返回。
///
/// 返回值里的第二个数组与语句一一对应：`true` 表示这条是**合并出来的批**
/// （失败时整批不落，错误信息要说明这一点）。
fn merge_single_row_inserts(statements: Vec<String>, kind_key: &str) -> (Vec<String>, Vec<bool>) {
    if !supports_multi_row_insert(kind_key) {
        let flags = vec![false; statements.len()];
        return (statements, flags);
    }
    let mut out: Vec<String> = Vec::with_capacity(statements.len());
    let mut flags: Vec<bool> = Vec::with_capacity(statements.len());
    let mut prefix: Option<String> = None;
    let mut tuples: Vec<String> = Vec::new();
    let mut rows = 0usize;
    let mut bytes = 0usize;
    // 当前这条语句由几条源语句拼成（>1 就是合并出来的批）
    let mut parts = 0usize;
    // 收口：把攒下的元组写成一条语句
    fn flush(
        out: &mut Vec<String>,
        flags: &mut Vec<bool>,
        prefix: &mut Option<String>,
        tuples: &mut Vec<String>,
        rows: &mut usize,
        bytes: &mut usize,
        parts: &mut usize,
    ) {
        if let Some(head) = prefix.take() {
            out.push(format!("{head}{}", tuples.join(", ")));
            flags.push(*parts > 1);
        }
        tuples.clear();
        *rows = 0;
        *bytes = 0;
        *parts = 0;
    }
    for sql in statements {
        match split_simple_insert(&sql) {
            Some((head, list)) => {
                let (count, size) = parse_tuple_list(&list).unwrap_or((1, list.len()));
                let same = prefix.as_deref() == Some(head.as_str());
                // 单条就超限的语句自己一条，不拖累邻居
                let too_many = rows + count > INSERT_ROWS_CAP;
                let too_big = !tuples.is_empty() && bytes + size + 2 > INSERT_BYTES_CAP;
                if !same || too_many || too_big {
                    flush(
                        &mut out,
                        &mut flags,
                        &mut prefix,
                        &mut tuples,
                        &mut rows,
                        &mut bytes,
                        &mut parts,
                    );
                    prefix = Some(head);
                }
                rows += count;
                bytes += size + 2;
                parts += 1;
                tuples.push(list);
            }
            None => {
                flush(
                    &mut out,
                    &mut flags,
                    &mut prefix,
                    &mut tuples,
                    &mut rows,
                    &mut bytes,
                    &mut parts,
                );
                out.push(sql);
                flags.push(false);
            }
        }
    }
    flush(
        &mut out,
        &mut flags,
        &mut prefix,
        &mut tuples,
        &mut rows,
        &mut bytes,
        &mut parts,
    );
    (out, flags)
}

/// 内置引擎备份：结构（+ 可选 DROP）+ 数据 + 视图。
#[allow(clippy::too_many_arguments)]
async fn builtin_backup(
    state: &AppState,
    task: std::sync::Arc<Task>,
    conn: &str,
    database: &str,
    body: &BackupRequest,
    options: &BackupOptions,
    path: &FsPath,
    file_name: &str,
) -> XResult<BuiltinSummary> {
    let record = require_record(state, conn).await?;
    let dialect = Dialect::new(record.kind());
    let mut notices = Vec::new();
    let batch = options.batch_size.unwrap_or(200).clamp(1, 5000) as usize;

    // 库里的表与视图清单：请求里点名了就用点名的，没点名按「全部」理解
    // （「包含视图」勾着却一个视图都没选 ⇒ 语义就是全部视图，与表一致）。
    // 视图清单以前根本不取 —— 「包含视图」勾了也只会得到一个不声不响的空结果。
    let target = crate::api::scope::resolve(state, conn, database).await?;
    crate::api::driver::ensure_for_connection(state, &target).await?;
    let engine = state.engine();
    let found = blocking(move || engine.list_tables_fresh(&target)).await?;
    let mut all_tables: Vec<String> = found
        .iter()
        .filter(|table| table.kind == TableKind::Table)
        .map(|table| table.name.clone())
        .collect();
    let mut all_views: Vec<String> = found
        .iter()
        .filter(|table| table.kind == TableKind::View)
        .map(|table| table.name.clone())
        .collect();
    // Oracle / DM 特例：内核的 `getTables` 不按 schema 过滤，会把 SYS 的字典表/视图
    // （AQ$_INTERNET_AGENTS、MVIEW_EVALUATIONS …）一起带出来；而建表/建视图语句是按
    // **当前 schema** 取的，于是备份碰到第一个这种对象就 ORA-31603 整体失败（真机实测）。
    // 按当前用户的清单收窄 —— 备份的本来就该是当前用户的对象。
    if matches!(record.kind().key(), "oracle" | "dm") {
        let mut dropped = 0usize;
        // 别名加双引号：Oracle 默认把列名报成大写 TABLE_NAME，用小写键取会拿不到 ⇒ 过滤失效
        for (sql, key, list) in [
            (
                "select table_name as \"table_name\" from user_tables",
                "table_name",
                &mut all_tables,
            ),
            (
                "select view_name as \"view_name\" from user_views",
                "view_name",
                &mut all_views,
            ),
        ] {
            if let Ok(result) = run_sql_in(state, conn, database, sql.to_string(), 100_000).await {
                // 注意：**空清单也要照样过滤**（当前用户一个视图都没有是正常的，
                // 此时 all_views 里剩下的全是别家的，必须清空）。只有查询失败才不动。
                let owned: std::collections::HashSet<String> = rows_of(&result)
                    .iter()
                    .filter_map(|row| row.get(key).and_then(Value::as_str).map(str::to_string))
                    .collect();
                let before = list.len();
                list.retain(|name| owned.contains(name));
                dropped += before - list.len();
            }
        }
        if dropped > 0 {
            notices.push(format!(
                "已跳过 {dropped} 个不属于当前用户的对象（Oracle 的 SYS 字典表/视图）"
            ));
        }
    }
    let tables: Vec<String> = if body.tables.is_empty() {
        all_tables
    } else {
        body.tables.clone()
    };
    let views: Vec<String> = if body.views.is_empty() {
        all_views
    } else {
        body.views.clone()
    };

    if tables.is_empty() {
        return Err(XError::bad_request("这个库里没有表可备份"));
    }

    // 开工前先把**这次到底备份什么**说清楚。用户问的从来不是「备份好了没」，
    // 而是「都备份了什么」—— 视图、存储过程、函数、触发器在内不在内，一眼可查。
    // 没点名的按「全部」理解；没勾选的就写「不包含」。
    let count_text = |names: &[String], wanted: bool| -> String {
        if !names.is_empty() {
            format!("{} 个", names.len())
        } else if wanted {
            "全部".to_string()
        } else {
            "不包含".to_string()
        }
    };
    task.set_total((tables.len() + 1) as i64);
    task.step(format!(
        "开始备份：表 {} 张 · 视图 {} · 函数 {} · 存储过程 {} · 触发器 {} · 事件 {}",
        tables.len(),
        count_text(&views, options.include_views),
        count_text(&body.functions, options.include_procedures),
        count_text(&body.procedures, options.include_procedures),
        count_text(&body.triggers, options.include_triggers),
        count_text(&body.events, options.include_events),
    ));

    let file = File::create(path).map_err(|e| XError::internal(format!("无法创建备份文件：{e}")))?;
    let mut out = BufWriter::new(file);
    writeln!(
        out,
        "-- DBmind 数据库备份\n-- 连接 {} ｜ 库 {} ｜ 时间 {}\n",
        record.config.name,
        if database.is_empty() {
            "(连接默认)"
        } else {
            database
        },
        tasks::stamp()
    )
    .map_err(|e| XError::internal(format!("写入备份文件失败：{e}")))?;

    let mut rows_total = 0u64;
    for (index, table) in tables.iter().enumerate() {
        task.check_canceled().map_err(XError::internal)?;
        task.set_phase(format!("导出 {}（{}/{}）", table, index + 1, tables.len()));
        let (ddl, synthesized) = ddl_of(state, conn, table, database).await?;
        if synthesized {
            notices.push(format!("表 {table} 的建表语句按列元数据拼出（可能少索引/外键）"));
        }
        if options.include_drop {
            writeln!(out, "drop table if exists {};", dialect.quote(table))
                .map_err(|e| XError::internal(e.to_string()))?;
        }
        writeln!(out, "{};\n", ddl.trim().trim_end_matches(';'))
            .map_err(|e| XError::internal(e.to_string()))?;

        let mut rows_table = 0u64;
        if options.include_data {
            let columns = {
                let target = crate::api::scope::resolve(state, conn, database).await?;
                let engine = state.engine();
                let name = table.clone();
                blocking(move || engine.list_columns_fresh(&target, &name)).await?
            };
            if columns.is_empty() {
                notices.push(format!("表 {table} 没有列信息，数据未导出"));
            } else {
                let names: Vec<String> = columns.iter().map(|column| column.name.clone()).collect();
                let column_list = names
                    .iter()
                    .map(|name| dialect.quote(name))
                    .collect::<Vec<_>>()
                    .join(", ");
                let base = format!("select * from {}", dialect.quote(table));
                let mut offset = 0u64;
                loop {
                    task.check_canceled().map_err(XError::internal)?;
                    let page = dialect.limit_clause(offset, batch as u64);
                    let sql = if dialect.needs_order_by_for_paging() {
                        format!("{base} order by (select null) {page}")
                    } else {
                        format!("select * from ({base}) dbmind_page {page}")
                    };
                    // 备份是**长任务**（分批拉到完）：走独立会话键，不占元数据那条连接
                    //（否则备份期间的结构浏览/表编辑全部排队，见 run_sql_in_background 注释）。
                    let result = run_sql_in_background(state, conn, database, sql, batch).await?;
                    let got = result.rows.len();
                    write_insert_rows(&mut out, table, &column_list, &result.rows, dialect, batch)
                        .map_err(|e| XError::internal(e.to_string()))?;
                    rows_table += got as u64;
                    if got < batch {
                        break;
                    }
                    offset += batch as u64;
                }
            }
        }
        rows_total += rows_table;
        task.set_done(index as u64 + 1);
        // 逐表**带行数**：用户看到「6 张表 / 2 行」的第一反应是"就 2 行？对吗？"——
        // 总数没法规证，逐表写出来就能自己对账（哪张表 0 行、哪张表几行，一目了然）。
        task.log(format!("表 {table} 已导出（{rows_table} 行）"));
    }

    // 视图 / 函数 / 存储过程 / 触发器 / 事件：放在**表之后** —— 它们的定义大多引用表，
    // 先写视图后写表的话，还原时 CREATE VIEW 会因为没有表而失败。
    // 定义来自 `dialect.object_source`（与「查看定义」同一条查询），因此内置引擎
    // 也能备份例程与触发器；方言拿不到的（`Absent` / `Unwritten`）如实记进日志。
    let views_done = export_objects(
        state,
        &task,
        conn,
        database,
        &dialect,
        "view",
        "视图",
        &views,
        options.include_views,
        options.include_drop,
        &mut out,
        &mut notices,
    )
    .await?;
    let functions = export_objects(
        state,
        &task,
        conn,
        database,
        &dialect,
        "function",
        "函数",
        &body.functions,
        options.include_procedures,
        options.include_drop,
        &mut out,
        &mut notices,
    )
    .await?;
    let procedures = export_objects(
        state,
        &task,
        conn,
        database,
        &dialect,
        "procedure",
        "存储过程",
        &body.procedures,
        options.include_procedures,
        options.include_drop,
        &mut out,
        &mut notices,
    )
    .await?;
    let triggers = export_objects(
        state,
        &task,
        conn,
        database,
        &dialect,
        "trigger",
        "触发器",
        &body.triggers,
        options.include_triggers,
        options.include_drop,
        &mut out,
        &mut notices,
    )
    .await?;
    let events = export_objects(
        state,
        &task,
        conn,
        database,
        &dialect,
        "event",
        "事件",
        &body.events,
        options.include_events,
        options.include_drop,
        &mut out,
        &mut notices,
    )
    .await?;

    out.flush().map_err(|e| XError::internal(e.to_string()))?;
    task.set_done((tables.len() + 1) as u64);
    let bytes = std::fs::metadata(path).map(|meta| meta.len()).unwrap_or(0);
    let _ = file_name;
    Ok(BuiltinSummary {
        tables: tables.len() as u64,
        rows: rows_total,
        views: views_done,
        functions,
        procedures,
        triggers,
        events,
        bytes,
        notices,
    })
}

/// PG 的 `pg_get_triggerdef` 形如 `CREATE TRIGGER x AFTER INSERT ON [schema.]tbl FOR EACH …`
/// （语句级触发器没有 `FOR EACH`，直接 `… EXECUTE FUNCTION …`）。
/// `DROP TRIGGER x` 在 PG 系是语法错 —— 必须带 `ON <表>`。表名只有拿到定义后才知道，
/// 这里从定义里取 `ON` 之后的引用；取不到返回 None，让调用方**不写 DROP**（写错 SQL 更糟）。
fn pg_trigger_table_ref(definition: &str) -> Option<String> {
    let upper = definition.to_ascii_uppercase();
    let start = upper.find(" ON ")? + 4;
    let after = &definition[start..];
    let after_upper = after.to_ascii_uppercase();
    let end = [" FOR EACH ", " EXECUTE "]
        .iter()
        .filter_map(|needle| after_upper.find(needle))
        .min()?;
    let table = after[..end].trim();
    (!table.is_empty()).then(|| table.to_string())
}

/// 把一组对象（视图 / 函数 / 存储过程 / 触发器 / 事件）的定义写进备份文件，返回成功导出的个数。
///
/// 定义来自 `dialect.object_source`（与「查看定义」**同一条查询**），选列规则同 `pick_ddl`
/// （`show create procedure` 的列名各家不同，按位置取必然踩坑）。方言拿不到的
/// （`Absent` = 本类型没有这个概念 / `Unwritten` = 还没实现）**一次性**记进日志并跳过整组，
/// 不逐个刷屏，也不静默消失。
#[allow(clippy::too_many_arguments)]
async fn export_objects(
    state: &AppState,
    task: &std::sync::Arc<Task>,
    conn: &str,
    database: &str,
    dialect: &Dialect,
    kind: &str,
    label: &str,
    names: &[String],
    wanted: bool,
    include_drop: bool,
    out: &mut BufWriter<File>,
    notices: &mut Vec<String>,
) -> XResult<u64> {
    // 一个都没点名：可能是没勾选（用户的选择，照实说"不包含"），
    // 也可能是勾了「全部」—— 那就去把这一类对象的名字列出来。
    let names: Vec<String> = if !names.is_empty() {
        names.to_vec()
    } else if !wanted {
        notices.push(format!("{label}：未勾选「包含{label}」，本次未导出"));
        return Ok(0);
    } else {
        let all = list_object_names(state, conn, database, dialect, kind).await;
        if all.is_empty() {
            notices.push(format!(
                "{label}：勾选了「包含{label}」，但{} 上列不出{label}清单（或本来就没有），0 个导出",
                dialect.kind.key().to_ascii_uppercase()
            ));
            return Ok(0);
        }
        task.log(format!("{label}：按「全部」处理，共 {} 个", all.len()));
        all
    };

    let mut exported = 0u64;
    let mut skipped = 0u64;
    let mut unsupported: Option<&'static str> = None;
    // PG 系的 `DROP TRIGGER` 必须带 `ON <表>`，且表名只有拿到定义后才知道 —— 延后生成。
    let pg_trigger = kind == "trigger" && dialect.kind.dialect() == "PostgreSQL";
    for name in &names {
        task.check_canceled().map_err(XError::internal)?;
        // 与表同款：勾了「含 DROP」先删旧对象 —— CREATE VIEW / 例程不带 OR REPLACE，
        // 不删旧的就**没法重复还原**（实测：第二次还原撞 `view v1 already exists`）。
        // DROP 语法各家差异大（PG 删函数要带签名），只对能安全表达的生成：
        //   视图 / 触发器 / 事件 → `drop … if exists`（SQL Server 2016+ 同语法）；
        //   函数 / 存储过程 → 仅 MySQL 系（PG 用 `CREATE OR REPLACE`，天然幂等，不需要）。
        if include_drop {
            let quoted = dialect.quote(name);
            let drop_sql = match (kind, dialect.kind.key()) {
                ("view", _) => Some(format!("drop view if exists {quoted}")),
                // PG 系延后到拿到定义后按 `ON <表>` 生成（见下方 pg_trigger 分支）
                ("trigger", _) if !pg_trigger => Some(format!("drop trigger if exists {quoted}")),
                ("event", _) => Some(format!("drop event if exists {quoted}")),
                ("function", "mysql" | "mariadb" | "doris" | "tidb" | "oceanbase") => {
                    Some(format!("drop function if exists {quoted}"))
                }
                ("procedure", "mysql" | "mariadb" | "doris" | "tidb" | "oceanbase") => {
                    Some(format!("drop procedure if exists {quoted}"))
                }
                _ => None,
            };
            if let Some(sql) = drop_sql {
                writeln!(out, "{sql};").map_err(|e| XError::internal(e.to_string()))?;
            }
        }
        // 模式带上：Oracle 的 get_ddl 不带 owner 会去会话默认模式里找，跨模式导不出来
        let schema = crate::api::meta::split_db_schema(database, dialect).1;
        match dialect.object_source(kind, name, schema.as_deref()) {
            Meta::Sql(sql) => {
                // 单个对象取不到定义**不能整份备份失败**：Oracle FREE 的 SYSTEM 里就有
                // 几个出现在 user_views、但 dbms_metadata.get_ddl 明确报 ORA-31603 的对象
                // （MVIEW_EVALUATIONS 等，真机实测），一遇到它整个备份就 0 字节收场，
                // 用户拿不到任何东西。跳过并计入 notices —— 备份「少了什么」必须说清。
                let result = match run_sql_in(state, conn, database, sql, 10).await {
                    Ok(result) => result,
                    Err(err) => {
                        skipped += 1;
                        notices.push(format!(
                            "{label} {name} 的定义取不到（{}），已跳过",
                            err.message.lines().next().unwrap_or_default()
                        ));
                        task.log(format!("{label} {name} 跳过：{}", err.message));
                        continue;
                    }
                };
                let definition = pick_ddl(&result);
                if definition.trim().is_empty() {
                    skipped += 1;
                    notices.push(format!("{label} {name} 的定义没取到，未导出"));
                    continue;
                }
                // PG 触发器：定义里带表引用，DROP 必须 `on <表>`，否则还原必报语法错
                if include_drop && pg_trigger {
                    match pg_trigger_table_ref(&definition) {
                        Some(table) => writeln!(
                            out,
                            "drop trigger if exists {} on {};",
                            dialect.quote(name),
                            table
                        )
                        .map_err(|e| XError::internal(e.to_string()))?,
                        None => notices.push(format!(
                            "触发器 {name} 的定义里找不到 ON <表>，未生成 DROP（重复还原时需先手工删除）"
                        )),
                    }
                }
                writeln!(out, "{};", definition.trim().trim_end_matches(';'))
                    .map_err(|e| XError::internal(e.to_string()))?;
                exported += 1;
                task.log(format!("{label} {name} 已导出"));
            }
            Meta::Absent => unsupported = Some("本类型没有这个概念"),
            Meta::Unwritten => unsupported = Some("本类型还没有实现定义导出"),
        }
    }
    if skipped > 0 {
        notices.push(format!(
            "{label}：{skipped} 个对象的定义取不到，已跳过（备份内容不完整）"
        ));
    }
    if let Some(reason) = unsupported {
        notices.push(format!(
            "{label} {} 个未导出：{}（{}；命令行引擎可拿到）",
            names.len(),
            reason,
            dialect.kind.key().to_ascii_uppercase()
        ));
    }
    Ok(exported)
}

/// 「按全部处理」时把这一类对象的名字列出来（清单与树上那些分类同源）。
///
/// 例程走 `routines()`（`routineType` 区分函数与存储过程），触发器/事件各有自己的清单；
/// 方言没写的（`Absent` / `Unwritten`）或查询失败都返回空 —— 调用方会在日志里说明。
async fn list_object_names(
    state: &AppState,
    conn: &str,
    database: &str,
    dialect: &Dialect,
    kind: &str,
) -> Vec<String> {
    // 与树上的例程/触发器清单同一口径：带上模式（Oracle 靠它做 owner 过滤），
    // 免得「清单里是这个模式的对象、导出的却是另一个模式的」。
    let schema = crate::api::meta::split_db_schema(database, dialect).1;
    let meta = match kind {
        "function" | "procedure" => dialect.procedures(schema.as_deref()),
        "trigger" => dialect.triggers(schema.as_deref()),
        "event" => dialect.events(),
        _ => return Vec::new(),
    };
    let Meta::Sql(sql) = meta else {
        return Vec::new();
    };
    // 上限与结构浏览同一处常量（以前这里写死 2000：大库的例程清单会被悄悄截掉一截，
    // 备份出来少了几个过程却没有任何提示）。
    let Ok(result) = run_sql_in(state, conn, database, sql, crate::api::meta::META_MAX_ROWS).await else {
        return Vec::new();
    };
    let mut names = Vec::new();
    for row in &result.rows {
        let mut name = String::new();
        let mut routine_type = String::new();
        for (index, column) in result.columns.iter().enumerate() {
            let text = row
                .get(index)
                .map(|cell| match crate::api::shape::cell_to_value(cell) {
                    Value::String(text) => text,
                    Value::Null => String::new(),
                    other => other.to_string(),
                })
                .unwrap_or_default();
            if column.name.eq_ignore_ascii_case("name") {
                name = text;
            } else if column.name.eq_ignore_ascii_case("routinetype") {
                routine_type = text;
            }
        }
        if name.trim().is_empty() {
            continue;
        }
        // 例程清单里函数与存储过程混在一起，按 `routineType` 分流
        let kind_of = routine_type.to_ascii_uppercase();
        let matches = match kind {
            "function" => kind_of.contains("FUNCTION"),
            "procedure" => kind_of.contains("PROCEDURE"),
            _ => true,
        };
        if matches {
            names.push(name);
        }
    }
    names
}

// ------------------------------------------------------------------ 还原

/// `POST /api/backup/restore/start-local` —— 用本机文件还原。
pub async fn restore_start_local(
    State(state): State<AppState>,
    Json(body): Json<RestoreRequest>,
) -> XResult<Json<Value>> {
    let file_path = body
        .file_path
        .clone()
        .filter(|value| !value.trim().is_empty())
        .ok_or_else(|| XError::bad_request("缺少 filePath 参数（要还原哪个备份文件）"))?;
    // 先确认是个真实存在的文件：路径写错/文件被删时立刻给出明确错误，而不是等还原任务里再失败。
    // （这是**本机**端点，文件由用户自己的选择器挑出来，没法也不该在这里做目录沙箱。）
    let local_path = PathBuf::from(&file_path);
    if !local_path.is_file() {
        return Err(XError::bad_request(format!("找不到这个备份文件：{file_path}")));
    }
    spawn_restore(
        &state,
        body.connection_id.clone(),
        body.database.clone(),
        local_path,
        body.engine.clone().unwrap_or_else(|| "auto".to_string()),
        body.cli.clone(),
    )
    .await
}

/// `POST /api/backup/restore/start` —— multipart 上传备份文件后还原。
pub async fn restore_start(State(state): State<AppState>, mut multipart: Multipart) -> XResult<Json<Value>> {
    let mut connection_id = String::new();
    let mut database = String::new();
    // **边收边写**：上传的备份动辄几个 GB，先在内存里攒齐再落盘会把内存吃光、
    // 首字节也要等整个文件传完。这里收到一块写一块（异步 IO，不占 tokio worker）。
    //
    // 落盘的文件在**每条失败路径**上都要删掉：半截的 dump 留在产物目录里没人认领，只会白占磁盘。
    let mut saved: Option<(PathBuf, u64)> = None;
    // 删除发出去就不管（不 await）：失败分支里只写一行，别让清理把错误路径拖长
    let drop_file = |path: &PathBuf| {
        let path = path.clone();
        tokio::spawn(async move {
            let _ = tokio::fs::remove_file(&path).await;
        });
    };
    loop {
        let mut field = match multipart.next_field().await {
            Ok(Some(field)) => field,
            Ok(None) => break,
            Err(e) => {
                if let Some((prev, _)) = saved.take() {
                    drop_file(&prev);
                }
                return Err(XError::bad_request(format!("解析上传表单失败：{e}")));
            }
        };
        let name = field.name().unwrap_or_default().to_string();
        let source_name = field.file_name().map(str::to_string);
        if name == "file" {
            // 表单里出现第二个 file 字段：前一个删掉，别留孤儿文件
            if let Some((prev, _)) = saved.take() {
                drop_file(&prev);
            }
            let file_name = source_name.unwrap_or_default();
            let dir = dbmind_core::paths::work_dir().join("restore");
            dbmind_core::paths::ensure_dir(&dir)?;
            let path = dir.join(format!(
                "{}_{}",
                tasks::stamp(),
                safe_name(if file_name.is_empty() {
                    "upload.sql"
                } else {
                    &file_name
                })
            ));
            let mut file = match tokio::fs::File::create(&path).await {
                Ok(file) => file,
                Err(e) => return Err(XError::internal(format!("保存上传文件失败：{e}"))),
            };
            use tokio::io::AsyncWriteExt;
            let mut total: u64 = 0;
            loop {
                let chunk = match field.chunk().await {
                    Ok(Some(chunk)) => chunk,
                    Ok(None) => break,
                    Err(e) => {
                        drop(file);
                        drop_file(&path);
                        return Err(XError::bad_request(format!("读取上传内容失败：{e}")));
                    }
                };
                if let Err(e) = file.write_all(&chunk).await {
                    drop(file);
                    drop_file(&path);
                    return Err(XError::internal(format!("保存上传文件失败：{e}")));
                }
                total += chunk.len() as u64;
            }
            if let Err(e) = file.flush().await {
                drop(file);
                drop_file(&path);
                return Err(XError::internal(format!("保存上传文件失败：{e}")));
            }
            saved = Some((path, total));
        } else {
            let data = match field.bytes().await {
                Ok(data) => data,
                Err(e) => {
                    if let Some((prev, _)) = saved.take() {
                        drop_file(&prev);
                    }
                    return Err(XError::bad_request(format!("读取上传内容失败：{e}")));
                }
            };
            match name.as_str() {
                "connectionId" => connection_id = String::from_utf8_lossy(&data).trim().to_string(),
                "database" => database = String::from_utf8_lossy(&data).trim().to_string(),
                _ => {}
            }
        }
    }
    let (path, total) =
        saved.ok_or_else(|| XError::bad_request("没有收到上传的备份文件（字段名应为 file）"))?;
    if total == 0 {
        drop_file(&path);
        return Err(XError::bad_request("上传的备份文件是空的"));
    }
    // 起任务前还要校验连接与库：这一步失败，刚落的文件同样要删掉
    let started = spawn_restore(
        &state,
        connection_id,
        Some(database),
        path.clone(),
        "auto".to_string(),
        None,
    )
    .await;
    if started.is_err() {
        drop_file(&path);
    }
    started
}

/// 还原脚本专用会话的收尾守卫。
///
/// mysqldump 备份里成对出现 `LOCK TABLES … WRITE` / `UNLOCK TABLES`，还原到中途
/// 失败或用户取消时后半截执行不到，表锁会挂回连接池的空闲会话上 —— 之后连
/// `DROP DATABASE` 都会卡在 metadata lock（运行 SQL 文件真机踩过）。
/// 用 Drop 守卫而不是在函数尾部清理：这里到处是 `return Err` / `check_canceled()?`，
/// 手写收尾必漏一条路径。
struct RestoreSessionGuard {
    state: AppState,
    target: String,
    needle: String,
}

impl Drop for RestoreSessionGuard {
    fn drop(&mut self) {
        let _ = self.state.engine().disconnect_lanes(&self.target, &self.needle);
    }
}

/// 起一个还原任务（上传与本机路径两条入口共用）。
///
/// 是 `async` 只为**入口处那一次只读校验**（要取连接记录）：两条入口共用同一个函数，
/// 校验写在这里才不会将来新增入口时漏掉。
async fn spawn_restore(
    state: &AppState,
    connection_id: String,
    database: Option<String>,
    path: PathBuf,
    engine: String,
    cli: Option<CliTarget>,
) -> XResult<Json<Value>> {
    if connection_id.trim().is_empty() {
        return Err(XError::bad_request("缺少 connectionId 参数"));
    }
    // 只读连接不允许还原 —— 这一条必须**在这里显式查**：
    // 命令行引擎是起 `mysql` / `psql` / `sqlite3` 子进程直接写库的，
    // 它**根本不经过内核的 `execute`**，也就没有闸门可拦。
    // 内置引擎那条路虽然是逐条过闸门的，但还原脚本会被拦在第 N 条上，
    // 报出来的是「第 N/总数 条失败」，不如在这里一次说清。
    // 备份（dump）不需要拦：它是读。
    let record = require_record(state, &connection_id).await?;
    if state.engine().policy().is_read_only(&record) {
        return Err(XError::from(dbmind_core::DbMindError::new(
            dbmind_core::ErrorCode::SafetyReadOnly,
            format!(
                "连接「{}」被标记为只读，不允许还原（还原会写入数据并改结构）",
                record.name()
            ),
        )));
    }
    if !path.is_file() {
        return Err(XError::bad_request(format!("备份文件不存在：{}", path.display())));
    }
    let file_name = path
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_else(|| "backup.sql".to_string());
    let database = database.unwrap_or_default();
    let registry = state.tasks.clone();
    let state = state.clone();
    let registry2 = registry.clone();
    let task = registry2.spawn("restore", "restore_", move |task| {
        let state = state.clone();
        let connection_id = connection_id.clone();
        let path = path.clone();
        let database = database.clone();
        async move {
            task.set_total(100);
            // 明确选了命令行引擎：交给原生工具（它比「拆语句逐条执行」更能处理
            // 存储过程、分隔符变更、DELIMITER 这类文本还原搞不定的东西）
            if engine == "cli" {
                let kind = require_record(&state, &connection_id)
                    .await
                    .map_err(|err| err.message)?
                    .kind();
                match cli_spec(kind) {
                    Some(spec) => {
                        match run_cli_restore(
                            &state,
                            task.clone(),
                            &connection_id,
                            &spec,
                            &path,
                            &database,
                            cli.as_ref(),
                        )
                        .await
                        {
                            Ok(log) => {
                                task.step(log);
                                task.set_done(100);
                                let detail = format!("命令行还原完成（{}）", spec.restore_tool);
                                task.set_message(detail.clone());
                                task.set_result(json!({ "detail": detail }));
                                return Ok(Some(json!({ "detail": detail })));
                            }
                            Err(err) => {
                                return Err(format!(
                                    "命令行还原失败：{}（该类型可用内置引擎逐条执行语句）",
                                    err.message
                                ))
                            }
                        }
                    }
                    None => task.log(format!(
                        "{} 没有命令行引擎，改用内置引擎逐条执行",
                        kind.key().to_ascii_uppercase()
                    )),
                }
            }
            task.step(format!("读取备份文件 {file_name}"));
            let text = tokio::fs::read_to_string(&path)
                .await
                .map_err(|e| format!("读取备份文件失败：{e}"))?;
            // 按 SQL 协议切句：备份文件里就是一堆以 `;` 分隔的语句
            let statements = dbmind_core::split_statements(dbmind_core::RuntimeProtocol::Sql, &text);
            let usable: Vec<String> = statements
                .into_iter()
                .filter(|sql| !sql.trim().is_empty())
                .collect();
            if usable.is_empty() {
                return Err("备份文件里没有可执行的语句".to_string());
            }
            // 作用域与驱动**只解析一次**：还原动辄几万条语句，每条都重新
            // `scope::resolve`（查连接记录、按方言拼影子连接）+ 驱动就绪检查，
            // 光这些固定开销就能把还原拖成几十分钟。
            let target = crate::api::scope::resolve(&state, &connection_id, &database)
                .await
                .map_err(|err| err.message)?;
            crate::api::driver::ensure_for_connection(&state, &target)
                .await
                .map_err(|err| err.message)?;
            // 旧备份文件（以及 mysqldump --skip-extended-insert）是「一行一条 INSERT」：
            // 20 万行 = 20 万次往返，实测只有 33 条/秒。执行前把连续的同类 INSERT
            // 合并成多值语句，文件不用动，语句数直接少三个数量级。
            let kind = require_record(&state, &connection_id)
                .await
                .map_err(|err| err.message)?
                .kind();
            let before = usable.len();
            let (usable, merged_flags) = merge_single_row_inserts(usable, kind.key());
            if usable.len() < before {
                task.log(format!(
                    "已把 {} 条单行 INSERT 合并成多值语句（{before} 条 ⇒ {} 条）",
                    before - usable.len(),
                    usable.len()
                ));
            }
            task.set_total(usable.len() as i64);
            task.step(format!("共 {} 条语句", usable.len()));
            // 整份还原共用一条任务专用会话（SQL 脚本里的 SET/LOCK/事务才有意义），
            // 并在任何退出路径上收尾释放（见 RestoreSessionGuard）
            let session = format!("restore:{}", task.id);
            let _session_guard = RestoreSessionGuard {
                state: state.clone(),
                target: target.clone(),
                needle: format!("s={session}"),
            };
            let started = std::time::Instant::now();
            let mut executed = 0u64;
            for (index, sql) in usable.iter().enumerate() {
                task.check_canceled()?;
                // 还原是**写库**：走「跟随连接策略」的执行入口 ——
                // 结构浏览那条只读会话会让 MySQL 驱动直接拒绝
                // （连接没开只读开关、还原却报 Connection is read-only，实机撞到过）。
                match crate::api::meta::run_write_sql_target(
                    &state,
                    &target,
                    sql.clone(),
                    1,
                    None,
                    Some(session.clone()),
                )
                .await
                {
                    Ok(_) => {}
                    Err(err) => {
                        // 审计按「整次还原一条」记：以前是每条语句写一行审计，
                        // 20 万条语句就是 20 万行垃圾，既淹掉审计表又拖慢还原。
                        state.engine().audit_external(
                            &connection_id,
                            &format!("还原 {file_name}（第 {} 条失败）", index + 1),
                            false,
                            started.elapsed().as_millis() as u64,
                            Some(err.message.clone()),
                        );
                        // 合并过的批次是**一条语句一个事务**：坏数据会让整批不落
                        // （以前是逐行独立，前面几行已经进去了）。这句说明必须给出，
                        // 否则用户看到「第 3 条失败」却不知道 3 号里其实有 1000 行。
                        let batch_note = if merged_flags.get(index).copied().unwrap_or(false) {
                            "\n（该条是由多条单行 INSERT 合并的多值语句，整批一起失败）"
                        } else {
                            ""
                        };
                        return Err(format!(
                            "第 {} 条语句执行失败：{}\n语句（截断）：{}{batch_note}",
                            index + 1,
                            err.message,
                            sql.chars().take(300).collect::<String>()
                        ));
                    }
                }
                executed += 1;
                task.set_done(executed);
                if executed % 50 == 0 {
                    task.log(format!("已执行 {executed}/{} 条语句", usable.len()));
                }
            }
            state.engine().audit_external(
                &connection_id,
                &format!("还原 {file_name}（{executed} 条语句）"),
                true,
                started.elapsed().as_millis() as u64,
                None,
            );
            let detail = format!("还原完成：执行 {executed} 条语句（{}）", path.display());
            task.set_message(detail.clone());
            task.set_result(json!({ "detail": detail }));
            Ok(Some(json!({ "detail": detail })))
        }
    });
    let _ = registry;
    Ok(Json(task_view(&task, true)))
}

// ------------------------------------------------------------------ 任务端点

/// `GET /api/backup/task/{taskId}` —— 备份进度。
pub async fn task_status(State(state): State<AppState>, Path(task_id): Path<String>) -> XResult<Json<Value>> {
    let Some(task) = state.tasks.get(&task_id) else {
        return Ok(Json(json!({
            "success": false,
            "status": "notfound",
            "message": "任务不存在或已过期（任务只保留 30 分钟）",
        })));
    };
    let mut view = task_view(&task, false);
    view["success"] = json!(true);
    Ok(Json(view))
}

/// `GET /api/backup/restore/task/{taskId}` —— 还原进度。
pub async fn restore_status(
    State(state): State<AppState>,
    Path(task_id): Path<String>,
) -> XResult<Json<Value>> {
    let Some(task) = state.tasks.get(&task_id) else {
        return Ok(Json(json!({
            "success": false,
            "status": "notfound",
            "message": "任务不存在或已过期（任务只保留 30 分钟）",
        })));
    };
    let mut view = task_view(&task, true);
    view["success"] = json!(true);
    Ok(Json(view))
}

/// `POST /api/backup/cancel/{taskId}` / `restore/cancel/{taskId}` —— 取消。
pub async fn cancel(State(state): State<AppState>, Path(task_id): Path<String>) -> XResult<Json<Value>> {
    match state.tasks.get(&task_id) {
        Some(task) => {
            task.cancel();
            Ok(Json(json!({ "success": true, "message": "已请求取消" })))
        }
        None => Ok(Json(json!({ "success": false, "message": "任务不存在或已过期" }))),
    }
}

/// `POST /api/backup/task/{taskId}/install-{confirm|manual|skip}`（还原侧同款）。
///
/// 三个按钮只是把「用户的决定」记到任务上，真正干活的是正在等待的任务体。
pub async fn install_decision(
    State(state): State<AppState>,
    Path((task_id, action)): Path<(String, String)>,
) -> XResult<Json<Value>> {
    let Some(task) = state.tasks.get(&task_id) else {
        return Ok(Json(json!({
            "success": false,
            "status": "notfound",
            "message": "任务不存在或已过期",
        })));
    };
    // 路径末段是 `install-confirm` / `install-manual` / `install-skip`；
    // 备份与还原两条路由共用这个处理器（决定本身与是哪个方向无关）
    // 只认三种决定：未知取值被当成"跳过"会让调用方以为用户表过态（真机调试时很难看出来）。
    let raw_decision = action.trim_start_matches("install-").to_string();
    if !matches!(raw_decision.as_str(), "confirm" | "manual" | "skip") {
        return Err(XError::bad_request(format!("不认识的决定：{raw_decision}")));
    }
    let decision = action
        .trim_start_matches("install-")
        .trim_start_matches("restore-")
        .to_string();
    task.decide_install(&decision);
    let mut view = task_view(&task, false);
    view["success"] = json!(true);
    Ok(Json(view))
}

/// 「上传备份文件还原」的请求体上限：备份文件动辄几个 GB，axum 默认 2MB 会直接把它挡在门外。
/// 这里给一个宽松但有界的上限（真正的流式接收另说，先保证大文件能传上来）。
pub const RESTORE_UPLOAD_LIMIT: usize = 16 * 1024 * 1024 * 1024;

/// `GET /api/backup/download/{taskId}` —— 下载备份文件。
pub async fn download(State(state): State<AppState>, Path(task_id): Path<String>) -> Response {
    let Some(task) = state.tasks.get(&task_id) else {
        return (StatusCode::NOT_FOUND, "任务不存在或已过期").into_response();
    };
    let Some(artifact) = task.artifact() else {
        return (StatusCode::BAD_REQUEST, "备份文件尚未生成").into_response();
    };
    // 流式返回：原来是 std::fs::read 把整个备份读进内存 —— 几十 GB 的整库 dump 会直接 OOM，
    // 而且读盘那段时间会占住一个 tokio worker（用户看到"点了下载就卡住"）。
    // 现在"分块读 → 通道 → 流式响应"，内存里只有一个块。
    let path = artifact.path.clone();
    let file = match tokio::fs::File::open(&path).await {
        Ok(file) => file,
        Err(_) => {
            return (
                StatusCode::NOT_FOUND,
                format!("备份文件不存在：{}", path.display()),
            )
                .into_response();
        }
    };
    // 4 个块的缓冲：够填满网络，又不会把内存撑起来
    let (tx, rx) = tokio::sync::mpsc::channel::<Result<axum::body::Bytes, std::io::Error>>(4);
    tokio::spawn(async move {
        use tokio::io::AsyncReadExt;
        let mut file = file;
        let mut buf = vec![0u8; 256 * 1024];
        loop {
            match file.read(&mut buf).await {
                Ok(0) => break,
                Ok(n) => {
                    if tx
                        .send(Ok(axum::body::Bytes::copy_from_slice(&buf[..n])))
                        .await
                        .is_err()
                    {
                        break; // 客户端断开：停止读盘
                    }
                }
                Err(err) => {
                    let _ = tx.send(Err(err)).await;
                    break;
                }
            }
        }
    });
    (
        [
            (header::CONTENT_TYPE, artifact.media_type.clone()),
            (
                header::CONTENT_DISPOSITION,
                tasks::content_disposition(&artifact.filename),
            ),
        ],
        axum::body::Body::from_stream(tokio_stream::wrappers::ReceiverStream::new(rx)),
    )
        .into_response()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pg_触发器定义能取出表引用() {
        assert_eq!(
            pg_trigger_table_ref(
                "CREATE TRIGGER trg AFTER INSERT ON public.orders FOR EACH ROW EXECUTE FUNCTION f()"
            )
            .as_deref(),
            Some("public.orders")
        );
        // 语句级触发器没有 FOR EACH，终止标记是 EXECUTE
        assert_eq!(
            pg_trigger_table_ref(
                "CREATE TRIGGER trg AFTER INSERT ON \"My Schema\".\"Orders\" EXECUTE FUNCTION f()"
            )
            .as_deref(),
            Some("\"My Schema\".\"Orders\"")
        );
        // 解析不出来必须返回 None，让调用方不写 DROP（写错 SQL 更糟）
        assert_eq!(pg_trigger_table_ref("CREATE TRIGGER trg AFTER INSERT"), None);
    }

    fn merge(stmts: &[&str], kind: &str) -> Vec<String> {
        merge_single_row_inserts(stmts.iter().map(|s| s.to_string()).collect(), kind).0
    }

    #[test]
    fn 同前缀的单行insert会合并成一条多值语句() {
        let out = merge(
            &[
                "drop table if exists t",
                "insert into t (a, b) values (1, 2)",
                "insert into t (a, b) values (3, 4)",
                "insert into t (a, b) values (5, 6)",
                "create index i on t (a)",
            ],
            "mysql",
        );
        assert_eq!(out.len(), 3, "三条 INSERT 应合成一条：{out:?}");
        assert_eq!(out[1], "insert into t (a, b) values (1, 2), (3, 4), (5, 6)");
        assert_eq!(out[2], "create index i on t (a)");
    }

    #[test]
    fn 不同表或不同列不合并() {
        let out = merge(
            &[
                "insert into t (a) values (1)",
                "insert into u (a) values (2)",
                "insert into t (b) values (3)",
            ],
            "mysql",
        );
        assert_eq!(out.len(), 3, "{out:?}");
    }

    #[test]
    fn 带后缀的insert原样执行() {
        let out = merge(
            &[
                "insert into t (a) values (1) on duplicate key update a = 2",
                "insert into t (a) values (3) on duplicate key update a = 4",
            ],
            "mysql",
        );
        assert_eq!(out.len(), 2, "{out:?}");
        assert!(out[0].contains("on duplicate key update"));
    }

    #[test]
    fn insert_select与字面量里的values都不合并() {
        let out = merge(
            &[
                "insert into t (a) select a from s",
                "insert into t (a) values ('x values (1) y')",
                "insert into t (a) values ('it''s (2)')",
            ],
            "mysql",
        );
        // 第三条形状干净，但它前面那条也是可合并形状 ⇒ 两条会合并，select 那条独立
        assert_eq!(out[0], "insert into t (a) select a from s");
        assert_eq!(out.len(), 2, "{out:?}");
        assert_eq!(
            out[1],
            "insert into t (a) values ('x values (1) y'), ('it''s (2)')"
        );
    }

    #[test]
    fn 单条超过一千行会分条() {
        let stmts: Vec<String> = (0..1200)
            .map(|i| format!("insert into t (a) values ({i})"))
            .collect();
        let (out, flags) = merge_single_row_inserts(stmts, "mysql");
        assert_eq!(out.len(), 2, "1200 行应拆成 1000 + 200：{}", out.len());
        assert!(flags.iter().all(|flag| *flag), "两条都是合并出来的批");
        assert!(out[0].ends_with("(999)"), "{}", &out[0][out[0].len() - 20..]);
        assert!(out[1].ends_with("(1199)"));
    }

    #[test]
    fn oracle与达梦不合并() {
        for kind in ["oracle", "dm"] {
            let out = merge(
                &["insert into t (a) values (1)", "insert into t (a) values (2)"],
                kind,
            );
            assert_eq!(out.len(), 2, "{kind} 不支持多行 values");
        }
    }
}
