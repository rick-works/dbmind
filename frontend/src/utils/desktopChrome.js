import { computed, ref } from 'vue'
import { ElMessageBox } from 'element-plus'
import { desktopShell } from './desktopShell'
import { t } from './i18n'

/**
 * 桌面壳窗口适配（顶栏即标题栏）—— 全部工作区共用的一份实现。
 *
 * 为什么抽出来：顶栏与窗口控制原先只接在数据库工作区 `MainView.vue`，而首页 / 服务器
 * （PlatformView）、接口测试（ApiTestView）、常用工具（ToolsView）、笔记（NotesView）
 * 用的是 `GlobalTopActions`，既没画 `.win-acts` 三个按钮，也没挂拖拽 / 双击最大化，
 * 关闭请求也只由 MainView 订阅 —— 于是启动落在首页时「右上角三个按钮消失、窗口拖不动」，
 * 在那些页面按 Alt+F4 / 红点关闭也会因为没人回话而关不掉。这些是同一件事，必须一处实现。
 *
 * 浏览器里 `desktopShell.available === false`：不渲染按钮、不挂拖拽、不订阅关闭，Web 版零变化。
 */

export const isDesktop = desktopShell.available
/** macOS 保留系统红绿灯：不重复画三个按钮，但要按红绿灯调顶栏高度 / 左内缩 */
export const isMacShell = isDesktop && desktopShell.platform === 'darwin'
/** 窗口是否最大化（Windows / Linux 自绘按钮的还原图标用） */
export const winMaximized = ref(false)
/** macOS 是否全屏（全屏时系统收走红绿灯，顶栏撤掉左侧 84px 留白） */
export const macFullscreen = ref(false)

export const winMinimize = () => desktopShell.minimize()
export const winToggleMax = () => desktopShell.toggleMaximize()

/** 关闭前的业务检查（未保存 SQL 页签、运行中的后台任务、未提交事务……） */
const closeGuards = []
/**
 * 注册关闭前检查：返回 `true` 放行、`false` 取消关闭；返回函数为注销。
 * 由 MainView 在初始化时注册（它才持有页签与后台任务状态），其它工作区无需注册。
 */
export function registerCloseGuard(fn) {
  if (typeof fn !== 'function') return () => {}
  closeGuards.push(fn)
  return () => {
    const i = closeGuards.indexOf(fn)
    if (i >= 0) closeGuards.splice(i, 1)
  }
}
async function runCloseGuards() {
  for (const fn of [...closeGuards]) {
    let ok = true
    try { ok = await fn() } catch { ok = false }
    if (ok === false) return false
  }
  return true
}

/**
 * 右上角 ×（所有工作区的窗口按钮都走这里）：先跑业务检查，再请壳关闭。
 *
 * 注意：`desktopShell.close()` 会触发壳的 `CloseRequested` → 再发 `devx:close-requested` 回调，
 * 若这里检查完、回调里又检查一遍，有后台任务/脏页签时会把同一个确认框弹两次。
 * 用一次性放行标记跳过紧接着的那次回调检查（回调仍正常弹「最小化到托盘 / 关闭」）。
 */
let skipGuardOnce = false
export async function winClose() {
  if (!isDesktop) return
  if (!(await runCloseGuards())) return
  skipGuardOnce = true
  try {
    await desktopShell.close()
  } finally {
    // close() 返回后事件通常已同步/随即发出；留一个极短兜底清标记，避免污染下一次系统关闭
    setTimeout(() => { skipGuardOnce = false }, 800)
  }
}

let inited = false
function initDesktopChrome() {
  if (inited || !isDesktop) return
  inited = true
  if (isMacShell) desktopShell.onFullscreenChange((v) => { macFullscreen.value = v })
  else desktopShell.onMaximizeChange((v) => { winMaximized.value = v })

  /**
   * 壳拦下所有关闭途径（右上角 ×、Alt+F4、任务栏右键关闭、macOS 红点）后只发这一个事件；
   * 页面不回话窗口就关不掉，所以订阅必须随应用启动就挂上，不能等某个工作区先被打开。
   */
  desktopShell.onCloseRequested(async () => {
    const skip = skipGuardOnce
    skipGuardOnce = false
    if (!skip && !(await runCloseGuards())) {
      // 业务检查被取消：明确告诉壳「保持原样」，避免它停在待关闭状态
      await desktopShell.respondClose('cancel')
      return
    }
    try {
      await ElMessageBox.confirm(t('ds.closeAskMsg'), t('ds.closeAskTitle'), {
        confirmButtonText: t('ds.closeTray'),
        cancelButtonText: t('ds.closeApp'),
        distinguishCancelAndClose: true, // 区分「取消按钮」与「右上角 ×」：前者=关闭，后者=什么都不做
        type: 'warning',
        closeOnClickModal: false
      })
      await desktopShell.respondClose('tray')            // 点了「最小化到托盘」
    } catch (action) {
      if (action === 'cancel') await desktopShell.respondClose('close')   // 点了「关闭」
      else await desktopShell.respondClose('cancel')                      // × / ESC：保持原样
    }
  })
}

/**
 * 顶栏可交互区域：按在这些上面不触发窗口拖动 / 双击最大化。
 * 比原来的 `.top-nav-item, .win-act` 宽一点：按钮 / 链接 / 输入框 / 图标组都不能吃掉点击。
 */
const INTERACTIVE = [
  'button', 'a', 'input', 'textarea', 'select', 'option', 'label',
  '[role="button"]', '[contenteditable="true"]',
  '.top-nav-item', '.ws-nav-item', '.ga-btn', '.win-act',
  '.el-dropdown', '.el-tooltip__trigger'
].join(', ')

/**
 * 生成某个工作区顶栏需要的 class 绑定与事件处理器（模板上直接铺开）。
 *
 * 拖动三段式：按下只记起点 → 移动超过 4px 才调壳的 startDragging → 松手复位。
 * 不能一按下就开始拖：那样系统立刻接管鼠标，浏览器再也合成不出 dblclick，双击最大化就没了。
 * 拖完用壳的 `startDragging()`（与窗口按钮同一条通路），不用 `data-tauri-drag-region`：
 * 我们的页面是远程 URL，那套靠壳注入脚本判断，行为不在自己手里。
 */
export function useDesktopChrome() {
  initDesktopChrome()
  const topbarClass = computed(() => ({
    'is-desktop': isDesktop,
    'is-mac': isMacShell,
    'is-mac-fs': macFullscreen.value
  }))
  const drag = { x: 0, y: 0, armed: false, active: false }
  const isInteractive = (target) => target instanceof Element && !!target.closest(INTERACTIVE)

  const onTopbarMouseDown = (e) => {
    if (!isDesktop || isMacShell) return
    if (e.button !== 0) return          // 只认左键；右键留给上下文菜单
    if (isInteractive(e.target)) return
    drag.x = e.clientX
    drag.y = e.clientY
    drag.armed = true
    drag.active = false
  }
  const onTopbarMouseMove = (e) => {
    if (!drag.armed || drag.active) return
    if (Math.abs(e.clientX - drag.x) < 4 && Math.abs(e.clientY - drag.y) < 4) return
    drag.active = true
    desktopShell.startDragging()
  }
  const onTopbarMouseUp = () => {
    drag.armed = false
    drag.active = false
  }
  const onTopbarDblClick = (e) => {
    if (!isDesktop || isMacShell) return
    if (isInteractive(e.target)) return
    winToggleMax()
  }

  return {
    topbarClass,
    isDesktop,
    isMacShell,
    onTopbarMouseDown,
    onTopbarMouseMove,
    onTopbarMouseUp,
    onTopbarDblClick
  }
}

// 模块加载即订阅窗口状态与关闭请求：路由懒加载的其它工作区还没挂载时关闭渠道也已就绪
initDesktopChrome()
