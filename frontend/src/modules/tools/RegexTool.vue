<template>
  <div class="tool-panel">
    <div class="tool-toolbar">
      <div class="tool-controls re-controls">
        <span class="re-slash">/</span>
        <el-input
          v-model="pattern"
          size="small"
          class="re-pattern"
          spellcheck="false"
          :placeholder="tt('tools.regex.patternPlaceholder')"
        />
        <span class="re-slash">/</span>
        <div class="re-flags">
          <label v-for="f in FLAGS" :key="f" class="tool-check-line re-flag" :title="f">
            <input v-model="flags[f]" type="checkbox" />
            <span class="re-flag-tx">{{ f }}</span>
          </label>
        </div>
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

    <div class="re-body">
      <section class="tool-pane">
        <div class="tool-pane-head">
          <span class="tool-pane-title">{{ tt('tools.regex.highlight') }}</span>
          <span v-if="outcome.count" class="tool-badge is-info">{{ tt('tools.regex.count', { n: outcome.count }) }}</span>
          <span class="tool-flex-spacer"></span>
          <span class="tool-pane-meta">{{ tt('tools.regex.globalHint') }}</span>
        </div>
        <div v-if="outcome.error" class="re-error">
          <div class="tool-err-banner">
            <el-icon><WarningFilled /></el-icon>
            <span>{{ tt('tools.regex.invalid') }}：{{ outcome.error }}</span>
          </div>
        </div>
        <div v-else-if="!outcome.hasPattern" class="tool-empty">
          <el-icon><Search /></el-icon>
          <span>{{ tt('tools.regex.patternPlaceholder') }}</span>
        </div>
        <div v-else class="re-highlight">
          <template v-for="(seg, i) in outcome.segments" :key="i">
            <mark v-if="seg.hit" class="re-hit">{{ seg.text }}</mark>
            <span v-else>{{ seg.text }}</span>
          </template>
          <span v-if="!text" class="re-placeholder">{{ tt('tools.regex.textPlaceholder') }}</span>
        </div>
      </section>

      <section class="tool-pane">
        <div class="tool-pane-head">
          <span class="tool-pane-title">{{ tt('tools.regex.matches') }}</span>
          <span v-if="outcome.count" class="tool-pane-meta">{{ tt('tools.regex.count', { n: outcome.count }) }}</span>
        </div>
        <div v-if="!outcome.error && outcome.hasPattern && !outcome.matches.length" class="tool-empty">
          <el-icon><Search /></el-icon>
          <span>{{ text ? tt('tools.regex.noMatch') : tt('tools.regex.textPlaceholder') }}</span>
        </div>
        <div v-else-if="outcome.matches.length" class="tool-table-wrap">
          <table class="tool-table">
            <thead>
              <tr>
                <th style="width: 44px">#</th>
                <th style="width: 74px">{{ tt('tools.regex.index') }}</th>
                <th>{{ tt('tools.regex.matches') }}</th>
                <th>{{ tt('tools.regex.groups') }}</th>
              </tr>
            </thead>
            <tbody>
              <tr v-for="(m, i) in outcome.matches" :key="i">
                <td class="idx">{{ i + 1 }}</td>
                <td class="idx">{{ m.index }}</td>
                <td class="mono">{{ m.value || '∅' }}</td>
                <td class="mono">{{ formatGroups(m.groups) }}</td>
              </tr>
            </tbody>
          </table>
        </div>
        <div v-else class="tool-empty">
          <el-icon><Search /></el-icon>
          <span>{{ tt('tools.regex.matches') }}</span>
        </div>
      </section>
    </div>

    <div class="tool-note re-text-label">{{ tt('tools.regex.text') }}</div>
    <textarea
      v-model="text"
      class="tool-textarea re-input"
      spellcheck="false"
      :placeholder="tt('tools.regex.textPlaceholder')"
    ></textarea>
  </div>
</template>

<script setup>
import { computed, reactive, ref } from 'vue'
import { MagicStick, Delete, WarningFilled, Search } from '@element-plus/icons-vue'
import { tt } from './toolsText'
import { errText } from './toolsUi'

const FLAGS = ['g', 'i', 'm', 's', 'u', 'y']
const SAMPLE_PATTERN = '(\\d{4})-(\\d{2})-(\\d{2})'
const SAMPLE_TEXT = '订单 A-1001 创建于 2026-12-24，计划 2027-01-05 交付。\n客服邮箱：support@example.com，备用：ops@example.com。'

const pattern = ref(SAMPLE_PATTERN)
const text = ref(SAMPLE_TEXT)
const flags = reactive({ g: true, i: false, m: false, s: false, u: false, y: false })

const formatGroups = (groups) => {
  if (!groups || !groups.length) return '—'
  return groups.map((g, i) => `$${i + 1}=${g === undefined ? '∅' : g}`).join('  ')
}

const outcome = computed(() => {
  const p = pattern.value
  if (!p) return { error: '', matches: [], segments: [], count: 0, hasPattern: false }
  const f = FLAGS.filter((k) => flags[k]).join('')
  let re
  try {
    re = new RegExp(p, f)
  } catch (e) {
    return { error: errText(e), matches: [], segments: [], count: 0, hasPattern: true }
  }
  const src = text.value
  const matches = []
  const segments = []
  const mk = (m) => ({ index: m.index, value: m[0], groups: m.slice(1) })
  const iterative = f.includes('g') || f.includes('y')

  if (!iterative) {
    const m = re.exec(src)
    if (m) {
      matches.push(mk(m))
      segments.push({ text: src.slice(0, m.index) })
      segments.push({ text: m[0], hit: true })
      segments.push({ text: src.slice(m.index + m[0].length) })
    } else {
      segments.push({ text: src })
    }
  } else {
    re.lastIndex = 0
    let prev = 0
    while (matches.length < 500) {
      const m = re.exec(src)
      if (!m) break
      matches.push(mk(m))
      if (m[0].length) {
        segments.push({ text: src.slice(prev, m.index) })
        segments.push({ text: m[0], hit: true })
        prev = m.index + m[0].length
      } else {
        segments.push({ text: src.slice(prev, m.index) })
        prev = m.index
        if (re.lastIndex <= m.index) re.lastIndex = m.index + 1
      }
      if (re.lastIndex > src.length + 1) break
    }
    segments.push({ text: src.slice(prev) })
  }

  return {
    error: '',
    matches,
    segments: segments.filter((s) => s.text !== ''),
    count: matches.length,
    hasPattern: true
  }
})

const loadSample = () => {
  pattern.value = SAMPLE_PATTERN
  text.value = SAMPLE_TEXT
  flags.g = true
  flags.i = false
  flags.m = false
  flags.s = false
  flags.u = false
  flags.y = false
}
const clearAll = () => {
  pattern.value = ''
  text.value = ''
}
</script>

<style scoped>
.re-controls { gap: 6px; }
.re-slash { color: var(--dc-text-dim); font-family: var(--dc-mono-font); font-size: 14px; }
.re-pattern { width: 300px; max-width: 100%; }
.re-pattern .el-input__inner { font-family: var(--dc-mono-font); }
.re-flags { display: inline-flex; align-items: center; gap: 8px; margin-left: 4px; }
.re-flag { gap: 3px; }
.re-flag-tx { font-family: var(--dc-mono-font); font-size: 12.5px; color: var(--dc-text-dim); }
.re-body { flex: 1; min-height: 0; display: grid; grid-template-rows: minmax(100px, 0.9fr) minmax(130px, 1.1fr); gap: 12px; }
.re-highlight {
  flex: 1; min-height: 0; overflow: auto; padding: 11px 13px;
  font-family: var(--dc-mono-font); font-size: 13px; line-height: 1.7;
  color: var(--dc-text); white-space: pre-wrap; word-break: break-word;
}
.re-hit {
  background: var(--dc-primary-wash); color: var(--dc-primary);
  border-radius: 3px; padding: 0 1px; font-weight: 600;
  box-shadow: inset 0 0 0 1px var(--dc-primary-light);
}
.re-placeholder { color: var(--dc-text-weak); }
.re-error { padding: 10px 2px; }
.re-error .tool-err-banner { margin: 0; }
.re-text-label { padding: 0 3px; flex-shrink: 0; }
.re-input {
  flex: 0 0 92px; min-height: 92px; width: 100%; box-sizing: border-box;
  background: var(--dc-bg-card); border: 1px solid var(--dc-border); border-radius: 10px;
}
</style>
