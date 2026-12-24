<template>
  <div class="tool-panel">
    <div class="tool-toolbar">
      <div class="tool-controls">
        <el-checkbox v-model="concatArrays" size="small">{{ tt('tools.merge.concatArrays') }}</el-checkbox>
        <span class="tool-hint">{{ tt('tools.merge.hint') }}</span>
      </div>
      <div class="tool-actions">
        <button type="button" class="tool-btn" @click="loadSample">
          <el-icon><MagicStick /></el-icon><span>{{ tt('tools.sample') }}</span>
        </button>
        <button type="button" class="tool-btn" @click="clearAll">
          <el-icon><Delete /></el-icon><span>{{ tt('tools.clear') }}</span>
        </button>
      </div>
    </div>

    <div class="tool-split merge-inputs">
      <section class="tool-pane">
        <div class="tool-pane-head">
          <span class="tool-pane-title">{{ tt('tools.merge.jsonA') }}</span>
          <span class="tool-pane-meta">{{ tt('tools.charCount', { n: textA.length }) }}</span>
        </div>
        <textarea v-model="textA" class="tool-textarea" spellcheck="false" :placeholder="tt('tools.inputPlaceholder')"></textarea>
      </section>
      <section class="tool-pane">
        <div class="tool-pane-head">
          <span class="tool-pane-title">{{ tt('tools.merge.jsonB') }}</span>
          <span class="tool-pane-meta">{{ tt('tools.charCount', { n: textB.length }) }}</span>
        </div>
        <textarea v-model="textB" class="tool-textarea" spellcheck="false" :placeholder="tt('tools.inputPlaceholder')"></textarea>
      </section>
    </div>

    <section class="tool-shell merge-output">
      <div class="tool-pane-head">
        <span class="tool-pane-title">{{ tt('tools.merge.result') }}</span>
        <span class="tool-pane-meta">{{ output ? tt('tools.charCount', { n: output.length }) : '' }}</span>
        <span class="tool-flex-spacer"></span>
        <span v-if="error" class="tool-badge is-err">{{ tt('tools.statusError') }}</span>
        <span v-else-if="output" class="tool-badge is-ok">{{ tt('tools.statusReady') }}</span>
        <button v-if="output" type="button" class="tool-mini" @click="copyOut">
          <el-icon><CopyDocument /></el-icon><span>{{ tt('tools.copy') }}</span>
        </button>
      </div>
      <div class="tool-out-wrap">
        <textarea v-model="output" readonly class="tool-textarea output" spellcheck="false" :placeholder="tt('tools.outputPlaceholder')"></textarea>
        <div v-if="error" class="tool-err-banner">
          <el-icon><WarningFilled /></el-icon><span>{{ error }}</span>
        </div>
      </div>
    </section>
  </div>
</template>

<script setup>
import { onBeforeUnmount, ref, watch } from 'vue'
import { MagicStick, Delete, CopyDocument, WarningFilled } from '@element-plus/icons-vue'
import { tt } from './toolsText'
import { copyText, errText } from './toolsUi'
import { parseJsonStrict, deepMergeJson } from './toolJson.js'

const SAMPLE_A = `{
  "name": "DBMind",
  "version": "2.5.0",
  "features": ["SQL"],
  "config": { "theme": "dark", "lang": "zh" }
}`
const SAMPLE_B = `{
  "version": "2.6.0",
  "features": ["API Test"],
  "config": { "lang": "en" }
}`

const textA = ref('')
const textB = ref('')
const concatArrays = ref(false)
const output = ref('')
const error = ref('')

let timer = 0
let seq = 0
const run = () => {
  const mySeq = ++seq
  if (!textA.value.trim() && !textB.value.trim()) {
    output.value = ''
    error.value = ''
    return
  }
  try {
    const a = parseJsonStrict(textA.value || '{}')
    const b = parseJsonStrict(textB.value || '{}')
    const merged = deepMergeJson(a, b, { concatArrays: concatArrays.value })
    if (mySeq !== seq) return
    output.value = JSON.stringify(merged, null, 2)
    error.value = ''
  } catch (e) {
    if (mySeq !== seq) return
    output.value = ''
    error.value = errText(e)
  }
}
const schedule = () => { clearTimeout(timer); timer = setTimeout(run, 150) }
watch([textA, textB, concatArrays], schedule)
const loadSample = () => {
  textA.value = SAMPLE_A
  textB.value = SAMPLE_B
  setTimeout(run, 0)
}
const clearAll = () => {
  clearTimeout(timer)
  seq++
  textA.value = ''
  textB.value = ''
  output.value = ''
  error.value = ''
}
const copyOut = () => { if (output.value) copyText(output.value) }
onBeforeUnmount(() => { clearTimeout(timer); seq++ })
</script>

<style scoped>
.merge-inputs { flex: 0 0 38%; min-height: 150px; }
.merge-output { flex: 1; min-height: 140px; }
</style>
