<template>
  <el-popover
    placement="top-end"
    :width="280"
    trigger="hover"
    :show-after="120"
    popper-class="ai-ctx-pop"
    :disabled="!hasUsage && !busy"
  >
    <template #reference>
      <button
        type="button"
        class="ctx-meter"
        :class="[level, { 'is-busy': busy }]"
        :title="tip"
        :aria-label="tip"
        @click.stop
      >
        <svg class="ctx-ring" viewBox="0 0 28 28" aria-hidden="true">
          <circle class="ctx-ring-track" cx="14" cy="14" r="10.5" />
          <circle
            class="ctx-ring-fill"
            cx="14"
            cy="14"
            r="10.5"
            :stroke-dasharray="CIRC"
            :stroke-dashoffset="dashOffset"
          />
        </svg>
        <span class="ctx-pct">{{ label }}</span>
      </button>
    </template>

    <div class="ctx-pop">
      <div class="ctx-pop-head">
        <span class="ctx-pop-title">{{ $t('ai.ctxTitle') }}</span>
        <span class="ctx-pop-pct" :class="level">{{ hasUsage ? pctText + '%' : '--' }}</span>
      </div>

      <template v-if="hasUsage">
        <div class="ctx-pop-bar">
          <i :class="level" :style="{ width: pctClamped + '%' }"></i>
        </div>
        <div class="ctx-pop-used">
          {{ $t('ai.ctxUsed', { used: fmt(used), window: fmt(windowSize) }) }}
        </div>
        <div class="ctx-pop-rows">
          <div v-for="row in rows" :key="row.key" class="ctx-pop-row">
            <span class="ctx-dot" :class="'is-' + row.key"></span>
            <span class="ctx-row-label">{{ row.label }}</span>
            <span class="ctx-row-val">{{ fmt(row.value) }}</span>
            <span class="ctx-row-pct">{{ row.pct }}%</span>
          </div>
        </div>
        <div class="ctx-pop-foot">{{ $t('ai.ctxThreshold', { p: threshold }) }}</div>
      </template>
      <div v-else class="ctx-pop-empty">{{ $t('ai.ctxNoData') }}</div>

      <button
        type="button"
        class="ctx-pop-btn"
        :disabled="busy || !canCompress"
        @click="$emit('compress')"
      >
        <el-icon :size="12" :class="{ 'is-spin': busy }"><Loading /></el-icon>
        <span>{{ busy ? $t('ai.ctxCompressing') : $t('ai.ctxCompress') }}</span>
      </button>
    </div>
  </el-popover>
</template>

<script setup>
import { computed } from 'vue'
import { Loading } from '@element-plus/icons-vue'
import { t } from '../utils/i18n'

const props = defineProps({
  /** 后端 /api/ai/context/usage 或 SSE context 帧返回的用量结构 */
  usage: { type: Object, default: null },
  /** 正在压缩上下文（按钮转圈并禁用） */
  busy: { type: Boolean, default: false },
  /** 是否有内容可压缩（对话太少时禁用按钮） */
  canCompress: { type: Boolean, default: true }
})
defineEmits(['compress'])

const CIRC = 2 * Math.PI * 10.5

const windowSize = computed(() => Math.max(0, Number(props.usage?.window) || 0))
const used = computed(() => Math.max(0, Number(props.usage?.used) || 0))
const hasUsage = computed(() => windowSize.value > 0)
const percent = computed(() => {
  if (props.usage && Number.isFinite(Number(props.usage.percent))) return Math.max(0, Number(props.usage.percent))
  return windowSize.value > 0 ? (used.value / windowSize.value) * 100 : 0
})
const pctText = computed(() => {
  const p = percent.value
  if (p > 0 && p < 1) return '<1'
  return String(Math.round(p))
})
const pctClamped = computed(() => Math.min(100, Math.max(0, percent.value)))
const label = computed(() => {
  if (!hasUsage.value) return '--'
  if (percent.value >= 100) return '99+'
  return pctText.value + '%'
})
const threshold = computed(() => Math.round(Number(props.usage?.threshold) || 80))
const level = computed(() => {
  if (!hasUsage.value) return 'is-empty'
  const p = percent.value
  if (p >= threshold.value) return 'is-hot'
  if (p >= 60) return 'is-warn'
  return 'is-ok'
})
const dashOffset = computed(() => CIRC * (1 - pctClamped.value / 100))
const tip = computed(() => t('ai.ctxTip', { p: hasUsage.value ? pctText.value + '%' : '--' }))

const fmt = (n) => Number(n || 0).toLocaleString()

const rows = computed(() => {
  const b = props.usage?.breakdown || {}
  const w = windowSize.value || 1
  return [
    { key: 'system', label: t('ai.ctxSystem'), value: Number(b.system) || 0 },
    { key: 'tools', label: t('ai.ctxTools'), value: Number(b.tools) || 0 },
    { key: 'messages', label: t('ai.ctxMessages'), value: Number(b.messages) || 0 },
    { key: 'context', label: t('ai.ctxContext'), value: Number(b.context) || 0 },
    { key: 'skills', label: t('ai.ctxSkills'), value: Number(b.skills) || 0 }
  ].map((row) => ({
    ...row,
    pct: row.value > 0 ? Math.max(1, Math.round((row.value / w) * 100)) : 0
  }))
})
</script>

<style scoped>
.ctx-meter {
  position: relative;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  flex-shrink: 0;
  width: 28px;
  height: 28px;
  padding: 0;
  border: 1px solid transparent;
  border-radius: 8px;
  background: transparent;
  color: var(--dc-text-dim);
  font-family: inherit;
  cursor: pointer;
  transition: background .15s ease, border-color .15s ease;
}
.ctx-meter:hover { background: var(--dc-bg-hover); border-color: var(--dc-border); }
.ctx-ring { position: absolute; inset: 0; width: 100%; height: 100%; transform: rotate(-90deg); }
.ctx-ring-track { fill: none; stroke: var(--dc-border, rgba(128, 128, 128, .3)); stroke-width: 2.4; opacity: .7; }
.ctx-ring-fill {
  fill: none;
  stroke: currentColor;
  stroke-width: 2.4;
  stroke-linecap: round;
  transition: stroke-dashoffset .35s ease, stroke .2s ease;
}
.ctx-pct {
  position: relative;
  z-index: 1;
  font-size: 8.5px;
  font-weight: 700;
  line-height: 1;
  letter-spacing: -.2px;
  font-variant-numeric: tabular-nums;
  color: var(--dc-text-mid, var(--dc-text));
}
.ctx-meter.is-ok .ctx-ring-fill { stroke: #34d399; }
.ctx-meter.is-warn .ctx-ring-fill { stroke: #f59e0b; }
.ctx-meter.is-hot .ctx-ring-fill { stroke: #ef4444; }
.ctx-meter.is-ok .ctx-pct { color: #10b981; }
.ctx-meter.is-warn .ctx-pct { color: #d97706; }
.ctx-meter.is-hot .ctx-pct { color: #ef4444; }
/* 还没拿到用量（无连接/接口未回）：中性色，不要显示成绿色「正常」状态 */
.ctx-meter.is-empty .ctx-pct { color: var(--dc-text-weak, var(--dc-text-dim)); }
.ctx-meter.is-empty .ctx-ring-track { opacity: .45; }

.ctx-pop { display: flex; flex-direction: column; gap: 8px; }
.ctx-pop-head { display: flex; align-items: center; justify-content: space-between; gap: 8px; }
.ctx-pop-title { font-size: 12.5px; font-weight: 650; color: var(--dc-text-strong, var(--dc-text)); }
.ctx-pop-pct { font-size: 12.5px; font-weight: 700; font-variant-numeric: tabular-nums; }
.ctx-pop-pct.is-ok { color: #10b981; }
.ctx-pop-pct.is-warn { color: #d97706; }
.ctx-pop-pct.is-hot { color: #ef4444; }
.ctx-pop-bar { height: 5px; border-radius: 999px; background: var(--dc-bg-soft, rgba(128, 128, 128, .18)); overflow: hidden; }
.ctx-pop-bar i { display: block; height: 100%; border-radius: inherit; transition: width .35s ease; }
.ctx-pop-bar i.is-ok { background: #34d399; }
.ctx-pop-bar i.is-warn { background: #f59e0b; }
.ctx-pop-bar i.is-hot { background: #ef4444; }
.ctx-pop-used { font-size: 11px; color: var(--dc-text-dim); font-variant-numeric: tabular-nums; }
.ctx-pop-rows { display: flex; flex-direction: column; gap: 5px; padding: 4px 0; border-top: 1px dashed var(--dc-border); border-bottom: 1px dashed var(--dc-border); }
.ctx-pop-row { display: flex; align-items: center; gap: 6px; font-size: 11px; color: var(--dc-text-mid, var(--dc-text)); }
.ctx-dot { width: 7px; height: 7px; border-radius: 50%; flex-shrink: 0; }
.ctx-dot.is-system { background: #8b5cf6; }
.ctx-dot.is-tools { background: #f59e0b; }
.ctx-dot.is-messages { background: #4f8cff; }
.ctx-dot.is-context { background: #14b8a6; }
.ctx-dot.is-skills { background: #ec4899; }
.ctx-row-label { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.ctx-row-val { color: var(--dc-text-dim); font-variant-numeric: tabular-nums; }
.ctx-row-pct { width: 34px; text-align: right; color: var(--dc-text-weak, var(--dc-text-dim)); font-variant-numeric: tabular-nums; }
.ctx-pop-foot { font-size: 10.5px; line-height: 1.5; color: var(--dc-text-weak, var(--dc-text-dim)); }
.ctx-pop-empty { font-size: 11.5px; color: var(--dc-text-dim); padding: 4px 0; }
.ctx-pop-btn {
  display: inline-flex; align-items: center; justify-content: center; gap: 5px;
  height: 28px; padding: 0 10px; border-radius: 7px; cursor: pointer;
  border: 1px solid var(--dc-border); background: var(--dc-bg-soft, transparent);
  color: var(--dc-text); font-size: 11.5px; font-family: inherit; font-weight: 600;
  transition: border-color .15s ease, color .15s ease, background .15s ease, opacity .15s ease;
}
.ctx-pop-btn:hover:not(:disabled) { border-color: var(--dc-primary); color: var(--dc-primary); background: var(--dc-primary-wash); }
.ctx-pop-btn:disabled { opacity: .55; cursor: default; }
.is-spin { animation: ctx-spin 1s linear infinite; }
@keyframes ctx-spin { to { transform: rotate(360deg); } }
</style>
