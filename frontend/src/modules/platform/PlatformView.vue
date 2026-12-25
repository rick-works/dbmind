<template>
  <div class="platform-view">
    <header class="plat-top de-chrome" :class="topbarClass"
            @mousedown="onTopbarMouseDown"
            @mousemove="onTopbarMouseMove"
            @mouseup="onTopbarMouseUp"
            @mouseleave="onTopbarMouseUp"
            @dblclick="onTopbarDblClick">
      <WorkspaceNav
        :active="active"
        :show-side-toggle="showSidebar"
        :side-hidden="sideHidden"
        expand-only
        collapse-label="plat.collapseSide"
        expand-label="plat.expandSide"
        @toggle-side="onToggleSide"
      />

      <!-- 服务器工作区常用功能：仅点「服务器」时显示，竖线之后、窄屏放不下的收进「更多」 -->
      <template v-if="active === 'ops'">
        <span class="top-menu-sep" aria-hidden="true"></span>
        <span class="top-menu-title">{{ $t('nav.quickActions') }}</span>
        <div class="top-menu-group" ref="opsNavEl">
          <button
            v-for="(mi, i) in OPS_MENU"
            :key="mi.id"
            v-show="i < opsMenuShownCount"
            type="button"
            class="top-nav-item top-menu-item"
            :class="{ 'is-disabled': mi.needHost && !selectedHost }"
            :aria-label="mi.label()"
            :title="mi.needHost && !selectedHost ? $t('plat.ops.pickHostFirst') : mi.label()"
            @click="opsMenuRun(mi.id)"
          >
            <el-icon><component :is="mi.icon" /></el-icon>
            <span class="nav-tx">{{ mi.label() }}</span>
          </button>
          <el-dropdown
            v-show="opsMenuMore.length"
            trigger="hover"
            placement="bottom-end"
            popper-class="dc-top-menu"
            @command="opsMenuRun"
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
                  v-for="mi in opsMenuMore"
                  :key="mi.id"
                  :command="mi.id"
                  :class="{ 'is-disabled': mi.needHost && !selectedHost }"
                >
                  <el-icon><component :is="mi.icon" /></el-icon>
                  <span>{{ mi.label() }}</span>
                </el-dropdown-item>
              </el-dropdown-menu>
            </template>
          </el-dropdown>
        </div>
      </template>

      <GlobalTopActions :ai-active="aiOpen && active === 'ops'" @ai="toggleAi" @settings="openSettings('')" />
      <WindowControls />
    </header>

    <div class="plat-body">
      <aside v-if="showSidebar && !sideHidden" class="plat-side" :style="{ width: sideWidth + 'px' }">
        <HomeSidebar
          v-if="active === 'home'"
          :hosts="hosts"
          :connections="connections"
          @open-host="openHost"
          @open-connection="openDbConnection"
          @refresh="refreshAll"
          @collapse="sideHidden = true"
        />
        <ServerSidebar
          v-else
          ref="sidebarRef"
          v-model:groups="hostGroups"
          v-model:pins="hostPins"
          :hosts="hosts"
          :selected-id="selectedHostId"
          :active="active === 'ops'"
          @select="selectHost"
          @new-host="openHostDialog(null, $event)"
          @edit-host="openHostDialog"
          @deleted="onHostDeleted"
          @changed="onTreeChanged"
          @refresh="refreshAll"
          @collapse="sideHidden = true"
        />
      </aside>

      <div
        v-if="showSidebar && !sideHidden"
        class="side-resizer"
        :class="{ dragging: sideResizing }"
        :title="$t('plat.sideResizer')"
        @mousedown.prevent="startSideResize"
      ></div>

      <main class="plat-main" :class="{ 'has-side-resizer': showSidebar && !sideHidden }">
        <HomeWorkspace
          v-show="active === 'home'"
          @new-host="openHostDialog()"
          @new-db="openNewDbConnection"
          @settings="openSettings('')"
        />

        <!-- 三个工作区都用 v-show 保留实例：切到首页/设置/数据库再切回来，
             当前服务器页签、主机内的子页签（终端/文件/进程…）与输入状态原样还在 -->
        <div v-show="active === 'ops'" class="ops-workspace">
          <div v-if="openHosts.length" class="host-tabbar">
              <div class="host-tab-list">
                <button
                  v-for="h in openHosts"
                  :key="h.id"
                  class="host-tab-item"
                  :class="{ active: h.id === selectedHostId }"
                  :title="`${h.name} · ${h.username}@${h.host}:${h.port}`"
                  @click="selectHost(h)"
                  @contextmenu.prevent="showHostTabCtx($event, h)"
                >
                  <HostTypeIcon :os="h.os" />
                  <i
                    class="tab-conn-dot"
                    :class="{ 'is-on': isRdpHost(h) ? hostTermStatus[h.id] === 'rdp' : hostTermStatus[h.id] === 'open' }"
                  ></i>
                  <span class="tab-name">{{ h.name }}</span>
                  <span class="tab-close" :title="$t('plat.ops.tabs.close')" @click.stop="closeHostTab(h.id)">
                    <el-icon><Close /></el-icon>
                  </span>
                </button>
              </div>
              <el-tooltip :content="$t('plat.ops.newHost')" placement="bottom">
                <button class="host-tab-add" @click="openHostDialog()">
                  <el-icon><Plus /></el-icon>
                </button>
              </el-tooltip>
            </div>
            <div v-if="openHosts.length" class="host-tab-panes">
              <HostDetail
                v-for="h in openHosts"
                v-show="h.id === selectedHostId"
                :key="h.id"
                :host="h"
                :ref="(el) => setHostDetailRef(h.id, el)"
                @edit="openHostDialog($event)"
                @deleted="onHostDeleted"
                @term-status="(s) => hostTermStatus[h.id] = s"
                @term-command="(cmd) => onHostTermCommand(h, cmd)"
                @term-input="(data) => onHostTermInput(h.id, data)"
                @host-updated="onHostUpdated"
              />
            </div>
            <WelcomeBoard v-else :title="$t('plat.ops.welcome')" :tip="$t('plat.ops.welcomeTip')" :cols="2">
              <button type="button" class="action-card host" @click="openHostDialog()">
                <span class="ac-ic"><Monitor /></span>
                <span class="ac-body">
                  <span class="ac-title">{{ $t('plat.home.actHost') }}</span>
                  <span class="ac-hint">{{ $t('plat.home.actHostHint') }}</span>
                </span>
                <el-icon class="ac-arrow"><ArrowRight /></el-icon>
              </button>
              <button type="button" class="action-card ai" @click="openAiAssistant">
                <span class="ac-ic"><AiMark :size="24" /></span>
                <span class="ac-body">
                  <span class="ac-title">{{ $t('plat.home.actAi') }}</span>
                  <span class="ac-hint">{{ $t('plat.home.actAiHint') }}</span>
                </span>
                <el-icon class="ac-arrow"><ArrowRight /></el-icon>
              </button>
            </WelcomeBoard>
          <OpsTermToolbar
            v-if="!selectedIsRdp"
            :hosts="toolbarHosts"
            :selected-host-id="toolbarSelectedHostId"
            :term-status="hostTermStatus"
            @run-pty="onToolbarRunPty"
          />
        </div>
      </main>

      <div
        v-show="active === 'ops' && aiOpen"
        class="ai-resizer"
        :class="{ dragging: aiResizing }"
        :title="$t('plat.ai.resizer')"
        @mousedown.prevent="startAiResize"
      ></div>

      <AiOpsPanel
        v-show="active === 'ops' && aiOpen"
        class="plat-ai-col"
        :style="{ '--ai-w': aiWidth + 'px' }"
        :host="selectedHost"
        :active="active === 'ops' && aiOpen"
        @open-settings="openSettings('ai')"
        @changed="loadHome"
      >
        <template #close>
          <el-tooltip :content="$t('plat.common.close')" placement="left">
            <button class="dc-btn-icon" type="button" @click="aiOpen = false"><el-icon><Close /></el-icon></button>
          </el-tooltip>
        </template>
      </AiOpsPanel>
    </div>

    <ul
      v-if="hostTabCtx.show"
      class="host-tab-ctx"
      :style="{ left: hostTabCtx.x + 'px', top: hostTabCtx.y + 'px' }"
      @click.stop
      @contextmenu.prevent
    >
      <li class="ctx-item" @click="reconnectHostTab">
        <el-icon><Refresh /></el-icon><span>{{ $t('plat.ops.tabs.reconnect') }}</span>
      </li>
      <li class="divider" />
      <li class="ctx-item" @click="hostTabCtxClose('self')">
        <el-icon><Close /></el-icon><span>{{ $t('tab.closeSelf') }}</span>
      </li>
      <li class="ctx-item" @click="hostTabCtxClose('others')">
        <el-icon><CircleClose /></el-icon><span>{{ $t('tab.closeOthers') }}</span>
      </li>
      <li class="ctx-item" @click="hostTabCtxClose('left')">
        <el-icon><ArrowLeft /></el-icon><span>{{ $t('tab.closeLeft') }}</span>
      </li>
      <li class="ctx-item" @click="hostTabCtxClose('right')">
        <el-icon><ArrowRight /></el-icon><span>{{ $t('tab.closeRight') }}</span>
      </li>
      <li class="divider" />
      <li class="ctx-item" @click="hostTabCtxClose('all')">
        <el-icon><Delete /></el-icon><span>{{ $t('tab.closeAll') }}</span>
      </li>
    </ul>

    <HostDialog
      v-model="hostDialogOpen"
      :host="editingHost"
      :groups="hostGroupOptions"
      :default-group="newHostGroup"
      @saved="onHostSaved"
      @group-created="onHostGroupCreated"
    />

    <!-- 统一设置入口：与数据库工作区共用同一个设置弹窗（全局 / 服务器 / 数据库） -->
    <SettingsView v-model="settingsOpen" :initial-tab="settingsTab" />
  </div>
</template>

<script setup>
import { computed, defineAsyncComponent, nextTick, onActivated, onBeforeUnmount, onMounted, reactive, ref, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { ElMessage } from 'element-plus'
import {
  Monitor, Plus, Close, ArrowRight, ArrowLeft, ArrowDown, CircleClose, Delete, Refresh,
  FolderAdd
} from '@element-plus/icons-vue'
import GlobalTopActions from '../../common/GlobalTopActions.vue'
import WindowControls from '../../common/WindowControls.vue'
import { useDesktopChrome } from '../../utils/desktopChrome'
import AiMark from '../../common/AiMark.vue'
import WorkspaceNav from './WorkspaceNav.vue'
import HomeSidebar from './HomeSidebar.vue'
import HomeWorkspace from './HomeWorkspace.vue'
import WelcomeBoard from './WelcomeBoard.vue'
import HostDetail from './HostDetail.vue'
import HostDialog from './HostDialog.vue'
import HostTypeIcon from './HostTypeIcon.vue'
import OpsTermToolbar from './OpsTermToolbar.vue'
import AiOpsPanel from './AiOpsPanel.vue'
import ServerSidebar from './ServerSidebar.vue'
import { t, locale } from '../../utils/i18n'
import { errMsg } from '../../utils/errMsg'
import { aiPanelWidth, clampAiPanelWidth, saveAiPanelWidth } from '../../utils/aiPanelWidth'
import { addToolbarHistory, isRdpHost, opsToolbarPrefs } from '../../utils/opsToolbar'
import { listConnections, queryTrend } from '../../api'
import {
  listOpsHosts, listOpsRuns, getOpsSettings, saveOpsSettings
} from '../../api/ops'
// 统一设置弹窗：右上角设置图标打开（全局 / 服务器 / 数据库），与数据库工作区共用
const SettingsView = defineAsyncComponent(() => import('../settings/SettingsView.vue'))

const router = useRouter()
const route = useRoute()
const { topbarClass, onTopbarMouseDown, onTopbarMouseMove, onTopbarMouseUp, onTopbarDblClick } = useDesktopChrome()

const initialTab = String(route.query.tab || '')
// 设置已改为弹窗（不再占工作区）：旧链接 ?tab=settings 仍兼容，挂载后直接打开设置弹窗
const active = ref(initialTab === 'ops' ? 'ops' : 'home')
const settingsOpen = ref(initialTab === 'settings')
const settingsTab = ref(String(route.query.stab || ''))
const aiOpen = ref(true)
const hosts = ref([])
const runs = ref([])
const connections = ref([])
const queryTotal7d = ref(0)
const selectedHostId = ref('')
const openHostIds = ref([])
// 每台主机的终端连接状态：'open' 时 tab 栏显示绿点，否则灰点（由 HostDetail 通过 term-status 上报）
const hostTermStatus = reactive({})
const sideHidden = ref(false)
// 因把右侧 AI 面板往左拖宽而自动收起左侧主机树时置真；面板收起/离开工作区/拖回时还原
const sideAutoHidden = ref(false)
const onToggleSide = () => {
  sideAutoHidden.value = false
  sideHidden.value = !sideHidden.value
}
const sideWidth = ref(360)
const sideResizing = ref(false)
// AI 面板宽度拖拽（与数据库工作区 AI 侧栏共用宽度偏好：utils/aiPanelWidth.js）
const aiWidth = aiPanelWidth
const aiResizing = ref(false)
let aiResizeStartX = 0
let aiResizeStartW = 0
const onAiResize = (e) => {
  // 面板在右侧：往左拖（clientX 变小）变宽
  aiWidth.value = clampAiPanelWidth(aiResizeStartW + (aiResizeStartX - e.clientX))
  // 只有把 AI 面板往左拖宽时才自动收起左侧主机树；往右拖回或原地松开不收起
  if (e.clientX < aiResizeStartX) {
    if (!sideHidden.value) {
      sideHidden.value = true
      sideAutoHidden.value = true
    }
  } else if (e.clientX > aiResizeStartX && sideAutoHidden.value) {
    sideHidden.value = false
    sideAutoHidden.value = false
  }
}
const stopAiResize = () => {
  if (!aiResizing.value) return
  aiResizing.value = false
  window.removeEventListener('mousemove', onAiResize)
  window.removeEventListener('mouseup', stopAiResize)
  document.body.classList.remove('dc-col-resizing')
  saveAiPanelWidth(aiWidth.value)
}
const startAiResize = (e) => {
  aiResizeStartX = e.clientX
  aiResizeStartW = aiWidth.value
  aiResizing.value = true
  document.body.classList.add('dc-col-resizing')
  window.addEventListener('mousemove', onAiResize)
  window.addEventListener('mouseup', stopAiResize)
}
const sidebarRef = ref(null)
const hostDialogOpen = ref(false)
const editingHost = ref(null)
const newHostGroup = ref('')
const hostGroups = ref([])
const hostPins = ref([])

// 服务器顶栏常用功能（与数据库顶栏菜单同位置：工作区导航右侧、竖线之后）
const OPS_MENU = [
  { id: 'newHost', icon: Plus, label: () => t('plat.ops.newHost') },
  { id: 'newFolder', icon: FolderAdd, label: () => t('plat.tree.menu.newFolder') }
]
const opsNavEl = ref(null)
const opsMenuShownCount = ref(OPS_MENU.length)
const opsMenuMore = computed(() => OPS_MENU.slice(opsMenuShownCount.value))
let opsNavFitRaf = 0
const fitOpsNav = () => {
  const nav = opsNavEl.value
  if (!nav || !nav.offsetParent) return
  const items = [...nav.querySelectorAll('.top-menu-item')]
  if (!items.length) return
  const more = nav.querySelector('.top-nav-more')
  // 「更多」外包 el-dropdown，v-show 控制的是 wrapper：量宽度/隐藏都得操作 wrapper，
  // 只改按钮 style.display 时 wrapper 仍被 v-show 藏住 → 量出 0 宽 → 多显示一项被裁掉
  const moreWrap = more ? (more.closest('.el-dropdown') || more) : null
  // 先全部直显、藏掉「更多」量完整宽度，再从右往左决定哪些能直显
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
  opsMenuShownCount.value = count
}
const onOpsNavResize = () => {
  if (opsNavFitRaf) return
  opsNavFitRaf = requestAnimationFrame(() => { opsNavFitRaf = 0; fitOpsNav() })
}
const opsMenuRun = (id) => {
  if (id === 'newHost') { openHostDialog(); return }
  if (id === 'newFolder') { sidebarRef.value?.createGroup(''); return }
}

const selectedHost = computed(() => hosts.value.find((h) => h.id === selectedHostId.value) || null)
// RDP 主机用 HostDetail 自带的 RDP 底部工具栏，不显示 SSH 终端工具栏
const selectedIsRdp = computed(() => isRdpHost(selectedHost.value))
const openHosts = computed(() =>
  openHostIds.value.map((id) => hosts.value.find((h) => h.id === id)).filter(Boolean))
// RDP 主机没有 SSH 终端，底部批量命令工具栏只面向 SSH 主机
const toolbarHosts = computed(() => openHosts.value.filter((h) => !isRdpHost(h)))
const toolbarSelectedHostId = computed(() =>
  isRdpHost(selectedHost.value) ? '' : selectedHostId.value)
const showSidebar = computed(() => active.value === 'home' || active.value === 'ops')

const loadHosts = async (silent = false) => {
  try {
    hosts.value = (await listOpsHosts()) || []
    const ids = new Set(hosts.value.map((h) => h.id))
    openHostIds.value = openHostIds.value.filter((id) => ids.has(id))
    if (selectedHostId.value && !ids.has(selectedHostId.value)) {
      selectedHostId.value = openHostIds.value[openHostIds.value.length - 1] || ''
    }
  } catch (e) {
    if (!silent) ElMessage.error(errMsg(e))
    hosts.value = []
    openHostIds.value = []
    selectedHostId.value = ''
  }
}

const loadHome = async () => {
  const [r, c, trend] = await Promise.all([
    listOpsRuns({ limit: 30 }).catch(() => []),
    listConnections().catch(() => []),
    queryTrend(7).catch(() => null)
  ])
  runs.value = r || []
  connections.value = Array.isArray(c) ? c : []
  const items = Array.isArray(trend?.items) ? trend.items : []
  queryTotal7d.value = items.reduce((n, it) => n + Number(it.ok || 0) + Number(it.fail || 0), 0)
}

const hostGroupOptions = computed(() => {
  const set = new Set()
  const add = (raw) => {
    const segs = String(raw || '').split('/').map((s) => s.trim()).filter(Boolean)
    let cur = ''
    for (const s of segs) {
      cur = cur ? cur + '/' + s : s
      set.add(cur)
    }
  }
  for (const h of hosts.value) add(h.group)
  for (const g of hostGroups.value) add(g)
  return Array.from(set).sort((a, b) => a.localeCompare(b, 'zh-CN'))
})

const loadGroupSettings = async () => {
  try {
    const s = await getOpsSettings()
    hostGroups.value = Array.isArray(s?.hostGroups) ? s.hostGroups : []
    hostPins.value = Array.isArray(s?.hostPins) ? s.hostPins : []
  } catch { /* 保留当前分组 */ }
}


const refreshAll = async () => {
  await Promise.all([loadHosts(), loadHome(), loadGroupSettings()])
}

// 侧栏宽度拖拽（与数据库工作区左侧树一致）
let sideResizeStartX = 0
let sideResizeStartW = 0
const onSideResize = (e) => {
  sideWidth.value = Math.min(620, Math.max(240, sideResizeStartW + e.clientX - sideResizeStartX))
}
const stopSideResize = () => {
  sideResizing.value = false
  window.removeEventListener('mousemove', onSideResize)
  window.removeEventListener('mouseup', stopSideResize)
  document.body.classList.remove('dc-col-resizing')
}
const startSideResize = (e) => {
  sideResizeStartX = e.clientX
  sideResizeStartW = sideWidth.value
  sideResizing.value = true
  document.body.classList.add('dc-col-resizing')
  window.addEventListener('mousemove', onSideResize)
  window.addEventListener('mouseup', stopSideResize)
}

const openHostTab = (id) => {
  if (!id) return
  if (!openHostIds.value.includes(id)) openHostIds.value.push(id)
  selectedHostId.value = id
}

const ensureActiveHost = () => {
  if (selectedHostId.value && openHosts.value.some((h) => h.id === selectedHostId.value)) return
  // 点「服务器」不再自动打开第一台主机：只恢复已打开的页签，没打开过就显示空态，
  // 由用户在左侧「我的连接」里自己点选（用户要求「点服务器，不用默认打开一个链接」）。
  if (openHosts.value.length) selectedHostId.value = openHosts.value[0].id
}

const closeHostTab = (id) => {
  const idx = openHostIds.value.indexOf(id)
  if (idx === -1) return
  delete hostTermStatus[id]
  openHostIds.value.splice(idx, 1)
  if (selectedHostId.value === id) {
    selectedHostId.value = openHostIds.value[idx] || openHostIds.value[idx - 1] || ''
  }
}

// 多机页签右键菜单：重新连接 / 关闭当前 / 关闭其他 / 关闭左侧 / 关闭右侧 / 关闭所有
const hostTabCtx = ref({ show: false, x: 0, y: 0, hostId: '' })
const hostDetailRefs = {}
const setHostDetailRef = (id, el) => {
  if (el) hostDetailRefs[id] = el
  else delete hostDetailRefs[id]
}
// 终端底部工具栏：批量发到每台已打开主机的 PTY、终端交互命令自动入历史、同步输入广播
const onToolbarRunPty = async ({ command, targetIds }) => {
  if (!command || !Array.isArray(targetIds) || !targetIds.length) return
  await Promise.all(targetIds.map((id) => hostDetailRefs[id]?.sendToTerminal?.(command)))
}
const onHostTermCommand = (h, cmd) => addToolbarHistory(cmd, { host: h?.name || '', scope: 'term' })
const onHostTermInput = (hostId, data) => {
  if (!opsToolbarPrefs.value.syncInput || !data) return
  for (const h of openHosts.value) {
    if (h.id !== hostId) hostDetailRefs[h.id]?.sendRawInput?.(data)
  }
}
const showHostTabCtx = (e, h) => {
  if (!h?.id) return
  hostTabCtx.value = { show: true, x: e.clientX, y: e.clientY, hostId: h.id }
  nextTick(() => {
    const el = document.querySelector('.host-tab-ctx')
    if (!el) return
    const rect = el.getBoundingClientRect()
    if (rect.right > window.innerWidth) hostTabCtx.value.x = Math.max(4, window.innerWidth - rect.width - 4)
    if (rect.bottom > window.innerHeight) hostTabCtx.value.y = Math.max(4, window.innerHeight - rect.height - 4)
  })
}
const closeHostTabCtx = () => { hostTabCtx.value.show = false }
const onHostTabCtxMouseDown = (e) => {
  const t = e.target
  if (t && t.closest && t.closest('.host-tab-ctx')) return
  closeHostTabCtx()
}
const onHostTabCtxKey = (e) => { if (e.key === 'Escape') closeHostTabCtx() }
const reconnectHostTab = () => {
  const id = hostTabCtx.value.hostId
  closeHostTabCtx()
  if (!id || !openHostIds.value.includes(id)) return
  if (selectedHostId.value !== id) selectedHostId.value = id
  nextTick(() => hostDetailRefs[id]?.reconnect?.())
}
const hostTabCtxClose = (mode) => {
  const targetId = hostTabCtx.value.hostId
  closeHostTabCtx()
  const ids = openHostIds.value.slice()
  const idx = ids.indexOf(targetId)
  if (idx === -1) return
  if (mode === 'self') { closeHostTab(targetId); return }
  let keep = ids
  if (mode === 'others') keep = ids.filter((id) => id === targetId)
  else if (mode === 'left') keep = ids.slice(idx)
  else if (mode === 'right') keep = ids.slice(0, idx + 1)
  else if (mode === 'all') keep = []
  const keepSet = new Set(keep)
  for (const id of ids) if (!keepSet.has(id)) delete hostTermStatus[id]
  openHostIds.value = keep
  if (!keep.includes(selectedHostId.value)) {
    selectedHostId.value = keep.includes(targetId) ? targetId : (keep[0] || '')
  }
}

// 工作区 ↔ 地址栏同步：首页快捷入口/选中服务器/设置按钮等切工作区时 query.tab 必须跟着走，
// 否则「切到数据库再切回来」按 URL 恢复会落到首页，原来的服务器页签和状态就看不见了。
const syncPlatformRoute = (id) => {
  if (route.path !== '/platform') return
  const cur = String(route.query.tab || '')
  const want = id === 'home' ? '' : id
  if (cur === want) return
  const query = { ...route.query }
  if (want) query.tab = want
  else delete query.tab
  router.replace({ path: '/platform', query }).catch(() => {})
}

const switchWorkspace = (id) => {
  if (id === 'database') { goDev(); return }
  if (id !== 'home' && id !== 'ops') return
  active.value = id
  syncPlatformRoute(id)
  if (id === 'home') { loadHome() }
  if (id === 'ops') {
    aiOpen.value = true
    if (hosts.value.length) ensureActiveHost()
    else loadHosts().then(() => ensureActiveHost())
  }
}

const goDev = () => { router.push('/main') }

const openNewDbConnection = () => {
  router.push({ path: '/main', query: { open: 'newConn' } })
}

// 统一设置弹窗：右上角齿轮 / 首页「AI 配置」/ AI 面板提示都从这里打开
// （全局页面与数据库相关设置都在 SettingsView 里；tab 为空落「通用」）
const openSettings = (tab = '') => {
  settingsTab.value = tab
  settingsOpen.value = true
}
const onOpenSettingsEvent = (e) => openSettings(e?.detail?.tab || '')

// 欢迎页「AI 助手」卡片：切到服务器工作区并展开 AI 面板（已展开则聚焦输入框）
const openAiAssistant = async () => {
  if (active.value !== 'ops') {
    active.value = 'ops'
    syncPlatformRoute('ops')
    if (hosts.value.length) ensureActiveHost()
    else loadHosts(true).then(() => ensureActiveHost())
  }
  aiOpen.value = true
  await nextTick()
  const el = document.querySelector('.plat-ai-col .composer-textarea textarea')
  if (el && !el.disabled) el.focus()
}

const openDbConnection = (conn) => {
  if (conn?.id) router.push({ path: '/main', query: { id: String(conn.id) } })
  else goDev()
}

const selectHost = (h) => {
  if (!h?.id) return
  openHostTab(h.id)
  active.value = 'ops'
  syncPlatformRoute('ops')
  aiOpen.value = true
}

const openHost = (h) => {
  if (h?.id) openHostTab(h.id)
  active.value = 'ops'
  syncPlatformRoute('ops')
  aiOpen.value = true
}

const openHostDialog = (host = null, group = '') => {
  editingHost.value = host && host.id ? host : null
  newHostGroup.value = typeof group === 'string' ? group : ''
  hostDialogOpen.value = true
}

const onHostSaved = async (host) => {
  await loadHosts(true)
  await loadHome()
  if (host?.group) sidebarRef.value?.expandGroup(host.group)
  if (host?.id) {
    openHostTab(host.id)
    active.value = 'ops'
    syncPlatformRoute('ops')
    aiOpen.value = true
  }
}

// 详情面板保存 RDP 预设后仅回填列表里的主机对象，不切页签、不弹 AI 面板
const onHostUpdated = (host) => {
  if (!host?.id) return
  const idx = hosts.value.findIndex((h) => h.id === host.id)
  if (idx >= 0) hosts.value[idx] = host
}

const onHostGroupCreated = async (group) => {
  const name = String(group || '').trim()
  if (!name) return
  const list = Array.from(new Set([...hostGroups.value, name]))
  try {
    const saved = await saveOpsSettings({ hostGroups: list })
    hostGroups.value = Array.isArray(saved?.hostGroups) ? saved.hostGroups : list
    ElMessage.success(t('plat.host.folderCreated', { name }))
  } catch (e) {
    ElMessage.error(errMsg(e))
  }
}

const onTreeChanged = async () => {
  await Promise.all([loadHosts(true), loadHome()])
}

const onHostDeleted = async (id) => {
  const idx = openHostIds.value.indexOf(id)
  if (idx !== -1) {
    openHostIds.value.splice(idx, 1)
    if (selectedHostId.value === id) {
      selectedHostId.value = openHostIds.value[idx] || openHostIds.value[idx - 1] || ''
    }
  }
  if (selectedHostId.value === id) selectedHostId.value = ''
  await loadHosts(true)
  await loadHome()
  if (selectedHostId.value && !openHostIds.value.includes(selectedHostId.value)) {
    selectedHostId.value = openHostIds.value[0] || ''
  } else if (!selectedHostId.value && openHostIds.value.length) {
    selectedHostId.value = openHostIds.value[0]
  }
}

const toggleAi = () => {
  if (active.value !== 'ops') {
    active.value = 'ops'
    syncPlatformRoute('ops')
    if (hosts.value.length) ensureActiveHost()
    else loadHosts().then(() => ensureActiveHost())
    aiOpen.value = true
    return
  }
  aiOpen.value = !aiOpen.value
}

const routeWorkspaceId = () => {
  const raw = String(route.query.tab || '')
  return raw === 'ops' ? 'ops' : 'home'
}
const applyWorkspaceFromRoute = () => {
  if (route.path !== '/platform') return
  // 兼容旧链接 /platform?tab=settings：直接打开统一设置弹窗，并把地址栏收回首页
  if (String(route.query.tab || '') === 'settings') {
    openSettings(String(route.query.stab || ''))
    router.replace({ path: '/platform' }).catch(() => {})
    return
  }
  const id = routeWorkspaceId()
  if (active.value === id) return
  active.value = id
  if (id === 'home') loadHome()
  if (id === 'ops') {
    aiOpen.value = true
    if (hosts.value.length) ensureActiveHost()
    else loadHosts().then(() => ensureActiveHost())
  }
}
// 从数据库页切回来时 query.tab 可能一直为空（只有 path 变了），所以两个都要盯
watch(() => [route.path, route.query.tab], applyWorkspaceFromRoute)
// 收起 AI 面板或离开服务器工作区时，还原因拖动 AI 面板而自动收起的左侧主机树
watch([active, aiOpen], ([a, open]) => {
  if ((a !== 'ops' || !open) && sideAutoHidden.value) {
    sideHidden.value = false
    sideAutoHidden.value = false
  }
})

watch([active, () => locale.value], () => {
  opsMenuShownCount.value = OPS_MENU.length
  nextTick(onOpsNavResize)
})

let platformActivatedOnce = false
onActivated(() => {
  // 初次挂载时 onMounted 会自己加载；之后每次从数据库页切回来按地址栏对齐工作区，
  // 组件与内部子页签都走 keep-alive / v-show，不会重新创建
  if (!platformActivatedOnce) { platformActivatedOnce = true; return }
  const prev = active.value
  applyWorkspaceFromRoute()
  // 从数据库管理切回首页时刷新连接与最近查询，避免新增连接后仍显示旧数据
  if (active.value === 'home' && prev === 'home') loadHome()
})

onMounted(async () => {
  window.addEventListener('mousedown', onHostTabCtxMouseDown)
  window.addEventListener('scroll', closeHostTabCtx, true)
  window.addEventListener('keydown', onHostTabCtxKey)
  window.addEventListener('dc-open-settings', onOpenSettingsEvent)
  window.addEventListener('resize', onOpsNavResize)
  if (document.fonts?.ready) document.fonts.ready.then(() => onOpsNavResize()).catch(() => {})
  nextTick(onOpsNavResize)
  loadHome()
  loadGroupSettings()
  await loadHosts(true)
  if (active.value === 'ops') ensureActiveHost()
  if (initialTab === 'settings' && route.path === '/platform') router.replace({ path: '/platform' }).catch(() => {})
})
onBeforeUnmount(() => {
  window.removeEventListener('mousedown', onHostTabCtxMouseDown)
  window.removeEventListener('scroll', closeHostTabCtx, true)
  window.removeEventListener('keydown', onHostTabCtxKey)
  window.removeEventListener('dc-open-settings', onOpenSettingsEvent)
  window.removeEventListener('resize', onOpsNavResize)
  if (opsNavFitRaf) cancelAnimationFrame(opsNavFitRaf)
  stopSideResize()
  stopAiResize()
})
</script>

<style scoped>
.platform-view { height: 100%; display: flex; flex-direction: column; background: var(--dc-bg); color: var(--dc-text); overflow: hidden; }
.plat-top { height: 40px; flex-shrink: 0; display: flex; align-items: center; justify-content: flex-start; padding: 0 16px 0 10px; background: linear-gradient(180deg, var(--dc-bg-card), var(--dc-bg-soft)); border-bottom: 1px solid var(--dc-border); box-shadow: 0 1px 8px var(--dc-shadow-sm); position: relative; z-index: 5; }
.plat-body { flex: 1; min-height: 0; display: flex; position: relative; }

/* 服务器顶栏常用功能（一级工作区导航右侧的二级工具条，视觉弱化以区分层级） */
.plat-top .top-menu-sep { width: 1px; height: 16px; flex: 0 0 auto; margin: 0 10px; background: var(--dc-border); }
.plat-top .top-menu-title {
  flex-shrink: 0; margin-right: 4px; font-size: calc(var(--dc-nav-fs, 14px) - 1px); font-weight: 400;
  color: var(--dc-text-mid); white-space: nowrap; user-select: none;
}
.plat-top .top-menu-group { flex: 1 1 auto; min-width: 0; display: flex; align-items: center; gap: 2px; overflow: hidden; }
.plat-top .top-nav-item.top-menu-item,
.plat-top .top-nav-item.top-nav-more { border: 1px solid transparent; background: transparent; font-family: inherit; }
.plat-top .top-nav-item {
  display: inline-flex; align-items: center; gap: 4px; flex-shrink: 0;
  padding: 0 9px; margin-right: 1px; height: 28px; min-height: 28px; line-height: 1;
  font-size: calc(var(--dc-nav-fs, 14px) - 1px); font-weight: 400; color: var(--dc-text-mid);
  border-radius: 7px; cursor: pointer; transition: all .15s; user-select: none;
}
.plat-top .top-nav-item:hover { background: var(--dc-primary-wash); color: var(--dc-primary); }
.plat-top .top-nav-item.is-disabled { opacity: .45; }
.plat-top .top-nav-item .el-icon {
  font-size: calc(var(--dc-nav-fs, 14px) - 1px);
  display: inline-flex; align-items: center; justify-content: center;
  line-height: 1; flex: 0 0 auto;
}
.plat-top .top-nav-more .more-caret { font-size: 12px; margin-left: 1px; transition: transform .15s; }
.plat-top .top-nav-more:hover .more-caret { transform: rotate(180deg); }
.plat-top .el-dropdown:focus,
.plat-top .el-dropdown:focus-visible,
.plat-top .el-dropdown:focus-within,
.plat-top .top-nav-more:focus,
.plat-top .top-nav-more:focus-visible,
.plat-top .top-nav-more:focus-within { outline: none; box-shadow: none; }

/* 左侧服务器栏（与数据库工作区左侧树同款：工具条 + 可折叠分组树） */
.plat-side { flex-shrink: 0; display: flex; flex-direction: column; min-width: 0; min-height: 0; background: linear-gradient(180deg, var(--dc-bg-sidebar), var(--dc-bg-input)); border-right: 1px solid var(--dc-border); }
.side-resizer { width: 4px; flex-shrink: 0; cursor: col-resize; background: transparent; transition: background .15s; }
.side-resizer:hover, .side-resizer.dragging { background: var(--dc-primary-light); }
.plat-main { flex: 1; min-width: 0; min-height: 0; overflow: hidden; background: var(--dc-bg); }
/* 侧栏拖拽条占 4px 布局宽、AI 栏拖拽条压在缝隙上，使内容距侧栏、距 AI 栏均为 6px */
.plat-main.has-side-resizer :deep(.host-detail) { padding-left: 2px; }
.ai-resizer { width: 4px; flex-shrink: 0; margin: 0 -2px; position: relative; z-index: 3; border-radius: 2px; cursor: col-resize; background: transparent; transition: background .15s; }
.ai-resizer:hover, .ai-resizer.dragging { background: var(--dc-primary-light); }
.plat-ai-col { width: var(--ai-w, 420px); flex-shrink: 0; min-width: 0; border-left: 1px solid var(--dc-border); }

/* 多机标签页（对齐数据库工作区 .dc-tabs 的平铺页签风格） */
.ops-workspace { height: 100%; min-height: 0; display: flex; flex-direction: column; }
.host-tabbar { flex-shrink: 0; display: flex; align-items: stretch; gap: 0; padding: 0; background: var(--dc-bg-input); border-bottom: 1px solid var(--dc-border); }
.host-tab-list { display: flex; align-items: stretch; gap: 0; min-width: 0; overflow-x: auto; scrollbar-width: none; padding: 0; }
.host-tab-list::-webkit-scrollbar { display: none; }
.host-tab-item { display: inline-flex; align-items: center; justify-content: center; height: 34px; max-width: 240px; padding: 0 14px; border: none; border-radius: 0; background: var(--dc-bg-input); color: var(--dc-text-dim); font-family: inherit; font-size: var(--dc-tab-fs, 14px); font-weight: 400; line-height: normal; cursor: default; flex-shrink: 0; position: relative; transition: color .15s, background .15s; }
.host-tab-item:hover { background: var(--dc-bg-hover); color: var(--dc-text); }
.host-tab-item.active { background: var(--dc-primary-wash); color: var(--dc-primary); font-weight: 600; }
.host-tab-item.active:hover { background: var(--dc-primary-wash); color: var(--dc-primary); }
.host-tab-item > .el-icon { font-size: 13px; margin-right: 5px; opacity: .8; flex-shrink: 0; }
.host-tab-item.active > .el-icon { opacity: 1; }
/* 终端连接状态点：已连接绿点，未连接灰点 */
.tab-conn-dot { width: 6px; height: 6px; margin-right: 5px; border-radius: 50%; flex-shrink: 0; background: var(--dc-text-weak); }
.tab-conn-dot.is-on { background: #4ade80; box-shadow: 0 0 5px rgba(74, 222, 128, .55); }
.tab-name { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.tab-close { display: inline-flex; align-items: center; justify-content: center; width: 15px; height: 15px; margin-left: 8px; border-radius: 50%; color: inherit; opacity: .75; flex-shrink: 0; transition: background .15s, color .15s, opacity .15s; }
.tab-close:hover { background: var(--dc-text-weak); color: #fff; opacity: 1; }
.tab-close .el-icon { font-size: 12px; }
.host-tab-add { display: inline-flex; align-items: center; justify-content: center; width: 36px; height: 34px; margin: 0; border: none; border-radius: 0; background: transparent; color: var(--dc-text-dim); cursor: pointer; flex-shrink: 0; transition: background .15s, color .15s; }
.host-tab-add:hover { color: var(--dc-primary); background: var(--dc-bg-hover); }
/* 多机页签右键菜单（对齐数据库页签右键菜单） */
.host-tab-ctx { position: fixed; z-index: 3000; min-width: 180px; background: var(--dc-bg-sidebar); border: 1px solid var(--dc-border); border-radius: 6px; padding: 4px 0; box-shadow: var(--dc-shadow); list-style: none; margin: 0; font-size: 14px; }
.host-tab-ctx .ctx-item { display: flex; align-items: center; gap: 8px; padding: 7px 14px; cursor: pointer; user-select: none; color: var(--dc-text, #e4e6eb); }
.host-tab-ctx .ctx-item:hover { background: var(--dc-primary-wash); color: var(--dc-text-strong); }
.host-tab-ctx .ctx-item .el-icon { font-size: 14px; }
.host-tab-ctx .divider { height: 1px; background: var(--dc-border); margin: 4px 6px; }
.host-tab-panes { flex: 1; min-height: 0; position: relative; }
.host-tab-panes > * { height: 100%; }

@media (max-width: 1280px) {
  .plat-top .top-menu-title { display: none; }
}
/* 窄屏：工作区入口收成纯图标后，功能菜单与右侧图标组也收紧间距，避免「更多」被挤压裁切 */
@media (max-width: 1160px) {
  .plat-top .top-menu-sep { margin: 0 4px; }
  .plat-top .top-menu-group { gap: 0; }
  .plat-top .top-nav-item { padding: 0 7px; }
}
@media (max-width: 1180px) {
  .plat-ai-col { width: min(var(--ai-w, 420px), 46vw); }
}
@media (max-width: 900px) {
  .plat-ai-col { position: fixed; right: 0; top: 40px; bottom: 0; width: 360px; z-index: 40; box-shadow: -8px 0 28px rgba(0, 0, 0, .28); }
  .ai-resizer { display: none; }
}
</style>
