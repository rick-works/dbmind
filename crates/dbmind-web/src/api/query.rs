//! `/api/{module}/query/…` —— SQL 执行、多段执行、取消、执行 SQL 文件。
//!
//! 三处与内核语义对齐的关键点：
//!
//! 1. **执行失败返回 200 + `success:false`**，不是 4xx/5xx。上游的结果页要把
//!    数据库端原始错误、耗时、出错语句一起渲染出来；走 HTTP 错误码会让它落到
//!    「网络请求失败」那个分支，用户就看不到真正的原因了。传输层问题才用非 2xx。
//! 2. **多段执行在服务端切句后顺序执行**（`BatchQueryResult`）。内核的安全闸门
//!    **只允许一次一条**（多语句是明确的拒绝项），所以「一次提交多段」只能这么实现 ——
//!    这是刻意的取舍，不是偷懒：放弃那条闸门换来的只是少几次往返。
//! 3. **执行 SQL 文件是有进度的后台任务**，不是一次长请求：文件可能几百条语句，
//!    需要实时日志、可取消。任务存在本进程内（重启即失效，界面会提示任务不存在）。

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use axum::extract::{Path, Query, State};
use axum::Json;
use dbmind_core::{AccessContext, DbMindEngine, QueryOptions, QueryRequest, TxAction};
use serde_json::{json, Value};

use crate::api::error::{XError, XResult};
use crate::api::{blocking, require_record, shape};
use crate::AppState;

/// 编辑器执行的超时（毫秒）：读设置 `query.timeoutSecs`（1..=600，缺省 300 = 5 分钟）。
///
/// 缺省从 120 提到 300：用户实测跑大表时两分钟就够呛（且默认值要与「查询设置」里
/// 显示的 5 分钟一致，否则界面显示与服务端行为各说各话）。
///
/// 为什么从写死 120 秒改成可配：跑大报表/复杂分析的人嫌它不够，误发笛卡尔积的人
/// 又要干等满两分钟 —— 两类用户要的不是同一个数字，那就该放到设置里去。
/// 键名用内核导出的 [`dbmind_core::Store`] 常量，杜绝两边各写一份字符串漂移。
async fn editor_timeout_ms(state: &AppState) -> u64 {
    let engine = state.engine();
    let raw = blocking(move || engine.get_setting(dbmind_core::Store::KEY_QUERY_TIMEOUT))
        .await
        .ok()
        .flatten();
    let secs = raw
        .and_then(|value| value.trim().parse::<u64>().ok())
        .map(|secs| secs.clamp(1, 600))
        .unwrap_or(300);
    secs * 1000
}

/// 全局默认返回行数上限。**0 = 不限制**（缺省 0），非 0 按 100..=1000000 收敛。
///
/// 语义与界面一致（用户要求）：设置里填 0 表示「不限制」，填 N 表示最多 N 行。
/// 「不限制」返回一个**大而安全**的数而不是 `usize::MAX`：内核取数里有
/// `setMaxRows(max_rows + 1)` 这类写法，MAX 会溢出。
///
/// 以前各执行入口各写死一个数字（编辑器 2000、批量 2000、NoSQL 浏览另有自己的），
/// 统一成一个键后：界面请求的 `size` 还会被它再夹一层 —— 分页大小是「想要多少」，
/// 这里是「最多给多少」。
/// 一次读完执行一条查询要用的两个设置：`(行数上限, 超时毫秒)`。
///
/// <p>以前这俩各走一次 `spawn_blocking` + 一次加锁 + 一次 SQLite 查询 —— 「select 1」
/// 这种小查询光固定开销就背着两次线程切换和两次库读。设置一共几十条，一次全读回来的
/// 成本比读两次单键还低。
async fn query_limits(state: &AppState) -> (usize, u64) {
    const UNLIMITED: usize = 1_000_000_000;
    let engine = state.engine();
    let all = blocking(move || engine.all_settings()).await.unwrap_or_default();
    let get = |key: &str| all.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str());
    let cap = get(dbmind_core::Store::KEY_QUERY_MAX_ROWS)
        .and_then(|value| value.trim().parse::<usize>().ok())
        .unwrap_or(0);
    // 0 = 不限制（与界面语义一致）；给一个大而安全的数而不是 MAX，见 max_rows_cap 的说明
    let cap = if cap == 0 {
        UNLIMITED
    } else {
        // 上限与内核硬顶一致（100 万）：界面「每页条数」最大就是 100 万，
        // 这里再夹到 10 万会把用户显式选择的大页悄悄砍掉
        cap.clamp(100, 1_000_000)
    };
    let secs = get(dbmind_core::Store::KEY_QUERY_TIMEOUT)
        .and_then(|value| value.trim().parse::<u64>().ok())
        .map(|secs| secs.clamp(1, 600))
        .unwrap_or(300);
    (cap, secs * 1000)
}

pub(crate) async fn max_rows_cap(state: &AppState) -> usize {
    const UNLIMITED: usize = 1_000_000_000;
    let engine = state.engine();
    let raw = blocking(move || engine.get_setting(dbmind_core::Store::KEY_QUERY_MAX_ROWS))
        .await
        .ok()
        .flatten();
    let n = raw
        .and_then(|value| value.trim().parse::<usize>().ok())
        .unwrap_or(0);
    if n == 0 {
        UNLIMITED
    } else {
        n.clamp(100, 1_000_000)
    }
}

#[derive(Default)]
struct Task {
    status: String,
    done: usize,
    total: usize,
    phase: String,
    message: String,
    canceled: bool,
    logs: Vec<String>,
    /// 日志累计写入条数（单调）。前端按它算差量，不必每轮重建整份日志。
    logs_seq: u64,
    /// 当前正在执行的 executionId —— 取消时用它把在途语句硬中断掉。
    current_execution: Option<String>,
    /// 进入终态的时刻：用来给内存任务表做 TTL/上限清理（磁盘任务文件另有 housekeeping）。
    finished_at: Option<Instant>,
}

fn tasks() -> &'static Mutex<HashMap<String, Task>> {
    static TASKS: OnceLock<Mutex<HashMap<String, Task>>> = OnceLock::new();
    TASKS.get_or_init(|| Mutex::new(HashMap::new()))
}

/// SQL 文件任务保留 10 分钟、最多 100 条：桌面版是长驻进程，
/// 每跑一个几百行的文件就把全部日志永久留在 HashMap 里会单调吃内存。
const SQLFILE_TASK_TTL: Duration = Duration::from_secs(10 * 60);
const SQLFILE_TASK_KEEP: usize = 100;
/// 任务里只留最近 200 条日志：几十万条语句的文件里，每条 OK 都攒着纯属吃内存，
/// 而且状态接口每 500ms 都要把整份日志序列化一遍。seq 单调递增，前端照样能算出差量。
const SQLFILE_LOG_KEEP: usize = 200;

/// 写一条日志（裁剪 + 序号递增都在这里，别让调用点各写一份漏掉 seq）。
fn push_log(task: &mut Task, line: String) {
    task.logs.push(line);
    if task.logs.len() > SQLFILE_LOG_KEEP {
        task.logs.drain(..task.logs.len() - SQLFILE_LOG_KEEP);
    }
    task.logs_seq += 1;
}

static SQLFILE_SEQ: AtomicU64 = AtomicU64::new(0);

/// 毫秒时间戳 + 原子序号 + 语句数：同一毫秒提交两个同长度文件也不会撞 id。
fn sqlfile_task_id(statement_count: usize) -> String {
    let seq = SQLFILE_SEQ.fetch_add(1, Ordering::Relaxed);
    format!("sqlfile_{}_{seq}_{statement_count}", chrono_like_timestamp())
}

/// 在持锁状态下清理终态任务；未结束的任务永不淘汰。
fn prune_tasks_locked(map: &mut HashMap<String, Task>) {
    let now = Instant::now();
    let expired: Vec<String> = map
        .iter()
        .filter(|(_, task)| {
            task.finished_at
                .is_some_and(|at| now.duration_since(at) >= SQLFILE_TASK_TTL)
        })
        .map(|(id, _)| id.clone())
        .collect();
    for id in expired {
        map.remove(&id);
    }
    if map.len() <= SQLFILE_TASK_KEEP {
        return;
    }
    let mut finished: Vec<(Instant, String)> = map
        .iter()
        .filter_map(|(id, task)| task.finished_at.map(|at| (at, id.clone())))
        .collect();
    finished.sort_by_key(|(at, _)| *at);
    let excess = map.len() - SQLFILE_TASK_KEEP;
    for (_, id) in finished.into_iter().take(excess) {
        map.remove(&id);
    }
}

/// 正在执行的多段批次（用批次 executionId 作键）。
fn active_batches() -> &'static Mutex<HashSet<String>> {
    static BATCHES: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();
    BATCHES.get_or_init(|| Mutex::new(HashSet::new()))
}

/// 已收到取消请求、但可能正处在两条语句之间的批次。
fn canceled_batches() -> &'static Mutex<HashSet<String>> {
    static CANCELED: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();
    CANCELED.get_or_init(|| Mutex::new(HashSet::new()))
}

/// 批次登记守卫：`execute_batch` 无论怎么返回（正常结束、提前 `return`、panic 展开）
/// 都会把 id 从 active/canceled 里摘掉。手写在函数尾部做不到这一点 —— 中间任何一个
/// 提前返回或 panic 都会让 id 永远留在集合里。
struct BatchRegistration(Option<String>);

impl BatchRegistration {
    fn new(id: Option<String>) -> Self {
        if let Some(id) = &id {
            active_batches()
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .insert(id.clone());
            canceled_batches()
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .remove(id);
        }
        Self(id)
    }
}

impl Drop for BatchRegistration {
    fn drop(&mut self) {
        if let Some(id) = &self.0 {
            active_batches()
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .remove(id);
            canceled_batches()
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .remove(id);
        }
    }
}

/// 会话亲和键：编辑器**每个标签页**给一个（`ui:tab-xxxx`）⇒ 一个页面一条数据库会话。
///
/// 全部页面共用一把钥匙的后果（真机）：一条会话上同时只跑一条语句，于是任何一个页面上
/// 的慢语句（加索引的 ALTER、大表 count）都会把**其它所有页面**的查询堵在后面 ——
/// 表现为「前一分钟还很快，突然一直转圈」，而且换标签页也没用（实测 `select sleep(6)`
/// 在跑时另一页的 `select 1` 等了 5.8 秒）。
///
/// 前端没传（老版本 / 非编辑器调用）时退回原来的共享键，行为不变。
fn ui_session_key(body: &Value) -> String {
    body.get("session")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|key| !key.is_empty() && key.chars().count() <= 64)
        .map(str::to_string)
        .unwrap_or_else(|| "ui:上游".to_string())
}

fn task_snapshot(task_id: &str) -> XResult<Value> {
    let mut guard = tasks().lock().unwrap_or_else(|e| e.into_inner());
    prune_tasks_locked(&mut guard);
    let task = guard
        .get(task_id)
        .ok_or_else(|| XError::new(axum::http::StatusCode::NOT_FOUND, "任务不存在或已过期"))?;
    Ok(json!({
        "success": true,
        "taskId": task_id,
        "status": task.status,
        "done": task.done,
        "total": task.total,
        "phase": task.phase,
        "message": task.message,
        "canceled": task.canceled,
        "logs": task.logs,
        "logsSeq": task.logs_seq,
    }))
}

/// `POST /api/{m}/query/{id}` —— 执行一条（或用户粘贴的多段）SQL。
pub async fn execute(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(body): Json<Value>,
) -> XResult<Json<Value>> {
    let sql = body
        .get("sql")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    if sql.trim().is_empty() {
        return Err(XError::bad_request("SQL 不能为空"));
    }
    let execution_id = body
        .get("executionId")
        .and_then(Value::as_str)
        .map(str::to_string);
    // 页大小上限与界面下拉同步（末尾三档 20 万 / 50 万 / 100 万）；超限只是夹住、不报错
    let size = body
        .get("size")
        .and_then(Value::as_u64)
        .unwrap_or(2000)
        .clamp(1, 1_000_000) as usize;
    // 页码（从 1 起）。以前只读 size、完全没用 page —— 于是「第 2 页」拿到的还是前 size 行，
    // 界面看着有分页器，点下一页却一直是同一批数据。
    let page = body.get("page").and_then(Value::as_u64).unwrap_or(1).max(1);

    let database = body
        .get("database")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    // 「库.模式」里的模式层：用户在选择器里选了 schema，手写 SQL 也应该在那一层执行
    // （PG 的 search_path / SQL Server 的默认 schema / Oracle 的 current schema）。
    let record = require_record(&state, &id).await?;
    let dialect = crate::api::dialect::Dialect::new(record.kind());
    let (_, schema) = crate::api::meta::split_db_schema(&database, &dialect);

    // 外部 catalog（Doris 的 clickhouse_catalog.oishi_ods 等）不能靠切库实现：
    // JDBC URL 的 database 带点号握手就挂，裸名又会被解析成 internal 下的同名库。
    // 这里先按「主连接 + 全限定表名」改写用户 SQL（与数据浏览同一口径）；命中后用主连接
    // 执行，不进影子那条路。取不到表清单时就当普通库处理，保持原有行为。
    let external = crate::api::catalog_scope::apply(
        &state, &id, &database, dialect, sql.clone(),
    )
    .await;

    // 命中外部 catalog：SQL 已改成全限定表名，必须在**主连接**上执行 —— 走影子会被
    // scope 拒绝（正是截图那条报错），而且那样也切不到外部 catalog。
    // 未命中：照旧 resolve 影子连接（跨库浏览）。
    let (target, base_sql) = if let Some(rewritten) = external {
        (id.clone(), rewritten)
    } else {
        let t = match crate::api::scope::resolve(&state, &id, &database).await {
            Ok(target) => target,
            Err(err) => return Ok(Json(shape::query_failure_json(&err.message, 0))),
        };
        (t, sql.clone())
    };
    if let Err(err) = crate::api::driver::ensure_for_connection(&state, &target).await {
        return Ok(Json(shape::query_failure_json(&err.message, 0)));
    }

    // **每一页**都追加分页子句（见 `can_append_paging` 的排除项，`paging_sql` 负责
    // 追加形状：直接追加，不过派生表）。统计也要用「去掉末尾分号」的版本：带分号的
    // 原句进任何子查询/CTE 都是语法错误 —— 用户输入的 SQL 十有八九带分号（前端也允许）。
    //
    // 第 1 页以前是原样执行的，看着没问题，实际很浪费：数据库不知道只要一页，会把
    // 整个结果集一路往外发，客户端读够 `max_rows + 1` 行才 break —— 服务端的扫描/发送
    // 和驱动侧的解析都已经做完了。宽表、大表、尤其走 SSH 隧道时这一段是纯浪费。
    // 多要一行（`size + 1`）是为了保住 `truncated` 判定（见 shape::query_result_json
    // 的 hasMore/totalCount）：正好取到 size+1 行才说明「还有下一页」。
    let bare = base_sql.trim().trim_end_matches(';').trim().to_string();
    // page/size 来自请求体没有上限，saturating 防乘法溢出（与 export.rs 同一纪律）
    let offset = page.saturating_sub(1).saturating_mul(size as u64);
    let effective = if can_append_paging(&bare, page, dialect) {
        crate::api::export::paging_sql(&bare, offset, size as u64 + 1, dialect)
    } else {
        // 第 1 页（Oracle/DM/SQL Server）与其它不加分页的场景：以前**原句**执行，
        // 尾部的 `;` 在 Oracle 上直接 ORA-00911 无效字符（11g 实测，`select 1;` 就炸）。
        // 剥掉它；PL/SQL 块 / 例程 DDL / T-SQL MERGE 的尾分号是语法的一部分，保留。
        crate::api::export::strip_stmt_semicolon(&base_sql).to_string()
    };

    // SQL Server 没有会话级「默认模式」开关（JDBC 的 setSchema 在 mssql-jdbc 上无效），
    // 选了模式就必须把未限定表名按它改写，否则永远按 dbo 解析。其它方言原样返回。
    let effective = crate::api::mssql_scope::apply(&state, &id, &database, dialect, effective).await;

    let engine = state.engine();
    // 两个设置一次读回来（见 query_limits）：原来这里要两次线程切换 + 两次库读
    let (cap, timeout_ms) = query_limits(&state).await;
    // 全局默认上限再夹一层：分页大小是「想要多少」，设置里的 maxRows 是「最多给多少」
    let max_rows = size.min(cap);
    let request = QueryRequest {
        schema,
        read_only: None,
        connection: target,
        sql: effective,
        options: QueryOptions { max_rows, timeout_ms },
        execution_id,
        // 每个编辑器标签页一条会话（见 `ui_session_key`）：共用一条会话会让一个页面的
        // 慢语句把别的页面全堵住
        session: Some(ui_session_key(&body)),
        // **来源决定进不进历史**：SQL 编辑器（默认）进历史 —— 首页「最近查询」就是给它的；
        // 界面功能驱动的执行（建库/删目录/表属性探测等）带 internal=true，不混进用户的账本
        internal: body.get("internal").and_then(Value::as_bool).unwrap_or(false),
    };
    Ok(Json(
        match blocking(move || engine.execute(request, AccessContext::Web)).await {
            Ok(result) => {
                let mut json = shape::query_result_json(&result);
                // Oracle 11g 走 ROWNUM 包装分页（paging_sql），辅助列 rn__ 不进结果网格
                shape::strip_paging_aux(&mut json);
                // 总数统计**已移出主链路**：以前这里被截断/翻页时会同步跑 `count_rows`
                //（三层兜底串行，每层最多 120s）—— 大 JOIN 的 COUNT 能把整个查询响应
                // 卡到百秒级（真机：数据 1s 就绪，却等 COUNT 等了 163s+），其他工具
                // 只发 LIMIT 当然快。现在数据先回，前端拿到 totalCount=-1 后再异步调
                // `/query/{id}/count` 补总数（那边有 10s 总预算，算不出就放弃）。
                //
                // 这里只剩一处口径修正：第 2 页起 shape 会把「本页行数」当 totalCount
                //（!truncated 时 rowCount 即 totalCount），末页不足一页时是错的 —— 置 -1
                // 表示未知，等异步计数回填。
                if page > 1 {
                    if let Some(object) = json.as_object_mut() {
                        object.insert("totalCount".to_string(), Value::from(-1));
                    }
                }
                json
            }
            Err(err) => shape::query_failure_json(&err.message, 0),
        },
    ))
}

/// `POST /api/{m}/query/{id}/tx` —— 会话级事务控制（事务模式）。
///
/// body: `{ action: "begin" | "commit" | "rollback" }`。会话键与 SQL 编辑器完全一致
/// （`ui:上游`）⇒ begin 之后的编辑器语句全部落在同一条 autocommit=false 的物理连接上，
/// 直到 commit/rollback。全 agent 数据源通用（宿主走 JDBC 标准接口，无方言语法）。
pub async fn tx(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(body): Json<Value>,
) -> XResult<Json<Value>> {
    let action = match body.get("action").and_then(Value::as_str) {
        Some("begin") => TxAction::Begin,
        Some("commit") => TxAction::Commit,
        Some("rollback") => TxAction::Rollback,
        _ => return Err(XError::bad_request("action 必须是 begin / commit / rollback")),
    };
    // **必须与 execute 解析出同一个目标**（同样的 database → 同一条连接记录）：
    // 泳道键由「连接记录 + 只读性 + 亲和键」组成，目标不同 = 泳道不同 = 事务落在
    // 另一条物理连接上（真机实测：begin 在 23232，查询在 23233，autocommit 白设）。
    let database = body
        .get("database")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    let target = match crate::api::scope::resolve(&state, &id, &database).await {
        Ok(target) => target,
        Err(err) => return Ok(Json(json!({ "success": false, "message": err.message }))),
    };
    if let Err(err) = crate::api::driver::ensure_for_connection(&state, &target).await {
        return Ok(Json(json!({ "success": false, "message": err.message })));
    }
    // 必须与 execute 用**同一把钥匙**：事务绑定发起它的那个编辑器标签页的会话
    //（否则 begin 落在 A 会话、后续语句落在 B 会话，autocommit 白设）
    let engine = state.engine();
    let outcome = engine.tx_control(&target, &ui_session_key(&body), action);
    Ok(Json(match outcome {
        Ok(mut value) => {
            if let Some(object) = value.as_object_mut() {
                object.insert("success".to_string(), Value::from(true));
                object.insert("action".to_string(), Value::from(action.as_sql()));
            }
            value
        }
        Err(err) => json!({ "success": false, "message": err.message }),
    }))
}

/// `POST /api/{m}/query/{id}/count` —— 只算总数，不取数。
///
/// 给前端的**异步计数**用：主执行接口不再同步 COUNT（见 `execute` 里的注释），
/// 数据回显后前端拿原句来这里补总数。原带 10s 总预算，**已放开**（用户要求）：
/// 大 JOIN 的 COUNT 想等多久等多久 —— 数据早已回显，计数在后台慢慢跑；
/// 内部失败仍返回 -1，前端安静不显示。
pub async fn count(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(body): Json<Value>,
) -> XResult<Json<Value>> {
    let sql = body
        .get("sql")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    let database = body
        .get("database")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    // 列数由前端从刚拿到的结果里带来，省掉 count_rows 内部「探一次列数」的往返；
    // 没带就传 0（内部会自己探，代价是原句 max_rows=1 跑一遍，很小）。
    let ncols = body.get("ncols").and_then(Value::as_u64).unwrap_or(0) as usize;
    if sql.trim().is_empty() {
        return Ok(Json(json!({ "success": false, "totalCount": -1 })));
    }
    // 与主执行同一纪律：统计也要「去掉末尾分号」的原句（带分号进派生表是语法错误）
    let bare = sql.trim().trim_end_matches(';').trim().to_string();
    // 与主执行同一个口径（SQL Server 的模式改写）：否则数据是 test 模式、总数却按 dbo 数，
    // 两个数对不上比不显示更糟
    let bare = match crate::api::meta::ctx_of(&state, &id).await {
        Ok((_, dialect)) => crate::api::mssql_scope::apply(&state, &id, &database, dialect, bare).await,
        Err(_) => return Ok(Json(json!({ "success": false, "totalCount": -1 }))),
    };
    // 不限时（原 10s 预算已放开，用户要求）：数据早已回显，计数想跑多久跑多久。
    // 会话池的全局配额与前端 seq 守卫兜底：长跑的计数最多占住一条空闲会话，
    // 过期计数结果会被前端直接丢弃，不会串到新查询上。
    let total = crate::api::export::count_rows(&state, &id, &database, &bare, ncols)
        .await
        .unwrap_or(-1); // 内部失败 → -1
    Ok(Json(json!({ "success": true, "totalCount": total })))
}

/// 这条语句能不能在**顶层**追加分页子句。
///
/// 排除项都是"追加了就变成另一条语句 / 直接语法错"的情况：
/// 1. `show` / `describe` / `explain` 是元命令，不是结果集表达式 —— `describe t limit 1`
///    在 MySQL 就是 1064；`explain` 里的 limit 属于被解释的语句，追加只会改变语义。
/// 2. `with` 后面接的是写语句（`with … insert/update/delete/merge`）：追加 limit 不合法。
/// 3. 顶层已有 `limit` / `fetch`：再追加一个就是语法错，包派生表又会在「重复输出列」
///    的语句上炸（见 `paging_sql` 的说明）—— 第 1 页原样执行最安全；第 2 页起沿用
///    既有行为（由 `paging_sql` 决定包不包派生表）。
/// 4. 尾部带 `for update` / `for share` / `into outfile`：分页子句必须紧跟在结果集定义
///    之后，接在它们后面同样是语法错。
/// 5. 第 1 页跳过 Oracle / DM / SQL Server：这三家靠 `OFFSET…FETCH` 分页，
///    Oracle 11g 压根不支持该语法（第 1 页以前是能跑的，不能因为"优化"把它弄挂），
///    SQL Server 的 `OFFSET…FETCH` 必须跟 ORDER BY（现拼 `order by (select null)`，
///    对大表可能引入一次排序，反而是负优化）。
fn can_append_paging(sql: &str, page: u64, dialect: crate::api::dialect::Dialect) -> bool {
    if page == 1 && matches!(dialect.key(), "oracle" | "dm" | "sqlserver") {
        return false;
    }
    let head = sql
        .split_whitespace()
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    if !matches!(head.as_str(), "select" | "with") {
        return false;
    }
    if head == "with"
        && crate::api::export::has_top_level_phrase(sql, &["insert", "update", "delete", "merge"])
    {
        return false;
    }
    if page == 1 && crate::api::export::has_top_level_paging_clause(sql) {
        return false;
    }
    !crate::api::export::has_top_level_phrase(
        sql,
        &[
            "for update",
            "for share",
            "lock in share mode",
            "into outfile",
            "into dumpfile",
        ],
    )
}

/// `POST /api/{m}/query/{id}/batch` —— 多段执行，每段一个结果（结果1/结果2…）。
pub async fn execute_batch(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(body): Json<Value>,
) -> XResult<Json<Value>> {
    let sql = body
        .get("sql")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    if sql.trim().is_empty() {
        return Err(XError::bad_request("SQL 不能为空"));
    }
    let execution_id = body
        .get("executionId")
        .and_then(Value::as_str)
        .map(str::to_string);
    // 每段取多少行 = 前端的分页大小（与单段执行同一个数）。
    //
    // **不能再拿 `max_rows_cap` 当每段上限**：设置里那一项的默认值是 0 = 「不限制」，
    // 落到这里就是 10 亿 —— 于是「每条语句都把整表拉回来」。真机现象：52 万行的表、
    // 两段相同的 SELECT，界面实测十几秒（用户反馈「一段几百毫秒、两段就要好几秒」），
    // 而每段显示的 executeTime 只有几百毫秒到 1.7 秒（那个数只计数据库执行段，不含
    // 结果集逐行 JSON 编码 + 内核解析）。单段执行快的原因正是它按 `size` 取数。
    // 多段的结果本来就按「每段一页」呈现（前端每个结果 tab 各记 page，翻页只重跑
    // 这一段），所以按 size 取数与既有交互一致：截断 → totalCount=-1 → 前端异步补总数。
    // 页大小上限与界面下拉同步（末尾三档 20 万 / 50 万 / 100 万）
    let size = body
        .get("size")
        .and_then(Value::as_u64)
        .unwrap_or(2000)
        .clamp(1, 1_000_000) as usize;

    // 切句用内核的实现（按协议分派：SQL 引号/注释内的分号不切，Redis 一行一条，ES 一行一请求）
    let record = require_record(&state, &id).await?;
    let database = body.get("database").and_then(Value::as_str).unwrap_or_default();
    let dialect = crate::api::dialect::Dialect::new(record.kind());
    let (_, schema) = crate::api::meta::split_db_schema(database, &dialect);
    let target = match crate::api::scope::resolve(&state, &id, database).await {
        Ok(target) => target,
        Err(err) => {
            return Ok(Json(json!({
                "success": false,
                "message": err.message,
                "executeTime": 0,
                "results": [],
            })))
        }
    };
    if let Err(err) = crate::api::driver::ensure_installed(&state, record.kind()).await {
        return Ok(Json(json!({
            "success": false,
            "message": err.message,
            "executeTime": 0,
            "results": [],
        })));
    }
    let statements = dbmind_core::split_statements(record.kind().protocol(), &sql);
    if statements.is_empty() {
        return Err(XError::bad_request("SQL 不能为空"));
    }

    let mut results: Vec<Value> = Vec::new();
    let mut success = true;
    let mut failed_at: Option<usize> = None;
    let started = std::time::Instant::now();
    // 多段执行共用同一个超时/上限：循环里拿不到 async 上下文，先在这里算好
    let timeout_ms = editor_timeout_ms(&state).await;
    // 上限 = min(每段页大小, 设置里的「最多返回行数」)：设置只是天花板，不是每段的取数量
    let max_rows = size.min(max_rows_cap(&state).await);

    // 整批落在同一个编辑器标签页的会话上（段与段之间要按顺序，不能各开一条会话）
    let session_key = ui_session_key(&body);
    let _batch = BatchRegistration::new(execution_id.clone());
    for (index, statement) in statements.iter().enumerate() {
        let engine = state.engine();
        let target = target.clone();
        if execution_id.as_ref().is_some_and(|id| {
            canceled_batches()
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .contains(id)
        }) {
            success = false;
            failed_at = Some(index);
            results.push(shape::query_failure_json("已取消", 0));
            break;
        }
        let exec = execution_id.clone();
        // 每段剥掉尾部 `;`（Oracle/DB2/Derby 不吃语句尾分号；PL/SQL 块等例外见函数注释）。
        // 切句器给出的段文本以分号收尾（`SELECT 1;` 整段带分号）。
        let statement = crate::api::export::strip_stmt_semicolon(&statement).to_string();
        let schema = schema.clone();
        // 每段都要一把钥匙（闭包 move 走，循环下一轮还得用）
        let session = Some(session_key.clone());
        let bare = statement.trim().trim_end_matches(';').trim().to_string();
        let outcome = blocking(move || {
            engine.execute(
                QueryRequest {
                    schema: schema.clone(),
                    read_only: None,
                    connection: target,
                    sql: statement,
                    options: QueryOptions { max_rows, timeout_ms },
                    execution_id: exec,
                    session,
                    // 编辑器里的多段执行：要进历史
                    internal: false,
                },
                AccessContext::Web,
            )
        })
        .await;
        match outcome {
            Ok(result) => {
                let mut json = shape::query_result_json(&result);
                // 与单段执行同一口径：**不再同步 COUNT**（见 `execute` 里的注释 ——
                // 大 JOIN 的计数能拖百秒级，批量逐段同步数会把每段都卡一遍）。
                // 截断时 shape 给 -1，前端对当前展示的 tab 异步调 `/count` 补总数。
                // 段落原文一并返回：翻到某段的第 N 页时，前端**只重跑这一段**
                // （整批重跑会把写入类语句再执行一遍，绝不能干）
                if let Some(o) = json.as_object_mut() {
                    o.insert("sql".to_string(), Value::from(bare.as_str()));
                }
                results.push(json);
            }
            Err(err) => {
                success = false;
                failed_at = Some(index);
                results.push(shape::query_failure_json(&err.message, 0));
                break;
            }
        }
    }
    let message = match failed_at {
        Some(index) => format!("第 {} 条语句执行失败", index + 1),
        None => format!("共执行 {} 条语句", results.len()),
    };
    Ok(Json(json!({
        "success": success,
        "message": message,
        "executeTime": started.elapsed().as_millis() as i64,
        "results": results,
    })))
}

/// `POST /api/{m}/query/cancel/{executionId}` —— 取消在途语句（硬中断，不是「标记一下」）。
pub async fn cancel(State(state): State<AppState>, Path(execution_id): Path<String>) -> XResult<Json<Value>> {
    let is_batch = active_batches()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .contains(&execution_id);
    if is_batch {
        canceled_batches()
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(execution_id.clone());
    }
    let cancelled = state.engine().cancel(&execution_id);
    Ok(Json(json!({
        "success": true,
        "cancelled": cancelled || is_batch,
        // 已经跑完（或压根没有）的 id 会返回 false —— 界面据此区分「取消了」与「已经结束了」
        "message": if cancelled || is_batch { "已发送取消" } else { "该执行已结束或不存在" },
    })))
}

/// 「执行 SQL 文件」单次上传的上限（字节）。
///
/// 为什么需要：抽 `Json<Value>` 的默认体上限是 **2 MB**，而数据库导出的 dump 动辄几百 MB。
/// 2026-12-04 用户拖入 341 MB 的 `dump-ods-*.sql` 就报「网络请求失败，请检查网络连接」——
/// 服务端读到 2 MB 就 413 掐断连接，浏览器侧只看得到连接被断，看不出真实原因。
///
/// 上限不能去掉：文件仍是整份进内存切句（`split_statements` 收 `&str`），
/// 10 GB 的脚本会先把内存吃光，给出明确提示比 OOM 好。
pub const RUN_FILE_LIMIT: usize = 1024 * 1024 * 1024;

/// `POST /api/{m}/query/run-file-task/{id}` —— 执行 SQL 文件（逐句、有进度、可取消）。
///
/// 两种投递方式：
/// - `application/json`：`{sql|content|text, database, stopOnError}`，小脚本/老调用方；
/// - 其它（前端现在用 `application/octet-stream`）：请求体就是 .sql 原文，
///   `database` / `stopOnError` 走查询串。**大文件必须走这条** —— 341 MB 拼成 JSON
///   字符串要多占一份内存，`Json<Value>` 还会把整份内容解析成语法树，峰值翻几倍。
pub async fn run_file_start(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(query): Query<HashMap<String, String>>,
    req: axum::extract::Request,
) -> XResult<Json<Value>> {
    let content_type = req
        .headers()
        .get(axum::http::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default()
        .to_ascii_lowercase();
    // 路由上没有 DefaultBodyLimit，`to_bytes` 的 limit 就是唯一的闸门
    let body = axum::body::to_bytes(req.into_body(), RUN_FILE_LIMIT)
        .await
        .map_err(|_| {
            XError::bad_request(format!(
                "SQL 文件过大：单次最多 {} MB，请拆分后再执行",
                RUN_FILE_LIMIT / 1024 / 1024
            ))
        })?;

    let (sql, database, stop_on_error) = if content_type.contains("json") {
        let value: Value = serde_json::from_slice(&body)
            .map_err(|e| XError::bad_request(format!("请求体不是合法的 JSON：{e}")))?;
        let sql = value
            .get("sql")
            .or_else(|| value.get("content"))
            .or_else(|| value.get("text"))
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();
        let database = value
            .get("database")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();
        let stop = value
            .get("stopOnError")
            .and_then(Value::as_bool)
            .unwrap_or(true);
        (sql, database, stop)
    } else {
        // 直接复用上传的字节缓冲，不做二次拷贝（`String::from_utf8` 收 Vec 不复制）
        let text = String::from_utf8(Vec::from(body)).map_err(|_| {
            XError::bad_request("SQL 文件不是 UTF-8 编码，请先转成 UTF-8 再执行")
        })?;
        let database = query.get("database").cloned().unwrap_or_default();
        let stop = query
            .get("stopOnError")
            .map(|v| v != "false" && v != "0")
            .unwrap_or(true);
        (text, database, stop)
    };
    // MySQL 客户端导出的文件可能带 UTF-8 BOM，不剥掉第一条语句会变成「\u{feff}-- …」
    let sql = match sql.strip_prefix('\u{feff}') {
        Some(rest) => rest.to_string(),
        None => sql,
    };
    if sql.trim().is_empty() {
        return Err(XError::bad_request("没有收到 SQL 内容"));
    }
    let record = require_record(&state, &id).await?;
    crate::api::driver::ensure_installed(&state, record.kind()).await?;
    let target = crate::api::scope::resolve(&state, &id, &database).await?;
    let dialect = crate::api::dialect::Dialect::new(record.kind());
    let (_, schema) = crate::api::meta::split_db_schema(&database, &dialect);
    let statements = dbmind_core::split_statements(record.kind().protocol(), &sql);
    let task_id = sqlfile_task_id(statements.len());

    {
        let mut guard = tasks().lock().unwrap_or_else(|e| e.into_inner());
        prune_tasks_locked(&mut guard);
        guard.insert(
            task_id.clone(),
            Task {
                status: "running".to_string(),
                done: 0,
                total: statements.len(),
                phase: "执行".to_string(),
                message: format!("共 {} 条语句", statements.len()),
                canceled: false,
                logs: Vec::new(),
                logs_seq: 0,
                current_execution: None,
                finished_at: None,
            },
        );
    }

    let engine = state.engine();
    let background_id = task_id.clone();
    std::thread::Builder::new()
        .name("上游-run-sql-file".to_string())
        .spawn(move || {
            // 注意传的是 target 而不是 id：切库之后要在目标库上跑
            run_statements(engine, background_id, target, schema, statements, stop_on_error);
        })
        .map_err(|e| XError::internal(format!("启动执行线程失败：{e}")))?;

    Ok(Json(json!({ "success": true, "taskId": task_id })))
}

fn chrono_like_timestamp() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis().to_string())
        .unwrap_or_else(|_| "0".to_string())
}

fn run_statements(
    engine: std::sync::Arc<DbMindEngine>,
    task_id: String,
    connection: String,
    schema: Option<String>,
    statements: Vec<String>,
    stop_on_error: bool,
) {
    // 整个文件跑在**这条任务专用**的会话上（不再与编辑器共用 `ui:上游`）：
    // ① 文件里的 SET / 用户变量 / 临时表不会串进编辑器那条会话；
    // ② 收尾能只关掉这一条泳道。
    let session = format!("runfile:{task_id}");
    run_statements_on(
        engine.clone(),
        task_id,
        connection.clone(),
        schema,
        statements,
        stop_on_error,
        session.clone(),
    );
    // mysqldump 的写法是 `LOCK TABLES … WRITE` → INSERT → `UNLOCK TABLES`；
    // 中途失败或用户取消就到不了 UNLOCK，表锁会挂回池里变成一条**空闲会话**。
    // 实测后果：之后连 `drop database` 都卡在「Waiting for schema metadata lock」上，
    // 而且在连接池回收它之前一直不解。任务收尾直接关掉这条泳道 ——
    // 会话一断，服务端就会释放它的表锁与未提交事务。
    let _ = engine.disconnect_lanes(&connection, &format!("s={session}"));
}

#[allow(clippy::too_many_arguments)]
fn run_statements_on(
    engine: std::sync::Arc<DbMindEngine>,
    task_id: String,
    connection: String,
    schema: Option<String>,
    statements: Vec<String>,
    stop_on_error: bool,
    session: String,
) {
    let total = statements.len();
    let mut failures = 0usize;
    // OK 日志最多留 200 条：几十万条语句的文件里每条都记一遍既吃内存又拖慢轮询。
    // 失败永远记（那是用户真正要看的），首尾两条也一定记，中间按间隔抽样。
    let ok_log_every = total.div_ceil(SQLFILE_LOG_KEEP).max(1);
    for (index, statement) in statements.into_iter().enumerate() {
        // 每一次加锁都在自己的作用域里**取完就放**。
        //
        // 这里踩过一次：早先把 guard 留在循环体里，紧接着又 `tasks().lock()` ——
        // `std::sync::Mutex` 不可重入，于是执行线程自己把自己锁死，状态接口永不返回，
        // 客户端只能等到超时。界面上的表现是「执行 SQL 文件后一直转圈」，看不出根因。
        let canceled = {
            let guard = tasks().lock().unwrap_or_else(|e| e.into_inner());
            guard.get(&task_id).map(|task| task.canceled).unwrap_or(true)
        };
        if canceled {
            finish_task(&task_id, "canceled", "已取消");
            return;
        }

        let execution_id = DbMindEngine::next_execution_id();
        {
            let mut guard = tasks().lock().unwrap_or_else(|e| e.into_inner());
            if let Some(task) = guard.get_mut(&task_id) {
                task.current_execution = Some(execution_id.clone());
            }
        }

        // 预览先算：下面要把 statement 直接 move 进 QueryRequest，省掉每条几 MB 的克隆
        let preview: String = statement.chars().take(80).collect();
        let ellipsis = if statement.chars().count() > 80 { "…" } else { "" };
        // 执行期间**不持锁**：这条语句可能跑几分钟，持锁会让状态查询全部排队
        let outcome = engine.execute(
            QueryRequest {
                schema: schema.clone(),
                read_only: None,
                connection: connection.clone(),
                sql: statement,
                options: QueryOptions {
                    max_rows: 1000,
                    timeout_ms: 300_000,
                },
                execution_id: Some(execution_id),
                // 任务专用的会话键：整份文件共用一条连接（SET 变量/临时表才有意义），
                // 又不会和编辑器里的 `ui:上游` 抢同一会话
                session: Some(session.clone()),
                // 「执行 SQL 文件」也是用户从编辑器发起的（与多段执行同一口径）：要进历史
                internal: false,
            },
            AccessContext::Web,
        );

        let failure = {
            let mut guard = tasks().lock().unwrap_or_else(|e| e.into_inner());
            match guard.get_mut(&task_id) {
                None => return,
                Some(task) => match &outcome {
                    Ok(_) => {
                        if (index + 1) % ok_log_every == 0 || index + 1 == total {
                            push_log(
                                task,
                                format!("[{}/{total}] OK  {preview}{ellipsis}", index + 1),
                            );
                        }
                        None
                    }
                    Err(err) => {
                        failures += 1;
                        let mut line = format!("[{}/{total}] 失败：{}", index + 1, err.message);
                        if let Some(hint) = packet_hint(&err.message) {
                            line.push_str("；提示：");
                            line.push_str(hint);
                        }
                        push_log(task, line);
                        task.done = index;
                        // 带着「是否用户点了停止」一起走：取消打断在途语句时 JDBC 会抛
                        // 「查询已取消」，那不是执行出错 —— 收尾要落 canceled 而不是 error
                        //（否则用户在任务中心点「停止」，这条记录却红着写「失败」，真机踩过）
                        Some((err.message.clone(), task.canceled))
                    }
                },
            }
        };

        if let Some((message, canceled)) = failure {
            if canceled {
                finish_task(&task_id, "canceled", "已取消");
                return;
            }
            if stop_on_error {
                let message = match packet_hint(&message) {
                    Some(hint) => format!("{message}（{hint}）"),
                    None => message,
                };
                finish_task(&task_id, "error", &message);
                return;
            }
        } else {
            let mut guard = tasks().lock().unwrap_or_else(|e| e.into_inner());
            if let Some(task) = guard.get_mut(&task_id) {
                task.done = index + 1;
                task.message = format!("已执行 {}/{}", index + 1, total);
            }
        }
    }
    if failures > 0 {
        finish_task(
            &task_id,
            "error",
            &format!("执行结束：{total} 条中 {failures} 条失败"),
        );
    } else {
        finish_task(&task_id, "success", &format!("全部完成：{total} 条"));
    }
}

/// 目标库的 `max_allowed_packet` 比单条语句还小时，驱动只抛一串数字和英文变量名
///（`Packet for query is too large (5,488,136 > 4,194,304)`），用户看不出该改哪里。
/// 2026-12-04 真机：MySQL 5.7 默认 4 MB，dump 里最大的一条 INSERT 有 5.2 MB，
/// 跑到第 321/323 条才失败，日志里全是 OK，最后一行才冒出这句。
fn packet_hint(message: &str) -> Option<&'static str> {
    if message.contains("Packet for query is too large") {
        Some("目标库的 max_allowed_packet 小于这条语句的体积，请在服务端调大 max_allowed_packet（如 64M）后重试，或用更小的批量重新导出")
    } else {
        None
    }
}

fn finish_task(task_id: &str, status: &str, message: &str) {
    let mut guard = tasks().lock().unwrap_or_else(|e| e.into_inner());
    if let Some(task) = guard.get_mut(task_id) {
        task.status = status.to_string();
        task.phase = "完成".to_string();
        task.message = message.to_string();
        task.current_execution = None;
        push_log(task, message.to_string());
        task.finished_at = Some(Instant::now());
    }
    // 终态任务不再被前端轮询为 running，顺手清掉超出 TTL/上限的旧记录
    prune_tasks_locked(&mut guard);
}

pub async fn run_file_status(Path(task_id): Path<String>) -> XResult<Json<Value>> {
    Ok(Json(task_snapshot(&task_id)?))
}

pub async fn run_file_cancel(
    State(state): State<AppState>,
    Path(task_id): Path<String>,
) -> XResult<Json<Value>> {
    let current = {
        let mut guard = tasks().lock().unwrap_or_else(|e| e.into_inner());
        match guard.get_mut(&task_id) {
            Some(task) => {
                task.canceled = true;
                task.message = "正在取消…".to_string();
                task.current_execution.clone()
            }
            None => {
                return Err(XError::new(
                    axum::http::StatusCode::NOT_FOUND,
                    "任务不存在或已过期",
                ))
            }
        }
    };
    // 在途语句要硬中断，否则「取消」要等它自己跑完
    if let Some(execution_id) = current {
        state.engine().cancel(&execution_id);
    }
    Ok(Json(json!({ "success": true, "message": "已取消" })))
}

#[cfg(test)]
mod paging_tests {
    use super::*;
    use crate::api::dialect::Dialect;
    use dbmind_core::ConnectionKind;

    fn d(kind: ConnectionKind) -> Dialect {
        Dialect::new(kind)
    }

    /// 第 1 页也拼分页子句，并且**多要一行**（`size + 1`）—— 正好取到 size+1 行才说明
    /// 还有下一页。少要这一行，`truncated` 永远是 false，分页器会以为只有一页。
    #[test]
    fn 第1页也追加分页并多要一行() {
        let sql = crate::api::export::paging_sql("select * from t", 0, 201, d(ConnectionKind::Mysql));
        assert_eq!(sql, "select * from t\nlimit 201 offset 0");
    }

    /// 元命令与写语句不能被追加分页子句（`describe t limit 1` 是语法错）。
    #[test]
    fn 元命令与写语句不追加分页() {
        let m = d(ConnectionKind::Mysql);
        assert!(!can_append_paging("show tables", 1, m));
        assert!(!can_append_paging("describe t", 1, m));
        assert!(!can_append_paging("explain select * from t", 1, m));
        assert!(!can_append_paging(
            "with x as (select 1) insert into t select * from x",
            1,
            m
        ));
        // 正常的取数语句照样加
        assert!(can_append_paging("select * from t", 1, m));
        assert!(can_append_paging("with x as (select 1) select * from x", 1, m));
    }

    /// 语句自带 LIMIT：第 1 页原样执行（包派生表会撞「重复输出列」），第 2 页沿用既有行为。
    #[test]
    fn 自带limit时第1页不追加() {
        let m = d(ConnectionKind::Mysql);
        assert!(!can_append_paging("select * from t limit 10", 1, m));
        assert!(can_append_paging("select * from t limit 10", 2, m));
    }

    /// 尾部带 FOR UPDATE / INTO OUTFILE 时不能追加（分页子句必须紧跟结果集定义）。
    #[test]
    fn 尾部特殊子句不追加分页() {
        let m = d(ConnectionKind::Mysql);
        assert!(!can_append_paging("select * from t for update", 1, m));
        assert!(!can_append_paging("select * from t for share", 1, m));
        assert!(!can_append_paging("select * into outfile '/tmp/x' from t", 1, m));
        // 字符串字面量里的同名词不算（顶层短语检测会跳过引号内内容）
        assert!(can_append_paging(
            "select * from t where note = 'for update'",
            1,
            m
        ));
    }

    /// 第 1 页跳过 Oracle / DM / SQL Server：11g 没有 OFFSET/FETCH，SQL Server 会引入排序。
    #[test]
    fn 第1页跳过oracle_dm_sqlserver() {
        for kind in [
            ConnectionKind::Oracle,
            ConnectionKind::Dm,
            ConnectionKind::Sqlserver,
        ] {
            assert!(!can_append_paging("select * from t", 1, d(kind)), "{kind:?}");
            // 第 2 页起是既有行为，保持不变
            assert!(can_append_paging("select * from t", 2, d(kind)), "{kind:?}");
        }
    }

    #[test]
    fn sql文件任务id不会在同一毫秒碰撞() {
        let a = sqlfile_task_id(12);
        let b = sqlfile_task_id(12);
        assert_ne!(a, b, "同一毫秒、同样语句数的两个文件必须拿到不同任务 id");
        assert!(a.starts_with("sqlfile_"));
        assert!(a.ends_with("_12"));
    }

    #[test]
    fn sql文件日志裁剪后序号仍单调() {
        let mut task = Task::default();
        for i in 0..SQLFILE_LOG_KEEP + 50 {
            push_log(&mut task, format!("line {i}"));
        }
        assert_eq!(task.logs.len(), SQLFILE_LOG_KEEP);
        assert_eq!(task.logs_seq as usize, SQLFILE_LOG_KEEP + 50);
        assert_eq!(task.logs.last().unwrap(), &format!("line {}", SQLFILE_LOG_KEEP + 49));
    }

    #[test]
    fn 超包错误带上可操作提示() {
        // 2026-12-04 真机原文（MySQL 5.7 默认 4 MB，dump 里最大的一条 INSERT 5.2 MB）
        let raw = "Packet for query is too large (5,488,136 > 4,194,304). You can change this value on the server by setting the 'max_allowed_packet' variable.";
        assert!(packet_hint(raw).is_some(), "这句必须翻译成用户能照做的提示");
        assert!(packet_hint("Duplicate entry '1' for key 'PRIMARY'").is_none());
    }

    #[test]
    fn 终态sql文件任务按上限和ttl清理() {
        let mut map = HashMap::new();
        map.insert(
            "running".to_string(),
            Task {
                status: "running".into(),
                ..Task::default()
            },
        );
        for i in 0..=SQLFILE_TASK_KEEP {
            map.insert(
                format!("done_{i}"),
                Task {
                    status: "success".into(),
                    finished_at: Some(Instant::now()),
                    ..Task::default()
                },
            );
        }
        prune_tasks_locked(&mut map);
        assert!(map.contains_key("running"), "跑着的任务不能被清理");
        assert!(map.len() <= SQLFILE_TASK_KEEP + 1);

        map.insert(
            "old".to_string(),
            Task {
                status: "success".into(),
                finished_at: Some(Instant::now() - SQLFILE_TASK_TTL - Duration::from_secs(1)),
                ..Task::default()
            },
        );
        prune_tasks_locked(&mut map);
        assert!(!map.contains_key("old"), "过期终态任务要被回收");
        assert!(map.contains_key("running"));
    }
}
