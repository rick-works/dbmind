<template>
  <div class="tool-panel">
    <div class="tool-toolbar">
      <div class="tool-controls">
        <label class="tool-ctl">
          <span class="tool-ctl-label">{{ tt('tools.color.input') }}</span>
          <el-input
            v-model="input"
            size="small"
            class="color-input"
            spellcheck="false"
            :placeholder="tt('tools.color.inputPlaceholder')"
          />
        </label>
        <label class="tool-ctl">
          <span class="tool-ctl-label">{{ tt('tools.color.picker') }}</span>
          <input type="color" class="tool-input" :value="pickerHex" @input="onPick" />
        </label>
      </div>
      <div class="tool-actions">
        <button type="button" class="tool-btn" @click="input = ''">
          <el-icon><Delete /></el-icon><span>{{ tt('tools.clear') }}</span>
        </button>
      </div>
    </div>

    <div class="color-wrap">
      <div
        class="color-preview"
        :style="previewStyle"
      >
        <template v-if="parsed.color">
          <div class="cp-hex">{{ parsed.text.hex.toUpperCase() }}</div>
          <div class="cp-sub">{{ parsed.text.rgb }} · {{ parsed.text.hsl }}</div>
        </template>
        <template v-else>
          <el-icon class="cp-ico"><Brush /></el-icon>
          <div class="cp-empty">{{ parsed.error || tt('tools.color.hint') }}</div>
        </template>
      </div>

      <div class="color-side">
        <div v-if="parsed.error" class="tool-err-banner" style="margin: 0">
          <el-icon><WarningFilled /></el-icon><span>{{ parsed.error }}</span>
        </div>
        <div class="tool-card color-card">
          <div class="tool-card-title">{{ tt('tools.result') }}</div>
          <div v-if="parsed.color" class="tool-kv-list color-list">
            <div v-for="row in rows" :key="row.key" class="tool-kv">
              <span class="tool-kv-k">{{ tt(row.labelKey) }}</span>
              <span class="tool-kv-v">{{ row.value }}</span>
              <button type="button" class="tool-mini" :title="tt('tools.copy')" @click="copyText(row.value)">
                <el-icon><CopyDocument /></el-icon>
              </button>
            </div>
          </div>
          <div v-else class="color-placeholder">{{ tt('tools.color.inputPlaceholder') }}</div>
        </div>
        <div class="tool-note">{{ tt('tools.color.hint') }}</div>
      </div>
    </div>
  </div>
</template>

<script setup>
import { computed, ref } from 'vue'
import { Delete, CopyDocument, WarningFilled, Brush } from '@element-plus/icons-vue'
import { tt } from './toolsText'
import { copyText, errText } from './toolsUi'
import { parseColor, colorToText, textOnColor } from './toolUtils.js'

const input = ref('#4f8cff')

const parsed = computed(() => {
  const raw = input.value.trim()
  if (!raw) return { color: null, text: null, error: '' }
  try {
    const c = parseColor(raw)
    return { color: c, text: colorToText(c), error: '' }
  } catch (e) {
    return { color: null, text: null, error: errText(e) }
  }
})

const pickerHex = computed(() => (parsed.value.color ? parsed.value.text.hex : '#4f8cff'))
const onPick = (e) => { input.value = e.target.value }

const previewStyle = computed(() => {
  const p = parsed.value
  if (!p.color) {
    return {
      background: 'repeating-conic-gradient(var(--dc-bg-soft) 0% 25%, var(--dc-bg-input) 0% 50%) 50% / 18px 18px',
      color: 'var(--dc-text-dim)',
      borderColor: 'var(--dc-border)'
    }
  }
  return {
    background: p.text.rgb,
    color: textOnColor(p.color),
    borderColor: 'var(--dc-border-strong)'
  }
})

const rows = computed(() => {
  const t = parsed.value.text
  if (!t) return []
  return [
    { key: 'hex', labelKey: 'tools.color.hex', value: t.hex },
    { key: 'hexUpper', labelKey: 'tools.color.hexUpper', value: t.hexUpper },
    { key: 'rgb', labelKey: 'tools.color.rgb', value: t.rgb },
    { key: 'hsl', labelKey: 'tools.color.hsl', value: t.hsl }
  ]
})
</script>

<style scoped>
.color-input { width: 270px; }
.color-wrap { flex: 1; min-height: 0; display: grid; grid-template-columns: minmax(0, 1.05fr) minmax(0, 1fr); gap: 12px; }
.color-preview {
  border-radius: 10px; border: 1px solid var(--dc-border);
  display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 8px;
  padding: 20px; text-align: center; transition: background .18s, color .18s; min-height: 180px;
}
.cp-hex { font-family: var(--dc-mono-font); font-size: 28px; font-weight: 700; letter-spacing: 1px; }
.cp-sub { font-family: var(--dc-mono-font); font-size: 12.5px; opacity: .88; word-break: break-all; }
.cp-ico { font-size: 30px; opacity: .55; }
.cp-empty { font-size: 12.5px; line-height: 1.6; max-width: 300px; }
.color-side { min-height: 0; display: flex; flex-direction: column; gap: 10px; overflow: auto; }
.color-card { flex: 0 0 auto; }
.color-list { border: 1px solid var(--dc-border-soft); border-radius: 8px; overflow: hidden; }
.color-placeholder { padding: 14px 4px; font-size: 12.5px; color: var(--dc-text-weak); }
@media (max-width: 980px) {
  .color-wrap { grid-template-columns: minmax(0, 1fr); grid-template-rows: minmax(160px, 1fr) auto; }
}
</style>
