<template>
  <div class="tool-panel">
    <div class="tool-toolbar">
      <div class="tool-controls">
        <label class="tool-ctl">
          <span class="tool-ctl-label">{{ tt('tools.ip.ip') }}</span>
          <el-input v-model="ip" size="small" class="ip-input" spellcheck="false" :placeholder="tt('tools.ip.example')" />
        </label>
        <label class="tool-ctl">
          <span class="tool-ctl-label">{{ tt('tools.ip.mask') }}</span>
          <el-input v-model="mask" size="small" class="ip-mask" spellcheck="false" placeholder="24 / 255.255.255.0" />
        </label>
      </div>
      <div class="tool-actions">
        <button type="button" class="tool-btn" @click="clearAll">
          <el-icon><Delete /></el-icon><span>{{ tt('tools.clear') }}</span>
        </button>
      </div>
    </div>

    <section class="tool-shell">
      <div class="tool-pane-head">
        <span class="tool-pane-title">{{ tt('tools.parseResult') }}</span>
        <span class="tool-flex-spacer"></span>
        <span v-if="state.error" class="tool-badge is-err">{{ tt('tools.statusError') }}</span>
        <span v-else-if="state.info" class="tool-badge is-info">{{ state.info.cidr }}</span>
        <button v-if="state.info" type="button" class="tool-mini" @click="copyText(state.info.cidr)">
          <el-icon><CopyDocument /></el-icon><span>{{ tt('tools.copy') }}</span>
        </button>
      </div>
      <div v-if="state.error" class="ip-error">
        <div class="tool-err-banner">
          <el-icon><WarningFilled /></el-icon><span>{{ state.error }}</span>
        </div>
      </div>
      <div v-else-if="!state.info" class="tool-empty">
        <el-icon><Compass /></el-icon>
        <span>{{ tt('tools.ip.example') }}</span>
      </div>
      <div v-else class="tool-table-wrap">
        <table class="tool-table">
          <thead>
            <tr>
              <th style="width: 190px">{{ tt('tools.ref.name') }}</th>
              <th>{{ tt('tools.result') }}</th>
              <th style="width: 60px"></th>
            </tr>
          </thead>
          <tbody>
            <tr v-for="row in rows" :key="row.label">
              <td>{{ row.label }}</td>
              <td class="mono">{{ row.value }}</td>
              <td class="actions">
                <button v-if="row.copy" type="button" class="tool-mini" :title="tt('tools.copy')" @click="copyText(row.value)">
                  <el-icon><CopyDocument /></el-icon>
                </button>
              </td>
            </tr>
          </tbody>
        </table>
      </div>
    </section>
  </div>
</template>

<script setup>
import { computed, ref } from 'vue'
import { Delete, CopyDocument, WarningFilled, Compass } from '@element-plus/icons-vue'
import { tt } from './toolsText'
import { copyText, errText } from './toolsUi'
import { ipv4Subnet } from './toolUtils.js'

const ip = ref('192.168.1.10')
const mask = ref('24')

const state = computed(() => {
  const ipRaw = ip.value.trim()
  if (!ipRaw) return { info: null, error: '' }
  try {
    return { info: ipv4Subnet(ipRaw, mask.value), error: '' }
  } catch (e) {
    return { info: null, error: errText(e) }
  }
})

const rows = computed(() => {
  const i = state.value.info
  if (!i) return []
  const range = i.first === i.last ? i.first : `${i.first} ~ ${i.last}`
  return [
    { label: tt('tools.ip.cidr'), value: i.cidr, copy: true },
    { label: tt('tools.ip.network'), value: i.network, copy: true },
    { label: tt('tools.ip.broadcast'), value: i.broadcast, copy: true },
    { label: tt('tools.ip.netmask'), value: i.netmask, copy: true },
    { label: tt('tools.ip.wildcard'), value: i.wildcard, copy: true },
    { label: tt('tools.ip.range'), value: range, copy: true },
    { label: tt('tools.ip.usable'), value: String(i.usable), copy: false },
    { label: tt('tools.ip.total'), value: String(i.total), copy: false },
    { label: tt('tools.ip.binary'), value: i.binary, copy: true },
    { label: tt('tools.ip.class'), value: i.ipClass, copy: false },
    { label: tt('tools.ip.private'), value: i.isPrivate ? tt('tools.ip.yes') : tt('tools.ip.no'), copy: false }
  ]
})

const clearAll = () => {
  ip.value = ''
  mask.value = ''
}
</script>

<style scoped>
.ip-input { width: 210px; font-family: var(--dc-mono-font); }
.ip-mask { width: 175px; font-family: var(--dc-mono-font); }
.ip-error { padding: 10px 12px; }
.ip-error .tool-err-banner { margin: 0; }
</style>
