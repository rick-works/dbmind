<template>
  <el-dialog
    :model-value="modelValue"
    :title="$t('apitest.captureDetail')"
    width="980px"
    top="5vh"
    append-to-body
    class="capture-detail-dialog"
    @update:model-value="emit('update:modelValue', $event)"
  >
    <div v-if="entry" class="cd-wrap">
      <div class="cd-summary">
        <span class="method-tag" :data-method="entry.method">{{ displayMethod }}</span>
        <span class="cd-url" :title="entry.url">{{ entry.url }}</span>
        <span class="cd-status" :class="statusClass">{{ statusLabel }}</span>
      </div>

      <div class="cd-actions">
        <el-button type="primary" size="small" class="cd-import" :disabled="!canImport" @click="emit('import', entry)">
          <el-icon><Plus /></el-icon><span>{{ $t('apitest.captureImport') }}</span>
        </el-button>
        <el-button size="small" class="cd-copy-curl" :disabled="!canImport" @click="copyCurl">
          <el-icon><CopyDocument /></el-icon><span>{{ $t('apitest.copyCurl') }}</span>
        </el-button>
        <el-button size="small" class="cd-copy-url" @click="copyUrl">
          <el-icon><Link /></el-icon><span>{{ $t('apitest.copyUrl') }}</span>
        </el-button>
        <span class="cd-spacer"></span>
        <el-button
          size="small"
          class="cd-replay-btn"
          :disabled="!canImport || replayLoading"
          :loading="replayLoading"
          @click="replay"
        >
          <el-icon v-if="!replayLoading"><Refresh /></el-icon>
          <span>{{ replayLoading ? $t('apitest.replaying') : $t('apitest.replayRequest') }}</span>
        </el-button>
      </div>

      <div class="cd-tabs">
        <button type="button" class="cd-tab" :class="{ active: tab === 'overview' }" @click="tab = 'overview'">
          {{ $t('apitest.cdOverview') }}
        </button>
        <button type="button" class="cd-tab" :class="{ active: tab === 'request' }" @click="tab = 'request'">
          {{ $t('apitest.cdRequest') }}
        </button>
        <button type="button" class="cd-tab" :class="{ active: tab === 'response' }" @click="tab = 'response'">
          {{ $t('apitest.cdResponse') }}
        </button>
        <button type="button" class="cd-tab" :class="{ active: tab === 'curl' }" @click="tab = 'curl'">
          cURL
        </button>
        <button type="button" class="cd-tab" :class="{ active: tab === 'replay' }" @click="tab = 'replay'">
          {{ $t('apitest.cdReplay') }}
        </button>
      </div>

      <div class="cd-pane">
        <!-- 概览 -->
        <template v-if="tab === 'overview'">
          <div class="cd-stats">
            <div class="cd-stat">
              <span>{{ $t('apitest.cdMethod') }}</span>
              <strong>{{ displayMethod }}</strong>
            </div>
            <div class="cd-stat">
              <span>{{ $t('apitest.cdStatus') }}</span>
              <strong :class="statusTextClass">{{ statusLabel }}</strong>
            </div>
            <div class="cd-stat">
              <span>{{ $t('apitest.cdDuration') }}</span>
              <strong>{{ entry.durationMs }} ms</strong>
            </div>
            <div class="cd-stat">
              <span>{{ $t('apitest.cdRespSize') }}</span>
              <strong>{{ formatBytes(entry.responseBodySize) }}</strong>
            </div>
            <div class="cd-stat">
              <span>{{ $t('apitest.cdReqSize') }}</span>
              <strong>{{ formatBytes(entry.requestBodySize) }}</strong>
            </div>
            <div class="cd-stat">
              <span>{{ $t('apitest.cdScheme') }}</span>
              <strong>{{ schemeLabel }}</strong>
            </div>
            <div class="cd-stat">
              <span>{{ $t('apitest.cdTime') }}</span>
              <strong>{{ fullTime }}</strong>
            </div>
            <div class="cd-stat">
              <span>{{ $t('apitest.cdClient') }}</span>
              <strong>{{ entry.client || '—' }}</strong>
            </div>
          </div>

          <div v-if="entry.error" class="cd-error">
            <el-icon><WarningFilled /></el-icon>
            <span>{{ entry.error }}</span>
          </div>

          <div class="cd-section">
            <div class="cd-section-title">{{ $t('apitest.cdQuery') }} <span>({{ queryParams.length }})</span></div>
            <div v-if="!queryParams.length" class="cd-empty">{{ $t('apitest.cdNoQuery') }}</div>
            <div v-else class="cd-kv-table">
              <div v-for="(p, i) in queryParams" :key="i" class="cd-kv-row">
                <span class="cd-kv-name">{{ p.name }}</span>
                <span class="cd-kv-val">{{ p.value }}</span>
              </div>
            </div>
          </div>

          <div class="cd-section">
            <div class="cd-section-title">{{ $t('apitest.cdCookies') }}</div>
            <div class="cd-sub-title">{{ $t('apitest.cdReqCookies') }} ({{ reqCookies.length }})</div>
            <div v-if="!reqCookies.length" class="cd-empty">{{ $t('apitest.cdNoCookies') }}</div>
            <div v-else class="cd-kv-table">
              <div v-for="(c, i) in reqCookies" :key="i" class="cd-kv-row">
                <span class="cd-kv-name">{{ c.name }}</span>
                <span class="cd-kv-val">{{ c.value }}</span>
              </div>
            </div>
            <div class="cd-sub-title">{{ $t('apitest.cdRespCookies') }} ({{ respCookies.length }})</div>
            <div v-if="!respCookies.length" class="cd-empty">{{ $t('apitest.cdNoCookies') }}</div>
            <div v-else class="cd-kv-table">
              <div v-for="(c, i) in respCookies" :key="i" class="cd-kv-row">
                <span class="cd-kv-name">{{ c.name }}</span>
                <span class="cd-kv-val">
                  {{ c.value }}<span v-if="c.attrs.length" class="cd-cookie-attrs">{{ c.attrs.join('; ') }}</span>
                </span>
              </div>
            </div>
          </div>
        </template>

        <!-- 请求 -->
        <template v-else-if="tab === 'request'">
          <div class="cd-section">
            <div class="cd-section-title">{{ $t('apitest.captureReqHeaders') }} <span>({{ reqHeaders.length }})</span></div>
            <div v-if="!reqHeaders.length" class="cd-empty">{{ $t('apitest.cdNoHeaders') }}</div>
            <div v-else class="cd-kv-table">
              <div v-for="(h, i) in reqHeaders" :key="i" class="cd-kv-row">
                <span class="cd-kv-name">{{ h.name }}</span>
                <span class="cd-kv-val">{{ h.value }}</span>
              </div>
            </div>
          </div>
          <div class="cd-section">
            <div class="cd-section-bar">
              <div class="cd-section-title">
                {{ $t('apitest.captureReqBody') }}
                <span>({{ formatBytes(entry.requestBodySize) }})</span>
              </div>
              <div v-if="reqBodyText" class="cd-body-tools">
                <button type="button" class="cd-seg" :class="{ active: reqView === 'pretty' }" @click="reqView = 'pretty'">{{ $t('apitest.pretty') }}</button>
                <button type="button" class="cd-seg" :class="{ active: reqView === 'raw' }" @click="reqView = 'raw'">{{ $t('apitest.raw') }}</button>
                <button type="button" class="cd-tool-btn" @click="copyReqBody">
                  <el-icon><CopyDocument /></el-icon><span>{{ $t('apitest.cdCopyBody') }}</span>
                </button>
              </div>
            </div>
            <div v-if="!reqBodyText" class="cd-empty">{{ $t('apitest.cdNoBody') }}</div>
            <pre v-else class="cd-pre">{{ reqDisplay }}</pre>
          </div>
        </template>

        <!-- 响应 -->
        <template v-else-if="tab === 'response'">
          <div class="cd-section">
            <div class="cd-section-title">{{ $t('apitest.captureRespHeaders') }} <span>({{ respHeaders.length }})</span></div>
            <div v-if="!respHeaders.length" class="cd-empty">{{ $t('apitest.cdNoHeaders') }}</div>
            <div v-else class="cd-kv-table">
              <div v-for="(h, i) in respHeaders" :key="i" class="cd-kv-row">
                <span class="cd-kv-name">{{ h.name }}</span>
                <span class="cd-kv-val">{{ h.value }}</span>
              </div>
            </div>
          </div>
          <div class="cd-section">
            <div class="cd-section-bar">
              <div class="cd-section-title">
                {{ $t('apitest.captureRespBody') }}
                <span>({{ formatBytes(entry.responseBodySize) }})</span>
              </div>
              <div v-if="respBodyText" class="cd-body-tools">
                <button type="button" class="cd-seg" :class="{ active: respView === 'pretty' }" @click="respView = 'pretty'">{{ $t('apitest.pretty') }}</button>
                <button type="button" class="cd-seg" :class="{ active: respView === 'raw' }" @click="respView = 'raw'">{{ $t('apitest.raw') }}</button>
                <button type="button" class="cd-tool-btn" @click="copyRespBody">
                  <el-icon><CopyDocument /></el-icon><span>{{ $t('apitest.cdCopyBody') }}</span>
                </button>
              </div>
            </div>
            <div v-if="entry.responseTruncated" class="cd-trunc">
              <el-icon><InfoFilled /></el-icon>
              <span>{{ $t('apitest.captureTruncatedNote') }}</span>
            </div>
            <div v-if="!respBodyText" class="cd-empty">{{ $t('apitest.cdNoRespBody') }}</div>
            <pre v-else class="cd-pre">{{ respDisplay }}</pre>
          </div>
        </template>

        <!-- cURL -->
        <template v-else-if="tab === 'curl'">
          <div v-if="!canImport" class="cd-empty cd-empty-big">{{ $t('apitest.cdNoCurl') }}</div>
          <div v-else class="cd-section">
            <div class="cd-section-bar">
              <div class="cd-section-title">cURL</div>
              <button type="button" class="cd-tool-btn" @click="copyCurl">
                <el-icon><CopyDocument /></el-icon><span>{{ $t('apitest.copyCurl') }}</span>
              </button>
            </div>
            <pre class="cd-pre cd-curl-pre">{{ curlText }}</pre>
          </div>
        </template>

        <!-- 重放 -->
        <template v-else>
          <div v-if="!replayRes && !replayError" class="cd-replay-empty">
            <span class="cd-replay-ic"><el-icon><Refresh /></el-icon></span>
            <div class="cd-replay-title">{{ $t('apitest.replayRequest') }}</div>
            <div class="cd-replay-hint">{{ $t('apitest.replayHint') }}</div>
            <button type="button" class="cd-primary-btn" :disabled="!canImport || replayLoading" @click="replay">
              <el-icon><Refresh /></el-icon>
              <span>{{ replayLoading ? $t('apitest.replaying') : $t('apitest.replayRequest') }}</span>
            </button>
          </div>
          <template v-else>
            <div v-if="replayError" class="cd-error">
              <el-icon><WarningFilled /></el-icon>
              <span>{{ $t('apitest.replayFailed') }}: {{ replayError }}</span>
            </div>
            <template v-if="replayRes">
              <div v-if="replayRes.error && !replayRes.status" class="cd-error">
                <el-icon><WarningFilled /></el-icon>
                <span>{{ replayRes.error }}</span>
              </div>
              <template v-else>
                <div class="cd-summary cd-summary-compact">
                  <span class="cd-status" :class="replayStatusClass">{{ replayStatusLabel }}</span>
                  <span class="cd-muted">{{ replayRes.timeMs }} ms</span>
                  <span class="cd-muted">{{ formatBytes(replayRes.size) }}</span>
                  <span v-if="replayRes.contentType" class="cd-muted cd-mime">{{ replayRes.contentType }}</span>
                  <span class="cd-spacer"></span>
                  <button type="button" class="cd-tool-btn" :disabled="replayLoading" @click="replay">
                    <el-icon><Refresh /></el-icon><span>{{ $t('apitest.replayAgain') }}</span>
                  </button>
                </div>
                <div v-if="replayRes.error" class="cd-error">
                  <el-icon><WarningFilled /></el-icon>
                  <span>{{ replayRes.error }}</span>
                </div>
                <div v-if="replayHeaders.length" class="cd-section">
                  <details class="cd-details">
                    <summary>{{ $t('apitest.replayHeaders') }} ({{ replayHeaders.length }})</summary>
                    <div class="cd-kv-table">
                      <div v-for="(h, i) in replayHeaders" :key="i" class="cd-kv-row">
                        <span class="cd-kv-name">{{ h.name }}</span>
                        <span class="cd-kv-val">{{ h.value }}</span>
                      </div>
                    </div>
                  </details>
                </div>
                <div class="cd-section">
                  <div class="cd-section-bar">
                    <div class="cd-section-title">{{ $t('apitest.captureRespBody') }} <span>({{ formatBytes(replayRes.size) }})</span></div>
                    <div v-if="replayBodyText" class="cd-body-tools">
                      <button type="button" class="cd-seg" :class="{ active: replayView === 'pretty' }" @click="replayView = 'pretty'">{{ $t('apitest.pretty') }}</button>
                      <button type="button" class="cd-seg" :class="{ active: replayView === 'raw' }" @click="replayView = 'raw'">{{ $t('apitest.raw') }}</button>
                      <button type="button" class="cd-tool-btn" @click="copyReplayBody">
                        <el-icon><CopyDocument /></el-icon><span>{{ $t('apitest.cdCopyBody') }}</span>
                      </button>
                    </div>
                  </div>
                  <div v-if="replayRes.binary && !replayRes.body" class="cd-empty">
                    {{ $t('apitest.binaryBodyHint', { type: replayRes.contentType || 'binary' }) }}
                  </div>
                  <div v-else-if="!replayBodyText" class="cd-empty">{{ $t('apitest.cdNoRespBody') }}</div>
                  <pre v-else class="cd-pre">{{ replayDisplay }}</pre>
                </div>
              </template>
            </template>
          </template>
        </template>
      </div>
    </div>
    <template #footer>
      <el-button @click="emit('update:modelValue', false)">{{ $t('apitest.close') }}</el-button>
    </template>
  </el-dialog>
</template>

<script setup>
import { computed, ref, watch } from 'vue'
import { ElMessage } from 'element-plus'
import {
  Plus, Link, Refresh, CopyDocument, WarningFilled, InfoFilled
} from '@element-plus/icons-vue'
import { t } from '../../utils/i18n'
import { errMsg } from '../../utils/errMsg'
import { sendApiRequest } from '../../api/apitest'
import { captureToCurl, formatBytes } from './store'

const props = defineProps({
  modelValue: { type: Boolean, default: false },
  entry: { type: Object, default: null }
})
const emit = defineEmits(['update:modelValue', 'import'])

const tab = ref('overview')
const reqView = ref('pretty')
const respView = ref('pretty')
const replayView = ref('pretty')
const replayRes = ref(null)
const replayError = ref('')
const replayLoading = ref(false)

const resetState = () => {
  tab.value = 'overview'
  reqView.value = 'pretty'
  respView.value = 'pretty'
  replayView.value = 'pretty'
  replayRes.value = null
  replayError.value = ''
  replayLoading.value = false
}

watch(() => props.modelValue, (open) => { if (open) resetState() })
watch(() => props.entry, () => { resetState() })

// ------------------------------------------------------------------ 基础展示

const displayMethod = computed(() => (props.entry?.method === 'CONNECT' ? 'TLS' : (props.entry?.method || '')))
const canImport = computed(() => !!props.entry && props.entry.method !== 'CONNECT')
const schemeLabel = computed(() => String(props.entry?.scheme || '').toUpperCase() || '—')

const statusClass = computed(() => {
  const e = props.entry
  if (!e) return ''
  const n = Number(e.status) || 0
  if (n >= 200 && n < 300) return 'is-ok'
  if (n >= 300 && n < 400) return 'is-warn'
  if (n > 0 || e.error) return 'is-bad'
  return ''
})
const statusLabel = computed(() => {
  const e = props.entry
  if (!e) return ''
  if (e.status) return `${e.status}${e.statusText ? ' ' + e.statusText : ''}`
  if (e.error) return 'ERR'
  return '—'
})
const statusTextClass = computed(() => {
  if (statusClass.value === 'is-ok') return 'cd-good'
  if (statusClass.value === 'is-warn') return 'cd-warn'
  if (statusClass.value === 'is-bad') return 'cd-bad'
  return ''
})

const pad = (n, w = 2) => String(n).padStart(w, '0')
const fullTime = computed(() => {
  const d = new Date(Number(props.entry?.timeMs) || Date.now())
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())} ${pad(d.getHours())}:${pad(d.getMinutes())}:${pad(d.getSeconds())}.${pad(d.getMilliseconds(), 3)}`
})

const reqHeaders = computed(() => (Array.isArray(props.entry?.requestHeaders) ? props.entry.requestHeaders : []))
const respHeaders = computed(() => (Array.isArray(props.entry?.responseHeaders) ? props.entry.responseHeaders : []))
const reqBodyText = computed(() => String(props.entry?.requestBody || ''))
const respBodyText = computed(() => String(props.entry?.responseBody || ''))
const curlText = computed(() => (props.entry ? captureToCurl(props.entry) : ''))

const headerVal = (headers, name) => {
  const lc = String(name || '').toLowerCase()
  const hit = (headers || []).find((h) => String(h.name || '').toLowerCase() === lc)
  return hit ? String(hit.value ?? '') : ''
}
const queryParams = computed(() => {
  try {
    const u = new URL(String(props.entry?.url || ''))
    return [...u.searchParams.entries()].map(([name, value]) => ({ name, value }))
  } catch { return [] }
})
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
const reqCookies = computed(() => parseReqCookies(reqHeaders.value))
const respCookies = computed(() => respHeaders.value
  .filter((h) => String(h.name || '').toLowerCase() === 'set-cookie')
  .map((h) => {
    const parts = String(h.value ?? '').split(';').map((s) => s.trim()).filter(Boolean)
    const first = parts[0] || ''
    const i = first.indexOf('=')
    const name = i < 0 ? first : first.slice(0, i).trim()
    const value = i < 0 ? '' : first.slice(i + 1).trim()
    return { name, value, attrs: parts.slice(1) }
  })
  .filter((c) => c.name))

const viewText = (text, view) => {
  if (view === 'raw' || !text) return text
  const trimmed = text.trim()
  if (!trimmed.startsWith('{') && !trimmed.startsWith('[')) return text
  try {
    return JSON.stringify(JSON.parse(trimmed), null, 2)
  } catch {
    return text
  }
}
const reqDisplay = computed(() => viewText(reqBodyText.value, reqView.value))
const respDisplay = computed(() => viewText(respBodyText.value, respView.value))

// ------------------------------------------------------------------ 复制 / 重放

const copyText = async (text, okKey) => {
  try {
    await navigator.clipboard.writeText(String(text ?? ''))
    ElMessage.success(t(okKey))
  } catch {
    ElMessage.error(t('apitest.copyFail'))
  }
}
const copyCurl = () => copyText(curlText.value, 'apitest.curlCopied')
const copyUrl = () => copyText(props.entry?.url || '', 'apitest.urlCopied')
const copyReqBody = () => copyText(reqBodyText.value, 'apitest.copied')
const copyRespBody = () => copyText(respBodyText.value, 'apitest.copied')

const HOP_BY_HOP = new Set([
  'host', 'content-length', 'connection', 'keep-alive', 'proxy-connection',
  'transfer-encoding', 'upgrade', 'te', 'trailer', 'accept-encoding'
])
const buildReplayPayload = () => {
  const e = props.entry
  const headers = (e?.requestHeaders || [])
    .filter((h) => h && h.name && !HOP_BY_HOP.has(String(h.name).toLowerCase()))
    .map((h) => ({ name: String(h.name), value: String(h.value ?? ''), enabled: true }))
  return {
    method: String(e?.method || 'GET'),
    url: String(e?.url || ''),
    headers,
    body: String(e?.requestBody || ''),
    timeoutMs: 30000,
    followRedirects: false
  }
}

const replay = async () => {
  if (!props.entry || !canImport.value || replayLoading.value) return
  replayLoading.value = true
  replayError.value = ''
  replayRes.value = null
  tab.value = 'replay'
  try {
    const res = await sendApiRequest(buildReplayPayload())
    replayRes.value = res && typeof res === 'object' ? res : null
    replayView.value = 'pretty'
  } catch (e) {
    replayError.value = errMsg(e)
  } finally {
    replayLoading.value = false
  }
}

const replayStatusLabel = computed(() => {
  const r = replayRes.value
  if (!r) return ''
  if (r.status) return `${r.status}${r.statusText ? ' ' + r.statusText : ''}`
  return r.error ? 'ERR' : '—'
})
const replayStatusClass = computed(() => {
  const n = Number(replayRes.value?.status) || 0
  if (n >= 200 && n < 300) return 'is-ok'
  if (n >= 300 && n < 400) return 'is-warn'
  return 'is-bad'
})
const replayHeaders = computed(() => (Array.isArray(replayRes.value?.headers) ? replayRes.value.headers : []))
const replayBodyText = computed(() => String(replayRes.value?.body || ''))
const replayDisplay = computed(() => viewText(replayBodyText.value, replayView.value))
const copyReplayBody = () => copyText(replayBodyText.value, 'apitest.copied')
</script>

<style scoped>
/* 弹窗全屏 / 拉高时内容跟着铺满：正文纵向 flex，.cd-wrap 与页签内容区吃掉剩余高度 */
:global(.el-dialog.capture-detail-dialog) { display: flex; flex-direction: column; overflow: hidden; }
:global(.el-overlay-dialog .el-dialog.capture-detail-dialog > .el-dialog__body) {
  flex: 1 1 auto; min-height: 0; display: flex; flex-direction: column; overflow: hidden;
}
.cd-wrap { flex: 1 1 auto; min-height: 0; display: flex; flex-direction: column; gap: 10px; min-width: 0; }
.cd-summary {
  display: flex; align-items: center; gap: 8px; min-width: 0;
  padding: 9px 11px; border-radius: 9px;
  background: var(--dc-bg-soft); border: 1px solid var(--dc-border-soft);
}
.cd-url {
  flex: 1; min-width: 0; max-height: 44px; overflow: auto;
  font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
  font-size: 12.5px; line-height: 1.55; color: var(--dc-text); word-break: break-all;
}
.cd-status {
  flex-shrink: 0; display: inline-flex; align-items: center; height: 21px; padding: 0 9px;
  border-radius: 999px; font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
  font-size: 11.5px; font-weight: 700;
  background: var(--dc-bg-input); color: var(--dc-text-dim);
}
.cd-status.is-ok { color: var(--dc-success); background: rgba(61, 220, 151, .14); }
.cd-status.is-warn { color: var(--dc-warning); background: rgba(245, 179, 77, .14); }
.cd-status.is-bad { color: var(--dc-danger); background: rgba(255, 97, 97, .14); }
.cd-actions { display: flex; align-items: center; flex-wrap: wrap; gap: 6px; }
.cd-actions .el-button { height: 28px; padding: 0 10px; font-size: 12px; }
.cd-actions .el-button + .el-button { margin-left: 0; }
.cd-actions .el-icon { margin-right: 4px; font-size: 12px; }
.cd-spacer { flex: 1; }
.cd-tabs { display: flex; gap: 2px; border-bottom: 1px solid var(--dc-border); }
.cd-tab {
  padding: 7px 12px; margin-bottom: -1px; border: none; border-bottom: 2px solid transparent;
  background: transparent; color: var(--dc-text-dim); font-family: inherit; font-size: 12.5px;
  cursor: pointer; transition: color .15s, border-color .15s;
}
.cd-tab:hover { color: var(--dc-text); }
.cd-tab.active { color: var(--dc-primary); border-bottom-color: var(--dc-primary); font-weight: 600; }
.cd-pane {
  flex: 1 1 auto; min-height: 220px;
  display: flex; flex-direction: column; gap: 12px;
  overflow-y: auto; padding-right: 4px;
}
.cd-stats { display: grid; grid-template-columns: repeat(4, minmax(0, 1fr)); gap: 8px; }
.cd-stat {
  display: flex; flex-direction: column; gap: 3px; min-width: 0;
  padding: 8px 10px; border-radius: 8px;
  background: var(--dc-bg-soft); border: 1px solid var(--dc-border-soft);
}
.cd-stat span { font-size: 11px; color: var(--dc-text-weak); }
.cd-stat strong {
  font-size: 12.5px; font-weight: 600; color: var(--dc-text);
  font-variant-numeric: tabular-nums; overflow-wrap: anywhere;
}
.cd-stat strong.cd-good { color: var(--dc-success); }
.cd-stat strong.cd-warn { color: var(--dc-warning); }
.cd-stat strong.cd-bad { color: var(--dc-danger); }
.cd-error {
  display: flex; align-items: flex-start; gap: 6px;
  padding: 8px 10px; border-radius: 8px;
  font-size: 12px; line-height: 1.55; color: var(--dc-danger);
  background: rgba(255, 97, 97, .1); border: 1px solid rgba(255, 97, 97, .2);
  word-break: break-all;
}
.cd-error .el-icon { flex-shrink: 0; margin-top: 2px; font-size: 13px; }
.cd-section { display: flex; flex-direction: column; gap: 6px; min-width: 0; }
.cd-section-bar { display: flex; align-items: center; justify-content: space-between; gap: 10px; flex-wrap: wrap; }
.cd-section-title { display: flex; align-items: center; gap: 5px; font-size: 12.5px; font-weight: 600; color: var(--dc-text-dim); }
.cd-section-title span { font-weight: 400; color: var(--dc-text-weak); }
.cd-sub-title { font-size: 12px; font-weight: 600; color: var(--dc-text-dim); margin-top: 2px; }
.cd-kv-table {
  display: flex; flex-direction: column; overflow: hidden;
  border: 1px solid var(--dc-border-soft); border-radius: 8px; background: var(--dc-bg-soft);
}
.cd-kv-row {
  display: flex; gap: 10px; padding: 5px 10px;
  font-size: 12px; line-height: 1.5; border-bottom: 1px solid var(--dc-border-soft);
}
.cd-kv-row:last-child { border-bottom: none; }
.cd-kv-name {
  flex: 0 0 200px; color: var(--dc-text-dim); word-break: break-all;
  font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
}
.cd-kv-val {
  flex: 1; min-width: 0; color: var(--dc-text); white-space: pre-wrap; word-break: break-all;
  font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
}
.cd-cookie-attrs { margin-left: 8px; font-size: 11px; color: var(--dc-text-weak); }
.cd-empty { padding: 8px 2px; font-size: 12px; line-height: 1.6; color: var(--dc-text-weak); }
.cd-empty-big { padding: 34px 12px; text-align: center; }
.cd-trunc {
  display: flex; align-items: center; gap: 5px; font-size: 11.5px; color: var(--dc-warning);
}
.cd-trunc .el-icon { font-size: 12px; }
.cd-pre {
  margin: 0; padding: 10px 12px; max-height: none;
  border: 1px solid var(--dc-border-soft); border-radius: 8px;
  background: var(--dc-bg-code); color: var(--dc-text);
  font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
  font-size: 12px; line-height: 1.6; white-space: pre-wrap; word-break: break-word;
}
.cd-body-tools { display: flex; align-items: center; gap: 4px; }
.cd-seg {
  height: 24px; padding: 0 8px; border: 1px solid var(--dc-border); border-radius: 5px;
  background: transparent; color: var(--dc-text-dim); font-family: inherit; font-size: 11.5px;
  cursor: pointer; transition: color .15s, border-color .15s, background .15s;
}
.cd-seg:hover { color: var(--dc-text); }
.cd-seg.active { color: var(--dc-primary); border-color: var(--dc-primary-light); background: var(--dc-primary-wash); }
.cd-tool-btn {
  display: inline-flex; align-items: center; gap: 4px; height: 24px; padding: 0 8px;
  border: 1px solid var(--dc-border); border-radius: 6px;
  background: var(--dc-bg-soft); color: var(--dc-text-dim);
  font-family: inherit; font-size: 11.5px; cursor: pointer;
  transition: color .15s, border-color .15s, background .15s;
}
.cd-tool-btn:hover { color: var(--dc-primary); border-color: var(--dc-primary-light); background: var(--dc-primary-wash); }
.cd-tool-btn:disabled { opacity: .5; cursor: not-allowed; }
.cd-tool-btn .el-icon { font-size: 12px; }
.cd-summary-compact { background: transparent; border: none; padding: 0; }
.cd-muted { font-size: 12px; color: var(--dc-text-dim); font-variant-numeric: tabular-nums; }
.cd-mime { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; max-width: 280px; }
.cd-details summary { cursor: pointer; padding: 4px 0; font-size: 12.5px; font-weight: 600; color: var(--dc-text-dim); }
.cd-details .cd-kv-table { margin-top: 6px; }
.cd-replay-empty {
  flex: 1; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 8px;
  padding: 30px 16px; text-align: center; border-radius: 10px;
  border: 1px dashed var(--dc-border-strong); background: var(--dc-bg-soft);
}
.cd-replay-ic {
  width: 40px; height: 40px; border-radius: 12px;
  display: inline-flex; align-items: center; justify-content: center;
  font-size: 19px; color: var(--dc-primary); background: var(--dc-primary-wash);
}
.cd-replay-title { font-size: 13px; font-weight: 600; color: var(--dc-text); }
.cd-replay-hint { max-width: 420px; font-size: 12px; line-height: 1.6; color: var(--dc-text-dim); }
.cd-primary-btn {
  display: inline-flex; align-items: center; gap: 5px; height: 30px; margin-top: 6px; padding: 0 14px;
  border: 1px solid var(--dc-primary-light); border-radius: 7px;
  background: var(--dc-primary-wash); color: var(--dc-primary);
  font-family: inherit; font-size: 12.5px; font-weight: 600; cursor: pointer;
  transition: background .15s, color .15s, border-color .15s;
}
.cd-primary-btn:hover { background: var(--dc-primary); border-color: var(--dc-primary); color: #fff; }
.cd-primary-btn:disabled { opacity: .5; cursor: not-allowed; }
.cd-primary-btn .el-icon { font-size: 13px; }

.method-tag {
  display: inline-flex; align-items: center; justify-content: center; flex-shrink: 0;
  height: 20px; min-width: 48px; padding: 0 6px; border-radius: 5px;
  font-size: 11px; font-weight: 700; letter-spacing: .2px;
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
