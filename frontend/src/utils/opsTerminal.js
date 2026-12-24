/**
 * 服务器（运维工作区）偏好：终端外观/交互 + 远程文件编辑器与日志字号。
 *
 * 存放：localStorage 的 `dbmind_ops_terminal`，并按 settings.js 的 UI_BACKEND_KEYS 镜像到后端
 * app_settings（ui.opsTerminal），换浏览器 / 清缓存不丢。
 *
 * 终端本身在 HostDetail 里用 xterm.js 渲染：startPty 时按这里的值初始化，
 * 运行中改设置会通过 opsTerminalPrefs 响应式地热更新（字号/字体/行高/配色/光标/回滚行数）。
 */
import { ref } from 'vue'
import { persistUI } from './settings'

export const OPS_TERMINAL_LS = 'dbmind_ops_terminal'

export const opsTerminalDefaults = {
  fontFamily: '',            // '' = 内置系统等宽字体栈；也可填本机字体名
  fontSize: 13,              // 12..22 px
  lineHeight: 1.45,          // 1.0..2.0
  theme: 'dark',             // dark | light
  cursorStyle: 'block',      // block | underline | bar
  cursorBlink: true,
  scrollback: 5000,          // 500..50000 行
  showScrollbar: false,
  copyOnSelect: false,       // 鼠标选中文本即复制
  rightClickPaste: true,     // 右键直接粘贴
  trimOnCopy: true,          // 复制时去掉每行行尾空白
  confirmMultiLinePaste: true, // 多行粘贴前二次确认
  editorFontSize: 12.5,      // 远程文件编辑器字号（px）
  logFontSize: 12            // 主机日志查看器字号（px）
}

// 可选预设等宽字体（也可以在下拉里直接输入本机已安装的字体名）
export const OPS_TERMINAL_FONTS = ['Consolas', 'Cascadia Mono', 'Menlo', 'Monaco', 'JetBrains Mono', 'Fira Code']

const DEFAULT_FONT_STACK = 'ui-monospace, SFMono-Regular, Consolas, "Liberation Mono", Menlo, monospace'

const THEMES = {
  dark: {
    background: '#0e1117', foreground: '#d6deeb', cursor: '#4ade80', cursorAccent: '#0e1117',
    selectionBackground: '#264f78', black: '#1a1f2b', red: '#f87171', green: '#4ade80',
    yellow: '#fbbf24', blue: '#60a5fa', magenta: '#c084fc', cyan: '#22d3ee',
    white: '#d6deeb', brightBlack: '#6b7280', brightRed: '#fca5a5', brightGreen: '#86efac',
    brightYellow: '#fde047', brightBlue: '#93c5fd', brightMagenta: '#d8b4fe', brightCyan: '#67e8f9', brightWhite: '#fff'
  },
  light: {
    background: '#fbfcfe', foreground: '#1f2937', cursor: '#2563eb', cursorAccent: '#fbfcfe',
    selectionBackground: '#bfdbfe', black: '#1f2937', red: '#dc2626', green: '#15803d',
    yellow: '#b45309', blue: '#2563eb', magenta: '#9333ea', cyan: '#0e7490',
    white: '#e5e7eb', brightBlack: '#6b7280', brightRed: '#ef4444', brightGreen: '#16a34a',
    brightYellow: '#ca8a04', brightBlue: '#3b82f6', brightMagenta: '#a855f7', brightCyan: '#06b6d4', brightWhite: '#111827'
  }
}

export const opsTerminalTheme = (mode) => THEMES[mode === 'light' ? 'light' : 'dark']

export const opsTerminalFontStack = (family) => {
  const name = String(family || '').trim().replace(/\\/g, '\\\\').replace(/"/g, '\\"')
  if (!name) return DEFAULT_FONT_STACK
  return `"${name}", ${DEFAULT_FONT_STACK}`
}

const clampNum = (v, min, max, fallback, int = false) => {
  const n = Number(v)
  if (!Number.isFinite(n)) return fallback
  const clamped = Math.min(max, Math.max(min, n))
  return int ? Math.round(clamped) : Math.round(clamped * 100) / 100
}

export const normalizeOpsTerminal = (raw) => {
  const r = raw && typeof raw === 'object' ? raw : {}
  const d = opsTerminalDefaults
  const bool = (k) => (typeof r[k] === 'boolean' ? r[k] : d[k])
  return {
    fontFamily: typeof r.fontFamily === 'string' ? r.fontFamily.trim().slice(0, 80) : '',
    fontSize: clampNum(r.fontSize, 12, 22, d.fontSize, true),
    lineHeight: clampNum(r.lineHeight, 1, 2, d.lineHeight),
    theme: r.theme === 'light' ? 'light' : 'dark',
    cursorStyle: ['block', 'underline', 'bar'].includes(r.cursorStyle) ? r.cursorStyle : d.cursorStyle,
    cursorBlink: bool('cursorBlink'),
    scrollback: clampNum(r.scrollback, 500, 50000, d.scrollback, true),
    showScrollbar: bool('showScrollbar'),
    copyOnSelect: bool('copyOnSelect'),
    rightClickPaste: bool('rightClickPaste'),
    trimOnCopy: bool('trimOnCopy'),
    confirmMultiLinePaste: bool('confirmMultiLinePaste'),
    editorFontSize: clampNum(r.editorFontSize, 11, 18, d.editorFontSize),
    logFontSize: clampNum(r.logFontSize, 11, 18, d.logFontSize)
  }
}

const readStored = () => {
  try { return JSON.parse(localStorage.getItem(OPS_TERMINAL_LS) || '{}') || {} } catch { return {} }
}
export const getOpsTerminalSettings = () => normalizeOpsTerminal(readStored())

/** 写入 :root 的 CSS 变量：文件编辑器弹窗是 append-to-body，只能走全局变量 */
const applyRootVars = (p) => {
  if (typeof document === 'undefined') return
  const root = document.documentElement
  root.style.setProperty('--dc-ops-editor-fs', p.editorFontSize + 'px')
  root.style.setProperty('--dc-ops-log-fs', p.logFontSize + 'px')
}

export const opsTerminalPrefs = ref(getOpsTerminalSettings())
applyRootVars(opsTerminalPrefs.value)

export const saveOpsTerminalSettings = (next) => {
  const norm = normalizeOpsTerminal(next)
  opsTerminalPrefs.value = norm
  applyRootVars(norm)
  persistUI(OPS_TERMINAL_LS, JSON.stringify(norm))
  return norm
}

export const resetOpsTerminalSettings = () => saveOpsTerminalSettings({ ...opsTerminalDefaults })

const reloadFromStore = () => {
  opsTerminalPrefs.value = getOpsTerminalSettings()
  applyRootVars(opsTerminalPrefs.value)
}
if (typeof window !== 'undefined') window.addEventListener('dbmind-ui-hydrated', reloadFromStore)
