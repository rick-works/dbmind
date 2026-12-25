//! DevX 桌面壳（Tauri）。
//!
//! ## 为什么是「壳 + 本地 HTTP」，而不是 IPC 命令
//!
//! 前端整份代码都按 HTTP 契约写（`frontend/src/api/index.js` 的 `baseURL` 是空的相对路径），
//! 桌面版沿用这条链路，于是 Web 版与桌面版共享**同一份前端产物、同一套错误结构、同一份契约**。
//! 给桌面单独发明一套 IPC，等于把每个接口实现两遍，然后眼看着它们漂开 ——
//! 数据库客户端真正难对付的从来不是传输方式，而是"两套实现行为不一致"。
//! （内核侧 `devx_web::spawn_embedded` 的注释也是这个口径。）
//!
//! ## 端口怎么定
//!
//! 先探默认端口上是不是**已经有同族实例**在跑（用户可能先前用 `devx-web.exe` 起过，
//! 或者双击了两次图标）：
//!
//! - 是 → **复用它**，不再起第二份引擎。这不是省内存的问题：两份进程同时写同一份
//!   SQLite 元数据库，迟早出事。
//! - 否 → 在默认端口上起内嵌实例；端口被别人占了就往后找一个空闲的。
//!
//! 探测认的是 `GET /api/devx/health` 的响应内容，而不是"端口能连上" ——
//! 端口上蹲着别的程序时，必须**另找端口**而不是把窗口指向它。

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
// 这个 bin 没有单元测试（测试都在各个 lib 里），整份入口不参与「测试目标」的编译。
// 原因不是省事：`tauri::generate_context!` 会把前端资产压缩写进 OUT_DIR，而 tauri-codegen
// 是「文件不存在才 create + 写」，`cargo clippy --workspace --all-targets` 会同时编 bin 与
// bin-test 两个单元，它们共用同一个 OUT_DIR，首次生成时撞在同一个哈希文件上，报
// `failed to write asset ... 拒绝访问 (os error 5)`。只留一个单元即可根除；
// `cargo build` / `cargo clippy`（非测试目标）的行为完全不变。
#![cfg(not(test))]

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use std::path::Path;

use sysinfo::System;
use tauri::{Emitter, Manager, RunEvent, WebviewUrl, WebviewWindowBuilder};
use tauri_plugin_dialog::DialogExt;

/// 读 `java -version` 的主版本号（`17.0.20` → 17；`1.8.0_401` → 8）。
fn java_major(exe: &Path) -> Option<u32> {
    let mut cmd = std::process::Command::new(exe);
    devx_core::hide_console(&mut cmd); // GUI 子系统里不藏的话，探测版本会闪一个黑窗
    let out = cmd.arg("-version").output().ok()?;
    // java 把版本打进 stderr，别读 stdout
    let text = String::from_utf8_lossy(&out.stderr);
    let num = text.split("version \"").nth(1)?.split('"').next()?;
    let mut parts = num.split('.');
    let first: u32 = parts.next()?.parse().ok()?;
    if first == 1 {
        return parts.next()?.parse().ok();
    }
    Some(first)
}

/// 挑一个 Java 17+ 固定成 `DEVX_JAVA`。
///
/// 为什么壳要管这件事：内核按 `DEVX_JAVA` > 包自带 `jre`/`jdk` > `JAVA_HOME` > `PATH`
/// 解析 Java（自带那一层是后来补的，四个壳共用），而
/// **双击启动**的桌面壳不经过 `scripts/start.ps1`（那里会挑 17+ 并临时设好环境变量），
/// 于是它用机器默认的 Java —— 很常见是 8 / 11，表现是「所有走 Java 宿主的数据源
/// （SQL Server / Mongo / Redis / ES / JDBC）都报 DEVX-DRV-0002 驱动宿主未就绪」，
/// 而提示里看不出根因是版本。用户实测撞过，所以这里做一次主动选择。
///
/// 顺序：已有的 DEVX_JAVA > exe 旁的 jre / jdk（便携版可自带）> JAVA_HOME >
/// 宿主用的 Java 可执行文件名：Windows 是 `java.exe`，其它平台是 `java`。
///
/// ⚠️ 这里（以及下面的 JAVA_HOME / PATH 查找）原先一律写死 `java.exe` —— 在 macOS / Linux
/// 上等于"永远找不到 Java"，连包自带的 `jre/` 也形同虚设。见 release-notes/v1.2.2.md。
fn java_bin_name() -> &'static str {
    if cfg!(windows) {
        "java.exe"
    } else {
        "java"
    }
}

/// PATH > 常见安装目录。多个候选时取版本最高的那个。
fn ensure_java() {
    let java_bin = java_bin_name();

    if let Some(existing) = std::env::var_os("DEVX_JAVA") {
        let path = PathBuf::from(existing);
        if path.is_file() {
            eprintln!("Java 宿主：沿用已有的 DEVX_JAVA = {}", path.display());
            return;
        }
    }

    // 包**自带**的运行时（资源根下的 jre/ 或 jdk/）单独成一层：只要 ≥17 就直接用它，
    // **不**参与后面的"取版本最高"。
    //
    // 这一层是必须的：包自带 JRE 的用意就是"不依赖目标机器装了什么"，
    // 若还跟系统 Java 比版本，用户机器上有个更新的 Java 就会顶掉它，
    // 自带运行时等于白打（实测踩过：包里带 17、机器上有 25，壳选了 25）。
    //
    // 资源根由 `devx_core::paths::app_resource_roots` 给：Windows 在 exe 旁、
    // macOS 在 `.app/Contents/Resources/`、Linux 在 `usr/lib/<产品名>/`。
    let bundled_java =
        |sub: &str| devx_core::paths::find_resource_path(&format!("{sub}/bin/{java_bin}"));
    for sub in ["jre", "jdk"] {
        let Some(bundled) = bundled_java(sub) else {
            continue;
        };
        if let Some(major) = java_major(&bundled) {
            if major >= 17 {
                eprintln!("Java 宿主：使用自带的运行时 {}（版本 {major}）", bundled.display());
                std::env::set_var("DEVX_JAVA", &bundled);
                return;
            }
            eprintln!("Java 宿主：自带的运行时版本过低（{major}），改为查找系统上的 Java 17+");
        }
    }

    let mut candidates: Vec<PathBuf> = Vec::new();

    // 系统上找：JAVA_HOME / PATH / 常见安装目录 —— 这几处**取版本最高的那个**
    // 自带运行时版本不合规时，仍把它作为候选（至少有个可用的）
    for sub in ["jre", "jdk"] {
        if let Some(candidate) = bundled_java(sub) {
            candidates.push(candidate);
        }
    }
    if let Some(home) = std::env::var_os("JAVA_HOME") {
        let candidate = PathBuf::from(home).join("bin").join(java_bin);
        if candidate.is_file() {
            candidates.push(candidate);
        }
    }
    if let Some(path_var) = std::env::var_os("PATH") {
        for entry in std::env::split_paths(&path_var) {
            let candidate = entry.join(java_bin);
            if candidate.is_file() {
                candidates.push(candidate);
            }
        }
    }
    // 常见安装位置（**仅 Windows**）：JDK 装在这里时通常没有配进 JAVA_HOME / PATH。
    // macOS 的 JDK 在 /Library/Java/JavaVirtualMachines，`/usr/bin/java` 会挂过去，
    // 上面 PATH 那一条已经覆盖，所以这里不需要按平台再列一遍目录。
    if cfg!(windows) {
        for root in [
            "C:\\Program Files\\Java",
            "C:\\Program Files\\Eclipse Adoptium",
            "C:\\Program Files\\Microsoft\\jdk",
            "D:\\develop\\tools",
        ] {
            if let Ok(entries) = std::fs::read_dir(root) {
                for entry in entries.flatten() {
                    let candidate = entry.path().join("bin").join(java_bin);
                    if candidate.is_file() {
                        candidates.push(candidate);
                    }
                }
            }
        }
    }

    let mut best: Option<(u32, PathBuf)> = None;
    for candidate in candidates {
        if let Some(major) = java_major(&candidate) {
            if major >= 17 && best.as_ref().map(|(m, _)| major > *m).unwrap_or(true) {
                best = Some((major, candidate));
            }
        }
    }

    match best {
        Some((major, path)) => {
            eprintln!("Java 宿主：选中 {}（版本 {major}）", path.display());
            // 进程内设置：内核 spawn java 时继承当前进程环境，所以对它同样有效。
            // 只在起内核之前调用一次，此时还没有别的线程读环境，安全。
            std::env::set_var("DEVX_JAVA", &path);
        }
        None => eprintln!(
            "Java 宿主：没找到 Java 17+ —— 走 Java 宿主的数据源会报 DEVX-DRV-0002，\
             可安装 JDK 17+ 或设置 DEVX_JAVA 指向它"
        ),
    }
}

/// 退出时清场：把**本项目的**其它进程与 Java 宿主一并收掉。
///
/// 为什么需要它：桌面壳有两种运行形态 ——
///   · 自己起内嵌内核（同进程，壳退端口自然释放，无需处理）；
///   · **复用**了外部已经跑着的 `devx-web.exe`（多个壳共享一份引擎）。
///     后者的进程与端口**不会**随壳退出而消失。
/// 另外 Java 宿主（Mongo / Redis / ES / JDBC 的连接都靠它）是内核 spawn 出来的
/// **独立子进程**，壳一退就成了孤儿进程，白占内存。
///
/// 匹配口径刻意收窄，避免误伤：
///   · `devx-web.exe` —— 要求可执行文件路径**与本程序在同一目录**；
///   · `java` —— 要求命令行里出现 `devx-agent`（我们四个宿主 jar 的名字特征），
///     这样别人家的 JVM 不会被牵连。
fn cleanup_child_processes() {
    // 计时：这一步站在「用户点了关闭」到「窗口真的消失」之间，慢一点就会被感知成"点 × 反应慢"
    let t0 = Instant::now();
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()));

    // System::new_all() 一步拿全量进程信息：各版本 sysinfo 都有这个入口，
    // 而"按需刷新"的 API（RefreshKind / ProcessesToUpdate）跨版本差异很大（踩过 API 不存在的坑）。
    // 退出清场只跑一次，全量刷新那点开销无所谓。
    let sys = System::new_all();

    let me = std::process::id();
    let mut killed = 0usize;

    for (pid, process) in sys.processes() {
        let pid_u32 = pid.as_u32();
        if pid_u32 == me {
            continue;
        }

        let exe_path = process.exe();
        let cmd = process.cmd().iter().map(|a| a.to_string_lossy().to_lowercase()).collect::<Vec<_>>().join(" ");

        let is_our_web = process
            .name()
            .to_string_lossy()
            .eq_ignore_ascii_case(WEB_EXE_NAME)
            && match (&exe_dir, exe_path) {
                (Some(dir), Some(exe)) => exe.parent().map(|p| p == dir.as_path()).unwrap_or(false),
                _ => false,
            };
        let is_our_java = process.name().to_string_lossy().to_lowercase().contains("java")
            && cmd.contains("devx-agent");

        if is_our_web || is_our_java {
            let what = if is_our_web { "devx-web" } else { "java 宿主" };
            if process.kill() {
                eprintln!("退出清场：已结束 {what}（PID {pid_u32}）");
                killed += 1;
            } else {
                eprintln!("退出清场：结束 {what}（PID {pid_u32}）失败（可能已自行退出）");
            }
        }
    }

    if killed == 0 {
        eprintln!("退出清场：没有需要结束的其它进程");
    }
    eprintln!("退出清场：共结束 {killed} 个进程，用时 {:?}", t0.elapsed());
}

/// 与 Web 版一致的默认端口（前端 dev 代理也指这里，见 vite.config.mjs）。
const DEFAULT_PORT: u16 = 20361;
/// 默认端口被占用时，往后尝试的端口个数
const PORT_SCAN: u16 = 20;

/// 这次要用的「默认端口」：正常就是 20361，允许用 `DEVX_SHELL_PORT` 覆盖。
///
/// 为什么要这个开关：正式实例常年占着 20361，而 20361 上的内核与本次构建**同版本**时
/// 会被复用（见 resolve_port）—— 于是拿新构建的壳去验证新前端，窗口却挂在旧实例的
/// 前端产物上，看到的一直是旧界面（实测踩过）。联调时换个端口起一套，互不打扰。
fn base_port() -> u16 {
    std::env::var("DEVX_SHELL_PORT")
        .ok()
        .and_then(|v| v.trim().parse::<u16>().ok())
        .filter(|p| *p >= 1024)
        .unwrap_or(DEFAULT_PORT)
}

/// 独立内核进程的文件名（退出清场按它匹配）。
///
/// 原先这里写死 `devx-web.exe` —— 在 mac / Linux 上**永远匹配不到**（那边的可执行文件
/// 没有 `.exe` 后缀），于是残留的内核进程不会被清掉，会一直占着默认端口；之后每次启动
/// 都"复用"它。这正是要按版本校验复用的另一个理由，但名字也该按平台写对。
#[cfg(windows)]
const WEB_EXE_NAME: &str = "devx-web.exe";
#[cfg(not(windows))]
const WEB_EXE_NAME: &str = "devx-web";
/// 等内嵌内核就绪的上限
const READY_TIMEOUT: Duration = Duration::from_secs(15);

/// 一次极简的 HTTP 探测：确认该端口上跑的是 **DevX**，而不只是"有东西在监听"。
///
/// 手写报文是为了不给壳添一个 HTTP 客户端依赖 —— 这里只需要一个 GET，
/// 而壳层依赖越多，编译越慢、供应链越长。
fn devx_health(port: u16) -> Option<String> {
    let addr: SocketAddr = ([127, 0, 0, 1], port).into();
    let stream = TcpStream::connect_timeout(&addr, Duration::from_millis(400)).ok()?;
    let mut stream = stream;
    let _ = stream.set_read_timeout(Some(Duration::from_millis(800)));
    let request = format!(
        "GET /api/devx/health HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n"
    );
    stream.write_all(request.as_bytes()).ok()?;
    let mut body = String::new();
    // 读超时**不当失败**：读超时只是"对端没关连接"，而我们靠 `Connection: close` 与
    // Content-Length 本来就能拿到完整正文 —— 用 `.ok()?` 会把已经读到的正文一起丢掉，
    // 于是明明健康的实例被判成"不是 DevX"→ 不复用 → 平白多起一个内核。
    // 这里忽略读错误，只用已读到的内容判断。
    let _ = stream.read_to_string(&mut body);
    // 别用 `"ok":true` 硬匹配：不同 serde 版本/格式化方式会带空格
    if body.contains("\"ok\"") && body.contains("true") {
        Some(body)
    } else {
        None
    }
}

fn is_devx(port: u16) -> bool {
    devx_health(port).is_some()
}

/// 从 health 正文里取 `version`（老内核可能没这个字段 → None）。
///
/// 手工取而不引 `serde_json`：壳层刻意保持零依赖（编译快、供应链短），
/// 而 health 的正文格式是我们自己定的（`{"ok":true,"version":"1.2.20"}`）。
fn health_version(body: &str) -> Option<String> {
    // 匹配**完整前缀** `"version":"`，而不是裸 `"version"`：health 正文将来只要多一个
    // 名字里带 version 的键（`dbVersion` / `proxyVersion`…），裸匹配就会取到那个值 →
    // 与本机版本不符 → 判定「不复用」→ 用户开第二个窗口会平白多起一个内核。
    let key = "\"version\":\"";
    let rest = &body[body.find(key)? + key.len()..];
    let end = rest.find('"')?;
    Some(rest[..end].to_string())
}

fn port_free(port: u16) -> bool {
    std::net::TcpListener::bind(("127.0.0.1", port)).is_ok()
}

/// 定下这次要连哪个端口，以及**要不要自己起内核**。
///
/// `allow_reuse` = 允许复用"已经在跑的另一个实例"的内核。复用要满足**两条**，缺一就自己起：
///  ① 端口上答 health 的确实是 DevX；
///  ② **版本与本机这份一致**。
///
/// 为什么要看版本（mac 白屏的根因）：应用窗口指向的是 `http://127.0.0.1:<port>` 这个内嵌内核，
/// 而不是内嵌静态资源。若复用了**旧版本的常驻内核**——最常见的就是刚被更新脚本 `pkill` 掉、
/// 还没退干净的旧实例——轻则界面是旧版，重则它在窗口导航那一刻死掉：端口没人监听 →
/// **macOS 的 WKWebView 加载失败时什么都不画（纯白）**，而 Windows 的 WebView2 会画一张错误页。
/// 这就是"同样更新，只有 mac 白屏"的来源。
fn resolve_port(allow_reuse: bool) -> (u16, bool) {
    let base = base_port();
    if allow_reuse {
        if let Some(body) = devx_health(base) {
            let found = health_version(&body);
            // 没有 version 字段（很旧的内核）也**不复用**：宁可贵一点自己起一个，
            // 也不要把窗口挂在一个来路不明的内核上。
            if found.as_deref() == Some(env!("CARGO_PKG_VERSION")) {
                return (base, false);
            }
            eprintln!(
                "端口 {base} 上的内核版本是 {}（本机 {}）→ 不复用，另起一个",
                found.as_deref().unwrap_or("未知"),
                env!("CARGO_PKG_VERSION")
            );
        }
    }
    for port in base..base.saturating_add(PORT_SCAN) {
        if port_free(port) {
            return (port, true);
        }
    }
    // 全占满：仍把默认端口交给调用方，让 `spawn_embedded` 报出真实错误
    (base, true)
}

/// 等内嵌内核就绪。
///
/// 不等的话，窗口会比后端先就绪，前端首屏会先拿到一次连接失败 ——
/// 它自己会重试，但用户看到的是"白屏闪一下"。通常几百毫秒就好。
/// 等内核就绪；**不打印任何东西**，由调用方决定说什么
/// （复用探活失败是预期内的分支，不该刷一条吓人的超时日志）。
fn wait_ready_until(port: u16, timeout: Duration) -> bool {
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        if is_devx(port) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(120));
    }
    false
}

/// 复用别人内核时的探活窗口。
///
/// 只要确认"这一刻还在"就够了 —— 旧实例正在退出时（更新脚本 pkill 掉的那一个）会在几十毫秒内消失。
/// 这里若用满 `READY_TIMEOUT`，「复用失败 → 自己起一个内核」这条兜底路径就会白等十几秒，
/// 而且全程没有窗口（用户会以为卡死了）。
const REUSE_PROBE: Duration = Duration::from_secs(4);

fn wait_ready(port: u16) {
    if wait_ready_until(port, READY_TIMEOUT) {
        return;
    }
    // 超时不拦着开窗口：前端会显示"连不上后端"，比一个沉默的白窗口有用
    eprintln!("内核在 {READY_TIMEOUT:?} 内未就绪，仍打开窗口");
    // 但**要留下证据**：macOS 上这一刻窗口就是纯白，用户在应用里看不到任何提示，
    // 而壳的 stderr 在 .app 双击启动时没人看得到。写一份文件日志，
    // 下次"更新完白屏"可以直接看它（也可能只是内核起得慢，所以措辞要分清）。
    append_shell_log(&format!(
        "内核在 {READY_TIMEOUT:?} 内未就绪（端口 {port}）——窗口仍会打开；\
         若界面空白，请检查该端口是否有残留的旧内核，或前端产物 web/index.html 是否缺失"
    ));
}

/// 往 `~/.devx/logs/shell.log` 追加一行（失败就算了，绝不影响启动）。
///
/// 为什么需要它：macOS 上"内核没起来"的表现是**纯白窗口**，而壳的 stderr 在双击 .app 启动时
/// 无处可见；线上排查这个只能靠一个落盘的文件。桌面壳以前不写任何日志文件（只有 java 宿主写），
/// 这里补上最小的一条通道。
fn append_shell_log(line: &str) {
    use std::io::Write;
    let Some(home) = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")) else {
        return;
    };
    let dir = std::path::PathBuf::from(home).join(".devx").join("logs");
    if std::fs::create_dir_all(&dir).is_err() {
        return;
    }
    let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join("shell.log"))
    else {
        return;
    };
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let _ = writeln!(file, "[{stamp}] {line}");
}

/// 前端已经确认「关闭」：置位后放行真正的关闭，不再拦截询问。
/// 用静态量而不是 Tauri 状态对象 —— 窗口事件回调里读它最省事，不依赖 app 句柄。
static ALLOW_CLOSE: AtomicBool = AtomicBool::new(false);

/// 把主窗口叫回来（托盘菜单「显示主窗口」与托盘左键都走它）
fn show_main_window(app: &tauri::AppHandle) {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.show();
        let _ = win.unminimize();
        let _ = win.set_focus();
    }
}

/// 页面回应「关闭窗口」时的选择：
///   close = 真的关闭（连带退出应用）；tray = 最小化到托盘；其它 = 取消（什么都不做）
#[tauri::command]
fn close_action(window: tauri::WebviewWindow, action: String) {
    match action.as_str() {
        "close" => {
            // 显式退出，而不是只 close 窗口：**有托盘时"关掉最后一个窗口"不会结束进程**
            // （托盘图标还在 → 应用继续活着，用户会以为没关掉）。走 app.exit 仍会触发
            // RunEvent::Exit，子进程清场逻辑不受影响。
            //
            // 先 hide 再 exit：退出要做子进程清场（枚举全量进程 + 杀 java 宿主），
            // 这段时间窗口若还挂着，用户会觉得"点了 × 没反应"。先让窗口消失，感知上是即时的。
            ALLOW_CLOSE.store(true, Ordering::SeqCst);
            let _ = window.hide();
            window.app_handle().exit(0);
        }
        "tray" => {
            let _ = window.hide();
        }
        _ => {}
    }
}

/// 系统原生的「打开文件 / 选择目录」对话框（桌面壳专用）。
///
/// 为什么要有这条命令：页面里那套自绘的目录浏览器**只是为了浏览器版** —— 浏览器不给本机
/// 绝对路径（`<input type=file>` 只有文件名），而连库、还原都需要后端能直接打开的路径，
/// 所以浏览器版只能让后端列目录、由页面画一棵树。桌面版与后端同机，弹系统文件管理器才是
/// 用户的习惯（也有人明确要求"用系统自带的文件管理器去选"）。
///
/// 参数：
///   kind         "file"（默认）/ "directory"
///   title        对话框标题（可空）
///   defaultPath  起始路径：文件 → 取其所在目录；目录 → 直接用（都要求真实存在）
///   filters      `名称|ext1,ext2` 的紧凑写法（前端不必为此定义结构体）；`*` 表示所有文件
///
/// 返回：`Some(绝对路径)` = 选中；`None` = 用户取消或对话框打不开（调用方按取消处理）。
#[tauri::command]
async fn pick_path(
    app: tauri::AppHandle,
    kind: Option<String>,
    title: Option<String>,
    default_path: Option<String>,
    filters: Option<Vec<String>>,
    default_name: Option<String>,
) -> Option<String> {
    let mut dlg = app.dialog().file();
    if let Some(t) = title.as_deref().filter(|s| !s.is_empty()) {
        dlg = dlg.set_title(t);
    }
    // 起始位置：传进来的可能是文件路径（还原时输入框里就是备份文件全路径），退到它的父目录。
    // 只接受真实存在的目录 —— 不存在的路径在部分平台上会让对话框悄悄落到"文档"目录。
    if let Some(p) = default_path.as_deref().filter(|s| !s.is_empty()) {
        let path = Path::new(p);
        let dir = if path.is_dir() {
            path
        } else {
            path.parent().unwrap_or(path)
        };
        if dir.is_dir() {
            dlg = dlg.set_directory(dir);
        }
    }
    if let Some(list) = filters {
        for f in list {
            let (name, exts) = match f.split_once('|') {
                Some(v) => v,
                None => ("文件", f.as_str()),
            };
            let exts: Vec<&str> = exts
                .split(',')
                .map(|s| s.trim())
                .filter(|s| !s.is_empty())
                .collect();
            if exts.is_empty() {
                continue;
            }
            // `*` = 所有文件：不加过滤器反而最贴近"所有文件"（各平台对 *.* 的处理不一致）
            if exts.len() == 1 && exts[0] == "*" {
                continue;
            }
            dlg = dlg.add_filter(name, &exts);
        }
    }
    // 另存为（kind = "save"）：把建议文件名填进对话框，用户能改；同名文件由系统问「是否替换」
    if kind.as_deref() == Some("save") {
        if let Some(n) = default_name.as_deref().filter(|s| !s.is_empty()) {
            dlg = dlg.set_file_name(n);
        }
    }
    // blocking_pick_* 不能在主线程调用：async 命令跑在 tokio 线程池里，正好可用
    let picked = match kind.as_deref() {
        Some("directory") => dlg.blocking_pick_folder(),
        Some("save") => dlg.blocking_save_file(),
        _ => dlg.blocking_pick_file(),
    };
    picked.map(|p| p.to_string())
}

/// Windows 上把 WebView2 的用户数据目录钉到自己的可写目录（Linux 无 WebView2，仅 Windows 生效）。
///
/// 为什么要显式覆盖：Server 2012 R2 这类老系统上见过「窗口在、点几下就整个未响应、CPU≈0%」——
/// WebView2 用它自己的默认 UserDataFolder 初始化，若该目录被第三方软件用系统级环境变量
/// `WEBVIEW2_USER_DATA_FOLDER` 指到一个不可写/被占用的路径，就卡在系统层等 IO（不是 JS 死循环）。
/// 之前 Xplore 在用户机器上定位过同类故障。这里无条件覆盖成 `~/.devx/webview`，
/// 保证公司在机器上装的加速器/管理软件污染系统变量也不影响我们。
fn ensure_webview_data_dir() {
    #[cfg(windows)]
    {
        let Some(home) = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")) else {
            return;
        };
        let dir = std::path::PathBuf::from(home).join(".devx").join("webview");
        if let Err(err) = std::fs::create_dir_all(&dir) {
            append_shell_log(&format!("WebView2 数据目录创建失败: {err}"));
            return;
        }
        std::env::set_var("WEBVIEW2_USER_DATA_FOLDER", &dir);
        append_shell_log(&format!("WebView2 数据目录: {}", dir.display()));
    }
}

/// 是否老系统（Windows Server 2012 R2 / Win8 及更早，内部版本 < 10240）。
/// 两处用：WebView2 的 GPU 合成开关、窗口边框的 `shadow(false)` + 透明 + CSS 圆角分流。
///
/// ⚠️ 绝不能用 `GetVersion()` 判断（2026-11-27 踩过）：Windows 8.1 起，
/// **没在 manifest 里声明支持新系统的程序**，`GetVersion` 会谎报成 6.2 / build 9200 ——
/// 本机实际 build 26200（Win11 24H2），`GetVersion` 报 6.2 → 误判为老系统，
/// 白白关掉 GPU 合成（窗口动画卡）。改读注册表 `CurrentBuild`，这是系统真实版本号、
/// 不受兼容层影响：Server 2012 R2=9200、Win10=10240+、Win11=22000+（实测本机 26200）。
#[cfg(windows)]
fn is_legacy_windows() -> bool {
    use windows_sys::Win32::System::Registry::{
        RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_LOCAL_MACHINE, KEY_READ,
    };
    use windows_sys::Win32::Foundation::ERROR_SUCCESS;
    let path: Vec<u16> = "SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion\0"
        .encode_utf16()
        .collect();
    let name: Vec<u16> = "CurrentBuild\0".encode_utf16().collect();
    let mut key: HKEY = std::ptr::null_mut();
    if unsafe { RegOpenKeyExW(HKEY_LOCAL_MACHINE, path.as_ptr(), 0, KEY_READ, &mut key) } != ERROR_SUCCESS {
        return false;
    }
    // CurrentBuild 是 REG_SZ（如 "26200"），读成字节再解析
    let mut buf = [0u8; 32];
    let mut size = buf.len() as u32;
    let ok = unsafe {
        RegQueryValueExW(key, name.as_ptr(), std::ptr::null(), std::ptr::null_mut(), buf.as_mut_ptr(), &mut size)
    } == ERROR_SUCCESS;
    unsafe { RegCloseKey(key) };
    if !ok {
        return false;
    }
    let s = String::from_utf8_lossy(&buf[..size as usize]);
    s.trim().parse::<u32>().map(|build| build < 10240).unwrap_or(false)
}
#[cfg(not(windows))]
fn is_legacy_windows() -> bool {
    false
}

/// 老系统（Windows Server 2012 R2 / Win8 及更早，内部版本 < 10240）上 WebView2 的
/// GPU 合成会卡死窗口：CPU≈0%、画面不动、点按钮像没反应（用户实测，加 --disable-gpu
/// 后明显改善）。只对老系统关掉硬件加速，新系统保持原样的丝滑动画。
fn ensure_webview_compat() {
    #[cfg(windows)]
    if is_legacy_windows() {
        std::env::set_var(
            "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS",
            "--disable-gpu --disable-gpu-compositing",
        );
        append_shell_log("老系统 → WebView2 已禁用 GPU 合成");
    }
    #[cfg(not(windows))]
    let _ = ();
}

/// 旧品牌 identifier 下的 WebView 会话 / 缓存目录迁到 DevX（全平台）。
///
/// Windows 的 WebView2 profile 在 `%LOCALAPPDATA%\com.dbmind.desktop`（旧 Tauri 默认），
/// 运行期自己的 WebView 数据另在 `~/.devx/webview`；macOS 的 WKWebView 按 bundle id
/// 存放（`~/Library/WebKit/<id>` 等）；Linux 上 Tauri 把 `~/.local/share/<id>` /
/// `~/.cache/<id>` 指定为 WebView 数据目录。
///
/// 新目录不存在时整目录改名；新目录是空壳（例如安装器先建了空目录）时清掉空目录再改名；
/// 两边都有内容时丢弃旧的缓存目录（里面只有会话/缓存，不含业务数据），确保旧品牌目录不残留。
/// 失败只记日志、绝不阻断启动；下次启动会重试。
fn migrate_legacy_webview_dirs() {
    let Some(home) = std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
    else {
        return;
    };
    let mut pairs: Vec<(PathBuf, PathBuf)> = Vec::new();
    if cfg!(target_os = "macos") {
        for base in [
            "Library/WebKit",
            "Library/Caches",
            "Library/Application Support",
            "Library/HTTPStorages",
        ] {
            pairs.push((
                home.join(base).join("com.dbmind.desktop"),
                home.join(base).join("com.devx.desktop"),
            ));
        }
        pairs.push((
            home.join("Library/Saved Application State/com.dbmind.desktop.savedState"),
            home.join("Library/Saved Application State/com.devx.desktop.savedState"),
        ));
        pairs.push((
            home.join("Library/Preferences/com.dbmind.desktop.plist"),
            home.join("Library/Preferences/com.devx.desktop.plist"),
        ));
    }
    if cfg!(target_os = "linux") {
        let data = std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join(".local/share"));
        let cache = std::env::var_os("XDG_CACHE_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join(".cache"));
        pairs.push((
            data.join("com.dbmind.desktop"),
            data.join("com.devx.desktop"),
        ));
        pairs.push((
            cache.join("com.dbmind.desktop"),
            cache.join("com.devx.desktop"),
        ));
    }
    if cfg!(windows) {
        let local = std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join("AppData/Local"));
        let roaming = std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join("AppData/Roaming"));
        pairs.push((
            local.join("com.dbmind.desktop"),
            local.join("com.devx.desktop"),
        ));
        pairs.push((
            roaming.join("com.dbmind.desktop"),
            roaming.join("com.devx.desktop"),
        ));
    }
    for (old, new) in pairs {
        if !old.exists() {
            continue;
        }
        if new.exists() {
            let new_is_empty_dir = new.is_dir()
                && std::fs::read_dir(&new)
                    .map(|mut rd| rd.next().is_none())
                    .unwrap_or(false);
            if new_is_empty_dir {
                if let Err(err) = std::fs::remove_dir(&new) {
                    append_shell_log(&format!(
                        "清理空的新 WebView 目录 {} 失败（不影响启动）: {err}",
                        new.display()
                    ));
                    continue;
                }
            } else {
                let res = if old.is_dir() {
                    std::fs::remove_dir_all(&old)
                } else {
                    std::fs::remove_file(&old)
                };
                match res {
                    Ok(()) => append_shell_log(&format!(
                        "已移除旧 WebView 缓存目录 {}（新目录已有数据）",
                        old.display()
                    )),
                    Err(err) => append_shell_log(&format!(
                        "移除旧 WebView 目录 {} 失败（不影响启动）: {err}",
                        old.display()
                    )),
                }
                continue;
            }
        }
        match std::fs::rename(&old, &new) {
            Ok(()) => append_shell_log(&format!(
                "已迁移旧 WebView 目录 {} → {}",
                old.display(),
                new.display()
            )),
            Err(err) => append_shell_log(&format!(
                "迁移旧 WebView 目录 {} 失败（不影响启动）: {err}",
                old.display()
            )),
        }
    }
}

/// 递归清理桌面 / 开始菜单 / 最近使用里名字含 `dbmind` 的快捷方式与目录（仅 Windows）。
#[cfg(windows)]
fn remove_legacy_entries_under(dir: &std::path::Path, depth: u8) {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in rd.flatten() {
        let name = entry.file_name();
        let lower = name.to_string_lossy().to_lowercase();
        let path = entry.path();
        let is_dir = entry.file_type().map(|t| t.is_dir()).unwrap_or(false);
        if lower.contains("dbmind") {
            let res = if is_dir {
                std::fs::remove_dir_all(&path)
            } else {
                std::fs::remove_file(&path)
            };
            match res {
                Ok(()) => append_shell_log(&format!("已清理旧品牌条目 {}", path.display())),
                Err(err) => append_shell_log(&format!(
                    "清理旧品牌条目 {} 失败: {err}",
                    path.display()
                )),
            }
            continue;
        }
        if is_dir && depth > 0 {
            remove_legacy_entries_under(&path, depth - 1);
        }
    }
}

/// Linux：清理用户级旧品牌入口（`~/.local/share/applications` / autostart 里的旧 desktop 文件）。
#[cfg(target_os = "linux")]
fn cleanup_legacy_linux_user_entries() {
    let Some(home) = std::env::var_os("HOME").map(PathBuf::from) else {
        return;
    };
    let xdg_data = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| home.join(".local/share"));
    let xdg_config = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| home.join(".config"));
    for dir in [xdg_data.join("applications"), xdg_config.join("autostart")] {
        let Ok(rd) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in rd.flatten() {
            let name = entry.file_name().to_string_lossy().to_lowercase();
            if name.contains("dbmind") {
                let path = entry.path();
                let res = if path.is_dir() {
                    std::fs::remove_dir_all(&path)
                } else {
                    std::fs::remove_file(&path)
                };
                match res {
                    Ok(()) => append_shell_log(&format!("已清理旧品牌入口 {}", path.display())),
                    Err(err) => append_shell_log(&format!(
                        "清理旧品牌入口 {} 失败: {err}",
                        path.display()
                    )),
                }
            }
        }
    }
}

/// Windows：清理旧品牌残留的快捷方式（桌面 / 开始菜单 / 启动目录 / 最近使用）。
/// 每次启动都跑一遍，幂等且开销很小（只扫描几个固定目录）。
#[cfg(windows)]
fn cleanup_legacy_windows_files() {
    let mut roots: Vec<(PathBuf, u8)> = Vec::new();
    if let Some(home) = std::env::var_os("USERPROFILE").map(PathBuf::from) {
        roots.push((home.join("Desktop"), 1));
    }
    if let Some(public) = std::env::var_os("PUBLIC").map(PathBuf::from) {
        roots.push((public.join("Desktop"), 1));
    }
    if let Some(appdata) = std::env::var_os("APPDATA").map(PathBuf::from) {
        roots.push((appdata.join("Microsoft/Windows/Start Menu/Programs"), 2));
        roots.push((appdata.join("Microsoft/Windows/Start Menu/Programs/Startup"), 1));
        roots.push((appdata.join("Microsoft/Windows/Recent"), 0));
    }
    if let Some(programdata) = std::env::var_os("ProgramData").map(PathBuf::from) {
        roots.push((programdata.join("Microsoft/Windows/Start Menu/Programs"), 2));
        roots.push((programdata.join("Microsoft/Windows/Start Menu/Programs/Startup"), 1));
    }
    for (root, depth) in roots {
        remove_legacy_entries_under(&root, depth);
    }
}

/// Windows：升级自旧品牌后一次性清理注册表 / 目录里的 DBmind 残留（旧安装目录、
/// `HKCU\Software\dbmind`、旧卸载项、旧文件关联 `.db` / OpenWith / MuiCache、
/// 开始菜单磁贴元数据等）。用 PowerShell 做值枚举与删除，完成后写标记文件不再重复跑。
#[cfg(windows)]
fn cleanup_legacy_windows_brand() {
    use std::os::windows::process::CommandExt;
    let marker = devx_core::paths::home_dir().join(".legacy-brand-cleaned");
    if marker.exists() {
        return;
    }
    const SCRIPT: &str = r##"
$ErrorActionPreference = 'SilentlyContinue'
$dirs = New-Object System.Collections.Generic.List[string]
function Add-LegacyDir([string]$p) {
  if (-not [string]::IsNullOrWhiteSpace($p)) {
    $dirs.Add($p.Trim().Trim('"').TrimEnd('\'))
  }
}
foreach ($k in @('HKCU:\Software\dbmind\DBmind','HKLM:\Software\dbmind\DBmind','HKLM:\Software\WOW6432Node\dbmind\DBmind')) {
  if (Test-Path -LiteralPath $k) {
    $ki = Get-Item -LiteralPath $k
    Add-LegacyDir ([string]$ki.GetValue(''))
    Add-LegacyDir ([string]$ki.GetValue('InstallDir'))
  }
}
foreach ($root in @('HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall','HKLM:\Software\Microsoft\Windows\CurrentVersion\Uninstall','HKLM:\Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall')) {
  if (-not (Test-Path -LiteralPath $root)) { continue }
  Get-ChildItem -LiteralPath $root -ErrorAction SilentlyContinue | ForEach-Object {
    $p = Get-ItemProperty -LiteralPath $_.PSPath -ErrorAction SilentlyContinue
    if (($p.DisplayName -match '^\s*dbmind\s*$') -or ($_.PSChildName -match '^dbmind$')) {
      Add-LegacyDir ([string]$p.InstallLocation)
      $u = [string]$p.UninstallString
      if ($u -and ($u -notmatch '(?i)msiexec')) {
        $u = $u.Trim().Trim('"')
        if ($u -match '^[A-Za-z]:\\') { Add-LegacyDir (Split-Path -Parent $u) }
      }
    }
  }
}
foreach ($cmdKey in @('HKCU:\Software\Classes\DBmind Database\shell\open\command','HKCU:\Software\Classes\DBMind.Database\shell\open\command','HKLM:\Software\Classes\DBmind Database\shell\open\command','HKLM:\Software\Classes\DBMind.Database\shell\open\command')) {
  if (Test-Path -LiteralPath $cmdKey) {
    $cmd = [string](Get-Item -LiteralPath $cmdKey).GetValue('')
    if ($cmd -match '^\s*"([^"]+)"') {
      $exe = $Matches[1]
      if ((Split-Path -Leaf $exe) -match '(?i)^dbmind') { Add-LegacyDir (Split-Path -Parent $exe) }
    }
  }
}
foreach ($p in @("$env:LOCALAPPDATA\DBmind","$env:APPDATA\DBmind","$env:ProgramFiles\DBmind","${env:ProgramFiles(x86)}\DBmind","$env:LOCALAPPDATA\Programs\DBmind")) {
  Add-LegacyDir $p
}
foreach ($d in ($dirs | Select-Object -Unique)) {
  if (-not $d) { continue }
  if ($d -notmatch '^[A-Za-z]:\\') { continue }
  if ((Split-Path -Leaf $d) -notmatch '(?i)^dbmind$') { continue }
  if (Test-Path -LiteralPath $d) {
    for ($i = 0; $i -lt 4; $i++) {
      Remove-Item -LiteralPath $d -Recurse -Force -ErrorAction SilentlyContinue
      if (-not (Test-Path -LiteralPath $d)) { break }
      Start-Sleep -Milliseconds 300
    }
  }
}
foreach ($k in @(
  'HKCU:\Software\dbmind','HKLM:\Software\dbmind','HKLM:\Software\WOW6432Node\dbmind',
  'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\DBmind',
  'HKLM:\Software\Microsoft\Windows\CurrentVersion\Uninstall\DBmind',
  'HKLM:\Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\DBmind',
  'HKCU:\Software\Classes\DBmind Database','HKCU:\Software\Classes\DBMind.Database',
  'HKLM:\Software\Classes\DBmind Database','HKLM:\Software\Classes\DBMind.Database',
  'HKCU:\Software\Classes\Applications\dbmind-desktop.exe',
  'HKLM:\Software\Classes\Applications\dbmind-desktop.exe'
)) {
  if (Test-Path -LiteralPath $k) { Remove-Item -LiteralPath $k -Recurse -Force -ErrorAction SilentlyContinue }
}
$db = 'HKCU:\Software\Classes\.db'
if (Test-Path -LiteralPath $db) {
  $item = Get-Item -LiteralPath $db
  foreach ($n in @($item.GetValueNames())) {
    $v = [string]$item.GetValue($n)
    if ($n -eq '') {
      if ($v -match '(?i)dbmind') { Set-Item -LiteralPath $db -Value 'DevX Database' -ErrorAction SilentlyContinue }
    } elseif (($n -match '(?i)dbmind') -or ($v -match '(?i)dbmind')) {
      Remove-ItemProperty -LiteralPath $db -Name $n -Force -ErrorAction SilentlyContinue
    }
  }
  if (Test-Path -LiteralPath 'HKCU:\Software\Classes\DevX Database') {
    $ct = [string](Get-ItemProperty -LiteralPath $db -Name 'Content Type' -ErrorAction SilentlyContinue).'Content Type'
    if (-not $ct -or ($ct -match '(?i)dbmind')) {
      Set-ItemProperty -LiteralPath $db -Name 'Content Type' -Value 'application/x-devx-database' -ErrorAction SilentlyContinue
    }
  }
  foreach ($sub in @('OpenWithProgids','OpenWithList')) {
    $sp = Join-Path $db $sub
    if (-not (Test-Path -LiteralPath $sp)) { continue }
    $si = Get-Item -LiteralPath $sp
    foreach ($n in @($si.GetValueNames())) {
      if (($n -match '(?i)dbmind') -or (([string]$si.GetValue($n)) -match '(?i)dbmind')) {
        Remove-ItemProperty -LiteralPath $sp -Name $n -Force -ErrorAction SilentlyContinue
      }
    }
    Get-ChildItem -LiteralPath $sp -ErrorAction SilentlyContinue | Where-Object { $_.PSChildName -match '(?i)dbmind' } | ForEach-Object {
      Remove-Item -LiteralPath $_.PSPath -Recurse -Force -ErrorAction SilentlyContinue
    }
  }
}
$fe = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\FileExts\.db'
if (Test-Path -LiteralPath $fe) {
  $owl = Join-Path $fe 'OpenWithList'
  if (Test-Path -LiteralPath $owl) {
    $oi = Get-Item -LiteralPath $owl
    $removed = @()
    foreach ($n in @($oi.GetValueNames())) {
      if ($n -eq 'MRUList') { continue }
      $v = [string]$oi.GetValue($n)
      if (($n -match '(?i)dbmind') -or ($v -match '(?i)dbmind')) {
        Remove-ItemProperty -LiteralPath $owl -Name $n -Force -ErrorAction SilentlyContinue
        $removed += $n
      }
    }
    if ($removed.Count -gt 0) {
      $mru = [string]$oi.GetValue('MRUList')
      if ($mru) {
        $remain = @((Get-Item -LiteralPath $owl).GetValueNames())
        $new = -join ($mru.ToCharArray() | Where-Object { ($remain -contains [string]$_) -and ($removed -notcontains [string]$_) })
        if ($new) { Set-ItemProperty -LiteralPath $owl -Name 'MRUList' -Value $new -ErrorAction SilentlyContinue }
        else { Remove-ItemProperty -LiteralPath $owl -Name 'MRUList' -Force -ErrorAction SilentlyContinue }
      }
    }
  }
  $owp = Join-Path $fe 'OpenWithProgids'
  if (Test-Path -LiteralPath $owp) {
    $pi = Get-Item -LiteralPath $owp
    foreach ($n in @($pi.GetValueNames())) {
      if (($n -match '(?i)dbmind') -or (([string]$pi.GetValue($n)) -match '(?i)dbmind')) {
        Remove-ItemProperty -LiteralPath $owp -Name $n -Force -ErrorAction SilentlyContinue
      }
    }
  }
  $uc = Join-Path $fe 'UserChoice'
  if (Test-Path -LiteralPath $uc) {
    $choice = [string](Get-ItemProperty -LiteralPath $uc -ErrorAction SilentlyContinue).ProgId
    if ($choice -match '(?i)dbmind') { Remove-Item -LiteralPath $uc -Recurse -Force -ErrorAction SilentlyContinue }
  }
}
$mui = 'HKCU:\Software\Classes\Local Settings\Software\Microsoft\Windows\Shell\MuiCache'
if (Test-Path -LiteralPath $mui) {
  $mi = Get-Item -LiteralPath $mui
  foreach ($n in @($mi.GetValueNames())) {
    $v = [string]$mi.GetValue($n)
    if (($n -match '(?i)dbmind') -or ($v -match '(?i)dbmind')) {
      Remove-ItemProperty -LiteralPath $mui -Name $n -Force -ErrorAction SilentlyContinue
    }
  }
}
$cloud = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\CloudStore'
if (Test-Path -LiteralPath $cloud) {
  $hits = @(Get-ChildItem -LiteralPath $cloud -Recurse -ErrorAction SilentlyContinue | Where-Object { $_.PSChildName -match '(?i)dbmind' })
  foreach ($h in $hits) { Remove-Item -LiteralPath $h.PSPath -Recurse -Force -ErrorAction SilentlyContinue }
}
$tiles = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Start\TileProperties'
if (Test-Path -LiteralPath $tiles) {
  $hits = @(Get-ChildItem -LiteralPath $tiles -ErrorAction SilentlyContinue | Where-Object { $_.PSChildName -match '(?i)dbmind' })
  foreach ($h in $hits) { Remove-Item -LiteralPath $h.PSPath -Recurse -Force -ErrorAction SilentlyContinue }
}
"##;
    let mut cmd = std::process::Command::new("powershell");
    cmd.args([
        "-NoProfile",
        "-NonInteractive",
        "-WindowStyle",
        "Hidden",
        "-ExecutionPolicy",
        "Bypass",
        "-Command",
        SCRIPT,
    ]);
    cmd.creation_flags(0x0800_0000);
    let ok = cmd.status().map(|s| s.success()).unwrap_or(false);
    if ok {
        if let Some(parent) = marker.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = std::fs::write(&marker, b"1");
    } else {
        append_shell_log("旧品牌注册表清理失败（下次启动会重试）");
    }
}

/// 旧版数据目录迁移（`~/.dbmind` → `~/.devx`）：桌面壳在起内核前先跑一遍迁移。
///
/// 迁移只做一次且幂等；真正的旧目录搬迁逻辑在 `devx_core::paths::migrate_legacy_home`。
#[cfg(target_os = "macos")]
fn migrate_legacy_macos_bundle() {
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let Some(bundle) = exe
        .ancestors()
        .find(|p| {
            p.extension()
                .and_then(|e| e.to_str())
                .map(|e| e.eq_ignore_ascii_case("app"))
                .unwrap_or(false)
        })
        .map(Path::to_path_buf)
    else {
        return;
    };
    let Some(name) = bundle.file_name().and_then(|n| n.to_str()).map(str::to_string) else {
        return;
    };
    let Some(parent) = bundle.parent().map(Path::to_path_buf) else {
        return;
    };
    // 旧版 2.6 的在线更新脚本会把新内容覆盖进当时运行的 DBmind.app（名字还是旧的）：
    // 这里把它改名为 DevX.app 并重新打开，应用列表 / 聚焦搜索才都会显示 DevX。
    if name.eq_ignore_ascii_case("DBmind.app") {
        let target = parent.join("DevX.app");
        if !target.exists() {
            match std::fs::rename(&bundle, &target) {
                Ok(()) => {
                    append_shell_log(&format!(
                        "旧应用包改名 {} → {}，重新打开",
                        bundle.display(),
                        target.display()
                    ));
                    let _ = std::process::Command::new("open")
                        .arg("-n")
                        .arg(&target)
                        .spawn();
                    std::process::exit(0);
                }
                Err(err) => append_shell_log(&format!(
                    "旧应用包改名 {} → {} 失败（继续运行）: {err}",
                    bundle.display(),
                    target.display()
                )),
            }
        } else {
            append_shell_log(&format!(
                "检测到旧包 {} 且 {} 已存在 → 打开新包并退出",
                bundle.display(),
                target.display()
            ));
            let _ = std::process::Command::new("open")
                .arg("-n")
                .arg(&target)
                .spawn();
            std::process::exit(0);
        }
    } else {
        cleanup_legacy_macos_bundles(&bundle);
    }
}

/// 清理 `/Applications`、`~/Applications` 下旧的 DBmind.app（只删确认属于本软件的包）。
#[cfg(target_os = "macos")]
fn cleanup_legacy_macos_bundles(current: &Path) {
    let mut candidates: Vec<PathBuf> = vec![
        PathBuf::from("/Applications/DBmind.app"),
        PathBuf::from("/Applications/DBMIND.app"),
    ];
    if let Some(home) = std::env::var_os("HOME") {
        let home = PathBuf::from(home);
        candidates.push(home.join("Applications/DBmind.app"));
        candidates.push(home.join("Applications/DBMIND.app"));
    }
    for old in candidates {
        if old.as_path() == current || !old.is_dir() {
            continue;
        }
        let plist = old.join("Contents/Info.plist");
        let Ok(bytes) = std::fs::read(&plist) else {
            continue;
        };
        let text = String::from_utf8_lossy(&bytes);
        if !text.contains("com.dbmind.desktop") && !text.contains("com.devx.desktop") {
            continue;
        }
        match std::fs::remove_dir_all(&old) {
            Ok(()) => append_shell_log(&format!("已移除旧品牌应用包 {}", old.display())),
            Err(err) => append_shell_log(&format!("移除旧应用包 {} 失败: {err}", old.display())),
        }
    }
}

/// Windows：升级自旧品牌时补建 `DevX.lnk`（桌面 + 开始菜单），保证桌面图标与系统搜索都能找到 DevX。
#[cfg(windows)]
fn ensure_windows_shortcuts() {
    use std::os::windows::process::CommandExt;
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let Some(dir) = exe.parent() else {
        return;
    };
    // 只做一次：之后用户主动删快捷方式就尊重用户的选择
    let marker = devx_core::paths::home_dir().join(".shortcuts-ensured");
    if marker.exists() {
        return;
    }
    let esc = |s: &str| s.replace('\'', "''");
    let exe_s = esc(&exe.display().to_string());
    let dir_s = esc(&dir.display().to_string());
    let script = format!(
        "$ws = New-Object -ComObject WScript.Shell; \
         $exe = '{exe_s}'; $dir = '{dir_s}'; \
         foreach ($base in @([Environment]::GetFolderPath('Desktop'), [Environment]::GetFolderPath('Programs'))) {{ \
           if ([string]::IsNullOrEmpty($base)) {{ continue }}; \
           $p = Join-Path $base 'DevX.lnk'; \
           if (-not (Test-Path -LiteralPath $p)) {{ \
             $l = $ws.CreateShortcut($p); \
             $l.TargetPath = $exe; $l.WorkingDirectory = $dir; \
             $l.IconLocation = \"$exe,0\"; $l.Description = 'DevX'; $l.Save() \
           }} \
         }}"
    );
    let mut cmd = std::process::Command::new("powershell");
    cmd.args([
        "-NoProfile",
        "-NonInteractive",
        "-WindowStyle",
        "Hidden",
        "-Command",
        &script,
    ]);
    cmd.creation_flags(0x0800_0000);
    let ok = cmd.status().map(|s| s.success()).unwrap_or(false);
    if ok {
        if let Some(parent) = marker.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = std::fs::write(&marker, b"1");
    } else {
        append_shell_log("补充 DevX 快捷方式失败（下次启动会重试）");
    }
}

fn main() {
    #[cfg(target_os = "macos")]
    migrate_legacy_macos_bundle();

    let _ = devx_core::paths::migrate_legacy_home();
    migrate_legacy_webview_dirs();

    // Windows：清掉旧品牌的桌面 / 开始菜单 / 最近使用快捷方式（幂等，每次启动都扫）。
    #[cfg(windows)]
    cleanup_legacy_windows_files();
    // Linux：清掉用户级旧品牌 desktop / autostart 入口（系统包由 deb 的 Conflicts/Replaces 移除）。
    #[cfg(target_os = "linux")]
    cleanup_legacy_linux_user_entries();

    // 必须在建窗口**之前**：WebView2 初始化时读这个环境变量，晚设无效。
    // 也必须在 ensure_java 之前——后者可能起子进程，别让它继承到脏值。
    ensure_webview_data_dir();
    ensure_webview_compat();

    // Windows：升级自旧品牌时清理旧注册表 / 残留目录（一次性，带标记）。
    #[cfg(windows)]
    cleanup_legacy_windows_brand();

    // 每次启动自检一次（内部有 `.shortcuts-ensured` 标记，只补缺不覆盖用户操作）：
    // 覆盖「旧品牌 NSIS/WiX 升级后桌面只剩旧快捷方式」「用户主动删掉后不再重建」两种情况。
    #[cfg(windows)]
    ensure_windows_shortcuts();

    // 必须在起内核**之前**：这个选择是通过进程环境变量传给内核的
    ensure_java();

    let (mut port, mut need_spawn) = resolve_port(true);

    // 即便决定复用，也要**先确认这一刻它真的可用**：更新脚本会在同一时间把旧实例关掉，
    // 于是"刚才还有人答 health"到开窗那一刻可能已经失效。不等就开窗 → 窗口导航到死端口 →
    // macOS 上是纯白（WKWebView 加载失败不画任何东西），Windows 上是一张错误页。
    if !need_spawn {
        // 复用前先探活，但窗口要短：这一刻它可能正在退出（更新脚本恰好同时把旧内核关掉），
        // 确认"还在"就够了 —— 用满 15 秒会让兜底路径白等（全程没有窗口）。
        if wait_ready_until(port, REUSE_PROBE) {
            eprintln!("检测到 {port} 端口已有**同版本** DevX 实例，复用它");
        } else {
            eprintln!("{port} 端口上的实例已不可用（可能正在退出）→ 改为自己起一个内核");
            let (fallback, _) = resolve_port(false);
            port = fallback;
            need_spawn = true;
        }
    }

    if need_spawn {
        // 库位置与 CLI 一致（默认 ~/.devx，可用 DEVX_STORE 覆盖）：
        // 桌面版不另起一份数据，用户换壳不换数据。
        let store: Option<PathBuf> = std::env::var_os("DEVX_STORE").map(PathBuf::from);
        if let Err(err) = devx_web::spawn_embedded(port, store) {
            eprintln!("内嵌内核启动失败：{err}");
        }
        wait_ready(port);
    }

    let origin = format!("http://127.0.0.1:{port}");
    tauri::Builder::default()
        // 系统原生文件/目录对话框（见 pick_path 的注释）
        .plugin(tauri_plugin_dialog::init())
        .setup(move |app| {
            // 在线更新要装新版时，安装器会覆盖正在运行的 exe —— 它会**强杀**本进程来腾出文件锁。
            // 强杀不走 RunEvent::Exit，退出清场（结束 java 宿主）就不会执行，那些 java 会变成孤儿
            // 留在后台。注册这个钩子：内核在开装前通知我们，我们走 app.exit(0) 优雅退出、清场照跑，
            // 随后安装器接管（Windows 的 /R、macOS 脚本里的 open 会把新版拉起来）。
            {
                let handle = app.handle().clone();
                devx_web::api::update::set_install_hook(Box::new(move || {
                    let _ = handle.exit(0);
                }));
            }

            // 窗口在这里建、而不是写在 tauri.conf.json 里：端口是**运行时**定的。
            let builder = WebviewWindowBuilder::new(app, "main", WebviewUrl::External(origin.parse()?))
                .title("DevX")
                .inner_size(1440.0, 900.0)
                .min_inner_size(1024.0, 640.0)
                .center()
                // 页面加载结果打出来（重定向 stderr 就能拿到）：
                // "窗口开着"不等于"页面加载成功" —— 白窗口同样是开着的，
                // 而这类故障在现场只能靠猜。留一行日志，排查时有据可查。
                .on_page_load(|_window, payload| {
                    if matches!(payload.event(), tauri::webview::PageLoadEvent::Finished) {
                        eprintln!("前端页面加载完成: {}", payload.url());
                    }
                });

            // 系统标题栏怎么处理，**必须按平台分**（踩过）：
            //  · Windows / Linux：整条标题栏都不要（decorations(false)）。拖动与最小化/最大化/
            //    关闭由页面自绘 —— 顶栏右侧那三个按钮（`.win-acts`），权限见 capabilities/default.json。
            //  · macOS：**不能**用 decorations(false)。那样连系统红绿灯也一起没了，而前端偏偏
            //    又因为 isMacShell 不去画自己的按钮（它的注释假设"macOS 保留系统红绿灯"），
            //    两头一凑：窗口既没有标题栏、也关不掉最小化不了（用户反馈"上面的菜单没有"）。
            //    改用 Overlay：红绿灯仍在、标题文字隐藏、内容铺到标题栏下面 ——
            //    顶栏那 84px 左边距（`.topbar.is-mac`）正是留给红绿灯的。
            //    ⚠️ Overlay 要求 decorations 保持 true（默认），所以这条分支**不能**再关装饰。
            // 无边框怎么做得按平台分（这一带改过三轮，结论写在下面，别再翻回去）：
            //  · Windows / Linux：整条系统标题栏都不要（decorations(false)），拖动与
            //    最小化/最大化/关闭由页面自绘（顶栏右侧的 .win-acts）。
            //  · macOS：用 **Overlay** —— 内容铺到标题栏下面，系统那三个红绿灯就浮在我们顶栏上，
            //    **与菜单同一行**。这条是用户明确要的：试过保留系统标题栏，三个圆点会单独占
            //    一行（"那三个按钮不要单独一行"）。
            //    代价：它们的纵向位置由系统钉在标题栏那条 **28pt** 条带里（圆点中心距顶 14pt），
            //    而 wry 的 inset_traffic_lights 只动横向、动不了纵向 —— 所以
            //    **顶栏在 macOS 上必须按 28px 走**（见 MainView 的 .topbar.is-mac）：
            //    40px 的话我们的内容中心在 20px，比圆点低 6px，就成"圆点飘在上边"了。
            //    全屏时系统会把圆点连同条带一起收走，顶栏给它们留的左内缩由 .topbar.is-mac-fs
            //    撤掉（前端订阅窗口是否全屏）。
            #[cfg(target_os = "macos")]
            let builder = builder
                .title_bar_style(tauri::TitleBarStyle::Overlay)
                .hidden_title(true);
            #[cfg(not(target_os = "macos"))]
            let builder = builder.decorations(false);
            // 边框：新系统（Win10/11）保持 v2.2.1 原生实现 —— tao 的「无边框+阴影」模拟画出
            // 1px 细边 + DWM 圆角，观感正确；本机绝不能被 CSS 覆盖。
            //
            // 老系统（Server 2012 / Win8）例外：tao 那套模拟在老 DWM 上画成亮蓝粗框。
            // 这里 shadow(false) 去掉蓝框 + transparent(true) 让 WebView 背景透明，
            // 再注入标记给前端用 CSS 画圆角边框（见 index.css 的 .dc-desktop-frame）。
            // 代价：老系统没有系统阴影，CSS 圆角观感与原生有差距 —— 用户已知悉并接受。
            // ⚠️ is_legacy_windows 已改用注册表 CurrentBuild 判据（GetVersion 会谎报），
            // 本机 Win11 绝不会再误入这条分支。
            #[cfg(windows)]
            let builder = if is_legacy_windows() {
                append_shell_log("老系统 → 关闭阴影模拟 + 透明窗口，改用 CSS 圆角边框");
                builder.initialization_script("window.__DEVX_LEGACY_FRAME__ = true;")
                       .shadow(false)
                       .transparent(true)
            } else {
                builder
            };
            // 关掉 Tauri 的原生拖放接管（wry/WebView2 默认开启，为它自己的文件拖放事件服务）：
            // 接管期间**页面收不到任何 HTML5 拖拽事件** —— 树里拖表名进 SQL 编辑器在浏览器里
            // 好好的、安装版里一动不动，根因就是它（2026-11-05 实测）。前端与 Rust 都没有
            // 依赖 Tauri 的 onDragDrop / DragDropEvent（全库检索为空），关掉零副作用；
            // 代价只是"往窗口里拖系统文件"不再有 Tauri 事件 —— 本来也没人用。
            let builder = builder.disable_drag_drop_handler();

            let window = builder.build()?;

            // 判据：无边框后内外尺寸只差一圈**窗口边框**（十几个逻辑像素，随 DPI 取整）；
            // 若还带着系统标题栏，会**再多出约 32 个逻辑像素**（标题栏本身）。
            // 所以看的是「高度差远小于 32」，不是「两者相等」—— 实测 150% 缩放下是 2160x1350 vs
            // 2182x1363（差 13），那就是已经去掉了。
            if let (Ok(inner), Ok(outer)) = (window.inner_size(), window.outer_size()) {
                eprintln!(
                    "窗口尺寸 inner={}x{}  outer={}x{}（无边框时两者应相同）",
                    inner.width, inner.height, outer.width, outer.height
                );
            }

            // ── 关闭窗口前先问一句：直接关（退出）还是最小化到托盘 ──
            // 拦在**壳**里，而不是只在页面上拦：右上角 ×、Alt+F4、任务栏右键关闭、macOS 红点……
            // 所有关闭途径最后都走到 WindowEvent::CloseRequested，这里一处兜住；
            // 只在页面上拦只能盖住自绘的那一个按钮。
            // 页面收到事件后弹自己的对话框（与界面同一套观感），再用 close_action 命令回复。
            {
                let w = window.clone();
                window.on_window_event(move |ev| {
                    if let tauri::WindowEvent::CloseRequested { api, .. } = ev {
                        if ALLOW_CLOSE.load(Ordering::SeqCst) {
                            return; // 前端已确认关闭：放行
                        }
                        api.prevent_close();
                        let _ = w.emit("devx:close-requested", ());
                    }
                });
            }

            // ── 托盘 ──
            // 既然提供"最小化到托盘"，就必须留一条回去的路，否则窗口一藏就再也叫不出来。
            // 菜单两项够用：显示主窗口 / 退出 DevX（退出走 app.exit，仍会触发 RunEvent::Exit 清场）。
            // Linux 侧托盘依赖 libayatana-appindicator（CI 构建时装了 dev 包，deb/AppImage 自带运行时）。
            let show_item = tauri::menu::MenuItemBuilder::with_id("show", "显示主窗口").build(app)?;
            let quit_item = tauri::menu::MenuItemBuilder::with_id("quit", "退出 DevX").build(app)?;
            let tray_menu = tauri::menu::MenuBuilder::new(app)
                .items(&[&show_item, &quit_item])
                .build()?;
            let mut tray = tauri::tray::TrayIconBuilder::new()
                .menu(&tray_menu)
                // Windows / Linux 的习惯是"左键点图标把窗口叫回来"，所以菜单只走右键
                .show_menu_on_left_click(false)
                .tooltip("DevX");
            if let Some(icon) = app.default_window_icon() {
                tray = tray.icon(icon.clone());
            }
            tray.on_menu_event(|app, ev| match ev.id().as_ref() {
                "show" => show_main_window(app),
                "quit" => app.exit(0),
                _ => {}
            })
            .on_tray_icon_event(|tray, ev| {
                if let tauri::tray::TrayIconEvent::Click {
                    button: tauri::tray::MouseButton::Left,
                    button_state: tauri::tray::MouseButtonState::Up,
                    ..
                } = ev
                {
                    show_main_window(tray.app_handle());
                }
            })
            .build(app)?;

            Ok(())
        })
        // 用 build + run(回调) 而不是 run(context)：要在应用真正退出时清场。
        // 右上角 ×、Alt+F4、任务栏右键关闭……最终都会走到这里 —— 一处兜住全部关闭途径。
        // 页面回应「关闭窗口」的选择（关闭 / 最小化到托盘）走这个命令
        .invoke_handler(tauri::generate_handler![close_action, pick_path])
        .build(tauri::generate_context!())
        .expect("Tauri 初始化失败")
        .run(|_app, event| {
            if let RunEvent::Exit = event {
                cleanup_child_processes();
            }
        });
}
