<template>
  <div class="tool-panel">
    <div class="tool-toolbar">
      <div class="tool-controls">
        <span v-if="error" class="tool-badge is-err">{{ tt('tools.statusError') }}</span>
        <template v-else-if="hasResult">
          <span class="tool-badge is-ok">{{ tt('tools.diff.added') }} {{ stats.add }}</span>
          <span class="tool-badge is-err">{{ tt('tools.diff.removed') }} {{ stats.del }}</span>
        </template>
        <span v-else class="tool-hint">{{ tt('tools.diff.empty') }}</span>
      </div>
      <div class="tool-actions">
        <button type="button" class="tool-btn" @click="loadSample">
          <el-icon><MagicStick /></el-icon><span>{{ tt('tools.sample') }}</span>
        </button>
        <button type="button" class="tool-btn" :disabled="!left && !right" @click="swapSides">
          <el-icon><Switch /></el-icon><span>{{ tt('tools.swap') }}</span>
        </button>
        <button type="button" class="tool-btn" @click="clearAll">
          <el-icon><Delete /></el-icon><span>{{ tt('tools.clear') }}</span>
        </button>
      </div>
    </div>

    <div class="tool-split diff-inputs">
      <section class="tool-pane">
        <div class="tool-pane-head">
          <span class="tool-pane-title">{{ tt('tools.diff.left') }}</span>
          <span class="tool-pane-meta">{{ tt('tools.charCount', { n: left.length }) }}</span>
        </div>
        <textarea v-model="left" class="tool-textarea" spellcheck="false" :placeholder="tt('tools.diff.left')"></textarea>
      </section>
      <section class="tool-pane">
        <div class="tool-pane-head">
          <span class="tool-pane-title">{{ tt('tools.diff.right') }}</span>
          <span class="tool-pane-meta">{{ tt('tools.charCount', { n: right.length }) }}</span>
        </div>
        <textarea v-model="right" class="tool-textarea" spellcheck="false" :placeholder="tt('tools.diff.right')"></textarea>
      </section>
    </div>

    <section class="tool-shell diff-output">
      <div class="tool-pane-head">
        <span class="tool-pane-title">{{ tt('tools.diff.changed') }}</span>
        <span v-if="hasResult" class="tool-pane-meta">{{ tt('tools.diff.stats', stats) }}</span>
        <span class="tool-flex-spacer"></span>
        <span v-if="hasResult && stats.add === 0 && stats.del === 0" class="tool-badge is-ok">{{ tt('tools.diff.same') }}</span>
      </div>
      <div v-if="error" class="diff-error">
        <div class="tool-err-banner">
          <el-icon><WarningFilled /></el-icon><span>{{ error }}</span>
        </div>
      </div>
      <div v-else-if="!hasResult" class="tool-empty">
        <el-icon><Switch /></el-icon>
        <span>{{ tt('tools.diff.empty') }}</span>
      </div>
      <div v-else class="diff-body">
        <div
          v-for="(r, i) in rows"
          :key="i"
          class="diff-row"
          :class="r.type"
        >
          <span class="ln">{{ r.a ?? '' }}</span>
          <span class="ln">{{ r.b ?? '' }}</span>
          <span class="sign">{{ r.type === 'add' ? '+' : r.type === 'del' ? '-' : '' }}</span>
          <span class="tx">{{ r.text }}</span>
        </div>
      </div>
    </section>
  </div>
</template>

<script setup>
import { computed, onBeforeUnmount, ref, watch } from 'vue'
import { MagicStick, Delete, Switch, WarningFilled } from '@element-plus/icons-vue'
import { tt } from './toolsText'
import { errText } from './toolsUi'
import { diffLines } from './toolUtils.js'

const SAMPLE_LEFT = `{
  "name": "DBMind",
  "version": "2.5.0",
  "features": ["SQL", "API Test"],
  "author": "Rick"
}`
const SAMPLE_RIGHT = `{
  "name": "DBMind",
  "version": "2.6.0",
  "features": ["SQL", "API Test", "Tools"],
  "license": "Apache-2.0"
}`

const left = ref('')
const right = ref('')
const rows = ref([])
const error = ref('')
const hasResult = ref(false)
let timer = 0

const stats = computed(() => {
  let add = 0
  let del = 0
  let same = 0
  for (const r of rows.value) {
    if (r.type === 'add') add++
    else if (r.type === 'del') del++
    else same++
  }
  return { add, del, same }
})

const compute = () => {
  if (!left.value && !right.value) {
    rows.value = []
    error.value = ''
    hasResult.value = false
    return
  }
  try {
    let res
    if (!left.value) {
      res = right.value.replace(/\r\n/g, '\n').split('\n').map((text, i) => ({ type: 'add', a: null, b: i + 1, text }))
    } else if (!right.value) {
      res = left.value.replace(/\r\n/g, '\n').split('\n').map((text, i) => ({ type: 'del', a: i + 1, b: null, text }))
    } else {
      res = diffLines(left.value, right.value)
    }
    rows.value = res
    error.value = ''
    hasResult.value = true
  } catch (e) {
    rows.value = []
    error.value = errText(e)
    hasResult.value = false
  }
}

watch([left, right], () => {
  clearTimeout(timer)
  timer = setTimeout(compute, 180)
})

const loadSample = () => {
  left.value = SAMPLE_LEFT
  right.value = SAMPLE_RIGHT
  clearTimeout(timer)
  setTimeout(compute, 0)
}
const swapSides = () => {
  const tmp = left.value
  left.value = right.value
  right.value = tmp
}
const clearAll = () => {
  clearTimeout(timer)
  left.value = ''
  right.value = ''
  rows.value = []
  error.value = ''
  hasResult.value = false
}
onBeforeUnmount(() => clearTimeout(timer))
</script>

<style scoped>
.diff-inputs { flex: 0 0 36%; min-height: 130px; }
.diff-output { flex: 1; min-height: 150px; }
.diff-body { flex: 1; min-height: 0; overflow: auto; font-family: var(--dc-mono-font); font-size: 12.5px; }
.diff-row { display: grid; grid-template-columns: 44px 44px 18px minmax(0, 1fr); line-height: 1.62; }
.diff-row .ln {
  text-align: right; padding-right: 8px; color: var(--dc-text-weak);
  background: var(--dc-bg-soft); border-right: 1px solid var(--dc-border-soft);
  user-select: none; font-variant-numeric: tabular-nums;
}
.diff-row .sign { text-align: center; font-weight: 700; user-select: none; color: var(--dc-text-weak); }
.diff-row .tx { padding: 0 10px; white-space: pre-wrap; word-break: break-word; color: var(--dc-text); }
.diff-row.add { background: var(--dc-success-wash); }
.diff-row.add .ln { background: var(--dc-success-wash); }
.diff-row.add .sign { color: var(--dc-success); }
.diff-row.del { background: var(--dc-danger-wash); }
.diff-row.del .ln { background: var(--dc-danger-wash); }
.diff-row.del .sign { color: var(--dc-danger); }
.diff-error { padding: 10px 2px; }
.diff-error .tool-err-banner { margin: 0; }
</style>
