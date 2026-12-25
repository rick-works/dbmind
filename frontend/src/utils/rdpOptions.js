/**
 * RDP 设置的单一真源（HostDialog 编辑弹窗与 HostDetail 详情面板共用）。
 *
 * 字段必须与 `crates/devx-core/src/ops_rdp.rs::RdpOptions` 的 serde camelCase 名称
 * 保持一致；后端 `build_rdp_content` 会把每个字段写成 `.rdp` 的对应键。
 * 新增字段只能加在末尾并给默认值，旧主机的 `rdpOptions` 里没有的键走这里的默认值。
 */
export const defaultRdpOptions = () => ({
  fullScreen: true,
  width: 1440,
  height: 900,
  multiMon: false,
  redirectClipboard: true,
  redirectDrives: true,
  redirectPrinters: false,
  redirectAudio: true,
  adminSession: false,
  nla: true,
  smartSizing: false,
  dynamicResolution: false,
  redirectMic: false,
  redirectSmartcards: false,
  redirectComports: false,
  keyboardHook: false,
  restrictedAdmin: false,
  remoteCredGuard: false,
  experience: 'balanced'
})

export const RDP_EXPERIENCES = ['quality', 'balanced', 'speed']
