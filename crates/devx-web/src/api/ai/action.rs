//! **动作层**：让 AI 的建议能落地，而且落错了能反悔。
//!
//! ## 为什么需要这一层
//!
//! 现在 AI 的产出大多是"一段 SQL + 一句建议"：用户得自己复制、自己找地方跑、
//! 跑坏了只能祈祷有备份。索引建议尤其典型 —— 模型（和规则）都能算出「这里该加个索引」，
//! 但"加了会不会更慢、加错了怎么办"没人回答，于是绝大多数建议都停在剪贴板里。
//!
//! 这一层把四步固化成协议，所有"可执行建议"（索引、加列、建表、修数据）都走同一条路：
//!
//! | 阶段 | 端点 | 做什么 |
//! |---|---|---|
//! | propose | 由各 AI 端点返回 `sql` | 提出动作 |
//! | preview | `POST /api/ai/action/plan` | 判风险、算撤销语句，**不执行** |
//! | apply | `POST /api/ai/action/apply` | 执行（必须 `confirm: true`），带上撤销语句 |
//! | undo | `POST /api/ai/action/undo` | 执行撤销语句 |
//!
//! ## 一条必须说清的边界
//!
//! **DDL 在 MySQL/Oracle 等数据库里是隐式提交的，事务回滚兜不住**。所以这里的"可撤销"
//! 是「反向语句可撤销」（`CREATE INDEX` ↔ `DROP INDEX`），不是数据库事务那种回滚。
//! 界面上必须把这句话写出来，否则用户会以为点错了能 Ctrl+Z。
//!
//! 反过来说，**没有反向语句的动作（`DROP TABLE`、`DROP COLUMN`、改类型）就是不可撤销的** ——
//! 这里直接返回 `undoSql: null` + `reversible: false`，界面据此把确认按钮做成红色的。

use std::time::Instant;

use axum::extract::State;
use axum::Json;
use serde_json::{json, Value};

use crate::api::error::{XError, XResult};
use crate::api::meta::run_sql_in_write;
use crate::api::require_record;
use crate::AppState;

/// 取必填字符串字段。
fn need(body: &Value, key: &str) -> XResult<String> {
    body.get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string)
        .ok_or_else(|| XError::bad_request(format!("缺少 {key} 参数")))
}

/// `POST /api/ai/action/plan` —— 预检：风险 + 撤销语句，**一行都不执行**。
pub async fn action_plan(State(state): State<AppState>, Json(body): Json<Value>) -> XResult<Json<Value>> {
    let sql = need(&body, "sql")?;
    let conn = need(&body, "connectionId")?;
    // 预检只做静态分析（不连库执行）：风险分级与撤销语句都靠 SQL 文本 + 方言，
    // 所以这里不需要 database —— 将来要接"大表行数估算"再加。
    let kind = require_record(&state, &conn).await?.kind().key().to_string();

    let undo = undo_for(&kind, &sql);
    let (risk, items) = risk_of(&sql);

    Ok(Json(json!({
        "success": true,
        "action": {
            "sql": sql,
            "undoSql": undo,
            // 注意：这里的"可撤销"= 有反向语句可执行，不是事务回滚（DDL 隐式提交）
            "reversible": undo.is_some(),
            "risk": risk,
            "items": items,
            "note": if undo.is_some() {
                "结构变更在多数数据库里是隐式提交，不能靠事务回滚；撤销靠执行反向语句（undoSql）。"
            } else {
                "这个动作没有可靠的反向语句（丢数据/改类型），执行后无法撤销 —— 请先备份。"
            },
        }
    })))
}

/// `POST /api/ai/action/apply` —— 执行动作。必须 `confirm: true`（防止误调用把库改了）。
pub async fn action_apply(State(state): State<AppState>, Json(body): Json<Value>) -> XResult<Json<Value>> {
    let sql = need(&body, "sql")?;
    let conn = need(&body, "connectionId")?;
    let database = body.get("database").and_then(Value::as_str).unwrap_or("");

    // 写操作一律要显式确认：这个端点能被"一键"点到，缺了这个闸门迟早出事
    let confirmed = body.get("confirm").and_then(Value::as_bool).unwrap_or(false);
    if !confirmed {
        return Err(XError::bad_request(
            "执行写操作需要显式确认（confirm: true）：请先调 /api/ai/action/plan 看风险与撤销语句",
        ));
    }

    let kind = require_record(&state, &conn).await?.kind().key().to_string();
    let undo = undo_for(&kind, &sql);

    // 可选：执行前后各取一次执行计划，用来回答"加了索引到底快没快"
    let explain = body
        .get("explainSql")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string);
    let before = match &explain {
        Some(query) => explain_text(&state, &conn, database, query).await,
        None => None,
    };

    let started = Instant::now();
    let result = run_sql_in_write(&state, &conn, database, sql.clone(), 0).await?;
    let elapsed = started.elapsed().as_millis() as u64;

    let after = match &explain {
        Some(query) => explain_text(&state, &conn, database, query).await,
        None => None,
    };

    Ok(Json(json!({
        "success": true,
        "executed": sql,
        "undoSql": undo,
        "reversible": undo.is_some(),
        "affectedRows": result.affected_rows.map(|rows| rows as i64).unwrap_or(-1),
        "elapsedMs": elapsed,
        "planBefore": before,
        "planAfter": after,
    })))
}

/// `POST /api/ai/action/undo` —— 执行反向语句，把上一次动作撤掉。
pub async fn action_undo(State(state): State<AppState>, Json(body): Json<Value>) -> XResult<Json<Value>> {
    let sql = need(&body, "sql")?;
    let conn = need(&body, "connectionId")?;
    let database = body.get("database").and_then(Value::as_str).unwrap_or("");

    let started = Instant::now();
    let result = run_sql_in_write(&state, &conn, database, sql.clone(), 0).await?;
    Ok(Json(json!({
        "success": true,
        "executed": sql,
        "affectedRows": result.affected_rows.map(|rows| rows as i64).unwrap_or(-1),
        "elapsedMs": started.elapsed().as_millis() as u64,
    })))
}

/// 取执行计划；取不到就返回 None（SQL Server / Oracle 需要专有语法，别把这事当失败）。
async fn explain_text(state: &AppState, conn: &str, database: &str, sql: &str) -> Option<String> {
    crate::api::ai::chat::explain_sql(state, conn, database, sql)
        .await
        .ok()
        .flatten()
        .map(|explain| explain.text)
}

/// 风险分级（规则式，不调模型）。返回 `(level, items)`。
pub(crate) fn risk_of(sql: &str) -> (&'static str, Vec<Value>) {
    let lower = sql.to_ascii_lowercase();
    let mut items: Vec<Value> = Vec::new();
    let mut level = "low";

    if lower.contains("drop table") || lower.contains("truncate") || lower.contains("drop column") {
        items.push(json!({
            "level": "high",
            "title": "会丢数据且不可撤销",
            "detail": "DROP / TRUNCATE / DROP COLUMN 删除的数据没有反向语句可恢复，请先备份。",
        }));
        level = "high";
    }
    if lower.contains("create index") && !lower.contains("concurrently") {
        items.push(json!({
            "level": "medium",
            "title": "建索引期间会占用写入",
            "detail": "大表建议 PostgreSQL 用 CONCURRENTLY、MySQL 8 用 ONLINE DDL，避开高峰。",
        }));
        level = if level == "high" { "high" } else { "medium" };
    }
    if lower.contains("add column") && lower.contains("default") {
        items.push(json!({
            "level": "medium",
            "title": "加带默认值的列可能重写全表",
            "detail": "老版本 MySQL/PG 会为已有行回填；大表建议先加可空列、分批回填、再加约束。",
        }));
        level = if level == "high" { "high" } else { "medium" };
    }
    if lower.starts_with("update") || lower.starts_with("delete") {
        if !has_where(&lower) {
            // 有没有 WHERE 是「改几行」与「改一整张表」的分界线。MySQL 的
            // sql_safe_updates 默认是关的，所以不带 WHERE 的语句会**真的**扫全表改掉。
            items.push(json!({
                "level": "high",
                "title": "没有 WHERE：会改动整张表",
                "detail": "UPDATE / DELETE 不带筛选条件等于全表改写，且没有反向语句可恢复；\
                           请加上 WHERE，或先在副本上试。执行前会被要求二次确认。",
            }));
            level = "high";
        } else {
            items.push(json!({
                "level": "medium",
                "title": "数据变更无法自动撤销",
                "detail": "行级回滚需要事前快照；这类语句请先在事务里试跑或先导出受影响的行。\
                           影响行数还会被设置里的「单次改动行数上限」再拦一次。",
            }));
            level = if level == "high" { "high" } else { "medium" };
        }
    }
    (level, items)
}

/// 语句里有没有 `where`。
///
/// 先剥掉引号里的字面量：`set note = 'where'` 不是筛选条件，把字面量一起搜会漏判 ——
/// 而漏判的代价是「无 WHERE 的全表更新」被当成安全语句放过去。
/// 反引号也一并剥（那里是标识符，`"where"` 这种列名不该算关键字）。
pub(crate) fn has_where(sql: &str) -> bool {
    let mut out = String::with_capacity(sql.len());
    let mut quote: Option<char> = None;
    for ch in sql.chars() {
        match quote {
            Some(q) if ch == q => quote = None,
            Some(_) => {}
            None if ch == '\'' || ch == '"' || ch == '`' => quote = Some(ch),
            None => out.push(ch),
        }
    }
    out.split(|c: char| !c.is_alphanumeric() && c != '_')
        .any(|token| token.eq_ignore_ascii_case("where"))
}

/// 生成反向语句。**只覆盖能可靠反推的形态**，其余一律 `None`：
/// 宁可告诉用户"撤不了"，也不要给一句跑不通的 DROP 把库搞成半截。
///
/// 覆盖范围（按语句结构判断，不靠模型）：
/// - `CREATE [UNIQUE|FULLTEXT|SPATIAL] INDEX idx ON t (…)` → `DROP INDEX idx [ON t]`
/// - `CREATE TABLE t (…)` → `DROP TABLE t`；`CREATE VIEW v AS …` → `DROP VIEW v`
/// - `ALTER TABLE t ADD [COLUMN] c …` → `DROP COLUMN c`
/// - `ALTER TABLE t ADD [UNIQUE|FULLTEXT|SPATIAL] [KEY|INDEX] [idx] (…)` → 删索引
/// - `ALTER TABLE t ADD [CONSTRAINT n] PRIMARY/FOREIGN/UNIQUE/CHECK …` → 删对应约束
/// - `ALTER TABLE t RENAME TO n` / `RENAME COLUMN a TO b` / `RENAME INDEX a TO b` → 反向改名
/// - `RENAME TABLE a TO b [, …]` → 反向改名
/// - `INSERT INTO t (c…) VALUES (单行)` → 按整行值 `DELETE … LIMIT 1`（MySQL）/ `ctid`（PG）
///
/// **不覆盖**（反推所需的信息不在语句里，硬编只会给一句跑不通的 SQL）：
/// `DROP TABLE`、`DROP COLUMN`、`DROP INDEX`、`MODIFY/CHANGE COLUMN`、`UPDATE`、`DELETE`、
/// `TRUNCATE`、多行 `INSERT`、`INSERT … SELECT`、自增命名的主键/外键。
pub fn undo_for(kind: &str, sql: &str) -> Option<String> {
    let tokens = split_sql_tokens(sql);
    if tokens.is_empty() {
        return None;
    }
    let lower: Vec<String> = tokens.iter().map(|token| token.to_ascii_lowercase()).collect();
    // MySQL 系：删索引要带表（`drop index i on t`），PG 是独立对象（`drop index i`）
    let mysql = matches!(kind, "mysql" | "mariadb" | "doris" | "tidb" | "oceanbase" | "greatsql");

    match lower[0].as_str() {
        "create" => undo_create(kind, mysql, &tokens, &lower),
        "alter" if lower.get(1).map(String::as_str) == Some("table") => {
            undo_alter_table(kind, mysql, &tokens, &lower)
        }
        "rename" if lower.get(1).map(String::as_str) == Some("table") => {
            undo_rename_table(&tokens, &lower)
        }
        // 数据类只认「单行 VALUES」——多行/INSERT…SELECT 没法定位刚插入的那几行
        "insert" => undo_insert(kind, mysql, &tokens, &lower),
        _ => None,
    }
}

fn undo_create(kind: &str, mysql: bool, tokens: &[String], lower: &[String]) -> Option<String> {
    // CREATE [UNIQUE|FULLTEXT|SPATIAL] INDEX [IF NOT EXISTS] idx ON t (…)
    if let Some(index_at) = lower.iter().position(|token| token == "index") {
        let mut at = index_at + 1;
        while at < lower.len() && matches!(lower[at].as_str(), "if" | "not" | "exists") {
            at += 1;
        }
        let name = ident(tokens.get(at)?);
        let on_at = lower.iter().position(|token| token == "on")?;
        let table = ident(tokens.get(on_at + 1)?);
        if name.is_empty() || table.is_empty() {
            return None;
        }
        return Some(if mysql {
            format!("drop index {name} on {table}")
        } else if kind == "clickhouse" {
            format!("alter table {table} drop index {name}")
        } else {
            format!("drop index {name}")
        });
    }
    // CREATE [OR REPLACE] VIEW v AS …：OR REPLACE 会把旧定义顶掉，删了新视图也回不到旧视图
    if let Some(view_at) = lower.iter().position(|token| token == "view") {
        if lower.iter().any(|token| token == "replace") {
            return None;
        }
        let mut at = view_at + 1;
        while at < lower.len() && matches!(lower[at].as_str(), "if" | "not" | "exists") {
            at += 1;
        }
        let name = ident(tokens.get(at)?);
        return (!name.is_empty()).then(|| format!("drop view {name}"));
    }
    // CREATE TABLE [IF NOT EXISTS] t (…)
    if lower.get(1).map(String::as_str) == Some("table") {
        let mut at = 2;
        while at < lower.len() && matches!(lower[at].as_str(), "if" | "not" | "exists") {
            at += 1;
        }
        let table = ident(tokens.get(at)?);
        return (!table.is_empty()).then(|| format!("drop table {table}"));
    }
    None
}

fn undo_alter_table(kind: &str, mysql: bool, tokens: &[String], lower: &[String]) -> Option<String> {
    let table = ident(tokens.get(2)?);
    if table.is_empty() {
        return None;
    }

    // RENAME TO / RENAME [COLUMN|INDEX|KEY] a TO b —— 反向就是再改回去
    if let Some(rename_at) = lower.iter().position(|token| token == "rename") {
        let target = lower.get(rename_at + 1).map(String::as_str);
        if target == Some("to") {
            let to = ident(tokens.get(rename_at + 2)?);
            return (!to.is_empty()).then(|| format!("alter table {to} rename to {table}"));
        }
        if matches!(target, Some("column") | Some("index") | Some("key")) {
            let from = ident(tokens.get(rename_at + 2)?);
            let to_at = lower.iter().position(|token| token == "to")?;
            let to = ident(tokens.get(to_at + 1)?);
            if from.is_empty() || to.is_empty() {
                return None;
            }
            // RENAME KEY 是 MySQL 独有的写法，统一按 RENAME INDEX 反推
            let noun = if target == Some("column") { "column" } else { "index" };
            return Some(format!("alter table {table} rename {noun} {to} to {from}"));
        }
        return None;
    }

    let add_at = lower.iter().position(|token| token == "add")?;
    // 一条 ALTER 里挂了多个 ADD（`add column a …, add column b …`）时只反推第一个
    // 等于「只撤一半」，宁可说撤不了
    if lower.iter().filter(|token| token.as_str() == "add").count() > 1 {
        return None;
    }
    let mut at = add_at + 1;

    // ADD CONSTRAINT n PRIMARY KEY / FOREIGN KEY / UNIQUE / CHECK
    if lower.get(at).map(String::as_str) == Some("constraint") {
        let name = ident(tokens.get(at + 1)?);
        at += 2;
        if name.is_empty() {
            return None;
        }
        return match lower.get(at).map(String::as_str) {
            Some("primary") => Some(if mysql {
                format!("alter table {table} drop primary key")
            } else {
                format!("alter table {table} drop constraint {name}")
            }),
            Some("foreign") => Some(if mysql {
                format!("alter table {table} drop foreign key {name}")
            } else {
                format!("alter table {table} drop constraint {name}")
            }),
            Some("unique") => Some(if mysql {
                format!("alter table {table} drop index {name}")
            } else {
                format!("alter table {table} drop constraint {name}")
            }),
            Some("check") => Some(if mysql {
                format!("alter table {table} drop check {name}")
            } else {
                format!("alter table {table} drop constraint {name}")
            }),
            _ => None,
        };
    }

    match lower.get(at).map(String::as_str) {
        // 没有约束名的主键：MySQL 一律叫 PRIMARY，PG 默认名是 `<表>_pkey`
        Some("primary") => Some(if mysql {
            format!("alter table {table} drop primary key")
        } else {
            format!("alter table {table} drop constraint {table}_pkey")
        }),
        // 自动命名（t_ibfk_1 / t_a_fkey）反推不出名字，别瞎猜
        Some("foreign") | Some("check") => None,
        Some("unique") => {
            at += 1;
            while matches!(lower.get(at).map(String::as_str), Some("key") | Some("index")) {
                at += 1;
            }
            undo_add_index(kind, mysql, &table, tokens, &lower, at)
        }
        Some("fulltext") | Some("spatial") => {
            at += 1;
            while matches!(lower.get(at).map(String::as_str), Some("key") | Some("index")) {
                at += 1;
            }
            undo_add_index(kind, mysql, &table, tokens, &lower, at)
        }
        Some("index") | Some("key") => {
            at += 1;
            undo_add_index(kind, mysql, &table, tokens, &lower, at)
        }
        Some("column") => {
            at += 1;
            undo_add_column(&table, tokens, at)
        }
        Some(_) => undo_add_column(&table, tokens, at),
        None => None,
    }
}

/// `ADD [UNIQUE] [KEY|INDEX] [名字] (列…)` → 删索引。
/// MySQL 允许不写名字（默认用第一个列名当索引名），PG 的 UNIQUE 约束默认名是 `<表>_<列>_key`。
fn undo_add_index(
    kind: &str,
    mysql: bool,
    table: &str,
    tokens: &[String],
    lower: &[String],
    at: usize,
) -> Option<String> {
    let rest = tokens.get(at..)?.join(" ");
    let unnamed = rest.trim_start().starts_with('(');
    let name = if unnamed {
        first_col_of(&rest)?
    } else {
        ident(tokens.get(at)?)
    };
    if name.is_empty() {
        return None;
    }
    if !unnamed {
        return Some(if mysql {
            format!("alter table {table} drop index {name}")
        } else if kind == "clickhouse" {
            format!("alter table {table} drop index {name}")
        } else {
            format!("drop index {name}")
        });
    }
    // 无名索引：只有 MySQL（按首列命名）与 PG 的 UNIQUE 约束能反推
    let is_unique = lower[..at].iter().any(|token| token == "unique");
    if mysql {
        Some(format!("alter table {table} drop index {name}"))
    } else if is_unique && kind != "clickhouse" {
        Some(format!("alter table {table} drop constraint {table}_{name}_key"))
    } else {
        None
    }
}

fn undo_add_column(table: &str, tokens: &[String], at: usize) -> Option<String> {
    let raw = tokens.get(at)?;
    // `add (a int, b int)` 是多列一次性加，反推成“只删第一列”会留下半截结构
    if raw.trim_start().starts_with('(') {
        return None;
    }
    let column = ident(raw);
    if column.is_empty() {
        return None;
    }
    Some(format!("alter table {table} drop column {column}"))
}

/// `RENAME TABLE a TO b, c TO d` → `RENAME TABLE b TO a, d TO c`
fn undo_rename_table(tokens: &[String], lower: &[String]) -> Option<String> {
    let mut pairs: Vec<String> = Vec::new();
    let mut at = 2;
    while at + 2 < tokens.len() {
        if lower.get(at).map(String::as_str) == Some(",") {
            at += 1;
            continue;
        }
        let from = ident(&tokens[at]);
        if lower.get(at + 1).map(String::as_str) != Some("to") {
            return None;
        }
        let to = ident(&tokens[at + 2]);
        if from.is_empty() || to.is_empty() {
            return None;
        }
        pairs.push(format!("{to} to {from}"));
        at += 3;
    }
    if pairs.is_empty() {
        None
    } else {
        Some(format!("rename table {}", pairs.join(", ")))
    }
}

/// `INSERT INTO t (c…) VALUES (一行)` → 按整行值删掉这一行。
/// 只认单行 VALUES：多行或 INSERT…SELECT 无法定位「刚插进去的那几行」，宁可说撤不了。
fn undo_insert(kind: &str, mysql: bool, tokens: &[String], lower: &[String]) -> Option<String> {
    // INSERT IGNORE / ON DUPLICATE KEY UPDATE 可能**没插入**、只是更新了已有的行：
    // 这时再按整行值 DELETE 会删掉原本就存在的那一行，绝对不能给
    if lower.iter().any(|token| token == "duplicate" || token == "ignore") {
        return None;
    }
    let into_at = lower.iter().position(|token| token == "into")?;
    let table = ident(tokens.get(into_at + 1)?);
    if table.is_empty() {
        return None;
    }
    let values_at = lower.iter().position(|token| token == "values")?;
    if values_at <= into_at {
        return None;
    }
    let col_src = tokens[into_at + 2..values_at].join(" ");
    let val_src = tokens[values_at + 1..].join(" ");
    let cols = paren_list(&col_src)?;
    let vals = paren_list(&val_src)?;
    if cols.is_empty() || cols.len() != vals.len() || has_second_group(&val_src) {
        return None;
    }
    let cond = cols
        .iter()
        .zip(vals.iter())
        .map(|(col, val)| format!("{} = {}", ident(col), val.trim()))
        .collect::<Vec<_>>()
        .join(" and ");
    if mysql {
        Some(format!("delete from {table} where {cond} limit 1"))
    } else if matches!(kind, "postgresql" | "postgres" | "pg" | "kingbase" | "opengauss") {
        // PG 没有 LIMIT 的 DELETE：用 ctid 只删命中的第一行
        Some(format!(
            "delete from {table} where ctid in (select ctid from {table} where {cond} limit 1)"
        ))
    } else {
        None
    }
}

/// 按空白切词，但**引号里的内容不切**（`'a b'` 必须保持一个值）。
fn split_sql_tokens(sql: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut quote: Option<char> = None;
    for ch in sql.trim().trim_end_matches(';').chars() {
        match quote {
            Some(q) => {
                cur.push(ch);
                if ch == q {
                    quote = None;
                }
            }
            None => {
                if ch == '\'' || ch == '"' || ch == '`' {
                    quote = Some(ch);
                    cur.push(ch);
                } else if ch.is_whitespace() {
                    if !cur.is_empty() {
                        out.push(std::mem::take(&mut cur));
                    }
                } else {
                    cur.push(ch);
                }
            }
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

/// 去掉标识符上的引号/反引号/方括号，以及括号列表里粘着的 `(`、`)`、`,`
fn ident(token: &str) -> String {
    let mut s = token.trim();
    loop {
        let before = s;
        s = s
            .trim_start_matches('(')
            .trim_end_matches(|ch| ch == ')' || ch == ',' || ch == ';');
        s = s.trim_matches(|ch| ch == '`' || ch == '"' || ch == '\'' || ch == '[' || ch == ']');
        if s == before {
            break;
        }
    }
    s.to_string()
}

/// 取第一个括号组里的元素（保留值的原始写法，不去引号）。
fn paren_list(src: &str) -> Option<Vec<String>> {
    let chars: Vec<char> = src.chars().collect();
    let open = chars.iter().position(|ch| *ch == '(')?;
    let mut items: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut quote: Option<char> = None;
    let mut depth = 0usize;
    for ch in chars.into_iter().skip(open + 1) {
        match quote {
            Some(q) => {
                cur.push(ch);
                if ch == q {
                    quote = None;
                }
            }
            None => {
                if ch == '\'' || ch == '"' || ch == '`' {
                    quote = Some(ch);
                    cur.push(ch);
                } else if ch == '(' {
                    depth += 1;
                    cur.push(ch);
                } else if ch == ')' {
                    if depth == 0 {
                        let item = cur.trim().to_string();
                        if !item.is_empty() {
                            items.push(item);
                        }
                        return Some(items);
                    }
                    depth -= 1;
                    cur.push(ch);
                } else if ch == ',' && depth == 0 {
                    let item = cur.trim().to_string();
                    if !item.is_empty() {
                        items.push(item);
                    }
                    cur.clear();
                } else {
                    cur.push(ch);
                }
            }
        }
    }
    None
}

/// 括号组之后还有第二个 `(`（多行 VALUES），不猜对应关系。
fn has_second_group(src: &str) -> bool {
    let mut depth = 0usize;
    let mut closed = false;
    let mut quote: Option<char> = None;
    for ch in src.chars() {
        match quote {
            Some(q) => {
                if ch == q {
                    quote = None;
                }
            }
            None => {
                if ch == '\'' || ch == '"' {
                    quote = Some(ch);
                } else if ch == '(' {
                    if closed {
                        return true;
                    }
                    depth += 1;
                } else if ch == ')' {
                    if depth > 0 {
                        depth -= 1;
                        if depth == 0 {
                            closed = true;
                        }
                    }
                }
            }
        }
    }
    false
}

/// 括号列表里的第一个列名（MySQL 未命名索引/约束按它取名）。
fn first_col_of(src: &str) -> Option<String> {
    let first = paren_list(src)?.into_iter().next()?;
    let name = ident(&first);
    (!name.is_empty()).then_some(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn undo_create_index_per_dialect() {
        let sql = "create index idx_mall on aibee_data_day (mall_id)";
        assert_eq!(
            undo_for("mysql", sql).as_deref(),
            Some("drop index idx_mall on aibee_data_day")
        );
        assert_eq!(
            undo_for("postgresql", sql).as_deref(),
            Some("drop index idx_mall")
        );
        assert_eq!(
            undo_for("clickhouse", sql).as_deref(),
            Some("alter table aibee_data_day drop index idx_mall")
        );
    }

    #[test]
    fn undo_alter_add_column() {
        assert_eq!(
            undo_for("mysql", "ALTER TABLE t ADD COLUMN c int default 1").as_deref(),
            Some("alter table t drop column c")
        );
        // ADD 后面不带 COLUMN 也要能认
        assert_eq!(
            undo_for("mysql", "alter table `t` add `c` int").as_deref(),
            Some("alter table t drop column c")
        );
    }

    #[test]
    fn undo_is_none_when_not_reversible() {
        assert_eq!(undo_for("mysql", "drop table t"), None);
        assert_eq!(undo_for("mysql", "alter table t drop column c"), None);
        assert_eq!(undo_for("mysql", "alter table t modify column c bigint"), None);
        // 删索引反推不出原来的列清单，不能瞎编一个 create index
        assert_eq!(undo_for("mysql", "drop index idx_mall on t"), None);
        // 多行 VALUES / INSERT…SELECT 定位不到刚插进去的那几行
        assert_eq!(
            undo_for("mysql", "insert into t (a) values (1), (2)"),
            None
        );
        assert_eq!(
            undo_for("mysql", "insert into t (a) select a from s"),
            None
        );
        // IGNORE / ON DUPLICATE 可能只是更新了原有行，按值 DELETE 会误删
        assert_eq!(undo_for("mysql", "insert ignore into t (a) values (1)"), None);
        assert_eq!(
            undo_for("mysql", "insert into t (a) values (1) on duplicate key update a = 2"),
            None
        );
        // 一条 ALTER 里多个 ADD / 一次性加多列：反推一半等于留下半截结构
        assert_eq!(
            undo_for("mysql", "alter table t add column a int, add column b int"),
            None
        );
        assert_eq!(undo_for("mysql", "alter table t add (a int, b int)"), None);
    }

    #[test]
    fn undo_alter_add_index_like_mysql() {
        // 实际记录里的写法：add key / add unique key（没有 INDEX 关键字）
        assert_eq!(
            undo_for("mysql", "alter table `aibee_data_hour` add key `idx_aibeedatahour_mall_time` (`mall_id`, `data_time`)").as_deref(),
            Some("alter table aibee_data_hour drop index idx_aibeedatahour_mall_time")
        );
        assert_eq!(
            undo_for("mysql", "alter table t add unique key uk_abc (a, b)").as_deref(),
            Some("alter table t drop index uk_abc")
        );
        assert_eq!(
            undo_for("mysql", "ALTER TABLE t ADD UNIQUE INDEX idx_u (a)").as_deref(),
            Some("alter table t drop index idx_u")
        );
        assert_eq!(
            undo_for("mysql", "alter table t add fulltext key ft_note (note)").as_deref(),
            Some("alter table t drop index ft_note")
        );
        // 没写名字：MySQL 用首列名当索引名
        assert_eq!(
            undo_for("mysql", "alter table t add key (mall_id, data_time)").as_deref(),
            Some("alter table t drop index mall_id")
        );
    }

    #[test]
    fn undo_alter_add_constraint() {
        assert_eq!(
            undo_for("mysql", "alter table t add constraint fk foreign key (a) references b(id)").as_deref(),
            Some("alter table t drop foreign key fk")
        );
        assert_eq!(
            undo_for("mysql", "alter table t add primary key (id)").as_deref(),
            Some("alter table t drop primary key")
        );
        assert_eq!(
            undo_for("postgresql", "alter table t add primary key (id)").as_deref(),
            Some("alter table t drop constraint t_pkey")
        );
        assert_eq!(
            undo_for("postgresql", "alter table t add constraint uk_t unique (a)").as_deref(),
            Some("alter table t drop constraint uk_t")
        );
        // 自动命名的外键猜不出名字 → 说撤不了，不硬编
        assert_eq!(
            undo_for("mysql", "alter table t add foreign key (a) references b(id)"),
            None
        );
    }

    #[test]
    fn undo_rename_forms() {
        assert_eq!(
            undo_for("mysql", "rename table a to b").as_deref(),
            Some("rename table b to a")
        );
        assert_eq!(
            undo_for("mysql", "rename table a to b, c to d").as_deref(),
            Some("rename table b to a, d to c")
        );
        assert_eq!(
            undo_for("mysql", "alter table t rename to n").as_deref(),
            Some("alter table n rename to t")
        );
        assert_eq!(
            undo_for("mysql", "alter table t rename column a to b").as_deref(),
            Some("alter table t rename column b to a")
        );
    }

    #[test]
    fn undo_create_view() {
        assert_eq!(
            undo_for("mysql", "create view v as select 1").as_deref(),
            Some("drop view v")
        );
        // OR REPLACE 顶掉了旧定义，删新视图回不到旧视图
        assert_eq!(undo_for("mysql", "create or replace view v as select 1"), None);
    }

    #[test]
    fn undo_insert_single_row() {
        assert_eq!(
            undo_for("mysql", "insert into t (a, b) values (1, 'x y')").as_deref(),
            Some("delete from t where a = 1 and b = 'x y' limit 1")
        );
        assert_eq!(
            undo_for("postgresql", "insert into t (a) values (1)").as_deref(),
            Some("delete from t where ctid in (select ctid from t where a = 1 limit 1)")
        );
        // 没有列清单 → 值对不上列，不能猜
        assert_eq!(undo_for("mysql", "insert into t values (1, 2)"), None);
    }

    #[test]
    fn undo_create_table() {
        assert_eq!(
            undo_for("mysql", "create table if not exists demo (id int)").as_deref(),
            Some("drop table demo")
        );
    }

    #[test]
    fn risk_marks_destructive_as_high() {
        assert_eq!(risk_of("drop table t").0, "high");
        assert_eq!(risk_of("create index i on t (c)").0, "medium");
        assert_eq!(risk_of("create table t (id int)").0, "low");
    }

    #[test]
    fn risk_marks_update_without_where_as_high() {
        assert_eq!(risk_of("update t set a = 1").0, "high");
        assert_eq!(risk_of("delete from t").0, "high");
        // 有 WHERE 只到 medium：它是「改数据」，但不是「整表改写」
        assert_eq!(risk_of("update t set a = 1 where id = 2").0, "medium");
        assert_eq!(risk_of("delete from t where id = 2").0, "medium");
    }

    #[test]
    fn where_inside_literal_is_not_a_filter() {
        // 字面量里的 where 不算筛选条件 —— 漏判就是「全表更新」被放过去
        assert!(!has_where("update t set note = 'where'"));
        assert!(!has_where("delete from t"));
        assert!(has_where("delete from t where id > 3"));
        assert!(has_where("UPDATE t SET a=1 WHERE\n id=1"));
    }
}
