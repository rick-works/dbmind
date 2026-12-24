//! 对话与生成类 AI 接口（要调模型的那一批）。
//!
//! 这里所有接口都走同一条路：**提示词模板（可选插表结构）→ 调模型 → 按前端约定解析输出**。
//! 差异只在「用哪个模板」与「输出怎么解析」两件事上，所以抽出一个 `ask` 就够，
//! 每个接口只剩十来行 —— 而「每个接口自己拼一次提示词」的写法，迟早会出现
//! 某一个接口忘了插表结构（模型于是开始编表名）。
//!
//! ## SSE 的帧格式（必须逐字对上，前端是按这个解析的）
//!
//! ```text
//! data:{"d":"SELECT "}\n\n          增量（每个分片一条，data 后无空格）
//! event:done\ndata:{"done":true}\n\n  正常结束
//! data:{"error":"..."}\n\n           出错（**注意没有独立的 event 名**）
//! ```
//!
//! 三条容易错的地方：**不发明细的 `[DONE]`**（那是上游OpenAI 那一跳的东西）、
//! **错误也走 `data:` 而不是 `event:error`**、**分片里的换行必须被 JSON 转义**
//! （否则一个多行分片会直接把 SSE 的帧结构撑破）。

use axum::body::Body;
use axum::extract::State;
use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde_json::{json, Value};

use crate::api::ai::config::{self, Msg, TokenUsage};
use crate::api::ai::context::estimate_tokens;
use crate::api::ai::prompts;
use crate::api::ai::teammate;
use crate::api::ai::{budget, run_blocking, system_build, system_with_context, system_with_context_opts, with_language, AiRequest};
use crate::api::error::{XError, XResult};
use crate::AppState;

// ------------------------------------------------------------------ 公共底座

/// 一次「模板 → 模型」调用。
///
/// `with_context` 决定要不要把表结构插进 system：写 SQL 的接口需要（否则表名靠猜），
/// 翻译、改写这类接口不需要（它们只看给定 SQL）。
async fn ask(
    state: &AppState,
    req: &AiRequest,
    system_id: &str,
    user_id: &str,
    vars: &[(&str, &str)],
    with_context: bool,
) -> XResult<String> {
    let system_base = prompts::render(system_id, &[])?;
    // user 模板里已经有 {{schemaContext}}（fix / explain / optimize）⇒ system 不再拼一份。
    // 从前两边都拼，同一份表结构在请求里出现两次：promptTokens 直接翻倍，信息量一点没多。
    let schema_in_user = vars.iter().any(|(key, _)| *key == "schemaContext");
    let system = if with_context {
        system_with_context_opts(state, req, &system_base, !schema_in_user).await
    } else {
        // 不走上下文也要守语言：否则英文界面下「翻译/改写」这类调用照样中文
        with_language(system_base, req.lang.as_deref())
    };
    let user = prompts::render(user_id, vars)?;
    let model = config::resolve(req.model_id.as_deref())?;
    config::audit(user_id, &user);
    let messages = vec![Msg {
        role: "user".to_string(),
        content: user,
    }];
    run_blocking(move || config::chat(&model, &system, &messages)).await
}

/// 调用一个**内置在代码里**的提示词（上游里 nl2sql / 数据字典 / 翻译等也是硬编码的）。
/// 同 [`ask`]，但带用量（界面要在结果下展示 token 消耗）。
async fn ask_with_usage(
    state: &AppState,
    req: &AiRequest,
    system_id: &str,
    user_id: &str,
    vars: &[(&str, &str)],
    with_context: bool,
) -> XResult<(String, Option<TokenUsage>)> {
    let system_base = prompts::render(system_id, &[])?;
    // 同 ask：user 里带了 schemaContext 就不再往 system 里重复塞表结构
    let schema_in_user = vars.iter().any(|(key, _)| *key == "schemaContext");
    let system = if with_context {
        system_with_context_opts(state, req, &system_base, !schema_in_user).await
    } else {
        // 不走上下文也要守语言：否则英文界面下「翻译/改写」这类调用照样中文
        with_language(system_base, req.lang.as_deref())
    };
    let user = prompts::render(user_id, vars)?;
    let model = config::resolve(req.model_id.as_deref())?;
    config::audit(user_id, &user);
    let messages = vec![Msg {
        role: "user".to_string(),
        content: user,
    }];
    run_blocking(move || config::chat_with_usage(&model, &system, &messages)).await
}

async fn ask_inline(
    state: &AppState,
    req: &AiRequest,
    system: &str,
    user: String,
    with_context: bool,
) -> XResult<String> {
    let system = if with_context {
        system_with_context(state, req, system).await
    } else {
        with_language(system.to_string(), req.lang.as_deref())
    };
    let model = config::resolve(req.model_id.as_deref())?;
    config::audit("inline", &user);
    let messages = vec![Msg {
        role: "user".to_string(),
        content: user,
    }];
    run_blocking(move || config::chat(&model, &system, &messages)).await
}

/// 同 [`ask_inline`]，但带用量（数据字典等生成类接口要在界面上展示 token 消耗）。
async fn ask_inline_with_usage(
    state: &AppState,
    req: &AiRequest,
    system: &str,
    user: String,
    with_context: bool,
) -> XResult<(String, Option<TokenUsage>)> {
    let system = if with_context {
        system_with_context(state, req, system).await
    } else {
        with_language(system.to_string(), req.lang.as_deref())
    };
    let model = config::resolve(req.model_id.as_deref())?;
    config::audit("inline", &user);
    let messages = vec![Msg {
        role: "user".to_string(),
        content: user,
    }];
    run_blocking(move || config::chat_with_usage(&model, &system, &messages)).await
}

fn need_sql(req: &AiRequest) -> XResult<String> {
    let sql = req.sql_text();
    if sql.is_empty() {
        return Err(XError::bad_request("缺少 sql 参数"));
    }
    Ok(sql)
}

/// 从模型输出里抠出 SQL（去掉 ```sql 围栏这类包裹）。
fn extract_sql(text: &str) -> String {
    let text = text.trim();
    if let Some(start) = text.find("```") {
        let rest = &text[start + 3..];
        let rest = rest.strip_prefix("sql").unwrap_or(rest);
        let rest = rest.trim_start_matches(['\r', '\n']);
        if let Some(end) = rest.find("```") {
            return rest[..end].trim().to_string();
        }
        return rest.trim().to_string();
    }
    text.trim_matches('`').trim().to_string()
}

/// 丢掉前置注释 / 括号 / 空白后的第一个词
fn leading_word(text: &str) -> String {
    let mut rest = text.trim_start();
    loop {
        rest = rest.trim_start_matches(|c: char| c.is_whitespace() || c == '(');
        if let Some(after) = rest.strip_prefix("--").or_else(|| rest.strip_prefix('#')) {
            match after.find('\n') {
                Some(pos) => rest = &after[pos + 1..],
                None => return String::new(),
            }
        } else if let Some(after) = rest.strip_prefix("/*") {
            match after.find("*/") {
                Some(pos) => rest = &after[pos + 2..],
                None => return String::new(),
            }
        } else {
            break;
        }
    }
    rest.chars()
        .take_while(|c| c.is_ascii_alphabetic() || *c == '_')
        .collect::<String>()
        .to_ascii_uppercase()
}

/// 模型输出是不是一条真正的 SQL 语句（首个关键字必须是语句起始词）。
///
/// 模型在信息不足时会回一段说明（「无法生成 SQL：…请补充字段信息…」），
/// 不能把说明当 SQL 返回 —— 否则前端会把它填进编辑器、还会当成写语句弹二次确认。
fn looks_like_sql(text: &str) -> bool {
    const STARTS: &[&str] = &[
        "SELECT", "WITH", "INSERT", "UPDATE", "DELETE", "REPLACE", "MERGE", "UPSERT",
        "CREATE", "ALTER", "DROP", "TRUNCATE", "RENAME", "COMMENT", "GRANT", "REVOKE",
        "SHOW", "DESC", "DESCRIBE", "EXPLAIN", "SET", "USE", "CALL", "EXEC", "EXECUTE",
        "VALUES", "TABLE", "PRAGMA", "ANALYZE", "VACUUM", "COPY", "LOAD", "START", "BEGIN",
        "COMMIT", "ROLLBACK", "LOCK", "UNLOCK", "ATTACH", "DETACH", "REINDEX", "CHECKPOINT",
    ];
    STARTS.contains(&leading_word(text).as_str())
}

/// 模型输出前面带了一句说明（「以下是 SQL：\nSELECT …」）时，从首个以 SQL 关键字开头的行起取。
fn sql_from_lines(raw: &str) -> Option<String> {
    let lines: Vec<&str> = raw.lines().collect();
    for (idx, line) in lines.iter().enumerate() {
        if looks_like_sql(line) {
            let candidate = lines[idx..].join("\n");
            let candidate = candidate.trim().trim_end_matches("```").trim().to_string();
            if looks_like_sql(&candidate) {
                return Some(candidate);
            }
        }
    }
    None
}

// ------------------------------------------------------------------ NL→SQL 澄清（信息不足时让用户点选/输入）

/// 一次最多追问几项（防止模型一口气抛出十几个问题）。
const MAX_CLARIFY_ITEMS: usize = 6;

/// 从模型输出里解析澄清 JSON（`{"clarify":[...]}`）。不是这个结构就返回 None。
fn parse_clarify_items(raw: &str) -> Option<Vec<Value>> {
    let text = extract_sql(raw);
    let start = text.find('{')?;
    let end = text.rfind('}')?;
    if end <= start {
        return None;
    }
    let value: Value = serde_json::from_str(&text[start..=end]).ok()?;
    let arr = value.get("clarify")?.as_array()?;
    if arr.is_empty() {
        return None;
    }
    Some(arr.iter().take(MAX_CLARIFY_ITEMS).cloned().collect())
}

/// 在真实清单里按大小写不敏感匹配并返回库里的规范名
fn ci_pick(list: &[String], name: &str) -> Option<String> {
    let name = name.trim();
    if name.is_empty() {
        return None;
    }
    list.iter().find(|item| item.eq_ignore_ascii_case(name)).cloned()
}

/// 候选项清洗：有真实清单时只保留真实存在的名字，去重、最多 8 个
fn clean_options(raw: &Value, all: Option<&[String]>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let Some(arr) = raw.as_array() else { return out };
    for value in arr {
        let Some(text) = value.as_str() else { continue };
        let name = match all {
            Some(list) => match ci_pick(list, text) {
                Some(hit) => hit,
                None => continue,
            },
            None => text.trim().to_string(),
        };
        if name.is_empty() || out.iter().any(|item| item.eq_ignore_ascii_case(&name)) {
            continue;
        }
        out.push(name);
        if out.len() >= 8 {
            break;
        }
    }
    out
}

/// 每个澄清问题至少要给用户几个「快速选择」候选（模型给少了/给的不合法时由后端补齐）
const CLARIFY_MIN_OPTIONS: usize = 5;

fn add_relevance_term(terms: &mut Vec<String>, raw: &str) {
    let word = raw.trim().to_ascii_lowercase();
    if word.chars().count() < 2 {
        return;
    }
    const NOISE: &[&str] = &[
        "哪个", "哪些", "什么", "字段", "怎么", "如何", "是否", "请选择", "请补充", "查询", "统计", "计算", "数据",
    ];
    if NOISE.contains(&word.as_str()) || terms.iter().any(|item| item == &word) {
        return;
    }
    terms.push(word);
}

fn is_cjk_char(ch: char) -> bool {
    matches!(ch as u32, 0x3400..=0x4DBF | 0x4E00..=0x9FFF)
}

/// 从问题文案里抽关键词（ASCII 单词 + 中文片段及其二元组），用于给字段候选排序。
fn relevance_terms(text: &str) -> Vec<String> {
    let mut terms: Vec<String> = Vec::new();
    let mut word = String::new();
    let mut cjk = String::new();
    let flush_word = |terms: &mut Vec<String>, buf: &mut String| {
        if !buf.is_empty() {
            add_relevance_term(terms, &std::mem::take(buf));
        }
    };
    let flush_cjk = |terms: &mut Vec<String>, buf: &mut String| {
        let chars: Vec<char> = buf.chars().collect();
        if chars.len() >= 2 {
            add_relevance_term(terms, buf);
            for pair in chars.windows(2) {
                add_relevance_term(terms, &pair.iter().collect::<String>());
            }
        }
        buf.clear();
    };
    for ch in text.chars() {
        if ch.is_ascii_alphanumeric() || ch == '_' {
            flush_cjk(&mut terms, &mut cjk);
            word.push(ch);
        } else if is_cjk_char(ch) {
            flush_word(&mut terms, &mut word);
            cjk.push(ch);
        } else {
            flush_word(&mut terms, &mut word);
            flush_cjk(&mut terms, &mut cjk);
        }
    }
    flush_word(&mut terms, &mut word);
    flush_cjk(&mut terms, &mut cjk);
    terms
}

/// 字段与问题语义的相关度：列名/列注释命中关键词最优先，其次按问题口径猜类型与命名。
fn column_relevance(name: &str, type_name: &str, comment: &str, terms: &[String], question_lower: &str) -> i32 {
    let name_l = name.to_ascii_lowercase();
    let comment_l = comment.to_ascii_lowercase();
    let type_l = type_name.to_ascii_lowercase();
    let mut score = 0i32;
    for term in terms {
        if name_l.contains(term.as_str()) {
            score += 3;
        }
        if !comment_l.is_empty() && comment_l.contains(term.as_str()) {
            score += 2;
        }
    }
    let amount_question = [
        "金额", "销售额", "销售", "收入", "价格", "费用", "成本", "合计", "总计", "汇总", "amount", "sales", "revenue",
        "price",
    ]
    .iter()
    .any(|word| question_lower.contains(word));
    let date_question = ["日期", "时间", "哪天", "date", "time"].iter().any(|word| question_lower.contains(word));
    let name_question = ["名称", "姓名", "名字", "name"].iter().any(|word| question_lower.contains(word));
    let numeric = [
        "int", "decimal", "numeric", "number", "double", "float", "real", "money", "serial",
    ]
    .iter()
    .any(|kind| type_l.contains(kind));
    let temporal = type_l.contains("date") || type_l.contains("time");
    let textual = ["char", "text", "string", "clob"].iter().any(|kind| type_l.contains(kind));
    if amount_question {
        if numeric {
            score += 1;
        }
        if ["amt", "amount", "money", "price", "fee", "cost", "total", "sum", "net", "je"].iter().any(|key| name_l.contains(key)) {
            score += 2;
        }
    }
    if date_question {
        if temporal {
            score += 1;
        }
        if ["date", "time", "day", "dt", "rq"].iter().any(|key| name_l.contains(key)) {
            score += 2;
        }
    }
    if name_question && textual {
        score += 1;
    }
    score
}

/// 候选不足时用真实表/列清单补齐到 `min` 个（保持模型给的候选在前，去重）
fn top_up_options(options: &mut Vec<String>, extras: &[String], min: usize) {
    for name in extras {
        if options.len() >= min {
            break;
        }
        let name = name.trim();
        if name.is_empty() || options.iter().any(|item| item.eq_ignore_ascii_case(name)) {
            continue;
        }
        options.push(name.to_string());
    }
}

/// 把模型的澄清 JSON 整理成界面可渲染的问题项：
/// - 表名问题：候选项按库里真实表名校验，`allOptions` 给全表清单供搜索；
/// - 字段问题：按所属表（或已选中的唯一表）拉真实列名，`allOptions` 给全部列；
/// - 其它问题保留 choice / text 两种形态（都允许自定义输入）。
async fn build_clarify_items(state: &AppState, req: &AiRequest, raw_items: Vec<Value>) -> Vec<Value> {
    let conn = req
        .connection_id
        .clone()
        .filter(|value| !value.trim().is_empty());
    let database = req.database.clone().unwrap_or_default();
    let mut table_names: Vec<String> = Vec::new();
    let mut engine_target = None;
    if let Some(conn) = &conn {
        if let Ok(target) = crate::api::scope::resolve(state, conn, &database).await {
            if crate::api::driver::ensure_for_connection(state, &target).await.is_ok() {
                let tables_target = target.clone();
                let engine = state.engine();
                if let Ok(list) = crate::api::blocking(move || engine.list_tables_fresh(&tables_target)).await {
                    table_names = list
                        .into_iter()
                        .filter(|table| table.kind == dbmind_core::TableKind::Table)
                        .map(|table| table.name)
                        .collect();
                }
                engine_target = Some(target);
            }
        }
    }
    let mentioned = crate::api::ai::context::mentioned(&req.ask_text(), &table_names, 4);
    let lang_en = req
        .lang
        .as_deref()
        .map(|lang| lang.to_ascii_lowercase().starts_with("en"))
        .unwrap_or(false);
    let mut seen_keys = std::collections::HashSet::new();
    let mut out = Vec::new();
    // 表还没确定时只让用户选表：同批里的字段/口径问题都是模型对表的假设，答案可能随表变化，
    // 展示出来只会让用户多点几个其实能自己判断的问题。
    let has_table_question = raw_items.iter().any(|item| {
        let kind = item.get("type").and_then(Value::as_str).unwrap_or("").to_ascii_lowercase();
        matches!(kind.as_str(), "table" | "tables")
    });
    for (idx, raw) in raw_items.iter().enumerate() {
        if has_table_question {
            let kind = raw.get("type").and_then(Value::as_str).unwrap_or("").to_ascii_lowercase();
            if !matches!(kind.as_str(), "table" | "tables") {
                continue;
            }
        }
        let mut key = raw
            .get("key")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim()
            .to_string();
        if key.is_empty() {
            key = format!("q{}", idx + 1);
        }
        if !seen_keys.insert(key.to_ascii_lowercase()) {
            key = format!("{key}_{}", idx + 1);
        }
        let label = raw
            .get("label")
            .or_else(|| raw.get("question"))
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|text| !text.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| {
                if lang_en {
                    "Please specify".to_string()
                } else {
                    "请补充这项信息".to_string()
                }
            });
        let hint = raw
            .get("hint")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|text| !text.is_empty())
            .map(str::to_string);
        let raw_type = raw.get("type").and_then(Value::as_str).unwrap_or("").to_ascii_lowercase();
        let has_model_options = raw
            .get("options")
            .and_then(Value::as_array)
            .map(|list| !list.is_empty())
            .unwrap_or(false);
        let kind = match raw_type.as_str() {
            "table" | "tables" => "table",
            "column" | "columns" | "field" | "fields" => "column",
            "choice" | "select" | "radio" | "choices" => "choice",
            "text" | "input" | "string" => "text",
            _ if has_model_options => "choice",
            _ => "text",
        };
        let multiple = raw.get("multiple").and_then(Value::as_bool).unwrap_or(false);
        let mut table = raw
            .get("table")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|text| !text.is_empty())
            .map(str::to_string);
        if let Some(current) = &table {
            if !table_names.is_empty() {
                if let Some(canon) = ci_pick(&table_names, current) {
                    table = Some(canon);
                }
            }
        }
        if kind == "column" && table.is_none() {
            if req.tables.len() == 1 {
                table = ci_pick(&table_names, &req.tables[0]).or_else(|| Some(req.tables[0].clone()));
            } else if mentioned.len() == 1 {
                table = Some(mentioned[0].clone());
            }
        }
        let mut column_infos: Vec<(String, String)> = Vec::new();
        let all_options: Vec<String> = match kind {
            "table" => table_names.clone(),
            "column" => {
                if let (Some(name), Some(target)) = (table.as_deref(), engine_target.as_ref()) {
                    let columns_target = target.clone();
                    let table_name = name.to_string();
                    let engine = state.engine();
                    if let Ok(list) =
                        crate::api::blocking(move || engine.list_columns_fresh(&columns_target, &table_name)).await
                    {
                        column_infos = list
                            .into_iter()
                            .map(|column| (column.name, column.type_name.unwrap_or_default()))
                            .collect();
                    }
                }
                column_infos.iter().map(|(name, _)| name.clone()).collect()
            }
            _ => Vec::new(),
        };
        let model_options = raw.get("options").cloned().unwrap_or(Value::Null);
        let question_lower = format!("{} {}", label, hint.as_deref().unwrap_or("")).to_ascii_lowercase();
        let options = match kind {
            // 非表/列的问题（choice / text）也保留模型给的候选，前端统一「点选候选或自行输入」
            "table" => {
                let mut opts = if table_names.is_empty() {
                    clean_options(&model_options, None)
                } else {
                    clean_options(&model_options, Some(&table_names))
                };
                let extras: Vec<String> = mentioned.iter().cloned().chain(table_names.iter().cloned()).collect();
                top_up_options(&mut opts, &extras, CLARIFY_MIN_OPTIONS);
                opts
            }
            "column" => {
                let mut opts = if all_options.is_empty() {
                    clean_options(&model_options, None)
                } else {
                    clean_options(&model_options, Some(&all_options))
                };
                if !column_infos.is_empty() {
                    let terms = relevance_terms(&question_lower);
                    let comments = match (table.as_deref(), conn.as_deref()) {
                        (Some(table_name), Some(conn_id)) => {
                            crate::api::meta::table_comments_map(state, conn_id, &database, table_name).await
                        }
                        _ => std::collections::HashMap::new(),
                    };
                    let mut ranked: Vec<(i32, usize, String)> = column_infos
                        .iter()
                        .enumerate()
                        .map(|(idx, (name, type_name))| {
                            let comment = comments
                                .get(&name.to_ascii_lowercase())
                                .map(String::as_str)
                                .unwrap_or("");
                            let score = column_relevance(name, type_name, comment, &terms, &question_lower);
                            (score, idx, name.clone())
                        })
                        .collect();
                    ranked.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
                    let names: Vec<String> = ranked.into_iter().map(|(_, _, name)| name).collect();
                    top_up_options(&mut opts, &names, CLARIFY_MIN_OPTIONS);
                } else if opts.len() < CLARIFY_MIN_OPTIONS {
                    top_up_options(&mut opts, &all_options, CLARIFY_MIN_OPTIONS);
                }
                opts
            }
            _ => clean_options(&model_options, None),
        };
        let mut item = json!({
            "key": key,
            "label": label,
            "type": kind,
            "multiple": multiple,
            "options": options,
            "allOptions": all_options,
            "allowCustom": true,
        });
        if let Some(hint) = hint {
            item["hint"] = json!(hint);
        }
        if let Some(table) = table {
            item["table"] = json!(table);
        }
        out.push(item);
        if out.len() >= MAX_CLARIFY_ITEMS {
            break;
        }
    }
    out
}

/// 默认 system 人格（`common.default-system` + 简洁约束）。
fn default_system() -> String {
    let base = prompts::text_of("common.default-system").unwrap_or_default();
    let brevity = prompts::text_of("common.brevity").unwrap_or_default();
    format!("{}\n{}", base.trim(), brevity.trim())
}

/// 一次对话请求的 system 构成（`chat` / `chat_stream` / `context_usage` 共用）。
struct ChatSystem {
    text: String,
    /// system 提示词（人格 + 术语 + 记忆 + 语言约束，不含技能与数据上下文）
    system_tokens: usize,
    /// 数据上下文（表结构 + 知识库召回）占的 token
    context_tokens: usize,
    /// 插件技能片段占的 token（已包含在系统提示词里，界面单列出来）
    skills_tokens: usize,
}

/// 拼出本次对话的 system：插件技能 → 表结构/知识库 → 语言约束。
async fn build_chat_system(state: &AppState, req: &AiRequest, downgraded: bool) -> ChatSystem {
    let base_raw = req
        .system
        .clone()
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(default_system);
    // 对话里选中的插件技能（设置 → 插件中心装的 skill）：提示词拼进 system，
    // 之后每一轮都持续生效 —— 所以技能不是「点一次跑一次」，而是这段对话的人格
    let base = crate::api::plugins::augment_system(base_raw.clone(), &req.plugin_skills, req.lang.as_deref());
    let skills_tokens = estimate_tokens(&base).saturating_sub(estimate_tokens(&base_raw));
    if downgraded {
        // 降级只是不注入上下文，语言约束照旧
        let text = with_language(base.clone(), req.lang.as_deref());
        let total = estimate_tokens(&text);
        return ChatSystem {
            text,
            system_tokens: total.saturating_sub(skills_tokens),
            context_tokens: 0,
            skills_tokens,
        };
    }
    let build = system_build(state, req, &base, true).await;
    let mut system_tokens = 0usize;
    let mut context_tokens = 0usize;
    for part in &build.parts {
        match part.key {
            "schema" | "kb" | "schemaError" => context_tokens += part.tokens,
            _ => system_tokens += part.tokens,
        }
    }
    ChatSystem {
        text: build.text,
        system_tokens: system_tokens.saturating_sub(skills_tokens),
        context_tokens,
        skills_tokens,
    }
}

/// 统一上下文用量快照：`history` 按前端带来的**完整历史**计（界面用量环与本地会话一致），
/// 不是按下面裁过后的历史计 —— 否则环永远显示「很空」，前端也就永远不触发压缩。
fn context_snapshot(
    window: usize,
    sys: &ChatSystem,
    summary_tokens: usize,
    tools_tokens: usize,
    history: &[Msg],
    question: &str,
) -> Value {
    let messages = budget::msgs_tokens(history) + estimate_tokens(question);
    budget::usage_json(
        window,
        sys.system_tokens + summary_tokens,
        tools_tokens,
        messages,
        sys.context_tokens,
        sys.skills_tokens,
    )
}

/// 按模型窗口给历史留预算：先扣 system / 摘要 / 工具定义 / 本次提问，再预留四分之一窗口
/// 给回答与工具往返；返回从新到旧放的、能放进预算的历史。
fn fit_for_window(history: &[Msg], question: &str, window: usize, fixed_tokens: usize) -> Vec<Msg> {
    let question_tokens = estimate_tokens(question);
    let reserve = (window / 4).max(1024);
    let budget_tokens = window
        .saturating_sub(fixed_tokens + question_tokens + reserve)
        .max(512);
    budget::fit_history(history, 24, budget_tokens, 4000)
}

/// 记忆蒸馏：用户话里带「记住 / 口径 / 单位 / 规则…」这类信号时，把这一轮里
/// 值得长期记住的事实抽出来存进 `ai_memories`（见 `teammate::memory_extract`）。
///
/// 为什么要 spawn：蒸馏是**一次额外的模型调用**，同步等它等于把回答的响应时间
/// 又拉长一截；而它失败或超时对用户没有任何可见影响（下次仍走已有的记忆）。
fn spawn_memory_extract(state: &AppState, req: &AiRequest, question: &str) {
    let state = state.clone();
    let req = req.clone();
    let question = question.to_string();
    tokio::spawn(async move {
        teammate::memory_extract(&state, &req, &question).await;
    });
}

/// 预算闸门：`Ok(true)` = 本次降级回答（不注入上下文 + 可换便宜模型）。
///
/// 降级不改语义、只减上下文：用户问的问题照答，只是模型看不到表结构和记忆。
/// 拒绝则直接报错 —— 两条路都让用户知道发生了什么，不静默烧钱。
pub(crate) fn gate_budget() -> XResult<bool> {
    match config::budget_gate() {
        config::BudgetGate::Ok => Ok(false),
        config::BudgetGate::Downgrade { used, limit } => {
            tracing::warn!(used, limit, "AI 月度预算已超，本次降级回答");
            config::audit("budget/downgrade", &format!("本月已用 {used} / {limit} tokens"));
            Ok(true)
        }
        config::BudgetGate::Blocked { used, limit } => {
            Err(XError::bad_request(config::budget_block_message(used, limit)))
        }
    }
}

// ------------------------------------------------------------------ 对话

/// `POST /api/ai/chat` —— 普通对话（多轮历史由**前端**带上，服务端不存会话）。
pub async fn chat(State(state): State<AppState>, Json(req): Json<AiRequest>) -> XResult<Json<Value>> {
    let question = req.ask_text();
    if question.is_empty() {
        return Err(XError::bad_request("请输入内容"));
    }
    // 这一问带了哪些技能（气泡上要显示技能标签，重开记录也得看得见）。
    // 只记名字，不记提示词 —— 提示词随时可能随插件升级变化，快照进库反而误导。
    let skill_meta = (!req.skill_labels.is_empty()).then(|| json!({ "skills": req.skill_labels.clone() }));
    // 会话记账：先落用户这一句（这样即使模型调用失败，用户问过什么也留得住）
    let thread = teammate::begin_turn(
        req.thread_id.as_deref(),
        req.persist,
        req.connection_id.as_deref().unwrap_or_default(),
        req.database.as_deref().unwrap_or_default(),
        &question,
    );
    if let Some(thread) = &thread {
        teammate::append_message(thread, "user", &question, None, skill_meta.as_ref());
    }
    // 预算闸门：超了要么降级（不注入上下文 + 可选便宜模型），要么直接拒绝
    let downgraded = gate_budget()?;
    let sys = build_chat_system(&state, &req, downgraded).await;
    let summary_tokens = budget::summary_tokens(req.summary.as_deref());
    // 压缩摘要接在 system 末尾：更早的对话由前端压成一份摘要随请求带回
    let system = budget::summary_system(sys.text.clone(), req.summary.as_deref());
    let model = config::resolve_with_budget(req.model_id.as_deref(), downgraded)?;
    let window = budget::window_for_model(&model);
    // 用量按完整历史算（前端据此决定何时压缩）；真正发给模型的历史下面再按窗口硬裁一次
    let context = context_snapshot(window, &sys, summary_tokens, 0, &req.history, &question);
    let fixed = sys.system_tokens + summary_tokens + sys.context_tokens + sys.skills_tokens;
    let mut messages = fit_for_window(&req.history, &question, window, fixed);
    messages.push(Msg {
        role: "user".to_string(),
        content: question.clone(),
    });
    config::audit("chat", &question);
    let (content, usage) = run_blocking(move || config::chat_with_usage(&model, &system, &messages)).await?;
    if let Some(thread) = &thread {
        teammate::append_message(thread, "assistant", &content, usage.as_ref(), None);
    }
    spawn_memory_extract(&state, &req, &question);
    Ok(Json(json!({
        "success": true,
        "content": content,
        "usage": usage,
        "context": context,
        "threadId": thread,
        // 前端可以据此在回答下标一句「本次已降级」；不读也不影响功能
        "budget": if downgraded { json!("downgraded") } else { Value::Null },
    })))
}

/// `POST /api/ai/chat/stream` —— 流式对话（SSE，见文件头的帧格式）。
pub async fn chat_stream(State(state): State<AppState>, Json(req): Json<AiRequest>) -> XResult<Response> {
    let question = req.ask_text();
    if question.is_empty() {
        return Err(XError::bad_request("请输入内容"));
    }
    // 预算闸门放在拼上下文之前：降级时那份上下文根本不需要生成（省一次元数据往返）
    let downgraded = gate_budget()?;
    let sys = build_chat_system(&state, &req, downgraded).await;
    let summary_tokens = budget::summary_tokens(req.summary.as_deref());
    let system = budget::summary_system(sys.text.clone(), req.summary.as_deref());
    // 未配置模型等错误在这一步就以 JSON 返回（前端能显示出来），而不是开一个流再报错
    let model = config::resolve_with_budget(req.model_id.as_deref(), downgraded)?;
    let window = budget::window_for_model(&model);
    // 用量按完整历史算并随首帧发出，界面据此更新用量环；发给模型的历史下面按窗口硬裁
    let context = context_snapshot(window, &sys, summary_tokens, 0, &req.history, &question);
    let context_frame = format!("data:{}\n\n", json!({ "context": context }));
    // 同 chat：把技能名随用户这一句落库（气泡标签）
    let skill_meta = (!req.skill_labels.is_empty()).then(|| json!({ "skills": req.skill_labels.clone() }));
    // 会话记账放在 resolve 之后：模型没配好时直接报错，不该留下一条只有问题、
    // 永远等不到回答的会话（那种会话在列表里点开就是断片）
    let thread = teammate::begin_turn(
        req.thread_id.as_deref(),
        req.persist,
        req.connection_id.as_deref().unwrap_or_default(),
        req.database.as_deref().unwrap_or_default(),
        &question,
    );
    if let Some(thread) = &thread {
        teammate::append_message(thread, "user", &question, None, skill_meta.as_ref());
    }
    // 历史按窗口预算裁：摘要 + system + 本次提问 + 预留输出先扣掉
    let fixed = sys.system_tokens + summary_tokens + sys.context_tokens + sys.skills_tokens;
    let mut messages = fit_for_window(&req.history, &question, window, fixed);
    messages.push(Msg {
        role: "user".to_string(),
        content: question.clone(),
    });
    config::audit("chat/stream", &question);

    let (tx, rx) = tokio::sync::mpsc::channel::<Result<String, std::io::Error>>(64);
    // 记账与蒸馏都要拿会话 / 请求体的所有权：spawn_blocking 里拿不到 `&req`
    let stream_thread = thread.clone();
    let state_owned = state.clone();
    let req_owned = req.clone();
    let question_owned = question.clone();
    tokio::task::spawn_blocking(move || {
        // 首帧带会话 id：前端从 SSE 里就能拿到，不必先去读响应头
        if let Some(thread) = &stream_thread {
            let _ = tx.blocking_send(Ok(format!("data:{}\n\n", json!({ "thread": thread }))));
        }
        // 上下文用量帧：界面据此更新用量环（与预览接口同一把尺子）
        let _ = tx.blocking_send(Ok(context_frame));
        // 降级要说出来：否则用户只会觉得「今天它怎么不看表了」
        if downgraded {
            let _ = tx.blocking_send(Ok(format!(
                "data:{}\n\n",
                json!({ "notice": "本月 AI 用量已达预算上限，本次已降级回答（不注入表结构与记忆）" })
            )));
        }
        // 攒一份完整回答：流结束后要把它落进会话，否则「继续上次」只有提问没有回答
        let mut answer = String::new();
        let mut disconnected = false;
        let outcome = config::chat_stream(&model, &system, &messages, |delta| {
            answer.push_str(delta);
            // 分片整体过一遍 serde_json：换行/控制字符由它负责转义，
            // 手工拼字符串是最容易把 SSE 帧撑破的地方
            let frame = format!("data:{}\n\n", json!({ "d": delta }));
            if tx.blocking_send(Ok(frame)).is_err() {
                // 客户端已断开：让 config 层立即停读上游，别继续烧 token
                disconnected = true;
                return false;
            }
            true
        });
        let tail = match outcome {
            // 用量单独发一帧（在 done 之前）：前端按 `data:` 帧解析，收到就挂到这条回答下。
            //上游没给 usage 时**不发这一帧** —— 前端据此显示"未提供"，而不是显示 0。
            Ok(usage) => {
                // 断线时的半截回答不落库，否则「继续上次」会把中断当成结论
                if !disconnected {
                    if let Some(thread) = &stream_thread {
                        teammate::append_message(thread, "assistant", &answer, usage.as_ref(), None);
                    }
                }
                match usage {
                    Some(usage) => format!(
                        "data:{}\n\nevent:done\ndata:{{\"done\":true}}\n\n",
                        json!({ "usage": usage })
                    ),
                    None => "event:done\ndata:{\"done\":true}\n\n".to_string(),
                }
            }
            // 出错就不落 assistant 消息：半截回答落库会让「继续上次」把中断当成结论
            Err(err) => format!("data:{}\n\n", json!({ "error": err.message })),
        };
        let _ = tx.blocking_send(Ok(tail));
        // 流已收尾，蒸馏慢一点也无所谓；用 Handle 而不是 `tokio::spawn`：
        // 这里在 blocking 线程上，显式拿句柄最不容易踩「不在 runtime 里」的坑
        if let Ok(handle) = tokio::runtime::Handle::try_current() {
            handle.spawn(async move {
                teammate::memory_extract(&state_owned, &req_owned, &question_owned).await;
            });
        }
    });

    let body = Body::from_stream(tokio_stream::wrappers::ReceiverStream::new(rx));
    let mut builder = Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "text/event-stream;charset=UTF-8")
        .header(header::CACHE_CONTROL, "no-cache")
        // 中间有反向代理时不让它缓冲，否则流式就退化成「等完再一次性吐出」
        .header("X-Accel-Buffering", "no");
    // 响应头也带一份会话 id：fetch 拿到响应就能读，不用等第一帧
    if let Some(thread) = &thread {
        builder = builder.header("X-Dbmind-Thread", thread.as_str());
    }
    Ok(builder
        .body(body)
        .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response()))
}

/// `POST /api/ai/context/usage` —— 上下文用量预览（**不调模型**）。
///
/// 面板打开、切换连接/表、改模型、压缩后都会调它刷新用量环：返回窗口、已用、百分比、
/// 阈值与明细（system / tools / messages / context / skills）。按前端带来的完整历史计，
/// 这样界面上的「已用 X / 窗口」与本地会话一致，到 80% 前端就能触发自动压缩。
pub async fn context_usage(
    State(state): State<AppState>,
    Json(req): Json<AiRequest>,
) -> XResult<Json<Value>> {
    let window = match config::resolve(req.model_id.as_deref()) {
        Ok(model) => budget::window_for_model(&model),
        Err(_) => budget::fallback_window(),
    };
    let agent_mode = req
        .mode
        .as_deref()
        .map(|mode| mode.eq_ignore_ascii_case("agent"))
        .unwrap_or(false);
    let downgraded = matches!(
        config::budget_gate(),
        config::BudgetGate::Downgrade { .. }
    );
    let question = req.ask_text();
    let summary_tokens = budget::summary_tokens(req.summary.as_deref());
    let (sys, tools_tokens) = if agent_mode {
        // 智能体的 system 依赖连接与表清单，预览时按默认人格 + 工具定义估算
        let base_raw = req
            .system
            .clone()
            .filter(|value| !value.trim().is_empty())
            .unwrap_or_else(default_system);
        let base = crate::api::plugins::augment_system(base_raw.clone(), &req.plugin_skills, req.lang.as_deref());
        let skills_tokens = estimate_tokens(&base).saturating_sub(estimate_tokens(&base_raw));
        let text = with_language(base, req.lang.as_deref());
        let total = estimate_tokens(&text);
        (
            ChatSystem {
                text,
                system_tokens: total.saturating_sub(skills_tokens),
                context_tokens: 0,
                skills_tokens,
            },
            estimate_tokens(&crate::api::ai::agent::tool_defs().to_string()),
        )
    } else {
        (build_chat_system(&state, &req, downgraded).await, 0)
    };
    let context = context_snapshot(
        window,
        &sys,
        summary_tokens,
        tools_tokens,
        &req.history,
        &question,
    );
    Ok(Json(json!({ "success": true, "context": context })))
}

/// `POST /api/ai/compress` —— 把更早的对话压成一份可接续的摘要。
///
/// 前端在上下文到 80% 时调用：传入 `history`（要并入摘要的旧消息，从早到晚）与
/// 可选 `summary`（上一份摘要，会合并进去），返回更新后的摘要文本。不落库 ——
/// 数据库会话由前端再调 `/api/ai/threads/{id}/summary` 持久化。
pub async fn compress(
    State(_state): State<AppState>,
    Json(req): Json<AiRequest>,
) -> XResult<Json<Value>> {
    let history = budget::fit_history(&req.history, 80, 80_000, 6000);
    let previous = req.summary.clone().unwrap_or_default();
    if history.is_empty() && previous.trim().is_empty() {
        return Err(XError::bad_request("没有可压缩的对话内容"));
    }
    let english = req
        .lang
        .as_deref()
        .map(|lang| lang.to_ascii_lowercase().starts_with("en"))
        .unwrap_or(false);
    let system = if english {
        "You are a context-compression assistant. Merge the earlier conversation into one compact, factual handoff summary for the assistant that will continue the work. Keep only what is needed to continue: the user's goal and constraints, confirmed facts/decisions, key findings, important SQL/commands and their results, unresolved questions, and the names of tables/fields/hosts/services involved. Drop greetings, apologies, verbose reasoning and duplicated output. Never invent facts. Output plain Markdown only, no preamble or closing remark, at most 1200 words."
    } else {
        "你是上下文压缩助手。请把更早的对话合并成一份紧凑、真实、可供后续接续的交接摘要。只保留继续工作必需的信息：用户目标与约束、已确认的事实/决定/口径、关键排查结论、重要 SQL 或命令及结果、未决问题、涉及的表名/字段/主机/服务名。删掉寒暄、客套、冗长推演和重复输出。不要编造事实。直接用 Markdown 输出，不要开场白和结束语，控制在 1200 字以内。"
    };
    let mut user = String::new();
    if !previous.trim().is_empty() {
        if english {
            user.push_str("【Existing summary (merge and update; keep what is still valid)】\n");
        } else {
            user.push_str("【已有摘要（请合并更新，保留仍有效的信息）】\n");
        }
        user.push_str(previous.trim());
        user.push_str("\n\n");
    }
    if english {
        user.push_str("【Conversation to fold into the summary】\n");
    } else {
        user.push_str("【需要并入摘要的对话】\n");
    }
    for msg in &history {
        let assistant = msg.role.trim().eq_ignore_ascii_case("assistant");
        let role = match (english, assistant) {
            (true, true) => "Assistant",
            (true, false) => "User",
            (false, true) => "助手",
            (false, false) => "用户",
        };
        user.push_str(&format!("{role}：{}\n", msg.content.trim()));
    }
    if english {
        user.push_str("\nOutput the complete updated summary only.");
    } else {
        user.push_str("\n请输出更新后的完整摘要（只输出摘要正文）。");
    }
    let model = config::resolve(req.model_id.as_deref())?;
    let system = system.to_string();
    let messages = vec![Msg {
        role: "user".to_string(),
        content: user,
    }];
    let (summary, usage) = run_blocking(move || config::chat_with_usage(&model, &system, &messages)).await?;
    let summary = summary.trim().to_string();
    if summary.is_empty() {
        return Err(XError::internal("模型没有返回摘要内容"));
    }
    Ok(Json(json!({
        "success": true,
        "summary": summary,
        "usage": usage,
    })))
}

/// `POST /api/ai/warmup` —— 预热。
///
/// 只做「读结构 + 拼上下文」这一步（这确实是首次提问里最慢的那一段），
/// **不真的调模型**：用户还在犹豫问什么的时候就把 token 花掉，不是好买卖。
pub async fn warmup(State(state): State<AppState>, Json(req): Json<AiRequest>) -> XResult<Json<Value>> {
    let Some(conn) = req.connection_id.clone().filter(|value| !value.trim().is_empty()) else {
        return Ok(Json(
            json!({ "success": true, "warmed": false, "reason": "未指定连接" }),
        ));
    };
    let database = req.database.clone().unwrap_or_default();
    let context =
        crate::api::ai::schema_context(&state, &conn, &database, &req.tables, !req.tables.is_empty()).await?;
    Ok(Json(json!({
        "success": true,
        "warmed": true,
        "tables": context.tables,
        "columns": context.columns,
        "chars": context.text.chars().count(),
    })))
}

// ------------------------------------------------------------------ SQL 生成与解释

/// `POST /api/ai/nl2sql` —— 自然语言 → SQL（**带自校验**）。
///
/// 返回值里的 `write` 是「不是只读查询」的明确信号（与内核 `read_only` 同口径）：
/// SQL 编辑器拿它决定执行前是否必须弹写操作二次确认 —— 只靠前端正则认关键字，
/// 遇到 `WITH … DELETE` 这类写法会漏判。
pub async fn nl2sql(State(state): State<AppState>, Json(req): Json<AiRequest>) -> XResult<Json<Value>> {
    let question = req.ask_text();
    if question.is_empty() {
        return Err(XError::bad_request("请输入要用自然语言描述的需求"));
    }
    let today = chrono::Local::now().format("%Y-%m-%d").to_string();
    let system = format!(
        "你是资深数据库工程师：把自然语言需求写成一条可直接执行的 SQL。\
只输出 SQL 本身（不解释、不用代码块、不加注释）；表名与字段只能用下方结构里真实存在的，不要臆造。\
今天是 {today}：遇到「今天/昨天/今年/去年/本月/上月/最近 N 天」等相对时间，直接按今天换算成具体日期条件，不要让用户选年份。\
上下文里有表名、表注释、列名、列类型、列注释、默认值和样例行，**先据此判断再动手**：\
只要表、字段或口径能结合列名/列注释/类型/样例合理确认（例如列注释含“销售额/金额”的金额字段、注释含“日期”的时间字段），就直接用它们写 SQL，不要追问。\
要求查询就写 SELECT；要求新增、修改、删除数据或改表结构（增删改）就写对应的 INSERT / UPDATE / DELETE / DDL，但 UPDATE / DELETE 必须带 WHERE 条件（除非用户明确要求整表操作）。\
只写一条语句，不要用分号拼接多条。\
只有**实在无法判断**时才追问（不要写 SQL）：例如无法确定用哪张表、多个表/字段都同样可能且上下文没有依据、需求缺少关键业务口径。\
追问时只输出一个 JSON 对象（不要代码块、不要解释），形如 \
{{\"clarify\":[{{\"key\":\"table\",\"label\":\"要查询哪张表？\",\"type\":\"table\",\"options\":[\"表名1\",\"表名2\"]}},\
{{\"key\":\"date_col\",\"label\":\"按哪个日期字段统计？\",\"type\":\"column\",\"table\":\"表名1\",\"options\":[\"字段1\",\"字段2\"]}},\
{{\"key\":\"scope\",\"label\":\"销售额按哪个口径统计？\",\"type\":\"choice\",\"options\":[\"实收金额\",\"应收金额\",\"含税金额\"]}}]}}。\
追问规则：\
1) type 只能是 table / column / choice / text；每个问题只问一件事，多个不确定点拆成多个 clarify 项。\
2) 每个问题都必须给出 options 候选，优先给 3~5 个（最多 5 个）：table/column 的 options 必须与上下文里的真实表名/列名逐字一致，并挑语义最相关的；choice/text 按需求与常识给出常见候选（用户可自行输入）。\
3) 字段问题在 table 里写清所属表名，并把 date / amount 等拆成单独问题；表还没确定时只问 table，不要同时追问字段。\
4) 用户提示里已给出表名（如 etl_wide_sale表）视为已指定该表；补充信息里「用户已确认」的内容视为最终口径，直接采用，不要重复追问。"
    );
    let user = format!("### 需求\n{question}");
    let raw = ask_inline(&state, &req, &system, user, true).await?;
    let mut sql = extract_sql(&raw);
    if !looks_like_sql(&sql) {
        if let Some(found) = sql_from_lines(&raw) {
            sql = found;
        }
    }
    // 模型没有写 SQL 而是回了说明（缺字段/需要补充信息等）：原样回给用户看，
    // 不能当 SQL 填进编辑器 —— 更不能被当成写语句弹二次确认
    if !looks_like_sql(&sql) {
        // 先看是不是约定好的澄清 JSON（信息不足时让用户点选/输入表名、字段、口径）
        if let Some(raw_items) = parse_clarify_items(&raw) {
            let items = build_clarify_items(&state, &req, raw_items).await;
            if !items.is_empty() {
                let labels: Vec<String> = items
                    .iter()
                    .filter_map(|item| item.get("label").and_then(Value::as_str))
                    .map(str::to_string)
                    .collect();
                return Ok(Json(json!({
                    "success": false,
                    "sql": "",
                    "write": false,
                    "message": labels.join("；"),
                    "clarify": items,
                })));
            }
        }
        let message = raw.trim().to_string();
        return Ok(Json(json!({
            "success": false,
            "sql": "",
            "write": false,
            "message": if message.is_empty() { "模型没有给出 SQL".to_string() } else { message },
        })));
    }
    let write = !crate::api::ai::read_only(&sql);

    // 自校验：只读语句才做 EXPLAIN（写语句 EXPLAIN 会真的改数据或直接报错）
    let mut verified = false;
    let mut warning: Option<String> = None;
    if let Some(conn) = req.connection_id.clone().filter(|value| !value.trim().is_empty()) {
        let database = req.database.clone().unwrap_or_default();
        if write {
            warning = Some("生成的语句不是只读查询，未做执行计划校验".to_string());
        } else {
            match explain_sql(&state, &conn, &database, &sql).await {
                Ok(Some(_)) => verified = true,
                Ok(None) => warning = Some("当前数据库类型不支持用 EXPLAIN 做自校验，请人工确认".to_string()),
                Err(err) => warning = Some(format!("执行计划校验未通过：{}", err.message)),
            }
        }
    } else {
        warning = Some("未提供连接，未做执行计划校验".to_string());
    }

    Ok(Json(json!({
        "success": true,
        "sql": sql,
        "write": write,
        "verified": verified,
        "warning": warning,
    })))
}

/// 一次 EXPLAIN 的结果。
///
/// `text` 是给人复制、也给模型看的原文；`columns` / `rows` 给界面画成表 ——
/// 只有原文的话，界面上就是一串 `Using where | 10.0 | 3 | ... | ALL` 的天书
/// （真机反馈：「执行计划看不懂是干嘛的」）。
pub struct Explain {
    pub text: String,
    pub columns: Vec<String>,
    pub rows: Vec<Value>,
}

/// 跑一次 EXPLAIN。`Ok(None)` = 这个类型没有可用的 EXPLAIN 自检。
pub async fn explain_sql(
    state: &AppState,
    conn: &str,
    database: &str,
    sql: &str,
) -> XResult<Option<Explain>> {
    let record = crate::api::require_record(state, conn).await?;
    let kind = record.kind().key();
    let statement = match kind {
        "sqlite" => format!("explain query plan {sql}"),
        "mysql" | "mariadb" | "doris" | "tidb" | "oceanbase" | "postgresql" | "kingbase" | "opengauss" | "h2" | "clickhouse" => {
            format!("explain {sql}")
        }
        // SQL Server 用 SET SHOWPLAN_*（有副作用、要成对执行），Oracle/DB2/Derby 是 PLAN_TABLE，
        // 都不是「一句 EXPLAIN」能拿到的 —— 宁可不做，也不发一条会改会话状态的语句
        _ => return Ok(None),
    };
    // 聊天里执行的语句用户可给任意 SQL（可能很重）：走独立会话键，不占元数据那条连接
    let result = crate::api::meta::run_sql_in_background(state, conn, database, statement, 200).await?;
    let shaped = crate::api::shape::query_result_json(&result);
    let columns: Vec<String> = shaped
        .get("columns")
        .and_then(Value::as_array)
        .map(|list| {
            list.iter()
                .filter_map(|value| value.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default();
    let rows: Vec<Value> = shaped
        .get("rows")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .take(50)
        .collect();
    // 原文按列顺序拼 `a | b | c`：与旧输出逐字一致，复制出去仍然能直接看
    let text = rows
        .iter()
        .map(|row| {
            columns
                .iter()
                .map(|name| match row.get(name) {
                    Some(Value::Null) | None => "-".to_string(),
                    Some(Value::String(text)) => text.clone(),
                    Some(other) => other.to_string(),
                })
                .collect::<Vec<_>>()
                .join(" | ")
        })
        .collect::<Vec<_>>()
        .join("\n");
    Ok(Some(Explain { text, columns, rows }))
}

/// `POST /api/ai/explain` —— 解释 SQL。
pub async fn explain(State(state): State<AppState>, Json(req): Json<AiRequest>) -> XResult<Json<Value>> {
    let sql = need_sql(&req)?;
    let context = context_text(&state, &req, false).await;
    let (content, usage) = ask_with_usage(
        &state,
        &req,
        "sql.explain.system",
        "sql.explain.user",
        &[("schemaContext", &context), ("sql", &sql)],
        true,
    )
    .await?;
    Ok(Json(
        json!({ "success": true, "content": content, "usage": usage }),
    ))
}

/// `POST /api/ai/optimize` —— 优化建议。
pub async fn optimize(State(state): State<AppState>, Json(req): Json<AiRequest>) -> XResult<Json<Value>> {
    let sql = need_sql(&req)?;
    let context = context_text(&state, &req, false).await;
    let (content, usage) = ask_with_usage(
        &state,
        &req,
        "sql.optimize.system",
        "sql.optimize.user",
        &[("schemaContext", &context), ("sql", &sql)],
        true,
    )
    .await?;
    Ok(Json(
        json!({ "success": true, "content": content, "usage": usage }),
    ))
}

/// `POST /api/ai/fix` —— 按约定的两行格式解析出「原因 + 修复 SQL」。
pub async fn fix(State(state): State<AppState>, Json(req): Json<AiRequest>) -> XResult<Json<Value>> {
    let sql = need_sql(&req)?;
    let error = req.error.clone().unwrap_or_default();
    let context = context_text(&state, &req, false).await;
    let (raw, usage) = ask_with_usage(
        &state,
        &req,
        "sql.fix.system",
        "sql.fix.user",
        &[("schemaContext", &context), ("sql", &sql), ("error", &error)],
        true,
    )
    .await?;
    let (reason, fixed) = parse_fix(&raw);
    // 证据链：模型说"修好了"，我们就真的验一次 —— 只读语句真跑（拿真实行列），
    // 写语句只取执行计划（一行数据都不动）。失败也照原样返回，让用户看到
    // 「AI 说修好了，其实还是这个错」，而不是把报错吞掉只给一句漂亮话。
    let evidence = crate::api::ai::evidence::verify(
        &state,
        req.connection_id.as_deref().unwrap_or_default(),
        req.database.as_deref().unwrap_or_default(),
        &fixed,
    )
    .await;
    Ok(Json(json!({
        "success": true,
        "errorReason": reason,
        "sql": fixed,
        "content": raw,
        "usage": usage,
        "evidence": evidence,
    })))
}

/// 解析 `sql.fix` 约定的两行输出（模型没守格式时退化为「整段当 SQL，原因缺省」）。
fn parse_fix(text: &str) -> (String, String) {
    let mut reason = String::new();
    let mut sql = String::new();
    for line in text.lines() {
        let line = line.trim();
        for prefix in ["错误原因：", "错误原因:"] {
            if let Some(rest) = line.strip_prefix(prefix) {
                reason = rest.trim().to_string();
            }
        }
        for prefix in ["修复SQL：", "修复SQL:", "修复 SQL：", "修复 SQL:"] {
            if let Some(rest) = line.strip_prefix(prefix) {
                sql = rest.trim().to_string();
            }
        }
    }
    if sql.is_empty() {
        sql = extract_sql(text);
    }
    if reason.is_empty() {
        reason = "（模型未按约定给出错误原因）".to_string();
    }
    (reason, sql)
}

/// `POST /api/ai/rewrite` —— 语义等价改写。
pub async fn rewrite(State(state): State<AppState>, Json(req): Json<AiRequest>) -> XResult<Json<Value>> {
    let sql = need_sql(&req)?;
    let goal = req
        .ask_text()
        .is_empty()
        .then(|| "在不改变语义的前提下提升可读性与性能".to_string())
        .unwrap_or_else(|| req.ask_text());
    let raw = ask(
        &state,
        &req,
        "sql.rewrite.system",
        "sql.rewrite.user",
        &[("goal", &goal), ("targetSections", ""), ("sql", &sql)],
        false,
    )
    .await?;
    Ok(Json(json!({ "success": true, "content": extract_sql(&raw) })))
}

/// `POST /api/ai/plan` —— 把指令解析成操作计划（严格 JSON）。
pub async fn plan(State(state): State<AppState>, Json(req): Json<AiRequest>) -> XResult<Json<Value>> {
    let command = req.ask_text();
    if command.is_empty() {
        return Err(XError::bad_request("请输入指令"));
    }
    let context = context_text(&state, &req, false).await;
    let context = if context.trim().is_empty() {
        String::new()
    } else {
        format!("### 数据库结构\n{context}\n")
    };
    let tables = String::new();
    let raw = ask(
        &state,
        &req,
        "command.parse.system",
        "command.parse.user",
        &[("context", &context), ("tables", &tables), ("command", &command)],
        true,
    )
    .await?;
    Ok(Json(json!({ "success": true, "content": extract_json(&raw) })))
}

/// 从模型输出里抠出 JSON（它常会包一层 ```json）。
fn extract_json(text: &str) -> String {
    let text = text.trim();
    if let (Some(start), Some(end)) = (text.find('{'), text.rfind('}')) {
        if end > start {
            return text[start..=end].to_string();
        }
    }
    text.to_string()
}

/// 拼「表结构」段落（模板里的 `{{schemaContext}}`）。
///
/// `expand_default`：一张表都没认出来时，要不要兜底展开前几张。
/// 除了「整库数据字典」（它就是要一批表的列结构），一律 `false` —— 大库下按字母序取前几张
/// 与问题几乎必然无关，既贵又会把模型带偏。
async fn context_text(state: &AppState, req: &AiRequest, expand_default: bool) -> String {
    let Some(conn) = req.connection_id.clone().filter(|value| !value.trim().is_empty()) else {
        return String::new();
    };
    let database = req.database.clone().unwrap_or_default();
    let focus: Vec<String> = if !req.tables.is_empty() {
        req.tables.clone()
    } else {
        req.table.clone().map(|table| vec![table]).unwrap_or_default()
    };
    // 预算版上下文（同 system_with_context 的理由）：默认 12k tokens，只展开"点名 +
    // SQL 里认出来"的表。全量版在真机上曾把一次修复顶到 28 万 tokens。
    // names 一律省略：这个函数服务的正是「已经给了 SQL」的接口，表名清单纯噪声。
    let hint = format!("{} {}", req.ask_text(), req.sql_text());
    let options = if expand_default {
        // 数据字典：要一批表的列结构，预算放宽（它的产出就是字典，砍表等于砍结果）
        crate::api::ai::context::Options::bulk()
    } else {
        crate::api::ai::context::Options::omit_names()
    };
    match crate::api::ai::context::build(state, &conn, &database, &focus, &hint, options).await {
        Ok(context) => context.text,
        Err(err) => format!("（未能读取数据库结构：{}）", err.message),
    }
}

// ------------------------------------------------------------------ 其它生成类

/// `POST /api/ai/diagnose` —— 慢查询诊断（无独立提示词模板，用硬编码的）。
pub async fn diagnose(State(state): State<AppState>, Json(req): Json<AiRequest>) -> XResult<Json<Value>> {
    let sql = need_sql(&req)?;
    let plan = match req.connection_id.clone().filter(|value| !value.trim().is_empty()) {
        Some(conn) => {
            let database = req.database.clone().unwrap_or_default();
            explain_sql(&state, &conn, &database, &sql)
                .await
                .ok()
                .flatten()
                .map(|explain| explain.text)
                .unwrap_or_default()
        }
        None => String::new(),
    };
    let user = format!(
        "诊断这条 SQL 慢在哪，按「原因 / 影响 / 建议」三段输出。\n\
         ### SQL\n```sql\n{sql}\n```\n\
         ### 执行计划（可能为空）\n{plan}"
    );
    let (content, usage) =
        ask_inline_with_usage(&state, &req, "你是一名资深数据库性能诊断专家。", user, true).await?;
    Ok(Json(
        json!({ "success": true, "content": content, "usage": usage }),
    ))
}

/// `POST /api/ai/translate` —— 跨方言翻译。
pub async fn translate(State(state): State<AppState>, Json(req): Json<AiRequest>) -> XResult<Json<Value>> {
    let sql = need_sql(&req)?;
    let target = req
        .target_dialect
        .clone()
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| "PostgreSQL".to_string());
    let user = format!(
        "把下面 SQL 翻译成 {target} 方言，语义保持完全一致。只输出 SQL，不解释。\n```sql\n{sql}\n```"
    );
    let content = ask_inline(&state, &req, "你是跨数据库方言 SQL 翻译专家。", user, false).await?;
    Ok(Json(json!({
        "success": true,
        "content": extract_sql(&content),
        "targetDialect": target,
    })))
}

/// `POST /api/ai/datadict` —— 数据字典（把结构写成业务可读的说明）。
pub async fn datadict(State(state): State<AppState>, Json(req): Json<AiRequest>) -> XResult<Json<Value>> {
    // 字典是唯一需要兜底展开的场景：它就是要「一批表的列结构」，一张都认不出来时取前几张
    let context = context_text(&state, &req, true).await;
    if context.trim().is_empty() {
        return Err(XError::bad_request("请先选择连接（数据字典需要读取表结构）"));
    }
    let table_count = context.matches("【表 ").count();
    let user = format!(
        "按下面的结构输出中文数据字典：每张表一个小节，列字段、类型，以及**按名称推断的业务含义**\
         （推断不出来写「未标注」，不要编）。\n\n{context}"
    );
    let (content, usage) = ask_inline_with_usage(
        &state,
        &req,
        "你是数据治理工程师，把库表结构写成业务能看懂的字典。",
        user,
        false,
    )
    .await?;
    Ok(Json(json!({
        "success": true,
        "content": content,
        "tableCount": table_count,
        "usage": usage,
    })))
}

/// `POST /api/ai/ddl` —— 按描述生成建表 DDL。
pub async fn generate_ddl(State(state): State<AppState>, Json(req): Json<AiRequest>) -> XResult<Json<Value>> {
    let description = req.ask_text();
    if description.is_empty() {
        return Err(XError::bad_request("请描述要建的表"));
    }
    let user = format!(
        "按需求生成建表 DDL（含主键、必要索引与注释）。只输出 SQL，不解释。\n\
         ### 需求\n{description}"
    );
    let content = ask_inline(
        &state,
        &req,
        "你是资深数据库架构师，擅长按业务需求设计表结构。",
        user,
        true,
    )
    .await?;
    Ok(Json(json!({ "success": true, "content": extract_sql(&content) })))
}

/// `POST /api/ai/filter` —— 自然语言 → WHERE 条件。
pub async fn filter(State(state): State<AppState>, Json(req): Json<AiRequest>) -> XResult<Json<Value>> {
    let description = req.ask_text();
    if description.is_empty() {
        return Err(XError::bad_request("请描述筛选条件"));
    }
    let table = req.table.clone().unwrap_or_default();
    let user = format!(
        "把筛选需求转成 SQL 的 WHERE 条件（**只输出条件本身**，不含 WHERE、不带分号）；\
         字段只能用结构里真实存在的。\n### 目标表\n{table}\n### 需求\n{description}"
    );
    let content = ask_inline(
        &state,
        &req,
        "你是资深数据库工程师，只输出 SQL 条件表达式。",
        user,
        true,
    )
    .await?;
    let condition = content
        .trim()
        .trim_start_matches("where")
        .trim_start_matches("WHERE")
        .trim_end_matches(';')
        .trim()
        .trim_matches('`')
        .to_string();
    Ok(Json(json!({ "success": true, "content": condition })))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 真正的_sql_语句被认出来() {
        for sql in [
            "SELECT COUNT(*) FROM t",
            "  select * from t;",
            "-- 注释\nUPDATE t SET a = 1 WHERE id = 2",
            "/* 块注释 */ DELETE FROM t WHERE id = 1",
            "(SELECT 1) UNION ALL (SELECT 2)",
            "```sql\nSELECT 1\n```",
        ] {
            let cleaned = extract_sql(sql);
            assert!(looks_like_sql(&cleaned), "{sql} => {cleaned}");
        }
    }

    #[test]
    fn 模型回的说明不能被当成_sql() {
        // 真实遇到：模型说缺字段信息，这段中文被当成写语句弹了二次确认
        let raw = "无法生成 SQL：当前提供的库结构只有表名和注释，没有任何列结构信息。\n\
                   请补充以下信息后我再写 SQL：\n\
                   1. 具体表名；\n2. 销售额字段名；\n3. 日期字段名。";
        assert!(!looks_like_sql(&extract_sql(raw)));
        assert!(!looks_like_sql(
            "SQL：请补充表名和字段名，SELECT 需要这些信息"
        ));
        assert!(sql_from_lines(raw).is_none());
    }

    #[test]
    fn sql_前面带说明时能从行里捞出来() {
        let raw = "以下是查询语句：\nSELECT COUNT(*) FROM t\nWHERE id = 1";
        let got = sql_from_lines(raw).expect("应能捞出 SQL");
        assert!(got.starts_with("SELECT COUNT(*)"));
    }

    #[test]
    fn 澄清_json_能被解析并且只保留真实候选() {
        let raw = r#"{"clarify":[{"key":"table","label":"要查询哪张表？","type":"table","options":["etl_wide_sale","made_up_table"]}]}"#;
        let items = parse_clarify_items(raw).expect("应解析出 clarify");
        assert_eq!(items.len(), 1);
        let tables = vec!["etl_wide_sale".to_string(), "ods_sales".to_string()];
        let opts = clean_options(&items[0]["options"], Some(&tables));
        assert_eq!(opts, vec!["etl_wide_sale".to_string()]);
        assert!(parse_clarify_items("SELECT 1").is_none());
        assert!(parse_clarify_items(r#"{"rows":[]}"#).is_none());
    }

    #[test]
    fn 字段澄清能按语义补足五个候选() {
        let question = "哪个字段是销售额？";
        let terms = relevance_terms(question);
        assert!(terms.iter().any(|term| term == "销售"));

        let cols = [
            ("XF_TERMINALDATE", "date", "终端日期"),
            ("STATUS", "varchar", "状态"),
            ("XF_NETAMOUNT", "decimal", "销售净额"),
            ("XF_TXDATE", "date", "交易日期"),
            ("REMARK", "varchar", ""),
        ];
        let mut ranked: Vec<(i32, &str)> = cols
            .iter()
            .map(|(name, type_name, comment)| {
                (column_relevance(name, type_name, comment, &terms, question), *name)
            })
            .collect();
        ranked.sort_by(|a, b| b.0.cmp(&a.0));
        assert_eq!(ranked[0].1, "XF_NETAMOUNT");

        let mut opts = Vec::new();
        let names: Vec<String> = ranked.iter().map(|(_, name)| name.to_string()).collect();
        top_up_options(&mut opts, &names, CLARIFY_MIN_OPTIONS);
        assert_eq!(opts.len(), 5);
        assert_eq!(opts[0], "XF_NETAMOUNT");
    }
}
