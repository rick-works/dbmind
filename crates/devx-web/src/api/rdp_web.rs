//! 应用内 Web RDP（ironrdp-wasm）后端支持。
//!
//! 浏览器不能直连 TCP 3389，IronRDP 的 Web 客户端通过 WebSocket 上的
//! **RDCleanPath** 协议连接：客户端先发一条 DER 编码的 Request（含 X.224 Connection Request），
//! 代理负责连目标机、做 X.224 握手、建立到目标机的 TLS、把服务器证书链回给客户端，
//! 之后在 WebSocket 与 TLS 明文之间双向中继。凭据与 SSH 代理都由本机后端按主机记录解析，
//! 这样经 SSH 代理的 Windows 主机也能在应用内打开桌面。
//!
//! 只在本机回环地址提供；与其它 `/api/ops/*` 接口同级，仅供 DevX 自己的前端使用。

use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::extract::ws::{Message, WebSocket};
use axum::extract::{Path, State, WebSocketUpgrade};
use axum::response::Response;
use axum::Json;
use devx_core::ops::OpsHostSecret;
use devx_core::ops_rdp::{diagnose_credssp, is_rdp_host, options_from_value, resolve_endpoint};
use devx_core::{DevXEngine, DevXError, ErrorCode};
use futures_util::{SinkExt, StreamExt};
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use rustls::{DigitallySignedStruct, SignatureScheme};
use serde::Serialize;
use serde_json::{json, Value};
use tokio::sync::mpsc;

use crate::api::blocking;
use crate::api::error::XResult;
use crate::AppState;

const RDCLEANPATH_VERSION: u64 = 3390; // 3389 + 1
const MAX_WS_MESSAGE: usize = 16 * 1024 * 1024;

fn not_found_host() -> DevXError {
    DevXError::new(ErrorCode::ConnNotFound, "主机不存在")
}

fn host_secret(engine: &DevXEngine, id: &str) -> devx_core::Result<OpsHostSecret> {
    engine
        .store()
        .ops_get_host_secret(id)?
        .ok_or_else(not_found_host)
}

// ------------------------------------------------------------------ HTTP 接口

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct WebRdpInfo {
    destination: String,
    username: String,
    domain: String,
    password: String,
    width: u32,
    height: u32,
}

/// `POST /api/ops/hosts/{id}/rdp/web`：给应用内 Web RDP 组件返回连接参数（含本机已保存的登录密码）。
pub(crate) async fn web_info(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> XResult<Json<Value>> {
    let engine = state.engine();
    let info = blocking(move || {
        let secret = host_secret(&engine, &id)?;
        if !is_rdp_host(&secret) {
            return Err(DevXError::new(ErrorCode::ConnInvalid, "该主机不是 RDP 桌面连接"));
        }
        if secret.password.is_empty() {
            return Err(DevXError::new(
                ErrorCode::ConnInvalid,
                "应用内远程桌面需要登录密码，请先在「编辑主机」里填写密码并保存",
            ));
        }
        let opts = options_from_value(Some(&secret.rdp_options));
        let username = secret.username.trim().to_string();
        let (domain, user) = match username.rsplit_once('\\') {
            Some((d, u)) if !u.is_empty() => {
                let d = if d == "." { "" } else { d };
                (d.to_string(), u.to_string())
            }
            _ => (String::new(), username),
        };
        Ok::<_, DevXError>(WebRdpInfo {
            destination: format!("{}:{}", secret.host.trim(), secret.port),
            username: user,
            domain,
            password: secret.password.clone(),
            width: opts.width.clamp(640, 7680),
            height: opts.height.clamp(480, 4320),
        })
    })
    .await?;
    Ok(Json(serde_json::to_value(info)?))
}

/// `GET /api/ops/hosts/{id}/rdp/credssp`：复查本机最近是否因 CredSSP 旧协议拦截过该主机。
pub(crate) async fn credssp_status(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> XResult<Json<Value>> {
    let engine = state.engine();
    let result = blocking(move || {
        let secret = host_secret(&engine, &id)?;
        if !is_rdp_host(&secret) {
            return Ok(json!({ "detected": false, "warning": null }));
        }
        Ok(match diagnose_credssp(&secret) {
            Some(diag) => json!({
                "detected": true,
                "policy": diag.policy,
                "eventAt": diag.event_at,
                "warning": diag.message,
            }),
            None => json!({ "detected": false, "warning": null }),
        })
    })
    .await?;
    Ok(Json(result))
}

/// `GET /api/ops/hosts/{id}/rdp/ws`：ironrdp-wasm 使用的 RDCleanPath WebSocket 代理。
pub(crate) async fn web_ws(
    State(state): State<AppState>,
    Path(id): Path<String>,
    ws: WebSocketUpgrade,
) -> Response {
    let engine = state.engine();
    ws.max_message_size(MAX_WS_MESSAGE)
        .on_upgrade(move |socket| async move {
            if let Err(err) = serve_rdp_ws(socket, engine, id).await {
                tracing::warn!("rdp web websocket: {}", err);
            }
        })
}

// ------------------------------------------------------------------ RDCleanPath DER

fn der_read_tlv<'a>(buf: &'a [u8], off: usize) -> Result<(u8, &'a [u8], usize), String> {
    if off + 2 > buf.len() {
        return Err("DER 数据不完整".into());
    }
    let tag = buf[off];
    let first = buf[off + 1];
    let (len, hdr) = if first < 0x80 {
        (first as usize, 2usize)
    } else {
        let n = (first & 0x7f) as usize;
        if n == 0 || n > 4 || off + 2 + n > buf.len() {
            return Err("DER 长度字段非法".into());
        }
        let mut l = 0usize;
        for i in 0..n {
            l = (l << 8) | buf[off + 2 + i] as usize;
        }
        (l, 2 + n)
    };
    let start = off + hdr;
    let end = start.checked_add(len).ok_or_else(|| "DER 长度溢出".to_string())?;
    if end > buf.len() {
        return Err("DER 内容越界".into());
    }
    Ok((tag, &buf[start..end], end))
}

fn der_int_value(mut bytes: &[u8]) -> u64 {
    // 跳过可能的符号位前导 0
    if bytes.len() > 8 {
        bytes = &bytes[bytes.len() - 8..];
    }
    let mut v = 0u64;
    for b in bytes {
        v = (v << 8) | *b as u64;
    }
    v
}

#[derive(Debug)]
struct RdpCleanRequest {
    #[allow(dead_code)]
    version: u64,
    destination: String,
    x224_request: Vec<u8>,
}

fn parse_rdcleanpath_request(data: &[u8]) -> Result<RdpCleanRequest, String> {
    let (tag, content, _) = der_read_tlv(data, 0)?;
    if tag != 0x30 {
        return Err(format!("RDCleanPath 请求不是 SEQUENCE（tag=0x{tag:02x}）"));
    }
    let mut version = 0u64;
    let mut destination = String::new();
    let mut x224_request: Vec<u8> = Vec::new();
    let mut off = 0usize;
    while off < content.len() {
        let (ctag, cval, next) = der_read_tlv(content, off)?;
        off = next;
        match ctag & 0x1f {
            0 => {
                let (t, v, _) = der_read_tlv(cval, 0)?;
                if t == 0x02 {
                    version = der_int_value(v);
                }
            }
            2 => {
                let (t, v, _) = der_read_tlv(cval, 0)?;
                if t == 0x0c {
                    destination = String::from_utf8_lossy(v).to_string();
                }
            }
            6 => {
                let (t, v, _) = der_read_tlv(cval, 0)?;
                if t == 0x04 {
                    x224_request = v.to_vec();
                }
            }
            _ => {}
        }
    }
    if version != RDCLEANPATH_VERSION {
        return Err(format!(
            "RDCleanPath 版本不支持：{version}（需要 {RDCLEANPATH_VERSION}）"
        ));
    }
    if x224_request.is_empty() {
        return Err("RDCleanPath 请求缺少 X.224 Connection Request".into());
    }
    Ok(RdpCleanRequest {
        version,
        destination,
        x224_request,
    })
}

fn der_length(len: usize, out: &mut Vec<u8>) {
    if len < 0x80 {
        out.push(len as u8);
        return;
    }
    let mut bytes = [0u8; 4];
    let mut n = len;
    let mut count = 0usize;
    while n > 0 {
        count += 1;
        bytes[4 - count] = (n & 0xff) as u8;
        n >>= 8;
    }
    out.push(0x80 | count as u8);
    out.extend_from_slice(&bytes[4 - count..]);
}

fn der_tlv(tag: u8, content: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(content.len() + 6);
    out.push(tag);
    der_length(content.len(), &mut out);
    out.extend_from_slice(content);
    out
}

fn der_uint(value: u64) -> Vec<u8> {
    if value == 0 {
        return der_tlv(0x02, &[0]);
    }
    let mut bytes = Vec::new();
    let mut v = value;
    while v > 0 {
        bytes.insert(0, (v & 0xff) as u8);
        v >>= 8;
    }
    if bytes[0] & 0x80 != 0 {
        bytes.insert(0, 0);
    }
    der_tlv(0x02, &bytes)
}

fn der_utf8(s: &str) -> Vec<u8> {
    der_tlv(0x0c, s.as_bytes())
}

fn der_octet(b: &[u8]) -> Vec<u8> {
    der_tlv(0x04, b)
}

fn der_ctx(n: u8, content: &[u8]) -> Vec<u8> {
    der_tlv(0xa0 | n, content)
}

fn build_rdcleanpath_response(x224_response: &[u8], cert_chain: &[Vec<u8>], server_addr: &str) -> Vec<u8> {
    let mut certs = Vec::new();
    for cert in cert_chain {
        certs.extend_from_slice(&der_octet(cert));
    }
    let cert_seq = der_tlv(0x30, &certs);
    let mut body = Vec::new();
    body.extend_from_slice(&der_ctx(0, &der_uint(RDCLEANPATH_VERSION)));
    body.extend_from_slice(&der_ctx(6, &der_octet(x224_response)));
    body.extend_from_slice(&der_ctx(7, &cert_seq));
    body.extend_from_slice(&der_ctx(9, &der_utf8(server_addr)));
    der_tlv(0x30, &body)
}

fn build_rdcleanpath_error(error_code: u64, http_status: u64) -> Vec<u8> {
    let mut err = Vec::new();
    err.extend_from_slice(&der_ctx(0, &der_uint(error_code)));
    err.extend_from_slice(&der_ctx(1, &der_uint(http_status)));
    let err_seq = der_tlv(0x30, &err);
    let mut body = Vec::new();
    body.extend_from_slice(&der_ctx(0, &der_uint(RDCLEANPATH_VERSION)));
    body.extend_from_slice(&der_ctx(1, &err_seq));
    der_tlv(0x30, &body)
}

// ------------------------------------------------------------------ TLS / 中继

#[derive(Debug, Default)]
struct CapturingVerifier {
    certs: Mutex<Vec<Vec<u8>>>,
}

impl ServerCertVerifier for CapturingVerifier {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp_response: &[u8],
        _now: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        let mut chain = Vec::with_capacity(1 + intermediates.len());
        chain.push(end_entity.as_ref().to_vec());
        for cert in intermediates {
            chain.push(cert.as_ref().to_vec());
        }
        *self.certs.lock().unwrap_or_else(|e| e.into_inner()) = chain;
        Ok(ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        _message: &[u8],
        _cert: &CertificateDer<'_>,
        _dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        Ok(HandshakeSignatureValid::assertion())
    }

    fn verify_tls13_signature(
        &self,
        _message: &[u8],
        _cert: &CertificateDer<'_>,
        _dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        Ok(HandshakeSignatureValid::assertion())
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        rustls::crypto::ring::default_provider()
            .signature_verification_algorithms
            .supported_schemes()
    }
}

struct RdpTlsConn {
    stream: rustls::StreamOwned<rustls::ClientConnection, TcpStream>,
    x224_response: Vec<u8>,
    certs: Vec<Vec<u8>>,
    server_addr: String,
}

fn read_tpkt(stream: &mut TcpStream, what: &str) -> Result<Vec<u8>, String> {
    let mut head = [0u8; 4];
    stream
        .read_exact(&mut head)
        .map_err(|e| format!("读取目标 {what} 失败：{e}"))?;
    if head[0] != 0x03 || head[1] != 0x00 {
        return Err(format!("目标返回的 {what} 不是 TPKT 报文"));
    }
    let total = u16::from_be_bytes([head[2], head[3]]) as usize;
    if !(11..=4096).contains(&total) {
        return Err(format!("目标返回的 {what} 长度异常（{total} 字节）"));
    }
    let mut out = Vec::with_capacity(total);
    out.extend_from_slice(&head);
    let mut rest = vec![0u8; total - 4];
    stream
        .read_exact(&mut rest)
        .map_err(|e| format!("读取目标 {what} 内容失败：{e}"))?;
    out.extend_from_slice(&rest);
    Ok(out)
}

/// 建立到 RDP 目标（含 SSH 代理隧道）的 TCP + X.224 + TLS 连接，并抓取服务器证书链。
fn open_rdp_tls(secret: &OpsHostSecret, x224_request: &[u8]) -> Result<RdpTlsConn, String> {
    let ep = resolve_endpoint(secret).map_err(|e| e.message)?;
    let addr = (ep.host.as_str(), ep.port)
        .to_socket_addrs()
        .map_err(|e| format!("无法解析目标地址 {}:{}：{e}", ep.host, ep.port))?
        .next()
        .ok_or_else(|| format!("无法解析目标地址 {}:{}", ep.host, ep.port))?;
    let mut tcp = TcpStream::connect_timeout(&addr, Duration::from_secs(8))
        .map_err(|e| format!("连接 {}:{} 失败：{e}", ep.host, ep.port))?;
    let _ = tcp.set_nodelay(true);
    let _ = tcp.set_write_timeout(Some(Duration::from_secs(6)));
    let _ = tcp.set_read_timeout(Some(Duration::from_secs(10)));

    tcp.write_all(x224_request)
        .map_err(|e| format!("发送 X.224 连接请求失败：{e}"))?;
    tcp.flush().map_err(|e| format!("发送 X.224 连接请求失败：{e}"))?;
    let x224_response = read_tpkt(&mut tcp, "X.224 应答")?;

    let verifier = Arc::new(CapturingVerifier::default());
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let config = rustls::ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(|e| format!("TLS 配置失败：{e}"))?
        .dangerous()
        .with_custom_certificate_verifier(verifier.clone())
        .with_no_client_auth();

    let server_name = ServerName::try_from(ep.host.clone())
        .map_err(|e| format!("目标主机名无效：{e}"))?;
    let conn = rustls::ClientConnection::new(Arc::new(config), server_name)
        .map_err(|e| format!("初始化 TLS 失败：{e}"))?;
    let mut stream = rustls::StreamOwned::new(conn, tcp);
    while stream.conn.is_handshaking() {
        stream
            .conn
            .complete_io(&mut stream.sock)
            .map_err(|e| format!("与目标机 TLS 握手失败：{e}"))?;
    }
    let certs = verifier
        .certs
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    if certs.is_empty() {
        return Err("TLS 握手完成但未取得目标证书".into());
    }
    // 中继阶段用短读超时轮询「WebSocket 是否有新输入」，避免卡在 read 上收不到键盘鼠标事件
    let _ = stream.sock.set_read_timeout(Some(Duration::from_millis(8)));
    Ok(RdpTlsConn {
        stream,
        x224_response,
        certs,
        server_addr: format!("{}:{}", secret.host.trim(), secret.port),
    })
}

fn relay_tls(
    mut conn: RdpTlsConn,
    mut in_rx: mpsc::UnboundedReceiver<Vec<u8>>,
    out_tx: mpsc::UnboundedSender<Vec<u8>>,
) {
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        let mut closed = false;
        loop {
            match in_rx.try_recv() {
                Ok(data) => {
                    if let Err(e) = conn.stream.write_all(&data).and_then(|_| conn.stream.flush()) {
                        tracing::debug!("rdp relay write: {e}");
                        return;
                    }
                }
                Err(mpsc::error::TryRecvError::Empty) => break,
                Err(mpsc::error::TryRecvError::Disconnected) => {
                    closed = true;
                    break;
                }
            }
        }
        if closed {
            break;
        }
        match conn.stream.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => {
                if out_tx.send(buf[..n].to_vec()).is_err() {
                    break;
                }
            }
            Err(e)
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::WouldBlock
                        | std::io::ErrorKind::TimedOut
                        | std::io::ErrorKind::Interrupted
                ) => {}
            Err(e) => {
                tracing::debug!("rdp relay read: {e}");
                break;
            }
        }
    }
}

async fn reject_ws(mut socket: WebSocket, message: &str) -> Result<(), String> {
    let err = build_rdcleanpath_error(1, 502);
    let _ = socket.send(Message::Binary(err.into())).await;
    let _ = socket.send(Message::Close(None)).await;
    Err(message.to_string())
}

async fn serve_rdp_ws(socket: WebSocket, engine: Arc<DevXEngine>, id: String) -> Result<(), String> {
    let mut socket = socket;
    let request_bytes = loop {
        match socket.recv().await {
            Some(Ok(Message::Binary(data))) => break data.to_vec(),
            Some(Ok(Message::Text(text))) => break text.as_bytes().to_vec(),
            Some(Ok(Message::Ping(_) | Message::Pong(_))) => continue,
            Some(Ok(Message::Close(_))) | None => return Ok(()),
            Some(Err(e)) => return Err(format!("WebSocket 读取失败：{e}")),
        }
    };
    let request = match parse_rdcleanpath_request(&request_bytes) {
        Ok(req) => req,
        Err(e) => return reject_ws(socket, &e).await,
    };
    let _ = request.destination;

    let secret = blocking({
        let engine = Arc::clone(&engine);
        let id = id.clone();
        move || host_secret(&engine, &id)
    })
    .await
    .map_err(|e| format!("读取主机信息失败：{e:?}"))?;
    if !is_rdp_host(&secret) {
        return reject_ws(socket, "该主机不是 RDP 桌面连接").await;
    }

    let x224_request = request.x224_request;
    let secret_for_connect = secret.clone();
    let connect_result = tokio::task::spawn_blocking(move || {
        open_rdp_tls(&secret_for_connect, &x224_request)
    })
    .await
    .map_err(|e| format!("连接任务异常：{e}"))?;

    let conn = match connect_result {
        Ok(c) => c,
        Err(e) => return reject_ws(socket, &e).await,
    };

    let response = build_rdcleanpath_response(&conn.x224_response, &conn.certs, &conn.server_addr);
    socket
        .send(Message::Binary(response.into()))
        .await
        .map_err(|e| format!("发送 RDCleanPath 应答失败：{e}"))?;

    let _ = engine.store().ops_audit_add(
        "host.rdp.web",
        &secret.name,
        &format!(
            "应用内 Web RDP {}@{}:{}",
            secret.username, secret.host, secret.port
        ),
        true,
    );

    let (mut ws_tx, mut ws_rx) = socket.split();
    let (in_tx, in_rx) = mpsc::unbounded_channel::<Vec<u8>>();
    let (out_tx, mut out_rx) = mpsc::unbounded_channel::<Vec<u8>>();
    let relay = tokio::task::spawn_blocking(move || relay_tls(conn, in_rx, out_tx));
    let writer = tokio::spawn(async move {
        while let Some(chunk) = out_rx.recv().await {
            if ws_tx.send(Message::Binary(chunk.into())).await.is_err() {
                break;
            }
        }
    });

    while let Some(frame) = ws_rx.next().await {
        match frame {
            Ok(Message::Binary(data)) => {
                if in_tx.send(data.to_vec()).is_err() {
                    break;
                }
            }
            Ok(Message::Text(text)) => {
                if in_tx.send(text.as_bytes().to_vec()).is_err() {
                    break;
                }
            }
            Ok(Message::Close(_)) | Err(_) => break,
            _ => {}
        }
    }
    drop(in_tx);
    let _ = relay.await;
    writer.abort();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn der_uint_roundtrip_and_high_bit_padding() {
        let v = der_uint(3390);
        assert_eq!(v[0], 0x02);
        let (tag, content, _) = der_read_tlv(&v, 0).unwrap();
        assert_eq!(tag, 0x02);
        assert_eq!(der_int_value(content), 3390);
        let big = der_uint(0x80);
        let (_, content, _) = der_read_tlv(&big, 0).unwrap();
        assert_eq!(content, &[0x00, 0x80]);
    }

    #[test]
    fn parse_rdcleanpath_request_extracts_x224_and_destination() {
        let x224 = [0x03u8, 0x00, 0x00, 0x13];
        let mut body = Vec::new();
        body.extend_from_slice(&der_ctx(0, &der_uint(RDCLEANPATH_VERSION)));
        body.extend_from_slice(&der_ctx(2, &der_utf8("10.0.0.8:3389")));
        body.extend_from_slice(&der_ctx(6, &der_octet(&x224)));
        let pdu = der_tlv(0x30, &body);
        let req = parse_rdcleanpath_request(&pdu).unwrap();
        assert_eq!(req.destination, "10.0.0.8:3389");
        assert_eq!(req.x224_request, x224);
        assert!(parse_rdcleanpath_request(&[0x31, 0x00]).is_err());
    }

    #[test]
    fn response_contains_certs_and_x224() {
        let cert = vec![1u8, 2, 3];
        let resp = build_rdcleanpath_response(&[3, 0, 0, 0x0b], &[cert.clone()], "10.0.0.8:3389");
        let (tag, content, _) = der_read_tlv(&resp, 0).unwrap();
        assert_eq!(tag, 0x30);
        let mut off = 0;
        let mut tags = Vec::new();
        while off < content.len() {
            let (t, _, next) = der_read_tlv(content, off).unwrap();
            tags.push(t);
            off = next;
        }
        assert_eq!(tags, vec![0xa0, 0xa6, 0xa7, 0xa9]);
        // 证书链 [7] -> SEQUENCE -> OCTET STRING
        let (_, v7, _) = der_read_tlv(content, 0).unwrap();
        let _ = v7;
    }
}
