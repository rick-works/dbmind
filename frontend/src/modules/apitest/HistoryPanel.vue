<template>
  <div class="history-panel">
    <div class="hp-tools">
      <span class="hp-title">{{ $t('apitest.historyTitle') }}</span>
      <span class="hp-count">{{ apiState.history.length }}</span>
      <span class="hp-spacer"></span>
      <el-tooltip :content="$t('apitest.historyClear')" placement="bottom">
        <button type="button" class="hp-tool hp-clear" :disabled="!apiState.history.length" @click="clearAll">
          <el-icon><Delete /></el-icon>
        </button>
      </el-tooltip>
    </div>

    <div v-if="!apiState.history.length" class="hp-empty">
      <el-icon class="hp-empty-ic"><Clock /></el-icon>
      <div class="hp-empty-title">{{ $t('apitest.historyEmpty') }}</div>
      <div class="hp-empty-tip">{{ $t('apitest.historyEmptyHint') }}</div>
    </div>

    <div v-else class="hp-list">
      <div
        v-for="h in apiState.history"
        :key="h.id"
        class="hp-item"
        :title="$t('apitest.historyOpenTip')"
        @click="openEntry(h)"
      >
        <div class="hp-top">
          <span class="method-tag" :data-method="h.method">{{ h.method }}</span>
          <span class="hp-name">{{ h.name || h.url }}</span>
          <span class="hp-status" :class="statusClass(h)">{{ statusLabel(h) }}</span>
        </div>
        <div class="hp-url">{{ h.url }}</div>
        <div class="hp-bottom">
          <span class="hp-meta">{{ formatWhen(h.at) }}</span>
          <span class="hp-meta">{{ h.timeMs }} ms</span>
          <span v-if="!h.ok && h.error" class="hp-err">{{ h.error }}</span>
          <span class="hp-spacer"></span>
          <el-tooltip :content="$t('apitest.historyCopyCurl')" placement="top">
            <button type="button" class="hp-mini hp-copy" @click.stop="copyCurl(h)">
              <el-icon><CopyDocument /></el-icon>
            </button>
          </el-tooltip>
          <el-tooltip :content="$t('apitest.delete')" placement="top">
            <button type="button" class="hp-mini hp-del" @click.stop="removeEntry(h.id)">
              <el-icon><Close /></el-icon>
            </button>
          </el-tooltip>
        </div>
      </div>
    </div>
  </div>
</template>

<script setup>
import { ElMessage, ElMessageBox } from 'element-plus'
import { Clock, Delete, CopyDocument, Close } from '@element-plus/icons-vue'
import { t } from '../../utils/i18n'
import { apiState, clearHistory, removeHistory, restoreFromHistory } from './store'

const emit = defineEmits(['open'])

const statusClass = (h) => {
  if (!h.ok) return 'is-bad'
  const s = Number(h.status || 0)
  if (s >= 200 && s < 300) return 'is-ok'
  if (s >= 300 && s < 400) return 'is-warn'
  return 'is-bad'
}
const statusLabel = (h) => {
  if (!h.ok) return 'ERR'
  return String(h.status || '—')
}
const pad = (n) => String(n).padStart(2, '0')
const formatWhen = (ms) => {
  const d = new Date(Number(ms) || Date.now())
  const now = new Date()
  const sameDay = d.getFullYear() === now.getFullYear() && d.getMonth() === now.getMonth() && d.getDate() === now.getDate()
  if (sameDay) return `${pad(d.getHours())}:${pad(d.getMinutes())}:${pad(d.getSeconds())}`
  return `${pad(d.getMonth() + 1)}-${pad(d.getDate())} ${pad(d.getHours())}:${pad(d.getMinutes())}`
}

const openEntry = (h) => {
  const req = restoreFromHistory(h)
  if (req) emit('open', req)
}

const copyCurl = async (h) => {
  try {
    await navigator.clipboard.writeText(h.curl || '')
    ElMessage.success(t('apitest.curlCopied'))
  } catch {
    ElMessage.error(t('apitest.copyFail'))
  }
}

const removeEntry = (id) => removeHistory(id)

const clearAll = () => {
  if (!apiState.history.length) return
  ElMessageBox.confirm(t('apitest.historyClearConfirm'), t('apitest.historyClear'), {
    type: 'warning',
    confirmButtonText: t('plat.common.delete'),
    cancelButtonText: t('plat.common.cancel')
  }).then(() => {
    clearHistory()
    ElMessage.success(t('apitest.historyCleared'))
  }).catch(() => { /* 取消 */ })
}
</script>

<style scoped>
.history-panel { flex: 1; min-height: 0; display: flex; flex-direction: column; overflow: hidden; }
.hp-tools {
  flex-shrink: 0; display: flex; align-items: center; gap: 6px;
  padding: 10px 2px 8px; border-bottom: 1px solid var(--dc-border);
}
.hp-title { font-size: 12.5px; font-weight: 600; color: var(--dc-text); }
.hp-count {
  min-width: 18px; height: 16px; padding: 0 5px;
  display: inline-flex; align-items: center; justify-content: center;
  border-radius: 999px; background: var(--dc-bg-soft); color: var(--dc-text-dim);
  font-size: 10.5px; font-variant-numeric: tabular-nums;
}
.hp-spacer { flex: 1; }
.hp-tool {
  width: 26px; height: 26px; padding: 0;
  display: inline-flex; align-items: center; justify-content: center;
  border: none; border-radius: 6px; background: transparent;
  color: var(--dc-text-dim); cursor: pointer; transition: all .15s;
}
.hp-tool:hover { color: var(--dc-danger); background: var(--dc-danger-wash); }
.hp-tool:disabled { opacity: .4; cursor: not-allowed; background: transparent; color: var(--dc-text-weak); }
.hp-tool .el-icon { font-size: 14px; }

.hp-empty {
  flex: 1; display: flex; flex-direction: column; align-items: center; justify-content: center;
  gap: 8px; padding: 24px 14px; text-align: center;
}
.hp-empty-ic { font-size: 26px; color: var(--dc-text-weak); opacity: .6; }
.hp-empty-title { font-size: 13.5px; font-weight: 600; color: var(--dc-text); }
.hp-empty-tip { font-size: 12px; color: var(--dc-text-dim); line-height: 1.6; }

.hp-list { flex: 1; min-height: 0; overflow-y: auto; padding: 8px 0; display: flex; flex-direction: column; gap: 6px; }
.hp-item {
  padding: 8px 10px; border: 1px solid var(--dc-border); border-radius: 8px;
  background: var(--dc-bg-card); cursor: pointer; transition: border-color .15s, background .15s;
  display: flex; flex-direction: column; gap: 5px;
}
.hp-item:hover { border-color: var(--dc-border-hover); background: var(--dc-bg-hover); }
.hp-top { display: flex; align-items: center; gap: 6px; min-width: 0; }
.method-tag {
  display: inline-flex; align-items: center; justify-content: center; flex-shrink: 0;
  height: 18px; min-width: 44px; padding: 0 5px; border-radius: 4px;
  font-size: 10.5px; font-weight: 700; letter-spacing: .2px;
  font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
  background: var(--dc-bg-soft); color: var(--dc-text-dim);
}
.method-tag[data-method="GET"] { color: var(--dc-success); background: rgba(61, 220, 151, .14); }
.method-tag[data-method="POST"] { color: #f5b34d; background: rgba(245, 179, 77, .16); }
.method-tag[data-method="PUT"] { color: #a78bfa; background: rgba(167, 139, 250, .16); }
.method-tag[data-method="DELETE"] { color: var(--dc-danger); background: rgba(255, 97, 97, .15); }
.method-tag[data-method="PATCH"] { color: #22d3ee; background: rgba(34, 211, 238, .14); }
.hp-name {
  flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap;
  font-size: 13px; color: var(--dc-text);
}
.hp-status {
  flex-shrink: 0; font-size: 11.5px; font-weight: 700; font-variant-numeric: tabular-nums;
  font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
}
.hp-status.is-ok { color: var(--dc-success); }
.hp-status.is-warn { color: var(--dc-warning); }
.hp-status.is-bad { color: var(--dc-danger); }
.hp-url {
  font-size: 12px; color: var(--dc-text-dim);
  overflow: hidden; text-overflow: ellipsis; white-space: nowrap;
  font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
}
.hp-bottom { display: flex; align-items: center; gap: 8px; min-width: 0; }
.hp-meta { font-size: 11px; color: var(--dc-text-weak); font-variant-numeric: tabular-nums; flex-shrink: 0; }
.hp-err {
  font-size: 11px; color: var(--dc-danger); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; min-width: 0;
}
.hp-mini {
  width: 22px; height: 22px; padding: 0;
  display: inline-flex; align-items: center; justify-content: center;
  border: none; border-radius: 5px; background: transparent;
  color: var(--dc-text-weak); cursor: pointer; flex-shrink: 0; transition: all .15s;
}
.hp-mini:hover { color: var(--dc-primary); background: var(--dc-primary-wash); }
.hp-del:hover { color: var(--dc-danger); background: var(--dc-danger-wash); }
.hp-mini .el-icon { font-size: 12px; }
</style>
