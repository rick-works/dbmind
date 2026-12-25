<template>
  <div class="ops-term-toolbar">
    <!-- 目标主机选择：全部已打开 / 仅当前 / 自定义多选 -->
    <el-popover
      v-model:visible="targetOpen"
      trigger="click"
      placement="top-start"
      :width="250"
      popper-class="ops-tb-pop"
    >
      <template #reference>
        <button type="button" class="tb-btn tb-target" :title="$t('plat.ops.tb.targetHint')">
          <el-icon><Monitor /></el-icon>
          <span>{{ targetText }}</span>
          <el-icon class="tb-caret"><ArrowDown /></el-icon>
        </button>
      </template>
      <div class="tb-target-body">
        <div class="tb-target-title">{{ $t('plat.ops.tb.targetTitle') }}</div>
        <button type="button" class="tb-target-opt" :class="{ active: prefs.targetMode === 'all' }" @click="setTargetMode('all')">
          <span>{{ $t('plat.ops.tb.targetAll', { n: hosts.length }) }}</span>
          <el-icon v-if="prefs.targetMode === 'all'"><Select /></el-icon>
        </button>
        <button type="button" class="tb-target-opt" :class="{ active: prefs.targetMode === 'selected' }" @click="setTargetMode('selected')">
          <span>{{ $t('plat.ops.tb.targetCurrent') }}</span>
          <el-icon v-if="prefs.targetMode === 'selected'"><Select /></el-icon>
        </button>
        <button type="button" class="tb-target-opt" :class="{ active: prefs.targetMode === 'custom' }" @click="setTargetMode('custom')">
          <span>{{ $t('plat.ops.tb.targetCustom') }}</span>
          <el-icon v-if="prefs.targetMode === 'custom'"><Select /></el-icon>
        </button>
        <div class="tb-sep"></div>
        <div class="tb-target-title">{{ $t('plat.ops.tb.targetPick') }}</div>
        <div class="tb-target-list">
          <label v-for="h in hosts" :key="h.id" class="tb-target-item">
            <el-checkbox
              :model-value="isCustomTarget(h.id)"
              @change="(v) => toggleCustomTarget(h.id, v)"
            >
              <span class="tb-host-name">{{ h.name }}</span>
            </el-checkbox>
            <i class="tb-dot" :class="{ 'is-on': termStatus[h.id] === 'open' }"></i>
          </label>
          <div v-if="!hosts.length" class="tb-empty-mini">{{ $t('plat.ops.tb.noOpenHost') }}</div>
        </div>
      </div>
    </el-popover>

    <!-- 命令输入框 + 快捷指令 / 历史命令弹出层 -->
    <div class="tb-input-wrap">
      <el-input
        ref="cmdInput"
        v-model="cmd"
        size="small"
        class="tb-input"
        :placeholder="$t('plat.ops.tb.placeholder')"
        @keyup.enter="execute"
      >
        <template #prefix><el-icon><Promotion /></el-icon></template>
        <template #suffix>
          <span class="tb-suffix-group" @click.stop>
            <el-popover
              v-model:visible="quickOpen"
              trigger="click"
              placement="top-start"
              :width="470"
              popper-class="ops-tb-pop"
            >
              <template #reference>
                <button type="button" class="tb-suffix-btn" :title="$t('plat.ops.tb.quick')">
                  <el-icon><Lightning /></el-icon>
                </button>
              </template>
              <div class="tb-pop">
                <div class="tb-pop-head">
                  <b>{{ $t('plat.ops.tb.quick') }}</b>
                  <div class="tb-pop-head-actions">
                    <el-button link type="primary" size="small" @click="openManager()">
                      {{ $t('plat.ops.tb.manage') }}
                    </el-button>
                    <el-button link size="small" @click="quickOpen = false">
                      <el-icon><Close /></el-icon>
                    </el-button>
                  </div>
                </div>
                <div class="tb-pop-filters">
                  <el-input v-model="quickSearch" size="small" clearable :prefix-icon="Search" :placeholder="$t('plat.ops.tb.searchQuick')" />
                  <div class="tb-cats">
                    <button
                      v-for="c in categoryList"
                      :key="c"
                      type="button"
                      class="tb-cat"
                      :class="{ active: quickCat === c }"
                      @click="quickCat = c"
                    >{{ $t('plat.ops.tb.cat.' + c) }}</button>
                  </div>
                </div>
                <div class="tb-pop-list">
                  <div v-for="q in filteredQuicks" :key="q.id" class="tb-quick-row" @click="pickQuick(q, false)">
                    <el-icon v-if="q.fav" class="tb-fav-star"><Star /></el-icon>
                    <div class="tb-quick-main">
                      <div class="tb-quick-name">{{ quickName(q) }}</div>
                      <div class="tb-quick-cmd" :title="renderForSelected(q.cmd)">{{ renderForSelected(q.cmd) }}</div>
                    </div>
                    <el-tooltip :content="$t('plat.ops.tb.runNow')" placement="top">
                      <button type="button" class="tb-row-run" @click.stop="pickQuick(q, true)">
                        <el-icon><VideoPlay /></el-icon>
                      </button>
                    </el-tooltip>
                  </div>
                  <div v-if="!filteredQuicks.length" class="tb-empty">{{ $t('plat.ops.tb.noQuick') }}</div>
                </div>
                <div class="tb-pop-foot">{{ $t('plat.ops.tb.quickHint') }}</div>
              </div>
            </el-popover>
            <el-popover
              v-model:visible="historyOpen"
              trigger="click"
              placement="top-start"
              :width="470"
              popper-class="ops-tb-pop"
            >
              <template #reference>
                <button type="button" class="tb-suffix-btn" :title="$t('plat.ops.tb.history')">
                  <el-icon><Clock /></el-icon>
                </button>
              </template>
              <div class="tb-pop">
                <div class="tb-pop-head">
                  <b>{{ $t('plat.ops.tb.history') }}</b>
                  <div class="tb-pop-head-actions">
                    <el-button link type="primary" size="small" @click="openHistoryDrawer()">
                      {{ $t('plat.ops.tb.viewAll') }}
                    </el-button>
                    <el-button link size="small" @click="historyOpen = false">
                      <el-icon><Close /></el-icon>
                    </el-button>
                  </div>
                </div>
                <div class="tb-pop-filters">
                  <el-input v-model="historySearch" size="small" clearable :prefix-icon="Search" :placeholder="$t('plat.ops.tb.searchHistory')" />
                </div>
                <div class="tb-pop-list">
                  <div v-for="h in filteredHistory" :key="h.at" class="tb-quick-row" @click="pickHistory(h, false)">
                    <div class="tb-quick-main">
                      <div class="tb-quick-cmd tb-hist-cmd">{{ h.cmd }}</div>
                      <div class="tb-hist-meta">
                        <span>{{ formatTime(h.at) }}</span>
                        <span v-if="h.host">{{ h.host }}</span>
                      </div>
                    </div>
                    <el-tooltip :content="$t('plat.ops.tb.runNow')" placement="top">
                      <button type="button" class="tb-row-run" @click.stop="pickHistory(h, true)">
                        <el-icon><VideoPlay /></el-icon>
                      </button>
                    </el-tooltip>
                  </div>
                  <div v-if="!filteredHistory.length" class="tb-empty">{{ $t('plat.ops.tb.noHistory') }}</div>
                </div>
              </div>
            </el-popover>
          </span>
        </template>
      </el-input>
    </div>

    <!-- 执行：直接把命令自动输入到目标主机的终端里运行，无弹窗 -->
    <el-button type="primary" size="small" class="tb-run" :disabled="!cmd.trim() || !hosts.length" @click="execute">
      <el-icon><VideoPlay /></el-icon>{{ $t('plat.ops.tb.run') }}
    </el-button>

    <span class="tb-divider"></span>

    <!-- 同步输入：在一个终端敲击键盘时同步广播到所有已打开终端 -->
    <el-tooltip :content="$t('plat.ops.tb.syncHint')" placement="top">
      <button
        type="button"
        class="tb-btn tb-icon tb-toggle"
        :class="{ active: prefs.syncInput, 'is-warn': prefs.syncInput && hosts.length > 1 }"
        @click="toggleSync"
      >
        <el-icon><Connection /></el-icon>
      </button>
    </el-tooltip>

    <el-tooltip :content="$t('plat.ops.tb.manage')" placement="top">
      <button type="button" class="tb-btn tb-icon" @click="openManager()"><el-icon><Setting /></el-icon></button>
    </el-tooltip>
    <el-tooltip :content="$t('plat.ops.tb.history')" placement="top">
      <button type="button" class="tb-btn tb-icon" @click="openHistoryDrawer()"><el-icon><Clock /></el-icon></button>
    </el-tooltip>

    <!-- 快捷指令管理弹窗 -->
    <el-dialog
      v-model="managerOpen"
      :title="$t('plat.ops.tb.manage')"
      width="720px"
      append-to-body
      destroy-on-close
      class="ops-tb-dialog"
    >
      <el-tabs v-model="managerTab">
        <el-tab-pane :label="$t('plat.ops.tb.tabBuiltin')" name="builtin">
          <div class="tb-mgr-tip">{{ $t('plat.ops.tb.builtinTip') }}</div>
          <div class="tb-mgr-list">
            <div v-for="q in allBuiltins" :key="q.id" class="tb-mgr-row">
              <el-checkbox
                :model-value="!prefs.hiddenBuiltins.includes(q.id)"
                @change="(v) => toggleBuiltin(q.id, v)"
              />
              <span class="tb-mgr-cat">{{ $t('plat.ops.tb.cat.' + q.category) }}</span>
              <div class="tb-mgr-body">
                <div class="tb-mgr-name">{{ quickName(q) }}</div>
                <div class="tb-mgr-cmd">{{ q.cmd }}</div>
              </div>
              <el-tooltip :content="$t('plat.ops.tb.fav')" placement="top">
                <button type="button" class="tb-row-icon" :class="{ 'is-on': q.fav }" @click="toggleFav(q.id)">
                  <el-icon><Star /></el-icon>
                </button>
              </el-tooltip>
            </div>
          </div>
        </el-tab-pane>
        <el-tab-pane :label="$t('plat.ops.tb.tabCustom')" name="custom">
          <div class="tb-mgr-head">
            <div class="tb-mgr-tip">{{ $t('plat.ops.tb.customTip') }}</div>
            <el-button type="primary" size="small" @click="startAddQuick">
              <el-icon><Plus /></el-icon>{{ $t('plat.ops.tb.addQuick') }}
            </el-button>
          </div>
          <div v-if="showForm" class="tb-form">
            <div class="tb-form-title">{{ editingQuickId ? $t('plat.ops.tb.editQuick') : $t('plat.ops.tb.addQuick') }}</div>
            <div class="tb-form-row">
              <label>{{ $t('plat.ops.tb.fieldName') }}</label>
              <el-input v-model="form.name" size="small" :placeholder="$t('plat.ops.tb.fieldNamePh')" />
            </div>
            <div class="tb-form-row">
              <label>{{ $t('plat.ops.tb.fieldCmd') }}</label>
              <el-input v-model="form.cmd" size="small" type="textarea" :rows="3" :placeholder="$t('plat.ops.tb.fieldCmdPh')" />
            </div>
            <div class="tb-form-opts">
              <el-checkbox v-model="form.fav">{{ $t('plat.ops.tb.fav') }}</el-checkbox>
              <span class="tb-form-vars">{{ $t('plat.ops.tb.varsHint') }}</span>
            </div>
            <div class="tb-form-actions">
              <el-button size="small" @click="showForm = false">{{ $t('common.cancel') }}</el-button>
              <el-button type="primary" size="small" :disabled="!form.name.trim() || !form.cmd.trim()" @click="saveQuick">{{ $t('common.save') }}</el-button>
            </div>
          </div>
          <div class="tb-mgr-list">
            <div v-for="q in prefs.quicks" :key="q.id" class="tb-mgr-row">
              <el-icon v-if="q.fav" class="tb-fav-star"><Star /></el-icon>
              <div class="tb-mgr-body">
                <div class="tb-mgr-name">{{ quickName(q) }}</div>
                <div class="tb-mgr-cmd">{{ q.cmd }}</div>
              </div>
              <button type="button" class="tb-row-icon" :title="$t('plat.ops.tb.fav')" @click="toggleFav(q.id)">
                <el-icon><Star /></el-icon>
              </button>
              <button type="button" class="tb-row-icon" :title="$t('common.edit')" @click="startEditQuick(q)">
                <el-icon><EditPen /></el-icon>
              </button>
              <button type="button" class="tb-row-icon is-del" :title="$t('common.delete')" @click="deleteQuick(q.id)">
                <el-icon><Delete /></el-icon>
              </button>
            </div>
            <div v-if="!prefs.quicks.length" class="tb-empty">{{ $t('plat.ops.tb.noCustom') }}</div>
          </div>
        </el-tab-pane>
        <el-tab-pane :label="$t('plat.ops.tb.tabOptions')" name="options">
          <div class="tb-options">
            <div class="tb-opt-row">
              <div>
                <div class="tb-opt-name">{{ $t('plat.ops.tb.optRestore') }}</div>
                <div class="tb-opt-desc">{{ $t('plat.ops.tb.optRestoreTip') }}</div>
              </div>
              <el-button size="small" @click="restoreBuiltins">{{ $t('plat.ops.tb.restore') }}</el-button>
            </div>
          </div>
        </el-tab-pane>
      </el-tabs>
    </el-dialog>

    <!-- 历史命令抽屉 -->
    <el-drawer
      v-model="historyDrawerOpen"
      :title="$t('plat.ops.tb.history')"
      size="440px"
      append-to-body
      class="ops-tb-drawer"
    >
      <div class="tb-drawer-tools">
        <el-input v-model="historySearch" size="small" clearable :prefix-icon="Search" :placeholder="$t('plat.ops.tb.searchHistory')" />
        <el-popconfirm :title="$t('plat.ops.tb.clearHistoryConfirm')" @confirm="clearAllHistory">
          <template #reference>
            <el-button type="danger" plain size="small" :disabled="!historyRows.length">
              <el-icon><Delete /></el-icon>{{ $t('plat.ops.tb.clearHistory') }}
            </el-button>
          </template>
        </el-popconfirm>
      </div>
      <div class="tb-drawer-list">
        <div v-for="h in historyRows" :key="h.at" class="tb-hist-row">
          <div class="tb-hist-top">
            <span class="tb-hist-time">{{ formatTime(h.at) }}</span>
            <span v-if="h.host" class="tb-hist-host">{{ h.host }}</span>
            <span class="tb-hist-spacer"></span>
            <button type="button" class="tb-row-icon" :title="$t('plat.ops.tb.runNow')" @click="pickHistory(h, true)"><el-icon><VideoPlay /></el-icon></button>
            <button type="button" class="tb-row-icon is-del" :title="$t('common.delete')" @click="removeHistory(h.at)"><el-icon><Delete /></el-icon></button>
          </div>
          <pre class="tb-hist-pre" @click="pickHistory(h, false)">{{ h.cmd }}</pre>
        </div>
        <div v-if="!historyRows.length" class="tb-empty">{{ $t('plat.ops.tb.noHistory') }}</div>
      </div>
    </el-drawer>
  </div>
</template>

<script setup>
import { computed, nextTick, reactive, ref } from 'vue'
import { ElMessage } from 'element-plus'
import {
  ArrowDown, Clock, Close, Connection, Delete, EditPen, Lightning, Monitor,
  Plus, Promotion, Search, Select, Setting, Star, VideoPlay
} from '@element-plus/icons-vue'
import { t } from '../../utils/i18n'
import {
  BUILTIN_QUICK_COMMANDS, OPS_TOOLBAR_CATEGORIES, addToolbarHistory,
  clearToolbarHistory, opsToolbarPrefs, quickDisplayName,
  removeToolbarHistory, renderQuickCommand, saveOpsToolbarSettings
} from '../../utils/opsToolbar'

const props = defineProps({
  hosts: { type: Array, default: () => [] },
  selectedHostId: { type: String, default: '' },
  termStatus: { type: Object, default: () => ({}) }
})
const emit = defineEmits(['run-pty'])

const prefs = opsToolbarPrefs
const cmd = ref('')
const cmdInput = ref(null)
const targetOpen = ref(false)
const quickOpen = ref(false)
const historyOpen = ref(false)
const quickSearch = ref('')
const historySearch = ref('')
const quickCat = ref('all')
const managerOpen = ref(false)
const managerTab = ref('builtin')
const historyDrawerOpen = ref(false)
const showForm = ref(false)
const editingQuickId = ref('')
const form = reactive({ name: '', cmd: '', fav: true })

const patch = (data) => saveOpsToolbarSettings({ ...prefs.value, ...data })

const selectedHost = computed(() =>
  props.hosts.find((h) => h.id === props.selectedHostId) || props.hosts[0] || null)

const isCustomTarget = (id) => prefs.value.customTargets.includes(id)
const setTargetMode = (mode) => { patch({ targetMode: mode }); targetOpen.value = false }
const toggleCustomTarget = (id, checked) => {
  const set = new Set(prefs.value.customTargets)
  if (checked) set.add(id)
  else set.delete(id)
  patch({ customTargets: Array.from(set), targetMode: 'custom' })
}
const targetIds = computed(() => {
  const ids = props.hosts.map((h) => h.id)
  if (!ids.length) return []
  const mode = prefs.value.targetMode
  if (mode === 'selected') return props.selectedHostId && ids.includes(props.selectedHostId) ? [props.selectedHostId] : [ids[0]]
  // 自选模式一个都没勾时返回空集，绝不能回退成「全部主机」导致误批量执行
  if (mode === 'custom') return prefs.value.customTargets.filter((id) => ids.includes(id))
  return ids
})
const targetText = computed(() => {
  const n = targetIds.value.length
  if (prefs.value.targetMode === 'selected') return selectedHost.value?.name || t('plat.ops.tb.targetCurrent')
  if (prefs.value.targetMode === 'custom') return t('plat.ops.tb.targetCustomN', { n })
  return t('plat.ops.tb.targetAll', { n })
})
const toggleSync = () => {
  const next = !prefs.value.syncInput
  patch({ syncInput: next })
  if (next && props.hosts.length < 2) ElMessage.info(t('plat.ops.tb.syncOneHost'))
}

const categoryList = computed(() => ['all', ...OPS_TOOLBAR_CATEGORIES])
const allBuiltins = computed(() =>
  BUILTIN_QUICK_COMMANDS.map((q) => ({
    ...q,
    fav: prefs.value.favs.includes(q.id),
    hidden: prefs.value.hiddenBuiltins.includes(q.id)
  })))
const quickName = (q) => quickDisplayName(q, t)
const renderForSelected = (raw) => renderQuickCommand(raw, selectedHost.value)
const filteredQuicks = computed(() => {
  const kw = quickSearch.value.trim().toLowerCase()
  const cat = quickCat.value
  const custom = prefs.value.quicks
  const builtins = allBuiltins.value.filter((q) => !q.hidden)
  let items
  if (cat === 'custom') items = custom.slice()
  else if (cat === 'all') items = [...custom, ...builtins].sort((a, b) => Number(!!b.fav) - Number(!!a.fav))
  else items = builtins.filter((q) => q.category === cat)
  if (!kw) return items
  return items.filter((q) =>
    quickName(q).toLowerCase().includes(kw) || q.cmd.toLowerCase().includes(kw))
})

const pickQuick = (q, runNow) => {
  cmd.value = renderForSelected(q.cmd)
  quickOpen.value = false
  if (runNow) execute()
  else nextTick(() => cmdInput.value?.focus?.())
}

const formatTime = (ms) => {
  if (!ms) return ''
  const d = new Date(ms)
  const p = (n) => String(n).padStart(2, '0')
  return `${p(d.getMonth() + 1)}-${p(d.getDate())} ${p(d.getHours())}:${p(d.getMinutes())}:${p(d.getSeconds())}`
}
const filteredHistory = computed(() => {
  const kw = historySearch.value.trim().toLowerCase()
  const rows = prefs.value.history
  return kw ? rows.filter((h) => h.cmd.toLowerCase().includes(kw) || (h.host || '').toLowerCase().includes(kw)) : rows
})
const historyRows = filteredHistory
const pickHistory = (h, runNow) => {
  cmd.value = h.cmd
  historyOpen.value = false
  if (runNow) execute()
  else nextTick(() => cmdInput.value?.focus?.())
}
const removeHistory = (at) => removeToolbarHistory(at)
const clearAllHistory = () => clearToolbarHistory()

/** 直接把命令自动输入到目标主机的终端并执行，不弹任何确认/结果弹窗 */
const execute = () => {
  const line = cmd.value.trim()
  if (!line) return
  const ids = targetIds.value
  if (!ids.length) {
    ElMessage.warning(t(prefs.value.targetMode === 'custom' ? 'plat.ops.tb.noCustomTarget' : 'plat.ops.tb.noOpenHost'))
    return
  }
  addToolbarHistory(line, { host: selectedHost.value?.name || '', scope: 'pty' })
  emit('run-pty', { command: line, targetIds: ids })
  cmd.value = ''
  nextTick(() => cmdInput.value?.focus?.())
}

// ---------- 快捷指令管理
const openManager = () => { quickOpen.value = false; showForm.value = false; managerOpen.value = true }
const toggleBuiltin = (id, enabled) => {
  const set = new Set(prefs.value.hiddenBuiltins)
  if (enabled) set.delete(id)
  else set.add(id)
  patch({ hiddenBuiltins: Array.from(set) })
}
const toggleFav = (id) => {
  const set = new Set(prefs.value.favs)
  if (set.has(id)) set.delete(id)
  else set.add(id)
  patch({ favs: Array.from(set) })
}
const startAddQuick = () => {
  editingQuickId.value = ''
  Object.assign(form, { name: '', cmd: '', fav: true })
  showForm.value = true
}
const startEditQuick = (q) => {
  editingQuickId.value = q.id
  Object.assign(form, { name: q.name, cmd: q.cmd, fav: !!q.fav })
  showForm.value = true
}
const saveQuick = () => {
  const name = form.name.trim().slice(0, 80)
  const cmdLine = form.cmd.trim().slice(0, 4000)
  if (!name || !cmdLine) return
  const list = prefs.value.quicks.slice()
  if (editingQuickId.value) {
    const idx = list.findIndex((q) => q.id === editingQuickId.value)
    if (idx !== -1) list[idx] = { ...list[idx], name, cmd: cmdLine, fav: form.fav }
  } else {
    list.push({ id: `q-${Date.now()}-${Math.random().toString(36).slice(2, 6)}`, name, cmd: cmdLine, fav: form.fav, builtin: false, category: 'custom' })
  }
  patch({ quicks: list })
  showForm.value = false
}
const deleteQuick = (id) => patch({ quicks: prefs.value.quicks.filter((q) => q.id !== id) })
const restoreBuiltins = () => {
  patch({ hiddenBuiltins: [], favs: [] })
  ElMessage.success(t('plat.ops.tb.restored'))
}
const openHistoryDrawer = () => { historyOpen.value = false; historyDrawerOpen.value = true }
</script>

<style scoped>
.ops-term-toolbar {
  flex-shrink: 0;
  height: 38px;
  min-height: 38px;
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 0 10px;
  background: var(--dc-bg-soft);
  border-top: 1px solid var(--dc-border);
}
.tb-btn {
  display: inline-flex; align-items: center; gap: 5px; height: 26px; padding: 0 8px;
  border: 1px solid transparent; border-radius: 5px; background: transparent;
  color: var(--dc-text-dim); font-family: inherit; font-size: 12px; cursor: pointer; white-space: nowrap;
  flex-shrink: 0;
  transition: background .15s, color .15s, border-color .15s;
}
.tb-btn:hover { background: var(--dc-bg-hover); color: var(--dc-text-strong); }
.tb-btn.active { background: var(--dc-primary-wash); color: var(--dc-primary); border-color: var(--dc-primary-light); }
.tb-btn.is-warn { color: #eab308; border-color: rgba(234, 179, 8, .45); }
.tb-btn .el-icon { font-size: 13px; }
.tb-icon { width: 26px; padding: 0; justify-content: center; }
.tb-caret { font-size: 10px !important; margin-left: 2px; }
.tb-target { max-width: 190px; border-color: var(--dc-border); background: var(--dc-bg-input); }
.tb-target span { overflow: hidden; text-overflow: ellipsis; }
.tb-input-wrap { flex: 1; min-width: 120px; }
.tb-input :deep(.el-input__wrapper) { background: var(--dc-bg-input); box-shadow: 0 0 0 1px var(--dc-border) inset; padding-right: 2px; }
.tb-input :deep(.el-input__inner) { font-family: ui-monospace, SFMono-Regular, Consolas, Menlo, monospace; font-size: 12px; }
.tb-input :deep(.el-input__prefix) { color: var(--dc-text-weak); }
.tb-suffix-group { display: inline-flex; align-items: center; gap: 1px; }
.tb-suffix-btn {
  display: inline-flex; align-items: center; justify-content: center; width: 22px; height: 22px;
  border: none; border-radius: 4px; background: transparent; color: var(--dc-text-dim); cursor: pointer;
}
.tb-suffix-btn:hover { background: var(--dc-bg-hover); color: var(--dc-primary); }
.tb-suffix-btn .el-icon { font-size: 13px; }
.tb-run { height: 26px; padding: 0 10px; font-size: 12px; flex-shrink: 0; }
.tb-divider { width: 1px; height: 16px; background: var(--dc-border); flex-shrink: 0; margin: 0 2px; }

/* 弹出层 */
.tb-target-body { display: flex; flex-direction: column; gap: 2px; }
.tb-target-title { font-size: 11px; color: var(--dc-text-weak); padding: 2px 6px 4px; }
.tb-target-opt {
  display: flex; align-items: center; justify-content: space-between; width: 100%;
  padding: 6px 8px; border: none; border-radius: 4px; background: transparent;
  color: var(--dc-text); font-family: inherit; font-size: 12px; cursor: pointer; text-align: left;
}
.tb-target-opt:hover { background: var(--dc-bg-hover); }
.tb-target-opt.active { color: var(--dc-primary); background: var(--dc-primary-wash); }
.tb-sep { height: 1px; background: var(--dc-border); margin: 4px 0; }
.tb-target-list { max-height: 220px; overflow: auto; }
.tb-target-item { display: flex; align-items: center; justify-content: space-between; padding: 3px 8px; font-size: 12px; }
.tb-target-item:hover { background: var(--dc-bg-hover); }
.tb-target-item :deep(.el-checkbox__label) { padding-left: 5px; }
.tb-host-name { max-width: 165px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.tb-dot { width: 6px; height: 6px; border-radius: 50%; background: var(--dc-text-weak); }
.tb-dot.is-on { background: #4ade80; }
.tb-pop { display: flex; flex-direction: column; gap: 8px; }
.tb-pop-head { display: flex; align-items: center; justify-content: space-between; font-size: 13px; }
.tb-pop-head-actions { display: inline-flex; align-items: center; gap: 4px; }
.tb-pop-filters { display: flex; flex-direction: column; gap: 6px; }
.tb-cats { display: flex; flex-wrap: wrap; gap: 4px; }
.tb-cat {
  padding: 2px 8px; border: 1px solid var(--dc-border); border-radius: 10px;
  background: transparent; color: var(--dc-text-dim); font-family: inherit; font-size: 11px; cursor: pointer;
}
.tb-cat:hover, .tb-cat.active { background: var(--dc-primary-wash); color: var(--dc-primary); border-color: var(--dc-primary-light); }
.tb-pop-list { max-height: 300px; overflow: auto; display: flex; flex-direction: column; gap: 2px; }
.tb-quick-row {
  display: flex; align-items: center; gap: 8px; padding: 6px 8px; border-radius: 5px;
  cursor: pointer; transition: background .12s;
}
.tb-quick-row:hover { background: var(--dc-bg-hover); }
.tb-quick-main { flex: 1; min-width: 0; }
.tb-quick-name { font-size: 12px; font-weight: 600; color: var(--dc-text-strong); }
.tb-quick-cmd, .tb-hist-cmd {
  font-family: ui-monospace, SFMono-Regular, Consolas, Menlo, monospace;
  font-size: 11px; color: var(--dc-text-dim); overflow: hidden; text-overflow: ellipsis; white-space: nowrap;
}
.tb-hist-cmd { color: var(--dc-text); font-size: 12px; }
.tb-row-run, .tb-row-icon {
  display: inline-flex; align-items: center; justify-content: center; flex-shrink: 0;
  width: 22px; height: 22px; border: none; border-radius: 4px;
  background: transparent; color: var(--dc-text-dim); cursor: pointer;
}
.tb-row-run:hover, .tb-row-icon:hover { background: var(--dc-primary-wash); color: var(--dc-primary); }
.tb-row-icon.is-on { color: #eab308; }
.tb-row-icon.is-del:hover { background: rgba(248, 113, 113, .15); color: #f87171; }
.tb-row-icon .el-icon, .tb-row-run .el-icon { font-size: 12px; }
.tb-fav-star { color: #eab308; font-size: 12px; flex-shrink: 0; }
.tb-hist-meta { display: flex; gap: 8px; margin-top: 2px; font-size: 10px; color: var(--dc-text-weak); }
.tb-pop-foot { font-size: 11px; color: var(--dc-text-weak); border-top: 1px solid var(--dc-border); padding-top: 6px; }
.tb-empty, .tb-empty-mini { padding: 18px 8px; text-align: center; font-size: 12px; color: var(--dc-text-weak); }
.tb-empty-mini { padding: 6px; }

/* 管理弹窗 */
.tb-mgr-tip { font-size: 12px; color: var(--dc-text-dim); margin-bottom: 8px; }
.tb-mgr-head { display: flex; align-items: center; justify-content: space-between; gap: 10px; }
.tb-mgr-list { max-height: 380px; overflow: auto; display: flex; flex-direction: column; gap: 4px; }
.tb-mgr-row {
  display: flex; align-items: center; gap: 8px; padding: 7px 8px; border: 1px solid var(--dc-border);
  border-radius: 6px; background: var(--dc-bg-input);
}
.tb-mgr-cat { font-size: 11px; color: var(--dc-text-weak); min-width: 52px; }
.tb-mgr-body { flex: 1; min-width: 0; }
.tb-mgr-name { font-size: 12px; font-weight: 600; color: var(--dc-text-strong); }
.tb-mgr-cmd {
  font-family: ui-monospace, SFMono-Regular, Consolas, Menlo, monospace;
  font-size: 11px; color: var(--dc-text-dim); overflow: hidden; text-overflow: ellipsis; white-space: nowrap;
}
.tb-form { border: 1px solid var(--dc-primary-light); border-radius: 6px; padding: 10px; margin-bottom: 10px; background: var(--dc-bg-soft); }
.tb-form-title { font-size: 12px; font-weight: 600; margin-bottom: 8px; }
.tb-form-row { display: flex; align-items: flex-start; gap: 8px; margin-bottom: 8px; }
.tb-form-row label { width: 64px; flex-shrink: 0; font-size: 12px; color: var(--dc-text-dim); padding-top: 5px; }
.tb-form-row :deep(.el-textarea__inner) { font-family: ui-monospace, SFMono-Regular, Consolas, Menlo, monospace; font-size: 12px; }
.tb-form-opts { display: flex; align-items: center; gap: 16px; font-size: 12px; }
.tb-form-vars { color: var(--dc-text-weak); font-size: 11px; }
.tb-form-actions { display: flex; justify-content: flex-end; gap: 6px; margin-top: 10px; }
.tb-options { display: flex; flex-direction: column; gap: 4px; }
.tb-opt-row {
  display: flex; align-items: center; justify-content: space-between; gap: 16px;
  padding: 12px 4px; border-bottom: 1px solid var(--dc-border);
}
.tb-opt-name { font-size: 13px; font-weight: 600; }
.tb-opt-desc { font-size: 11px; color: var(--dc-text-dim); margin-top: 3px; }

/* 历史抽屉 */
.tb-drawer-tools { display: flex; gap: 8px; margin-bottom: 10px; }
.tb-drawer-list { flex: 1; overflow: auto; display: flex; flex-direction: column; gap: 6px; }
.tb-hist-row { border: 1px solid var(--dc-border); border-radius: 6px; padding: 7px 9px; background: var(--dc-bg-input); }
.tb-hist-top { display: flex; align-items: center; gap: 8px; font-size: 11px; color: var(--dc-text-weak); }
.tb-hist-host { padding: 1px 6px; border-radius: 4px; background: var(--dc-bg-hover); }
.tb-hist-spacer { flex: 1; }
.tb-hist-pre {
  margin: 6px 0 0; font-family: ui-monospace, SFMono-Regular, Consolas, Menlo, monospace;
  font-size: 12px; color: var(--dc-text); white-space: pre-wrap; word-break: break-all; cursor: pointer;
}
.tb-hist-pre:hover { color: var(--dc-primary); }
</style>

<style>
.ops-tb-pop.el-popover { padding: 10px; }
.ops-tb-dialog .el-dialog__body { padding-top: 8px; }
</style>
