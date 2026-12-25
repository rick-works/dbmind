<template>
  <div class="pane metrics-pane">
    <!-- 工具栏与进程/服务/端口等原有页签完全同款：左对齐、实时刷新按钮 + 刷新按钮 -->
    <div class="pane-toolbar">
      <div class="toolbar-actions">
        <el-button
          class="live-toggle"
          :class="{ active: autoRefresh }"
          size="small"
          :title="$t('plat.ops.liveRefreshHint')"
          @click="autoRefresh = !autoRefresh"
        >
          <i v-if="autoRefresh" class="live-dot"></i>
          <el-icon v-else><VideoPlay /></el-icon>
          {{ autoRefresh ? $t('plat.ops.liveRefreshOn') : $t('plat.ops.liveRefresh') }}
        </el-button>
        <el-button size="small" :loading="loading" @click="refresh()">
          <el-icon><Refresh /></el-icon>{{ $t('plat.ops.refresh') }}
        </el-button>
      </div>
    </div>

    <div v-if="loading && !data" class="pane-state">
      <el-icon class="spin"><Loading /></el-icon><span>{{ $t('plat.common.loading') }}</span>
    </div>
    <div v-else-if="error && !data" class="pane-state error">
      <el-icon><Warning /></el-icon>
      <span class="state-text">{{ $t('plat.ops.metrics.error') }}</span>
      <pre class="err-pre">{{ error }}</pre>
      <el-button size="small" @click="refresh()">{{ $t('plat.common.retry') }}</el-button>
    </div>
    <template v-else-if="data">
      <div v-if="data.note && !data.available" class="metrics-note">
        <el-icon><InfoFilled /></el-icon>{{ data.note }}
      </div>

      <div v-if="data.summary?.length" class="metrics-cards">
        <div v-for="c in data.summary" :key="c.label" class="metrics-card">
          <div class="mc-label">{{ c.label }}</div>
          <div class="mc-value">{{ c.value }}</div>
          <div class="mc-note" :title="c.note">{{ c.note }}</div>
        </div>
      </div>

      <div v-for="(sec, i) in data.sections || []" :key="i" class="metrics-section">
        <div class="ms-head">
          <span>{{ sec.title }}</span>
          <span class="ms-count">{{ (sec.rows || []).length }}</span>
        </div>
        <div v-if="sec.bars?.length" class="ms-bars">
          <div v-for="(b, j) in sec.bars" :key="j" class="ms-bar-row">
            <span class="ms-bar-label" :title="b.label">{{ b.label }}</span>
            <div class="ms-bar-track">
              <i :style="{ width: Math.min(100, Math.max(0, Number(b.pct) || 0)) + '%' }"
                 :class="{ warn: Number(b.pct) >= 85 }"></i>
            </div>
            <span class="ms-bar-val">{{ fmtPct(b.pct) }}</span>
          </div>
        </div>
        <div v-if="sec.rows?.length" class="ms-table-wrap">
          <table class="ms-table">
            <thead><tr><th v-for="(col, ci) in sec.columns" :key="ci">{{ col }}</th></tr></thead>
            <tbody>
              <tr v-for="(row, ri) in sec.rows" :key="ri">
                <td v-for="(cell, ci) in row" :key="ci" :title="cell">{{ cell }}</td>
              </tr>
            </tbody>
          </table>
        </div>
      </div>

      <div v-if="data.text" class="metrics-section">
        <div class="ms-head"><span>{{ $t('plat.ops.metrics.raw') }}</span></div>
        <pre class="metrics-raw">{{ data.text }}</pre>
      </div>
    </template>
  </div>
</template>

<script setup>
import { onBeforeUnmount, ref, watch } from 'vue'
import { InfoFilled, Loading, Refresh, VideoPlay, Warning } from '@element-plus/icons-vue'
import { errMsg } from '../../utils/errMsg'
import { getOpsMetrics } from '../../api/ops'

const props = defineProps({
  host: { type: Object, required: true },
  kind: { type: String, required: true }
})
const data = ref(null)
const loading = ref(false)
const error = ref('')
// 与进程/服务/端口等原有页签一致：默认不自动刷新，点「实时刷新」后每 2 秒拉取
const autoRefresh = ref(false)
let timer = null
let seq = 0
const fmtPct = (v) => (Number(v) || 0).toFixed(2) + '%'

const refresh = async () => {
  if (!props.host?.id) return
  const mine = ++seq
  loading.value = true
  try {
    const res = await getOpsMetrics(props.host.id, props.kind)
    // 2 秒自动刷新与手动刷新可能重叠：只接受最后一次发起的响应
    if (mine !== seq) return
    data.value = res
    error.value = ''
  } catch (e) {
    if (mine !== seq) return
    error.value = errMsg(e)
  } finally {
    if (mine === seq) loading.value = false
  }
}
const stopTimer = () => { if (timer) { clearInterval(timer); timer = null } }
const startTimer = () => {
  stopTimer()
  if (autoRefresh.value) timer = setInterval(refresh, 2000)
}
watch([() => props.host?.id, () => props.kind], () => {
  seq++
  data.value = null
  error.value = ''
  refresh()
}, { immediate: true })
watch(autoRefresh, startTimer)
onBeforeUnmount(stopTimer)
</script>

<style scoped>
/* 分项监控的卡片和区块数量不定（例如几十个 CPU 核心 + 进程表），
   不能用 flex column 让子元素被压缩裁切：改成普通文档流，由 .pane 纵向滚动，
   并显式显示细滚动条（宿主 .pane 默认隐藏滚动条）。 */
.metrics-pane.metrics-pane {
  display: block;
  overflow-y: auto;
  overflow-x: hidden;
  padding: 9px 0 16px;
  /* 与宿主 .pane 一致：隐藏滚动条，鼠标滚轮仍可正常滚动 */
  scrollbar-width: none;
  -ms-overflow-style: none;
}
.metrics-pane::-webkit-scrollbar { display: none; }
/* 以下工具栏 / 加载态 / 实时刷新按钮与 HostDetail 原有页签保持同一套样式 */
.pane-toolbar { display: flex; align-items: flex-start; justify-content: space-between; gap: 12px; flex-shrink: 0; margin-bottom: 10px; flex-wrap: wrap; }
.toolbar-actions { display: flex; align-items: center; gap: 8px; flex-shrink: 0; flex-wrap: wrap; }
.pane-state { display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 10px; min-height: 220px; color: var(--dc-text-dim); font-size: 13px; text-align: center; }
.pane-state.error { color: var(--dc-danger); }
.pane-state .state-text { color: var(--dc-text); }
.err-pre { max-width: 640px; max-height: 140px; overflow: auto; padding: 10px 12px; border-radius: 8px; background: var(--dc-bg-code); color: var(--dc-text-mid); font-size: 12px; white-space: pre-wrap; text-align: left; margin: 0; }
.spin { animation: spin 1s linear infinite; }
@keyframes spin { to { transform: rotate(360deg); } }
:deep(.el-button.live-toggle.active) {
  --el-button-text-color: #4ade80; --el-button-bg-color: rgba(74, 222, 128, .12); --el-button-border-color: rgba(74, 222, 128, .45);
  --el-button-hover-text-color: #4ade80; --el-button-hover-bg-color: rgba(74, 222, 128, .2); --el-button-hover-border-color: rgba(74, 222, 128, .65);
  --el-button-active-text-color: #4ade80; --el-button-active-bg-color: rgba(74, 222, 128, .24); --el-button-active-border-color: rgba(74, 222, 128, .7);
  color: #4ade80;
  background: rgba(74, 222, 128, .12);
}
:deep(.el-button.live-toggle.active:hover) { color: #4ade80; background: rgba(74, 222, 128, .2); }
.live-dot { width: 6px; height: 6px; border-radius: 50%; background: #4ade80; margin-right: 5px; box-shadow: 0 0 0 0 rgba(74, 222, 128, .55); animation: live-pulse 1.6s infinite; }
@keyframes live-pulse {
  0% { box-shadow: 0 0 0 0 rgba(74, 222, 128, .55); }
  70% { box-shadow: 0 0 0 5px rgba(74, 222, 128, 0); }
  100% { box-shadow: 0 0 0 0 rgba(74, 222, 128, 0); }
}
.metrics-note {
  display: flex; align-items: center; gap: 6px; padding: 8px 10px; margin-bottom: 10px; border-radius: 7px;
  background: var(--dc-bg-soft); border: 1px solid var(--dc-border); font-size: 12px; color: var(--dc-text-dim);
}
.metrics-cards { display: grid; grid-template-columns: repeat(auto-fit, minmax(150px, 1fr)); gap: 8px; margin-bottom: 10px; }
.metrics-card {
  padding: 10px 12px; border: 1px solid var(--dc-border-soft); border-radius: 8px;
  background: linear-gradient(180deg, var(--dc-bg-card), var(--dc-bg-input)); min-width: 0;
}
.mc-label { font-size: 11px; color: var(--dc-text-dim); }
.mc-value { font-size: 18px; font-weight: 700; color: var(--dc-text-strong); margin: 4px 0 2px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
.mc-note { font-size: 10.5px; color: var(--dc-text-weak); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
.metrics-section {
  border: 1px solid var(--dc-border-soft); border-radius: 8px; background: var(--dc-bg-input);
  margin-bottom: 10px; overflow: hidden;
}
.ms-head {
  display: flex; align-items: center; justify-content: space-between;
  padding: 7px 12px; font-size: 12px; font-weight: 600; color: var(--dc-text-strong);
  border-bottom: 1px solid var(--dc-border-soft); background: var(--dc-bg-soft);
}
.ms-count { font-size: 11px; color: var(--dc-text-weak); font-weight: 400; padding: 0 6px; border-radius: 999px; background: var(--dc-bg-hover); }
.ms-bars { display: flex; flex-direction: column; gap: 5px; padding: 8px 12px; }
.ms-bar-row { display: flex; align-items: center; gap: 10px; font-size: 11.5px; }
.ms-bar-label { width: 72px; flex-shrink: 0; color: var(--dc-text-dim); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.ms-bar-track { flex: 1; height: 7px; border-radius: 4px; background: var(--dc-bg-hover); overflow: hidden; }
.ms-bar-track i { display: block; height: 100%; border-radius: 4px; background: linear-gradient(90deg, var(--dc-primary), var(--dc-primary-hover, var(--dc-primary))); transition: width .3s; }
.ms-bar-track i.warn { background: linear-gradient(90deg, #f59e0b, #fbbf24); }
.ms-bar-val { width: 54px; text-align: right; color: var(--dc-text); font-variant-numeric: tabular-nums; }
.ms-table-wrap { overflow-x: auto; scrollbar-width: none; -ms-overflow-style: none; }
.ms-table-wrap::-webkit-scrollbar { display: none; }
.ms-table { width: 100%; border-collapse: collapse; font-size: 11.5px; }
.ms-table th, .ms-table td { padding: 6px 10px; text-align: left; border-top: 1px solid var(--dc-border-soft); white-space: nowrap; max-width: 340px; overflow: hidden; text-overflow: ellipsis; }
.ms-table th { color: var(--dc-text-dim); font-weight: 600; background: var(--dc-bg-soft); }
.ms-table td { color: var(--dc-text); font-family: ui-monospace, SFMono-Regular, Consolas, Menlo, monospace; }
.ms-table tbody tr:hover { background: var(--dc-bg-hover); }
.metrics-raw {
  margin: 0; padding: 10px 12px; font-size: 11px; color: var(--dc-text-dim);
  font-family: ui-monospace, SFMono-Regular, Consolas, Menlo, monospace;
  white-space: pre-wrap; word-break: break-all; max-height: 220px; overflow: auto;
}
</style>
