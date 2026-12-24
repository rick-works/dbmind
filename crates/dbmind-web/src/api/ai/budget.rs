//! 上下文预算：窗口大小、用量明细（系统/工具/消息/数据上下文/技能）与历史裁剪。
//!
//! 前后端共用同一把尺子（`estimate_tokens`）：数据库 AI 对话与服务器 AI 对话都按这里算
//! 「已用 / 窗口」并把 `context` 随 SSE 帧发给界面。前端在达到 80% 时先调用
//! `/api/ai/compress` 把更早的对话压成摘要，再把摘要带回来；后端这里只做最后一道硬上限，
//! 保证任何一次请求都不会因为历史过长顶爆模型窗口。
use super::config::{self, ModelEntry, Msg};
use super::context::estimate_tokens;
use serde_json::{json, Value};

/// 默认自动压缩阈值（百分比）：前端到 80% 就提示并自动压缩，界面进度条同步变黄。
pub const AUTO_COMPRESS_PERCENT: f64 = 80.0;
pub const DEFAULT_CONTEXT_WINDOW: usize = 128_000;
pub const MIN_CONTEXT_WINDOW: usize = 8_000;
pub const MAX_CONTEXT_WINDOW: usize = 2_000_000;

/// 不配置上下文窗口时，按常见模型名给一个保守默认；用户可在「设置 → AI 服务 → 基础」
/// 里统一覆盖（`contextWindow`，0 = 自动）。
pub fn auto_window(model_name: &str, display_name: &str) -> usize {
    let s = format!("{model_name} {display_name}").to_ascii_lowercase();
    if s.contains("gemini") {
        1_000_000
    } else if s.contains("claude") || s.contains("gpt-4.1") || s.contains("qwen3") {
        200_000
    } else if s.contains("deepseek") || s.contains("gpt-4o") || s.contains("gpt-4")
        || s.contains("kimi") || s.contains("glm") || s.contains("qwen") || s.contains("llama")
        || s.contains("mistral") || s.contains("grok")
    {
        128_000
    } else {
        DEFAULT_CONTEXT_WINDOW
    }
}

fn configured_or_env_window() -> Option<usize> {
    let configured = config::load().context_window as usize;
    if configured >= MIN_CONTEXT_WINDOW {
        return Some(configured.min(MAX_CONTEXT_WINDOW));
    }
    if let Ok(raw) = std::env::var("DBMIND_AI_CONTEXT_WINDOW") {
        if let Ok(n) = raw.trim().parse::<usize>() {
            if n >= MIN_CONTEXT_WINDOW {
                return Some(n.min(MAX_CONTEXT_WINDOW));
            }
        }
    }
    None
}

pub fn window_for_model(model: &ModelEntry) -> usize {
    configured_or_env_window().unwrap_or_else(|| auto_window(&model.model, &model.name))
}

/// 模型不可用（未配置/预览失败）时给界面一个兜底窗口，保证用量条还能显示。
pub fn fallback_window() -> usize {
    configured_or_env_window().unwrap_or(DEFAULT_CONTEXT_WINDOW)
}

/// 把更早对话的压缩摘要接到 system 末尾；空摘要原样返回。
pub fn summary_system(system: String, summary: Option<&str>) -> String {
    match summary.map(str::trim).filter(|s| !s.is_empty()) {
        Some(s) => format!(
            "{system}\n\n【更早对话的压缩摘要（仅作参考，可能不含最新细节）】\n{s}"
        ),
        None => system,
    }
}

pub fn summary_tokens(summary: Option<&str>) -> usize {
    summary
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(estimate_tokens)
        .unwrap_or(0)
}

pub fn msgs_tokens(msgs: &[Msg]) -> usize {
    msgs.iter().map(|m| estimate_tokens(&m.content)).sum()
}

pub fn value_tokens(value: &Value) -> usize {
    if let Some(content) = value.get("content").and_then(Value::as_str) {
        let mut n = estimate_tokens(content);
        if let Some(calls) = value.get("tool_calls") {
            n += estimate_tokens(&calls.to_string());
        }
        return n;
    }
    estimate_tokens(&value.to_string())
}

pub fn values_tokens(msgs: &[Value]) -> usize {
    msgs.iter().map(value_tokens).sum()
}

/// 统一返回给界面的上下文用量结构。
pub fn usage_json(
    window: usize,
    system: usize,
    tools: usize,
    messages: usize,
    context: usize,
    skills: usize,
) -> Value {
    let used = system + tools + messages + context + skills;
    let percent = if window > 0 {
        ((used as f64) * 1000.0 / window as f64).round() / 10.0
    } else {
        0.0
    };
    json!({
        "window": window,
        "used": used,
        "percent": percent,
        "threshold": AUTO_COMPRESS_PERCENT,
        "remaining": window.saturating_sub(used),
        "breakdown": {
            "system": system,
            "tools": tools,
            "messages": messages,
            "context": context,
            "skills": skills,
        }
    })
}

/// 掐中间留两头：与 `api::ai::bound_history` 同一策略，用于单条超预算消息。
pub fn clip_middle(text: &str, limit: usize) -> String {
    let total = text.chars().count();
    if total <= limit {
        return text.to_string();
    }
    let head_len = limit * 2 / 5;
    let tail_len = limit * 3 / 10;
    let head: String = text.chars().take(head_len).collect();
    let tail: String = text.chars().skip(total.saturating_sub(tail_len)).collect();
    format!(
        "{head}\n…（中间省略 {} 字）…\n{tail}",
        total.saturating_sub(head_len + tail_len)
    )
}

/// 按 token 预算从新到旧保留历史消息（只收 user / assistant）。
///
/// `single_chars` 先限制单条长度避免一条长 SQL 独占预算；`budget_tokens` 是留给历史的
/// token 上限（已经扣掉 system / 工具定义 / 预留输出）。
pub fn fit_history(history: &[Msg], keep_max: usize, budget_tokens: usize, single_chars: usize) -> Vec<Msg> {
    let start = history.len().saturating_sub(keep_max);
    let mut kept: Vec<Msg> = Vec::new();
    let mut used = 0usize;
    for msg in history[start..].iter().rev() {
        let role = msg.role.trim().to_ascii_lowercase();
        if role != "user" && role != "assistant" {
            continue;
        }
        let mut content = clip_middle(msg.content.trim(), single_chars);
        if content.is_empty() {
            continue;
        }
        let mut tokens = estimate_tokens(&content);
        // 单条就超过总预算：按预算再截一次，至少保留最新一条
        if kept.is_empty() && tokens > budget_tokens && budget_tokens > 0 {
            let approx_chars = (budget_tokens * 3).max(240);
            content = clip_middle(&content, approx_chars);
            tokens = estimate_tokens(&content);
        }
        if used + tokens > budget_tokens && !kept.is_empty() {
            break;
        }
        used += tokens;
        kept.push(Msg { role, content });
    }
    kept.reverse();
    kept
}

/// 智能体工具循环用：按 token 预算保留最近的 Value 消息，并去掉开头孤立的 tool 消息
/// （保留下来的 tool 结果如果前面没有对应的 assistant tool_calls 会被上游拒绝）。
pub fn fit_values(messages: &[Value], budget_tokens: usize) -> Vec<Value> {
    if messages.is_empty() {
        return Vec::new();
    }
    let mut kept: Vec<Value> = Vec::new();
    let mut used = 0usize;
    for msg in messages.iter().rev() {
        let tokens = value_tokens(msg);
        if used + tokens > budget_tokens && !kept.is_empty() {
            break;
        }
        used += tokens;
        kept.push(msg.clone());
    }
    kept.reverse();
    // 开头如果是 tool 结果却丢了对应的 assistant tool_calls，就从它之后开始
    let start = kept
        .iter()
        .position(|m| m.get("role").and_then(Value::as_str) != Some("tool"))
        .unwrap_or(kept.len());
    kept.drain(..start);
    kept
}
