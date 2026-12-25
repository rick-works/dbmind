//! 主机分项监控（CPU / 内存 / 网络 / 磁盘 / 显卡）。
//!
//! 与 `ops::overview_of_host` 一样走 `exec_on_host` 执行一段只读脚本，
//! 脚本统一输出 `@@key=value` 标记行，再由 Rust 解析成前端可直接渲染的
//! `{ summary, sections, text }` 结构；自动刷新不会污染 `host.exec` 操作审计。

use std::collections::HashMap;

use chrono::Utc;
use crate::ops::{exec_on_host, is_windows_os, OpsHostSecret};
use serde_json::{json, Value};

use crate::{DevXError, ErrorCode, Result};

pub const METRIC_KINDS: [&str; 5] = ["cpu", "memory", "network", "disk", "gpu"];

pub fn metrics_of_host(host: &OpsHostSecret, kind: &str) -> Result<Value> {
    if !METRIC_KINDS.contains(&kind) {
        return Err(DevXError::new(
            ErrorCode::ConnInvalid,
            format!("未知的监控类型：{kind}"),
        ));
    }
    let script = if is_windows_os(&host.os) {
        format!("{WIN_PREAMBLE}\n{}", windows_script(kind))
    } else {
        linux_script(kind).to_string()
    };
    let result = exec_on_host(host, &script, Some(20_000))?;
    let raw = &result.stdout;
    let mut map = HashMap::new();
    for line in raw.lines() {
        let line = line.trim_end_matches('\r');
        if let Some(rest) = line.strip_prefix("@@") {
            if let Some((k, v)) = rest.split_once('=') {
                map.insert(k.to_string(), v.to_string());
            }
        }
    }
    let get = |key: &str| map.get(key).cloned().unwrap_or_default();
    let mut value = match kind {
        "cpu" => parse_cpu(&get),
        "memory" => parse_memory(&get),
        "network" => parse_network(&get),
        "disk" => parse_disk(&get),
        _ => parse_gpu(&get),
    };
    if let Some(obj) = value.as_object_mut() {
        obj.insert("kind".into(), json!(kind));
        obj.insert("collectedAt".into(), json!(Utc::now().to_rfc3339()));
    }
    Ok(value)
}

/// `@@stat1=cpu 1 2 ...;cpu0 1 2 ...` 形式（/proc/stat 用分号拼接）
fn parse_stat_map(blob: &str) -> HashMap<String, String> {
    let body = blob.split_once('=').map(|(_, v)| v).unwrap_or(blob);
    let mut out = HashMap::new();
    for item in body.split(';') {
        let mut sp = item.split_whitespace();
        if let Some(key) = sp.next() {
            out.insert(key.to_string(), sp.collect::<Vec<_>>().join(" "));
        }
    }
    out
}

/// `MemTotal: 16384 kB;MemFree: ...`（Linux）或 `MemTotal=...`（Windows）形式。
/// 调用方传入的已是 `@@key=` 之后的值，不能再按第一个 `=` 截断，否则 Windows
/// 的首个 `MemTotal=` 会被当成标记前缀剥掉，整页内存数据显示为 0。
fn parse_meminfo_map(blob: &str) -> HashMap<String, String> {
    let body = blob.strip_prefix("@@meminfo=").unwrap_or(blob);
    let mut out = HashMap::new();
    for item in body.split(';') {
        if let Some((k, v)) = item.split_once(':') {
            out.insert(k.trim().to_string(), v.trim().to_string());
        } else if let Some((k, v)) = item.split_once('=') {
            out.insert(k.trim().to_string(), v.trim().to_string());
        }
    }
    out
}

fn split_rows(blob: &str) -> Vec<Vec<String>> {
    blob.split(';')
        .filter(|s| !s.trim().is_empty())
        .map(|row| -> Vec<String> { row.split('|').map(|c| c.trim().to_string()).collect() })
        .filter(|row| !row.is_empty() && row.iter().any(|c| !c.is_empty()))
        .collect()
}

fn join_text(blob: &str, sep: &str) -> String {
    blob.split(';')
        .filter(|s| !s.trim().is_empty())
        .map(str::trim)
        .collect::<Vec<_>>()
        .join(sep)
}

fn human_bytes(bytes: f64) -> String {
    if !bytes.is_finite() || bytes <= 0.0 {
        return "0 B".into();
    }
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut v = bytes;
    let mut u = 0;
    while v >= 1024.0 && u < UNITS.len() - 1 {
        v /= 1024.0;
        u += 1;
    }
    if u == 0 {
        format!("{:.0} {}", v, UNITS[u])
    } else {
        format!("{:.2} {}", v, UNITS[u])
    }
}

fn pct(used: f64, total: f64) -> f64 {
    if total <= 0.0 {
        0.0
    } else {
        (used * 100.0 / total).clamp(0.0, 100.0)
    }
}

/// 百分比统一保留 2 位小数：5 秒实时刷新时能看清细微变化
fn pct2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

fn fmt_pct(v: f64) -> String {
    format!("{:.2}%", v)
}

/// 脚本直出的百分比字符串也规范成 2 位小数（如 "33" -> "33.00%"）
fn norm_pct(raw: &str) -> String {
    raw.trim()
        .trim_end_matches('%')
        .parse::<f64>()
        .map(fmt_pct)
        .unwrap_or_else(|_| raw.to_string())
}

fn card(label: &str, value: impl Into<String>, note: impl Into<String>) -> Value {
    json!({ "label": label, "value": value.into(), "note": note.into() })
}

fn section(title: &str, columns: &[&str], rows: Vec<Vec<String>>, bars: Value) -> Value {
    json!({ "title": title, "columns": columns, "rows": rows, "bars": bars })
}

// ------------------------------------------------------------------ CPU

/// `parse_stat_map` 已剥掉行首的 `cpu`/`cpuN` 键，这里直接解析数值列：
/// 0=user 1=nice 2=system 3=idle 4=iowait 5=irq 6=softirq 7=steal
fn parse_stat_line(line: &str) -> Vec<f64> {
    line.split_whitespace()
        .filter_map(|s| s.parse::<f64>().ok())
        .collect()
}

fn parse_cpu(get: &dyn Fn(&str) -> String) -> Value {
    let s1 = parse_stat_map(&get("stat1"));
    let s2 = parse_stat_map(&get("stat2"));
    let mut bars = Vec::new();
    let mut rows = Vec::new();
    let mut agg = [0.0f64; 8];
    let mut keys: Vec<String> = s2.keys().cloned().collect();
    keys.sort_by(|a, b| {
        let num = |k: &str| k.strip_prefix("cpu").and_then(|n| n.parse::<u32>().ok());
        match (num(a), num(b)) {
            (Some(x), Some(y)) => x.cmp(&y),
            (Some(_), None) => std::cmp::Ordering::Less,
            (None, Some(_)) => std::cmp::Ordering::Greater,
            _ => a.cmp(b),
        }
    });
    for key in keys {
        // /proc/stat 还有 intr / ctxt / btime / softirq 等递增计数器，
        // 只统计 cpu 与 cpuN 行，否则总体使用率会被它们污染成接近 100%
        if key != "cpu" && key.strip_prefix("cpu").and_then(|n| n.parse::<u32>().ok()).is_none() {
            continue;
        }
        let (Some(a), Some(b)) = (s1.get(&key), s2.get(&key)) else { continue };
        let (a, b) = (parse_stat_line(a), parse_stat_line(b));
        if a.is_empty() || a.len() > b.len() {
            continue;
        }
        let mut total = 0.0;
        for i in 0..a.len() {
            let d = (b[i] - a[i]).max(0.0);
            total += d;
            // 只累加总计行 cpu，避免与 cpuN 重复计算
            if key == "cpu" && i < 8 {
                agg[i] += d;
            }
        }
        let idle_a = a.get(3).copied().unwrap_or(0.0) + a.get(4).copied().unwrap_or(0.0);
        let idle_b = b.get(3).copied().unwrap_or(0.0) + b.get(4).copied().unwrap_or(0.0);
        let idle = (idle_b - idle_a).max(0.0);
        let busy_pct = if total > 0.0 { (total - idle) * 100.0 / total } else { 0.0 };
        let busy_pct = busy_pct.clamp(0.0, 100.0);
        let label = if key == "cpu" { "总计".into() } else { key.clone() };
        if key != "cpu" {
            bars.push(json!({ "label": label, "pct": pct2(busy_pct) }));
        }
        rows.push(vec![label, format!("{:.2}%", busy_pct)]);
    }
    let total: f64 = agg.iter().sum();
    let busy = total - agg[3] - agg[4];
    let usage = pct(busy, total);
    let cores = get("cores").trim().parse::<u64>().unwrap_or(0);
    let mut sections = Vec::new();
    if !rows.is_empty() {
        sections.push(section("CPU 使用率（采样 0.3s）", &["核心", "使用率"], rows, json!(bars)));
    }
    let top: Vec<Vec<String>> = split_rows(&get("top"))
        .into_iter()
        .take(10)
        .map(|r| {
            vec![
                r.first().cloned().unwrap_or_default(),
                r.get(1).cloned().unwrap_or_default(),
                norm_pct(&r.get(2).cloned().unwrap_or_default()),
                norm_pct(&r.get(3).cloned().unwrap_or_default()),
                r.get(4).cloned().unwrap_or_default(),
            ]
        })
        .collect();
    if !top.is_empty() {
        sections.push(section("CPU 占用 TOP 10", &["PID", "用户", "CPU", "内存", "命令"], top, Value::Null));
    }
    let summary = vec![
        card("总体使用率", format!("{:.2}%", usage), get("model")),
        card("逻辑核心", cores.to_string(), format!("插槽 {} · 进程 {}", get("sockets"), get("procs"))),
        card("系统 / 用户", format!("{:.2}% / {:.2}%", pct(agg[2], total), pct(agg[0] + agg[1], total)), format!("I/O 等待 {:.2}%", pct(agg[4], total))),
        card("负载 1/5/15", get("load"), "平均运行队列长度"),
    ];
    let text = join_text(&get("cpuid"), "\n");
    json!({
        "available": !summary[0]["value"].eq("0.00%") || cores > 0,
        "summary": summary,
        "sections": sections,
        "text": text,
        "note": if cores == 0 { "无法读取 /proc/stat 或 CPU 信息" } else { "" }
    })
}

// ------------------------------------------------------------------ Memory

fn parse_memory(get: &dyn Fn(&str) -> String) -> Value {
    let info = parse_meminfo_map(&get("meminfo"));
    let kb = |k: &str| -> f64 {
        info.get(k)
            .and_then(|v| v.split_whitespace().next())
            .and_then(|v| v.parse::<f64>().ok())
            .unwrap_or(0.0)
            * 1024.0
    };
    let total = kb("MemTotal");
    let avail = if kb("MemAvailable") > 0.0 { kb("MemAvailable") } else { kb("MemFree") + kb("Buffers") + kb("Cached") };
    let used = (total - avail).max(0.0);
    let swap_total = kb("SwapTotal");
    let swap_used = (swap_total - kb("SwapFree")).max(0.0);
    let cache = kb("Cached") + kb("Buffers") + kb("SReclaimable");
    let mut rows = Vec::new();
    for (key, label) in [
        ("MemTotal", "总内存"), ("MemFree", "空闲"), ("MemAvailable", "可用"),
        ("Buffers", "Buffers"), ("Cached", "Page Cache"), ("SReclaimable", "可回收 Slab"),
        ("Active", "Active"), ("Inactive", "Inactive"), ("Shmem", "共享内存"),
        ("SwapTotal", "Swap 总量"), ("SwapFree", "Swap 空闲"), ("Dirty", "脏页"),
    ] {
        let v = kb(key);
        if v > 0.0 {
            let denom = if key.starts_with("Swap") { swap_total } else { total };
            rows.push(vec![label.into(), human_bytes(v), format!("{:.2}%", pct(v, denom))]);
        }
    }
    let bars: Vec<Value> = vec![
        json!({ "label": "已用", "pct": pct2(pct(used, total)) }),
        json!({ "label": "缓存", "pct": pct2(pct(cache, total)) }),
        json!({ "label": "空闲", "pct": pct2(pct(avail, total)) }),
    ];
    let mut sections = vec![section("内存分布", &["项目", "容量", "占总内存"], rows, json!(bars))];
    let top: Vec<Vec<String>> = split_rows(&get("top"))
        .into_iter()
        .take(10)
        .map(|r| {
            let rss = r.get(3).and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.0) * 1024.0;
            vec![
                r.first().cloned().unwrap_or_default(),
                r.get(1).cloned().unwrap_or_default(),
                norm_pct(&r.get(2).cloned().unwrap_or_default()),
                human_bytes(rss),
                r.get(4).cloned().unwrap_or_default(),
            ]
        })
        .collect();
    if !top.is_empty() {
        sections.push(section("内存占用 TOP 10", &["PID", "用户", "占比", "RSS", "命令"], top, Value::Null));
    }
    let summary = vec![
        card("内存使用率", format!("{:.2}%", pct(used, total)), format!("{} / {}", human_bytes(used), human_bytes(total))),
        card("可用内存", human_bytes(avail), "MemAvailable"),
        card("缓存 / 缓冲", human_bytes(cache), format!("占比 {:.2}%", pct(cache, total))),
        card("Swap 使用", format!("{:.2}%", pct(swap_used, swap_total)), format!("{} / {}", human_bytes(swap_used), human_bytes(swap_total))),
    ];
    json!({
        "available": total > 0.0,
        "summary": summary,
        "sections": sections,
        "text": join_text(&get("vmstat"), "\n"),
        "note": if total == 0.0 { "无法读取 /proc/meminfo" } else { "" }
    })
}

// ------------------------------------------------------------------ Network

fn parse_network(get: &dyn Fn(&str) -> String) -> Value {
    let mut rows = Vec::new();
    let mut bars = Vec::new();
    let mut total_rx = 0.0;
    let mut total_tx = 0.0;
    for r in split_rows(&get("links")) {
        if r.len() < 7 {
            continue;
        }
        let rx = r[1].parse::<f64>().unwrap_or(0.0);
        let tx = r[2].parse::<f64>().unwrap_or(0.0);
        total_rx += rx;
        total_tx += tx;
        let speed = r.get(5).cloned().unwrap_or_default();
        rows.push(vec![
            r[0].clone(),
            r.get(7).cloned().unwrap_or_default(),
            speed,
            human_bytes(rx),
            human_bytes(tx),
            format!("{} / {}", r[3], r[4]),
            r[6].clone(),
        ]);
        if rx + tx > 0.0 {
            let p = if rx >= tx { pct(rx, total_rx.max(1.0)) } else { pct(tx, total_tx.max(1.0)) };
            bars.push(json!({ "label": r[0], "pct": pct2(p) }));
        }
    }
    let mut conns = Vec::new();
    let mut total_conns = 0.0;
    for r in split_rows(&get("ss")) {
        if r.len() < 2 {
            continue;
        }
        total_conns += r[1].parse::<f64>().unwrap_or(0.0);
        conns.push(vec![r[0].clone(), r[1].clone()]);
    }
    let mut sections = Vec::new();
    if !rows.is_empty() {
        sections.push(section("网卡流量（累计收发）", &["网卡", "MAC", "速率", "RX", "TX", "错误 收/发", "状态"], rows.clone(), json!(bars)));
    }
    if !conns.is_empty() {
        sections.push(section("TCP 连接状态", &["状态", "数量"], conns, Value::Null));
    }
    let iface_count = rows.len();
    let summary = vec![
        card("网卡数", iface_count.to_string(), join_text(&get("addrs"), " ")),
        card("累计接收", human_bytes(total_rx), format!("速率 {}", get("rx_rate"))),
        card("累计发送", human_bytes(total_tx), format!("速率 {}", get("tx_rate"))),
        card("TCP 连接 / 监听", format!("{:.0} / {}", total_conns, get("ports")), "连接状态统计"),
    ];
    let text = [join_text(&get("route"), "\n"), join_text(&get("dns"), "\n")]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("\n\n");
    json!({
        "available": !rows.is_empty(),
        "summary": summary,
        "sections": sections,
        "text": text,
        "note": if rows.is_empty() { "无法读取网卡统计（需 /sys/class/net 或 Get-NetAdapter）" } else { "" }
    })
}

// ------------------------------------------------------------------ Disk

fn parse_disk(get: &dyn Fn(&str) -> String) -> Value {
    let fs_map: HashMap<String, String> = split_rows(&get("fs"))
        .into_iter()
        .filter(|r| r.len() >= 2)
        .map(|r| (r[0].clone(), r[1].clone()))
        .collect();
    let inode_map: HashMap<String, String> = split_rows(&get("inode"))
        .into_iter()
        .filter(|r| r.len() >= 2)
        .map(|r| (r[0].clone(), norm_pct(&r[1])))
        .collect();
    let mut rows = Vec::new();
    let mut bars = Vec::new();
    let mut root_total = 0.0;
    let mut root_used = 0.0;
    let mut root_avail = 0.0;
    let mut root_pct = String::new();
    for r in split_rows(&get("df")) {
        if r.len() < 6 {
            continue;
        }
        let mount = &r[5];
        let total = r[1].parse::<f64>().unwrap_or(0.0);
        let used = r[2].parse::<f64>().unwrap_or(0.0);
        let avail = r[3].parse::<f64>().unwrap_or(0.0);
        let p = r[4].trim_end_matches('%').parse::<f64>().unwrap_or(0.0);
        if mount == "/" || (root_total == 0.0 && mount.starts_with('/')) {
            root_total = total;
            root_used = used;
            root_avail = avail;
            root_pct = format!("{:.2}%", p);
        }
        rows.push(vec![
            mount.clone(),
            fs_map.get(mount).cloned().unwrap_or_default(),
            human_bytes(total),
            human_bytes(used),
            human_bytes(avail),
            format!("{:.2}%", p),
            inode_map.get(mount).cloned().unwrap_or_default(),
        ]);
        if mount.starts_with('/') {
            bars.push(json!({ "label": mount, "pct": pct2(p) }));
        }
    }
    let mut sections = Vec::new();
    if !rows.is_empty() {
        sections.push(section("分区使用率", &["挂载点", "文件系统", "容量", "已用", "可用", "使用率", "inode"], rows.clone(), json!(bars)));
    }
    let io: Vec<Vec<String>> = split_rows(&get("diskstats"))
        .into_iter()
        .take(16)
        .map(|r| {
            vec![
                r.first().cloned().unwrap_or_default(),
                human_bytes(r.get(1).and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.0) * 512.0),
                human_bytes(r.get(2).and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.0) * 512.0),
                r.get(3).cloned().unwrap_or_default(),
                r.get(4).cloned().unwrap_or_default(),
            ]
        })
        .collect();
    if !io.is_empty() {
        sections.push(section("块设备 I/O（累计扇区）", &["设备", "读取", "写入", "读请求", "写请求"], io, Value::Null));
    }
    let part_count = rows.len();
    let summary = vec![
        card("根分区使用率", root_pct, format!("{} / {}", human_bytes(root_used), human_bytes(root_total))),
        card("根分区可用", human_bytes(root_avail), "/"),
        card("分区数量", part_count.to_string(), "含挂载的本地与网络文件系统"),
        card("inode 使用率", inode_map.get("/").map(|v| norm_pct(v)).unwrap_or_else(|| "-".into()), "根分区 inode"),
    ];
    json!({
        "available": !rows.is_empty(),
        "summary": summary,
        "sections": sections,
        "text": join_text(&get("lsblk"), "\n"),
        "note": if rows.is_empty() { "无法读取磁盘分区信息" } else { "" }
    })
}

// ------------------------------------------------------------------ GPU

fn parse_gpu(get: &dyn Fn(&str) -> String) -> Value {
    let mut rows = Vec::new();
    let mut bars = Vec::new();
    let mut total_mem = 0.0;
    let mut used_mem = 0.0;
    let mut max_util = 0.0f64;
    for r in split_rows(&get("nv")) {
        if r.len() < 4 {
            continue;
        }
        let used = r[2].parse::<f64>().unwrap_or(0.0) * 1024.0 * 1024.0;
        let total = r[3].parse::<f64>().unwrap_or(0.0) * 1024.0 * 1024.0;
        let util = r.get(4).and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.0);
        total_mem += total;
        used_mem += used;
        max_util = max_util.max(util);
        bars.push(json!({ "label": format!("GPU {}", r[0]), "pct": pct2(util) }));
        let temp = r.get(5).cloned().unwrap_or_default();
        let source = r.get(6).cloned().unwrap_or_else(|| "NVIDIA".into());
        rows.push(vec![
            format!("GPU {} · {}", r[0], r[1]),
            format!("{:.2}%", util),
            format!("{} / {}", human_bytes(used), human_bytes(total)),
            if temp.is_empty() || temp == "-" { "-".into() } else { format!("{temp}°C") },
            source,
        ]);
    }
    let pci = join_text(&get("pci"), "\n");
    let rocm = join_text(&get("rocm"), "\n");
    if rows.is_empty() {
        for line in pci.lines().filter(|l| !l.trim().is_empty()) {
            rows.push(vec![line.trim().to_string(), "-".into(), "-".into(), "-".into(), "PCI".into()]);
        }
    }
    let vendor = get("vendor");
    let summary = vec![
        card("GPU 数量", rows.len().to_string(), if vendor.is_empty() { " PCI 显示设备" } else { &vendor }),
        card("最高利用率", if vendor == "WMI" { "-".into() } else { format!("{:.2}%", max_util) }, if vendor == "NVIDIA" { "nvidia-smi 实时采样" } else { "WMI 只读探测" }),
        card("显存使用", if vendor == "WMI" { "-".into() } else { format!("{:.2}%", pct(used_mem, total_mem)) }, if vendor == "WMI" { "WMI 仅提供显存容量".into() } else { format!("{} / {}", human_bytes(used_mem), human_bytes(total_mem)) }),
        card("检测方式", if vendor == "NVIDIA" { "nvidia-smi" } else if !rocm.is_empty() { "rocm-smi" } else { "lspci / WMI" }, "只读探测"),
    ];
    let text = [join_text(&get("text"), "\n"), rocm, pci]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("\n\n");
    json!({
        "available": !rows.is_empty(),
        "summary": summary,
        "sections": if rows.is_empty() { vec![] } else {
            vec![section("显卡设备", &["设备", "利用率", "显存", "温度", "来源"], rows.clone(), json!(bars))]
        },
        "text": text,
        "note": if rows.is_empty() { "未检测到独立显卡或未安装 nvidia-smi / lspci" } else { "" }
    })
}

// ------------------------------------------------------------------ Linux 采集脚本

fn linux_script(kind: &str) -> &'static str {
    match kind {
        "cpu" => LINUX_CPU,
        "memory" => LINUX_MEMORY,
        "network" => LINUX_NETWORK,
        "disk" => LINUX_DISK,
        _ => LINUX_GPU,
    }
}

const LINUX_CPU: &str = r#"
printf '@@model=%s\n' "$(awk -F': ' '/^model name/{print $2; exit}' /proc/cpuinfo 2>/dev/null)"
printf '@@cores=%s\n' "$(nproc 2>/dev/null || getconf _NPROCESSORS_ONLN 2>/dev/null)"
printf '@@sockets=%s\n' "$(grep -c '^physical id' /proc/cpuinfo 2>/dev/null)"
printf '@@load=%s\n' "$(cut -d' ' -f1-3 /proc/loadavg 2>/dev/null)"
printf '@@procs=%s\n' "$(ps -e --no-headers 2>/dev/null | wc -l | tr -d ' ')"
printf '@@stat1=%s\n' "$(tr '\n' ';' < /proc/stat 2>/dev/null)"
sleep 0.3
printf '@@stat2=%s\n' "$(tr '\n' ';' < /proc/stat 2>/dev/null)"
printf '@@top=%s\n' "$(ps -eo pid=,user=,%cpu=,%mem=,args= --sort=-%cpu 2>/dev/null | head -10 | awk '{printf "%s|%s|%s|%s|%s;",$1,$2,$3,$4,substr($0,index($0,$5))}')"
printf '@@cpuid=%s\n' "$(lscpu 2>/dev/null | grep -E '^(Architecture|Model name|CPU\(s\)|Thread|Core|Socket|Virtualization|CPU MHz)' | head -12 | tr '\n' ';')"
printf '@@done=1\n'
"#;

const LINUX_MEMORY: &str = r#"
printf '@@meminfo=%s\n' "$(tr '\n' ';' < /proc/meminfo 2>/dev/null)"
printf '@@top=%s\n' "$(ps -eo pid=,user=,%mem=,rss=,args= --sort=-%mem 2>/dev/null | head -10 | awk '{printf "%s|%s|%s|%s|%s;",$1,$2,$3,$4,substr($0,index($0,$5))}')"
printf '@@vmstat=%s\n' "$(vmstat -s 2>/dev/null | head -20 | tr '\n' ';')"
printf '@@done=1\n'
"#;

const LINUX_NETWORK: &str = r#"
_r1=""
_rates=""
for _f in /sys/class/net/*; do
  _n=$(basename "$_f" 2>/dev/null)
  [ "$_n" = "lo" ] && continue
  _rx=$(cat "$_f/statistics/rx_bytes" 2>/dev/null || echo 0)
  _tx=$(cat "$_f/statistics/tx_bytes" 2>/dev/null || echo 0)
  _r1="$_r1$_n|$_rx|$_tx;"
done
sleep 0.3
_links=""
for _f in /sys/class/net/*; do
  _n=$(basename "$_f" 2>/dev/null)
  [ "$_n" = "lo" ] && continue
  _rx=$(cat "$_f/statistics/rx_bytes" 2>/dev/null || echo 0)
  _tx=$(cat "$_f/statistics/tx_bytes" 2>/dev/null || echo 0)
  _re=$(cat "$_f/statistics/rx_errors" 2>/dev/null || echo 0)
  _te=$(cat "$_f/statistics/tx_errors" 2>/dev/null || echo 0)
  _sp=$(cat "$_f/speed" 2>/dev/null || echo "-")
  [ "$_sp" = "-1" ] && _sp="-"
  _st=$(cat "$_f/operstate" 2>/dev/null || echo "-")
  _mac=$(cat "$_f/address" 2>/dev/null || echo "-")
  _links="$_links$_n|$_rx|$_tx|$_re|$_te|$_sp|$_st|$_mac;"
  _old=$(printf '%s' "$_r1" | tr ';' '\n' | awk -F'|' -v n="$_n" '$1==n{print $2" "$3}')
  _orx=$(echo $_old | awk '{print $1}')
  _otx=$(echo $_old | awk '{print $2}')
  [ -z "$_orx" ] && _orx=$_rx
  [ -z "$_otx" ] && _otx=$_tx
  _rr=$(( (_rx - _orx) * 3 ))
  _tt=$(( (_tx - _otx) * 3 ))
  [ "$_rr" -lt 0 ] && _rr=0
  [ "$_tt" -lt 0 ] && _tt=0
  _rates="$_rates$_n|rx:$_rr|tx:$_tt;"
done
printf '@@links=%s\n' "$_links"
printf '@@rates=%s\n' "$_rates"
printf '@@rx_rate=%s\n' "$(printf '%s' "$_rates" | tr ';' '\n' | awk -F'|' '{split($2,a,":");s+=a[2]} END{printf "%.2f B/s",s/1024}')"
printf '@@tx_rate=%s\n' "$(printf '%s' "$_rates" | tr ';' '\n' | awk -F'|' '{split($3,a,":");s+=a[2]} END{printf "%.2f B/s",s/1024}')"
printf '@@ss=%s\n' "$(ss -ant 2>/dev/null | awk 'NR>1{print $1}' | sort | uniq -c | sort -rn | awk '{printf "%s|%s;",$2,$1}')"
printf '@@ports=%s\n' "$(ss -lntup 2>/dev/null | wc -l | tr -d ' ')"
printf '@@addrs=%s\n' "$(hostname -I 2>/dev/null)"
printf '@@route=%s\n' "$(ip route 2>/dev/null | head -20 | tr '\n' ';')"
printf '@@dns=%s\n' "$(grep -E '^nameserver' /etc/resolv.conf 2>/dev/null | tr '\n' ';')"
printf '@@done=1\n'
"#;

const LINUX_DISK: &str = r#"
printf '@@df=%s\n' "$(df -P -B1 2>/dev/null | awk 'NR>1{printf "%s|%s|%s|%s|%s|%s;",$1,$2,$3,$4,$5,$6}')"
printf '@@fs=%s\n' "$(df -PT -B1 2>/dev/null | awk 'NR>1{printf "%s|%s;",$7,$2}')"
printf '@@inode=%s\n' "$(df -Pi 2>/dev/null | awk 'NR>1{printf "%s|%s;",$6,$5}')"
printf '@@diskstats=%s\n' "$(awk '$3 ~ /^(sd|vd|nvme|hd|xvd|md)/ {printf "%s|%s|%s|%s|%s;",$3,$6,$7,$4,$8}' /proc/diskstats 2>/dev/null | head -20)"
printf '@@lsblk=%s\n' "$(lsblk -o NAME,SIZE,TYPE,FSTYPE,MOUNTPOINT 2>/dev/null | head -30 | tr '\n' ';')"
printf '@@done=1\n'
"#;

const LINUX_GPU: &str = r#"
if command -v nvidia-smi >/dev/null 2>&1; then
  printf '@@vendor=NVIDIA\n'
  printf '@@nv=%s\n' "$(nvidia-smi --query-gpu=index,name,memory.used,memory.total,utilization.gpu,temperature.gpu --format=csv,noheader,nounits 2>/dev/null | awk -F', ' '{printf "%s|%s|%s|%s|%s|%s;",$1,$2,$3,$4,$5,$6}')"
  printf '@@text=%s\n' "$(nvidia-smi 2>/dev/null | tr '\n' ';')"
else
  printf '@@vendor=\n'
  printf '@@pci=%s\n' "$(lspci 2>/dev/null | grep -iE 'vga|3d|display' | head -10 | tr '\n' ';')"
  printf '@@rocm=%s\n' "$(rocm-smi --showproductname 2>/dev/null | head -30 | tr '\n' ';')"
fi
printf '@@done=1\n'
"#;

// ------------------------------------------------------------------ Windows 采集脚本

fn windows_script(kind: &str) -> &'static str {
    match kind {
        "cpu" => WINDOWS_CPU,
        "memory" => WINDOWS_MEMORY,
        "network" => WINDOWS_NETWORK,
        "disk" => WINDOWS_DISK,
        _ => WINDOWS_GPU,
    }
}

const WIN_PREAMBLE: &str = r#"
$ErrorActionPreference = 'SilentlyContinue'
function Emit([string]$k, [string]$v) {
  $flat = ([string]$v) -replace '[\r\n]+', ' '
  Write-Output ("@@" + $k + "=" + $flat.Trim())
}
"#;

const WINDOWS_CPU: &str = r#"
$cpus = @(Get-CimInstance Win32_Processor)
$model = if ($cpus.Count -gt 0) { $cpus[0].Name } else { '' }
$cores = ($cpus | Measure-Object -Property NumberOfLogicalProcessors -Sum).Sum
$sockets = $cpus.Count
$load = (Get-CimInstance Win32_Processor | Measure-Object -Property LoadPercentage -Average).Average
$procs = @(Get-Process).Count
Emit 'model' $model
Emit 'cores' $cores
Emit 'sockets' $sockets
Emit 'load' ("{0:N2}" -f [double]$load)
Emit 'procs' $procs
function StatLine {
  $lines = @(Get-CimInstance Win32_PerfRawData_PerfOS_Processor | ForEach-Object {
    $user = [double]$_.PercentUserTime
    $priv = [double]$_.PercentPrivilegedTime
    $idle = [double]$_.PercentIdleTime
    $k = if ($_.Name -eq '_Total') { 'cpu' } else { "cpu$($_.Name)" }
    "$k $user 0 $priv $idle 0 0"
  })
  return ($lines -join ';')
}
$stat1 = StatLine
Start-Sleep -Milliseconds 300
$stat2 = StatLine
Emit 'stat1' $stat1
Emit 'stat2' $stat2
$memTotal = [double](Get-CimInstance Win32_OperatingSystem).TotalVisibleMemorySize * 1024
$cores = [math]::Max(1, [double]$cores)
$topRows = @(Get-CimInstance Win32_PerfFormattedData_PerfProc_Process | Where-Object { $_.Name -ne '_Total' -and $_.Name -ne 'Idle' } | Sort-Object PercentProcessorTime -Descending | Select-Object -First 10 | ForEach-Object {
  "$($_.IDProcess)|$($_.Name)|$([math]::Round([double]$_.PercentProcessorTime / $cores,2))|$([math]::Round([double]$_.WorkingSet * 100 / [math]::Max(1,$memTotal),2))|$($_.Name)"
})
if ($topRows.Count -eq 0) {
  $topRows = @(Get-Process | Sort-Object CPU -Descending | Select-Object -First 10 | ForEach-Object {
    "$($_.Id)|$($_.ProcessName)|-|$([math]::Round([double]$_.WorkingSet64 * 100 / [math]::Max(1,$memTotal),2))|$($_.ProcessName)"
  })
}
Emit 'top' ($topRows -join ';')
Emit 'cpuid' (($cpus | ForEach-Object { "$($_.Name) @ $($_.MaxClockSpeed) MHz" }) -join ';')
Emit 'done' '1'
"#;

const WINDOWS_MEMORY: &str = r#"
$os = Get-CimInstance Win32_OperatingSystem
# 与 Linux /proc/meminfo 统一按 kB 输出，parse_memory 会统一乘 1024 转为字节
$totalKB = [double]$os.TotalVisibleMemorySize
$freeKB = [double]$os.FreePhysicalMemory
$pf = @(Get-CimInstance Win32_PageFileUsage -ErrorAction SilentlyContinue)
$swapTotalMB = ($pf | Measure-Object -Property AllocatedBaseSize -Sum).Sum
$swapUsedMB = ($pf | Measure-Object -Property CurrentUsage -Sum).Sum
if (-not $swapTotalMB) { $swapTotalMB = 0 }
if (-not $swapUsedMB) { $swapUsedMB = 0 }
$swapTotalKB = [double]$swapTotalMB * 1024
$swapFreeKB = [math]::Max(0, $swapTotalKB - [double]$swapUsedMB * 1024)
Emit 'meminfo' ("MemTotal=$([math]::Round($totalKB));MemFree=$([math]::Round($freeKB));MemAvailable=$([math]::Round($freeKB));SwapTotal=$([math]::Round($swapTotalKB));SwapFree=$([math]::Round($swapFreeKB))")
$top = (Get-Process | Sort-Object WorkingSet64 -Descending | Select-Object -First 10 | ForEach-Object { "$($_.Id)|$($_.ProcessName)|$([math]::Round([double]$_.WorkingSet64 * 100 / [math]::Max(1,$totalKB*1024),2))|$(if($_.WorkingSet64){[math]::Round($_.WorkingSet64/1024)}else{0})|$($_.ProcessName)" }) -join ';'
Emit 'top' $top
Emit 'vmstat' ("TotalVisible=$([math]::Round($totalKB/1024))MB;FreePhysical=$([math]::Round($freeKB/1024))MB;SwapTotal=$([math]::Round($swapTotalMB))MB")
Emit 'done' '1'
"#;

const WINDOWS_NETWORK: &str = r#"
$stats1 = @{}
Get-NetAdapter | Where-Object { $_.Status -eq 'Up' } | ForEach-Object {
  $s = Get-NetAdapterStatistics -Name $_.Name -ErrorAction SilentlyContinue
  if ($s) { $stats1[$_.Name] = @([double]$s.ReceivedBytes, [double]$s.SentBytes) }
}
Start-Sleep -Milliseconds 300
$rxRate = 0.0
$txRate = 0.0
$links = (Get-NetAdapter | Where-Object { $_.Status -eq 'Up' } | ForEach-Object {
  $s = Get-NetAdapterStatistics -Name $_.Name -ErrorAction SilentlyContinue
  if ($s -and $stats1.ContainsKey($_.Name)) {
    $rxRate += [math]::Max(0, [double]$s.ReceivedBytes - $stats1[$_.Name][0]) / 0.3
    $txRate += [math]::Max(0, [double]$s.SentBytes - $stats1[$_.Name][1]) / 0.3
  }
  "$($_.Name)|$([double]$s.ReceivedBytes)|$([double]$s.SentBytes)|$([double]$s.ReceivedPacketErrors)|$([double]$s.SentPacketErrors)|$($_.LinkSpeed)|$($_.Status)|$($_.MacAddress)"
}) -join ';'
Emit 'links' $links
Emit 'rx_rate' ("{0:N2} B/s" -f $rxRate)
Emit 'tx_rate' ("{0:N2} B/s" -f $txRate)
$conns = @(Get-NetTCPConnection -ErrorAction SilentlyContinue)
$ss = ($conns | Group-Object State | Sort-Object Count -Descending | ForEach-Object { "$($_.Name)|$($_.Count)" }) -join ';'
Emit 'ss' $ss
Emit 'ports' ($conns | Where-Object { $_.State -eq 'Listen' }).Count
Emit 'addrs' ((Get-NetIPAddress -AddressFamily IPv4 | Where-Object { $_.IPAddress -ne '127.0.0.1' } | ForEach-Object { $_.IPAddress }) -join ' ')
Emit 'route' ((Get-NetRoute -DestinationPrefix '0.0.0.0/0' | ForEach-Object { "$($_.DestinationPrefix) via $($_.NextHop)" }) -join ';')
Emit 'dns' ((Get-DnsClientServerAddress -AddressFamily IPv4 | ForEach-Object { $_.ServerAddresses }) -join ';')
Emit 'done' '1'
"#;

const WINDOWS_DISK: &str = r#"
$disks = @(Get-CimInstance Win32_LogicalDisk -Filter 'DriveType=3')
$df = ($disks | ForEach-Object { "$($_.DeviceID)|$([double]$_.Size)|$([double]($_.Size - $_.FreeSpace))|$([double]$_.FreeSpace)|$([math]::Round(($_.Size - $_.FreeSpace)*100/[math]::Max(1,$_.Size),1))|$($_.DeviceID)" }) -join ';'
Emit 'df' $df
Emit 'fs' ($disks | ForEach-Object { "$($_.DeviceID)|NTFS" }) -join ';'
Emit 'inode' ''
Emit 'diskstats' ''
Emit 'lsblk' ((Get-CimInstance Win32_DiskDrive | ForEach-Object { "$($_.Model) $([math]::Round($_.Size/1GB,1)) GB" }) -join ';')
Emit 'done' '1'
"#;

const WINDOWS_GPU: &str = r#"
$gpus = @(Get-CimInstance Win32_VideoController)
$nv = @()
if (Get-Command nvidia-smi -ErrorAction SilentlyContinue) {
  $nv = @(nvidia-smi --query-gpu=index,name,memory.used,memory.total,utilization.gpu,temperature.gpu --format=csv,noheader,nounits 2>$null | ForEach-Object {
    $f = $_ -split ',\s*'
    if ($f.Count -ge 6) { "$($f[0])|$($f[1])|$($f[2])|$($f[3])|$($f[4])|$($f[5])|NVIDIA" }
  })
}
if ($nv.Count -gt 0) {
  Emit 'nv' ($nv -join ';')
  Emit 'vendor' 'NVIDIA'
  Emit 'text' (((nvidia-smi 2>$null | Out-String) -replace '[\r\n]+', ';').Trim())
} else {
  $rows = ($gpus | ForEach-Object { "$($_.DeviceID)|$($_.Name)|0|$([math]::Round([double]$_.AdapterRAM/1MB))|0|-|WMI" }) -join ';'
  Emit 'nv' $rows
  Emit 'vendor' 'WMI'
  Emit 'text' (($gpus | ForEach-Object { "$($_.Name) | Driver $($_.DriverVersion) | $($_.VideoProcessor) | AdapterRAM $([math]::Round([double]$_.AdapterRAM/1MB)) MB" }) -join ';')
}
Emit 'done' '1'
"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_meminfo_kb_unit_matches_linux_parser() {
        let get = |k: &str| match k {
            "meminfo" => "MemTotal=16777216;MemFree=4194304;MemAvailable=4194304;SwapTotal=2097152;SwapFree=1048576".into(),
            _ => String::new(),
        };
        let v = parse_memory(&get);
        assert_eq!(v["summary"][0]["value"], "75.00%");
        assert_eq!(v["summary"][0]["note"], "12.00 GB / 16.00 GB");
        assert_eq!(v["summary"][3]["value"], "50.00%");
    }

    #[test]
    fn linux_meminfo_colon_format_still_parses() {
        let get = |k: &str| match k {
            "meminfo" => "MemTotal: 16777216 kB;MemFree: 4194304 kB;MemAvailable: 4194304 kB;SwapTotal: 0 kB;SwapFree: 0 kB".into(),
            _ => String::new(),
        };
        let v = parse_memory(&get);
        assert_eq!(v["summary"][0]["value"], "75.00%");
        assert_eq!(v["summary"][0]["note"], "12.00 GB / 16.00 GB");
    }

    #[test]
    fn windows_cpu_statline_maps_user_system_idle() {
        let get = |k: &str| match k {
            "stat1" => "cpu 100 0 50 850 0 0 0;cpu0 100 0 50 850 0 0 0".into(),
            "stat2" => "cpu 200 0 100 1700 0 0 0;cpu0 200 0 100 1700 0 0 0".into(),
            "cores" => "1".into(),
            _ => String::new(),
        };
        let v = parse_cpu(&get);
        assert_eq!(v["summary"][0]["value"], "15.00%");
        assert_eq!(v["summary"][2]["value"], "5.00% / 10.00%");
    }

    #[test]
    fn wmi_gpu_row_reports_source_and_no_fake_utilization() {
        let get = |k: &str| match k {
            "nv" => "0|Intel UHD|0|512|0|-|WMI".into(),
            "vendor" => "WMI".into(),
            _ => String::new(),
        };
        let v = parse_gpu(&get);
        assert_eq!(v["summary"][1]["value"], "-");
        assert_eq!(v["summary"][2]["value"], "-");
        assert_eq!(v["sections"][0]["rows"][0][4], "WMI");
        assert_eq!(v["sections"][0]["rows"][0][3], "-");
    }
}
