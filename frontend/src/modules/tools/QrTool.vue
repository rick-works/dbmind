<template>
  <div class="tool-panel">
    <div class="tool-toolbar">
      <div class="tool-tabs">
        <button type="button" class="tool-tab" :class="{ active: tab === 'generate' }" @click="switchTab('generate')">
          <el-icon><Picture /></el-icon><span>{{ tt('tools.qr.generate') }}</span>
        </button>
        <button type="button" class="tool-tab" :class="{ active: tab === 'decode' }" @click="switchTab('decode')">
          <el-icon><Search /></el-icon><span>{{ tt('tools.qr.decode') }}</span>
        </button>
      </div>
      <span class="tool-hint" style="flex: 1; min-width: 0">{{ tab === 'generate' ? tt('tools.qr.generateHint') : tt('tools.qr.decodeHint') }}</span>
      <div v-if="tab === 'generate'" class="tool-actions">
        <button type="button" class="tool-btn primary" :disabled="!hasQr" @click="downloadPng">
          <el-icon><Download /></el-icon><span>{{ tt('tools.qr.download') }}</span>
        </button>
      </div>
    </div>

    <div v-if="tab === 'generate'" class="tool-split">
      <section class="tool-pane">
        <div class="tool-pane-head">
          <span class="tool-pane-title">{{ tt('tools.qr.content') }}</span>
          <span class="tool-pane-meta">{{ tt('tools.charCount', { n: content.length }) }}</span>
        </div>
        <textarea
          v-model="content"
          class="tool-textarea"
          spellcheck="false"
          :placeholder="tt('tools.qr.contentPlaceholder')"
        ></textarea>
        <div class="qr-opts">
          <label class="tool-field" style="grid-column: 1 / -1">
            <span class="tool-field-label">{{ tt('tools.qr.ec') }}</span>
            <el-select v-model="ec" size="small">
              <el-option :label="tt('tools.qr.ec.L')" value="L" />
              <el-option :label="tt('tools.qr.ec.M')" value="M" />
              <el-option :label="tt('tools.qr.ec.Q')" value="Q" />
              <el-option :label="tt('tools.qr.ec.H')" value="H" />
            </el-select>
          </label>
          <label class="tool-field">
            <span class="tool-field-label">{{ tt('tools.qr.size') }}</span>
            <el-input-number v-model="size" size="small" :min="120" :max="1024" :step="32" step-strictly />
          </label>
          <label class="tool-field">
            <span class="tool-field-label">{{ tt('tools.qr.margin') }}</span>
            <el-input-number v-model="margin" size="small" :min="0" :max="8" :step="1" step-strictly />
          </label>
          <label class="tool-field">
            <span class="tool-field-label">{{ tt('tools.qr.fg') }}</span>
            <input type="color" class="tool-input qr-color" :value="fg" @input="fg = $event.target.value" />
          </label>
          <label class="tool-field">
            <span class="tool-field-label">{{ tt('tools.qr.bg') }}</span>
            <input type="color" class="tool-input qr-color" :value="bg" @input="bg = $event.target.value" />
          </label>
        </div>
      </section>

      <section class="tool-pane">
        <div class="tool-pane-head">
          <span class="tool-pane-title">{{ tt('tools.qr.preview') }}</span>
          <span class="tool-flex-spacer"></span>
          <span v-if="hasQr" class="tool-badge is-ok">{{ tt('tools.statusReady') }}</span>
          <span v-else-if="qrError" class="tool-badge is-err">{{ tt('tools.statusError') }}</span>
        </div>
        <div class="qr-preview">
          <canvas ref="canvasRef" v-show="hasQr" class="qr-canvas"></canvas>
          <div v-if="qrError" class="tool-err-banner" style="margin: 0">
            <el-icon><WarningFilled /></el-icon><span>{{ qrError }}</span>
          </div>
          <div v-else-if="!hasQr" class="tool-empty">
            <el-icon><Picture /></el-icon>
            <span>{{ tt('tools.qr.generateHint') }}</span>
          </div>
        </div>
      </section>
    </div>

    <div v-else class="tool-split">
      <section class="tool-pane">
        <div class="tool-pane-head">
          <span class="tool-pane-title">{{ tt('tools.qr.decode') }}</span>
          <span class="tool-flex-spacer"></span>
          <span v-if="decoded" class="tool-badge is-ok">{{ tt('tools.statusReady') }}</span>
        </div>
        <div class="qr-decode-left">
          <input ref="fileRef" type="file" accept="image/*" class="qr-file" @change="onFileChange" />
          <button type="button" class="tool-btn primary" @click="pickFile">
            <el-icon><Upload /></el-icon><span>{{ tt('tools.qr.chooseImage') }}</span>
          </button>
          <img v-if="previewUrl" :src="previewUrl" class="qr-img" alt="qr image" />
          <div v-else class="tool-hint qr-decode-tip">{{ tt('tools.qr.decodeHint') }}</div>
        </div>
      </section>

      <section class="tool-pane">
        <div class="tool-pane-head">
          <span class="tool-pane-title">{{ tt('tools.qr.decoded') }}</span>
          <span class="tool-flex-spacer"></span>
          <button v-if="decoded" type="button" class="tool-mini" @click="copyText(decoded)">
            <el-icon><CopyDocument /></el-icon><span>{{ tt('tools.copy') }}</span>
          </button>
        </div>
        <div class="tool-out-wrap">
          <textarea
            v-model="decoded"
            readonly
            class="tool-textarea output"
            spellcheck="false"
            :placeholder="tt('tools.qr.decodeHint')"
          ></textarea>
          <div v-if="decodeError" class="tool-err-banner">
            <el-icon><WarningFilled /></el-icon><span>{{ decodeError }}</span>
          </div>
        </div>
      </section>
    </div>
  </div>
</template>

<script setup>
import { nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { Picture, Search, Download, WarningFilled, Upload, CopyDocument } from '@element-plus/icons-vue'
import QRCode from 'qrcode'
import jsQR from 'jsqr'
import { tt } from './toolsText'
import { copyText, errText } from './toolsUi'

const tab = ref('generate')

// ---------- 生成 ----------
const content = ref('https://www.dbmind.top/')
const size = ref(256)
const margin = ref(2)
const ec = ref('M')
const fg = ref('#000000')
const bg = ref('#ffffff')
const canvasRef = ref(null)
const hasQr = ref(false)
const qrError = ref('')
let qrTimer = 0
let qrSeq = 0

const draw = async () => {
  clearTimeout(qrTimer)
  const mySeq = ++qrSeq
  const text = content.value
  if (!text) {
    hasQr.value = false
    qrError.value = ''
    return
  }
  await nextTick()
  const canvas = canvasRef.value
  if (!canvas) return
  try {
    const w = Number(size.value) || 256
    await QRCode.toCanvas(canvas, text, {
      width: w,
      height: w,
      margin: Number(margin.value) ?? 2,
      errorCorrectionLevel: ec.value || 'M',
      color: { dark: fg.value || '#000000', light: bg.value || '#ffffff' }
    })
    if (mySeq !== qrSeq) return
    hasQr.value = true
    qrError.value = ''
  } catch (e) {
    if (mySeq !== qrSeq) return
    hasQr.value = false
    qrError.value = errText(e)
  }
}

watch([content, size, margin, ec, fg, bg], () => {
  clearTimeout(qrTimer)
  qrTimer = setTimeout(draw, 150)
})

const downloadPng = () => {
  const canvas = canvasRef.value
  if (!canvas || !hasQr.value) return
  try {
    const url = canvas.toDataURL('image/png')
    const a = document.createElement('a')
    a.href = url
    a.download = 'qrcode.png'
    document.body.appendChild(a)
    a.click()
    a.remove()
  } catch (e) {
    qrError.value = errText(e)
  }
}

// ---------- 解析 ----------
const fileRef = ref(null)
const previewUrl = ref('')
const decoded = ref('')
const decodeError = ref('')

const pickFile = () => {
  fileRef.value?.click()
}

const revokePreview = () => {
  if (previewUrl.value) {
    URL.revokeObjectURL(previewUrl.value)
    previewUrl.value = ''
  }
}

const onFileChange = (e) => {
  const input = e.target
  const file = input?.files?.[0]
  if (input) input.value = ''
  if (!file) return
  revokePreview()
  decoded.value = ''
  decodeError.value = ''
  const url = URL.createObjectURL(file)
  previewUrl.value = url
  const img = new Image()
  img.onload = () => {
    try {
      const w = img.naturalWidth || img.width
      const h = img.naturalHeight || img.height
      if (!w || !h) {
        decodeError.value = tt('tools.qr.badImage')
        return
      }
      const canvas = document.createElement('canvas')
      canvas.width = w
      canvas.height = h
      const ctx = canvas.getContext('2d', { willReadFrequently: true })
      ctx.drawImage(img, 0, 0)
      const imageData = ctx.getImageData(0, 0, w, h)
      const code = jsQR(imageData.data, imageData.width, imageData.height, { inversionAttempts: 'attemptBoth' })
      if (code && code.data) {
        decoded.value = code.data
        decodeError.value = ''
      } else {
        decodeError.value = tt('tools.qr.noQr')
      }
    } catch (err) {
      decodeError.value = `${tt('tools.qr.badImage')}：${errText(err)}`
    }
  }
  img.onerror = () => {
    decodeError.value = tt('tools.qr.badImage')
  }
  img.src = url
}

const switchTab = (next) => {
  if (tab.value === next) return
  tab.value = next
  if (next === 'generate') {
    nextTick(() => draw())
  }
}

onMounted(() => {
  draw()
})

onBeforeUnmount(() => {
  clearTimeout(qrTimer)
  qrSeq++
  revokePreview()
})
</script>

<style scoped>
.qr-opts {
  flex-shrink: 0; padding: 10px 12px 12px;
  border-top: 1px solid var(--dc-border-soft);
  display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 9px 12px;
}
.qr-opts .el-input-number { width: 100%; }
.qr-color { width: 100%; }
.qr-preview {
  flex: 1; min-height: 0; overflow: auto; padding: 16px;
  display: flex; align-items: center; justify-content: center;
}
.qr-canvas {
  max-width: 100%; max-height: 100%; display: block;
  image-rendering: pixelated; border-radius: 6px;
  box-shadow: 0 3px 16px var(--dc-shadow);
}
.qr-file { display: none; }
.qr-decode-left {
  flex: 1; min-height: 0; overflow: auto; padding: 16px;
  display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 12px;
}
.qr-decode-tip { text-align: center; max-width: 320px; }
.qr-img {
  max-width: 100%; max-height: 60%; object-fit: contain;
  border-radius: 8px; border: 1px solid var(--dc-border); background: #fff;
}
</style>
