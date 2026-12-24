<template>
  <div class="tool-panel">
    <div class="tool-toolbar">
      <div class="tool-controls">
        <span class="tool-hint">{{ tt('tools.stats.title') }}</span>
      </div>
      <div class="tool-actions">
        <button type="button" class="tool-btn" @click="loadSample">
          <el-icon><MagicStick /></el-icon><span>{{ tt('tools.sample') }}</span>
        </button>
        <button type="button" class="tool-btn" @click="text = ''">
          <el-icon><Delete /></el-icon><span>{{ tt('tools.clear') }}</span>
        </button>
      </div>
    </div>

    <div class="tool-split">
      <section class="tool-pane">
        <div class="tool-pane-head">
          <span class="tool-pane-title">{{ tt('tools.input') }}</span>
          <span class="tool-pane-meta">{{ tt('tools.charCount', { n: [...text].length }) }}</span>
        </div>
        <textarea
          v-model="text"
          class="tool-textarea"
          spellcheck="false"
          :placeholder="tt('tools.inputPlaceholder')"
        ></textarea>
      </section>

      <section class="tool-pane">
        <div class="tool-pane-head">
          <span class="tool-pane-title">{{ tt('tools.result') }}</span>
        </div>
        <div class="stats-body">
          <div class="tool-stat-grid">
            <div v-for="s in list" :key="s.key" class="tool-stat">
              <div class="tool-stat-num">{{ s.value }}</div>
              <div class="tool-stat-label">{{ tt(s.labelKey) }}</div>
            </div>
          </div>
        </div>
      </section>
    </div>
  </div>
</template>

<script setup>
import { computed, ref } from 'vue'
import { MagicStick, Delete } from '@element-plus/icons-vue'
import { tt } from './toolsText'
import { textStats } from './toolUtils.js'

const text = ref('')
const stats = computed(() => textStats(text.value))

const list = computed(() => {
  const s = stats.value
  return [
    { key: 'chars', labelKey: 'tools.stats.chars', value: s.chars },
    { key: 'noSpace', labelKey: 'tools.stats.noSpace', value: s.noSpace },
    { key: 'bytes', labelKey: 'tools.stats.bytes', value: s.bytes },
    { key: 'words', labelKey: 'tools.stats.words', value: s.words },
    { key: 'lines', labelKey: 'tools.stats.lines', value: s.lines },
    { key: 'nonEmptyLines', labelKey: 'tools.stats.nonEmptyLines', value: s.nonEmptyLines },
    { key: 'chinese', labelKey: 'tools.stats.chinese', value: s.chinese },
    { key: 'letters', labelKey: 'tools.stats.letters', value: s.letters },
    { key: 'digits', labelKey: 'tools.stats.digits', value: s.digits },
    { key: 'spaces', labelKey: 'tools.stats.spaces', value: s.spaces },
    { key: 'punctuation', labelKey: 'tools.stats.punctuation', value: s.punctuation }
  ]
})

const SAMPLE = '你好，DBMind！\nAPI Test 2026-12-24\nHello world, 12345!  \n第二行中文。'
const loadSample = () => { text.value = SAMPLE }
</script>

<style scoped>
.stats-body { flex: 1; min-height: 0; overflow: auto; padding: 12px; }
</style>
