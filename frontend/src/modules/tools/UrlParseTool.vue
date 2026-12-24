<template>
  <div class="tool-panel">
    <div class="tool-toolbar">
      <div class="tool-controls" style="flex: 1">
        <el-input
          v-model="input"
          size="small"
          class="url-input"
          spellcheck="false"
          :placeholder="tt('tools.url.inputPlaceholder')"
        />
      </div>
      <div class="tool-actions">
        <button type="button" class="tool-btn" @click="loadSample">
          <el-icon><MagicStick /></el-icon><span>{{ tt('tools.sample') }}</span>
        </button>
        <button type="button" class="tool-btn" @click="input = ''">
          <el-icon><Delete /></el-icon><span>{{ tt('tools.clear') }}</span>
        </button>
      </div>
    </div>

    <div class="url-body">
      <section class="tool-shell">
        <div class="tool-pane-head">
          <span class="tool-pane-title">{{ tt('tools.parseResult') }}</span>
          <span class="tool-flex-spacer"></span>
          <span v-if="state.error" class="tool-badge is-err">{{ tt('tools.statusError') }}</span>
          <button v-if="state.info" type="button" class="tool-mini" @click="copyText(state.info.normalized)">
            <el-icon><CopyDocument /></el-icon><span>{{ tt('tools.copy') }}</span>
          </button>
        </div>
        <div v-if="state.error" class="url-error">
          <div class="tool-err-banner">
            <el-icon><WarningFilled /></el-icon><span>{{ state.error }}</span>
          </div>
        </div>
        <div v-else-if="!state.info" class="tool-empty">
          <el-icon><Link /></el-icon>
          <span>{{ tt('tools.url.inputPlaceholder') }}</span>
        </div>
        <div v-else class="tool-kv-list url-kv">
          <div v-for="row in rows" :key="row.key" class="tool-kv">
            <span class="tool-kv-k">{{ tt(row.labelKey) }}</span>
            <span class="tool-kv-v">{{ row.value }}</span>
            <button type="button" class="tool-mini" :title="tt('tools.copy')" @click="copyText(row.value)">
              <el-icon><CopyDocument /></el-icon>
            </button>
          </div>
        </div>
      </section>

      <section class="tool-shell">
        <div class="tool-pane-head">
          <span class="tool-pane-title">{{ tt('tools.url.params') }}</span>
          <span v-if="state.info" class="tool-pane-meta">{{ tt('tools.table.rows', { n: state.info.params.length }) }}</span>
        </div>
        <div v-if="state.info && state.info.params.length" class="tool-table-wrap">
          <table class="tool-table">
            <thead>
              <tr>
                <th style="width: 44px">#</th>
                <th>{{ tt('tools.table.name') }}</th>
                <th>{{ tt('tools.table.value') }}</th>
                <th style="width: 56px"></th>
              </tr>
            </thead>
            <tbody>
              <tr v-for="(p, i) in state.info.params" :key="i">
                <td class="idx">{{ i + 1 }}</td>
                <td class="mono">{{ p.key }}</td>
                <td class="mono">{{ p.value }}</td>
                <td class="actions">
                  <button type="button" class="tool-mini" :title="tt('tools.copy')" @click="copyText(p.value)">
                    <el-icon><CopyDocument /></el-icon>
                  </button>
                </td>
              </tr>
            </tbody>
          </table>
        </div>
        <div v-else class="tool-empty">
          <el-icon><Filter /></el-icon>
          <span>{{ tt('tools.url.noParams') }}</span>
        </div>
      </section>
    </div>
  </div>
</template>

<script setup>
import { computed, ref } from 'vue'
import { MagicStick, Delete, CopyDocument, WarningFilled, Link, Filter } from '@element-plus/icons-vue'
import { tt } from './toolsText'
import { copyText, errText } from './toolsUi'
import { parseUrlInfo } from './toolUtils.js'

const SAMPLE = 'https://user:pw@api.example.com:8443/v2/users/%E5%BC%A0%E4%B8%89?keyword=DBMind&tags=SQL&tags=API&page=1#section-2'

const input = ref('')

const state = computed(() => {
  const raw = input.value.trim()
  if (!raw) return { info: null, error: '' }
  try {
    return { info: parseUrlInfo(raw), error: '' }
  } catch (e) {
    return { info: null, error: errText(e) }
  }
})

const rows = computed(() => {
  const i = state.value.info
  if (!i) return []
  return [
    { key: 'protocol', labelKey: 'tools.url.protocol', value: i.protocol },
    { key: 'host', labelKey: 'tools.url.host', value: i.host },
    { key: 'hostname', labelKey: 'tools.url.hostname', value: i.hostname },
    { key: 'port', labelKey: 'tools.url.port', value: i.port || '—' },
    { key: 'pathname', labelKey: 'tools.url.pathname', value: i.pathname },
    { key: 'search', labelKey: 'tools.url.search', value: i.search || '—' },
    { key: 'hash', labelKey: 'tools.url.hash', value: i.hash || '—' },
    { key: 'origin', labelKey: 'tools.url.origin', value: i.origin },
    { key: 'normalized', labelKey: 'tools.url.normalized', value: i.normalized }
  ]
})

const loadSample = () => { input.value = SAMPLE }
</script>

<style scoped>
.url-input { width: 100%; }
.url-body { flex: 1; min-height: 0; display: grid; grid-template-columns: minmax(0, 1.05fr) minmax(0, 1fr); gap: 12px; }
.url-kv { flex: 1; min-height: 0; overflow: auto; }
.url-error { padding: 10px 2px; }
.url-error .tool-err-banner { margin: 0; }
@media (max-width: 980px) {
  .url-body { grid-template-columns: minmax(0, 1fr); grid-template-rows: minmax(160px, 1fr) minmax(160px, 1fr); }
}
</style>
