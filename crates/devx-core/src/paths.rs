//! 应用目录解析。`DEVX_HOME` 可整体重定向（测试与多实例都靠它）。
//!
//! 旧品牌（DBMind）的出厂目录是 `~/.dbmind/dbmind.db`；更名后这里是 `~/.devx/devx.db`。
//! 启动时的 [`migrate_legacy_home`] 负责把旧目录一次性迁过来，让老用户在线升级后数据不丢。

use crate::error::{DevXError, ErrorCode, Result};
use std::path::{Path, PathBuf};

pub const HOME_ENV: &str = "DEVX_HOME";
/// 旧品牌的目录环境变量：升级后仍然认它（兼容旧脚本/自定义启动器）。
pub const LEGACY_HOME_ENV: &str = "DBMIND_HOME";

fn env_nonempty(name: &str) -> Option<PathBuf> {
    std::env::var(name)
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
}

/// 用户主目录（Windows 走 `USERPROFILE`，其余走 `HOME`）。
///
/// 公开出来是因为还有别的东西要落在“用户本来就在用的位置”：SSH 的
/// `~/.ssh/known_hosts` 必须按系统规范找，不能跟着 [`home_dir`] 的数据目录迁移走 ——
/// 那份文件是用户和 ssh 命令共用的信任库，搬走就等于换了一套信任。
pub fn user_home() -> PathBuf {
    let base = std::env::var("USERPROFILE")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .or_else(|| std::env::var("HOME").ok().filter(|s| !s.trim().is_empty()))
        .unwrap_or_else(|| ".".to_string());
    PathBuf::from(base)
}

/// 用户级基目录（放「数据目录指针文件」的地方）。
fn base_dir() -> PathBuf {
    user_home()
}

/// 指针文件：内容是一个目录路径。设置页「迁移数据目录」写它，重启后 [`home_dir`] 按它落位。
pub fn home_pointer_path() -> PathBuf {
    base_dir().join(".devx-home")
}

/// 应用数据目录：`$DEVX_HOME`（显式覆盖，测试/多实例用）、旧变量 `$DBMIND_HOME`
/// （兼容旧脚本）、否则指针文件 `.devx-home` 指向的目录（迁移过），否则 `~/.devx`（默认）。
pub fn home_dir() -> PathBuf {
    if let Some(custom) = env_nonempty(HOME_ENV) {
        return custom;
    }
    if let Some(custom) = env_nonempty(LEGACY_HOME_ENV) {
        return custom;
    }
    if let Some(home) = pointer_home() {
        return home;
    }
    base_dir().join(".devx")
}

/// 读指针文件：内容为空/目录不存在时忽略（迁移到 U 盘又拔了的场景不能让应用起不来）。
fn pointer_home() -> Option<PathBuf> {
    read_pointer(&home_pointer_path())
}

fn read_pointer(path: &Path) -> Option<PathBuf> {
    let raw = std::fs::read_to_string(path).ok()?;
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let home = PathBuf::from(trimmed);
    (home.is_absolute() && home.is_dir()).then_some(home)
}

/// 默认的元数据库路径。
///
/// 显式用 `$DBMIND_HOME` 指向旧目录（里面仍是 `dbmind.db`）时沿用旧文件名，
/// 不做改名 —— 那条路是兼容旧脚本的，不该有副作用。
pub fn default_store_path() -> PathBuf {
    let home = home_dir();
    let current = home.join("devx.db");
    if !current.exists() {
        let legacy = home.join("dbmind.db");
        if legacy.exists() {
            return legacy;
        }
    }
    current
}

/// **出厂默认**数据目录（`~/.devx`）：不看指针、不看 `DEVX_HOME`。
///
/// 为什么要与 [`home_dir`] 分开：迁移过后 `home_dir()` 指向新家，若把「当前目录」
/// 当「默认目录」，设置页的「恢复默认」就永远填回当前值 —— 按钮等于失效。
/// 恢复默认的目标必须是这个不随迁移变的出厂值。
pub fn factory_default_home() -> PathBuf {
    base_dir().join(".devx")
}

/// 旧版（DBMind）数据目录一次性迁移到 DevX。
///
/// 更名把出厂数据目录从 `~/.dbmind/dbmind.db` 改成了 `~/.devx/devx.db`；
/// 老用户在线升级后不能看起来像全新安装 —— 连接、口令、笔记、插件、驱动、提示词、令牌都在那里。
///
/// 规则（幂等，只在新目录还没有真实库时动手）：
/// - 显式设了 `DEVX_HOME` / 已有 `.devx-home` 指针：尊重用户选择，不迁移；
/// - 旧指针 `.dbmind-home` 指向自定义目录：就地改名库文件并补写 `.devx-home`（不搬目录）；
/// - 默认 `~/.dbmind`：并入 `~/.devx`（`dbmind.db*` → `devx.db*`，其余目录/文件原样搬过去）；
/// - 新目录已有非空 `devx.db`：不碰旧目录（已经升级过，或旧版被再次运行）。
///
/// 失败只记警告、绝不阻断启动（最坏情况是回到尚未迁移前的状态，不会连带打不开应用）。
pub fn migrate_legacy_home() {
    if env_nonempty(HOME_ENV).is_some()
        || env_nonempty(LEGACY_HOME_ENV).is_some()
        || pointer_home().is_some()
    {
        return;
    }
    match migrate_legacy_at(&base_dir()) {
        Ok(Some(note)) => tracing::info!(target: "devx::paths", "已迁移旧版数据目录：{note}"),
        Ok(None) => {}
        Err(err) => tracing::warn!(
            target: "devx::paths",
            error = %err,
            "迁移旧版数据目录失败（不影响启动）"
        ),
    }
}

/// 迁移主体（`base` 是用户主目录；抽成入参只为可测，不碰真实 `~/.devx`）。
fn migrate_legacy_at(base: &Path) -> std::io::Result<Option<String>> {
    let new_default = base.join(".devx");
    if is_real_db(&new_default.join("devx.db")) {
        return Ok(None);
    }
    // ① 旧版「迁移数据目录」指针：自定义目录就地迁移，不复制整份数据目录
    if let Some(custom) = read_pointer(&base.join(".dbmind-home")) {
        if migrate_dir_in_place(&custom)? {
            std::fs::write(base.join(".devx-home"), custom.to_string_lossy().as_bytes())?;
            return Ok(Some(custom.display().to_string()));
        }
        return Ok(None);
    }
    // ② 出厂默认 ~/.dbmind → ~/.devx
    let old = base.join(".dbmind");
    if migrate_default_dir(&old, &new_default)? {
        return Ok(Some(format!("{} → {}", old.display(), new_default.display())));
    }
    Ok(None)
}

fn is_real_db(path: &Path) -> bool {
    std::fs::metadata(path)
        .map(|m| m.is_file() && m.len() > 0)
        .unwrap_or(false)
}

/// 清掉新目录里「建了但没写进任何内容」的 0 字节 `devx.db`（及其旁文件），给迁移让路。
fn clear_empty_new_db(dir: &Path) {
    for name in ["devx.db", "devx.db-wal", "devx.db-shm"] {
        let path = dir.join(name);
        if path.is_file() {
            let _ = std::fs::remove_file(&path);
        }
    }
}

/// 先改名（同盘瞬间完成）；跨盘或被占用时退回复制再删源，失败把错误交回调用方。
fn rename_or_copy(src: &Path, dst: &Path, overwrite: bool) -> std::io::Result<()> {
    if overwrite && dst.exists() {
        let _ = std::fs::remove_file(dst);
    }
    if std::fs::rename(src, dst).is_ok() {
        return Ok(());
    }
    std::fs::copy(src, dst)?;
    let _ = std::fs::remove_file(src);
    Ok(())
}

/// 自定义（旧指针指向的）目录：就地改名 `dbmind.db*` → `devx.db*`。
fn migrate_dir_in_place(dir: &Path) -> std::io::Result<bool> {
    let dst = dir.join("devx.db");
    let src = dir.join("dbmind.db");
    if is_real_db(&dst) {
        return Ok(true);
    }
    if !src.is_file() {
        return Ok(false);
    }
    clear_empty_new_db(dir);
    rename_or_copy(&src, &dst, true)?;
    for suffix in ["-wal", "-shm"] {
        let from = dir.join(format!("dbmind.db{suffix}"));
        if from.is_file() {
            let _ = rename_or_copy(&from, &dir.join(format!("devx.db{suffix}")), true);
        }
    }
    Ok(true)
}

/// 默认目录 `~/.dbmind` 并入 `~/.devx`。
fn migrate_default_dir(old: &Path, new: &Path) -> std::io::Result<bool> {
    let old_db = old.join("dbmind.db");
    if !old_db.is_file() {
        return Ok(false);
    }
    if is_real_db(&new.join("devx.db")) {
        return Ok(false);
    }
    std::fs::create_dir_all(new)?;
    clear_empty_new_db(new);
    // 1) 库文件连同 WAL/SHM 一起搬：只搬主文件会丢最近提交的事务
    rename_or_copy(&old_db, &new.join("devx.db"), true)?;
    for suffix in ["-wal", "-shm"] {
        let from = old.join(format!("dbmind.db{suffix}"));
        if from.is_file() {
            let _ = rename_or_copy(&from, &new.join(format!("devx.db{suffix}")), true);
        }
    }
    // 2) 其余内容（驱动、插件、笔记图片、提示词、备份、日志、令牌…）
    if let Ok(rd) = std::fs::read_dir(old) {
        for entry in rd.flatten() {
            let name = entry.file_name();
            let name_str = name.to_string_lossy();
            if name_str == "dbmind.db" || name_str.starts_with("dbmind.db-") {
                continue;
            }
            move_entry(&entry.path(), &new.join(&name));
        }
    }
    // 3) 旧目录已空才删；还有没搬走的就留着，不丢东西
    let _ = std::fs::remove_dir(old);
    Ok(true)
}

/// 把一个条目搬进目标目录：不存在就改名；目标已是目录则递归合并；冲突保留目标。
fn move_entry(src: &Path, dst: &Path) {
    if !dst.exists() {
        if std::fs::rename(src, dst).is_ok() {
            return;
        }
        // 跨盘/被占用：复制后删源；失败就把旧文件留在原处
        match std::fs::symlink_metadata(src) {
            Ok(meta) if meta.is_dir() => {
                if copy_dir(src, dst).is_ok() {
                    let _ = std::fs::remove_dir_all(src);
                }
            }
            Ok(_) => {
                if std::fs::copy(src, dst).is_ok() {
                    let _ = std::fs::remove_file(src);
                }
            }
            Err(_) => {}
        }
        return;
    }
    if src.is_dir() && dst.is_dir() {
        if let Ok(rd) = std::fs::read_dir(src) {
            for entry in rd.flatten() {
                move_entry(&entry.path(), &dst.join(entry.file_name()));
            }
        }
        let _ = std::fs::remove_dir(src);
    }
}

fn copy_dir(src: &Path, dst: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dst)?;
    for entry in std::fs::read_dir(src)? {
        let entry = entry?;
        let to = dst.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_dir(&entry.path(), &to)?;
        } else {
            std::fs::copy(entry.path(), to)?;
        }
    }
    Ok(())
}

/// 历史 SQL 文件与导出产物的落盘目录。
pub fn work_dir() -> PathBuf {
    home_dir().join("work")
}

/// Java 宿主专用的**自有 hosts 文件**（由 `agent::prepare_agent_hosts` 生成）。
///
/// 为什么需要它：MySQL 驱动在 `ConnectionImpl` 构造里会调 `InetSocketAddress.getHostName()`，
/// 也就是**把服务端 IP 反解成主机名**。企业 DNS 一般没有这些 PTR 记录，而 Java 对
/// **失败**的解析结果又不缓存 —— 于是每新建一条会话都白等一次 DNS 超时。
///
/// 实测（真机 MySQL 5.7 / Connector-J 9.1.0 / JDK 25，同一进程内连建四条会话条条如此）：
/// 反解一次 4573ms，而 `nslookup` 143ms 就回了 NXDOMAIN —— 时间全花在客户端的等待上。
/// 与此同时纯 TCP 建连只要 29~47ms，所以「连数据库慢 5 秒」与网络和数据库都无关。
///
/// JDK 9+ 的 `-Djdk.net.hosts.file` 可以让 JVM 用一份**自有**的 hosts 文件：
/// 把连接用到的 IP 映射到占位名后，同一次反解 **4573ms → 16ms**。
/// 不需要管理员权限，也不改系统配置。
pub fn agent_hosts_path() -> PathBuf {
    home_dir().join("agent-hosts")
}

/// 「允许旧版 TLS」的 java.security 覆盖文件（内容与用途见 `agent.rs`）。
pub fn legacy_tls_properties_path() -> PathBuf {
    home_dir().join("legacy-tls.security")
}

pub fn ensure_dir(dir: &Path) -> Result<()> {
    std::fs::create_dir_all(dir).map_err(|e| {
        DevXError::new(
            ErrorCode::StorageFailed,
            format!("创建目录失败: {}", dir.display()),
        )
        .with_detail(e.to_string())
    })
}

/// 确保父目录存在（写文件前调用）。
pub fn ensure_parent(file: &Path) -> Result<()> {
    if let Some(parent) = file.parent() {
        if !parent.as_os_str().is_empty() {
            ensure_dir(parent)?;
        }
    }
    Ok(())
}

/// 打包进来的**资源**目录候选（`web/` 前端产物、`agents/` 宿主 jar、`jre/` 自带运行时
/// 都住在这些根下面），按优先级排列。
///
/// 为什么必须"多候选"：不同打包方式把资源放在完全不同的地方 ——
///   · Windows 便携版 / MSI / NSIS：与 exe **同级**（`<exe目录>\web`、`\agents`、`\jre`）；
///   · macOS `.app`：exe 在 `DevX.app/Contents/MacOS/`，而 Tauri 的 `bundle.resources`
///     落在 **`Contents/Resources/`**（即 exe 目录的**上一级**再进 `Resources/`）；
///   · Linux deb / AppImage：exe 在 `usr/bin/`，资源在 `usr/lib/<产品名>/`；
///     AppImage 运行时会额外给一个 `$APPDIR` 指向挂载根。
///
/// 这三处（`web/`、`agents/`、`jre/`）原先都只认"exe 旁边"一种布局，于是 macOS 版出现
/// 连环故障：页面白屏（找不到 `web/`）＋ 数据源一律"驱动未就绪"（找不到 `agents/`、`jre/`）。
/// 教训写在 release-notes/v1.2.2.md 里。
pub fn app_resource_roots() -> Vec<PathBuf> {
    let mut roots: Vec<PathBuf> = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            roots.push(dir.to_path_buf());
            if let Some(up) = dir.parent() {
                // macOS：Contents/MacOS → Contents/Resources
                roots.push(up.join("Resources"));
                // Linux：usr/bin → usr/lib/<产品名>
                roots.push(up.join("lib").join("DevX"));
                roots.push(up.join("lib").join("devx-desktop"));
            }
        }
    }
    // AppImage：运行期把挂载根放在 APPDIR 里
    if let Some(appdir) = std::env::var_os("APPDIR") {
        let base = PathBuf::from(appdir);
        roots.push(base.join("usr").join("lib").join("DevX"));
        roots.push(base.join("usr").join("bin"));
    }
    roots
}

/// 在 [`app_resource_roots`] 里找第一个含 `relative`（如 `web/index.html`、
/// `agents/devx-agent-jdbc.jar`）的**完整路径**。
pub fn find_resource_path(relative: &str) -> Option<PathBuf> {
    app_resource_roots()
        .into_iter()
        .map(|root| root.join(relative))
        .find(|candidate| candidate.exists())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};

    static SEQ: AtomicU32 = AtomicU32::new(0);

    fn temp_base(tag: &str) -> PathBuf {
        let n = SEQ.fetch_add(1, Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!(
            "devx-paths-{tag}-{}-{}-{}",
            std::process::id(),
            n,
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn put(path: &Path, text: &str) {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).unwrap();
        }
        std::fs::write(path, text).unwrap();
    }

    #[test]
    fn migrates_default_legacy_home_into_devx() {
        let base = temp_base("default");
        let old = base.join(".dbmind");
        put(&old.join("dbmind.db"), "legacy-db");
        put(&old.join("dbmind.db-wal"), "legacy-wal");
        put(&old.join("drivers/jdbc/jar"), "driver");
        put(&old.join("notes-assets/a.json"), "note");
        // 新目录已存在（例如日志初始化先建了 logs）时也要能合并进去
        put(&base.join(".devx/logs/new.log"), "fresh");

        let note = migrate_legacy_at(&base).unwrap();
        assert!(note.is_some(), "应识别并迁移旧目录");
        let new = base.join(".devx");
        assert_eq!(std::fs::read_to_string(new.join("devx.db")).unwrap(), "legacy-db");
        assert_eq!(std::fs::read_to_string(new.join("devx.db-wal")).unwrap(), "legacy-wal");
        assert_eq!(std::fs::read_to_string(new.join("drivers/jdbc/jar")).unwrap(), "driver");
        assert_eq!(std::fs::read_to_string(new.join("notes-assets/a.json")).unwrap(), "note");
        // 新目录已有的内容保留
        assert_eq!(std::fs::read_to_string(new.join("logs/new.log")).unwrap(), "fresh");
        assert!(!old.join("dbmind.db").exists());
        assert!(!old.exists(), "全部搬完后旧目录应删掉");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn skips_when_new_db_already_has_data() {
        let base = temp_base("skip");
        let new = base.join(".devx");
        put(&new.join("devx.db"), "new-db");
        put(&base.join(".dbmind/dbmind.db"), "legacy-db");

        assert!(migrate_legacy_at(&base).unwrap().is_none());
        assert_eq!(std::fs::read_to_string(new.join("devx.db")).unwrap(), "new-db");
        assert_eq!(
            std::fs::read_to_string(base.join(".dbmind/dbmind.db")).unwrap(),
            "legacy-db"
        );
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn replaces_zero_byte_new_db() {
        let base = temp_base("zero");
        let new = base.join(".devx");
        put(&new.join("devx.db"), "");
        put(&base.join(".dbmind/dbmind.db"), "legacy-db");

        assert!(migrate_legacy_at(&base).unwrap().is_some());
        assert_eq!(std::fs::read_to_string(new.join("devx.db")).unwrap(), "legacy-db");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn migrates_legacy_pointer_dir_in_place() {
        let base = temp_base("pointer");
        let custom = temp_base("custom");
        put(&custom.join("dbmind.db"), "custom-db");
        put(&custom.join("dbmind.db-wal"), "custom-wal");
        std::fs::write(base.join(".dbmind-home"), custom.to_string_lossy().as_bytes()).unwrap();

        let note = migrate_legacy_at(&base).unwrap();
        assert!(note.is_some());
        // 自定义目录就地改名，不搬到 ~/.devx
        assert_eq!(std::fs::read_to_string(custom.join("devx.db")).unwrap(), "custom-db");
        assert_eq!(std::fs::read_to_string(custom.join("devx.db-wal")).unwrap(), "custom-wal");
        assert!(!custom.join("dbmind.db").exists());
        let pointer = std::fs::read_to_string(base.join(".devx-home")).unwrap();
        assert_eq!(pointer.trim(), custom.to_string_lossy().trim());
        assert!(!base.join(".devx").exists());
        let _ = std::fs::remove_dir_all(&base);
        let _ = std::fs::remove_dir_all(&custom);
    }

    #[test]
    fn no_legacy_data_is_a_no_op() {
        let base = temp_base("empty");
        assert!(migrate_legacy_at(&base).unwrap().is_none());
        assert!(!base.join(".devx").exists());
        let _ = std::fs::remove_dir_all(&base);
    }
}
