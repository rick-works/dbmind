<template>
  <div class="api-editor" @keydown="onKeydown">
    <div class="req-bar">
      <el-select v-model="req.method" class="method-select">
        <el-option v-for="m in HTTP_METHODS" :key="m" :label="m" :value="m" />
      </el-select>
      <el-input
        v-model="req.url"
        class="url-input"
        :placeholder="$t('apitest.urlPlaceholder')"
        spellcheck="false"
        clearable
        @keyup.enter="send"
      />
      <el-button type="primary" class="send-btn" :loading="sending" @click="send">
        <el-icon v-if="!sending"><Promotion /></el-icon>
        <span>{{ sending ? $t('apitest.sending') : $t('apitest.send') }}</span>
      </el-button>
      <el-button v-if="sending" class="cancel-btn" @click="cancelSend">{{ $t('apitest.cancel') }}</el-button>
      <el-button class="load-btn" @click="loadOpen = true">
        <el-icon><Timer /></el-icon>
        <span>{{ $t('apitest.loadTest') }}</span>
      </el-button>
      <el-tooltip :content="$t('apitest.copyCurl')" placement="bottom">
        <el-button class="curl-btn" @click="copyCurl">
          <el-icon><CopyDocument /></el-icon>
        </el-button>
      </el-tooltip>
    </div>

    <div class="req-panel">
      <div class="req-tabbar">
        <button type="button" class="req-tab" :class="{ active: reqTab === 'params' }" @click="reqTab = 'params'">
          {{ $t('apitest.params') }}
          <span v-if="paramCount" class="tab-count">{{ paramCount }}</span>
        </button>
        <button type="button" class="req-tab" :class="{ active: reqTab === 'headers' }" @click="reqTab = 'headers'">
          {{ $t('apitest.headers') }}
          <span v-if="headerCount" class="tab-count">{{ headerCount }}</span>
        </button>
        <button type="button" class="req-tab" :class="{ active: reqTab === 'body' }" @click="reqTab = 'body'">
          {{ $t('apitest.body') }}
          <span v-if="req.bodyType && req.bodyType !== 'none'" class="tab-dot"></span>
        </button>
        <button type="button" class="req-tab" :class="{ active: reqTab === 'auth' }" @click="reqTab = 'auth'">
          {{ $t('apitest.auth') }}
          <span v-if="req.auth && req.auth.type !== 'none'" class="tab-dot"></span>
        </button>
        <button type="button" class="req-tab" :class="{ active: reqTab === 'assertions' }" @click="reqTab = 'assertions'">
          {{ $t('apitest.assertions') }}
          <span v-if="assertionCount" class="tab-count">{{ assertionCount }}</span>
        </button>
        <button type="button" class="req-tab" :class="{ active: reqTab === 'extractions' }" @click="reqTab = 'extractions'">
          {{ $t('apitest.extractions') }}
          <span v-if="extractionCount" class="tab-count">{{ extractionCount }}</span>
        </button>
        <button type="button" class="req-tab" :class="{ active: reqTab === 'settings' }" @click="reqTab = 'settings'">
          {{ $t('apitest.settingsTab') }}
        </button>
      </div>

      <div class="req-pane">
        <KeyValueRows
          v-if="reqTab === 'params'"
          :rows="req.params"
          :key-placeholder="$t('apitest.paramKeyPlaceholder')"
          :value-placeholder="$t('apitest.paramValuePlaceholder')"
        />

        <KeyValueRows
          v-else-if="reqTab === 'headers'"
          :rows="req.headers"
          key-placeholder="Header"
          :value-placeholder="$t('apitest.valuePlaceholder')"
        />

        <div v-else-if="reqTab === 'body'" class="body-pane">
          <div class="body-types">
            <button
              v-for="bt in BODY_TYPES"
              :key="bt.id"
              type="button"
              class="body-type"
              :class="{ active: (req.bodyType || 'none') === bt.id }"
              @click="setBodyType(bt.id)"
            >{{ $t(bt.labelKey) }}</button>
            <span class="body-spacer"></span>
            <el-select
              v-if="req.bodyType === 'raw'"
              v-model="req.rawType"
              size="small"
              class="raw-type-select"
              :placeholder="$t('apitest.rawContentType')"
            >
              <el-option v-for="ct in RAW_CONTENT_TYPES" :key="ct" :label="ct" :value="ct" />
            </el-select>
            <button v-if="req.bodyType === 'json'" type="button" class="body-tool" @click="formatJson">
              <el-icon><MagicStick /></el-icon>
              <span>{{ $t('apitest.formatJson') }}</span>
            </button>
          </div>
          <KeyValueRows
            v-if="req.bodyType === 'form'"
            :rows="req.form"
            key-placeholder="Key"
            :value-placeholder="$t('apitest.valuePlaceholder')"
          />
          <FormDataRows
            v-else-if="req.bodyType === 'formdata'"
            :rows="req.form"
          />
          <el-input
            v-else-if="req.bodyType === 'json' || req.bodyType === 'xml' || req.bodyType === 'raw'"
            v-model="req.body"
            type="textarea"
            :rows="6"
            resize="none"
            class="body-textarea"
            :placeholder="req.bodyType === 'json' ? '{ }' : req.bodyType === 'xml' ? '<root></root>' : ''"
            spellcheck="false"
          />
          <div v-else class="body-none">{{ $t('apitest.bodyNoneHint') }}</div>
        </div>

        <div v-else-if="reqTab === 'auth'" class="auth-pane">
          <div class="pane-row">
            <span class="pane-label">{{ $t('apitest.authType') }}</span>
            <el-select v-model="req.auth.type" size="small" class="auth-select">
              <el-option v-for="a in AUTH_OPTIONS" :key="a.value" :label="$t(a.labelKey)" :value="a.value" />
            </el-select>
          </div>
          <template v-if="req.auth.type === 'bearer'">
            <div class="pane-row">
              <span class="pane-label">{{ $t('apitest.authToken') }}</span>
              <el-input v-model="req.auth.token" class="pane-input" spellcheck="false" :placeholder="$t('apitest.authTokenPlaceholder')" />
            </div>
            <div class="pane-hint">{{ $t('apitest.authBearerHint') }} <code>Authorization: Bearer &lt;token&gt;</code></div>
          </template>
          <template v-else-if="req.auth.type === 'basic'">
            <div class="pane-row">
              <span class="pane-label">{{ $t('apitest.authUsername') }}</span>
              <el-input v-model="req.auth.username" class="pane-input" spellcheck="false" />
            </div>
            <div class="pane-row">
              <span class="pane-label">{{ $t('apitest.authPassword') }}</span>
              <el-input v-model="req.auth.password" class="pane-input" type="password" show-password spellcheck="false" />
            </div>
            <div class="pane-hint">{{ $t('apitest.authBasicHint') }} <code>Authorization: Basic &lt;base64(用户:密码)&gt;</code></div>
          </template>
          <template v-else-if="req.auth.type === 'apikey'">
            <div class="pane-row">
              <span class="pane-label">{{ $t('apitest.authKey') }}</span>
              <el-input v-model="req.auth.key" class="pane-input" spellcheck="false" placeholder="X-API-Key" />
            </div>
            <div class="pane-row">
              <span class="pane-label">{{ $t('apitest.authValue') }}</span>
              <el-input v-model="req.auth.value" class="pane-input" spellcheck="false" />
            </div>
            <div class="pane-row">
              <span class="pane-label">{{ $t('apitest.authIn') }}</span>
              <el-select v-model="req.auth.in" size="small" class="auth-select">
                <el-option :label="$t('apitest.authInHeader')" value="header" />
                <el-option :label="$t('apitest.authInQuery')" value="query" />
              </el-select>
            </div>
            <div class="pane-hint">{{ $t('apitest.authApiKeyHint') }}</div>
          </template>
          <div v-else class="pane-hint">{{ $t('apitest.authNoneHint') }}</div>
        </div>

        <div v-else-if="reqTab === 'assertions'" class="assert-pane">
          <div v-if="req.assertions.length" class="pane-toolbar">
            <span class="body-spacer"></span>
            <button type="button" class="body-tool assert-add" @click="addAssertion">
              <el-icon><Plus /></el-icon>
              <span>{{ $t('apitest.assertAdd') }}</span>
            </button>
          </div>
          <div v-if="!req.assertions.length" class="pane-empty-card">
            <span class="pec-ic"><el-icon><Aim /></el-icon></span>
            <div class="pec-title">{{ $t('apitest.assertEmpty') }}</div>
            <div class="pec-sub">{{ $t('apitest.assertEmptySub') }}</div>
            <button type="button" class="pane-add-btn assert-add" @click="addAssertion">
              <el-icon><Plus /></el-icon>
              <span>{{ $t('apitest.assertAdd') }}</span>
            </button>
          </div>
          <div v-else class="rule-table">
            <div class="rule-head assert-head">
              <span></span>
              <span>{{ $t('apitest.ruleType') }}</span>
              <span>{{ $t('apitest.ruleFields') }}</span>
              <span></span>
            </div>
            <div
              v-for="(a, i) in req.assertions"
              :key="a.uid"
              class="rule-row assert-row"
              :class="{ 'no-expr': !assertHasExpr(a.type) }"
            >
              <el-checkbox v-model="a.enabled" class="assert-check" />
              <el-select v-model="a.type" size="small" class="assert-type">
                <el-option v-for="at in ASSERTION_TYPE_OPTIONS" :key="at.value" :label="$t(at.labelKey)" :value="at.value" />
              </el-select>
              <el-input
                v-if="assertHasExpr(a.type)"
                v-model="a.expr"
                class="assert-expr"
                :placeholder="assertExprPlaceholder(a.type)"
                spellcheck="false"
              />
              <el-input
                v-model="a.expected"
                class="assert-expected"
                :placeholder="assertExpectedPlaceholder(a.type)"
                spellcheck="false"
              />
              <button type="button" class="kv-del" :title="$t('apitest.delete')" @click="req.assertions.splice(i, 1)">
                <el-icon><Close /></el-icon>
              </button>
            </div>
          </div>
        </div>

        <div v-else-if="reqTab === 'extractions'" class="extract-pane">
          <div v-if="req.extractions.length" class="pane-toolbar">
            <span class="body-spacer"></span>
            <button type="button" class="body-tool extract-add" @click="addExtraction">
              <el-icon><Plus /></el-icon>
              <span>{{ $t('apitest.extractAdd') }}</span>
            </button>
          </div>
          <div v-if="!req.extractions.length" class="pane-empty-card">
            <span class="pec-ic"><el-icon><Filter /></el-icon></span>
            <div class="pec-title">{{ $t('apitest.extractEmpty') }}</div>
            <div class="pec-sub">{{ $t('apitest.extractEmptySub') }}</div>
            <button type="button" class="pane-add-btn extract-add" @click="addExtraction">
              <el-icon><Plus /></el-icon>
              <span>{{ $t('apitest.extractAdd') }}</span>
            </button>
          </div>
          <div v-else class="rule-table">
            <div class="rule-head extract-head">
              <span></span>
              <span>{{ $t('apitest.ruleType') }}</span>
              <span>{{ $t('apitest.extractExprCol') }}</span>
              <span></span>
              <span>{{ $t('apitest.extractVarCol') }}</span>
              <span></span>
            </div>
            <div v-for="(ex, i) in req.extractions" :key="ex.uid" class="rule-row extract-row">
              <el-checkbox v-model="ex.enabled" class="assert-check" />
              <el-select v-model="ex.type" size="small" class="extract-type">
                <el-option v-for="et in EXTRACTION_TYPE_OPTIONS" :key="et.value" :label="$t(et.labelKey)" :value="et.value" />
              </el-select>
              <el-input
                v-model="ex.expr"
                class="extract-expr"
                :disabled="ex.type === 'status'"
                :placeholder="extractExprPlaceholder(ex.type)"
                spellcheck="false"
              />
              <span class="extract-arrow">→</span>
              <el-input v-model="ex.varName" class="extract-var" :placeholder="$t('apitest.extractVarPlaceholder')" spellcheck="false" />
              <button type="button" class="kv-del" :title="$t('apitest.delete')" @click="req.extractions.splice(i, 1)">
                <el-icon><Close /></el-icon>
              </button>
            </div>
          </div>
        </div>

        <div v-else class="settings-pane">
          <div class="settings-top">
            <div class="setting-card">
              <div class="setting-info">
                <div class="setting-title">{{ $t('apitest.timeoutMs') }}</div>
                <div class="setting-desc">{{ $t('apitest.timeoutDesc') }}</div>
              </div>
              <div class="setting-ctrl">
                <el-input-number
                  v-model="req.timeoutMs"
                  :min="100"
                  :max="300000"
                  :step="1000"
                  controls-position="right"
                  size="small"
                  class="setting-num"
                />
                <span class="setting-unit">ms</span>
              </div>
            </div>
            <div class="setting-card">
              <div class="setting-info">
                <div class="setting-title">{{ $t('apitest.followRedirects') }}</div>
                <div class="setting-desc">{{ $t('apitest.followRedirectsDesc') }}</div>
              </div>
              <div class="setting-ctrl">
                <el-switch v-model="req.followRedirects" />
              </div>
            </div>
          </div>
          <div class="setting-card column">
            <div class="setting-info">
              <div class="setting-title">{{ $t('apitest.description') }}</div>
              <div class="setting-desc">{{ $t('apitest.descriptionDesc') }}</div>
            </div>
            <el-input
              v-model="req.description"
              type="textarea"
              :rows="2"
              resize="none"
              class="body-textarea desc-input"
              :placeholder="$t('apitest.descriptionPlaceholder')"
            />
          </div>
        </div>
      </div>
    </div>

    <div class="resp-panel">
      <div class="resp-head">
        <span class="resp-title">{{ $t('apitest.response') }}</span>
        <template v-if="response">
          <span class="resp-badge" :class="statusClass">{{ statusLabel }}</span>
          <span class="resp-meta">{{ $t('apitest.time') }} <b>{{ response.timeMs }} ms</b></span>
          <span class="resp-meta">{{ $t('apitest.size') }} <b>{{ sizeText }}</b></span>
          <span v-if="response.truncated" class="resp-trunc">{{ $t('apitest.truncated') }}</span>
          <span
            v-if="activeAssertions.length"
            class="resp-assert-badge"
            :class="assertAllPass ? 'is-ok' : 'is-bad'"
          >{{ $t('apitest.assertBadge', { pass: assertPassCount, total: assertResults.length || activeAssertions.length }) }}</span>
          <span class="resp-spacer"></span>
          <el-tooltip :content="$t('apitest.downloadBody')" placement="bottom">
            <button type="button" class="resp-icon-btn resp-download" @click="downloadBody"><el-icon><Download /></el-icon></button>
          </el-tooltip>
          <el-tooltip :content="$t('apitest.copy')" placement="bottom">
            <button type="button" class="resp-icon-btn resp-copy" @click="copyBody"><el-icon><CopyDocument /></el-icon></button>
          </el-tooltip>
        </template>
      </div>

      <template v-if="response">
        <div class="resp-tabs">
          <button type="button" class="resp-tab resp-tab-body" :class="{ active: respTab === 'body' }" @click="respTab = 'body'">{{ $t('apitest.body') }}</button>
          <button type="button" class="resp-tab resp-tab-headers" :class="{ active: respTab === 'headers' }" @click="respTab = 'headers'">
            {{ $t('apitest.respHeaders') }}<span class="rt-count">{{ (response.headers || []).length }}</span>
          </button>
          <button type="button" class="resp-tab resp-tab-cookies" :class="{ active: respTab === 'cookies' }" @click="respTab = 'cookies'">
            Cookies<span class="rt-count">{{ responseCookies.length }}</span>
          </button>
          <button
            v-if="activeAssertions.length || assertResults.length"
            type="button"
            class="resp-tab resp-tab-asserts"
            :class="{ active: respTab === 'asserts', 'is-bad': assertResults.length && !assertAllPass }"
            @click="respTab = 'asserts'"
          >
            {{ $t('apitest.assertions') }}
            <span class="rt-count">{{ assertPassCount }}/{{ assertResults.length || activeAssertions.length }}</span>
          </button>
          <button
            v-if="activeExtractions.length || extractResults.length"
            type="button"
            class="resp-tab resp-tab-extracts"
            :class="{ active: respTab === 'extracts' }"
            @click="respTab = 'extracts'"
          >
            {{ $t('apitest.extractions') }}
            <span class="rt-count">{{ extractResults.filter((e) => e.ok).length }}/{{ extractResults.length || activeExtractions.length }}</span>
          </button>
          <div v-if="respTab === 'body'" class="resp-seg resp-seg-inline">
            <button type="button" class="seg-btn" :class="{ active: respView === 'pretty' }" @click="respView = 'pretty'">Pretty</button>
            <button type="button" class="seg-btn" :class="{ active: respView === 'raw' }" @click="respView = 'raw'">RAW</button>
            <button
              v-if="canPreview"
              type="button"
              class="seg-btn seg-preview"
              :class="{ active: respView === 'preview' }"
              @click="respView = 'preview'"
            >{{ $t('apitest.preview') }}</button>
          </div>
        </div>

        <div class="resp-content">
          <template v-if="respTab === 'headers'">
            <div class="resp-scroll">
              <div v-for="(h, i) in response.headers || []" :key="i" class="resp-header-row">
                <span class="rh-name">{{ h.name }}</span>
                <span class="rh-value">{{ h.value }}</span>
              </div>
              <div v-if="!response.headers || !response.headers.length" class="resp-none">{{ $t('apitest.noHeaders') }}</div>
            </div>
          </template>

          <template v-else-if="respTab === 'cookies'">
            <div class="resp-scroll">
              <div v-if="!responseCookies.length" class="resp-none">{{ $t('apitest.noCookies') }}</div>
              <div v-for="(c, i) in responseCookies" :key="i" class="cookie-row">
                <div class="cookie-main">
                  <span class="cookie-name">{{ c.name }}</span>
                  <span class="cookie-eq">=</span>
                  <span class="cookie-value">{{ c.value }}</span>
                </div>
                <div class="cookie-attrs">
                  <span v-if="c.path" class="cookie-attr">Path={{ c.path }}</span>
                  <span v-if="c.domain" class="cookie-attr">Domain={{ c.domain }}</span>
                  <span v-if="c.expires" class="cookie-attr">Expires={{ c.expires }}</span>
                  <span v-if="c.sameSite" class="cookie-attr">SameSite={{ c.sameSite }}</span>
                  <span v-if="c.httpOnly" class="cookie-attr is-hl">HttpOnly</span>
                  <span v-if="c.secure" class="cookie-attr is-hl">Secure</span>
                </div>
              </div>
            </div>
          </template>

          <template v-else-if="respTab === 'asserts'">
            <div class="resp-scroll">
              <div v-if="!assertResults.length" class="resp-none">{{ $t('apitest.assertNotRun') }}</div>
              <div v-for="a in assertResults" :key="a.uid" class="assert-result" :class="a.pass ? 'is-ok' : 'is-bad'">
                <el-icon class="ar-ic"><CircleCheckFilled v-if="a.pass" /><CircleCloseFilled v-else /></el-icon>
                <span class="ar-label">{{ assertResultLabel(a) }}</span>
                <span class="ar-actual">{{ a.actual }}</span>
              </div>
            </div>
          </template>

          <template v-else-if="respTab === 'extracts'">
            <div class="resp-scroll">
              <div v-if="!extractResults.length" class="resp-none">{{ $t('apitest.extractNotRun') }}</div>
              <div v-for="ex in extractResults" :key="ex.uid" class="assert-result" :class="ex.ok ? 'is-ok' : 'is-bad'">
                <el-icon class="ar-ic"><CircleCheckFilled v-if="ex.ok" /><CircleCloseFilled v-else /></el-icon>
                <span class="ar-label">{{ ex.varName }}</span>
                <span class="ar-actual">{{ ex.ok ? ex.value : $t('apitest.assertMissing') }}</span>
              </div>
            </div>
          </template>

          <template v-else>
            <div class="resp-body">
              <div v-if="response.ok === false" class="resp-error">
                <el-icon class="resp-error-ic"><WarningFilled /></el-icon>
                <div class="resp-error-body">
                  <div class="resp-error-title">{{ $t('apitest.requestFailed') }}</div>
                  <div class="resp-error-text">{{ response.error }}</div>
                </div>
              </div>
              <template v-else-if="respView === 'preview' && canPreview">
                <img v-if="isImage" :src="imageSrc" class="resp-img" alt="response" />
                <iframe v-else-if="isHtml" :srcdoc="String(response.body || '')" sandbox="" class="resp-iframe"></iframe>
              </template>
              <div v-else-if="response.binary && !response.body" class="resp-empty">
                <span>{{ $t('apitest.binaryBodyHint', { type: response.contentType || 'binary' }) }}</span>
              </div>
              <div v-else-if="!String(response.body || '')" class="resp-empty">
                <span>{{ $t('apitest.emptyBody') }}</span>
              </div>
              <pre v-else class="resp-pre">{{ displayBody }}</pre>
            </div>
          </template>
        </div>
      </template>

      <div v-else class="resp-body">
        <div class="resp-empty">
          <el-icon class="resp-empty-ic"><Promotion /></el-icon>
          <span>{{ $t('apitest.responseEmpty') }}</span>
        </div>
      </div>
    </div>

    <LoadTestDialog v-model="loadOpen" :request="req" />
  </div>
</template>

<script setup>
import { computed, onBeforeUnmount, ref } from 'vue'
import { ElMessage } from 'element-plus'
import {
  Promotion, Timer, CopyDocument, MagicStick, WarningFilled, Download, Plus, Close,
  CircleCheckFilled, CircleCloseFilled, Aim, Filter
} from '@element-plus/icons-vue'
import { t } from '../../utils/i18n'
import { errMsg } from '../../utils/errMsg'
import { sendApiRequest } from '../../api/apitest'
import {
  HTTP_METHODS, RAW_CONTENT_TYPES,
  normalizeRequest, createAssertion, createExtraction, buildPayload, formatBytes, toCurl,
  pushHistory, evaluateAssertions, runExtractions, activeEnvironment
} from './store'
import KeyValueRows from './KeyValueRows.vue'
import FormDataRows from './FormDataRows.vue'
import LoadTestDialog from './LoadTestDialog.vue'

const props = defineProps({
  request: { type: Object, required: true }
})

const req = props.request
normalizeRequest(req)
if (!req.auth) req.auth = { type: 'none', token: '', username: '', password: '', key: '', value: '', in: 'header' }
if (!Array.isArray(req.assertions)) req.assertions = []
if (!Array.isArray(req.extractions)) req.extractions = []

const BODY_TYPES = [
  { id: 'none', labelKey: 'apitest.bodyNone' },
  { id: 'json', labelKey: 'apitest.bodyJson' },
  { id: 'xml', labelKey: 'apitest.bodyXml' },
  { id: 'raw', labelKey: 'apitest.bodyRaw' },
  { id: 'form', labelKey: 'apitest.bodyForm' },
  { id: 'formdata', labelKey: 'apitest.bodyFormdata' }
]
const AUTH_OPTIONS = [
  { value: 'none', labelKey: 'apitest.auth_none' },
  { value: 'bearer', labelKey: 'apitest.auth_bearer' },
  { value: 'basic', labelKey: 'apitest.auth_basic' },
  { value: 'apikey', labelKey: 'apitest.auth_apikey' }
]
const ASSERTION_TYPE_OPTIONS = [
  { value: 'status', labelKey: 'apitest.assertType_status' },
  { value: 'jsonPath', labelKey: 'apitest.assertType_jsonPath' },
  { value: 'header', labelKey: 'apitest.assertType_header' },
  { value: 'body', labelKey: 'apitest.assertType_body' },
  { value: 'time', labelKey: 'apitest.assertType_time' }
]
const EXTRACTION_TYPE_OPTIONS = [
  { value: 'jsonPath', labelKey: 'apitest.extractType_jsonPath' },
  { value: 'header', labelKey: 'apitest.extractType_header' },
  { value: 'status', labelKey: 'apitest.extractType_status' }
]

const reqTab = ref('params')
const sending = ref(false)
const response = ref(null)
const respView = ref('pretty')
const respTab = ref('body')
const loadOpen = ref(false)
const assertResults = ref([])
const extractResults = ref([])
let controller = null
let aborted = false

const paramCount = computed(() => (req.params || []).filter((r) => r.enabled !== false && String(r.key || '').trim()).length)
const headerCount = computed(() => (req.headers || []).filter((r) => r.enabled !== false && String(r.key || '').trim()).length)
const assertionCount = computed(() => (req.assertions || []).filter((a) => a.enabled !== false).length)
const extractionCount = computed(() => (req.extractions || []).filter((e) => e.enabled !== false && String(e.varName || '').trim()).length)
const activeAssertions = computed(() => (req.assertions || []).filter((a) => a && a.enabled !== false))
const activeExtractions = computed(() => (req.extractions || []).filter((e) => e && e.enabled !== false && String(e.varName || '').trim()))
const envName = computed(() => activeEnvironment()?.name || '')

const assertPassCount = computed(() => assertResults.value.filter((a) => a.pass).length)
const assertAllPass = computed(() => {
  if (!assertResults.value.length) return activeAssertions.value.length === 0
  return assertResults.value.every((a) => a.pass)
})

const sizeText = computed(() => formatBytes(response.value?.size))
const statusLabel = computed(() => {
  const r = response.value
  if (!r) return ''
  if (!r.ok) return 'ERR'
  const text = `${r.status || ''} ${r.statusText || ''}`.trim()
  return text || '—'
})
const statusClass = computed(() => {
  const r = response.value
  if (!r || !r.ok) return 'is-bad'
  const s = Number(r.status)
  if (s >= 200 && s < 300) return 'is-ok'
  if (s >= 300 && s < 400) return 'is-warn'
  return 'is-bad'
})

const respContentType = computed(() => String(response.value?.contentType || '').toLowerCase())
const isImage = computed(() => respContentType.value.startsWith('image/') && !!response.value?.bodyBase64)
const isHtml = computed(() => respContentType.value.includes('text/html') && !!response.value?.body)
const canPreview = computed(() => isImage.value || isHtml.value)
const imageSrc = computed(() => {
  if (!isImage.value) return ''
  const mime = respContentType.value.split(';')[0].trim() || 'image/png'
  return `data:${mime};base64,${response.value.bodyBase64}`
})

const responseCookies = computed(() => {
  const headers = response.value?.headers || []
  return headers
    .filter((h) => String(h.name || '').toLowerCase() === 'set-cookie')
    .map((h) => {
      const parts = String(h.value || '').split(';').map((s) => s.trim()).filter(Boolean)
      const nv = parts.shift() || ''
      const at = nv.indexOf('=')
      const cookie = {
        name: at >= 0 ? nv.slice(0, at) : nv,
        value: at >= 0 ? nv.slice(at + 1) : '',
        path: '', domain: '', expires: '', sameSite: '', httpOnly: false, secure: false
      }
      for (const part of parts) {
        const eq = part.indexOf('=')
        const k = (eq >= 0 ? part.slice(0, eq) : part).trim().toLowerCase()
        const v = eq >= 0 ? part.slice(eq + 1).trim() : ''
        if (k === 'path') cookie.path = v
        else if (k === 'domain') cookie.domain = v
        else if (k === 'expires') cookie.expires = v
        else if (k === 'samesite') cookie.sameSite = v
        else if (k === 'httponly') cookie.httpOnly = true
        else if (k === 'secure') cookie.secure = true
      }
      return cookie
    })
})

const displayBody = computed(() => {
  const r = response.value
  if (!r) return ''
  let text = String(r.body || '')
  if (respView.value === 'pretty') {
    const ct = String(r.contentType || '').toLowerCase()
    const trim = text.trim()
    const looksJson = ct.includes('json') || /^[[{"]/.test(trim)
    if (text && looksJson) {
      try { text = JSON.stringify(JSON.parse(text), null, 2) } catch { /* 非 JSON 时原样显示 */ }
    } else if (text && (ct.includes('xml') || /^<[a-zA-Z?]/.test(trim))) {
      text = prettyXml(text)
    }
  }
  const LIMIT = 500000
  if (text.length > LIMIT) text = `${text.slice(0, LIMIT)}\n\n… ${t('apitest.truncatedShort')}`
  return text
})

const prettyXml = (xml) => {
  try {
    const text = xml.replace(/>\s*</g, '>\n<').trim()
    let level = 0
    return text.split('\n').map((line) => {
      const trimmed = line.trim()
      if (/^<\/[^>]+>/.test(trimmed)) level = Math.max(0, level - 1)
      const out = '  '.repeat(level) + trimmed
      if (/^<[^!?/][^>]*[^/]>$/.test(trimmed) && !/<\/[^>]+>$/.test(trimmed) && !/^<[^>]+\/>$/.test(trimmed)) level += 1
      return out
    }).join('\n')
  } catch { return xml }
}

const assertResultLabel = (a) => {
  if (a.type === 'status') return `${t('apitest.assertStatus')} ${a.expected || '2xx/3xx'}`
  if (a.type === 'time') return `${t('apitest.assertTime')} ≤ ${a.expected} ms`
  if (a.type === 'body') return `${t('apitest.assertBody')} ${a.expected}`
  if (a.type === 'jsonPath') return `${t('apitest.assertJsonPath')} ${a.expr}${String(a.expected || '').trim() ? ` = ${a.expected}` : ` ${t('apitest.assertExists')}`}`
  if (a.type === 'header') return `${t('apitest.assertHeader')} ${a.expr}${String(a.expected || '').trim() ? ` ${t('apitest.assertContains')} ${a.expected}` : ` ${t('apitest.assertExists')}`}`
  return a.type || ''
}

const assertHasExpr = (type) => type === 'jsonPath' || type === 'header'

const assertExprPlaceholder = (type) => {
  if (type === 'jsonPath') return 'data.id'
  if (type === 'header') return 'Content-Type'
  return ''
}
const assertExpectedPlaceholder = (type) => {
  if (type === 'status') return t('apitest.expectStatusPlaceholder')
  if (type === 'time') return t('apitest.assertTimePlaceholder')
  if (type === 'body') return t('apitest.assertBodyPlaceholder')
  if (type === 'jsonPath') return t('apitest.assertExpectedPlaceholder')
  if (type === 'header') return t('apitest.assertHeaderExpectedPlaceholder')
  return ''
}
const extractExprPlaceholder = (type) => {
  if (type === 'jsonPath') return 'data.token'
  if (type === 'header') return 'X-Request-Id'
  return t('apitest.extractStatusPlaceholder')
}
const addAssertion = () => {
  req.assertions.push(createAssertion('status'))
}
const addExtraction = () => {
  if (!Array.isArray(req.extractions)) req.extractions = []
  req.extractions.push(createExtraction('jsonPath'))
}

const emptyErrorResponse = (message, startedAt) => ({
  ok: false,
  status: 0,
  statusText: '',
  timeMs: startedAt ? Date.now() - startedAt : 0,
  size: 0,
  truncated: false,
  contentType: '',
  headers: [],
  body: '',
  error: message
})

const applyResult = (res, payload) => {
  response.value = res
  respTab.value = 'body'
  respView.value = (res.binary && String(res.contentType || '').toLowerCase().startsWith('image/')) ? 'preview' : 'pretty'
  assertResults.value = evaluateAssertions(req.assertions, res)
  extractResults.value = runExtractions(req.extractions, res)
  pushHistory(req, payload, res)
  const okExtracts = extractResults.value.filter((e) => e.ok).length
  if (okExtracts) {
    ElMessage.success(t('apitest.extractedVars', { n: okExtracts, env: envName.value }))
  }
}

const send = async () => {
  if (sending.value) return
  if (!String(req.url || '').trim()) {
    ElMessage.warning(t('apitest.needUrl'))
    return
  }
  sending.value = true
  aborted = false
  const startedAt = Date.now()
  let payload = null
  try {
    controller = typeof AbortController !== 'undefined' ? new AbortController() : null
    payload = buildPayload(req)
    const res = await sendApiRequest(payload, { signal: controller?.signal })
    if (aborted) return
    applyResult(res && typeof res === 'object' ? res : emptyErrorResponse('empty response', startedAt), payload)
  } catch (e) {
    if (aborted || e?.code === 'ERR_CANCELED' || e?.name === 'CanceledError' || e?.name === 'AbortError') return
    const errRes = emptyErrorResponse(errMsg(e), startedAt)
    // 构建载荷本身失败（如 Form-Data 文件字段未选文件）时 payload 仍为空，不要再次调用 buildPayload
    applyResult(errRes, payload)
  } finally {
    sending.value = false
    controller = null
  }
}

const cancelSend = () => {
  aborted = true
  controller?.abort()
  sending.value = false
}

const formatJson = () => {
  const raw = String(req.body || '').trim()
  if (!raw) return
  try {
    req.body = JSON.stringify(JSON.parse(raw), null, 2)
  } catch {
    ElMessage.warning(t('apitest.jsonInvalid'))
  }
}

const setBodyType = (id) => {
  req.bodyType = id
  if (id === 'formdata') {
    if (!Array.isArray(req.form)) req.form = []
    for (const row of req.form) {
      if (row && !row.kind) row.kind = 'text'
    }
  }
}

const copyBody = async () => {
  const r = response.value
  if (!r) return
  try {
    await navigator.clipboard.writeText(String(r.body || ''))
    ElMessage.success(t('apitest.copied'))
  } catch {
    ElMessage.error(t('apitest.copyFail'))
  }
}

const suggestedFileName = () => {
  try {
    const u = new URL(buildPayload(req).url)
    const seg = u.pathname.split('/').filter(Boolean).pop()
    if (seg && /\.\w{1,8}$/.test(seg)) return seg
  } catch { /* 无效 URL 时回退扩展名 */ }
  const mime = String(response.value?.contentType || '').split(';')[0].trim().toLowerCase()
  const ext = {
    'application/json': 'json', 'text/html': 'html', 'text/plain': 'txt',
    'text/xml': 'xml', 'application/xml': 'xml', 'text/css': 'css', 'application/javascript': 'js',
    'image/png': 'png', 'image/jpeg': 'jpg', 'image/gif': 'gif', 'image/webp': 'webp',
    'image/svg+xml': 'svg', 'application/pdf': 'pdf'
  }[mime] || 'txt'
  return `response.${ext}`
}

const downloadBody = () => {
  const r = response.value
  if (!r) return
  try {
    let blob
    if (r.binary && r.bodyBase64) {
      const bin = atob(r.bodyBase64)
      const arr = new Uint8Array(bin.length)
      for (let i = 0; i < bin.length; i++) arr[i] = bin.charCodeAt(i)
      blob = new Blob([arr], { type: r.contentType || 'application/octet-stream' })
    } else {
      blob = new Blob([String(r.body || '')], { type: r.contentType || 'text/plain;charset=utf-8' })
    }
    const url = URL.createObjectURL(blob)
    const a = document.createElement('a')
    a.href = url
    a.download = suggestedFileName()
    document.body.appendChild(a)
    a.click()
    a.remove()
    setTimeout(() => URL.revokeObjectURL(url), 1500)
  } catch {
    ElMessage.error(t('apitest.downloadFail'))
  }
}

const copyCurl = async () => {
  try {
    const payload = buildPayload(req)
    await navigator.clipboard.writeText(toCurl({
      method: payload.method,
      url: payload.url,
      headers: payload.headers,
      body: payload.body,
      form: payload.formFields || null
    }))
    ElMessage.success(t('apitest.curlCopied'))
  } catch {
    ElMessage.error(t('apitest.copyFail'))
  }
}

const onKeydown = (e) => {
  if ((e.ctrlKey || e.metaKey) && e.key === 'Enter') {
    e.preventDefault()
    send()
  }
}

onBeforeUnmount(() => {
  aborted = true
  try { controller?.abort() } catch { /* 已结束的控制器忽略 */ }
})
</script>

<style scoped>
.api-editor {
  height: 100%;
  min-height: 0;
  display: flex;
  flex-direction: column;
  gap: 10px;
  padding: 10px 12px 12px;
  box-sizing: border-box;
}

.req-bar { display: flex; align-items: center; gap: 8px; flex-shrink: 0; }
.method-select { width: 108px; flex-shrink: 0; }
.method-select :deep(.el-select__wrapper) {
  background: var(--dc-bg-input);
  box-shadow: inset 0 0 0 1px var(--dc-border);
  border-radius: 8px;
  min-height: 32px;
}
.method-select :deep(.el-select__wrapper.is-focused) { box-shadow: inset 0 0 0 1px var(--dc-primary), 0 0 0 3px var(--dc-primary-wash); }
.method-select :deep(.el-select__selected-item) { font-weight: 700; font-size: 13px; font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace; }
.url-input { flex: 1; min-width: 0; }
.url-input :deep(.el-input__wrapper) {
  background: var(--dc-bg-input);
  box-shadow: inset 0 0 0 1px var(--dc-border);
  border-radius: 8px;
  min-height: 32px;
}
.url-input :deep(.el-input__wrapper:hover) { box-shadow: inset 0 0 0 1px var(--dc-border-hover); }
.url-input :deep(.el-input__wrapper.is-focus) { box-shadow: inset 0 0 0 1px var(--dc-primary), 0 0 0 3px var(--dc-primary-wash); }
.url-input :deep(.el-input__inner) { font-size: 13px; color: var(--dc-text); font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace; }
.req-bar .send-btn,
.req-bar .cancel-btn,
.req-bar .load-btn { height: 32px; flex-shrink: 0; }
.req-bar .send-btn { min-width: 88px; }
.req-bar .curl-btn { width: 32px; height: 32px; padding: 0; flex-shrink: 0; }
.req-bar .el-button + .el-button { margin-left: 0; }

.req-panel {
  flex: 0 0 36%;
  min-height: 170px;
  max-height: 46%;
  display: flex;
  flex-direction: column;
  background: var(--dc-bg-card);
  border: 1px solid var(--dc-border);
  border-radius: 10px;
  overflow: hidden;
}
.req-tabbar {
  flex-shrink: 0;
  display: flex;
  align-items: stretch;
  gap: 2px;
  padding: 0 8px;
  border-bottom: 1px solid var(--dc-border);
  background: var(--dc-bg-soft);
  overflow-x: auto;
  scrollbar-width: none;
}
.req-tabbar::-webkit-scrollbar { display: none; }
.req-tab {
  position: relative;
  display: inline-flex;
  align-items: center;
  gap: 5px;
  height: 34px;
  padding: 0 12px;
  border: none;
  background: transparent;
  color: var(--dc-text-dim);
  font-family: inherit;
  font-size: 13px;
  cursor: pointer;
  flex-shrink: 0;
  transition: color .15s;
}
.req-tab:hover { color: var(--dc-text); }
.req-tab.active { color: var(--dc-primary); font-weight: 600; }
.req-tab.active::after {
  content: '';
  position: absolute;
  left: 10px; right: 10px; bottom: 0;
  height: 2px;
  border-radius: 2px 2px 0 0;
  background: var(--dc-primary);
}
.tab-count {
  display: inline-flex; align-items: center; justify-content: center;
  min-width: 16px; height: 16px; padding: 0 4px;
  border-radius: 999px; background: var(--dc-primary-wash); color: var(--dc-primary);
  font-size: 10.5px; font-weight: 600;
}
.tab-dot { width: 5px; height: 5px; border-radius: 50%; background: currentColor; }
.req-pane { flex: 1; min-height: 0; overflow: auto; padding: 10px 12px; }
.body-pane { display: flex; flex-direction: column; gap: 8px; }
.body-types { display: flex; align-items: center; gap: 6px; flex-wrap: wrap; }
.body-type {
  height: 26px; padding: 0 10px;
  border: 1px solid var(--dc-border); border-radius: 6px;
  background: transparent; color: var(--dc-text-dim);
  font-family: inherit; font-size: 12.5px; cursor: pointer;
  transition: all .15s;
}
.body-type:hover { color: var(--dc-text); border-color: var(--dc-border-hover); }
.body-type.active { color: var(--dc-primary); border-color: var(--dc-primary-light); background: var(--dc-primary-wash); font-weight: 600; }
.body-spacer { flex: 1; }
.body-tool {
  display: inline-flex; align-items: center; gap: 4px;
  height: 26px; padding: 0 9px;
  border: 1px solid var(--dc-border); border-radius: 6px;
  background: transparent; color: var(--dc-text-dim);
  font-family: inherit; font-size: 12.5px; cursor: pointer;
  transition: all .15s;
}
.body-tool:hover { color: var(--dc-primary); border-color: var(--dc-primary-light); background: var(--dc-primary-wash); }
.body-tool .el-icon { font-size: 12px; }
.raw-type-select { width: 200px; }
.body-textarea :deep(.el-textarea__inner) {
  background: var(--dc-bg-input);
  box-shadow: inset 0 0 0 1px var(--dc-border);
  border-radius: 8px;
  color: var(--dc-text);
  font-size: 13px;
  line-height: 1.55;
  font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
  resize: none;
}
.body-textarea :deep(.el-textarea__inner:focus) { box-shadow: inset 0 0 0 1px var(--dc-primary), 0 0 0 3px var(--dc-primary-wash); }
.body-none { padding: 14px 4px; font-size: 12.5px; color: var(--dc-text-weak); }
.pane-hint { font-size: 12px; color: var(--dc-text-dim); line-height: 1.6; }
.pane-hint.inline { flex: 1; min-width: 0; }
.pane-hint code {
  padding: 1px 5px; border-radius: 4px; background: var(--dc-bg-soft); border: 1px solid var(--dc-border);
  font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace; font-size: 11.5px; color: var(--dc-text);
}
.pane-toolbar { display: flex; align-items: center; gap: 8px; margin-bottom: 8px; }
.pane-tip {
  display: inline-flex; align-items: center; gap: 6px;
  min-width: 0; font-size: 12px; line-height: 1.55; color: var(--dc-text-dim);
}
.pane-tip .el-icon { flex-shrink: 0; font-size: 13px; color: var(--dc-primary); }
.pane-empty-card {
  display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 6px;
  padding: 20px 16px; border-radius: 10px;
  border: 1px dashed var(--dc-border-strong); background: var(--dc-bg-soft);
  text-align: center;
}
.pec-ic {
  width: 38px; height: 38px; margin-bottom: 2px; border-radius: 11px;
  display: inline-flex; align-items: center; justify-content: center;
  font-size: 18px; color: var(--dc-primary); background: var(--dc-primary-wash);
}
.pec-title { font-size: 13px; font-weight: 600; color: var(--dc-text); }
.pec-sub { max-width: 430px; font-size: 12px; line-height: 1.6; color: var(--dc-text-dim); }
.pane-add-btn {
  display: inline-flex; align-items: center; gap: 4px;
  height: 28px; margin-top: 6px; padding: 0 12px;
  border: 1px solid var(--dc-primary-light); border-radius: 7px;
  background: var(--dc-primary-wash); color: var(--dc-primary);
  font-family: inherit; font-size: 12.5px; font-weight: 600; cursor: pointer;
  transition: background .15s, color .15s, border-color .15s;
}
.pane-add-btn:hover { background: var(--dc-primary); border-color: var(--dc-primary); color: #fff; }
.pane-add-btn .el-icon { font-size: 12px; }

.auth-pane { display: flex; flex-direction: column; gap: 10px; max-width: 640px; }
.settings-pane { display: flex; flex-direction: column; gap: 10px; }
.settings-top { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 10px; }
.pane-row { display: flex; align-items: center; gap: 10px; }
.pane-label { width: 108px; flex-shrink: 0; font-size: 12.5px; color: var(--dc-text-dim); }
.pane-input { flex: 1; min-width: 0; }
.auth-select { width: 200px; }
.desc-input { flex: 1; width: 100%; }
.setting-card {
  display: flex; align-items: center; justify-content: space-between; gap: 16px;
  padding: 10px 14px; border: 1px solid var(--dc-border-soft); border-radius: 10px;
  background: var(--dc-bg-soft);
}
.setting-card.column { flex-direction: column; align-items: stretch; gap: 6px; }
.setting-card.column .setting-info { flex-direction: row; align-items: baseline; gap: 8px; flex-wrap: wrap; }
.setting-info { min-width: 0; display: flex; flex-direction: column; gap: 3px; }
.setting-title { font-size: 12.5px; font-weight: 600; color: var(--dc-text); flex-shrink: 0; }
.setting-desc { font-size: 11.5px; line-height: 1.5; color: var(--dc-text-dim); }
@media (max-width: 1180px) {
  .settings-top { grid-template-columns: 1fr; }
}
.setting-ctrl { flex-shrink: 0; display: flex; align-items: center; gap: 6px; }
.setting-unit { font-size: 12px; color: var(--dc-text-dim); }
.setting-num { width: 168px; }
.setting-num :deep(.el-input__wrapper) {
  background: var(--dc-bg-input);
  box-shadow: inset 0 0 0 1px var(--dc-border);
  border-radius: 7px;
}
.setting-num :deep(.el-input__wrapper:hover) { box-shadow: inset 0 0 0 1px var(--dc-border-hover); }
.setting-num :deep(.el-input__wrapper.is-focus) { box-shadow: inset 0 0 0 1px var(--dc-primary), 0 0 0 3px var(--dc-primary-wash); }

.assert-pane, .extract-pane { display: flex; flex-direction: column; gap: 8px; }
.rule-table { display: flex; flex-direction: column; gap: 6px; }
.rule-head {
  display: grid; grid-template-columns: 26px 122px minmax(0, 1fr) 28px;
  align-items: center; gap: 8px; padding: 0 9px;
  font-size: 11.5px; color: var(--dc-text-weak);
}
.extract-head { grid-template-columns: 26px 108px minmax(0, 1fr) 16px 170px 28px; }
.rule-row {
  display: grid; align-items: center; gap: 8px;
  padding: 6px 9px; border: 1px solid var(--dc-border-soft); border-radius: 8px;
  background: var(--dc-bg-soft);
  transition: border-color .15s, background .15s;
}
.rule-row:hover { border-color: var(--dc-border); }
.assert-row { grid-template-columns: 26px 122px minmax(0, 1fr) minmax(0, 1fr) 28px; }
.assert-row.no-expr .assert-expected { grid-column: 3 / 5; }
.extract-row { grid-template-columns: 26px 108px minmax(0, 1fr) 16px 170px 28px; }
.assert-check { margin: 0; justify-self: center; }
.assert-type, .extract-type { width: 100%; min-width: 0; }
.assert-expr, .assert-expected, .extract-expr, .extract-var { width: 100%; min-width: 0; }
.extract-arrow { color: var(--dc-text-weak); font-size: 12px; text-align: center; }
.assert-row :deep(.el-input__wrapper),
.extract-row :deep(.el-input__wrapper),
.pane-input :deep(.el-input__wrapper),
.auth-select :deep(.el-select__wrapper),
.assert-type :deep(.el-select__wrapper),
.extract-type :deep(.el-select__wrapper),
.raw-type-select :deep(.el-select__wrapper) {
  background: var(--dc-bg-input);
  box-shadow: inset 0 0 0 1px var(--dc-border);
  border-radius: 6px;
}
.assert-row :deep(.el-input__wrapper:hover),
.extract-row :deep(.el-input__wrapper:hover) { box-shadow: inset 0 0 0 1px var(--dc-border-hover); }
.assert-row :deep(.el-input__wrapper.is-focus),
.extract-row :deep(.el-input__wrapper.is-focus) { box-shadow: inset 0 0 0 1px var(--dc-primary), 0 0 0 3px var(--dc-primary-wash); }
.assert-row :deep(.el-input__inner),
.extract-row :deep(.el-input__inner),
.pane-input :deep(.el-input__inner) {
  color: var(--dc-text);
  font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
  font-size: 12.5px;
}
.kv-del {
  width: 24px; height: 24px; padding: 0; flex-shrink: 0;
  display: inline-flex; align-items: center; justify-content: center;
  border: none; border-radius: 6px; background: transparent;
  color: var(--dc-text-weak); cursor: pointer; transition: color .15s, background .15s;
}
.kv-del:hover { color: var(--dc-danger); background: var(--dc-danger-wash); }
.kv-del .el-icon { font-size: 13px; }

.resp-panel {
  flex: 1;
  min-height: 160px;
  display: flex;
  flex-direction: column;
  background: var(--dc-bg-card);
  border: 1px solid var(--dc-border);
  border-radius: 10px;
  overflow: hidden;
}
.resp-head {
  flex-shrink: 0;
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 10px;
  min-height: 38px;
  padding: 6px 12px;
  border-bottom: 1px solid var(--dc-border);
  background: var(--dc-bg-soft);
}
.resp-title { font-size: 13px; font-weight: 600; color: var(--dc-text); }
.resp-spacer { flex: 1; }
.resp-badge {
  display: inline-flex; align-items: center;
  height: 20px; padding: 0 8px; border-radius: 999px;
  font-size: 12px; font-weight: 700;
  font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
  background: var(--dc-bg-input); color: var(--dc-text-dim);
}
.resp-badge.is-ok { color: var(--dc-success); background: rgba(61, 220, 151, .14); }
.resp-badge.is-warn { color: var(--dc-warning); background: var(--dc-warn-wash); }
.resp-badge.is-bad { color: var(--dc-danger); background: rgba(255, 97, 97, .14); }
.resp-assert-badge {
  display: inline-flex; align-items: center; height: 20px; padding: 0 8px; border-radius: 999px;
  font-size: 11.5px; font-weight: 600;
}
.resp-assert-badge.is-ok { color: var(--dc-success); background: rgba(61, 220, 151, .14); }
.resp-assert-badge.is-bad { color: var(--dc-danger); background: rgba(255, 97, 97, .14); }
.resp-meta { font-size: 12px; color: var(--dc-text-dim); }
.resp-meta b { color: var(--dc-text); font-weight: 600; font-variant-numeric: tabular-nums; }
.resp-trunc { font-size: 11.5px; color: var(--dc-warning); }
.resp-icon-btn {
  width: 26px; height: 26px; padding: 0;
  display: inline-flex; align-items: center; justify-content: center;
  border: none; border-radius: 6px; background: transparent;
  color: var(--dc-text-dim); cursor: pointer; transition: all .15s;
}
.resp-icon-btn:hover { color: var(--dc-primary); background: var(--dc-primary-wash); }
.resp-tabs {
  flex-shrink: 0; display: flex; align-items: stretch; gap: 2px; padding: 0 8px;
  border-bottom: 1px solid var(--dc-border); background: var(--dc-bg-soft);
  overflow-x: auto; scrollbar-width: none;
}
.resp-tabs::-webkit-scrollbar { display: none; }
.resp-tab {
  position: relative; display: inline-flex; align-items: center; gap: 5px; height: 30px;
  padding: 0 10px; border: none; background: transparent; color: var(--dc-text-dim);
  font-family: inherit; font-size: 12.5px; cursor: pointer; flex-shrink: 0; transition: color .15s;
}
.resp-tab:hover { color: var(--dc-text); }
.resp-tab.active { color: var(--dc-primary); font-weight: 600; }
.resp-tab.active::after {
  content: ''; position: absolute; left: 8px; right: 8px; bottom: 0; height: 2px;
  border-radius: 2px 2px 0 0; background: var(--dc-primary);
}
.resp-tab.is-bad { color: var(--dc-danger); }
.rt-count {
  display: inline-flex; align-items: center; justify-content: center;
  min-width: 15px; height: 15px; padding: 0 4px; border-radius: 999px;
  background: var(--dc-bg-input); color: inherit; font-size: 10px; font-weight: 600;
}
.resp-content { flex: 1; min-height: 0; display: flex; flex-direction: column; }
.resp-scroll { flex: 1; min-height: 0; overflow: auto; padding: 8px 12px; }
.resp-seg {
  display: inline-flex; padding: 2px; gap: 2px;
  border-radius: 6px; background: var(--dc-bg-input); border: 1px solid var(--dc-border);
}
.resp-seg-inline { margin-left: auto; align-self: center; flex-shrink: 0; }
.seg-btn {
  height: 22px; padding: 0 8px; border: none; border-radius: 4px;
  background: transparent; color: var(--dc-text-dim);
  font-family: inherit; font-size: 11.5px; font-weight: 600; cursor: pointer;
}
.seg-btn.active { background: var(--dc-primary-wash); color: var(--dc-primary); }
.resp-header-row { display: flex; gap: 10px; padding: 2px 0; font-size: 12px; }
.rh-name { flex: 0 0 180px; color: var(--dc-text-dim); font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace; word-break: break-all; }
.rh-value { flex: 1; min-width: 0; color: var(--dc-text); word-break: break-all; font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace; }
.resp-none { font-size: 12px; color: var(--dc-text-weak); padding: 4px 0; }
.cookie-row { padding: 6px 0; border-bottom: 1px dashed var(--dc-border); display: flex; flex-direction: column; gap: 4px; }
.cookie-row:last-child { border-bottom: none; }
.cookie-main { font-size: 12px; font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace; word-break: break-all; }
.cookie-name { color: var(--dc-primary); font-weight: 600; }
.cookie-eq { color: var(--dc-text-weak); margin: 0 3px; }
.cookie-value { color: var(--dc-text); }
.cookie-attrs { display: flex; flex-wrap: wrap; gap: 6px; }
.cookie-attr { font-size: 11px; color: var(--dc-text-dim); background: var(--dc-bg-soft); border-radius: 4px; padding: 1px 5px; font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace; }
.cookie-attr.is-hl { color: var(--dc-warning); background: var(--dc-warn-wash); }

.assert-result { display: flex; align-items: flex-start; gap: 7px; padding: 5px 0; font-size: 12.5px; border-bottom: 1px dashed var(--dc-border); }
.assert-result:last-child { border-bottom: none; }
.assert-result.is-ok .ar-ic { color: var(--dc-success); }
.assert-result.is-bad .ar-ic { color: var(--dc-danger); }
.ar-ic { font-size: 14px; margin-top: 1px; flex-shrink: 0; }
.ar-label { flex: 0 0 auto; max-width: 55%; color: var(--dc-text); word-break: break-all; }
.ar-actual { flex: 1; min-width: 0; color: var(--dc-text-dim); font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace; font-size: 12px; word-break: break-all; }
.assert-result.is-bad .ar-actual { color: var(--dc-danger); }

.resp-body { flex: 1; min-height: 0; overflow: auto; }
.resp-empty {
  height: 100%;
  min-height: 110px;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 8px;
  color: var(--dc-text-weak);
  font-size: 12.5px;
  text-align: center;
  padding: 0 20px;
}
.resp-empty-ic { font-size: 22px; opacity: .55; }
.resp-pre {
  margin: 0;
  padding: 10px 12px;
  font-size: 12.5px;
  line-height: 1.6;
  color: var(--dc-text);
  font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
  white-space: pre-wrap;
  word-break: break-word;
  tab-size: 2;
}
.resp-img { display: block; max-width: 100%; max-height: 100%; margin: 12px auto; border-radius: 6px; background: repeating-conic-gradient(var(--dc-bg-soft) 0% 25%, var(--dc-bg-input) 0% 50%) 50% / 16px 16px; }
.resp-iframe { width: 100%; height: 100%; min-height: 240px; border: none; background: #fff; }
.resp-error { display: flex; align-items: flex-start; gap: 10px; padding: 12px; }
.resp-error-ic { font-size: 18px; color: var(--dc-danger); margin-top: 2px; flex-shrink: 0; }
.resp-error-body { min-width: 0; }
.resp-error-title { font-size: 13px; font-weight: 600; color: var(--dc-danger); margin-bottom: 4px; }
.resp-error-text { font-size: 12.5px; color: var(--dc-text); line-height: 1.55; word-break: break-all; }
</style>
