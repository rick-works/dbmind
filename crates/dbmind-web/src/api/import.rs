//! `/api/{m}/import/*` —— 文件导入（CSV / JSON → 表）。
//!
//! ## 流程与三个约定
//!
//! `POST {m}/import/{id}`（multipart，字段名 `file`）→ `{taskId}` → 轮询进度 → 可取消。
//! 请求线程只做「解析 + 校验」这件事，**写入放到任务里**：几十万行的插入要几十秒，
//! 让它占着一个 HTTP 连接（还得担心网关超时）不如立刻返回 taskId。
//!
//! 1. **解析失败在 HTTP 阶段就报**。文件不是 CSV、表头为空、没带 file 字段 ——
//!    这些都是「调用方立刻能改」的问题，应该以 400 + 一句人话出现，
//!    而不是变成一个「任务失败」让用户去猜是哪一步错了。
//! 2. **空单元格 = NULL**（不是空串）。CSV 里 `a,,c` 的中间那格语义上就是「没有值」，
//!    写成 `''` 会污染判空逻辑（`where col is null` 再也查不到）。
//! 3. **多行 VALUES 只在支持的方言上用**。Oracle/DB2/Derby 不支持
//!    `values (...),(...)`，对它们退化成一行一条 —— 慢，但正确；
//!    反过来「统一都用多行」会在那些库上直接报语法错误。
//!
//! 支持 **CSV / JSON / Excel(.xlsx)** 三种。
//!
//! `.xlsx` 的读取在 `xlsx` 模块（zip + sharedStrings + 单元格类型 + 日期判定），
//! 这里只做与 CSV 一致的收尾 —— 两条路径共用 `assemble`，免得同一个文件格式
//! 在「空表头怎么补」「多一列怎么办」上长出两种行为。
//!
//! `.xls`（2003 的二进制 BIFF 格式）**不在支持范围**：它与 `.xlsx` 是两套东西，
//! 解析它要另写一套记录级解析。收到时会明确说清并给出「另存为 .xlsx 或 CSV」的指引。

use std::collections::HashMap;
use std::path::PathBuf;

use axum::extract::{Multipart, Path, RawQuery, State};
use axum::http::StatusCode;
use axum::Json;
use dbmind_core::{AccessContext, QueryOptions, QueryRequest};
use serde_json::{json, Value};
use tokio::io::{AsyncBufRead, AsyncBufReadExt, AsyncWriteExt, BufReader};

use crate::api::dialect::Dialect;
use crate::api::error::{XError, XResult};
use crate::api::tasks;
use crate::api::{blocking, require_record, safe_file_name, Params};
use crate::AppState;

/// 上传上限。
///
/// axum 默认只收 2 MB，而一个正常的数据文件动辄几十 MB —— 不放大上限，
/// 用户会看到「文件太大」这种莫名其妙的失败。但也不能不设上限：
/// 那样任何请求都能把进程内存吃光。
/// 2026-12-04：用户实测 341 MB 的整库 dump 也想走「数据导入」，256 MB 会在
/// 读取前就被 413 掐断（浏览器只显示「HTTP 413」，与「运行 SQL 文件」当初的
/// 症状一样）。与 run-file 的 `RUN_FILE_LIMIT` 对齐到 1 GB；再大要走备份还原。
pub const IMPORT_LIMIT: usize = 1024 * 1024 * 1024;

/// 每批写入多少行（一条语句塞多少行）。
const BATCH_ROWS: usize = 200;

/// 上传临时文件的守卫。凡是没走到「任务接管」就报错的路径，文件都必须删掉，
/// 否则工作目录会被半截 CSV 慢慢填满（大文件一次就是几百 MB）。
struct UploadFile(PathBuf);

impl Drop for UploadFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// 导入数据从哪来。CSV 边读边写，JSON/XLSX 仍用原解析器一次读进来。
enum ImportSource {
    Csv {
        file: UploadFile,
        columns: Vec<String>,
        total: i64,
    },
    Memory {
        columns: Vec<String>,
        rows: Vec<Vec<Option<String>>>,
        total: i64,
    },
}

impl ImportSource {
    fn columns(&self) -> &[String] {
        match self {
            Self::Csv { columns, .. } | Self::Memory { columns, .. } => columns,
        }
    }

    fn total(&self) -> i64 {
        match self {
            Self::Csv { total, .. } | Self::Memory { total, .. } => *total,
        }
    }
}

/// `POST /api/{m}/import/{id}` —— 提交导入。
pub async fn start(
    State(state): State<AppState>,
    Path(id): Path<String>,
    RawQuery(raw): RawQuery,
    mut multipart: Multipart,
) -> XResult<Json<Value>> {
    let params = Params::parse(raw.as_deref());
    let mut database = params.get("database").unwrap_or_default();
    let mut table = params.get("table").unwrap_or_default();
    let mut mode = params.get("mode").unwrap_or_else(|| "append".to_string());
    if !matches!(mode.as_str(), "append" | "overwrite" | "create") {
        return Err(XError::bad_request(format!(
            "不支持的导入模式 {mode}（可选 append / overwrite / create）"
        )));
    }
    let mut filename = String::new();
    let mut saved: Option<(PathBuf, u64)> = None;
    let mut head = Vec::with_capacity(4096);

    while let Some(mut field) = multipart
        .next_field()
        .await
        .map_err(|e| XError::bad_request(format!("解析上传表单失败：{e}")))?
    {
        let name = field.name().unwrap_or_default().to_string();
        let file_name = field.file_name().map(str::to_string);
        if name == "file" {
            // 表单里出现第二个 file 字段：前一个删掉，别留孤儿文件
            if let Some((prev, _)) = saved.take() {
                let _ = tokio::fs::remove_file(&prev).await;
            }
            filename = file_name.unwrap_or_default();
            let dir = dbmind_core::paths::work_dir().join("import");
            dbmind_core::paths::ensure_dir(&dir)?;
            let path = dir.join(format!(
                "{}_{}",
                tasks::stamp(),
                safe_file_name(
                    if filename.is_empty() {
                        "upload"
                    } else {
                        &filename
                    },
                    "upload",
                )
            ));
            let mut file = tokio::fs::File::create(&path)
                .await
                .map_err(|e| XError::internal(format!("保存上传文件失败：{e}")))?;
            let mut total = 0u64;
            // 边收边落盘：几百 MB 的文件不再整包躺在内存里，也不用等全部传完
            // 才知道格式对不对。留下开头几字节供 JSON 内容嗅探。
            let result: XResult<()> = async {
                loop {
                    let chunk = field
                        .chunk()
                        .await
                        .map_err(|e| XError::bad_request(format!("读取上传内容失败：{e}")))?;
                    let Some(chunk) = chunk else { break };
                    if head.len() < 4096 {
                        let take = chunk.len().min(4096 - head.len());
                        head.extend_from_slice(&chunk[..take]);
                    }
                    total = total.saturating_add(chunk.len() as u64);
                    if total > IMPORT_LIMIT as u64 {
                        return Err(XError::new(
                            StatusCode::PAYLOAD_TOO_LARGE,
                            format!("文件超过 {} MB 的导入上限", IMPORT_LIMIT / 1024 / 1024),
                        ));
                    }
                    file.write_all(&chunk)
                        .await
                        .map_err(|e| XError::internal(format!("保存上传文件失败：{e}")))?;
                }
                file.flush()
                    .await
                    .map_err(|e| XError::internal(format!("保存上传文件失败：{e}")))?;
                Ok(())
            }
            .await;
            drop(file);
            if let Err(err) = result {
                let _ = tokio::fs::remove_file(&path).await;
                return Err(err);
            }
            saved = Some((path, total));
        } else {
            // 无论要不要这个字段，都必须把它读完 —— 否则后续字段读不到（流式解析）
            let data = field
                .bytes()
                .await
                .map_err(|e| XError::bad_request(format!("读取上传内容失败：{e}")))?;
            match name.as_str() {
                "database" => database = String::from_utf8_lossy(&data).trim().to_string(),
                "table" => table = String::from_utf8_lossy(&data).trim().to_string(),
                "mode" => {
                    let value = String::from_utf8_lossy(&data).trim().to_string();
                    if !value.is_empty() {
                        mode = value;
                    }
                }
                _ => {}
            }
        }
    }

    // mode 也可能在 multipart 表单里（而不只是 query）传来，这里再校验一次。
    if !matches!(mode.as_str(), "append" | "overwrite" | "create") {
        return Err(XError::bad_request(format!(
            "不支持的导入模式 {mode}（可选 append / overwrite / create）"
        )));
    }
    let (path, size) =
        saved.ok_or_else(|| XError::bad_request("没有收到上传文件（multipart 的文件字段名应为 file）"))?;
    if size == 0 {
        let _ = tokio::fs::remove_file(&path).await;
        return Err(XError::bad_request("上传的文件是空的"));
    }
    if table.trim().is_empty() {
        table = table_from_filename(&filename)
            .ok_or_else(|| XError::bad_request("无法从文件名推断目标表名，请显式传 table 参数"))?;
    }
    let upload = UploadFile(path);
    let parser = select_parser(&filename, &head)
        .ok_or_else(|| XError::bad_request("无法识别导入文件格式"))?;
    if let Some(message) = parser.unsupported {
        return Err(XError::bad_request(message));
    }

    let source = if parser.streamable {
        let (columns, total) = inspect_csv_file(&upload.0).await?;
        ImportSource::Csv {
            file: upload,
            columns,
            total,
        }
    } else {
        let bytes = tokio::fs::read(&upload.0)
            .await
            .map_err(|e| XError::internal(format!("读取上传文件失败：{e}")))?;
        drop(upload);
        let parsed = (parser.parse)(&bytes)?;
        let total = parsed.rows.len() as i64;
        if total == 0 {
            return Err(XError::bad_request("文件里没有数据行（只有表头）"));
        }
        ImportSource::Memory {
            columns: parsed.columns,
            rows: parsed.rows,
            total,
        }
    };

    let record = require_record(&state, &id).await?;
    let label = record.config.name.clone();
    let registry = state.tasks.clone();
    let task = registry.spawn("import", "imp_", move |task| {
        let state = state.clone();
        let id = id.clone();
        async move {
            let total = source.total();
            task.set_total(total);
            task.step(format!("开始导入 {total} 行到 {table}"));

            let record = require_record(&state, &id).await.map_err(|e| e.message)?;
            let dialect = Dialect::new(record.kind());
            let target_name = dialect.quote(&table);
            let columns = source.columns().to_vec();
            let column_list = columns
                .iter()
                .map(|name| dialect.quote(name))
                .collect::<Vec<_>>()
                .join(", ");

            if mode == "create" {
                let ddl = create_from_csv_sql(&dialect, &target_name, &columns);
                task.step(format!("建表（若不存在）：{table}"));
                run_sql(&state, &id, &database, &ddl)
                    .await
                    .map_err(|err| err.message)?;
            }
            if mode == "overwrite" {
                task.step(format!("清空目标表 {table}"));
                run_sql(&state, &id, &database, &format!("delete from {target_name}"))
                    .await
                    .map_err(|err| err.message)?;
            }

            // 按目标列类型给字面量：数值列不能加引号（Derby 直接拒），见 target_column_types
            let type_map = target_column_types(&state, &id, &database, &table).await;
            let types: Vec<Option<String>> = columns
                .iter()
                .map(|name| type_map.get(&name.to_ascii_lowercase()).cloned())
                .collect();

            let multi_row = supports_multi_row(dialect);
            let batch = if multi_row { BATCH_ROWS } else { 1 };
            let mut written = 0u64;
            let mut index = 0usize;
            match source {
                ImportSource::Memory { rows, .. } => {
                    while index < rows.len() {
                        // 任务工作体的错误类型是 String（它不该认识 HTTP），所以这里不套 XError
                        task.check_canceled()?;
                        let end = (index + batch).min(rows.len());
                        let chunk = &rows[index..end];
                        write_import_batch(
                            &state,
                            &id,
                            &database,
                            &target_name,
                            &column_list,
                            &types,
                            chunk,
                            dialect,
                            multi_row,
                            index,
                            end,
                        )
                        .await?;
                        written += chunk.len() as u64;
                        index = end;
                        task.set_done(written);
                        task.set_phase(format!("已写入 {written}/{total} 行"));
                        if written % (BATCH_ROWS as u64 * 10) == 0 {
                            task.log(format!("已写入 {written} 行"));
                        }
                    }
                }
                ImportSource::Csv { file, .. } => {
                    // 大 CSV 的边读边写：任何失败路径（含取消）都会把 UploadFile 一起丢掉，
                    // 半截文件不会留在工作目录里。
                    let reader = BufReader::new(
                        tokio::fs::File::open(&file.0)
                            .await
                            .map_err(|e| format!("打开导入文件失败：{e}"))?,
                    );
                    let mut rows = CsvRows::new(reader);
                    // 表头已在 HTTP 阶段取出来建表/推类型，任务端只剩数据行 —— 这里必须丢掉它，
                    // 否则第一行数据会变成 "id,name,note" 这种字面量写进表里。
                    let _header = rows.next_row().await.map_err(|e| e.message)?;
                    let mut buffer: Vec<Vec<Option<String>>> = Vec::with_capacity(batch);
                    loop {
                        task.check_canceled()?;
                        buffer.clear();
                        while buffer.len() < batch {
                            match rows.next_row().await.map_err(|e| e.message)? {
                                Some(row) => buffer.push(align_row(row, columns.len())),
                                None => break,
                            }
                        }
                        if buffer.is_empty() {
                            break;
                        }
                        let end = index + buffer.len();
                        write_import_batch(
                            &state,
                            &id,
                            &database,
                            &target_name,
                            &column_list,
                            &types,
                            &buffer,
                            dialect,
                            multi_row,
                            index,
                            end,
                        )
                        .await?;
                        written += buffer.len() as u64;
                        index = end;
                        task.set_done(written);
                        task.set_phase(format!("已写入 {written}/{total} 行"));
                        if written % (BATCH_ROWS as u64 * 10) == 0 {
                            task.log(format!("已写入 {written} 行"));
                        }
                    }
                }
            }

            let message = format!("导入完成：{written} 行 → {table}（连接 {label}）");
            task.set_message(message.clone());
            Ok(Some(json!({
                "success": true,
                "count": written,
                "table": table,
                "message": message,
                "cancelled": false,
            })))
        }
    });

    Ok(Json(json!({ "success": true, "taskId": task.id })))
}

/// 一批行的写入：两条导入路径（内存 / CSV 流）共用，错误文案也只在一处维护。
#[allow(clippy::too_many_arguments)]
async fn write_import_batch(
    state: &AppState,
    id: &str,
    database: &str,
    target_name: &str,
    column_list: &str,
    types: &[Option<String>],
    chunk: &[Vec<Option<String>>],
    dialect: Dialect,
    multi_row: bool,
    index: usize,
    end: usize,
) -> Result<(), String> {
    let sql = build_insert(target_name, column_list, types, chunk, dialect, multi_row);
    run_sql(state, id, database, &sql).await.map_err(|err| {
        let hint = match explain_failure(&err.message) {
            Some(text) => format!("\n原因：{text}"),
            None => String::new(),
        };
        format!(
            "写入第 {}-{} 行失败：{}{}\n出错语句（截断）：{}",
            index + 1,
            end,
            err.message,
            hint,
            truncate(&sql, 400)
        )
    })
}

/// `GET /api/{m}/import/task/{taskId}` —— 进度。
pub async fn status(State(state): State<AppState>, Path(task_id): Path<String>) -> XResult<Json<Value>> {
    let Some(task) = state.tasks.get(&task_id) else {
        return Ok(Json(json!({
            "success": false,
            "status": "notfound",
            "message": "任务不存在或已过期（任务只保留 30 分钟）",
        })));
    };
    let mut view = task.snapshot();
    view["success"] = json!(true);
    // 导入没有产物文件，但结果的形状必须与上游一致（前端读 result.count 显示「写入多少行」）
    view["result"] = task.result().unwrap_or_else(|| {
        let canceled = task.is_canceled();
        json!({
            "success": false,
            "count": task.done(),
            "message": if canceled { "已取消" } else { "进行中" },
            "cancelled": canceled,
        })
    });
    Ok(Json(view))
}

/// `POST /api/{m}/import/cancel/{taskId}` —— 请求取消。
pub async fn cancel(State(state): State<AppState>, Path(task_id): Path<String>) -> XResult<Json<Value>> {
    match state.tasks.get(&task_id) {
        Some(task) => {
            task.cancel();
            Ok(Json(
                json!({ "success": true, "message": "已请求取消，当前批次写完后停止" }),
            ))
        }
        None => Ok(Json(json!({ "success": false, "message": "任务不存在或已过期" }))),
    }
}

// ------------------------------------------------------------------ 执行

async fn run_sql(state: &AppState, conn: &str, database: &str, sql: &str) -> Result<(), XError> {
    let target = crate::api::scope::resolve(state, conn, database).await?;
    crate::api::driver::ensure_for_connection(state, &target).await?;
    let engine = state.engine();
    let request = QueryRequest {
        schema: None,
        read_only: None,
        connection: target,
        sql: sql.to_string(),
        options: QueryOptions {
            max_rows: 1,
            timeout_ms: 300_000,
        },
        execution_id: None,
        session: Some("internal:browse".to_string()),
        // 导入是界面功能驱动的批量写入（不是编辑器里的 SQL）：不进查询历史 ——
        // 一次导入几十批，进历史等于把「最近查询」刷掉
        internal: true,
    };
    blocking(move || engine.execute(request, AccessContext::Web)).await?;
    Ok(())
}

/// 这个方言支持 `values (...),(...)` 多行插入吗？
///
/// 判断收在 `DialectOps::supports_multi_row_insert()`：这里原来是一份 20 个品牌的
/// 白名单，与造数侧（13 个）和备份侧（「非 oracle/dm」黑名单）三份口径互不相同。
fn supports_multi_row(dialect: Dialect) -> bool {
    dialect.supports_multi_row_insert()
}

/// 「导入时自动建表」的 DDL。
///
/// 通用方言：所有列建成 `text`（导入只做文本搬运，类型交给用户事后改）。
/// **Doris / StarRocks / SelectDB 不能这样建**：它们要求 OLAP 表是 KEY 模型，且
/// **第一列不能是 STRING**（2026-11-17 真机：`The olap table first column could not be
/// float, double, string or array, struct, map, please use decimal or varchar instead.`）。
/// 所以第一列落成 `varchar(64)` 并当 KEY，其余仍是 `text`，再补齐 `DISTRIBUTED` 与
/// `replication_num`（单 BE 集群默认 3 会直接报错）。KEY 子句与建表保持同一套口径：
/// StarRocks 用 PRIMARY KEY（它的 UNIQUE KEY 表不支持 UPDATE），其余用 UNIQUE KEY。
fn create_from_csv_sql(dialect: &Dialect, table: &str, columns: &[String]) -> String {
    let quoted: Vec<String> = columns.iter().map(|name| dialect.quote(name)).collect();
    let key = dialect.kind.key();
    let doris_family = matches!(key, "doris" | "starrocks" | "selectdb");
    if !doris_family || quoted.is_empty() {
        let cols: Vec<String> = quoted.iter().map(|q| format!("{q} text")).collect();
        return format!("create table if not exists {table} ({})", cols.join(", "));
    }
    let first = &quoted[0];
    let mut cols = vec![format!("{first} varchar(64)")];
    cols.extend(quoted.iter().skip(1).map(|q| format!("{q} text")));
    let clause = if key == "starrocks" {
        "PRIMARY KEY"
    } else {
        "UNIQUE KEY"
    };
    format!(
        "create table if not exists {table} (\n{}\n)\n{clause}({first})\n\
         DISTRIBUTED BY HASH({first}) BUCKETS 1\nPROPERTIES(\"replication_num\" = \"1\")",
        cols.join(",\n")
    )
}

/// 拼插入语句。
///
/// `multi_row=false` 时调用方保证只传一行：内核一次只执行一条语句，
/// 拼多条进去只会执行第一条 —— 那是**静默丢数据**，比报错坏得多。
fn build_insert(
    table: &str,
    column_list: &str,
    types: &[Option<String>],
    rows: &[Vec<Option<String>>],
    dialect: Dialect,
    multi_row: bool,
) -> String {
    let tuple = |cells: &Vec<Option<String>>| {
        let values: Vec<String> = cells
            .iter()
            .enumerate()
            .map(|(index, cell)| match cell {
                None => "null".to_string(),
                Some(text) => {
                    let target_type = types.get(index).and_then(|ty| ty.as_deref());
                    literal_for_text(text, target_type, dialect)
                }
            })
            .collect();
        format!("({})", values.join(", "))
    };
    let head = format!("insert into {table} ({column_list}) values ");
    if multi_row {
        let tuples: Vec<String> = rows.iter().map(tuple).collect();
        format!("{head}{}", tuples.join(", "))
    } else {
        let first = rows.first().map(tuple).unwrap_or_else(|| "(null)".to_string());
        format!("{head}{first}")
    }
}

/// 目标表的列类型（小写列名 → 类型名）。
///
/// 导入文件里的值天然都是文本，不能一律加引号：Derby 不做隐式转换
/// （`Columns of type 'INTEGER' cannot hold values of type 'CHAR'`，真机 3 行全失败）。
/// 取列元数据只为「按类型给字面量」，取不到就退回原来的全字符串写法（对多数库仍然可用）。
async fn target_column_types(
    state: &AppState,
    id: &str,
    database: &str,
    table: &str,
) -> HashMap<String, String> {
    // 方言按连接自身类型定（import 的 URL 前缀是模块名，Doris 走的是 mysql 前缀，不能按前缀猜）
    let Ok((_, dialect)) = crate::api::meta::ctx_of(state, id).await else {
        return HashMap::new();
    };
    let Ok(target) = crate::api::scope::resolve(state, id, database).await else {
        return HashMap::new();
    };
    let (_, schema) = crate::api::meta::split_db_schema(database, &dialect);
    let engine = state.engine();
    let table_owned = table.to_string();
    let columns =
        blocking(move || engine.list_columns_fresh_in(&target, &table_owned, schema.as_deref())).await;
    match columns {
        Ok(list) => list
            .into_iter()
            .filter_map(|column| column.type_name.map(|ty| (column.name.to_ascii_lowercase(), ty)))
            .collect(),
        // 元数据拿不到不该让导入直接失败（有的类型对当前账号隐藏系统视图）——
        // 退回文本字面量，让数据库自己判断能不能转换
        Err(_) => HashMap::new(),
    }
}

/// 一个**文本**值该写成什么字面量：数值列给裸数字，布尔列给方言认的布尔写法，其余加引号。
fn literal_for_text(text: &str, target_type: Option<&str>, dialect: Dialect) -> String {
    let Some(type_name) = target_type else {
        return dialect.literal(text);
    };
    let trimmed = text.trim();
    if Dialect::is_numeric_type(type_name) && is_numeric_literal(trimmed) {
        return trimmed.to_string();
    }
    if Dialect::is_boolean_type(type_name) {
        let truth = match trimmed.to_ascii_lowercase().as_str() {
            "1" | "t" | "true" | "y" | "yes" => Some(true),
            "0" | "f" | "false" | "n" | "no" => Some(false),
            _ => None,
        };
        if let Some(truth) = truth {
            return dialect.bool_literal(truth).to_string();
        }
    }
    dialect.literal(text)
}

/// 严格一点的「这是个数字」判断：`parse::<f64>` 会接受 `NaN` / `inf`，那是**字符串**而不是
/// SQL 数字字面量；也不收 `1,234`（CSV 里带千分位是文本，硬转成 1234 等于悄悄改数据）。
fn is_numeric_literal(text: &str) -> bool {
    if text.is_empty() {
        return false;
    }
    text.parse::<f64>()
        .map(|value| value.is_finite())
        .unwrap_or(false)
}

fn truncate(text: &str, limit: usize) -> String {
    if text.chars().count() <= limit {
        return text.to_string();
    }
    let head: String = text.chars().take(limit).collect();
    format!("{head}…")
}

/// 给「只有 DBA 读得懂」的数据库报错补一句人话。
///
/// 用户看到的现象只是「导入失败」，很容易以为导入功能坏了；而有些错误其实
/// 与导入的数据完全无关（比如目标表上的触发器把这张表自己锁住了）。这里只补
/// **确实见过、且说清原因就能动手解决**的那几类，不认识的错误原样透传。
fn explain_failure(db_message: &str) -> Option<&'static str> {
    // MySQL 1442：触发器改了「触发它的那张表」。典型写法是 BEFORE INSERT 里
    // 又 `insert into 同一张表 select ...`（建触发器时不报错），此后**任何**
    // INSERT 都会被数据库拒掉 —— 与导入的文件、列、行数都无关。
    if db_message.contains("errorCode:1442") || db_message.contains("already used by statement which invoked")
    {
        return Some(
            "目标表上有触发器会写回它自己（例如 BEFORE INSERT 里又 insert 同一张表），\
             MySQL 不允许这种自引用（错误 1442）—— 也就是说任何 INSERT 都会被拒，\
             与导入的文件内容无关。处理办法二选一：\
             ① 在左侧树「Triggers」里删掉该触发器；\
             ② 在 SQL 编辑器里执行 drop trigger 库名.触发器名。删掉后再导入即可。",
        );
    }
    None
}

// ------------------------------------------------------------------ 解析

/// 解析结果：表头 + 数据行（`None` = NULL）。
struct Parsed {
    columns: Vec<String>,
    rows: Vec<Vec<Option<String>>>,
}

impl std::fmt::Debug for Parsed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Parsed")
            .field("columns", &self.columns)
            .field("rows", &self.rows.len())
            .finish()
    }
}

/// 一种导入格式：怎么认出它、怎么解析。
///
/// 原先是一个 `if/else` 链（`.xlsx` → `.xls` 报错 → `.json` 或看起来像 JSON → CSV 兜底），
/// 新增一种格式要往中间插一行，而且「按扩展名认」与「按内容猜」两件事混在条件里看不出来。
/// 表里把它们拆成两个字段，顺序即优先级。
struct FileParser {
    /// 认领用的扩展名（小写、带点）。空串表示「兜底，谁都不要的给它」。
    extensions: &'static [&'static str],
    /// 扩展名不认识时按**内容**猜（只有 JSON 这么做：它自带 `{` / `[` 开头）。
    sniff: fn(&[u8]) -> bool,
    parse: fn(&[u8]) -> XResult<Parsed>,
    /// 认出来了但暂时不支持时的说明（`None` = 直接解析）。
    unsupported: Option<&'static str>,
    /// 能否边读边写（只有 CSV 是逐行格式；JSON / xlsx 需要整份结构）。
    streamable: bool,
}

/// 解析器优先级表：前面认领走的，后面不再看。
const PARSERS: &[FileParser] = &[
    FileParser {
        extensions: &[".xlsx"],
        sniff: |_| false,
        parse: parse_xlsx,
        unsupported: None,
        streamable: false,
    },
    FileParser {
        extensions: &[".xls"],
        sniff: |_| false,
        parse: parse_csv,
        // `.xls` 是 2003 的二进制格式（BIFF），与 `.xlsx`（zip + XML）是两套完全不同的东西：
        // 解析它得另写一套记录级解析。如实说清，并给出可执行的替代做法。
        unsupported: Some(
            "`.xls`（Excel 2003 二进制格式）尚未支持：请在 Excel 里「另存为 .xlsx 或 CSV」再导入",
        ),
        streamable: false,
    },
    FileParser {
        extensions: &[".json"],
        sniff: looks_like_json,
        parse: parse_json,
        unsupported: None,
        streamable: false,
    },
    // CSV 是兜底：不认识的扩展名（`.txt`、无后缀、手工改过的名字）都按 CSV 试一次
    FileParser {
        extensions: &[".csv", ".txt", ""],
        sniff: |_| false,
        parse: parse_csv,
        unsupported: None,
        streamable: true,
    },
];

/// 按文件名 + 开头几字节挑解析器。上传先落盘后，不能把整个文件读进来再嗅探，
/// 所以这里只收一个 head（`parse_file` 仍传整份内容）。
fn select_parser(filename: &str, head: &[u8]) -> Option<&'static FileParser> {
    let lower = filename.to_ascii_lowercase();
    for parser in PARSERS {
        let by_extension = parser
            .extensions
            .iter()
            .any(|ext| !ext.is_empty() && lower.ends_with(ext));
        // 空扩展名是「兜底」（CSV），不认识的文件名一律落到它，不能继续往下走
        let fallback = parser.extensions.iter().any(|ext| ext.is_empty());
        if by_extension || fallback || (parser.sniff)(head) {
            return Some(parser);
        }
    }
    None
}

#[cfg(test)]
fn parse_file(filename: &str, bytes: &[u8]) -> XResult<Parsed> {
    let parser = select_parser(filename, bytes)
        .ok_or_else(|| XError::bad_request("无法识别导入文件格式"))?;
    if let Some(message) = parser.unsupported {
        return Err(XError::bad_request(message));
    }
    (parser.parse)(bytes)
}

/// `.xlsx` 解析：zip / XML 的细节都在 `xlsx` 模块里，这里只做与 CSV 一致的收尾。
fn parse_xlsx(bytes: &[u8]) -> XResult<Parsed> {
    assemble(crate::api::xlsx::parse(bytes)?, "xlsx")
}

fn looks_like_json(bytes: &[u8]) -> bool {
    matches!(first_meaningful_byte(bytes), Some(b'{') | Some(b'['))
}

fn first_meaningful_byte(bytes: &[u8]) -> Option<u8> {
    let bytes = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
    bytes.iter().copied().find(|byte| !byte.is_ascii_whitespace())
}

type CsvRecord = Vec<Option<String>>;

/// CSV 的逐字符状态机。与 `parse_csv` 同一套规则（RFC 4180、双引号转义、
/// `\r` 忽略、空单元格 = NULL），但每次只吃一个字符，好让大文件分批读。
#[derive(Default)]
struct CsvState {
    record: CsvRecord,
    field: String,
    quoted: bool,
    has_field: bool,
    /// 引号刚闭合，下一个字符若是 `"` 则按转义的引号重新进入引用态
    pending_quote: bool,
}

impl CsvState {
    fn push(&mut self, c: char) -> XResult<Option<CsvRecord>> {
        if self.pending_quote {
            self.pending_quote = false;
            if c == '"' {
                self.field.push('"');
                self.quoted = true;
                return Ok(None);
            }
        }
        if self.quoted {
            if c == '"' {
                self.quoted = false;
                self.pending_quote = true;
            } else {
                self.field.push(c);
            }
            return Ok(None);
        }
        match c {
            '"' if self.field.is_empty() => {
                self.quoted = true;
                self.has_field = true;
                Ok(None)
            }
            ',' => {
                self.record.push(none_if_empty(std::mem::take(&mut self.field)));
                self.has_field = false;
                Ok(None)
            }
            '\r' => Ok(None),
            '\n' => {
                if self.has_field || !self.record.is_empty() || !self.field.is_empty() {
                    self.record.push(none_if_empty(std::mem::take(&mut self.field)));
                    self.has_field = false;
                    Ok(Some(std::mem::take(&mut self.record)))
                } else {
                    Ok(None)
                }
            }
            other => {
                self.field.push(other);
                self.has_field = true;
                Ok(None)
            }
        }
    }

    fn finish(&mut self) -> XResult<Option<CsvRecord>> {
        if self.quoted {
            return Err(XError::bad_request("CSV 里有没闭合的引号"));
        }
        if self.has_field || !self.record.is_empty() || !self.field.is_empty() {
            self.record.push(none_if_empty(std::mem::take(&mut self.field)));
            self.has_field = false;
            return Ok(Some(std::mem::take(&mut self.record)));
        }
        Ok(None)
    }
}

/// 从 `AsyncBufRead` 上逐行喂给状态机；字段里带换行时，`quoted` 会跨行保持，
/// 因此这里按行读、按字符解析，既有流式内存占用，又不会把带换行的字段切断。
struct CsvRows<R> {
    reader: R,
    state: CsvState,
    line: Vec<u8>,
    first_line: bool,
}

impl<R: AsyncBufRead + Unpin> CsvRows<R> {
    fn new(reader: R) -> Self {
        Self {
            reader,
            state: CsvState::default(),
            line: Vec::with_capacity(8192),
            first_line: true,
        }
    }

    async fn next_row(&mut self) -> XResult<Option<CsvRecord>> {
        loop {
            self.line.clear();
            let n = self
                .reader
                .read_until(b'\n', &mut self.line)
                .await
                .map_err(|e| XError::bad_request(format!("读取 CSV 失败：{e}")))?;
            if n == 0 {
                return self.state.finish();
            }
            let text = String::from_utf8_lossy(&self.line);
            let text = if self.first_line {
                self.first_line = false;
                text.strip_prefix('\u{feff}').unwrap_or(&text)
            } else {
                &text
            };
            for c in text.chars() {
                if let Some(row) = self.state.push(c)? {
                    // 与 assemble 一致：整行都是空单元格的行跳过，不当数据行。
                    if row.iter().any(Option::is_some) {
                        return Ok(Some(row));
                    }
                }
            }
        }
    }
}

/// HTTP 阶段只做轻量校验：表头、行数、引号闭合都在这里查完，失败仍是 400。
async fn inspect_csv_file(path: &PathBuf) -> XResult<(Vec<String>, i64)> {
    let file = tokio::fs::File::open(path)
        .await
        .map_err(|e| XError::internal(format!("读取上传文件失败：{e}")))?;
    let mut rows = CsvRows::new(BufReader::new(file));
    let mut columns: Option<Vec<String>> = None;
    let mut total = 0i64;
    while let Some(row) = rows.next_row().await? {
        if columns.is_none() {
            columns = Some(header_columns(row)?);
        } else {
            total += 1;
        }
    }
    let columns = columns.ok_or_else(|| XError::bad_request("CSV 是空的（连表头都没有）"))?;
    if total == 0 {
        return Err(XError::bad_request("文件里没有数据行（只有表头）"));
    }
    Ok((columns, total))
}

fn header_columns(row: CsvRecord) -> XResult<Vec<String>> {
    let columns: Vec<String> = row
        .into_iter()
        .enumerate()
        .map(|(i, cell)| cell.unwrap_or_else(|| format!("column_{}", i + 1)))
        .collect();
    if columns.iter().all(|name| name.trim().is_empty()) {
        return Err(XError::bad_request("CSV 首行（表头）是空的"));
    }
    Ok(columns)
}

fn align_row(mut row: CsvRecord, width: usize) -> CsvRecord {
    row.truncate(width);
    while row.len() < width {
        row.push(None);
    }
    row
}

/// 从文件名推断表名（`orders_2026.csv` → `orders_2026`）。
fn table_from_filename(filename: &str) -> Option<String> {
    let stem = std::path::Path::new(filename)
        .file_stem()
        .map(|stem| stem.to_string_lossy().to_string())?;
    let cleaned = stem.trim();
    if cleaned.is_empty() {
        None
    } else {
        Some(cleaned.to_string())
    }
}

/// CSV 解析（RFC 4180：引号包裹、双引号转义、字段内可有换行）。
///
/// 手写而不是拉一个 crate：这里只需要「读成字符串矩阵」这一件事，
/// 引号状态机不过几十行，而多数 CSV crate 对「空字段 vs NULL」的语义各有主张。
fn parse_csv(bytes: &[u8]) -> XResult<Parsed> {
    let text = String::from_utf8_lossy(bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes));
    let mut records: Vec<Vec<Option<String>>> = Vec::new();
    let mut record: Vec<Option<String>> = Vec::new();
    let mut field = String::new();
    let mut quoted = false;
    let mut has_field = false;
    let mut chars = text.chars().peekable();

    while let Some(c) = chars.next() {
        if quoted {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    field.push('"');
                    chars.next();
                } else {
                    quoted = false;
                }
            } else {
                field.push(c);
            }
            continue;
        }
        match c {
            '"' if field.is_empty() => {
                quoted = true;
                has_field = true;
            }
            ',' => {
                record.push(none_if_empty(std::mem::take(&mut field)));
                has_field = false;
            }
            '\r' => {}
            '\n' => {
                if has_field || !record.is_empty() || !field.is_empty() {
                    record.push(none_if_empty(std::mem::take(&mut field)));
                    records.push(std::mem::take(&mut record));
                }
                has_field = false;
            }
            other => {
                field.push(other);
                has_field = true;
            }
        }
    }
    if quoted {
        return Err(XError::bad_request("CSV 里有没闭合的引号"));
    }
    if has_field || !record.is_empty() || !field.is_empty() {
        record.push(none_if_empty(field));
        records.push(record);
    }

    assemble(records, "CSV")
}

/// 各格式共用的收尾：跳空行 → 首行当表头 → 空表头补 `column_N` → 行对齐。
///
/// 抽出来是因为 CSV 与 xlsx 的**行为必须一致**：两条路径各写一遍，
/// 迟早长出「CSV 给空表头补 column_N、xlsx 不补」这种只在一边出现的差异。
fn assemble(records: Vec<Vec<Option<String>>>, what: &str) -> XResult<Parsed> {
    let mut records = records.into_iter().filter(|row| row.iter().any(Option::is_some));
    let header = records
        .next()
        .ok_or_else(|| XError::bad_request(format!("{what} 是空的（连表头都没有）")))?;
    let columns: Vec<String> = header
        .into_iter()
        .enumerate()
        .map(|(index, cell)| cell.unwrap_or_else(|| format!("column_{}", index + 1)))
        .collect();
    if columns.iter().all(|name| name.trim().is_empty()) {
        return Err(XError::bad_request(format!("{what} 首行（表头）是空的")));
    }
    let rows = records
        .map(|mut row| {
            // 列数对齐：多出来的截掉，少的补 NULL（否则插入语句的列数与值数对不上）
            row.truncate(columns.len());
            while row.len() < columns.len() {
                row.push(None);
            }
            row
        })
        .collect();
    Ok(Parsed { columns, rows })
}

fn none_if_empty(value: String) -> Option<String> {
    if value.is_empty() {
        None
    } else {
        Some(value)
    }
}

/// JSON 解析：`[{...}, {...}]`。
fn parse_json(bytes: &[u8]) -> XResult<Parsed> {
    let text = String::from_utf8_lossy(bytes);
    let value: Value =
        serde_json::from_str(&text).map_err(|e| XError::bad_request(format!("JSON 解析失败：{e}")))?;
    let items = match value {
        Value::Array(items) => items,
        Value::Object(map) => vec![Value::Object(map)],
        _ => return Err(XError::bad_request("JSON 顶层应该是对象数组")),
    };
    let mut columns: Vec<String> = Vec::new();
    let mut rows: Vec<Vec<Option<String>>> = Vec::new();
    for item in items {
        let object = match item {
            Value::Object(object) => object,
            _ => return Err(XError::bad_request("JSON 数组的元素应该是对象")),
        };
        for key in object.keys() {
            if !columns.contains(key) {
                columns.push(key.clone());
            }
        }
        rows.push(
            columns
                .iter()
                .map(|key| object.get(key).and_then(json_cell))
                .collect(),
        );
    }
    if columns.is_empty() {
        return Err(XError::bad_request("JSON 里没有可导入的字段"));
    }
    Ok(Parsed { columns, rows })
}

fn json_cell(value: &Value) -> Option<String> {
    match value {
        Value::Null => None,
        Value::String(text) => {
            if text.is_empty() {
                None
            } else {
                Some(text.clone())
            }
        }
        Value::Number(number) => Some(number.to_string()),
        Value::Bool(flag) => Some(flag.to_string()),
        other => Some(other.to_string()),
    }
}

#[cfg(test)]
mod parser_table_tests {
    use super::*;

    fn columns_of(name: &str, bytes: &[u8]) -> Vec<String> {
        parse_file(name, bytes)
            .unwrap_or_else(|err| panic!("{name} 解析失败：{err:?}"))
            .columns
    }

    /// 扩展名 → 解析器 的对应关系必须与搬进表之前一致。
    ///
    /// 认错的表现不是报错，而是「列名变成整行内容」或者「一行数据被当成表头」，
    /// 用户要到字段映射那一步才发现。
    #[test]
    fn 扩展名对应解析器保持不变() {
        let csv = b"id,name\n1,alice\n".as_slice();
        assert_eq!(columns_of("a.csv", csv), vec!["id", "name"]);
        assert_eq!(columns_of("A.CSV", csv), vec!["id", "name"]);
        // .txt / 无后缀 都按 CSV 兜底
        assert_eq!(columns_of("a.txt", csv), vec!["id", "name"]);
        assert_eq!(columns_of("noext", csv), vec!["id", "name"]);

        let json = br#"[{"id":1,"name":"alice"}]"#.as_slice();
        assert_eq!(columns_of("a.json", json), vec!["id", "name"]);
    }

    /// `.xls` 必须给出「另存为 .xlsx」的可执行提示，而不是笼统的解析失败。
    #[test]
    fn xls_给出可执行提示() {
        let err = parse_file("a.xls", b"whatever").unwrap_err();
        let text = format!("{err:?}");
        assert!(text.contains("xlsx") || text.contains("CSV"), "{text}");
    }

    /// 扩展名不认识时按内容嗅探 JSON（用户常把 JSON 存成 .txt）。
    #[test]
    fn 内容嗅探_json() {
        let json = br#"  [{"id":1}]"#.as_slice();
        assert_eq!(columns_of("data_export", json), vec!["id"]);
    }

    /// 每个解析器都得有扩展名或嗅探能力，否则它在表里是死行。
    #[test]
    fn 表里没有死行() {
        for parser in PARSERS {
            let has_ext = parser.extensions.iter().any(|ext| !ext.is_empty());
            // 用函数指针比较判断 sniff 是不是「恒假」的那个
            let has_sniff = (parser.sniff)(b"{}") || (parser.sniff)(b"[]");
            assert!(
                has_ext || has_sniff,
                "有一条解析器既没有扩展名、也不会嗅探内容，永远不会被选中"
            );
            assert!(
                parser.unsupported.is_none() || has_ext,
                "「认出来但不支持」的条目必须靠扩展名认领"
            );
        }
    }

    /// CSV 改成逐行流式后，语义必须和原来的整份解析完全一致：BOM、字段内换行、
    /// 双引号转义、空行过滤、列数对齐都在这一条里对拍。
    #[tokio::test]
    async fn 流式csv与整份解析一致() {
        let bytes = b"\xef\xbb\xbfid,name,note\n1,\"a,b\",\"line1\nline2\"\n2,,say \"\"hi\"\"\n,,\n3,x,y"
            .as_slice();
        let whole = parse_csv(bytes).unwrap();
        let mut rows = CsvRows::new(std::io::Cursor::new(bytes));
        let header = header_columns(rows.next_row().await.unwrap().unwrap()).unwrap();
        let mut data = Vec::new();
        while let Some(row) = rows.next_row().await.unwrap() {
            data.push(align_row(row, header.len()));
        }
        assert_eq!(header, whole.columns);
        assert_eq!(data, whole.rows);
    }

    #[tokio::test]
    async fn 流式csv拒绝没闭合的引号() {
        let rows = CsvRows::new(std::io::Cursor::new(&b"\"id,name\n1,alice"[..]));
        let mut rows = rows;
        let err = rows.next_row().await.unwrap_err();
        assert!(format!("{err:?}").contains("没闭合的引号"));
    }
}
