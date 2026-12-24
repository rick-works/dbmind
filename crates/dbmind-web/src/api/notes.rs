//! 笔记工作区持久化（`/api/notes/*`）。
//!
//! 为什么走后端而不是浏览器存储：桌面版窗口地址是 `http://127.0.0.1:<端口>`，
//! 端口每次启动可能变；localStorage / IndexedDB 按 origin 隔离，换端口后笔记就
//! 「凭空消失」。这里把正文状态落 `app_settings`（`notes.state`），图片附件按 id
//! 落数据目录 `notes-assets/<id>.json` —— 都跟着数据目录走，换端口/清站点数据不丢。
//!
//! 接口：
//! - `GET  /api/notes/state`         → `{ state: string | null }`
//! - `PUT  /api/notes/state` `{ value }` → 覆盖保存
//! - `GET  /api/notes/assets`        → `[{ id, name, type, size, createdAt, dataUrl }]`
//! - `PUT  /api/notes/assets/{id}`   → 保存单张图片（体为完整 asset 对象）
//! - `DELETE /api/notes/assets/{id}` → 删除单张图片（不存在也算成功）

use std::path::PathBuf;

use axum::extract::Path;
use axum::routing::{get, put};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{json, Value};

use crate::api::error::{XError, XResult};
use crate::AppState;

const STATE_KEY: &str = "notes.state";

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/notes/state", get(get_state).put(put_state))
        .route("/api/notes/assets", get(list_assets))
        .route(
            "/api/notes/assets/{id}",
            put(put_asset).delete(delete_asset),
        )
}

fn assets_dir() -> PathBuf {
    dbmind_core::paths::home_dir().join("notes-assets")
}

/// 图片 id 只允许字母数字与 `-` `_`（同时作为文件名，必须挡住路径分隔符与 `..`）
fn asset_id_ok(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 80
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

fn asset_path(id: &str) -> XResult<PathBuf> {
    if !asset_id_ok(id) {
        return Err(XError::bad_request("笔记图片标识不合法"));
    }
    Ok(assets_dir().join(format!("{id}.json")))
}

async fn get_state() -> XResult<Json<Value>> {
    let value = dbmind_core::global_store()
        .and_then(|store| store.get_setting(STATE_KEY).ok().flatten());
    Ok(Json(json!({ "state": value })))
}

#[derive(Deserialize)]
struct StateBody {
    value: String,
}

async fn put_state(Json(body): Json<StateBody>) -> XResult<Json<Value>> {
    let store = dbmind_core::global_store()
        .ok_or_else(|| XError::internal("本地存储尚未就绪，无法保存笔记"))?;
    store
        .set_setting(STATE_KEY, &body.value)
        .map_err(|e| XError::internal(format!("保存笔记失败：{e}")))?;
    Ok(Json(json!({ "ok": true })))
}

async fn list_assets() -> XResult<Json<Value>> {
    let dir = assets_dir();
    let mut out: Vec<Value> = Vec::new();
    let entries = match std::fs::read_dir(&dir) {
        Ok(rd) => rd,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Json(json!([]))),
        Err(e) => return Err(XError::internal(format!("读取笔记图片目录失败：{e}"))),
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("json") {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(&path) else { continue };
        let Ok(item) = serde_json::from_str::<Value>(&text) else { continue };
        if item.is_object() {
            out.push(item);
        }
    }
    out.sort_by(|a, b| {
        let ta = a.get("createdAt").and_then(|v| v.as_i64()).unwrap_or(0);
        let tb = b.get("createdAt").and_then(|v| v.as_i64()).unwrap_or(0);
        ta.cmp(&tb)
    });
    Ok(Json(Value::Array(out)))
}

async fn put_asset(Path(id): Path<String>, Json(mut body): Json<Value>) -> XResult<Json<Value>> {
    let path = asset_path(&id)?;
    let Some(obj) = body.as_object_mut() else {
        return Err(XError::bad_request("图片数据格式不正确"));
    };
    if let Some(existing) = obj.get("id").and_then(|v| v.as_str()) {
        if existing != id {
            return Err(XError::bad_request("图片标识与请求路径不一致"));
        }
    } else {
        obj.insert("id".to_string(), Value::String(id.clone()));
    }
    let data_url = obj.get("dataUrl").and_then(|v| v.as_str()).unwrap_or("");
    if !data_url.starts_with("data:image/") {
        return Err(XError::bad_request("图片内容必须是 data:image 数据"));
    }
    let dir = assets_dir();
    dbmind_core::paths::ensure_dir(&dir).map_err(|e| XError::internal(format!("创建目录失败：{e}")))?;
    let text = serde_json::to_string(&body)
        .map_err(|e| XError::internal(format!("序列化图片失败：{e}")))?;
    std::fs::write(&path, text)
        .map_err(|e| XError::internal(format!("保存图片失败：{e}")))?;
    Ok(Json(json!({ "ok": true, "id": id })))
}

async fn delete_asset(Path(id): Path<String>) -> XResult<Json<Value>> {
    let path = asset_path(&id)?;
    match std::fs::remove_file(&path) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(XError::internal(format!("删除图片失败：{e}"))),
    }
    Ok(Json(json!({ "ok": true })))
}
