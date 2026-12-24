<template>
  <div class="capture-view">
    <div class="cap-controls">
      <div class="cap-row">
        <span class="cap-port-label">{{ $t('apitest.capturePort') }}</span>
        <el-input-number
          v-model="port"
          :min="1"
          :max="65535"
          :step="1"
          :controls="false"
          :disabled="running"
          size="small"
          class="cap-port"
        />
        <el-button
          v-if="!running"
          type="primary"
          size="small"
          class="cap-start"
          :loading="busy"
          @click="start"
        >{{ $t('apitest.captureStart') }}</el-button>
        <el-button
          v-else
          size="small"
          type="danger"
          plain
          class="cap-stop"
          :loading="busy"
          @click="stop"
        >{{ $t('apitest.captureStop') }}</el-button>
      </div>
      <div v-if="running" class="cap-addr-row">
        <span class="cap-running"><i class="cap-dot"></i>{{ $t('apitest.captureRunning', { port }) }}</span>
        <button type="button" class="cap-link" @click="copyAddr">
          <el-icon><CopyDocument /></el-icon><span>{{ $t('apitest.copyAddr') }}</span>
        </button>
      </div>
      <div class="cap-actions">
        <button type="button" class="cap-link cap-install-ca" :disabled="installing" @click="installCa">
          <el-icon :class="{ 'cap-spin': installing }"><Loading v-if="installing" /><Key v-else /></el-icon>
          <span>{{ installing ? $t('apitest.captureInstalling') : $t('apitest.captureInstallCa') }}</span>
        </button>
        <button type="button" class="cap-link cap-export" :disabled="!filteredEntries.length" @click="exportHar">
          <el-icon><Download /></el-icon><span>{{ $t('apitest.captureExportHar') }}</span>
        </button>
        <button type="button" class="cap-link" @click="clearList">
          <el-icon><Delete /></el-icon><span>{{ $t('apitest.captureClear') }}</span>
        </button>
        <span class="cap-spacer"></span>
        <span class="cap-count">{{ countLabel }}</span>
      </div>
      <div class="cap-tip">
        <el-icon class="cap-tip-ic"><InfoFilled /></el-icon>
        <span class="cap-tip-text">{{ $t('apitest.captureHint', { port }) }}</span>
      </div>
      <el-input
        v-model="filter"
        size="small"
        clearable
        :prefix-icon="Search"
        :placeholder="$t('apitest.captureSearch')"
        class="cap-search"
        spellcheck="false"
      />
      <div class="cap-filters">
        <el-select v-model="methodFilter" size="small" class="cap-filter" :aria-label="$t('apitest.captureFilterMethod')">
          <el-option v-for="m in methodOptions" :key="m.value" :label="m.label" :value="m.value" />
        </el-select>
        <el-select v-model="statusFilter" size="small" class="cap-filter" :aria-label="$t('apitest.captureFilterStatus')">
          <el-option v-for="s in statusOptions" :key="s.value" :label="s.label" :value="s.value" />
        </el-select>
        <el-select v-model="schemeFilter" size="small" class="cap-filter" :aria-label="$t('apitest.captureFilterScheme')">
          <el-option v-for="sc in schemeOptions" :key="sc.value" :label="sc.label" :value="sc.value" />
        </el-select>
      </div>
    </div>

    <div class="cap-list-wrap">
      <div v-if="!filteredEntries.length" class="cap-empty">
        <template v-if="!entries.length">
          <el-icon class="cap-empty-ic"><Connection /></el-icon>
          <div class="cap-empty-title">{{ running ? $t('apitest.captureWaiting') : $t('apitest.captureEmpty') }}</div>
          <div v-if="!running" class="cap-empty-tip">{{ $t('apitest.captureEmptyHint') }}</div>
        </template>
        <template v-else>
          <el-icon class="cap-empty-ic"><Search /></el-icon>
          <div class="cap-empty-title">{{ $t('apitest.captureNoMatch') }}</div>
          <div class="cap-empty-tip">{{ $t('apitest.captureNoMatchHint') }}</div>
          <button type="button" class="cap-reset" @click="resetFilters">{{ $t('apitest.captureResetFilter') }}</button>
        </template>
      </div>
      <div
        v-for="e in filteredEntries"
        :key="e.id"
        class="cap-item"
        :class="{ 'has-error': !!e.error }"
        role="button"
        tabindex="0"
        @click="emit('detail', e)"
        @keydown.enter="emit('detail', e)"
      >
        <div class="cap-item-top">
          <span class="method-tag" :data-method="e.method">{{ e.method === 'CONNECT' ? 'TLS' : e.method }}</span>
          <span class="cap-item-host" :title="e.url">{{ capturePath(e) }}</span>
          <span class="cap-item-status" :class="statusClass(e.status)">{{ e.status || (e.error ? 'ERR' : '') }}</span>
        </div>
        <div class="cap-item-bottom">
          <span class="cap-item-time">{{ formatTime(e.timeMs) }}</span>
          <span class="cap-item-dur">{{ e.durationMs }} ms</span>
          <span v-if="e.responseBodySize" class="cap-item-size">{{ formatBytes(e.responseBodySize) }}</span>
          <span v-if="e.scheme === 'https'" class="cap-item-tag">HTTPS</span>
          <span class="cap-spacer"></span>
          <button
            v-if="e.method !== 'CONNECT'"
            type="button"
            class="cap-quick"
            :title="$t('apitest.captureImport')"
            @click.stop="importEntry(e)"
          >
            <el-icon><Plus /></el-icon>
          </button>
        </div>
        <div v-if="e.error" class="cap-item-err-row" :title="e.error">{{ e.error }}</div>
      </div>
    </div>
  </div>
</template>

<script setup>
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { ElMessage } from 'element-plus'
import {
  Connection, CopyDocument, Delete, Download, Key, Loading, Search, Plus, InfoFilled
} from '@element-plus/icons-vue'
import { t } from '../../utils/i18n'
import { errMsg } from '../../utils/errMsg'
import {
  installApiCaptureCa, startApiCapture, stopApiCapture, listApiCapture, clearApiCapture
} from '../../api/apitest'
import {
  importCapturedEntry, captureShortPath, formatBytes
} from './store'

const emit = defineEmits(['open', 'count', 'detail'])

const port = ref(8899)
const running = ref(false)
const busy = ref(false)
const installing = ref(false)
const entries = ref([])
const filter = ref('')
const methodFilter = ref('all')
const statusFilter = ref('all')
const schemeFilter = ref('all')
const since = ref(0)

let timer = 0
let disposed = false
let fetchBusy = false
let epoch = 0
let firstFetch = true

const methodOptions = computed(() => [
  { value: 'all', label: t('apitest.captureFilterAll') },
  { value: 'GET', label: 'GET' },
  { value: 'POST', label: 'POST' },
  { value: 'PUT', label: 'PUT' },
  { value: 'DELETE', label: 'DELETE' },
  { value: 'PATCH', label: 'PATCH' },
  { value: 'HEAD', label: 'HEAD' },
  { value: 'OPTIONS', label: 'OPTIONS' },
  { value: 'CONNECT', label: 'CONNECT' }
])
const statusOptions = computed(() => [
  { value: 'all', label: t('apitest.captureFilterAll') },
  { value: '2xx', label: '2xx' },
  { value: '3xx', label: '3xx' },
  { value: '4xx', label: '4xx' },
  { value: '5xx', label: '5xx' },
  { value: 'failed', label: t('apitest.captureFilterError') }
])
const schemeOptions = computed(() => [
  { value: 'all', label: t('apitest.captureFilterAll') },
  { value: 'http', label: 'HTTP' },
  { value: 'https', label: 'HTTPS' },
  { value: 'connect', label: 'CONNECT' }
])

const filteredEntries = computed(() => {
  const q = filter.value.trim().toLowerCase()
  return entries.value.filter((e) => {
    if (methodFilter.value !== 'all') {
      const m = String(e.method || '').toUpperCase()
      if (methodFilter.value === 'CONNECT') {
        if (m !== 'CONNECT') return false
      } else if (m !== methodFilter.value) return false
    }
    if (schemeFilter.value !== 'all' && String(e.scheme || '').toLowerCase() !== schemeFilter.value) return false
    if (statusFilter.value !== 'all') {
      if (statusFilter.value === 'failed') {
        if (!(e.error || !e.status)) return false
      } else {
        const n = Number(e.status) || 0
        const group = n ? `${Math.floor(n / 100)}xx` : ''
        if (group !== statusFilter.value) return false
      }
    }
    if (q) {
      const hay = `${e.method} ${e.url || ''} ${e.status || ''} ${e.scheme || ''} ${e.host || ''} ${e.error || ''}`.toLowerCase()
      if (!hay.includes(q)) return false
    }
    return true
  })
})

const countLabel = computed(() => {
  const n = filteredEntries.value.length
  const total = entries.value.length
  return n === total ? t('apitest.captureCount', { n }) : t('apitest.captureCountOf', { n, total })
})

const resetFilters = () => {
  filter.value = ''
  methodFilter.value = 'all'
  statusFilter.value = 'all'
  schemeFilter.value = 'all'
}

watch(() => entries.value.length, (n) => emit('count', n), { immediate: true })

const formatTime = (ms) => {
  const d = new Date(Number(ms) || Date.now())
  const p = (n) => String(n).padStart(2, '0')
  return `${p(d.getHours())}:${p(d.getMinutes())}:${p(d.getSeconds())}`
}
const capturePath = (e) => {
  const path = captureShortPath(e)
  const host = String(e.host || '').replace(/:80$|:443$/, '')
  return `${host}${path}`
}
const statusClass = (code) => {
  if (!code) return ''
  const n = Number(code)
  if (n >= 200 && n < 300) return 'is-ok'
  if (n >= 300 && n < 400) return 'is-warn'
  return 'is-bad'
}

const fetchList = async () => {
  if (fetchBusy) return
  fetchBusy = true
  const myEpoch = epoch
  try {
    const res = await listApiCapture(since.value)
    if (myEpoch !== epoch || !res) return
    const wasRunning = running.value
    running.value = !!res.running
    if (res.running && res.port) {
      port.value = res.port
    } else if (firstFetch && res.port) {
      port.value = res.port
    }
    if (wasRunning && !running.value) busy.value = false
    firstFetch = false
    const list = Array.isArray(res.entries) ? res.entries : []
    if (list.length) {
      entries.value.push(...list)
      for (const e of list) {
        const id = Number(e.id) || 0
        if (id > since.value) since.value = id
      }
      entries.value.sort((a, b) => (b.id || 0) - (a.id || 0))
      if (entries.value.length > 500) entries.value.length = 500
    }
  } catch { /* 后端暂不可达时继续轮询 */ } finally {
    fetchBusy = false
  }
}

const tick = async () => {
  if (disposed) return
  await fetchList()
  if (!disposed) timer = setTimeout(tick, 600)
}

const start = async () => {
  if (busy.value) return
  const p = Math.floor(Number(port.value) || 0)
  if (!(p >= 1 && p <= 65535)) {
    ElMessage.warning(t('apitest.capturePortInvalid'))
    return
  }
  busy.value = true
  try {
    const res = await startApiCapture(p)
    if (res?.port) port.value = res.port
    running.value = true
    entries.value = []
    since.value = 0
    epoch += 1
    ElMessage.success(t('apitest.captureStarted', { port: port.value }))
  } catch (e) {
    ElMessage.error(errMsg(e))
  } finally {
    busy.value = false
  }
}

const stop = async () => {
  if (busy.value) return
  busy.value = true
  try {
    await stopApiCapture()
    running.value = false
    ElMessage.success(t('apitest.captureStopped'))
  } catch (e) {
    ElMessage.error(errMsg(e))
  } finally {
    busy.value = false
  }
}

const installCa = async () => {
  if (installing.value) return
  installing.value = true
  try {
    await installApiCaptureCa()
    ElMessage.success(t('apitest.captureInstallOpened'))
  } catch (e) {
    ElMessage.error(errMsg(e))
  } finally {
    installing.value = false
  }
}

const clearList = async () => {
  try {
    await clearApiCapture()
    entries.value = []
    since.value = 0
    epoch += 1
    ElMessage.success(t('apitest.captureCleared'))
  } catch (e) {
    ElMessage.error(errMsg(e))
  }
}

const copyText = async (text, okKey) => {
  try {
    await navigator.clipboard.writeText(text)
    ElMessage.success(t(okKey))
  } catch {
    ElMessage.error(t('apitest.copyFail'))
  }
}
const copyAddr = () => copyText(`http://127.0.0.1:${port.value}`, 'apitest.addrCopied')

const importEntry = (entry) => {
  const req = importCapturedEntry(entry)
  if (!req) return
  emit('open', req)
  ElMessage.success(t('apitest.captureImported'))
}

// ------------------------------------------------------------------ HAR 导出

const headerVal = (headers, name) => {
  const lc = String(name || '').toLowerCase()
  const hit = (headers || []).find((h) => String(h.name || '').toLowerCase() === lc)
  return hit ? String(hit.value ?? '') : ''
}
const parseQuery = (url) => {
  try {
    const u = new URL(url)
    return [...u.searchParams.entries()].map(([name, value]) => ({ name, value }))
  } catch { return [] }
}
const parseReqCookies = (headers) => {
  const raw = headerVal(headers, 'cookie')
  if (!raw) return []
  return raw.split(';').map((s) => s.trim()).filter(Boolean).map((pair) => {
    const i = pair.indexOf('=')
    return i < 0
      ? { name: pair, value: '' }
      : { name: pair.slice(0, i).trim(), value: pair.slice(i + 1).trim() }
  })
}
const parseRespCookies = (headers) => (headers || [])
  .filter((h) => String(h.name || '').toLowerCase() === 'set-cookie')
  .map((h) => {
    const first = String(h.value ?? '').split(';')[0] || ''
    const i = first.indexOf('=')
    return i < 0
      ? { name: first.trim(), value: '' }
      : { name: first.slice(0, i).trim(), value: first.slice(i + 1).trim() }
  })
  .filter((c) => c.name)

const toHarEntry = (e) => {
  const time = Number(e.durationMs) || 0
  const reqHeaders = (e.requestHeaders || []).map((h) => ({ name: String(h.name), value: String(h.value ?? '') }))
  const respHeaders = (e.responseHeaders || []).map((h) => ({ name: String(h.name), value: String(h.value ?? '') }))
  const request = {
    method: e.method === 'CONNECT' ? 'CONNECT' : e.method,
    url: e.url,
    httpVersion: 'HTTP/1.1',
    cookies: parseReqCookies(e.requestHeaders),
    headers: reqHeaders,
    queryString: parseQuery(e.url),
    headersSize: -1,
    bodySize: Number(e.requestBodySize) || 0
  }
  if (e.requestBody) {
    request.postData = { mimeType: headerVal(e.requestHeaders, 'content-type') || 'text/plain', text: e.requestBody }
  }
  return {
    startedDateTime: new Date(Number(e.timeMs) || Date.now()).toISOString(),
    time,
    request,
    response: {
      status: Number(e.status) || 0,
      statusText: e.statusText || '',
      httpVersion: 'HTTP/1.1',
      cookies: parseRespCookies(e.responseHeaders),
      headers: respHeaders,
      content: {
        size: Number(e.responseBodySize) || 0,
        mimeType: headerVal(e.responseHeaders, 'content-type') || 'application/octet-stream',
        text: e.responseBody || ''
      },
      redirectURL: headerVal(e.responseHeaders, 'location') || '',
      headersSize: -1,
      bodySize: Number(e.responseBodySize) || 0
    },
    cache: {},
    timings: { blocked: -1, dns: -1, connect: -1, ssl: -1, send: 0, wait: time, receive: 0 }
  }
}

const exportHar = () => {
  const list = filteredEntries.value
  if (!list.length) {
    ElMessage.warning(t('apitest.captureExportEmpty'))
    return
  }
  const har = {
    log: {
      version: '1.2',
      creator: { name: 'DBMind', version: '1.0' },
      entries: list.map(toHarEntry)
    }
  }
  try {
    const blob = new Blob([JSON.stringify(har, null, 2)], { type: 'application/json' })
    const url = URL.createObjectURL(blob)
    const a = document.createElement('a')
    a.href = url
    a.download = `dbmind-capture-${new Date().toISOString().replace(/[:.]/g, '-').slice(0, 19)}.har`
    document.body.appendChild(a)
    a.click()
    a.remove()
    setTimeout(() => URL.revokeObjectURL(url), 1000)
    ElMessage.success(t('apitest.captureExported', { n: list.length }))
  } catch (e) {
    ElMessage.error(errMsg(e))
  }
}

onMounted(() => { tick() })
onBeforeUnmount(() => {
  disposed = true
  clearTimeout(timer)
})
</script>

<style scoped>
.capture-view {
  flex: 1;
  min-height: 0;
  display: flex;
  flex-direction: column;
  overflow: hidden;
  padding: 0 0 6px;
}
.cap-controls {
  flex-shrink: 0;
  display: flex;
  flex-direction: column;
  gap: 7px;
  padding: 10px 0 9px;
  border-bottom: 1px solid var(--dc-border);
}
.cap-row { display: flex; align-items: center; gap: 6px; }
.cap-port-label { font-size: 12.5px; color: var(--dc-text-dim); flex-shrink: 0; }
.cap-port { flex: 1; min-width: 0; }
.cap-port :deep(.el-input__wrapper) {
  background: var(--dc-bg-input);
  box-shadow: inset 0 0 0 1px var(--dc-border-strong);
  border-radius: 7px;
  padding: 1px 8px;
  min-height: 28px;
}
.cap-port :deep(.el-input__inner) { font-size: 12.5px; color: var(--dc-text); text-align: left; }
.cap-row .el-button { height: 28px; flex-shrink: 0; }
.cap-addr-row { display: flex; align-items: center; justify-content: space-between; gap: 8px; }
.cap-running {
  display: inline-flex; align-items: center; gap: 6px;
  font-size: 12px; color: var(--dc-success);
  font-variant-numeric: tabular-nums;
}
.cap-dot {
  width: 6px; height: 6px; border-radius: 50%; background: currentColor;
  box-shadow: 0 0 6px currentColor;
  animation: cap-pulse 1.2s ease-in-out infinite;
}
@keyframes cap-pulse {
  0%, 100% { opacity: 1; }
  50% { opacity: .35; }
}
.cap-actions { display: flex; align-items: center; gap: 6px; flex-wrap: wrap; }
.cap-spacer { flex: 1; }
.cap-link {
  display: inline-flex; align-items: center; gap: 4px;
  height: 26px; padding: 0 8px; border: 1px solid var(--dc-border); border-radius: 7px;
  background: var(--dc-bg-soft);
  color: var(--dc-text-dim); font-family: inherit; font-size: 12px;
  text-decoration: none; cursor: pointer; white-space: nowrap;
  transition: color .15s, border-color .15s, background .15s;
}
.cap-link:hover { color: var(--dc-primary); border-color: var(--dc-primary-light); background: var(--dc-primary-wash); }
.cap-link:disabled { opacity: .45; cursor: not-allowed; }
.cap-link:disabled:hover { color: var(--dc-text-dim); border-color: var(--dc-border); background: var(--dc-bg-soft); }
.cap-link .el-icon { font-size: 12px; }
.cap-spin { animation: cap-spin 1s linear infinite; }
@keyframes cap-spin { to { transform: rotate(360deg); } }
.cap-count { font-size: 11.5px; color: var(--dc-text-weak); font-variant-numeric: tabular-nums; white-space: nowrap; }
.cap-tip {
  display: flex; align-items: flex-start; gap: 7px;
  padding: 8px 10px; border-radius: 8px;
  background: var(--dc-bg-soft); border: 1px solid var(--dc-border-soft);
}
.cap-tip-ic { margin-top: 2px; font-size: 13px; color: var(--dc-primary); flex-shrink: 0; }
.cap-tip-text { font-size: 11.5px; line-height: 1.65; color: var(--dc-text-dim); }
.cap-search :deep(.el-input__wrapper) {
  background: var(--dc-bg-input);
  box-shadow: inset 0 0 0 1px var(--dc-border-strong);
  border-radius: 8px;
  padding: 1px 10px;
  min-height: 28px;
}
.cap-search :deep(.el-input__inner) { font-size: 12.5px; color: var(--dc-text); }
.cap-search :deep(.el-input__inner::placeholder) { color: var(--dc-text-weak); font-size: 12.5px; }
.cap-filters { display: flex; gap: 6px; min-width: 0; }
.cap-filter { flex: 1; min-width: 0; }
.cap-filter :deep(.el-select__wrapper) {
  background: var(--dc-bg-input);
  box-shadow: inset 0 0 0 1px var(--dc-border);
  border-radius: 7px;
  min-height: 26px;
  padding: 2px 8px;
  font-size: 12px;
}
.cap-filter :deep(.el-select__wrapper:hover) { box-shadow: inset 0 0 0 1px var(--dc-border-hover); }
.cap-filter :deep(.el-select__selected-item) { color: var(--dc-text); font-size: 12px; }

.cap-list-wrap {
  flex: 1;
  min-height: 0;
  overflow-y: auto;
  overflow-x: hidden;
  padding-top: 6px;
  display: flex;
  flex-direction: column;
  gap: 4px;
}
.cap-empty {
  margin: auto;
  padding: 26px 18px;
  display: flex; flex-direction: column; align-items: center; gap: 8px;
  text-align: center; color: var(--dc-text-dim);
}
.cap-empty-ic {
  width: 44px; height: 44px; border-radius: 13px;
  display: inline-flex; align-items: center; justify-content: center;
  font-size: 20px; color: var(--dc-primary); background: var(--dc-primary-wash);
}
.cap-empty-title { font-size: 13px; font-weight: 600; color: var(--dc-text); }
.cap-empty-tip { font-size: 12px; color: var(--dc-text-dim); line-height: 1.65; max-width: 230px; }
.cap-reset {
  margin-top: 4px; height: 28px; padding: 0 12px;
  border: 1px solid var(--dc-primary-light); border-radius: 7px;
  background: var(--dc-primary-wash); color: var(--dc-primary);
  font-family: inherit; font-size: 12.5px; font-weight: 600; cursor: pointer;
  transition: background .15s, color .15s, border-color .15s;
}
.cap-reset:hover { background: var(--dc-primary); border-color: var(--dc-primary); color: #fff; }

.cap-item {
  flex-shrink: 0;
  display: flex; flex-direction: column; gap: 5px;
  padding: 8px 9px;
  border: 1px solid transparent;
  border-radius: 8px;
  background: transparent;
  color: inherit; font-family: inherit;
  text-align: left; cursor: pointer; outline: none;
  transition: background .15s, border-color .15s;
}
.cap-item:hover, .cap-item:focus-visible { background: var(--dc-bg-hover); border-color: var(--dc-border-soft); }
.cap-item.has-error { border-color: rgba(255, 97, 97, .22); }
.cap-item-top { display: flex; align-items: center; gap: 6px; min-width: 0; }
.cap-item-host {
  flex: 1; min-width: 0;
  font-size: 12.5px; color: var(--dc-text);
  overflow: hidden; text-overflow: ellipsis; white-space: nowrap;
  font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
}
.cap-item-status {
  flex-shrink: 0; font-size: 11.5px; font-weight: 700;
  font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
  color: var(--dc-text-dim);
}
.cap-item-status.is-ok { color: var(--dc-success); }
.cap-item-status.is-warn { color: var(--dc-warning); }
.cap-item-status.is-bad { color: var(--dc-danger); }
.cap-item-bottom { display: flex; align-items: center; gap: 7px; min-width: 0; padding-left: 2px; }
.cap-item-time, .cap-item-dur, .cap-item-size {
  font-size: 11px; color: var(--dc-text-weak); font-variant-numeric: tabular-nums; flex-shrink: 0;
}
.cap-item-tag {
  flex-shrink: 0; font-size: 10px; font-weight: 700; letter-spacing: .3px;
  padding: 0 5px; height: 15px; line-height: 15px; border-radius: 4px;
  color: var(--dc-primary); background: var(--dc-primary-wash);
}
.cap-quick {
  width: 22px; height: 22px; padding: 0; flex-shrink: 0;
  display: inline-flex; align-items: center; justify-content: center;
  border: 1px solid var(--dc-border); border-radius: 6px;
  background: var(--dc-bg-soft); color: var(--dc-text-dim);
  cursor: pointer; transition: color .15s, border-color .15s, background .15s;
}
.cap-quick:hover { color: var(--dc-primary); border-color: var(--dc-primary-light); background: var(--dc-primary-wash); }
.cap-quick .el-icon { font-size: 12px; }
.cap-item-err-row {
  padding-left: 2px; font-size: 11px; color: var(--dc-danger);
  overflow: hidden; text-overflow: ellipsis; white-space: nowrap;
}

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
.method-tag[data-method="CONNECT"] { color: var(--dc-text-dim); background: var(--dc-bg-soft); }
</style>
