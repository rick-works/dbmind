<template>
  <div class="tool-panel">
    <div class="tool-toolbar">
      <div class="tool-tabs">
        <button type="button" class="tool-tab" :class="{ active: tab === 'decode' }" @click="tab = 'decode'">
          <el-icon><Key /></el-icon><span>{{ tt('tools.jwt.decodeTab') }}</span>
        </button>
        <button type="button" class="tool-tab" :class="{ active: tab === 'encode' }" @click="tab = 'encode'">
          <el-icon><EditPen /></el-icon><span>{{ tt('tools.jwt.encodeTab') }}</span>
        </button>
      </div>
      <span class="tool-hint" style="flex: 1; min-width: 0">{{ tab === 'decode' ? tt('tools.jwt.decodeNote') : tt('tools.jwt.encodeNote') }}</span>
      <div v-if="tab === 'decode'" class="tool-actions">
        <button type="button" class="tool-btn" @click="loadSample">
          <el-icon><MagicStick /></el-icon><span>{{ tt('tools.sample') }}</span>
        </button>
        <button type="button" class="tool-btn" @click="clearDecode">
          <el-icon><Delete /></el-icon><span>{{ tt('tools.clear') }}</span>
        </button>
      </div>
    </div>

    <div v-if="tab === 'decode'" class="tool-split">
      <section class="tool-pane">
        <div class="tool-pane-head">
          <span class="tool-pane-title">{{ tt('tools.jwt.token') }}</span>
          <span class="tool-flex-spacer"></span>
          <button v-if="token" type="button" class="tool-mini" @click="copyText(token.trim())">
            <el-icon><CopyDocument /></el-icon><span>{{ tt('tools.copy') }}</span>
          </button>
        </div>
        <textarea
          v-model="token"
          class="tool-textarea"
          spellcheck="false"
          :placeholder="tt('tools.jwt.tokenPlaceholder')"
        ></textarea>
      </section>

      <section class="tool-pane">
        <div class="tool-pane-head">
          <span class="tool-pane-title">{{ tt('tools.parseResult') }}</span>
          <span class="tool-flex-spacer"></span>
          <span v-if="decoded" class="tool-badge" :class="expBadge.cls">{{ expBadge.text }}</span>
        </div>
        <div v-if="decoded" class="jwt-result">
          <div class="jwt-block">
            <div class="jwt-block-head">
              <span>{{ tt('tools.jwt.header') }}</span>
              <button type="button" class="tool-mini" @click="copyText(decoded.headerText)">
                <el-icon><CopyDocument /></el-icon><span>{{ tt('tools.copy') }}</span>
              </button>
            </div>
            <pre class="tool-code">{{ decoded.headerText }}</pre>
          </div>
          <div class="jwt-block">
            <div class="jwt-block-head">
              <span>{{ tt('tools.jwt.payload') }}</span>
              <button type="button" class="tool-mini" @click="copyText(decoded.payloadText)">
                <el-icon><CopyDocument /></el-icon><span>{{ tt('tools.copy') }}</span>
              </button>
            </div>
            <pre class="tool-code">{{ decoded.payloadText }}</pre>
          </div>
          <div class="jwt-block">
            <div class="jwt-block-head">
              <span>{{ tt('tools.jwt.signature') }}</span>
              <button v-if="decoded.signature" type="button" class="tool-mini" @click="copyText(decoded.signature)">
                <el-icon><CopyDocument /></el-icon><span>{{ tt('tools.copy') }}</span>
              </button>
            </div>
            <pre class="tool-code jwt-sig">{{ decoded.signature || '—' }}</pre>
          </div>
        </div>
        <div v-else-if="token.trim() && error" class="jwt-error">
          <div class="tool-err-banner">
            <el-icon><WarningFilled /></el-icon><span>{{ error }}</span>
          </div>
        </div>
        <div v-else class="tool-empty">
          <el-icon><Key /></el-icon>
          <span>{{ tt('tools.jwt.decodeNote') }}</span>
        </div>
      </section>
    </div>

    <div v-else class="tool-split">
      <section class="tool-pane">
        <div class="tool-pane-head">
          <span class="tool-pane-title">{{ tt('tools.jwt.header') }} / {{ tt('tools.jwt.payload') }}</span>
          <span class="tool-flex-spacer"></span>
          <button type="button" class="tool-mini" @click="resetEncode">
            <el-icon><Refresh /></el-icon><span>{{ tt('tools.sample') }}</span>
          </button>
        </div>
        <div class="jwt-form-body">
          <label class="tool-field jwt-field">
            <span class="tool-field-label">{{ tt('tools.jwt.headerLabel') }}</span>
            <textarea v-model="encHeader" class="tool-textarea jwt-json" spellcheck="false"></textarea>
          </label>
          <label class="tool-field jwt-field">
            <span class="tool-field-label">{{ tt('tools.jwt.payloadLabel') }}</span>
            <textarea v-model="encPayload" class="tool-textarea jwt-json" spellcheck="false"></textarea>
          </label>
        </div>
      </section>

      <section class="tool-pane">
        <div class="tool-pane-head">
          <span class="tool-pane-title">{{ tt('tools.jwt.alg') }} / {{ tt('tools.jwt.secret') }}</span>
        </div>
        <div class="jwt-form-body">
          <div class="tool-grid cols-2">
            <label class="tool-field">
              <span class="tool-field-label">{{ tt('tools.jwt.alg') }}</span>
              <el-select v-model="encAlg" size="small">
                <el-option label="HS256" value="HS256" />
                <el-option label="HS384" value="HS384" />
                <el-option label="HS512" value="HS512" />
              </el-select>
            </label>
            <label class="tool-field">
              <span class="tool-field-label">{{ tt('tools.jwt.secret') }}</span>
              <el-input
                v-model="encSecret"
                size="small"
                type="password"
                show-password
                spellcheck="false"
                :placeholder="tt('tools.jwt.secretPlaceholder')"
              />
            </label>
          </div>
          <div class="tool-row">
            <button type="button" class="tool-btn primary" :disabled="encoding" @click="runEncode">
              <el-icon><Key /></el-icon><span>{{ tt('tools.jwt.sign') }}</span>
            </button>
          </div>
          <div v-if="encodeError" class="tool-err-banner" style="margin: 0">
            <el-icon><WarningFilled /></el-icon><span>{{ encodeError }}</span>
          </div>
          <div v-if="encoded" class="jwt-block jwt-encoded">
            <div class="jwt-block-head">
              <span>{{ tt('tools.jwt.encoded') }}</span>
              <button type="button" class="tool-mini" @click="copyText(encoded)">
                <el-icon><CopyDocument /></el-icon><span>{{ tt('tools.copy') }}</span>
              </button>
            </div>
            <textarea v-model="encoded" readonly class="tool-textarea jwt-token-out" spellcheck="false"></textarea>
          </div>
        </div>
      </section>
    </div>
  </div>
</template>

<script setup>
import { computed, onBeforeUnmount, ref, watch } from 'vue'
import { Key, EditPen, MagicStick, Delete, CopyDocument, WarningFilled, Refresh } from '@element-plus/icons-vue'
import { tt } from './toolsText'
import { copyText, errText } from './toolsUi'
import { jwtDecode, jwtEncode, base64UrlEncode } from './toolUtils.js'

const tab = ref('decode')

// ---------- 解析 ----------
const token = ref('')
const decoded = ref(null)
const error = ref('')
let timer = 0

const decodeNow = () => {
  const raw = token.value.trim()
  if (!raw) {
    decoded.value = null
    error.value = ''
    return
  }
  try {
    decoded.value = jwtDecode(raw)
    error.value = ''
  } catch (e) {
    decoded.value = null
    error.value = errText(e)
  }
}
watch(token, () => {
  clearTimeout(timer)
  timer = setTimeout(decodeNow, 140)
})
const loadSample = () => {
  const h = base64UrlEncode({ alg: 'HS256', typ: 'JWT' })
  const p = base64UrlEncode({ sub: '1234567890', name: '张三', iat: 1700000000, exp: 4102444800 })
  token.value = `${h}.${p}.dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk`
}
const clearDecode = () => {
  clearTimeout(timer)
  token.value = ''
  decoded.value = null
  error.value = ''
}

const expBadge = computed(() => {
  const state = decoded.value?.expState
  if (state === 'expired') return { cls: 'is-err', text: tt('tools.jwt.expired') }
  if (state === 'valid') return { cls: 'is-ok', text: tt('tools.jwt.valid') }
  return { cls: 'is-warn', text: tt('tools.jwt.noExp') }
})

// ---------- 生成 ----------
const defaultHeader = () => '{\n  "alg": "HS256",\n  "typ": "JWT"\n}'
const defaultPayload = () => `{\n  "sub": "1234567890",\n  "name": "张三"\n}`
const encHeader = ref(defaultHeader())
const encPayload = ref(defaultPayload())
const encAlg = ref('HS256')
const encSecret = ref('')
const encoded = ref('')
const encodeError = ref('')
const encoding = ref(false)

const resetEncode = () => {
  encHeader.value = defaultHeader()
  encPayload.value = defaultPayload()
  encAlg.value = 'HS256'
  encSecret.value = ''
  encoded.value = ''
  encodeError.value = ''
}

const runEncode = async () => {
  encodeError.value = ''
  encoding.value = true
  try {
    let header
    let payload
    try { header = JSON.parse(encHeader.value || '{}') } catch (e) { throw new Error(`Header JSON 解析失败：${errText(e)}`) }
    try { payload = JSON.parse(encPayload.value || '{}') } catch (e) { throw new Error(`Payload JSON 解析失败：${errText(e)}`) }
    if (!header || typeof header !== 'object' || Array.isArray(header)) throw new Error('Header 必须是 JSON 对象')
    if (!payload || typeof payload !== 'object' || Array.isArray(payload)) throw new Error('Payload 必须是 JSON 对象')
    if (payload.iat === undefined) payload = { ...payload, iat: Math.floor(Date.now() / 1000) }
    if (!encSecret.value) throw new Error(tt('tools.jwt.secretPlaceholder'))
    const out = await jwtEncode(header, payload, encSecret.value, encAlg.value)
    encoded.value = out
  } catch (e) {
    encoded.value = ''
    encodeError.value = errText(e)
  } finally {
    encoding.value = false
  }
}

onBeforeUnmount(() => { clearTimeout(timer) })
</script>

<style scoped>
.jwt-result {
  flex: 1; min-height: 0; overflow: auto; padding: 10px 12px;
  display: flex; flex-direction: column; gap: 12px;
}
.jwt-block { display: flex; flex-direction: column; gap: 6px; min-width: 0; }
.jwt-block-head {
  display: flex; align-items: center; justify-content: space-between; gap: 8px;
  font-size: 12.5px; font-weight: 600; color: var(--dc-text);
}
.jwt-result .tool-code { max-height: none; overflow: visible; }
.jwt-sig { white-space: pre-wrap; word-break: break-all; }
.jwt-error { padding: 10px 2px; }
.jwt-error .tool-err-banner { margin: 0; }
.jwt-form-body {
  flex: 1; min-height: 0; overflow: auto; padding: 12px;
  display: flex; flex-direction: column; gap: 12px;
}
.jwt-field { flex: 1; min-height: 110px; }
.jwt-json {
  flex: 1; min-height: 90px; width: 100%; box-sizing: border-box;
  border: 1px solid var(--dc-border); border-radius: 7px; background: var(--dc-bg-input);
}
.jwt-token-out {
  min-height: 130px; width: 100%; box-sizing: border-box;
  border: 1px solid var(--dc-border); border-radius: 7px; background: var(--dc-bg-input);
}
.jwt-encoded { flex: 1; min-height: 0; }
.jwt-encoded .jwt-token-out { flex: 1; }
</style>
