//! Windows RDP 桌面会话托管。
//!
//! DevX 的「Windows 主机」走 RDP 而不是 SSH：
//! - `probe_rdp`：直连或经 SSH 跳板隧道做 TCP / X.224 探测，替代原来的 SSH banner 探针；
//! - `start_rdp`：复用内核 SSH 隧道，把凭据安全写进 Windows 凭据管理器（不落明文 .rdp），
//!   生成临时 .rdp 配置并唤起系统原生 mstsc，附带全屏/多屏/重定向等预设；
//! - `cleanup_rdp`：断开后清理临时配置与凭据。
//!
//! 协议本身由 Windows 原生 mstsc 承担（NLA / CredSSP / 多屏 / 智能卡兼容性最好），
//! DevX 负责「统一凭据、跳板隧道、显示预设、一键连接与诊断」，因此比裸 mstsc 更好用。

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
use std::process::Command;
use std::time::Duration;

use base64::Engine;
#[cfg(windows)]
use chrono::{DateTime, Local, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::ops::{is_windows_os, OpsHostSecret};
use crate::tunnel::{self, SshAuth, SshConfig};
use crate::{DevXError, ErrorCode};

/// Windows 主机默认 3389 视为 RDP；若用户手填 22 则仍按 SSH（Windows OpenSSH）处理。
pub fn is_rdp_host(host: &OpsHostSecret) -> bool {
    is_windows_os(&host.os) && host.port != 22
}

fn rdp_err(message: impl Into<String>) -> DevXError {
    DevXError::new(ErrorCode::ConnConnectFailed, message.into())
}

/// RDP 显示与重定向选项，可存于主机 `extra.rdp`，也可在连接时传入覆盖。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct RdpOptions {
    pub full_screen: bool,
    pub width: u32,
    pub height: u32,
    pub multi_mon: bool,
    pub redirect_clipboard: bool,
    pub redirect_drives: bool,
    pub redirect_printers: bool,
    pub redirect_audio: bool,
    pub admin_session: bool,
    pub nla: bool,
    /// 窗口模式下内容随窗口缩放（`smart sizing:i:1`）。
    pub smart_sizing: bool,
    /// 动态分辨率（`dynamic resolution:i:1`，Win 8.1+）。
    pub dynamic_resolution: bool,
    /// 麦克风、智能卡、串口/并口重定向。
    pub redirect_mic: bool,
    pub redirect_smartcards: bool,
    pub redirect_comports: bool,
    /// 把 Windows 键组合发送到远程（`keyboardhook:i:2`）。
    pub keyboard_hook: bool,
    /// 受限管理员模式与远程凭据保护（二者互斥，后者优先）。
    pub restricted_admin: bool,
    pub remote_cred_guard: bool,
    /// 远程体验档位：`quality` | `balanced` | `speed`。
    pub experience: String,
}

impl Default for RdpOptions {
    fn default() -> Self {
        Self {
            full_screen: true,
            width: 1440,
            height: 900,
            multi_mon: false,
            redirect_clipboard: true,
            redirect_drives: true,
            redirect_printers: false,
            redirect_audio: true,
            admin_session: false,
            nla: true,
            smart_sizing: false,
            dynamic_resolution: false,
            redirect_mic: false,
            redirect_smartcards: false,
            redirect_comports: false,
            keyboard_hook: false,
            restricted_admin: false,
            remote_cred_guard: false,
            experience: "balanced".into(),
        }
    }
}

/// 实际要连的 RDP 端点（经跳板机时是本地转发端口）。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RdpEndpoint {
    pub host: String,
    pub port: u16,
    pub via_jump: bool,
    pub jump_desc: String,
}

/// 已启用的代理规格（SSH 跳板机 / SOCKS5 / HTTP CONNECT）；未启用返回 `None`。
fn proxy_spec(host: &OpsHostSecret) -> Option<Result<tunnel::ProxySpec, DevXError>> {
    let kind = crate::ops::normalize_proxy_type(&host.proxy_type, &host.jump_host);
    if kind == "none" {
        return None;
    }
    let proxy_host = host.jump_host.trim().to_string();
    if proxy_host.is_empty() {
        return Some(Err(rdp_err(format!(
            "已启用 {} 代理，但代理服务器地址为空",
            tunnel::proxy_kind_label(&kind)
        ))
        .with_detail("在主机编辑弹窗的「代理」页签补上代理服务器地址与端口，或把代理方式改成「未启用」。")));
    }
    if host.jump_port == 0 {
        return Some(Err(rdp_err("代理端口必须在 1~65535 之间")
            .with_detail("在主机编辑弹窗的「代理」页签检查代理端口。")));
    }
    if kind == "ssh" {
        let auth = if host.jump_auth_type == "key" {
            if host.jump_key_path.trim().is_empty() {
                return Some(Err(rdp_err("已启用 SSH 代理，但跳板机私钥路径为空")
                    .with_detail("在主机编辑弹窗的「代理」页签补上私钥路径，或改用密码认证。")));
            }
            SshAuth::Key {
                path: host.jump_key_path.trim().to_string(),
                passphrase: if host.jump_passphrase.is_empty() {
                    None
                } else {
                    Some(host.jump_passphrase.clone())
                },
            }
        } else {
            if host.jump_password.is_empty() {
                return Some(Err(rdp_err("已启用 SSH 代理，但跳板机密码为空")
                    .with_detail("在主机编辑弹窗的「代理」页签补上跳板机登录密码，或改用私钥认证。")));
            }
            SshAuth::Password(host.jump_password.clone())
        };
        return Some(Ok(tunnel::ProxySpec::Ssh(SshConfig {
            host: proxy_host,
            port: host.jump_port,
            user: host.jump_user.trim().to_string(),
            auth,
        })));
    }
    let user = host.jump_user.trim().to_string();
    let password = host.jump_password.clone();
    Some(Ok(if kind == "socks5" {
        tunnel::ProxySpec::Socks5 {
            host: proxy_host,
            port: host.jump_port,
            user,
            password,
        }
    } else {
        tunnel::ProxySpec::Http {
            host: proxy_host,
            port: host.jump_port,
            user,
            password,
        }
    }))
}

/// 解析 RDP 目标；若配置了代理（SSH / SOCKS5 / HTTP），则建立本地端口转发。
pub fn resolve_endpoint(host: &OpsHostSecret) -> Result<RdpEndpoint, DevXError> {
    if let Some(spec) = proxy_spec(host) {
        let spec = spec?;
        let local_port = tunnel::tcp_proxy_tunnel_for(&spec, &host.host, host.port)?;
        return Ok(RdpEndpoint {
            host: "127.0.0.1".into(),
            port: local_port,
            via_jump: true,
            jump_desc: format!("{} 代理 {}", spec.label(), spec.endpoint_desc()),
        });
    }
    Ok(RdpEndpoint {
        host: host.host.clone(),
        port: host.port,
        via_jump: false,
        jump_desc: String::new(),
    })
}

/// 探测结果。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RdpProbe {
    pub ok: bool,
    pub target: String,
    pub via_jump: bool,
    pub rdp_confirmed: bool,
    pub message: String,
}

/// X.224 Connection Request（ISO TPKT + COTP + RDP Negotiation Request）。
/// 只用于确认对端确实是 RDP 服务；部分网关不回标准应答时仍以 TCP 可达为准。
const X224_CONNECTION_REQUEST: [u8; 19] = [
    0x03, 0x00, 0x00, 0x13, 0x0e, 0xe0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01, 0x00, 0x08, 0x00,
    0x03, 0x00, 0x00, 0x00,
];

/// 判断返回头是否为 TPKT / X.224 Connection Confirm。
fn is_x224_confirm(head: &[u8]) -> bool {
    // TPKT: 0x03, 保留 0x00, 2~3 字节为总长度；X.224 Connection Confirm 至少 11 字节
    head.len() >= 4
        && head[0] == 0x03
        && head[1] == 0x00
        && u16::from_be_bytes([head[2], head[3]]) >= 11
}

fn connect_addr(host: &str, port: u16, timeout: Duration) -> Result<TcpStream, DevXError> {
    let addr: SocketAddr = (host, port)
        .to_socket_addrs()
        .map_err(|e| rdp_err(format!("无法解析主机地址 {host}:{port}")).with_detail(e.to_string()))?
        .next()
        .ok_or_else(|| rdp_err(format!("无法解析主机地址 {host}:{port}")))?;
    TcpStream::connect_timeout(&addr, timeout).map_err(|e| {
        rdp_err(format!("连接 {host}:{port} 失败：{e}")).with_detail(
            "请确认目标 Windows 已开启远程桌面、防火墙放行 3389；\
             若走代理（SSH / SOCKS5 / HTTP），请确认代理服务器到目标 3389 可达。",
        )
    })
}

pub fn probe_rdp(host: &OpsHostSecret) -> Result<RdpProbe, DevXError> {
    let ep = resolve_endpoint(host)?;
    let target = format!("{}:{}", ep.host, ep.port);
    let mut stream = connect_addr(&ep.host, ep.port, Duration::from_secs(8))?;
    let _ = stream.set_read_timeout(Some(Duration::from_millis(1200)));
    let _ = stream.set_write_timeout(Some(Duration::from_millis(1200)));
    let rdp_confirmed = if stream.write_all(&X224_CONNECTION_REQUEST).is_ok() {
        let mut head = [0u8; 4];
        match stream.read(&mut head) {
            Ok(n) => is_x224_confirm(&head[..n]),
            Err(_) => false,
        }
    } else {
        false
    };
    let via_jump = ep.via_jump;
    let message = if !rdp_confirmed {
        format!("RDP 端口 {target} 已连通（对端未返回标准 X.224 应答，可能是网关或自定义 RDP 服务）")
    } else if via_jump {
        format!("RDP 服务可达（经 {} → {}）", ep.jump_desc, target)
    } else {
        format!("RDP 服务可达（{target}）")
    };
    Ok(RdpProbe {
        ok: true,
        target,
        via_jump,
        rdp_confirmed,
        message,
    })
}

/// CredSSP 兼容性诊断：目标机是未安装 2018-05 补丁的旧系统（只支持 CredSSP v4），
/// 且本机策略仍会拦截它时返回。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CredsspDiagnosis {
    pub policy: Option<u32>,
    pub event_at: String,
    pub message: String,
}

#[cfg(windows)]
fn credssp_diag_powershell(host: &OpsHostSecret) -> String {
    let mut targets: Vec<String> = Vec::new();
    let h = host.host.trim();
    if !h.is_empty() {
        targets.push(h.to_string());
    }
    // 经代理时 mstsc 实际连 127.0.0.1:<port>，日志里的主机名也是它
    if crate::ops::normalize_proxy_type(&host.proxy_type, &host.jump_host) != "none"
        && !host.jump_host.trim().is_empty()
        && !targets.iter().any(|t| t == "127.0.0.1")
    {
        targets.push("127.0.0.1".into());
    }
    let arr = targets
        .iter()
        .map(|t| ps_quote(t))
        .collect::<Vec<_>>()
        .join(",");
    let script = r#"
$ErrorActionPreference = 'SilentlyContinue'
$policy = $null
try {
  $p = Get-ItemProperty -LiteralPath 'HKLM:\Software\Microsoft\Windows\CurrentVersion\Policies\System\CredSSP\Parameters' -Name AllowEncryptionOracle
  if ($null -ne $p.AllowEncryptionOracle) { $policy = [int]$p.AllowEncryptionOracle }
} catch {}
$targets = @(__TARGETS__)
$events = @()
try {
  $raw = Get-WinEvent -FilterHashtable @{LogName='System'; Id=6041; StartTime=(Get-Date).AddMinutes(-1440)} -MaxEvents 20
  foreach ($e in $raw) {
    $m = [string]$e.Message
    if (-not $m) { continue }
    $hit = $false
    foreach ($t in $targets) { if ($t -and $m.Contains($t)) { $hit = $true; break } }
    if (-not $hit) { continue }
    $ver4 = ($m -match '版本\s*4') -or ($m -match 'version\s*4')
    $events += [pscustomobject]@{ time = $e.TimeCreated.ToUniversalTime().ToString('o'); version4 = [bool]$ver4 }
  }
} catch {}
[pscustomobject]@{ policy = $policy; events = @($events) } | ConvertTo-Json -Compress -Depth 4
"#;
    script.replace("__TARGETS__", &arr)
}

/// 检查本机最近的 Windows CredSSP 拦截记录（LsaSrv 6041），用于在测试/连接时直接报出
/// 「要求的函数不受支持 / CredSSP 加密 Oracle 修正」的真实原因与处理办法。
pub fn diagnose_credssp(host: &OpsHostSecret) -> Option<CredsspDiagnosis> {
    #[cfg(not(windows))]
    {
        let _ = host;
        None
    }
    #[cfg(windows)]
    {
        let script = credssp_diag_powershell(host);
        let out = run_hidden_powershell(&script).ok()?;
        let text = out.trim();
        let start = text.find('{')?;
        let value: Value = serde_json::from_str(&text[start..]).ok()?;
        let policy = value.get("policy").and_then(Value::as_i64).map(|v| v as u32);
        // 2 = 易受攻击（已允许旧版 CredSSP），后续连接不会再被同一条策略拦截
        if policy == Some(2) {
            return None;
        }
        let events = match value.get("events") {
            Some(Value::Array(a)) => a.clone(),
            Some(Value::Object(o)) => vec![Value::Object(o.clone())],
            _ => Vec::new(),
        };
        for ev in events {
            if !ev.get("version4").and_then(Value::as_bool).unwrap_or(false) {
                continue;
            }
            let time_s = ev.get("time").and_then(Value::as_str).unwrap_or("");
            let Ok(dt) = DateTime::parse_from_rfc3339(time_s) else { continue };
            let age = Utc::now().signed_duration_since(dt.with_timezone(&Utc));
            if age.num_seconds() < -60 || age.num_minutes() > 1440 {
                continue;
            }
            let local = dt.with_timezone(&Local);
            let policy_text = match policy {
                Some(0) => "强制更新的客户端 (0)".to_string(),
                Some(1) => "已缓解 (1)".to_string(),
                Some(other) => format!("{other}"),
                None => "未配置（默认已缓解）".to_string(),
            };
            let message = format!(
                "检测到 CredSSP 兼容性错误：目标机 {} 最近一次 RDP 连接被 Windows 拒绝（{}），系统日志 LsaSrv 6041 显示远程主机只支持旧版 CredSSP 协议（版本 4，缺少 2018-05 安全更新）。\n本机 CredSSP 策略为{}，会拦截这类旧主机；点「连接桌面」将弹出「出现身份验证错误，要求的函数不受支持」。\n处理：给目标机安装 2018-05 之后的 Windows 累积更新（推荐）；或在本机以管理员身份执行 reg add \"HKLM\\Software\\Microsoft\\Windows\\CurrentVersion\\Policies\\System\\CredSSP\\Parameters\" /v AllowEncryptionOracle /t REG_DWORD /d 2 /f 并重启后再连（临时，有安全风险）。",
                host.host.trim(),
                local.format("%m-%d %H:%M:%S"),
                policy_text,
            );
            return Some(CredsspDiagnosis {
                policy,
                event_at: time_s.to_string(),
                message,
            });
        }
        None
    }
}

/// 启动结果。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RdpSession {
    pub ok: bool,
    pub target: String,
    pub via_jump: bool,
    pub message: String,
}

fn ps_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "''"))
}

fn run_hidden_powershell(script: &str) -> Result<String, DevXError> {
    let mut bytes = Vec::with_capacity(script.len() * 2);
    for unit in script.encode_utf16() {
        bytes.extend_from_slice(&unit.to_le_bytes());
    }
    let encoded = base64::engine::general_purpose::STANDARD.encode(bytes);
    let mut cmd = Command::new("powershell.exe");
    cmd.args([
        "-NoProfile",
        "-NonInteractive",
        "-WindowStyle",
        "Hidden",
        "-ExecutionPolicy",
        "Bypass",
        "-EncodedCommand",
        &encoded,
    ]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let out = cmd.output().map_err(|e| rdp_err(format!("调用系统凭据管理器失败：{e}")))?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(rdp_err("写入 Windows 凭据管理器失败")
            .with_detail(if stderr.is_empty() { "请检查系统凭据服务是否可用".into() } else { stderr }));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

const CRED_PS_BODY: &str = r#"
$ErrorActionPreference = 'Stop'
$sig = @'
using System;
using System.Runtime.InteropServices;
public class DevXRdpCred {
  [StructLayout(LayoutKind.Sequential, CharSet=CharSet.Unicode)]
  public struct CREDENTIAL {
    public uint Flags; public uint Type; public string TargetName; public string Comment;
    public System.Runtime.InteropServices.ComTypes.FILETIME LastWritten;
    public uint CredentialBlobSize; public IntPtr CredentialBlob;
    public uint Persist; public uint AttributeCount; public IntPtr Attributes;
    public string TargetAlias; public string UserName;
  }
  [DllImport("advapi32.dll", CharSet=CharSet.Unicode, SetLastError=true)]
  public static extern bool CredWriteW(ref CREDENTIAL cred, uint flags);
  [DllImport("advapi32.dll", CharSet=CharSet.Unicode, SetLastError=true)]
  public static extern bool CredDeleteW(string target, uint type, uint flags);
}
'@
if (-not ('DevXRdpCred' -as [type])) { Add-Type -TypeDefinition $sig }
"#;

fn cred_targets(ep: &RdpEndpoint) -> Vec<String> {
    if ep.via_jump {
        // 跳板代理时 mstsc 实际连的是 127.0.0.1:<本地端口>；
        // 只写带端口的目标，避免覆盖本机其它 localhost RDP 会话的 TERMSRV/127.0.0.1。
        return vec![format!("TERMSRV/{}:{}", ep.host, ep.port)];
    }
    // mstsc 查询 TERMSRV/<主机> 与 TERMSRV/<主机:端口>；两个都写以免不同 Windows 版本行为差异
    let mut out = vec![format!("TERMSRV/{}", ep.host)];
    if ep.port != 3389 {
        out.push(format!("TERMSRV/{}:{}", ep.host, ep.port));
    }
    out
}

fn write_windows_credential(ep: &RdpEndpoint, user: &str, pass: &str) -> Result<(), DevXError> {
    if pass.is_empty() {
        return Ok(());
    }
    let mut script = String::from(CRED_PS_BODY);
    script.push_str(&format!(
        "\n$blob = [Text.Encoding]::Unicode.GetBytes({})\n$p = [Runtime.InteropServices.Marshal]::AllocHGlobal($blob.Length)\n[Runtime.InteropServices.Marshal]::Copy($blob, 0, $p, $blob.Length)\n",
        ps_quote(pass)
    ));
    for target in cred_targets(ep) {
        script.push_str(&format!(
            "\n$c = New-Object DevXRdpCred+CREDENTIAL\n$c.Type = 2\n$c.TargetName = {}\n$c.UserName = {}\n$c.CredentialBlobSize = [uint32]$blob.Length\n$c.CredentialBlob = $p\n$c.Persist = 2\nif (-not [DevXRdpCred]::CredWriteW([ref]$c, 0)) {{ throw ('CredWriteW failed: ' + [Runtime.InteropServices.Marshal]::GetLastWin32Error()) }}\n",
            ps_quote(&target),
            ps_quote(user)
        ));
    }
    script.push_str("\n[Runtime.InteropServices.Marshal]::FreeHGlobal($p)\n");
    run_hidden_powershell(&script)?;
    Ok(())
}

fn delete_windows_credential(ep: &RdpEndpoint) -> Result<(), DevXError> {
    let mut script = String::from(CRED_PS_BODY);
    for target in cred_targets(ep) {
        script.push_str(&format!(
            "\n[void][DevXRdpCred]::CredDeleteW({}, 2, 0)\n",
            ps_quote(&target)
        ));
    }
    run_hidden_powershell(&script)?;
    Ok(())
}

fn rdp_file_path(host: &OpsHostSecret) -> std::path::PathBuf {
    let safe: String = host
        .id
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '_' || c == '-' { c } else { '_' })
        .collect();
    std::env::temp_dir().join(format!("devx-rdp-{safe}.rdp"))
}

fn build_rdp_content(host: &OpsHostSecret, ep: &RdpEndpoint, opts: &RdpOptions) -> String {
    // RDP 文件是逐行 key:value 格式，用户名带换行会注入额外配置项
    let safe_user: String = host
        .username
        .chars()
        .filter(|c| *c != '\r' && *c != '\n')
        .collect();
    // 体验档位：quality | speed | 其他一律按 balanced
    // (字体平滑, 桌面合成, 关闭壁纸, 关闭拖拽, 关闭菜单动画, 关闭主题, 位图缓存)
    let (font_smooth, composition, no_wallpaper, no_drag, no_anims, no_themes, bitmap_cache) =
        match opts.experience.as_str() {
            "quality" => (true, true, false, false, false, false, true),
            "speed" => (false, false, true, true, true, true, false),
            _ => (true, false, false, true, true, false, true),
        };
    let mut lines = vec![
        format!("full address:s:{}:{}", ep.host, ep.port),
        format!("username:s:{}", safe_user),
        format!("screen mode id:i:{}", if opts.full_screen { 2 } else { 1 }),
        format!("desktopwidth:i:{}", opts.width.clamp(640, 7680)),
        format!("desktopheight:i:{}", opts.height.clamp(480, 4320)),
        format!("use multimon:i:{}", u8::from(opts.multi_mon)),
        format!("redirectclipboard:i:{}", u8::from(opts.redirect_clipboard)),
        format!("drivestoredirect:s:{}", if opts.redirect_drives { "*" } else { "" }),
        format!("redirectprinters:i:{}", u8::from(opts.redirect_printers)),
        format!("audiomode:i:{}", if opts.redirect_audio { 0 } else { 1 }),
        format!("administrative session:i:{}", u8::from(opts.admin_session)),
        format!("enablecredsspsupport:i:{}", u8::from(opts.nla)),
        "session bpp:i:32".into(),
        "compression:i:1".into(),
        "autoreconnection enabled:i:1".into(),
        "prompt for credentials:i:0".into(),
        "negotiate security layer:i:1".into(),
        format!("allow font smoothing:i:{}", u8::from(font_smooth)),
        format!("allow desktop composition:i:{}", u8::from(composition)),
        format!("disable wallpaper:i:{}", u8::from(no_wallpaper)),
        format!("disable full window drag:i:{}", u8::from(no_drag)),
        format!("disable menu anims:i:{}", u8::from(no_anims)),
        format!("disable themes:i:{}", u8::from(no_themes)),
        format!("bitmapcachepersistenable:i:{}", u8::from(bitmap_cache)),
    ];
    if opts.smart_sizing {
        lines.push("smart sizing:i:1".into());
    }
    if opts.dynamic_resolution {
        lines.push("dynamic resolution:i:1".into());
    }
    if opts.redirect_mic {
        lines.push("audiocapturemode:i:1".into());
    }
    if opts.redirect_smartcards {
        lines.push("redirectsmartcards:i:1".into());
    }
    if opts.redirect_comports {
        lines.push("redirectcomports:i:1".into());
    }
    if opts.keyboard_hook {
        lines.push("keyboardhook:i:2".into());
    }
    // 受限管理员与远程凭据保护互斥：Credential Guard 优先
    // 远程凭据保护没有 .rdp 键，微软只支持 mstsc 命令行 /remoteGuard（见 rdp_cli_flags）
    if !opts.remote_cred_guard && opts.restricted_admin {
        lines.push("restricted admin mode:i:1".into());
    }
    // 只有「全屏 + 多显示器」才跨所有显示器显示；原先只判全屏会误把单屏全屏跨到多屏
    if opts.full_screen && opts.multi_mon {
        lines.push("span monitors:i:1".into());
    }
    lines.join("\r\n") + "\r\n"
}

/// mstsc 命令行开关：远程凭据保护只有 `/remoteGuard` 一种可靠启用方式；
/// 受限管理员同时写 `.rdp` 的 `restricted admin mode:i:1` 与 `/restrictedAdmin`。
fn rdp_cli_flags(opts: &RdpOptions) -> Vec<&'static str> {
    if opts.remote_cred_guard {
        vec!["/remoteGuard"]
    } else if opts.restricted_admin {
        vec!["/restrictedAdmin"]
    } else {
        Vec::new()
    }
}

/// 启动 RDP 桌面会话：建跳板隧道 → 探测 → 写凭据 → 生成 .rdp → 唤起 mstsc。
pub fn start_rdp(host: &OpsHostSecret, opts: &RdpOptions) -> Result<RdpSession, DevXError> {
    if !cfg!(windows) {
        let ep = resolve_endpoint(host)?;
        return Err(rdp_err("RDP 桌面客户端目前仅支持 Windows 系统")
            .with_detail(format!("可在 macOS / Linux 使用系统 RDP 客户端连接 {}:{}", ep.host, ep.port)));
    }
    // 先探测可达性，失败时给出精确原因，不弹一个空白的 mstsc 窗口
    let probe = probe_rdp(host)?;
    let ep = resolve_endpoint(host)?;
    write_windows_credential(&ep, &host.username, &host.password)?;
    let path = rdp_file_path(host);
    std::fs::write(&path, build_rdp_content(host, &ep, opts))
        .map_err(|e| rdp_err(format!("写入 RDP 配置失败：{e}")))?;
    let mut cmd = Command::new("mstsc.exe");
    cmd.arg(&path);
    for flag in rdp_cli_flags(opts) {
        cmd.arg(flag);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW，避免闪黑控制台
    }
    if let Err(e) = cmd.spawn() {
        let _ = std::fs::remove_file(&path);
        let _ = delete_windows_credential(&ep);
        return Err(rdp_err(format!("启动远程桌面客户端 mstsc.exe 失败：{e}")));
    }
    let message = if ep.via_jump {
        format!("已通过 {} 打开远程桌面 → {}（{}）", ep.jump_desc, probe.target, probe.message)
    } else {
        format!("已打开远程桌面 → {}（{}）", probe.target, probe.message)
    };
    Ok(RdpSession {
        ok: true,
        target: probe.target,
        via_jump: ep.via_jump,
        message,
    })
}

/// 断开会话后清理临时凭据与 .rdp 配置（不新建隧道，失败也不影响清理）。
pub fn cleanup_rdp(host: &OpsHostSecret) -> Result<String, DevXError> {
    let mut targets: Vec<String> = Vec::new();
    let direct = RdpEndpoint {
        host: host.host.clone(),
        port: host.port,
        via_jump: false,
        jump_desc: String::new(),
    };
    targets.extend(cred_targets(&direct));
    if let Some(Ok(spec)) = proxy_spec(host) {
        if let Some(port) = tunnel::tcp_proxy_tunnel_local_port(&spec, &host.host, host.port) {
            let ep = RdpEndpoint {
                host: "127.0.0.1".into(),
                port,
                via_jump: true,
                jump_desc: String::new(),
            };
            targets.extend(cred_targets(&ep));
        }
    }
    if cfg!(windows) {
        let mut script = String::from(CRED_PS_BODY);
        for target in targets {
            script.push_str(&format!(
                "\n[void][DevXRdpCred]::CredDeleteW({}, 2, 0)\n",
                ps_quote(&target)
            ));
        }
        let _ = run_hidden_powershell(&script);
    }
    let _ = std::fs::remove_file(rdp_file_path(host));
    Ok("已清除 RDP 凭据与临时配置".into())
}

/// 从主机持久化的 `rdpOptions` 读显示选项，缺省用默认值。
pub fn options_from_value(value: Option<&Value>) -> RdpOptions {
    let Some(value) = value.filter(|v| v.is_object()) else {
        return RdpOptions::default();
    };
    serde_json::from_value(value.clone()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn host(os: &str, port: u16, jump: &str) -> OpsHostSecret {
        OpsHostSecret {
            os: os.into(),
            port,
            jump_host: jump.into(),
            jump_port: 22,
            jump_user: "jump".into(),
            jump_auth_type: "password".into(),
            jump_password: "secret".into(),
            ..Default::default()
        }
    }

    #[test]
    fn windows_3389_is_rdp_and_22_is_ssh() {
        assert!(is_rdp_host(&host("windows", 3389, "")));
        assert!(!is_rdp_host(&host("windows", 22, "")));
        assert!(!is_rdp_host(&host("linux", 3389, "")));
    }

    #[test]
    fn rdp_content_never_contains_password() {
        let mut h = host("windows", 3389, "");
        h.id = "host_abc".into();
        h.username = "Administrator".into();
        h.password = "SuperSecret123!".into();
        let ep = RdpEndpoint {
            host: "10.0.0.8".into(),
            port: 3389,
            via_jump: false,
            jump_desc: String::new(),
        };
        let text = build_rdp_content(&h, &ep, &RdpOptions::default());
        assert!(text.contains("full address:s:10.0.0.8:3389"));
        assert!(text.contains("username:s:Administrator"));
        assert!(!text.contains("SuperSecret123!"));
        assert!(text.contains("redirectclipboard:i:1"));
    }

    #[test]
    fn options_from_value_handles_partial() {
        let opts = options_from_value(Some(&json!({"fullScreen": false, "width": 1280})));
        assert!(!opts.full_screen);
        assert_eq!(opts.width, 1280);
        assert!(opts.redirect_clipboard); // 缺省值仍在
    }

    #[test]
    fn x224_confirm_parses_tpkt_length() {
        assert!(is_x224_confirm(&[0x03, 0x00, 0x00, 0x0b, 0x06, 0xd0, 0x00, 0x00, 0x04, 0x00, 0x00]));
        assert!(!is_x224_confirm(&[0x03, 0x00, 0x00, 0x05, 0x06, 0xd0]));
        assert!(!is_x224_confirm(&[0x00, 0x00, 0x00, 0x0b]));
    }

    #[test]
    fn jump_credential_target_uses_local_port_only() {
        let ep = RdpEndpoint {
            host: "127.0.0.1".into(),
            port: 34567,
            via_jump: true,
            jump_desc: String::new(),
        };
        assert_eq!(cred_targets(&ep), vec!["TERMSRV/127.0.0.1:34567"]);
        let direct = RdpEndpoint {
            host: "10.0.0.8".into(),
            port: 3389,
            via_jump: false,
            jump_desc: String::new(),
        };
        assert_eq!(cred_targets(&direct), vec!["TERMSRV/10.0.0.8"]);
    }

    #[test]
    fn extended_options_are_written_to_rdp_content() {
        let h = host("windows", 3389, "");
        let ep = RdpEndpoint { host: "10.0.0.8".into(), port: 3389, via_jump: false, jump_desc: String::new() };
        let opts = RdpOptions {
            multi_mon: true,
            smart_sizing: true,
            dynamic_resolution: true,
            redirect_mic: true,
            redirect_smartcards: true,
            redirect_comports: true,
            keyboard_hook: true,
            restricted_admin: true,
            experience: "quality".into(),
            ..Default::default()
        };
        let text = build_rdp_content(&h, &ep, &opts);
        for key in [
            "smart sizing:i:1",
            "dynamic resolution:i:1",
            "audiocapturemode:i:1",
            "redirectsmartcards:i:1",
            "redirectcomports:i:1",
            "keyboardhook:i:2",
            "restricted admin mode:i:1",
            "allow font smoothing:i:1",
            "allow desktop composition:i:1",
            "span monitors:i:1",
        ] {
            assert!(text.contains(key), "missing {key} in:\n{text}");
        }
    }

    #[test]
    fn span_monitors_only_with_fullscreen_and_multimon() {
        let h = host("windows", 3389, "");
        let ep = RdpEndpoint { host: "10.0.0.8".into(), port: 3389, via_jump: false, jump_desc: String::new() };
        let single = build_rdp_content(&h, &ep, &RdpOptions { full_screen: true, multi_mon: false, ..Default::default() });
        assert!(!single.contains("span monitors"));
        let multi_window = build_rdp_content(&h, &ep, &RdpOptions { full_screen: false, multi_mon: true, ..Default::default() });
        assert!(!multi_window.contains("span monitors"));
        let multi_full = build_rdp_content(&h, &ep, &RdpOptions { full_screen: true, multi_mon: true, ..Default::default() });
        assert!(multi_full.contains("span monitors:i:1"));
    }

    #[test]
    fn credential_guard_priority_and_legacy_json_defaults() {
        let h = host("windows", 3389, "");
        let ep = RdpEndpoint { host: "10.0.0.8".into(), port: 3389, via_jump: false, jump_desc: String::new() };
        let opts = RdpOptions { restricted_admin: true, remote_cred_guard: true, experience: "speed".into(), ..Default::default() };
        let text = build_rdp_content(&h, &ep, &opts);
        assert_eq!(rdp_cli_flags(&opts), vec!["/remoteGuard"]);
        assert!(!text.contains("restricted admin mode:i:1"));
        assert!(text.contains("disable wallpaper:i:1"));

        let admin = RdpOptions { restricted_admin: true, ..Default::default() };
        assert_eq!(rdp_cli_flags(&admin), vec!["/restrictedAdmin"]);
        assert!(build_rdp_content(&h, &ep, &admin).contains("restricted admin mode:i:1"));
        assert!(rdp_cli_flags(&RdpOptions::default()).is_empty());

        let legacy = options_from_value(Some(&json!({"fullScreen": true, "redirectClipboard": false})));
        assert!(!legacy.redirect_clipboard);
        assert!(!legacy.smart_sizing);
        assert!(!legacy.redirect_smartcards);
        assert_eq!(legacy.experience, "balanced");
    }

    #[test]
    fn audio_redirection_off_plays_on_remote() {
        let h = host("windows", 3389, "");
        let ep = RdpEndpoint { host: "10.0.0.8".into(), port: 3389, via_jump: false, jump_desc: String::new() };
        let on = build_rdp_content(&h, &ep, &RdpOptions::default());
        assert!(on.contains("audiomode:i:0"));
        let off = build_rdp_content(&h, &ep, &RdpOptions { redirect_audio: false, ..Default::default() });
        assert!(off.contains("audiomode:i:1"));
        assert!(!off.contains("audiomode:i:2"));
    }
}
