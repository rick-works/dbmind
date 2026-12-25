<template>
  <div ref="wrapRef" class="side-area tree-area server-tree" @contextmenu.prevent="onAreaContextMenu">
    <div class="tree-tools">
      <el-input
        v-model="search"
        clearable
        :prefix-icon="Search"
        class="tree-search"
        :placeholder="$t('plat.searchHost')"
        spellcheck="false"
      />
      <el-tooltip :content="$t('plat.tree.newFolder')" placement="bottom">
        <button class="tree-tool" @click="createGroup('')"><el-icon><FolderAdd /></el-icon></button>
      </el-tooltip>
      <el-tooltip :content="$t('plat.ops.newHost')" placement="bottom">
        <button class="tree-tool" @click="emit('new-host', '')"><el-icon><Plus /></el-icon></button>
      </el-tooltip>
      <el-tooltip :content="$t('plat.ops.refresh')" placement="bottom">
        <button class="tree-tool" @click="emit('refresh')"><el-icon><Refresh /></el-icon></button>
      </el-tooltip>
      <el-tooltip :content="$t('plat.collapseSide')" placement="bottom">
        <button class="tree-tool" @click="emit('collapse')"><el-icon><Fold /></el-icon></button>
      </el-tooltip>
    </div>

    <div class="side-tree">
      <el-tree
        ref="treeRef"
        :data="treeData"
        :props="{ label: 'label', children: 'children' }"
        node-key="id"
        :default-expanded-keys="expandedKeys"
        :expand-on-click-node="false"
        highlight-current
        draggable
        :allow-drag="allowDragNode"
        :allow-drop="allowDropNode"
        class="dc-tree"
        @node-click="onNodeClick"
        @node-expand="onNodeExpand"
        @node-collapse="onNodeCollapse"
        @node-contextmenu="onNodeContextMenu"
        @node-drag-start="onDragStart"
        @node-drag-end="onDragEnd"
        @node-drop="onNodeDrop"
      >
        <template #default="{ node, data }">
          <span class="tree-node">
            <el-icon
              v-if="canExpand(data)"
              class="tree-arrow"
              :class="{ 'tree-arrow-expanded': node.expanded }"
              @click.stop="toggleExpand(node)"
            >
              <ArrowRight />
            </el-icon>
            <span v-else class="tree-arrow-spacer"></span>
            <el-icon v-if="data.kind === 'folder'" class="tree-icon" color="var(--dc-text-dim)">
              <FolderOpened v-if="node.expanded" /><Folder v-else />
            </el-icon>
            <HostTypeIcon v-else class="tree-icon" :os="data.host?.os" color="var(--dc-primary)" />
            <el-input
              v-if="data.kind === 'folder' && data.path && renamingKey === data.path"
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
            >{{ node.label }}</span>
            <span v-if="data.kind === 'folder'" class="env-count">{{ (data.children || []).length }}</span>
            <template v-else>
              <span v-if="data.host?.env" class="side-node-env" :style="{ color: envColor(data.host.env) }">{{ envShort(data.host.env) }}</span>
              <span class="side-node-kind">{{ data.host?.os === 'windows' ? $t('plat.host.osWindows') : $t('plat.host.osLinux') }}</span>
            </template>
          </span>
        </template>
        <template #empty>
          <div class="tree-empty">{{ $t('plat.tree.empty') }}</div>
        </template>
      </el-tree>
    </div>

    <ul
      v-if="ctx.show"
      class="tree-ctx-menu"
      :style="{ left: ctx.x + 'px', top: ctx.y + 'px' }"
      @click.stop="closeCtx"
    >
      <template v-if="ctx.kind === 'folder'">
        <li class="ctx-item" @click="ctxNewHost">
          <el-icon><Plus /></el-icon>{{ $t('plat.tree.menu.newHost') }}
        </li>
        <li class="ctx-item" @click="ctxNewFolder">
          <el-icon><FolderAdd /></el-icon>{{ $t('plat.tree.menu.newFolder') }}
        </li>
        <template v-if="ctx.path">
          <li v-if="!pins.includes(ctx.path)" class="ctx-item" @click="ctxPin">
            <span class="ctx-pin">📌</span>{{ $t('plat.tree.menu.pinFolder') }}
          </li>
          <li v-else class="ctx-item" @click="ctxUnpin">
            <span class="ctx-pin">📌</span>{{ $t('plat.tree.menu.unpinFolder') }}
          </li>
          <li class="ctx-item" @click="ctxRename">
            <el-icon><Edit /></el-icon>{{ $t('plat.tree.menu.renameFolder') }}
          </li>
          <li class="ctx-item danger" @click="ctxDelete">
            <el-icon><Delete /></el-icon>{{ $t('plat.tree.menu.deleteFolder') }}
          </li>
        </template>
      </template>
      <template v-else-if="ctx.kind === 'host'">
        <li class="ctx-item" @click="ctxOpenHost">
          <HostTypeIcon :os="ctx.host?.os" />{{ $t('plat.tree.menu.openHost') }}
        </li>
        <li class="ctx-item" @click="ctxEditHost">
          <el-icon><Edit /></el-icon>{{ $t('plat.tree.menu.editHost') }}
        </li>
        <li v-if="ctx.host && ctx.host.group" class="ctx-item" @click="ctxMoveUngrouped">
          <el-icon><Folder /></el-icon>{{ $t('plat.tree.menu.moveUngrouped') }}
        </li>
        <li class="divider" />
        <li class="ctx-item danger" @click="ctxDeleteHost">
          <el-icon><Delete /></el-icon>{{ $t('plat.tree.menu.deleteHost') }}
        </li>
      </template>
      <template v-else>
        <li class="ctx-item" @click="ctxNewFolder">
          <el-icon><FolderAdd /></el-icon>{{ $t('plat.tree.menu.newFolder') }}
        </li>
        <li class="ctx-item" @click="ctxNewHost">
          <el-icon><Plus /></el-icon>{{ $t('plat.tree.menu.newHost') }}
        </li>
        <li class="divider" />
        <li class="ctx-item" @click="ctxRefresh">
          <el-icon><Refresh /></el-icon>{{ $t('plat.ops.refresh') }}
        </li>
      </template>
    </ul>
  </div>
</template>

<script setup>
import { computed, nextTick, onBeforeUnmount, onMounted, reactive, ref, watch } from 'vue'
import { ElMessage, ElMessageBox } from 'element-plus'
import {
  ArrowRight, Delete, Edit, Fold, Folder, FolderAdd, FolderOpened,
  Plus, Refresh, Search
} from '@element-plus/icons-vue'
import HostTypeIcon from './HostTypeIcon.vue'
import { t } from '../../utils/i18n'
import { errMsg } from '../../utils/errMsg'
import { envColor, envShort } from '../../utils/envs'
import {
  deleteOpsHost, deleteOpsGroup, moveOpsHostGroup, renameOpsGroup, saveOpsSettings
} from '../../api/ops'

const props = defineProps({
  hosts: { type: Array, default: () => [] },
  groups: { type: Array, default: () => [] },
  pins: { type: Array, default: () => [] },
  selectedId: { type: String, default: '' },
  active: { type: Boolean, default: false }
})
const emit = defineEmits([
  'update:groups', 'update:pins', 'select', 'new-host', 'edit-host', 'deleted', 'refresh', 'collapse', 'changed'
])

const wrapRef = ref(null)
const treeRef = ref(null)
const search = ref('')

const normalizePath = (raw) => String(raw || '')
  .split('/')
  .map((s) => s.trim())
  .filter(Boolean)
  .join('/')

const lastSeg = (path) => {
  const p = String(path || '')
  return p.includes('/') ? p.slice(p.lastIndexOf('/') + 1) : p
}
// 与数据库侧 DEFAULT_GROUP / shape.rs 一致：「未分组」是真实分组，可直接重命名/置顶/删除
const DEFAULT_GROUP = '未分组'
const folderLabel = (path) => (path === DEFAULT_GROUP ? t('plat.tree.ungrouped') : lastSeg(path))

/* ---------------- 树数据（多级分组 + 未分组垫底） ---------------- */

const fullTree = computed(() => {
  const hostsByGroup = new Map()
  for (const h of props.hosts || []) {
    const g = normalizePath(h.group) || DEFAULT_GROUP
    if (!hostsByGroup.has(g)) hostsByGroup.set(g, [])
    hostsByGroup.get(g).push(h)
  }
  const paths = new Set()
  for (const g of hostsByGroup.keys()) paths.add(g)
  for (const g of props.groups || []) {
    const p = normalizePath(g)
    if (p) paths.add(p)
  }
  const arr = Array.from(paths)
  const pins = (props.pins || []).map(normalizePath).filter((p) => arr.includes(p))
  // 未分组永远垫底（与数据库侧一致），其余按置顶优先
  const ordered = [
    ...pins.filter((p) => p !== DEFAULT_GROUP),
    ...arr.filter((p) => !pins.includes(p) && p !== DEFAULT_GROUP)
  ]
  if (arr.includes(DEFAULT_GROUP)) ordered.push(DEFAULT_GROUP)
  const roots = []
  const index = new Map()
  const ensureFolder = (path) => {
    if (index.has(path)) return index.get(path)
    const pinned = (props.pins || []).some((p) => normalizePath(p) === path)
    const node = {
      id: 'group:' + path,
      label: folderLabel(path) + (pinned ? ' 📌' : ''),
      kind: 'folder',
      path,
      children: []
    }
    index.set(path, node)
    const idx = path.lastIndexOf('/')
    const parent = idx > 0 ? path.slice(0, idx) : ''
    if (parent) ensureFolder(parent).children.push(node)
    else roots.push(node)
    return node
  }
  for (const env of ordered) {
    const list = hostsByGroup.get(env) || []
    const node = ensureFolder(env)
    for (const h of list) {
      node.children.push({
        id: 'host:' + h.id,
        label: h.name || '',
        kind: 'host',
        host: h
      })
    }
  }
  return roots
})

const filterTree = (nodes, q) => {
  const out = []
  for (const n of nodes) {
    if (n.kind === 'host') {
      const h = n.host || {}
      const hit = [h.name, h.host, h.username, h.group, h.note]
        .some((v) => String(v || '').toLowerCase().includes(q))
      if (hit) out.push(n)
    } else {
      const selfHit = folderLabel(n.path).toLowerCase().includes(q)
      const kids = filterTree(n.children || [], q)
      if (selfHit) out.push({ ...n, children: n.children })
      else if (kids.length) out.push({ ...n, children: kids })
    }
  }
  return out
}

const treeData = computed(() => {
  const q = search.value.trim().toLowerCase()
  return q ? filterTree(fullTree.value, q) : fullTree.value
})

const canExpand = (data) => data.kind === 'folder' && (data.children || []).length > 0

/* ---------------- 展开状态 / 高亮 ---------------- */

const expandedKeys = ref([])

const addExpanded = (key) => {
  if (!expandedKeys.value.includes(key)) expandedKeys.value = [...expandedKeys.value, key]
}
const removeExpanded = (key) => {
  if (expandedKeys.value.includes(key)) expandedKeys.value = expandedKeys.value.filter((k) => k !== key)
}
const addExpandedAncestors = (path) => {
  const segs = normalizePath(path).split('/').filter(Boolean)
  let cur = ''
  for (const s of segs) {
    cur = cur ? cur + '/' + s : s
    addExpanded('group:' + cur)
  }
}
const collectFolderKeys = (nodes, out = []) => {
  for (const n of nodes) {
    if (n.kind === 'folder') {
      out.push(n.id)
      collectFolderKeys(n.children || [], out)
    }
  }
  return out
}

watch(search, (val) => {
  if (!String(val || '').trim()) return
  for (const key of collectFolderKeys(fullTree.value)) addExpanded(key)
})

const applyExpanded = async () => {
  await nextTick()
  const store = treeRef.value?.store
  if (!store?.nodesMap) return
  const want = new Set(expandedKeys.value)
  for (const key of Object.keys(store.nodesMap)) {
    const node = store.nodesMap[key]
    if (!node) continue
    if (want.has(key) && !node.expanded) node.expand()
    else if (!want.has(key) && node.expanded) node.collapse()
  }
}
watch([treeData, expandedKeys], () => { applyExpanded() }, { flush: 'post' })

const currentKey = computed(() => (props.active && props.selectedId ? 'host:' + props.selectedId : ''))
watch([currentKey, treeData], async () => {
  await nextTick()
  treeRef.value?.setCurrentKey(currentKey.value || null)
}, { flush: 'post' })

const onNodeExpand = (data) => {
  if (data?.kind === 'folder') addExpanded(data.id)
}
const onNodeCollapse = (data) => {
  if (data?.kind === 'folder') removeExpanded(data.id)
}
const toggleExpand = (node) => {
  if (!node) return
  if (node.expanded) node.collapse()
  else node.expand()
}

/* ---------------- 拖拽：主机拖入分组 ---------------- */

const dragActive = ref(false)
let dragEndAt = 0
const allowDragNode = (node) => node?.data?.kind === 'host'
const allowDropNode = (draggingNode, dropNode, type) =>
  draggingNode?.data?.kind === 'host' && dropNode?.data?.kind === 'folder' && type === 'inner'
const onDragStart = () => { dragActive.value = true }
const onDragEnd = () => {
  dragActive.value = false
  dragEndAt = Date.now()
  applyExpanded()
}

const doMoveHost = async (host, group) => {
  const target = normalizePath(group) === DEFAULT_GROUP ? '' : normalizePath(group)
  if (!host || normalizePath(host.group) === target) return false
  try {
    await moveOpsHostGroup(host.id, target)
    if (target) addExpandedAncestors(target)
    ElMessage.success(t('plat.tree.moved', {
      name: host.name,
      group: target ? folderLabel(target) : t('plat.tree.ungrouped')
    }))
    emit('changed')
    return true
  } catch (e) {
    ElMessage.error(t('plat.tree.moveFailed', { detail: errMsg(e) }))
    return false
  }
}

const onNodeDrop = async (draggingNode, dropNode, dropType) => {
  dragActive.value = false
  dragEndAt = Date.now()
  const host = draggingNode?.data?.host
  const target = dropNode?.data
  if (dropType !== 'inner' || !host || target?.kind !== 'folder') {
    applyExpanded()
    return
  }
  await doMoveHost(host, target.path || '')
  applyExpanded()
}

/* ---------------- 节点点击 ---------------- */

const onNodeClick = (data, node) => {
  if (dragActive.value || Date.now() - dragEndAt < 200) return
  if (data.kind === 'folder') {
    if (node?.expanded) node.collapse()
    else node.expand()
    return
  }
  if (data.kind === 'host' && data.host) emit('select', data.host)
}

/* ---------------- 分组路径集合 ---------------- */

const allFolderPaths = computed(() => {
  const set = new Set([DEFAULT_GROUP])
  const add = (raw) => {
    const segs = normalizePath(raw).split('/').filter(Boolean)
    let cur = ''
    for (const s of segs) {
      cur = cur ? cur + '/' + s : s
      set.add(cur)
    }
  }
  for (const h of props.hosts || []) add(h.group)
  for (const g of props.groups || []) add(g)
  return set
})

/* ---------------- 新建 / 重命名 / 删除分组 ---------------- */

const renamingKey = ref('')
const renameDraft = ref('')

const focusRenameInput = async () => {
  await nextTick()
  const input = wrapRef.value?.querySelector('.tree-rename-input input')
  if (input) {
    input.focus()
    input.select()
  }
}

const startRename = async (path) => {
  if (!path) return
  renamingKey.value = path
  renameDraft.value = lastSeg(path)
  await focusRenameInput()
}

const cancelRename = () => {
  renamingKey.value = ''
  renameDraft.value = ''
}

const applyGroups = (res, fallbackGroups, fallbackPins) => {
  const groups = Array.isArray(res?.hostGroups) ? res.hostGroups : fallbackGroups
  if (Array.isArray(groups)) emit('update:groups', groups)
  const pins = Array.isArray(res?.hostPins) ? res.hostPins : fallbackPins
  if (Array.isArray(pins)) emit('update:pins', pins)
}

const createGroup = async (parentPath) => {
  closeCtx()
  const base = parentPath ? parentPath + '/' + t('plat.tree.newGroup') : t('plat.tree.newGroup')
  let name = base
  let n = 2
  while (allFolderPaths.value.has(name)) {
    name = base + n
    n++
  }
  const next = [...new Set([...(props.groups || []), name])]
  try {
    const res = await saveOpsSettings({ hostGroups: next })
    applyGroups(res, next, props.pins)
    addExpandedAncestors(parentPath)
    addExpandedAncestors(name)
    await nextTick()
    await startRename(name)
  } catch (e) {
    ElMessage.error(t('plat.tree.createFailed', { detail: errMsg(e) }))
  }
}

// 供服务器顶栏「新建分组」调用（父级通过 ref 触发；与工具条 / 右键菜单共用同一流程）
defineExpose({ expandGroup: addExpandedAncestors, createGroup })

const commitRename = async () => {
  const from = renamingKey.value
  renamingKey.value = ''
  if (!from) return
  const tail = String(renameDraft.value || '').trim()
  if (!tail || tail === lastSeg(from)) return
  if (tail.includes('/')) {
    ElMessage.warning(t('plat.tree.nameNoSlash'))
    return
  }
  if (tail.length > 20) {
    ElMessage.warning(t('plat.tree.nameTooLong', { n: 20 }))
    return
  }
  const idx = from.lastIndexOf('/')
  const parent = idx > 0 ? from.slice(0, idx) : ''
  const to = parent ? parent + '/' + tail : tail
  if (allFolderPaths.value.has(to)) {
    ElMessage.warning(t('plat.tree.groupExists', { name: to }))
    return
  }
  try {
    const res = await renameOpsGroup({ from, to })
    applyGroups(res, props.groups, props.pins)
    // 旧数据里无分组主机的 group 仍是空串，重命名「未分组」时一并迁入新组
    if (from === DEFAULT_GROUP) {
      for (const h of (props.hosts || []).filter((h) => !normalizePath(h.group))) {
        await moveOpsHostGroup(h.id, to)
      }
    }
    expandedKeys.value = expandedKeys.value.map((k) => {
      if (!k.startsWith('group:')) return k
      const p = k.slice(6)
      if (p === from) return 'group:' + to
      if (p.startsWith(from + '/')) return 'group:' + to + p.slice(from.length)
      return k
    })
    emit('changed')
    ElMessage.success(t('plat.tree.renamed', { name: to }))
  } catch (e) {
    ElMessage.error(t('plat.tree.renameFailed', { detail: errMsg(e) }))
  }
}

const deleteGroup = async (path) => {
  closeCtx()
  if (!path) return
  const movedCount = (props.hosts || []).filter((h) => {
    const g = normalizePath(h.group)
    return g === path || g.startsWith(path + '/') || (path === DEFAULT_GROUP && !g)
  }).length
  const subCount = Array.from(allFolderPaths.value).filter((p) => p !== path && p.startsWith(path + '/')).length
  const name = folderLabel(path)
  try {
    await ElMessageBox.confirm(
      t('plat.tree.deleteBody', { name, n: movedCount, m: subCount }),
      t('plat.tree.deleteTitle'),
      { type: 'warning', confirmButtonText: t('plat.common.delete'), cancelButtonText: t('plat.common.cancel') }
    )
  } catch {
    return
  }
  try {
    const res = await deleteOpsGroup({ path })
    applyGroups(res, props.groups, props.pins)
    expandedKeys.value = expandedKeys.value.filter((k) => {
      if (!k.startsWith('group:')) return true
      const p = k.slice(6)
      if (path === DEFAULT_GROUP && p === DEFAULT_GROUP) return true
      return !(p === path || p.startsWith(path + '/'))
    })
    emit('changed')
    ElMessage.success(t('plat.tree.deleted', { name }))
  } catch (e) {
    ElMessage.error(t('plat.tree.deleteFailed', { detail: errMsg(e) }))
  }
}

/* ---------------- 右键菜单 ---------------- */

const ctx = reactive({ show: false, x: 0, y: 0, kind: 'blank', path: '', host: null })

const closeCtx = () => { ctx.show = false }

const openCtx = (e, kind, path = '', host = null) => {
  ctx.show = true
  ctx.x = e.clientX
  ctx.y = e.clientY
  ctx.kind = kind
  ctx.path = path
  ctx.host = host
  nextTick(() => {
    const el = wrapRef.value?.querySelector('.tree-ctx-menu')
    if (!el) return
    const rect = el.getBoundingClientRect()
    if (rect.right > window.innerWidth) ctx.x = window.innerWidth - rect.width - 4
    if (rect.bottom > window.innerHeight) ctx.y = window.innerHeight - rect.height - 4
  })
}

const onAreaContextMenu = (e) => {
  if (e.target?.closest?.('.el-tree-node__content')) return
  openCtx(e, 'blank')
}

const onNodeContextMenu = (e, data) => {
  if (data?.kind === 'folder') openCtx(e, 'folder', data.path || '', null)
  else if (data?.kind === 'host' && data.host) openCtx(e, 'host', data.host.group || '', data.host)
  else openCtx(e, 'blank')
}

const ctxNewHost = () => {
  const g = ctx.kind === 'folder' ? ctx.path : ''
  closeCtx()
  emit('new-host', g)
}
const ctxNewFolder = () => {
  const p = ctx.kind === 'folder' ? ctx.path : ''
  createGroup(p)
}
const ctxRename = () => {
  const p = ctx.path
  closeCtx()
  startRename(p)
}
const ctxDelete = () => {
  const p = ctx.path
  closeCtx()
  deleteGroup(p)
}
const ctxPin = async () => {
  const p = ctx.path
  closeCtx()
  if (!p) return
  const next = [p, ...(props.pins || []).filter((x) => x !== p)]
  try {
    const res = await saveOpsSettings({ hostPins: next })
    applyGroups(res, props.groups, next)
    ElMessage.success(t('plat.tree.pinned', { name: lastSeg(p) }))
  } catch (e) {
    ElMessage.error(t('plat.tree.pinFailed', { detail: errMsg(e) }))
  }
}
const ctxUnpin = async () => {
  const p = ctx.path
  closeCtx()
  if (!p) return
  const next = (props.pins || []).filter((x) => x !== p)
  try {
    const res = await saveOpsSettings({ hostPins: next })
    applyGroups(res, props.groups, next)
    ElMessage.success(t('plat.tree.unpinned', { name: lastSeg(p) }))
  } catch (e) {
    ElMessage.error(t('plat.tree.pinFailed', { detail: errMsg(e) }))
  }
}
const ctxOpenHost = () => {
  const h = ctx.host
  closeCtx()
  if (h) emit('select', h)
}
const ctxEditHost = () => {
  const h = ctx.host
  closeCtx()
  if (h) emit('edit-host', h)
}
const ctxMoveUngrouped = async () => {
  const h = ctx.host
  closeCtx()
  if (h) await doMoveHost(h, '')
}
const ctxDeleteHost = async () => {
  const h = ctx.host
  closeCtx()
  if (!h) return
  try {
    await ElMessageBox.confirm(
      t('plat.host.deleteConfirm', { name: h.name }),
      t('plat.host.delete'),
      { type: 'warning', confirmButtonText: t('plat.common.delete'), cancelButtonText: t('plat.common.cancel') }
    )
  } catch {
    return
  }
  try {
    await deleteOpsHost(h.id)
    emit('deleted', h.id)
  } catch (e) {
    ElMessage.error(errMsg(e))
  }
}
const ctxRefresh = () => {
  closeCtx()
  emit('refresh')
}

/* ---------------- 全局关闭菜单 ---------------- */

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
})
onBeforeUnmount(() => {
  window.removeEventListener('click', onOutside, true)
  window.removeEventListener('mousedown', onOutside, true)
  window.removeEventListener('scroll', closeCtx, true)
  window.removeEventListener('keydown', onKey)
})
</script>

<style scoped>
.side-area { flex: 1; min-height: 0; display: flex; flex-direction: column; overflow: hidden; padding: 0 6px 8px; }

.tree-search :deep(.el-input__wrapper) {
  background: var(--dc-bg-input);
  box-shadow: inset 0 0 0 1px var(--dc-border-strong), 0 1px 3px var(--dc-shadow-sm);
  border-radius: 8px;
  padding: 2px 10px;
  transition: box-shadow .2s, border-color .2s;
}
.tree-search :deep(.el-input__wrapper:hover) { box-shadow: inset 0 0 0 1px var(--dc-border-hover), 0 1px 3px var(--dc-shadow-sm); }
.tree-search :deep(.el-input__wrapper.is-focus) { box-shadow: inset 0 0 0 1px var(--dc-primary), 0 0 0 3px var(--dc-primary-wash); }
.tree-search :deep(.el-input__inner) { font-size: 13px; color: var(--dc-text); }
.tree-search :deep(.el-input__prefix-inner) { color: var(--dc-text-weak); font-size: 14px; }
.tree-search :deep(.el-input__inner::placeholder) { color: var(--dc-text-weak); font-size: 13px; }
.tree-search :deep(.el-input__clear) { color: var(--dc-text-weak); }
.tree-search :deep(.el-input__clear:hover) { color: var(--dc-text-dim); }

.side-tree { flex: 1; min-height: 0; overflow-y: auto; overflow-x: hidden; position: relative; }
.tree-empty { padding: 20px; text-align: center; color: var(--dc-text-weak); font-size: 13px; }

.dc-tree { background: transparent; --el-tree-text-color: var(--dc-text); --el-tree-node-hover-bg-color: var(--dc-bg-hover); font-size: var(--dc-tree-fs, 14px); }
.dc-tree :deep(.el-tree-node__content) { height: calc(var(--dc-tree-fs, 14px) + 16px); border-radius: 6px; }
.dc-tree :deep(.el-tree-node__content:hover) { background: var(--dc-bg-hover); }
.dc-tree :deep(.el-tree-node.is-current > .el-tree-node__content) {
  background: linear-gradient(90deg, var(--dc-primary-wash), transparent);
  box-shadow: inset 2px 0 0 var(--dc-primary);
}
.dc-tree :deep(.el-tree-node__expand-icon),
.dc-tree :deep(.el-tree-node__loading-icon) { display: none !important; }
.dc-tree :deep(.el-collapse-transition-enter-active),
.dc-tree :deep(.el-collapse-transition-leave-active) { transition: none !important; }
.dc-tree :deep(.el-tree-node__content),
.dc-tree :deep(.el-tree-node__content .tree-node) { cursor: pointer; }
.dc-tree :deep(.el-tree-node.is-dragging > .el-tree-node__content) { opacity: .45; }
.dc-tree :deep(.el-tree-node.is-drop-inner > .el-tree-node__content) {
  background: var(--dc-primary-wash, rgba(79, 140, 255, .15)) !important;
  box-shadow: inset 0 0 0 1px var(--dc-primary, #4f8cff);
}
.dc-tree :deep(.el-tree > .el-tree-node > .el-tree-node__content) {
  border-top: 1px solid var(--dc-border);
  margin-top: 2px;
  background: var(--dc-hover-wash);
}
.dc-tree :deep(.el-tree > .el-tree-node:first-child > .el-tree-node__content) { border-top: none; margin-top: 0; }

.tree-node { display: flex; align-items: center; gap: 6px; flex: 1; min-width: 0; padding: 2px 0; }
.tree-arrow {
  font-size: 15px; flex-shrink: 0; cursor: pointer; border-radius: 3px;
  color: var(--dc-text-dim); transition: transform .12s ease, color .12s ease;
}
.tree-arrow:hover { color: var(--dc-text-strong); background: var(--dc-bg-soft); }
.tree-arrow-expanded { transform: rotate(90deg); }
.tree-arrow-spacer { width: 15px; flex-shrink: 0; }
.tree-icon { font-size: var(--dc-tree-icon, 15px); }
.node-label {
  overflow: hidden; text-overflow: ellipsis; white-space: nowrap; flex: 1; min-width: 0;
  font-size: var(--dc-tree-fs, 14px); line-height: 1.4; font-weight: 400; color: var(--dc-text);
}
.env-folder-label { font-weight: 700; font-size: 14px; letter-spacing: .3px; color: var(--dc-text); }
.env-count {
  font-size: 11px; color: var(--dc-text-dim); background: var(--dc-bg-soft);
  border-radius: 999px; padding: 0 7px; height: 16px;
  display: inline-flex; align-items: center; flex-shrink: 0; margin-left: auto;
}
.side-node-kind {
  flex-shrink: 0; height: 16px; padding: 0 7px; border-radius: 999px;
  background: var(--dc-bg-soft); color: var(--dc-text-dim); font-size: 11px;
  display: inline-flex; align-items: center; max-width: 64px;
  overflow: hidden; text-overflow: ellipsis; white-space: nowrap;
}
.side-node-env {
  flex-shrink: 0; height: 16px; padding: 0 6px; border-radius: 999px;
  background: var(--dc-bg-soft); font-size: 11px;
  display: inline-flex; align-items: center; white-space: nowrap;
}
.tree-rename-input { width: 132px; flex-shrink: 0; }
.tree-rename-input :deep(.el-input__wrapper) { padding: 0 6px; }

.tree-ctx-menu {
  position: fixed; z-index: 3000; min-width: 180px;
  background: var(--dc-bg-sidebar); border: 1px solid var(--dc-border);
  border-radius: 6px; padding: 4px 0; box-shadow: var(--dc-shadow);
  list-style: none; margin: 0; font-size: 14px;
}
.tree-ctx-menu .ctx-item {
  display: flex; align-items: center; gap: 8px;
  padding: 7px 14px; cursor: pointer; user-select: none;
  color: var(--dc-text, #e4e6eb);
}
.tree-ctx-menu .ctx-item:hover { background: var(--dc-primary-wash); color: var(--dc-text-strong); }
.tree-ctx-menu .ctx-item.danger { color: var(--dc-danger); }
.tree-ctx-menu .ctx-item.danger:hover { background: var(--dc-danger-wash); color: var(--dc-danger); }
.tree-ctx-menu .ctx-item .el-icon { font-size: 14px; }
.tree-ctx-menu .divider { height: 1px; background: var(--dc-border); margin: 4px 6px; }
.ctx-pin { width: 1em; flex: none; display: inline-flex; align-items: center; justify-content: center; }
</style>
