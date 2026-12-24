<template>
  <div class="tool-panel">
    <div class="tool-toolbar">
      <div class="tool-controls">
        <label class="tool-ctl">
          <span class="tool-ctl-label">{{ tt('tools.cron.expr') }}</span>
          <el-input v-model="expr" size="small" class="cron-input" spellcheck="false" placeholder="* * * * *" />
        </label>
        <label class="tool-ctl">
          <span class="tool-ctl-label">{{ tt('tools.cron.presets') }}</span>
          <el-select v-model="preset" size="small" style="width: 158px" @change="applyPreset">
            <el-option v-for="p in PRESETS" :key="p.expr" :label="tt('tools.cron.preset.' + p.key)" :value="p.expr" />
          </el-select>
        </label>
      </div>
      <div class="tool-actions">
        <button type="button" class="tool-btn" @click="clearAll">
          <el-icon><Delete /></el-icon><span>{{ tt('tools.clear') }}</span>
        </button>
      </div>
    </div>

    <div class="cron-body">
      <section class="tool-pane">
        <div class="tool-pane-head">
          <span class="tool-pane-title">{{ tt('tools.cron.summary') }}</span>
          <span class="tool-flex-spacer"></span>
          <span v-if="state.error" class="tool-badge is-err">{{ tt('tools.cron.invalid') }}</span>
          <span v-else-if="state.parsed" class="tool-badge is-ok">{{ state.parsed.expr }}</span>
        </div>
        <div v-if="state.error" class="cron-error">
          <div class="tool-err-banner">
            <el-icon><WarningFilled /></el-icon>
            <span>{{ tt('tools.cron.invalid') }}：{{ state.error }}</span>
          </div>
        </div>
        <div v-else-if="!state.parsed" class="tool-empty">
          <el-icon><Calendar /></el-icon>
          <span>{{ tt('tools.cron.hint') }}</span>
        </div>
        <div v-else class="tool-table-wrap">
          <table class="tool-table">
            <thead>
              <tr>
                <th style="width: 120px">{{ tt('tools.cron.field') }}</th>
                <th>{{ tt('tools.cron.value') }}</th>
              </tr>
            </thead>
            <tbody>
              <tr v-for="row in fieldRows" :key="row.label">
                <td>{{ row.label }}</td>
                <td class="mono">{{ row.value }}</td>
              </tr>
            </tbody>
          </table>
        </div>
      </section>

      <section class="tool-pane">
        <div class="tool-pane-head">
          <span class="tool-pane-title">{{ tt('tools.cron.nextRuns', { n: 5 }) }}</span>
          <span v-if="state.runs.length" class="tool-pane-meta">{{ tt('tools.cron.time') }}</span>
        </div>
        <div v-if="state.runs.length" class="cron-runs">
          <div v-for="(r, i) in state.runs" :key="i" class="cron-run">
            <span class="cron-idx">{{ i + 1 }}</span>
            <span class="cron-time">{{ r.time }}</span>
            <span class="cron-wd">{{ r.weekday }}</span>
          </div>
        </div>
        <div v-else class="tool-empty">
          <el-icon><Timer /></el-icon>
          <span>{{ tt('tools.cron.hint') }}</span>
        </div>
      </section>
    </div>

    <div class="tool-note">{{ tt('tools.cron.hint') }}</div>
  </div>
</template>

<script setup>
import { computed, ref, watch } from 'vue'
import { Delete, WarningFilled, Calendar, Timer } from '@element-plus/icons-vue'
import { tt } from './toolsText'
import { errText } from './toolsUi'
import { parseCron, nextCronRuns, formatDateParts } from './toolUtils.js'
import { locale } from '../../utils/i18n'

const PRESETS = [
  { key: 'everyMinute', expr: '* * * * *' },
  { key: 'hourly', expr: '0 * * * *' },
  { key: 'daily', expr: '0 0 * * *' },
  { key: 'weekday', expr: '0 9 * * 1-5' },
  { key: 'monday', expr: '0 9 * * 1' },
  { key: 'monthly', expr: '0 0 1 * *' }
]

const expr = ref('0 9 * * 1-5')
const preset = ref('0 9 * * 1-5')
watch(expr, (v) => {
  if (!PRESETS.some((p) => p.expr === v.trim())) preset.value = ''
})

const applyPreset = (v) => {
  if (v) expr.value = v
}
const clearAll = () => {
  expr.value = ''
  preset.value = ''
}

const isEn = () => locale.value === 'en-US'
const weekName = (d) => {
  const i = d.getDay()
  const zh = ['周日', '周一', '周二', '周三', '周四', '周五', '周六']
  const en = ['Sun', 'Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat']
  return isEn() ? en[i] : zh[i]
}

const state = computed(() => {
  const raw = expr.value.trim()
  if (!raw) return { parsed: null, runs: [], error: '' }
  try {
    const parsed = parseCron(raw)
    const runs = nextCronRuns(raw, 5).map((d) => ({
      time: formatDateParts(d, false).datetime,
      weekday: weekName(d)
    }))
    return { parsed, runs, error: '' }
  } catch (e) {
    return { parsed: null, runs: [], error: errText(e) }
  }
})

const summarize = (set, min, max, formatter) => {
  const arr = [...set].sort((a, b) => a - b)
  if (arr.length === max - min + 1) return '*'
  const text = arr.map((v) => (formatter ? formatter(v) : String(v)))
  if (text.length > 18) return `${text.slice(0, 18).join(', ')} … (${text.length})`
  return text.join(', ')
}

const fieldRows = computed(() => {
  const c = state.value.parsed
  if (!c) return []
  const zh = ['周日', '周一', '周二', '周三', '周四', '周五', '周六']
  const en = ['Sun', 'Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat']
  return [
    { label: `${tt('tools.cron.minute')} (${c.expr.split(' ')[0]})`, value: summarize(c.minute, 0, 59) },
    { label: `${tt('tools.cron.hour')} (${c.expr.split(' ')[1]})`, value: summarize(c.hour, 0, 23) },
    { label: `${tt('tools.cron.dom')} (${c.expr.split(' ')[2]})`, value: summarize(c.dom, 1, 31) },
    { label: `${tt('tools.cron.month')} (${c.expr.split(' ')[3]})`, value: summarize(c.month, 1, 12) },
    { label: `${tt('tools.cron.dow')} (${c.expr.split(' ')[4]})`, value: summarize(c.dow, 0, 6, (v) => (isEn() ? en[v] : zh[v])) }
  ]
})
</script>

<style scoped>
.cron-input { width: 230px; font-family: var(--dc-mono-font); }
.cron-body { flex: 1; min-height: 0; display: grid; grid-template-columns: minmax(0, 1.05fr) minmax(0, 1fr); gap: 12px; }
.cron-runs { flex: 1; min-height: 0; overflow: auto; padding: 6px 12px 10px; display: flex; flex-direction: column; }
.cron-run {
  display: flex; align-items: center; gap: 12px;
  padding: 8px 8px; border-bottom: 1px solid var(--dc-border-soft);
  font-family: var(--dc-mono-font); font-size: 12.8px; color: var(--dc-text);
}
.cron-run:last-child { border-bottom: none; }
.cron-idx { width: 22px; color: var(--dc-text-weak); font-variant-numeric: tabular-nums; }
.cron-time { color: var(--dc-text-strong); }
.cron-wd { color: var(--dc-text-dim); font-family: inherit; }
.cron-error { padding: 10px 12px; }
.cron-error .tool-err-banner { margin: 0; }
.tool-note { padding: 0 3px 2px; flex-shrink: 0; }
@media (max-width: 980px) {
  .cron-body { grid-template-columns: minmax(0, 1fr); grid-template-rows: minmax(150px, 1fr) minmax(150px, 1fr); }
}
</style>
