<template>
  <div class="tool-panel">
    <div class="tool-toolbar">
      <div class="tool-controls">
        <label class="tool-ctl">
          <span class="tool-ctl-label">{{ tt('tools.radix.value') }}</span>
          <el-input v-model="value" size="small" class="radix-input" spellcheck="false" />
        </label>
        <label class="tool-ctl">
          <span class="tool-ctl-label">{{ tt('tools.radix.from') }}</span>
          <el-select v-model="from" size="small" style="width: 112px">
            <el-option v-for="b in bases" :key="b" :label="baseLabel(b)" :value="b" />
          </el-select>
        </label>
        <button type="button" class="tool-icon-btn" :title="tt('tools.swap')" @click="swapBases">
          <el-icon><Switch /></el-icon>
        </button>
        <label class="tool-ctl">
          <span class="tool-ctl-label">{{ tt('tools.radix.target') }}</span>
          <el-select v-model="to" size="small" style="width: 112px">
            <el-option v-for="b in bases" :key="b" :label="baseLabel(b)" :value="b" />
          </el-select>
        </label>
      </div>
      <div class="tool-actions">
        <button type="button" class="tool-btn" @click="value = ''">
          <el-icon><Delete /></el-icon><span>{{ tt('tools.clear') }}</span>
        </button>
      </div>
    </div>

    <section class="tool-shell radix-main-shell">
      <div class="tool-pane-head">
        <span class="tool-pane-title">{{ tt('tools.radix.target') }}</span>
        <span class="tool-pane-meta">{{ baseLabel(to) }}</span>
        <span class="tool-flex-spacer"></span>
        <span v-if="result.error" class="tool-badge is-err">{{ tt('tools.statusError') }}</span>
        <button v-if="!empty && !result.error" type="button" class="tool-mini" @click="copyText(result.value)">
          <el-icon><CopyDocument /></el-icon><span>{{ tt('tools.copy') }}</span>
        </button>
      </div>
      <div class="radix-main">
        <div v-if="empty" class="tool-empty">
          <el-icon><Coin /></el-icon>
          <span>{{ tt('tools.radix.hint') }}</span>
        </div>
        <div v-else-if="result.error" class="tool-err-banner" style="margin: 12px">
          <el-icon><WarningFilled /></el-icon><span>{{ result.error }}</span>
        </div>
        <div v-else class="radix-big">{{ result.value }}</div>
      </div>
    </section>

    <section class="tool-shell radix-common">
      <div class="tool-pane-head">
        <span class="tool-pane-title">{{ tt('tools.radix.all') }}</span>
      </div>
      <div class="tool-table-wrap">
        <div v-if="!commonRows.length" class="tool-empty">
          <span>{{ tt('tools.radix.hint') }}</span>
        </div>
        <table v-else class="tool-table">
          <thead>
            <tr>
              <th style="width: 120px">{{ tt('tools.bytes.unit') }}</th>
              <th>{{ tt('tools.result') }}</th>
              <th style="width: 60px"></th>
            </tr>
          </thead>
          <tbody>
            <tr v-for="r in commonRows" :key="r.base">
              <td>{{ r.label }}<span v-if="r.base === to" class="tool-badge is-info radix-cur">→</span></td>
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
import { Switch, Delete, CopyDocument, WarningFilled, Coin } from '@element-plus/icons-vue'
import { tt } from './toolsText'
import { copyText, errText } from './toolsUi'
import { radixConvert } from './toolUtils.js'

const bases = Array.from({ length: 35 }, (_, i) => i + 2)
const baseLabel = (b) => tt('tools.radix.base', { n: b })

const value = ref('255')
const from = ref(10)
const to = ref(16)
const empty = computed(() => !String(value.value || '').trim())

const result = computed(() => {
  if (empty.value) return { value: '', error: '' }
  try {
    return { value: radixConvert(value.value, from.value, to.value), error: '' }
  } catch (e) {
    return { value: '', error: errText(e) }
  }
})

const COMMON = [2, 8, 10, 16, 32, 36]
const commonRows = computed(() => {
  if (empty.value || result.value.error) return []
  const out = []
  for (const b of COMMON) {
    try {
      out.push({ base: b, label: baseLabel(b), value: radixConvert(value.value, from.value, b) })
    } catch { /* 忽略 */ }
  }
  return out
})

const swapBases = () => {
  const oldFrom = from.value
  const oldTo = to.value
  const converted = empty.value || result.value.error ? null : result.value.value
  from.value = oldTo
  to.value = oldFrom
  if (converted !== null) value.value = converted
}
</script>

<style scoped>
.radix-input { width: 190px; }
.radix-main-shell { flex: 0 0 auto; }
.radix-main { min-height: 96px; display: flex; flex-direction: column; justify-content: center; overflow: auto; }
.radix-big {
  padding: 14px 16px; font-family: var(--dc-mono-font); font-size: 22px; font-weight: 600;
  line-height: 1.5; color: var(--dc-text-strong); word-break: break-all; white-space: pre-wrap;
}
.radix-common { flex: 1; min-height: 140px; }
.radix-cur { margin-left: 6px; }
</style>
