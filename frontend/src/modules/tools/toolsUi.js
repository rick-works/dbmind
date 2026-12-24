import { ElMessage } from 'element-plus'
import { tt } from './toolsText'

export async function copyText(text) {
  const value = String(text ?? '')
  if (!value) return false
  try {
    await navigator.clipboard.writeText(value)
    ElMessage.success(tt('tools.copied'))
    return true
  } catch {
    try {
      const ta = document.createElement('textarea')
      ta.value = value
      ta.style.position = 'fixed'
      ta.style.opacity = '0'
      document.body.appendChild(ta)
      ta.select()
      const ok = document.execCommand('copy')
      ta.remove()
      if (ok) { ElMessage.success(tt('tools.copied')); return true }
    } catch { /* 忽略 */ }
    ElMessage.error(tt('tools.copyFail'))
    return false
  }
}

export const errText = (e) => {
  const msg = String(e?.message || e || '')
  if (msg.includes('URI malformed')) return 'URL 编码内容包含非法转义序列'
  if (msg.includes('Invalid URI')) return 'URL 编码内容包含非法转义序列'
  return msg
}
