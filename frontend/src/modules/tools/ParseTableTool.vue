<template>
  <div class="tool-panel">
    <div class="tool-toolbar">
      <div class="tool-controls">
        <span class="tool-hint">{{ currentDesc }}</span>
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

    <div class="tool-split">
      <section class="tool-pane">
        <div class="tool-pane-head">
          <span class="tool-pane-title">{{ inputTitle }}</span>
          <span class="tool-pane-meta">{{ tt('tools.charCount', { n: text.length }) }}</span>
        </div>
        <textarea
          v-model="text"
          class="tool-textarea"
          spellcheck="false"
          :placeholder="inputTitle"
        ></textarea>
      </section>

      <section class="tool-pane">
        <div class="tool-pane-head">
          <span class="tool-pane-title">{{ tt('tools.parseResult') }}</span>
          <span class="tool-pane-meta">{{ rows.length ? tt('tools.table.rows', { n: rows.length }) : '' }}</span>
          <span class="tool-flex-spacer"></span>
          <span v-if="error" class="tool-badge is-err">{{ tt('tools.statusError') }}</span>
          <button v-if="rows.length" type="button" class="tool-mini" @click="copyRows">
            <el-icon><CopyDocument /></el-icon><span>{{ tt('tools.copyJson') }}</span>
          </button>
        </div>
        <div v-if="rows.length" class="tool-table-wrap">
          <table class="tool-table">
            <thead>
              <tr>
                <th style="width: 44px">#</th>
                <th>{{ tt('tools.table.name') }}</th>
                <th>{{ tt('tools.table.value') }}</th>
                <th v-if="kind === 'cookie'">{{ tt('tools.table.decoded') }}</th>
                <th style="width: 56px"></th>
              </tr>
            </thead>
            <tbody>
              <tr v-for="(r, i) in rows" :key="i">
                <td class="idx">{{ i + 1 }}</td>
                <td class="mono">{{ r.name }}</td>
                <td class="mono">{{ r.value }}</td>
                <td v-if="kind === 'cookie'" class="mono">{{ r.decoded }}</td>
                <td class="actions">
                  <button type="button" class="tool-mini" :title="tt('tools.copy')" @click="copyText(r.value)">
                    <el-icon><CopyDocument /></el-icon>
                  </button>
                </td>
              </tr>
            </tbody>
          </table>
        </div>
        <div v-else-if="error" class="parse-error">
          <div class="tool-err-banner">
            <el-icon><WarningFilled /></el-icon><span>{{ error }}</span>
          </div>
        </div>
        <div v-else class="tool-empty">
          <el-icon><Tickets /></el-icon>
          <span>{{ tt('tools.table.empty') }}</span>
        </div>
      </section>
    </div>
  </div>
</template>

<script setup>
import { computed, ref } from 'vue'
import { MagicStick, Delete, CopyDocument, WarningFilled, Tickets } from '@element-plus/icons-vue'
import { tt } from './toolsText'
import { copyText, errText } from './toolsUi'
import { parseCookies, parseHeaderRows, parseQueryRows } from './toolFormat.js'
import { loc } from './toolRegistry'

const props = defineProps({
  tool: { type: Object, default: () => ({}) }
})

const kind = computed(() => {
  const id = props.tool?.id
  if (id === 'fmt-cookie') return 'cookie'
  if (id === 'fmt-headers') return 'headers'
  return 'query'
})
const currentDesc = computed(() => loc(props.tool?.desc || ''))
const inputTitle = computed(() => {
  if (kind.value === 'cookie') return 'Cookie'
  if (kind.value === 'headers') return 'HTTP Header'
  return tt('tools.url.search')
})

const SAMPLES = {
  cookie: 'sessionid=abc123; theme=dark; username=%E5%BC%A0%E4%B8%89; token=eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxIn0.sig',
  headers: 'POST /api/login HTTP/1.1\nHost: api.example.com\nContent-Type: application/json; charset=utf-8\nAuthorization: Bearer eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxIn0.sig\nUser-Agent: Mozilla/5.0 (Windows NT 10.0; Win64; x64)\nAccept-Language: zh-CN,zh;q=0.9',
  query: 'name=%E5%BC%A0%E4%B8%89&tags=SQL&tags=API&enabled=true&page=1&q=hello+world'
}

const text = ref('')
const parsed = computed(() => {
  if (!text.value.trim()) return { rows: [], error: '' }
  try {
    let list
    if (kind.value === 'cookie') list = parseCookies(text.value)
    else if (kind.value === 'headers') list = parseHeaderRows(text.value)
    else list = parseQueryRows(text.value).map((r) => ({ ...r, decoded: r.value }))
    return { rows: list, error: '' }
  } catch (e) {
    return { rows: [], error: errText(e) }
  }
})
const rows = computed(() => parsed.value.rows)
const error = computed(() => parsed.value.error)

const loadSample = () => { text.value = SAMPLES[kind.value] || '' }
const clearAll = () => { text.value = '' }
const copyRows = () => {
  if (!rows.value.length) return
  copyText(JSON.stringify(rows.value, null, 2))
}
</script>

<style scoped>
.parse-error { padding: 10px 2px; }
.parse-error .tool-err-banner { margin: 0; }
</style>
