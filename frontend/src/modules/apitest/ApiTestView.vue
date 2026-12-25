<template>
  <div class="apitest-view">
    <header class="api-top de-chrome" :class="topbarClass"
            @mousedown="onTopbarMouseDown"
            @mousemove="onTopbarMouseMove"
            @mouseup="onTopbarMouseUp"
            @mouseleave="onTopbarMouseUp"
            @dblclick="onTopbarDblClick">
      <WorkspaceNav
        active="api"
        :show-side-toggle="true"
        :side-hidden="sideHidden"
        expand-only
        collapse-label="plat.collapseSide"
        expand-label="plat.expandSide"
        @toggle-side="toggleSide"
      />

      <!-- 接口测试常用功能：与「服务器」「数据库」顶栏一致，工作区导航右侧竖线之后直显，
           放不下的由 fitApiNav 收进「更多」下拉 -->
      <span class="top-menu-sep" aria-hidden="true"></span>
      <span class="top-menu-title">{{ $t('nav.quickActions') }}</span>
      <div class="top-menu-group" ref="topNavEl">
        <button
          v-for="(mi, i) in API_MENU"
          :key="mi.id"
          v-show="i < menuShownCount"
          type="button"
          class="top-nav-item top-menu-item"
          :class="[mi.mode ? `menu-${mi.id}` : '', { 'is-current': isMenuActive(mi) }]"
          :aria-label="menuLabel(mi)"
          :title="menuLabel(mi)"
          @click="menuRun(mi.id)"
        >
          <el-icon><component :is="mi.icon" /></el-icon>
          <span class="nav-tx">{{ menuLabel(mi) }}</span>
          <span v-if="mi.id === 'mode-capture' && captureCount" class="menu-badge">{{ captureCount }}</span>
        </button>
        <el-dropdown
          v-show="menuMore.length"
          trigger="hover"
          placement="bottom-end"
          popper-class="dc-top-menu"
          @command="menuRun"
        >
          <button
            type="button"
            class="top-nav-item top-nav-more"
            :aria-label="$t('nav.more')"
          >
            <span class="nav-tx">{{ $t('nav.more') }}</span>
            <el-icon class="more-caret"><ArrowDown /></el-icon>
          </button>
          <template #dropdown>
            <el-dropdown-menu>
              <el-dropdown-item
                v-for="mi in menuMore"
                :key="mi.id"
                :command="mi.id"
                :class="{ 'is-current': isMenuActive(mi) }"
              >
                <el-icon><component :is="mi.icon" /></el-icon>
                <span>{{ menuLabel(mi) }}</span>
              </el-dropdown-item>
            </el-dropdown-menu>
          </template>
        </el-dropdown>
      </div>

      <GlobalTopActions :ai-active="false" @ai="goAi" @settings="settingsOpen = true" />
      <WindowControls />
    </header>

    <div class="api-body">
      <aside v-if="!sideHidden" class="api-side" :style="{ width: sideWidth + 'px' }">
        <ApiSidebar
          ref="sidebarRef"
          :mode="mode"
          @open="openRequest"
          @collapse="sideHidden = true"
          @run="openRunDialog"
          @capture-count="captureCount = $event"
        />
      </aside>

      <div
        v-if="!sideHidden"
        class="side-resizer"
        :class="{ dragging: sideResizing }"
        :title="$t('plat.sideResizer')"
        @mousedown.prevent="startResize"
      ></div>

      <main class="api-main">
        <template v-if="openRequests.length">
          <div class="api-tabbar">
            <div class="api-tab-list">
              <button
                v-for="r in openRequests"
                :key="r.id"
                type="button"
                class="api-tab-item"
                :class="{ active: r.id === apiState.activeId }"
                :title="r.url || r.name"
                @click="activate(r.id)"
              >
                <span class="method-tag" :data-method="r.method">{{ r.method }}</span>
                <span class="tab-name">{{ r.name }}</span>
                <span class="tab-close" :title="$t('apitest.closeTab')" @click.stop="closeTab(r.id)">
                  <el-icon><Close /></el-icon>
                </span>
              </button>
            </div>
            <el-tooltip :content="$t('apitest.newRequest')" placement="bottom">
              <button type="button" class="api-tab-add" @click="newRequest">
                <el-icon><Plus /></el-icon>
              </button>
            </el-tooltip>
            <span class="api-tab-spacer"></span>
            <div class="env-picker">
              <el-tooltip :content="$t('apitest.envTitle')" placement="bottom">
                <el-icon class="env-pick-ic"><Operation /></el-icon>
              </el-tooltip>
              <el-select
                :model-value="apiState.activeEnvId"
                size="small"
                class="env-select"
                :teleported="true"
                @update:model-value="apiState.activeEnvId = $event"
              >
                <el-option
                  v-for="env in apiState.environments"
                  :key="env.id"
                  :label="env.name"
                  :value="env.id"
                />
              </el-select>
            </div>
          </div>

          <div class="api-editors">
            <ApiEditor
              v-for="r in openRequests"
              v-show="r.id === apiState.activeId"
              :key="r.id"
              :request="r"
            />
          </div>
        </template>

        <WelcomeBoard v-else :title="$t('apitest.welcome')" :tip="$t('apitest.welcomeTip')">
          <button type="button" class="action-card api" @click="newRequest">
            <span class="ac-ic"><Plus /></span>
            <span class="ac-body">
              <span class="ac-title">{{ $t('apitest.welcomeNew') }}</span>
              <span class="ac-hint">{{ $t('apitest.welcomeNewHint') }}</span>
            </span>
            <el-icon class="ac-arrow"><ArrowRight /></el-icon>
          </button>
          <button type="button" class="action-card curl" @click="curlOpen = true">
            <span class="ac-ic"><Upload /></span>
            <span class="ac-body">
              <span class="ac-title">{{ $t('apitest.welcomeCurl') }}</span>
              <span class="ac-hint">{{ $t('apitest.welcomeCurlHint') }}</span>
            </span>
            <el-icon class="ac-arrow"><ArrowRight /></el-icon>
          </button>
          <button type="button" class="action-card capture" @click="openCapture">
            <span class="ac-ic"><Connection /></span>
            <span class="ac-body">
              <span class="ac-title">{{ $t('apitest.welcomeCapture') }}</span>
              <span class="ac-hint">{{ $t('apitest.welcomeCaptureHint') }}</span>
            </span>
            <el-icon class="ac-arrow"><ArrowRight /></el-icon>
          </button>
        </WelcomeBoard>
      </main>
    </div>

    <EnvironmentDialog v-model="envOpen" />
    <ImportCurlDialog v-model="curlOpen" @imported="onCurlImported" />
    <RunCollectionDialog v-model="runOpen" :requests="runRequests" :scope-name="runScope" />
    <SettingsView v-model="settingsOpen" :initial-tab="settingsTab" />
  </div>
</template>

<script setup>
import { computed, defineAsyncComponent, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { useRouter } from 'vue-router'
import { ElMessage } from 'element-plus'
import {
  Plus, Close, Folder, Connection, Clock, Operation, Upload, VideoPlay, ArrowDown, ArrowRight
} from '@element-plus/icons-vue'
import WorkspaceNav from '../platform/WorkspaceNav.vue'
import WelcomeBoard from '../platform/WelcomeBoard.vue'
import GlobalTopActions from '../../common/GlobalTopActions.vue'
import WindowControls from '../../common/WindowControls.vue'
import { useDesktopChrome } from '../../utils/desktopChrome'
import ApiSidebar from './ApiSidebar.vue'
import ApiEditor from './ApiEditor.vue'
import EnvironmentDialog from './EnvironmentDialog.vue'
import ImportCurlDialog from './ImportCurlDialog.vue'
import RunCollectionDialog from './RunCollectionDialog.vue'
import { t, locale } from '../../utils/i18n'
import {
  apiState, loadWorkspace, persistWorkspace, findRequest, addRequest, allRequests
} from './store'

const SettingsView = defineAsyncComponent(() => import('../settings/SettingsView.vue'))

const router = useRouter()
const { topbarClass, onTopbarMouseDown, onTopbarMouseMove, onTopbarMouseUp, onTopbarDblClick } = useDesktopChrome()
const sidebarRef = ref(null)
const sideHidden = ref(false)
const sideWidth = ref(360)
const sideResizing = ref(false)
const settingsOpen = ref(false)
const settingsTab = ref('')
const envOpen = ref(false)
const curlOpen = ref(false)
const runOpen = ref(false)
const runRequests = ref([])
const runScope = ref('')
const captureCount = ref(0)

loadWorkspace()

const mode = computed({
  get: () => apiState.mode || 'tree',
  set: (v) => { apiState.mode = v }
})

// 顶栏功能菜单：环境管理置顶，随后是侧栏视图（集合 / 抓包 / 历史），其余是常用动作
const API_MENU = [
  { id: 'env', icon: Operation, label: () => t('apitest.envManage') },
  { id: 'mode-tree', icon: Folder, mode: 'tree', label: () => t('apitest.modeCollections') },
  { id: 'mode-capture', icon: Connection, mode: 'capture', label: () => t('apitest.modeCapture') },
  { id: 'mode-history', icon: Clock, mode: 'history', label: () => t('apitest.modeHistory') },
  { id: 'import-curl', icon: Upload, label: () => t('apitest.importCurl') },
  { id: 'run-all', icon: VideoPlay, label: () => t('apitest.runTitle') }
]
const topNavEl = ref(null)
const menuShownCount = ref(API_MENU.length)
const menuMore = computed(() => API_MENU.slice(menuShownCount.value))
const menuLabel = (mi) => mi.label()
const isMenuActive = (mi) => !!mi.mode && mode.value === mi.mode

let navFitRaf = 0
const fitApiNav = () => {
  const nav = topNavEl.value
  if (!nav || !nav.offsetParent) return
  const items = [...nav.querySelectorAll('.top-menu-item')]
  if (!items.length) return
  const more = nav.querySelector('.top-nav-more')
  // 「更多」外包 el-dropdown，v-show 控制的是 wrapper：量宽度/隐藏都得操作 wrapper，
  // 只改按钮 style.display 时 wrapper 仍被 v-show 藏住 → 量出 0 宽 → 多显示一项被裁掉
  const moreWrap = more ? (more.closest('.el-dropdown') || more) : null
  items.forEach((el) => { el.style.display = '' })
  if (moreWrap) moreWrap.style.display = 'none'
  const gap = parseFloat(getComputedStyle(nav).columnGap) || 0
  // 宽度把 margin 算进去（.top-nav-item 带 margin-right:2px，rect.width 不含 margin）
  const outerW = (el) => {
    const cs = getComputedStyle(el)
    return el.getBoundingClientRect().width + (parseFloat(cs.marginLeft) || 0) + (parseFloat(cs.marginRight) || 0)
  }
  const widths = items.map(outerW)
  const avail = nav.clientWidth
  const total = widths.reduce((a, b) => a + b, 0) + gap * Math.max(0, widths.length - 1)
  let count = items.length
  if (total > avail + 1) {
    if (moreWrap) moreWrap.style.display = ''
    const moreW = more ? outerW(more) : 0
    const limit = avail - (more ? moreW + gap : 0)
    let used = 0
    count = 0
    for (let i = 0; i < widths.length; i++) {
      const add = widths[i] + (i === 0 ? 0 : gap)
      if (used + add > limit + 1) break
      used += add
      count++
    }
  }
  items.forEach((el, i) => { el.style.display = i < count ? '' : 'none' })
  if (moreWrap) moreWrap.style.display = count < items.length ? '' : 'none'
  menuShownCount.value = count
}
const onApiNavResize = () => {
  if (navFitRaf) return
  navFitRaf = requestAnimationFrame(() => { navFitRaf = 0; fitApiNav() })
}

const menuRun = (id) => {
  if (id === 'mode-tree') { mode.value = 'tree'; return }
  if (id === 'mode-capture') { mode.value = 'capture'; return }
  if (id === 'mode-history') { mode.value = 'history'; return }
  if (id === 'env') { envOpen.value = true; return }
  if (id === 'import-curl') { curlOpen.value = true; return }
  if (id === 'run-all') {
    const requests = allRequests()
    if (!requests.length) { ElMessage.warning(t('apitest.runEmpty')); return }
    openRunDialog({ requests, scopeName: t('apitest.runAll') })
  }
}

const openRequests = computed(() =>
  apiState.tabs.map((id) => findRequest(id)).filter(Boolean)
)

const openRequest = (req) => {
  if (!req?.id) return
  if (!apiState.tabs.includes(req.id)) apiState.tabs.push(req.id)
  apiState.activeId = req.id
}

const activate = (id) => {
  if (apiState.tabs.includes(id)) apiState.activeId = id
}

const closeTab = (id) => {
  const idx = apiState.tabs.indexOf(id)
  if (idx === -1) return
  apiState.tabs.splice(idx, 1)
  if (apiState.activeId === id) {
    apiState.activeId = apiState.tabs[idx] || apiState.tabs[idx - 1] || ''
  }
}

const newRequest = () => {
  const req = addRequest('')
  openRequest(req)
}

const openCapture = () => { mode.value = 'capture' }

const onCurlImported = (req) => {
  if (!req) return
  openRequest(req)
  ElMessage.success(t('apitest.importCurlDone'))
}

const openRunDialog = ({ requests, scopeName }) => {
  if (!requests?.length) return
  runRequests.value = requests
  runScope.value = scopeName || ''
  runOpen.value = true
}

const toggleSide = () => { sideHidden.value = !sideHidden.value }

const goAi = () => {
  router.push({ path: '/platform', query: { tab: 'ops' } })
}

// 侧栏宽度拖拽（与平台 / 数据库工作区一致）
let resizeStartX = 0
let resizeStartW = 0
const onResize = (e) => {
  sideWidth.value = Math.min(620, Math.max(240, resizeStartW + e.clientX - resizeStartX))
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

watch(() => [apiState.activeId, apiState.tabs.length], () => {
  if (!apiState.tabs.length) {
    if (apiState.activeId) apiState.activeId = ''
    return
  }
  if (!apiState.tabs.includes(apiState.activeId)) {
    apiState.activeId = apiState.tabs[apiState.tabs.length - 1]
  }
})

watch(captureCount, () => { nextTick(onApiNavResize) })
// 切换语言后菜单文字长度会变（中文 → 英文更长），重新量宽决定哪些项收进「更多」
watch(locale, () => { nextTick(onApiNavResize) })

let saveTimer = 0
watch(apiState, () => {
  clearTimeout(saveTimer)
  saveTimer = setTimeout(persistWorkspace, 200)
}, { deep: true })

onMounted(() => {
  window.addEventListener('resize', onApiNavResize)
  if (document.fonts?.ready) document.fonts.ready.then(() => onApiNavResize()).catch(() => {})
  nextTick(onApiNavResize)
})

onBeforeUnmount(() => {
  clearTimeout(saveTimer)
  persistWorkspace()
  stopResize()
  window.removeEventListener('resize', onApiNavResize)
  if (navFitRaf) cancelAnimationFrame(navFitRaf)
})
</script>

<style scoped>
.apitest-view { height: 100%; display: flex; flex-direction: column; background: var(--dc-bg); color: var(--dc-text); overflow: hidden; }
.api-top {
  height: 40px; flex-shrink: 0; display: flex; align-items: center; justify-content: flex-start;
  padding: 0 16px 0 10px;
  background: linear-gradient(180deg, var(--dc-bg-card), var(--dc-bg-soft));
  border-bottom: 1px solid var(--dc-border);
  box-shadow: 0 1px 8px var(--dc-shadow-sm);
  position: relative; z-index: 5;
}
/* 顶栏功能菜单：一级工作区导航右侧的二级工具条，字号/字重/亮度低一档 */
.api-top .top-menu-sep { width: 1px; height: 16px; flex: 0 0 auto; margin: 0 10px; background: var(--dc-border); }
.api-top .top-menu-title {
  flex-shrink: 0; margin-right: 4px; font-size: calc(var(--dc-nav-fs, 14px) - 1px); font-weight: 400;
  color: var(--dc-text-mid); white-space: nowrap; user-select: none;
}
.api-top .top-menu-group { flex: 1 1 auto; min-width: 0; display: flex; align-items: center; gap: 2px; overflow: hidden; }
.api-top .top-nav-item.top-menu-item,
.api-top .top-nav-item.top-nav-more { border: 1px solid transparent; background: transparent; font-family: inherit; }
.api-top .top-nav-item {
  display: inline-flex; align-items: center; gap: 4px; flex-shrink: 0;
  padding: 0 9px; margin-right: 1px; height: 28px; min-height: 28px; line-height: 1;
  font-size: calc(var(--dc-nav-fs, 14px) - 1px); font-weight: 400; color: var(--dc-text-mid);
  border-radius: 7px; cursor: pointer; transition: all .15s; user-select: none;
}
.api-top .top-nav-item:hover { background: var(--dc-primary-wash); color: var(--dc-primary); }
.api-top .top-nav-item.is-current { color: var(--dc-primary); background: var(--dc-primary-wash); font-weight: 600; }
.api-top .top-nav-item .el-icon {
  font-size: calc(var(--dc-nav-fs, 14px) - 1px);
  display: inline-flex; align-items: center; justify-content: center;
  line-height: 1; flex: 0 0 auto;
}
.api-top .top-nav-more .more-caret { font-size: 12px; margin-left: 1px; transition: transform .15s; }
.api-top .top-nav-more:hover .more-caret { transform: rotate(180deg); }
.api-top .el-dropdown:focus,
.api-top .el-dropdown:focus-visible,
.api-top .el-dropdown:focus-within,
.api-top .top-nav-more:focus,
.api-top .top-nav-more:focus-visible,
.api-top .top-nav-more:focus-within { outline: none; box-shadow: none; }
.menu-badge {
  min-width: 16px; height: 16px; padding: 0 4px; margin-left: 1px;
  display: inline-flex; align-items: center; justify-content: center;
  border-radius: 999px; background: var(--dc-primary); color: #fff;
  font-size: 10px; font-weight: 700; font-variant-numeric: tabular-nums;
}

.api-body { flex: 1; min-height: 0; display: flex; position: relative; }
.api-side {
  flex-shrink: 0; display: flex; flex-direction: column; min-width: 0; min-height: 0;
  background: linear-gradient(180deg, var(--dc-bg-sidebar), var(--dc-bg-input));
  border-right: 1px solid var(--dc-border);
}
.side-resizer { width: 4px; flex-shrink: 0; cursor: col-resize; background: transparent; transition: background .15s; }
.side-resizer:hover, .side-resizer.dragging { background: var(--dc-primary-light); }
.api-main { flex: 1; min-width: 0; min-height: 0; display: flex; flex-direction: column; overflow: hidden; background: var(--dc-bg); }

.api-tabbar {
  flex-shrink: 0; display: flex; align-items: stretch; padding: 0;
  background: var(--dc-bg-input); border-bottom: 1px solid var(--dc-border);
}
.api-tab-list { display: flex; align-items: stretch; min-width: 0; overflow-x: auto; scrollbar-width: none; }
.api-tab-list::-webkit-scrollbar { display: none; }
.api-tab-item {
  display: inline-flex; align-items: center; gap: 7px; height: 36px; max-width: 240px;
  padding: 0 12px 0 14px; border: none; border-radius: 0;
  background: var(--dc-bg-input); color: var(--dc-text-dim);
  font-family: inherit; font-size: var(--dc-tab-fs, 13.5px); font-weight: 400;
  cursor: default; flex-shrink: 0; position: relative;
  transition: color .15s, background .15s;
}
.api-tab-item:hover { background: var(--dc-bg-hover); color: var(--dc-text); }
.api-tab-item.active { background: var(--dc-primary-wash); color: var(--dc-primary); font-weight: 600; }
.api-tab-item.active:hover { background: var(--dc-primary-wash); color: var(--dc-primary); }
.api-tab-item .method-tag { height: 17px; min-width: 38px; font-size: 9.5px; }
.tab-name { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.tab-close {
  display: inline-flex; align-items: center; justify-content: center;
  width: 15px; height: 15px; margin-left: 2px; border-radius: 50%;
  color: inherit; opacity: .7; flex-shrink: 0;
  transition: background .15s, color .15s, opacity .15s;
}
.tab-close:hover { background: var(--dc-text-weak); color: #fff; opacity: 1; }
.tab-close .el-icon { font-size: 12px; }
.api-tab-add {
  display: inline-flex; align-items: center; justify-content: center;
  width: 36px; height: 36px; border: none; border-radius: 0;
  background: transparent; color: var(--dc-text-dim); cursor: pointer; flex-shrink: 0;
  transition: background .15s, color .15s;
}
.api-tab-add:hover { color: var(--dc-primary); background: var(--dc-bg-hover); }
.api-tab-spacer { flex: 1; min-width: 8px; }
.env-picker {
  display: inline-flex; align-items: center; gap: 5px;
  padding: 0 10px 0 4px; flex-shrink: 0; min-width: 0;
}
.env-pick-ic { font-size: 14px; color: var(--dc-text-dim); flex-shrink: 0; }
.env-select { width: 148px; }
.env-select :deep(.el-select__wrapper) {
  background: var(--dc-bg-soft);
  box-shadow: inset 0 0 0 1px var(--dc-border);
  border-radius: 6px;
  min-height: 26px;
  font-size: 12.5px;
}
.env-select :deep(.el-select__wrapper:hover) { box-shadow: inset 0 0 0 1px var(--dc-border-hover); }
.env-select :deep(.el-select__selected-item) { color: var(--dc-text); }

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

.api-editors { flex: 1; min-height: 0; position: relative; }
.api-editors > * { height: 100%; }

/* 空态复用服务器 / 数据库同一套欢迎页（WelcomeBoard）：让网格光晕背景铺满内容区 */
.api-main :deep(.home-ws) { flex: 1; min-height: 0; height: auto; }

/* 窄屏：工作区入口收成纯图标后，功能菜单与右侧图标组也收紧间距，避免「更多」被挤压裁切 */
@media (max-width: 1280px) {
  .api-top .top-menu-title { display: none; }
}
@media (max-width: 1160px) {
  .api-top .top-menu-sep { margin: 0 4px; }
  .api-top .top-nav-item { padding: 0 7px; }
}
</style>
