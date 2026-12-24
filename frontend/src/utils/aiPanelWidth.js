// AI 助手侧栏宽度偏好：服务器工作区（platform）与数据库工作区（data）共用。
// 之前两边各存各的 key（dbmind-ops-ai-width / dbmind-panel-width），
// 只要拖过任意一边，另一边的宽度就会分叉；现在统一读写 dbmind-ai-panel-width，
// 并用同一个响应式 ref 让两侧切换工作区时立即同步。
import { ref } from 'vue'
import { readBackendSetting, writeBackendSettingNow } from './backendPrefs'

export const AI_PANEL_MIN_W = 300
export const AI_PANEL_MAX_W = 800
export const AI_PANEL_DEFAULT_W = 420
export const AI_PANEL_WIDTH_KEY = 'dbmind-ai-panel-width'
const LEGACY_KEYS = ['dbmind-ops-ai-width', 'dbmind-panel-width']

export function clampAiPanelWidth(w) {
  const n = Number(w)
  if (!Number.isFinite(n)) return AI_PANEL_DEFAULT_W
  return Math.min(AI_PANEL_MAX_W, Math.max(AI_PANEL_MIN_W, Math.round(n)))
}

function readInitialAiPanelWidth() {
  let raw = NaN
  try {
    raw = parseInt(localStorage.getItem(AI_PANEL_WIDTH_KEY) || '', 10)
    if (!Number.isFinite(raw)) {
      for (const key of LEGACY_KEYS) {
        const v = parseInt(localStorage.getItem(key) || '', 10)
        if (Number.isFinite(v)) { raw = v; break }
      }
      if (Number.isFinite(raw) && raw !== 392) {
        localStorage.setItem(AI_PANEL_WIDTH_KEY, String(clampAiPanelWidth(raw)))
      }
    }
  } catch { /* localStorage 不可用时退回默认宽度 */ }
  // 老默认值 392 没有经过拖拽，一并升级到新默认宽度
  if (!Number.isFinite(raw) || raw === 392) return AI_PANEL_DEFAULT_W
  return clampAiPanelWidth(raw)
}

export const aiPanelWidth = ref(readInitialAiPanelWidth())

// 后端为准（app_settings `ui.aiPanelWidth`）：localStorage 只作同步缓存，换端口不丢
const AI_PANEL_WIDTH_BACKEND_KEY = 'ui.aiPanelWidth'
let aiPanelWidthTouched = false
readBackendSetting(AI_PANEL_WIDTH_BACKEND_KEY).then((v) => {
  if (aiPanelWidthTouched || !v) return
  const n = parseInt(v, 10)
  if (Number.isFinite(n)) {
    aiPanelWidth.value = clampAiPanelWidth(n)
    try { localStorage.setItem(AI_PANEL_WIDTH_KEY, String(aiPanelWidth.value)) } catch { /* ignore */ }
  }
}).catch(() => { /* 后端不可达：沿用本地 */ })

/** 仅更新当前内存中的共享宽度（拖拽过程中逐帧调用，不写盘） */
export function setAiPanelWidth(w) {
  aiPanelWidth.value = clampAiPanelWidth(w)
  return aiPanelWidth.value
}

/** 拖拽结束落盘：两侧下次启动读取同一份宽度 */
export function saveAiPanelWidth(w) {
  const val = setAiPanelWidth(w)
  aiPanelWidthTouched = true
  try { localStorage.setItem(AI_PANEL_WIDTH_KEY, String(val)) } catch { /* ignore */ }
  writeBackendSettingNow(AI_PANEL_WIDTH_BACKEND_KEY, String(val))
  return val
}
