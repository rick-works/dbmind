<template>
  <el-dialog
    :model-value="visible"
    width="auto"
    align-center
    append-to-body
    :close-on-click-modal="false"
    class="nl-clarify-dialog"
    @update:model-value="onVisibleChange"
  >
    <template #header>
      <div class="nl-clarify-head">
        <div class="nl-clarify-title">
          <span class="nl-clarify-ic"><el-icon :size="15"><MagicStick /></el-icon></span>
          <span>{{ $t('sqlq.nl2sqlClarifyTitle') }}</span>
        </div>
        <div class="nl-clarify-origin">
          <span class="nl-clarify-origin-tag">{{ $t('sqlq.nl2sqlClarifyOrigin') }}</span>
          <span class="nl-clarify-origin-text">{{ origin }}</span>
        </div>
      </div>
    </template>

    <div class="nl-clarify-body">
      <div v-for="(item, idx) in items" :key="item.key || idx" class="nl-clarify-item">
        <div class="nl-clarify-q">
          <span class="nl-clarify-step">{{ idx + 1 }}</span>
          <div class="nl-clarify-qtext">
            <div class="nl-clarify-label">{{ item.label || $t('sqlq.nl2sqlClarifyDefaultLabel') }}</div>
            <div v-if="item.hint" class="nl-clarify-hint">{{ item.hint }}</div>
            <div v-if="item.type === 'column' && item.table" class="nl-clarify-sub">
              {{ $t('sqlq.nl2sqlClarifyTableField', { table: item.table }) }}
            </div>
          </div>
        </div>

        <div v-if="recommended(item).length" class="nl-clarify-chips">
          <button
            v-for="opt in recommended(item)"
            :key="opt"
            type="button"
            class="nl-clarify-chip"
            :class="{ 'is-on': isPicked(item, opt) }"
            @click="togglePick(item, opt)"
          >
            <el-icon v-if="isPicked(item, opt)" :size="12"><Check /></el-icon>
            <span>{{ opt }}</span>
          </button>
        </div>

        <!-- 所有问题统一形态：候选胶囊 + 可搜索下拉（允许自定义输入并回车创建） -->
        <div class="nl-clarify-control">
          <el-select
            v-model="values[item.key]"
            class="nl-clarify-select"
            :multiple="!!item.multiple"
            filterable
            allow-create
            default-first-option
            clearable
            :placeholder="placeholderOf(item)"
          >
            <el-option-group v-if="recommended(item).length" :label="$t('sqlq.nl2sqlClarifyRecommended')">
              <el-option v-for="opt in recommended(item)" :key="'r-' + opt" :label="opt" :value="opt" />
            </el-option-group>
            <el-option-group v-if="others(item).length" :label="$t('sqlq.nl2sqlClarifyAll')">
              <el-option v-for="opt in others(item)" :key="'a-' + opt" :label="opt" :value="opt" />
            </el-option-group>
          </el-select>
          <div class="nl-clarify-tip">{{ $t('sqlq.nl2sqlClarifyPickTip') }}</div>
        </div>
      </div>
    </div>

    <template #footer>
      <div class="nl-clarify-foot">
        <span class="nl-clarify-foot-hint">{{ $t('sqlq.nl2sqlClarifyFootHint') }}</span>
        <div class="nl-clarify-actions">
          <el-button @click="cancel">{{ $t('common.cancel') }}</el-button>
          <el-button type="primary" :disabled="!hasAnswer" :loading="submitting" @click="submit">
            {{ $t('sqlq.nl2sqlClarifySubmit') }}
          </el-button>
        </div>
      </div>
    </template>
  </el-dialog>
</template>

<script setup>
// AI 信息不足时的「补充信息」弹窗：表名/字段给候选胶囊 + 可搜索下拉（也支持手动输入），
// 其它问题支持自由输入；提交后父级带着答案重新请求 nl2sql。
import { ref, reactive, computed, watch } from 'vue'
import { Check, MagicStick } from '@element-plus/icons-vue'
import { t } from '../../utils/i18n'

const props = defineProps({
  visible: { type: Boolean, default: false },
  items: { type: Array, default: () => [] },
  origin: { type: String, default: '' },
  submitting: { type: Boolean, default: false }
})
const emit = defineEmits(['submit', 'cancel'])

const values = reactive({})

const initValues = () => {
  for (const key of Object.keys(values)) delete values[key]
  for (const item of props.items || []) {
    if (!item || !item.key) continue
    // 只有一个候选时默认选中，少点一次
    if (item.multiple) values[item.key] = []
    else values[item.key] = Array.isArray(item.options) && item.options.length === 1 ? String(item.options[0]) : ''
  }
}
watch(() => props.visible, (open) => { if (open) initValues() }, { immediate: true })
watch(() => props.items, () => { if (props.visible) initValues() })

/** 推荐候选（最多 8 个，用于胶囊按钮） */
const recommended = (item) => {
  const list = Array.isArray(item?.options) ? item.options : []
  return list.filter((x) => x != null && String(x).trim() !== '').slice(0, 8)
}

/** 下拉里的「全部」：其余候选项 + 全量表名/列名（去重、排除推荐项） */
const others = (item) => {
  const rec = new Set(recommended(item).map((x) => String(x).toLowerCase()))
  const seen = new Set()
  const out = []
  const push = (raw) => {
    const name = String(raw == null ? '' : raw).trim()
    if (!name) return
    const key = name.toLowerCase()
    if (rec.has(key) || seen.has(key)) return
    seen.add(key)
    out.push(name)
  }
  for (const raw of (Array.isArray(item?.options) ? item.options : [])) push(raw)
  for (const raw of (Array.isArray(item?.allOptions) ? item.allOptions : [])) push(raw)
  return out
}

const isPicked = (item, opt) => {
  const v = values[item.key]
  if (Array.isArray(v)) return v.includes(opt)
  return v === opt
}

const togglePick = (item, opt) => {
  if (item.multiple) {
    const cur = Array.isArray(values[item.key]) ? values[item.key] : []
    values[item.key] = cur.includes(opt) ? cur.filter((x) => x !== opt) : [...cur, opt]
  } else {
    values[item.key] = values[item.key] === opt ? '' : opt
  }
}

const placeholderOf = (item) => {
  if (item?.placeholder) return item.placeholder
  if (item?.type === 'table') return t('sqlq.nl2sqlClarifyTablePlaceholder')
  if (item?.type === 'column') return t('sqlq.nl2sqlClarifyColumnPlaceholder')
  if (item?.type === 'text') return t('sqlq.nl2sqlClarifyTextPlaceholder')
  return t('sqlq.nl2sqlClarifySelectPlaceholder')
}

const hasAnswer = computed(() => (props.items || []).some((item) => {
  const v = values[item?.key]
  if (Array.isArray(v)) return v.some((x) => String(x || '').trim() !== '')
  return String(v || '').trim() !== ''
}))

const splitNames = (value) => String(value || '')
  .split(/[,，、;；]/)
  .map((x) => x.trim())
  .filter(Boolean)

const submit = () => {
  if (!hasAnswer.value) return
  const answers = {}
  const tables = []
  const addTable = (name) => {
    const text = String(name || '').trim()
    if (!text) return
    if (!tables.some((x) => x.toLowerCase() === text.toLowerCase())) tables.push(text)
  }
  for (const item of props.items || []) {
    if (!item || !item.key) continue
    let v = values[item.key]
    if (Array.isArray(v)) v = v.map((x) => String(x || '').trim()).filter(Boolean)
    else v = String(v || '').trim()
    if (!v || (Array.isArray(v) && !v.length)) continue
    answers[item.key] = v
    if (item.type === 'table') {
      if (Array.isArray(v)) v.forEach((s) => splitNames(s).forEach(addTable))
      else splitNames(v).forEach(addTable)
    } else if (item.type === 'column' && item.table) {
      addTable(item.table)
    }
  }
  emit('submit', { answers, tables })
}

const cancel = () => emit('cancel')
const onVisibleChange = (v) => { if (!v) cancel() }
</script>

<style scoped>
/* 弹窗宽度随内容自适应：短问题收窄、长问题/多候选项撑开，但不超过视口 */
:global(.el-dialog.nl-clarify-dialog) {
  width: fit-content !important;
  min-width: min(520px, calc(100vw - 32px));
  max-width: min(780px, calc(100vw - 32px));
  box-sizing: border-box;
}
.nl-clarify-head { padding-right: 6px; }
.nl-clarify-title { display: flex; align-items: center; gap: 9px; font-size: 16px; font-weight: 600; color: var(--dc-text-strong); }
.nl-clarify-ic {
  width: 26px; height: 26px; border-radius: 8px; display: inline-flex; align-items: center; justify-content: center;
  color: var(--dc-on-primary); background: linear-gradient(135deg, var(--dc-primary), var(--dc-primary-deep));
  box-shadow: 0 2px 8px var(--dc-primary-glow);
}
.nl-clarify-origin {
  margin-top: 10px; display: flex; align-items: flex-start; gap: 8px;
  padding: 8px 10px; border-radius: 8px; border: 1px solid var(--dc-border);
  background: var(--dc-bg-soft, rgba(127, 127, 127, 0.08));
}
.nl-clarify-origin-tag {
  flex-shrink: 0; padding: 1px 7px; border-radius: 999px; font-size: 11px; line-height: 18px;
  color: var(--dc-primary); background: var(--dc-primary-wash); border: 1px solid var(--dc-primary-light);
}
.nl-clarify-origin-text { font-size: 13px; line-height: 1.6; color: var(--dc-text-mid); white-space: pre-wrap; word-break: break-word; }
.nl-clarify-body { display: flex; flex-direction: column; gap: 12px; max-height: 56vh; overflow-y: auto; padding: 2px 2px 4px; min-width: 0; }
.nl-clarify-item {
  border: 1px solid var(--dc-border); border-radius: 10px; padding: 12px 14px 12px;
  background: var(--dc-bg-card);
  transition: border-color .15s;
}
.nl-clarify-item:focus-within { border-color: var(--dc-primary-light); }
.nl-clarify-q { display: flex; align-items: flex-start; gap: 8px; }
.nl-clarify-step {
  flex-shrink: 0; width: 20px; height: 20px; margin-top: 1px; border-radius: 50%;
  display: inline-flex; align-items: center; justify-content: center;
  font-size: 12px; font-weight: 600; color: var(--dc-primary);
  background: var(--dc-primary-wash); border: 1px solid var(--dc-primary-light);
}
.nl-clarify-qtext { min-width: 0; flex: 1; }
.nl-clarify-label { font-size: 14px; font-weight: 600; line-height: 1.5; color: var(--dc-text); }
.nl-clarify-hint { margin-top: 2px; font-size: 12px; line-height: 1.5; color: var(--dc-text-dim); }
.nl-clarify-sub { margin-top: 3px; font-size: 12px; color: var(--dc-text-mid); }
.nl-clarify-chips { display: flex; flex-wrap: wrap; gap: 8px; margin: 10px 0 0 28px; }
.nl-clarify-chip {
  display: inline-flex; align-items: center; gap: 4px; max-width: 100%;
  padding: 4px 12px; border-radius: 999px; border: 1px solid var(--dc-border);
  background: var(--dc-bg-card); color: var(--dc-text); font-size: 13px; line-height: 1.55;
  font-family: inherit; cursor: pointer; transition: color .15s, border-color .15s, background .15s;
  overflow: hidden; text-overflow: ellipsis; white-space: nowrap;
}
.nl-clarify-chip:hover { color: var(--dc-primary); border-color: var(--dc-primary-light); background: var(--dc-primary-wash); }
.nl-clarify-chip.is-on { color: var(--dc-primary); border-color: var(--dc-primary); background: var(--dc-primary-wash); font-weight: 600; }
.nl-clarify-control { margin: 10px 0 0 28px; }
.nl-clarify-select { width: 100%; }
.nl-clarify-tip { margin-top: 6px; font-size: 12px; color: var(--dc-text-dim); }
.nl-clarify-foot { display: flex; align-items: center; justify-content: space-between; gap: 12px; }
.nl-clarify-foot-hint { font-size: 12px; color: var(--dc-text-dim); text-align: left; }
.nl-clarify-actions { display: flex; align-items: center; gap: 8px; flex-shrink: 0; }
.nl-clarify-actions .el-button + .el-button { margin-left: 0; }
</style>
