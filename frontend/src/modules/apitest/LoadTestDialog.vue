<template>
  <el-dialog
    :model-value="modelValue"
    class="lt-dialog"
    width="min(880px, 94vw)"
    align-center
    :close-on-click-modal="false"
    :title="$t('apitest.ltTitle')"
    @update:model-value="$emit('update:modelValue', $event)"
  >
    <div class="lt-target">
      <span class="method-tag" :data-method="request?.method">{{ request?.method }}</span>
      <span class="lt-url" :title="targetUrl">{{ targetUrl || '—' }}</span>
    </div>

    <div v-if="!job" class="lt-setup">
      <div class="lt-presets">
        <span class="lt-presets-label">{{ $t('apitest.ltPresets') }}</span>
        <button
          v-for="p in PRESETS"
          :key="p.id"
          type="button"
          class="lt-preset"
          :class="`lt-preset-${p.id}`"
          @click="applyPreset(p)"
        >{{ p.label() }}</button>
      </div>

      <div class="lt-form">
        <div class="lt-field">
          <label>{{ $t('apitest.concurrency') }}</label>
          <el-input-number v-model="concurrency" :min="1" :max="100" :step="1" class="lt-concurrency" />
        </div>
        <div class="lt-field">
          <label>{{ $t('apitest.ramp') }}</label>
          <el-input-number v-model="rampSec" :min="0" :max="600" :step="1" class="lt-ramp" />
          <span class="lt-tip">{{ $t('apitest.rampTip') }}</span>
        </div>
        <div class="lt-field">
          <label>{{ $t('apitest.targetRps') }}</label>
          <el-input-number v-model="targetRps" :min="0" :max="100000" :step="10" class="lt-target-rps" />
          <span class="lt-tip">{{ $t('apitest.targetRpsTip') }}</span>
        </div>
        <div class="lt-field">
          <label>{{ $t('apitest.total') }}</label>
          <el-input-number v-model="total" :min="0" :max="100000" :step="10" class="lt-total" />
          <span class="lt-tip">{{ $t('apitest.totalTip') }}</span>
        </div>
        <div class="lt-field">
          <label>{{ $t('apitest.duration') }}</label>
          <el-input-number v-model="durationSec" :min="0" :max="600" :step="5" class="lt-duration" />
          <span class="lt-tip">{{ $t('apitest.durationTip') }}</span>
        </div>
        <div class="lt-field">
          <label>{{ $t('apitest.timeout') }}</label>
          <el-input-number v-model="timeoutSec" :min="1" :max="300" :step="1" class="lt-timeout" />
        </div>
        <div class="lt-field">
          <label>{{ $t('apitest.expectStatus') }}</label>
          <el-input
            v-model="expectStatus"
            class="lt-expect-status"
            :placeholder="$t('apitest.expectStatusPlaceholder')"
            spellcheck="false"
          />
          <span class="lt-tip">{{ $t('apitest.expectStatusTip') }}</span>
        </div>
        <div class="lt-field">
          <label>{{ $t('apitest.expectBody') }}</label>
          <el-input
            v-model="expectBody"
            class="lt-expect-body"
            :placeholder="$t('apitest.expectBodyPlaceholder')"
            spellcheck="false"
          />
          <span class="lt-tip">{{ $t('apitest.expectBodyTip') }}</span>
        </div>
        <div class="lt-field lt-field-switch">
          <label>{{ $t('apitest.followRedirects') }}</label>
          <el-switch v-model="followRedirects" />
        </div>
      </div>
    </div>

    <div v-else class="lt-result">
      <div class="lt-state-line">
        <span class="lt-badge" :class="stateClass"><i class="lt-dot"></i>{{ stateText }}</span>
        <span v-if="job.total > 0" class="lt-progress-text">{{ job.completed }} / {{ job.total }}</span>
        <span v-else class="lt-progress-text">{{ formatDuration(job.elapsedMs) }} / {{ formatDuration(job.durationMs) }}</span>
        <span class="lt-config-summary">
          {{ $t('apitest.ltConcurrency') }} {{ job.concurrency }}
          <template v-if="job.rampMs"> · {{ $t('apitest.ramp') }} {{ Math.round(job.rampMs / 1000) }}s</template>
          <template v-if="job.targetRps"> · {{ $t('apitest.ltTargetRps') }} {{ job.targetRps }}</template>
          · {{ $t('apitest.expectStatus') }} {{ job.expectStatus || '2xx/3xx' }}
          <template v-if="job.expectBody"> · {{ $t('apitest.expectBody') }} “{{ job.expectBody }}”</template>
        </span>
      </div>
      <el-progress
        v-if="job.total > 0 || job.durationMs > 0"
        :percentage="progress"
        :show-text="false"
        :stroke-width="6"
        class="lt-progress"
      />

      <div class="lt-stats">
        <div v-for="s in statCards" :key="s.key" class="lt-stat" :class="[`lt-stat-${s.key}`, s.cardCls]">
          <span class="lt-stat-label">{{ s.label }}</span>
          <span class="lt-stat-value" :class="s.cls">{{ s.value }}</span>
        </div>
      </div>

      <div class="lt-charts">
        <div class="lt-chart">
          <div class="lt-chart-head">
            <span>{{ $t('apitest.ltRpsTrend') }}</span>
            <span class="lt-chart-sub">req/s</span>
          </div>
          <div v-if="timeline.length" class="lt-bars-wrap">
            <div class="lt-bars">
              <div
                v-for="p in timeline"
                :key="p.sec"
                class="lt-bar-col"
                :title="`${p.sec}s · ${p.count} req/s · ${p.avgMs} ms`"
              >
                <div class="lt-bar" :style="{ height: barHeight(p.count) }"></div>
              </div>
            </div>
            <div class="lt-bars-axis">
              <span>{{ timeline[0].sec }}s</span>
              <span>{{ timeline[timeline.length - 1].sec }}s</span>
            </div>
          </div>
          <div v-else class="lt-chart-empty">{{ $t('apitest.ltNoData') }}</div>
        </div>

        <div class="lt-chart">
          <div class="lt-chart-head">
            <span>{{ $t('apitest.ltLatencyDist') }}</span>
            <span class="lt-chart-sub">ms</span>
          </div>
          <div class="lt-hist">
            <div v-for="b in job.histogram || []" :key="b.label" class="lt-hist-row">
              <span class="lt-hist-label">{{ b.label }}</span>
              <div class="lt-hist-track">
                <div class="lt-hist-fill" :style="{ width: histWidth(b.count) }"></div>
              </div>
              <span class="lt-hist-count">{{ b.count }}</span>
            </div>
          </div>
        </div>
      </div>

      <div v-if="job.statuses && job.statuses.length" class="lt-section">
        <div class="lt-section-title">{{ $t('apitest.ltStatusDist') }}</div>
        <div class="lt-dist">
          <span
            v-for="s in job.statuses"
            :key="s.code"
            class="lt-dist-item"
            :class="statusClass(s.code)"
          >{{ s.code }} <b>{{ s.count }}</b></span>
        </div>
      </div>

      <div v-if="job.errors && job.errors.length" class="lt-section">
        <div class="lt-section-title">{{ $t('apitest.ltErrors') }}</div>
        <div v-for="(e, i) in job.errors" :key="i" class="lt-err-row">
          <span class="lt-err-time">{{ e.timeMs }} ms</span>
          <span class="lt-err-text">{{ e.error }}</span>
        </div>
      </div>
    </div>

    <template #footer>
      <div class="lt-foot">
        <template v-if="!job">
          <el-button @click="close">{{ $t('apitest.cancel') }}</el-button>
          <el-button type="primary" :loading="starting" class="lt-start" @click="start">
            <el-icon v-if="!starting"><VideoPlay /></el-icon>
            <span>{{ $t('apitest.ltStart') }}</span>
          </el-button>
        </template>
        <template v-else>
          <el-button v-if="!job.running" class="lt-again" @click="reset">{{ $t('apitest.ltAgain') }}</el-button>
          <el-button v-if="!job.running" class="lt-export" @click="exportReport">
            <el-icon><Download /></el-icon>
            <span>{{ $t('apitest.ltExport') }}</span>
          </el-button>
          <el-button v-if="job.running" class="lt-stop" :loading="stopping" @click="stop">
            <el-icon v-if="!stopping"><VideoPause /></el-icon>
            <span>{{ $t('apitest.ltStop') }}</span>
          </el-button>
          <el-button type="primary" @click="close">{{ $t('apitest.close') }}</el-button>
        </template>
      </div>
    </template>
  </el-dialog>
</template>

<script setup>
import { computed, onBeforeUnmount, ref, watch } from 'vue'
import { ElMessage } from 'element-plus'
import { VideoPlay, VideoPause, Download } from '@element-plus/icons-vue'
import { t } from '../../utils/i18n'
import { errMsg } from '../../utils/errMsg'
import { buildPayload, buildUrl, formatDuration, formatBytes } from './store'
import { startApiLoadTest, getApiLoadStatus, stopApiLoadTest } from '../../api/apitest'

const props = defineProps({
  modelValue: { type: Boolean, default: false },
  request: { type: Object, default: null }
})
const emit = defineEmits(['update:modelValue'])

const concurrency = ref(10)
const rampSec = ref(0)
const targetRps = ref(0)
const total = ref(20)
const durationSec = ref(0)
const timeoutSec = ref(30)
const expectStatus = ref('2xx')
const expectBody = ref('')
const followRedirects = ref(true)

const starting = ref(false)
const stopping = ref(false)
const job = ref(null)
const jobId = ref('')
let pollTimer = 0
let polling = false

const PRESETS = [
  {
    id: 'smoke',
    label: () => t('apitest.ltPresetSmoke'),
    apply: () => {
      concurrency.value = 10
      rampSec.value = 0
      targetRps.value = 0
      total.value = 20
      durationSec.value = 0
    }
  },
  {
    id: 'standard',
    label: () => t('apitest.ltPresetStandard'),
    apply: () => {
      concurrency.value = 50
      rampSec.value = 5
      targetRps.value = 0
      total.value = 0
      durationSec.value = 30
    }
  },
  {
    id: 'stress',
    label: () => t('apitest.ltPresetStress'),
    apply: () => {
      concurrency.value = 100
      rampSec.value = 10
      targetRps.value = 0
      total.value = 0
      durationSec.value = 30
    }
  }
]
const applyPreset = (p) => {
  p.apply()
  expectStatus.value = expectStatus.value || '2xx'
}

const targetUrl = computed(() => buildUrl(props.request?.url, props.request?.params))
const rpsText = computed(() => {
  const n = Number(job.value?.rps || 0)
  return n ? n.toFixed(2) : '0.00'
})
const progress = computed(() => {
  const j = job.value
  if (!j) return 0
  if (j.total > 0) return Math.min(100, Math.round(((j.completed || 0) / j.total) * 100))
  if (j.durationMs > 0) return Math.min(100, Math.round(((j.elapsedMs || 0) / j.durationMs) * 100))
  return 0
})
const timeline = computed(() => {
  const list = Array.isArray(job.value?.timeline) ? job.value.timeline : []
  return list.slice(-60)
})
const barMax = computed(() => {
  let max = 0
  for (const p of timeline.value) max = Math.max(max, Number(p.count) || 0)
  return Math.max(1, max)
})
const barHeight = (count) => `${Math.max(2, Math.round(((Number(count) || 0) / barMax.value) * 100))}%`
const histMax = computed(() => {
  let max = 0
  for (const b of job.value?.histogram || []) max = Math.max(max, Number(b.count) || 0)
  return Math.max(1, max)
})
const histWidth = (count) => {
  const n = Number(count) || 0
  if (!n) return '0%'
  return `${Math.max(2, Math.round((n / histMax.value) * 100))}%`
}
const statCards = computed(() => {
  const j = job.value
  if (!j) return []
  const badCard = (n) => (n > 0 ? 'is-bad' : '')
  return [
    { key: 'completed', label: t('apitest.ltCompleted'), value: String(j.completed ?? 0), cls: 'lt-completed', cardCls: '' },
    { key: 'success', label: t('apitest.ltSuccess'), value: String(j.success ?? 0), cls: 'lt-success', cardCls: 'is-ok' },
    { key: 'failed', label: t('apitest.ltFailed'), value: String(j.failed ?? 0), cls: 'lt-failed', cardCls: badCard(j.failed || 0) },
    { key: 'assert', label: t('apitest.ltAssertFailed'), value: String(j.assertFailed ?? 0), cls: 'lt-assert-failed', cardCls: badCard(j.assertFailed || 0) },
    { key: 'rps', label: t('apitest.ltRps'), value: rpsText.value, cls: 'lt-rps', cardCls: '' },
    { key: 'elapsed', label: t('apitest.ltElapsed'), value: formatDuration(j.elapsedMs), cls: '', cardCls: '' },
    { key: 'bytes', label: t('apitest.ltTotalBytes'), value: formatBytes(j.totalBytes || 0), cls: 'lt-total-bytes', cardCls: '' },
    { key: 'concurrency', label: t('apitest.ltConcurrency'), value: String(j.concurrency ?? '-'), cls: '', cardCls: '' },
    { key: 'min', label: t('apitest.ltMin'), value: `${j.minMs} ms`, cls: '', cardCls: '' },
    { key: 'avg', label: t('apitest.ltAvg'), value: `${j.avgMs} ms`, cls: '', cardCls: '' },
    { key: 'max', label: t('apitest.ltMax'), value: `${j.maxMs} ms`, cls: '', cardCls: '' },
    { key: 'p50', label: t('apitest.ltP50'), value: `${j.p50Ms} ms`, cls: '', cardCls: '' },
    { key: 'p90', label: t('apitest.ltP90'), value: `${j.p90Ms} ms`, cls: '', cardCls: '' },
    { key: 'p95', label: t('apitest.ltP95'), value: `${j.p95Ms} ms`, cls: '', cardCls: '' },
    { key: 'p99', label: t('apitest.ltP99'), value: `${j.p99Ms} ms`, cls: '', cardCls: '' },
    { key: 'targetRps', label: t('apitest.ltTargetRps'), value: j.targetRps ? String(j.targetRps) : t('apitest.ltUnlimited'), cls: '', cardCls: '' }
  ]
})

const stateText = computed(() => {
  const j = job.value
  if (!j) return ''
  if (j.running) return j.stopped || stopping.value ? t('apitest.ltStopping') : t('apitest.ltRunning')
  return j.stopped ? t('apitest.ltStopped') : t('apitest.ltDone')
})
const stateClass = computed(() => {
  const j = job.value
  if (!j) return ''
  if (j.running) return j.stopped || stopping.value ? 'is-stopping' : 'is-running'
  return j.stopped ? 'is-stopped' : 'is-done'
})

const statusClass = (code) => {
  if (code === 'ERR') return 'is-bad'
  const n = Number(code)
  if (n >= 200 && n < 300) return 'is-ok'
  if (n >= 300 && n < 400) return 'is-warn'
  return 'is-bad'
}

const clearTimer = () => {
  if (pollTimer) {
    clearTimeout(pollTimer)
    pollTimer = 0
  }
}

const poll = async () => {
  const id = jobId.value
  if (!id || polling) return
  polling = true
  try {
    const st = await getApiLoadStatus(id)
    if (id !== jobId.value) return
    job.value = st
    if (st && st.running) {
      clearTimer()
      pollTimer = setTimeout(poll, 400)
    } else {
      stopping.value = false
    }
  } catch (e) {
    if (id === jobId.value) {
      clearTimer()
      stopping.value = false
      if (job.value) job.value = { ...job.value, running: false }
      ElMessage.error(errMsg(e) || t('apitest.ltStatusFail'))
    }
  } finally {
    polling = false
  }
}

const start = async () => {
  if (!props.request || !String(props.request.url || '').trim()) {
    ElMessage.warning(t('apitest.ltNeedTarget'))
    return
  }
  const totalNum = Math.max(0, Math.floor(Number(total.value) || 0))
  const durSec = Math.max(0, Number(durationSec.value) || 0)
  if (totalNum <= 0 && durSec <= 0) {
    ElMessage.warning(t('apitest.ltNeedLimit'))
    return
  }
  const conc = Math.min(100, Math.max(1, Math.floor(Number(concurrency.value) || 1)))
  const timeoutMs = Math.round(Math.min(300, Math.max(1, Number(timeoutSec.value) || 30)) * 1000)
  const rampMs = Math.round(Math.min(600, Math.max(0, Number(rampSec.value) || 0)) * 1000)
  const rps = Math.min(100000, Math.max(0, Math.floor(Number(targetRps.value) || 0)))
  const payload = {
    ...buildPayload(props.request),
    concurrency: conc,
    total: totalNum,
    durationMs: Math.round(durSec * 1000),
    rampMs,
    targetRps: rps,
    expectStatus: String(expectStatus.value || '').trim(),
    expectBody: String(expectBody.value || ''),
    timeoutMs,
    followRedirects: !!followRedirects.value
  }
  starting.value = true
  try {
    const res = await startApiLoadTest(payload)
    if (!res?.id) throw new Error(t('apitest.ltStartFail', { msg: 'no job id' }))
    jobId.value = res.id
    job.value = {
      running: true,
      stopped: false,
      elapsedMs: 0,
      completed: 0,
      success: 0,
      failed: 0,
      assertFailed: 0,
      rps: 0,
      minMs: 0,
      maxMs: 0,
      avgMs: 0,
      p50Ms: 0,
      p90Ms: 0,
      p95Ms: 0,
      p99Ms: 0,
      total: totalNum,
      durationMs: payload.durationMs,
      concurrency: conc,
      rampMs,
      targetRps: rps,
      expectStatus: payload.expectStatus,
      expectBody: payload.expectBody,
      totalBytes: 0,
      timeline: [],
      histogram: [],
      statuses: [],
      errors: []
    }
    stopping.value = false
    poll()
  } catch (e) {
    ElMessage.error(t('apitest.ltStartFail', { msg: errMsg(e) }))
  } finally {
    starting.value = false
  }
}

const stop = async () => {
  const id = jobId.value
  if (!id || stopping.value) return
  stopping.value = true
  try {
    const st = await stopApiLoadTest(id)
    if (id === jobId.value && st) {
      job.value = st
      clearTimer()
      if (st.running) pollTimer = setTimeout(poll, 300)
      else stopping.value = false
    }
  } catch (e) {
    stopping.value = false
    ElMessage.error(errMsg(e))
  }
}

const reset = () => {
  clearTimer()
  jobId.value = ''
  job.value = null
  stopping.value = false
  polling = false
}

const exportReport = () => {
  const j = job.value
  if (!j) return
  const report = {
    tool: 'dbmind-apitest-load',
    exportedAt: new Date().toISOString(),
    jobId: jobId.value,
    target: { method: props.request?.method, url: targetUrl.value },
    config: {
      concurrency: j.concurrency,
      rampMs: j.rampMs,
      targetRps: j.targetRps,
      total: j.total,
      durationMs: j.durationMs,
      expectStatus: j.expectStatus,
      expectBody: j.expectBody
    },
    summary: j
  }
  try {
    const blob = new Blob([JSON.stringify(report, null, 2)], { type: 'application/json' })
    const url = URL.createObjectURL(blob)
    const a = document.createElement('a')
    a.href = url
    a.download = `loadtest-${jobId.value || 'report'}.json`
    document.body.appendChild(a)
    a.click()
    a.remove()
    setTimeout(() => URL.revokeObjectURL(url), 1000)
    ElMessage.success(t('apitest.ltExported'))
  } catch (e) {
    ElMessage.error(errMsg(e))
  }
}

const close = () => emit('update:modelValue', false)

const cleanup = () => {
  clearTimer()
  const id = jobId.value
  if (id && (job.value?.running || stopping.value)) stopApiLoadTest(id).catch(() => {})
  jobId.value = ''
  job.value = null
  stopping.value = false
  polling = false
}

watch(() => props.modelValue, (open) => {
  if (!open) cleanup()
})

onBeforeUnmount(cleanup)
</script>

<style scoped>
:global(.el-dialog.lt-dialog) { display: flex; flex-direction: column; overflow: hidden; }
:global(.el-overlay-dialog .el-dialog.lt-dialog > .el-dialog__body) {
  flex: 1 1 auto; min-height: 0; display: flex; flex-direction: column; overflow: hidden;
}
.lt-target {
  flex: none;
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 8px 10px;
  margin-bottom: 12px;
  border-radius: 8px;
  background: var(--dc-bg-input);
  border: 1px solid var(--dc-border);
}
.lt-url {
  min-width: 0;
  flex: 1;
  font-size: 13px;
  color: var(--dc-text);
  font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.method-tag {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  flex-shrink: 0;
  height: 18px;
  min-width: 44px;
  padding: 0 5px;
  border-radius: 4px;
  font-size: 10.5px;
  font-weight: 700;
  letter-spacing: .2px;
  font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
  background: var(--dc-bg-soft);
  color: var(--dc-text-dim);
}
.method-tag[data-method="GET"] { color: var(--dc-success); background: rgba(61, 220, 151, .14); }
.method-tag[data-method="POST"] { color: #f5b34d; background: rgba(245, 179, 77, .16); }
.method-tag[data-method="PUT"] { color: #a78bfa; background: rgba(167, 139, 250, .16); }
.method-tag[data-method="DELETE"] { color: var(--dc-danger); background: rgba(255, 97, 97, .15); }
.method-tag[data-method="PATCH"] { color: #22d3ee; background: rgba(34, 211, 238, .14); }

.lt-setup { flex: 1 1 auto; min-height: 0; overflow-y: auto; overflow-x: hidden; padding-right: 2px; }
.lt-presets { display: flex; align-items: center; flex-wrap: wrap; gap: 6px; margin-bottom: 12px; }
.lt-presets-label { font-size: 12.5px; color: var(--dc-text-dim); }
.lt-preset {
  height: 26px; padding: 0 11px;
  border: 1px solid var(--dc-border); border-radius: 999px;
  background: var(--dc-bg-input); color: var(--dc-text-dim);
  font-family: inherit; font-size: 12px; cursor: pointer;
  transition: all .15s;
}
.lt-preset:hover { color: var(--dc-primary); border-color: var(--dc-primary-light); background: var(--dc-primary-wash); }
.lt-form {
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  gap: 12px 16px;
}
.lt-field { display: flex; flex-direction: column; gap: 5px; min-width: 0; }
.lt-field label { font-size: 12.5px; color: var(--dc-text-dim); }
.lt-field :deep(.el-input-number) { width: 100%; }
.lt-field :deep(.el-input__wrapper) {
  background: var(--dc-bg-input);
  box-shadow: inset 0 0 0 1px var(--dc-border);
  border-radius: 7px;
}
.lt-field-switch { flex-direction: row; align-items: center; justify-content: space-between; padding-top: 20px; }
.lt-tip { font-size: 11.5px; color: var(--dc-text-weak); line-height: 1.4; }

.lt-result { flex: 1 1 auto; min-height: 0; overflow-y: auto; overflow-x: hidden; padding-right: 2px; }
.lt-state-line { display: flex; align-items: center; flex-wrap: wrap; gap: 8px 10px; margin-bottom: 8px; }
.lt-badge {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  padding: 3px 10px;
  border-radius: 999px;
  font-size: 12.5px;
  font-weight: 600;
  background: var(--dc-bg-soft);
  color: var(--dc-text-dim);
  flex-shrink: 0;
}
.lt-dot { width: 6px; height: 6px; border-radius: 50%; background: currentColor; }
.lt-badge.is-running { color: var(--dc-primary); background: var(--dc-primary-wash); }
.lt-badge.is-running .lt-dot { animation: lt-pulse 1s ease-in-out infinite; }
.lt-badge.is-stopping { color: var(--dc-warning); background: var(--dc-warn-wash); }
.lt-badge.is-done { color: var(--dc-success); background: rgba(61, 220, 151, .12); }
.lt-badge.is-stopped { color: var(--dc-warning); background: var(--dc-warn-wash); }
@keyframes lt-pulse {
  0%, 100% { opacity: 1; }
  50% { opacity: .3; }
}
.lt-progress-text { font-size: 12.5px; color: var(--dc-text-dim); font-variant-numeric: tabular-nums; flex-shrink: 0; }
.lt-config-summary { font-size: 11.5px; color: var(--dc-text-weak); line-height: 1.5; }
.lt-progress { margin-bottom: 10px; }
.lt-progress :deep(.el-progress-bar__outer) { background: var(--dc-bg-soft); }

.lt-stats {
  display: grid;
  grid-template-columns: repeat(4, minmax(0, 1fr));
  gap: 7px;
  margin-bottom: 10px;
}
.lt-stat {
  display: flex;
  flex-direction: column;
  gap: 2px;
  padding: 6px 9px;
  border-radius: 8px;
  background: var(--dc-bg-input);
  border: 1px solid var(--dc-border-soft);
  min-width: 0;
}
.lt-stat-label { font-size: 11px; color: var(--dc-text-dim); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
.lt-stat-value { font-size: 14px; font-weight: 600; color: var(--dc-text-strong); font-variant-numeric: tabular-nums; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
.lt-stat.is-ok .lt-stat-value { color: var(--dc-success); }
.lt-stat.is-bad .lt-stat-value { color: var(--dc-danger); }

.lt-charts { display: grid; grid-template-columns: 1fr 1fr; gap: 10px; margin-bottom: 10px; }
.lt-chart {
  min-width: 0;
  padding: 8px 10px;
  border-radius: 8px;
  background: var(--dc-bg-input);
  border: 1px solid var(--dc-border-soft);
}
.lt-chart-head {
  display: flex; align-items: center; justify-content: space-between;
  font-size: 12px; color: var(--dc-text-dim); margin-bottom: 6px;
}
.lt-chart-sub { font-size: 10.5px; color: var(--dc-text-weak); font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace; }
.lt-chart-empty { height: 78px; display: flex; align-items: center; justify-content: center; font-size: 12px; color: var(--dc-text-weak); }
.lt-bars-wrap { display: flex; flex-direction: column; gap: 4px; }
.lt-bars { height: 76px; display: flex; align-items: flex-end; gap: 2px; padding: 0 2px; border-bottom: 1px solid var(--dc-border); }
.lt-bar-col { flex: 1 1 0; min-width: 2px; max-width: 22px; height: 100%; display: flex; align-items: flex-end; }
.lt-bar {
  width: 100%;
  min-height: 2px;
  border-radius: 2px 2px 0 0;
  background: linear-gradient(180deg, var(--dc-primary-light), var(--dc-primary));
  opacity: .85;
  transition: height .25s ease;
}
.lt-bar-col:hover .lt-bar { opacity: 1; }
.lt-bars-axis { display: flex; justify-content: space-between; font-size: 10px; color: var(--dc-text-weak); font-variant-numeric: tabular-nums; }
.lt-hist { display: flex; flex-direction: column; gap: 4px; }
.lt-hist-row { display: flex; align-items: center; gap: 6px; height: 16px; }
.lt-hist-label { flex: 0 0 66px; font-size: 10.5px; color: var(--dc-text-dim); text-align: right; font-variant-numeric: tabular-nums; }
.lt-hist-track { flex: 1; height: 8px; border-radius: 4px; background: var(--dc-bg-soft); overflow: hidden; }
.lt-hist-fill { height: 100%; border-radius: 4px; background: linear-gradient(90deg, var(--dc-primary), var(--dc-primary-light)); transition: width .25s ease; }
.lt-hist-count { flex: 0 0 44px; font-size: 10.5px; color: var(--dc-text); font-variant-numeric: tabular-nums; text-align: right; }

.lt-section { margin-top: 10px; }
.lt-section-title { font-size: 12px; color: var(--dc-text-dim); margin-bottom: 5px; }
.lt-dist { display: flex; flex-wrap: wrap; gap: 6px; }
.lt-dist-item {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  padding: 3px 9px;
  border-radius: 6px;
  font-size: 12px;
  font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
  background: var(--dc-bg-soft);
  color: var(--dc-text);
}
.lt-dist-item.is-ok { color: var(--dc-success); background: rgba(61, 220, 151, .12); }
.lt-dist-item.is-warn { color: var(--dc-warning); background: var(--dc-warn-wash); }
.lt-dist-item.is-bad { color: var(--dc-danger); background: rgba(255, 97, 97, .12); }
.lt-err-row {
  display: flex;
  align-items: flex-start;
  gap: 8px;
  padding: 4px 8px;
  border-radius: 6px;
  background: rgba(255, 97, 97, .08);
  font-size: 12px;
  color: var(--dc-text);
  margin-bottom: 4px;
}
.lt-err-time { flex-shrink: 0; color: var(--dc-text-dim); font-variant-numeric: tabular-nums; }
.lt-err-text { min-width: 0; word-break: break-all; }

.lt-foot { display: flex; justify-content: flex-end; gap: 8px; }
.lt-foot .el-button + .el-button { margin-left: 0; }

@media (max-width: 720px) {
  .lt-form { grid-template-columns: repeat(2, minmax(0, 1fr)); }
  .lt-charts { grid-template-columns: 1fr; }
  .lt-stats { grid-template-columns: repeat(3, minmax(0, 1fr)); }
}
</style>
