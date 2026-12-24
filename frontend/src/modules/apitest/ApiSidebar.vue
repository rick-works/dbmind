<template>
  <div ref="wrapRef" class="side-area api-sidebar" @contextmenu="onAreaCtx">
    <div v-show="mode === 'tree'" class="tree-view">
      <div class="tree-tools">
        <el-input
          v-model="search"
          clearable
          :prefix-icon="Search"
          class="tree-search"
          :placeholder="$t('apitest.searchPlaceholder')"
          spellcheck="false"
        />
        <el-tooltip :content="$t('apitest.newRequest')" placement="bottom">
          <button type="button" class="tree-tool tree-tool-new" @click="createRequestIn('')">
            <el-icon><Plus /></el-icon>
          </button>
        </el-tooltip>
        <el-tooltip :content="$t('apitest.newFolder')" placement="bottom">
          <button type="button" class="tree-tool tree-tool-folder" @click="createFolderIn('')">
            <el-icon><FolderAdd /></el-icon>
          </button>
        </el-tooltip>
        <el-tooltip :content="$t('plat.collapseSide')" placement="bottom">
          <button type="button" class="tree-tool" @click="emit('collapse')">
            <el-icon><Fold /></el-icon>
          </button>
        </el-tooltip>
      </div>

      <div class="side-tree">
        <el-tree
          ref="treeRef"
          :data="filteredTree"
          :props="{ label: 'name', children: 'children' }"
          node-key="id"
          :default-expanded-keys="apiState.expanded"
          :expand-on-click-node="false"
          highlight-current
          class="dc-tree"
          @node-click="onNodeClick"
          @node-expand="onNodeExpand"
          @node-collapse="onNodeCollapse"
          @node-contextmenu="onNodeContextMenu"
        >
          <template #default="{ node, data }">
            <span
              class="tree-node"
              :class="{
                'is-folder': data.kind === 'folder',
                'is-request': data.kind === 'request',
                'is-dragging': dragId && dragId === data.id,
                'is-drop': dropId && dropId === data.id
              }"
              :draggable="data.kind === 'request' && !renamingId"
              @dragstart="onDragStart($event, data)"
              @dragend="onDragEnd"
              @dragover="onDragOver($event, data)"
              @dragleave="onDragLeave($event, data)"
              @drop="onDrop($event, data)"
            >
              <el-icon
                v-if="data.kind === 'folder'"
                class="tree-arrow"
                :class="{ 'tree-arrow-expanded': node.expanded }"
                @click.stop="toggleNode(node)"
              ><ArrowRight /></el-icon>
              <span v-else class="tree-arrow-spacer"></span>
              <el-icon v-if="data.kind === 'folder'" class="tree-icon" color="var(--dc-text-dim)">
                <FolderOpened v-if="node.expanded" /><Folder v-else />
              </el-icon>
              <span v-else class="method-tag" :data-method="data.method">{{ data.method }}</span>
              <el-input
                v-if="renamingId === data.id"
                v-model="renameDraft"
                size="small"
                class="tree-rename-input"
                @click.stop
                @keyup.enter="commitRename"
                @keyup.esc="cancelRename"
                @blur="commitRename"
              />
              <span
                v-else
                class="node-label"
                :class="{ 'env-folder-label': data.kind === 'folder' }"
              >{{ data.name }}</span>
              <span v-if="data.kind === 'folder'" class="env-count">{{ (data.children || []).length }}</span>
            </span>
          </template>
          <template #empty>
            <div class="tree-empty">{{ $t('apitest.empty') }}</div>
          </template>
        </el-tree>
      </div>
    </div>

    <!-- 抓包面板常驻挂载（v-show 切换）：「抓包」菜单项的记录数徽标在其它模式下也能实时更新 -->
    <CapturePanel
      v-show="mode === 'capture'"
      @open="(req) => emit('open', req)"
      @count="onCaptureCount"
      @detail="onCaptureDetail"
    />

    <HistoryPanel
      v-show="mode === 'history'"
      @open="(req) => emit('open', req)"
    />

    <CaptureDetailDialog
      v-model="detailOpen"
      :entry="detailEntry"
      @import="onDetailImport"
    />

    <ul
      v-if="mode === 'tree' && ctx.show"
      class="tree-ctx-menu"
      :style="{ left: ctx.x + 'px', top: ctx.y + 'px' }"
      @click.stop
      @contextmenu.prevent
    >
      <template v-if="ctx.kind === 'folder'">
        <li class="ctx-item ctx-run" @click="ctxRunFolder">
          <el-icon><VideoPlay /></el-icon><span>{{ $t('apitest.runFolder') }}</span>
        </li>
        <li class="divider" />
        <li class="ctx-item" @click="ctxNewRequest">
          <el-icon><Plus /></el-icon><span>{{ $t('apitest.newRequest') }}</span>
        </li>
        <li class="ctx-item" @click="ctxNewFolder">
          <el-icon><FolderAdd /></el-icon><span>{{ $t('apitest.newFolder') }}</span>
        </li>
        <li class="divider" />
        <li class="ctx-item" @click="ctxRename">
          <el-icon><Edit /></el-icon><span>{{ $t('apitest.rename') }}</span>
        </li>
        <li class="ctx-item danger" @click="ctxDelete">
          <el-icon><Delete /></el-icon><span>{{ $t('apitest.delete') }}</span>
        </li>
      </template>
      <template v-else-if="ctx.kind === 'request'">
        <li class="ctx-item" @click="ctxOpen">
          <el-icon><Document /></el-icon><span>{{ $t('apitest.open') }}</span>
        </li>
        <li class="ctx-item" @click="ctxDuplicate">
          <el-icon><CopyDocument /></el-icon><span>{{ $t('apitest.duplicate') }}</span>
        </li>
        <li class="ctx-item" @click="ctxCopyCurl">
          <el-icon><CopyDocument /></el-icon><span>{{ $t('apitest.copyCurl') }}</span>
        </li>
        <li class="divider" />
        <li class="ctx-item" @click="ctxRename">
          <el-icon><Edit /></el-icon><span>{{ $t('apitest.rename') }}</span>
        </li>
        <li class="ctx-item danger" @click="ctxDelete">
          <el-icon><Delete /></el-icon><span>{{ $t('apitest.delete') }}</span>
        </li>
      </template>
      <template v-else>
        <li class="ctx-item" @click="ctxNewRequest">
          <el-icon><Plus /></el-icon><span>{{ $t('apitest.newRequest') }}</span>
        </li>
        <li class="ctx-item" @click="ctxNewFolder">
          <el-icon><FolderAdd /></el-icon><span>{{ $t('apitest.newFolder') }}</span>
        </li>
        <li class="divider" />
        <li class="ctx-item" @click="ctxRunAll">
          <el-icon><VideoPlay /></el-icon><span>{{ $t('apitest.runAll') }}</span>
        </li>
      </template>
    </ul>
  </div>
</template>

<script setup>
import { computed, nextTick, onBeforeUnmount, onMounted, reactive, ref, watch } from 'vue'
import { ElMessage, ElMessageBox } from 'element-plus'
import {
  Search, Plus, FolderAdd, Fold, ArrowRight, Folder, FolderOpened,
  Edit, Delete, Document, CopyDocument, VideoPlay
} from '@element-plus/icons-vue'
import { t } from '../../utils/i18n'
import CapturePanel from './CapturePanel.vue'
import CaptureDetailDialog from './CaptureDetailDialog.vue'
import HistoryPanel from './HistoryPanel.vue'
import {
  apiState, findNode, findParent, findRequest, addRequest, addFolder,
  removeNode, moveNode, duplicateRequest, allFolderIds, allRequests, collectRequests,
  buildPayload, toCurl, importCapturedEntry
} from './store'

const props = defineProps({
  mode: { type: String, default: 'tree' }
})
const emit = defineEmits(['open', 'collapse', 'run', 'capture-count'])

const wrapRef = ref(null)
const treeRef = ref(null)
const captureCount = ref(0)
const onCaptureCount = (n) => {
  captureCount.value = Number(n) || 0
  emit('capture-count', captureCount.value)
}
const detailOpen = ref(false)
const detailEntry = ref(null)
const onCaptureDetail = (entry) => {
  if (!entry) return
  detailEntry.value = entry
  detailOpen.value = true
}
const onDetailImport = (entry) => {
  const req = importCapturedEntry(entry)
  if (!req) return
  detailOpen.value = false
  emit('open', req)
  ElMessage.success(t('apitest.captureImported'))
}
const search = ref('')
const renamingId = ref('')
const renameDraft = ref('')
const dragId = ref('')
const dropId = ref('')
const ctx = reactive({ show: false, x: 0, y: 0, kind: 'blank', id: '' })

const filterTree = (nodes, q) => {
  const out = []
  for (const n of nodes) {
    if (n.kind === 'folder') {
      const kids = filterTree(n.children || [], q)
      if (kids.length || String(n.name || '').toLowerCase().includes(q)) out.push({ ...n, children: kids })
    } else if (
      String(n.name || '').toLowerCase().includes(q)
      || String(n.url || '').toLowerCase().includes(q)
      || String(n.method || '').toLowerCase().includes(q)
    ) {
      out.push(n)
    }
  }
  return out
}

const filteredTree = computed(() => {
  const q = search.value.trim().toLowerCase()
  return q ? filterTree(apiState.tree, q) : apiState.tree
})

const applyExpanded = async () => {
  await nextTick()
  const store = treeRef.value?.store
  if (!store?.nodesMap) return
  const want = search.value.trim()
    ? new Set(allFolderIds(filteredTree.value))
    : new Set(apiState.expanded)
  for (const key of Object.keys(store.nodesMap)) {
    const node = store.nodesMap[key]
    if (!node) continue
    if (want.has(key) && !node.expanded) node.expand()
    else if (!want.has(key) && node.expanded) node.collapse()
  }
}

watch([filteredTree, search], () => { applyExpanded() }, { flush: 'post' })
watch(() => apiState.expanded.slice(), () => { applyExpanded() }, { flush: 'post' })
watch(() => apiState.activeId, async () => {
  await nextTick()
  treeRef.value?.setCurrentKey(apiState.activeId || null, false)
}, { flush: 'post' })
watch(() => apiState.tree, () => { applyExpanded() }, { flush: 'post' })
watch(() => props.mode, async (m) => {
  if (m !== 'tree') { closeCtx(); return }
  await applyExpanded()
  await nextTick()
  treeRef.value?.setCurrentKey(apiState.activeId || null, false)
})

const toggleNode = (node) => {
  if (!node) return
  const id = node.data?.id
  const expand = !node.expanded
  if (expand) node.expand()
  else node.collapse()
  if (id) {
    const has = apiState.expanded.includes(id)
    if (expand && !has) apiState.expanded.push(id)
    else if (!expand && has) apiState.expanded = apiState.expanded.filter((k) => k !== id)
  }
}

const onNodeClick = (data, node) => {
  if (!data) return
  if (data.kind === 'folder') {
    toggleNode(node)
    // 选中高亮只跟随当前打开的请求，点集合只负责展开/收起；
    // 第二个参数必须为 false：默认 true 会展开当前请求的祖先目录，把刚收起的集合又弹开
    nextTick(() => treeRef.value?.setCurrentKey(apiState.activeId || null, false))
    return
  }
  emit('open', data)
}

const onNodeExpand = (data) => {
  if (data?.kind === 'folder' && !apiState.expanded.includes(data.id)) {
    apiState.expanded.push(data.id)
  }
}
const onNodeCollapse = (data) => {
  if (data?.kind === 'folder') {
    apiState.expanded = apiState.expanded.filter((k) => k !== data.id)
  }
}

// ------------------------------------------------------------------ 拖拽进集合
const onDragStart = (e, data) => {
  if (data?.kind !== 'request' || renamingId.value) {
    e.preventDefault()
    return
  }
  dragId.value = data.id
  ctx.show = false
  try {
    e.dataTransfer.effectAllowed = 'move'
    e.dataTransfer.setData('text/plain', data.id)
  } catch { /* 某些环境 dataTransfer 只读 */ }
}
const onDragEnd = () => {
  dragId.value = ''
  dropId.value = ''
}
const onDragOver = (e, data) => {
  if (!dragId.value || data?.kind !== 'folder') return
  e.preventDefault()
  try { e.dataTransfer.dropEffect = 'move' } catch { /* 忽略 */ }
  dropId.value = data.id
}
const onDragLeave = (e, data) => {
  if (dropId.value === data?.id) dropId.value = ''
}
const onDrop = (e, data) => {
  e.preventDefault()
  const id = dragId.value || (() => {
    try { return e.dataTransfer.getData('text/plain') } catch { return '' }
  })()
  dragId.value = ''
  dropId.value = ''
  if (!id || data?.kind !== 'folder') return
  moveNode(id, data.id)
}

// ------------------------------------------------------------------ 新建 / 重命名 / 删除
const focusRenameInput = async () => {
  await nextTick()
  const el = wrapRef.value?.querySelector('.tree-rename-input input')
  if (el) {
    el.focus()
    if (typeof el.select === 'function') el.select()
  }
}

const startRename = async (node) => {
  if (!node?.id) return
  renamingId.value = node.id
  renameDraft.value = node.name || ''
  await focusRenameInput()
}

const cancelRename = () => {
  renamingId.value = ''
  renameDraft.value = ''
}

const commitRename = () => {
  const id = renamingId.value
  if (!id) return
  const name = String(renameDraft.value || '').trim()
  renamingId.value = ''
  renameDraft.value = ''
  if (!name) return
  const node = findNode(id)
  if (node) node.name = name.slice(0, 80)
}

const createRequestIn = async (folderId) => {
  closeCtx()
  const req = addRequest(folderId || '')
  emit('open', req)
  await applyExpanded()
  await startRename(req)
}

const createFolderIn = async (parentId) => {
  closeCtx()
  const folder = addFolder(parentId || '')
  await applyExpanded()
  await startRename(folder)
}

// ------------------------------------------------------------------ 右键菜单
const openCtx = (e, kind, id = '') => {
  ctx.show = true
  ctx.kind = kind
  ctx.id = id
  ctx.x = e.clientX
  ctx.y = e.clientY
  nextTick(() => {
    const el = wrapRef.value?.querySelector('.tree-ctx-menu')
    if (!el) return
    const rect = el.getBoundingClientRect()
    if (rect.right > window.innerWidth) ctx.x = Math.max(4, window.innerWidth - rect.width - 4)
    if (rect.bottom > window.innerHeight) ctx.y = Math.max(4, window.innerHeight - rect.height - 4)
  })
}
const closeCtx = () => { ctx.show = false }

const onAreaCtx = (e) => {
  if (props.mode !== 'tree') return
  e.preventDefault()
  if (e.target?.closest?.('.el-tree-node__content')) return
  openCtx(e, 'blank', '')
}
const onNodeContextMenu = (e, data) => {
  e.preventDefault()
  if (data?.kind === 'folder') openCtx(e, 'folder', data.id)
  else if (data?.kind === 'request') openCtx(e, 'request', data.id)
  else openCtx(e, 'blank', '')
}

const ctxNewRequest = () => {
  const folderId = ctx.kind === 'folder'
    ? ctx.id
    : (ctx.kind === 'request' ? (findParent(ctx.id)?.id || '') : '')
  createRequestIn(folderId)
}
const ctxNewFolder = () => {
  const parentId = ctx.kind === 'folder'
    ? ctx.id
    : (ctx.kind === 'request' ? (findParent(ctx.id)?.id || '') : '')
  createFolderIn(parentId)
}
const ctxRename = () => {
  const node = findNode(ctx.id)
  closeCtx()
  if (node) startRename(node)
}
const ctxOpen = () => {
  const req = findRequest(ctx.id)
  closeCtx()
  if (req) emit('open', req)
}
const ctxDuplicate = () => {
  const copy = duplicateRequest(ctx.id)
  closeCtx()
  if (copy) emit('open', copy)
}
const ctxCopyCurl = async () => {
  const req = findRequest(ctx.id)
  closeCtx()
  if (!req) return
  try {
    const payload = buildPayload(req)
    await navigator.clipboard.writeText(toCurl({
      method: payload.method, url: payload.url, headers: payload.headers, body: payload.body
    }))
    ElMessage.success(t('apitest.curlCopied'))
  } catch {
    ElMessage.error(t('apitest.copyFail'))
  }
}
const ctxRunFolder = () => {
  const node = findNode(ctx.id)
  closeCtx()
  if (!node || node.kind !== 'folder') return
  const requests = collectRequests(node)
  if (!requests.length) { ElMessage.warning(t('apitest.runEmpty')); return }
  emit('run', { requests, scopeName: node.name })
}
const ctxRunAll = () => {
  closeCtx()
  const requests = allRequests()
  if (!requests.length) { ElMessage.warning(t('apitest.runEmpty')); return }
  emit('run', { requests, scopeName: t('apitest.runAll') })
}
const ctxDelete = () => {
  const node = findNode(ctx.id)
  const id = ctx.id
  const kind = ctx.kind
  closeCtx()
  if (!node) return
  const isFolder = kind === 'folder' || node.kind === 'folder'
  const msg = isFolder
    ? t('apitest.deleteFolderConfirm', { name: node.name })
    : t('apitest.deleteConfirm', { name: node.name })
  ElMessageBox.confirm(msg, t('apitest.delete'), {
    type: 'warning',
    confirmButtonText: t('plat.common.delete'),
    cancelButtonText: t('plat.common.cancel')
  }).then(() => {
    removeNode(id)
    applyExpanded()
  }).catch(() => { /* 取消删除 */ })
}

const onOutside = (e) => {
  if (e.target?.closest?.('.tree-ctx-menu')) return
  closeCtx()
}
const onKey = (e) => { if (e.key === 'Escape') closeCtx() }

onMounted(() => {
  window.addEventListener('click', onOutside, true)
  window.addEventListener('mousedown', onOutside, true)
  window.addEventListener('scroll', closeCtx, true)
  window.addEventListener('keydown', onKey)
  applyExpanded()
  if (apiState.activeId) treeRef.value?.setCurrentKey(apiState.activeId, false)
})
onBeforeUnmount(() => {
  window.removeEventListener('click', onOutside, true)
  window.removeEventListener('mousedown', onOutside, true)
  window.removeEventListener('scroll', closeCtx, true)
  window.removeEventListener('keydown', onKey)
})

// 新建后由外层焦点/重命名时给出提示
watch(() => renameDraft.value, () => {
  if (!renamingId.value) return
  if (renameDraft.value.length > 80) renameDraft.value = renameDraft.value.slice(0, 80)
})

// 供外层在空态下新建请求（顶部菜单也可以）
defineExpose({ createRequestIn, createFolderIn, captureCount })
</script>

<style scoped>
.api-sidebar { flex: 1; min-height: 0; display: flex; flex-direction: column; overflow: hidden; padding: 0 6px 0; }
.tree-view {
  flex: 1;
  min-height: 0;
  display: flex;
  flex-direction: column;
  overflow: hidden;
}

.tree-tools { padding: 8px 0 8px; gap: 6px; border-bottom: 1px solid var(--dc-border); }
.tree-tool { width: 28px; height: 28px; border-radius: 8px; flex: 0 0 auto; }
.tree-tool .el-icon { font-size: 15px; }
.tree-search.tree-search.tree-search { flex: 1 1 auto; width: auto; min-width: 0; margin: 0; height: 28px; }
.tree-search :deep(.el-input__wrapper) {
  background: var(--dc-bg-input);
  box-shadow: inset 0 0 0 1px var(--dc-border-strong), 0 1px 3px var(--dc-shadow-sm);
  border-radius: 8px;
  padding: 1px 10px;
  min-height: 28px;
  transition: box-shadow .2s;
}
.tree-search :deep(.el-input__wrapper:hover) { box-shadow: inset 0 0 0 1px var(--dc-border-hover), 0 1px 3px var(--dc-shadow-sm); }
.tree-search :deep(.el-input__wrapper.is-focus) { box-shadow: inset 0 0 0 1px var(--dc-primary), 0 0 0 3px var(--dc-primary-wash); }
.tree-search :deep(.el-input__inner) { font-size: 13px; color: var(--dc-text); }
.tree-search :deep(.el-input__prefix-inner) { color: var(--dc-text-weak); font-size: 14px; }
.tree-search :deep(.el-input__inner::placeholder) { color: var(--dc-text-weak); font-size: 13px; }

.side-tree { flex: 1; min-height: 0; overflow-y: auto; overflow-x: hidden; position: relative; padding-top: 6px; }
.tree-empty { padding: 24px 12px; text-align: center; color: var(--dc-text-weak); font-size: 13px; line-height: 1.6; }

.dc-tree { background: transparent; --el-tree-text-color: var(--dc-text); --el-tree-node-hover-bg-color: var(--dc-bg-hover); font-size: var(--dc-tree-fs, 13.5px); }
.dc-tree :deep(.el-tree-node__content) { height: 30px; border-radius: 6px; }
.dc-tree :deep(.el-tree-node__expand-icon),
.dc-tree :deep(.el-tree-node__loading-icon) { display: none !important; }
.dc-tree :deep(.el-collapse-transition-enter-active),
.dc-tree :deep(.el-collapse-transition-leave-active) { transition: none !important; }
.dc-tree :deep(.el-tree-node__content),
.dc-tree :deep(.el-tree-node__content .tree-node) { cursor: pointer; }

.tree-node { display: flex; align-items: center; gap: 6px; flex: 1; min-width: 0; padding: 2px 0; border-radius: 5px; }
.tree-node.is-drop { background: var(--dc-primary-wash); box-shadow: inset 0 0 0 1px var(--dc-primary); }
.tree-node.is-dragging { opacity: .45; }
.tree-arrow {
  font-size: 14px; flex-shrink: 0; cursor: pointer; border-radius: 3px;
  color: var(--dc-text-dim); transition: transform .12s ease, color .12s ease;
}
.tree-arrow:hover { color: var(--dc-text-strong); background: var(--dc-bg-soft); }
.tree-arrow-expanded { transform: rotate(90deg); }
.tree-arrow-spacer { width: 14px; flex-shrink: 0; }
.tree-icon { font-size: 15px; flex-shrink: 0; }
.node-label {
  overflow: hidden; text-overflow: ellipsis; white-space: nowrap; flex: 1; min-width: 0;
  font-size: 13.5px; line-height: 1.4; font-weight: 400; color: var(--dc-text);
}
.env-folder-label { font-weight: 700; font-size: 13.5px; letter-spacing: .2px; color: var(--dc-text); }
.env-count {
  font-size: 11px; color: var(--dc-text-dim); background: var(--dc-bg-soft);
  border-radius: 999px; padding: 0 7px; height: 16px;
  display: inline-flex; align-items: center; flex-shrink: 0; margin-left: auto;
}
.tree-rename-input { flex: 1; min-width: 0; height: 24px; }
.tree-rename-input :deep(.el-input__wrapper) { padding: 0 6px; background: var(--dc-bg-input); box-shadow: inset 0 0 0 1px var(--dc-primary); }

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

.tree-ctx-menu {
  position: fixed; z-index: 3000; min-width: 176px;
  background: var(--dc-bg-sidebar); border: 1px solid var(--dc-border);
  border-radius: 6px; padding: 4px 0; box-shadow: var(--dc-shadow);
  list-style: none; margin: 0; font-size: 14px;
}
.tree-ctx-menu .ctx-item {
  display: flex; align-items: center; gap: 8px;
  padding: 7px 14px; cursor: pointer; user-select: none;
  color: var(--dc-text);
}
.tree-ctx-menu .ctx-item:hover { background: var(--dc-primary-wash); color: var(--dc-text-strong); }
.tree-ctx-menu .ctx-item.danger { color: var(--dc-danger); }
.tree-ctx-menu .ctx-item.danger:hover { background: var(--dc-danger-wash); color: var(--dc-danger); }
.tree-ctx-menu .ctx-item .el-icon { font-size: 14px; }
.tree-ctx-menu .divider { height: 1px; background: var(--dc-border); margin: 4px 6px; }
</style>
