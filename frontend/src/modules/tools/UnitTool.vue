<template>
  <div class="tool-panel">
    <div class="tool-toolbar">
      <template v-if="kind === 'bytes'">
        <div class="tool-controls">
          <label class="tool-ctl">
            <span class="tool-ctl-label">{{ tt('tools.bytes.value') }}</span>
            <el-input v-model="value" size="small" class="unit-num" spellcheck="false" />
          </label>
          <label class="tool-ctl">
            <span class="tool-ctl-label">{{ tt('tools.bytes.unit') }}</span>
            <el-select v-model="fromUnit" size="small" style="width: 100px">
              <el-option v-for="u in BYTE_UNITS" :key="u" :label="u" :value="u" />
            </el-select>
          </label>
        </div>
      </template>
      <template v-else>
        <div class="tool-controls">
          <label class="tool-ctl">
            <span class="tool-ctl-label">{{ tt('tools.direction') }}</span>
            <el-select v-model="mode" size="small" style="width: 150px">
              <el-option :label="tt('tools.px.pxToRem')" value="pxToRem" />
              <el-option :label="tt('tools.px.remToPx')" value="remToPx" />
            </el-select>
          </label>
          <label class="tool-ctl">
            <span class="tool-ctl-label">{{ tt('tools.px.value') }}</span>
            <el-input v-model="value" size="small" class="unit-num" spellcheck="false" />
          </label>
          <label class="tool-ctl">
            <span class="tool-ctl-label">{{ tt('tools.px.base') }}</span>
            <el-input v-model="base" size="small" class="unit-base" spellcheck="false" />
          </label>
        </div>
      </template>
      <div class="tool-actions">
        <button type="button" class="tool-btn" @click="value = ''">
          <el-icon><Delete /></el-icon><span>{{ tt('tools.clear') }}</span>
        </button>
      </div>
    </div>

    <section class="tool-shell">
      <div class="tool-pane-head">
        <span class="tool-pane-title">{{ tt('tools.result') }}</span>
        <span class="tool-flex-spacer"></span>
        <span v-if="error" class="tool-badge is-err">{{ tt('tools.statusError') }}</span>
      </div>
      <div v-if="error" class="unit-error">
        <div class="tool-err-banner">
          <el-icon><WarningFilled /></el-icon><span>{{ error }}</span>
        </div>
      </div>
      <div v-else-if="!rows.length" class="tool-empty">
        <el-icon><Coin /></el-icon>
        <span>{{ tt('tools.bytes.value') }}</span>
      </div>
      <div v-else class="tool-table-wrap">
        <table class="tool-table">
          <thead>
            <tr>
              <th style="width: 170px">{{ tt('tools.result') }}</th>
              <th>{{ tt('tools.bytes.value') }}</th>
              <th style="width: 60px"></th>
            </tr>
          </thead>
          <tbody>
            <tr v-for="r in rows" :key="r.label">
              <td>{{ r.label }}</td>
              <td class="mono">{{ r.value }}</td>
              <td class="actions">
                <button type="button" class="tool-mini" :title="tt('tools.copy')" @click="copyText(r.value)">
                  <el-icon><CopyDocument /></el-icon>
                </button>
              </td>
            </tr>
          </tbody>
        </table>
      </div>
    </section>
  </div>
</template>

<script setup>
import { computed, ref } from 'vue'
import { Delete, CopyDocument, WarningFilled, Coin } from '@element-plus/icons-vue'
import { tt } from './toolsText'
import { copyText } from './toolsUi'
import { bytesUnitConvert } from './toolUtils.js'

const props = defineProps({
  tool: { type: Object, default: () => ({}) }
})
const kind = computed(() => (props.tool?.id === 'conv-px' ? 'px' : 'bytes'))
const BYTE_UNITS = ['B', 'KB', 'MB', 'GB', 'TB', 'PB']

const value = ref(kind.value === 'px' ? '16' : '1')
const fromUnit = ref('MB')
const base = ref('16')
const mode = ref('pxToRem')

const fmt = (n) => {
  if (!Number.isFinite(n)) return ''
  return Number(n.toFixed(6)).toString()
}

const state = computed(() => {
  const raw = String(value.value ?? '').trim()
  if (!raw) return { rows: [], error: '' }
  const n = Number(raw)
  if (!Number.isFinite(n)) return { rows: [], error: tt('tools.numInvalid') }
  try {
    if (kind.value === 'bytes') {
      const res = bytesUnitConvert(n, fromUnit.value)
      return {
        rows: [
          { label: 'B', value: res.B },
          { label: 'KB', value: res.KB },
          { label: 'MB', value: res.MB },
          { label: 'GB', value: res.GB },
          { label: 'TB', value: res.TB },
          { label: 'PB', value: res.PB },
          { label: tt('tools.bits'), value: res.bit }
        ],
        error: ''
      }
    }
    const b = Number(String(base.value ?? '').trim())
    if (!Number.isFinite(b) || b <= 0) return { rows: [], error: tt('tools.numInvalid') }
    if (mode.value === 'pxToRem') {
      return {
        rows: [
          { label: `${tt('tools.px.value')} (px)`, value: fmt(n) },
          { label: tt('tools.px.remResult'), value: `${fmt(n / b)}rem` },
          { label: tt('tools.px.emResult'), value: `${fmt(n / b)}em` }
        ],
        error: ''
      }
    }
    return {
      rows: [
        { label: `${tt('tools.px.value')} (rem / em)`, value: fmt(n) },
        { label: tt('tools.px.pxResult'), value: `${fmt(n * b)}px` }
      ],
      error: ''
    }
  } catch (e) {
    return { rows: [], error: String(e?.message || e) }
  }
})
const rows = computed(() => state.value.rows)
const error = computed(() => state.value.error)
</script>

<style scoped>
.unit-num { width: 130px; }
.unit-base { width: 90px; }
.unit-error { padding: 12px; }
.unit-error .tool-err-banner { margin: 0; }
</style>
