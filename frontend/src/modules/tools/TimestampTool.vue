<template>
  <div class="tool-panel">
    <div class="tool-toolbar">
      <div class="tool-controls now-strip">
        <span class="now-label">{{ tt('tools.ts.now') }}</span>
        <span class="now-val">{{ nowSec }}</span>
        <span class="now-unit">{{ tt('tools.ts.seconds') }}</span>
        <button type="button" class="tool-mini" @click="copyText(String(nowSec))">
          <el-icon><CopyDocument /></el-icon><span>{{ tt('tools.copy') }}</span>
        </button>
        <span class="now-sep"></span>
        <span class="now-val">{{ nowMs }}</span>
        <span class="now-unit">{{ tt('tools.ts.ms') }}</span>
        <button type="button" class="tool-mini" @click="copyText(String(nowMs))">
          <el-icon><CopyDocument /></el-icon><span>{{ tt('tools.copy') }}</span>
        </button>
      </div>
    </div>

    <div class="tool-split">
      <section class="tool-pane">
        <div class="tool-pane-head">
          <span class="tool-pane-title">{{ tt('tools.ts.toDate') }}</span>
          <span class="tool-flex-spacer"></span>
          <button v-if="tsResult" type="button" class="tool-mini" @click="copyText(tsResult.iso)">
            <el-icon><CopyDocument /></el-icon><span>{{ tt('tools.copy') }}</span>
          </button>
        </div>
        <div class="ts-body">
          <div class="tool-row">
            <input
              v-model="tsInput"
              class="tool-input mono ts-input"
              spellcheck="false"
              :placeholder="tt('tools.ts.tsPlaceholder')"
            />
            <el-select v-model="unit" size="small" style="width: 108px">
              <el-option :label="tt('tools.ts.auto')" value="auto" />
              <el-option :label="tt('tools.ts.seconds')" value="s" />
              <el-option :label="tt('tools.ts.ms')" value="ms" />
            </el-select>
          </div>
          <div v-if="tsError" class="tool-err-banner" style="margin: 0">
            <el-icon><WarningFilled /></el-icon><span>{{ tsError }}</span>
          </div>
          <div v-else-if="tsResult" class="tool-kv-list ts-kv">
            <div v-for="row in tsRows" :key="row.label" class="tool-kv">
              <span class="tool-kv-k">{{ row.label }}</span>
              <span class="tool-kv-v">{{ row.value }}</span>
              <button type="button" class="tool-mini" @click="copyText(row.value)">
                <el-icon><CopyDocument /></el-icon>
              </button>
            </div>
          </div>
          <div v-else class="tool-empty">
            <el-icon><Timer /></el-icon>
            <span>{{ tt('tools.ts.hint') }}</span>
          </div>
        </div>
      </section>

      <section class="tool-pane">
        <div class="tool-pane-head">
          <span class="tool-pane-title">{{ tt('tools.ts.toTs') }}</span>
          <span class="tool-flex-spacer"></span>
          <button type="button" class="tool-mini" @click="useNow">
            <el-icon><Timer /></el-icon><span>{{ tt('tools.ts.useNow') }}</span>
          </button>
        </div>
        <div class="ts-body">
          <input
            v-model="dateInput"
            class="tool-input mono"
            spellcheck="false"
            :placeholder="tt('tools.ts.datetimePlaceholder')"
          />
          <div v-if="dateError" class="tool-err-banner" style="margin: 0">
            <el-icon><WarningFilled /></el-icon><span>{{ dateError }}</span>
          </div>
          <div v-else-if="dateResult" class="tool-kv-list ts-kv">
            <div v-for="row in dateRows" :key="row.label" class="tool-kv">
              <span class="tool-kv-k">{{ row.label }}</span>
              <span class="tool-kv-v">{{ row.value }}</span>
              <button type="button" class="tool-mini" @click="copyText(row.value)">
                <el-icon><CopyDocument /></el-icon>
              </button>
            </div>
          </div>
          <div v-else class="tool-empty">
            <el-icon><Calendar /></el-icon>
            <span>{{ tt('tools.ts.datetimePlaceholder') }}</span>
          </div>
        </div>
      </section>
    </div>

    <div class="tool-note">{{ tt('tools.ts.hint') }}</div>
  </div>
</template>

<script setup>
import { computed, onBeforeUnmount, ref, watch } from 'vue'
import { CopyDocument, WarningFilled, Timer, Calendar } from '@element-plus/icons-vue'
import { tt } from './toolsText'
import { copyText, errText } from './toolsUi'
import { timestampToDate, dateInputToTimestamp } from './toolUtils.js'
import { locale } from '../../utils/i18n'

const now = ref(Date.now())
const tick = setInterval(() => { now.value = Date.now() }, 1000)
onBeforeUnmount(() => clearInterval(tick))

const nowSec = computed(() => Math.floor(now.value / 1000))
const nowMs = computed(() => now.value)

const pad2 = (n) => String(n).padStart(2, '0')
const localText = (d) => `${d.getFullYear()}-${pad2(d.getMonth() + 1)}-${pad2(d.getDate())} ${pad2(d.getHours())}:${pad2(d.getMinutes())}:${pad2(d.getSeconds())}`

const isEn = () => locale.value === 'en-US'
const weekName = (ms) => {
  const i = new Date(ms).getDay()
  const zh = ['周日', '周一', '周二', '周三', '周四', '周五', '周六']
  const en = ['Sun', 'Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat']
  return isEn() ? en[i] : zh[i]
}
const relativeText = (ms) => {
  const sec = Math.round((ms - Date.now()) / 1000)
  const abs = Math.abs(sec)
  if (abs < 5) return isEn() ? 'just now' : '刚刚'
  const units = isEn()
    ? [[31536000, 'year'], [2592000, 'month'], [86400, 'day'], [3600, 'hour'], [60, 'minute'], [1, 'second']]
    : [[31536000, '年'], [2592000, '月'], [86400, '天'], [3600, '小时'], [60, '分钟'], [1, '秒']]
  for (const [n, label] of units) {
    if (abs >= n) {
      const v = Math.floor(abs / n)
      if (isEn()) {
        const u = v === 1 ? label : `${label}s`
        return sec >= 0 ? `in ${v} ${u}` : `${v} ${u} ago`
      }
      return `${v} ${label}${sec >= 0 ? '后' : '前'}`
    }
  }
  return isEn() ? `${abs} seconds ago` : `${abs} 秒前`
}

// ---------- 时间戳 → 日期 ----------
const tsInput = ref('')
const unit = ref('auto')
const tsResult = ref(null)
const tsError = ref('')
let tsTimer = 0

const computeTs = () => {
  const raw = tsInput.value.trim()
  if (!raw) {
    tsResult.value = null
    tsError.value = ''
    return
  }
  try {
    tsResult.value = timestampToDate(raw, unit.value)
    tsError.value = ''
  } catch (e) {
    tsResult.value = null
    tsError.value = errText(e)
  }
}
watch([tsInput, unit], () => {
  clearTimeout(tsTimer)
  tsTimer = setTimeout(computeTs, 120)
})

const tsRows = computed(() => {
  const r = tsResult.value
  if (!r) return []
  // 读取 now 让相对时间每秒刷新
  void now.value
  return [
    { label: tt('tools.ts.local'), value: r.local },
    { label: tt('tools.ts.utc'), value: r.utc },
    { label: tt('tools.ts.iso'), value: r.iso },
    { label: tt('tools.ts.weekday'), value: weekName(r.ms) },
    { label: tt('tools.ts.relative'), value: relativeText(r.ms) }
  ]
})

// ---------- 日期 → 时间戳 ----------
const dateInput = ref('')
const dateResult = ref(null)
const dateError = ref('')
let dateTimer = 0

const computeDate = () => {
  const raw = dateInput.value.trim()
  if (!raw) {
    dateResult.value = null
    dateError.value = ''
    return
  }
  try {
    dateResult.value = dateInputToTimestamp(raw)
    dateError.value = ''
  } catch (e) {
    dateResult.value = null
    dateError.value = errText(e)
  }
}
watch(dateInput, () => {
  clearTimeout(dateTimer)
  dateTimer = setTimeout(computeDate, 120)
})

const dateRows = computed(() => {
  const r = dateResult.value
  if (!r) return []
  return [
    { label: `${tt('tools.ts.timestamp')}（${tt('tools.ts.seconds')}）`, value: String(r.seconds) },
    { label: `${tt('tools.ts.timestamp')}（${tt('tools.ts.ms')}）`, value: String(r.ms) },
    { label: tt('tools.ts.local'), value: r.local },
    { label: tt('tools.ts.utc'), value: r.utc },
    { label: tt('tools.ts.iso'), value: r.iso }
  ]
})

const useNow = () => {
  dateInput.value = localText(new Date())
}

onBeforeUnmount(() => {
  clearTimeout(tsTimer)
  clearTimeout(dateTimer)
})
</script>

<style scoped>
.now-strip { gap: 6px; }
.now-label { font-size: 12.5px; color: var(--dc-text-dim); }
.now-val { font-family: var(--dc-mono-font); font-size: 13px; color: var(--dc-text-strong); font-variant-numeric: tabular-nums; }
.now-unit { font-size: 11.5px; color: var(--dc-text-weak); margin-right: 2px; }
.now-sep { width: 1px; height: 16px; background: var(--dc-border); margin: 0 6px; }
.ts-body { flex: 1; min-height: 0; overflow: auto; padding: 12px; display: flex; flex-direction: column; gap: 10px; }
.ts-input { flex: 1; min-width: 0; }
.ts-kv { border: 1px solid var(--dc-border); border-radius: 8px; background: var(--dc-bg-input); overflow: hidden; }
.tool-note { padding: 0 3px 2px; flex-shrink: 0; }
</style>
