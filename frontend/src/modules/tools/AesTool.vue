<template>
  <div class="tool-panel">
    <div class="tool-toolbar">
      <div class="tool-tabs">
        <button type="button" class="tool-tab" :class="{ active: tab === 'encrypt' }" @click="switchTab('encrypt')">
          <el-icon><Lock /></el-icon><span>{{ tt('tools.aes.encrypt') }}</span>
        </button>
        <button type="button" class="tool-tab" :class="{ active: tab === 'decrypt' }" @click="switchTab('decrypt')">
          <el-icon><Key /></el-icon><span>{{ tt('tools.aes.decrypt') }}</span>
        </button>
      </div>
      <div class="tool-controls">
        <label class="tool-ctl">
          <span class="tool-ctl-label">{{ tt('tools.aes.password') }}</span>
          <el-input
            v-model="password"
            size="small"
            type="password"
            show-password
            spellcheck="false"
            style="width: 210px"
            :placeholder="tt('tools.aes.passwordPlaceholder')"
          />
        </label>
      </div>
      <div class="tool-actions">
        <button type="button" class="tool-btn" @click="clearAll">
          <el-icon><Delete /></el-icon><span>{{ tt('tools.clear') }}</span>
        </button>
        <button type="button" class="tool-btn primary" :disabled="busy" @click="run">
          <el-icon><Lock /></el-icon><span>{{ tab === 'encrypt' ? tt('tools.aes.runEncrypt') : tt('tools.aes.runDecrypt') }}</span>
        </button>
      </div>
    </div>

    <div class="tool-split">
      <section class="tool-pane">
        <div class="tool-pane-head">
          <span class="tool-pane-title">{{ tab === 'encrypt' ? tt('tools.aes.plainLabel') : tt('tools.aes.cipherLabel') }}</span>
          <span class="tool-pane-meta">{{ tt('tools.charCount', { n: text.length }) }}</span>
        </div>
        <textarea
          v-model="text"
          class="tool-textarea"
          spellcheck="false"
          :placeholder="tab === 'encrypt' ? tt('tools.inputPlaceholder') : 'DBMIND-AES1.…'"
          @keydown.ctrl.enter.prevent="run"
        ></textarea>
      </section>

      <section class="tool-pane">
        <div class="tool-pane-head">
          <span class="tool-pane-title">{{ tab === 'encrypt' ? tt('tools.encodeResult') : tt('tools.decodeResult') }}</span>
          <span class="tool-pane-meta">{{ output ? tt('tools.charCount', { n: output.length }) : '' }}</span>
          <span class="tool-flex-spacer"></span>
          <span v-if="error" class="tool-badge is-err">{{ tt('tools.statusError') }}</span>
          <span v-else-if="output" class="tool-badge is-ok">{{ tt('tools.statusReady') }}</span>
          <button v-if="output" type="button" class="tool-mini" @click="copyText(output)">
            <el-icon><CopyDocument /></el-icon><span>{{ tt('tools.copy') }}</span>
          </button>
        </div>
        <div class="tool-out-wrap">
          <textarea
            v-model="output"
            readonly
            class="tool-textarea output"
            spellcheck="false"
            :placeholder="tt('tools.outputPlaceholder')"
          ></textarea>
          <div v-if="error" class="tool-err-banner">
            <el-icon><WarningFilled /></el-icon><span>{{ error }}</span>
          </div>
        </div>
      </section>
    </div>

    <div class="tool-note">{{ tt('tools.aes.note') }}</div>
  </div>
</template>

<script setup>
import { onBeforeUnmount, ref } from 'vue'
import { Lock, Key, Delete, CopyDocument, WarningFilled } from '@element-plus/icons-vue'
import { tt } from './toolsText'
import { copyText, errText } from './toolsUi'
import { aesEncrypt, aesDecrypt } from './toolUtils.js'

const tab = ref('encrypt')
const password = ref('')
const text = ref('')
const output = ref('')
const error = ref('')
const busy = ref(false)
let seq = 0

const switchTab = (next) => {
  if (tab.value === next) return
  seq++
  tab.value = next
  text.value = ''
  output.value = ''
  error.value = ''
  busy.value = false
}

const run = async () => {
  if (busy.value) return
  error.value = ''
  if (!password.value) {
    output.value = ''
    error.value = tt('tools.aes.needPassword')
    return
  }
  if (!text.value.trim()) {
    output.value = ''
    return
  }
  const mySeq = ++seq
  busy.value = true
  try {
    const res = tab.value === 'encrypt'
      ? await aesEncrypt(text.value, password.value)
      : await aesDecrypt(text.value, password.value)
    if (mySeq !== seq) return
    output.value = res
  } catch (e) {
    if (mySeq !== seq) return
    output.value = ''
    error.value = errText(e)
  } finally {
    if (mySeq === seq) busy.value = false
  }
}

const clearAll = () => {
  seq++
  text.value = ''
  output.value = ''
  error.value = ''
  busy.value = false
}

onBeforeUnmount(() => { seq++ })
</script>

<style scoped>
.tool-note { padding: 0 3px 2px; flex-shrink: 0; }
</style>
