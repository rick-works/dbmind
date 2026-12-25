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
/// 规则（幂等，必要时只搬不删）：
/// - 显式设了 `DEVX_HOME` / `DBMIND_HOME`：尊重用户选择，不迁移；
/// - `.devx-home` 指向真正的自定义目录（不是旧的默认目录 `~/.dbmind`）：尊重用户选择，不迁移；
/// - 旧 `.dbmind-home` 指向真正的自定义目录：就地改名库文件并写 `.devx-home`（不搬目录）；
/// - 出厂默认 `~/.dbmind`（包括旧版把 `.devx-home` 指回 `~/.dbmind` 的历史状态）：
///   **整目录并入 `~/.devx`**，旧目录清空后删除，指回旧目录的指针一起删掉，之后默认落 `~/.devx`；
/// - 两边都有真实库或同名文件时**不覆盖丢数据**：较新的一份为当前，另一份进 `~/.devx/backups/`。
///
/// 失败只记警告、绝不阻断启动（最坏情况是回到尚未迁移前的状态，不会连带打不开应用）。
pub fn migrate_legacy_home() -> bool {
    if env_nonempty(HOME_ENV).is_some() || env_nonempty(LEGACY_HOME_ENV).is_some() {
        return false;
    }
    match migrate_legacy_at(&base_dir()) {
        Ok(Some(note)) => {
            tracing::info!(target: "devx::paths", "已迁移旧版数据目录：{note}");
            true
        }
        Ok(None) => false,
        Err(err) => {
            tracing::warn!(
                target: "devx::paths",
                error = %err,
                "迁移旧版数据目录失败（不影响启动）"
            );
            false
        }
    }
}

fn read_pointer_raw(path: &Path) -> Option<String> {
    std::fs::read_to_string(path)
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

fn normalize_path(p: &Path) -> String {
    let s = p.to_string_lossy().replace('\\', "/");
    let s = s.trim_end_matches('/').to_string();
    if cfg!(windows) {
        s.to_ascii_lowercase()
    } else {
        s
    }
}

/// 两个目录是不是同一处（都真实存在时 canonicalize；否则按绝对路径字符串比较，Windows 忽略大小写）。
fn same_dir_path(a: &Path, b: &Path) -> bool {
    if let (Ok(ca), Ok(cb)) = (std::fs::canonicalize(a), std::fs::canonicalize(b)) {
        return ca == cb;
    }
    normalize_path(a) == normalize_path(b)
}

fn pointer_points_to(pointer_file: &Path, target: &Path) -> bool {
    read_pointer_raw(pointer_file)
        .map(|raw| same_dir_path(Path::new(&raw), target))
        .unwrap_or(false)
}

/// 迁移主体（`base` 是用户主目录；抽成入参只为可测，不碰真实 `~/.devx`）。
/// 历史版本把旧品牌库备份成 `legacy-dbmind-<stamp>.db`；品牌清理后统一改成
/// `legacy-2x-<stamp>.db`，文件内容不变、不覆盖已有目标。
fn rename_legacy_backup_files(dir: &Path) {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in rd.flatten() {
        let name = entry.file_name();
        let name_str = name.to_string_lossy();
        let Some(rest) = name_str.strip_prefix("legacy-dbmind-") else {
            continue;
        };
        let target = dir.join(format!("legacy-2x-{rest}"));
        if !target.exists() {
            let _ = std::fs::rename(entry.path(), &target);
        }
    }
}

fn migrate_legacy_at(base: &Path) -> std::io::Result<Option<String>> {
    let new_default = base.join(".devx");
    let old_default = base.join(".dbmind");
    let legacy_pointer = base.join(".dbmind-home");
    let new_pointer = base.join(".devx-home");
    rename_legacy_backup_files(&new_default.join("backups"));

    // ① `.devx-home` 已指向真正的自定义目录：尊重用户选择，不迁移（顺手清掉旧指针）
    if let Some(custom) = read_pointer(&new_pointer) {
        if !same_dir_path(&custom, &old_default) {
            let _ = std::fs::remove_file(&legacy_pointer);
            rename_legacy_backup_files(&custom.join("backups"));
            return Ok(None);
        }
    }

    // ② 旧版指针指向真正的自定义目录：就地改名 + 写 `.devx-home`（不搬目录）
    if let Some(custom) = read_pointer(&legacy_pointer) {
        if !same_dir_path(&custom, &old_default) {
            if migrate_dir_in_place(&custom)? {
                std::fs::write(&new_pointer, custom.to_string_lossy().as_bytes())?;
                let _ = std::fs::remove_file(&legacy_pointer);
                rename_legacy_backup_files(&custom.join("backups"));
                return Ok(Some(custom.display().to_string()));
            }
            return Ok(None);
        }
    }

    // ③ 默认 `~/.dbmind` → 并入 `~/.devx`；`.devx-home` 指回 `~/.dbmind` 的历史状态也在这里修复
    let new_ptr_to_old = pointer_points_to(&new_pointer, &old_default);
    let old_ptr_to_old = pointer_points_to(&legacy_pointer, &old_default);
    if migrate_default_dir(&old_default, &new_default)? {
        if new_ptr_to_old {
            let _ = std::fs::remove_file(&new_pointer);
        }
        if old_ptr_to_old {
            let _ = std::fs::remove_file(&legacy_pointer);
        }
        rename_legacy_backup_files(&new_default.join("backups"));
        return Ok(Some(format!(
            "{} → {}",
            old_default.display(),
            new_default.display()
        )));
    }
    // 旧目录已不在/没有内容可搬：清掉指向旧默认目录的失效指针
    if new_ptr_to_old {
        let _ = std::fs::remove_file(&new_pointer);
    }
    if old_ptr_to_old {
        let _ = std::fs::remove_file(&legacy_pointer);
    }
    Ok(None)
}

fn is_real_db(path: &Path) -> bool {
    std::fs::metadata(path)
        .map(|m| m.is_file() && m.len() > 0)
        .unwrap_or(false)
}

fn sidecar_path(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(suffix);
    PathBuf::from(name)
}

/// 主库非空，或主库 0 字节但 WAL 里已有未 checkpoint 的数据 —— 都算真实库，不能当空壳清掉。
fn db_has_data(path: &Path) -> bool {
    is_real_db(path) || is_real_db(&sidecar_path(path, "-wal"))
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
    if db_has_data(&dst) {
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

fn now_stamp() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn file_mtime(path: &Path) -> std::time::SystemTime {
    std::fs::metadata(path)
        .and_then(|m| m.modified())
        .unwrap_or(std::time::UNIX_EPOCH)
}

/// 一个库文件连同 `-wal`/`-shm` 里最新的修改时间（只有主文件时间会把 WAL 里刚写的事务算旧）。
fn db_set_mtime(dir: &Path, name: &str) -> std::time::SystemTime {
    let main = dir.join(name);
    let mut best = file_mtime(&main);
    for suffix in ["-wal", "-shm"] {
        let m = file_mtime(&sidecar_path(&main, suffix));
        if m > best {
            best = m;
        }
    }
    best
}

/// 搬一个库文件连同 `-wal`/`-shm`：只搬主文件会丢最近提交的事务。
fn move_db_set(src_dir: &Path, src_name: &str, dst_dir: &Path, dst_name: &str) -> std::io::Result<()> {
    let src = src_dir.join(src_name);
    let dst = dst_dir.join(dst_name);
    rename_or_copy(&src, &dst, true)?;
    for suffix in ["-wal", "-shm"] {
        let from = sidecar_path(&src, suffix);
        let to = sidecar_path(&dst, suffix);
        if from.is_file() {
            rename_or_copy(&from, &to, true)?;
        } else {
            // 源侧没有这份旁文件时，目标侧残留的旧旁文件会污染刚搬来的库
            let _ = std::fs::remove_file(&to);
        }
    }
    Ok(())
}

fn backup_db_set(src_dir: &Path, src_name: &str, backups_dir: &Path, dst_name: &str) -> std::io::Result<()> {
    std::fs::create_dir_all(backups_dir)?;
    move_db_set(src_dir, src_name, backups_dir, dst_name)
}

fn files_equal(a: &Path, b: &Path) -> bool {
    let (ma, mb) = match (std::fs::metadata(a), std::fs::metadata(b)) {
        (Ok(x), Ok(y)) if x.is_file() && y.is_file() && x.len() == y.len() => (x, y),
        _ => return false,
    };
    let _ = (ma, mb);
    use std::io::Read;
    let (mut fa, mut fb) = match (std::fs::File::open(a), std::fs::File::open(b)) {
        (Ok(x), Ok(y)) => (x, y),
        _ => return false,
    };
    let mut ba = [0u8; 64 * 1024];
    let mut bb = [0u8; 64 * 1024];
    loop {
        let na = match fa.read(&mut ba) {
            Ok(n) => n,
            Err(_) => return false,
        };
        let nb = match fb.read(&mut bb) {
            Ok(n) => n,
            Err(_) => return false,
        };
        if na != nb || ba[..na] != bb[..nb] {
            return false;
        }
        if na == 0 {
            return true;
        }
    }
}

/// 移动文件/目录（先改名；跨盘或被占用时退回复制再删源）。
fn move_path(src: &Path, dst: &Path) -> std::io::Result<()> {
    if let Some(parent) = dst.parent() {
        std::fs::create_dir_all(parent)?;
    }
    if dst.exists() {
        let meta = std::fs::symlink_metadata(dst)?;
        if meta.is_dir() {
            std::fs::remove_dir_all(dst)?;
        } else {
            std::fs::remove_file(dst)?;
        }
    }
    if std::fs::rename(src, dst).is_ok() {
        return Ok(());
    }
    let meta = std::fs::symlink_metadata(src)?;
    if meta.is_dir() {
        copy_dir(src, dst)?;
        std::fs::remove_dir_all(src)?;
    } else {
        std::fs::copy(src, dst)?;
        std::fs::remove_file(src)?;
    }
    Ok(())
}

/// 把旧目录条目合并进新目录：不存在就直接搬；目录递归合并；同名文件冲突时
/// **保留较新的那份为当前，另一份按相对路径挪进 `backups_root`**，内容相同则不占备份。
fn merge_entry(src: &Path, dst: &Path, backups_root: &Path, rel: &Path) -> std::io::Result<bool> {
    let sm = std::fs::symlink_metadata(src)?;
    if !dst.exists() {
        move_path(src, dst)?;
        return Ok(true);
    }
    let dm = std::fs::symlink_metadata(dst)?;
    if sm.is_dir() && dm.is_dir() {
        let mut changed = false;
        for entry in std::fs::read_dir(src)? {
            let entry = entry?;
            let child_rel = rel.join(entry.file_name());
            changed |= merge_entry(&entry.path(), &dst.join(entry.file_name()), backups_root, &child_rel)?;
        }
        if std::fs::remove_dir(src).is_ok() {
            changed = true;
        }
        return Ok(changed);
    }
    if sm.is_file() && dm.is_file() && files_equal(src, dst) {
        std::fs::remove_file(src)?;
        return Ok(true);
    }
    let backup = backups_root.join(rel);
    if file_mtime(src) > file_mtime(dst) {
        move_path(dst, &backup)?;
        move_path(src, dst)?;
    } else {
        move_path(src, &backup)?;
    }
    Ok(true)
}

/// 默认目录 `~/.dbmind` 整目录并入 `~/.devx`。
///
/// 返回 `true` 表示旧目录里有内容被处理（或旧目录本身被清掉）。
fn migrate_default_dir(old: &Path, new: &Path) -> std::io::Result<bool> {
    if !old.is_dir() {
        return Ok(false);
    }
    std::fs::create_dir_all(new)?;
    let stamp = now_stamp();
    let backups = new.join("backups");
    let mut changed = false;

    let old_devx = old.join("devx.db");
    let old_legacy = old.join("dbmind.db");
    let new_devx = new.join("devx.db");
    let new_real = db_has_data(&new_devx);
    let old_devx_real = db_has_data(&old_devx);
    let old_legacy_real = db_has_data(&old_legacy);

    // 1) 目标还没有真实库：把旧目录里正在用的那份库连同 WAL/SHM 搬过去
    let mut moved_legacy_as_active = false;
    if !new_real {
        if old_devx_real {
            clear_empty_new_db(new);
            move_db_set(old, "devx.db", new, "devx.db")?;
            changed = true;
        } else if old_legacy_real {
            clear_empty_new_db(new);
            move_db_set(old, "dbmind.db", new, "devx.db")?;
            moved_legacy_as_active = true;
            changed = true;
        } else {
            // 只清掉 0 字节空壳（及其空旁文件），别让空库挡住下次迁移
            clear_empty_new_db(new);
        }
    } else if old_devx_real {
        // 2) 两边都有真实库：较新的当当前库，另一份进 backups（不覆盖、不丢）
        if db_set_mtime(old, "devx.db") > db_set_mtime(new, "devx.db") {
            backup_db_set(new, "devx.db", &backups, &format!("devx-before-legacy-{stamp}.db"))?;
            move_db_set(old, "devx.db", new, "devx.db")?;
        } else {
            backup_db_set(old, "devx.db", &backups, &format!("legacy-devx-{stamp}.db"))?;
        }
        changed = true;
    }

    // 旧品牌 `dbmind.db` 若没被当成活动库搬走，一律备份保留（旧版重跑后可能又写过它）
    if old_legacy_real && !moved_legacy_as_active {
        backup_db_set(old, "dbmind.db", &backups, &format!("legacy-2x-{stamp}.db"))?;
        changed = true;
    } else if moved_legacy_as_active {
        // 搬走主文件与 wal/shm 后清掉残留（源侧没有的旁文件）
    }

    // 3) 其余目录/文件递归合并
    let skip_db = |name: &str| {
        matches!(
            name,
            "devx.db" | "devx.db-wal" | "devx.db-shm" | "dbmind.db" | "dbmind.db-wal" | "dbmind.db-shm"
        )
    };
    let conflict_backups = backups.join(format!("migration-{stamp}"));
    if let Ok(rd) = std::fs::read_dir(old) {
        for entry in rd.flatten() {
            let name = entry.file_name();
            let name_str = name.to_string_lossy().to_string();
            if skip_db(&name_str) {
                continue;
            }
            let src = entry.path();
            let dst = new.join(&name);
            // WebView 缓存不混着合并（两份 profile 混写会坏）；旧缓存保留进 backups
            if name_str == "webview" && dst.exists() {
                let target = backups.join(format!("legacy-webview-{stamp}"));
                match move_path(&src, &target) {
                    Ok(()) => changed = true,
                    Err(err) => tracing::warn!(
                        target: "devx::paths",
                        error = %err,
                        "备份旧 WebView 缓存失败"
                    ),
                }
                continue;
            }
            match merge_entry(&src, &dst, &conflict_backups, Path::new(&name_str)) {
                Ok(did) => changed |= did,
                Err(err) => tracing::warn!(
                    target: "devx::paths",
                    path = %src.display(),
                    error = %err,
                    "合并旧数据目录条目失败，保留在旧目录"
                ),
            }
        }
    }

    // 4) 清掉库文件的空壳/无主旁文件（有数据的早已搬走或进备份）
    for name in [
        "devx.db",
        "devx.db-wal",
        "devx.db-shm",
        "dbmind.db",
        "dbmind.db-wal",
        "dbmind.db-shm",
    ] {
        let p = old.join(name);
        if !p.is_file() {
            continue;
        }
        let empty = std::fs::metadata(&p).map(|m| m.len() == 0).unwrap_or(false);
        let main_missing = if let Some(base) = name.strip_suffix("-wal").or_else(|| name.strip_suffix("-shm")) {
            !old.join(base).exists()
        } else {
            false
        };
        if empty || main_missing {
            if std::fs::remove_file(&p).is_ok() {
                changed = true;
            }
        }
    }

    // 5) 旧目录清空后才删；还有没搬走的就留着，不丢东西
    if std::fs::remove_dir(old).is_ok() {
        changed = true;
    }
    Ok(changed)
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

    /// 新目录已有真实库时：旧目录也不能原样留着 —— 旧库备份到 `.devx/backups/`，其余文件合并。
    #[test]
    fn backs_up_legacy_db_when_new_db_already_has_data() {
        let base = temp_base("skip");
        let new = base.join(".devx");
        put(&new.join("devx.db"), "new-db");
        put(&base.join(".dbmind/dbmind.db"), "legacy-db");
        put(&base.join(".dbmind/work/a.sql"), "select 1");

        assert!(migrate_legacy_at(&base).unwrap().is_some());
        assert_eq!(std::fs::read_to_string(new.join("devx.db")).unwrap(), "new-db");
        let backup = find_backup(&new.join("backups"), "legacy-2x-");
        assert_eq!(std::fs::read_to_string(&backup).unwrap(), "legacy-db");
        assert_eq!(std::fs::read_to_string(new.join("work/a.sql")).unwrap(), "select 1");
        assert!(!base.join(".dbmind").exists());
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

    fn find_backup(dir: &Path, prefix: &str) -> PathBuf {
        let mut found = Vec::new();
        if let Ok(rd) = std::fs::read_dir(dir) {
            for entry in rd.flatten() {
                let name = entry.file_name().to_string_lossy().to_string();
                let is_file = entry.file_type().map(|t| t.is_file()).unwrap_or(false);
                if name.starts_with(prefix) && (!is_file || name.ends_with(".db")) {
                    found.push(entry.path());
                }
            }
        }
        assert_eq!(found.len(), 1, "应恰好有一个 {prefix} 备份，实际 {found:?}");
        found.remove(0)
    }

    /// 旧指针 `.dbmind-home` 指回默认目录 `~/.dbmind` 时，必须在默认并库路径里并入 `~/.devx`，
    /// 不能走「自定义目录就地改名」——否则 `.dbmind` 永远留着、指针仍指着旧目录。
    #[test]
    fn legacy_pointer_to_default_dir_migrates_into_devx() {
        let base = temp_base("ptrdef");
        let old = base.join(".dbmind");
        put(&old.join("dbmind.db"), "legacy-db");
        put(&old.join("prompts/common.md"), "p");
        std::fs::write(base.join(".dbmind-home"), old.to_string_lossy().as_bytes()).unwrap();

        let note = migrate_legacy_at(&base).unwrap();
        assert!(note.is_some());
        let new = base.join(".devx");
        assert_eq!(std::fs::read_to_string(new.join("devx.db")).unwrap(), "legacy-db");
        assert_eq!(std::fs::read_to_string(new.join("prompts/common.md")).unwrap(), "p");
        assert!(!old.exists(), "旧目录应整体搬走");
        assert!(!base.join(".devx-home").exists(), "指回旧目录的指针应清掉");
        assert!(!base.join(".dbmind-home").exists(), "旧指针应清掉");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// 复现真实用户现场：上次迁移把 `.devx-home` 写成了 `~/.dbmind`，旧目录里是 live `devx.db`
    /// + 旧版重跑生成的 `dbmind.db` + 其它数据，新目录只有一个 0 字节空库。
    #[test]
    fn repairs_pointer_to_legacy_dir_and_moves_everything() {
        let base = temp_base("repair");
        let old = base.join(".dbmind");
        let new = base.join(".devx");
        put(&new.join("devx.db"), "");
        put(&new.join("webview/EBWebView/keep"), "new-cache");
        put(&new.join("agent-hosts"), "old-host-cache");
        put(&old.join("devx.db"), "live-devx");
        put(&old.join("devx.db-wal"), "live-wal");
        put(&old.join("dbmind.db"), "old-legacy");
        put(&old.join("dbmind.db-wal"), "old-legacy-wal");
        put(&old.join("work/a.sql"), "select 1");
        put(&old.join("drivers/postgresql/pg.jar"), "jar");
        put(&old.join("webview/EBWebView/old"), "old-cache");
        std::fs::write(base.join(".devx-home"), old.to_string_lossy().as_bytes()).unwrap();
        std::fs::write(base.join(".dbmind-home"), old.to_string_lossy().as_bytes()).unwrap();

        let note = migrate_legacy_at(&base).unwrap();
        assert!(note.is_some());
        // 活动库连同 WAL 搬到新家（0 字节空库让位）
        assert_eq!(std::fs::read_to_string(new.join("devx.db")).unwrap(), "live-devx");
        assert_eq!(std::fs::read_to_string(new.join("devx.db-wal")).unwrap(), "live-wal");
        // 旧品牌库连同 WAL 被备份保留
        let bak = find_backup(&new.join("backups"), "legacy-2x-");
        assert_eq!(std::fs::read_to_string(&bak).unwrap(), "old-legacy");
        let bak_wal = sidecar_path(&bak, "-wal");
        assert_eq!(std::fs::read_to_string(&bak_wal).unwrap(), "old-legacy-wal");
        // 其余目录/文件全部搬过去
        assert_eq!(std::fs::read_to_string(new.join("work/a.sql")).unwrap(), "select 1");
        assert_eq!(std::fs::read_to_string(new.join("drivers/postgresql/pg.jar")).unwrap(), "jar");
        // WebView 新旧缓存不混用：新缓存保留、旧缓存进备份
        assert_eq!(
            std::fs::read_to_string(new.join("webview/EBWebView/keep")).unwrap(),
            "new-cache"
        );
        let old_cache = find_backup(&new.join("backups"), "legacy-webview-");
        assert_eq!(
            std::fs::read_to_string(old_cache.join("EBWebView/old")).unwrap(),
            "old-cache"
        );
        // 旧目录与指回旧目录的指针都清掉，之后 home_dir 默认落 ~/.devx
        assert!(!old.exists(), "旧目录应搬空删除");
        assert!(!base.join(".devx-home").exists());
        assert!(!base.join(".dbmind-home").exists());
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn custom_devx_pointer_is_left_alone() {
        let base = temp_base("customptr");
        let custom = temp_base("customdir");
        put(&custom.join("devx.db"), "custom-db");
        std::fs::write(base.join(".devx-home"), custom.to_string_lossy().as_bytes()).unwrap();
        put(&base.join(".dbmind/dbmind.db"), "legacy-db");

        assert!(migrate_legacy_at(&base).unwrap().is_none());
        assert_eq!(std::fs::read_to_string(custom.join("devx.db")).unwrap(), "custom-db");
        assert!(base.join(".dbmind/dbmind.db").exists(), "自定义目录在用时不应搬默认旧目录");
        assert_eq!(
            std::fs::read_to_string(base.join(".devx-home")).unwrap().trim(),
            custom.to_string_lossy().trim()
        );
        let _ = std::fs::remove_dir_all(&base);
        let _ = std::fs::remove_dir_all(&custom);
    }

    #[test]
    fn conflicting_file_keeps_both_versions() {
        let base = temp_base("conflict");
        put(&base.join(".devx/plugins/x/manifest.json"), "new-manifest");
        put(&base.join(".dbmind/plugins/x/manifest.json"), "legacy-manifest");
        put(&base.join(".dbmind/plugins/x/only-old.txt"), "old-only");

        assert!(migrate_legacy_at(&base).unwrap().is_some());
        let active = std::fs::read_to_string(base.join(".devx/plugins/x/manifest.json")).unwrap();
        let backup = std::fs::read_to_string(
            find_backup(&base.join(".devx/backups"), "migration-").join("plugins/x/manifest.json"),
        )
        .unwrap();
        let mut kinds = vec![active, backup];
        kinds.sort();
        assert_eq!(kinds, vec!["legacy-manifest".to_string(), "new-manifest".to_string()]);
        assert_eq!(
            std::fs::read_to_string(base.join(".devx/plugins/x/only-old.txt")).unwrap(),
            "old-only"
        );
        assert!(!base.join(".dbmind").exists());
        let _ = std::fs::remove_dir_all(&base);
    }

    /// 主库 0 字节但 WAL 非空也是真实库：不能被当成空壳被旧库覆盖。
    #[test]
    fn wal_only_db_counts_as_real() {
        let base = temp_base("walonly");
        put(&base.join(".devx/devx.db"), "");
        put(&base.join(".devx/devx.db-wal"), "new-wal-data");
        put(&base.join(".dbmind/dbmind.db"), "legacy-db");

        assert!(migrate_legacy_at(&base).unwrap().is_some());
        assert_eq!(std::fs::read_to_string(base.join(".devx/devx.db-wal")).unwrap(), "new-wal-data");
        let bak = find_backup(&base.join(".devx/backups"), "legacy-2x-");
        assert_eq!(std::fs::read_to_string(&bak).unwrap(), "legacy-db");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn stale_pointer_to_missing_legacy_dir_is_removed() {
        let base = temp_base("staleptr");
        std::fs::write(base.join(".devx-home"), base.join(".dbmind").to_string_lossy().as_bytes()).unwrap();
        assert!(migrate_legacy_at(&base).unwrap().is_none());
        assert!(!base.join(".devx-home").exists());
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
        assert!(!base.join(".dbmind-home").exists(), "旧指针迁移完应清掉");
        assert!(!base.join(".devx").exists());
        let _ = std::fs::remove_dir_all(&base);
        let _ = std::fs::remove_dir_all(&custom);
    }

    #[test]
    fn renames_legacy_backup_files_to_clean_brand_name() {
        let base = temp_base("bakrename");
        let backups = base.join(".devx/backups");
        put(&backups.join("legacy-dbmind-1700000000.db"), "old-db");
        put(&backups.join("legacy-dbmind-1700000000.db-wal"), "old-wal");
        put(&backups.join("legacy-devx-1700000000.db"), "keep-name");

        assert!(migrate_legacy_at(&base).unwrap().is_none());
        assert!(!backups.join("legacy-dbmind-1700000000.db").exists());
        assert!(!backups.join("legacy-dbmind-1700000000.db-wal").exists());
        assert_eq!(
            std::fs::read_to_string(backups.join("legacy-2x-1700000000.db")).unwrap(),
            "old-db"
        );
        assert_eq!(
            std::fs::read_to_string(backups.join("legacy-2x-1700000000.db-wal")).unwrap(),
            "old-wal"
        );
        assert_eq!(
            std::fs::read_to_string(backups.join("legacy-devx-1700000000.db")).unwrap(),
            "keep-name"
        );
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn no_legacy_data_is_a_no_op() {
        let base = temp_base("empty");
        assert!(migrate_legacy_at(&base).unwrap().is_none());
        assert!(!base.join(".devx").exists());
        let _ = std::fs::remove_dir_all(&base);
    }
}
