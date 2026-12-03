//! 桌面壳的 Tauri 构建脚本：生成上下文、按 `bundle.icon` 打进 Windows 图标资源。
//!
//! 这里额外处理一个 Windows 开发期的坑：bundle 资源（`tauri.windows.conf.json` 里的三个后端
//! 可执行文件、`dist/jre`、前端 dist 等）都会被 tauri-build 复制进当前 profile 目录，也就是
//! `cargo clippy` / `cargo build` 用的 `target/debug/`。而开发时那里面正跑着东西：
//! `target/debug/dbmind-web.exe` 是开发后端（桌面壳本来就会复用同目录的 `dbmind-web.exe`），
//! `target/debug/jre/bin/java.exe` 是它拉起的 JVM 宿主。Windows 不允许覆盖正在运行的映像，
//! `fs::copy` 直接以 os error 32「另一个程序正在使用此文件」（或 5「拒绝访问」）失败，于是整个
//! `cargo clippy --workspace` 卡在这个与代码无关的步骤上。
//!
//! 做法：调用 tauri-build 之前，按配置里登记的资源逐项探一下目标路径现在能不能写（目录资源
//! 递归探到第一个写不了的文件），写不了的用 `TAURI_CONFIG` 补丁（JSON merge patch，null 即
//! 删除成员）从资源表里摘掉。这些文件本来就在位且正被使用者，再复制一遍也不可能成功；其余
//! 资源照常复制，后续的图标/清单编译一步不少。没有进程占用时行为与原来完全一致。

use std::{
    collections::BTreeMap,
    env, fs,
    path::{Path, PathBuf},
};

fn main() {
    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        skip_resources_in_use();
    }
    tauri_build::build()
}

/// 把目标路径正被占用的资源条目从 bundle 资源表里摘掉，避免构建脚本以共享冲突失败。
fn skip_resources_in_use() {
    let Some(out_dir) = env::var_os("OUT_DIR").map(PathBuf::from) else {
        return;
    };
    let Some(profile_dir) = profile_dir(&out_dir) else {
        return;
    };
    let Ok(crate_dir) = env::var("CARGO_MANIFEST_DIR").map(PathBuf::from) else {
        return;
    };

    let skipped: Vec<String> = resource_entries(&crate_dir)
        .into_iter()
        .filter(|(_, target)| dest_in_use(&profile_dir.join(target)))
        .map(|(source, _)| source)
        .collect();
    if skipped.is_empty() {
        return;
    }

    let mut patch = env::var("TAURI_CONFIG")
        .ok()
        .and_then(|config| serde_json::from_str::<serde_json::Value>(&config).ok())
        .unwrap_or_else(|| serde_json::json!({}));
    for source in &skipped {
        patch["bundle"]["resources"][source] = serde_json::Value::Null;
        println!(
            "cargo:warning=跳过复制资源 {source}：目标路径正被运行中的进程占用，沿用已在位的那一份"
        );
    }
    env::set_var("TAURI_CONFIG", patch.to_string());
}

/// 读基础配置与平台配置里的 `bundle.resources`，得到「源路径 -> 复制后相对路径」。
/// 平台配置后读，按 tauri 的合并顺序覆盖同名源。
fn resource_entries(crate_dir: &Path) -> BTreeMap<String, String> {
    let mut entries = BTreeMap::new();
    for name in ["tauri.conf.json", "tauri.windows.conf.json"] {
        let Ok(text) = fs::read_to_string(crate_dir.join(name)) else {
            continue;
        };
        let Ok(config) = serde_json::from_str::<serde_json::Value>(&text) else {
            continue;
        };
        let Some(resources) = config
            .pointer("/bundle/resources")
            .and_then(|value| value.as_object())
        else {
            continue;
        };
        for (source, target) in resources {
            if let Some(target) = target.as_str() {
                entries.insert(source.clone(), target.to_string());
            }
        }
    }
    entries
}

/// 目标路径现在是否不可写：文件直接试写打开；目录递归找第一个不可写的文件
/// （正在运行的 exe/dll 就是这一种），空目录或不存在都不算。
fn dest_in_use(dest: &Path) -> bool {
    if dest.is_file() {
        return !writable(dest);
    }
    dest.is_dir() && dir_has_locked_file(dest)
}

fn dir_has_locked_file(dir: &Path) -> bool {
    let Ok(entries) = fs::read_dir(dir) else {
        return false;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if dir_has_locked_file(&path) {
                return true;
            }
        } else if path.is_file() && !writable(&path) {
            return true;
        }
    }
    false
}

fn writable(path: &Path) -> bool {
    fs::OpenOptions::new().write(true).open(path).is_ok()
}

/// `OUT_DIR` 形如 `<target>/<profile>/build/<pkg>-<hash>/out`，取其所在 profile 目录
/// （与 tauri-build 内部推导资源复制目标目录的方式一致）。
fn profile_dir(out_dir: &Path) -> Option<&Path> {
    out_dir
        .ancestors()
        .find(|path| path.file_name() == Some(std::ffi::OsStr::new("build")))
        .and_then(Path::parent)
}
