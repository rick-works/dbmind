<template>
  <el-dialog
    :model-value="modelValue"
    :title="$t('apitest.runTitle')"
    width="920px"
    top="6vh"
    append-to-body
    :close-on-click-modal="!running"
    class="run-dialog"
    @update:model-value="onVisible"
  >
    <div class="run-body">
      <div class="run-head">
        <div class="run-scope">
          <span class="run-scope-name">{{ scopeName || $t('apitest.runAll') }}</span>
          <span class="run-scope-meta">{{ $t('apitest.runMeta', { n: metaCount, env: envName }) }}</span>
        </div>
        <div v-if="phase !== 'select'" class="run-stats">
          <span class="run-stat"><b>{{ done }}</b> / {{ total }}</span>
          <span class="run-stat is-ok"><b>{{ passed }}</b> {{ $t('apitest.runPassed') }}</span>
          <span class="run-stat is-bad"><b>{{ failed }}</b> {{ $t('apitest.runFailed') }}</span>
          <span class="run-stat">{{ $t('apitest.ltElapsed') }} <b>{{ elapsedText }}</b></span>
        </div>
      </div>

      <template v-if="phase === 'select'">
        <div class="run-pick-bar">
          <el-checkbox
            :model-value="allPicked"
            :indeterminate="partPicked"
            class="run-pick-all"
            @change="toggleAll"
          >{{ $t('apitest.runSelectAll') }}</el-checkbox>
          <span class="run-pick-count">{{ $t('apitest.runPicked', { n: selectedCount, total: requests.length }) }}</span>
        </div>
        <div class="run-list">
          <div
            v-for="(req, i) in requests"
            :key="req.id || i"
            class="run-pick-row"
            :class="{ 'is-picked': picked[i] }"
            @click="togglePick($event, i)"
          >
            <el-checkbox
              :model-value="picked[i]"
              class="run-pick-check"
              @click.stop
              @change="(v) => setPick(i, v)"
            />
            <span class="run-idx">{{ i + 1 }}</span>
            <span class="method-tag" :data-method="String(req.method || 'GET').toUpperCase()">{{ String(req.method || 'GET').toUpperCase() }}</span>
            <span class="run-name" :title="req.url">{{ req.name || req.url }}</span>
            <span class="run-url" :title="req.url">{{ req.url }}</span>
          </div>
        </div>
      </template>

      <template v-else>
        <el-progress
          :percentage="percent"
          :status="running ? undefined : (failed ? 'exception' : 'success')"
          :stroke-width="6"
          class="run-progress"
        />

        <div ref="listRef" class="run-list">
          <div
            v-for="(r, i) in results"
            :key="r.uid"
            class="run-row"
            :class="{ 'is-pass': r.pass, 'is-fail': !r.pass, 'is-running': r.pending }"
          >
            <div class="run-row-head">
              <span class="run-idx">{{ i + 1 }}</span>
              <span class="method-tag" :data-method="r.method">{{ r.method }}</span>
              <span class="run-name" :title="r.url">{{ r.name || r.url }}</span>
              <span class="run-url" :title="r.url">{{ r.url }}</span>
              <span v-if="r.pending" class="run-pending">{{ $t('apitest.sending') }}</span>
              <template v-else>
                <span class="run-code" :class="codeClass(r.status)">{{ r.ok ? (r.status || '—') : 'ERR' }}</span>
                <span class="run-time">{{ r.timeMs }} ms</span>
                <span class="run-verdict" :class="r.pass ? 'is-pass' : 'is-fail'">
                  <el-icon><CircleCheckFilled v-if="r.pass" /><CircleCloseFilled v-else /></el-icon>
                  {{ r.pass ? $t('apitest.runPassed') : $t('apitest.runFailed') }}
                </span>
              </template>
            </div>
            <div v-if="!r.pending && r.error" class="run-error">{{ r.error }}</div>
            <div v-if="!r.pending && r.assertions && r.assertions.length" class="run-asserts">
              <span
                v-for="a in r.assertions"
                :key="a.uid"
                class="run-assert"
                :class="a.pass ? 'is-pass' : 'is-fail'"
                :title="assertTitle(a)"
              >
                <el-icon><CircleCheckFilled v-if="a.pass" /><CircleCloseFilled v-else /></el-icon>
                <span>{{ assertLabel(a) }}</span>
                <span class="run-assert-actual">{{ a.actual }}</span>
              </span>
            </div>
            <div v-if="!r.pending && r.extracts && r.extracts.length" class="run-extracts">
              <span v-for="ex in r.extracts" :key="ex.uid" class="run-extract" :class="{ 'is-miss': !ex.ok }">
                {{ ex.varName }} = {{ ex.ok ? ex.value : $t('apitest.assertMissing') }}
              </span>
            </div>
          </div>
        </div>
      </template>
    </div>
    <template #footer>
      <template v-if="phase === 'select'">
        <el-button @click="close">{{ $t('apitest.cancel') }}</el-button>
        <el-button type="primary" class="run-start-picked" :disabled="!selectedCount" @click="startPicked">
          {{ $t('apitest.runSelected', { n: selectedCount }) }}
        </el-button>
      </template>
      <template v-else>
        <el-button v-if="running" type="danger" plain class="run-stop" @click="stop">{{ $t('apitest.ltStop') }}</el-button>
        <template v-else>
          <el-button class="run-reselect" @click="backToSelect">{{ $t('apitest.runReselect') }}</el-button>
          <el-button class="run-again" :disabled="!activeRequests.length" @click="start">{{ $t('apitest.runAgain') }}</el-button>
        </template>
        <el-button type="primary" @click="close">{{ $t('apitest.close') }}</el-button>
      </template>
    </template>
  </el-dialog>
</template>

<script setup>
import { computed, nextTick, onBeforeUnmount, ref, watch } from 'vue'
import { CircleCheckFilled, CircleCloseFilled } from '@element-plus/icons-vue'
import { t } from '../../utils/i18n'
import { errMsg } from '../../utils/errMsg'
import { sendApiRequest } from '../../api/apitest'
import {
  buildPayload, evaluateAssertions, runExtractions, activeEnvironment, formatDuration
} from './store'

const props = defineProps({
  modelValue: { type: Boolean, default: false },
  requests: { type: Array, default: () => [] },
  scopeName: { type: String, default: '' }
})
const emit = defineEmits(['update:modelValue'])

const results = ref([])
const running = ref(false)
const stopped = ref(false)
const startedAt = ref(0)
const nowTick = ref(Date.now())
const listRef = ref(null)
const phase = ref('select')
const picked = ref([])
const activeRequests = ref([])
let tickTimer = 0
let runSeq = 0

const total = computed(() => activeRequests.value.length)
const metaCount = computed(() => (phase.value === 'select' ? props.requests.length : total.value))
const selectedCount = computed(() => picked.value.filter(Boolean).length)
const allPicked = computed(() => picked.value.length > 0 && picked.value.every(Boolean))
const partPicked = computed(() => selectedCount.value > 0 && !allPicked.value)
const done = computed(() => results.value.filter((r) => !r.pending).length)
const passed = computed(() => results.value.filter((r) => !r.pending && r.pass).length)
const failed = computed(() => results.value.filter((r) => !r.pending && !r.pass).length)
const percent = computed(() => (total.value ? Math.round((done.value / total.value) * 100) : 0))
const elapsedText = computed(() => formatDuration(Math.max(0, (running.value ? nowTick.value : (results.value.at(-1)?.at || nowTick.value)) - startedAt.value)))
const envName = computed(() => activeEnvironment()?.name || '')

const codeClass = (code) => {
  const n = Number(code || 0)
  if (n >= 200 && n < 300) return 'is-ok'
  if (n >= 300 && n < 400) return 'is-warn'
  return 'is-bad'
}

const assertLabel = (a) => {
  const type = a.type || ''
  if (type === 'status') return `${t('apitest.assertStatus')} ${a.expected || '2xx/3xx'}`
  if (type === 'time') return `${t('apitest.assertTime')} ≤ ${a.expected} ms`
  if (type === 'body') return `${t('apitest.assertBody')} ${a.expected}`
  if (type === 'jsonPath') return `${t('apitest.assertJsonPath')} ${a.expr}${a.expected ? ` = ${a.expected}` : ''}`
  if (type === 'header') return `${t('apitest.assertHeader')} ${a.expr}${a.expected ? ` ⊃ ${a.expected}` : ''}`
  return type
}
const assertTitle = (a) => `${assertLabel(a)} · ${t('apitest.assertActual')}: ${a.actual}`

const reset = () => {
  results.value = activeRequests.value.map((req, i) => ({
    uid: `${req.id}-${i}`,
    name: req.name || '',
    method: String(req.method || 'GET').toUpperCase(),
    url: req.url || '',
    pending: true,
    ok: true,
    pass: false,
    status: 0,
    timeMs: 0,
    error: '',
    assertions: [],
    extracts: [],
    at: 0
  }))
}

const scrollToActive = async () => {
  await nextTick()
  const list = listRef.value
  if (!list) return
  const active = list.querySelector('.run-row.is-running')
  if (active && list.scrollHeight > list.clientHeight) {
    list.scrollTop = Math.max(0, active.offsetTop - list.clientHeight / 2)
  }
}

const start = async () => {
  stopTimer()
  runSeq += 1
  const mySeq = runSeq
  stopped.value = false
  running.value = true
  startedAt.value = Date.now()
  nowTick.value = startedAt.value
  reset()
  tickTimer = setInterval(() => { nowTick.value = Date.now() }, 500)
  for (let i = 0; i < activeRequests.value.length; i++) {
    if (stopped.value || mySeq !== runSeq) break
    const req = activeRequests.value[i]
    const row = results.value[i]
    if (!row) continue
    row.pending = true
    scrollToActive()
    const payload = buildPayload(req)
    let res
    try {
      res = await sendApiRequest(payload)
    } catch (e) {
      res = { ok: false, status: 0, statusText: '', timeMs: 0, size: 0, headers: [], body: '', error: errMsg(e) }
    }
    if (mySeq !== runSeq) return
    if (!res || typeof res !== 'object') res = { ok: false, error: 'no response' }
    const assertions = evaluateAssertions(req.assertions, res)
    const extracts = runExtractions(req.extractions, res)
    const hasAsserts = assertions.length > 0
    const statusPass = res.ok !== false && Number(res.status) >= 200 && Number(res.status) < 400
    row.pending = false
    row.ok = res.ok !== false
    row.status = Number(res.status || 0)
    row.timeMs = Number(res.timeMs || 0)
    row.error = res.error || ''
    row.assertions = assertions
    row.extracts = extracts
    row.pass = hasAsserts ? assertions.every((a) => a.pass) : statusPass
    row.at = Date.now()
  }
  if (mySeq === runSeq) {
    running.value = false
    nowTick.value = Date.now()
    stopTimer()
  }
}

const setPick = (i, v) => {
  picked.value[i] = !!v
}

const togglePick = (ev, i) => {
  if (ev?.target?.closest?.('.el-checkbox')) return
  picked.value[i] = !picked.value[i]
}

const toggleAll = (v) => {
  picked.value = picked.value.map(() => !!v)
}

const startPicked = () => {
  const chosen = props.requests.filter((_, i) => picked.value[i])
  if (!chosen.length) return
  activeRequests.value = chosen
  phase.value = 'result'
  start()
}

const backToSelect = () => {
  if (running.value) stop()
  runSeq += 1
  stopTimer()
  results.value = []
  running.value = false
  phase.value = 'select'
}

const stop = () => {
  stopped.value = true
  running.value = false
  nowTick.value = Date.now()
  for (const r of results.value) {
    if (r.pending) {
      r.pending = false
      r.ok = false
      r.pass = false
      r.error = t('apitest.runStoppedRow')
      r.at = Date.now()
    }
  }
  stopTimer()
}

const stopTimer = () => {
  if (tickTimer) { clearInterval(tickTimer); tickTimer = 0 }
}

const close = () => {
  if (running.value) stop()
  emit('update:modelValue', false)
}

const onVisible = (v) => {
  if (!v && running.value) stop()
  emit('update:modelValue', v)
}

watch(() => props.modelValue, (open) => {
  if (open) {
    runSeq += 1
    stopTimer()
    phase.value = 'select'
    picked.value = props.requests.map(() => true)
    activeRequests.value = props.requests.slice()
    results.value = []
    running.value = false
    stopped.value = false
    startedAt.value = 0
    nowTick.value = Date.now()
  } else if (running.value) {
    stop()
  }
})

onBeforeUnmount(() => {
  runSeq += 1
  stopTimer()
})
</script>

<style scoped>
:global(.el-dialog.run-dialog) { display: flex; flex-direction: column; overflow: hidden; }
:global(.el-overlay-dialog .el-dialog.run-dialog > .el-dialog__body) {
  flex: 1 1 auto; min-height: 0; display: flex; flex-direction: column; overflow: hidden;
}
.run-body { flex: 1 1 auto; min-height: 0; display: flex; flex-direction: column; gap: 10px; }
.run-head { display: flex; align-items: center; justify-content: space-between; gap: 12px; flex-wrap: wrap; }
.run-scope { display: flex; align-items: baseline; gap: 8px; min-width: 0; }
.run-scope-name { font-size: 13.5px; font-weight: 600; color: var(--dc-text-strong); }
.run-scope-meta { font-size: 12px; color: var(--dc-text-dim); }
.run-stats { display: flex; align-items: center; gap: 14px; font-size: 12px; color: var(--dc-text-dim); }
.run-stat b { color: var(--dc-text); font-weight: 700; font-variant-numeric: tabular-nums; margin-left: 2px; }
.run-stat.is-ok b { color: var(--dc-success); }
.run-stat.is-bad b { color: var(--dc-danger); }
.run-progress { flex-shrink: 0; }
.run-pick-bar { flex-shrink: 0; display: flex; align-items: center; justify-content: space-between; gap: 10px; padding: 2px 2px 0; }
.run-pick-all { height: auto; margin-right: 0; }
.run-pick-all :deep(.el-checkbox__label) { font-size: 12.5px; color: var(--dc-text); font-weight: 600; }
.run-pick-count { font-size: 12px; color: var(--dc-text-dim); font-variant-numeric: tabular-nums; }
.run-pick-row {
  flex-shrink: 0;
  display: flex; align-items: center; gap: 8px; min-width: 0;
  border: 1px solid var(--dc-border); border-radius: 8px; padding: 7px 10px;
  background: var(--dc-bg-card); cursor: pointer;
  transition: border-color .15s, background .15s;
}
.run-pick-row:hover { background: var(--dc-bg-hover); border-color: var(--dc-border-hover); }
.run-pick-row.is-picked { border-color: var(--dc-primary-light); background: var(--dc-primary-wash); }
.run-pick-check { flex-shrink: 0; height: auto; margin-right: 0; }

.run-list { flex: 1; min-height: 120px; overflow-y: auto; display: flex; flex-direction: column; gap: 6px; padding-right: 2px; }
.run-row {
  border: 1px solid var(--dc-border); border-radius: 8px; padding: 7px 10px;
  background: var(--dc-bg-card); display: flex; flex-direction: column; gap: 5px;
  transition: border-color .15s;
}
.run-row.is-running { border-color: var(--dc-primary-light); }
.run-row.is-pass { border-left: 3px solid var(--dc-success); }
.run-row.is-fail { border-left: 3px solid var(--dc-danger); }
.run-row-head { display: flex; align-items: center; gap: 7px; min-width: 0; }
.run-idx { width: 18px; flex-shrink: 0; font-size: 11px; color: var(--dc-text-weak); text-align: right; font-variant-numeric: tabular-nums; }
.method-tag {
  display: inline-flex; align-items: center; justify-content: center; flex-shrink: 0;
  height: 18px; min-width: 44px; padding: 0 5px; border-radius: 4px;
  font-size: 10.5px; font-weight: 700; letter-spacing: .2px;
  font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
  background: var(--dc-bg-soft); color: var(--dc-text-dim);
}
.method-tag[data-method="GET"] { color: var(--dc-success); background: rgba(61, 220, 151, .14); }
.method-tag[data-method="POST"] { color: #f5b34d; background: rgba(245, 179, 77, .16); }
.method-tag[data-method="PUT"] { color: #a78bfa; background: rgba(167, 139, 250, .16); }
.method-tag[data-method="DELETE"] { color: var(--dc-danger); background: rgba(255, 97, 97, .15); }
.method-tag[data-method="PATCH"] { color: #22d3ee; background: rgba(34, 211, 238, .14); }
.run-name { font-size: 13px; color: var(--dc-text); flex-shrink: 0; max-width: 220px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.run-url { flex: 1; min-width: 0; font-size: 11.5px; color: var(--dc-text-dim); font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.run-pending { font-size: 11.5px; color: var(--dc-primary); flex-shrink: 0; }
.run-code { font-size: 12px; font-weight: 700; font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace; flex-shrink: 0; }
.run-code.is-ok { color: var(--dc-success); }
.run-code.is-warn { color: var(--dc-warning); }
.run-code.is-bad { color: var(--dc-danger); }
.run-time { font-size: 11.5px; color: var(--dc-text-dim); flex-shrink: 0; font-variant-numeric: tabular-nums; min-width: 58px; text-align: right; }
.run-verdict { display: inline-flex; align-items: center; gap: 3px; font-size: 11.5px; font-weight: 600; flex-shrink: 0; }
.run-verdict.is-pass { color: var(--dc-success); }
.run-verdict.is-fail { color: var(--dc-danger); }
.run-verdict .el-icon { font-size: 13px; }
.run-error { font-size: 12px; color: var(--dc-danger); padding-left: 25px; word-break: break-all; }
.run-asserts { display: flex; flex-wrap: wrap; gap: 5px; padding-left: 25px; }
.run-assert {
  display: inline-flex; align-items: center; gap: 4px; max-width: 100%;
  padding: 2px 7px; border-radius: 5px; font-size: 11.5px;
  background: var(--dc-bg-soft); border: 1px solid var(--dc-border);
}
.run-assert.is-pass { color: var(--dc-success); border-color: rgba(61, 220, 151, .3); }
.run-assert.is-fail { color: var(--dc-danger); border-color: rgba(255, 97, 97, .35); }
.run-assert .el-icon { font-size: 12px; flex-shrink: 0; }
.run-assert > span { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.run-assert-actual { color: var(--dc-text-dim); margin-left: 2px; }
.run-extracts { display: flex; flex-wrap: wrap; gap: 5px; padding-left: 25px; }
.run-extract {
  font-size: 11px; font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
  color: var(--dc-primary); background: var(--dc-primary-wash); border-radius: 4px; padding: 1px 6px;
  max-width: 100%; overflow: hidden; text-overflow: ellipsis; white-space: nowrap;
}
.run-extract.is-miss { color: var(--dc-warning); background: var(--dc-warn-wash); }
</style>
