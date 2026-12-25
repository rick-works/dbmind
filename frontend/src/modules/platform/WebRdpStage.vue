<template>
  <div ref="stageEl" class="rdp-stage">
    <div class="rdp-stage-bar">
      <div class="rdp-stage-actions">
        <el-button size="small" :disabled="status !== 'connected'" @click="toggleFullscreen">
          <el-icon><FullScreen /></el-icon>{{ fullscreen ? $t('plat.ops.rdp.webExitFullscreen') : $t('plat.ops.rdp.webFullscreen') }}
        </el-button>
        <el-button size="small" :disabled="status === 'connecting'" @click="reconnect">
          <el-icon><Refresh /></el-icon>{{ $t('plat.ops.rdp.webReconnect') }}
        </el-button>
        <el-button size="small" type="danger" plain @click="closeStage">
          <el-icon><SwitchButton /></el-icon>{{ $t('plat.ops.rdp.webDisconnect') }}
        </el-button>
      </div>
    </div>

    <div ref="viewportEl" class="rdp-stage-viewport">
      <canvas
        ref="canvasEl"
        class="rdp-canvas"
        tabindex="0"
        @contextmenu.prevent
      ></canvas>

      <div v-if="status !== 'connected'" class="rdp-stage-overlay">
        <div v-if="status === 'connecting' || status === 'preparing'" class="rdp-stage-state">
          <el-icon class="spin"><Loading /></el-icon>
          <p>{{ status === 'preparing' ? $t('plat.ops.rdp.webPreparing') : $t('plat.ops.rdp.webConnecting') }}</p>
        </div>
        <div v-else class="rdp-stage-state is-err">
          <el-icon><WarningFilled /></el-icon>
          <p class="rdp-stage-err-title">
            {{ status === 'ended' ? $t('plat.ops.rdp.webEndedTitle') : $t('plat.ops.rdp.webFailTitle') }}
          </p>
          <pre v-if="errorText" class="rdp-stage-err">{{ errorText }}</pre>
          <div class="rdp-stage-state-btns">
            <el-button type="primary" size="small" :loading="status === 'connecting'" @click="reconnect">
              {{ errorText ? $t('plat.ops.rdp.webRetry') : $t('plat.ops.rdp.webReconnect') }}
            </el-button>
            <el-button size="small" @click="closeStage">{{ $t('plat.common.close') }}</el-button>
          </div>
        </div>
      </div>
    </div>
  </div>
</template>

<script setup>
import { onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { ElMessage } from 'element-plus'
import { FullScreen, Loading, Refresh, SwitchButton, WarningFilled } from '@element-plus/icons-vue'
// 包 exports 只声明了 "."，子路径 wasm 会被拦；用相对路径直接指向 node_modules 里的 wasm，
// 由 Vite 作为静态资源产出（`?url` 返回最终 URL，init(wasmUrl) 再拉取编译）。
import wasmUrl from '../../../node_modules/ironrdp-wasm/pkg/rdp_client_bg.wasm?url'
import { getOpsRdpWebInfo } from '../../api/ops'
import { errMsg } from '../../utils/errMsg'
import { t } from '../../utils/i18n'

const props = defineProps({
  host: { type: Object, required: true }
})
const emit = defineEmits(['close', 'status'])

// PS/2 Set 1 扫描码：IronRDP 的 DeviceEvent 只认扫描码（与 mstsc 一致，不受本机键盘布局影响）
const SCANCODE_MAP = {
  Escape: 0x01, Digit1: 0x02, Digit2: 0x03, Digit3: 0x04, Digit4: 0x05, Digit5: 0x06, Digit6: 0x07,
  Digit7: 0x08, Digit8: 0x09, Digit9: 0x0a, Digit0: 0x0b, Minus: 0x0c, Equal: 0x0d, Backspace: 0x0e,
  Tab: 0x0f, KeyQ: 0x10, KeyW: 0x11, KeyE: 0x12, KeyR: 0x13, KeyT: 0x14, KeyY: 0x15, KeyU: 0x16,
  KeyI: 0x17, KeyO: 0x18, KeyP: 0x19, BracketLeft: 0x1a, BracketRight: 0x1b, Enter: 0x1c,
  ControlLeft: 0x1d, KeyA: 0x1e, KeyS: 0x1f, KeyD: 0x20, KeyF: 0x21, KeyG: 0x22, KeyH: 0x23,
  KeyJ: 0x24, KeyK: 0x25, KeyL: 0x26, Semicolon: 0x27, Quote: 0x28, Backquote: 0x29,
  ShiftLeft: 0x2a, Backslash: 0x2b, KeyZ: 0x2c, KeyX: 0x2d, KeyC: 0x2e, KeyV: 0x2f, KeyB: 0x30,
  KeyN: 0x31, KeyM: 0x32, Comma: 0x33, Period: 0x34, Slash: 0x35, ShiftRight: 0x36,
  NumpadMultiply: 0x37, AltLeft: 0x38, Space: 0x39, CapsLock: 0x3a, F1: 0x3b, F2: 0x3c, F3: 0x3d,
  F4: 0x3e, F5: 0x3f, F6: 0x40, F7: 0x41, F8: 0x42, F9: 0x43, F10: 0x44, NumLock: 0x45,
  ScrollLock: 0x46, Numpad7: 0x47, Numpad8: 0x48, Numpad9: 0x49, NumpadSubtract: 0x4a,
  Numpad4: 0x4b, Numpad5: 0x4c, Numpad6: 0x4d, NumpadAdd: 0x4e, Numpad1: 0x4f, Numpad2: 0x50,
  Numpad3: 0x51, Numpad0: 0x52, NumpadDecimal: 0x53, F11: 0x57, F12: 0x58, NumpadEnter: 0xe01c,
  ControlRight: 0xe01d, NumpadDivide: 0xe035, PrintScreen: 0xe037, AltRight: 0xe038,
  Home: 0xe047, ArrowUp: 0xe048, PageUp: 0xe049, ArrowLeft: 0xe04b, ArrowRight: 0xe04d,
  End: 0xe04f, ArrowDown: 0xe050, PageDown: 0xe051, Insert: 0xe052, Delete: 0xe053,
  MetaLeft: 0xe05b, MetaRight: 0xe05c, ContextMenu: 0xe05d, Pause: 0xe11d45
}

const status = ref('preparing') // preparing | connecting | connected | ended | error
const errorText = ref('')
const fullscreen = ref(false)
const stageEl = ref(null)
const viewportEl = ref(null)
const canvasEl = ref(null)

let ironrdp = null
let session = null
let disposed = false
let connectAttempt = 0
let resizeObserver = null
let inputCleanups = []

// 连接状态变化上报给 HostDetail：connected 时顶部主机标签页亮绿点
watch(status, (s) => emit('status', s))

const loadIronRdp = async () => {
  if (ironrdp) return ironrdp
  const mod = await import('ironrdp-wasm')
  await mod.default(wasmUrl)
  ironrdp = mod
  return mod
}

const describeError = (e) => {
  if (!e) return t('plat.ops.rdp.webErrUnknown')
  try {
    if (typeof e.kind === 'function') {
      const k = e.kind()
      const kindKeys = {
        0: 'plat.ops.rdp.webErrGeneral',
        1: 'plat.ops.rdp.webErrWrongPassword',
        2: 'plat.ops.rdp.webErrLogon',
        3: 'plat.ops.rdp.webErrAccessDenied',
        4: 'plat.ops.rdp.webErrProxy',
        5: 'plat.ops.rdp.webErrProxyConnect',
        6: 'plat.ops.rdp.webErrNegotiation'
      }
      const kind = t(kindKeys[k] || 'plat.ops.rdp.webErrGeneral')
      const extra = []
      const details = typeof e.rdcleanpathDetails === 'function' ? e.rdcleanpathDetails() : null
      if (details) {
        if (details.errorCode != null) extra.push('errorCode=' + details.errorCode)
        if (details.httpStatusCode != null) extra.push('httpStatus=' + details.httpStatusCode)
        if (details.wsaErrorCode != null) extra.push('wsaError=' + details.wsaErrorCode)
      }
      let bt = ''
      if (typeof e.backtrace === 'function') {
        bt = String(e.backtrace() || '').trim().split('\n').map((s) => s.trim()).filter(Boolean).slice(0, 5).join('\n')
        if (bt.length > 900) bt = bt.slice(0, 900) + '…'
      }
      return `${kind}${extra.length ? '（' + extra.join(', ') + '）' : ''}${bt ? '\n' + bt : ''}`
    }
    if (e instanceof Error && e.message) return e.message
    if (typeof e === 'string') return e
    if (typeof e === 'object') {
      try { return JSON.stringify(e) } catch { return String(e) }
    }
  } catch { /* 退回通用文案 */ }
  return errMsg(e) || t('plat.ops.rdp.webErrUnknown')
}

const fitCanvas = () => {
  const vp = viewportEl.value
  const cv = canvasEl.value
  if (!vp || !cv) return
  const dw = cv.width || 1280
  const dh = cv.height || 720
  const availW = vp.clientWidth - 16
  const availH = vp.clientHeight - 16
  if (availW <= 0 || availH <= 0) return
  const scale = Math.min(availW / dw, availH / dh)
  cv.style.width = Math.max(1, Math.floor(dw * scale)) + 'px'
  cv.style.height = Math.max(1, Math.floor(dh * scale)) + 'px'
}

const cleanupInputs = () => {
  for (const fn of inputCleanups) {
    try { fn() } catch { /* ignore */ }
  }
  inputCleanups = []
}

const cleanupSession = () => {
  cleanupInputs()
  const s = session
  session = null
  if (s) {
    try { s.releaseAllInputs() } catch { /* ignore */ }
    try { s.shutdown() } catch { /* ignore */ }
  }
  if (canvasEl.value) canvasEl.value.style.cursor = 'default'
}

const sendEvent = (mod, makeEvent) => {
  if (!session) return
  try {
    const tx = new mod.InputTransaction()
    tx.addEvent(makeEvent())
    session.applyInputs(tx)
  } catch { /* 会话刚断开时忽略输入错误 */ }
}

const bindInputs = (mod, s) => {
  const canvas = canvasEl.value
  if (!canvas) return
  const onKeyDown = (e) => {
    const scancode = SCANCODE_MAP[e.code]
    if (scancode === undefined) return
    e.preventDefault()
    e.stopPropagation()
    sendEvent(mod, () => mod.DeviceEvent.keyPressed(scancode))
  }
  const onKeyUp = (e) => {
    const scancode = SCANCODE_MAP[e.code]
    if (scancode === undefined) return
    e.preventDefault()
    e.stopPropagation()
    sendEvent(mod, () => mod.DeviceEvent.keyReleased(scancode))
  }
  const toRemote = (e) => {
    const rect = canvas.getBoundingClientRect()
    if (!rect.width || !rect.height) return null
    const x = Math.round(((e.clientX - rect.left) * (canvas.width || 1)) / rect.width)
    const y = Math.round(((e.clientY - rect.top) * (canvas.height || 1)) / rect.height)
    return { x, y }
  }
  const onMouseMove = (e) => {
    const p = toRemote(e)
    if (!p) return
    sendEvent(mod, () => mod.DeviceEvent.mouseMove(p.x, p.y))
  }
  const onMouseDown = (e) => {
    e.preventDefault()
    canvas.focus()
    sendEvent(mod, () => mod.DeviceEvent.mouseButtonPressed(e.button))
  }
  const onMouseUp = (e) => {
    e.preventDefault()
    sendEvent(mod, () => mod.DeviceEvent.mouseButtonReleased(e.button))
  }
  const onWheel = (e) => {
    e.preventDefault()
    if (e.deltaY !== 0) {
      const amount = e.deltaY > 0 ? -1 : 1
      sendEvent(mod, () => mod.DeviceEvent.wheelRotations(true, amount, 1))
    }
    if (e.deltaX !== 0) {
      const amount = e.deltaX > 0 ? -1 : 1
      sendEvent(mod, () => mod.DeviceEvent.wheelRotations(false, amount, 1))
    }
  }
  const onBlur = () => {
    try { s.releaseAllInputs() } catch { /* ignore */ }
  }
  canvas.addEventListener('keydown', onKeyDown)
  canvas.addEventListener('keyup', onKeyUp)
  canvas.addEventListener('mousemove', onMouseMove)
  canvas.addEventListener('mousedown', onMouseDown)
  canvas.addEventListener('mouseup', onMouseUp)
  canvas.addEventListener('wheel', onWheel, { passive: false })
  canvas.addEventListener('blur', onBlur)
  window.addEventListener('mouseup', onMouseUp)
  inputCleanups.push(() => {
    canvas.removeEventListener('keydown', onKeyDown)
    canvas.removeEventListener('keyup', onKeyUp)
    canvas.removeEventListener('mousemove', onMouseMove)
    canvas.removeEventListener('mousedown', onMouseDown)
    canvas.removeEventListener('mouseup', onMouseUp)
    canvas.removeEventListener('wheel', onWheel)
    canvas.removeEventListener('blur', onBlur)
    window.removeEventListener('mouseup', onMouseUp)
  })
  canvas.focus()
}

const connect = async () => {
  const attempt = ++connectAttempt
  cleanupSession()
  errorText.value = ''
  status.value = 'preparing'
  try {
    const info = await getOpsRdpWebInfo(props.host.id)
    if (disposed || attempt !== connectAttempt) return
    status.value = 'connecting'
    const mod = await loadIronRdp()
    if (disposed || attempt !== connectAttempt) return
    const canvas = canvasEl.value
    const width = Math.max(640, Math.min(7680, Number(info.width) || 1440))
    const height = Math.max(480, Math.min(4320, Number(info.height) || 900))
    canvas.width = width
    canvas.height = height

    const builder = new mod.SessionBuilder()
    builder.username(info.username || '')
    if (info.domain) builder.serverDomain(String(info.domain))
    builder.password(info.password || '')
    builder.destination(String(info.destination || `${props.host.host}:${props.host.port}`))
    const wsProto = location.protocol === 'https:' ? 'wss:' : 'ws:'
    builder.proxyAddress(`${wsProto}//${location.host}/api/ops/hosts/${encodeURIComponent(props.host.id)}/rdp/ws`)
    builder.authToken('devx')
    builder.desktopSize(new mod.DesktopSize(width, height))
    builder.renderCanvas(canvas)
    builder.extension(new mod.Extension('enable_credssp', true))
    builder.setCursorStyleCallbackContext(canvas)
    builder.setCursorStyleCallback(function (kind, data, hx, hy) {
      try {
        if (kind === 'url' && data) {
          canvas.style.cursor = `url(${data}) ${Number(hx) || 0} ${Number(hy) || 0}, default`
        } else if (kind === 'none') {
          canvas.style.cursor = 'none'
        } else if (typeof kind === 'string' && kind && kind !== 'default') {
          canvas.style.cursor = kind
        } else {
          canvas.style.cursor = 'default'
        }
      } catch {
        canvas.style.cursor = 'default'
      }
    })

    // 剪贴板：远程内容变化时写信到本机剪贴板，远程请求粘贴时把本机文本传过去
    builder.remoteClipboardChangedCallback((clipboardData) => {
      try {
        if (!clipboardData || clipboardData.isEmpty()) return
        const items = clipboardData.items() || []
        for (const item of items) {
          const mime = String(item.mimeType() || '')
          if (!mime.startsWith('text/')) continue
          Promise.resolve(item.value()).then((raw) => {
            const text = typeof raw === 'string' ? raw : (raw && typeof raw.text === 'string' ? raw.text : '')
            if (text) navigator.clipboard?.writeText?.(text).catch(() => {})
          }).catch(() => {})
          break
        }
      } catch { /* 剪贴板同步失败不影响桌面 */ }
    })
    builder.forceClipboardUpdateCallback(async () => {
      try {
        const data = new mod.ClipboardData()
        try {
          const text = await navigator.clipboard.readText()
          if (text) data.addText('text/plain', text)
        } catch { /* 未授权读剪贴板时发送空内容 */ }
        if (session) await session.onClipboardPaste(data)
        else if (typeof data.free === 'function') data.free()
      } catch { /* ignore */ }
    })

    const s = await builder.connect()
    if (disposed || attempt !== connectAttempt) {
      try { s.shutdown() } catch { /* ignore */ }
      return
    }
    session = s
    status.value = 'connected'
    const ds = s.desktopSize?.()
    if (ds?.width > 0 && ds?.height > 0) {
      canvas.width = ds.width
      canvas.height = ds.height
    }
    fitCanvas()
    bindInputs(mod, s)
    requestAnimationFrame(fitCanvas)

    s.run().then((term) => {
      if (session !== s) return
      session = null
      cleanupInputs()
      status.value = 'ended'
      let reason = ''
      try { reason = term?.reason?.() || '' } catch { /* ignore */ }
      errorText.value = reason ? `${t('plat.ops.rdp.webEnded')}：${reason}` : ''
    }).catch((e) => {
      if (session !== s) return
      session = null
      cleanupInputs()
      status.value = 'error'
      errorText.value = describeError(e)
    })
  } catch (e) {
    if (disposed || attempt !== connectAttempt) return
    cleanupSession()
    status.value = 'error'
    errorText.value = describeError(e)
  }
}

const reconnect = () => {
  if (status.value === 'connecting') return
  connect()
}

const closeStage = () => {
  connectAttempt++
  cleanupSession()
  if (document.fullscreenElement) document.exitFullscreen?.().catch(() => {})
  emit('close')
}

const onFullscreenChange = () => {
  fullscreen.value = !!document.fullscreenElement && document.fullscreenElement === viewportEl.value
  requestAnimationFrame(fitCanvas)
}

const toggleFullscreen = async () => {
  const vp = viewportEl.value
  if (!vp) return
  try {
    if (document.fullscreenElement === vp) {
      await document.exitFullscreen()
    } else {
      await vp.requestFullscreen()
      ElMessage.destroy?.()
    }
  } catch {
    ElMessage.warning(t('plat.ops.rdp.webFullscreenFail'))
  }
}

onMounted(() => {
  document.addEventListener('fullscreenchange', onFullscreenChange)
  resizeObserver = new ResizeObserver(() => fitCanvas())
  if (viewportEl.value) resizeObserver.observe(viewportEl.value)
  if (canvasEl.value) {
    canvasEl.value.width = 1280
    canvasEl.value.height = 720
  }
  connect()
})

onBeforeUnmount(() => {
  disposed = true
  connectAttempt++
  document.removeEventListener('fullscreenchange', onFullscreenChange)
  if (document.fullscreenElement === viewportEl.value) document.exitFullscreen?.().catch(() => {})
  resizeObserver?.disconnect()
  resizeObserver = null
  cleanupSession()
})
</script>

<style scoped>
.rdp-stage {
  position: absolute; inset: 0; z-index: 20;
  display: flex; flex-direction: column; min-width: 0; min-height: 0;
  background: #0b0d12; color: var(--dc-text);
}
.rdp-stage-bar {
  display: flex; align-items: center; justify-content: flex-end; flex-wrap: wrap; gap: 6px;
  padding: 3px 10px; border-bottom: 1px solid var(--dc-border-soft);
  background: var(--dc-bg-card, #12151d); flex-shrink: 0;
}
.rdp-stage-actions { display: flex; align-items: center; flex-wrap: wrap; gap: 6px; }
.rdp-stage-actions :deep(.el-button) { height: 22px; padding: 0 8px; border-radius: 6px; font-size: 11.5px; }
.rdp-stage-viewport {
  position: relative; flex: 1; min-width: 0; min-height: 0;
  display: flex; align-items: center; justify-content: center;
  padding: 8px; background: #05070b; overflow: hidden;
}
.rdp-stage-viewport:fullscreen { padding: 0; background: #000; }
.rdp-canvas {
  display: block; outline: none; background: #000; cursor: default;
  box-shadow: 0 0 0 1px rgba(255, 255, 255, .06);
  image-rendering: auto;
}
.rdp-stage-overlay {
  position: absolute; inset: 0; display: flex; align-items: center; justify-content: center;
  padding: 24px; background: rgba(5, 7, 11, .78); backdrop-filter: blur(2px);
}
.rdp-stage-state {
  display: flex; flex-direction: column; align-items: center; gap: 10px;
  max-width: min(620px, 100%); text-align: center; color: var(--dc-text-mid); font-size: 13px;
}
.rdp-stage-state > .el-icon { font-size: 26px; color: var(--dc-primary); }
.rdp-stage-state.is-err > .el-icon { color: var(--dc-danger); }
.rdp-stage-state p { margin: 0; }
.rdp-stage-err-title { font-weight: 600; color: var(--dc-text-strong); font-size: 14px; }
.rdp-stage-err {
  max-width: 100%; max-height: 220px; margin: 0; padding: 10px 12px; overflow: auto;
  border: 1px solid rgba(255, 97, 97, .35); border-radius: 8px; background: rgba(255, 97, 97, .08);
  color: var(--dc-danger); font-size: 12px; line-height: 1.55; text-align: left;
  white-space: pre-wrap; word-break: break-word;
}
.rdp-stage-state-btns { display: flex; gap: 8px; margin-top: 2px; }
.spin { animation: rdp-spin 1s linear infinite; }
@keyframes rdp-spin { from { transform: rotate(0deg); } to { transform: rotate(360deg); } }
</style>
