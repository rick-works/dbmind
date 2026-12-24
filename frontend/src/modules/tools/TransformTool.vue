<template>
  <div class="tool-panel">
    <div class="tool-toolbar">
      <div class="tool-controls">
        <template v-for="c in controls" :key="c.key">
          <el-checkbox
            v-if="c.type === 'checkbox'"
            v-model="opts[c.key]"
            size="small"
            class="tool-ctl-check"
          >{{ tt(c.labelKey) }}</el-checkbox>
          <label v-else class="tool-ctl">
            <span class="tool-ctl-label">{{ tt(c.labelKey) }}</span>
            <el-select
              v-if="c.type === 'select'"
              v-model="opts[c.key]"
              size="small"
              class="tool-select"
              :style="{ width: (c.width || selectWidth(c)) + 'px' }"
            >
              <el-option
                v-for="o in c.options"
                :key="String(o.value)"
                :label="ctlLabel(o)"
                :value="o.value"
              />
            </el-select>
            <el-input
              v-else-if="c.type === 'text'"
              v-model="opts[c.key]"
              size="small"
              class="tool-ctl-text"
              :style="{ width: (c.width || 110) + 'px' }"
              spellcheck="false"
            />
          </label>
        </template>
      </div>
      <div class="tool-actions">
        <button type="button" class="tool-btn" @click="loadSample">
          <el-icon><MagicStick /></el-icon><span>{{ tt('tools.sample') }}</span>
        </button>
        <button type="button" class="tool-btn" @click="clearAll">
          <el-icon><Delete /></el-icon><span>{{ tt('tools.clear') }}</span>
        </button>
        <button type="button" class="tool-btn primary" @click="runNow">
          <el-icon><Refresh /></el-icon><span>{{ tt('tools.run') }}</span>
        </button>
      </div>
    </div>

    <div class="tool-split">
      <section class="tool-pane">
        <div class="tool-pane-head">
          <span class="tool-pane-title">{{ tt('tools.input') }}</span>
          <span class="tool-pane-meta">{{ tt('tools.charCount', { n: input.length }) }}</span>
        </div>
        <textarea
          v-model="input"
          class="tool-textarea"
          spellcheck="false"
          :placeholder="tt('tools.inputPlaceholder')"
          @keydown.ctrl.enter.prevent="runNow"
        ></textarea>
      </section>

      <section class="tool-pane">
        <div class="tool-pane-head">
          <span class="tool-pane-title">{{ tt('tools.output') }}</span>
          <span class="tool-pane-meta">{{ output ? tt('tools.charCount', { n: output.length }) : '' }}</span>
          <span class="tool-flex-spacer"></span>
          <span v-if="error" class="tool-badge is-err">{{ tt('tools.statusError') }}</span>
          <span v-else-if="output" class="tool-badge is-ok">{{ tt('tools.statusReady') }}</span>
          <button v-if="output" type="button" class="tool-mini" @click="copyOut">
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
  </div>
</template>

<script setup>
import { computed, onBeforeUnmount, reactive, ref, watch } from 'vue'
import { MagicStick, Delete, Refresh, CopyDocument, WarningFilled } from '@element-plus/icons-vue'
import { tt } from './toolsText'
import { copyText, errText } from './toolsUi'

const props = defineProps({
  config: { type: Object, required: true }
})

const controls = computed(() => props.config?.controls || [])
const input = ref('')
const output = ref('')
const error = ref('')
const opts = reactive({})

const initOpts = () => {
  for (const k of Object.keys(opts)) delete opts[k]
  for (const c of controls.value) opts[c.key] = c.default
}
initOpts()

const ctlLabel = (o) => (o.labelKey ? tt(o.labelKey) : o.label)
const selectWidth = (c) => {
  if (!c?.options) return 110
  const maxLabel = Math.max(...c.options.map((o) => String(ctlLabel(o)).length))
  return Math.min(170, Math.max(88, maxLabel * 8 + 34))
}

let timer = 0
let seq = 0
const run = async () => {
  const mySeq = ++seq
  if (!String(input.value || '').trim()) {
    output.value = ''
    error.value = ''
    return
  }
  try {
    const res = await props.config.transform(input.value, { ...opts })
    if (mySeq !== seq) return
    output.value = res == null ? '' : String(res)
    error.value = ''
  } catch (e) {
    if (mySeq !== seq) return
    output.value = ''
    error.value = errText(e)
  }
}
const schedule = () => {
  clearTimeout(timer)
  timer = setTimeout(run, 120)
}
const runNow = () => {
  clearTimeout(timer)
  run()
}
const loadSample = () => {
  const s = props.config?.sample
  input.value = typeof s === 'function' ? String(s({ ...opts }) ?? '') : String(s ?? '')
  runNow()
}
const clearAll = () => {
  clearTimeout(timer)
  seq++
  input.value = ''
  output.value = ''
  error.value = ''
}
const copyOut = () => { if (output.value) copyText(output.value) }

watch(input, schedule)
watch(opts, schedule, { deep: true })
onBeforeUnmount(() => { clearTimeout(timer); seq++ })
</script>
