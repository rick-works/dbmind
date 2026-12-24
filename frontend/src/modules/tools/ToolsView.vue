<template>
  <div class="tools-view">
    <header class="tools-top de-chrome" :class="topbarClass"
            @mousedown="onTopbarMouseDown"
            @mousemove="onTopbarMouseMove"
            @mouseup="onTopbarMouseUp"
            @mouseleave="onTopbarMouseUp"
            @dblclick="onTopbarDblClick">
      <WorkspaceNav
        active="tools"
        :show-side-toggle="true"
        :side-hidden="sideHidden"
        expand-only
        collapse-label="plat.collapseSide"
        expand-label="plat.expandSide"
        @toggle-side="toggleSide"
      />
      <span class="tools-top-label">{{ activeTool ? loc(activeTool.name) : tt('tools.sidebarTitle') }}</span>
      <GlobalTopActions :ai-active="false" @ai="goAi" @settings="settingsOpen = true" />
      <WindowControls />
    </header>

    <div class="tools-body">
      <aside v-if="!sideHidden" class="tools-side" :style="{ width: sideWidth + 'px' }">
        <div class="tools-side-top">
          <div class="tools-search">
            <el-input
              v-model="search"
              size="small"
              clearable
              spellcheck="false"
              :placeholder="tt('tools.searchPlaceholder')"
            >
              <template #prefix><el-icon><Search /></el-icon></template>
            </el-input>
          </div>
          <button
            type="button"
            class="tool-icon-btn tools-collapse-btn"
            :title="$t('plat.collapseSide')"
            @click="sideHidden = true"
          >
            <el-icon><Fold /></el-icon>
          </button>
        </div>
        <div class="tools-tree">
          <div v-if="!groups.length" class="tools-empty">{{ tt('tools.noResult') }}</div>
          <div v-for="g in groups" :key="g.id" class="tools-cat">
            <button type="button" class="tools-cat-head" @click="toggleCat(g.id)">
              <span class="cat-arrow" :class="{ 'is-open': isOpen(g.id) }">
                <el-icon><ArrowRight /></el-icon>
              </span>
              <span class="cat-ic"><el-icon><component :is="g.icon" /></el-icon></span>
              <span class="cat-name">{{ loc(g.name) }}</span>
              <span class="cat-count">{{ g.items.length }}</span>
            </button>
            <div v-show="isOpen(g.id)" class="tools-cat-items">
              <button
                v-for="t in g.items"
                :key="t.id"
                type="button"
                class="tools-item"
                :class="{ active: activeId === t.id }"
                :title="loc(t.name)"
                @click="selectTool(t.id)"
              >
                <span class="item-ic"><el-icon><component :is="t.icon" /></el-icon></span>
                <span class="item-name">{{ loc(t.name) }}</span>
              </button>
            </div>
          </div>
        </div>
      </aside>

      <div
        v-if="!sideHidden"
        class="tools-side-resizer"
        :class="{ dragging: sideResizing }"
        @mousedown.prevent="startResize"
      ></div>

      <main class="tools-main">
        <div class="tools-head">
          <span class="tools-head-ic">
            <el-icon><component :is="activeTool.icon" /></el-icon>
          </span>
          <div class="tools-head-body">
            <div class="tools-head-title">
              <span>{{ loc(activeTool.name) }}</span>
              <span class="tools-head-cat">{{ loc(activeCat.name) }}</span>
            </div>
            <div class="tools-head-desc">{{ loc(activeTool.desc) }}</div>
          </div>
        </div>
        <div class="tools-stage">
          <component v-if="activeComp" :is="activeComp" :key="activeId" v-bind="activeProps" />
        </div>
      </main>
    </div>

    <SettingsView v-model="settingsOpen" :initial-tab="settingsTab" />
  </div>
</template>

<script setup>
import { computed, defineAsyncComponent, onBeforeUnmount, ref } from 'vue'
import { useRouter } from 'vue-router'
import { Fold, ArrowRight, Search } from '@element-plus/icons-vue'
import WorkspaceNav from '../platform/WorkspaceNav.vue'
import GlobalTopActions from '../../common/GlobalTopActions.vue'
import WindowControls from '../../common/WindowControls.vue'
import { useDesktopChrome } from '../../utils/desktopChrome'
import { tt } from './toolsText'
import { readBackendSetting, writeBackendSettingNow } from '../../utils/backendPrefs'
import { TOOLS, TOOL_CATEGORIES, TOOL_BY_ID, loc } from './toolRegistry'
import { TRANSFORM_CONFIGS } from './toolConfigs'
import TransformTool from './TransformTool.vue'
import JsonMergeTool from './JsonMergeTool.vue'
import JwtTool from './JwtTool.vue'
import AesTool from './AesTool.vue'
import RandomTool from './RandomTool.vue'
import ParseTableTool from './ParseTableTool.vue'
import TextStatsTool from './TextStatsTool.vue'
import DiffTool from './DiffTool.vue'
import TimestampTool from './TimestampTool.vue'
import RadixTool from './RadixTool.vue'
import ColorTool from './ColorTool.vue'
import UnitTool from './UnitTool.vue'
import UrlParseTool from './UrlParseTool.vue'
import RegexTool from './RegexTool.vue'
import CronTool from './CronTool.vue'
import Ipv4Tool from './Ipv4Tool.vue'
import QrTool from './QrTool.vue'
import ReferenceTool from './ReferenceTool.vue'
import './tools.css'

const SettingsView = defineAsyncComponent(() => import('../settings/SettingsView.vue'))
const router = useRouter()
const { topbarClass, onTopbarMouseDown, onTopbarMouseMove, onTopbarMouseUp, onTopbarDblClick } = useDesktopChrome()

const COMP_MAP = {
  transform: TransformTool,
  'json-merge': JsonMergeTool,
  jwt: JwtTool,
  aes: AesTool,
  random: RandomTool,
  'parse-table': ParseTableTool,
  'text-stats': TextStatsTool,
  diff: DiffTool,
  timestamp: TimestampTool,
  radix: RadixTool,
  color: ColorTool,
  unit: UnitTool,
  'url-parse': UrlParseTool,
  regex: RegexTool,
  cron: CronTool,
  ipv4: Ipv4Tool,
  qr: QrTool,
  reference: ReferenceTool
}

const ACTIVE_KEY = 'devx-tools-active'
const ACTIVE_BACKEND_KEY = 'ui.toolsActive'
const readActive = () => {
  try {
    const saved = window.localStorage.getItem(ACTIVE_KEY)
    if (saved && TOOL_BY_ID[saved]) return saved
  } catch { /* 忽略 */ }
  return TOOLS[0].id
}

const activeId = ref(readActive())
let activeTouched = false
readBackendSetting(ACTIVE_BACKEND_KEY).then((v) => {
  if (activeTouched) return
  if (v && TOOL_BY_ID[v]) {
    activeId.value = v
    try { window.localStorage.setItem(ACTIVE_KEY, v) } catch { /* ignore */ }
  } else if (activeId.value) {
    writeBackendSettingNow(ACTIVE_BACKEND_KEY, activeId.value)
  }
}).catch(() => { /* 后端不可达：沿用本地 */ })
const search = ref('')
const collapsed = ref(TOOL_CATEGORIES.map((c) => c.id))
const sideHidden = ref(false)
const sideWidth = ref(258)
const sideResizing = ref(false)
const settingsOpen = ref(false)
const settingsTab = ref('')

const activeTool = computed(() => TOOL_BY_ID[activeId.value] || TOOLS[0])
const activeCat = computed(() => TOOL_CATEGORIES.find((c) => c.id === activeTool.value.cat) || TOOL_CATEGORIES[0])
const activeComp = computed(() => COMP_MAP[activeTool.value.comp] || null)
const activeProps = computed(() => {
  const c = activeTool.value.comp
  if (c === 'transform') {
    const cfg = TRANSFORM_CONFIGS[activeTool.value.id]
    return cfg ? { config: cfg } : {}
  }
  if (c === 'parse-table' || c === 'unit' || c === 'reference') {
    return { tool: activeTool.value }
  }
  return {}
})

const normSearch = computed(() => search.value.trim().toLowerCase())
const filteredTools = computed(() => {
  const q = normSearch.value
  if (!q) return TOOLS
  return TOOLS.filter((t) =>
    t.id.toLowerCase().includes(q) ||
    t.name[0].toLowerCase().includes(q) ||
    t.name[1].toLowerCase().includes(q) ||
    t.desc[0].toLowerCase().includes(q) ||
    t.desc[1].toLowerCase().includes(q)
  )
})
const groups = computed(() => {
  const list = TOOL_CATEGORIES.map((cat) => ({
    ...cat,
    items: filteredTools.value.filter((t) => t.cat === cat.id)
  }))
  return normSearch.value ? list.filter((g) => g.items.length) : list
})

const searching = computed(() => normSearch.value !== '')
const isOpen = (id) => (searching.value ? true : !collapsed.value.includes(id))
const toggleCat = (id) => {
  if (searching.value) return
  if (collapsed.value.includes(id)) collapsed.value = collapsed.value.filter((x) => x !== id)
  else collapsed.value = [...collapsed.value, id]
}

const selectTool = (id) => {
  if (!TOOL_BY_ID[id]) return
  activeTouched = true
  activeId.value = id
  try { window.localStorage.setItem(ACTIVE_KEY, id) } catch { /* 忽略 */ }
  writeBackendSettingNow(ACTIVE_BACKEND_KEY, id)
}

const toggleSide = () => { sideHidden.value = !sideHidden.value }
const goAi = () => {
  router.push({ path: '/platform', query: { tab: 'ops' } })
}

// 侧栏宽度拖拽（与平台 / 数据库 / 接口测试工作区一致）
let resizeStartX = 0
let resizeStartW = 0
const onResize = (e) => {
  sideWidth.value = Math.min(440, Math.max(200, resizeStartW + e.clientX - resizeStartX))
}
const stopResize = () => {
  if (!sideResizing.value) return
  sideResizing.value = false
  window.removeEventListener('mousemove', onResize)
  window.removeEventListener('mouseup', stopResize)
  document.body.classList.remove('dc-col-resizing')
}
const startResize = (e) => {
  resizeStartX = e.clientX
  resizeStartW = sideWidth.value
  sideResizing.value = true
  document.body.classList.add('dc-col-resizing')
  window.addEventListener('mousemove', onResize)
  window.addEventListener('mouseup', stopResize)
}

onBeforeUnmount(() => {
  stopResize()
})
</script>

<style scoped>
.tools-collapse-btn { flex-shrink: 0; width: 28px; height: 28px; }
.tools-collapse-btn .el-icon { color: var(--dc-text-dim); font-size: 13px; }
.tools-collapse-btn:hover .el-icon { color: var(--dc-primary); }
.tools-search .el-input__inner { font-size: 12.5px; }
</style>
