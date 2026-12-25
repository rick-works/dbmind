<template>
  <div class="notes-view">
    <header class="notes-top de-chrome" :class="topbarClass"
            @mousedown="onTopbarMouseDown"
            @mousemove="onTopbarMouseMove"
            @mouseup="onTopbarMouseUp"
            @mouseleave="onTopbarMouseUp"
            @dblclick="onTopbarDblClick">
      <WorkspaceNav
        active="notes"
        :show-side-toggle="true"
        :side-hidden="sideHidden"
        expand-only
        collapse-label="plat.collapseSide"
        expand-label="plat.expandSide"
        @toggle-side="toggleSide"
      />
      <span class="top-menu-sep" aria-hidden="true"></span>
      <span class="top-menu-title">{{ tt('notes.quickActions') }}</span>
      <div class="top-menu-group">
        <button type="button" class="top-nav-item top-menu-item" :title="tt('notes.newNote')" @click="actNewNote">
          <el-icon><EditPen /></el-icon>
          <span class="nav-tx">{{ tt('notes.newNote') }}</span>
        </button>
        <button type="button" class="top-nav-item top-menu-item" :title="tt('notes.newNotebook')" @click="actNewNotebook">
          <el-icon><FolderAdd /></el-icon>
          <span class="nav-tx">{{ tt('notes.newNotebook') }}</span>
        </button>
        <button type="button" class="top-nav-item top-menu-item" :title="tt('notes.newTag')" @click="actNewTag">
          <el-icon><PriceTag /></el-icon>
          <span class="nav-tx">{{ tt('notes.newTag') }}</span>
        </button>
      </div>
      <GlobalTopActions :ai-active="false" @ai="goAi" @settings="settingsOpen = true" />
      <WindowControls />
    </header>

    <div class="notes-body">
      <NotesSidebar v-if="!sideHidden" ref="sidebarRef" />
      <div
        v-if="!sideHidden"
        class="notes-resizer"
        :class="{ dragging: sideResizing }"
        @mousedown.prevent="startSideResize"
      ></div>
      <NotesList />
      <div
        class="notes-resizer"
        :class="{ dragging: listResizing }"
        @mousedown.prevent="startListResize"
      ></div>
      <NotesEditor />
    </div>

    <SettingsView v-model="settingsOpen" :initial-tab="settingsTab" />
  </div>
</template>

<script setup>
import { computed, defineAsyncComponent, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { ElMessage } from 'element-plus'
import { EditPen, FolderAdd, PriceTag } from '@element-plus/icons-vue'
import WorkspaceNav from '../platform/WorkspaceNav.vue'
import GlobalTopActions from '../../common/GlobalTopActions.vue'
import WindowControls from '../../common/WindowControls.vue'
import { useDesktopChrome } from '../../utils/desktopChrome'
import NotesSidebar from './NotesSidebar.vue'
import NotesList from './NotesList.vue'
import NotesEditor from './NotesEditor.vue'
import { tt } from './notesText'
import {
  state, ui, sync, filteredNotes, createNote, persistNow, setSideHidden
} from './store'
import './notes.css'

const SettingsView = defineAsyncComponent(() => import('../settings/SettingsView.vue'))
const route = useRoute()
const router = useRouter()
const { topbarClass, onTopbarMouseDown, onTopbarMouseMove, onTopbarMouseUp, onTopbarDblClick } = useDesktopChrome()

const settingsOpen = ref(false)
const settingsTab = ref('')

const sideHidden = computed(() => !!state.settings.sideHidden)
const toggleSide = () => setSideHidden(!sideHidden.value)
const goAi = () => router.push({ path: '/platform', query: { tab: 'ops' } })

// 顶栏快捷操作：新建笔记 / 新建笔记本 / 新建标签（后两者复用左侧栏的新建对话框）
const sidebarRef = ref(null)
const actNewNote = () => { createNote() }
const openSideCreate = async (kind) => {
  if (sideHidden.value) setSideHidden(false)
  await nextTick()
  sidebarRef.value?.openCreate?.(kind)
}
const actNewNotebook = () => openSideCreate('notebook')
const actNewTag = () => openSideCreate('tag')

watch(filteredNotes, (list) => {
  const sid = state.settings.selectedId
  if (sid && list.some((n) => n.id === sid)) return
  // 仅因搜索无结果时保留当前打开的笔记，清空搜索后不会跳回第一条
  if (!list.length && String(ui.search || '').trim()) return
  const next = list.length ? list[0].id : null
  if (state.settings.selectedId !== next) {
    state.settings.selectedId = next
    persistNow()
  }
}, { immediate: true })

/* 列宽拖拽 */
const sideResizing = ref(false)
const listResizing = ref(false)
let dragKind = ''
let startX = 0
let startW = 0

const onResizeMove = (e) => {
  const dx = e.clientX - startX
  if (dragKind === 'side') {
    state.settings.sideWidth = Math.min(460, Math.max(200, startW + dx))
  } else if (dragKind === 'list') {
    state.settings.listWidth = Math.min(560, Math.max(240, startW + dx))
  }
}

const stopResize = () => {
  if (!dragKind) return
  dragKind = ''
  sideResizing.value = false
  listResizing.value = false
  window.removeEventListener('mousemove', onResizeMove)
  window.removeEventListener('mouseup', stopResize)
  document.body.classList.remove('dc-col-resizing')
  persistNow()
}

function startSideResize(e) {
  dragKind = 'side'
  startX = e.clientX
  startW = state.settings.sideWidth
  sideResizing.value = true
  document.body.classList.add('dc-col-resizing')
  window.addEventListener('mousemove', onResizeMove)
  window.addEventListener('mouseup', stopResize)
}

function startListResize(e) {
  dragKind = 'list'
  startX = e.clientX
  startW = state.settings.listWidth
  listResizing.value = true
  document.body.classList.add('dc-col-resizing')
  window.addEventListener('mousemove', onResizeMove)
  window.addEventListener('mouseup', stopResize)
}

/* 全局快捷键（仅当前路由为笔记时生效） */
function onKeydown(e) {
  if (route.path !== '/notes') return
  if (e.isComposing) return
  const mod = e.ctrlKey || e.metaKey
  if (!mod || e.altKey) return
  const k = e.key.toLowerCase()
  if (k === 'n') {
    e.preventDefault()
    createNote()
  } else if (k === 'f') {
    e.preventDefault()
    ui.focusSearchTick++
  } else if (k === 's') {
    e.preventDefault()
    persistNow().then((ok) => {
      if (ok) ElMessage.success(tt('notes.savedToast'))
      else ElMessage.error(tt('notes.storageFull', { detail: sync.error }))
    })
  }
}

onMounted(() => {
  window.addEventListener('keydown', onKeydown)
})

onBeforeUnmount(() => {
  window.removeEventListener('keydown', onKeydown)
  stopResize()
})
</script>
