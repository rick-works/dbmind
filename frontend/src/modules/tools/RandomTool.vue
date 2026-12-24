<template>
  <div class="tool-panel">
    <div class="tool-toolbar">
      <div class="tool-tabs">
        <button type="button" class="tool-tab" :class="{ active: tab === 'uuid' }" @click="tab = 'uuid'">UUID v4</button>
        <button type="button" class="tool-tab" :class="{ active: tab === 'password' }" @click="tab = 'password'">{{ tt('tools.rand.password') }}</button>
        <button type="button" class="tool-tab" :class="{ active: tab === 'string' }" @click="tab = 'string'">{{ tt('tools.rand.string') }}</button>
        <button type="button" class="tool-tab" :class="{ active: tab === 'integer' }" @click="tab = 'integer'">{{ tt('tools.rand.integer') }}</button>
      </div>
      <div class="tool-controls">
        <template v-if="tab === 'uuid'">
          <label class="tool-ctl">
            <span class="tool-ctl-label">{{ tt('tools.rand.count') }}</span>
            <el-input-number v-model="opts.uuidCount" size="small" class="tool-input-num" :min="1" :max="50" :step="1" step-strictly />
          </label>
        </template>

        <template v-else-if="tab === 'password'">
          <label class="tool-ctl">
            <span class="tool-ctl-label">{{ tt('tools.rand.length') }}</span>
            <el-input-number v-model="opts.pwdLength" size="small" class="tool-input-num" :min="4" :max="128" :step="1" step-strictly />
          </label>
          <label class="tool-ctl">
            <span class="tool-ctl-label">{{ tt('tools.rand.count') }}</span>
            <el-input-number v-model="opts.pwdCount" size="small" class="tool-input-num" :min="1" :max="50" :step="1" step-strictly />
          </label>
          <el-checkbox v-model="opts.pwdUpper" size="small">{{ tt('tools.rand.upper') }}</el-checkbox>
          <el-checkbox v-model="opts.pwdLower" size="small">{{ tt('tools.rand.lower') }}</el-checkbox>
          <el-checkbox v-model="opts.pwdDigits" size="small">{{ tt('tools.rand.digits') }}</el-checkbox>
          <el-checkbox v-model="opts.pwdSymbols" size="small">{{ tt('tools.rand.symbols') }}</el-checkbox>
        </template>

        <template v-else-if="tab === 'string'">
          <label class="tool-ctl">
            <span class="tool-ctl-label">{{ tt('tools.rand.length') }}</span>
            <el-input-number v-model="opts.strLength" size="small" class="tool-input-num" :min="1" :max="256" :step="1" step-strictly />
          </label>
          <label class="tool-ctl">
            <span class="tool-ctl-label">{{ tt('tools.rand.count') }}</span>
            <el-input-number v-model="opts.strCount" size="small" class="tool-input-num" :min="1" :max="50" :step="1" step-strictly />
          </label>
          <label class="tool-ctl">
            <span class="tool-ctl-label">{{ tt('tools.rand.charset') }}</span>
            <el-input v-model="opts.strPool" size="small" class="rand-pool" spellcheck="false" />
          </label>
        </template>

        <template v-else>
          <label class="tool-ctl">
            <span class="tool-ctl-label">{{ tt('tools.rand.min') }}</span>
            <el-input-number v-model="opts.intMin" size="small" class="tool-input-num" :step="1" />
          </label>
          <label class="tool-ctl">
            <span class="tool-ctl-label">{{ tt('tools.rand.max') }}</span>
            <el-input-number v-model="opts.intMax" size="small" class="tool-input-num" :step="1" />
          </label>
          <label class="tool-ctl">
            <span class="tool-ctl-label">{{ tt('tools.rand.count') }}</span>
            <el-input-number v-model="opts.intCount" size="small" class="tool-input-num" :min="1" :max="100" :step="1" step-strictly />
          </label>
          <el-checkbox v-model="opts.intUnique" size="small">{{ tt('tools.rand.unique') }}</el-checkbox>
          <span class="tool-hint">{{ tt('tools.rand.rangeHint') }}</span>
        </template>
      </div>
      <div class="tool-actions">
        <button type="button" class="tool-btn" :disabled="!output" @click="copyOut">
          <el-icon><CopyDocument /></el-icon><span>{{ tt('tools.copy') }}</span>
        </button>
        <button type="button" class="tool-btn primary" @click="generate">
          <el-icon><Refresh /></el-icon><span>{{ tt('tools.rand.generate') }}</span>
        </button>
      </div>
    </div>

    <section class="tool-shell">
      <div class="tool-pane-head">
        <span class="tool-pane-title">{{ tt('tools.result') }}</span>
        <span class="tool-pane-meta">{{ output ? tt('tools.charCount', { n: output.length }) : '' }}</span>
        <span class="tool-flex-spacer"></span>
        <span v-if="error" class="tool-badge is-err">{{ tt('tools.statusError') }}</span>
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
</template>

<script setup>
import { reactive, ref, watch } from 'vue'
import { Refresh, CopyDocument, WarningFilled } from '@element-plus/icons-vue'
import { tt } from './toolsText'
import { copyText, errText } from './toolsUi'
import { uuidV4, randomPassword, randomString, randomInt } from './toolUtils.js'

const tab = ref('uuid')
const opts = reactive({
  uuidCount: 5,
  pwdLength: 16,
  pwdCount: 5,
  pwdUpper: true,
  pwdLower: true,
  pwdDigits: true,
  pwdSymbols: false,
  strLength: 16,
  strCount: 5,
  strPool: 'abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789',
  intMin: 1,
  intMax: 100,
  intCount: 10,
  intUnique: false
})
const output = ref('')
const error = ref('')
let timer = 0

const generate = () => {
  clearTimeout(timer)
  try {
    let lines = []
    if (tab.value === 'uuid') {
      const n = Math.max(1, Math.min(50, Math.floor(Number(opts.uuidCount) || 5)))
      for (let i = 0; i < n; i++) lines.push(uuidV4())
    } else if (tab.value === 'password') {
      const n = Math.max(1, Math.min(50, Math.floor(Number(opts.pwdCount) || 5)))
      for (let i = 0; i < n; i++) {
        lines.push(randomPassword({
          length: opts.pwdLength,
          upper: opts.pwdUpper,
          lower: opts.pwdLower,
          digits: opts.pwdDigits,
          symbols: opts.pwdSymbols
        }))
      }
    } else if (tab.value === 'string') {
      const n = Math.max(1, Math.min(50, Math.floor(Number(opts.strCount) || 5)))
      for (let i = 0; i < n; i++) lines.push(randomString(opts.strLength, opts.strPool))
    } else {
      const n = Math.max(1, Math.min(100, Math.floor(Number(opts.intCount) || 10)))
      const lo = Math.ceil(Math.min(opts.intMin, opts.intMax))
      const hi = Math.floor(Math.max(opts.intMin, opts.intMax))
      const range = hi - lo + 1
      if (opts.intUnique && n > range) throw new Error(`范围只有 ${range} 个整数，无法生成 ${n} 个不重复的值`)
      if (opts.intUnique) {
        const set = new Set()
        while (set.size < n) set.add(randomInt(lo, hi))
        lines = [...set].map(String)
      } else {
        for (let i = 0; i < n; i++) lines.push(String(randomInt(lo, hi)))
      }
    }
    output.value = lines.join('\n')
    error.value = ''
  } catch (e) {
    output.value = ''
    error.value = errText(e)
  }
}

watch([tab, opts], () => {
  clearTimeout(timer)
  timer = setTimeout(generate, 120)
}, { deep: true, immediate: true })

const copyOut = () => { if (output.value) copyText(output.value) }
</script>

<style scoped>
.rand-pool { width: 250px; }
</style>
