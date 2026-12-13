<template>
  <div class="main-view">
    <!-- 顶栏：桌面壳里系统标题栏已隐藏，这一条同时充当「标题栏 + 窗口按钮」。
         拖动只走自己的三段式（见 onTopbarMouseDown / Move / Up）：按下记起点，
         移动超过阈值才真正开始拖 —— 这样双击最大化不会被拖动抢走。
         两条"捷径"都刻意不用：data-tauri-drag-region 要靠壳注入的脚本兜底（行为不在自己手里），
         -webkit-app-region 是 Chromium 私有拖动特性、会和上面那套互相打架。 -->
    <header class="topbar" :class="{ 'is-desktop': isDesktop, 'is-mac': isMacShell, 'is-mac-fs': macFullscreen }"
            @mousedown="onTopbarMouseDown"
            @mousemove="onTopbarMouseMove"
            @mouseup="onTopbarMouseUp"
            @mouseleave="onTopbarMouseUp"
            @dblclick="onTopbarDblClick">
      <nav class="top-nav" ref="topNavEl">
        <!-- 左侧：数据 → 治理/运维 → 动作（文字 + 图标）；右侧：知识库 / AI / 设置（只留图标 + 悬停提示） -->
        <!-- 只在侧栏折叠时出现的「展开」入口：展开态由侧栏工具条里那枚钮负责收起，
             而收起态侧栏整块消失，才需要这里接住。只留图标（对齐右侧那排图标钮），
             图标沿用原来的 Expand。 -->
        <el-tooltip v-if="sidebarHidden" :content="$t('nav.expandSidebar')" placement="bottom">
          <span class="top-nav-item top-icon-btn" @click="sidebarHidden = false"><el-icon><Expand /></el-icon></span>
        </el-tooltip>

        <!-- 顶栏菜单项**可配置**：显示哪些、顺序如何，在「设置 → 通用 → 顶栏菜单」里
             设置并持久化（dbmind.db）。展示规则：启用的菜单最多直接显示 6 个，
             第 7 个起收进「更多」下拉；启用的不超过 6 个时不显示「更多」。 -->
        <!-- 窗口窄放不下时逐项收成纯图标（fitTopNav，从右往左），悬浮 v-fast-tip 快速显示文字 -->
        <span v-for="mi in topMenuPrimary" :key="mi.id" class="top-nav-item top-menu-item"
              :class="{ 'top-nav-action': mi.id === 'newScript', 'is-current': topMenuActive === mi.id }"
              v-fast-tip="() => mi.label()"
              @click="topMenuRun(mi.id)">
          <el-icon><component :is="mi.icon" /></el-icon><span class="nav-tx">{{ mi.label() }}</span>
        </span>
        <el-dropdown v-if="topMenuOverflow.length" trigger="hover" placement="bottom" @command="topMenuRun">
          <span class="top-nav-item top-nav-more" :class="{ 'is-current': topMenuOverflow.some(m => m.id === topMenuActive) }">{{ $t('nav.more') }}<el-icon class="more-caret"><ArrowDown /></el-icon></span>
          <template #dropdown>
            <el-dropdown-menu>
              <el-dropdown-item v-for="mi in topMenuOverflow" :key="mi.id" :command="mi.id"
                                :class="{ 'is-current': topMenuActive === mi.id }">
                <el-icon class="more-item-icon"><component :is="mi.icon" /></el-icon>{{ mi.label() }}
              </el-dropdown-item>
            </el-dropdown-menu>
          </template>
        </el-dropdown>
        <span class="top-nav-right">
          <!-- 产品官网（www.dbmind.top）：Cloudflare Pages 托管，点击交系统浏览器打开
               （壳里 window.open/_blank 都无效，统一走 utils/externalLinks）。
               右侧这一组图标从 2026-11-19 起统一走 NavIcon（src/assets/nav/*.svg）：
               形状当 mask、颜色取 currentColor，深浅主题一套资源。 -->
          <el-tooltip :content="$t('nav.officialSite')" placement="bottom">
            <span class="top-nav-item top-icon-btn" @click="openExternal('https://www.dbmind.top/')">
              <NavIcon name="home" />
            </span>
          </el-tooltip>
          <!-- GitHub 仓库主页：octocat 标志 -->
          <el-tooltip :content="$t('nav.githubSite')" placement="bottom">
            <span class="top-nav-item top-icon-btn" @click="openExternal('https://github.com/rick-works/dbmind')">
              <NavIcon name="github" />
            </span>
          </el-tooltip>
          <el-tooltip :content="$t('nav.knowledge')" placement="bottom"><span class="top-nav-item top-icon-btn" :class="{ 'dc-top-active': knowledgeOpen }" @click="openKnowledge"><NavIcon name="knowledge" /></span></el-tooltip>
          <!-- AI 助手：仍是自带的自绘机器人（AiMark，内联 SVG + currentColor）。
               用户 2026-11-19 给的那枚「智能助手」图标在 16px 下辨识度不如它，按要求换回原样。
               尺寸跟「顶栏右侧图标」设置走（--dc-nav-icon），与旁边 9 枚同一档；
               写死像素会在用户调大图标后掉队。 -->
          <el-tooltip :content="$t('nav.ai')" placement="bottom"><span class="top-nav-item top-icon-btn" :class="{ 'dc-top-active': aiActive }" @click="toggleAi"><AiMark :size="'calc(var(--dc-nav-icon, 16px) * 1.03)'" /></span></el-tooltip>
          <!-- 右侧任务图标：**正在执行**的任务 —— 鼠标悬浮直接下拉展示（纯 CSS hover，
               不用 popover/弹窗 —— 定位受顶栏布局影响会飘）。点任务项回到进度窗。 -->
          <span class="bg-hover" @mouseenter="refreshBgStatus()">
            <span class="top-nav-item top-icon-btn bg-task-btn" :class="{ 'dc-top-active': bgCenterOpen }">
              <NavIcon name="tasks" />
              <span v-if="bgRunningCount" class="bg-count">{{ bgRunningCount }}</span>
            </span>
            <div class="bg-running-panel">
              <div class="bg-running-head">{{ $t('sync.bgRunningTitle') }}</div>
              <div v-if="!bgRunningList.length" class="bg-task-empty">{{ $t('sync.bgRunningEmpty') }}</div>
              <div v-for="t in bgRunningList" :key="t.id" class="bg-task-item" @click="resumeBgTask(t)">
                <span class="bg-dot" :class="bgStatusOf(t.id)"></span>
                <span class="bg-kind" :class="bgKindClass(t.kind)">{{ bgKindLabel(t.kind) }}</span>
                <!-- 浮层窄：任务名必然被截断，完整标题挂到 title 上（悬停可看全 ——
                     只看被截断的前缀，两个不同任务会显得一模一样） -->
                <span class="bg-title" :title="t.title">{{ t.title }}</span>
                <span class="bg-state">{{ bgStateText(t.id, t.kind) }}</span>
                <el-button size="small" text type="danger" @click.stop="stopBgTask(t)">{{ $t('common.stop') }}</el-button>
              </div>
            </div>
          </span>
          <!-- 刷新：location.reload()。界面上偶尔有"该刷新的地方没刷新"的漏网之鱼
               （连接改了只读、设置改了……），用户不必去按 F5，右上角点一下重来。
               提示文案就是「刷新」两个字（用户要求去掉"整站"这类解释性说法）。 -->
          <el-tooltip :content="$t('nav.reloadApp')" placement="bottom"><span class="top-nav-item top-icon-btn" @click="reloadApp"><NavIcon name="refresh" /></span></el-tooltip>

          <!-- 主题图标分白天/晚上两枚（用户 2026-11-19 提供）：按**当前解析出的**主题选，
               浅色显示太阳、深色显示月亮 —— 图标本身就是「现在是什么样子」的提示。 -->
          <el-tooltip :content="themeTip" placement="bottom"><span class="top-nav-item top-icon-btn" :class="{ 'dc-top-active': themeMode !== 'system' }" @click="cycleTheme"><NavIcon :name="themeIcon" /></span></el-tooltip>
          <!-- 语言图标分「中 / e」两枚：跟着当前界面语言走，切换后立刻换过来 -->
          <el-tooltip :content="langTip" placement="bottom"><span class="top-nav-item top-icon-btn" @click="toggleLocale"><NavIcon :name="langIcon" /></span></el-tooltip>

          <!-- 检查更新：比对 GitHub 最新 Release，有新版可在线下载安装。
               检查中 / 下载中原地转起来（NavIcon 的 .nav-ic-spin），点下去要有反应。 -->
          <el-tooltip :content="dlStatus === 'running' ? $t('update.dlShowProgress') : $t('nav.update')" placement="bottom"><span class="top-nav-item top-icon-btn"
                     data-act="check-update"
                     :class="{ 'top-updating': updateChecking || dlStatus === 'running' }" @click="checkUpdate"><NavIcon name="update" :class="{ 'nav-ic-spin': updateChecking || dlStatus === 'running' }" /></span></el-tooltip>

          <el-tooltip :content="$t('nav.settings')" placement="bottom"><span class="top-nav-item top-icon-btn" :class="{ 'dc-top-active': settingsOpen }" @click="settingsOpen = true"><NavIcon name="settings" /></span></el-tooltip>
        </span>
      </nav>

      <!-- 窗口按钮：仅桌面端自绘（macOS 保留系统红绿灯，不重复渲染）。
           图形用内联 SVG，描边跟随主题色，无需图标组件 -->
      <div v-if="isDesktop && !isMacShell" class="win-acts">
        <button class="win-act" type="button" :title="$t('win.minimize')" @click="winMinimize">
          <svg viewBox="0 0 12 12" aria-hidden="true"><path d="M2.5 6h7" /></svg>
        </button>
        <button class="win-act" type="button" :title="winMaximized ? $t('win.restore') : $t('win.maximize')" @click="winToggleMax">
          <svg v-if="winMaximized" viewBox="0 0 12 12" aria-hidden="true">
            <path d="M4 4V2.5h5.5V8H8" />
            <rect x="2" y="4.5" width="5.5" height="5.5" rx="0.5" />
          </svg>
          <svg v-else viewBox="0 0 12 12" aria-hidden="true"><rect x="2.5" y="2.5" width="7" height="7" rx="0.5" /></svg>
        </button>
        <button class="win-act is-close" type="button" :title="$t('win.close')" @click="winClose">
          <svg viewBox="0 0 12 12" aria-hidden="true"><path d="M2.8 2.8l6.4 6.4M9.2 2.8l-6.4 6.4" /></svg>
        </button>
      </div>
    </header>

    <div class="body">
      <!-- 左侧树：连接 → 数据库 → 表/视图/索引/过程/触发器/事件（一棵统一树） -->
      <aside v-show="!sidebarHidden" class="sidebar" :style="{ width: treeWidth + 'px' }">
        <div class="tree-area" @contextmenu.prevent="onTreeAreaContextMenu">
          <!-- 工具栏：原「对象浏览器」标题与「新建脚本」已移除 —— 前者在这里被按钮挤成竖排，
               后者挪到顶栏（那里才有位置）。这 5 个动作仍然贴着树，用起来不离手。 -->
          <!-- 工具条（重做）：只留三个动作 —— 新建分组 / 新建连接 / 刷新。
               等宽、带文字：只剩三个时，"图标 + 文字"比五个纯图标更能撑住这一栏，也更好认。
               （历史上的一键展开/收缩按钮已移除，函数也从代码里清掉了，要恢复去 git 历史找。） -->
          <!-- 一行搞定：三个动作 + 搜索框。300px 宽里三个带文字的按钮 + 搜索框放不下，
               所以按钮回到"纯图标 + 悬停提示"（标题写在 el-tooltip 里），把宽度让给搜索。 -->
          <div class="tree-tools">
            <el-input v-model="filterText" clearable :prefix-icon="Search" class="tree-search" />
            <el-tooltip :content="$t('tree.newFolder')" placement="bottom"><button class="tree-tool" @click="treeCtxNewFolder('')"><el-icon><FolderAdd /></el-icon></button></el-tooltip>
            <el-tooltip :content="$t('tree.newConnection')" placement="bottom"><button class="tree-tool" @click="openNewConn('')"><el-icon><Plus /></el-icon></button></el-tooltip>
            <el-tooltip :content="$t('tree.refresh')" placement="bottom"><button class="tree-tool" @click="refreshTree"><NavIcon name="refresh" size="1em" /></button></el-tooltip>
          <el-tooltip :content="$t('tree.collapseTree')" placement="bottom"><button class="tree-tool" @click="sidebarHidden = true"><el-icon><Fold /></el-icon></button></el-tooltip>
          </div>
          <!-- 多选浮条：Ctrl / ⌘ 点选节点后出现，汇总这一批能做的动作。
               只做「打开 / 导出 / 删除连接」三件；删除**只认连接**（表 / 库的删除是 DDL，
               各走各的入口），且确认框只弹一次 —— 逐条弹一次就不叫批量了。 -->
          <div v-if="multiSel.length" class="multi-bar">
            <span class="multi-count">{{ $t('tree.multiSelected', { n: multiSel.length }) }}</span>
            <button class="multi-act" :disabled="batchBusy" @click="batchOpen">{{ $t('tree.multiOpen') }}</button>
            <button class="multi-act" :disabled="batchBusy" @click="batchExport">{{ $t('tree.multiExport') }}</button>
            <button class="multi-act danger" :disabled="batchBusy" @click="batchDelete">{{ $t('tree.multiDelete') }}</button>
            <button class="multi-act" :disabled="batchBusy" @click="clearMultiSelect">{{ $t('tree.multiCancel') }}</button>
          </div>
          <div v-loading="treeLoading" class="tree-loading" @click.capture="onTreeArrowClick">
          <el-tree
            ref="treeRef"
            :data="treeData"
            :props="{ label: 'label', children: 'children' }"
            node-key="id"
            :expand-on-click-node="false"
            :default-expanded-keys="defaultExpanded"
            :filter-node-method="filterNode"
            lazy
            :load="lazyLoad"
            highlight-current
            draggable
            :allow-drag="allowDragNode"
            :allow-drop="allowDropNode"
            @node-drag-start="onTreeDragStart"
            @node-drag-end="onTreeDragEnd"
            @node-drop="onTreeNodeDrop"
            @node-click="onNodeClick"
            @node-expand="onNodeExpand"
            @node-contextmenu="onTreeNodeContextMenu"
            @dblclick="onTreeDoubleClick"
            class="dc-tree"
          >
            <template #default="{ node, data }">
              <span class="tree-node" :class="{ 'multi-sel': isMultiSelected(data) }"
                    @mouseenter="prefetchConn(data)" @mouseleave="cancelPrefetch">
                <!-- 展开箭头：只有"能展开"的节点才显示，未展开=右向、
                     展开=下向、懒加载中=转圈。点箭头**只**切换展开，不触发"打开对象"；
                     点行则由 onNodeClick 决定语义（打开连接 / 打开库 / 预览）。
                     自绘它的三个理由：箭头单独可点、加载态有地方显示、
                     不可展开的节点不留一个空箭头位。 -->
                <el-icon
                  v-if="canExpandNode(data)"
                  class="tree-arrow"
                  :class="{ 'tree-arrow-expanded': node.expanded }"
                  @click.stop="onArrowClick(data, node)"
                >
                  <Loading v-if="isNodeLoading(node, data)" class="tree-arrow-spin" />
                  <ArrowRight v-else />
                </el-icon>
                <span v-else class="tree-arrow-spacer"></span>
                <!-- 环境文件夹 -->
                <el-icon v-if="data.kind === 'env-folder'" class="tree-icon" :color="envColor(data.env)">
                  <FolderOpened v-if="node.expanded" /><Folder v-else />
                </el-icon>
                <!-- 数据源节点：DB Logo + 连接名 + 环境角标 -->
                <span v-else-if="data.kind === 'conn'" class="conn-row" :data-conn-id="data.connId"
                      @mouseenter="onConnEnter($event, data)" @mouseleave="onConnLeave($event, data)">
                  <span class="logo-wrap">
                    <DbLogo :type="data.connType" :size="14" :connected="isConnOpen(data.connId) && !connErrorSet.has(String(data.connId))" class="tree-logo" />
                  </span>
                  <!-- hover 显示备注：库里看不出"这条连接是干嘛的"，备注能一句话说清 -->
                  <!-- 不挂 :title —— 那个原生小气泡会压在悬浮信息卡上（用户反馈"小的框提示去掉"）。
                       原先 title 里的备注/环境/只读说明都挪进卡片，信息不少。 -->
                  <span class="node-label conn-label">{{ data.label || data.name || node.label }}</span>
                  <!-- 只读徽标：这个状态决定写操作会不会被拦，得随时看得见（藏在编辑弹窗里没人记得住） -->
                  <span v-if="data.readOnly" class="ro-badge">{{ $t('cd.readOnlyShort') }}</span>
                  <span class="env-corner" :class="'env-corner-' + (data.env || 'none')">{{ envShort(data.env) }}</span>
                  <!-- 悬浮信息卡已搬进独立组件 ConnInfoCard（挂在树容器后面，见下方），
                       状态不再放在本组件里 —— 原因见那个文件的顶部注释：
                       卡片状态留在插槽里，鼠标每扫过一次连接节点都要重渲染整棵树。 -->
                </span>
                <!-- 库图标：**未打开=变暗**。
                     原先用"当前库=蓝、其它=黄"来区分 —— 那是拿**颜色**说**状态**，
                     而同一行的颜色还兼着"类型"的含义，用户没法一眼分清谁在说状态。
                     现在：颜色恒为琥珀（类型），明暗说状态，行尾绿点再说一次"它开着"。
                     形状说层级：**库里有模式**（PG / SQL Server / DB2…）时库是文件夹，
                     模式才是数据库形状的 Coin；库里没有下一层（MySQL / SQLite / ClickHouse…）
                     时库自己就是那个 Coin，用户眼里它就是"库本身"。 -->
                <el-icon v-else-if="data.kind === 'db'" class="tree-icon"
                         :class="{ 'tree-icon-dim': !isDbOpened(data) }" color="#f5b34d">
                  <template v-if="schemaLevelOf(data.connType) === 'schema'">
                    <FolderOpened v-if="node.expanded" /><Folder v-else />
                  </template>
                  <Coin v-else />
                </el-icon>
                <!-- 模式图标：一律用数据库形状的 Coin（与库里没有下层时的「库」一致）。
                     没有「库」这一层的类型（Oracle / DM）把模式顶在"库"的位置上，
                     有库层的（PG / SQL Server）它是库里的一层 —— 两种情况用户打交道的
                     都是"这一组表"，形状不该随层级变来变去。 -->
                <el-icon v-else-if="data.kind === 'schema'" class="tree-icon"
                         :class="{ 'tree-icon-dim': !isDbOpened(data) }" color="#f5b34d"><Coin /></el-icon>
                <!-- catalog（Doris 的 internal / 外部 catalog）：比"库"更高一层的命名空间。
                     颜色沿用"容器"族的琥珀，只换形状 —— 与「库/模式=Coin 或 Folder、catalog=Collection」
                     同一套规则（颜色说类型族、形状说层级）。不给它图标的话会落到末尾的兜底分支，
                     和「库」长得一模一样，树上分不出来。 -->
                <el-icon v-else-if="data.kind === 'catalog'" class="tree-icon"
                         color="#f5b34d"><Collection /></el-icon>
                <el-icon v-else-if="data.kind === 'table'" class="tree-icon" color="#4f8cff"><Grid /></el-icon>
                <el-icon v-else-if="data.kind === 'view'" class="tree-icon" color="#3ddc97"><View /></el-icon>
                <el-icon v-else-if="data.kind === 'category' && data.cat === 'tables'" class="tree-icon" color="#4f8cff"><Grid /></el-icon>
                <el-icon v-else-if="data.kind === 'category' && data.cat === 'views'" class="tree-icon" color="#3ddc97"><View /></el-icon>
                <el-icon v-else-if="data.kind === 'category' && data.cat === 'scripts'" class="tree-icon" color="#22d3ee"><Document /></el-icon>
                <el-icon v-else-if="data.kind === 'script'" class="tree-icon" color="#22d3ee"><Document /></el-icon>
                <el-icon v-else-if="data.kind === 'category' && data.cat === 'procs'" class="tree-icon" color="#f59e0b"><SetUp /></el-icon>
                <!-- Functions 分类：图标与颜色跟下面的函数节点保持一致（Cpu / 蓝），
                     这样"分类"和"它里面的对象"一眼能对上，不用想"这两个是不是一类"。 -->
                <el-icon v-else-if="data.kind === 'category' && data.cat === 'functions'" class="tree-icon" color="#3b82f6"><Cpu /></el-icon>
                <el-icon v-else-if="data.kind === 'category' && data.cat === 'triggers'" class="tree-icon" color="#ef4444"><BellFilled /></el-icon>
                <el-icon v-else-if="data.kind === 'category' && data.cat === 'events'" class="tree-icon" color="#06b6d4"><Timer /></el-icon>
                <el-icon v-else-if="data.kind === 'collection'" class="tree-icon" color="#06b6d4"><Coin /></el-icon>
                <el-icon v-else-if="data.kind === 'function'" class="tree-icon" color="#3b82f6"><Cpu /></el-icon>
                <el-icon v-else-if="data.kind === 'procedure'" class="tree-icon" color="#f59e0b"><Setting /></el-icon>
                <el-icon v-else-if="data.kind === 'trigger'" class="tree-icon" color="#ef4444"><BellFilled /></el-icon>
                <el-icon v-else-if="data.kind === 'event'" class="tree-icon" color="#06b6d4"><Timer /></el-icon>
                <el-icon v-else-if="data.kind === 'category' && data.cat === 'users'" class="tree-icon" color="#a855f7"><User /></el-icon>
                <el-icon v-else-if="data.kind === 'user'" class="tree-icon" color="#a855f7"><User /></el-icon>
                <el-icon v-else-if="data.kind === 'placeholder' && data.label === $t('tree.loading')" class="tree-icon placeholder-spin" color="#4f8cff"><Loading /></el-icon>
                <el-icon v-else-if="data.kind === 'placeholder'" class="tree-icon" color="#555a68"><DocumentRemove /></el-icon>
                <el-icon v-else class="tree-icon" color="#f5b34d"><Coin /></el-icon>
                <!-- 「加载中…」占位只出转圈图标、不出文字；但**说明性**占位（如"未取到库清单"）
                     必须把文字显示出来 —— 否则用户只看到一个没有任何解释的图标。 -->
                <!-- 树内直接重命名：分组节点进入改名态时，标签**就地**换成输入框 ——
                     回车 / 失焦提交，Esc 取消。不再弹一个"请输入分组名称"的对话框。 -->
                <el-input v-if="data.kind === 'env-folder' && renamingKey === data.env"
                          v-model="renameDraft" size="small" class="tree-rename-input"
                          @click.stop @keyup.enter="commitRenameGroup()" @keyup.esc="cancelRenameGroup()"
                          @blur="commitRenameGroup()" />
                <span v-else-if="data.kind !== 'conn' && !(data.kind === 'placeholder' && data.label === $t('tree.loading'))"
                      class="node-label"
                      :class="{ 'env-folder-label': data.kind === 'env-folder', 'db-label-current': data.kind === 'db' && isDbOpened(data), 'hint-label': data.kind === 'placeholder' }"
                      @mouseenter="onObjEnter($event, data)" @mouseleave="onObjLeave($event, data)">{{ nodeText(data, node) }}</span>
                <!-- 行数未知时整个不显示（不是显示 0，也不是留一个空药丸）：
                     「不知道」和「这张表是空的」必须能一眼区分开 -->
                <el-tag v-if="data.kind === 'table' && (tableRows[data.id] != null || data.rows != null)" size="small" effect="dark" class="row-tag">{{ tableRows[data.id] != null ? tableRows[data.id] : data.rows }}</el-tag>
                <!-- 数量直接取 children.length：**别在模板里 filter** —— 模板表达式每次重渲染
                     都会对所有分类节点重算一遍（树大时等于 O(n²)）；而"排除 placeholder"这件事
                     在连接节点上早已不存在（那行"加载中…"占位已删除）。 -->
                <!-- 计数只在**该分类真的加载过**之后才显示：分类是懒加载的，
                     未加载时显示 0 会被读成"这一类没有对象"（和"还没查"完全是两回事）。 -->
                <!-- 数量：预取的**响应式表**优先（不必点开就有 ✓），否则回落到 children.length；
                     两者都没有就不显示 —— "还没取到" 与 "这一类是 0" 必须能分清。 -->
                <span v-if="data.kind === 'category' && catCounts[data.id] != null" class="cat-count"

                      :title="catCountTitle(data)">{{ catCountText(data) }}</span>
                <span v-if="data.kind === 'env-folder'" class="env-count">{{ (data.children || []).length }}</span>
              </span>
            </template>
            <template #empty>
              <div class="tree-empty">{{ $t('tree.empty') }}</div>
            </template>
          </el-tree>
          <!-- 连接节点的悬浮信息卡：独立组件（原因见该文件顶部注释 —— 把卡片状态搬出本组件后，
               鼠标扫过连接节点不再让整棵树重渲染）。它只渲染一个 Teleport，不占布局。 -->
          <ConnInfoCard ref="connCardRef" />
          <ObjCommentCard ref="objCardRef" />
          </div>
        </div>
      </aside>
      <!-- 侧栏拖拽手柄 -->
      <div v-show="!sidebarHidden" class="tree-resizer" :title="$t('tree.resizerTitle')"
           @mousedown.prevent="startResize" />


      <!-- 右侧内容。
           拖拽页签时"整条页签栏都是落点"的监听挂在这里，但闸门是「指针必须在页签栏那条带内」——
           指针在下面数据区时一概不插手，免得误显示落点。 -->
      <main class="content"
            @dragover="onTabsStripDragOver"
            @drop="onTabsStripDrop"
            @dragleave="onTabsStripDragLeave">
        <!-- 空态只在「既没连接、也没打开任何页签」时显示。
             曾经只看连接数：没建数据源时点 AI 助手/知识库，openTab 把页签加进 tabs 了，
             但 el-tabs 那支被 v-else 挡着永远不渲染 —— 表现就是「点了没反应」（真机反馈）。 -->
        <div v-if="!tabs.length && !conn && allConnections.length === 0" class="conn-empty">
          <el-empty :description="$t('tree.noConnection')" :image-size="120" />
        </div>
        <!-- 无 tab 时直接展示引导页 -->
        <div v-else-if="tabs.length === 0" class="empty-hint">
          <!-- 空态 = 首页仪表盘：KPI → 快速开始 / 常用操作 → 最近查询 / MCP → 趋势 / 失败查询。
               KPI（总连接数 / 已连接数 / 连接类型）曾按「只留有操作价值的块」砍掉，
               但「有多少家底、活了几条」是第一眼问题，已按要求加回顶部；
               外层 .empty-stack 用 margin:auto 垂直居中：内容不满一屏时上下留白均分，
               超出一屏时 margin 自动归零 + 容器本身可滚，顶部不会被裁（比
               justify-content:center 安全）。 -->
          <div class="empty-stack">
          <!-- KPI：总连接数 / 已连接数 / 连接类型 —— 先给「家底」，
               扫一眼就知道有多少数据源、活了几条、都什么类型 -->
          <div class="empty-kpis">
            <div class="ek">
              <span class="ek-k">{{ $t('empty.kpiTotal') }}</span>
              <span class="ek-v">{{ allConnections.length }}</span>
            </div>
            <div class="ek">
              <span class="ek-k">{{ $t('empty.kpiConnected') }}</span>
              <span class="ek-v" :class="{ ok: connectedCount > 0 }">{{ connectedCount }}</span>
            </div>
            <div class="ek">
              <span class="ek-k">{{ $t('empty.kpiTypes') }}</span>
              <span class="ek-v" :title="connTypeSummary">{{ connTypeCount }}</span>
            </div>
          </div>
          <div class="empty-grid">
            <!-- 左：快速开始（点一行即打开该连接） -->
            <div class="empty-block">
              <div class="empty-dss-head">
                <span>{{ $t('empty.quickStart') }}</span>
                <span class="empty-dss-count">{{ allConnections.length }}</span>
              </div>
              <div v-if="allConnections.length" class="empty-dss-list">
                <button v-for="c in allConnections.slice(0, 8)" :key="c.id" class="empty-ds"
                        :title="c.host ? $t('tree.openWithHost', { name: c.name, host: c.host }) : $t('tree.open', { name: c.name })" @click="selectConn(c.id)">
                  <DbLogo :type="c.type" :size="18"
                          :connected="isConnOpen(c.id) && !connErrorSet.has(String(c.id))" />
                  <span class="ds-main">
                    <span class="ds-name">{{ c.name }}</span>
                    <span class="ds-sub"><span class="ds-type">{{ typeLabel(c.type) }}</span></span>
                  </span>
                  <el-icon class="ds-go"><ArrowRight /></el-icon>
                </button>
              </div>
              <div v-else class="empty-hs-none">{{ $t('empty.noDatasource') }}</div>
            </div>

            <!-- 右：常用操作 -->
            <div class="empty-block">
              <div class="empty-dss-head"><span>{{ $t('empty.commonActions') }}</span></div>
              <div class="empty-acts">
                <button class="empty-act" @click="treeCtxNewFolder('')">
                  <el-icon><FolderAdd /></el-icon><span>{{ $t('tree.menu.newFolder') }}</span>
                </button>
                <button class="empty-act" @click="openNewConn('')">
                  <el-icon><Plus /></el-icon><span>{{ $t('tree.newConnection') }}</span>
                </button>
                <button class="empty-act" @click="newQueryTab()">
                  <el-icon><Document /></el-icon><span>{{ $t('empty.newQuery') }}</span>
                </button>
                <button class="empty-act" @click="toggleAi">
                  <AiMark /><span>{{ $t('empty.aiAssistant') }}</span>
                </button>
              </div>
            </div>
          </div>

          <!-- 第二行两栏：[最近查询 | MCP 集成]
               历史**不拉高**去填满（拉高后卡里一大片空白，比空着更难看）；
               宽度改由两栏并排用掉，屏幕窄了自动折成一栏。 -->
          <div class="empty-grid">
            <div class="empty-block">
              <div class="empty-dss-head">
                <span>{{ $t('empty.recentQueries') }}</span>
                <span class="empty-dss-count">{{ recentHistory.length }}</span>
                <!-- 清空历史：后端一直有 DELETE /api/dbmind/history，界面却没有入口。
                     只在**有记录**时出现 —— 空卡片上摆一个点了也没用的按钮是噪音。 -->
                <el-tooltip v-if="recentHistory.length" :content="$t('empty.clearHistory')" placement="top">
                  <el-button type="danger" class="empty-head-btn" text size="small" :icon="Delete"
                             @click="onClearHistory" />
                </el-tooltip>
              </div>
              <div v-if="recentHistory.length" class="empty-hist-list">
                <button v-for="h in recentHistory" :key="h.id" class="empty-hi"
                        :title="h.sql" @click="openHistoryItem(h)">
                  <span class="hi-dot" :class="h.status === 'ok' ? 'ok' : 'bad'"></span>
                  <code class="hi-sql">{{ h.sql }}</code>
                  <span class="hi-meta">{{ h.connectionName }} · {{ clockText(h.createdAt) }}</span>
                </button>
              </div>
              <div v-else class="empty-hs-none">
                  <!-- 过滤掉程序自动发的查询后，可能出现"历史非空但这里为空"——文案必须说清，
                       否则用户会以为记录丢了（原来那句"还没有执行过查询"就是这种误导）。 -->
                  <template v-if="recentHistory.length">{{ $t('empty.autoQueriesOnly') }}</template>
                  <template v-else>{{ $t('empty.noQueries') }}</template>
                </div>
            </div>

            <!-- MCP 集成（`crates/dbmind-mcp` 是真实存在的 stdio 服务） -->
            <div class="empty-block">
              <div class="empty-dss-head">
                <span>{{ $t('empty.mcpTitle') }}</span>
                <button class="mcp-go" @click="openSettings('mcp')">{{ $t('empty.mcpGoSettings') }} →</button>
              </div>
              <div class="mcp-code">
                <code>{{ mcpSnippet }}</code>
                <el-button text size="small" class="mcp-copy" @click="copyMcp">{{ $t('empty.copy') }}</el-button>
              </div>
            </div>
          </div>
<!-- 第三行：[近 7 天趋势 | 失败查询] —— 欢迎页底部的留白补真内容：
     左边是近一周的执行量柱状图（成功/失败两段堆叠），右边把最近失败的查询列出来，
     点一条就填进新脚本，改一改重跑 —— 比「记在脑子里再去历史里翻」省事。 -->
<div class="empty-grid empty-extra">
  <div class="empty-block trend-block">
    <div class="empty-dss-head">
      <span>{{ $t('empty.trendTitle') }}</span>
      <span class="trend-legend">
        <i class="lg ok"></i>{{ $t('empty.legendOk') }}
        <i class="lg bad"></i>{{ $t('empty.legendFail') }}
      </span>
    </div>
    <div class="empty-trend">
      <div v-for="d in trendDays" :key="d.key" class="trend-col"
           :title="$t('empty.trendDayTip', { day: d.label, n: d.count })">
        <div class="trend-bars">
          <div v-if="d.fails > 0" class="trend-bar bad" :style="{ height: barHeight(d.fails) }"></div>
          <div v-if="d.count - d.fails > 0" class="trend-bar ok" :style="{ height: barHeight(d.count - d.fails) }"></div>
        </div>
        <span class="trend-n">{{ d.count || '' }}</span>
        <span class="trend-label">{{ d.label }}</span>
      </div>
    </div>
  </div>
  <div class="empty-block">
    <div class="empty-dss-head"><span>{{ $t('empty.dataTools') }}</span></div>
    <div class="empty-acts">
      <button class="empty-act" @click="openCompare">
        <el-icon><Operation /></el-icon><span>{{ $t('empty.compare') }}</span>
      </button>
      <button class="empty-act" @click="openSync">
        <el-icon><Switch /></el-icon><span>{{ $t('empty.sync') }}</span>
      </button>
      <button class="empty-act" @click="openGovernance('quality')">
        <el-icon><Collection /></el-icon><span>{{ $t('qa.rulesTitle') }}</span>
      </button>
      <button class="empty-act" @click="openGovernance('analysis')">
        <el-icon><DataAnalysis /></el-icon><span>{{ $t('qa.title') }}</span>
      </button>
    </div>
  </div>
</div>
          </div>
        </div>
        <el-tabs v-else v-model="activeTab" type="border-card" closable class="dc-tabs"
                 @tab-remove="closeTab" @tab-change="onMainTabChange">
          <el-tab-pane v-for="tab in tabs" :key="tab.id" :name="tab.id" :closable="true" lazy>
            <template #label>
              <!-- 拖拽排序：el-tabs 自己不管排序，重排交给下面几个 handler 改 tabs 数组。
                   tab-drop-before / tab-drop-after 决定插入指示条画在左边还是右边
                   （靠由 dragover 的 clientX 与页签中线比出来）。 -->
              <span class="tab-label"
                    :class="{
                      'tab-dirty': tab.dirty,
                      'tab-dragging': dragTabId === tab.id,
                      'tab-drop-target': dragOverTabId === tab.id && dragTabId !== tab.id,
                      'tab-drop-before': dragOverTabId === tab.id && dragTabId !== tab.id && dragOverSide === 'before',
                      'tab-drop-after': dragOverTabId === tab.id && dragTabId !== tab.id && dragOverSide === 'after'
                    }"
                    :title="tabTitle(tab)"
                    draggable="true"
                    @dragstart="onTabDragStart($event, tab)"
                    @dragover="onTabDragOver($event, tab)"
                    @drop="onTabDrop($event, tab)"
                    @dragend="onTabDragEnd"
                    @contextmenu.prevent="showTabCtxMenu($event, tab)">
                <!-- 连接环境外显：PROD 连接的页签带红色 P 标（防误连） -->
                <span v-if="isProdTab(tab)" class="tab-prod-dot" :title="$t('nav.prodTabTip')">P</span>
                <!-- 类型图标：页签只显示最后一层（表名 / 对象名），是什么类型靠这个图标认 -->
                <el-icon class="tab-icon"><component :is="tabIcon(tab)" /></el-icon>
                <!-- 页签只显示表名 / 对象名，「连接 · 库」的全路径放悬浮提示（tabTitle）；
                     用原生 title 而不是 el-tooltip：页签自己带拖拽排序的鼠标事件，别再叠一层浮层 -->
                {{ tab.dirty ? '* ' : '' }}{{ tabLabelShort(tab) }}
              </span>
            </template>
            <TableDataView v-if="tab.type === 'table'" :conn="connFor(tab.connId)" :database="tab.database || currentDb" :table="tab.table" :readOnly="tab.readOnly" @update-table-rows="onUpdateTableRows" @open-query="onOpenQueryFromTable" @insert-sql="insertSqlToActive" />
            <SqlQueryView v-else-if="tab.type === 'sql'" :ref="el => setSqlRef(tab.id, el)" :conn="conn" :database="currentDb" :script-name="tab.scriptName" :tab-conn-id="tab.connId" :tab-conn-name="tab.connName" :tab-database="tab.database" :initial-sql="tab.initialSql" :sql-loading="!!tab.sqlLoading" @save="onScriptSave(tab.id, $event)" @dirty-change="onScriptDirty(tab.id, $event)" @sql-change="onScriptSqlChange(tab.id, $event)" @conn-change="onEditorConnChange(tab.id, $event)" @conn-rebind="onScriptConnRebind(tab.id, $event)" @db-change="onEditorDbChange" />
            <ErDiagramView v-else-if="tab.type === 'er'" :conn="connFor(tab.connId)" :database="tab.database || currentDb" :conn-id="tab.connId" />

            <TableDetailView v-else-if="tab.type === 'detail'" :conn="connFor(tab.connId)" :database="tab.database || currentDb" :table="tab.table" @deleted="onDetailDeleted" />
            <NoSqlDataView v-else-if="tab.type === 'nosql'" :conn="connFor(tab.connId)" :database="tab.database"
                           :collection="tab.collection" :kind="tab.kind" />
            <ObjectDetailView v-else-if="tab.type === 'object'" :conn="connFor(tab.connId)" :database="tab.database || currentDb"
                              :type="tab.objectType" :name="tab.objectName" @edit="onObjDetailEdit"
                              @insert-sql="insertSqlToActive" />
            <UserDetailView v-else-if="tab.type === 'user'" :conn="connFor(tab.connId)" :database="tab.database || currentDb"
                            :name="tab.userName" @edit="onUserDetailEdit" />
            <UserForm v-else-if="tab.type === 'user-form'" :conn="connFor(tab.connId)" :database="tab.database || currentDb"
                      :edit-mode="tab.mode === 'edit'" :edit-data="tab.editData" :read-only="!!tab.readOnly"
                      :as-role="!!tab.asRole"
                      @saved="onUserFormSaved" @close="closeTab(tab.id)"
                      @edit-role="onUserFormEditRole(tab, $event)" />
            <!-- 用户管理页：按连接管理用户（新增/编辑授权/删除），只跟连接不跟库 ——
                 树里选中数据源（连接节点）就够了，带库反而会在切换数据源时把上一个连接的库名带过来 -->
            <UserManageView v-else-if="tab.type === 'users'" :active-conn-id="String(currentConnId || '')"
                            :reload-tick="userListTick"
                            @open-form="onUserManageForm" @open-role="onUserManageRole" />
            <ObjectFormTab v-else-if="tab.type === 'form'" :conn="connFor(tab.connId)" :database="tab.database || currentDb"
                           :cat="tab.cat" :mode="tab.mode" :object="tab.object" @saved="onObjFormSaved"
                           @kind="tab.formKind = $event" @close="closeTab(tab.id)" />
            <!-- AI 助手：中央工作区形态（左侧能力导航 + 大内容区），与表数据/SQL 并列为一个 Tab。
                 切走再切回对话不丢：对话状态在 ai/panelState.js（跨卸载的模块级 store），
                 这里 v-else-if 卸载组件也没关系 —— restoreThread 见 messages 非空会跳过恢复 -->
            <AiPanel v-else-if="tab.type === 'ai'" mode="studio" :conn="conn" :database="currentDb"
                     :pending="pendingAi"
                     @insert-sql="insertSqlToActive" @panel="onAiPanelCommand" @run-plan="onRunPlan"
                     @open-knowledge="openKnowledge"
                     @close="closeTab(tab.id)" />
            <!-- 知识库工作台：左栏库列表 + 右栏「文档 / 召回测试 / 分段设置」 -->
            <KnowledgeStudio v-else-if="tab.type === 'knowledge'"
                             :focus-kb-id="pendingKbFocus" @focus-done="pendingKbFocus = ''" />
            <!-- 监控工作台：关键指标卡片 + 锁等待/会话/慢查询/表空间/关键参数，支持终止会话 -->
            <MonitorPanel v-else-if="tab.type === 'monitor'" :conn-id="tab.connId" :database="tab.database" />
            <!-- 对象清单：双击树上的类别节点（表/视图/存储过程/函数/触发器/事件/脚本）打开，
                 表格列出全部对象 + 末尾操作栏；动作回到 MainView 复用右键菜单同款实现 -->
            <ObjectListView v-else-if="tab.type === 'catlist'" :conn="connFor(tab.connId)" :cat="tab.cat"
                            :database="tab.database" :conn-id="tab.connId" :reload-tick="catListReloadTick"
                            :connections="allConnections" :dbs-by-conn="dbsByConn"
                            @act="(e) => onCatListAct(tab, e)" />
          </el-tab-pane>
        </el-tabs>
      </main>

      <!-- 把表结构存进知识库：内容由「数据字典」生成，这里只负责选目标库 -->
      <SaveToKbDialog v-model="saveKbOpen" :content="saveKbContent"
                      :default-title="saveKbTitle" :source="saveKbSource" />

      <!-- AI 面板 -->
      <!-- :active 只影响「何时去拉知识库清单/待办/记忆」这三笔隐藏时看不见的数据，
           面板一露出来就会补上；对话恢复、模型清单等仍在挂载时就走，行为不变 -->
      <AiPanel ref="aiPanelRef" v-show="aiOpen" :active="aiOpen" :conn="conn" :database="currentDb" class="ai-panel"
               @insert-sql="insertSqlToActive" @close="aiOpen = false"
               @open-knowledge="openKnowledge"
               @panel="onAiPanelCommand" @run-plan="onRunPlan" />
    </div>

    <!-- 数据对比 / 同步 -->
    <CompareDialog :model-value="compareDialogOpen" :conn="conn" :database="currentDb"
    :tables="allTables" :resume-id="compareResumeId" @update:model-value="onCompareDialogVisible" />
    <SyncDialog :model-value="syncDialogOpen" :conn="conn" :database="currentDb"
                :resume-task-id="bgResumeId" @update:model-value="onSyncDialogVisible" />

    <!-- 任务中心两个视图共用一个弹窗：history = 全部执行记录（**表格 + 分页**，字段：
         类型/任务/状态/开始/结束/耗时/操作）；running = 正在执行（右侧时钟悬浮的轻列表）。
         状态在打开时实时刷新，终态写回记录（持久化），刷新页面后历史仍显示完成/失败。 -->
    <!-- 宽度跟着列走：类型列加宽后 1000px 装不下，最右边的「操作」列会被挤出可视区（要横向滚动） -->
    <el-dialog v-model="bgCenterOpen" width="min(1180px, 96vw)" append-to-body class="bg-center-dialog">
    <template #header>
      <div class="dlg-title">
        <span class="dlg-title-ic"><NavIcon name="tasks" size="16" /></span>
        <span>{{ bgCenterMode === 'running' ? $t('sync.bgRunningTitle') : $t('sync.bgCenter') }}</span>
      </div>
    </template>
    <template v-if="bgCenterMode === 'history'">
    <div v-if="bgTasks.length" class="bg-toolbar">
      <el-button size="small" type="danger" plain :icon="ElDelete" @click="confirmClearBg">{{ $t('sync.bgClear') }}</el-button>
    </div>
    <el-table :data="bgPageRows" size="small" border class="data-table" height="100%" @row-click="resumeBgTask" :row-class-name="() => 'bg-row-click'">
    <!-- 类型列要装得下最长的徽章「生成测试数据」「执行 SQL 文件」（5 个汉字 / 含空格），
         80px 时会被挤成四行竖排（用户截图反馈「类型列太窄了吧」） -->
    <el-table-column :label="$t('ts.kind')" width="124" show-overflow-tooltip align="center" header-align="center">
      <template #default="{ row }"><span class="bg-kind" :class="bgKindClass(row.kind)">{{ bgKindLabel(row.kind) }}</span></template>
    </el-table-column>
    <!-- 「任务」列带连接名（`源连接 / 库 → 目标连接 / 库`）：只写库名时同名库分不清是哪两个实例 -->
    <el-table-column prop="title" :label="$t('ts.task')" min-width="300" show-overflow-tooltip align="center" header-align="center" />
    <!-- 状态列要装下最长的「执行 SQL 文件中...」，太窄会被截成「执行 SQL 文件…」 -->
    <el-table-column :label="$t('ts.status')" width="140" show-overflow-tooltip align="center" header-align="center">
      <template #default="{ row }"><span class="bg-dot bg-dot-inline" :class="bgStatusOf(row.id)"></span>{{ bgStateShort(row.id, row.kind) }}</template>
    </el-table-column>
    <el-table-column :label="$t('ts.start')" align="center" header-align="center" width="150">
      <template #default="{ row }">{{ bgTimeText(row, 'start') }}</template>
    </el-table-column>
    <el-table-column :label="$t('ts.end')" align="center" header-align="center" width="150">
      <template #default="{ row }">{{ row.finishedAt ? bgTimeText(row) : '—' }}</template>
    </el-table-column>
    <el-table-column :label="$t('ts.duration')" align="center" header-align="center" width="80">
      <template #default="{ row }">{{ bgDurationText(row) }}</template>
    </el-table-column>
    <el-table-column :label="$t('ts.actions')" align="center" header-align="center" width="130">
      <template #default="{ row }">
        <el-button text size="small" type="primary" @click.stop="resumeBgTask(row)">{{ $t('ts.view') }}</el-button>
        <!-- 运行中：停止（卡住任务的出口）；已结束：删除 -->
        <el-button v-if="bgStatusOf(row.id) === 'running'" text size="small" type="danger" @click.stop="stopBgTask(row)">{{ $t('common.stop') }}</el-button>
        <el-button v-else text size="small" type="danger" @click.stop="removeBgTask(row.id)">{{ $t('common.delete') }}</el-button>
      </template>
    </el-table-column>
    </el-table>
    <el-pagination v-model:current-page="bgPage" :page-size="bgPageSize" :total="bgTasks.length"
                   layout="total, prev, pager, next" size="small" class="bg-pager" />
    </template>
    <div v-else class="bg-task-list">
    <div v-if="!bgRunningList.length" class="bg-task-empty">{{ $t('sync.bgRunningEmpty') }}</div>
    <div v-for="t in bgRunningList" :key="t.id" class="bg-task-item" @click="resumeBgTask(t)">
    <span class="bg-dot" :class="bgStatusOf(t.id)"></span>
    <span class="bg-kind" :class="bgKindClass(t.kind)">{{ bgKindLabel(t.kind) }}</span>
    <!-- 同上：完整标题挂 title，悬停能看全 -->
    <span class="bg-title" :title="t.title">{{ t.title }}</span>
    <span class="bg-state">{{ bgStateText(t.id, t.kind) }}</span>
    <el-button size="small" text type="danger" @click.stop="stopBgTask(t)">{{ $t('common.stop') }}</el-button>
    </div>
    </div>
    
    </el-dialog>

    <!-- 表右键菜单 -->
    <ul v-if="ctxMenu.show" class="ctx-menu" :style="{ left: ctxMenu.x + 'px', top: ctxMenu.y + 'px' }"
        @click.stop @contextmenu.prevent>
      <!-- ===== 表 ===== -->
      <template v-if="ctxMenu.data?.objectKind === 'table'">
        <!-- 能力位门控：`supportsDDLExec`= 该类型能执行 DDL（SQL 类恒 true、NoSQL false），
             `supportsDdl` = 能**取回**建表语句（Derby/DB2 取不到，但 DROP TABLE 照样能跑）——
             两者别混用：拿 supportsDdl 门控删除操作会把 Derby / DB2 的删除表整个藏掉。 -->
        <li @click="ctxOpenData"><el-icon><Grid /></el-icon><span>{{ $t('common.viewData') }}</span></li>
        <li v-if="featureOf(ctxMenu.data?.connId, 'supportsDDLExec')" @click="ctxOpenDetail"><el-icon><Document /></el-icon><span>{{ $t('menu.editStructure') }}</span></li>
        <li v-if="featureOf(ctxMenu.data?.connId, 'supportsDDLExec')" @click="ctxRenameTable"><el-icon><Edit /></el-icon><span>{{ $t('common.rename') }}</span></li>
        <li v-if="featureOf(ctxMenu.data?.connId, 'supportsDdl')" @click="ctxShowDdl"><el-icon><DocumentCopy /></el-icon><span>{{ $t('menu.viewDdl') }}</span></li>
        <li @click="ctxShowIndexes"><el-icon><Coin /></el-icon><span>{{ $t('menu.viewIndexes') }}</span></li>
        <!-- 索引建议：看这张表缺什么索引，并能「试建 → 撤销」一条龙（规则式，不调模型） -->
        <li @click="ctxShowIndexAdvice"><AiMark /><span>{{ $t('menu.indexAdvice') }}</span></li>
        <li class="divider" />
        <li @click="ctxCopyName"><el-icon><CopyDocument /></el-icon><span>{{ $t('menu.copyTableName') }}</span></li>
        <li class="divider" />
        <li class="has-sub" @mouseenter="ctxSub('sql-tpl')" @mouseleave="ctxSub(null)">
          <el-icon><EditPen /></el-icon><span>{{ $t('menu.genSql') }}</span><el-icon class="arrow"><ArrowRight /></el-icon>
          <ul v-show="ctxMenu.subKey === 'sql-tpl'" class="ctx-submenu">
            <li @click.stop="ctxGenSql('select')">{{ $t('menu.sqlSelect') }}</li>
            <li @click.stop="ctxGenSql('insert')">{{ $t('menu.sqlInsert') }}</li>
            <li @click.stop="ctxGenSql('update')">{{ $t('menu.sqlUpdate') }}</li>
            <li @click.stop="ctxGenSql('delete')">{{ $t('menu.sqlDelete') }}</li>
          </ul>
        </li>
        <li v-if="featureOf(ctxMenu.data?.connId, 'supportsExport')" class="has-sub" @mouseenter="ctxSub('export')" @mouseleave="ctxSub(null)">
          <el-icon><Download /></el-icon><span>{{ $t('menu.exportData') }}</span><el-icon class="arrow"><ArrowRight /></el-icon>
          <ul v-show="ctxMenu.subKey === 'export'" class="ctx-submenu">
            <li @click.stop="ctxExport('csv')">{{ $t('menu.exportCsv') }}</li>
            <li @click.stop="ctxExport('excel')">{{ $t('menu.exportExcel') }}</li>
            <li @click.stop="ctxExport('json')">{{ $t('menu.exportJson') }}</li>
          </ul>
        </li>
        <li v-if="featureOf(ctxMenu.data?.connId, 'supportsImport')" @click="ctxOpenImport"><el-icon><Upload /></el-icon><span>{{ $t('menu.importData') }}</span></li>
        <li v-if="featureOf(ctxMenu.data?.connId, 'supportsTableData')" @click="ctxOpenDataGen"><AiMark /><span>{{ $t('menu.dataGen') }}</span></li>
        <!-- 「发送到 AI」放**一级菜单**：放在 AI 助手子菜单里的话，右键后要悬停才展开，
             第一眼会以为"表上根本没有这个入口"（用户实测反馈）。子菜单里只留
             「数据洞察 / 把表结构存入知识库」这两个更重的动作。 -->
        <li @click="sendNodeToAi(ctxMenu.data)"><AiMark /><span>{{ $t('menu.sendToAi') }}</span></li>
        <!-- AI 入口铺到工作流里：不用先打开 AI 面板再复述一遍表名 -->
        <li class="has-sub" @mouseenter="ctxSub('ai')" @mouseleave="ctxSub(null)">
          <AiMark class="ai-ic" /><span>{{ $t('menu.aiAssistant') }}</span><el-icon class="arrow"><ArrowRight /></el-icon>
          <ul v-show="ctxMenu.subKey === 'ai'" class="ctx-submenu">
            <!-- 带上下文提问：把这张表（含连接 / 库）写进问题并开中央 AI 页签 -->
            <li @click.stop="ctxAiInsightTable">{{ $t('menu.aiInsight') }}</li>
            <li @click.stop="ctxSaveTableToKb">{{ $t('menu.saveTableToKb') }}</li>
          </ul>
        </li>
        <li class="divider" />
        <li v-if="featureOf(ctxMenu.data?.connId, 'supportsDDLExec')" class="danger" @click="ctxClearTable"><el-icon><Delete /></el-icon><span>{{ $t('menu.clearTable') }}</span></li>
        <li v-if="featureOf(ctxMenu.data?.connId, 'supportsDDLExec')" class="danger" @click="ctxTruncateTable"><el-icon><Delete /></el-icon><span>{{ $t('menu.truncateTable') }}</span></li>
        <li v-if="featureOf(ctxMenu.data?.connId, 'supportsDDLExec')" class="danger" @click="ctxDropTable"><el-icon><Delete /></el-icon><span>{{ $t('menu.dropTable') }}</span></li>
        <li class="divider" />
        <li @click="ctxRefreshRows"><NavIcon name="refresh" size="1em" /><span>{{ $t('common.refresh') }}</span></li>
      </template>
      <!-- ===== 视图 ===== -->
      <template v-else-if="ctxMenu.data?.objectKind === 'view'">
        <li @click="ctxOpenData"><el-icon><View /></el-icon><span>{{ $t('common.view') }}</span></li>
        <li v-if="objectDdlAllowed(ctxMenu.data?.connId, 'view')" @click="objEditScript"><el-icon><EditPen /></el-icon><span>{{ $t('common.edit') }}</span></li>
        <li @click="ctxCopyObjName"><el-icon><CopyDocument /></el-icon><span>{{ $t('common.copy') }}</span></li>
        <li v-if="objectDdlAllowed(ctxMenu.data?.connId, ctxMenu.data?.objectKind)" @click="ctxRenameObject"><el-icon><Edit /></el-icon><span>{{ $t('common.rename') }}</span></li>
        <li class="divider" />
        <li @click="ctxAiExplainView" class="ai-item"><AiMark /><span>{{ $t('menu.explainView') }}</span></li>
        <li class="divider" />
        <li v-if="featureOf(ctxMenu.data?.connId, 'supportsDDLExec')" class="danger" @click="objDrop"><el-icon><Delete /></el-icon><span>{{ $t('common.delete') }}</span></li>
        <li @click="objRefresh"><NavIcon name="refresh" size="1em" /><span>{{ $t('common.refresh') }}</span></li>
      </template>
      <!-- ===== 用户 ===== -->
      <template v-else-if="ctxMenu.data?.objectKind === 'user'">
        <!-- 用户管理**只读**：只留「查看」（详情 + 权限展示）。编辑/新建/删除入口
             全部下掉 —— 用户要求先只做查看（编辑链路保留在代码里，随时可恢复） -->
        <li v-if="featureOf(ctxMenu.data?.connId, 'supportsUserDetail')" @click="openUserDetail"><el-icon><View /></el-icon><span>{{ $t('common.view') }}</span></li>
        <li class="divider" />
        <li @click="ctxCopyName"><el-icon><CopyDocument /></el-icon><span>{{ $t('common.copy') }}</span></li>
        <li class="divider" />
        <li @click="objRefresh"><NavIcon name="refresh" size="1em" /><span>{{ $t('common.refresh') }}</span></li>
      </template>
      <!-- ===== NoSQL collection / key / index ===== -->
      <template v-else-if="ctxMenu.data?.objectKind === 'collection'">
        <li @click="ctxOpenNoSqlData"><el-icon><Grid /></el-icon><span>{{ $t('common.viewData') }}</span></li>
        <li class="divider" />
        <li @click="ctxCopyName"><el-icon><CopyDocument /></el-icon><span>{{ $t('menu.copyName') }}</span></li>
        <li class="divider" />
        <li class="danger" @click="ctxDropCollection"><el-icon><Delete /></el-icon><span>{{ $t('common.delete') }}</span></li>
        <li class="divider" />
        <li @click="ctxRefreshCollection"><NavIcon name="refresh" size="1em" /><span>{{ $t('common.refresh') }}</span></li>
      </template>
      <!-- ===== 存储过程 / 函数 / 触发器 / 事件 ===== -->
      <template v-else-if="['procedure', 'function', 'trigger', 'event'].includes(ctxMenu.data?.objectKind)">
        <li v-if="ctxMenu.data?.objectKind === 'procedure'" @click="objRunProcedure"><el-icon><VideoPlay /></el-icon><span>{{ $t('common.run') }}</span></li>
        <li v-if="objectDdlAllowed(ctxMenu.data?.connId, ctxMenu.data?.objectKind)" @click="objViewDetail"><el-icon><Document /></el-icon><span>{{ $t('common.view') }}</span></li>
        <li v-if="objectDdlAllowed(ctxMenu.data?.connId, ctxMenu.data?.objectKind)" @click="objEditScript"><el-icon><EditPen /></el-icon><span>{{ $t('common.edit') }}</span></li>
        <li @click="ctxCopyObjName"><el-icon><CopyDocument /></el-icon><span>{{ $t('common.copy') }}</span></li>
        <li v-if="objectDdlAllowed(ctxMenu.data?.connId, ctxMenu.data?.objectKind)" @click="ctxRenameObject"><el-icon><Edit /></el-icon><span>{{ $t('common.rename') }}</span></li>
        <li class="divider" />
        <li v-if="featureOf(ctxMenu.data?.connId, 'supportsDDLExec')" class="danger" @click="objDrop"><el-icon><Delete /></el-icon><span>{{ $t('common.delete') }}</span></li>
        <li @click="objRefresh"><NavIcon name="refresh" size="1em" /><span>{{ $t('common.refresh') }}</span></li>
      </template>
      <!-- ===== 索引 ===== -->
      <!--
        这里原来是 `v-else`（兜底），于是它成了一段**永远不可达**的代码：
        树的右键只会落在 table / view / procedure / function / trigger / event / user / collection 上，
        从来不会产生 index 节点（索引在「编辑结构 → 索引」页签里管）。
        写成明确的 `v-else-if`：既去掉「兜底却是死代码」的误导，也避免将来某天真的多了
        一种节点时，菜单静默落到一组不相干的动作上。
      -->
      <template v-else-if="ctxMenu.data?.objectKind === 'index'">
        <li @click="objViewDetail"><el-icon><Document /></el-icon><span>{{ $t('common.view') }}</span></li>
        <li @click="objEditDdl"><el-icon><EditPen /></el-icon><span>{{ $t('common.edit') }}</span></li>
        <li class="danger" @click="objDrop"><el-icon><Delete /></el-icon><span>{{ $t('common.delete') }}</span></li>
        <li @click="objRefresh"><NavIcon name="refresh" size="1em" /><span>{{ $t('common.refresh') }}</span></li>
      </template>
    </ul>

    <!-- DDL 弹窗：「复制」统一放右下角（与「生成 SQL」等代码块弹窗同一位置），
         标题栏只留图标 + 标题，不再挤一个按钮（原来还要给它让位避开全屏图标） -->
    <el-dialog v-model="ctxDdlVisible" width="720px" append-to-body
               class="main-dialog ddl-dialog dc-code-dlg">
      <template #header>
        <div class="dlg-title">
          <span class="dlg-title-ic"><el-icon :size="16"><Document /></el-icon></span>
          <span>{{ $t('menu.ddlTitle') }}</span>
        </div>
      </template>
      <pre class="ctx-pre dc-code-block sql">{{ ctxDdl }}</pre>
      <template #footer>
        <el-button size="small" :icon="CopyDocument" @click="copyCtxDdl">{{ $t('common.copy') }}</el-button>
        <!-- 与「生成 SQL」同一套收尾动作：复制 + 插入编辑器（想看/想改这条 DDL 时不必手动复制粘贴） -->
        <el-button size="small" type="primary" @click="insertCtxDdl">{{ $t('tdv.insertToEditor') }}</el-button>
      </template>
    </el-dialog>

    <!-- 索引元数据弹窗：只读看一眼"这张表有哪些索引"（列名跟着各库返回走） -->
    <el-dialog v-model="ctxIndexVisible" width="760px" append-to-body class="main-dialog ctx-index-dialog">
      <template #header>
        <div class="dlg-title">
          <span class="dlg-title-ic"><el-icon :size="16"><Coin /></el-icon></span>
          <span>{{ $t('menu.indexTitle', { table: ctxIndexTable }) }}</span>
        </div>
      </template>
      <div v-loading="ctxIndexLoading" class="ctx-index-wrap">
        <el-table v-if="ctxIndexRows.length" :data="ctxIndexRows" size="small" border style="width:100%">
          <el-table-column v-for="c in ctxIndexCols" :key="c" :prop="c" :label="c" show-overflow-tooltip />
        </el-table>
        <div v-else-if="!ctxIndexLoading" class="ctx-index-empty">
          {{ $t('menu.indexEmpty') }}
        </div>
      </div>
      <template #footer>
        <el-button size="small" :icon="CopyDocument" :disabled="!ctxIndexRows.length"
                   @click="copyCtxIndexes">{{ $t('common.copy') }}</el-button>
      </template>
    </el-dialog>

    <!-- 索引建议（逻辑在 IndexAdvisorDialog.vue）：规则式分析 + 试建/撤销一条龙 -->
    <IndexAdvisorDialog v-model="ctxIndexAdviceVisible" :conn-id="ctxIndexAdviceConn"
                        :database="ctxIndexAdviceDb" :table="ctxIndexAdviceTable" />

    <!-- 导入数据弹窗（逻辑在 ImportDataDialog.vue，打开时快照目标表，成功后回调刷新树） -->
    <ImportDataDialog v-model="ctxImportVisible" :conn="conn" :target="ctxImportTarget" @done="onImportDone" />

    <!-- 数据生成弹窗（逻辑在 DataGenDialog.vue，按真实字段结构推导规则，可预览后批量写入） -->
    <DataGenDialog v-model="ctxDataGenVisible" :conn="connFor(ctxDataGenTarget?.connId)" :target="ctxDataGenTarget"
                   :resume="bgGenResume" @done="onDataGenDone" />

    <!-- AI 解释视图弹窗 -->
    <el-dialog v-model="aiExplainVisible" width="640px" :close-on-click-modal="true" append-to-body class="main-dialog ai-explain-dialog">
      <template #header>
        <div class="dlg-title">
          <AiMark />
          <span>{{ aiExplainTitle }}</span>
        </div>
      </template>
      <div class="ai-explain-body" v-html="aiExplainContent"></div>
    </el-dialog>

    <!-- 新建数据源：只挑类型（导入 / 导出 / 批量管理已移到左侧树右键） -->
    <DataSourcePicker v-model="dsPickerVisible" @selected="onDsSelected" />

    <!-- 连接配置的导入 / 导出 / 批量管理 -->
    <ExportConnsDialog v-model="exportConnsVisible" :preset-ids="exportConnsPreset" />
    <ImportConnsDialog v-model="importConnsVisible" :group="importConnsGroup" @imported="onConnsImported" />
    <ConnManagerDialog v-model="connManagerVisible" @changed="onConnsImported" />

    <!-- 新建/编辑连接 -->
    <ConnectionDialog v-model="connDialogVisible" :conn="editingConn" :custom-folders="customFolders" :initial-group="connDialogInitialEnv" :focus="connDialogFocus" :initial-type="connDialogInitialType" @saved="onConnSaved" @folder-added="refreshFolders" />

    <!-- 数据库 DDL 弹窗 -->
    <el-dialog v-model="dbDdlVisible" width="720px" append-to-body
               class="main-dialog ddl-dialog dc-code-dlg">
      <template #header>
        <div class="dlg-title">
          <span class="dlg-title-ic"><el-icon :size="16"><Coin /></el-icon></span>
          <span>{{ $t('menu.dbDdlTitle') }}</span>
        </div>
      </template>
      <pre class="ctx-pre dc-code-block sql">{{ dbDdlText }}</pre>
      <template #footer>
        <el-button size="small" :icon="CopyDocument" @click="copyDbDdl">{{ $t('common.copy') }}</el-button>
        <el-button size="small" type="primary" @click="insertDbDdl">{{ $t('tdv.insertToEditor') }}</el-button>
      </template>
    </el-dialog>

    <!-- 数据库转储弹窗（逻辑在 DbDumpDialog.vue，打开时自动拉取对象列表） -->
    <DbDumpDialog v-model="dbDumpVisible" :conn="conn" :database="dbCtxTarget" />

    <!-- 在数据库中查找弹窗（逻辑在 DbSearchDialog.vue，打开时自动清空上次关键字与结果） -->
    <DbSearchDialog v-model="dbSearchVisible" :conn="conn" :database="dbCtxTarget" @opentable="openTable" />

    <!-- 运行 SQL 文件弹窗（逻辑在 RunSqlFileDialog.vue，执行成功后回调刷新库节点） -->
    <RunSqlFileDialog v-model="dbRunSqlVisible" :conn="conn" :database="dbCtxTarget" @done="onRunSqlFileDone" />

    <!-- 树右键菜单（folder/conn/blank/db/category） -->
    <ul v-if="treeCtxMenu.show"
        class="tree-ctx-menu"
        :style="{ left: treeCtxMenu.x + 'px', top: treeCtxMenu.y + 'px' }"
        @click.stop="closeTreeCtxMenu">
      <!-- 文件夹上 -->
      <template v-if="treeCtxMenu.kind === 'env-folder'">
        <li class="ctx-item" @click="treeCtxNewConn(treeCtxMenu.env)">
          <el-icon><Plus /></el-icon>{{ $t('tree.menu.newConnection') }}
        </li>
        <li class="ctx-item" @click="treeCtxNewFolder(treeCtxMenu.env)">
          <el-icon><FolderAdd /></el-icon>{{ $t('tree.menu.newFolder') }}
        </li>
        <!-- 置顶 / 取消置顶：只对自定义分组出现；已置顶的显示"取消置顶"，
             其余显示"置顶分组"（判据就是置顶列表本身，与"是不是第一个"无关 —— 新建的分组
             可能天然排第一但并未置顶，那时仍应显示"置顶分组"） -->
        <li v-if="customFolders.includes(treeCtxMenu.env) && !pinnedFolders.includes(treeCtxMenu.env)"
            class="ctx-item" @click="treeCtxPinFolder(treeCtxMenu.env)">
          <span class="ctx-pin" style="width:1em;flex:none;display:inline-flex;align-items:center;justify-content:center">📌</span>{{ $t('tree.menu.pinFolder') }}
        </li>
        <li v-else-if="pinnedFolders.includes(treeCtxMenu.env)"
            class="ctx-item" @click="treeCtxUnpinFolder(treeCtxMenu.env)">
          <span class="ctx-pin" style="width:1em;flex:none;display:inline-flex;align-items:center;justify-content:center">📌</span>{{ $t('tree.menu.unpinFolder') }}
        </li>
        <li class="ctx-item" @click="startRenameGroup(treeCtxMenu.env)">
          <el-icon><Edit /></el-icon>{{ $t('tree.menu.renameFolder') }}
        </li>
        <!-- 删除分组是**连组里的数据源和子分组一起删**（确认框里会报数量），
             不是把连接挪到别处 —— 只清 group 的话它们会落回默认分组「数据源」，节点看着还在。 -->
        <li class="ctx-item danger" @click="treeCtxDeleteFolder(treeCtxMenu.env)">
          <el-icon><Delete /></el-icon>{{ $t('tree.menu.deleteFolder') }}
        </li>
      </template>
      <!-- conn 节点上 -->
      <template v-else-if="treeCtxMenu.kind === 'conn'">
        <li v-if="!isConnOpen(treeCtxMenu.data.connId)" class="ctx-item" @click="treeCtxOpenConn(treeCtxMenu.data.connId)">
          <el-icon><Connection /></el-icon>{{ $t('tree.menu.openConn') }}
        </li>
        <li v-else class="ctx-item" @click="treeCtxCloseConn(treeCtxMenu.data.connId)">
          <el-icon><CircleClose /></el-icon>{{ $t('tree.menu.closeConn') }}
        </li>
        <li class="ctx-item" @click="treeCtxNewConn(treeCtxMenu.env)">
          <el-icon><Plus /></el-icon>{{ $t('tree.menu.newConnection') }}
        </li>
        <li class="divider" />
        <li class="ctx-item" @click="treeCtxEditConn(treeCtxMenu.data.connId)">
          <el-icon><Edit /></el-icon>{{ $t('tree.menu.editConn') }}
        </li>
        <li class="ctx-item" @click="treeCtxCopyConn(treeCtxMenu.data.connId)">
          <el-icon><CopyDocument /></el-icon>{{ $t('tree.menu.copyConn') }}
        </li>
        <!-- `treeCtxTestConn` 早就写好了，只是**从来没挂到菜单上** —— 于是「只想验一下
             连接是否还通」只能靠「打开连接」（顺带展开整棵树）。这里补上入口。 -->
        <li class="ctx-item" @click="treeCtxTestConn(treeCtxMenu.data.connId)">
          <el-icon><Connection /></el-icon>{{ $t('tree.menu.testConn') }}
        </li>
        <li class="divider" />
        <li class="ctx-item" @click="treeCtxNewQueryConn(treeCtxMenu.data.connId)">
          <el-icon><Document /></el-icon>{{ $t('tree.menu.newQuery') }}
        </li>
        <li v-if="!isNoSqlConn(treeCtxMenu.data.connId)" class="ctx-item" @click="treeCtxNewDb(treeCtxMenu.data.connId)">
          <el-icon><FolderAdd /></el-icon>{{ $t('tree.menu.newDb') }}
        </li>
        <li v-if="!isNoSqlConn(treeCtxMenu.data.connId)" class="ctx-item" @click="openBackupRestore('backup', treeCtxMenu.data.connId, '')">
          <el-icon><Download /></el-icon>{{ $t('tree.menu.backupDb') }}
        </li>
        <li v-if="!isNoSqlConn(treeCtxMenu.data.connId)" class="ctx-item" @click="openBackupRestore('restore', treeCtxMenu.data.connId, '')">
          <el-icon><Upload /></el-icon>{{ $t('tree.menu.restoreDb') }}
        </li>
        <!-- 发送到 AI：排在「备份 / 还原」之后、危险操作之前 ——
             它是"把这个对象交给 AI 分析"的入口，与上面那串工作流动作同类。 -->
        <li class="ctx-item" @click="sendNodeToAi(treeCtxMenu.data)">
          <AiMark />{{ $t('menu.sendToAi') }}
        </li>
        <li class="divider" />
        <li class="ctx-item danger" @click="treeCtxDeleteConn(treeCtxMenu.data.connId)">
          <el-icon><Delete /></el-icon>{{ $t('tree.menu.deleteConn') }}
        </li>
        <li class="ctx-item" @click="treeCtxRefreshConn(treeCtxMenu.data.connId)">
          <NavIcon name="refresh" size="1em" />{{ $t('common.refresh') }}
        </li>
      </template>
      <!-- 空白处 -->
      <template v-else-if="treeCtxMenu.kind === 'blank'">
        <li class="ctx-item" @click="treeCtxNewFolder('')">
          <el-icon><FolderAdd /></el-icon>{{ $t('tree.menu.newFolder') }}
        </li>
        <li class="ctx-item" @click="treeCtxNewConn('')">
          <el-icon><Plus /></el-icon>{{ $t('tree.menu.newConnection') }}
        </li>
        <li class="divider" />
        <li class="ctx-item" @click="openConnManager">
          <el-icon><Connection /></el-icon>{{ $t('tree.menu.manageConn') }}
        </li>
        <li class="ctx-item" @click="importConns('')">
          <el-icon><Upload /></el-icon>{{ $t('tree.menu.importConn') }}
        </li>
        <li class="ctx-item" @click="exportConns('')">
          <el-icon><Download /></el-icon>{{ $t('tree.menu.exportConn') }}
        </li>
      </template>
      <!-- 数据库 / schema 节点 -->
      <template v-else-if="treeCtxMenu.kind === 'db' || treeCtxMenu.kind === 'schema'">
        <li class="ctx-item" @click="dbCtxToggleOpen()">
          <el-icon><FolderOpened /></el-icon>{{ isDbCurrentOpen ? $t('tree.menu.closeDb') : $t('tree.menu.openDb') }}
        </li>
        <li class="ctx-item" @click="dbCtxNewQuery()">
          <el-icon><Document /></el-icon>{{ $t('tree.menu.newQuery') }}
        </li>
        <!-- 模式根目录（PG / SQL Server / Kingbase 的库节点）：在这里「新建」= 新建模式。
             其它类型没有独立的模式层（MySQL 的库就是模式、Oracle 的模式就是用户），一律不摆。 -->
        <li v-if="canNewSchema" class="ctx-item" @click="dbCtxNewSchema()">
          <el-icon><Plus /></el-icon>{{ $t('tree.menu.newSchema') }}
        </li>
        <li class="divider" />
        <template v-if="!isNoSqlConn(treeCtxMenu.data?.connId)">
          <li class="ctx-item" @click="dbCtxShowDdl()">
            <el-icon><DocumentCopy /></el-icon>{{ $t('tree.menu.showDbDdl') }}
          </li>
          <li class="ctx-item" @click="dbCtxRunSqlFile()">
            <el-icon><Upload /></el-icon>{{ $t('tree.menu.runSqlFile') }}
          </li>
          <li class="ctx-item" @click="dbCtxDumpSql()">
            <el-icon><Download /></el-icon>{{ $t('tree.menu.dumpSql') }}
          </li>
          <!-- 数据对比 / 数据传输：直接复用顶栏那两个入口 —— 它们吃的是「当前连接 + 当前库」，
               所以先把当前库切到这个库，源就自动是它（用户要的「从哪个库右击就选中哪个」）。
               文案沿用顶栏的 nav.compare / nav.sync，两处字一模一样。 -->
          <!-- 只对「能当传输源/目标」的连接摆这两项：后端 capabilities.dataTransfer 为 false
               的类型（SQLite / H2 / Derby / DuckDB）调 /api/sync、/api/compare 直接 400，
               对话框里也会把这类连接过滤掉 —— 菜单留着只会点出一个空下拉。 -->
          <li v-if="canTransferConn(treeCtxMenu.data?.connId)" class="ctx-item" @click="dbCtxCompare()">
            <el-icon><Operation /></el-icon>{{ $t('nav.compare') }}
          </li>
          <li v-if="canTransferConn(treeCtxMenu.data?.connId)" class="ctx-item" @click="dbCtxSync()">
            <el-icon><Switch /></el-icon>{{ $t('nav.sync') }}
          </li>
          <li class="ctx-item" @click="openBackupRestore('backup', treeCtxMenu.data?.connId, treeCtxMenu.data?.db || treeCtxMenu.data?.label)">
            <el-icon><Download /></el-icon>{{ $t('tree.menu.backupDb') }}
          </li>
          <li class="ctx-item" @click="openBackupRestore('restore', treeCtxMenu.data?.connId, treeCtxMenu.data?.db || treeCtxMenu.data?.label)">
            <el-icon><Upload /></el-icon>{{ $t('tree.menu.restoreDb') }}
          </li>
          <!-- 与「连接」菜单保持同一位置（备份 / 还原之后），两个菜单不打架 -->
          <li class="ctx-item" @click="sendNodeToAi(treeCtxMenu.data)">
            <AiMark />{{ $t('menu.sendToAi') }}
          </li>
          <li class="divider" />
          <li class="ctx-item" @click="dbCtxSearch()">
            <el-icon><Search /></el-icon>{{ $t('tree.menu.searchInDb') }}
          </li>
          <li class="ctx-item" @click="dbCtxEr()">
            <el-icon><Connection /></el-icon>{{ $t('tree.menu.erDiagram') }}
          </li>
          <li class="divider" />
          <!-- 删除数据库：NoSQL 节点也走这套菜单，之前它写在这个 template **之外**，
               Redis 的库节点上同样会冒出这一项（点了必然失败）。移进来一起门控，
               再叠一层 supportsDDLExec：不能执行 DDL 的源不摆。 -->
          <li v-if="featureOf(treeCtxMenu.data?.connId, 'supportsDDLExec')" class="ctx-item danger" @click="dbCtxDrop()">
            <el-icon><Delete /></el-icon>{{ $t('tree.menu.dropDb') }}
          </li>
          <li class="divider" />
        </template>
        <li class="ctx-item" @click="dbCtxRefresh()">
          <NavIcon name="refresh" size="1em" />{{ $t('common.refresh') }}
        </li>
      </template>
      <!-- catalog 节点（Doris）：只留 catalog 真正能做的事。
           ⚠️ 动作名用 `catalogCtx*` 前缀，别叫 `catRefresh` —— 那个名字已经被
           **分类目录（category）**那套占了（`cat` 指 category，不是 catalog），
           曾经因此直接编译失败：Identifier 'catRefresh' has already been declared。 -->
      <template v-else-if="treeCtxMenu.kind === 'catalog'">
        <li class="ctx-item" @click="catalogCtxNewQuery()">
          <el-icon><Document /></el-icon>{{ $t('tree.menu.newQuery') }}
        </li>
        <li class="divider" />
        <li class="ctx-item" @click="catalogCtxRefresh()">
          <NavIcon name="refresh" size="1em" />{{ $t('common.refresh') }}
        </li>
        <!-- 内置 catalog（internal）装着用户真正的库与表，Doris 不允许删 —— 门控掉；
             外部 catalog（如 jdbc 映射的 mysql_216）删的只是「映射」，外部数据不受影响 -->
        <template v-if="String(treeCtxMenu.data?.catalog || '').toLowerCase() !== 'internal'">
          <li class="divider" />
          <li class="ctx-item danger" @click="catalogCtxDrop()">
            <el-icon><Delete /></el-icon>{{ $t('tree.menu.dropCatalog') }}
          </li>
        </template>
      </template>
      <!-- 分类目录（Tables/Views/Procedures/...） -->
      <template v-else-if="treeCtxMenu.kind === 'category'">
        <!-- 视图 / 存储过程·函数 / 触发器 / 事件 不再提供「新建」入口（保留表、脚本、用户） -->
        <li v-if="treeCtxMenu.cat === 'tables'" class="ctx-item" @click="catCreate('tables')">
          <el-icon><Plus /></el-icon>{{ $t('tree.menu.create') }}
        </li>
        <li v-else-if="treeCtxMenu.cat === 'scripts'" class="ctx-item" @click="catCreate('scripts')">
          <el-icon><Plus /></el-icon>{{ $t('tree.menu.create') }}
        </li>
        <!-- 用户「新建」入口已随「用户管理只读」一并下掉 -->
        <li class="divider" />
        <li class="ctx-item" @click="catRefresh(treeCtxMenu.db)">
          <NavIcon name="refresh" size="1em" />{{ $t('common.refresh') }}
        </li>
      </template>
      <!-- 脚本节点：查看（直接跳到 SQL 编辑器页签）/ 重命名 / 删除 -->
      <template v-else-if="treeCtxMenu.kind === 'script'">
        <li class="ctx-item" @click="scriptCtxView()">
          <el-icon><View /></el-icon>{{ $t('tree.menu.viewScript') }}
        </li>
        <li class="ctx-item" @click="scriptCtxRename()">
          <el-icon><EditPen /></el-icon>{{ $t('tree.menu.renameScript') }}
        </li>
        <li class="divider" />
        <li class="ctx-item danger" @click="scriptCtxDelete()">
          <el-icon><Delete /></el-icon>{{ $t('common.delete') }}
        </li>
      </template>
    </ul>
  </div>

  <!-- Tab 右键菜单 -->
  <ul v-if="tabCtxMenu.show" class="tab-ctx-menu"
      :style="{ left: tabCtxMenu.x + 'px', top: tabCtxMenu.y + 'px' }"
      @click.stop @contextmenu.prevent>
    <li class="ctx-item" @click="tabCtxClose('self')">
      <el-icon><Close /></el-icon><span>{{ $t('tab.closeSelf') }}</span>
    </li>
    <li class="ctx-item" @click="tabCtxClose('others')">
      <el-icon><CircleClose /></el-icon><span>{{ $t('tab.closeOthers') }}</span>
    </li>
    <li class="ctx-item" @click="tabCtxClose('left')">
      <el-icon><ArrowLeft /></el-icon><span>{{ $t('tab.closeLeft') }}</span>
    </li>
    <li class="ctx-item" @click="tabCtxClose('right')">
      <el-icon><ArrowRight /></el-icon><span>{{ $t('tab.closeRight') }}</span>
    </li>
    <li class="divider" />
    <li class="ctx-item" @click="tabCtxClose('all')">
      <el-icon><Delete /></el-icon><span>{{ $t('tab.closeAll') }}</span>
    </li>
  </ul>

  <!-- 树 CRUD 弹窗：新建库 / 新建分组 / 重命名分组 / 重命名表（逻辑在各子组件中，父只保留开关 / 上下文 / 刷新回调） -->
  <NewDbDialog v-model="newDbVisible" :conn-id="newDbCtx.connId" :conn-type="newDbCtx.connType" @created="onNewDbCreated" />
  <!-- 插件中心：装 / 卸 / 启停 / 升级声明式插件包。做成弹窗而不是页签 ——
       装完就关，不需要长期占着一块工作区；技能本身在 AI 对话里生效。 -->
  <el-dialog v-model="pluginsOpen" width="min(1040px, 94vw)"
             append-to-body class="plg-dialog">
    <template #header>
      <div class="dlg-title">
        <span class="dlg-title-ic"><el-icon :size="16"><MagicStick /></el-icon></span>
        <span>{{ $t('plg.title') }}</span>
      </div>
    </template>
    <PluginCenter />
  </el-dialog>
  <!-- 脚本管理：跨连接/跨库列表 + 搜索 + 增删改查（增/改回 SQL 编辑器） -->
  <ScriptManagerDialog
    v-model="scriptsOpen"
    @open="onScriptMgrOpen"
    @create="onScriptMgrCreate"
  />
  <FolderDialogs v-model:new-open="folderCreateVisible" v-model:rename-open="folderRenameVisible"
                 :env="folderEnv" :connections="allConnections"
                 @folder-created="onFolderCreated" @folder-renamed="onFolderRenamed" />
  <RenameTableDialog v-model="renameTableVisible" :ctx="renameTableCtx" @renamed="onTableRenamed" />
  <RenameObjectDialog v-model="renameObjectVisible" :ctx="renameObjectCtx" @renamed="onObjectRenamed" />

  <BackupRestoreDialog
    v-if="backupRestore.connectionId"
    :key="backupRestore.connectionId + '|' + backupRestore.mode + '|' + backupRestore.database + '|' + (backupRestore.resumeTaskId || '')"
    v-model="backupRestore.visible"
    :mode="backupRestore.mode"
    :connection-id="backupRestore.connectionId"
    :conn-type="connFor(backupRestore.connectionId)?.type || ''"
    :database="backupRestore.database"
    :resume-task-id="backupRestore.resumeTaskId"
  />

  <SettingsView v-model="settingsOpen" :initial-tab="settingsTab" />

  <!-- 检查更新：Release 说明按 Markdown 渲染（下载表格 / 代码块不再是原始文本） -->
  <!-- 检查更新：Release 说明按 Markdown 渲染（下载表格 / 代码块不再是原始文本）。
       高度**自适应内容、但不超过 76vh**：内容少就矮着，内容多在 body 内部滚动，
       不会把弹窗撑成整屏。高度/滚动用内联样式（el-dialog 是 teleport 渲染的，
       scoped 里的 :deep 规则不一定命中，内联最稳） -->
  <el-dialog
    v-model="updateVisible"
    class="upd-dialog"
    width="560px"
    align-center
    :close-on-click-modal="false"
    :style="{ maxHeight: '76vh', display: 'flex', flexDirection: 'column' }"
    :body-style="{ flex: '1 1 auto', minHeight: '0', overflowY: 'auto', padding: '4px 20px 10px' }"
    @close="closeUpdateDialog(false)"
  >
    <!-- 标题走 #header 槽位（与「数据传输 / 数据对比 / 数据库 DDL」等弹窗一致）：
         圆角渐变徽标 + 文字。用 title 属性只有一行光秃秃的文字，和别的弹窗放一起显得少一截（用户反馈）。
         图标与顶栏「检查更新」按钮同源（NavIcon name=update）—— 同一动作必须同一枚图标 -->
    <template #header>
      <div class="dlg-title">
        <span class="dlg-title-ic"><NavIcon name="update" size="16" /></span>
        <span>{{ $t('update.title') }} · v{{ updateInfo && updateInfo.latest }}</span>
      </div>
    </template>
    <div v-if="updateInfo" class="upd-body">
      <p class="upd-lead">{{ $t('update.found', { v: updateInfo.latest, cur: updateInfo.current }) }}</p>
      <!-- eslint-disable-next-line vue/no-v-html -- 说明来自自家 Release，渲染器已转义 -->
      <div class="upd-notes markdown-body" v-html="updateInfo.notesHtml"></div>
      <a v-if="updateInfo.truncated" class="upd-more" :href="updateInfo.releaseUrl"
         target="_blank" rel="noopener">{{ $t('update.moreNotes') }}</a>
    </div>
    <template #footer>
      <div class="upd-footer">
        <!-- 「不再提示此版本」只在自动弹出时出现；手动点图标检查时不显示。
             右上角 × / ESC 只是关闭（不记 skip，下次有新版照常提示） -->
        <el-button v-if="updateInfo && updateInfo.isAuto" size="small" @click="closeUpdateDialog(true)">{{ $t('update.neverAgain') }}</el-button>
        <el-button size="small" @click="gotoDownload">{{ $t('update.goto') }}</el-button>
        <el-button size="small" type="primary" @click="doApplyUpdate">{{ $t('update.apply') }}</el-button>
      </div>
    </template>
  </el-dialog>

  <!-- 在线更新：安装包下载进度（关掉窗口不会中断下载） -->
  <el-dialog
    v-model="dlVisible"
    class="upd-dl"
    width="420px"
    :show-close="dlStatus === 'running'"
    :close-on-click-modal="false"
  >
    <!-- 与上面「检查更新」弹窗同款标题（同一条流程里的两屏，图标必须同一枚） -->
    <template #header>
      <div class="dlg-title">
        <span class="dlg-title-ic"><NavIcon name="update" size="16" /></span>
        <span>{{ $t('update.dlTitle') }}</span>
      </div>
    </template>
    <div class="upd-dl-body">
      <!-- 进度条居中、百分比放进条内：以前百分比孤零零挂在最右，跟进度不像一件事 -->
      <el-progress
        :percentage="dlTotal > 0 ? Math.min(100, Math.round((dlReceived / dlTotal) * 100)) : 0"
        :status="dlStatus === 'failed' ? 'exception' : dlStatus === 'done' ? 'success' : undefined"
        :stroke-width="10"
        :text-inside="true"
        :indeterminate="dlPreparing"
        :show-text="!dlPreparing"
      />
      <div class="upd-dl-stats">
        <span v-if="dlStatus === 'running'">{{ dlRunningText }}</span>
        <span v-else-if="dlStatus === 'done'" class="upd-dl-ok">{{ $t('update.dlDone') }}</span>
        <span v-else class="upd-dl-err">{{ dlError }}</span>
      </div>
      <!-- 完成态**只说一句状态**（上面那行「下载完成，正在安装更新」）。
           「会自动关闭/自动打开」「安装包存哪」这些已经挪到点「在线更新」时的确认弹窗里 ——
           下载过程中的提示没必要在完成时再重复一遍（用户反馈）。
           唯一留下的是下面这条**风险提示**：走了镜像又拿不到官方校验值时，必须说清它自证不了完整性。 -->
      <div v-if="dlStatus === 'done' && dlUnverified" class="upd-dl-sub">{{ $t('update.dlUnverified') }}</div>
      <!-- 失败时不再另加一行"下一步怎么办"：后端那句话本身就是一句简短的可操作提示
           （"下载失败（N 个下载源都没成功）。可以点「重试」继续…"），加一行反而更啰嗦 -->
      <!-- 进度条下面**不再有"过程说明"那一行**：换源 / 续传 / 重试 / 连接中 都嫌吵（用户反馈），
           后端也不再产生 note —— 进度与速度那一行已经说明一切，细节去日志看 -->
    </div>
    <template #footer>
      <!-- 失败必须能**原地重试**：以前失败后只能重启软件，点更新图标永远弹回同一个报错页 -->
      <template v-if="dlStatus === 'failed'">
        <el-button size="small" @click="closeDownloadDialog">{{ $t('update.dlClose') }}</el-button>
        <el-button v-if="dlUrl" size="small" @click="copyText(dlUrl, $t('common.copied'))">{{ $t('update.dlCopyLink') }}</el-button>
        <el-button size="small" type="primary" @click="retryDownload">{{ $t('update.dlRetry') }}</el-button>
      </template>
      <!-- 下载完成：这里才是**真正那一步确认** —— 安装会关掉应用，得用户点头。
           「稍后」也不丢东西：包留在本地，弹窗里随时能再点「现在更新」。 -->
      <template v-else-if="dlStatus === 'done'">
        <el-button size="small" @click="closeDownloadDialog">{{ $t('update.dlLater') }}</el-button>
        <el-button size="small" type="primary" @click="doInstall">{{ $t('update.dlNow') }}</el-button>
      </template>
      <template v-else-if="dlStatus !== 'running'">
        <el-button size="small" type="primary" @click="closeDownloadDialog">{{ $t('common.confirm') }}</el-button>
      </template>
      <template v-else>
        <!-- 运行中还留了一条"自救"的路：镜像快慢随时翻转，不该让人只能干等。
             按一次 = 重新测速、换到当下最快的源，并从已下载的断点接着下 -->
        <el-button size="small" @click="switchSource">{{ $t('update.dlFaster') }}</el-button>
        <el-button size="small" type="primary" @click="closeDownloadDialog">{{ $t('update.dlBackground') }}</el-button>
      </template>
    </template>
  </el-dialog>

  <!-- 数据治理（敏感数据 / 质量 / 关系 / 容量 / 变更影响 / 索引建议） -->
  <AiGovernanceDialog v-model="governanceOpen" :conn="conn" :database="currentDb"
                      :initial-tab="governanceTab" :auto-run="governanceAutoRun" />

  <!-- 命令面板（Ctrl/⌘ + K）：自然语言 → 操作计划 -->
  <CommandPalette v-model="paletteOpen" :conn="conn" :database="currentDb" @run-plan="onRunPlan" />

  <!-- 危险操作进度：删除 / 清空 / 截断 / 批量删除。
       秒级操作不会看到它（延迟 400ms 才弹）；真慢的时候才有计时 + 逐条日志。
       `cancellable` 只对「批量删除连接」为真 —— 那个循环在前端，取消是真的停；
       单个 DDL 已经交给数据库执行了，客户端停不下来，索性不给取消按钮。 -->
  <TaskProgressDialog
    v-model:visible="dangerVisible"
    :title="dangerTitle"
    :target-name="dangerTargetName"
    :status="dangerStatus"
    :total="-1"
    :message="dangerMessage"
    :logs="dangerLogs"
    :show-logs="true"
    :cancellable="dangerCancellable"
    :canceling="false"
    @cancel="dangerCancel"
    @close="dangerVisible = false"
  />

  <!-- 导出任务进度弹窗：显示真实进度、实时日志、取消、完成下载 -->
  <TaskProgressDialog
    v-model:visible="exportProgressVisible"
    task-kind="export"
    :target-name="exportTargetName || $t('tree.dataName')"
    :status="exportStatus"
    :done="exportDone"
    :total="exportTotal"
    :phase="exportPhase"
    :message="exportMessage"
    :logs="exportLogs"
    :canceling="exportCanceling"
    :backgroundable="true"
    :retryable="true"
    @cancel="cancelExportTask"
    @close="onExportProgressClose"
    @retry="retryExportPolling"
  />

  <!-- 任务中心「查看」的通用进度窗：导出 / 转存 / 导入 / 造数 / 执行 SQL 文件
       这些任务提交时只留了 taskId（源文件与保存句柄都没了），重新打开原对话框没有意义，
       这里按 taskId 实时查询，等于「回到它当时的运行状态」；结束后可下载产物。 -->
  <TaskProgressDialog
    v-model:visible="bgDetailVisible"
    :title="bgDetailTask?.title || $t('sync.bgCenter')"
    :task-kind="bgDetailKind"
    :target-name="bgDetailTargetName"
    :status="bgDetailStatus"
    :done="bgDetailDone"
    :total="bgDetailTotal"
    :phase="bgDetailPhase"
    :message="bgDetailMessage"
    :logs="bgDetailLogs"
    :canceling="bgDetailCanceling"
    :backgroundable="true"
    @cancel="cancelBgDetail"
    @close="closeBgDetail"
  />
</template>

<script setup>
import { ref, computed, onMounted, onBeforeUnmount, watch, nextTick, defineAsyncComponent, h } from 'vue'

import { applyTaskSnapshot, finishExport, pickExportTarget } from '../../utils/useExportTask'
import { useRoute, useRouter } from 'vue-router'
import { ElMessage, ElMessageBox, ElLoading } from 'element-plus'
import { renderMarkdown } from '../../utils/markdown'
import { errMsg } from '../../utils/errMsg'
import { PREDEF_ENVS, ENV_ORDER_BASE, envLabel, envColor, envShort, envTitle } from '../../utils/envs'
import { desktopShell } from '../../utils/desktopShell'
import { readSchemaCache, writeSchemaCache, removeSchemaCache, removeSchemaCachesOfDb, invalidateSchemaCache } from '../../utils/schemaCache'
import { rememberConnNames, connNameOf } from '../../utils/connNames'
import { connErrorRaw } from '../../utils/connErrors'
// 脚本存储的读写口径（改名/删除与「脚本管理」弹窗共用，见 utils/sqlScripts.js）
import { removeScript, renameScript, hasSameName } from '../../utils/sqlScripts'
/**
 * 模式清单的持久缓存键（与 `dbs:` / `tables:` 同一套 stale-while-revalidate 机制）。
 * 定义在顶部：预热（`prewarmRecentConnections` / `warmUpBeforeFirstClick`）与
 * 展开连接（`dbOrSchemaNodes`）都写这份键，**键的构成必须只有这一处**，改了两边就对不上。
 */
const schemaCacheKeyOf = (connId, database) => 'schemas:' + connId + ':' + database
import { parseMySqlGrants, parseSqlServerPerms } from '../../utils/grants'
import { getEditorSettings, uiPersistError } from '../../utils/settings'
import { topMenuVisible } from '../../utils/topMenu'
// 顶栏直显上限：启用的菜单超过这个数时，第 N+1 个起收进「更多」下拉
const TOP_MENU_MAX = 6
const topMenuPrimary = computed(() => topMenuVisible.value.slice(0, TOP_MENU_MAX))
const topMenuOverflow = computed(() => topMenuVisible.value.slice(TOP_MENU_MAX))

// ===== 顶栏菜单小屏压缩：永远单行，放不下从右往左逐项收成纯图标（v-fast-tip 快速显示文字） =====
// 用二分而不是逐级试：逐级法每次改 class 都会让 scrollWidth/clientWidth 重排，
// Server 2012 R2 上 WebView2 的 DWM/合成链路慢，拖窗口时连续 resize 会把主线程拖死。
const topNavEl = ref(null)
let topNavFitRaf = 0
const fitTopNav = () => {
  const nav = topNavEl.value
  if (!nav || !nav.offsetParent) return
  const items = [...nav.querySelectorAll('.top-menu-item')]
  if (!items.length) return
  const setIcon = (item, on) => {
    if (item.classList.contains('icon-only') !== on) item.classList.toggle('icon-only', on)
  }
  const allWide = () => { items.forEach(i => setIcon(i, false)) }
  const apply = (count) => {
    const iconCount = Math.max(0, Math.min(items.length, count))
    items.forEach((item, idx) => setIcon(item, idx >= items.length - iconCount))
  }
  const fits = (count) => {
    apply(count)
    return nav.scrollWidth <= nav.clientWidth + 1
  }
  allWide()
  if (fits(0)) return
  let lo = 0
  let hi = items.length
  while (lo < hi) {
    const mid = Math.ceil((lo + hi) / 2)
    if (fits(mid)) hi = mid - 1
    else lo = mid
  }
  apply(lo)
}
const onTopNavResize = () => {
  if (topNavFitRaf) return
  topNavFitRaf = requestAnimationFrame(() => { topNavFitRaf = 0; fitTopNav() })
}
// 「UI 设置没能写进后端」的统一提示（由 utils/settings.js 派发）。同一项 10 秒内只提示一次，
// 免得连点开关时刷屏；本地缓存可能已生效，所以文案要说清「本次生效、重启可能回退」。
const uiPersistWarnAt = new Map()
const onUiPersistFailed = (ev) => {
  const detail = String(ev?.detail || '')
  const key = detail.split(':')[0]
  const now = Date.now()
  if (now - (uiPersistWarnAt.get(key) || 0) < 10000) return
  uiPersistWarnAt.set(key, now)
  ElMessage.warning(t('mv.uiPersistFailed', { detail }))
}
onMounted(() => {
  window.addEventListener('resize', onTopNavResize)
  window.addEventListener('dbmind-ui-persist-failed', onUiPersistFailed)
  // 启动阶段（本组件还没挂上）就已经失败的这一次补报出来：事件发得比监听早，不补就永久丢了
  if (uiPersistError.value) onUiPersistFailed({ detail: uiPersistError.value })
  // 字体就绪后菜单文字宽度会变（首帧回退字体窄），重新量一次，否则溢出残留到手动刷新
  if (document.fonts?.ready) document.fonts.ready.then(() => onTopNavResize()).catch(() => {})
})
onBeforeUnmount(() => {
  window.removeEventListener('resize', onTopNavResize)
  window.removeEventListener('dbmind-ui-persist-failed', onUiPersistFailed)
  if (topNavFitRaf) cancelAnimationFrame(topNavFitRaf)
})
// 菜单配置 / 语言切换会改条目数量与文字宽度，重新量一次
watch([topMenuPrimary, () => locale.value], () => nextTick(onTopNavResize))
import { Reading, Delete as ElDelete } from '@element-plus/icons-vue'
import AiMark from '../../common/AiMark.vue'
// 顶栏右侧那组图标的统一出口（SVG + currentColor，深浅主题同一套资源）
import NavIcon from '../../common/NavIcon.vue'
import { getThemeSettings, saveThemeSettings, applyTheme, resolveTheme, getResolvedTheme, onResolvedThemeChange } from '../../utils/theme'
import { locale, setLocale } from '../../utils/i18n'
import fastTip from '../../utils/fastTip'
// 模板里的 v-fast-tip（顶栏菜单收成图标后的快速悬浮提示，120ms）
const vFastTip = fastTip
import { formatSql as smartFormatSql, connDialectOf } from '../../utils/sqlFormat'
import { buildCatChildren, buildObjectCategories, isFunctionRoutine, TREE_FIRST_PAGE } from './treeNodes'
import { t, tMsg } from '../../utils/i18n'
// 应用级快捷键（Ctrl+N 新建脚本）：键位表与「录制中/有弹层」两道守卫
import { loadShortcuts, matchesShortcut, isShortcutSuppressed } from '../../utils/shortcuts'
import { hasVisibleOverlay } from '../../utils/useShortcuts'
import { openExternal } from '../../utils/externalLinks'
import { bgTasks, addBgTask, removeBgTask, clearBgTasks, setBgTaskStatus, ensureBgTasksStore } from '../sync/backgroundTasks'
// 后台任务的类型分派（状态 / 取消 / 文案 / 能否就地还原）：一处 switch，别再在界面里写第二份
import { bgKindKey, bgKindClassOf, bgKindStopMsg, bgKindRunningKey, bgTaskStatus, bgTaskCancel, bgIsTerminal, bgInlineResumable } from '../sync/bgTaskApi'
import { Coin, Setting, SetUp, Plus, Folder, FolderAdd, Grid, View, Mouse, Switch, Promotion, Search, Operation, BellFilled, Timer, DocumentRemove, Document, DocumentCopy, Download, Upload, ArrowRight, ArrowLeft, ArrowUp, Expand, Fold, Edit, Delete, Connection, FolderOpened, CopyDocument, EditPen, Cpu, CircleClose, Close, SwitchButton, Loading, User, UserFilled, CollectionTag, Collection, ArrowDown, DataAnalysis, Monitor, Stopwatch, VideoPlay, MagicStick } from '@element-plus/icons-vue'
import { listConnections, listCatalogs, listDatabases, listSchemas, listTables, listColumns, listIndexes, getTableCounts, disconnectSessions, disconnectDatabase, noSqlDatabases, noSqlCollections, noSqlDeleteCollection, listProcedures, listTriggers, listEvents, listUsers, getUserInfo, userAction, getTableDdl, getObjectInfo, exportData, exportStart, exportTask, exportCancel, testConnectionById, deleteConnection, tableAction, getFeatures, alterTable, executeSql, copyConnection, saveConnection, aiNl2sql, aiExplain, aiInsight, aiDataDict, listHistory, clearHistory } from '../../api'
import TaskProgressDialog from '../../common/TaskProgressDialog.vue'
// 任务状态查询/取消已全部按 kind 分派到 modules/sync/bgTaskApi.js，这里只留设置读取
import { getSettings } from '../../api'
import { showSafetyNotice, setSafetyConnResolver } from '../../utils/safetyNotice'
// 生产判定（角标 / 分组 / 旧分组键，与后端 is_prod_environment 同一口径）——
// 与用户管理页 / 用户表单共用同一个判定，避免"这里认、那里不认"
import { isProdConn } from '../../utils/connGuard'
// 近 7 天趋势的按天聚合（后端从持久化的 query_history 直接聚合，不再由前端数最近 200 条）
import { queryTrend } from '../../api'
import { recordRecentConnection, rankRecentConnections } from '../../utils/recentConnections'
import { readUnreachableIds, markUnreachable, clearUnreachable } from '../../utils/connHealth'
import { pureFolders, loadPureFolders, addPureFolder, renamePureFolder, removePureFolder, savePureFolders } from '../../utils/folders'
import { pinnedFolders, loadPinnedFolders, pinFolder, unpinFolder } from '../../utils/folders'
import { isNoSql as isNoSqlType, labelOf, quoteStyleOf, schemaLevelOf, byType, hideDbLevelOf, dbDisplayOf, hasCatalogsOf, webSchemeOf, formatDialectOf, canCreateSchemaOf, canDropDatabaseOf, dropIfExistsOf, dropCreateKindsOf, dropDbKickSessionsOf } from '../../types'
// 占位库 `(default)` 的显示名：只在界面上换成「默认」，node.db 与请求参数仍用原值
import { dbLabelOf } from '../../utils/dbLabel'
import AiPanel from '../ai/AiPanel.vue'
import SaveToKbDialog from '../knowledge/SaveToKbDialog.vue'
import DbLogo from '../../common/DbLogo.vue'
import ConnInfoCard from './ConnInfoCard.vue'
import ObjCommentCard from './ObjCommentCard.vue'

// ===== 按需加载的视图与弹窗 =====
// 下面这些组件只有「打开某个 tab」或「点开某个弹窗」之后才会用到，静态 import 会把它们全部打进首屏 index chunk，
// 启动时就要多下载、多解析、多编译几百 KB。改成 defineAsyncComponent 后由 Vite 各自拆成独立 chunk，用到时才拉取
// （本地服务，首次点击的加载几乎无感）。
// 例外：AiPanel 用 v-show 常驻（要保留内部对话状态）、DbLogo 只有几 KB，这两类保持静态导入。
// 注意：新增的 tab/弹窗组件请沿用这种写法，避免首屏 chunk 再次膨胀。
const TableDataView = defineAsyncComponent(() => import('./TableDataView.vue'))
const ErDiagramView = defineAsyncComponent(() => import('./ErDiagramView.vue'))
const SqlQueryView = defineAsyncComponent(() => import('./SqlQueryView.vue'))
const TableDetailView = defineAsyncComponent(() => import('./TableDetailView.vue'))
const NoSqlDataView = defineAsyncComponent(() => import('./NoSqlDataView.vue'))
const ObjectDetailView = defineAsyncComponent(() => import('./ObjectDetailView.vue'))
const UserDetailView = defineAsyncComponent(() => import('./UserDetailView.vue'))
const UserForm = defineAsyncComponent(() => import('./UserForm.vue'))
// 用户管理：顶栏第一个入口打开的独立页面（连接级，不跟着当前库走）
const UserManageView = defineAsyncComponent(() => import('./UserManageView.vue'))
const ObjectFormTab = defineAsyncComponent(() => import('./ObjectFormTab.vue'))
const DbDumpDialog = defineAsyncComponent(() => import('./DbDumpDialog.vue'))
const DbSearchDialog = defineAsyncComponent(() => import('./DbSearchDialog.vue'))
const RunSqlFileDialog = defineAsyncComponent(() => import('./RunSqlFileDialog.vue'))
const ImportDataDialog = defineAsyncComponent(() => import('./ImportDataDialog.vue'))
const DataGenDialog = defineAsyncComponent(() => import('./DataGenDialog.vue'))
// 索引建议：规则式分析 + 试建/撤销（懒加载，不进首屏）
const IndexAdvisorDialog = defineAsyncComponent(() => import('./IndexAdvisorDialog.vue'))
const NewDbDialog = defineAsyncComponent(() => import('./NewDbDialog.vue'))
const FolderDialogs = defineAsyncComponent(() => import('./FolderDialogs.vue'))
const RenameTableDialog = defineAsyncComponent(() => import('./RenameTableDialog.vue'))
const RenameObjectDialog = defineAsyncComponent(() => import('./RenameObjectDialog.vue'))
const BackupRestoreDialog = defineAsyncComponent(() => import('./BackupRestoreDialog.vue'))
const CompareDialog = defineAsyncComponent(() => import('../compare/CompareDialog.vue'))
const SyncDialog = defineAsyncComponent(() => import('../sync/SyncDialog.vue'))
const ConnectionDialog = defineAsyncComponent(() => import('../connection/ConnectionDialog.vue'))
const DataSourcePicker = defineAsyncComponent(() => import('../../common/DataSourcePicker.vue'))
const ExportConnsDialog = defineAsyncComponent(() => import('../../common/ExportConnsDialog.vue'))
const ImportConnsDialog = defineAsyncComponent(() => import('../../common/ImportConnsDialog.vue'))
const ConnManagerDialog = defineAsyncComponent(() => import('../../common/ConnManagerDialog.vue'))
const ScriptManagerDialog = defineAsyncComponent(() => import('./ScriptManagerDialog.vue'))
const SettingsView = defineAsyncComponent(() => import('../settings/SettingsView.vue'))
import {
  checkUpdate as checkUpdateApi, applyUpdate as applyUpdateApi, updateProgress as updateProgressApi,
  cancelUpdate as cancelUpdateApi, installUpdate as installUpdateApi,
  dismissUpdate as dismissUpdateApi
  } from '../../api'

// ===== 检查更新：与 GitHub 最新 Release 比对；有新版可在线下载安装 =====
// 说明正文按 Markdown 渲染（Release body 里带下载表格），不再显示原始文本
const updateChecking = ref(false)
const updateInfo = ref(null)   // { latest, current, notesHtml, releaseUrl }
const updateVisible = ref(false)
// 下载进度（后台任务在跑，前端只轮询展示）
const fmtBytes = (n) => {
  const v = Number(n) || 0
  if (v < 1024) return `${v} B`
  if (v < 1024 * 1024) return `${(v / 1024).toFixed(0)} KB`
  return `${(v / 1024 / 1024).toFixed(1)} MB`
}
const dlVisible = ref(false)
// 初值必须是 idle：以前写成 'running'，于是**还没开始下载**时顶栏图标的提示就已经是
// 「查看下载进度」，点开却是个空进度 —— 用户一眼就看出不对。
const dlStatus = ref('idle') // idle | running | done | failed
const dlReceived = ref(0)
const dlTotal = ref(0)
const dlSpeed = ref(0)
const dlError = ref('')
const dlUrl = ref('')
// 走了镜像又没官方 sha256 时可自证性为 0，界面必须说清（这条是风险提示，不随"完成态精简"去掉）
const dlUnverified = ref(false)
// 后台跑完（成功/失败）只提示一次：轮询会反复读到同一个终态
const announced = ref(false)
// 进度条下方那一行：已下载 / 速度 / 剩余时间（源由后端自动挑，界面不提供选择）
// "准备中"：后端在**开始下载之前**要测速、按当下网络挑最快的镜像源，这一段可能持续十几秒。
// 这时既没有总大小、也没有任何字节，如实报"已下载 0 B / 0 B，速度 0 B/s"就是一句废话 +
// 一根不动的空条（用户反馈"不要都是 0 停在这很久"）——改成说清此刻在做什么。
const dlPreparing = computed(() => dlStatus.value === 'running' && Number(dlTotal.value) === 0 && Number(dlReceived.value) === 0)

// 进度条下方那一行：准备中说"正在检测下载源…"；真开始后报 已下载 / 速度 / 剩余时间
const dlRunningText = computed(() => {
  if (dlPreparing.value) return t('update.dlPreparing')
  const base = t('update.dlProgress', {
    done: fmtBytes(dlReceived.value), total: fmtBytes(dlTotal.value), speed: fmtBytes(dlSpeed.value)
  })
  return dlEtaText.value ? base + ' · ' + t('update.dlEta', { time: dlEtaText.value }) : base
})

// 剩余时间：有总大小与速度才算得出来，否则留空（不要瞎猜）
const dlEtaText = computed(() => {
  const rest = (Number(dlTotal.value) || 0) - (Number(dlReceived.value) || 0)
  const sp = Number(dlSpeed.value) || 0
  if (rest <= 0 || sp <= 0) return ''
  const s = Math.round(rest / sp)
  return Math.floor(s / 60) + ':' + String(s % 60).padStart(2, '0')
})


// 弹窗只放「更新摘要」：Release 全文动辄几千字，整篇塞进弹窗会把弹窗撑满屏、
// 还要滚动才看得到按钮。这里截取开头一小段 + 给「查看完整更新说明」链接。
const UPDATE_NOTES_LIMIT = 320
// Release 正文是给 GitHub 页面看的，除了更新要点还捎带两样在应用里没用的东西：
//   ① `## 更新说明` 这个小标题 —— 弹窗上方那句"发现新版本…，更新内容："已经说了，重复；
//   ② `## 安装包` 那张表（哪个文件适合谁、多大）—— 又长又占地方，还会把弹窗撑到要滚动。
// 先摘掉再截断，否则那 320 字额度会被表格吃掉，要点还没显示完就被截了。
const stripReleaseExtras = (s) => String(s || '')
  .replace(/^##\s*更新说明\s*$/m, '')
  .split(/^##\s*(安装包|Assets|Downloads|Packages)\s*$/m)[0]
const showUpdateDialog = (r, isAuto) => {
  // 先 trim 再比长度：否则结尾的换行/空白会让下面判成"被截断了"，
  // 于是明明一条要点都没漏，却白挂一个「查看完整更新说明」链接
  const raw = stripReleaseExtras(r.notes).trim()
  let cut = raw.slice(0, UPDATE_NOTES_LIMIT)
  // 切在段落边界（空行），避免半句话 / 半截表格
  const br = cut.lastIndexOf('\n\n')
  if (br > 120) cut = cut.slice(0, br)
  const notes = cut.trim()
  updateInfo.value = {
    latest: r.latest,
    current: r.current,
    notesHtml: renderMarkdown(notes),
    truncated: raw.length > notes.length,
    // 只有「自动弹出」才给「不再提示此版本」；手动点图标检查的用户本来就是主动想看
    isAuto: !!isAuto,
    releaseUrl: r.releaseUrl || `https://github.com/rick-works/dbmind/releases/tag/v${r.latest}`
  }

  updateVisible.value = true
}

// 关闭弹窗：neverAgain = true 时记住「不再提示此版本」
const closeUpdateDialog = (neverAgain) => {
  if (neverAgain && updateInfo.value) {
    try { localStorage.setItem(UPDATE_SKIP_LS, updateInfo.value.latest) } catch { }
  }
  updateVisible.value = false
}

// 点「在线更新」：先给一句**一句话的交待**再开始下载。
// 为什么要这一步：更新会让应用自己关掉（不打招呼就消失，用户第一反应是"崩了"）。
// 文案刻意只写事实、不加解释（"应用会自动关闭，装好后自动打开成新版。"）—— 提示太长就没人看。
// 确认后**不再弹"选择保存位置"**（装个更新还要挑文件夹太啰嗦）：安装包固定落系统的「下载」目录
// （由后端 resolve_dir 决定），想找它点弹窗里的「打开所在文件夹」。
const doApplyUpdate = async () => {
  // 点「在线更新」直接开始下载 —— **不再先弹确认**。
  // 确认挪到了下载完成之后：那时用户才知道要等多久、也才真的要决定"现在装还是稍后装"。
  updateVisible.value = false
  await startDownload('')
}

// 失败后原地重试：仍是同一个目录（系统的「下载」），后端会接着已下载的 .part 续传
const retryDownload = () => { startDownload('') }

// 「换个更快的源」：**先取消、再重新开始**。
// 只调 apply 不行 —— 后端在"任务进行中"会直接返回不干活（"下载任务已在进行中"），
// 按钮会看着像没生效。取消会保留已下载的 .part；重新开始时后端**重新测速排源**，
// 于是从断点接着下、走的是当下最快的那个源。
const switchSource = async () => {
  try { await cancelUpdateApi() } catch { /* 取消失败也让下面再试一次 */ }
  await new Promise((r) => setTimeout(r, 900))   // 给下载循环一点时间看到取消标志
  await startDownload('')
}

// ===== 下载完成后的那一步：问一次，再装 =====
// 下载可以在后台慢慢跑，装则要**关掉应用** —— 所以"确认"放在这里，而不是点更新的时候。
// 下载完成后**唯一**的那层确认。
// 以前这里之后还叠了一层 askInstall（"确定现在装吗"）—— 同一个决定问两遍，用户按两次回车
// 就"没打招呼地重启了"（用户真机反馈）。现在：一次问清，点「现在更新」就直接装。
// autofocus:false + closeOnClickModal:false：回车不会顺手确认、点到外面也不会当确认。
const announceReady = async () => {
  const v = (updateInfo.value && updateInfo.value.latest) || ''
  try {
    await ElMessageBox.confirm(t('update.installAskBody', { v }), t('update.dlReadyTitle'), {
      confirmButtonText: t('update.dlNow'),
      cancelButtonText: t('update.dlLater'),
      type: 'info',
      autofocus: false,
      closeOnClickModal: false,
      customClass: 'upd-box'
    })
  } catch {
    return // 「稍后」：包留在本地，随时能再点「现在更新」
  }
  doInstall()
}

/** 撤掉「待生效版本」标记。安装器根本没被拉起来时（接口失败 / 抛错）必须清掉，
    否则下次启动 maybeAnnounceUpgraded 会误报「上次更新好像没装上」—— 那次压根没装。 */
const clearPendingUpdate = () => {
  try { localStorage.removeItem(PENDING_LS) } catch { /* 隐私模式等：只影响这次提示 */ }
}

const doInstall = async () => {
  // 记下这次要装的版本：装完重启后如果版本没变，就在启动时提醒一句（见 maybeAnnounceUpgraded）
  try { localStorage.setItem(PENDING_LS, String((updateInfo.value && updateInfo.value.latest) || '')) } catch { /* 忽略 */ }
  try {
    const r = await installUpdateApi()
    if (!r || r.success === false) {
      // 自动拉起被系统挡住时，后端给的这句话里带着安装包路径（双击即可安装）
      // 安装器没被拉起：撤掉标记，免得下次启动误报「上次更新没装上」
      clearPendingUpdate()
      ElMessage.error((r && r.message) || t('update.applyFail'))
      return
    }
    // 安装器已拉起：本进程一秒多后就会被关掉，界面收到这儿就够了
    dlVisible.value = false
  } catch (e) {
    clearPendingUpdate()
    ElMessage.error((e && e.message) || t('update.applyFail'))
  }
}

// 后台下载失败：同样主动弹一次，而不是等用户自己点回进度窗才看见
const announceDownloadFail = async () => {
  try {
    await ElMessageBox.confirm(dlError.value || t('update.applyFail'), t('update.dlFailTitle'), {
      confirmButtonText: t('update.dlRetry'),
      cancelButtonText: t('update.dlClose'),
      type: 'error',
      customClass: 'upd-box'
    })
  } catch {
    return // 关闭：什么都不做
  }
  retryDownload()
}


// 真正开始下载（目录已定）
const startDownload = async (dir) => {
  dlVisible.value = true
  dlStatus.value = 'running'
  dlReceived.value = 0
  dlTotal.value = 0
  dlSpeed.value = 0
  dlError.value = ''
  dlUrl.value = ''
  dlUnverified.value = false
  announced.value = false
  startProgressPolling()
  try {
    const res = await applyUpdateApi(dir)
    if (!res || res.success === false) {
      dlStatus.value = 'failed'
      dlError.value = (res && res.message) || t('update.applyFail')
    }
  } catch (e) {
    dlStatus.value = 'failed'
    dlError.value = (e && e.message) || t('update.applyFail')
  }
}

// 轮询下载进度：弹窗打开时500ms（进度条要顺），关掉后3s —— 只为让顶栏图标
// 保持「有任务在跑」的状态，随时能再调出来
let dlTimer = null
const startProgressPolling = (fast = true) => {
  stopProgressPolling()
  const tick = async () => {
    try {
      const p = await updateProgressApi()
      dlReceived.value = p.received || 0
      dlTotal.value = p.total || 0
      dlSpeed.value = p.speed || 0
      dlUrl.value = p.url || ''
      dlUnverified.value = !!p.unverified
      if (p.status === 'done' || p.status === 'failed') {
        // 弹窗开着 → 界面自己会显示结果；弹窗关着（用户在后台更新）→ **主动**把窗口弹出来，
        // 成功问一句"现在更新吗"，失败告诉他可以重试。只弹一次（轮询会反复读到同一个终态）。
        const wasOpen = dlVisible.value
        dlStatus.value = p.status
        if (p.status === 'failed') dlError.value = p.error || t('update.applyFail')
        stopProgressPolling()
        if (!wasOpen && !announced.value) {
          announced.value = true
          if (p.status === 'done') announceReady()
          else announceDownloadFail()
        }
      } else {
        dlStatus.value = p.status || 'running'
      }
    } catch {
      // 单次轮询失败不打断（网络抖动），下一拍继续
    }
  }
  dlTimer = setInterval(tick, fast ? 500 : 3000)
}
const stopProgressPolling = () => {
  if (dlTimer) { clearInterval(dlTimer); dlTimer = null }
}
const closeDownloadDialog = () => {
  // 只是隐藏进度窗，不取消后台下载：继续低频轮询，顶栏图标保持可点（随时调出来）
  dlVisible.value = false
  if (dlStatus.value === 'running') {
    startProgressPolling(false)
    ElMessage.info(t('update.dlBackgroundHint'))
    return
  }
  // 终态分两种：失败 → 清掉后端那份状态（留着下次点图标会被它拦住，又变回「只能重启软件」）；
  // 成功 → **不清**：包还躺在本机的「下载」目录里，点了「稍后」多半待会儿就回来装，
  //        那时顶栏图标一点就该回到这一屏（完成态 + 「现在更新」），而不是又弹版本说明
  if (dlStatus.value === 'failed') { try { dismissUpdateApi() } catch { /* 忽略 */ } }
}


const gotoDownload = () => {
  const url = updateInfo.value && updateInfo.value.releaseUrl
  updateVisible.value = false
  // 桌面壳里 window.open 什么都不做（用户反馈「点完没反应」）—— 交给系统浏览器
  if (url) openExternal(url)
}

// ===== 更新成功提示 =====
// 「后台更新」装完会把应用关掉再重开，所以"更新成功"只能在**下次启动**时说 ——
// 在下载完成那一刻抢着弹，用户还没看清窗口就退出去装包了。
// 判据：把当前版本记在本地，启动后发现比上次**更高**就弹一次（首次运行、版本回退都不弹）。
const VERSION_LS = 'dbmind_last_version'
// 点「现在更新」前把目标版本记下来：下次启动如果当前版本还低于它，说明那次安装没生效
const PENDING_LS = 'dbmind_pending_update'
const cmpVersion = (a, b) => {
  const pa = String(a).split('.').map((n) => parseInt(n, 10) || 0)
  const pb = String(b).split('.').map((n) => parseInt(n, 10) || 0)
  for (let i = 0; i < Math.max(pa.length, pb.length); i++) {
    const d = (pa[i] || 0) - (pb[i] || 0)
    if (d !== 0) return d
  }
  return 0
}
const maybeAnnounceUpgraded = (cur) => {
  if (!cur) return
  let prev = ''
  try { prev = localStorage.getItem(VERSION_LS) || '' } catch { /* 隐私模式等：只影响这次提示 */ }
  try { localStorage.setItem(VERSION_LS, String(cur)) } catch { }
  // 「上次点了更新、但没装上」的兜底：doInstall 前记了目标版本，启动时若当前版本仍低于它，
  // 说明那次安装没生效（被系统拦下 / 装到了另一份）。一直静默的话，用户只会觉得"更新了还是旧版"。
  try {
    const pending = localStorage.getItem(PENDING_LS) || ''
    if (pending) {
      localStorage.removeItem(PENDING_LS)
      if (cmpVersion(pending, cur) > 0) {
        ElMessageBox.alert(
          t('update.installMissedBody', { want: pending, now: cur }),
          t('update.installMissedTitle'),
          { confirmButtonText: t('update.doneOk'), type: 'warning', customClass: 'upd-box' }
        )
      }
    }
  } catch { /* 隐私模式等：只影响这次提示 */ }
  if (!prev || cmpVersion(cur, prev) <= 0) return
  ElMessageBox.alert(t('update.doneBody', { v: cur }), t('update.doneTitle'), {
    confirmButtonText: t('update.doneOk'),
    type: 'success',
    customClass: 'upd-box'
  })
}

// 「包已经下好了」那一屏：进度 100% + 「现在更新」。
// 两条入口都用它 —— 顶栏图标点开（checkUpdate）与启动时的自动检查（autoCheckUpdate），
// 免得同一件事在两处各写一遍、将来改一处漏一处。
const showReadyDialog = (p) => {
  dlVisible.value = true
  dlStatus.value = 'done'
  dlReceived.value = (p && p.received) || 0
  dlTotal.value = (p && p.total) || 0
  dlSpeed.value = 0
  dlUrl.value = (p && p.url) || ''
  dlUnverified.value = !!(p && p.unverified)
  dlError.value = ''
}

// 刷新：location.reload()（右上角第一个图标）—— 界面有"该刷新没刷新"的漏网之鱼时的兜底
const reloadApp = () => location.reload()

const checkUpdate = async () => {
  if (updateChecking.value) return
  updateChecking.value = true
  try {
    // 先看后端有没有**上一轮留下的下载任务**（它活在进程里，关掉进度窗也不会没）
    let p = null
    try { p = await updateProgressApi() } catch { /* 进度接口不可用就走正常检查 */ }

    // 1) 正在下：直接把进度窗调出来（这就是「上次关掉了，从哪再找到」）
    if (p && p.status === 'running') {
      dlVisible.value = true
      dlStatus.value = 'running'
      dlReceived.value = p.received || 0
      dlTotal.value = p.total || 0
      dlSpeed.value = p.speed || 0
      dlUrl.value = p.url || ''
      dlUnverified.value = !!p.unverified
      startProgressPolling()
      return
    }

    const r = await checkUpdateApi()
    if (!r || r.success === false) { ElMessage.error((r && r.message) || t('update.checkFail')); return }
    maybeAnnounceUpgraded(r.current)   // 这次启动是不是刚更新完

    // 后台在"本机已有这个版本的完整安装包"时会把状态补成 done（见 check 的实现）——
    // 补读一次进度，好让下面那段把它认出来（应用重启过之后，内存里那份状态就没了，
    // 只剩磁盘上这个包；不认它就会重下一遍，几十兆）
    if (r.downloaded && !(p && p.status === 'done')) {
      try { p = await updateProgressApi() } catch { /* 读不到就按普通流程走 */ }
    }

    // 2) **包已经下好了**：用户再点这个图标，要的就是"把它装上"。
    //    以前这里一律清掉任务重走检查，于是又弹回版本说明、还得再点一次「在线更新」
    //    （用户反馈）。现在直接把完成态那一屏给他：进度 100% + 「现在更新」。
    //    但**过期包**不能这么办：下完之后又发了新版，latest 已经不是它，装下去等于退版本 ——
    //    这种情况仍按老路清掉、走正常检查（重新下新版）。p.version 缺失时也不冒这个险。
    const pIsLatest = !!((p && p.version) && String(p.version).trim() === String(r.latest).trim())
    if (p && p.status === 'done' && r.hasNew && pIsLatest) {
      showReadyDialog(p)
      return
    }
    // 3) 用不上的终态（失败的、已过期的包）：清掉 —— 留着的话下次点图标又被它拦住，
    //    又变回「只能重启软件」（真机踩过）
    if (p && (p.status === 'done' || p.status === 'failed')) {
      try { await dismissUpdateApi() } catch { /* 清不掉也不挡检查 */ }
    }

    if (!r.hasNew) { ElMessage.success(t('update.upToDate', { v: r.current })); return }
    showUpdateDialog(r, false)   // 手动检查：不显示「不再提示此版本」
  } catch {
    ElMessage.error(t('update.checkFail'))
  } finally {
    updateChecking.value = false
  }
}

// ===== 启动自动检测新版本：延迟后静默检查；有新版才弹窗 =====
// 三态按钮：立即更新 / 暂不更新 / 不再提示此版本（右上角 ×）
const UPDATE_SKIP_LS = 'dbmind_update_skip'
// 「包已下好」那一屏每次启动只提示一次：用户点了「稍后」，就别每次开机都弹
const READY_LS = 'dbmind_update_ready'
// 服务可能比页面晚就绪（首次启动要初始化数据库/驱动），失败后重试一次
onMounted(() => {
  setTimeout(autoCheckUpdate, 3000)
  // 启动时也看一眼有没有正在跑的下载任务：有就让顶栏图标进入「查看进度」状态
  setTimeout(async () => {
    try {
      const p = await updateProgressApi()
      if (p && p.status === 'running') {
        dlStatus.value = 'running'
        dlReceived.value = p.received || 0
        dlTotal.value = p.total || 0
        startProgressPolling(false)
      }
    } catch { }
  }, 1500)
})
const autoCheckUpdate = async () => {
  try {
    const r = await checkUpdateApi()
    if (!r || r.success === false) throw new Error('check failed')
    maybeAnnounceUpgraded(r.current)   // 这次启动是不是刚更新完（装完重开就会命中）
    if (!r.hasNew) return
    // 用户对同一版本点过「不再提示」就静默
    let skipped = ''
    try { skipped = localStorage.getItem(UPDATE_SKIP_LS) || '' } catch { }
    if (skipped === r.latest) return
    // 包**已经下好**了：这时该问的是"现在就装吗"，而不是再摆一遍版本说明 ——
    // 说明里那个「在线更新」按钮点下去也只是回到这个已经下好的包（用户反馈：明明下好了还弹说明）
    if (r.downloaded) {
      let told = ''
      try { told = localStorage.getItem(READY_LS) || '' } catch { }
      if (told === r.latest) return
      try { localStorage.setItem(READY_LS, r.latest) } catch { }
      try { showReadyDialog(await updateProgressApi()) } catch { showReadyDialog(null) }
      return
    }
    showUpdateDialog(r, true)    // 自动弹出：给「不再提示此版本」
  } catch {
    // 首次启动时后端可能还没就绪 —— 8 秒后再试一次，仍失败才静默
    setTimeout(autoCheckUpdate, 8000)
  }
}
const AiGovernanceDialog = defineAsyncComponent(() => import('../ai/AiGovernanceDialog.vue'))
const MonitorPanel = defineAsyncComponent(() => import('./MonitorStudio.vue'))  // 监控工作台（tab 全屏版）
const KnowledgeStudio = defineAsyncComponent(() => import('../knowledge/KnowledgeStudio.vue'))
const CommandPalette = defineAsyncComponent(() => import('../ai/CommandPalette.vue'))
const ObjectListView = defineAsyncComponent(() => import('./ObjectListView.vue'))  // 对象清单（双击类别节点）
const PluginCenter = defineAsyncComponent(() => import('../settings/PluginCenter.vue'))  // 插件中心（顶栏「更多」→ 弹窗）

const route = useRoute()
const router = useRouter()
const conn = ref(null)
const allConnections = ref([])
// 按 tab 归属的连接 ID 解析连接对象；找不到时回退到当前选中连接。
// 用于跨数据源打开表结构/数据 tab：右键所属连接可能不是当前 conn，直接拿 conn 会导致串台或 null 报错
/** 页签对应连接是否生产环境（PROD）——页签上挂红 P 标防误连 */
// ===== 写操作的前置闸门：只读连接 / 生产保护 =====
// 「点了导入 → 选完文件 → 传完才被告知被拦」是最气人的顺序（用户反馈「不要导入了之后再判定拦截」）。
// 判定提到**点击那一刻**：连接是只读、或 PROD 且开着生产保护 → 直接右上角通知 + 拦下，弹窗都不开。
// 清空 / 截断 / 删除表 / 删除对象 / 删除集合 / 重命名 / 导入 / 数据生成 都走这道闸。
//
// 它只是**体验层**的第一道闸：真正的判定仍在后端（设置可能刚被别处改过、脚本也可能绕过界面），
// 所以后端拦截那条路必须保留（导入弹窗、结构页保存、编辑器执行仍会各兜一层）。
const safetyProtectProd = ref(true) // 默认 true：与后端种子（storage.rs 的 seed_settings）一致
const loadSafetyFlags = async () => {
  try {
    const s = await getSettings()
    const v = s && s['safety.protectProduction']
    // 与设置页同一套解析：只有明确的 'false'/'0' 才算关（缺省 = 开）
    safetyProtectProd.value = !(v === 'false' || v === '0')
  } catch { /* 取不到就维持默认（开）：宁可多提醒一次，也不放过对生产库的写操作 */ }
}


/**
 * 写操作入口的统一前置闸门。true = 放行；false = 已拦下（并弹了带「去设置」的右上角通知）。
 * `act` 传这次动作的名字（如「导入数据」），让提示说清"是什么被拦了"。
 */
const guardWrite = (connId, act) => {
  const c = connFor(connId) || {}
  const name = c.name || c.label || ''
  // ⚠ 顺序：**先判生产保护**再判只读。
  // 一个连接可能既标了生产、又开了只读；只提示只读的话，用户照着通知去关掉「只读」，
  // 下一次还是被拦（因为生产保护还在），等于给了一条走不通的路。
  // 生产保护是全局那道更狠的闸（要动设置或改环境），先让它出场。
  // 生产判定用共用的 `isProdConn`（角标 env / 分组 group / 旧分组键 environment）——
  // 从前这里只看角标，于是"分组标了生产、角标没标"的数据源在这儿毫无提示，
  // 一路操作完才被后端拦下。
  if (safetyProtectProd.value && isProdConn(c)) {
    showSafetyNotice(t('mv.blockProdDetail', { name, act }))
    return false
  }
  if (c.readOnly) {
    showSafetyNotice(t('mv.blockReadOnlyDetail', { name, act }), {
      kind: 'readonly',
      title: t('tdet.blockTitleReadOnly'),
      // 按钮直达**这个数据源**的编辑弹窗（并停在「只读」那一项）——
      // 只读是连接级的开关，去「设置 → 安全与会话」是找不到的（用户反馈：要让提示能直接去改）
      onAction: () => treeCtxEditConn(connId, 'readOnly')
    })
    return false
  }
  return true
}
const isProdTab = (tab) => String((connFor(tab.connId) || {}).env || '').toUpperCase() === 'PROD'
const connFor = (connId) => {
  if (connId == null) return conn.value
  const sid = String(connId)
  const c = allConnections.value.find(x => String(x.id) === sid)
  return c || conn.value
}
/**
 * 右键菜单 / 对象动作要用的连接 ID：**永远优先取节点自己的 connId**。
 *
 * 菜单可以作用于非当前连接的对象（右击另一个数据源里的表），而全局 `conn.value`
 * 此时要么是别台服务器（取 DDL / 清空表会打到错误的目标上），要么还是 null
 * （启动后直接右键 = `conn.value.id` 抛 TypeError，界面只弹一句
 * 「Cannot read properties of null (reading 'id')」）。
 */
const ctxConnId = (d) => String(d?.connId || currentConnId.value || '')
const connDialogVisible = ref(false)
const editingConn = ref(null)
const testing = ref(false)
const dbs = ref([])
// 新建数据源：先弹选择器
const dsPickerVisible = ref(false)
const dsPickerEnv = ref('')
// 当前选中的连接 ID（与 conn.value.id 保持一致，独立出来便于树构建）
const currentConnId = ref(null)
const currentDb = ref('')
/**
 * 同时打开的库 / 模式（可以有多个）。
 *
 * 原先「打开」只由 `currentDb` 这一个值表达 —— 打开 B 就等于把 A 关掉：A 的图标变暗、
 * 名字不再高亮，树上一眼看去就像被关上了（其实它下面还展开着）。
 * 用户要的是「库 / 模式可以并开」：开一个不影响之前开的那些，只有明确关闭才关。
 *
 * 与 `currentDb` 的分工：`currentDb` 仍然只表示「最近一次点开的那一个」
 * （SQL 上下文、表名补全、行数回填认的仍是它），这里只负责树上的「已打开」状态。
 */
const openedDbs = ref(new Set())
const treeData = ref([])
const treeRef = ref(null)
const treeLoading = ref(false)
const filterText = ref('')
const defaultExpanded = ref([])
const connErrorSet = ref(new Set()) // 记录已报过错的连接，避免重复弹窗
const connLoadingSet = ref(new Set()) // 记录正在连接中的连接，防止重复点击与错误状态
const tabs = ref([])
const activeTab = ref('')
// 打开或激活 tab：不存在则追加，已存在则仅激活（id 里带连接，跨数据源同名对象互不干扰；
// 跨库同名表的结构/数据页有特殊更新逻辑，保留在 openTable/openDetail 内）
const openTab = (tab) => {
  // 页签自带连接：没显式给就跟上「打开时的当前连接」，
  // 这样之后切到别的连接，这个页签依旧指向自己的数据源
  if (tab.connId == null && currentConnId.value) tab.connId = String(currentConnId.value)
  // 页签同时记下连接名：连接被删除后重新导入会换 id，靠名字还能把页签接回去
  if (tab.connId != null && !tab.connName) {
    tab.connName = (allConnections.value.find(x => String(x.id) === String(tab.connId)) || {}).name || ''
  }
  if (!tabs.value.find(t => t.id === tab.id)) tabs.value.push(tab)
  activeTab.value = tab.id
  // 常驻页签（AI 助手 / 知识库）：记住「处于打开状态」与位置
  if (isGlobalTab(tab)) {
    globalTabState.value = {
      ...globalTabState.value,
      [tab.id]: { open: true, index: tabs.value.findIndex(t => t.id === tab.id) }
    }
  }
}

// ===== 知识库工作台（顶部导航入口）=====
// 团队资料是全局资源、与「当前连接」无关：点入口打开页签，已经开着就直接切过去，
// 不重复开第二个（两个知识库页签会各自维护状态，容易让人分不清在改哪个）。
const KNOWLEDGE_TAB_ID = 'knowledge:studio'
const knowledgeOpen = computed(() => {
  const t = tabs.value.find(x => x.id === activeTab.value)
  return !!t && t.type === 'knowledge'
})
/** 待聚焦的知识库：从别处跳过来时带到工作台，让它选中对应那个库（用掉后清空） */
const pendingKbFocus = ref('')
const openKnowledge = (kbId) => {
  if (kbId) pendingKbFocus.value = String(kbId)
  if (tabs.value.some(t => t.id === KNOWLEDGE_TAB_ID)) {
    activeTab.value = KNOWLEDGE_TAB_ID
    return
  }
  openTab({ id: KNOWLEDGE_TAB_ID, type: 'knowledge', label: t('mv.knowledge') })
}
// ===== 插件中心（顶栏「更多」菜单里的入口 → 弹窗）=====
// 只装/卸/启停/升级插件，技能本身在 AI 对话里生效；装完就关，不占工作区。
const pluginsOpen = ref(false)
const openPlugins = () => { pluginsOpen.value = true }
// ===== 桌面壳：系统标题栏已由壳关闭，顶部这条顶栏同时充当标题栏 =====
// 桥的具体形态在 utils/desktopShell.js：它同时认 Tauri（现在的壳）与上游 Electron（历史壳）。
// 浏览器里两者都不存在 → available=false：不渲染窗口按钮，也不做任何拖动处理。
const winApi = desktopShell
const isDesktop = winApi.available
/** macOS 保留系统红绿灯按钮，不再自绘一组，避免出现两套窗口按钮 */
const isMacShell = isDesktop && winApi.platform === 'darwin'
const winMaximized = ref(false)
let offWinMax = null
/**
 * macOS 是否处于全屏。全屏时系统会把那三个红绿灯连同标题栏条带一起收走，而顶栏里
 * 给它们让位的 84px 左内缩还留着 —— 于是左上角空一块（用户反馈"全屏之后左上角很空"）。
 * 所以这里跟着窗口状态走，全屏时给顶栏加 .is-mac-fs 把那段留白撤掉。
 */
const macFullscreen = ref(false)
let offMacFs = null
const winMinimize = () => winApi && winApi.minimize()
const winToggleMax = () => winApi && winApi.toggleMaximize()
/**
 * 关闭窗口（右上角 ×）：有未保存的脚本页签时先问一遍。
 *
 * 口径与「关闭页签」（closeTab）**完全一致** —— 保存 / 不保存 / 取消 三态、同一套按钮文案，
 * 只是这里把**所有**未保存的页签一次性列出来问，而不是逐个弹（关窗口时弹 N 次没人受得了）。
 *
 * 局限（已知，写在注释里免得以后误以为万能）：只覆盖**脚本页签**（它们通过 dirty-change
 * 上报了 tab.dirty）；表格页里的数据改动（TableDataView 的"有未保存的修改"）目前没上报，
 * 检测不到。另外 Alt+F4 / 任务栏关闭会绕过这里（那是系统级的关闭请求）。
 */
const winClose = async () => {
  if (!winApi || !winApi.available) return
  // 后台任务检查（先于未保存脚本）：有同步任务在后台跑，直接关窗它们**不会中断**
  //（任务在后端进程里），但用户多半以为关窗=停止 —— 说清楚再走。
  // 最多等 1.2 秒：这只是"尽量提醒"，后端卡一下不能把关窗也一起卡住（实测点 × 要等好几秒）
  await Promise.race([refreshBgStatus(), new Promise((r) => setTimeout(r, 1200))])
  // **只算明确在跑的**（map 里的 running/stopping，或记录留底的 running）——
  // 不能把「还没查到状态」兜成 running：执行记录最多留 50 条，冷启动后端还没应答时
  // 50 条历史会全部被当成"正在运行"，弹「50 个后台任务」吓人（真机踩过）。
  const runningBg = bgTasks.filter(t => ['running', 'stopping'].includes(bgStatusMap.value[t.id] || t.status))
  if (runningBg.length) {
    // 50 条任务名糊成一段话根本读不了（用户反馈）：改成可滚动的清单，
    // 一行一条（类型徽标 + 标题），超高的部分滚动。MessageBox 挂在 body 上，样式走全局块。
    const rows = runningBg.map(bt => h('div', { key: bt.id, class: 'bg-close-row', title: bt.title }, [
      h('span', { class: 'bg-close-dot' }),
      h('span', { class: 'bg-close-kind' }, bgKindLabel(bt.kind)),
      h('span', { class: 'bg-close-title' }, bt.title),
    ]))
    try {
      await ElMessageBox.confirm(
        h('div', null, [
          h('p', { class: 'bg-close-head' }, t('sync.bgCloseAsk', { n: runningBg.length })),
          h('div', { class: 'bg-close-list' }, rows),
        ]),
        t('sync.bgCenter'), {
          type: 'warning',
          confirmButtonText: t('sync.bgCloseOk'),
          cancelButtonText: t('common.cancel'),
          closeOnClickModal: false
        })
    } catch {
      return // 取消关闭 → 窗口留着，任务继续
    }
  }
  const dirtyTabs = tabs.value.filter(t => t.type === 'sql' && t.dirty)
  if (dirtyTabs.length) {
    const names = dirtyTabs.map(tb => t('common.quoted', { name: tabLabel(tb) })).join(t('common.listSep'))
    const head = dirtyTabs.length === 1
      ? t('mv.oneDirty', { names })
      : t('mv.manyDirty', { n: dirtyTabs.length, names })
    let action = 'cancel'
    try {
      await ElMessageBox.confirm(t('mv.closeAsk', { head }), t('mv.unsavedTitle'), {
        type: 'warning',
        confirmButtonText: t('mv.saveAndClose'),
        cancelButtonText: t('mv.dontSave'),
        distinguishCancelAndClose: true,
        showClose: true,
        closeOnClickModal: false
      })
      action = 'save'
    } catch (e) {
      // cancel = 点「不保存」→ 弃用改动；close = 点 X / ESC → 取消关闭
      action = e === 'cancel' ? 'discard' : 'cancel'
    }
    if (action === 'cancel') return
    if (action === 'save') {
      // 逐个走页签那套保存（saveForClose 内部管命名与覆盖）；任何一个没保存成就别关，
      // 并把该页签切到前台 —— 否则用户只会看到"窗口没关"，却不知道是哪个脚本卡住了
      for (const t of dirtyTabs) {
        let ok = true
        try { ok = sqlViewRefs[t.id] ? await sqlViewRefs[t.id].saveForClose() : true } catch { ok = false }
        if (ok === false) {
          activeTab.value = t.id
          return
        }
      }
    }
  }
  // 事务未提交的页签：关窗 = 自动回滚（组件卸载钩子会兜底发 rollback）—— 列出来说清楚再走
  const txTabs = tabs.value.filter(t => t.type === 'sql' && sqlViewRefs[t.id]?.txOpenDirty?.())
  if (txTabs.length) {
    const names = txTabs.map(tb => t('common.quoted', { name: tabLabel(tb) })).join(t('common.listSep'))
    try {
      await ElMessageBox.confirm(t('mv.txCloseAsk', { names }), t('sqlq.txCloseTitle'), {
        type: 'warning',
        confirmButtonText: t('sqlq.txCloseRollback'),
        cancelButtonText: t('common.cancel'),
        closeOnClickModal: false
      })
    } catch { return }
  }
  winApi.close()
}

/**
 * 关闭窗口前，壳会把这次关闭拦下来问一句：退出应用，还是最小化到托盘。
 *
 * 壳（`crates/dbmind-desktop/src/main.rs`）拦的是 `WindowEvent::CloseRequested` ——
 * 右上角 ×、Alt+F4、任务栏右键关闭、macOS 红点**都走那里**，所以这里一处就能覆盖全部关闭途径
 * （只在页面上拦自绘的那个 ×，其余途径会绕过询问直接退）。
 *
 * 对话框用应用自己的，而不是系统弹窗：与界面同一套观感，也才能跟着语言走。
 *   「最小化到托盘」（也是回车默认）→ 藏进托盘，托盘图标左键或菜单可随时叫回来
 *   「关闭」                        → 真的退出（照旧会走 RunEvent::Exit 清场）
 *   × / ESC                         → 取消，窗口保持原样
 * 回车默认落在"最小化到托盘"这一侧：它是**可逆**的那个选择，误按不会丢工作现场。
 */
const askBeforeClose = async () => {
  try {
    await ElMessageBox.confirm(t('ds.closeAskMsg'), t('ds.closeAskTitle'), {
      confirmButtonText: t('ds.closeTray'),
      cancelButtonText: t('ds.closeApp'),
      distinguishCancelAndClose: true, // 区分「取消按钮」与「右上角 ×」：前者=关闭，后者=什么都不做
      type: 'warning',
      closeOnClickModal: false
    })
    await winApi.respondClose('tray')            // 点了「最小化到托盘」
  } catch (action) {
    if (action === 'cancel') await winApi.respondClose('close')   // 点了「关闭」
    else await winApi.respondClose('cancel')                      // × / ESC：保持原样
  }
}
// 订阅关闭请求。放在 setup 里即可：MainView 是根视图（不会卸载），一次订阅覆盖整个生命周期。
// 注意这一步不能漏 —— 壳拦下关闭后只在页面回话时才真正关，没订上就等于窗口关不掉。
onMounted(() => { winApi.onCloseRequested(askBeforeClose) })

/** 双击顶栏空白处 = 最大化 / 还原（无边框窗口系统不再代劳；落在导航/按钮上时不动窗口） */
const onTopbarDblClick = (e) => {
  if (!isDesktop || isMacShell) return
  // 只排除**真正可点的那些**（导航项、窗口按钮）。
  // 曾经写成 `.top-nav, .win-acts` —— 自检显示顶栏中心点命中的正是 `.top-nav` 本身
  // （它比想象中宽得多），于是整条中间区域都被当成"可点项"跳过，双击与拖动双双失效。
  if (e.target instanceof Element && e.target.closest('.top-nav-item, .win-act')) return
  winToggleMax()
}

/**
 * 拖动顶栏的三段式：按下只记起点 → 移动超过阈值才真正开始拖 → 松手复位。
 *
 * 为什么不能"一按下就 startDragging"：那样系统会立刻接管鼠标，浏览器**再也合成不出
 * `dblclick`**，双击最大化就没了（实测如此）。原生标题栏也是"按下并移动"才算拖动，
 * 单击与双击因此都不受影响 —— 这里照同一个口径来。
 * 4px 阈值足够过滤手抖，又快到不会让人觉得"拖不动"。
 */
const topbarDrag = { x: 0, y: 0, armed: false, active: false }
const onTopbarMouseDown = (e) => {
  if (!isDesktop || isMacShell) return
  if (e.button !== 0) return          // 只认左键；右键留给上下文菜单
  if (e.target instanceof Element && e.target.closest('.top-nav-item, .win-act')) return
  topbarDrag.x = e.clientX
  topbarDrag.y = e.clientY
  topbarDrag.armed = true
  topbarDrag.active = false
}
const onTopbarMouseMove = (e) => {
  if (!topbarDrag.armed || topbarDrag.active) return
  if (Math.abs(e.clientX - topbarDrag.x) < 4 && Math.abs(e.clientY - topbarDrag.y) < 4) return
  topbarDrag.active = true
  winApi.startDragging()
}
const onTopbarMouseUp = () => { topbarDrag.armed = false }
/**
 * 按住顶栏空白处 = 拖动窗口。
 *
 * 为什么不用 Tauri 的 `data-tauri-drag-region` 单打独斗：那套靠壳注入的脚本判断
 * `e.target` 上有没有该属性 —— 我们的页面是**远程 URL**，注入脚本的行为不在自己手里。
 * 这里直接调壳的 `startDragging()`：与窗口按钮同一条通路（已验证可用），行不行一眼可知。
 *
 * ⚠️ 这个函数曾经"凭空消失"过一次（模板还在引用它，script 里却没有），
 * 表现就是**拖动完全没反应**、且不报任何可见错误。改动这一带时请顺手确认它还在。
 */
onMounted(() => {
  if (winApi && !isMacShell) offWinMax = winApi.onMaximizeChange((v) => { winMaximized.value = v })
  // macOS：顶栏给红绿灯留了 84px 左内缩，全屏时它们会被系统收走，那段留白跟着撤
  if (winApi && isMacShell) offMacFs = winApi.onFullscreenChange((v) => { macFullscreen.value = v })
  // 欢迎页的「最近查询」：首次进来就取一次（失败无所谓，那块会显示一句说明）
  loadHistory()
  // 纯分组从后端设置加载（并顺带完成 localStorage 旧数据的一次性迁移）
  loadPureFolders(); loadPinnedFolders().then(() => buildTree())
})
onBeforeUnmount(() => { if (offWinMax) offWinMax(); if (offMacFs) offMacFs() })

const aiOpen = ref(false)
/**
 * 交给**中央 AI 工作区页签**的「待填入问题」载荷（`{ seq, text }`）。
 * 对象树右键「发送到 AI」用它把上下文送进面板 —— 走页签而不是右侧窄面板：
 * 「分析这张表」是要一块大地方看结果的场景，右侧那条窄栏留给 Ctrl/⌘+K 的"边看数据边问"。
 * 用自增 seq 而非文本做触发条件：同一张表连点两次也要每次都响应。
 */
const pendingAi = ref(null)
/** AI 助手组件引用：供快捷键直接切到某个能力页签 */
const aiPanelRef = ref(null)

/**
 * 一键展开/收缩：曾经的顶栏按钮已删除（懒加载树「一键展开」要连一遍所有连接，代价不对）；
 * 真要恢复，从 git 历史里把 expandTreeOneLevel / collapseTreeAll 拉回来再放两个按钮即可。
 */
const treeWidth = ref(360)
const sidebarHidden = ref(false)

// ===== 顶栏菜单：显示哪些 + 顺序，在「设置 → 通用」里配置（utils/topMenu.js 共享状态）=====
const topMenuRun = (id) => {
  if (id === 'compare') openCompare()
  else if (id === 'sync') openSync()
  else if (id === 'governance') governanceOpen.value = true
  // 驱动管理：直接打开设置的驱动页签（openSettings 的第二个参数就是直达页签）
  else if (id === 'drivers') openSettings('driver')
  else if (id === 'monitor') openMonitor()
  else if (id === 'bgCenter') { bgCenterMode.value = 'history'; bgCenterOpen.value = true; refreshBgStatus() }
  else if (id === 'users') openUserManage()
  else if (id === 'scripts') scriptsOpen.value = true
  else if (id === 'plugins') openPlugins()
  else if (id === 'newScript') newQueryTab()
}
// ===== 脚本管理（跨连接/跨库，增/改在 SQL 编辑器里进行）=====
const scriptsOpen = ref(false)
// 打开某个脚本：复用树的 openScript（connId/db/scriptId 定位，内容注入 + scriptName 绑定覆盖保存）
const onScriptMgrOpen = (data) => {
  scriptsOpen.value = false
  openScript(data)
}
// 新建脚本：回 SQL 编辑器（未命名脚本保存时会自动建档）
const onScriptMgrCreate = () => {
  scriptsOpen.value = false
  newQueryTab()
}
const compareDialogOpen = ref(false)
const syncDialogOpen = ref(false)
// ===== 后台任务中心 =====
// 数据传输「后台运行」的任务在这里登记（见 backgroundTasks.js），点开顶栏图标看列表，
// 点某一项重新弹出进度窗（SyncDialog 的 resumeTaskId 负责跳回进度页接着轮询）。
const bgResumeId = ref('')
const bgCenterOpen = ref(false)
/** 任务中心视图：history = 全部执行记录（顶栏菜单项）；running = 正在执行（弹窗复用） */
const bgCenterMode = ref('history')
const bgTasksVisible = computed(() =>
  bgCenterMode.value === 'running' ? bgRunningList.value : bgTasks
)
// **执行记录分页**：任务多时表格一次全渲染又长又卡，按 10 条一页翻
const bgPage = ref(1)
const bgPageSize = 10
// 删除/清空记录后当前页可能超出范围 → 空表格假死，钳回有效页
watch(() => bgTasks.length, (n) => {
  const max = Math.max(1, Math.ceil(n / bgPageSize))
  if (bgPage.value > max) bgPage.value = max
})
const bgPageRows = computed(() => {
  const start = (bgPage.value - 1) * bgPageSize
  return bgTasks.slice(start, start + bgPageSize)
})
/** 耗时：**已结束用快照里的后端运行时长**（addedAt 是登记时刻，晚于任务真正开始，
 *  用它会虚高）；运行中 = 后端时长 + 距上次刷新的本地推进，**1 秒心跳**刷新显示
 *  （bgTick 只触发重渲染，不发请求）；已中断但没记下结束时间的旧记录显示 — */
const bgTick = ref(0)
// 具名保存：MainView 在某些页签场景下会整个卸载再挂回来（见 onBeforeUnmount 的注释），
// 不摘掉的话每重挂一次就多一个 1 秒心跳（累加时钟会越跑越快）。
// 没有运行中的任务时不推进：任务表里每个耗时格子都读 bgTick，空转等于每秒重渲染一遍整表。
const bgTickTimer = setInterval(() => {
  if (bgRunningCount.value) bgTick.value++
}, 1000)
const bgDurationText = (t) => {
  bgTick.value
  if (bgStatusOf(t.id) !== 'running' && !t.finishedAt) return '—'
  // 已结束：**后端墙钟差**（权威）；运行中：后端时长 + 距上次取数的本地推进
  const s = bgStatusOf(t.id) === 'running'
    ? Math.floor(((t.elapsedMs || 0) + (Date.now() - (t.fetchedAt || Date.now()))) / 1000)
    : (t.finishedAt && t.startedAt)
      ? Math.max(0, Math.floor((t.finishedAt - t.startedAt) / 1000))
      : t.snapshot?.elapsedMs > 0
        ? Math.floor(t.snapshot.elapsedMs / 1000)
        : Math.max(0, Math.floor((t.finishedAt - t.addedAt) / 1000))
  if (s < 0) return '0s'
  if (s < 60) return s + 's'
  const m = Math.floor(s / 60)
  if (m < 60) return m + 'm ' + (s % 60) + 's'
  return Math.floor(m / 60) + 'h ' + (m % 60) + 'm'
}
/**
 * 正在执行的任务（右侧时钟图标的悬浮下拉用，与弹窗模式无关）。
 * `stopping` 也算「占着位置」：用户点了停止但后端还在收尾，这时候从列表里消失
 * 反而会让人以为已经停了、可以重新跑一遍（真机反馈「点了停止任务还在」）。
 */
const bgRunningList = computed(() =>
  // 同 bgRunningCount：未知 ≠ running（新登记的任务在 addBgTask 里就标了 running，不受影响）
  bgTasks.filter(t => ['running', 'stopping'].includes(bgStatusMap.value[t.id] || t.status))
)
/** 数据对比的后台任务恢复标记（对比点「后台运行」后从任务中心点开走这里） */
const compareResumeId = ref('')
/**
 * 顶栏「数据对比」入口：对话框已开着（残留打开态）时**先关再下帧重开** ——
 * 否则赋值 true 没有变化，子组件的打开 watch 不触发，上一次的查看/隐藏态
 * 清不掉，表现就是「点了没反应」（间歇性，真机踩过）。
 */
/** 顶栏「数据对比」：开新对比（防重 = 已开着时先关重开，保证是全新向导） */
const openCompare = () => {
  // 用户口径：点「数据对比」就是开新对比 —— 即使有任务在跑也不切回（要回看进度走任务中心）
  if (compareDialogOpen.value) {
    compareDialogOpen.value = false
    nextTick(() => { compareDialogOpen.value = true })
    return
  }
  compareDialogOpen.value = true
}
const openSync = () => {
  // 同上：点「数据传输」开新传输，不切回进行中的任务（回看进度走任务中心/时钟图标）
  if (syncDialogOpen.value) {
    syncDialogOpen.value = false
    nextTick(() => { syncDialogOpen.value = true })
    return
  }
  syncDialogOpen.value = true
}
const onCompareDialogVisible = (v) => {
  compareDialogOpen.value = v
  if (!v) compareResumeId.value = ''
}
/** 对话框关闭时清掉恢复标记 —— 下次从任务中心点开才是「新的一次恢复」 */
const onSyncDialogVisible = (v) => {
  syncDialogOpen.value = v
  if (!v) bgResumeId.value = ''
}
/** 备份 / 还原在任务中心各算一类：状态查询、停止、恢复用的接口都不一样 */
const isBackupKind = (kind) => kind === 'backup' || kind === 'restore'
/** 任务类型 → 文案（任务中心类型列、顶栏悬浮列表、通用详情窗共用同一份注册表） */
const bgKindLabel = (kind) => t(bgKindKey(kind))
/** 类型徽章配色：对比=橙、备份/还原=绿、导出/转存=青、导入=紫，其余=蓝 */
const bgKindClass = (kind) => bgKindClassOf(kind)
/** 按任务类型查状态（9 类接口形状一致：status / phase / done / total / logs / logsSeq …） */
const bgTaskStatusOf = (task) => bgTaskStatus(task)
const bgStatusMap = ref({})
/** 这条记录还需要问后端吗（终态的不问） */
const bgNeedsRefresh = (t) => !bgIsTerminal(bgStatusMap.value[t.id] || t.status)

/** 刷单条后台任务的实时状态，写回记录（终态连快照一起持久化） */
const refreshOneBgTask = async (t) => {
  try {
    const st = await bgTaskStatusOf(t)
    // **后端说任务不存在（notfound）≠ 本地记录作废**：服务重启后内存任务丢了，
    // 但本地留底过的终态（成功/失败/取消）必须保留 —— 不能把「成功」覆盖成「已中断」（真机踩过）。
    // 优先用记录状态，记录被旧版本污染过就用快照里的终态救回
    if (st.status === 'notfound') {
      const local = (t.status && t.status !== 'running') ? t.status
        : (t.snapshot?.status && t.snapshot.status !== 'running' ? t.snapshot.status : null)
      if (local) { bgStatusMap.value[t.id] = local; t.status = local; return }
    }
    bgStatusMap.value[t.id] = st.status || 'running'
    setBgTaskStatus(t.id, st.status || 'running', st)
    // 运行时长 + 取数时刻留在记录上：耗时列对运行中的任务按
    // 「后端时长 + 距本次取数的本地推进」显示（1 秒心跳让它连续走）
    t.elapsedMs = st.elapsedMs || 0
    t.fetchedAt = Date.now()
    // **后端的墙钟起止是开始/结束时间的权威值**：任务真实提交/结束的时刻由后端记录，
    // 前端登记时刻可能晚于真实开始（恢复/补登记场景），推算链路任何偏差都会显示错
    if (st.startedAtWall > 0) t.startedAt = st.startedAtWall
    if (st.finishedAtWall > 0) t.finishedAt = st.finishedAtWall
  } catch {
    // 查询失败（典型：应用重启后任务已不在内存，接口 404）→ **视为已过期**，
    // 不再兜成 running —— 否则时钟图标的角标永远挂着「1」（真机踩过）。
    // 本地已有终态留底的（含快照救回）同样沿用，别降级成中断
    const local = (t.status && t.status !== 'running') ? t.status
      : (t.snapshot?.status && t.snapshot.status !== 'running' ? t.snapshot.status : null)
    if (local) { bgStatusMap.value[t.id] = local; t.status = local; return }
    bgStatusMap.value[t.id] = 'notfound'
    setBgTaskStatus(t.id, 'notfound')
  }
}

/** 同一时刻只跑一轮刷新：5 秒心跳与「关闭窗口前的检查」撞车时共用这一轮，不重复打后端 */
let bgRefreshInFlight = null
/**
 * 刷后台任务状态（徽标 / 任务中心 / 关闭检查共用）。
 *
 * **只问「可能还在跑」的那些**：执行记录最多留 50 条（见 sync/backgroundTasks.js），
 * 连历史一起问的话每 5 秒就是 50 个请求；点右上角 × 时关闭检查还要把它们全部等完
 * —— 用户反馈的「点 × 反应慢」就是这些历史记录一条一条串行查出来的（几十条 = 好几秒）。
 * 终态记录不会再变，问一次之后就不会再进这个集合。
 *
 * `force: true` 连终态记录一起问（任务中心手动刷新时用）。
 */
const refreshBgStatus = async ({ force = false } = {}) => {
  if (bgRefreshInFlight) return bgRefreshInFlight
  const list = force ? bgTasks.slice() : bgTasks.filter(bgNeedsRefresh)
  if (!list.length) return
  bgRefreshInFlight = (async () => {
    // 6 路并发：每次状态查询都很轻，串行纯粹是白等（关闭窗口时尤其明显）
    let idx = 0
    const worker = async () => {
      while (idx < list.length) await refreshOneBgTask(list[idx++])
    }
    await Promise.all(Array.from({ length: Math.min(6, list.length) }, worker))
  })()
  try { await bgRefreshInFlight } finally { bgRefreshInFlight = null }
}
/**
 * 停止一个运行中的后台任务（任务中心 / 悬浮下拉都有入口）。
 *
 * ⚠ 形参**不能叫 `t`**：那会把 i18n 的 `t()` 遮蔽掉，`t('cmp.stopRequested')`
 * 就变成"把任务对象当函数调用"→ 弹 `e is not a function`（压缩后变量名是 e，
 * 真机就是这个报错）。取消请求其实已经发出去了，用户却只看到一句莫名其妙的错。
 *
 * 取消是**协作式**的（后端写完当前这一页/批才停），所以点完先记一个 `stopping`
 * 状态（列表里显示「正在停止…」），再连续追几次状态，一旦后端收尾就自然消失。
 */
const stopBgTask = async (task) => {
  try {
    // 取消接口按类型分派（modules/sync/bgTaskApi.js）：导出 / 转存 / 导入 / 造数 / 执行 SQL 文件
    // 以前在任务中心里根本没有停止入口 —— 关掉原对话框后它们就成了「停不掉的孤儿任务」
    await bgTaskCancel(task)
    bgStatusMap.value[task.id] = 'stopping'
    // 文案按任务类型分开：同步任务上弹一句「正在中断数据库查询」（对比的文案）会让人以为点错了功能
    ElMessage.success(t(bgKindStopMsg(task.kind)))
  } catch (e) {
    ElMessage.error(e?.message || t('common.unknownError'))
  }
  await refreshBgStatus()
  // 追赶几次：正常几秒内后端就落到 canceled；不必等 5 秒那一轮轮询
  for (const ms of [1200, 2500, 5000, 9000]) {
    setTimeout(() => { refreshBgStatus() }, ms)
  }
}
// 记录时间：**年月日 时分秒**（用户指定格式）。
// mode='start' 显示开始（优先后端墙钟），否则显示结束（无结束时刻回退开始，不再是同刻假象）
const bgTimeText = (t, mode) => {
  const raw = mode === 'start' ? (t.startedAt || t.addedAt) : (t.finishedAt || t.startedAt || t.addedAt)
  const d = new Date(raw)
  const p = (n) => String(n).padStart(2, '0')
  return d.getFullYear() + '-' + p(d.getMonth() + 1) + '-' + p(d.getDate()) + ' ' + p(d.getHours()) + ':' + p(d.getMinutes()) + ':' + p(d.getSeconds())
}
/** 清空全部执行记录：确认后一次删光 */
const confirmClearBg = () => {
  ElMessageBox.confirm(
    t('sync.bgClearConfirm'),
    t('sync.bgCenter'),
    { type: 'warning', confirmButtonText: t('common.delete'), cancelButtonText: t('common.cancel') }
  ).then(() => { clearBgTasks(); bgPage.value = 1; ElMessage.success(t('sync.bgCleared')) }).catch(() => {})
}
/** 删除单条后当前页可能越界（最后一页只剩这一条）—— 收回来 */
watch(() => bgTasks.length, (n) => {
  const maxPage = Math.max(1, Math.ceil(n / bgPageSize))
  if (bgPage.value > maxPage) bgPage.value = maxPage
})
// 挂载后拉一次 + 每 5 秒刷新（任务少，几个请求的事），徽标才「活」
onMounted(async () => {
  // **先从 dbmind.db 恢复任务记录**（跨端口真正的持久层），再播种状态/刷接口 ——
  // 顺序不能反：否则拿的是旧端口 localStorage 里的陈旧列表（换端口后可能是空的）
  try { await ensureBgTasksStore() } catch { /* 后端未就绪：沿用本地缓存 */ }
  // 冷启动先把**留底的状态**搬进内存：上次退出前已终态的记录立刻显示终态，
  // 不用等第一轮轮询 —— 关窗检查也据此不再把它们算成"正在运行"
  for (const t of bgTasks) if (t.status) bgStatusMap.value[t.id] = t.status
  refreshBgStatus()
})
// 同样具名保存：重挂组件时旧的 5 秒轮询必须停，否则每 5 秒重复打一次后台任务接口
const bgRefreshTimer = setInterval(refreshBgStatus, 5000)
const bgRunningCount = computed(() =>
  // 兜底只用**留底状态**，绝不兜成 running：否则冷启动时 50 条历史记录全被当成
  // 运行中，时钟图标挂着「50」的假角标（真机踩过）
  bgTasks.filter(t => ['running', 'stopping'].includes(bgStatusMap.value[t.id] || t.status)).length
)
/**
 * 运行中的状态文案：**按任务类型给**（同步中 / 对比中 / 备份中 / 生成数据中…）。
 * 以前这里固定取 'sync.running'，于是「生成测试数据」在任务中心也显示「同步中」。
 * kind 缺省时仍回落到同步文案，兼容旧调用。
 */
const bgStateText = (id, kind) => {
  // **notfound = 任务已不存在**（服务重启后内存任务丢了/超过保留期）——
  // 必须显示「已中断」而不是落进 else 的「运行中」（真机踩过：重启后任务中心全是假"运行中"）
  const s = bgStatusMap.value[id] || 'running'
  // 取消 ≠ 跳过：用户点了「取消」却在任务中心看到「跳过」，会以为任务没停（实测反馈）
  return s === 'success' ? t('sync.statOk') : s === 'canceled' ? t('sync.statCanceled')
    : s === 'error' ? t('sync.statFailed') : s === 'notfound' ? t('sync.bgInterrupted')
    : s === 'stopping' ? t('cmp.stopping') : t(bgKindRunningKey(kind))
}
/** 表格里的**短**状态文案：中断原因放悬浮（列窄，长文案会挤爆布局） */
const bgStateShort = (id, kind) => {
  const s = bgStatusMap.value[id] || 'running'
  return s === 'notfound' ? t('sync.bgInterruptedShort') : bgStateText(id, kind)
}
const bgStatusOf = (id) => (bgStatusMap.value[id] || 'running')

// ===== 任务中心「查看」：通用进度窗 =====
// 导出 / SQL 转存 / 导入 / 造数 / 执行 SQL 文件 只留了一个 taskId，源文件与保存句柄都没了，
// 重建原对话框没有意义。这里按 taskId 实时查询，把「当时的样子」还回来：
// 进度、阶段、日志、停止、结束后的产物下载。
// 状态字段做成 ref 袋，直接交给 useExportTask 的 applyTaskSnapshot（日志按 logsSeq 增量追加）。
const bgDetailVisible = ref(false)
const bgDetailTask = ref(null)
/**
 * 再次唤起时**标题要和当时一模一样**：原始对话框用 task-kind 组句
 * （「导出中「sales」」「转储中「整库」」），而「查看」这条链路以前只传 title，
 * 于是同一个任务第一次叫「导出中「x」」、第二次变成记录标题 —— 用户会说「内容变了」。
 * 只给有对应词条的类型（task.<kind>Running/Done/Failed）传，datagen 等走 title。
 */
const bgDetailKind = computed(() => {
  const k = bgDetailTask.value?.kind
  return ['export', 'dump', 'import', 'runFile'].includes(k) ? k : ''
})
/** 与原始对话框的 target-name 对齐（导出/导入用名字，转存固定「整库」，执行文件本来就不带） */
const bgDetailTargetName = computed(() => {
  const task = bgDetailTask.value
  if (!task) return ''
  // 转存固定叫「整库」（DbDumpDialog 里就是这么传的），记录里的 name 是库名，不能拿来用
  if (task.kind === 'dump') return t('dump.dbTarget')
  return task.name || ''
})
const bgDetailStatus = ref('running')
const bgDetailDone = ref(0)
const bgDetailTotal = ref(-1)
const bgDetailPhase = ref('')
const bgDetailMessage = ref('')
const bgDetailLogs = ref([])
const bgDetailCanceling = ref(false)
const bgDetailState = {
  status: bgDetailStatus, done: bgDetailDone, total: bgDetailTotal,
  phase: bgDetailPhase, message: bgDetailMessage, logs: bgDetailLogs,
  seenLogs: 0
}
let bgDetailTimer = null
const stopBgDetailPoll = () => {
  if (bgDetailTimer) { clearInterval(bgDetailTimer); bgDetailTimer = null }
}
const pollBgDetail = async () => {
  const task = bgDetailTask.value
  if (!task) return
  try {
    const r = await bgTaskStatusOf(task)
    const finished = applyTaskSnapshot(bgDetailState, r)
    if (r.status) {
      bgStatusMap.value[task.id] = r.status
      setBgTaskStatus(task.id, r.status, r)
    }
    if (finished) {
      stopBgDetailPoll()
      // 让任务中心列表、徽标立刻跟上，不必等 5 秒那一轮
      refreshBgStatus()
    }
  } catch {
    // 后端重启/任务过期（404）：如实说「已中断」，别一直转圈
    stopBgDetailPoll()
    bgDetailStatus.value = 'notfound'
    bgDetailMessage.value = t('sync.bgInterrupted')
    setBgTaskStatus(task.id, 'notfound')
  }
}
const openBgDetail = (task) => {
  stopBgDetailPoll()
  bgDetailTask.value = task
  bgDetailState.seenLogs = 0
  bgDetailLogs.value = []
  bgDetailCanceling.value = false
  // 先用**本地留底**还原（后端任务可能早就过期了），再看要不要实时轮询
  const snap = task.snapshot || {}
  const status = bgStatusMap.value[task.id] || task.status || 'running'
  bgDetailStatus.value = status
  bgDetailDone.value = snap.rowsWritten || snap.rowsRead || 0
  bgDetailTotal.value = -1
  bgDetailPhase.value = snap.phase || ''
  bgDetailMessage.value = snap.message || ''
  if (Array.isArray(snap.logs)) bgDetailLogs.value = snap.logs.map(text => ({ time: '', text }))
  bgDetailVisible.value = true
  if (!bgIsTerminal(status)) {
    pollBgDetail()
    bgDetailTimer = setInterval(pollBgDetail, 500)
  }
}
const cancelBgDetail = async () => {
  const task = bgDetailTask.value
  if (!task) return
  bgDetailCanceling.value = true
  try {
    await bgTaskCancel(task)
    ElMessage.success(t(bgKindStopMsg(task.kind)))
    // 不改本地状态：取消是协作式的，等轮询收到 canceled 才是真的停了
  } catch (e) {
    ElMessage.error(e?.message || t('common.unknownError'))
  } finally {
    setTimeout(() => { bgDetailCanceling.value = false }, 2000)
  }
}
/**
 * 关掉「查看」窗口：必须同时停掉 500ms 轮询。
 * 这个窗口只是**看**，任务本身在任务中心里，随时能再点开 —— 所以运行中也允许关
 * （用户实测：从任务中心点开一个跑着的任务，窗口关不掉）。
 */
const closeBgDetail = () => {
  bgDetailVisible.value = false
  stopBgDetailPoll()
}

/**
 * 任务中心 / 悬浮列表点一条任务 → 尽量还原它当时的样子。
 *
 * 两类还原：
 * - 只留了 taskId 的（导出/转存/导入/造数/执行 SQL 文件）→ 通用进度窗（openBgDetail）；
 * - 能重建向导的（同步/对比/备份还原）→ 回到各自对话框的进度窗，带恢复标记接着轮询。
 *
 * ⚠ 形参不能叫 `t`（i18n 的 t() 会被遮蔽，`ElMessage.warning(t('…'))` 会抛
 * "t is not a function"）—— 这里原来就踩过，别改回去。
 */
const resumeBgTask = (task) => {
  bgCenterOpen.value = false
  // 造数：回到造数对话框的执行页（目标表/行数/写入方式/种子/字段规则 + 进度 + 日志都在）。
  // 老记录没存过参数 → 返回 false，退回通用进度窗，别显示一个「0 行 / .」的空摘要。
  if (task.kind === 'datagen' && resumeDataGen(task)) return
  if (bgInlineResumable(task.kind)) { openBgDetail(task); return }
  if (isBackupKind(task.kind)) {
    // 老记录（加入任务中心之前登记的备份任务）没有连接 id —— 重新打开对话框必须有它，
    // 否则只能空着；直接说明情况，别打开一个连不上的向导
    if (!task.connId) {
      ElMessage.warning(t('bkp.cannotResume'))
      return
    }
    backupRestore.value = {
      visible: true,
      mode: task.mode || task.kind,
      connectionId: String(task.connId),
      database: task.database || '',
      resumeTaskId: task.id
    }
    return
  }
  if (task.kind === 'compare') {
    compareResumeId.value = task.id
    compareDialogOpen.value = true
    return
  }
  bgResumeId.value = task.id
  syncDialogOpen.value = true
}
/**
 * 造数任务「查看」→ 回到造数对话框的执行页。
 *
 * 这里踩过一个「内容会变」的坑（用户截图反馈：「再次唤起任务内容不要变啊」）：
 * 第一次是在造数对话框里看着它跑的（带执行确认摘要 + 实时日志），
 * 转入后台后再从任务中心点开，却落到通用进度窗 —— 只剩一根进度条和日志。
 * 同一件事两次长得不一样，用户自然会怀疑「这不是我刚才那个任务」。
 * 现在参数在提交时一并写进任务记录（genRows/genTable…），按它把执行页原样还原。
 */
const resumeDataGen = (task) => {
  const rows = Number(task.genRows) || 0
  const fields = Number(task.genFields) || 0
  const table = task.genTable || ''
  // 老记录（参数是后加的，历史记录里没有）：还原不出摘要，老老实实退回通用进度窗
  if (!rows || !fields || !table) return false
  ctxDataGenTarget.value = { connId: task.connId, db: task.database || '', table }
  bgGenResume.value = {
    taskId: task.id,
    rows,
    batchSize: Number(task.genBatch) || 500,
    seed: task.genSeed || '',
    mode: task.genMode || 'append',
    fieldCount: fields,
    adjustCount: Number(task.genAdjusted) || 0,
    status: bgStatusMap.value[task.id] || task.status || 'running',
    // 本地留底的日志先顶上，轮询回来后按后端增量补齐
    logs: Array.isArray(task.snapshot?.logs) ? task.snapshot.logs.slice() : []
  }
  ctxDataGenVisible.value = true
  return true
}
const settingsOpen = ref(false)

// 安全开关（只读 / 生产保护）的缓存刷新：
// ⚠**必须写在这里**（settingsOpen 声明之后）—— 写在文件上方会踩 TDZ：
//   setup 阶段执行到 watch(settingsOpen, …) 时那个 const 还没初始化 →
//   ReferenceError → **整个应用挂不上**（表现是全白、树是空的，且资源和缓存都正常，
//   极难从现象联想到"某一行位置放错了"）。这条注释留在这里防止再犯。
watch(settingsOpen, (open) => { if (!open) loadSafetyFlags() })
onMounted(() => {
  loadSafetyFlags()
  // 注册「当前连接」解析器：写在 onMounted 里是为了避开 TDZ —— currentConnId 声明在文件下方，
  // setup 阶段直接读它会 ReferenceError（这个坑本轮刚踩过一次，整页挂不上）。
  setSafetyConnResolver(() => currentConnId.value)
})
/** 要直达的设置页签（'' = 上次停留的页签）。首页 MCP 卡「前往设置」用 */
const settingsTab = ref('')
const openSettings = (tab = '') => { settingsTab.value = tab; settingsOpen.value = true }
// AI 助手等子组件通过全局事件请求打开设置（如「AI 服务未配置」提示里的直达链接）
const onOpenSettingsEvent = (e) => openSettings(e.detail?.tab || '')
// 安全拦截通知的「去修改数据源 →」：打开目标连接的编辑弹窗，并停在要改的那一项上
// （focus='readOnly' → 切到「高级」页签 + 把「只读」滚进视野 + 闪一下）。
// 引用的 treeCtxEditConn 声明在文件下方，但这里只在**点击时**才求值，不会踩 TDZ。
const onOpenConnEvent = (e) => {
  const d = (e && e.detail) || {}
  if (d.connId) treeCtxEditConn(d.connId, d.focus || '')
}
window.addEventListener('dc-open-settings', onOpenSettingsEvent)
// 安全拦截通知里的「去修改数据源 →」：通知在 body 下，用全局事件把 connId 回传到本组件
window.addEventListener('dc-open-conn', onOpenConnEvent)
onBeforeUnmount(() => window.removeEventListener('dc-open-settings', onOpenSettingsEvent))
onBeforeUnmount(() => window.removeEventListener('dc-open-conn', onOpenConnEvent))
// 通用任务详情窗的 500ms 轮询：组件没了必须停，否则定时器会一直打后端
onBeforeUnmount(stopBgDetailPoll)

// ===== 顶栏右侧：主题 / 语言 快速切换（原来只有知识库 / AI / 设置三枚）=====
/** 主题模式：system / light / dark，点一次按这个顺序循环 */
const themeMode = ref(getThemeSettings().mode)
/**
 * 解析后的**实际外观**（light / dark）：system 档跟随系统，所以不能只看 themeMode。
 * theme.js 在 applyTheme 里广播变化，这里跟着换图标（浅色→太阳，深色→月亮）。
 */
const resolvedTheme = ref(resolveTheme(themeMode.value))
const offResolvedTheme = onResolvedThemeChange((v) => { resolvedTheme.value = v })
onBeforeUnmount(offResolvedTheme)
const themeIcon = computed(() => (resolvedTheme.value === 'dark' ? 'theme-night' : 'theme-day'))
const langIcon = computed(() => (locale.value === 'en-US' ? 'lang-en' : 'lang-zh'))

const themeTip = computed(() => t(themeMode.value === 'dark' ? 'nav.themeDark' : themeMode.value === 'light' ? 'nav.themeLight' : 'nav.themeSystem'))
const cycleTheme = () => {
  const order = ['system', 'light', 'dark']
  const next = order[(order.indexOf(themeMode.value) + 1) % order.length]
  themeMode.value = saveThemeSettings({ mode: next }).mode
  applyTheme(themeMode.value)
}
const langTip = computed(() => t('nav.switchLang'))
const toggleLocale = () => setLocale(locale.value === 'en-US' ? 'zh-CN' : 'en-US')
const governanceOpen = ref(false)
/** 治理弹窗要定位到的页签：sensitive / capacity / quality / analysis（AI 助手的面板命令会改它） */
const governanceTab = ref('sensitive')
/** 打开治理弹窗时是否直接开跑（敏感数据 / 数据容量这类「点开即出结果」的扫描） */
const governanceAutoRun = ref(false)
/** 治理弹窗的四个页签键：AI 助手面板命令直达用 */
const GOVERNANCE_TABS = ['sensitive', 'capacity', 'quality', 'analysis', 'patrol']
/** 「点开即出结果」的页签：从 AI 助手跳过去时自动执行 */
const GOVERNANCE_AUTORUN_TABS = ['sensitive', 'capacity']

// ===== 顶栏入口高亮：停在哪一页，哪一项就点亮 =====
// 口径与右上角「知识库图标跟随页签」一致：页签型功能看 activeTab.type，面板型看弹窗开关。
// 只改颜色与底纹、**不改字重** —— 顶栏放不放得下由 fitTopNav 按实测宽度收口，字重一变宽度就跳。
const activeTabType = computed(() => tabs.value.find(x => x.id === activeTab.value)?.type || '')
/** AI 有两种形态：右侧窄面板 / 中央工作区页签，两种开着都算「在 AI 里」 */
const aiActive = computed(() => aiOpen.value || activeTabType.value === 'ai')
const topMenuActive = computed(() => {
  if (scriptsOpen.value) return 'scripts'
  if (syncDialogOpen.value) return 'sync'
  if (compareDialogOpen.value) return 'compare'
  if (bgCenterOpen.value) return 'bgCenter'
  if (governanceOpen.value) return 'governance'
  if (pluginsOpen.value) return 'plugins'
  // 驱动管理是设置弹窗里的一个页签：只有停在那一页时才算「在驱动管理」
  if (settingsOpen.value) return settingsTab.value === 'driver' ? 'drivers' : ''
  if (activeTabType.value === 'users') return 'users'
  if (activeTabType.value === 'monitor') return 'monitor'
  return ''
})
const paletteOpen = ref(false)
/** 顶部导航「监控」入口：打开为工作区 tab（连接/库在打开时固化，后续切连接不影响本页数据源） */
const MONITOR_TAB_PREFIX = 'monitor@'
const openMonitor = () => {
  if (!currentConnId.value) { ElMessage.warning(t('mv.needConn')); return }
  // 没接入实时监控的引擎（DB2 / Derby / H2 / Oracle 等）别让用户点进去看一句「不支持」：
  // features 里 supportsMonitor 是唯一口径，老内核缺字段时按支持处理（featureOf 的约定）。
  if (featureOf(currentConnId.value, 'supportsMonitor') === false) {
    ElMessage.warning(t('mv.monitorUnsupported')); return
  }
  const id = MONITOR_TAB_PREFIX + currentConnId.value
  const exist = tabs.value.find(t => t.id === id)
  if (exist) { exist.database = currentDb.value; activeTab.value = id; return }
  openTab({ id, type: 'monitor', label: t('mv.monitorTab'), connId: String(currentConnId.value), database: currentDb.value })
}
const aiExplainVisible = ref(false)
const aiExplainTitle = ref('')
const aiExplainContent = ref('')

// 智能问数不再是独立页签：它是 AI 助手里的一个技能页（AiPanel 内部切 tab 渲染），
// 因此这里不需要任何打开入口 —— 顶栏菜单项也已从 utils/topMenu.js 移除。
// ===== 树 CRUD 弹窗（新建库 / 目录、重命名分组 / 表：逻辑已抽到 NewDbDialog.vue / FolderDialogs.vue / RenameTableDialog.vue，这里仅保留开关与上下文快照） =====
const newDbVisible = ref(false)
const newDbCtx = ref({ connId: null, connType: '' })
const folderCreateVisible = ref(false)
const folderRenameVisible = ref(false)
const folderEnv = ref('')
const renameTableVisible = ref(false)
const renameTableCtx = ref({ connId: '', db: '', oldName: '' })
const renameObjectVisible = ref(false)
const renameObjectCtx = ref({ connId: '', db: '', type: '', oldName: '' })
const allTables = ref([])
const isNoSql = computed(() => isNoSqlType(conn.value?.type))
// 判断指定连接是否为 NoSQL（右键菜单中隐藏"新建数据库"等 SQL 专属操作）
const isNoSqlConn = (connId) => {
  const c = allConnections.value.find(x => String(x.id) === String(connId))
  return c ? isNoSqlType(c.type) : false
}

// 「数据对比 / 数据传输」只对能当传输源或目标的连接开放。
// 后端 capabilities.dataTransfer 为 false 的类型（SQLite / H2 / Derby / DuckDB）调
// /api/sync、/api/compare 会被 400 挡下，两个对话框也会把它们过滤掉 ——
// 右键菜单若照旧摆着这两项，点进去源/目标下拉都是空的，纯属误导。
const canTransferConn = (connId) => {
  const c = allConnections.value.find(x => String(x.id) === String(connId))
  // 拿不到连接（列表还没回来）/ 旧内核没有这个字段：一律按「支持」处理，
  // 保持改动前的行为 —— 这里只在明确声明 dataTransfer === false 时才收紧。
  return !c || c.dataTransfer !== false
}

// ====== 多连接并开：连接各自维护「当前库 / 库列表」缓存 ======
// 页签是**全局**的：所有数据源打开的表 / SQL / 结构都留在同一条页签栏里。
// 切连接、切库、双击别的连接下的表，都不再把页签栏整条换掉
// （以前按连接分开存，打开 B 的表会把 A 的页签收走，看着像页签被关了）。
const dbsByConn = ref({})        // connId -> 数据库列表（展开时缓存，避免重复请求）
// connId -> catalog 列表（catalog 层级的类型才有内容；其余类型是空数组，等价于"没有这一层"）
const catalogsByConn = ref({})
const currentDbByConn = ref({})  // connId -> 上次选中的当前库
// 与「当前连接」无关的全局工作区：页签只认自己的 ×，切连接、删连接都不会消失。
const GLOBAL_TABS = [
  { id: 'ai:studio', type: 'ai', label: t('sqlq.aiAssistant') },
  { id: 'knowledge:studio', type: 'knowledge', label: t('mv.knowledge') },
]
const isGlobalTab = (t) => !!t && GLOBAL_TABS.some(g => g.type === t.type)
/** 常驻页签的开关与位置（全局共享，key = 页签 id） */
const globalTabState = ref({})

/**
 * 页签 id 带上所属连接：页签栏全局之后，不同数据源很可能有同名表 / 同名对象
 * （同一套库的 dev / test / prod 环境），不带连接就会互相顶掉，看着又像「页签被关了」。
 */
const tabKey = (base, connId) => (connId ? base + '@' + connId : base)

// ===== 会话持久化：只服务「刷新界面」=====
// 页签 + 当前连接 + 各连接的当前库，活着时只在内存里，一刷新就没了，所以要落盘。
// 但它不是跨次启动的配置存储 —— 新开软件应当是一张白纸（树收起、不自动连库、没有页签）：
//   1) 存 sessionStorage：同一标签页内刷新还在，关掉标签页/窗口就没了；
//   2) 再叠加「只有刷新这种加载才恢复」：桌面版（Electron）关掉进程再打开时，
//      sessionStorage 可能仍留在磁盘上，靠这一层保证它一定被清掉。
const SESSION_KEY = 'dbmind.session'
let sessionTimer = null
// 启动阶段的两个一次性定时器（静默预热 / 首点预热）：卸载时要撤掉，否则组件重挂后
// 旧实例还会再发一轮 `/databases` + `/tables`（与新的那一份完全重复）。
let prewarmTimer = 0
let warmupTimer = 0

/** 本次页面加载是不是「刷新」/前进后退 —— 只有这种才恢复会话快照 */
const isReloadLoad = (() => {
  try {
    const nav = performance.getEntriesByType && performance.getEntriesByType('navigation')[0]
    if (nav && nav.type) return nav.type === 'reload' || nav.type === 'back_forward'
    return !!(performance.navigation && performance.navigation.type === 1) // 旧接口：1 = RELOAD
  } catch { return false }
})()

/** 不是刷新：清掉上次会话留下的东西（页签快照 + 记忆的连接），下次从空开始 */
const dropStaleSession = () => {
  try {
    localStorage.removeItem(SESSION_KEY)           // 旧版本把快照存在这里，一并清掉
    sessionStorage.removeItem(SESSION_KEY)
    sessionStorage.removeItem('dbmind.currentConnId')  // 不记忆连接 → 新开时不自动连库、不展开树
  } catch { /* ignore */ }
}

const saveSession = () => {
  try {
    // 把编辑器里的实时内容写回页签快照 —— 页签里的 initialSql 是「打开这份页签时」的内容，
    // 不刷新它，保存/编辑过的 SQL 在刷新后会退回旧文本
    for (const t of tabs.value) {
      if (t.type !== 'sql') continue
      const live = sqlViewRefs[t.id]?.getSql?.()
      if (typeof live === 'string') t.initialSql = live
    }
    saveConnState()   // 顺手把当前连接的库列表 / 当前库一起存了
    // 页签是全局一条列表（每个页签自带 connId / database），不再按连接分开存
    //
    // `dbsByConn`（每个连接的数据库列表）**刻意不写进快照**：它是**服务端状态**，
    // 存进会话就变成「一次存错，永远错」—— 新建的库看不见、后端后来学会了列库也看不见，
    // 而且刷新页面还会把它读回来，用户没有任何办法自愈（实测踩过：MySQL 连接上永远只显示
    // 一个 `(default)`，而后端其实返回了 10 个库）。会话内的内存缓存照旧，
    // 只是不再跨页面加载复用；重新加载后展开连接会重新拉一次真实列表。
    sessionStorage.setItem(SESSION_KEY, JSON.stringify({
      currentConnId: currentConnId.value,
      tabs: tabs.value,
      activeTab: activeTab.value,
      globalTabState: globalTabState.value,
      currentDbByConn: currentDbByConn.value
    }))
  } catch { /* 配额溢出等异常不该影响正常使用 */ }
}

/** 防抖：连续开关页签会频繁触发，没必要每次都序列化一遍 */
const scheduleSaveSession = () => {
  clearTimeout(sessionTimer)
  sessionTimer = setTimeout(saveSession, 400)
}

/** 旧版快照（页签按连接分开存）→ 摊平成全局一条列表，并补上连接后缀 */
const tabsFromLegacySnapshot = (d) => {
  const byConn = d.tabsByConn || {}
  const cur = byConn[d.currentConnId] || []
  const rest = Object.keys(byConn).filter(k => k !== d.currentConnId).flatMap(k => byConn[k] || [])
  const seen = new Set()
  const out = []
  for (const t of [...cur, ...rest]) {
    if (!t || !t.id) continue
    const id = tabKey(t.id, t.connId)
    if (seen.has(id)) continue
    seen.add(id)
    out.push({ ...t, id })
  }
  return out
}

/** 恢复上次会话：把快照灌回内存，页签是全局的，直接灌回去就行 */
const restoreSession = () => {
  // 新开软件 / 新开窗口（不是刷新）→ 丢弃上次会话，一切从空开始
  if (!isReloadLoad) { dropStaleSession(); return }
  try {
    const raw = sessionStorage.getItem(SESSION_KEY)
    if (!raw) return
    const d = JSON.parse(raw)
    if (d.globalTabState) globalTabState.value = d.globalTabState
    // 旧快照里可能还带着 `dbsByConn` —— **故意不恢复**：那是服务端状态，
    // 跨页面加载复用会让一份过期的库列表永远生效（见 saveConnState 的注释）。
    // 展开连接时按需重新拉取，拿到的一定是现状。
    if (d.currentDbByConn) currentDbByConn.value = d.currentDbByConn
    // 页签：全局一条列表；旧版本的快照按连接分开存，摊平后照旧能用。
    // sqlLoading 一并剥掉：那是一瞬间的「生成 SQL 列加载中」状态，
    // 快照里若带着它，恢复后会永远卡在「SQL 正在加载中…」且编辑器置灰。
    if (Array.isArray(d.tabs)) {
      tabs.value = d.tabs.map(t => ({ ...t, sqlLoading: false }))
      activeTab.value = d.tabs.some(t => t.id === d.activeTab) ? d.activeTab : (d.tabs[0]?.id || '')
    } else if (d.tabsByConn) {
      tabs.value = tabsFromLegacySnapshot(d)
      activeTab.value = tabs.value[0]?.id || ''
    }
    // 「编辑用户」页签**故意不恢复**：它的权限数据是打开那一刻的快照，恢复后界面显示旧状态、
    // 而保存又是「以表单为准」的 —— 中间在库里新增的权限会被静默撤掉。
    // （实测踩到：root@% 的 GRANT OPTION 刷新后显示成未勾，实际它有。）
    // 「新建用户」没有这个风险（权限区本来就是空的），照旧恢复。
    tabs.value = tabs.value.filter(t => !(t && t.type === 'user-form' && t.mode === 'edit'))
    if (!tabs.value.some(t => t.id === activeTab.value)) activeTab.value = tabs.value[0]?.id || ''
    // 桌面版 / 新开窗口时 sessionStorage 的 dbmind.currentConnId 是空的 ——
    // 不补一个的话，页签恢复进内存了却没有连接去承载它，界面上依旧什么都没有。
    let cid = d.currentConnId
    if (!cid) cid = tabs.value.find(t => t.connId)?.connId || ''
    if (cid && !sessionStorage.getItem('dbmind.currentConnId')) {
      sessionStorage.setItem('dbmind.currentConnId', String(cid))
    }
  } catch { /* 存档损坏就当作全新会话 */ }
}
/** 当前处于打开状态的常驻页签 */
const openGlobalTabs = () => GLOBAL_TABS.filter(g => globalTabState.value[g.id]?.open)

// 保存当前连接的状态快照（页签是全局的，不在这里存）
const saveConnState = () => {
  if (!currentConnId.value) return
  // 常驻页签：记录开关状态；已关掉的要显式记成 false，否则下次还会被插回来
  const state = { ...globalTabState.value }
  tabs.value.forEach((t, i) => {
    if (isGlobalTab(t)) state[t.id] = { open: true, index: i }
  })
  GLOBAL_TABS.forEach(g => {
    if (!tabs.value.some(t => t.id === g.id)) state[g.id] = { open: false, index: state[g.id]?.index || 0 }
  })
  globalTabState.value = state
  // **空列表不写进缓存**：`dbs.value` 在"还没加载 / 加载失败"时就是 `[]`，写进去等于
  // 告诉后面的展开"这个连接没有库" —— 命中缓存后直接 resolve([])，而 el-tree 一旦收到
  // 空数组就把节点标成 `isLeaf`，**这个标记是粘住的**：之后服务器上明明有库，
  // 展开也永远空白（用户报的"显示展开了却没东西，其实有东西"就是这个）。
  if (dbs.value.length) dbsByConn.value[currentConnId.value] = dbs.value
  currentDbByConn.value[currentConnId.value] = currentDb.value
}
/** 连接被删除：只关掉属于它的页签（常驻页签和别的连接的页签都留着） */
const closeTabsOfConn = (sid) => {
  tabs.value = tabs.value.filter(t => isGlobalTab(t) || String(t.connId || '') !== String(sid))
  if (activeTab.value && !tabs.value.some(t => t.id === activeTab.value)) {
    activeTab.value = tabs.value[0]?.id || ''
  }
}
// 设置当前数据库（同步写入该连接的状态缓存，切换连接后仍能记住）
const setCurrentDb = (db) => {
  currentDb.value = db
  if (currentConnId.value) currentDbByConn.value[currentConnId.value] = db
}
// 判断某个树节点属于「当前库」。
//
// schema 型数据库（SQL Server / PostgreSQL / KingbaseES）的树里，库下面还有一层 schema：
// schema 节点的 db 是「库.schema」（如 succbi.dbo），而 currentDb 只存库名（succbi）。
// 于是 `db === currentDb.value` **永远不成立** —— 它守着两件事：行数的精确回填、
// 以及「表名下拉」的数据源。表现为 SQL Server 上「树上每张表恒为 0 / 表名补全为空」，
// 而在非 schema 型库上一切正常（所以这个 bug 能一直藏着）。
const inCurrentDb = (db) => {
  const target = String(currentDb.value || '')
  const value = String(db || '')
  return value === target || (!!target && value.startsWith(target + '.'))
}
// 判断某连接是否已打开（展开加载过数据库，或开着它的页签；正在连接中的不算）
const isConnOpen = (connId) => {
  const sid = String(connId)
  if (connLoadingSet.value.has(sid)) return false
  return sid in dbsByConn.value || tabs.value.some(t => String(t.connId || '') === sid)
}
/**
 * 节点**自己那条库名**（模式节点 = 「库.模式」，库节点 = 库名）。
 *
 * 为什么不能直接用 `data.db`：右键模式节点时菜单会拿到一份**改写过的副本**
 * （`{ ...data, db: data.realDb }`，把「库.模式」压成「库」，好让查看建库语句 / 转储 SQL /
 * 备份还原这些动作作用在**库**上）。凡是**按节点身份**做事的地方 —— 打开/关闭、图标明暗、
 * 页签归属 —— 读了那份 `db` 就会判错：真机上先是「灰节点写关闭数据库」，修好之后又变成
 * 「点关闭数据库关不掉、图标还亮着」（关闭时拿 `FREE` 去比当前库 `FREE.ANONYMOUS`）。
 * 节点自己的库名永远能从 `realDb + schema` 拼回来（两者在副本里都还在）。
 */
const nodeOwnDb = (data) => {
  if (!data) return ''
  // 库名可以留空（达梦，见 types/dm.js 的 hideDbLevel）：那时节点自己的库名就是模式名本身，
  // 拼成 `.DEMO` 会与页签里的 'DEMO' 对不上（图标亮/暗、打开/关闭都要靠这个 key 相等）。
  if (data.kind === 'schema' && data.schema) {
    return data.realDb ? String(data.realDb) + '.' + String(data.schema) : String(data.schema)
  }
  return String(data.db || '')
}
// 「已打开」名单的 key：连接 + 节点自己的库名 —— 跨连接的同名库互不影响
const dbOpenKey = (connId, db) => String(connId || '') + '\u0000' + String(db || '')
/** 把一个库 / 模式标成"已打开"：只加自己，**不动别的库，也不动 currentDb**。 */
const markDbOpen = (data) => {
  const db = nodeOwnDb(data)
  if (!db) return
  const key = dbOpenKey(data.connId || currentConnId.value, db)
  if (openedDbs.value.has(key)) return
  const next = new Set(openedDbs.value)
  next.add(key)
  openedDbs.value = next
}
/**
 * 关掉一个库 / 模式。
 * 关**库**时连它下面的模式（`库.模式`）一起清掉：否则下次展开这个库，
 * 里面的模式会自己亮着 —— 看着就像"关了没关干净"。
 */
const markDbClosed = (data) => {
  const db = nodeOwnDb(data)
  if (!db) return
  const key = dbOpenKey(data.connId || currentConnId.value, db)
  const next = new Set()
  let changed = false
  openedDbs.value.forEach((k) => {
    const isSelf = k === key
    const isChild = data.kind === 'db' && k.startsWith(key + '.')
    if (isSelf || isChild) { changed = true; return }
    next.add(k)
  })
  if (changed) openedDbs.value = next
}

// 表右键菜单状态（subKey: 'sql-tpl' | 'export' | null，控制二级子菜单）
const ctxMenu = ref({ show: false, x: 0, y: 0, subKey: null, data: null })
const ctxDdl = ref('')
const ctxDdlVisible = ref(false)
const ctxImportVisible = ref(false)
// 导入数据的目标表快照（打开时捕获 ctxMenu.data，避免弹窗期间菜单状态被后续右键覆盖）
const ctxImportTarget = ref(null)
// 数据生成弹窗（按字段结构造数写入目标表）
const ctxDataGenVisible = ref(false)
const ctxDataGenTarget = ref(null)
/**
 * 从任务中心「查看」接回造数任务时传进去的还原数据（见 resumeDataGen）。
 * 只在**这次打开**有效：关窗即清空，否则下次正常打开造数会莫名其妙跳到执行页。
 */
const bgGenResume = ref(null)
watch(ctxDataGenVisible, (open) => { if (!open) bgGenResume.value = null })
// 导出任务进度弹窗状态
const exportProgressVisible = ref(false)
const exportTaskId = ref('')
const exportStatus = ref('running')
const exportDone = ref(0)
const exportTotal = ref(-1)
const exportPhase = ref('')
const exportMessage = ref('')
const exportLogs = ref([])
const exportCanceling = ref(false)
const exportTargetName = ref('')
let exportPollTimer = null
let exportPollFails = 0
let exportPollArgs = null // 轮询断线后「重试」要用的任务参数（绝不重新提交导出）

// 树右键菜单（folder/conn/blank/db/category）
const treeCtxMenu = ref({ show: false, x: 0, y: 0, kind: '', env: '', cat: '', db: '', data: null })
const closeTreeCtxMenu = () => { treeCtxMenu.value.show = false }
// 数据库右键相关弹窗状态
const dbDdlVisible = ref(false)
const dbDdlText = ref('')
// ===== 转储 / 查找 / 运行 SQL 弹窗（逻辑已抽到 DbDumpDialog.vue / DbSearchDialog.vue / RunSqlFileDialog.vue，这里仅保留开关） =====
const dbDumpVisible = ref(false)
const dbSearchVisible = ref(false)
const dbRunSqlVisible = ref(false)
// resumeTaskId：任务中心「查看」带过来的任务 id（非空即"接回进度"而不是开新向导）
const backupRestore = ref({ visible: false, mode: 'backup', connectionId: '', database: '', resumeTaskId: '' })
const openBackupRestore = (mode, connId, db) => {
  // 还原是整库覆盖写，备份只是导出 —— 还原入口也走统一前置闸门（只读 / 生产保护）
  if (mode === 'restore' && !guardWrite(connId, t('tree.menu.restoreDb'))) return
  backupRestore.value = { visible: true, mode, connectionId: String(connId || ''), database: db || '', resumeTaskId: '' }
}
// 点击外部自动关闭 —— **捕获阶段**，三个右键菜单共用。
//
// 原先挂在冒泡阶段（window.addEventListener('click', closeXxx)），而点击路径上到处都有
// .stop：树节点被点选、页签、顶栏按钮都带 —— 事件到不了 window，菜单就"点了别处还杵在那儿
// 挡着"（用户反馈：点击弹窗里的按钮和点击其他地方都该关，否则影响操作）。
// 捕获阶段跑在所有冒泡处理器之前，谁也拦不掉；菜单内部的点击**跳过**（它们各自有
// @click.stop 的关闭逻辑，不能被这里抢先摘掉，否则子菜单/重命名输入框会被打断）。
// 再补一个 mousedown：右键改点别处时（mousedown → contextmenu）先关掉旧菜单，免得新旧叠着。
const ctxOutsideGuard = (e) => {
  const t = e.target
  if (t && t.closest && t.closest('.tree-ctx-menu, .ctx-menu, .tab-ctx-menu')) return
  closeTreeCtxMenu()
  closeTabCtxMenu()
  closeCtxMenu()
}
window.addEventListener('click', ctxOutsideGuard, true)
window.addEventListener('mousedown', ctxOutsideGuard, true)
window.addEventListener('scroll', closeTreeCtxMenu, true)

// 自定义目录 = 所有 connection.group 中非预置、非空的值 ∪ 后端「纯目录」
// （还没有任何连接的分组，唯一真相源在后端 app_settings 的 ui.folders，见 utils/folders.js）
const folderRefresh = ref(0)
        // 文件型连接没有 host/port，返回空串，卡片里显示「—」。
        // scheme 与「是否文件型」都从类型定义读（`types/*.js` 的 webScheme / fileType）：
        // 这里原来另存了一张 12 项的 CONN_SCHEME 表 + 一份 FILE_TYPES 名单。
        const connUrl = (c) => {
        if (!c || byType(c.type).fileType || !c.host) return ''
        const scheme = webSchemeOf(c.type) || String(c.type || '').toLowerCase()
        const auth = c.username ? c.username + '@' : ''
        const port = c.port ? ':' + c.port : ''
        return scheme + '://' + auth + c.host + port
        }
        const connUrlOf = (data) => connUrl({ type: data.connType, username: data.username, host: data.host, port: data.port })

/* 连接悬浮卡：位置与开合**都已搬进 ConnInfoCard 组件**，这里只负责把节点数据和算好的
   URL 递过去、离开时关掉。

   为什么必须搬走：卡片状态原来放在本组件里、并且被树的插槽读取，于是**鼠标每扫过一次
   连接节点**都要改 5 次响应式数据 → 整个 MainView 重渲染 → el-tree 收到新的插槽函数
   → **已渲染的全部节点**（大库展开时上千个）的插槽函数重跑一遍。表现就是「鼠标扫过连接，
   整棵树卡一下」。搬走之后，悬浮不再进入本组件的渲染依赖，树也就不跟着重渲染了。
   卡片自身的定位（贴行右侧 10px、竖直居中、右侧放不下翻到左侧）都在子组件里。 */
const connCardRef = ref(null)
const onConnEnter = (e, data) => {
  const el = e.currentTarget
  const ref = connCardRef.value
  if (!el || !ref) return
  // URL 在这里算：connUrl 是本文件的局部函数；这是**命令式**调用，不进渲染依赖，
  // 所以算它不会牵动树的渲染。
  ref.open(data, { url: connUrlOf(data), rect: el.getBoundingClientRect() })
}
const onConnLeave = (e, data) => {
  if (connCardRef.value) connCardRef.value.close(data && data.connId)
}

/** 表 / 视图的注释悬浮卡：与连接卡同一套（命令式 open/close，不进渲染依赖，树不跟着重渲染）。
    锚点取**整行**（.el-tree-node__content）而不是那段文字 —— 卡片因此贴在行的右侧**外面**，
    与连接卡的位置观感一致（用户要求"位置也跟连接悬浮一样，在外面"）。 */
const objCardRef = ref(null)
const onObjEnter = (e, data) => {
  const ref = objCardRef.value
  if (!ref || !data) return
  if (data.kind !== 'table' && data.kind !== 'view') return
  const el = e.currentTarget
  const row = (el && el.closest && el.closest('.el-tree-node__content')) || el
  if (!row) return
  ref.open(data, { rect: row.getBoundingClientRect() })
}
const onObjLeave = (e, data) => {
  if (objCardRef.value) objCardRef.value.close(data && data.id)
}

/**
 * 内置分组名：**未分组连接的落点**。
 *
 * 这个名字不是用户建的目录，而是后端读连接时补上的（没存 group 就给这个默认值），
 * 所以只要还有一条连接没归组，树上就必然有这个节点 —— 它删不掉，改名也只是把这批
 * 连接一起换个组名（之后新来的未分组连接会重新把它带出来）。
 * ⚠️ 必须与 `crates/dbmind-web/src/api/shape.rs::DEFAULT_ENVIRONMENT` 保持一致。
 */
const DEFAULT_GROUP = '未分组'
const isDefaultGroup = (env) => String(env || '') === DEFAULT_GROUP

const customFolders = computed(() => {
  // eslint-disable-next-line no-unused-expressions
  folderRefresh.value
  const set = new Set()
  for (const c of allConnections.value) {
    const env = c.group || ''
    if (env && !PREDEF_ENVS.includes(env)) set.add(env)
  }
  for (const f of pureFolders.value) if (f && !PREDEF_ENVS.includes(f)) set.add(f)
  // 「未分组」永远垫底：它是没归组连接的落点，不是普通目录 —— 按名字排它可能跑到中间，
  // 而且新建连接默认取 customFolders[0]，垫底才不会把新连接默认塞进未分组。
  const arr = Array.from(set).filter(f => f !== DEFAULT_GROUP)
  if (set.has(DEFAULT_GROUP)) arr.push(DEFAULT_GROUP)
  // 置顶分组：pinnedFolders 里记的路径（按记录顺序）提到最前，其余保持原相对顺序不变。
  // 顺序完全由这个数组下标决定（buildTree 的 envOrder 就是它打头），所以只改这里即可。
  const pins = pinnedFolders.value.filter(p => arr.includes(p))
  if (!pins.length) return arr
  return [...pins, ...arr.filter(p => !pins.includes(p))]
})

const refreshFolders = () => folderRefresh.value++

let tabSeq = 0

// 加载所有连接（用于顶部下拉切换）
const loadAllConnections = async () => {
  treeLoading.value = true
  try {
    allConnections.value = await listConnections()
    // id→名字 留档：连接重新导入后 id 会变，页签快照靠这份记录按名字找回原连接
    rememberConnNames(allConnections.value)
    // 连接列表一到手就在后台预热（见 prewarmRecentConnections）。稍等一下再开始，
    // 让首屏那一波请求先过去，别和启动抢资源。定时器记下来，卸载时能撤掉。
    clearTimeout(prewarmTimer)
    prewarmTimer = setTimeout(() => { prewarmRecentConnections() }, 500)
  } catch (e) {
    allConnections.value = []
    ElMessage.error(t('mv.loadConnsFailed', { detail: (e?.message || e) }))
  } finally {
    treeLoading.value = false
  }
}

/**
 * 后台把「最近用过的几条连接」提前连上。
 *
 * 为什么值得做：建会话（JDBC 建连）是**每种数据源都躲不掉**的一笔账，而且不便宜 ——
 * 真机实测 Oracle / ClickHouse 建连 2.4 秒、SQL Server 1 秒、MySQL 0.3 秒。
 * 这笔账目前是**用户点开那一刻**才付的，「打开数据库」就是等这几秒。
 * 这里在启动后对最近用过的几条静默打一次它们树下第一层本来就要打的接口：
 * 会话建好，库 / 模式清单也顺手进了前端缓存（`xplore.dblist.*`），点开就是现成的。
 *
 * 三个刻意的取舍：
 * ① 只预热**最近用过的**（跨会话记录的「最近连接」，最多 5 条），不是所有连接 ——
 *    启动时去连 9 台服务器既慢又冒犯；
 * ② **串行**按「最近用过」的顺序热身，且**跳过最近连不上的**（见 utils/connHealth.js）：
 *    同一个代理进程里的多次建连是排队的（实测并发预热时 Oracle 首枪被拖到 6~11 秒），
 *    串行 + 最近优先最实在 —— 而一条已下线的 Doris 要等满一次建连超时（10 秒），
 *    所以失败过的先记下来别再试；
 * ③ 失败一律静默：死连接、权限不足都不该在启动时弹窗（用户还没点它），
 *    真点开时该报的错照旧报。
 */
let prewarmRan = false
const prewarmRecentConnections = async () => {
  // **只在启动时跑一次**：这段原先挂在 `loadAllConnections` 里，而那个函数在保存连接、
  // 改名/删除分组、删连接之后都会再跑一遍 —— 于是用户"保存一条连接"就会顺手把最近
  // 5 条全部重连一次，正好和紧随其后的树重建抢同一个 JDBC 宿主（宿主里多次建连是排队的，
  // 实测并发预热会把首枪拖到 6~11 秒）。新连接由悬停预取（prefetchConn）负责热身。
  if (prewarmRan) return
  prewarmRan = true
  // 覆盖**全部**「最近用过」（最多 MAX_RECENT 条）：只预热前几条的话，后面的照样冷启动，
  // 而那几条恰恰是用户真会点开的（这份名单就是跨会话记录的「最近连接」）。
  const unreachable = new Set(readUnreachableIds().map(String))
  const picked = rankRecentConnections(allConnections.value).filter(c => c && c.id && !unreachable.has(String(c.id)))
  // **串行**按「最近用过」的顺序热身，最可能被点开的那条最先就绪。
  // 为什么不是并行：同一个代理进程里的多次建连是**排队**的（实测并发预热时，Oracle 的首枪
  // 反而被拖到 6~11 秒），串行至少能保证「第一条已经好了」是实打实的。
  for (const conn of picked) {
    const cid = String(conn.id)
    try {
      if (hideDbLevelOf(conn.type)) {
        // 这种类型树上没有「库」这一层（见 types 里的 hideDbLevel）：只热身模式清单。
        // 少建一条会话很重要 —— 每条会话都要真连一次库（实测 Oracle 建连 2.4 秒），
        // 而多出来的那条「库会话」界面根本用不到，却会跟用户点开时抢同一条链路。
        const dbName = String(conn.database || '')
        const schemas = await listSchemas(cid, dbName)
        // 顺手进持久缓存（键的构成与 dbOrSchemaNodes 里必须一致）
        if (dbName && Array.isArray(schemas) && schemas.length) {
          writeSchemaCache(schemaCacheKeyOf(cid, dbName), schemas)
        }
      } else {
        await listDatabases(cid)
        if (schemaLevelOf(conn.type) === 'schema') await listSchemas(cid, conn.database || '')
      }
      clearUnreachable(cid)   // 连上了：撤掉之前的失败记录
    } catch (e) {
      // 预热失败不影响任何功能；但**记住它**，别让下次启动再拿别人陪它等一遍。
      //
      // 例外：**客户端自己中断**的不算（应用正在关、页面正在刷新）——
      // 那种"失败"跟这台库能不能连毫无关系。真机上就踩过：反复重启应用做验证，
      // 每次都在预热飞到一半时把页面杀掉，于是最好用的那条连接被记成"连不上"、
      // 之后 30 分钟每次启动都被跳过，等于把预热关掉了。
      const aborted = e && (e.name === 'AbortError' || e.code === 'ERR_CANCELED')
      if (!aborted) markUnreachable(cid)
    }
  }
}

/**
 * MCP 配置片段。`dbmind-mcp` 是仓库里**真实存在**的 stdio MCP 服务（`crates/dbmind-mcp`），
 * 默认只读。这里给的是可直接复制的最小示例 —— 路径换成自己的安装位置即可
 * （与 dbmind-web 同一个目录）。
 */
const mcpSnippet = computed(() => [
  '{',
  '  "mcpServers": {',
  '    "dbmind": {',
  t('mv.mcpCommandLine'),
  '    }',
  '  }',
  '}',
].join('\n'))
const copyMcp = async () => {
  try {
    await navigator.clipboard.writeText(mcpSnippet.value)
    ElMessage.success(t('mv.mcpCopied'))
  } catch {
    ElMessage.warning(t('mv.copyManually'))
  }
}

// ====== 欢迎页的「最近查询」======
// 数据来自**内核原生接口** `/api/dbmind/history`（上游那层没有这个端点）。
// 只在欢迎页用：一行一条，点一下把那句 SQL 开成新脚本 —— 比让用户自己去翻历史省一步。
const recentHistory = ref([])
// ====== 启动后静默预热：把"第一次建连"的几秒提前到用户还没点的时候 ======
//
// 为什么值得做（实测数据）：同一接口连测三次是 **5089ms → 86ms → 91ms**、
// **10074ms → 215ms → 210ms** —— 那几秒全是 **Java 宿主冷启动 + 首次建连** 的
// 一次性成本，跟 SQL 本身无关。
//
// 为什么一次就够：JDBC 宿主是**一个进程服务所有关系型连接**。实测把 4 个不同库
// 逐个点一遍：`265 / 255 / 271 / 231 ms`，而 java 进程数**始终是 1** ——
// 也就是说点着它一次，MySQL / Doris / ClickHouse / SQL Server / PG / Oracle… 就全热了。
//
// 所以这里只发**一个**请求，不再逐个连接预热（那是白花钱：4 个宿主各要一个 JVM）。
// 目标取「上一次用过的连接」，覆盖绝大多数场景 —— 用户下一步几乎总是点它。
// 失败一律忽略：预热只是让第一次变快，不该影响任何功能。
const warmUpBeforeFirstClick = async () => {
  try {
    const remembered = sessionStorage.getItem('dbmind.currentConnId') || ''
    const target = allConnections.value.find(c => String(c.id) === remembered)
      || allConnections.value[0]
    if (!target) return
    if (isNoSqlType(target.type)) {
      await noSqlDatabases(target.id)
      return
    }
    // Oracle / DM：树上的「库」层是**隐含前缀**，而它们的 `/databases` 根本不建连
    //（服务名是连接配置里推导出来的，实测 6ms 返回 —— 哪怕库已经连不上）。
    // 所以对这类类型，预热必须直接打它展开时真正要打的那个接口：**模式清单**。
    // 不这么改的话，启动时的预热对 Oracle 完全是空转，用户第一次点开仍然要付
    // 「Java 宿主冷启 + Oracle 建连 ~2.4 秒」，这就是"只有 Oracle 慢"的由来。
    if (hideDbLevelOf(target.type)) {
      const dbs = await listDatabases(target.id)
      const arr = (Array.isArray(dbs) ? dbs : []).filter((d) => String(d) !== NO_DEFAULT_DB)
      const db = arr[0] || String(target.database || '')
      if (db) {
        try {
          const schemas = await listSchemas(target.id, db)
          // 顺手进持久缓存：下次（含重启桌面版）展开就是现成的
          if (Array.isArray(schemas) && schemas.length) writeSchemaCache(schemaCacheKeyOf(target.id, db), schemas)
        } catch { /* 预热失败无所谓：用户点开时照常按真实路径加载 */ }
      }
      return
    }
    // 用**本次返回**的库列表挑目标，而不是 dbsByConn：那是 lazyLoad 才会写的缓存，
    // 非刷新的新启动里它还是空的 —— 拿它取库名会挑到空字符串，会话就白预热了（踩过）。
    const dbs = await listDatabases(target.id)
    const dbsArr = Array.isArray(dbs) ? dbs : []
    // 再往前一步：把「上次展开过的那个库」的会话也建好。
    //
    // 为什么值得多发这一个请求：实测把宿主预热起来之后，开一个**新库**仍要 4959ms，
    // 而本机 SQL Server 只要 100~600ms —— 宿主已热、Java 侧也没有连接池、会话也不回收，
    // 所以那 5 秒只能出在**新建一条 TCP 连接**上（最像服务端反向 DNS 解析超时）。
    // 客户端改不了服务端，但可以**提前付掉**；而会话建好后不会再被回收（宿主无闲置回收），
    // 于是用户点开那一刻就是现成的。
    //
    // 顺手把表清单写进缓存：这一个请求本来就要跑，不填缓存就白跑了。
    // 跳过系统库：`information_schema` / `mysql` / `sys` 这些用户根本不会点，
    // 而且查它们本身很慢（实测 `information_schema` 的 /tables 要 10 秒）——
    // 拿它当预热目标等于把预算花在最没用的地方。
    const SYSTEM_DBS = ['information_schema', 'performance_schema', 'mysql', 'sys', '__internal_schema', '(default)']
    const usable = dbsArr.filter(d => d && !SYSTEM_DBS.includes(String(d).toLowerCase()))
    const rememberedDb = currentDbByConn.value[target.id]
    const pick = (rememberedDb && usable.includes(rememberedDb)) ? rememberedDb : (usable[0] || '')
    if (pick) {
      try {
        const tables = await listTables(target.id, pick)
        if (Array.isArray(tables)) writeSchemaCache('tables:' + target.id + ':' + pick, tables)
      } catch { /* 预热失败无所谓：用户点开时照常按真实路径加载 */ }
    }
  } catch { /* 预热失败：用户点开时照常按真实路径加载 */ }
}

/** 欢迎页的「最近查询」：首次进来就取一次（失败无所谓，那块会显示一句说明） */
const loadHistory = async () => {
  try {
    // 底部「近 7 天趋势 / 失败查询」：**优先用后端按天聚合**（`queryTrend`，数据来自持久化的
    // query_history，不受条数截断影响）；listHistory(200) 只在新内核拿不到趋势时才当兜底。
    //
    // 以前这两条 listHistory 是**无条件**并发发出去的：每次首屏都白拉一份 12KB 的 200 条
    // （而正常路径根本不用它），后端还要多跑一次全表倒序查询。现在按需补。
    const [rows, agg] = await Promise.all([
      listHistory(8),
      queryTrend(7).catch(() => null)
    ])
    // 6 条（用户要求）：原先 4 条是怕首页出现滚动条，实测右侧「MCP 服务」卡片比它高，
    // 6 条正好把两栏拉齐，还多给两条历史 —— 取数已经拿了 8 条，不用改请求
    recentHistory.value = (Array.isArray(rows) ? rows : []).slice(0, 6)
    trendAgg.value = Array.isArray(agg?.items) ? agg.items : []
    if (trendAgg.value.length) {
      trendHistory.value = [] // 有聚合就不需要那 200 条原始记录
    } else {
      // 老内核没有 /history/trend：退回「数最近 200 条」的原口径（这时才多付一次请求）
      const many = await listHistory(200).catch(() => [])
      trendHistory.value = Array.isArray(many) ? many : []
    }
  } catch {
    // 拿不到历史不影响欢迎页的其它内容（新库本来就没有历史）
    recentHistory.value = []
    trendHistory.value = []
    trendAgg.value = []
  }
}

/** 近 7 天趋势 / 失败查询的数据源（比「最近查询」的 6 条多） */
const trendHistory = ref([])
/** 后端按天聚合的趋势（优选；空数组 = 拿不到，退回 trendHistory 兜底） */
const trendAgg = ref([])

/** 近 7 天每天的执行量：按自然日分桶，没有记录的天也占位（柱高 0），图才是连续的一周 */
const trendDays = computed(() => {
  const now = new Date()
  /** 本地自然日 → `YYYY-MM-DD`（与后端 `substr(created_at,1,10)` 的口径一致，都按本地时区） */
  const dayKey = (d) =>
    `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`
  const days = []
  for (let i = 6; i >= 0; i--) {
    const d = new Date(now.getFullYear(), now.getMonth(), now.getDate() - i)
    days.push({ key: dayKey(d), label: (d.getMonth() + 1) + '/' + d.getDate(), count: 0, fails: 0 })
  }
  // ① 后端按天聚合优先：它数的是**持久化的全部历史**，不受"只取 200 条"的截断影响
  //    （原先正是这个截断让图退化成"只剩最近两三天"，看着像趋势没持久化）
  const agg = Array.isArray(trendAgg.value) ? trendAgg.value : []
  if (agg.length) {
    const byKey = new Map(days.map((d, i) => [d.key, i]))
    for (const it of agg) {
      const i = byKey.get(String(it.day))
      if (i === undefined) continue
      const ok = Number(it.ok || 0)
      const fail = Number(it.fail || 0)
      days[i].count = ok + fail
      days[i].fails = fail
    }
    return days
  }
  // ② 兜底（老内核没有那个端点）：按原来的口径数最近 200 条历史
  const list = Array.isArray(trendHistory.value) ? trendHistory.value : []
  const byKey = new Map(days.map((d, i) => [d.key, i]))
  for (const h of list) {
    const t = h.createdAt ? new Date(h.createdAt) : null
    if (!t || isNaN(t.getTime())) continue
    const i = byKey.get(dayKey(t))
    if (i === undefined) continue
    days[i].count++
    if (h.status !== 'ok') days[i].fails++
  }
  return days
})

const trendMax = computed(() => Math.max(1, ...trendDays.value.map(d => d.count)))
/** 柱高：按当日量归一到 0-56px；0 条也给 2px 的基线，表示「这天没查」而不是「缺数据」 */
/** 柱高：按当日量归一到 0-72px。0 不画（v-if 拦在模板层）—— 灰槽本身就表示「没查」，
 *  之前给 0 也画 2px 基线，结果没查询的天也冒出蓝红各一小条，自相矛盾（真机踩过）。 */
const barHeight = (n) => Math.max(4, Math.round((n / trendMax.value) * 72)) + 'px'

/**
 * 清空查询历史。
 *
 * 为什么是**整体清空**而不是按条删：后端只有一个清空接口，且历史表里没有「来源」字段 ——
 * 早期（没有 `internal` 标记时）写进去的那些元数据查询，事后无法可靠地识别出来。
 * 既然如此就把话说在前面：确认框里明确写"全部 N 条、不能只删一条"。
 */
const onClearHistory = async () => {
  const total = recentHistory.value.length
  if (!total) return
  try {
    await ElMessageBox.confirm(
      t('empty.clearHistoryBody', { n: total }),
      t('empty.clearHistoryTitle'),
      {
        type: 'warning',
        confirmButtonText: t('common.delete'),
        cancelButtonText: t('common.cancel'),
        closeOnClickModal: false,
        closeOnPressEscape: false
      }
    )
  } catch {
    return // 用户取消
  }
  try {
    await clearHistory()
    recentHistory.value = []
    ElMessage.success(t('empty.clearHistoryDone'))
  } catch (e) {
    ElMessage.error(t('empty.clearHistoryFailed', { detail: errMsg(e, t('common.unknownError')) }))
  }
}
/**
 * 把一条历史记录解析成**当前真实存在**的连接。
 *
 * 历史里的 connectionId 可能是过期的：连接被删掉再重建就会换一个 id。
 * （实测 history 里全是 conn_18d6785349655d340046，而当前连接是 conn_18d6784ecfbc68280041 ——
 * 前缀一模一样、后缀不同，就是同一条连接重建后的新 id。）
 * 于是点一下「最近查询」就报「连接不存在或类型未知」，连接下拉还会显示一串原始 id
 * （el-select 找不到匹配选项时就会把原始值当文本显示）。
 * 好在历史里带着 connectionName，形如「192.168.2.216 ▸ test」（**连接名 ▸ 库名**），
 * 按名字再兜一次底，就能找回真正的那条连接。
 */
const resolveHistoryConn = (h) => {
  const list = allConnections.value || []
  const byId = list.find(c => String(c.id) === String(h?.connectionId || ''))
  if (byId) return byId
  const name = String(h?.connectionName || '').split('▸')[0].trim()
  if (!name) return null
  return list.find(c => String(c.name || '').trim() === name) || null
}
/** 历史里的库名：connectionName 的「▸」后半段（可能为空） */
const historyDatabase = (h) => String(h?.connectionName || '').split('▸')[1]?.trim() || ''

/** 点一条历史：先切到它所属的连接，再把 SQL 开成新脚本（这样库上下文才对得上） */
const openHistoryItem = async (h) => {
  if (!h?.sql) return
  // 连接列表可能还没到手（首次进首页就点历史）：先补一次，否则会把"还没加载"误判成"连接不存在"
  if (!allConnections.value.length) await loadAllConnections()
  const c = resolveHistoryConn(h)
  if (!c) {
    // 实在找不到就别把失效 id 塞进页签 —— 那会一路报「连接不存在或类型未知」。
    // 用当前连接打开（没有当前连接就留空，由用户在脚本页自行选择），并说明原因。
    ElMessage.warning(t('mv.historyConnGone'))
    newQueryTab({ initialSql: h.sql })
    return
  }
  const connId = String(c.id)
  try {
    if (connId !== String(currentConnId.value || '')) await selectConn(connId)
  } catch {
    // 连接打不开也照样把 SQL 摆出来：用户至少能看到那句是什么、错在哪
  }
  newQueryTab({ connId, database: historyDatabase(h) || undefined, initialSql: h.sql })
}
/** 历史时间 → 今天显示 HH:MM，更早显示 MM-DD（一串 ISO 时间戳没人愿意读） */
const clockText = (iso) => {
  if (!iso) return ''
  const d = new Date(iso)
  if (isNaN(d.getTime())) return ''
  const p = (n) => String(n).padStart(2, '0')
  return d.toDateString() === new Date().toDateString()
    ? `${p(d.getHours())}:${p(d.getMinutes())}`
    : `${p(d.getMonth() + 1)}-${p(d.getDate())}`
}
// 回到欢迎页时刷新一次：刚跑过的 SQL 应该立刻出现在「最近查询」里
watch(() => tabs.value.length, (n) => { if (n === 0) loadHistory() })

// 打开新建/编辑连接弹窗（initialEnv/initialType 仅在新建时生效）
const openConnDialog = (c, initialEnv, initialType, focus) => {
  editingConn.value = c || null
  connDialogInitialEnv.value = initialEnv || ''
  connDialogInitialType.value = initialType || ''
  connDialogFocus.value = focus || ''
  connDialogVisible.value = true
}
const connDialogInitialEnv = ref('')
const connDialogInitialType = ref('')
// 数据源弹窗的「直达项」：从安全拦截通知的按钮点过来时，告诉弹窗直接停在「只读」那一项
// （见 ConnectionDialog 的 focus 属性：切到「高级」页签 + 滚进视野 + 闪一下）
const connDialogFocus = ref('')

// 新建连接：先弹数据源选择器，选择后再进入连接表单
const openNewConn = (env) => {
  dsPickerEnv.value = env || ''
  dsPickerVisible.value = true
}
const onDsSelected = (type) => {
  dsPickerVisible.value = false
  openConnDialog(null, dsPickerEnv.value, type)
}
// ====== 树右键菜单操作 ======
const treeCtxNewConn = (env) => { closeTreeCtxMenu(); openNewConn(env || customFolders.value[0] || '') }

// ====== 连接配置导入 / 导出 / 批量管理（三个弹窗，见 common/ 下同名组件）======
// 导出：选哪些连接、要不要连口令一起导出，都在弹窗里定（口令只有内核有，前端从来拿不到）
const exportConnsVisible = ref(false)
const exportConnsPreset = ref([])
/** 打开导出弹窗；`presetIds` 为空 = 全选（多选浮条/管理弹窗会带上各自的勾选） */
const openExportConns = (presetIds) => {
  exportConnsPreset.value = (presetIds || []).filter(Boolean)
  exportConnsVisible.value = true
}
const exportConns = (env) => {
  closeTreeCtxMenu()
  const preset = env
    ? allConnections.value.filter(c => (c.env || c.group) === env).map(c => c.id)
    : []
  if (env && !preset.length) {
    ElMessage.warning(t('mv.groupNoConns', { env }))
    return
  }
  openExportConns(preset)
}
// 导入：DBMind(.dbm) / Navicat(.ncx) / DBeaver(.dbp，zip) 三种文件都能进，解析完先给预览再落库
const importConnsVisible = ref(false)
const importConnsGroup = ref('')
const importConns = (env) => {
  closeTreeCtxMenu()
  importConnsGroup.value = env || ''
  importConnsVisible.value = true
}
const connManagerVisible = ref(false)
const openConnManager = () => {
  closeTreeCtxMenu()
  connManagerVisible.value = true
}
/** 导入 / 批量删除之后：重载连接 + 重建树（与 onConnSaved 同一条刷新链路） */
const onConnsImported = async () => {
  await loadAllConnections()
  await buildTree()
}
// ====== 树内直接重命名分组（就地改，不弹窗）======
// 有两处存储要一起改：
// 1) 该分组下所有连接的 group（连接是靠它归属分组的）
// 2) 后端「纯分组」（还没有任何连接的分组，存 app_settings 的 ui.folders）
// 少改任何一处，都会出现「名字改了、连接没跟过去」或「旧名字又冒出来」。
const renamingKey = ref('')
const renameDraft = ref('')
const startRenameGroup = async (env) => {
  closeTreeCtxMenu()
  renamingKey.value = env
  // 多级目录：env 是全路径（`公司资源/研发`），输入框只放**尾段** ——
  // 用户改的是这一级的名字，父级路径保持不动
  renameDraft.value = env.includes('/') ? env.slice(env.lastIndexOf('/') + 1) : env
  await nextTick()
  // el-input 在树节点的 v-for 里，组件 ref 不好定位；直接拿 DOM 兜底，聚焦并全选原名
  const input = document.querySelector('.tree-rename-input input')
  if (input) {
    input.focus()
    input.select()
  }
}
const cancelRenameGroup = () => {
  renamingKey.value = ''
  renameDraft.value = ''
}
const commitRenameGroup = async () => {
  const from = renamingKey.value
  if (!from) return
  const to = String(renameDraft.value || '').trim()
  // 先退出改名态：@blur 会再触发一次，靠这个提前 return 掉，避免提交两遍
  renamingKey.value = ''
  if (!to || to === from) return
  if (to.includes('/')) return ElMessage.warning(t('mv.groupNameTooLong', { n: 20 }))
  if (to.length > 20) return ElMessage.warning(t('mv.groupNameTooLong', { n: 20 }))
  // 多级目录：renameDraft 是**尾段**新名，拼回父路径得到完整新路径
  const idx = from.lastIndexOf('/')
  const parent = idx > 0 ? from.slice(0, idx) : ''
  const newPath = parent ? parent + '/' + to : to
  if (newPath !== from && (customFolders.value.includes(newPath) || PREDEF_ENVS.includes(newPath))) {
    return ElMessage.warning(t('mv.groupNameExists', { name: newPath }))
  }
  try {
    // **级联改名**：不仅这个目录本身，它的**所有子目录**（group 以 `from/` 开头）都要跟上，
    // 否则改父名后子目录的路径前缀就断了，树会散架
    const targets = allConnections.value.filter(c => {
      const g = c.group || ''
      return g === from || g.startsWith(from + '/')
    })
    for (const c of targets) {
      const g = c.group || ''
      await saveConnection({ ...c, group: newPath + g.slice(from.length) })
    }
    for (let i = 0; i < pureFolders.value.length; i++) {
      const f = pureFolders.value[i] || ''
      if (f === from || f.startsWith(from + '/')) pureFolders.value[i] = newPath + f.slice(from.length)
    }
    await savePureFolders()
    folderRefresh.value++
    await loadAllConnections()
    await buildTree()
    ElMessage.success(t('mv.renamedGroups', { name: newPath })
    + (targets.length ? t('mv.renamedGroupsConns', { n: targets.length }) : ''))
  } catch (e) {
    ElMessage.error(t('mv.renameFailed', { detail: (e?.message || e?.toString?.() || t('common.unknownError')) }))
  }
}

// 兼容 FolderDialogs 的创建回调（那个弹窗现在只是"想手输名字"时的备用入口）：
// 主路径已改为「直接建默认名 + 就地改名」，不再走弹窗 —— 但回调保留，免得挂空。
const onFolderCreated = async (name) => {
  folderRefresh.value++
  await buildTree()
  if (name) ElMessage.success(t('mv.groupCreated', { name }))
}

// 新建分组：**不再弹窗问名字**，直接建一个默认名并立刻进入改名态（光标落在名字上，直接输入即可）。
// **多级目录**：env 现在可能是路径（`公司资源/研发`）—— 在它下面新建 = 建子目录，
// 新路径 = `父路径/默认名`，树上嵌套渲染（无限级）。
// 取消置顶：从置顶列表里摘掉，回到普通分组的位置（其余分组的相对顺序不变）
const treeCtxUnpinFolder = async (env) => {
  closeTreeCtxMenu()
  if (!env) return
  try {
    await unpinFolder(env)
    folderRefresh.value++
    await buildTree()
    ElMessage.success(t('mv.unpinnedGroup', { name: env.split('/').pop() }))
  } catch (e) {
    ElMessage.error(t('mv.pinFailed', { detail: (e && e.message) ? e.message : String(e) }))
  }
}

// 置顶分组：把该分组挪到所有自定义分组最前，并持久化（ui.folderPins）。
const treeCtxPinFolder = async (env) => {
  closeTreeCtxMenu()
  if (!env) return
  if (customFolders.value[0] === env) return
  try {
    await pinFolder(env)
    folderRefresh.value++
    await buildTree()
    ElMessage.success(t('mv.pinnedGroup', { name: env.split('/').pop() }))
  } catch (e) {
    ElMessage.error(t('mv.pinFailed', { detail: (e && e.message) ? e.message : String(e) }))
  }
}

const treeCtxNewFolder = async (env) => {
  closeTreeCtxMenu()
  const base = env ? env + '/' + t('mv.newGroup') : t('mv.newGroup')
  let name = base
  let n = 2
  while (customFolders.value.includes(name) || PREDEF_ENVS.includes(name)) {
    name = base + n
    n++
  }
  try {
    await addPureFolder(name)
    folderRefresh.value++
    await buildTree()
    await startRenameGroup(name)
  } catch (e) {
    ElMessage.error(t('mv.createGroupFailed', { detail: (e?.message || e?.toString?.() || t('common.unknownError')) }))
  }
}

const treeCtxRenameFolder = (env) => {
  closeTreeCtxMenu()
  if (!env) return
  // 改走**树内联改名**（多级路径级联在 commitRenameGroup 里统一处理）；
  // 旧的弹窗改名不认识路径（改了父名子目录会散），不能再用
  startRenameGroup(env)
}
// 重命名分组（连接环境改写 / 目录落盘在 FolderDialogs.vue，成功后刷新连接列表与树）
const onFolderRenamed = async ({ old, new: renamed }) => {
  folderRefresh.value++
  await loadAllConnections()
  await buildTree()
  ElMessage.success(t('mv.groupRenamed', { old: envLabel(old), new: renamed }))
}

/** 删掉一条连接后要清掉的本地状态：库缓存、当前库、错误标记、它的表页签 */
const purgeConnCache = (connId) => {
  const sid = String(connId)
  delete dbsByConn.value[sid]
  delete currentDbByConn.value[sid]
  // catalog 层与「刚预热过」的记账也一并丢掉：不清的话，删掉连接后这两份表只增不减，
  // 而 id 被复用的新连接会读到上一条的 catalog 清单。
  delete catalogsByConn.value[sid]
  prefetchWarmAt.delete(sid)
  connErrorSet.value.delete(sid)
  closeTabsOfConn(sid)
}

/** 删除/批量删除之后，把"当前连接"落到还活着的连接上（原来的被删掉时切到第一条） */
const settleCurrentConn = () => {
  const remaining = allConnections.value
  if (!remaining.length) {
    conn.value = null
    currentConnId.value = null
    sessionStorage.removeItem('dbmind.currentConnId')
    return
  }
  if (remaining.some(x => String(x.id) === String(currentConnId.value))) return
  const next = remaining[0]
  const nid = String(next.id)
  conn.value = next
  currentConnId.value = nid
  sessionStorage.setItem('dbmind.currentConnId', nid)
  dbs.value = dbsByConn.value[nid] || []
  currentDb.value = currentDbByConn.value[nid] || ''
}

/**
 * 删除分组 = **把组里的东西一起删掉**（用户口径：分组要能真删掉，不能删完还挂在那儿）。
 *
 * 删两样：
 *   1. 组内**所有数据源**（含子分组里的）—— 真删连接，不是把它们的 group 清空
 *   2. 该分组 + 它的所有子分组（纯目录）
 *
 * 为什么不能只清 group：没有分组的连接会被后端补上默认分组名「未分组」（shape.rs 的
 * DEFAULT_ENVIRONMENT，这里同名常量 DEFAULT_GROUP）—— 于是"清空分组"等于把这些连接
 * 原样塞回那个分组节点里，看着就是"删了没用、还在"。只有把连接删掉节点才会消失。
 */
const treeCtxDeleteFolder = async (env) => {
  closeTreeCtxMenu()
  if (!env) return
  const name = envLabel(env)
  const targets = allConnections.value.filter(c => {
    const g = c.group || ''
    return g === env || g.startsWith(env + '/')
  })
  const subFolders = pureFolders.value.filter(f => f !== env && f.startsWith(env + '/'))
  let body = t('mv.deleteGroupBody', { name, n: targets.length, m: subFolders.length })
  if (isDefaultGroup(env)) body += t('mv.deleteDefaultGroupWarn', { name })
  try {
    await ElMessageBox.confirm(body, t('mv.deleteGroupTitle'), {
      type: 'warning', confirmButtonText: t('common.delete'), cancelButtonText: t('common.cancel')
    })
  } catch { return }

  dangerBegin(t('mv.deleteGroupPhase', { name }), name, { message: t('mv.deleteSubmitted') })
  const failed = []
  let ok = 0
  for (const c of targets) {
    try {
      await deleteConnection(c.id)
      ok++
      purgeConnCache(c.id)
    } catch (e) { failed.push(c.name) }
  }
  // 目录：本级 + 所有子级一起从纯目录里摘掉
  pureFolders.value = pureFolders.value.filter(f => !(f === env || f.startsWith(env + '/')))
  await savePureFolders()
  folderRefresh.value++
  await loadAllConnections()
  await buildTree()
  settleCurrentConn()
  if (failed.length) {
    dangerFinish(false, t('mv.deleteGroupPartial', { ok, total: targets.length, names: failed.join('、') }))
    ElMessage.warning(t('mv.deleteGroupPartial', { ok, total: targets.length, names: failed.join('、') }))
  } else {
    dangerFinish(true, t('mv.groupDeleted', { name }))
    ElMessage.success(t('mv.groupDeleted', { name }))
  }
}

const treeCtxEditConn = async (connId, focus) => {
  closeTreeCtxMenu()
  // id 比较用 String() 两边裹一致：树节点给的是字符串、接口原值可能是数字，严格比较会"静默点不动"
  const c = allConnections.value.find(x => String(x.id) === String(connId))
  // **查不到也不要静默什么都不做**（用户报的"点了没反应"就是这种）：
  // 只带 id 交给弹窗，它会自己按 id 去后端拉详情（ConnectionDialog.initForm 已有这条路）。
  openConnDialog(c || { id: connId }, '', '', focus)
}
const treeCtxTestConn = async (connId) => {
  closeTreeCtxMenu()
  testing.value = true
  try {
    const res = await testConnectionById(connId)
    if (res.success) ElMessage.success(t('mv.connectOk', { version: (res.serverVersion || '') }))
    else ElMessage.error(t('mv.connectFailed', { detail: res.message }))
    } catch (e) { ElMessage.error(t('mv.testFailed', { detail: errMsg(e) })) }
  finally { testing.value = false }
}
const treeCtxDeleteConn = async (connId) => {
  closeTreeCtxMenu()
  const c = allConnections.value.find(x => String(x.id) === String(connId))
  if (!c) return
  try {
    await ElMessageBox.confirm(t('mv.deleteConnBody', { name: c.name }), t('mv.deleteConfirmTitle'), { type: 'warning' })
  } catch { return }
  // 单条删除也是"已交给后端"，没法中途取消；秒级的话窗口根本不会出现（延迟 400ms）
  dangerBegin(t('mv.deleteConnPhase', { name: c.name }), c.name, { message: t('mv.deleteSubmitted') })
  try {
    await deleteConnection(connId)
    ElMessage.success(t('mv.deleted'))
    // 清理该连接的状态缓存；页签也跟着关 —— 连接都删了，它的表页签留着也取不到数据
    purgeConnCache(connId)
    allConnections.value = allConnections.value.filter(x => x.id !== connId)
    await buildTree()
    // 删的是当前连接时静默切到第一条剩余连接（不展开树、不测试连接）
    settleCurrentConn()
    dangerFinish(true, t('mv.connDeleted', { name: c.name }))
  } catch (e) {
    dangerFinish(false, t('mv.deleteFailed', { detail: (e?.message || e) }))
    ElMessage.error(t('mv.deleteFailed', { detail: (e?.message || e) }))
  }
}

const treeCtxOpenConn = async (connId) => {
  closeTreeCtxMenu()
  await selectConn(connId)
}
// 真正关闭连接：清除该连接状态（图标变暗）、折叠树并清空子节点。
// 页签不跟着关 —— 关掉的只是连接，用户开着的表 / SQL 不该凭空消失（页签只认自己的 ×）
const closeConnection = (connId) => {
  const sid = String(connId)
  // 顺带断掉内核连接池里这个类型的缓存会话：数据库侧改过权限/密码后，
  // 旧会话还带着旧的全局权限快照（MySQL 的全局权限变更只对新建连接生效），
  // 断开重连即可拿到新权限 —— 不必重启应用。失败无害（静默，下次会话照样能用）
  // 失败要留痕：内核里那条会话还在的话，数据库侧看到的就是「关了却没释放」。
  // 不弹窗（关连接是高频操作，后端重启时弹一次就够吵），但控制台必须有线索。
  disconnectSessions(connId).catch((e) => {
    console.warn('[conn] 内核会话断开失败（页签与树上状态已复位，数据库侧会话可能残留）：', connId, e?.message || e)
  })
  const wasCurrent = currentConnId.value === sid
  // 删除 dbsByConn 是必须的：否则 isConnOpen 仍为 true，图标不会变暗
  delete dbsByConn.value[sid]
  delete currentDbByConn.value[sid]
  // 「已打开」名单里属于这个连接的库/模式一并清掉：连接关了，就没有"打开着的库"可言
  const connPrefix = dbOpenKey(sid, '')
  const keptDbs = new Set()
  openedDbs.value.forEach((k) => { if (!k.startsWith(connPrefix)) keptDbs.add(k) })
  if (keptDbs.size !== openedDbs.value.size) openedDbs.value = keptDbs
  // 清理错误标记与"刚确认过"的时间，允许下次重新打开时正常提示与校验
  connErrorSet.value.delete(sid)
  connAliveAt.delete(sid)
  // catalog 层同理：关掉连接 = 下次重连时重新探测（用户可能刚 DROP/CREATE 过 CATALOG）
  delete catalogsByConn.value[sid]
  prefetchWarmAt.delete(sid)
  // 折叠树并清除子节点数据（下次展开会重新连接加载）
  const node = treeRef.value?.getNode('conn:' + connId)
  if (node) {
    node.expanded = false
    node.loaded = false
    node.childNodes = []
    if (node.data) node.data.children = []
  }
  if (wasCurrent) {
    conn.value = null
    currentConnId.value = null
    currentDb.value = ''
    dbs.value = []
    sessionStorage.removeItem('dbmind.currentConnId')
  }
}
const treeCtxCloseConn = async (connId) => {
  closeTreeCtxMenu()
  const sid = String(connId)
  // 「关不掉」的真相：isConnOpen 认页签 —— 只要有脚本占着这个连接，
  // 树上的图标就永远亮着，看起来就是"关了没反应"。
  // 所以关闭连接前先把占用的页签摆上台面：未保存的走「保存 / 不保存 / 取消」三态
  //（口径、按钮文案与关窗时完全一致），用户选完再关页签 + 关连接。
  const owned = tabs.value.filter(t => !isGlobalTab(t) && String(t.connId || '') === sid)
  if (!owned.length) return closeConnection(sid)
  const dirty = owned.filter(t => t.type === 'sql' && t.dirty)
  if (!dirty.length) {
    // 都已保存：只需确认"有 N 个脚本页签会一并关闭"
    const names = owned.map(tb => t('common.quoted', { name: tabLabel(tb) })).join(t('common.listSep'))
    try {
      await ElMessageBox.confirm(t('mv.closeConnTabs', { n: owned.length, names }), t('mv.closeConnTitle'), {
        type: 'info',
        confirmButtonText: t('mv.closeConnOk'),
        cancelButtonText: t('common.cancel'),
        closeOnClickModal: false
      })
    } catch { return }
    closeTabsOfConn(sid)
    closeConnection(sid)
    return
  }
  const names = dirty.map(tb => t('common.quoted', { name: tabLabel(tb) })).join(t('common.listSep'))
  const head = dirty.length === 1
    ? t('mv.oneDirty', { names })
    : t('mv.manyDirty', { n: dirty.length, names })
  let action
  try {
    await ElMessageBox.confirm(t('mv.closeAsk', { head }), t('mv.unsavedTitle'), {
      type: 'warning',
      confirmButtonText: t('mv.saveAndClose'),
      cancelButtonText: t('mv.dontSave'),
      distinguishCancelAndClose: true,
      showClose: true,
      closeOnClickModal: false
    })
    action = 'save'
  } catch (e) {
    // cancel = 点「不保存」→ 弃用改动继续关；close = 点 X / ESC → 取消，连接保持打开
    action = e === 'cancel' ? 'discard' : 'cancel'
  }
  if (action === 'cancel') return
  if (action === 'save') {
    // 与 winClose 同款：逐个走页签保存，任何一个没保存成就中断（并把它切到前台）
    for (const tb of dirty) {
      let ok = true
      try { ok = sqlViewRefs[tb.id] ? await sqlViewRefs[tb.id].saveForClose() : true } catch { ok = false }
      if (ok === false) {
        activeTab.value = tb.id
        return
      }
    }
  }
  closeTabsOfConn(sid)
  closeConnection(sid)
}
// ====== 发送到 AI（连接 / 库 / 表 三类节点）======
/**
 * 把树里选中的对象**带着上下文**送进 AI 助手：切到对话页签并填好输入，**不自动发送** ——
 * 既不替用户花掉一次调用，也让他把问题补完整（这是 `AiPanel.openWith` 的既定约定）。
 *
 * <p>为什么把上下文写在文本里，而不是只靠面板自己的连接选择器：
 * 面板的默认选择跟的是**左侧树当前选中项**，而右键的节点可能不是当前选中项 ——
 * 只靠选择器会出现"我说的是 A 表、它按 B 库回答"。所以文本里显式带上连接 / 库 / 对象。
 */
const sendNodeToAi = async (data) => {
  // 两个菜单都关：表 / 视图 / 对象走 `.ctx-menu`，连接 / 库 / 分组走 `.tree-ctx-menu`
  closeTreeCtxMenu()
  closeCtxMenu()
  if (!data) return
  const conn = connFor(data.connId)
  const connLabelText = [conn?.name, conn?.type].filter(Boolean).join(' · ')
  const db = String(data.db || (data.kind === 'db' ? data.label : '') || '')
  const name = String(data.table || data.label || '')
  const ctx = []
  if (connLabelText) ctx.push(t('mv.ctxConn', { name: connLabelText }))
  if (db) ctx.push(t('mv.ctxDb', { name: db }))
  if (data.kind === 'table' || data.kind === 'view') ctx.push(t('mv.ctxObject', { name: (db ? db + '.' : '') + name }))
  const head = ctx.length ? ctx.join('，') + '\n' : ''
  const ask = {
    table: t('mv.aiAskTable', { name: (db ? db + '.' : '') + name }),
    view: t('mv.aiAskView', { name: (db ? db + '.' : '') + name }),
    db: t('mv.aiAskDb', { name: db }),
    conn: t('mv.aiAskConn', { name: (conn?.name || name) })
  }[data.kind] || t('mv.aiAskGeneric', { name })
  // ① 把「当前连接 / 当前库」切到**右键那个对象所在的库**，再开面板。
  //    AI 面板的上下文默认跟随"左侧当前选中项"（`:conn` / `:database`）——
  //    不切的话会出现"问题里写着 dify、下面下拉却是 test"这种自相矛盾（实测抓到的一幕）。
  //    口径与单击库节点完全一致（见 onNodeClick 里同一段注释）。
  if (db) {
    const connChanged = !!data.connId && String(data.connId) !== String(currentConnId.value)
    if (connChanged) ensureDbConn(data)
    const dbChanged = db !== currentDb.value
    if (dbChanged) setCurrentDb(db)
    if (connChanged || dbChanged) await refreshAllTables()
  }
  // ② 开的是**中央工作区页签**（`ai:studio`），不是右侧窄面板：
  //    「分析这张表 / 这个库」是要一块大地方看结果的场景；右侧窄栏留给 Ctrl/⌘+K 的"边看数据边问"。
  //    seq 自增 → 同一张表连点两次也会重新填一次（只比文本的话第二次不响应）。
  // `table` 一并带过去：面板的上下文标签会显示到「表」这一级
  // （只到库的话，面板写着 dify、问题里说的却是 dify.orders，等于又缺一层）
  const tableForCtx = (data.kind === 'table' || data.kind === 'view') ? name : ''
  pendingAi.value = { seq: (pendingAi.value?.seq || 0) + 1, text: head + ask, table: tableForCtx }
  toggleAi()
}

// ====== 多选节点批量操作（Ctrl / ⌘ + 单击进入多选）======
// 为什么要有：连接 / 表一多，"连开几条连接""把这几条导出""删掉这几条"都得一条条点。
// 只认 Ctrl/⌘ + 单击，**不改"普通单击 = 打开对象"** 这个已经用熟的手感。
const multiSel = ref([])
const batchBusy = ref(false)
const isMultiSelected = (data) => multiSel.value.some(d => d.id === data?.id)
const toggleMultiSelect = (data) => {
  if (!data?.id) return
  const i = multiSel.value.findIndex(d => d.id === data.id)
  if (i >= 0) multiSel.value.splice(i, 1)
  else multiSel.value.push(data)
}
const clearMultiSelect = () => { multiSel.value = [] }

/** 多选下「打开」的语义 = 双击打开那一套（叶子开预览、连接去连接、库切库） */
const openOneNode = async (data) => {
  if (data.kind === 'conn') await selectConn(data.connId)
  else if (data.kind === 'table' || data.kind === 'view') await openTable(data)
  else if (data.kind === 'collection') openNoSql(data)
  else if (data.kind === 'db' && data.connType === 'REDIS') openRedisDb(data)
  else if (data.kind === 'db' || data.kind === 'schema') {
    // 切库那套（与 onNodeClick 同一口径）：先切连接、再切库、然后重拉表清单
    const connChanged = !!data.connId && String(data.connId) !== String(currentConnId.value)
    if (connChanged) ensureDbConn(data)
    const dbChanged = data.db !== currentDb.value
    if (dbChanged) setCurrentDb(data.db)
    // 多选「打开」= 真正展开这几个库（展开即登记为已打开，互不顶掉）
    expandNode(data.id)
    if (connChanged || dbChanged) await refreshAllTables()
  } else if (data.kind === 'script') openScript(data)
  else if (['function', 'procedure', 'trigger', 'event'].includes(data.kind)) openObject(data, data.kind, data.label)
  else if (data.kind === 'user') openUserTab(data.objectName, { connId: data.connId, db: data.db })
}

const batchOpen = async () => {
  const picked = multiSel.value.slice()
  if (!picked.length) return
  batchBusy.value = true
  let ok = 0
  for (const d of picked) {
    try { await openOneNode(d); ok++ } catch { /* 单条失败不打断整批 */ }
  }
  batchBusy.value = false
  clearMultiSelect()
  ElMessage.success(t('mv.openedCount', { ok, total: picked.length }))
}

/** 导出：只导连接 —— 导出格式就是"连接配置包"，表数据不属于它。
 *  混选了别的节点时不假装能导，明确告诉用户只导了哪几条连接、跳过了几个。 */
const batchExport = () => {
  const pickedConns = multiSel.value.filter(d => d.kind === 'conn')
  const connsPicked = pickedConns
    .map(d => allConnections.value.find(c => String(c.id) === String(d.connId)))
    .filter(Boolean)
  if (!connsPicked.length) {
    ElMessage.warning(t('mv.exportOnlyConns'))
    return
  }
  // 交给导出弹窗：勾选已经在手，剩下的只有"要不要带口令"这一件事
  const skipped = multiSel.value.length - connsPicked.length
  openExportConns(connsPicked.map(c => c.id))
  if (skipped) ElMessage.info(t('mv.exportOnlyConns') + t('mv.exportSkipped', { n: skipped }))
  clearMultiSelect()
}

/** 删除：只删**连接**（表 / 库的删除是 DDL，属于危险操作，各走各的入口）。
 *  确认框**只弹一次** —— 每条都弹一次的话，批量就失去意义了。 */
const batchDelete = async () => {
  const picked = multiSel.value.filter(d => d.kind === 'conn')
  const ids = picked.map(d => String(d.connId))
  if (!ids.length) {
    ElMessage.warning(t('mv.batchDeleteOnlyConns'))
    return
  }
  const names = picked.map(d => d.label || d.name || d.connId).join(t('common.listSep'))
  try {
    await ElMessageBox.confirm(t('mv.batchDeleteBody', { n: ids.length, names }),
      t('mv.batchDeleteTitle'), { type: 'warning' })
  } catch { return }
  batchBusy.value = true
  // 批量：循环在**前端**，所以取消是真的停（这一点和单个 DDL 不同，要给取消按钮）
  dangerBegin(t('mv.batchDeletePhase'), t('mv.itemsUnit', { n: ids.length }), {
    cancellable: true,
    message: t('mv.batchDeleteNote')
  })
  let ok = 0
  for (const id of ids) {
    if (dangerCanceled.value) break
    const one = picked.find(d => String(d.connId) === id)
    const label = one?.label || one?.name || id
    dangerLog(t('mv.deletingItem', { name: label, i: ok + 1, n: ids.length }))
    try {
      await deleteConnection(id)
      delete dbsByConn.value[id]
      delete currentDbByConn.value[id]
      closeTabsOfConn(id)
      ok++
    } catch (e) { dangerLog(t('mv.failItemLong', { name: label, detail: errMsg(e) })) }
  }
  batchBusy.value = false
  clearMultiSelect()
  await loadAllConnections()
  // 当前连接被删掉了：清空右侧状态，别让界面停在一个已经不存在的连接上
  if (!allConnections.value.some(c => String(c.id) === String(currentConnId.value))) {
    conn.value = null
    currentConnId.value = null
    sessionStorage.removeItem('dbmind.currentConnId')
  }
  await buildTree()
  ElMessage.success(t('mv.deletedCount', { ok, total: ids.length }) + (dangerCanceled.value ? t('mv.deletedCountCanceled') : ''))
  dangerFinish(ok === ids.length || dangerCanceled.value,
    t('mv.deletedCount', { ok, total: ids.length }) + (dangerCanceled.value ? t('mv.deletedCountUserCanceled') : ''))
}

const treeCtxCopyConn = async (connId) => {
  closeTreeCtxMenu()
  try {
    const original = allConnections.value.find(x => String(x.id) === String(connId))
    if (!original) return
    // 口令不出服务端：复制动作由后端完成（前端只给一个新名字）
    await copyConnection(connId, t('mv.connCopyName', { name: (original.name || t('mv.conn')) }))
    await loadAllConnections()
    await buildTree()
    ElMessage.success(t('mv.connCopied'))
  } catch (e) {
    ElMessage.error(t('mv.copyConnFailed', { detail: (e?.message || e) }))
  }
}
const treeCtxNewDb = (connId) => {
  // 建库属于 DDL 写操作，走统一前置闸门（只读 / 生产保护）
  if (!guardWrite(connId, t('tree.menu.newDb'))) return
  closeTreeCtxMenu()
  const c = allConnections.value.find(x => String(x.id) === String(connId))
  newDbCtx.value = { connId, connType: c?.type || '' }
  newDbVisible.value = true
}
// 新建数据库（表单与建库 SQL 在 NewDbDialog.vue，创建成功后刷新该连接节点）
const onNewDbCreated = async (connId) => {
  // 刚建出来的库要能被看到：先丢掉该连接的持久结构缓存（库列表 + 各库表清单），
  // 否则重建节点时 lazyLoad 又会用旧缓存把「没有新库」的那份列表画回来
  invalidateSchemaCache(String(connId))
  const node = treeRef.value?.getNode('conn:' + connId)
  if (node) {
    node.loaded = false
    node.childNodes = []
    if (node.expanded) {
      node.expand(() => {})
    }
  }
  if (currentConnId.value === connId) {
    await refreshTree()
  }
}
const treeCtxNewQueryConn = async (connId) => {
  closeTreeCtxMenu()
  if (currentConnId.value !== connId) {
    await selectConn(connId)
  }
  newQueryTab({ connId: String(connId), database: currentDb.value })
}
const treeCtxRefreshConn = async (connId) => {
  closeTreeCtxMenu()
  // 先清掉这个连接的库列表缓存。不清的话，下面 `node.loaded = false` 触发的重新加载
  // 会**直接命中缓存**、把同一份旧列表原样画回来 —— 「刷新」变成一句空话，
  // 却还提示「已刷新」（实测踩过：MySQL 连接只显示一个 (default)，点刷新毫无变化）。
  delete dbsByConn.value[String(connId)]
  // 持久缓存（localStorage）那份也要清，且要连 `tables:` 一起清：
  // 「刷新连接」的语义是「这个连接下的东西我都要重看」，只清内存里那份等于没清。
  invalidateSchemaCache(String(connId))
  const node = treeRef.value?.getNode('conn:' + connId)
  if (node) {
    node.loaded = false
    node.childNodes = []
    if (node.expanded) {
      node.expand(() => {})
    }
  }
  if (currentConnId.value === connId) {
    await refreshTree()
  }
  ElMessage.success(t('mv.refreshed'))
}

// 「上次确认这条连接真的能用」的时间戳。TTL 只用来覆盖「刚连上 → 紧接着展开」这一瞬间
// （selectConn 成功后自己就会调 expandNode，没必要再问一次）；除此之外**每次展开都校验**，
// 网络断了就不能再展开 —— 「不管什么原因，连不上就不该打开」。
const connAliveAt = new Map()
const CONN_ALIVE_TTL = 3000
/**
 * 持久缓存里的库清单"有多新就不用再校准一次"（毫秒）。
 *
 * 缓存命中时的后台校准是为了纠错（库被新建/删除），但悬停预取刚写进去的那份本身就是
 * 后端刚回的 —— 紧接着再查一遍只会让"悬停 → 点开"这条主路径多一次建连级别的往返。
 */
const DB_CALIBRATE_MIN_AGE_MS = 10000

/** 连接确认不可用：收回「已打开」的派生状态（图标变暗、树收起），页签一律不动 */
const dropConnOpenState = (sid) => {
  connErrorSet.value.add(sid)
  delete dbsByConn.value[sid]
  delete currentDbByConn.value[sid]
  // catalog 层也是"打开过程"的派生物：连接都不可用了，下次重连必须重新探测
  delete catalogsByConn.value[sid]
  const prefix = dbOpenKey(sid, '')
  const kept = new Set()
  openedDbs.value.forEach((k) => { if (!k.startsWith(prefix)) kept.add(k) })
  if (kept.size !== openedDbs.value.size) openedDbs.value = kept
  connAliveAt.delete(sid)
  collapseNode('conn:' + sid)
}

/**
 * 已经打开过的连接再点开时，先确认它**现在**还连得上。
 *
 * 为什么必须有：`isConnOpen` 只表示「这次会话里成功打开过」（dbsByConn 里还留着库列表），
 * 网络断了它照样是 true —— 图标是亮的、点开直接走缓存展开、不发任何请求也不报错，
 * 用户看到的就是「明明连不上，界面还说开着，点了也没反应」。
 * 口径与 selectConn 一致：列库成功即连接可用（顺带把库列表换成最新的）。
 *
 * 返回值：`true` 可用 / `false` 不可用（已弹错误、已收状态）/ `null` 不知道（同一连接
 * 正在别处连接或校验中）—— 调用方对 `null` 应按"照常展开、错误由那一处负责报"处理。
 */
const recheckConn = async (sid) => {
  const key = String(sid)
  const c = allConnections.value.find(x => String(x.id) === key)
  // 连接已经不在了：明确不可用
  if (!c) return false
  // **正在连/正在验**：返回 null（"不知道"），而不是 false（"不可用"）。
  // 以前两者都返回 false，于是展开路径把"别处正在连"当成"连不上"直接放弃 ——
  // 用户点了箭头既没展开也没提示，看着就是"点了没反应"。
  if (connLoadingSet.value.has(key)) return null
  connLoadingSet.value.add(key)
  try {
    const dbList = await (isNoSqlType(c.type) ? noSqlDatabases(key) : listDatabases(key))
    const list = Array.isArray(dbList) ? dbList : []
    // 与 selectConn 同一套「软失败」识别：后端列不出库时 200 返回占位名，不能当成功。
    // 但**没有「库」这一层的类型**（Oracle / DM，见 hideDbLevelOf）除外：它们的库清单本来就只是
    // 一条**隐含前缀**，达梦的 JDBC URL 里连库名都可以不填 ⇒ 后端回占位名 `(default)` 是正常结果。
    // 按"空 = 连不上"判会把达梦节点永远挡在展开之外（真机：点箭头只弹「没有取到数据库」）。
    // 真正的可用性由随后的模式清单证明 —— dbOrSchemaNodes 拿不到模式会弹窗 + 收起节点。
    const usable = list.filter(db => isNoSqlType(c.type) || String(db) !== NO_DEFAULT_DB)
    if (!usable.length && !hideDbLevelOf(c.type)) {
      let why = ''
      try {
        const probe = await testConnectionById(c.id)
        why = probe?.message || ''
      } catch (e2) {
        why = errMsg(e2, '')
      }
      dropConnOpenState(key)
      showConnFail(why || t('mv.noDatabases'))
      return false
    }
    dbsByConn.value[key] = list
    connErrorSet.value.delete(key)
    connAliveAt.set(key, Date.now())
    return true
  } catch (e) {
    dropConnOpenState(key)
    showConnFail(errMsg(e, t('mv.connFailedCheck')))
    return false
  } finally {
    connLoadingSet.value.delete(key)
  }
}

// 打开指定连接：切换上下文并展开树（多连接并开，各自状态互不干扰）
const selectConn = async (id) => {
  if (!id) { conn.value = null; currentConnId.value = null; return }
  const c = allConnections.value.find(x => x.id === id)
  if (!c) return
  const connId = String(c.id)
  // 正在连接中，忽略重复点击
  if (connLoadingSet.value.has(connId)) return
  connLoadingSet.value.add(connId)
  const prevConnId = currentConnId.value
  const prevConn = conn.value
  // **连上之前不展开**：以前是"先展开、在节点里显示加载中、失败再收起"，结果是
  // 连不上时用户先看到一个展开的空节点（里面那行"加载中…"），然后再自己缩回去 ——
  // 看起来像点了两下。现在"正在连"只由**箭头位置的转圈**表达（见 isNodeLoading），
  // 节点保持收起；连上了再展开（见下面成功分支里的 expandNode）。
  saveConnState()
  conn.value = c
  currentConnId.value = connId
  sessionStorage.setItem('dbmind.currentConnId', connId)
  // 页签栏是全局的：换连接只换「当前库 / 库列表 / 树高亮」，页签原封不动
  dbs.value = dbsByConn.value[connId] || []
  // 同上：库里已经有该连接的库列表时先校验一遍缓存值，避免切回来的瞬间先显示一个失效的库名
  // （库列表还没加载过的情况交给 lazyLoad 里的校验处理）
  const cachedDb = currentDbByConn.value[connId] || ''
  currentDb.value = (dbs.value.length && !dbs.value.includes(cachedDb)) ? '' : cachedDb
  const rollback = () => {
    connErrorSet.value.add(connId)
    collapseNode('conn:' + c.id)
    // 只回收「展开缓存」这类派生状态，页签是用户自己开的东西，一律不动
    delete dbsByConn.value[connId]
    delete currentDbByConn.value[connId]
    if (prevConnId && prevConn) {
      conn.value = prevConn
      currentConnId.value = prevConnId
      dbs.value = dbsByConn.value[prevConnId] || []
      currentDb.value = currentDbByConn.value[prevConnId] || ''
      sessionStorage.setItem('dbmind.currentConnId', prevConnId)
    } else {
      conn.value = null
      currentConnId.value = null
      sessionStorage.removeItem('dbmind.currentConnId')
    }
  }
  try {
    // **不再单独"测试连接"**：直接用**列库**这一次真实请求当验证。
    //
    // 为什么：测试连接是一次独立往返，在有些服务器上要等 3~10 秒（本机实测 6.3 秒），
    // 紧接着还要第二次往返去列库 —— 两次等待叠在一起，就是"打开连接慢"的主因。
    // 列库本身就是一次真实的会话操作：成功即证明连接可用；失败就回滚并把错误如实说出来。
    // **3 秒内刚预热成功过**：那次列库就是一次真实的连通性验证，直接用它，
    // 不再叠第二次（悬停 → 点开是主路径，多一次就是多一次建连级别的等待）。
    // 只认"预热时间戳 + 缓存时间戳都够新"的那份，别拿过期快照冒充验证。
    const warmFresh = Date.now() - (prefetchWarmAt.get(connId) || 0) <= PREFETCH_TRUST_MS
    const warmHit = warmFresh ? readSchemaCache('dbs:' + connId) : null
    const trustWarm = warmHit && Array.isArray(warmHit.value)
      && Date.now() - (warmHit.cachedAt || 0) <= DB_CALIBRATE_MIN_AGE_MS
    const dbList = trustWarm
      ? warmHit.value
      : await (isNoSqlType(c.type) ? noSqlDatabases(connId) : listDatabases(connId))
    const list = Array.isArray(dbList) ? dbList : []
    // **必须自己识别"软失败"**：后端列不出库时**不报错**，而是 200 返回占位名
    // （`(default)` / 本地文件的 `main` 是真名，不能算失败）。不识别的话会把
    // "连不上"当成"连接成功"，还会写进一个空缓存 —— 那正是之前"展开了却没东西"的老毛病。
    // NoSQL 的 `(default)` 是能用的伪库（key/集合挂在它下面），所以对它不设这道闸。
    // 没有「库」这一层的类型（Oracle / DM，见 hideDbLevelOf）同理不设：达梦列不出「库」是常态
    //（连接串里的库名可以不填），它的健康由模式清单证明（dbOrSchemaNodes 失败会弹窗 + 收节点）。
    const usable = list.filter(db => isNoSqlType(c.type) || String(db) !== NO_DEFAULT_DB)
    if (!usable.length && !hideDbLevelOf(c.type)) {
      rollback()
      // 只有失败时才回头问一次"为什么"：正常路径省掉那次往返，失败路径仍要给出准确原因
      let why = ''
      try {
        const probe = await testConnectionById(c.id)
        why = probe?.message || ''
      } catch (e2) {
        why = errMsg(e2, '')
      }
      showConnFail(why || t('mv.noDatabases'))
      return
    }
    // 顺手落进缓存：下面 expandNode 触发的 lazyLoad 会直接命中它，不再重复请求一次
    dbsByConn.value[connId] = list
    // 校验"上次选中的库"是否还在（库可能已被删/改名）：不在就回退到连接配置里的库，
    // 都没有就不选任何库 —— 与 lazyLoad 里同一套口径，避免出现一个不存在的"当前库"。
    const cachedDb = currentDbByConn.value[connId]
    const configuredDb = String(c.database || '').trim()
    if (!cachedDb || !dbsByConn.value[connId].includes(cachedDb)) {
      currentDbByConn.value[connId] =
        (configuredDb && dbsByConn.value[connId].includes(configuredDb)) ? configuredDb : ''
    }
    if (String(currentConnId.value) === connId) {
      dbs.value = dbsByConn.value[connId]
      setCurrentDb(currentDbByConn.value[connId])
    }
    // 连接可用：清除之前的错误标记，展开该节点（列库的子节点走 lazyLoad 的缓存分支）
    connErrorSet.value.delete(connId)
    connAliveAt.set(connId, Date.now())
    // 连接成功才记「最近使用」——失败的不记，免得最近列表里全是连不上的
    recordRecentConnection(connId)
    await nextTick()
    expandNode('conn:' + c.id)
  } catch (e) {
    rollback()
    showConnFail(errMsg(e, t('mv.connFailedCheck')))
  } finally {
    connLoadingSet.value.delete(connId)
  }
}

// ConnectionDialog 保存回调
const onConnSaved = async (savedConn) => {
  connDialogVisible.value = false
  await loadAllConnections()
  const editedId = editingConn.value ? String(editingConn.value.id) : ''
  if (editedId) {
    // 编辑可能改了主机/端口/账号/默认库 ⇒ 前端这份结构缓存和已展开的节点描述的都是**旧目标**。
    // 不清掉的话，保存后看到的还是原来那套库和表，用户会以为"改了没生效"；
    // 更糟的是他继续点开库/表，界面拿旧清单画出来，看起来"配置改错了也能连"（其实是谁都没去连）。
    // 内核那边已经断掉旧会话，这里把节点置为"未加载"，下次展开就会按新配置真连一次。
    invalidateSchemaCache(editedId)
    delete dbsByConn.value[editedId]
    const node = treeRef.value?.getNode('conn:' + editedId)
    if (node) {
      node.loaded = false
      node.childNodes = []
      if (node.expanded) node.collapse()
    }
  }
  // 立即重建左侧树，保证新建/编辑后的数据源无需刷新页面即可显示在树中
  await buildTree()
  // 广播给**自己拉连接列表**的页签（用户管理等）：它们不在 MainView 的 connFor 响应式链上，
  // 不广播的话「改只读/改分组」后那些页签还是旧对象 —— 横幅、拦截判定全是旧值（用户实测）
  try { window.dispatchEvent(new CustomEvent('dbmind-conns-changed')) } catch { /* 非浏览器环境忽略 */ }
  if (editingConn.value) {
    // 编辑：当前连接改过就重新校验一次 —— 配置填错现在会**当场报错**，
    // 而不是继续用缓存会话"看起来还能用"（内核已在保存时丢弃旧会话）
    if (conn.value && editedId === String(conn.value.id)) {
      await selectConn(editedId)
    }
  } else {
    // 新建：展开新连接所在分组并自动选中，确保用户无需手动刷新/展开即可看到
    const created = savedConn || allConnections.value[allConnections.value.length - 1]
    if (created) {
      const envKey = 'env:' + (created.group || '')
      if (!defaultExpanded.value.includes(envKey)) {
        expandNode(envKey)
      }
      await selectConn(created.id)
      // 若新分组位于视口外，滚动到新连接所在节点
      try {
        const el = treeRef.value?.$el?.querySelector('.el-tree-node[data-key="conn:' + created.id + '"]')
        el?.scrollIntoView?.({ block: 'nearest' })
      } catch { /* 滚动失败不影响保存 */ }
    }
  }
}

// ====== 环境分组 / 树构建 ======
// （PREDEF_ENVS / ENV_ORDER_BASE / envLabel / envColor / envShort / envTitle 已统一收敛到 src/utils/envs.js）

// 读取某连接某库下保存的脚本（localStorage，按连接+库隔离）
const getDbScripts = (connId, db) => {
  try {
    const raw = localStorage.getItem(`dc_scripts:${connId}:${db}`)
    return raw ? JSON.parse(raw) : []
  } catch { return [] }
}

// 连接失败统一弹窗（selectConn 校验失败 / 树连接节点懒加载失败共用，避免 selectConn 已弹过后重复打扰）
// 与「无法加载」保持同一套关闭方式：右上角 X + 「知道了」
const showConnFail = (msg) => {
  // 与「测试连接」同一套口径：只留数据库原话（剥掉 `连接失败：`、错误码等包装）
  const text = connErrorRaw(msg) || String(msg || t('mv.connFailedCheck'))
  ElMessageBox.alert(text, t('mv.connFailedTitle'), {
    type: 'error',
    showClose: true,
    showConfirmButton: true,
    confirmButtonText: t('mv.gotIt'),
    closeOnClickModal: true,
    closeOnPressEscape: true,
    customClass: 'dc-conn-error-box'
  }).catch(() => {})
}

// 屏幕居中的错误弹窗（树节点懒加载的权限/连接错误等）
// 必须留出关闭方式：右上角 X + 「知道了」按钮，点遮罩 / 按 ESC 也能关，
// 否则弹出来就只能卡在那里（曾经是 showClose + showConfirmButton 都为 false）
const showErrorModal = (msg, title) => {
  ElMessageBox.alert(String(msg || t('mv.actionFailed')), title || t('mv.loadFailedTitle'), {
    type: 'error',
    showClose: true,
    showConfirmButton: true,
    confirmButtonText: t('mv.gotIt'),
    closeOnClickModal: true,
    closeOnPressEscape: true,
    customClass: 'dc-conn-error-box'
  }).catch(() => {})
}

// 每个连接的能力（后端 `/features`）：树按它决定显示哪些分类、以及要不要去调对应接口。
//
// 以前树是**无条件**画 7 个分类、无条件并发调 5 个 list 接口 —— 于是 SQL Server 上
// 永远挂着一个 0 的 Events、SQLite 上挂着一个点开就报「未实现」的 Procedures。
// 取不到能力时按「全支持」处理：一次请求失败不该把树削秃。
const featuresByConn = ref({})
const loadFeatures = async (connId) => {
  const key = String(connId || '')
  if (!key) return {}
  if (!featuresByConn.value[key]) {
    let value = {}
    try {
      value = (await getFeatures(key)) || {}
    } catch (e) {
      value = {}
    }
    featuresByConn.value[key] = value
  }
  return featuresByConn.value[key]
}
// 模板里按能力决定某个菜单项要不要出现（`!== false` 让"没这个字段"也算支持）
const featureOf = (connId, key) => {
  const f = featuresByConn.value[String(connId || currentConnId.value || '')]
  return f ? f[key] !== false : true
}
// 某个对象类型能不能「查看 / 编辑」——靠后端 features 的 objectDdlKinds（= 有 object_source）。
// ClickHouse / DB2 / H2 / Derby 取不到定义，以前右键点下去必然报「未实现」。
// 老后端没有这个字段时按"支持"处理（别把功能藏了）。
const objectDdlAllowed = (connId, kind) => {
  const f = featuresByConn.value[String(connId || currentConnId.value || '')]
  if (!f || !Array.isArray(f.objectDdlKinds)) return true
  return f.objectDdlKinds.includes(kind)
}
const objectCategoriesOf = (features) => ({
  procs: features.supportsProcedures !== false,
  // 函数与存储过程同源（同一条 information_schema.routines），所以**同开同关**：
  // 有例程的类型才画出 Functions。漏掉这一项的话，SQLite 这种"没有例程概念"的库
  // 也会多出一个恒为 0 的 Functions 分类（`!== false` 对 undefined 是成立的）。
  functions: features.supportsProcedures !== false,
  triggers: features.supportsTriggers !== false,
  events: features.supportsEvents !== false,
  users: features.supportsUsers !== false
})

// 懒加载某连接的单个库：构建该库下的表/视图/索引/过程/触发器/事件/脚本节点
// （节点 id 全部带 connId 前缀，保证多连接下 node-key 全局唯一）
const buildDbDetailNodes = async (dbNode) => {
  const { connId, connType, db } = dbNode
  const isNosql = isNoSqlType(connType)
  if (isNosql) {
    // Redis 不在树里展开 key，点击 db 后在右侧列表展示
    if (byType(connType).code === 'REDIS') {
      return []
    }
    const collections = await noSqlCollections(connId, db).catch((e) => {
      const msg = errMsg(e, t('mv.loadCollectionsFailed'))
      showErrorModal(msg)
      return []
    })
    // 后端 `/collections` 给的是**对象数组**（`[{ name, comment }]`，见 crates/dbmind-web/src/api/nosql.rs）。
    // 这里以前直接把元素当字符串用 ⇒ 树上显示成 `{"comment": null, "name": "demo-pro…"}`、
    // 页签标题变成 `[object Object]`，点开时 collection 参数是个对象（序列化后为空串），
    // 后端 trim 后报「缺少 collection 参数」（MongoDB / Elasticsearch 都这样，Redis 不展开树所以没遇到）。
    // 统一取 name；顺带兼容"老后端返回纯字符串数组"的形状，过滤掉空名字。
    return (Array.isArray(collections) ? collections : [])
      .map(col => (typeof col === 'string' ? col : col && col.name))
      .map(name => String(name == null ? '' : name).trim())
      .filter(Boolean)
      .map(name => ({
        id: 'nosql:' + connId + ':' + db + ':' + name, label: name, kind: 'collection',
        collection: name, database: db, connId, connType
      }))
  }
  // 需要 schema 层级的数据库（SQL Server / PostgreSQL / KingbaseES 等）：库下先展示 schema
  if (schemaLevelOf(connType) === 'schema') {
    try {
      const schemas = await listSchemas(connId, db)
      return (Array.isArray(schemas) ? schemas : []).map(s => ({
        id: 'schema:' + connId + ':' + db + ':' + s,
        label: s,
        kind: 'schema',
        db: db + '.' + s,
        realDb: db,
        schema: s,
        connId,
        connType,
        leaf: false
      }))
    } catch (e) {
      const msg = e.message || t('mv.loadSchemaFailed')
      showErrorModal(msg)
      return []
    }
  }
  // 关系型（非 SQL Server / 非 PG）
  const safeArr = (v, label) => {
    if (!Array.isArray(v)) {
      console.warn(`[buildDbDetailNodes] ${label} 返回非数组:`, v)
      return []
    }
    return v
  }
  // 按连接能力决定哪些接口要调：该类型没有的对象（SQLite 的过程、SQL Server 的事件）
  // 调了只会拿到 501/空，白等一轮
  const can = objectCategoriesOf(await loadFeatures(connId))
  // **只建分类壳，不查任何对象**：这几条查询原来在这里一次性并发发出，
  // 其中 listTables 在有些库上要十几秒（实测 `/tables?database=mysql` = 10.96 秒）——
  // 用户只是想展开库看看有哪些分类，却被最慢的那条挡住。现在某个分类展开时才按需加载
  // （见 lazyLoad 的 category 分支 + loadCategoryItems）。
  const built = buildObjectCategories({ connId, db })
  // 下面原有的"行数回填"仍按旧签名调用：此时没有表可填（真回填已移到 Tables 分类加载时）。
  const tables = []
  // 行数先按 listTables 的估算值渲染，随后异步用真实 COUNT(*) 回填（Doris/ClickHouse 的 TABLE_ROWS 常为 0）
  // 仅对「当前库」回填，避免每展开一个库都对全库逐表 COUNT(*)（后端已按 15s 缓存，但仍应避免无谓抖动）
  if (inCurrentDb(db)) fillRealRowCounts(connId, db, tables)
  // 该类型没有的分类不画（以前 7 个分类无条件画满）
  const nodes = built.nodes.filter(node => can[node.cat] !== false)
  // 壳先返回（不挡展开），清单在后台并行取回 —— 数量不必等用户点开才出现，
  // 且展开那一类时数据已在手上（见 prefetchCategoryItems）
  prefetchCategoryItems(nodes)
  return nodes
}

// 懒加载 schema 节点（SQL Server / PostgreSQL / KingbaseES 等）：拉取 schema 下对象后由 treeNodes.js 组装分类节点
/**
 * 分类计数（节点 id → 个数）。**响应式表**，模板直接读它。
 *
 * 为什么不只写在节点对象上：实测（真浏览器里）预取请求全部 200 且有数据，但计数元素
 * 始终不出现 —— 说明"我 mutate 的节点对象"与"模板渲染用的那一份"并不总是同一个，
 * 依赖对象身份就等于把显示寄托在一个看不见的假设上。这张表由模板直接观察，稳定。
 */
/**
 * 内核元数据清单的**单次上限**，必须与 `crates/dbmind-web/src/api/meta.rs` 的
 * `META_MAX_ROWS` 一致（改一处就得改另一处）。
 *
 * 为什么要在前端也认这个数：到顶就意味着**被截断了**，那时数字后面要加 `+`，
 * 把"还有更多"说出来 —— 静默截断最坏的地方就是"看起来这就是全部"。
 *
 * 真机背景：这条线以前是 5000，Oracle 的 SYS 有 8180 个视图，树上只给 4562
 * （表 438 + 视图 4562 正好 5000，少了三千多个却一声不响）。现在内核不再设人为上限
 * （上界 = 引擎硬顶 100000），这条线只是**最后一道兜底**：真撞上了也必须说出来。
 */
const META_LIST_LIMIT = 100000

/**
 * 分类 → 它所用**清单**的种类。表和视图来自**同一次** `/tables`，
 * 存储过程与函数来自**同一次** `/procedures`，其余分类各拉各的。
 */
const LIST_KIND_OF_CAT = {
  tables: 'tables', views: 'tables',
  procs: 'routines', functions: 'routines',
  triggers: 'triggers', events: 'events', users: 'users', scripts: 'scripts'
}
/**
 * 「这一次清单拉取撞了上限」——key = `连接:库:清单种类`。
 *
 * 为什么按**清单**而不是按分类记：表和视图来自同一次 `/tables`、过程与函数来自
 * 同一次 `/procedures`。Oracle 的 SYS 就是活例子 —— 库里 8180 个视图 + 438 张表，
 * 清单只到 5000：表 438、视图 4562，**两个都没到 5000，却都被截断了**，
 * 只看单个分类的数字看不出来，得记住"那份清单本身到顶了"。
 *
 * 键里**必须带清单种类**：只按 `连接:库` 记的话，一份 `/tables` 到顶会把同一个
 * schema 下的存储过程、触发器、用户…全都标上 `+`（写这版时就踩了，真机上看到
 * 「触发器 0+」才发现）。
 */
const truncatedLists = ref({})
const listKindKey = (connId, db, kind) => connId + ':' + db + ':' + kind
/** 记下「这份清单到顶了」 */
const markTruncatedList = (connId, db, kind, rawLength) => {
  if (rawLength >= META_LIST_LIMIT) truncatedLists.value[listKindKey(connId, db, kind)] = true
}
/** 这个分类的清单是不是被截断过（自己到顶，或它与兄弟分类共用的那份清单到顶） */
const isCatTruncated = (data) => {
  const n = catCounts.value[data.id]
  if (n == null) return false
  const kind = LIST_KIND_OF_CAT[data.cat] || data.cat
  return n >= META_LIST_LIMIT || truncatedLists.value[listKindKey(data.connId, data.db, kind)] === true
}
/** 分类计数怎么显示：截断就加 `+`（见 META_LIST_LIMIT / truncatedLists 的说明） */
const catCountText = (data) => {
  const n = catCounts.value[data.id]
  if (n == null) return ''
  return isCatTruncated(data) ? n + '+' : String(n)
}
/** 截断时的解释（没截断就不挂 title，别给每个数字都加一句废话） */
const catCountTitle = (data) => {
  const n = catCounts.value[data.id]
  if (n == null || !isCatTruncated(data)) return ''
  return t('tree.truncated', { n: META_LIST_LIMIT })
}

const catCounts = ref({})

/** 表的精确行数（节点 id → 行数）：COUNT(*) 回填后写这里，模板直接观察（同分类计数的道理） */
const tableRows = ref({})

/**
 * 后台并行预取每个分类的清单（展开库时立刻发起，不等用户点开）。
 *
 * 为什么要有它：分类是懒加载的（"展开库只出壳"是有意为之 —— 某些库 `/tables` 要十几秒，
 * 一次性并发会把整个展开卡住），但"懒"的代价是**计数要用户先点开才出现**，
 * 看起来就像"数量都没出来"。这两件事其实可以兼得：
 *
 *  - 壳照旧**立刻**返回（展开依旧是快的，预取在后台跑，失败也只是没有数字）；
 *  - 拿到清单就写 `catCount` 并**存下 items**，于是——
 *    ① 数字自己出现，用户不必逐类点开；
 *    ② 真去点开时 `lazyLoad` 直接用这份缓存，**秒开**，不再等一次远程查询。
 *
 * 不缓存到模块级别的 Map：items 挂在节点上，而节点在刷新时会重建 —— 缓存随之失效，
 * 不必再维护一份需要手动清理的状态。
 */
const prefetchCategoryItems = (nodes) => {  nodes.forEach(node => {
    if (node.catLoaded || node.catItems) return
    const attempt = (left) => {
      loadCategoryItems(node)
        .then(items => {
          // 只有**拿到确定清单**才写数字（`Array.isArray` 是这道门）：
          // - 拿到空数组 ⇒ 写 **0**，这是事实（"这一类就是没有对象"），必须显示出来；
          // - 没拿到（非数组，走的是下面的 catch）⇒ **一个数字都不写**，
          //   界面上就是"还没取到"，与"真的是 0"分得开。
          if (!Array.isArray(items)) return
          node.catItems = items
          node.catCount = items.length
          // 写进**响应式表**：模板直接观察它，不再指望"我 mutate 的那个节点就是渲染用的那一个"
          catCounts.value[node.id] = items.length
        })
        .catch(() => {
          // 失败**不留痕**：catLoaded 没置位 → 不显示数字，点开时照旧重新查
          if (left > 0) setTimeout(() => attempt(left - 1), 2000)
        })
    }
    // 展开库那一瞬间，连接/驱动往往才刚起步：实测第一批并发请求正是这样吃到 500
    //（控制台里留着 `读取表清单失败：No operations allowed after connection closed,
    // SQLState=08003`），于是"数字永远出不来、点开却是好的"。晚一拍发，失败再补两次。
    //
    // 从 1200ms 收到 300ms：当初那 500 的根因是「新会话要等 5 秒的反向 DNS」，
    // 现在（宿主自有 hosts + 首条会话预热）新建会话只要 ~300ms，再压 1.2 秒
    // 只会让用户多盯 1 秒空白。失败仍有两次补偿，不必靠"等得久"来规避。
    setTimeout(() => attempt(2), 300)
  })
}

/**
 * 只加载「被展开的那一个分类」的对象（展开库只出分类壳，展开分类才查）。
 * 失败时返回 `[]` 且**不置** `catLoaded` —— 分类上的计数保持隐藏，
 * 不会把"还没查/查失败"显示成一个扎眼的「0」。
 */
const loadCategoryItems = async (data) => {
  const { cat, connId, db } = data
  try {
    if (cat === 'tables' || cat === 'views') {
      // 持久缓存命中就立刻出清单（点开某库的 Tables 分类同样要付一次建连 5~10 秒，
      // 展开过的库不该再等），随后后台校准；表与视图共用同一份 /tables 结果。
      const cacheKey = 'tables:' + connId + ':' + db
      const hit = readSchemaCache(cacheKey)
      if (hit && Array.isArray(hit.value)) {
        // 缓存里那份就是当初拉到的全部：到顶了照样要记（"被截断"这件事不因缓存而改变）
        markTruncatedList(connId, db, 'tables', hit.value.length)
        const want0 = cat === 'tables' ? 'TABLE' : 'VIEW'
        const mine0 = hit.value.filter(t => (t.type || 'TABLE') === want0)
        if (cat === 'tables' && inCurrentDb(db)) allTables.value = mine0
        // ⚠️ 精确行数在这条分支里也必须发一次。
        //
        // 缓存命中（15 分钟内重复展开走的就是它）以前是**直接 return** 的，
        // 于是"清单来自缓存"时**永远不回填精确行数** —— 树上只剩估算值 `rows`，
        // 而 MySQL 的 `TABLE_ROWS` 对多数 InnoDB 表是 **NULL 而不是 0**：
        // 结果就是空表与"还没取到"长得一模一样，一个数字都没有。
        //
        // 实测（MySQL · dify）：`/table-count` 明明返回 {"boxoffice":0,…}，
        // 树上却**只有那张估算值非空的表**有数字 —— 精确值压根没被写进去。
        fillRealRowCounts(connId, db, mine0, true)
        data.catCount = mine0.length
        data.catItems = mine0
        data.catLoaded = true
        calibrateCategoryItems(connId, db, data, cat)
        return mine0
      }
      const tables = await listTables(connId, db)
      const list = Array.isArray(tables) ? tables : []
      writeSchemaCache(cacheKey, list)
      markTruncatedList(connId, db, 'tables', list.length)
      // `/tables` 一次返回**表和视图**（dify 实测 7 = 表 2 + 视图 5）。所以"这一类有多少个"
      // 必须按类型分开算：拿 list.length 去当表数，Tables 与 Views 会各显示 7 —— 数字看着
      // 有了却全是错的，比没有数字更坏。分类自己的清单也一并按类型收敛，展开与计数同源。
      const want = cat === 'tables' ? 'TABLE' : 'VIEW'
      const mine = list.filter(t => (t.type || 'TABLE') === want)
      if (cat === 'tables') {
        // 表名下拉 / 数据对比等场景要的就是「仅表（不含视图）」这一份
        if (inCurrentDb(db)) allTables.value = mine
        // 行数先按估算值渲染，随后异步用真实 COUNT(*) 回填（Doris/ClickHouse 的 TABLE_ROWS 常为 0）
        // 行数回填**不限定当前库**：Doris / ClickHouse 的 `TABLE_ROWS` 恒为 0（未 ANALYZE），
        // 限定当前库的结果就是——展开别的库时树上**完全没有数字**，只有点开某张表才有
        // （实测如此）。成本可控：只对展开的 Tables 分类发**一次**批量 COUNT(*)，
        // 后端对同一次统计还有缓存，不会因为多展开几个库就一直扫表。
        fillRealRowCounts(connId, db, mine, true)
      }
      data.catCount = mine.length
      data.catItems = mine
      data.catLoaded = true
      return mine
    }
    if (cat === 'scripts') { data.catLoaded = true; return getDbScripts(connId, db) }
    const can = objectCategoriesOf(await loadFeatures(connId))
    // 存储过程与函数来自**同一个**接口（按 routineType 区分），所以在这里就按分类收敛。
    // 与上面表/视图那一支同理：`catItems` 会直接被拿去算"这一类有多少个"，
    // 若把整份清单返回，Procedures 与 Functions 会显示**同一个总数** ——
    // 数字看着有了，其实两个都是错的，比不显示更糟。
    if ((cat === 'procs' || cat === 'functions') && can.procs) {
      data.catLoaded = true
      const routines = await listProcedures(connId, db)
      const list = Array.isArray(routines) ? routines : []
      markTruncatedList(connId, db, 'routines', list.length)
      return list.filter(o => (cat === 'functions' ? isFunctionRoutine(o) : !isFunctionRoutine(o)))
    }
    if (cat === 'triggers' && can.triggers) { data.catLoaded = true; return await listTriggers(connId, db) }
    if (cat === 'events' && can.events) { data.catLoaded = true; return await listEvents(connId, db) }
    if (cat === 'users' && can.users) { data.catLoaded = true; return await listUsers(connId, db) }
    // 该类型本来就没有这一类对象（SQLite 的过程、SQL Server 的事件…）：直接当"空但已确定"
    data.catLoaded = true
    return []
  } catch (e) {
    console.warn('[loadCategoryItems] 失败', cat, e)
    return []
  }
}

const buildSchemaDetailNodes = async (schemaNode) => {
  const { connId, db } = schemaNode
  // 同 buildDbDetailNodes：按连接能力决定哪些分类要显示（但不在这里查对象，见下）
  const can = objectCategoriesOf(await loadFeatures(connId))
  // **只建分类壳，不查任何对象**：这几条查询以前在这里一次性并发发出，
  // 其中 listTables 在有些库上要十几秒（实测 `/tables?database=mysql` = 10.96 秒）——
  // 用户只是想展开看看有哪些分类，却被最慢的那条挡住。现在展开某个分类时才按需加载
  // （见 lazyLoad 的 category 分支与 loadCategoryItems）。
  // 注意 db 是「库.schema」：分类 id 与后续按需查询都原样用它，不能改名。
  const built = buildObjectCategories({ connId, db })
  const nodes = built.nodes.filter(node => can[node.cat] !== false)
  // ⚠️ 必须和 buildDbDetailNodes 一样发起预取，否则 schema 层级的类型
  // （SQL Server / PostgreSQL / KingbaseES）**分类上永远不显示数量** ——
  // 它们走的是这条路径，而计数只由 prefetchCategoryItems 写进 `catCounts`。
  // 实测：SQL Server 的 Database_1 展开后 6 个分类全是光秃秃的，而 MySQL 有数字。
  prefetchCategoryItems(nodes)
  return nodes
}

// 顶栏「数据」下拉菜单命令分发
const onTopCmd = (cmd) => {
  switch (cmd) {
    case 'compare': openCompare(); break
    case 'sync': syncDialogOpen.value = true; break
  }
}

/**
 * 节点的**所有祖先**是否都处于展开态。
 * el-tree 的 `node.expanded` 只记自己：分组被收起时，里面的连接节点仍然是 expanded=true，
 * 只有沿 parent 往上逐级确认，才知道它此刻**看得见**。
 */
const ancestorsAllExpanded = (node) => {
  let p = node && node.parent
  while (p) {
    if (p.level > 0 && !p.expanded) return false
    p = p.parent
  }
  return true
}

// 构建完整树：环境分组 → 数据源（连接节点的库/表在展开时懒加载）
// 重建前后记录并恢复展开状态，保证复制/删除/刷新等操作不改变树的展开与收起
const buildTree = async () => {
  treeLoading.value = true
  // Element Plus el-tree 没有 getExpandedKeys，通过 store.nodesMap 遍历获取已展开节点的 key
  const expandedKeys = []
  const store = treeRef.value?.store
  if (store && store.nodesMap) {
    for (const key of Object.keys(store.nodesMap)) {
      const n = store.nodesMap[key]
      if (!n || !n.expanded) continue
      // **祖先收起的节点不算"展开"** —— el-tree 的 node.expanded 只记自己，
      // 挂在收起的分组下面的连接仍然是 expanded=true。这样的 key 一旦进 expandedKeys，
      // 下面的 restore 循环就会因为"取不到节点"去展开它的父节点（expandNode 里的兜底），
      // 把用户亲手收起来的分组重新拉开 —— 用户报的「删个分组，左边树自己展开了」就是它。
      if (!ancestorsAllExpanded(n)) continue
      // **已关闭的连接不恢复展开** —— 否则新建/重命名分组等任何树重建都会把它
      // 重新展开并加载库列表，图标跟着变亮：连接被「自动打开」（用户踩过）。
      // 关闭态的口径与 isConnOpen 一致：库缓存没了、也没有页签占用它。
      if (key.startsWith('conn:')) {
        const cid = key.slice(5)
        const open = cid in dbsByConn.value || tabs.value.some(tb => String(tb.connId || '') === cid)
        if (!open) continue
      }
      expandedKeys.push(key)
    }
  }
  try {
    // 按环境分组（即使没有任何连接，也要渲染 localStorage 中的自定义目录）
    const groups = new Map()
    for (const c of allConnections.value) {
      const env = c.group || ''
      if (!groups.has(env)) groups.set(env, [])
      groups.get(env).push(c)
    }
    // 角标环境：优先独立 env 字段；兼容旧数据（environment 为预置环境时沿用）。
    // 什么都没有的连接角标**默认「开发」**—— 用户要求角标永远落在 开发/测试/生产 之一，
    // 不出现「未分组」角标（未分组的**分组节点**保留，但角标按开发显示）
    const envTagOf = (c) => c.env || (ENV_ORDER_BASE.includes(c.group || '') ? c.group : '') || 'DEV'
    // 顺序：自定义目录（按创建顺序）→ 预置 DEV/TEST/PROD → 未分组（''，放最后）。
    // 未分组组保留（用户定稿）：组名就叫「未分组」，连接角标照常显示 开发/测试/生产。
    const envOrder = [...customFolders.value, ...ENV_ORDER_BASE, '']
    const envNodes = []
    // **多级目录**：group/纯目录存的是**路径**（`公司资源/子组`，`/` 分隔）——
    // 树上按段拆开嵌套渲染，目录可以无限级。folderIndex 缓存「路径 → 节点」；
    // 遇到深层路径先递归建父（父可能还没轮到遍历），再把父挂到顶层或祖先的 children。
    const folderIndex = new Map()
    const segLabel = (path) => {
      const t2 = envLabel(path)
      if (t2 !== path) return t2 // 预置环境（DEV 等）用译名
      const segs = path.split('/').filter(Boolean)
      return segs[segs.length - 1] || path
    }
    const ensureFolderNode = (path) => {
      if (folderIndex.has(path)) return folderIndex.get(path)
      // 置顶的分组在名字后面带一个图钉（重启后也要在，所以判据取持久化的 pinnedFolders）
  const pinned = pinnedFolders.value.includes(path)
  const node = { id: 'env:' + path, label: segLabel(path) + (pinned ? ' 📌' : ''), kind: 'env-folder', env: path, children: [] }
      folderIndex.set(path, node)
      const idx = path.lastIndexOf('/')
      const parentPath = idx > 0 ? path.slice(0, idx) : ''
      if (parentPath) ensureFolderNode(parentPath).children.push(node)
      else envNodes.push(node)
      return node
    }
    for (const env of envOrder) {
      const conns = groups.get(env) || []
      // 跳过没有 conn 的空分组
      if (conns.length === 0 && !customFolders.value.includes(env)) continue
      // 连接节点不带 children：懒加载模式下展开时才会加载数据库列表
      // 悬浮信息卡要显示 host/port/用户名，节点上原来只带了子集，这里一次带上（比模板里再回查更省）
  const connNodes = conns.map(c => ({
        id: 'conn:' + c.id, label: c.name, name: c.name, kind: 'conn',
        connId: String(c.id), env: envTagOf(c), connType: c.type,
        // 记录真实所属目录（environment），右键"新建连接"时继承所在目录而非角标环境
        environment: c.group || '',
        // 记录连接配置的数据库名称，展开时据此自动选中（而非默认第一个）
        database: c.database || '',
        // 备注（extra.note）：树上 hover 显示
        note: c.note || '',
        // 只读标记：树上直接摆出来。这个状态藏在编辑弹窗的「高级选项」里，
        // 而它决定的是「写操作会不会被拦」—— 用户需要随时看得见，不能靠记
        readOnly: !!c.readOnly,
        host: c.host || '',
        port: c.port || '',
        username: c.username || ''
        }))

        // 由连接对象拼出 `scheme://user@host:port`（**绝不拼口令** —— 后端本来也不回传 password）。
      // 带路径的目录 → 嵌套进父节点；顶层目录/预置环境/未分组直接挂根。
      // 全部走 ensureFolderNode 统一索引 —— 否则「父目录先被子目录递归创建、
      // 轮到自己时又新建一份」会出现重复的顶层节点（真机踩过）。
      const node = env === ''
        ? { id: 'env:', label: envLabel(''), kind: 'env-folder', env: '', children: [] }
        : ensureFolderNode(env)
      node.children = [...node.children, ...connNodes]
    }
    treeData.value = envNodes
    // treeData 每次赋值为新数组会触发 el-tree 重建；保留 defaultExpanded
    // 让已加载节点自动展开，未加载的懒加载节点由下面的 expandNode 手动触发
    defaultExpanded.value = expandedKeys
    await nextTick()
    // 恢复之前展开的节点（不存在的 key 会被自动忽略，如已删除的连接）
    // 对懒加载节点，default-expanded-keys 不会自动触发 load，需要手动展开
    //
    // 连接的校验窗口在这里放宽（30 秒，见 expandNode 的 opts.ttl）：树重建非常频繁
    //（保存/改名/删除连接、改分组都会走），而每个已展开的连接都要为"恢复展开"付一次
    // 真实列库（远端库上是建连）—— 同时打出去会互相拖慢，整棵树一起转圈。
    // 库/分类节点命中的是内存/持久缓存，照旧并发即可。
    for (const key of expandedKeys) {
      expandNode(key, key.startsWith('conn:') ? { ttl: 30000 } : undefined)
    }
  } finally {
    treeLoading.value = false
  }
}

// ===== 拖拽：把数据源（连接）拖到另一个目录（文件夹） =====
const treeDragActive = ref(false)
let treeDragEndAt = 0
// 拖拽起止：标记拖拽态，供 onNodeClick 忽略拖拽结束瞬间产生的点击
const onTreeDragStart = (node, ev) => {
  treeDragActive.value = true
  const d = node?.data
  if (!d || d.kind === 'conn') return // 连接仅用于树内重排，不写入编辑器标识符
  const name = objName(d)
  if (name && ev?.dataTransfer) {
    ev.dataTransfer.setData('application/x-上游-sql-ident', name)
    ev.dataTransfer.setData('text/plain', name)
    ev.dataTransfer.effectAllowed = 'copy'
  }
}
const onTreeDragEnd = () => { treeDragActive.value = false; treeDragEndAt = Date.now() }
// 允许拖动：① 连接节点（用于拖到目录重排）；② 对象节点（表/视图/触发器/事件/过程/函数/集合，用于拖入 SQL 编辑器）
const DRAG_OBJECT_KINDS = ['table', 'view', 'procedure', 'function', 'trigger', 'event', 'collection']
const allowDragNode = (node) => {
  const k = node?.data?.kind
  return k === 'conn' || DRAG_OBJECT_KINDS.includes(k)
}
// 只允许放入目录节点内部（inner）；不允许插到目录前后，也不允许放进连接/库/表等节点
const allowDropNode = (draggingNode, dropNode, type) => {
  if (draggingNode?.data?.kind !== 'conn') return false
  if (dropNode?.data?.kind !== 'env-folder') return false
  return type === 'inner'
}
// 放下后：把连接的分组改成目标目录（**全路径**，支持任意层级子目录）并落库，再重建树
//（el-tree 已先行移动了 DOM 节点）
const onTreeNodeDrop = async (draggingNode, dropNode, dropType) => {
  if (dropType !== 'inner') { await buildTree(); return }
  const dragData = draggingNode?.data
  const targetData = dropNode?.data
  if (dragData?.kind !== 'conn' || targetData?.kind !== 'env-folder') { await buildTree(); return }
  const connId = String(dragData.connId)
  const source = allConnections.value.find(c => String(c.id) === connId)
  // 目标目录：env-folder 的 env 是完整路径（预置为 DEV/TEST/PROD，自定义目录可以是
  // `公司资源/研发组` 这种多级路径 —— 树上嵌套到哪层就能拖进哪层）
  const targetEnv = targetData.env || ''
  if (!source || (source.group || '') === targetEnv) { await buildTree(); return }
  try {
    // ⚠ 分组真相源是 **group** 字段（树的归属按它算）。曾经只写 environment ——
    // 树纹丝不动，拖了像没拖一样（用户真机踩过）。environment 同步写一份兜底旧逻辑。
    await saveConnection({ ...source, group: targetEnv, environment: targetEnv })
    ElMessage.success(t('mv.movedTo', { name: source.name, env: envLabel(targetEnv) }))
  } catch (e) {
    ElMessage.error(t('mv.moveFailed', { detail: errMsg(e, t('common.unknownError')) }))
  }
  refreshFolders()
  await loadAllConnections()
  await buildTree()
}

// 加载当前库的表列表（供数据对比/同步弹窗使用）
const refreshAllTables = async () => {
  if (!conn.value || !currentDb.value) { allTables.value = []; return }
  // 记下"这次请求是给谁发的"：切库/切连接后，先发的响应可能后到 ——
  // 不校验就会把当前库的表清单覆盖成**上一个库**的（SQL 编辑器的表名下拉跟着串）。
  const cid = conn.value.id
  const db = currentDb.value
  try {
    const tables = isNoSql.value ? [] : await listTables(cid, db)
    if (!conn.value || conn.value.id !== cid || currentDb.value !== db) return
    allTables.value = tables.filter(t => (t.type || 'TABLE') === 'TABLE')
    // 把这批新数据写回持久缓存（口径与 refreshCatNode 一致）：本函数只在「刷新对象」
    // 时跑，拿到的就是最新的；不写回的话，下次展开该库仍会先渲染旧清单
    if (!isNoSql.value && Array.isArray(tables)) {
      writeSchemaCache('tables:' + cid + ':' + db, tables)
    }
  } catch {
    if (conn.value && conn.value.id === cid && currentDb.value === db) allTables.value = []
  }
}

// 连接节点的库子节点统一构造（缓存命中 / 后台加载完成两处共用，避免字段漂移）
/**
 * 后端在「列不出库清单」时（连接没配默认库 + 列库查询失败/权限不足）会退回一个**占位名**
 * `(default)`（本地文件型是 `main`，那是真名字，不能动）。它**不是数据库**：
 * 展开它必然报错（实测：MySQL 放了一夜被 wait_timeout 掐掉后点它，
 * 报「No operations allowed after connection closed」）。树里一律不画它。
 *
 * 上限只对**关系型**生效：Redis / Mongo / ES 的 `(default)` 是**能用的伪库**
 * （它们的 key / 集合 / 索引就挂在它下面列出来），过滤掉等于把这个入口删了。
 */
const NO_DEFAULT_DB = '(default)'
/**
 * catalog 层级的类型（目前 Doris）：连接下面先出一层 catalog，进了 catalog 才是库。
 *
 * `catalog` 传空时行为与以前完全一致（两层：连接 → 库）—— 其余 16 种类型走的都是这条路。
 * 传了 catalog 时，库节点的 `db` 属性写成 `<catalog>.<库>`，于是：
 *   · 节点 id 天然带 catalog，不同 catalog 下的同名库不会撞；
 *   · 展开库时 `?database=<catalog>.<库>` 原样传给后端，由后端走
 *     `<catalog>.information_schema` 查询（见 dialect::tables_in_catalog）。
 */
const dbListToDbNodes = (connId, connType, dbList, catalog) => {
  const raw = Array.isArray(dbList) ? dbList : []
  const list = raw.filter(db => isNoSqlType(connType) || String(db) !== NO_DEFAULT_DB)
  // 过滤后一个库都没有：说明真正发生的是「列库查询没成功」，而不是「这台服务器没有库」。
  // 留一行说明，比留一片空白强 —— 空白会被读成后者（用户会以为库全没了）。
  if (!list.length) {
    // 注意：这里**不能**返回 `[]`。el-tree 收到空数组会把节点标成 `isLeaf`（粘住），
    // 之后就算服务器上有库也永远展开不出东西 —— 一律给一行说明，节点保持可再展开。
    return [{
      id: 'ph:' + connId + ':nodblist', kind: 'placeholder', connId, connType,
      label: t('mv.noDbList')
    }]
  }
  return list.map(db => {
    // catalog 层级：库名带上 catalog 前缀，作为后续所有元数据请求的 `database` 参数
    const qualified = catalog ? catalog + '.' + db : db
    return {
      // label 只用来看：NoSQL 的占位库 `(default)` 落成「默认」，别把括号摆到树上；
      // db 始终是原值（请求、缓存、节点 id 都靠它）
      id: 'db:' + connId + ':' + qualified, label: dbLabelOf(db), kind: 'db',
      db: qualified, connId, connType,
      leaf: connType === 'REDIS' // Redis key 不进树
    }
  })
  }

  /**
 

 * 懒加载 resolve 之前的统一收尾：**必须重置 `isLeaf`**。
  *
  * el-tree 在懒加载 resolve 出**空数组**时会把节点标成 `isLeaf = true`，而这个标记是
  * **粘住**的：之后再 resolve 出真实子节点，el-tree 依然认为"这是叶子"，一个子节点都不渲染 ——
  * 表现就是**节点展开着、里面却空的，而服务器上明明有库**（实测节点上就挂着 `is-leaf`）。
  * 所以每次给子节点都顺手把标记改回来：有子节点 = 不是叶子。
  */

/**
 * 库层节点 —— 或它在某些类型上的「隐含前缀」展开。
 *
 * Oracle：「库」这一层就是**连接里填的服务名 / PDB**，不是能切换的库（换 PDB 得换连接），
 * 所以它永远只有一条，画出来纯属噪音。沿用上面 Doris「只有一个 catalog 就不画那一层」
 * 的同一口径：把它当隐含前缀，直接铺开成「模式」那一层；模式节点的 `db` 仍是 `FREE.DBMIND`，
 * 下游请求与"展开了库层"时完全一致。
 *
 * **读不到模式清单时不退回库层**（连不上 / 权限不足）：那一层的节点就是服务名，
 * 画出来像"库在这儿、只是没展开"，点开却是空的。改为弹窗说明原因（树里不留提示行）。
 */
/** 模式节点（Oracle / DM 的「库」层就是这一排） */
const schemaNodesOf = (connId, connType, database, schemas) => schemas.map((s) => ({
  id: 'schema:' + connId + ':' + database + ':' + s,
  label: s,
  kind: 'schema',
  // 库名可以留空（达梦的连接串不写库名）：这时**不要**拼出 `.DEMO` 这种前导点串 ——
  // 裸模式名才是后端认的 `database`（见 dialect 的 db_is_schema）。
  db: database ? database + '.' + s : String(s),
  realDb: database,
  schema: s,
  connId,
  connType,
  leaf: false
}))

/** 树里"没内容"的一行说明（**绝不返回 `[]`**，理由见 dbListToDbNodes 的空清单分支） */
const metaHintNode = (id, connId, connType, label) => ({ id, kind: 'placeholder', connId, connType, label })

/** 后台那条请求的兜底超时：内核自己 30 秒会回 504，这里只防"永远不回来" */
const SCHEMA_CALL_TIMEOUT_MS = 60000

/**
 * 懒加载失败后的**节点复位**：收起 + 恢复成"未加载"。
 *
 * 为什么必须 `setTimeout(0)`：lazyLoad 拿到我们返回的 `[]` 之后才去调 el-tree 的
 * `resolve()`，而 `resolve()` 会把节点置成「已展开 + 叶子」。复位动作要排在它后面，
 * 否则就是用户截图里的那一幕 —— **打不开，箭头还亮着已展开、里面空空的**。
 * 复位成「未加载」还顺带允许再点一次箭头重试（右键「刷新」也行）。
 */
const resetFailedNode = (nodeId) => {
  setTimeout(() => {
    const tree = treeRef.value
    const node = tree && tree.getNode(nodeId)
    if (!node) return
    node.isLeaf = false
    node.loaded = false
    if (node.expanded) node.collapse()
  }, 0)
}

/**
 * 树里节点加载失败：**弹窗说原因，树里一行字都不留**（用户要求）。
 * 同一个连接一次会话只弹一次（`connErrorSet`），免得重试时被同一个错误糊满屏。
 */
const reportTreeFail = (connId, err, fallback) => {
  const sid = String(connId)
  if (connErrorSet.value.has(sid)) return
  connErrorSet.value.add(sid)
  let msg = errMsg(err, fallback)
  // 标题说实话：连接类（ORA-1x / 0800x / 连接失败…）报「连接失败」，其余报「无法加载」
  const connLike = /连接失败|连接已断开|连不上|ORA-1[2-7]|08\d{3}|Communications link|Connection (refused|reset)|timed out|超时/i.test(msg)
  const title = connLike ? t('mv.connFailedTitle') : t('mv.loadFailedTitle')
  // 后端文案自己就以「连接失败：」开头（见 error.rs 的结论句）：标题已经写了，正文别再说一遍
  const dup = /^(连接失败|Connection failed)\s*[：:]\s*/i.exec(msg)
  if (connLike && dup) msg = msg.slice(dup[0].length)
  showErrorModal(msg, title)
}

/**
 * 模式清单的后台**校准**（只给"已经有缓存垫底"的那条路径用）：
 * 成功就把树上的清单换成新的，失败**什么都不做** —— 屏上那份缓存清单还能用，
 * 用户也没在等它（再弹一个窗只会打扰）。这是 dbs / tables 一致的 stale-while-revalidate。
 */
const calibrateSchemas = (connId, database, settled) => {
  settled.then((res) => {
    if (!res.ok) return
    const tree = treeRef.value
    const node = tree && tree.getNode('conn:' + connId)
    // 节点没了 / 整棵树重建过（另一个对象）：没有可回填的地方，直接作罢
    if (!node || !node.data) return
    clearUnreachable(connId)   // 连上了：撤掉预热那边的失败记录
    const kids = schemaNodesOf(connId, node.data.connType, database, res.v)
    // 清单没变就不动树：整排节点重建会让展开状态/选中项闪一下
    const cur = (node.data.children || []).map((c) => String(c.label))
    if (cur.length === kids.length && cur.every((v, i) => v === kids[i].label)) return
    node.data.children = kids
    node.isLeaf = false
    tree.updateKeyChildren(node.data.id, kids)
  })
}

const dbOrSchemaNodes = async (connId, connType, dbList, catalog) => {
  if (hideDbLevelOf(connType) && !catalog) {
    const list = (Array.isArray(dbList) ? dbList : []).filter((db) => String(db) !== NO_DEFAULT_DB)
    // 「库」在这类类型上只是**请求前缀**（Oracle 的服务名 / PDB），而且**可以为空**：
    // 达梦的连接串里库名可以不填，这时后端列不出库、只能回占位名 `(default)`，过滤完就是空。
    // 不能因为空就掉到下面的 dbListToDbNodes —— 那会画出一行「未取到库清单」，
    // 用户看到的就是「达梦节点展不开」（真机现象）。留空就按"不带库名"请求模式清单：
    // `/schemas` 不传 database 表示当前库，模式节点仍是裸模式名（后端按 db_is_schema 认）。
    const database = list.length ? String(list[0]) : ''
    const key = schemaCacheKeyOf(connId, database)
    // 请求照发（无论有没有缓存）：回来就落缓存（+ 校准树）
    const settled = listSchemas(connId, database, { timeout: SCHEMA_CALL_TIMEOUT_MS }).then(
      (v) => {
        const arr = Array.isArray(v) ? v : []
        if (arr.length) writeSchemaCache(key, arr)
        return { ok: arr.length > 0, v: arr }
      },
      (e) => ({ ok: false, err: e })
    )
    // ① 持久缓存命中：**立刻**出模式清单。
    //    这类类型（Oracle / DM）的「库」层是隐含前缀，连接节点展开后那一排模式就是要建
    //    一次连才拿得到（Oracle 实测建连 2.4 秒、连不上要等满超时）—— 缓存让"点开"
    //    不再每一次都付这笔钱（库/表清单早就这么做了，只有模式清单漏了）。
    const hit = readSchemaCache(key)
    if (hit && Array.isArray(hit.value) && hit.value.length) {
      calibrateSchemas(connId, database, settled)
      return schemaNodesOf(connId, connType, database, hit.value)
    }
    // ② 没缓存：**照实等**（箭头转圈就是"正在读"，与展开连接等库清单一致）。
    //    这一步以前也等，但失败时会在树里写一行「未取到模式清单…」—— 用户不要那行字，
    //    现在改成：失败 → 弹窗 + 节点收起（见 resetFailedNode），树里保持干净。
    const first = await settled
    if (first.ok && Array.isArray(first.v) && first.v.length) {
      clearUnreachable(connId)
      return schemaNodesOf(connId, connType, database, first.v)
    }
    reportTreeFail(connId, first.err, t('mv.schemaListFailed'))
    resetFailedNode('conn:' + connId)
    return []
  }
  return await dbListToDbNodes(connId, connType, dbList, catalog)
}

  const finishLazyChildren = (data, children) => {
    data.children = children
    const node = treeRef.value?.getNode(data.id)
    if (node) {
      node.isLeaf = children.length === 0
      node.loaded = true
    }
    return children
  }

  // 后台续页：每批补 GROW_CHUNK 个，直到把这一类的对象**全部**铺开。
  const GROW_CHUNK = 200
  /**
   * 分类展开后，把剩下的对象在**后台**一批批补上（界面上不出现任何「显示更多」节点 ——
   * 用户要的是完整平铺的清单，中间插一行反而挡事）。
   *
   * 靠的是 el-tree 的既定路径：把节点的 `data.children` 换成"更长的数组"，节点组件里的
   * watcher 会调 `updateChildren()`，而它是**按 node-key 匹配已有子节点、只把新增的插进去**
   * （见 element-plus/es/components/tree/src/model/node.mjs 的 updateChildren），
   * 所以已渲染的节点不会重建 —— 每批只建新增的那 200 个。
   *
   * 必须经过 `treeRef.getNode()` 拿到的那个**响应式代理**去写：直接改我们手里原始的 data
   * 对象不会触发任何更新（同文件 onUpdateTableRows 的注释里踩过这个坑：只改 node.data
   * 实测界面不刷新）。
   */
  // 后台补页的"代次"。同一分类会被三处写 children：本函数、"刷新"（refreshCatNode）、
  // "重载库"（refreshDbNode）。后两者一跑，先前那条链若还在跑就会把**刚刷出来的新清单
  // 又覆盖回旧清单**（表现："刷新完闪回去，还能看到已删掉的表"）。
  const growGens = new Map()
  const bumpGrowGen = (id) => {
    const g = (growGens.get(id) || 0) + 1
    growGens.set(id, g)
    return g
  }
  const growCategoryInBackground = (data, all) => {
    const gen = bumpGrowGen(data.id)
    const startNode = treeRef.value ? treeRef.value.getNode(data.id) : null
    let shown = Math.min(TREE_FIRST_PAGE, all.length)
    const step = () => {
      // ① 代次变了（被"刷新"打断）→ 停，别覆盖人家刚拿到的新清单
      if ((growGens.get(data.id) || 0) !== gen) return
      const node = treeRef.value && data.id ? treeRef.value.getNode(data.id) : null
      // ② 节点没了，或被**整棵重建**（重载库会重建分类节点）→ 停。只比对 id 不够：
      //    重建后 id 相同但是**另一个对象**，继续写就是往新节点里灌旧数据。
      if (!node || !node.data || (startNode && node !== startNode)) return
      const next = all.slice(0, Math.min(shown + GROW_CHUNK, all.length))
      node.data.children = next
      shown = next.length
      // 每补一批重新过滤：后台补页不动筛的话，搜「orders」也会把整库表一屏屏铺出来
      reapplyTreeFilter()
      if (shown < all.length) setTimeout(step, 60)
    }
    // 先让"首屏那一页"这一帧画出来，再开始补
    setTimeout(step, 150)
  }

/**
 * 后台校准库列表（持久缓存命中时调用，**不阻塞展开**）。
 *
 * 拿到真实列表就更新内存与持久缓存；**只有库集合真的变了**才动树节点 ——
 * 否则每次展开都重建一遍子节点，用户刚展开的东西会莫名其妙抖一下。
 */
const calibrateDatabases = async (connId, data) => {
  try {
    const isNosql = isNoSqlType(data.connType)
    const list = await (isNosql ? noSqlDatabases(connId) : listDatabases(connId))
    // 这期间树可能被整棵重建过（保存/删除连接、改分组都会）：那时 `data` 是**旧节点的对象**，
    // 往它上面写 children / updateKeyChildren 等于把旧清单灌进新节点。只认同一个对象。
    const live = treeRef.value?.getNode(data.id)
    if (live && live.data !== data) return
    const prev = dbsByConn.value[connId]
    dbsByConn.value[connId] = list
    writeSchemaCache('dbs:' + connId, list)
    if (connId === currentConnId.value) dbs.value = list
    const same = Array.isArray(prev) && prev.length === list.length && prev.every((v, i) => v === list[i])
    if (same) return
    data.children = await dbOrSchemaNodes(connId, data.connType, list)
    treeRef.value?.updateKeyChildren(data.id, data.children)
    console.info('[展开] 库列表已按后端校准（' + (prev ? prev.length : 0) + ' → ' + list.length + '）')
  } catch (e) {
    console.warn('[展开] 后台校准库列表失败', e)
  }
}

/**
 * 后台校准某个分类的清单（持久缓存命中时调用，**不阻塞展开**）。
 *
 * 只更新计数，**不动已经展开出来的子节点**：那些节点的形状（id/kind/图标）与这里的原始
 * 对象不同，硬塞进树里会渲染成空白行。最坏情况是"数字变了、点开的清单还是旧的"，
 * 下次重新展开这个库就一致了 —— 比为了让边缘情况正确而引入渲染错乱划算。
 */
const calibrateCategoryItems = async (connId, db, data, cat) => {
  try {
    const tables = await listTables(connId, db)
    const list = Array.isArray(tables) ? tables : []
    writeSchemaCache('tables:' + connId + ':' + db, list)
    const wanted = cat === 'tables' ? 'TABLE' : 'VIEW'
    const mine = list.filter(t => (t.type || 'TABLE') === wanted)
    if (data.cat !== cat) return
    const same = Array.isArray(data.catItems) && data.catItems.length === mine.length
      && data.catItems.every((t, i) => (t.name || '') === (mine[i].name || ''))
    if (same) return
    // 清单变了（别人建了表 / 改了名 / 删了表）——
    data.catCount = mine.length
    catCounts.value[data.id] = mine.length
    if (cat === 'tables' && inCurrentDb(db)) allTables.value = mine
    // 再把这一类的子节点**重建**，让用户当次就看到变化。
    //
    // 原来只改计数（注释里也承认了这个后果）：用户看到的是「数字变了、清单里却
    // 没有那张新表」，得收起再展开一次才对 —— 而"再展开一次"能不能对，又取决于
    // 这次校准有没有把新数据写回持久缓存，等于绕一圈还慢一拍。
    //
    // 用 refreshCatNode 而不是在这里自己拼子节点：它内部走 buildCatChildren，
    // 节点形状与树首次构建完全一致（这正是本函数原先不自己动子节点的原因 ——
    // 硬塞形状不同的节点会渲染成空白行）。它同时会把新清单写回持久缓存。
    refreshCatNode(db, cat, connId)
  } catch (e) {
    console.warn('[展开] 后台校准清单失败', e)
  }
}

// 正在懒加载的节点 id（每层展开都要有 loading 反馈 —— 用户要求）。
// 不依赖 el-tree 的 node.loading：部分入口（expandNode 的手动 loadData、预取缓存）下
// 它可能一闪而过或不可靠，这里用「进函数记账、resolve 撤账」的口径，与 connLoadingSet 同款。
//
// 时序保证（用户反馈迭代出的最终形态）：**点击立即转圈、转圈期间不展开、撤圈与展开同时**。
// 不再需要「最小显示时长」—— 那是为了弥补展开被表清单请求挡住、转圈出现太晚的缺陷；
// 展开先行修掉根因后，快层（预取命中）瞬间完成直接展开就是正确的体验，人为延迟反而拖沓。
const nodeLoadingIds = ref([])

// 悬停预取：连接节点上停留 300ms，就**在后台把连接建起来**（顺手拉一次库清单）。
//
// 为什么需要（真机 2026-10-27）：首次展开一条走 SSH 隧道的连接要 3 秒 ——
// 隧道握手 1.58s（日志 `本次连接经 SSH 隧道`）+ JDBC 建连 1.4s，用户以为卡住。
// 而"鼠标移到连接上"到"点开箭头"通常不止 300ms，正好把这段等待用掉。
//
// 三条约束（都很硬）：
// - **绝不写 `dbsByConn`** —— `isConnOpen` 正是靠它判断"打开过"：误写会让图标在用户没点
//   的情况下变亮，点箭头还会走"已打开"分支（不切当前连接），SQL 继续跑在旧连接上；
// - 同一时刻只跑一个 —— 划过一列连接不能建出十条 SSH 隧道/十个 JDBC 连接；
// - 失败**静默** —— 用户只是划过，没要求连接，弹窗会莫名其妙。
//
// 所以预取只做两件事：把会话/隧道建好（后续请求不再付握手钱）+ 把库清单写进**持久缓存**
// （展开时 lazyLoad 命中它立刻出库名，再后台校准）。成功过的连接 30 秒内不重复预热。
const prefetchBusy = ref('')
const prefetchWarmAt = new Map()
/** 同一连接多久之内不重复预热 */
const PREFETCH_WARM_TTL = 30000
/**
 * 预热成功后多久之内，「打开连接」可以直接把那份库清单当成**连通性验证**的结果。
 *
 * 预取本身就是一次真实列库（成功才记账），而"鼠标划过 → 点开"通常只隔一两秒；
 * 这段时间里再发一次列库纯属把等待叠一遍（远端库上就是一次建连）。窗口取短一点（3 秒），
 * 超过就老老实实重验 —— 免得"刚连上又断了"被旧结果盖过去。
 */
const PREFETCH_TRUST_MS = 3000
let prefetchTimer = 0

const cancelPrefetch = () => {
  clearTimeout(prefetchTimer)
  prefetchTimer = 0
}

const prefetchConn = (data) => {
  if (!data || data.kind !== 'conn') return
  const connId = String(data.connId || '')
  if (!connId || connId === prefetchBusy.value) return
  // 正在打开（selectConn 在跑）就不再插一脚：同一个连接别同时发两次列库
  if (connLoadingSet.value.has(connId)) return
  // 会话内存里已经有库清单 = 展开本来就不等，不必再预热
  if (connId in dbsByConn.value) return
  if (Date.now() - (prefetchWarmAt.get(connId) || 0) <= PREFETCH_WARM_TTL) return
  cancelPrefetch()
  prefetchTimer = setTimeout(async () => {
    prefetchTimer = 0
    // **再查一遍**：这 300ms 里用户可能已经把这条连接点开了（selectConn 正在列库）——
    // 只在悬停那一刻判一次的话，这里会再发一条 `/databases`，等于两次真实建连打架。
    if (prefetchBusy.value || connId in dbsByConn.value) return
    if (connLoadingSet.value.has(connId)) return
    prefetchBusy.value = connId
    try {
      const list = await (isNoSqlType(data.connType)
        ? noSqlDatabases(connId)
        : listDatabases(connId))
      const arr = Array.isArray(list) ? list : []
      // 软失败（后端列不出库时 200 返回占位名）不写缓存：那会把"连不上"固化成快照
      const usable = arr.filter(db => isNoSqlType(data.connType) || String(db) !== NO_DEFAULT_DB)
      if (usable.length) {
        prefetchWarmAt.set(connId, Date.now())
        writeSchemaCache('dbs:' + connId, arr)
        console.info('[预取] 连接已就绪，展开将秒开：' + (data.label || connId))
      }
    } catch (e) {
      // 划过没连上很正常（库停了/VPN 没连），静默即可
      console.debug('[预取] 连接未就绪（忽略）', e?.message || e)
    } finally {
      prefetchBusy.value = ''
    }
  }, 300)
}

// 网络恢复（切 WiFi / 断网重连）：清掉「这条连接报过错」的标记，
// 让用户重新展开时是干净状态 —— 连接自身的自愈在 v1.6.5 已修（keepalive + 探活判死）。
// **必须具名**：MainView 会整个卸载再挂回来，匿名回调摘不掉，重挂 N 次就叠 N 份。
const onWindowOnline = () => {
  connErrorSet.value.clear()
  console.info('[网络] 已恢复，连接错误标记已清空')
}
if (typeof window !== 'undefined') window.addEventListener('online', onWindowOnline)

// 懒加载：展开节点时才加载子节点（连接 → 数据库列表；数据库 → 表/视图/对象）
const lazyLoad = async (node, resolve) => {
  const data = node?.data
  const key = data?.id
  if (key) nodeLoadingIds.value.push(key)
  let delivered = false
  // 包装 resolve：撤圈与展开**同一时刻**发生（el-tree 收到 resolve 才展开节点）
  const done = (children) => {
    if (delivered) return
    delivered = true
    if (key) {
      const index = nodeLoadingIds.value.indexOf(key)
      if (index >= 0) nodeLoadingIds.value.splice(index, 1)
    }
    resolve(children)
  }
  try {
    await lazyLoadRaw(node, done)
  } catch (e) {
    // lazyLoadRaw 内部已兜底，这里只是保险：绝不让节点停在永久转圈
    done([])
  }
}
const lazyLoadRaw = async (node, resolve) => {
  const data = node.data
  try {
    if (data.kind === 'env-folder') {
      // 环境分组：lazy 模式下 el-tree 会忽略 data.children，需显式返回预置的连接子节点
      resolve(data.children || [])
    } else if (data.kind === 'conn') {
      const connId = String(data.connId)
      // catalog 层级（Doris）：连接下先出一层 catalog。
      //
      // ⚠️ 这段必须放在**所有库缓存判断之前** —— 否则第二次展开会命中"库列表缓存"，
      // 直接画库，catalog 那一层凭空消失（第一次有、第二次没有，很难查）。
      //
      // 但只有**真的有 catalog 层的类型**才发这次探测（hasCatalogsOf，目前只有 Doris）：
      // 其余类型的 `/catalogs` 恒返回 `[]`，却排在列库之前串行执行 —— 等于每次展开连接
      // 都白付一次往返（远端库上几十~几百毫秒）。失败也**不再缓存成 `[]`**：那会把一次
      // 网络抖动固化成"这个连接没有 catalog"，之后怎么展开都看不到那一层。
      const cats = hasCatalogsOf(data.connType)
        ? (connId in catalogsByConn.value
          ? (catalogsByConn.value[connId] || [])
          : await listCatalogs(connId).then(
            (list) => {
              const arr = Array.isArray(list) ? list : []
              catalogsByConn.value[connId] = arr
              return arr
            },
            () => []        // 这次失败：本次按"没有 catalog"处理，但**不落缓存**，下次重试
          ))
        : []
      // 只有一个 catalog 时**不画这一层**：Doris 绝大多数实例就只有 `internal`，
      // 为了一个名字多出一层，每次都要多点一次才看得到库 —— 纯噪音。
      //
      // 做法是把它当成连接的「隐含前缀」直接展开：库节点、请求参数与"点开那一层"
      // **完全一致**（库节点仍是 `internal.ods`、`/databases?catalog=` 照传），只是树上少一个节点。
      //
      // ⚠️ 这里**不能**图省事把前缀丢掉、改用裸库名。后端列 catalog 走的是
      // `select distinct table_catalog from information_schema.tables`（见 dialect.rs），
      // 而**一张表都没有的 catalog 不会出现在里面** —— 于是"只剩一个"的那个
      // 未必是默认的 `internal`，裸库名会静默查到**错误的 catalog** 上去。
      if (cats.length === 1) {
        const only = cats[0]
        // 只有默认 internal（用户没建自定义 catalog）→ **平铺裸库名**，与"没建过 catalog"
        // 的形态完全一致（ods，而不是 internal.ods）。请求仍带 catalog=only（后端列库
        // 必须指定），但树节点与所有下游的 database 标识都用裸名 —— 裸名经 scope::resolve
        // 会落到 internal 的同名库，两种形态在执行链路上等价。
        try {
          const list = await listDatabases(connId, only)
          resolve(finishLazyChildren(data, await dbOrSchemaNodes(connId, data.connType, list)))
        } catch (e) {
          showConnFail(errMsg(e, t('mv.loadDbsFailed')))
          resolve(finishLazyChildren(data, await dbOrSchemaNodes(connId, data.connType, [])))
        }
        return
      }
      // 两个以上 catalog 才把这一层画出来 —— 那时它是真的在区分东西
      if (cats.length > 1) {
        resolve(finishLazyChildren(data, cats.map(c => ({
          id: 'catalog:' + connId + ':' + c, label: c, kind: 'catalog',
          catalog: c, connId, connType: data.connType
        }))))
        return
      }
      // 已有真实子节点缓存（后台加载已完成）时直接返回
      if (data.children && data.children.length && data.children[0].kind !== 'placeholder') {
        resolve(data.children)
        return
      }
      // 已缓存过该连接的数据库列表：直接用缓存构建子节点，不再重复请求后端
      // 注意：缓存可能为空数组（连接无库），必须仅凭 "connId in dbsByConn" 判断，
      // 否则空库连接会在占位节点与重新请求之间死循环
      if (connId in dbsByConn.value) {
        const cachedDbs = dbsByConn.value[connId]
        resolve(finishLazyChildren(data, await dbOrSchemaNodes(connId, data.connType, cachedDbs)))
        return
        }
      // 持久缓存命中：**立刻**渲染（每个连接首次建连要 5~10 秒，展开过的连接不该再等一次），
      // 同时后台拉一次真实列表校准 —— 缓存只负责快，对错由后端说了算，
      // 所以新建/删除的库几百毫秒后会自动出现，不会像"把列表存进会话"那样一次存错永远错。
      {
        const hit = readSchemaCache('dbs:' + connId)
        if (hit && Array.isArray(hit.value)) {
          dbsByConn.value[connId] = hit.value
          resolve(finishLazyChildren(data, await dbOrSchemaNodes(connId, data.connType, hit.value)))
          // 刚刚才拉到的那份（悬停预取写的，或上一次展开写的）就不要再"校准"一次了：
          // 那等于把最热的这条路径（悬停 → 点开）上的 `/databases` 白白翻倍，
          // 而且紧随其后的第二次请求完全可能比第一次更慢。
          if (Date.now() - (hit.cachedAt || 0) > DB_CALIBRATE_MIN_AGE_MS) calibrateDatabases(connId, data)
          return
        }
      }
      // **不再塞「加载中…」占位行**：那行出现在"展开后的节点里"，而"正在加载"这件事
      // 已经由**箭头位置的转圈**表达了（见 isNodeLoading）。这里直接等列表，一次 resolve 真内容 ——
      // 于是"展开"只在确实拿到结果之后发生，中间不会先亮出一个空节点。
      try {
        const isNosql = isNoSqlType(data.connType)
        const dbList = await (isNosql ? noSqlDatabases(data.connId) : listDatabases(data.connId))
        dbsByConn.value[connId] = dbList
        // 落进持久缓存：下次（含重启桌面版之后）展开这个连接就不用再等 5~10 秒的建连
        writeSchemaCache('dbs:' + connId, dbList)
        if (connId === currentConnId.value) {
          dbs.value = dbList
          // 恢复该连接上次选中的库。缓存值可能是失效的（库被删/改名，或存档由旧会话带来），
          // 所以必须拿本次真实返回的库列表校验一次 —— 否则会把不存在的库当成「当前库」，
          // 依赖它的表列表、AI 面板的数据源显示就全都跟着错。
          const cachedDb = currentDbByConn.value[connId]
          const configuredDb = (data.database || '').trim()
          if (!cachedDb || !dbList.includes(cachedDb)) {
            // 缓存缺失或已失效：回退到连接配置里的库（同样要存在），都没有就不打开任何库
            currentDbByConn.value[connId] =
              (configuredDb && dbList.includes(configuredDb)) ? configuredDb : ''
          }
          setCurrentDb(currentDbByConn.value[connId])
          // **表列表放后台，别挡住"展开"**：这条请求在有些库上要十几秒
          // （实测 `/tables?database=mysql` = 10.96 秒），而它和"列出库名"毫无关系。
          // 以前在这里 await，点开连接要等十几秒才看到库节点 —— 看着就像卡住没反应。
          // 库列表已经在手上了，先画出来；表列表回来再补齐右侧。
          refreshAllTables().catch((e) => console.warn('[展开] 表列表后台加载失败', e))
          }
        data.children = await dbOrSchemaNodes(connId, data.connType, dbList)
        // 一次 resolve 真内容（不再有"先占位、后台替换"那一套）：
        // 占位原本是为了"展开即时生效"，而现在展开由**拿到结果**决定。
        resolve(data.children)
        // 只在"**已经加载好了**却没展开"时补一次展开。必须带 `n.loaded` 判断：
        // 不带的话，`expandNode` 会对还没标记 loaded 的节点再触发一轮懒加载，
        // 那正是"展开了却没东西 / 又冒出第二个转圈"的来源之一。
        const n = treeRef.value?.getNode(data.id)
        if (n && n.loaded && !n.expanded) nextTick(() => expandNode(data.id))
        // 记进 defaultExpanded：树重建（buildTree）后这个展开状态才留得住
        if (!defaultExpanded.value.includes(data.id)) defaultExpanded.value.push(data.id)
      } catch (e) {
        const sid = String(data.connId)
        // 若 selectConn 已报错并加入 connErrorSet，此处不再重复弹窗
        const alreadyReported = connErrorSet.value.has(sid)
        connErrorSet.value.add(sid)
        if (!alreadyReported) showConnFail(errMsg(e, t('mv.connFailedCheck')))
        // 树里**不留说明行**（用户要求：提示一律走弹窗 + 节点收起，见 resetFailedNode）。
        resolve(finishLazyChildren(data, []))
        resetFailedNode(data.id)
      }
    } else if (data.kind === 'catalog') {
      // catalog 展开：列这个 catalog 下的库（`?catalog=xxx`）。
      // 库节点带上 catalog 前缀，后续展开库、查表都走 `<catalog>.<库>`。
      const connId = String(data.connId)
      const list = await listDatabases(connId, data.catalog).catch((e) => {
        showConnFail(errMsg(e, t('mv.loadDbsFailed')))
        return []
      })
      resolve(finishLazyChildren(data, await dbOrSchemaNodes(connId, data.connType, list, data.catalog)))
    } else if (data.kind === 'db') {
      resolve(finishLazyChildren(data, await buildDbDetailNodes(data)))
    } else if (data.kind === 'schema') {
      resolve(finishLazyChildren(data, await buildSchemaDetailNodes(data)))
    } else if (data.kind === 'category') {
      // 分类目录：**展开时才查它自己那一类**（Tables 才查 listTables）。
      // 这是"打开库快"的关键之一：以前展开库就把 5 类对象一次性全查，
      // 最慢的那条（在 mysql 库上 10.96 秒）会挡住整个库的展开。
      // 预取已经拿到清单的，直接用那份 —— 展开是秒开的；没拿到（或预取失败）才现查
      const items = Array.isArray(data.catItems) ? data.catItems : await loadCategoryItems(data)
      // 手动展开这条路也要写表：数字立刻正确，不必等预取（两条路写同一个来源）
      if (Array.isArray(items)) catCounts.value[data.id] = items.length
      const all = buildCatChildren({ cat: data.cat, connId: data.connId, db: data.db, items })
      // 首屏只给 TREE_FIRST_PAGE 个：点开就"有东西"，剩下的交给后台分批补全。
      // 界面上不出现任何「显示更多」节点，用户最终看到的是**完整平铺的清单**（用户要求）。
      resolve(finishLazyChildren(data, all.slice(0, TREE_FIRST_PAGE)))
      if (all.length > TREE_FIRST_PAGE) growCategoryInBackground(data, all)
    } else if (data.children && data.children.length) {
      // 懒加载模式下 el-tree 会忽略 data.children：分类目录（Tables/Views/Procedures 等）
      // 必须在这里显式返回预置子节点，否则最内层目录展开后为空
      resolve(data.children)
    } else {
      resolve([])
    }
  } catch (e) {
    resolve([])
  }
  // 懒加载长出来的新节点也要服从顶部搜索词（放到下一拍：节点在 resolve 之后才建出来）
  if (filterText.value) setTimeout(reapplyTreeFilter, 0)
}

// 刷新按钮：重新拉取当前连接的 dbs，再重建树（懒加载缓存随之清除）
// 展开/收起状态由 buildTree 内部自动保持
const refreshTree = async () => {
  treeLoading.value = true
  // 纯分组也在「刷新」的语义里：后端删了分组，点一下刷新树上就要消失
  await loadPureFolders(); loadPinnedFolders().then(() => buildTree())
  // 没有任何连接时也要继续：空态下刷新同样该重画树（以前直接 return，
  // 空态下按钮点了没反应，用户以为坏了）
  if (conn.value) {
    // 用户点「刷新对象」的语义就是「我要看现在真实的东西」（同事刚建的表/库要能出来）：
    // 先把该连接的**前端结构缓存全部丢掉**。
    //
    // 不丢会怎样：这个函数下面确实会真查（兼容层一律 fresh），但拿到的结果不写回缓存，
    // 旧缓存又原封不动 ⇒ 下次展开还是先渲染那批旧的「刷新」等于只在本次生效。
    const cid = String(conn.value.id)
    invalidateSchemaCache(cid)
    try {
      dbs.value = await (isNoSql.value ? noSqlDatabases(conn.value.id) : listDatabases(conn.value.id))
      // 同上：空列表不进缓存（拉库失败时 dbs.value 就是 []）
      if (currentConnId.value && dbs.value.length) {
        dbsByConn.value[currentConnId.value] = dbs.value
        // 顺带写回持久缓存：本次拿到的就是最新的，不写的话下次展开又先渲染旧的
        writeSchemaCache('dbs:' + currentConnId.value, dbs.value)
      }
    } catch (e) {
      dbs.value = []
      ElMessage.error(t('mv.refreshDbsFailed', { detail: errMsg(e, t('common.unknownError')) }))
    }
  }
  await refreshAllTables()
  await buildTree()
  // 整棵树重建后，搜索词要继续生效（否则「刷新」= 把筛选结果冲掉）
  await nextTick()
  reapplyTreeFilter()
  treeLoading.value = false
}


const onDbChange = () => { /* 切换库时由 onNodeClick 处理 */ }

// 树搜索过滤
const filterNode = (val, data) => {
  if (!val) return true
  const needle = val.toLowerCase()
  // 分类节点的 `label` 是**英文兜底**（Tables/Views…），界面上显示的是字典里的译文。
  // 只比 label 的话，中文界面下搜「表」一句都搜不出来 —— 看起来像"搜索坏了"。
  // 所以译名一起参与匹配（未翻译的节点译文=原名，这条判断自然退化成原行为）。
  const shown = data.i18nKey ? t(data.i18nKey) : (data.label || '')
  return String(data.label || '').toLowerCase().includes(needle)
    || String(shown).toLowerCase().includes(needle)
}
// 输入即过滤对大型已加载树仍有开销，加 150ms 防抖让输入更跟手
let filterTimer = 0
watch(filterText, (v) => {
  clearTimeout(filterTimer)
  filterTimer = setTimeout(() => treeRef.value?.filter(v), 150)
})

/**
 * 重新应用一次左侧树的搜索过滤。
 *
 * 为什么需要：`filter()` 只处理**调用那一刻已存在**的节点。而树是懒加载的 ——
 * 展开一个节点、右键「刷新」某个分类/库、点顶部刷新按钮，都会**事后**长出（或整批换掉）
 * 子节点，这些新节点的 `visible` 默认是 true，于是「搜了关键词 → 刷新/展开 → 冒出一堆
 * 没过滤的表」。凡是会改变树内容的地方，收尾都该调一次这里（filterText 为空时是空操作）。
 */
const reapplyTreeFilter = () => {
  const v = filterText.value
  if (v) treeRef.value?.filter(v)
}

// 数据源类型标签（单一来源：src/types 注册表，与后端 DatabaseType.label 一致）
const typeLabel = (t) => labelOf(t)

// ====== 侧栏宽度拖拽 ======
let resizeStartX = 0
let resizeStartW = 0
const startResize = (e) => {
  resizeStartX = e.clientX
  resizeStartW = treeWidth.value
  document.body.classList.add('dc-col-resizing')
  window.addEventListener('mousemove', onResize)
  window.addEventListener('mouseup', stopResize)
}
const onResize = (e) => {
  const w = Math.min(620, Math.max(160, resizeStartW + e.clientX - resizeStartX))
  treeWidth.value = w
}
const stopResize = () => {
  window.removeEventListener('mousemove', onResize)
  window.removeEventListener('mouseup', stopResize)
  document.body.classList.remove('dc-col-resizing')
}

// 在 treeData 中查找 id 为 key 的节点的父节点 id（懒加载下父子链节点不会全部预渲染）
const findTreeParentKey = (key, nodes) => {
  const list = nodes || treeData.value
  for (const n of list) {
    if (!n.id || n.id === key) continue
    const kids = n.children || []
    if (kids.some(ch => ch.id === key)) return n.id
    const sub = findTreeParentKey(key, kids)
    if (sub) return sub
  }
  return null
}

// 可靠地展开 el-tree 节点（lazy 模式下直接 node.expand() 对未加载节点可能不生效）
// 若节点尚未创建（父级目录收起时其下子节点未渲染/未懒加载），先展开父级目录并轮询等待节点就绪
const expandNode = async (key, opts) => {
  // 展开连接前确认它**现在**还连得上：已打开过的连接会直接命中 dbsByConn 缓存，
  // 网络断了也照样展开、界面一直显示已连接 —— 用户点了却看不到任何错误。
  // TTL 内刚确认过的跳过（selectConn 刚连上就属于这种），正常使用不会多一次往返。
  //
  // `opts.ttl` 只给"树重建后恢复展开状态"用（buildTree）：那条路径一次要恢复 N 个
  // 已展开的连接，重建本身又很频繁（保存/改名/删除连接都会触发），按 3 秒窗口去验
  // 等于每次都把 N 条 `/databases` 同时打出去 —— 宿主里多次建连是排队的，整棵树会一起转圈。
  if (key.startsWith('conn:')) {
    const sid = key.slice(5)
    const ttl = (opts && opts.ttl) || CONN_ALIVE_TTL
    if (Date.now() - (connAliveAt.get(sid) || 0) > ttl) {
      // null = 同一连接正在别处连接/校验中：照常展开（用的就是那份正在刷新的缓存，
      // 失败由那一处负责弹错误），否则用户会看到"点了没反应"。
      if ((await recheckConn(sid)) === false) return
    }
  }
  let node = treeRef.value?.getNode(key)
  if (!node) {
    const parentKey = findTreeParentKey(key)
    if (parentKey) {
      const p = treeRef.value?.getNode(parentKey)
      if (p && !p.expanded) expandNode(parentKey)
    }
    // 找不到节点时最多等 600ms（原先是 100ms×40 = 4 秒）。
    // 4 秒的轮询是"点了像没反应"的典型来源：调用方在等一个还没渲染出来的节点，
    // 而它没渲染出来通常意味着**父节点根本没展开** —— 再等 3 秒也不会变出来。
    let tries = 0
    while (!node && tries < 6) {
      await new Promise(r => setTimeout(r, 100))
      node = treeRef.value?.getNode(key)
      tries++
    }
    if (!node) return
  }
  const doExpand = () => {
    if (!node.expanded) node.expand()
    if (!defaultExpanded.value.includes(key)) defaultExpanded.value.push(key)
    // 展开 = 打开。挂在**唯一的展开出口**上：树重建后恢复展开、搜索定位展开等路径
    // 都从这里过，逐处手写标记迟早漏掉一处（漏的那次就是"展开了却变暗"）。
    const d = node.data
    if (d && (d.kind === 'db' || d.kind === 'schema')) markDbOpen(d)
  }
  if (node.loaded) {
    doExpand()
  } else {
    node.loadData(doExpand)
  }
}

// 收起节点并同步 defaultExpanded，防止 tree 重新渲染后又自动展开
const collapseNode = (key) => {
  const node = treeRef.value?.getNode(key)
  if (node && node.expanded) node.collapse()
  // 收起 = 关闭**这一个**：其它已打开的库/模式留在名单里，谁也不受影响
  const d = node && node.data
  if (d && (d.kind === 'db' || d.kind === 'schema')) markDbClosed(d)
  const idx = defaultExpanded.value.indexOf(key)
  if (idx > -1) defaultExpanded.value.splice(idx, 1)
}

// ---- 展开 / 收起：由本文件**唯一**决定（el-tree 的 expand-on-click-node 已关闭）----
//
// 规则：① 只有"装得下子节点"的类型才画箭头；② 点箭头只切展开，
// 点行才执行语义动作（打开连接 / 打开库 / 预览）。
// 之前是 el-tree 的 expand-on-click-node 与本函数**各切一次**，两次互相抵消 ——
// 实测表现是"只会展开、再点收不起来"，也就是那个"不灵敏"。
// `catalog` 必须在这里：Doris 的 catalog 节点下面是库，它当然"装得下子节点"。
// 漏掉它的后果不只是"没箭头" —— 点击与右键也各自按 kind 分支，三处都不认它，
// 于是那个节点**点也没反应、右键也没反应**（用户反馈的就是这个）。
const EXPANDABLE_KINDS = new Set(['env-folder', 'conn', 'db', 'schema', 'category', 'catalog'])
/** 能不能展开：能装子节点的类型才算（Redis 库的 key 不进树，标了 leaf 就不算）。 */
const canExpandNode = (data) => !!data && !data.leaf && EXPANDABLE_KINDS.has(data.kind)
/** 节点文字的**唯一**出口：分类名等走 i18nKey（写在模板里，才能做到切语言立刻变）。 */
const nodeText = (data, node) => {
  if (!data) return ''
  if (!data.i18nKey) return data.label || (node && node.label) || ''
  return t(data.i18nKey)
}
/** 是不是正在加载：el-tree 懒加载会把 node.loading 置位；连接另有自己的标记。 */
const isNodeLoading = (node, data) => {
  if (node && node.loading) return true
  // 每层展开的显式记账（见 nodeLoadingIds）：覆盖手动展开/预取等 node.loading 不可靠的路径
  if (data?.id && nodeLoadingIds.value.includes(data.id)) return true
  return data.kind === 'conn' && connLoadingSet.value.has(String(data.connId))
}
/**
 * 库是不是"已打开"。它同时决定两件事：库图标满色还是变暗、行尾要不要那个绿点。
 *
 * **可以同时打开多个**（见 `openedDbs`）：开一个不会把之前开的顶掉。
 * 判定只认两条：① 在「已打开」名单里（展开即登记、收起即移除）；
 * ② 开着这个库/模式的页签（Redis 那种"点库开页签、不进树"的类型只有这条路）。
 *
 * 刻意**不再看 `currentDb`**：那是"最近点过的那一个"（SQL 上下文 / 表名补全用），
 * 单值；用它判"打开"会让 A 开着 B 也亮、收起之后还亮着。亮不亮只看树上是否真的展开。
 *
 * 也认 `kind === 'schema'`：Oracle / DM 没有「库」这一层（见 hideDbLevelOf），
 * 模式节点顶替的就是"库"的位置，图标自然也该跟着亮/暗 —— 同一套口径，
 * 不另写一份判断。
 */
const isDbOpened = (data) => {
  if (!data || (data.kind !== 'db' && data.kind !== 'schema')) return false
  // ⚠️ 一律走 `nodeOwnDb`，别直接读 `data.db`（菜单那份是改写过的副本，见 helper 的说明）
  const db = nodeOwnDb(data)
  if (!db) return false
  // 并开的库 / 模式：只要还在这份名单里就算打开（可以同时有多个）
  if (openedDbs.value.has(dbOpenKey(data.connId || currentConnId.value, db))) return true
  // 开着同一个库（模式）的**页签**，同样算"已打开"。
  // 为什么需要：Redis 的库不进树（点它是开一个「该库全部键」页签，见 `openRedisDb`），
  // 它也不会被设成 currentDb —— 只认 currentDb 的话，点了库图标永远是暗的
  // （用户反馈："点击一会图标不亮"）。口径与上面的 `isConnOpen` 保持一致。
  const nodeConn = String(data.connId || '')
  return tabs.value.some((t) => {
    if (String(t.database || '') !== db) return false
    // 两边都带 connId 时必须一致；一边缺失就不比这项（老节点 / 老页签的容错）
    const tabConn = String(t.connId || '')
    return !tabConn || !nodeConn || tabConn === nodeConn
  })
}
/** 点箭头：只切换展开，不执行"打开对象"。 */
const onArrowClick = (data, node) => {
  // 未打开的连接：点箭头 = 连接（连上后由 selectConn 展开）—— 不在这里展开，
  // 否则又会变成"先展开成一个空节点"。转圈由 isNodeLoading 画在箭头位置。
  if (data.kind === 'conn' && !isConnOpen(data.connId)) {
    selectConn(data.connId)
    return
  }
  // 库/模式节点：**箭头展开也算"打开"** —— 只点箭头不落 currentDb 的话，
  // 用户看着就是"展开了却没亮"（SQL Server 的 BI 实测反馈）。
  // 「已打开」名单由 expandNode / collapseNode 统一维护，这里不再各写一份。
  if ((data.kind === 'db' || data.kind === 'schema') && data.db && data.db !== currentDb.value) {
    setCurrentDb(data.db)
  }
  if (node?.expanded) collapseNode(data.id)
  else expandNode(data.id)
}

/**
 * 连接节点展开后确认一次真连通（点箭头、点节点、程序展开都走这里）。
 *
 * 为什么在这里：展开一个「这次会话里打开过」的连接会直接命中 dbsByConn 缓存，
 * 不发任何请求 —— 网络早就断了也照样展开，界面一直显示已连接、也没有任何错误。
 * TTL 内刚确认过的跳过，避免正常使用时每点一次都多一次往返。
 */
const onNodeExpand = async (data) => {
  if (!data || data.kind !== 'conn') return
  const sid = String(data.connId)
  if (Date.now() - (connAliveAt.get(sid) || 0) <= CONN_ALIVE_TTL) return
  await recheckConn(sid)
}

/**
 * 点「箭头」展开连接时自己接管（el-tree 的 node-expand 事件在懒加载模式下实测不触发，
 * 光靠事件接不住这条路径）：TTL 过期就先验一次连通，验不过就不让展开。
 * 收起不校验 —— 关掉一个连不上的连接是安全操作。
 */
const onTreeArrowClick = (e) => {
  const arrow = e.target?.closest?.('.tree-arrow')
  if (!arrow) return
  const nodeEl = arrow.closest('.el-tree-node')
  if (!nodeEl || nodeEl.classList.contains('is-expanded')) return
  const row = nodeEl.querySelector('.conn-row[data-conn-id]')
  if (!row) return
  const sid = String(row.dataset.connId)
  // **只接管「已经打开过」的连接**：没打开过的连接点箭头 = 打开它（走 selectConn 切上下文、
  // 记最近使用）。这里若也接管，就变成只调 recheckConn 拉一份库列表然后原地展开 ——
  // 当前连接没切过去，树亮了但 SQL 还在老连接上跑。
  if (!isConnOpen(sid)) return
  if (Date.now() - (connAliveAt.get(sid) || 0) <= CONN_ALIVE_TTL) return
  // 接管这次展开：先确认连得上，成功后再真正展开（失败时 recheckConn 已经弹错误 + 收起）。
  // `ok === null`（同一连接正在别处连/校验）= 照常展开，别把"正在连"当成"连不上"。
  e.stopPropagation()
  e.preventDefault()
  recheckConn(sid).then((ok) => { if (ok !== false) expandNode('conn:' + sid) })
}

/**
 * 单击树节点：先执行该类型的语义动作，最后**切一次**展开/收起。
 */
const onNodeClick = async (data, node, _component, event) => {
  // 拖拽过程中/刚结束的点击不当作选中（否则拖放换目录会顺带触发连接）
  if (treeDragActive.value || Date.now() - treeDragEndAt < 200) return
  // Ctrl / ⌘ + 单击 = 多选（不进"打开对象"的语义）；普通单击顺手清掉多选。
  // el-tree 的 node-click 第 4 个参数就是原生事件，不用再挂一层监听。
  if (event?.ctrlKey || event?.metaKey) {
    toggleMultiSelect(data)
    return
  }
  if (multiSel.value.length) clearMultiSelect()
  // 连接节点：未连接 → 单击即连接（连上后由 selectConn 展开）；
  // 已连接 → 单击展开/收起。**单击不会断开连接**，断开在右键菜单里。
  if (data.kind === 'conn') {
    const sid = String(data.connId)
    if (connLoadingSet.value.has(sid)) return
    if (!isConnOpen(data.connId) || connErrorSet.value.has(sid)) {
      await selectConn(data.connId)
    } else if (node?.expanded) {
      collapseNode(data.id)
    } else {
      // 展开触发的连通性校验统一放在 node-expand 里（箭头展开也走同一条路）
      expandNode(data.id)
    }
    return
  }
  // catalog 节点（Doris）：它自己不承载"当前库"的语义（那是库节点的事），
  // 单击只做一件事 —— 展开/收起，与文件夹一致。
  // 必须在这里显式切换：el-tree 的 expand-on-click-node 是关掉的（见文件头注释），
  // 不写这一段，点这个节点就是**完全没反应**。
  if (data.kind === 'catalog') {
    if (node?.expanded) collapseNode(data.id)
    else expandNode(data.id)
    return
  }
  // Redis 库：key 不进树，单击即在右侧打开 key 列表（不展开/收起空节点）
  if (data.kind === 'db' && data.connType === 'REDIS') {
    openRedisDb(data)
    return
  }
  if ((data.kind === 'db' || data.kind === 'schema') && data.db) {
    // 树里所有连接的库是摊在一起显示的，点到别的连接下的库时**必须先切连接**。
    // 原先只 setCurrentDb，会留下「连接还是 A、库却是 B 的」这种串台状态：
    // 表列表会拿 A 的连接去查 B 的库，AI 面板的数据源也会拼成 "A · B库名"。
    // 复用右键菜单同一套切换逻辑，避免两处行为不一致。
    const connChanged = !!data.connId && String(data.connId) !== String(currentConnId.value)
    if (connChanged) ensureDbConn(data)
    const dbChanged = data.db !== currentDb.value
    if (dbChanged) setCurrentDb(data.db)
    // **展开先行**：点击瞬间就转圈（转圈时机是用户明确要求的）——
    // 原来 `await refreshAllTables()` 挡在展开前面，慢请求会把转圈拖到几百毫秒甚至
    // 数秒之后才出现，看着就像"点了没反应，过一会儿才转"。
    // 表清单的语义动作放后台，不挡展开、不挡转圈。
    if (canExpandNode(data)) {
      // 单击 = 打开 / 收起**这一个**。别的库/模式保持原样（见 openedDbs）——
      // 这正是"开 B 不再把 A 顶掉"的语义，但点自己仍应能合上。
      if (node?.expanded) collapseNode(data.id)
      else expandNode(data.id)
      if (connChanged || dbChanged) {
        refreshAllTables().catch((e) => console.warn('[点击] 表列表后台加载失败', e))
      }
      return
    }
  }
  // 表 / 视图 / 集合 / 索引 / 过程 / 触发器 / 事件：单击不触发预览

  // 环境文件夹 / 数据库 / schema / 分类目录：单击 = 展开或收起（**只切这一次**）。
  // 库与 schema 在上面的分支里已经切好了当前连接 / 当前库的语义，这里只负责开合。
  if (canExpandNode(data)) {
    if (node?.expanded) collapseNode(data.id)
    else expandNode(data.id)
  }
  }

// 双击（事件委托）：叶子对象打开预览；目录节点已由单击处理展开/收起
const onTreeDoubleClick = async (e) => {
  const nodeEl = e.target.closest('.el-tree-node')
  if (!nodeEl) return
  const key = nodeEl.getAttribute('data-key')
  if (!key) return
  const treeNode = treeRef.value?.getNode(key)
  if (!treeNode) return
  const data = treeNode.data
  // 连接节点统一由单击处理（打开/展开/收起），双击不再单独处理
  if (data.kind === 'conn') return
  // 目录节点双击已由 onNodeClick 处理展开/收起，这里跳过（Redis db 除外）
  // 例外：对象类别节点（表/视图/存储过程/函数/触发器/事件/脚本）双击 = 打开对象清单页签
  if (data.kind === 'category') {
    openCatList(data)
    return
  }
  if (data.kind === 'env-folder' || data.kind === 'schema' || data.kind === 'catalog') {
    return
  }
  if (data.kind === 'db' && data.connType !== 'REDIS') {
    return
  }
  // 叶子对象打开预览
  if (data.kind === 'table' || data.kind === 'view') await openTable(data)
  else if (data.kind === 'collection') openNoSql(data)
  else if (data.kind === 'db' && data.connType === 'REDIS') openRedisDb(data)
  else if (data.kind === 'script') openScript(data)
  else if (data.kind === 'function') openObject(data, 'function', data.label)
  else if (data.kind === 'procedure') openObject(data, 'procedure', data.label)
  else if (data.kind === 'trigger') openObject(data, 'trigger', data.label)
  else if (data.kind === 'event') openObject(data, 'event', data.label)
  // 用户页签要带节点自己的连接/库：双击是「还没点过连接」也会走的入口
  // （详见 openUserTab 的注释 —— 不带就是一片空白）
  else if (data.kind === 'user') openUserTab(data.objectName, { connId: data.connId, db: data.db })
  // placeholder 不处理
}

// 双击脚本节点：在 SQL 编辑器中打开该脚本内容
const openScript = (data) => {
  const scripts = getDbScripts(data.connId || currentConnId.value, data.db)
  const s = scripts.find(x => x.id === data.scriptId)
  if (!s) { ElMessage.warning(t('mv.scriptGone')); return }
  // 切换到脚本所属库，确保编辑器下拉选中正确数据库
  setCurrentDb(data.db)
  // 记录 scriptName：保存/自动保存将覆盖更新同名脚本，而非重复新建
  openTab({ id: nextSqlTabId(), type: 'sql', label: s.name, scriptName: s.name, dirty: false,
    connId: data.connId || currentConnId.value, database: data.db })
  // 等待 SqlQueryView 挂载后再注入内容
  setTimeout(() => {
    window.dispatchEvent(new CustomEvent('dc-insert-sql', { detail: s.content }))
  }, 350)
}

// 删除脚本节点（右键 → 删除脚本）
const deleteScriptNode = (data) => {
  if (!removeScript(data.connId || currentConnId.value, data.db, data.scriptId)) {
    return ElMessage.error(t('sm.ioFailed'))
  }
  refreshScriptsNode(data.db, data.connId)
  ElMessage.success(t('mv.scriptDeleted', { name: data.label }))
}

// ====== 脚本节点右键菜单：查看 / 重命名 / 删除 ======
const scriptCtxView = () => {
  const data = treeCtxMenu.value.data
  treeCtxMenu.value.show = false
  if (data) openScript(data)
}

const scriptCtxRename = async () => {
  const data = treeCtxMenu.value.data
  treeCtxMenu.value.show = false
  if (!data) return
  const connId = data.connId || currentConnId.value
  const oldName = data.label
  let input
  try {
    const res = await ElMessageBox.prompt(t('sm.renameHint'), t('sm.renameTitle'), {
      inputValue: oldName,
      confirmButtonText: t('common.confirm'),
      cancelButtonText: t('common.cancel'),
      inputValidator: (v) => {
        const next = String(v || '').trim()
        if (!next) return t('sm.renameEmpty')
        if (next === oldName) return true
        return hasSameName(connId, data.db, next, data.scriptId) ? t('sm.renameDup') : true
      }
    })
    input = res.value
  } catch { return }
  const result = renameScript(connId, data.db, data.scriptId, input)
  if (result === 'dup') return ElMessage.warning(t('sm.renameDup'))
  if (result === 'gone') return ElMessage.warning(t('mv.scriptGone'))
  if (result === 'io') return ElMessage.error(t('sm.ioFailed'))
  if (result !== 'ok') return
  const nextName = String(input || '').trim()
  // 编辑器里还开着这个脚本的页签：标题跟着改，否则树上新名、页签旧名，保存时还会按旧名新建一条
  for (const tab of tabs.value) {
    if (tab.type !== 'sql' || !tab.scriptName) continue
    if (tab.scriptName !== oldName) continue
    if (String(tab.connId || '') !== String(connId)) continue
    if (String(tab.database || '') !== String(data.db)) continue
    tab.scriptName = nextName
    tab.label = nextName
  }
  refreshScriptsNode(data.db, connId)
  ElMessage.success(t('sm.renamed'))
}

const scriptCtxDelete = async () => {
  const data = treeCtxMenu.value.data
  treeCtxMenu.value.show = false
  if (!data) return
  try {
    await ElMessageBox.confirm(
      t('mv.deleteScriptBody', { name: data.label }),
      t('mv.deleteScriptTitle'),
      { type: 'warning', confirmButtonText: t('common.delete'), cancelButtonText: t('common.cancel') }
    )
  } catch { return }
  deleteScriptNode(data)
}

// 只刷新某个库的 Scripts 目录：优先只刷这一个分类（整库重载会把该库下已展开的分类全收起，
// 改名/删除一个脚本就像"整棵树塌了"）；分类节点还没建出来（没展开过）才退到整库刷新
const refreshScriptsNode = async (db, connId) => {
  if (!(await refreshCatNode(db, 'scripts', connId))) refreshDbNode(db, connId)
}

// 监听 SqlQueryView 保存/删除脚本后刷新对应库的 Scripts 目录
const onScriptsChanged = (e) => {
  const { db } = e.detail || {}
  if (db) refreshScriptsNode(db)
}

const openObject = (data, type, label) => {
  // 对象详情页签：id 带连接，否则不同数据源的同名视图 / 存储过程会互相顶掉
  const cid = data.connId ? String(data.connId) : (currentConnId.value ? String(currentConnId.value) : '')
  openTab({
    id: tabKey(type + ':' + data.objectName, cid), type: 'object', objectType: type, objectName: data.objectName,
    connId: cid, database: data.db || currentDb.value, label
  })
}

const openTable = async (data) => {
  const db = data.db || currentDb.value
  const cid = data.connId ? String(data.connId) : (currentConnId.value ? String(currentConnId.value) : '')
  // id 带连接：页签栏全局之后，不同数据源的同名表必须能各开一个
  const id = tabKey('table:' + data.table, cid)
  // 目标连接非当前连接：先切换上下文（树高亮 / 当前库）；页签自带 connId，不受影响
  if (data.connId && currentConnId.value && cid !== String(currentConnId.value)) {
    await selectConn(cid)
  }
  const existing = tabs.value.find(t => t.id === id)
  if (!existing) {
    const isView = data.kind === 'view'
    tabs.value.push({ id, type: 'table', table: data.table, database: db, readOnly: isView, connId: cid, label: data.table })
  } else if (existing.database !== db) {
    // 同连接跨库打开同名表：把旧 tab 指向新库，避免混淆
    existing.database = db
  }
  activeTab.value = id
}

const openNoSql = (data) => {
  const cid = data.connId ? String(data.connId) : (currentConnId.value ? String(currentConnId.value) : '')
  // 兜底：集合名必须是字符串。后端 `/collections` 回来的元素是 `{ name, comment }`，
  // 任何一处忘了取 name，页签标题就会变成 `[object Object]`、请求也会缺 collection 参数。
  const col = data.collection && typeof data.collection === 'object'
    ? String(data.collection.name == null ? '' : data.collection.name)
    : String(data.collection == null ? '' : data.collection)
  openTab({
    id: tabKey('nosql:' + col, cid), type: 'nosql', collection: col,
    database: data.database, kind: data.kind, connId: cid, label: col
  })
}

// ===== 对象清单页签（双击树上的类别节点）=====
// 类别节点：单击仍是展开/收起；双击在这里开一张「对象清单」页签 —— 表格列出该类别
// 全部对象 + 末尾操作栏，行双击执行该类别最常用的动作（详见 ObjectListView）。
const openCatList = (data) => {
  const cid = String(data.connId || currentConnId.value || '')
  const db = data.db || currentDb.value
  // 树节点的 label 是英文字面量（树上渲染时才走 i18nKey），页签标题要本地化：
  // 优先 i18nKey，回退到 objCatLabel 的口径（CH 的 procs 显示为「函数」）
  const label = data.i18nKey ? t(data.i18nKey) : objCatLabel(data.cat, connTypeOf(cid))
  openTab({
    id: tabKey('catlist:' + data.cat + ':' + db, cid), type: 'catlist', cat: data.cat,
    database: db, connId: cid, label
  })
}

// 清单页的操作/行双击 → 复用右键菜单同款打开逻辑。node 是按清单行**伪造的树节点**
//（与树节点同形状：kind/objectKind/table/objectName/db/connId/label），
// 这样 openTable / openDetail / openObject / objEditScript 这些既有函数可以直接吃。
const CAT_KIND = { tables: 'table', views: 'view', procs: 'procedure', functions: 'function', triggers: 'trigger', events: 'event' }
// 删除成功后让清单自动重载（组件 watch 这个 tick）
const catListReloadTick = ref(0)
const onCatListAct = async (tab, e) => {
  const { action, row } = e || {}
  // 清单页「删除选中」：确认框只弹一次、循环在前端（见 dropCatListRows）。
  // 必须在 `if (!row)` 之前拦下来 —— 批量事件只带 rows，没有 row。
  if (action === 'dropSelected') { await dropCatListRows(tab, e); return }
  if (!row) return
  // 连接/库优先用**页内当前**值（组件顶部下拉可能已切换），回退到页签自身的
  const cid = String(e.connId || tab.connId || currentConnId.value || '')
  const db = e.database || tab.database || currentDb.value
  if (tab.cat === 'scripts') {
    if (action === 'open') openScript({ connId: cid, db, scriptId: row.id, label: row.name })
    // 脚本存在 localStorage：删除就是删本地那条记录（与树右键「删除脚本」同一函数），
    // 不走 guardWrite（没碰数据库），确认框用脚本专用的文案
    if (action === 'drop') {
      try {
        await ElMessageBox.confirm(
          t('mv.deleteScriptBody', { name: row.name }), t('mv.deleteScriptTitle'),
          { type: 'warning', confirmButtonText: t('common.delete'), cancelButtonText: t('common.cancel') }
        )
      } catch { return }
      deleteScriptNode({ connId: cid, db, scriptId: row.id, label: row.name })
      catListReloadTick.value++
    }
    return
  }
  const kind = CAT_KIND[tab.cat] || 'table'
  const node = { kind, objectKind: kind, table: row.name, objectName: row.name, label: row.name, db, connId: cid }
  if (action === 'data') {
    await openTable(node)
  } else if (action === 'structure') {
    await openDetail(node)
  } else if (action === 'view') {
    if (tab.cat === 'views') {
      // 视图与右键菜单同款：打开对象定义页（SHOW CREATE VIEW）
      openTab({
        id: tabKey('object:view:' + row.name, cid), type: 'object', objectType: 'view',
        objectName: row.name, connId: cid, database: db, label: row.name + t('mv.definitionSuffix')
      })
    } else {
      openObject(node, kind, row.name)
    }
  } else if (action === 'edit') {
    // objEditScript 从 ctxMenu.data 取节点：放进去再调，等价于在该对象上点右键「编辑」
    ctxMenu.value.data = node
    await objEditScript()
  } else if (action === 'ddl') {
    try {
      const res = await getTableDdl(cid, db, row.name)
      ctxDdl.value = res.ddl || ''
      ctxDdlVisible.value = true
    } catch (err) {
      ElMessage.error(t('mv.ddlFailed', { detail: errMsg(err) }))
    }
  } else if (action === 'drop' && tab.cat !== 'tables') {
    // 视图 / 存储过程 / 函数 / 触发器 / 事件：**复用树右键「删除」那一套**
    //（DROP 按对象种类与方言生成、IF EXISTS 规则、详情页签与树节点的收尾都在 doDropObject 里），
    // 不在这里另写一份 —— 两份实现早晚会漂开，而 DROP 是删数据的事，漂开的代价最大。
    if (!guardWrite(cid, t('common.delete'))) return
    const ok = await confirmDropObject(node, db)
    if (ok) catListReloadTick.value++   // 删掉的那一行从清单里消失（组件 watch 这个 tick）
  } else if (action === 'drop') {
    // 与树上右键「删除表」同一套闸门与确认：先过只读/生产保护，再弹红色确认框。
    // 清单页是多行环境，误触概率比右键高 —— 确认必须走，且文案带全限定名。
    if (!guardWrite(cid, t('mv.dropTableTitle'))) return
    try {
      await ElMessageBox.confirm(
        t('mv.dropTableBody', { name: db ? db + '.' + row.name : row.name }),
        t('mv.dropTableTitle'),
        { type: 'error', confirmButtonText: t('mv.dropConfirm'), cancelButtonText: t('common.cancel') }
      )
    } catch { return }
    try {
      const res = await tableAction(cid, db, row.name, 'drop')
      if (res.success) {
        ElMessage.success(tMsg(res.message) || t('mv.opSuccess', { label: t('mv.dropTableTitle') }))
        catListReloadTick.value++
        // 该表的数据/结构页签一并关掉（与树上删除同一处理）
        const idx = tabs.value.findIndex(tb => (tb.type === 'table' || tb.type === 'detail') && tb.table === row.name && (tb.database || currentDb.value) === db && String(tb.connId || '') === cid)
        if (idx !== -1) tabs.value.splice(idx, 1)
        if (!tabs.value.find(tb => tb.id === activeTab.value)) {
          activeTab.value = tabs.value[tabs.value.length - 1]?.id || ''
        }
      } else {
        ElMessage.error(tMsg(res.message) || t('mv.opFail', { label: t('mv.dropTableTitle') }))
      }
    } catch (err) {
      ElMessage.error(errMsg(err))
    }
  } else if (action === 'indexes') {
    // 与 ctxShowIndexes 同一套状态与过滤（索引清单各库列名不一，按「任一字段=表名」过滤）
    ctxIndexTable.value = row.name
    ctxIndexCols.value = []
    ctxIndexRows.value = []
    ctxIndexVisible.value = true
    ctxIndexLoading.value = true
    try {
      const res = await listIndexes(cid, db)
      const rws = Array.isArray(res?.rows) ? res.rows : (Array.isArray(res) ? res : [])
      const cols = (Array.isArray(res?.columns) && res.columns.length) ? res.columns : Object.keys(rws[0] || {})
      let filtered = rws.filter(r => Object.values(r || {}).some(v => String(v) === row.name))
      if (!filtered.length) {
        const low = String(row.name).toLowerCase()
        filtered = rws.filter(r => Object.values(r || {}).some(v => String(v).toLowerCase().includes(low)))
      }
      ctxIndexCols.value = cols
      ctxIndexRows.value = filtered
    } catch (err) {
      ctxIndexVisible.value = false
      ElMessage.error(t('mv.loadIndexesFailed', { detail: errMsg(err) }))
    } finally {
      ctxIndexLoading.value = false
    }
  }
}

// 清单页「删除选中」：循环在**前端** + **确认框只弹一次**（与「批量删除连接」同一口径）。
// 每条 DROP 独立提交 —— 一条失败不影响后面那些，最后汇总「成功 N / 失败 M」。
// 单条删除复用各自的既有实现（表 → tableAction、其它对象 → doDropObject），
// 传 quiet 让它们别逐条弹提示、也别逐条刷树：逐条弹的话整批结果会被几十条 toast 淹掉。
const dropCatListRows = async (tab, e) => {
  const list = (Array.isArray(e?.rows) ? e.rows : []).filter(r => r && (r.name || r.id))
  if (!list.length) return
  const cid = String(e.connId || tab.connId || currentConnId.value || '')
  const db = e.database || tab.database || currentDb.value
  const isScript = tab.cat === 'scripts'
  const kindLabel = objCatLabel(tab.cat, connTypeOf(cid))
  if (!isScript && !guardWrite(cid, t('mv.batchDropTitle'))) return
  // 确认框只说「此操作不可恢复，确认执行？」：条数与名字在工具条（已选 N 项）和清单
  // 里本来就看得见，再塞进弹窗只会把提示撑成三行（一次删 300 多个时尤其难读）。
  try {
    await ElMessageBox.confirm(
      t('mv.batchDropBody'),
      t('mv.batchDropTitle'),
      { type: 'error', confirmButtonText: t('mv.dropConfirm'), cancelButtonText: t('common.cancel') }
    )
  } catch { return }
  const done = []
  const failed = []
  for (const row of list) {
    if (isScript) {
      // 脚本在 localStorage：删的就是本地那条记录（与树右键「删除脚本」同一函数）
      deleteScriptNode({ connId: cid, db, scriptId: row.id, label: row.name })
      done.push(row.name)
      continue
    }
    if (tab.cat === 'tables') {
      try {
        const res = await tableAction(cid, db, row.name, 'drop')
        if (res && res.success) done.push(row.name)
        else failed.push(row.name)
      } catch { failed.push(row.name) }
      continue
    }
    // 视图 / 过程 / 函数 / 触发器 / 事件：与右键「删除」同一套 DROP 生成（doDropObject）
    const kind = CAT_KIND[tab.cat] || 'table'
    const node = { kind, objectKind: kind, table: row.name, objectName: row.name, label: row.name, db, connId: cid }
    const ok = await doDropObject(node, db, kindLabel, { quiet: true })
    if (ok) done.push(row.name)
    else failed.push(row.name)
  }
  if (done.length) {
    // 被删对象的数据 / 结构 / 定义页签一并关掉（与单条删除同一处理，这里循环一遍）
    const gone = new Set(done.map(n => String(n)))
    tabs.value = tabs.value.filter(tb => {
      if (!['table', 'detail', 'object'].includes(tb.type)) return true
      if (String(tb.connId || '') !== cid) return true
      return !gone.has(String(tb.table || tb.objectName || ''))
    })
    if (!tabs.value.find(tb => tb.id === activeTab.value)) {
      activeTab.value = tabs.value[tabs.value.length - 1]?.id || ''
    }
    refreshCatNode(db, tab.cat, cid)   // 左侧树跟着刷新（quiet 路径里没逐条刷）
    catListReloadTick.value++
  }
  // 失败项把名字带出来（最多 5 个）：quiet 路径里没弹逐条原因，
  // 只说「N 个失败」用户不知道是哪个、也就没法单条重试。
  const failNames = failed.slice(0, 5).join('、') + (failed.length > 5 ? '…' : '')
  if (done.length && !failed.length) ElMessage.success(t('mv.batchDropOk', { n: done.length, kind: kindLabel }))
  else if (done.length) ElMessage.warning(t('mv.batchDropPart', { ok: done.length, fail: failed.length, names: failNames }))
  else ElMessage.error(t('mv.batchDropNone', { n: failed.length, kind: kindLabel, names: failNames }))
}

const openRedisDb = (data) => {
  openTab({
    id: 'redis:' + data.connId + ':' + data.db, type: 'nosql', collection: '*',
    database: data.db, kind: 'redis-db', label: data.db,
    connId: data.connId, connType: 'REDIS'
  })
}

const openDetail = async (data, kind) => {
  const db = data.db || currentDb.value
  const cid = data.connId ? String(data.connId) : (currentConnId.value ? String(currentConnId.value) : '')
  const id = tabKey('detail:' + data.table, cid)
  // 目标连接非当前连接：先切换上下文（树高亮 / 当前库）；页签自带 connId，不受影响
  if (data.connId && currentConnId.value && cid !== String(currentConnId.value)) {
    await selectConn(cid)
  }
  const existing = tabs.value.find(t => t.id === id)
  if (!existing) {
    tabs.value.push({ id, type: 'detail', table: data.table, database: db, connId: cid, label: data.table + t('mv.structureSuffix') })
  } else if (existing.database !== db) {
    existing.database = db
  }
  activeTab.value = id
}

// tabSeq 在页面刷新后归零，而快照恢复的页签仍占着 sql:1..N —— 直接 ++ 会撞上已有 id，
// openTab 撞见重复 id 只会切换不新建（表现为「生成 SQL 跳去了脚本 1」），所以取号前先查重
const nextSqlTabId = () => {
  let id
  do { id = 'sql:' + (++tabSeq) } while (tabs.value.some(t => t.id === id))
  return id
}

const newQueryTab = (opts = {}) => {
  const tab = {
    id: nextSqlTabId(), type: 'sql', label: t('mv.scriptN', { n: tabSeq }), scriptName: '', dirty: false,
    connId: opts.connId || currentConnId.value,
    database: opts.database || currentDb.value,
    initialSql: opts.initialSql || '',
    // 「生成 SQL」的异步加载态：true = 列还没回来，编辑器置灰 + 显示「SQL 正在加载中…」，
    // 列到了由发起方回填 initialSql 并把本位翻回 false
    sqlLoading: !!opts.sqlLoading
  }
  openTab(tab)
  // 返回 tabs 里的**代理**而非原始对象：调用方（如「生成 SQL」）在列返回后
  // 还要往 tab.initialSql 回填 —— 改原始对象不会触发响应式，编辑器会一直空着
  return tabs.value.find(t => t.id === tab.id) || tab
}

// ===== Ctrl/⌘ + K：唤起统一的 AI 助手入口（并直接切到「指令」页签）=====
// 命令面板的能力已整合进 AI 助手，界面只保留 AI 助手这一个入口
const onGlobalKey = (e) => {
  // Esc：退出多选（多选状态下最顺手的"取消"）
  if (e.key === 'Escape' && multiSel.value.length) {
    clearMultiSelect()
    return
  }
  // Ctrl+N：新建脚本页签（键位可在「设置 → 快捷键 → 通用」改）。
  // 这是**应用级**动作：焦点在编辑器里也能用（最常见的姿势就是敲完 SQL 顺手开一个新脚本），
  // 所以不走各视图的 useShortcutScope，而是在这里全局分发。
  // 两道守卫：设置页正在录制改键位时不响应（否则录 Ctrl+N 会顺手多开一个页签）、
  // 有可见弹层（对话框/消息框）时不响应（别把背影里的页面改了）。
  if (!isShortcutSuppressed() && !hasVisibleOverlay()
      && matchesShortcut(e, loadShortcuts()['app.newScript'])) {
    e.preventDefault()
    e.stopPropagation()
    newQueryTab()
    return
  }
  if ((e.ctrlKey || e.metaKey) && (e.key === 'k' || e.key === 'K')) {
    e.preventDefault()
    aiOpen.value = true
    nextTick(() => aiPanelRef.value?.openCommand?.())
  }
}

/**
 * 执行命令面板产出的操作计划。
 * 安全原则：只做「无副作用」动作（打开面板 / 把 SQL 插入编辑器等待用户确认），
 * 高危动作一律降级为提示或二次确认，绝不代用户直接写库。
 */
const onRunPlan = (actions) => {
  if (!Array.isArray(actions) || !actions.length) return
  for (const a of actions) {
    const p = a.params || {}
    try {
      if (a.type === 'open_query' || a.type === 'run_sql') {
        const sqlText = p.sql || ''
        if (!sqlText) continue
        insertSqlToActive(sqlText)
        ElMessage.success(a.type === 'run_sql' ? t('mv.sqlInsertedRun') : t('mv.sqlInserted'))
      } else if (a.type === 'create_index') {
        if (p.ddl) insertSqlToActive(p.ddl)
        ElMessage.warning(t('mv.indexDdlInserted'))
      } else if (a.type === 'open_panel') {
        const panel = p.panel || ''
        if (panel === 'ai') aiOpen.value = true
        else if (GOVERNANCE_TABS.includes(panel)) {
          governanceTab.value = panel
          governanceAutoRun.value = GOVERNANCE_AUTORUN_TABS.includes(panel)
          governanceOpen.value = true
        }
        else if (panel === 'governance') { governanceAutoRun.value = false; governanceOpen.value = true }
        else if (panel === 'settings') settingsOpen.value = true
        else if (panel === 'compare') openCompare()
        else if (panel === 'sync') syncDialogOpen.value = true
        else if (panel === 'newConn') openNewConn('')
        else if (panel === 'editConn' && conn.value) openConnDialog(conn.value)
      } else if (a.type === 'analyze_table') {
        aiOpen.value = true
        ElMessage.info(p.table ? t('mv.aiOpenedFor', { table: p.table }) : t('mv.aiOpened'))
      } else if (a.type === 'search') {
        ElMessage.info(t('mv.searchInTree', { keyword: (p.keyword || '') }))
      } else if (a.type === 'export_table') {
        ElMessage.info(t('mv.useExportInGrid') + (p.table ? t('mv.tableSuffix', { table: p.table }) : ''))
      } else if (a.type === 'answer') {
        if (p.text) {
          ElMessageBox.alert(String(p.text), t('mv.aiAnswer'), { showConfirmButton: true, customClass: 'dc-cmd-answer' }).catch(() => {})
        }
      }
    } catch (e) {
      ElMessage.error(e?.message || t('mv.actionFailed'))
    }
  }
}

onBeforeUnmount(() => { window.removeEventListener('keydown', onGlobalKey) })

// 数据表格的「AI 筛选」结果 → 在新 SQL 页签中打开，便于用户确认后再执行
const onOpenQueryFromTable = (payload) => {
  if (!payload || !payload.sql) return
  newQueryTab({
    connId: payload.connId || (currentConnId.value ? String(currentConnId.value) : ''),
    database: payload.database || currentDb.value,
    initialSql: payload.sql
  })
}

const onScriptSave = (tabId, name) => {
  const t = tabs.value.find(x => x.id === tabId)
  if (t) { t.scriptName = name; t.dirty = false }
  // 保存后立刻存一次会话快照：保证刷新回来看到的是刚保存的内容
  scheduleSaveSession()
}

// 编辑器内容变化（防抖后上报）：更新页签快照里的 SQL
const onScriptSqlChange = (tabId, val) => {
  const t = tabs.value.find(x => x.id === tabId)
  if (t && typeof val === 'string') t.initialSql = val
  scheduleSaveSession()
}

const onScriptDirty = (tabId, dirty) => {
  const t = tabs.value.find(x => x.id === tabId)
  if (t) { t.dirty = dirty }
}

// 编辑器内切换连接
// 只把新连接写回该脚本页签（不切全局连接：编辑器换连接不该清掉别人的页签）。
// 不写回的话，刷新后页签仍按旧连接还原 —— 表现为「换过连接又变回去 / 报原连接不可用」。
const onEditorConnChange = (tabId, connId) => {
  if (!connId) return
  const tab = tabs.value.find(x => x.id === tabId)
  if (!tab) return
  tab.connId = String(connId)
  tab.connName = (allConnections.value.find(x => String(x.id) === String(connId)) || {}).name || connNameOf(connId)
  scheduleSaveSession()
}

// 编辑器内切换数据库
/** 编辑器按名字把失效的连接接回后，把新 id 写进页签 —— 快照从此不再引用旧 id */
const onScriptConnRebind = (tabId, connId) => {
  const tab = tabs.value.find(x => x.id === tabId)
  if (!tab || !connId) return
  tab.connId = String(connId)
  tab.connName = (allConnections.value.find(x => String(x.id) === String(connId)) || {}).name || tab.connName || ''
  scheduleSaveSession()
}

const onEditorDbChange = (db) => {
  if (db && db !== currentDb.value) {
    setCurrentDb(db)
    refreshAllTables()
  }
}

const sqlViewRefs = {}
const setSqlRef = (id, el) => { if (el) sqlViewRefs[id] = el; else delete sqlViewRefs[id] }

const doClose = (id) => {
  const idx = tabs.value.findIndex(t => t.id === id)
  if (idx === -1) return
  tabs.value.splice(idx, 1)
  delete sqlViewRefs[id]
  // 只有点常驻页签（AI 助手 / 知识库）自己的 × 才会关掉它：同步「常驻」状态
  if (GLOBAL_TABS.some(g => g.id === id)) {
    globalTabState.value = {
      ...globalTabState.value,
      [id]: { open: false, index: globalTabState.value[id]?.index || 0 }
    }
  }
  if (activeTab.value === id) {
    activeTab.value = tabs.value[idx] ? tabs.value[idx].id : (tabs.value[idx - 1]?.id || '')
  }
}

const closeTab = async (id) => {
  const tab = tabs.value.find(x => x.id === id)
  if (tab && tab.type === 'sql' && tab.dirty) {
    let action = 'cancel'
    try {
      await ElMessageBox.confirm(
        t('mv.scriptUnsaved', { name: tabLabel(tab) }),
        t('mv.unsavedTitle'),
        {
          type: 'warning',
          confirmButtonText: t('common.save'),
          cancelButtonText: t('mv.dontSave'),
          distinguishCancelAndClose: true,
          showClose: true,
          closeOnClickModal: false
        }
      )
      action = 'save'
    } catch (e) {
      // cancel = 点「不保存」→ 直接弃用；close = 点右上角 X / ESC → 取消关闭
      action = e === 'cancel' ? 'discard' : 'cancel'
    }
    if (action === 'cancel') return
    if (action === 'save') {
      let ok
      try { ok = await (sqlViewRefs[id] ? sqlViewRefs[id].saveForClose() : true) } catch { ok = false }
      if (ok === false) return
    }
  }
  // 事务未提交：关页签 = 回滚 —— 先问一声（回滚并关闭 / 留下来自己提交）
  if (tab && tab.type === 'sql' && sqlViewRefs[id]) {
    let txOk = true
    try { txOk = await sqlViewRefs[id].txForClose() } catch { txOk = false }
    if (!txOk) return
  }
  doClose(id)
}

// ===== Tab 右键菜单 =====
const tabCtxMenu = ref({ show: false, x: 0, y: 0, tabId: '' })
const showTabCtxMenu = (e, tab) => {
  tabCtxMenu.value = { show: true, x: e.clientX, y: e.clientY, tabId: tab.id }
  nextTick(() => {
    const el = document.querySelector('.tab-ctx-menu')
    if (!el) return
    const rect = el.getBoundingClientRect()
    if (rect.right > window.innerWidth) tabCtxMenu.value.x = window.innerWidth - rect.width - 4
    if (rect.bottom > window.innerHeight) tabCtxMenu.value.y = window.innerHeight - rect.height - 4
  })
}
const closeTabCtxMenu = () => { tabCtxMenu.value.show = false }
window.addEventListener('scroll', closeTabCtxMenu, true)

const tabCtxClose = (mode) => {
  const targetId = tabCtxMenu.value.tabId
  const idx = tabs.value.findIndex(t => t.id === targetId)
  if (idx === -1) return
  // 常驻页签（AI 助手 / 知识库）：只认它自己页签上的 ×，
  // 「关闭其它 / 关闭左侧 / 关闭右侧 / 全部关闭」都不会把它们带走
  switch (mode) {
    case 'self':
      closeTab(targetId)
      break
    case 'others':
      tabs.value = tabs.value.filter(t => t.id === targetId || isGlobalTab(t))
      activeTab.value = targetId
      break
    case 'left':
      tabs.value = tabs.value.filter((t, i) => i >= idx || isGlobalTab(t))
      if (!tabs.value.find(t => t.id === activeTab.value)) activeTab.value = targetId
      break
    case 'right':
      tabs.value = tabs.value.filter((t, i) => i <= idx || isGlobalTab(t))
      if (!tabs.value.find(t => t.id === activeTab.value)) activeTab.value = targetId
      break
    case 'all':
      tabs.value = tabs.value.filter(isGlobalTab)
      if (!tabs.value.find(t => t.id === activeTab.value)) activeTab.value = tabs.value[0]?.id || ''
      break
  }
  closeTabCtxMenu()
}

// 表结构页里删除/重命名表后：关闭「对象详情/数据」页签并刷新树。
// 注意只关这类页签 —— 原来无脑关「当前活动页签」，若此刻活动的是 AI 助手页签会被误关
const onDetailDeleted = () => {
  const t = tabs.value.find(x => x.id === activeTab.value)
  if (t && (t.type === 'table' || t.type === 'detail' || t.type === 'object' || t.type === 'form')) {
    closeTab(activeTab.value)
  }
  refreshTree()
}

// 表格分页拿到精确 COUNT 后，同步刷新左侧树节点行数（仅当前打开的表，不开销批量查询）
const onUpdateTableRows = ({ connId, database, table, rows }) => {
  if (!connId || !database || !table) return
  // lazy 模式下表节点由 el-tree 内部管理，需通过 node-key 定位后修改 node.data
  const key = 'table:' + connId + ':' + database + ':' + table
  // 写进响应式表：COUNT(*) 回填的行数必须让模板一定看得到（只改 node.data 时实测不刷新）
  tableRows.value[key] = rows
  const node = treeRef.value?.getNode(key)
  if (node && node.data) {
    node.data.rows = rows
  }
}

// 展开库/schema 后异步回填各表的真实行数。
// 树里的行数来自 listTables 的 TABLE_ROWS，而它只是统计估算值：Doris、ClickHouse 等在未 ANALYZE
// 时恒为 0、MySQL 的 InnoDB 在没统计时干脆是 NULL，会出现「表里明明有数据、树上却没有数字」
// 或者「空表与取不到长得一样」。这里另发一次批量 COUNT(*) 把精确值写回节点。
//
// `onlyMissing = true`：只查**还不知道行数**的表。被动展开走这条 —— 否则每次展开
// （包括命中持久缓存那种）都会对着整库重跑一遍 COUNT(*)，300 张表的库就是 300 条查询，
// 而树上的数字多数时候没变。显式「刷新」传 false：用户要的就是最新值。

const fillRealRowCounts = async (connId, db, tables, onlyMissing = false) => {
  let names = (Array.isArray(tables) ? tables : [])
    .filter(t => (t.type || 'TABLE') === 'TABLE')
    .map(t => t.name)
    .filter(Boolean)
  if (onlyMissing) {
    names = names.filter(name => tableRows.value['table:' + connId + ':' + db + ':' + name] == null)
  }
  if (!connId || !db || !names.length) return
  // **分批**：一次把几百张表塞进一个请求时，后端是一张一张 COUNT(*)，
  // 慢表/个别表超时就被跳过（后端注释：「单张表统计失败不该让整次回填失败」）——
  // 表现就是"同一个库里有的表有行数、有的没有"。而"空表"要显示 0 恰恰**只能**靠这次
  // 精确回填（估算那条 SQL 故意把 0 当成"不知道"→ null，见 dialect.rs 的 table_rows）。
  // 所以按小批走：单批失败不影响其它批，空表也能稳定拿到 0。
  //
  // 批次**特意取小**：实测后端是**一张一张** COUNT(*)（339 张表一次请求要 52 秒！），
  // 那段时间界面上就是"有的表有数字、有的空着"。20 张约 2~3 秒，第一批回来就开始填，
  // 后面逐批补齐 —— 用户看到的是一条条填上，而不是干等一分钟。
  const CHUNK = 20
  for (let i = 0; i < names.length; i += CHUNK) {
    try {
      const counts = await getTableCounts(connId, db, names.slice(i, i + CHUNK))
      if (!counts) continue
      // 等一帧让 el-tree 先按估算值建出节点，再回填精确行数
      await nextTick()
      Object.keys(counts).forEach(name => {
        const n = counts[name]
        // `n >= 0`：**0 要显示**（这张表是空的）；取不到的表后端根本不返回该键（"不知道"）
        if (typeof n === 'number' && n >= 0) {
          onUpdateTableRows({ connId, database: db, table: name, rows: n })
        }
      })
    } catch (e) {
      // 这一批失败不影响其它批：保留估算值
    }
  }
}

// 对象（过程/函数/视图/触发器/事件）重命名成功后：同步已打开的对象详情页签与可视化编辑页签
const applyRenameObjectTabs = (type, oldName, newName) => {
  if (!type || !oldName || !newName) return
  tabs.value.forEach((t) => {
    // 对象详情页签：type='object'，id 形如 "view:名" 或 "object:view:名"
    if (t.type === 'object' && t.objectName === oldName) {
      const oldId = t.id
      t.objectName = newName
      // id 形如 "view:名@连接"，重建时保留连接后缀
      t.id = tabKey(String(oldId).startsWith('object:') ? 'object:' + type + ':' + newName : type + ':' + newName, t.connId)
      if (t.label) t.label = String(t.label).replace(oldName, newName)
      if (activeTab.value === oldId) activeTab.value = t.id
    }
    // 可视化编辑页签（ObjectFormTab）：对象名挂在 tab.object.name 上
    if (t.type === 'form' && t.object && t.object.name === oldName) {
      t.object = { ...t.object, name: newName }
      if (t.label) t.label = String(t.label).replace(oldName, newName)
    }
  })
}

// 表重命名成功后：同步已打开的 数据/结构 页签（table/id/label）
const applyRenameTabs = (data, newName) => {
  if (!data || !newName) return
  const oldName = data.oldName || data.table
  const db = data.db || currentDb.value
  tabs.value.forEach((t) => {
    if (t.table === oldName && (t.database || currentDb.value) === db) {
      t.table = newName
      // id 形如 "table:名@连接"，前缀判断 + 保留连接后缀（重命名只换名字）
      const oldId = String(t.id || '')
      if (oldId.startsWith('detail:')) {
        t.id = tabKey('detail:' + newName, t.connId)
        t.label = newName + t('mv.structureSuffix')
      } else if (oldId.startsWith('table:')) {
        t.id = tabKey('table:' + newName, t.connId)
        t.label = newName
      }
      if (activeTab.value === oldId) activeTab.value = t.id
    }
  })
}

const onMainTabChange = () => {
  // 切换 tab 后，让内容区组件重新计算布局（表格高度等）
  nextTick(() => {
    window.dispatchEvent(new CustomEvent('dc-tab-change'))
    setTimeout(() => window.dispatchEvent(new CustomEvent('dc-tab-change')), 80)
  })
}

// ===== 页签拖拽排序 =====
// 只改 tabs 数组的顺序：页签栏、内容区、会话存档都从它派生，改一处即可。
// 用原生 HTML5 拖拽而不是引第三方库，页签这点需求不值得多一个依赖。
const dragTabId = ref('')
const dragOverTabId = ref('')
// 落点在目标页签的**左半还是右半**：决定插到它前面还是后面。
// 只知道"拖到了哪个页签"是不够的 —— 那样靠右拖也会插到前面去，指示条也就画不准。
const dragOverSide = ref('')

const onTabDragStart = (e, tab) => {
  dragTabId.value = tab.id
  if (e.dataTransfer) {
    e.dataTransfer.effectAllowed = 'move'
    // Firefox 不设置数据就根本不触发拖拽，这行不能省
    e.dataTransfer.setData('text/plain', tab.id)
  }
}

const onTabDragOver = (e, tab) => {
  if (!dragTabId.value || dragTabId.value === tab.id) return
  e.preventDefault()   // 不阻止默认行为就不会触发 drop
  if (e.dataTransfer) e.dataTransfer.dropEffect = 'move'
  dragOverTabId.value = tab.id
  const el = e.currentTarget || e.target
  if (el && el.getBoundingClientRect) {
    const r = el.getBoundingClientRect()
    dragOverSide.value = e.clientX < r.left + r.width / 2 ? 'before' : 'after'
  }
}

const onTabDrop = (e, tab) => {
  e.preventDefault()
  const from = dragTabId.value
  const side = dragOverSide.value
  dragTabId.value = ''
  dragOverTabId.value = ''
  dragOverSide.value = ''
  if (!from || from === tab.id) return
  const arr = [...tabs.value]
  const fi = arr.findIndex(t => t.id === from)
  if (fi < 0) return
  const [moved] = arr.splice(fi, 1)
  // 先把自己摘掉再找落点：往右拖时目标索引会因此少一位，
  // 不重算的话「落在右半」就会插到左边去（这正是改之前的表现）
  let at = arr.findIndex(t => t.id === tab.id)
  if (at < 0) return
  if (side === 'after') at += 1
  arr.splice(at, 0, moved)
  tabs.value = arr
  // 常驻页签的位置记录要跟着更新，否则切走再切回来会被按旧位置插回
  saveConnState()
}

const onTabDragEnd = () => { dragTabId.value = ''; dragOverTabId.value = ''; dragOverSide.value = '' }

// ===== 整条页签栏都是落点 =====
// 页签自己的 dragover 只覆盖「标签文字」那一小块 —— 页签之间的缝隙、最后一个页签右边的
// 空白都落不下去（想"挪到最后"就得精准压在最后一个页签的右半上，很难）。
// 所以再加一层"按指针位置解析落点"的监听，挂在内容区上、用「指针是否在页签栏那条带内」当闸门
// （指针在下面的数据区时不插手）。
const TABS_STRIP_GUARD = 8   // 页签栏下沿再多给 8px，正好压在边界上也不至于失效

const tabStripHeaderEl = () => {
  const host = document.querySelector('.dc-tabs')
  return host ? host.querySelector('.el-tabs__header') : null
}

const inTabStrip = (e) => {
  const header = tabStripHeaderEl()
  if (!header) return false
  return e.clientY <= header.getBoundingClientRect().bottom + TABS_STRIP_GUARD
}

/**
 * 按指针横坐标解出「落在哪个页签的哪一侧」：
 * 落在某页签左半 → before、右半 → after；落在两页签之间的缝隙 → 归到右边那个的 before；
 * 落在最后一个页签右边（那片空白）→ 追加到末尾。DOM 里的页签顺序与 tabs 数组一致，按索引取即可。
 */
const resolveTabDropTarget = (clientX) => {
  const host = document.querySelector('.dc-tabs')
  if (!host) return null
  const items = [...host.querySelectorAll('.el-tabs__item')]
  if (!items.length) return null
  for (let i = 0; i < items.length; i++) {
    const r = items[i].getBoundingClientRect()
    if (clientX < r.left) return { tab: tabs.value[i], side: 'before' }
    if (clientX <= r.right) {
      return { tab: tabs.value[i], side: clientX < r.left + r.width / 2 ? 'before' : 'after' }
    }
  }
  return { tab: tabs.value[items.length - 1], side: 'after' }
}

const onTabsStripDragOver = (e) => {
  if (!dragTabId.value || !inTabStrip(e)) return
  const hit = resolveTabDropTarget(e.clientX)
  if (!hit || !hit.tab) return
  e.preventDefault()   // 不阻止默认行为就不会触发 drop
  if (e.dataTransfer) e.dataTransfer.dropEffect = 'move'
  dragOverTabId.value = hit.tab.id
  dragOverSide.value = hit.side
}

const onTabsStripDrop = (e) => {
  if (!dragTabId.value || !inTabStrip(e)) return
  const hit = resolveTabDropTarget(e.clientX)
  if (!hit || !hit.tab) return
  dragOverSide.value = hit.side   // 落点方向按"位置解析"的结果为准，再交给同一个 onTabDrop
  onTabDrop(e, hit.tab)
}

const onTabsStripDragLeave = (e) => {
  if (!dragTabId.value) return
  // 在页签栏内部元素之间挪动也会触发 dragleave，只有**真的离开**这条带才清掉落点
  if (inTabStrip(e)) return
  dragOverTabId.value = ''
  dragOverSide.value = ''
}

/**
 * 顶部「AI 助手」：打开中央工作区形态（与「表数据 / SQL 查询」并列的 Tab）。
 * 侧栏形态（Ctrl/⌘+K）保留用于「边看数据边问」，两者共用同一个 AiPanel 组件。
 */
const toggleAi = () => {
  openTab({ id: 'ai:studio', type: 'ai', label: t('empty.aiAssistant') })
}

/**
 * 启动即摆出「AI 助手」页签（用户要求：每次打开软件都能直接看到它）。
 * 只补不抢：刷新恢复出来的页签仍是原来那个活动页签，AI 助手只是挂在那儿；
 * 全新启动（一张页签都没有）时它自然成为当前页签。已经开着就不重复插。
 */
const ensureAiStudioTab = () => {
  const id = 'ai:studio'
  if (!tabs.value.some(t => t.id === id)) {
    tabs.value.push({ id, type: 'ai', label: t('empty.aiAssistant') })
    globalTabState.value = {
      ...globalTabState.value,
      [id]: { open: true, index: tabs.value.length - 1 }
    }
  }
  if (!activeTab.value) activeTab.value = id
}

/**
 * AI 助手输入框里的「斜杠命令」要求打开某个面板时由此接管。
 * 面板归属留在 MainView，AI 助手只发意图，避免两个组件互相耦合。
 */
/** 首页「数据工具」直达治理页签：质量规则 / 质量分析（与 AI 面板命令同一套定位逻辑） */
const openGovernance = (tab) => {
  governanceTab.value = tab
  governanceAutoRun.value = GOVERNANCE_AUTORUN_TABS.includes(tab)
  governanceOpen.value = true
}
const onAiPanelCommand = (key) => {
  // 治理的四个页签可以直接被点名打开（敏感数据 / 数据容量 / 质量规则 / 质量分析）；
  // 敏感数据 / 数据容量属于「点开即出结果」的扫描，跳过去就直接开跑
  if (GOVERNANCE_TABS.includes(key)) {
    governanceTab.value = key
    governanceAutoRun.value = GOVERNANCE_AUTORUN_TABS.includes(key)
    governanceOpen.value = true
  }
  else if (key === 'governance') { governanceAutoRun.value = false; governanceOpen.value = true }
  else if (key === 'settings') settingsOpen.value = true
  else if (key === 'compare') openCompare()
  else if (key === 'sync') syncDialogOpen.value = true
  // 连接管理：新建走数据源选择器，编辑直接打开当前连接的表单
  else if (key === 'newConn') openNewConn('')
  else if (key === 'editConn') {
    if (conn.value) openConnDialog(conn.value)
    else ElMessage.warning(t('mv.pickConnFirst'))
  }
}
/* 插入编辑器：**只写入、不执行**。
   以前 AI 结果里点「插入并执行」会直接跑 —— 那段 SQL 可能是 UPDATE/DELETE，
   一句"帮我优化"就可能连跑一遍改数据；现在一律落到编辑器，执行与否由人点。 */
const insertSqlToActive = (sql) => {
  const active = tabs.value.find(t => t.id === activeTab.value)
  if (active && active.type === 'sql') {
    // 已有 SQL 标签页：通过事件广播，由编辑器插到光标处
    window.dispatchEvent(new CustomEvent('dc-insert-sql', { detail: sql }))
  } else {
    // 新建标签页：通过 initialSql prop 传递，避免 Monaco 未初始化导致注入失败
    newQueryTab({ initialSql: sql })
  }
}

// 树节点右键：表/视图/对象走 .ctx-menu；folder/conn/category 走 .tree-ctx-menu
const onTreeNodeContextMenu = (e, data) => {
  if (data.kind === 'table' || data.kind === 'view'
      || data.kind === 'function' || data.kind === 'procedure'
      || data.kind === 'trigger' || data.kind === 'event' || data.kind === 'user') {
    ctxMenu.value = {
      show: true, x: e.clientX, y: e.clientY,
      subKey: null,
      data: { ...data, objectKind: data.kind }
    }
    // 「生成 SQL」要按真实列结构出模板 —— 趁用户悬停子菜单的这点时间**先把列查了**
    // （见 ctxGenSql）：点下去时 promise 多半已就位，页签不用先等一次 columns 往返。
    ctxColsPromise = (data.connId && data.db)
      ? listColumns(data.connId, data.db, data.table || data.label).catch(() => [])
      : null
    nextTick(() => {
      const el = document.querySelector('.ctx-menu')
      if (!el) return
      const rect = el.getBoundingClientRect()
      if (rect.right > window.innerWidth) ctxMenu.value.x = window.innerWidth - rect.width - 4
      if (rect.bottom > window.innerHeight) ctxMenu.value.y = window.innerHeight - rect.height - 4
    })
    treeCtxMenu.value.show = false
  } else if (data.kind === 'env-folder') {
    showTreeCtxMenu(e, 'env-folder', data.env, null)
    ctxMenu.value.show = false
  } else if (data.kind === 'conn') {
    // 新建/新建脚本等操作继承连接所在的"目录"（environment），避免新数据源落到不可见分组
    showTreeCtxMenu(e, 'conn', data.environment || data.env, data)
    ctxMenu.value.show = false
  } else if (data.kind === 'catalog') {
    // catalog 节点右键：它下面那层库是单独查出来的（`?catalog=`），
    // 所以能做的事就是"刷新这份列表"和"在这个连接下新建查询"。
    // 库那一套动作（打开数据库 / 查看建库语句 / 转储）对 catalog 不适用，别硬套 ——
    // 套了只会是点下去报错或打开一个不存在的库。
    showTreeCtxMenu(e, 'catalog', '', data)
    ctxMenu.value.show = false
  } else if (data.kind === 'db') {
    // 数据库节点右键
    showTreeCtxMenu(e, 'db', '', data)
    ctxMenu.value.show = false
  } else if (data.kind === 'schema') {
    // schema 节点没有专属动作：能做的事与所属库基本一致（新建查询 / 查看建库语句 / 转储 /
    // 查找…），所以复用「库」的菜单。
    // 但有两处必须换值：菜单里的动作都按 `db` 取库名，而 schema 节点的 `db` 是「库.schema」
    // （树节点 id 需要它），直接复用会让「转储 / 查找」拿到一个带点的库名。换成 `realDb`。
    // 之前这里**根本没有 schema 分支** —— 模板里那段 schema 菜单是死的，右键 schema 毫无反应。
    showTreeCtxMenu(e, 'schema', '', { ...data, db: data.realDb || data.db })
    ctxMenu.value.show = false
  } else if (data.kind === 'collection') {
    // NoSQL collection / key / index 右键
    ctxMenu.value = {
      show: true, x: e.clientX, y: e.clientY,
      subKey: null,
      data: { ...data, objectKind: 'collection' }
    }
    nextTick(() => {
      const el = document.querySelector('.ctx-menu')
      if (!el) return
      const rect = el.getBoundingClientRect()
      if (rect.right > window.innerWidth) ctxMenu.value.x = window.innerWidth - rect.width - 4
      if (rect.bottom > window.innerHeight) ctxMenu.value.y = window.innerHeight - rect.height - 4
    })
    treeCtxMenu.value.show = false
  } else if (data.kind === 'category') {
    // 分类目录：新建对象 / 刷新
    showTreeCtxMenu(e, 'category', '', data)
    ctxMenu.value.show = false
  } else if (data.kind === 'script') {
    // 脚本节点：右键给菜单（查看 / 重命名 / 删除）—— 以前右键直接弹删除确认，
    // 想看一眼脚本内容还得双击，误触删除更没有退路
    showTreeCtxMenu(e, 'script', '', data)
    ctxMenu.value.show = false
  } else {
    // db / placeholder 等不弹菜单
    e.preventDefault?.()
  }
}

// 树空白区右键：新建连接 / 新建分组
const onTreeAreaContextMenu = (e) => {
  // 只在没点到节点时触发（el-tree 的 @node-contextmenu 已先 stop）
  if (e.target.closest('.el-tree-node__content')) return
  showTreeCtxMenu(e, 'blank', '', null)
  ctxMenu.value.show = false
}

const showTreeCtxMenu = (e, kind, env, data) => {
  treeCtxMenu.value = {
    show: true, x: e.clientX, y: e.clientY, kind, env,
    cat: data?.cat || '', db: data?.db || '', data
  }
  // 防止超出右/下边界
  nextTick(() => {
    const el = document.querySelector('.tree-ctx-menu')
    if (!el) return
    const rect = el.getBoundingClientRect()
    if (rect.right > window.innerWidth) treeCtxMenu.value.x = window.innerWidth - rect.width - 4
    if (rect.bottom > window.innerHeight) treeCtxMenu.value.y = window.innerHeight - rect.height - 4
  })
}

const ctxSub = (key) => { ctxMenu.value.subKey = key }
const closeCtxMenu = () => { ctxMenu.value.show = false; ctxMenu.value.subKey = null }
// 具名而非匿名：匿名函数没法 removeEventListener，卸载后就永远留在 window 上了
const onCtxMenuEscape = (e) => { if (e.key === 'Escape') closeCtxMenu() }
// 点外部关闭统一走 ctxOutsideGuard（捕获阶段，见 closeTreeCtxMenu 那段）。
// 原先这里还单独挂了一份冒泡期的 click —— 树节点/页签/顶栏上的 .stop 会让它收不到事件，
// 而且重挂组件时容易叠份，已并入 guard。
window.addEventListener('keydown', onCtxMenuEscape)

// ====== 表右键菜单操作 ======
const ctxOpenData = async () => {
  if (!ctxMenu.value.data) return
  await openTable(ctxMenu.value.data)
  closeCtxMenu()
}
const ctxOpenDetail = async () => {
  if (!ctxMenu.value.data) return
  await openDetail(ctxMenu.value.data, ctxMenu.value.data.objectKind)
  closeCtxMenu()
}
const ctxRenameTable = () => {
  const d = ctxMenu.value.data
  if (!d || !d.connId) return
  if (!guardWrite(d.connId || currentConnId.value, t('common.rename'))) { closeCtxMenu(); return }
  renameTableCtx.value = { connId: d.connId, db: d.db || currentDb.value, oldName: d.table }
  closeCtxMenu()
  renameTableVisible.value = true
}
// 重命名表（表单 / 执行在 RenameTableDialog.vue，成功后同步已打开页签并刷新分类节点）
const onTableRenamed = ({ connId, db, oldName, newName }) => {
  applyRenameTabs({ db, oldName }, newName)
  refreshCatNode(db, 'tables', connId)
}

// 重命名对象（存储过程/函数/视图/触发器/事件）：右键菜单入口，成功后同步页签并刷新对应分类节点。
// 对象节点不带 connId/db，回退到当前连接的库上下文（与 objEditDdl / objDrop 一致）
const ctxRenameObject = () => {
  const d = ctxMenu.value.data
  if (!d) return
  if (!guardWrite(d.connId || currentConnId.value, t('common.rename'))) { closeCtxMenu(); return }
  renameObjectCtx.value = {
    connId: d.connId || currentConnId.value,
    db: d.db || currentDb.value,
    type: d.objectKind,
    oldName: objName(d)
  }
  closeCtxMenu()
  renameObjectVisible.value = true
}
// 重命名对象（表单 / 预览 / 执行在 RenameObjectDialog.vue）
const onObjectRenamed = ({ connId, db, type, oldName, newName }) => {
  applyRenameObjectTabs(type, oldName, newName)
  const cat = OBJ_CAT[type]
  if (cat) refreshCatNode(db, cat, connId)
}
const ctxShowDdl = async () => {
  if (!ctxMenu.value.data) return
  const d = ctxMenu.value.data
  closeCtxMenu()
  try {
    const res = await getTableDdl(ctxConnId(d), d.db || currentDb.value, d.table)
    ctxDdl.value = res.ddl || ''
    ctxDdlVisible.value = true
  } catch (e) { ElMessage.error(t('mv.ddlFailed', { detail: errMsg(e) })) }
}
const ctxOpenImport = () => {
  const d = ctxMenu.value.data
  if (!d) return
  // 前置闸门：只读 / 生产保护 → 点击即拦，**不打开导入弹窗**（用户反馈：不要等导完再判定）
  if (!guardWrite(d.connId || currentConnId.value, t('menu.importData'))) { closeCtxMenu(); return }
  ctxImportTarget.value = { ...d, db: d.db || currentDb.value }
  closeCtxMenu()
  ctxImportVisible.value = true
}
// 导入数据成功后刷新树（文件选择 / 上传在 ImportDataDialog.vue）
const onImportDone = () => refreshTree()

// 打开「数据生成」弹窗：快照右键命中的表（含所属连接，避免跨连接串台）
const ctxOpenDataGen = () => {
  const d = ctxMenu.value.data
  if (!d) return
  const cid = d.connId || currentConnId.value
  if (!guardWrite(cid, t('menu.dataGen'))) { closeCtxMenu(); return }
  ctxDataGenTarget.value = { ...d, connId: cid, db: d.db || currentDb.value }
  closeCtxMenu()
  ctxDataGenVisible.value = true
}
// 生成成功后刷新树（字段规则与数据在 DataGenDialog.vue）
const onDataGenDone = () => refreshTree()

// 复制文本到剪贴板（navigator.clipboard 不可用时降级 textarea + execCommand）
const copyText = (text, tip) => {
  const fallback = () => {
    const ta = document.createElement('textarea')
    ta.value = text
    ta.style.position = 'fixed'
    ta.style.opacity = '0'
    document.body.appendChild(ta)
    ta.select()
    try { document.execCommand('copy'); ElMessage.success(tip) } catch { ElMessage.error(t('sqlq.copyFailed')) }
    document.body.removeChild(ta)
  }
  if (navigator.clipboard?.writeText) {
    navigator.clipboard.writeText(text).then(() => ElMessage.success(tip)).catch(fallback)
  } else {
    fallback()
  }
}

// 复制表/对象 DDL（弹窗内复制按钮）
const copyCtxDdl = () => copyText(ctxDdl.value || '', t('mv.ddlCopied'))

// 复制建库语句（弹窗内复制按钮）
const copyDbDdl = () => copyText(dbDdlText.value || '', t('mv.createDbCopied'))

/* 插入编辑器：DDL 弹窗里的主按钮，走与「生成 SQL」同一条通道（insertSqlToActive）——
   当前页签是 SQL 编辑器就插到光标处，否则新开一个脚本页签。看完 DDL 想改一改、
   或者在它基础上再写点东西时，不用先复制再粘。 */
const insertCtxDdl = () => {
  if (!ctxDdl.value) return
  insertSqlToActive(ctxDdl.value)
  ctxDdlVisible.value = false
}
const insertDbDdl = () => {
  if (!dbDdlText.value) return
  insertSqlToActive(dbDdlText.value)
  dbDdlVisible.value = false
}

// 按数据库类型生成标识符引用（反引号 / 方括号 / 双引号），引号风格来自类型注册表
// type 可选：不传时回退到当前连接类型（兼容原有调用方）；传了则按目标连接类型生成（如跨连接生成 SQL）
const quoteIdent = (name, type) => {
  const s = String(name ?? '')
  const style = quoteStyleOf(type || conn.value?.type)
  if (style === 'BACKTICK') return '`' + s.replace(/`/g, '``') + '`'
  if (style === 'BRACKET') return '[' + s + ']'
  return '"' + s.replace(/"/g, '""') + '"'
}

/**
 * 「删除 / 改名对象」时写在对象名前面的**容器名**：模式型数据库取**模式**（树上 `db` 是
 * 「库.模式」，如 Oracle 的 `FREE.SYS` → `SYS`、PG 的 `succbi.dbo` → `dbo`），
 * 其余取**库名**（MySQL / ClickHouse / Doris 的树只有库这一层）。
 *
 * 为什么非带不可：对象名不带容器时按**会话默认库/模式**解析，树上点一个不在默认里的对象
 * 就会「引用了不存在的对象 / 未找到」—— 与"取对象定义那次不带 owner 报 ORA-31603"同一个坑。
 *
 * 单库型（SQLite 的文件名、H2 的内存库名）**不能**当容器用，直接不写。
 */
const dropContainer = (db, connType) => {
  const raw = String(db || '').trim()
  if (!raw) return ''
  const ct = String(connType || '').toUpperCase()
  if (['SQLITE', 'H2'].includes(ct)) return ''
  // 容器是「模式」的两类：① types/*.js 里 schemaLevel === 'schema'；
  // ② 没有「库」这一层的类型（Oracle / DM 的 hideDbLevel）—— 它们的模式节点同样把
  //    `库.模式` 拼在 `db` 上（见 schemaNodesOf），容器只能取模式那段。
  // 原来这张 6 项名单与上面的 schemaLevel 是同一件事，只是漏了 hideDbLevel 这一支。
  if (schemaLevelOf(ct) !== 'schema' && !hideDbLevelOf(ct)) return raw
  const i = raw.lastIndexOf('.')
  return i >= 0 ? raw.slice(i + 1) : raw
}

const ctxCopyName = () => {
  if (!ctxMenu.value.data) return
  const d = ctxMenu.value.data
  closeCtxMenu()
  copyText(d.table, t('mv.tableNameCopied'))
}

// 视图 / 存储过程 / 函数 / 触发器 / 事件：复制对象名称
const ctxCopyObjName = () => {
  const d = ctxMenu.value.data
  if (!d) return
  closeCtxMenu()
  copyText(objName(d), t('mv.nameCopied'))
}

// ====== 右键「查看索引」（只读快照）======
// 拿该连接**整库**的索引清单，再按表名过滤 —— 而不是让后端"按表查"：
// 各库的索引元数据 SQL 差异极大（已在 dialect 里逐库写好），加一个 table 参数就得把
// 那些 SQL 全再写一遍；而索引总量很小（一张表几条、一个库几十条），UI 侧过滤是廉价的。
const ctxIndexVisible = ref(false)
const ctxIndexLoading = ref(false)
const ctxIndexTable = ref('')
const ctxIndexCols = ref([])
const ctxIndexRows = ref([])

// ====== 右键「索引建议」（规则式分析 + 试建/撤销闭环）======
const ctxIndexAdviceVisible = ref(false)
const ctxIndexAdviceTable = ref('')
const ctxIndexAdviceConn = ref('')
const ctxIndexAdviceDb = ref('')

const ctxShowIndexAdvice = () => {
  const d = ctxMenu.value.data
  if (!d) return
  ctxIndexAdviceConn.value = ctxConnId(d)
  ctxIndexAdviceDb.value = d.db || currentDb.value || ''
  ctxIndexAdviceTable.value = String(d.table || d.label || '')
  closeCtxMenu()
  ctxIndexAdviceVisible.value = true
}

const ctxShowIndexes = async () => {
  const d = ctxMenu.value.data
  if (!d) return
  const cid = ctxConnId(d)
  const want = String(d.table || d.label || '')
  closeCtxMenu()
  ctxIndexTable.value = want
  ctxIndexCols.value = []
  ctxIndexRows.value = []
  ctxIndexVisible.value = true
  ctxIndexLoading.value = true
  try {
    const res = await listIndexes(cid, d.db || currentDb.value)
    const rows = Array.isArray(res?.rows) ? res.rows : (Array.isArray(res) ? res : [])
    const cols = (Array.isArray(res?.columns) && res.columns.length)
      ? res.columns
      : Object.keys(rows[0] || {})
    // 表名所在的列名各库不一（sqlite/sqlserver 叫 `table`、oracle 亦同、部分实现带 schema 前缀），
    // 所以不按固定列名取，而是「任一字段等于表名」；再不行退一步做包含匹配。
    let filtered = want ? rows.filter(r => Object.values(r || {}).some(v => String(v) === want)) : rows
    if (!filtered.length && want) {
      const low = want.toLowerCase()
      filtered = rows.filter(r => Object.values(r || {}).some(v => String(v).toLowerCase().includes(low)))
    }
    ctxIndexCols.value = cols
    ctxIndexRows.value = filtered
  } catch (e) {
    ctxIndexVisible.value = false
    ElMessage.error(t('mv.loadIndexesFailed', { detail: errMsg(e) }))
  } finally {
    ctxIndexLoading.value = false
  }
}

const copyCtxIndexes = () => {
  if (!ctxIndexRows.value.length) return
  const cols = ctxIndexCols.value
  const text = cols.join('\t') + '\n' +
    ctxIndexRows.value.map(r => cols.map(c => (r?.[c] ?? '')).join('\t')).join('\n')
  copyText(text, t('mv.indexesCopied'))
}

const ctxCopyDdl = async () => {
  if (!ctxMenu.value.data) return
  const d = ctxMenu.value.data
  closeCtxMenu()
  try {
    const res = await getTableDdl(ctxConnId(d), d.db || currentDb.value, d.table)
    copyText(res.ddl || '', t('mv.createTableCopied'))
  } catch (e) { ElMessage.error(t('mv.ddlFailed', { detail: errMsg(e) })) }
}

const ctxCopySelect = () => {
  if (!ctxMenu.value.data) return
  const d = ctxMenu.value.data
  closeCtxMenu()
  copyText(`SELECT * FROM ${quoteIdent(d.table)};`, t('mv.selectCopied'))
}

// 视图专用：复制 SELECT 语句
const ctxCopyViewSelect = () => {
  const d = ctxMenu.value.data
  if (!d) return
  closeCtxMenu()
  copyText(`SELECT * FROM ${quoteIdent(d.table || d.label)};`, t('mv.selectCopied'))
}

// 视图专用：复制视图定义（DDL）
const ctxCopyViewDdl = async () => {
  const d = ctxMenu.value.data
  if (!d) return
  closeCtxMenu()
  try {
    const res = await getTableDdl(ctxConnId(d), d.db || currentDb.value, d.table || d.label)
    copyText(res.ddl || '', t('mv.viewDefCopied'))
  } catch (e) { ElMessage.error(t('mv.loadViewDefFailed', { detail: errMsg(e) })) }
}

// 生成 SQL 模板并注入 SQL 编辑器（基于真实列结构）
// **页签立即打开**（用户要求）：点菜单项就出脚本页签，列还没回来时编辑器置灰 +
// 显示「SQL 正在加载中…」，列到了自动换成完整 SQL 才允许编辑。
// （原来要先等 columns 往返才开页签，网络稍慢就是干等。）
// 「生成 SQL」的列预取（右键弹出菜单时发起，见 onTreeNodeContextMenu）；
// null = 没预取（节点缺 connId/db），点菜单项时现查
let ctxColsPromise = null
const buildGenSql = (tpl, t, cols, connType) => {
  if (tpl === 'select') {
    // 查询不用 *：把字段逐个列出；有注释就把中文注释跟在字段后面 ——
    // 形如 `a, -- 备注`：逗号在字段后、注释之前（放注释后面会被一起注释掉），
    // 最后一列不带逗号。
    return cols.length
      ? 'SELECT\n' + cols.map((c, i) => {
          const cm = String(c.comment || '').trim().replace(/\s+/g, ' ')
          const line = '  ' + quoteIdent(c.name, connType) + (i < cols.length - 1 ? ',' : '')
          return cm ? `${line} -- ${cm}` : line
        }).join('\n') + `\nFROM ${t};\n`
      : `SELECT * FROM ${t};\n`
  }
  if (tpl === 'insert') {
    return cols.length
      ? `INSERT INTO ${t} (${cols.map(c => quoteIdent(c.name, connType)).join(', ')})\nVALUES (${cols.map(() => '?').join(', ')});\n`
      : `INSERT INTO ${t} (...);\n`
  }
  if (tpl === 'update') {
    const sets = cols.length ? cols.map(c => `  ${quoteIdent(c.name, connType)} = ?`).join(',\n') : '  col = ?'
    const where = cols.length ? `\nWHERE ${quoteIdent(cols[0].name, connType)} = ?` : ''
    return `UPDATE ${t}\nSET\n${sets}${where};\n`
  }
  // delete：WHERE 尽量用主键列；拿不到列就退化为裸模板（执行前用户自己补条件）
  const where = cols.length ? `\nWHERE ${quoteIdent(cols[0].name, connType)} = ?` : ''
  return `DELETE FROM ${t}${where};\n`
}
const ctxGenSql = (tpl) => {
  if (!ctxMenu.value.data) return
  const d = ctxMenu.value.data
  // 关键：使用右键命中表所属的连接（tab 节点已带 connId），而非当前活动连接，
  // 否则在别的库/连接上右键会串到当前连接（如 clickhouse 表生成出 sqlserver 语法）。
  const cid = d.connId || currentConnId.value
  const connType = connTypeOf(cid)
  const db = d.db || currentDb.value
  const name = d.table || d.label
  closeCtxMenu()
  // 变量名不能叫 t：这里会遮蔽 i18n 的 t()，失败分支里 t('mv.genSqlFailed') 会变成「字符串当函数调」
  const tbl = quoteIdent(name, connType)
  const tab = newQueryTab({ connId: cid, database: db, initialSql: '', sqlLoading: true })
  const pending = ctxColsPromise || listColumns(cid, db, name)
  ctxColsPromise = null
  pending.then((list) => {
    const cols = (list || []).filter(c => c && c.name)
    const sql = buildGenSql(tpl, tbl, cols, connType)
    // 生成后**自动格式化**（用户要求）：走与「查看 DDL」同一条 autoFormatDdl ——
    // 按当前连接的方言 + 「设置 → SQL 格式化」里的关键字大小写/缩进排版；
    // 格式化抛错、或分号/括号/BEGIN-END/引号数量发生变化（结构可能被改坏）时，
    // 自动退回未格式化的原文，保证编辑器里一定有可用内容。
    tab.initialSql = autoFormatDdl(sql, connType)
  }).catch((e) => {
    // 取列失败（连接断了/表刚被删/没权限）时不能只留一个空页签：用户点了「生成 SELECT」
    // 却什么都没有，只能猜。把原因写进编辑器，页签里至少能看见发生了什么。
    const reason = e?.response?.data?.message || e?.message || String(e)
    tab.initialSql = `-- 生成 SQL 失败：${reason}\n`
    ElMessage.error(t('mv.genSqlFailed', { detail: reason }))
  }).finally(() => { tab.sqlLoading = false })
}

// 危险操作：清空 / 截断 / 删除表
const ctxClearTable = () => {
  if (!ctxMenu.value.data) return
  const d = ctxMenu.value.data
  if (!guardWrite(d.connId || currentConnId.value, t('mv.clearTableTitle'))) { closeCtxMenu(); return }
  closeCtxMenu()
  ElMessageBox.confirm(
    t('mv.clearTableBody', { name: d.table }),
    t('mv.clearTableTitle'),
    { type: 'warning', confirmButtonText: t('mv.clearTableConfirm'), cancelButtonText: t('common.cancel') }
  ).then(() => doTableAction('clear', t('mv.clearTableTitle'))).catch(() => {})
}
const ctxTruncateTable = () => {
  if (!ctxMenu.value.data) return
  const d = ctxMenu.value.data
  if (!guardWrite(d.connId || currentConnId.value, t('mv.truncateTitle'))) { closeCtxMenu(); return }
  closeCtxMenu()
  ElMessageBox.confirm(
    t('mv.truncateBody', { name: d.table }),
    t('mv.truncateTitle'),
    { type: 'warning', confirmButtonText: t('mv.truncateConfirm'), cancelButtonText: t('common.cancel') }
  ).then(() => doTableAction('truncate', t('mv.truncateTitle'))).catch(() => {})
}
const ctxDropTable = () => {
  if (!ctxMenu.value.data) return
  const d = ctxMenu.value.data
  if (!guardWrite(d.connId || currentConnId.value, t('mv.dropTableTitle'))) { closeCtxMenu(); return }
  closeCtxMenu()
  ElMessageBox.confirm(
    t('mv.dropTableBody', { name: d.table }),
    t('mv.dropTableTitle'),
    { type: 'error', confirmButtonText: t('mv.dropConfirm'), cancelButtonText: t('common.cancel') }
  ).then(() => doTableAction('drop', t('mv.dropTableTitle'))).catch(() => {})
}
// ====== 危险操作进度（单个 DDL / 批量删除）======
// 以前是一个全屏转圈：看不出"在干活"还是"卡死了"，也没法中止。现在统一有计时 + 逐条日志。
//
// 两类口径**必须区分**（混在一起就是骗用户）：
//   · 单个 DDL（drop / truncate / clear）与单条删除连接：语句已经交给数据库，
//     客户端**中断不了** → 不给取消按钮，只显示用时与"请勿重复操作"。
//   · 批量删除连接：循环在**前端**，取消是真的停 → 给取消按钮，并写明已删的不回滚。
//
// 另外**延迟 400ms 才弹窗**：秒级操作根本看不到窗口，只有真慢的时候才出现 ——
// 否则每次删张表都闪一个对话框，比转圈还烦。
const dangerVisible = ref(false)
const dangerTitle = ref('')
const dangerTargetName = ref('')
const dangerStatus = ref('running')
const dangerMessage = ref('')
const dangerLogs = ref([])
const dangerCancellable = ref(false)
const dangerCanceled = ref(false)
let dangerTimer = null
let dangerShowTimer = null
let dangerStartedAt = 0
let dangerShown = false

const dangerNow = () => new Date().toLocaleTimeString('zh-CN', { hour12: false })
const dangerLog = (text) => { dangerLogs.value.push({ time: dangerNow(), text }) }

const dangerBegin = (title, target, { cancellable = false, message = '' } = {}) => {
  dangerTitle.value = title
  dangerTargetName.value = target || ''
  dangerStatus.value = 'running'
  dangerMessage.value = message
  dangerLogs.value = []
  dangerCancellable.value = cancellable
  dangerCanceled.value = false
  dangerShown = false
  dangerStartedAt = Date.now()
  dangerLog(t('mv.submitted'))
  if (dangerTimer) clearInterval(dangerTimer)
  // 每秒刷新"已用时"那一行（就地改最后一行，不刷屏）
  dangerTimer = setInterval(() => {
    if (dangerStatus.value !== 'running') return
    const text = t('mv.elapsedSec', { s: ((Date.now() - dangerStartedAt) / 1000).toFixed(0) })
    const last = dangerLogs.value[dangerLogs.value.length - 1]
    // 前缀必须与上面生成时用同一个键：写死中文的话换语言后这里就认不出"计时那一行"了
  if (last && last.text.startsWith(t('mv.elapsedPrefix'))) { last.text = text; last.time = dangerNow() }
    else dangerLog(text)
  }, 1000)
  if (dangerShowTimer) clearTimeout(dangerShowTimer)
  dangerShowTimer = setTimeout(() => {
    if (dangerStatus.value === 'running') {
      dangerShown = true
      dangerVisible.value = true
    }
  }, 400)
}

const dangerFinish = (ok, message) => {
  if (dangerTimer) { clearInterval(dangerTimer); dangerTimer = null }
  if (dangerShowTimer) { clearTimeout(dangerShowTimer); dangerShowTimer = null }
  const seconds = ((Date.now() - dangerStartedAt) / 1000).toFixed(1)
  dangerStatus.value = ok ? 'success' : 'error'
  dangerMessage.value = message || ''
  if (ok) dangerLog(t('mv.doneInSec', { s: seconds }))
  // 没弹过窗（快操作）就别弹了：只留 ElMessage，不然会被一个"已经完成"的对话框拦住
  if (!dangerShown) dangerVisible.value = false
}

const dangerCancel = () => {
  dangerCanceled.value = true
  dangerMessage.value = t('mv.stopping')
}

const doTableAction = async (action, label) => {
  const d = ctxMenu.value.data
  if (!d) return
  const cid = ctxConnId(d)
  const target = ((d.db || currentDb.value) ? (d.db || currentDb.value) + '.' : '') + d.table
  dangerBegin(label + '：' + target, d.table, {
    message: t('mv.stmtSubmitted')
  })
  try {
    const res = await tableAction(cid, d.db || currentDb.value, d.table, action)
    if (res.success) {
        ElMessage.success(tMsg(res.message) || t('mv.opSuccess', { label }))
      if (action === 'drop') {
        // 关闭该表相关的数据/结构页签
        const db = d.db || currentDb.value
        const dc = String(d.connId || currentConnId.value || '')
        // 只关这个连接下的同名表页签：页签栏全局之后，其它数据源的同名表不能被牵连
        const idx = tabs.value.findIndex(t => (t.type === 'table' || t.type === 'detail') && t.table === d.table && (t.database || currentDb.value) === db && String(t.connId || '') === dc)
        if (idx !== -1) tabs.value.splice(idx, 1)
        if (!tabs.value.find(t => t.id === activeTab.value)) {
          activeTab.value = tabs.value[tabs.value.length - 1]?.id || ''
        }
      }
      if (action === 'drop') {
        refreshCatNode(d.db || currentDb.value, 'tables')
      } else {
        refreshCatNode(d.db || currentDb.value, 'tables')
      }
      dangerFinish(true, res.message || t('mv.opSuccess', { label }))
    } else {
      dangerFinish(false, (res.message || label) + t('mv.checkEditorResult'))
      ElMessage.error((res.message || label) + t('mv.checkEditorResultErr'))
    }
  } catch (e) {
    dangerFinish(false, t('mv.opFailed', { label, detail: errMsg(e) }))
    ElMessage.error(t('mv.opFailed', { label, detail: errMsg(e) }))
  }
}

// 刷新表信息：只刷新 Tables 分类节点
const ctxRefreshRows = () => {
  closeCtxMenu()
  const d = ctxMenu.value.data
  refreshCatNode(d?.db || currentDb.value, 'tables')
}

// ====== NoSQL collection 右键菜单操作 ======
const ctxOpenNoSqlData = () => {
  if (!ctxMenu.value.data) return
  openNoSql(ctxMenu.value.data)
  closeCtxMenu()
}
const ctxDropCollection = () => {
  if (!ctxMenu.value.data) return
  const d = ctxMenu.value.data
  if (!guardWrite(d.connId || currentConnId.value, t('common.delete'))) { closeCtxMenu(); return }
  closeCtxMenu()
  const label = d.connType === 'REDIS' ? 'Key' : (d.connType === 'ELASTICSEARCH' ? t('mv.catIndex') : t('mv.catCollection'))
  ElMessageBox.confirm(t('mv.deleteItemBody', { kind: label, name: d.label }), t('mv.deleteConfirmTitle'), {
    type: 'warning', confirmButtonText: t('mv.dropConfirm'), cancelButtonText: t('common.cancel')
  }).then(() => doDropCollection(d)).catch(() => {})
}
const doDropCollection = async (d) => {
  try {
    await noSqlDeleteCollection(d.connId, d.database, d.collection)
    ElMessage.success(t('mv.deleteOk'))
    refreshDbNode(d.database, d.connId)
  } catch (e) {
    ElMessage.error(t('mv.deleteFailed', { detail: errMsg(e) }))
  }
}
const ctxRefreshCollection = () => {
  closeCtxMenu()
  const d = ctxMenu.value.data
  if (d?.database && d?.connId) refreshDbNode(d.database, d.connId)
}

// AI 生成查询：打开 AI 面板并自动生成 SELECT
const ctxAiQuery = async () => {
  const d = ctxMenu.value.data
  closeCtxMenu()
  const cid = ctxConnId(d)
  if (!cid) { ElMessage.warning(t('mv.pickConn')); return }
  aiOpen.value = true
  const tableName = d?.label || d?.objectName || ''
  const prompt = t('mv.aiGenQuery', { table: tableName })
  try {
    const res = await aiNl2sql({ prompt, connectionId: cid, database: d.db || currentDb.value })
    if (res.success) {
      insertSqlToActive(res.sql)
      ElMessage.success(t('mv.aiGenerated'))
    } else {
      ElMessage.error(res.message || t('mv.genFailed'))
    }
  } catch (e) { ElMessage.error(t('mv.aiReqFailed', { detail: (e?.message || e) })) }
}

/**
 * 「把表结构存入知识库」：生成这张表的结构说明并收进知识库。
 *
 * <p>用途是把散落在数据库里的隐性知识固化下来 —— 表结构、字段含义这些问 AI 反而不如
 * 直接查资料准确，存进知识库后每次提问都能被召回。
 */
const saveKbOpen = ref(false)
const saveKbContent = ref('')
const saveKbTitle = ref('')
const saveKbSource = ref('')

/** 「把表结构存入知识库」：内容由「数据字典」生成，再交给 SaveToKbDialog 选目标库 */
const ctxSaveTableToKb = async () => {
  const d = ctxMenu.value.data
  closeCtxMenu()
  const cid = ctxConnId(d)
  if (!cid) { ElMessage.warning(t('mv.pickConn')); return }
  const table = d?.name || d?.table || d?.label
  if (!table) { ElMessage.warning(t('mv.noTableIdentified')); return }
  const db = currentDb.value
  const loading = ElLoading.service({ lock: true, text: t('mv.generatingSchemaDoc'), background: 'rgba(0,0,0,0.5)' })
  try {
    const res = await aiDataDict({ connectionId: cid, database: db, tables: [table] })
    if (!res?.success) throw new Error(res.message || t('mv.genFailed'))
    saveKbContent.value = res.content || ''
    saveKbTitle.value = t('mv.schemaDocTitle', { table })
    const c = connFor(cid)
    saveKbSource.value = [c?.name || c?.type, db, table].filter(Boolean).join(' · ')
    saveKbOpen.value = true
  } catch (e) {
    ElMessage.error(t('mv.genFailedDetail', { detail: (e?.message || e) }))
  } finally {
    loading.close()
  }
}

// ===== 对象树里的 AI 入口 =====
// 取舍：只保留「能在原地出结果」的两个 —— 解释对象、数据洞察，点击即弹窗给结论。
// 原先还有一个「在 AI 助手里继续问」（只预填上下文、不发送），入口已按要求移除。

/** 「AI 解释这个对象」：取对象 DDL 交给 AI 逐段解释；表与视图共用同一套流程 */
const aiExplainObject = async (d, kindLabel) => {
  const cid = ctxConnId(d)
  if (!cid) { ElMessage.warning(t('mv.pickConn')); return }
  const name = d?.label || d?.objectName || ''
  const db = d?.db || currentDb.value
  if (!name) return
  const loading = ElLoading.service({ lock: true, text: t('mv.loadingObjectDef'), background: 'rgba(0,0,0,0.5)' })
  try {
    const ddlRes = await getTableDdl(cid, db, name)
    const ddl = ddlRes?.ddl || ''
    if (!ddl || ddl.startsWith('-- 获取 DDL 失败')) {
      ElMessage.error(t('mv.loadObjectDefFailed'))
      return
    }
    loading.setText(t('mv.aiExplaining'))
    const res = await aiExplain({ sql: ddl, connectionId: cid, database: db })
    if (res?.success) {
      aiExplainTitle.value = t('mv.aiExplainTitle', { kind: kindLabel, name })
      aiExplainContent.value = renderMarkdown(res.content || '')
      aiExplainVisible.value = true
    } else {
      ElMessage.error(res?.message || t('mv.explainFailed'))
    }
  } catch (e) { ElMessage.error(t('mv.aiReqFailed', { detail: (e?.message || e) })) } finally {
    loading.close()
  }
}

/**
 * 「解释这张表」。
 *
 * 注：表右键的 AI 子菜单目前只保留「数据洞察 / 把表结构存入知识库」，本入口已移除、
 * 暂无调用方；底层 aiExplainObject 仍被视图菜单的「解释视图」使用。
 */
const ctxAiExplainTable = () => {
  const d = ctxMenu.value.data
  closeCtxMenu()
  aiExplainObject(d, t('mv.catTable'))
}

// AI 解释视图（视图菜单的既有入口，改为复用同一套流程）
const ctxAiExplainView = () => {
  const d = ctxMenu.value.data
  closeCtxMenu()
  aiExplainObject(d, t('mv.catView'))
}

/**
 * 「AI 数据洞察」：后端先采集统计画像（行数 / 空值率 / 枚举分布…），再让 AI 给结论。
 * 只发统计摘要、不发原始数据行——这点在隐私模式下尤其重要。
 */
const ctxAiInsightTable = async () => {
  const d = ctxMenu.value.data
  closeCtxMenu()
  const cid = ctxConnId(d)
  if (!cid) { ElMessage.warning(t('mv.pickConn')); return }
  const table = d?.label || d?.objectName || ''
  const db = d?.db || currentDb.value
  if (!table) return
  const loading = ElLoading.service({ lock: true, text: t('mv.collectingProfile'), background: 'rgba(0,0,0,0.5)' })
  try {
    loading.setText(t('mv.aiAnalyzing'))
    const res = await aiInsight({ connectionId: cid, database: db, table })
    if (res?.success) {
      aiExplainTitle.value = t('mv.aiInsightTitle', { table })
      aiExplainContent.value = renderMarkdown(res.content || '')
      aiExplainVisible.value = true
    } else {
      ElMessage.error(res?.message || t('mv.analyzeFailed'))
    }
  } catch (e) { ElMessage.error(t('mv.aiReqFailed', { detail: (e?.message || e) })) } finally {
    loading.close()
  }
}

// ====== 分类目录（Tables/Views/Procedures/...）右键菜单操作 ======
// 根据分类生成对应的 CREATE 模板并填入 SQL 编辑器；Scripts 分类直接新建脚本
const catCreate = (cat) => {
  const tb = treeCtxMenu.value?.data
  const db = treeCtxMenu.value.db || currentDb.value
  closeTreeCtxMenu()
  if (cat === 'scripts') {
    newQueryTab()
    ElMessage.success(t('mv.newScriptCreated'))
    return
  }
  if (db) setCurrentDb(db)
  const connId = tb?.connId || currentConnId.value
  // 连接类型解析失败时回退到当前连接类型，避免 ClickHouse 误显示"存储过程"
  const connType = connTypeOf(connId) || conn.value?.type
  openTab({ id: 'form:' + cat + ':' + (++tabSeq), type: 'form', cat, mode: 'create', object: {}, database: db, connId, connType, label: t('mv.newObjectTitle', { kind: objCatLabel(cat, connType) }) })
}

const catCreateUser = () => {
  const db = treeCtxMenu.value.db || currentDb.value
  closeTreeCtxMenu()
  if (db) setCurrentDb(db)
  openTab({ id: 'user-form:create:' + (++tabSeq), type: 'user-form', mode: 'create', editData: {}, connId: currentConnId.value ? String(currentConnId.value) : '', database: db, label: t('mv.newUserTitle') })
}

// 刷新某分类所在的库节点
const catRefresh = (db) => {
  const data = treeCtxMenu.value.data
  closeTreeCtxMenu()
  const cat = data?.cat
  if (cat) refreshCatNode(db, cat, data?.connId)
  else refreshDbNode(db, data?.connId)
}

// 重载某个库节点（懒加载模式下置为未加载并重新拉取，各分类目录随之刷新）
const refreshDbNode = (db, connId) => {
  const tree = treeRef.value
  const cid = connId || currentConnId.value
  if (!tree || !cid || !db) return
  // 整库重载等同于「库列表要重新看」：连库列表的持久缓存一起丢，
  // 否则重载出来的还是那份旧库列表（新建的库要等 15 分钟 TTL 才出现）
  removeSchemaCache('dbs:' + cid)
  // 这一库（以及它的各个模式）的表/视图清单也要丢：只重置节点的 loaded 状态的话，
  // 重新展开时会先渲染 localStorage 里那份旧清单（15 分钟 TTL），
  // 用户看到的就是「点了刷新，表还是之前那几张」
  removeSchemaCachesOfDb(cid, String(db).split('.')[0])
  // 树里的库节点只有「库」这一层（模式是它的子节点），而调用方给的 db 可能是「库.模式」
  // （脚本的存储键就是这种形状，见 refreshScriptsNode）—— 直接用 `demo.dbo` 拼 key 会
  // 找不到节点，表现就是「改了名树上一动不动」。找不到就退回到库名再试一次。
  const candidates = [db, String(db).split('.')[0]]
  let node = null
  for (const candidate of candidates) {
    const node2 = tree.store?.nodesMap?.['db:' + cid + ':' + candidate]
    if (node2) { node = node2; break }
  }
  if (!node || !node.loaded) return
  resetSubtreeLoaded(node)
  // 重载完再过滤一次：新拉出来的分类/表节点同样要服从顶部的搜索词
  node.loadData(() => { reapplyTreeFilter() })
}

/**
 * 递归重置某个节点整棵子树的懒加载状态（库 / 模式两级的「刷新」共用）。
 *
 * 只把顶层节点置 `loaded = false` 是不够的：el-tree 的懒加载是按节点记的，
 * 子节点仍带着 `loaded = true`，重新展开时**不会再发请求**，看到的就是刷新前那份
 * —— 「刷新表没用」正是这么来的。
 */
const resetSubtreeLoaded = (node) => {
  const walk = (n) => {
    if (!n.childNodes) return
    for (const child of n.childNodes) {
      child.loaded = false
      child.isLeaf = false
      walk(child)
    }
  }
  walk(node)
  node.loaded = false
}

/**
 * 刷新某个模式节点：只重载这一层。
 *
 * 库级刷新会把同库下所有模式一起收起来（用户正看着的模式也会消失），
 * 而「刷新这一层的表」本来只需要动这一个模式。
 */
const refreshSchemaNode = (realDb, schema, connId) => {
  const tree = treeRef.value
  const cid = connId || currentConnId.value
  const db = String(realDb || '')
  const sch = String(schema || '')
  if (!tree || !cid || !sch) return
  // 模式节点的库标识：有库层时是「库.模式」，没有库层（Oracle / DM，达梦连库名都可以不填）时就是模式名
  const dbFull = db ? db + '.' + sch : sch
  // 这条缓存键就是该模式那一份表/视图清单
  removeSchemaCachesOfDb(cid, dbFull)
  const node = tree.store?.nodesMap?.['schema:' + cid + ':' + db + ':' + sch]
  // 模式节点还没建出来（没展开过库）：退回整库刷新，别让「刷新」变成无声无息
  if (!node) { if (db) refreshDbNode(db, cid); return }
  if (!node.loaded) return
  resetSubtreeLoaded(node)
  node.loadData(() => { reapplyTreeFilter() })
}

/// 重载某分类目录；`db` 可以是「库.模式」（脚本的存储键就是这个形状，而树里分类节点的
/// key 只到「库」这一层）。找到并刷新返回 true，节点还没建出来（没展开过）返回 false。
const refreshCatNode = async (db, cat, connId) => {
  const tree = treeRef.value
  const cid = connId || currentConnId.value
  if (!tree || !cid || !db || !cat) return false
  let key = ''
  let node = null
  for (const candidate of [db, String(db).split('.')[0]]) {
    const k = 'cat-' + cid + '-' + candidate + ':' + cat
    const found = tree.store?.nodesMap?.[k]
    if (found) { key = k; node = found; break }
  }
  if (!node) return false
  // 这份清单对应的持久缓存键（只有表/视图这一类用了持久缓存，键与 loadCategoryItems 一致）
  const catKey = (cat === 'tables' || cat === 'views') ? 'tables:' + cid + ':' + db : ''
  try {
    // 这个函数的语义就是「我要最新的」：先把这份旧缓存丢掉。
    //
    // 不丢会怎样（实测）：建完表点刷新、清单是新的，但持久缓存里还是旧的 ——
    // 用户下次展开这个库时**又先渲染旧清单**，于是「计数是新的、清单里却找不到那张表」，
    // 而且 15 分钟 TTL 内反复展开都一样。后端在 DDL 后已经作废了自己的缓存，
    // 前端这份是独立的一份，必须在这里一起丢。
    if (catKey) removeSchemaCache(catKey)
    // 先拉取该分类的原始数据；节点映射统一走 buildCatChildren，与树首次构建保持字段一致
    let items = []
    if (cat === 'tables' || cat === 'views') items = await listTables(cid, db).catch(() => [])
    // 过程与函数同源：这里取**整份**例程清单，按分类筛选交给下面的 buildCatChildren
    // （它按 routineType 分，两处保持同一判据，不必在这里再写一遍）
    else if (cat === 'procs' || cat === 'functions') items = await listProcedures(cid, db).catch(() => [])
    else if (cat === 'triggers') items = await listTriggers(cid, db).catch(() => [])
    else if (cat === 'events') items = await listEvents(cid, db).catch(() => [])
    else if (cat === 'users') items = await listUsers(cid, db).catch(() => [])
    else if (cat === 'scripts') items = getDbScripts(cid, db)
    else return
    // 原始清单按分类收敛：表与视图同源（`/tables` 一次返回两类）、过程与函数同源，
    // 不收敛的话「视图」的计数会等于「表+视图」，列表也会混进另一类
    let mine = Array.isArray(items) ? items : []
    if (cat === 'tables' || cat === 'views') {
      const want = cat === 'tables' ? 'TABLE' : 'VIEW'
      mine = mine.filter(t => (t.type || 'TABLE') === want)
    } else if (cat === 'procs' || cat === 'functions') {
      mine = mine.filter(o => (cat === 'functions' ? isFunctionRoutine(o) : !isFunctionRoutine(o)))
    }
    if (cat === 'tables' && db === currentDb.value) {
      // 同步「表名下拉」数据源（与 refreshAllTables 同构：仅表、不含视图）
      allTables.value = mine
    }
    // 「刷新」拿到的就是最新清单，顺手把精确行数也回填。
    // 不回填的后果：刚建的表刷新后仍然没有数字（回填只发生在"第一次取到列表"那几条路上，
    // 而刷新走的是这里）。与上面 loadCategoryItems 的口径一致。
    if (cat === 'tables') fillRealRowCounts(cid, db, mine)
    // 把刚拿到的清单写回持久缓存：刷新之后这次的结果就是「已知的最新」，
    // 下次展开直接用它渲染，不必再打一次库（缓存里存的是**原始清单**，与 loadCategoryItems 一致）
    if (catKey && Array.isArray(items)) writeSchemaCache(catKey, items)
    // 计数与「这一类的清单」必须一起更新：
    // 树上的数字读的是响应式表 catCounts（见 catCountText），展开时读的是节点上的 catItems。
    // 以前这里只换了子节点，两处都没动 —— 用户点「刷新」后数字依旧是旧的 0，
    // 收起再展开还会被 catItems 里的旧清单盖回去，体感就是「刷新没用」。
    node.data.catItems = mine
    node.data.catCount = mine.length
    node.data.catLoaded = true
    catCounts.value[node.id] = mine.length
    const children = buildCatChildren({ cat, connId: cid, db, items })
    // 作废可能还在跑的"后台补页"链：它的清单是刷新**之前**的，继续补就会把这份新清单覆盖回去
    bumpGrowGen(key)
    node.data.children = children
    const oldKeys = node.childNodes.map(c => c.key)
    for (const k of oldKeys) {
      try { tree.remove(k) } catch (e) { /* ignore */ }
    }
    for (const child of children) {
      tree.append(child, key)
    }
    // 换了一整批子节点：新节点默认可见，不重新过滤一遍就把搜索词「刷没了」
    reapplyTreeFilter()
    return true
  } catch (e) {
    console.error('刷新分类节点失败:', e)
    return false
  }
}

// ====== 对象（视图/索引/存储过程/触发器/事件）右键菜单操作 ======
const objName = (d) => d.objectName || d.table || d.label || ''

const objViewDetail = () => {
  const d = ctxMenu.value.data
  if (!d) return
  closeCtxMenu()
  if (d.objectKind === 'view') {
    // 视图：打开对象详情页展示 SHOW CREATE VIEW（id 带连接，避免跨数据源同名视图顶掉）
    const cid = d.connId ? String(d.connId) : (currentConnId.value ? String(currentConnId.value) : '')
    openTab({
      id: tabKey('object:view:' + (d.table || d.label), cid), type: 'object', objectType: 'view',
      objectName: d.table || d.label, connId: cid, database: d.db || currentDb.value, label: d.label + t('mv.definitionSuffix')
    })
  } else {
    openObject(d, d.objectKind, d.label)
  }
}

const objCopyName = () => {
  const d = ctxMenu.value.data
  if (!d) return
  closeCtxMenu()
  copyText(objName(d), d.objectKind === 'view' ? t('mv.viewNameCopied') : t('mv.nameCopied'))
}

// 对象 kind → 表单分类
const OBJ_CAT = { view: 'views', function: 'procs', procedure: 'procs', trigger: 'triggers', event: 'events' }
// 当前连接类型（根据连接 id 从连接列表查，避免依赖 conn 的赋值时序）
const connTypeOf = (connId) => {
  const cid = connId || currentConnId.value
  return allConnections.value.find(x => String(x.id) === String(cid))?.type
}
// 分类简体标题（函数不是存储过程：kind=function 或 ClickHouse 的 procs 显示为"函数"）
const objCatLabel = (cat, connType, kind) => {
  const m = {
    tables: t('mv.catTable'), views: t('mv.catView'), procs: t('mv.catProc'),
    triggers: t('mv.catTrigger'), events: t('mv.catEvent')
  }
  if (cat === 'procs' && (kind === 'function' || connType === 'CLICKHOUSE')) return t('mv.catFunc')
  return m[cat] || cat
}
// tab 标题渲染：procs 表单在函数场景下把"存储过程"替换为"函数"
// 页签标题的**路径段**：数据源名称在最前，之后是库名与页签自己的名字。
// 脚本页签是用户自己命名的、AI / 知识库是全局页签，都不带数据源语境，保持原样。
const tabPath = (tab) => {
  const ct = tab.connType || conn.value?.type
  const isFn = tab.object?.kind === 'function' || tab.formKind === 'function' || ct === 'CLICKHOUSE'
  let base = tab.type === 'sql' ? (tab.scriptName || tab.label) : tab.label
  if (tab.type === 'form' && tab.cat === 'procs' && isFn) {
    // 标题里的「存储过程」在函数场景下要换成「函数」：两边都取字典 —— 写死中文的话，
    // 切到英文后这个正则匹配不到任何东西，标题会一直留着 procedure 不改
    const proc = t('mv.catProc')
    base = base.replace(new RegExp(proc.replace(/[.*+?^${}()|[\]\\]/g, '\\$&'), 'g'), t('mv.catFunc'))
  }
  if (isGlobalTab(tab) || tab.type === 'sql') return [base]
  const connName = allConnections.value.find(x => String(x.id) === String(tab.connId || ''))?.name
  // 没有「库」这一层的类型（Oracle / DM）：库那一段是连接里填的服务名，路径里显示它只是噪音
  // —— 只留模式（`FREE.SYS` → `SYS`，见 types 的 dbDisplayOf）；请求参数里仍是完整串。
  const dbShown = dbDisplayOf(ct, tab.database)
  const parts = [connName, dbShown].filter(Boolean)
  // 页签文本与库名相同时不再重复拼一份（Redis 的 db 页签 label 就是库名，
  // 原来会显示成「本地Redis · db0 · db0」）
  if (!parts.length) return [base]
  if (base === dbShown) return parts
  return parts.concat(base)
}

// 全路径：**数据源在前，中间用 `.` 连接**（用户口径）——如 `公司Mysql.mydb.mytable`。
// 多连接 / 多库各开同名的页签，一眼能分清是哪条路径下的（悬浮提示与"关闭这些页签？"用这个）。
const tabLabel = (tab) => tabPath(tab).join('.')

// 页签条上**只显示最后一层**（表名 / 对象名 / 用户名）：连接名与库名留给悬浮提示与
// "关闭这些页签？"确认框。用户口径："页签只展示最后一层就好了" —— 真机上连接名可以是
// 几十个字符的长串（`公司Doris-woasjdkl…`），拼在最前面会把整条页签条撑爆。
// 连接环境靠页签前面的类型图标 + PROD 红标来认，路径靠悬浮提示。
// 注意：确认类对话框仍然用 tabLabel 全路径 —— 那时候必须分得清是哪个连接/库。
const tabLabelShort = (tab) => {
  const p = tabPath(tab)
  const last = String(p[p.length - 1] ?? '')
  // 末段自己可能还带一层分隔（用户表单的 label 是「编辑用户 · demo1@%」）—— 取最末一段
  const i = last.lastIndexOf(' · ')
  return i < 0 ? last : last.slice(i + 3)
}

// 页签的类型图标：一眼看出这个页签打开的是什么（表数据 / 表结构 / SQL / 用户 / 视图…）。
// 只挑**已经导入**的图标用，不为一个页签再拉一批进来。
const tabIcon = (tab) => {
  switch (tab.type) {
    case 'table': return Grid                          // 表数据
    case 'detail': return DocumentCopy                 // 表结构（看的是 DDL）
    case 'sql': return Document                        // SQL 脚本
    case 'nosql': return Coin                          // Redis / NoSQL 集合
    case 'object': return tab.objectType === 'view' ? View : SetUp   // 视图 / 过程·函数·触发器等
    case 'user': return User                           // 用户详情
    case 'user-form': return User                      // 编辑 / 新建用户
    case 'users': return UserFilled                    // 用户管理页
    case 'form':                                       // 新建 / 编辑对象
      if (tab.cat === 'views') return View
      if (tab.cat === 'tables') return Grid
      return Edit
    case 'er': return Connection                       // ER 图
    case 'monitor': return Timer                       // 监控
    // 对象清单：图标跟类别走（与树上类别图标同一套语义）
    case 'catlist':
      if (tab.cat === 'tables') return Grid
      if (tab.cat === 'views') return View
      if (tab.cat === 'procs' || tab.cat === 'functions') return SetUp
      if (tab.cat === 'triggers') return Stopwatch
      if (tab.cat === 'events') return Timer
      return Document
    case 'ai': return AiMark                       // AI 助手
    case 'knowledge': return Reading                   // 知识库
    default: return Document
  }
}

// 悬浮提示：只有"短标题之外还有信息"时才给 title —— 否则会悬浮弹出一段和字面一模一样的东西
const tabTitle = (tab) => {
  const full = tabLabel(tab)
  return full === tabLabelShort(tab) ? '' : full
}

const onObjFormSaved = (db, cat) => {
  // 刷新对象所属分类节点（精确刷新，不刷新整个库）—— 表单页签（ObjectFormTab）保存后回调
  if (db && cat) refreshCatNode(db, cat)
  else if (db) refreshDbNode(db)
}

// 对象定义 → 可编辑脚本。各引擎「改定义体」的语法差异很大，不能统一把 CREATE 换成 ALTER：
//   PG / Oracle / DB2        CREATE OR REPLACE 本身即可重定义 → 原样保留
//   SQL Server               视图/过程/函数/触发器都支持 ALTER
//   MySQL / MariaDB / Doris  只有视图支持 ALTER VIEW；存储过程/函数/触发器/事件必须 DROP + CREATE
//   SQLite / ClickHouse      视图、触发器（ClickHouse 的函数）没有 ALTER → DROP + CREATE
// 另外 MySQL 定义里的 ALGORITHM / DEFINER / SQL SECURITY 在 ALTER 里不合法，重建时也避免绑定
// 可能不存在的账号，所以统一剔除。
const DDL_DROP_KW = { view: 'VIEW', procedure: 'PROCEDURE', function: 'FUNCTION', trigger: 'TRIGGER', event: 'EVENT' }
const QUOTE_CHAR = { BACKTICK: '`', DOUBLE_QUOTE: '"' }
// PG 语法族：直接用「格式化方言是 postgresql」判定（类型定义里的 formatDialect），
// 原来是一张 3 项名单 —— 新增 PG 分支品牌（HighGo / Vastbase / RisingWave）时漏改，
// 它们的触发器就会被当成「能用 ALTER 改定义」而生成一条必然失败的语句。
const isPgFamily = (t) => formatDialectOf(t) === 'postgresql'
// 「必须 DROP + CREATE 的对象 kind」在类型定义里（`dropCreateKinds`，PG 语法族的 trigger
// 由 types/index.js 的 dropCreateKindsOf 自动补上）—— 这里原来是一张 6 项 + SQLite +
// ClickHouse 的三段名单，新增 MySQL 分支品牌（GreatSQL / StarRocks…）时漏改，
// 例程就会被当成"能用 ALTER 改定义"而生成一条必然失败的语句。
// PG 的 DROP TRIGGER 必须带所属表：从 CREATE TRIGGER ... ON <表> FOR EACH ROW 里取表名（保留原引号写法）
const pgTriggerTable = (s) => {
  const m = /\bON\s+((?:"[^"]+"|`[^`]+`|\[[^\]]+\]|[A-Za-z_][\w$]*)(?:\s*\.\s*(?:"[^"]+"|`[^`]+`|\[[^\]]+\]|[A-Za-z_][\w$]*))?)\s+FOR\s+EACH\s+ROW/i.exec(String(s))
  return m ? m[1].replace(/\s+/g, '') : ''
}
// SQL Server 的定义来自 sys.sql_modules，常带 SSMS 生成的 `SET ANSI_NULLS ON / GO` 前缀：
// GO 是客户端批分隔符（不是 T-SQL，执行会报语法错误）→ 去掉；CREATE 可能排在 SET 之后 → 定位后改 ALTER。
// CREATE OR ALTER（2016 SP1+）本身可重复执行，保持原样。
const sqlServerEditable = (s) => {
  const out = String(s).replace(/^[ \t]*GO[ \t]*;?[ \t]*\r?\n/gim, '')
  if (/CREATE\s+OR\s+ALTER/i.test(out)) return out
  return out.replace(/^([ \t]*)CREATE([ \t]+(?:PROC(?:EDURE)?|FUNCTION|VIEW|TRIGGER))\b/im, '$1ALTER$2')
}
// 剔除 ALTER 不接受的 MySQL 前缀子句（ALGORITHM / DEFINER / SQL SECURITY）
const stripDdlPrefix = (s) => String(s).replace(
  /^(CREATE\s+)(?:ALGORITHM\s*=\s*\w+\s+)?(?:DEFINER\s*=\s*(?:`[^`]*`|'[^']*'|[^\s@]+)\s*(?:@\s*(?:`[^`]*`|'[^']*'|[^\s]+))?\s+)?(?:SQL\s+SECURITY\s+\w+\s+)?/i, '$1')
const toEditableSql = (ddl, { connType, kind, db, name } = {}) => {
  const s = String(ddl || '').trim()
  if (!s) return ''
  const k = String(kind || '').toLowerCase()
  const t = String(connType || '').toUpperCase()
  const kw = DDL_DROP_KW[k]
  if (kw && name && dropCreateKindsOf(t).includes(k)) {
    const q = QUOTE_CHAR[quoteStyleOf(t)] || '`'
    if (isPgFamily(t) && k === 'trigger') {
      // 约束触发器（CREATE CONSTRAINT TRIGGER）不能用 DROP TRIGGER 删，保持原样交给用户处理
      if (/CONSTRAINT\s+TRIGGER/i.test(s)) return s
      const tbl = pgTriggerTable(s)
      // 取不到所属表时保持原样，避免生成一条必然失败的 DROP
      return tbl ? 'DROP TRIGGER IF EXISTS ' + q + name + q + ' ON ' + tbl + ';\n\n' + s : s
    }
    // 库/schema 限定：MySQL、ClickHouse 视图支持；SQLite 的触发器/视图直接按名删除；
    // ClickHouse 的函数名不接受库前缀
    const withDb = db && !(t === 'CLICKHOUSE' && k !== 'view') && t !== 'SQLITE'
    const target = withDb ? q + db + q + '.' + q + name + q : q + name + q
    // ClickHouse 的视图/物化视图统一用 DROP TABLE 删除（DROP VIEW 对物化视图已废弃）
    const dropKw = t === 'CLICKHOUSE' ? 'TABLE' : kw
    return 'DROP ' + dropKw + ' IF EXISTS ' + target + ';\n\n' + stripDdlPrefix(s)
  }
  if (t === 'SQLSERVER') return sqlServerEditable(s)
  if (/CREATE\s+OR\s+REPLACE/i.test(s)) return s
  return stripDdlPrefix(s).replace(/^CREATE\b/i, 'ALTER')
}

// 对象定义带入编辑器前按当前连接方言自动格式化（关键字大小写/换行缩进取「设置 → SQL 格式化」）。
// 未取到定义（提示性注释）或格式化异常时原样带入，保证编辑器一定有可用内容。
const autoFormatSql = (text, connType) => {
  const s = String(text || '')
  if (!s.trim() || s.trimStart().startsWith('--')) return s
  try {
    return smartFormatSql(s, getEditorSettings(), connDialectOf(connType))
  } catch (e) {
    return s
  }
}
// 格式化防呆：例程块（BEGIN...END）里含分号，个别方言的解析器可能拆错结构，
// 一旦分号/括号/BEGIN/END/引号数量发生变化说明破坏语义，直接退回未格式化文本。
const fmtStructureChanged = (a, b) => {
  const count = (s, re) => (String(s).match(re) || []).length
  return count(a, /;/g) !== count(b, /;/g)
    || count(a, /\bBEGIN\b/gi) !== count(b, /\bBEGIN\b/gi)
    || count(a, /\bEND\b/gi) !== count(b, /\bEND\b/gi)
    || count(a, /\(/g) !== count(b, /\(/g)
    || count(a, /\)/g) !== count(b, /\)/g)
    || count(a, /'/g) !== count(b, /'/g)
}
const autoFormatDdl = (text, connType) => {
  const s = String(text || '')
  const out = autoFormatSql(s, connType)
  return out !== s && fmtStructureChanged(s, out) ? s : out
}

// 编辑（脚本）：读对象定义，打开 SQL 页签展示可执行定义（ALTER 或 DROP + CREATE）
const objEditScript = async () => {
  const d = ctxMenu.value.data
  if (!d) return
  const kind = d.objectKind
  const name = kind === 'view' ? (d.table || d.label) : objName(d)
  const db = d.db || currentDb.value
  const cid = d.connId || currentConnId.value
  const cat = OBJ_CAT[kind] || 'views'
  closeCtxMenu()
  if (cid && currentConnId.value && String(cid) !== String(currentConnId.value)) await selectConn(String(cid))
  if (db && db !== currentDb.value) setCurrentDb(db)
  let ddl = ''
  try {
    const res = await getObjectInfo(cid, db, kind, name)
    ddl = (res && res.ddl) || ''
  } catch (e) {
    ElMessage.error(t('mv.loadDefFailed', { detail: errMsg(e) }))
  }
  const ctype = connTypeOf(cid)
  const editable = toEditableSql(ddl, { connType: ctype, kind, db, name })
  openTab({
    id: 'sql:obj:' + kind + ':' + name + ':' + (++tabSeq), type: 'sql',
    label: t('mv.editLabel', { kind: objCatLabel(cat, ctype, kind), name }),
    scriptName: '', dirty: false,
    connId: cid, database: db,
    initialSql: editable ? autoFormatDdl(editable, ctype) : t('mv.noDefComment', { name })
  })
}

// ===== 执行（存储过程）：右键 →「执行」，自动开脚本页签并填好调用语句 =====
// 参数从定义（object-info 的 DDL）里解析，占位符一律写成**模板变量** :参数名 ——
// 执行时走现有的变量弹窗（存过默认值的直接用、缺的补填），语句本身不用手改。
// 取不到定义（DB2 等少数引擎）就给无参调用，用户自己补参数，不拦着。

/** 从 DDL 里解析例程参数名（尽力而为）：
 *  - 括号方言（MySQL/PG/Oracle/DB2…）：定位 CREATE … PROCEDURE 名字后的第一个 '('，
 *    括号配对扫到闭合（decimal(10,2) 这类嵌套不碍事），顶层按逗号切开，
 *    每段跳过 IN/OUT/INOUT 关键字取第一个标识符（剥掉 `backtick` / "quote" / [bracket]）。
 *  - SQL Server：没有括号，参数跟在名字后面直到 AS —— 直接抓 @参数名（按出现顺序去重）。 */
const parseRoutineParams = (ddl, ctype) => {
  const fam = String(ctype || '').toUpperCase()
  const text = String(ddl || '')
  if (!text) return []
  if (fam === 'SQLSERVER') {
    const m = text.match(/\b(?:create\s+(?:or\s+alter\s+)?)?procedure\b[^\n]*?\b(as)\b/i)
    const head = m ? text.slice(0, m.index + m[0].length) : text.split(/\bAS\b/i)[0]
    const names = []
    for (const tok of head.match(/@[\w$]+/g) || []) {
      const n = tok.slice(1)
      if (n && !names.includes(n)) names.push(n)
    }
    return names
  }
  const m = text.match(/\b(?:create\s+(?:or\s+replace\s+)?(?:definer\s*=\s*\S+\s+)?|^\s*)(procedure|function)\b/i)
  if (!m) return []
  const rest = text.slice(m.index + m[0].length)
  const open = rest.indexOf('(')
  if (open < 0) return []
  let depth = 0, end = -1
  for (let i = open; i < rest.length; i++) {
    if (rest[i] === '(') depth++
    else if (rest[i] === ')') { depth--; if (!depth) { end = i; break } }
  }
  if (end < 0) return []
  const inner = rest.slice(open + 1, end)
  if (!inner.trim()) return []
  const names = []
  for (const chunk of inner.split(',')) {
    const toks = chunk.trim().split(/\s+/).filter(Boolean)
    let nm = ''
    for (const t of toks) {
      if (/^(in|out|inout)$/i.test(t)) continue
      nm = t.replace(/^[`"'\[]+/, '').replace(/[`"'\]]+$/, '')
      break
    }
    if (/^[\w$#]+$/.test(nm) && !names.includes(nm)) names.push(nm)
  }
  return names
}

/** 按方言生成调用语句（占位符 = 模板变量 :参数名，统一小写）：
 *  MySQL 系 CALL `db`.`p`(..)；SQL Server EXEC p @a = :a（命名参数，一眼对上哪个槽填哪个值）；
 *  Oracle/DM 匿名块 BEGIN p(..); END;；PG/DB2/H2/Derby/Kingbase CALL p(..)。
 *  库形如「库.schema」的（PG/Oracle 树节点）取末段当 schema 限定名。 */
const buildRoutineCall = (ctype, db, name, params) => {
  const fam = String(ctype || '').toUpperCase()
  const ph = params.map(p => ':' + p.toLowerCase())
  const schema = (db || '').includes('.') ? (db.split('.').pop() || '') : ''
  const target = (schema && !String(name).includes('.') && !['MYSQL', 'MARIADB', 'DORIS'].includes(fam))
    ? schema + '.' + name : name
  if (['MYSQL', 'MARIADB', 'DORIS'].includes(fam)) {
    const q = (s) => '`' + String(s).replace(/`/g, '') + '`'
    const dbq = (db && !db.includes('.')) ? q(db) + '.' : ''
    return `CALL ${dbq}${q(name)}(${ph.join(', ')});`
  }
  if (fam === 'SQLSERVER') {
    const args = params.map(p => `@${p} = :${p.toLowerCase()}`).join(', ')
    return `EXEC ${target}${args ? ' ' + args : ''};`
  }
  if (fam === 'ORACLE' || fam === 'DM') {
    return `BEGIN ${target}(${ph.join(', ')}); END;`
  }
  return `CALL ${target}(${ph.join(', ')});`
}

const objRunProcedure = async () => {
  const d = ctxMenu.value.data
  if (!d || d.objectKind !== 'procedure') return
  const name = objName(d)
  const db = d.db || currentDb.value
  const cid = d.connId || currentConnId.value
  closeCtxMenu()
  if (cid && currentConnId.value && String(cid) !== String(currentConnId.value)) await selectConn(String(cid))
  if (db && db !== currentDb.value) setCurrentDb(db)
  const ctype = connTypeOf(cid)
  let ddl = ''
  try {
    const res = await getObjectInfo(cid, db, 'procedure', name)
    ddl = (res && res.ddl) || ''
  } catch (e) { /* 定义拿不到就按无参出 CALL，执行时报缺参再补 */ }
  const params = parseRoutineParams(ddl, ctype)
  openTab({
    id: 'sql:run:procedure:' + name + ':' + (++tabSeq), type: 'sql',
    label: t('mv.runLabel', { name }),
    scriptName: '', dirty: false,
    connId: cid, database: db,
    initialSql: buildRoutineCall(ctype, db, name, params)
  })
}

// 编辑定义：打开可视化编辑 Tab（预填现有定义）
const objEditDdl = () => {
  const d = ctxMenu.value.data
  if (!d) return
  const db = d.db || currentDb.value
  closeCtxMenu()
  if (db) setCurrentDb(db)
  const cat = OBJ_CAT[d.objectKind] || 'views'
  const connId = d.connId || currentConnId.value
  const connType = connTypeOf(connId)
  openTab({
    id: 'form:' + cat + ':edit:' + (++tabSeq), type: 'form', cat, mode: 'edit',
    object: { name: objName(d), table: d.table || '', kind: d.objectKind },
    database: db, connId, connType,
    label: t('mv.editLabel', { kind: objCatLabel(cat, connType, d.objectKind), name: objName(d) })
  })
}

// 对象详情页点击"可视化编辑"→ 同样打开编辑 Tab
const onObjDetailEdit = ({ cat, name, kind, table }) => {
  const db = currentDb.value
  const connId = currentConnId.value ? String(currentConnId.value) : ''
  const connType = connTypeOf(currentConnId.value)
  openTab({
    id: 'form:' + cat + ':edit:' + (++tabSeq), type: 'form', cat, mode: 'edit',
    object: { name, table: table || '', kind },
    database: db, connId, connType,
    label: t('mv.editLabel', { kind: objCatLabel(cat, connType, kind), name })
  })
}

// ====== 用户管理 ======
// 打开用户详情页签（用户列表右键"查看" / 树双击用户节点）
//
// 必须带上**节点自己的**连接与库：入口不止「右键当前节点」一种 —— 启动后直接双击
// 用户节点时 `currentConnId` 还是空的，老写法会开出一个没有 connId 的页签；
// `connFor('')` 回退到 `conn.value` 也是空 → `UserDetailView.load()` 里
// `if (!props.conn) return` 直接返回：页面只剩外壳，字段与 SQL 预览全空。
const openUserTab = (name, ctx = {}) => {
  const cid = String(ctx.connId || currentConnId.value || '')
  const db = ctx.db || currentDb.value
  openTab({
    id: tabKey('user:' + name, cid), type: 'user', userName: name,
    connId: cid, database: db, label: name
  })
}

const openUserDetail = () => {
  const d = ctxMenu.value.data
  if (!d) return
  closeCtxMenu()
  openUserTab(d.objectName || d.label, { connId: d.connId, db: d.db })
}

// 组装用户编辑数据：按数据库类型拉取并解析角色/权限（MySQL / SQL Server / ClickHouse 结构不同；解析器在 src/utils/grants.js）
//
// `connId` 必须由调用方给（节点的连接），不能拿全局 `conn`：右键菜单可以作用于
// **非当前连接**的对象（见 connFor 的注释），用全局 conn 会去问错误的服务器；
// 而当前连接为空时（启动后直接双击用户节点）`conn.value.id` 直接抛 TypeError，
// 被下面的 catch 吞掉 → 编辑表单里权限全空、还看不出哪里错了。
// 用户详情里的**明细列**（各库不同，见后端 dialect.rs 的 user_info）原样带进 editData，
// 供表单的「基本信息」展示。只挑标量：授权清单 / 结构化行是数组或对象，它们另有去处
// （权限页签与 SQL 预览），塞进「标签 - 值」表只会变成一串没有标签的东西。
const pickUserDetailFields = (info) => {
  const out = {}
  for (const [k, v] of Object.entries(info || {})) {
    if (v === null || v === undefined) continue
    if (typeof v === 'object') continue
    out[k] = v
  }
  return out
}

// 页签标题里显示的用户名。H2 的默认管理员用户名为空（接口里是 `""`），标题上
// 摆两个引号很怪 —— 显示成「默认用户 / default」；请求仍用真值 fullName。
const userLabel = (name, connId) => {
  const c = connFor(connId)
  if (c && String(c.type).toUpperCase() === 'H2' && String(name ?? '').trim() === '""') {
    return t('um.blankUserName')
  }
  return name
}

const buildUserEditData = async ({ fullName, db, name, host, connId, asRole = false }) => {
  const parts = String(fullName).split('@')
  const editData = { name: name || parts[0], host: host || (parts.length > 1 ? parts[1] : ''), asRole }
  const target = connFor(connId ?? currentConnId.value)
  if (!target?.id) {
    ElMessage.error(t('mv.userConnUnknown'))
    return editData
  }
  const isMssql = target.type === 'SQLSERVER'
  const isClickhouse = target.type === 'CLICKHOUSE'
  const isOracle = target.type === 'ORACLE'
  try {
    // asRole：查的是**角色**自身的权限（Oracle/CH/Doris 的角色不在账号目录里）
    const info = await getUserInfo(target.id, db, fullName, asRole)
    // 明细列随 editData 一起交给「基本信息」（原来这里只取了 name / host，其余全丢）
    editData.fields = pickUserDetailFields(info)
    // 服务器版本（只有纯 MySQL 会带）：5.7 没有 CREATE ROLE / DROP ROLE，界面按它隐藏
    editData.serverVersion = info.serverVersion || ''
    if (isMssql) {
      const parsed = parseSqlServerPerms(info)
      editData.serverRoles = parsed.serverRoles
      editData.roles = parsed.roles
      editData.schemaPrivileges = parsed.schemaPrivileges
      editData.objectPrivileges = parsed.objectPrivileges
    } else if (isClickhouse && info.grants && Array.isArray(info.grants)) {
      // ClickHouse：SHOW GRANTS 的行就是 `GRANT … ON db.* TO user` 文本，与 MySQL
      // 同构 —— 复用同一套解析回填（全局/库/表三层），另留一份**结构化底稿**
      // chGrantRows（scope/privilege/owner/object，一权限一行），保存时算撤销差量用。
      const lines = info.grants.filter(g => g && !g.startsWith('--'))
      editData.grants = lines
      const parsed = parseMySqlGrants(lines)
      editData.privileges = parsed.privileges
      editData.dbPrivileges = parsed.dbPrivileges
      editData.tablePrivileges = parsed.tablePrivileges
      editData.routinePrivileges = parsed.routinePrivileges || []
    } else if (isOracle && Array.isArray(info.grantRows)) {
      // Oracle：结构化的一份（scope/privilege/owner/object）既是回填来源，
      // 也是"保存时算撤销差异"的底稿 —— 所以原样留一份在 editData 里。
      const rows = info.grantRows.filter(r => r && r.privilege)
      editData.oracleRows = rows
      editData.privileges = rows.filter(r => r.scope === 'global').map(r => r.privilege)
      editData.roles = rows.filter(r => r.scope === 'role').map(r => r.privilege)
      // 对象权限按「模式.对象」归并成一行（同一条 grant 可以带多个权限）
      const byObj = new Map()
      for (const r of rows.filter(r => r.scope === 'object')) {
        const key = String(r.owner || '') + '.' + String(r.object || '')
        if (!byObj.has(key)) byObj.set(key, { database: r.owner || '', table: r.object || '', privileges: [] })
        byObj.get(key).privileges.push(r.privilege)
      }
      editData.tablePrivileges = [...byObj.values()]
    } else if ((target.type === 'POSTGRESQL' || target.type === 'KINGBASE') && Array.isArray(info.grantRows)) {
      // PG/KingbaseES：三层细粒度读回（scope = schema / table / function|procedure）。
      // 模式级落在 dbPrivileges（database 字段就是模式名）；例程行的 scope 本身就带
      // function/procedure 类型 —— 撤销要拼 `on function|procedure`，回填时转成 kind。
      const rows = info.grantRows.filter(r => r && r.privilege)
      editData.pgRows = rows
      // 角色成员关系（scope = role，后端从 pg_auth_members 补的一层）：
      // 「服务器权限」页的角色清单是按 form.roles 回填勾选的 —— 不回填就一个勾都没有，
      // 于是"取消勾选一个角色"这个动作根本发生不了（撤销也就永远发不出去）。
      editData.roles = rows.filter(r => r.scope === 'role').map(r => r.privilege)
      // 同一目标的多条授权并成一行（`grant select, update on …` 是两次授权也能并）。
      // 例程同名重载（不同签名）读回是重复行，这里也一并归并。
      const merge = (list, keyOf, make) => {
        const byKey = new Map()
        for (const r of list) {
          const key = keyOf(r)
          if (!byKey.has(key)) byKey.set(key, make(r))
          byKey.get(key).privileges.push(r.privilege)
        }
        return [...byKey.values()]
      }
      // 库级（scope = database，owner = 库名）—— 与模式级（scope = schema）分开回填
      editData.pgDbPrivileges = merge(
        rows.filter(r => r.scope === 'database'),
        (r) => String(r.owner || ''),
        (r) => ({ database: r.owner || '', privileges: [] })
      )
      editData.dbPrivileges = merge(
        rows.filter(r => r.scope === 'schema'),
        (r) => String(r.owner || ''),
        (r) => ({ database: r.owner || '', privileges: [] })
      )
      editData.tablePrivileges = merge(
        rows.filter(r => r.scope === 'table'),
        (r) => String(r.owner || '') + '.' + String(r.object || ''),
        (r) => ({ database: r.owner || '', table: r.object || '', privileges: [] })
      )
      editData.routinePrivileges = merge(
        rows.filter(r => r.scope === 'function' || r.scope === 'procedure'),
        (r) => String(r.owner || '') + ':' + String(r.object || ''),
        (r) => ({ database: r.owner || '', kind: String(r.scope).toUpperCase(), routine: r.object || '', privileges: [] })
      )
    } else if (target.type === 'H2' && Array.isArray(info.grantRows)) {
      // H2：只有表级授权一层（schema 放在 owner 里）。同一目标的多条授权并成一行；
      // 原始行留在 h2Rows —— 保存时按它算"原来有、现在取消了"的撤销差量。
      const rows = info.grantRows.filter(r => r && r.privilege && r.scope === 'table')
      editData.h2Rows = rows
      const byKey = new Map()
      for (const r of rows) {
        const key = String(r.owner || '') + '.' + String(r.object || '')
        if (!byKey.has(key)) byKey.set(key, { database: r.owner || '', table: r.object || '', privileges: [] })
        byKey.get(key).privileges.push(r.privilege)
      }
      editData.tablePrivileges = [...byKey.values()]
    } else if (info.privileges || info.dbPrivileges || info.tablePrivileges) {
      // Doris 等方言直接返回结构化权限（其 SHOW GRANTS 不含权限明细）
      editData.privileges = info.privileges || []
      editData.dbPrivileges = info.dbPrivileges || []
      editData.tablePrivileges = info.tablePrivileges || []
    } else if (info.grants && Array.isArray(info.grants)) {
      const parsed = parseMySqlGrants(info.grants)
      editData.privileges = parsed.privileges
      editData.dbPrivileges = parsed.dbPrivileges
      editData.tablePrivileges = parsed.tablePrivileges
      editData.routinePrivileges = parsed.routinePrivileges || []
      // MySQL 8 / MariaDB 的角色：后端单独查了 mysql.role_edges，结构化行 scope='role'
      // （文本那份也在 grants 里，但解析器按 ON 子句吃，角色行没有 ON，反解不可靠）。
      editData.roles = (info.grantRows || []).filter(r => r && r.scope === 'role').map(r => r.privilege)
    }
    // 角色候选清单：服务器上出现过的角色（没有它就无法"授一个还没授过的角色"）。
    // **所有方言都要带** —— PG 的角色页、Oracle 的自定义角色都靠它；
    // 原来只写在 MySQL 分支里，PG / Oracle 的自定义角色在界面上永远不出现。
    editData.availableRoles = info.availableRoles || []
    if (info.roles && !isMssql) editData.roles = info.roles
  } catch (e) {
    // 不能静默：拿不到详情时表单会显示成「没有权限」，与「确实没有权限」无法区分
    ElMessage.warning(t('mv.loadUserPrivFailed', { detail: errMsg(e) }))
  }
  return editData
}

const openUserEdit = async () => {
  const d = ctxMenu.value.data
  if (!d) return
  closeCtxMenu()
  const fullName = d.objectName || d.label
  const db = d.db || currentDb.value
  const host = d.host || ''
  const cid = String(d.connId || currentConnId.value || '')
  const editData = await buildUserEditData({
    fullName, db, connId: cid,
    name: d.name || (host ? String(fullName).split('@')[0] : fullName),
    host
  })
  openTab({
    id: tabKey('user-form:edit:' + fullName, cid), type: 'user-form', mode: 'edit', editData,
    // 该类型没有"改用户"的能力（如达梦只有清单与详情）⇒ 表单只给看
    readOnly: !featureOf(cid, 'supportsUserManage'),
    connId: cid, database: db, label: t('mv.editUserLabel', { name: userLabel(fullName, cid) })
  })
}

// 详情页的「编辑用户」：连接/库跟着**详情页自己**（用户可能早已切走当前连接）
const onUserDetailEdit = ({ name, connId, database }) => {
  const cid = String(connId || currentConnId.value || '')
  // 与右键「编辑用户」同一口径：该类型不支持改用户时，表单只给看
  openUserEditByName(name, cid, database, !featureOf(cid, 'supportsUserManage'))
}

// 角色权限：以角色为主体另开一张表单（同一套授权矩阵，保存走 alter-role）
const openRoleEditByName = async (label, connId, db) => {
  const cid = String(connId || currentConnId.value || '')
  const database = db || currentDb.value
  const editData = await buildUserEditData({ fullName: label, db: database, connId: cid, asRole: true })
  openTab({
    id: tabKey('user-form:role:' + label, cid), type: 'user-form', mode: 'edit', editData,
    asRole: true, connId: cid, database, label: t('mv.rolePrivTitle', { name: label })
  })
}

// 角色页签里点「编辑角色权限」→ 从当前用户表单跳到该角色的表单
const onUserFormEditRole = (tab, ev) => {
  const label = String((ev && ev.label) || '').trim()
  if (!label) return
  openRoleEditByName(label, tab && tab.connId, tab && tab.database)
}

const openUserEditByName = async (fullName, connId, db, readOnly = false) => {
  const cid = String(connId || currentConnId.value || '')
  const database = db || currentDb.value
  const editData = await buildUserEditData({ fullName, db: database, connId: cid })
  openTab({ id: tabKey('user-form:edit:' + fullName, cid), type: 'user-form', mode: 'edit', editData, readOnly, connId: cid, database, label: t('mv.editUserLabel', { name: userLabel(fullName, cid) }) })
}

// ===== 用户管理页（顶栏第一个入口）=====
// 为什么从树上搬到顶栏：用户是**连接级**对象，散在每棵库树里既不好找，也没法在
// 一个地方对照着管。清单、能力判定、表单全部复用既有链路（/users、/features、UserForm），
// 这里只负责"开页签"与"保存后让列表刷新"。
const userListTick = ref(0)

const openUserManage = () => {
  // 不再在这里拦 NoSQL：用户管理页对"没有用户概念"的类型统一显示一句说明
  // （与 H2 / SQLite 这些关系型完全同一套空态），入口对所有数据源都开得进去。
  openTab({
    id: 'users', type: 'users', connId: String(currentConnId.value || ''),
    database: '', label: t('nav.userManage')
  })
}

// 页面里点「新增用户 / 编辑·授权」→ 打开既有 UserForm 页签
// `readOnly` 由用户管理页按该类型的能力给出（如达梦只有清单与详情）：那时表单只给看，
// 保存按钮置灰 —— 免得填完才被后端回一句"不支持这个操作"。
const onUserManageForm = async ({ mode, connId, database, fullName, readOnly }) => {
  const cid = String(connId || currentConnId.value || '')
  if (mode === 'create') {
    openTab({
      id: tabKey('user-form:create:' + (++tabSeq), cid), type: 'user-form', mode: 'create',
      editData: {}, connId: cid, database: database || '', label: t('mv.newUserTitle')
    })
    return
  }
  await openUserEditByName(fullName, cid, database, readOnly)
}

// 角色管理页点「编辑 / 授权」→ 以**角色为主体**打开同一张授权表单
// （asRole=true，保存走 alter-role：只出差量 GRANT / REVOKE）。
const onUserManageRole = ({ connId, label, name, host }) => {
  const full = String(label || '').trim() || (host ? `${name}@${host}` : String(name || ''))
  if (!full) return
  openRoleEditByName(full, connId, '')
}

const onUserFormSaved = () => {
  // 保存完让「用户管理」列表刷新（树上的用户分类已下掉，不再需要刷它）
  userListTick.value += 1
}

/** 对象删除的**确认框**（树右键与「对象清单页」共用）：文案按对象种类给，
 *  确认后交给 doDropObject 生成 DROP 并收尾。返回 Promise<boolean>（真删了才算 true）。 */
const confirmDropObject = (d, db) => {
  const map = {
    view: t('mv.catView'), function: t('mv.catFunc'), procedure: t('mv.catProc'),
    trigger: t('mv.catTrigger'), event: t('mv.catEvent')
  }
  const label = map[d.objectKind] || t('mv.catObject')
  return ElMessageBox.confirm(
    t('mv.deleteItemBody', { kind: label, name: d.label }),
    t('mv.deleteKindTitle', { kind: label }),
    { type: 'error', confirmButtonText: t('mv.dropConfirm'), cancelButtonText: t('common.cancel') }
  ).then(() => doDropObject(d, db, label)).catch(() => false)
}

const objDrop = () => {
  const d = ctxMenu.value.data
  if (!d) return
  const db = d.db || currentDb.value
  if (!guardWrite(d.connId || currentConnId.value, t('common.delete'))) { closeCtxMenu(); return }
  closeCtxMenu()
  confirmDropObject(d, db)
}

const doDropObject = async (d, db, label, opts = {}) => {
  const name = objName(d)
  // 连接用**节点自己的**：右击的可能是非当前连接里的对象（原来是 conn.value.id，
  // 那种情况下会删到当前连接的同名对象上去）
  const cid = String(d.connId || currentConnId.value || '')
  const targetConn = allConnections.value.find(x => String(x.id) === cid) || conn.value
  const ct = String(targetConn?.type || '').toUpperCase()
  const q = (str) => quoteIdent(str, ct)
  const cont = dropContainer(db, ct)
  const target = cont ? `${q(cont)}.${q(name)}` : q(name)
  // `IF EXISTS` 是不是认，由各类型定义的 `dropIfExists` 声明（Oracle / DM / DB2 / Derby
  // 的 DROP 里没有这个子句，写了报 ORA-00933 / SQLCODE=-104）
  const ie = dropIfExistsOf(ct) ? ' IF EXISTS' : ''
  let sql
  if (d.objectKind === 'view') sql = `DROP VIEW${ie} ${target}`
  else if (d.objectKind === 'function') sql = `DROP FUNCTION${ie} ${target}`
  else if (d.objectKind === 'procedure') sql = `DROP PROCEDURE${ie} ${target}`
  else if (d.objectKind === 'trigger') sql = `DROP TRIGGER${ie} ${target}`
  else if (d.objectKind === 'event') sql = `DROP EVENT${ie} ${target}`
  else {
    // 原来这里是光秃秃的 `return`：右键点「删除」什么都不发生，也没有任何提示，
    // 用户只会以为界面卡住了。索引不在这个树的管辖范围内（它在表结构的「索引」页签里管），
    // 就把这句话直接说出来。
    ElMessage.warning(t('mv.dropUnsupported', { kind: (d.objectKind || t('mv.thisObject')) }))
    return
  }
  try {
    const res = await alterTable(cid || conn.value.id, db, sql)
    if (res.success) {
      // quiet（批量删除用）：提示与刷树由调用方统一做一次，这里逐条弹/逐条刷
      // 会把「成功 42 / 失败 1」这种汇总淹在几十条 toast 里。
      if (!opts.quiet) {
        ElMessage.success(t('mv.kindDeleted', { kind: label, name: d.label }))
        // 关闭该对象的详情页签
        const tabId = (d.objectKind === 'view' ? 'object:view:' + name : d.objectKind + ':' + (d.objectName || name))
        const idx = tabs.value.findIndex(x => x.id === tabId)
        if (idx !== -1) tabs.value.splice(idx, 1)
        const catMap = { view: 'views', function: 'procs', procedure: 'procs', trigger: 'triggers', event: 'events' }
        const cat = catMap[d.objectKind]
        if (cat) refreshCatNode(db, cat)
        else refreshDbNode(db)
      }
      return true
    }
    if (!opts.quiet) ElMessage.error(t('mv.deleteFailed', { detail: (res.message || t('common.unknownError')) }))
  } catch (e) { if (!opts.quiet) ElMessage.error(t('mv.deleteFailed', { detail: errMsg(e) })) }
  return false
}

const objRefresh = () => {
  const d = ctxMenu.value.data
  if (!d) return
  closeCtxMenu()
  const db = d.db || currentDb.value
  const catMap = { table: 'tables', view: 'views', function: 'procs', procedure: 'procs', trigger: 'triggers', event: 'events', user: 'users' }
  const cat = catMap[d.objectKind]
  if (cat) refreshCatNode(db, cat)
  else refreshDbNode(db)
}

// 导出所用的连接：轮询 / 取消 / 收尾下载都发生在异步回调里，那时 conn 可能已被切走，
// 必须记住「发起导出时那个连接」，否则会去问错误的数据源要任务进度。
const exportConnId = ref('')

const ctxExport = async (format) => {
  if (!ctxMenu.value.data) return
  const d = ctxMenu.value.data
  const cid = ctxConnId(d)
  const db = d.db || currentDb.value
  const name = d.table || d.label
  closeCtxMenu()
  // **先选保存位置，再提交导出**（与数据预览那条链路一致）：
  // 异步导出跑几十秒~几分钟，跑完时浏览器的"用户手势"早已过期，那时再弹另存为会被
  // 安全策略拒绝（SecurityError），只能退回静默下载到默认目录 —— 用户看到的正是
  // 「导出完才让我选文件夹」。这一步必须放在下面任何 await 之前，否则手势也丢了。
  const target = await pickExportTarget(name, format)
  if (target && target.canceled) return
  if (target && target.failed) { ElMessage.error(t('mv.saveDialogFailed')); return }
  exportConnId.value = cid
  exportTargetName.value = name
  exportStatus.value = 'running'
  exportDone.value = 0
  exportTotal.value = -1
  exportPhase.value = t('mv.exportPreparing')
  exportMessage.value = t('mv.submittingExport')
  exportLogs.value = []
  exportState.seenLogs = 0
  exportCanceling.value = false
  try {
    const payload = { format, table: name, database: db }
    // SQL UPDATE/DELETE 导出：附带主键列用于生成精确 WHERE 条件（仅物理表）
    if (format === 'sql-update' || format === 'sql-delete') {
      try {
        const cols = await listColumns(cid, db, name)
        const pks = cols.filter(c => c.primaryKey).map(c => c.name)
        if (pks.length) payload.pkColumns = pks.join(',')
      } catch { /* 主键获取失败则退化为整行条件 */ }
    }
    const res = await exportStart(cid, payload)
    if (!res.success || !res.taskId) {
      throw new Error(res.message || t('mv.exportSubmitFailed'))
    }
    exportTaskId.value = res.taskId
    // 登记到任务中心：进度窗被关掉（或切到别的页签）之后，这条导出还能从顶栏找回来接着看
    addBgTask({
      id: res.taskId,
      kind: 'export',
      title: `${connFor(cid)?.name || labelOf(String(connFor(cid)?.type || ''))} / ${db ? db + '.' : ''}${name} · ${String(format || '').toUpperCase()}`,
      connId: cid,
      database: db,
      extra: { name, format }
    })
    exportProgressVisible.value = true
    startExportPolling(name, format, target)
  } catch (e) {
    ElMessage.error(t('mv.exportFailed', { detail: errMsg(e) }))
  }
}

// 导出进度状态袋：与 useExportTask 共用 applyTaskSnapshot（字段口径、日志增量逻辑一处维护）
const exportState = {
  status: exportStatus, done: exportDone, total: exportTotal,
  phase: exportPhase, message: exportMessage, logs: exportLogs,
  seenLogs: 0
}

const startExportPolling = (name, format, target = null) => {
  if (exportPollTimer) clearInterval(exportPollTimer)
  exportPollArgs = { name, format, target }
  exportPollFails = 0
  const myTaskId = exportTaskId.value
  const myTimer = setInterval(async () => {
    // 与 useExportTask 同一套身份校验：旧轮询的迟到响应绝不能停新轮询/写新句柄
    if (!exportTaskId.value || exportPollTimer !== myTimer || exportTaskId.value !== myTaskId) return
    try {
      const cid = exportConnId.value || String(conn.value?.id || '')
      const r = await exportTask(cid, myTaskId)
      // await 期间用户又发起一次导出：旧响应到得再晚也直接丢掉
      if (exportPollTimer !== myTimer || exportTaskId.value !== myTaskId) return
      exportPollFails = 0
      // 与 useExportTask 共用同一套「应用快照」：日志按 logsSeq 增量追加（不再每轮重建时间戳）
      applyTaskSnapshot(exportState, r)
      if (exportStatus.value !== 'running') {
        clearInterval(myTimer)
        exportPollTimer = null
        // 终态立刻写回任务记录（别等 5 秒那一轮）：任务中心里这条导出马上变「成功/失败」
        setBgTaskStatus(myTaskId, exportStatus.value, {
          status: exportStatus.value,
          message: exportMessage.value,
          phase: exportPhase.value,
          fileName: r.fileName,
          logs: exportLogs.value.map(l => l.text),
          elapsedMs: r.elapsedMs
        })
        // 与 useExportTask 共用同一套收尾：按导出前选好的位置直接落盘（不再结束时才弹另存为）
        await finishExport(exportState, cid, myTaskId, name, format, target)
      }
    } catch (e) {
      if (exportPollTimer !== myTimer || exportTaskId.value !== myTaskId) return
      exportPollFails += 1
      console.warn('[export] 右键导出进度轮询失败：', exportPollFails, e?.message || e)
      // 容忍偶发抖动，连续 3 次才判为真的断了：否则后端重启/断网时每 300ms 无限打请求
      if (exportPollFails >= 3) {
        clearInterval(myTimer)
        exportPollTimer = null
        // 只是查不到进度，不是导出失败：后端任务很可能仍在写文件。标 error 会让
        // 弹窗写「失败」，任务中心那条却还显示运行中，自相矛盾。
        exportStatus.value = 'pollError'
        exportPhase.value = t('et.pollFailed')
        exportMessage.value = `${t('et.pollFailedMsg', { detail: errMsg(e) })}。${t('common.pollFailedStillRunning')}`
        ElMessage.warning(t('common.pollFailedStillRunning'))
      }
    }
  }, 300)
  // 必须回写句柄：上面的身份校验靠它认领当前轮询
  exportPollTimer = myTimer
}

/** 右键导出的进度查询断线后接回同一个任务（不重新提交，保存句柄继续用） */
const retryExportPolling = () => {
  if (!exportTaskId.value || !exportPollArgs || exportStatus.value !== 'pollError') return
  exportStatus.value = 'running'
  exportProgressVisible.value = true
  startExportPolling(exportPollArgs.name, exportPollArgs.format, exportPollArgs.target)
}

const cancelExportTask = async () => {
  if (!exportTaskId.value) return
  exportCanceling.value = true
  try {
    await exportCancel(exportConnId.value || String(conn.value?.id || ''), exportTaskId.value)
  } catch (e) {
    ElMessage.error(t('mv.cancelFailed', { detail: errMsg(e) }))
  } finally {
    setTimeout(() => { exportCanceling.value = false }, 2000)
  }
}

const onExportProgressClose = () => {
  exportProgressVisible.value = false
  if (exportPollTimer) { clearInterval(exportPollTimer); exportPollTimer = null }
}
/**
 * 右键的库/模式是不是"已打开" —— **直接复用图标那套判据**（`isDbOpened`）。
 *
 * 为什么不在这里再写一份：真机上出现过「图标是灰的（未打开），右键却写着「关闭数据库」」
 * —— 两处各写一遍，迟早对不上（本文件里同类事故已经不止一次）。
 * 现在图标、菜单、页签口径共用同一个函数，颜色与文案不可能再打架。
 */
const isDbCurrentOpen = computed(() => isDbOpened(treeCtxMenu.value.data))

// ====== 数据库节点右键菜单操作 ======
const dbCtxToggleOpen = () => {
  const d = treeCtxMenu.value.data
  if (!d) return
  closeTreeCtxMenu()
  // 与菜单文案、图标明暗同一个判据（见 isDbCurrentOpen 的说明）
  const isOpen = isDbOpened(d)
  // ⚠️ 关/开、断会话、页签归属全都用**节点自己那条库名**，不能用 `d.db` ——
  // 右键模式的菜单里那是被改写成「库」的副本（`FREE`），用它去比当前库 `FREE.ANONYMOUS`
  // 永远不等，于是"关了等于没关"：当前库没清、页签没关、图标照样亮（真机复现过）。
  const db = nodeOwnDb(d)
  const sid = String(d.connId || currentConnId.value || '')
  if (!db) return
  if (isOpen) {
    // 关闭数据库：从「已打开」名单移除 → 真正断开会话 → 清当前库 → 关该库的页签 → 收起节点。
    // **只关这一个**：其它已打开的库/模式原样保留（这正是并开的语义）。
    markDbClosed(d)
    // **真正断开会话**：该库的语句跑在它的影子连接上，调后端按库断掉 ——
    // 只清前端状态的话，内核池里那条会话还挂数据库上（用户要求真正关闭）。
    if (sid) {
      disconnectDatabase(sid, db).catch((e) => {
        console.warn('[conn] 按库断开会话失败（该库的语句连接可能仍挂在数据库侧）：', db, e?.message || e)
      })
    }
    // 清「当前库」：按**节点自己的连接**清（右击的可能是非当前连接里的库），
    // 当前连接才对得上时才动全局的 currentDb。
    if (String(currentDbByConn.value[sid] || '') === db) delete currentDbByConn.value[sid]
    if (String(currentConnId.value || '') === sid && String(currentDb.value || '') === db) currentDb.value = ''
    // 关闭属于该数据库的 tab（表数据、表结构、对象、表单等）。
    // 只关这个连接下的 —— 页签栏全局之后，别的数据源的同名库不能被牵连；
    // 反过来，**同一个库**的页签必须都关掉（含没写 connId 的），否则 isDbOpened 里
    // "开着这个库的页签也算打开"那条会让图标一直亮着 —— 判定与清理必须同一口径。
    tabs.value = tabs.value.filter(t => {
      if (!t.database) return true                                  // 不依赖库的页签（脚本等）
      if (String(t.database) !== db) return true                    // 别的库
      const tabConn = String(t.connId || '')
      if (tabConn && sid && tabConn !== sid) return true            // 别的连接里的同名库
      return false
    })
    // 如果当前激活的 tab 被关闭了，切换到第一个可用 tab
    if (activeTab.value && !tabs.value.find(t => t.id === activeTab.value)) {
      activeTab.value = tabs.value[0]?.id || ''
    }
    nextTick(() => {
      collapseNode(d.id)
    })
  } else {
    // 打开数据库：先切换到目标连接（若不同），再设为当前库，展开节点
    ensureDbConn(d)
    setCurrentDb(db)
    markDbOpen(d)
    refreshAllTables()
    nextTick(() => {
      expandNode(d.id)
    })
  }
}

// 确保当前连接与目标数据库所在连接一致（用于数据库右键操作）
const ensureDbConn = (d) => {
  const targetConnId = String(d.connId)
  if (currentConnId.value !== targetConnId) {
    saveConnState()
    currentConnId.value = targetConnId
    const c = allConnections.value.find(x => String(x.id) === targetConnId)
    conn.value = c || null
    sessionStorage.setItem('dbmind.currentConnId', targetConnId)
    dbs.value = dbsByConn.value[targetConnId] || []
  }
}

/* 右击数据库 → 数据对比 / 数据传输：与顶栏按钮是同一件事，只是把**源**预先切到右击这个库。
   顶栏那两个弹窗读的是 `conn` + `currentDb`（见模板里的 :conn / :database），所以这里
   先 ensureDbConn（它只切连接，不管库）+ setCurrentDb，再打开。
   nextTick 打开：顶栏入口若发现弹窗已是打开态会先关、下一帧再开（否则「点了没反应」），
   这里跟着它一个节奏，避免边界上开关打架。 */
const dbCtxCompare = () => {
  const d = treeCtxMenu.value.data
  if (!d) return
  closeTreeCtxMenu()
  ensureDbConn(d)
  setCurrentDb(d.realDb || d.db || d.label)
  nextTick(openCompare)
}
const dbCtxSync = () => {
  const d = treeCtxMenu.value.data
  if (!d) return
  closeTreeCtxMenu()
  ensureDbConn(d)
  setCurrentDb(d.realDb || d.db || d.label)
  nextTick(openSync)
}

const dbCtxNewQuery = () => {
  const d = treeCtxMenu.value.data
  if (!d) return
  closeTreeCtxMenu()
  ensureDbConn(d)
  // 库值用节点自己的那条（模式 = 「库.模式」）：与"左键点开这个节点"完全一致，
  // 否则在模式上右键新建查询会退化成整个库、把模式丢掉。
  const db = nodeOwnDb(d)
  setCurrentDb(db)
  newQueryTab({ connId: String(d.connId), database: db })
}

/**
 * 哪些类型的「库」下面是**真正的模式层**，可以在库节点（模式根目录）上右键新建模式。
 *
 * 只认这三家：PG / Kingbase 的 schema 是独立命名空间；SQL Server 的 schema 也独立于用户。
 * Oracle / DM 的"模式"就是用户（先建用户才有模式，见 hideDbLevelOf），
 * MySQL 系 / SQLite / H2 的库本身就是命名空间 —— 都没有独立的 CREATE SCHEMA。
 */
const canNewSchema = computed(() => {
  const d = treeCtxMenu.value.data
  if (treeCtxMenu.value.kind !== 'db' || !d) return false
  // 能力声明在各类型定义里（`canCreateSchema`），不再维护第三份名单
  return canCreateSchemaOf(String(d.connType || '').toUpperCase())
})

/** 库节点右键「新建模式」：输入名字 → `CREATE SCHEMA` → 重拉这个库的模式清单。 */
const dbCtxNewSchema = async () => {
  const d = treeCtxMenu.value.data
  if (!d) return
  closeTreeCtxMenu()
  const connId = String(d.connId || currentConnId.value || '')
  const db = String(d.realDb || d.db || d.label || '')
  const type = String(d.connType || '').toUpperCase()
  if (!connId || !db) return
  // 与其它写操作同一道闸门（只读连接 / 生产环境保护）
  if (!guardWrite(connId, t('tree.menu.newSchema'))) return
  let name = ''
  try {
    const r = await ElMessageBox.prompt(t('mv.newSchemaBody', { db }), t('tree.menu.newSchema'), {
      confirmButtonText: t('mv.newSchemaOk'),
      cancelButtonText: t('common.cancel'),
      inputPlaceholder: t('mv.newSchemaPlaceholder'),
      // 先在前端挡一道形状：空名 / 空格 / 引号拼进 SQL 只会换来一句语法错
      inputValidator: (v) => /^[A-Za-z_][A-Za-z0-9_$]{0,127}$/.test(String(v || '').trim()) || t('mv.newSchemaInvalid')
    })
    name = String((r && r.value) || '').trim()
  } catch {
    return // 用户取消
  }
  if (!name) return
  try {
    await alterTable(connId, db, `CREATE SCHEMA ${quoteIdent(name, type)}`)
    ElMessage.success(t('mv.newSchemaDone', { name }))
    // 重新拉模式清单（refreshDbNode 会把节点置为未加载并重新展开，新模式随即出现）
    refreshDbNode(db, connId)
  } catch (e) {
    showErrorModal(errMsg(e, t('mv.newSchemaFailed')))
  }
}

const dbCtxShowDdl = async () => {
  const d = treeCtxMenu.value.data
  if (!d) return
  closeTreeCtxMenu()
  ensureDbConn(d)
  // 查看建库语句的查询 SQL 由各类型模块提供；返回 null 表示该类型无建库语句
  // 类型取自节点自己的连接：全局 conn 为空（启动后直接右键库节点）时 type 会是 ''，
  // 建库语句就整段拼错（byType('') 退回通用实现）
  const dbConn = connFor(d.connId)
  const type = dbConn?.type || ''
  const sql = byType(type).showDbDdlSql(d.realDb || d.db)
  if (sql === null) {
    dbDdlText.value = t('mv.noCreateDbComment', { kind: labelOf(type) })
    dbDdlVisible.value = true
    return
  }
  try {
    const res = await executeSql(ctxConnId(d), sql, d.db, null, null, null, null, true)
    if (res.success && res.rows && res.rows.length) {
      // 结果可能多列（MySQL SHOW CREATE DATABASE 第一列为库名），取含 CREATE 的列
      const row = res.rows[0]
      const vals = Object.values(row)
      const ddlVal = vals.find(v => typeof v === 'string' && /CREATE\s+(DATABASE|SCHEMA)/i.test(v))
        || vals[vals.length - 1] || vals[0] || ''
      // 目录视图看不全时（如无 VIEW ANY DEFINITION）某些列会是 NULL，别把空白画进弹窗
      dbDdlText.value = (typeof ddlVal === 'string' && ddlVal.trim())
        ? ddlVal
        : t('mv.fetchFailedComment', { detail: t('common.unknownError') }) + '\nCREATE DATABASE ' + quoteIdent(d.db) + ';'
    } else if (res.success) {
      dbDdlText.value = t('mv.createDbComment', { db: d.db }) + '\nCREATE DATABASE ' + quoteIdent(d.db) + ';'
    } else {
      dbDdlText.value = t('mv.fetchFailedComment', { detail: (res.message || t('common.unknownError')) }) + '\nCREATE DATABASE ' + quoteIdent(d.db) + ';'
    }
  } catch (e) {
    dbDdlText.value = t('mv.fetchFailedComment', { detail: (e?.message || e) }) + '\nCREATE DATABASE ' + quoteIdent(d.db) + ';'
  }
  dbDdlVisible.value = true
}

// 数据库右键弹窗的目标库（打开弹窗时保存，避免 menu.data 被后续右键覆盖）
let dbCtxTarget = null

const dbCtxRunSqlFile = () => {
  const d = treeCtxMenu.value.data
  if (!d) return
  // SQL 文件内容任意（DDL/DML 都可能），属于写操作入口，走统一前置闸门
  if (!guardWrite(d.connId, t('tree.menu.runSqlFile'))) return
  ensureDbConn(d)
  dbCtxTarget = d.db
  closeTreeCtxMenu()
  dbRunSqlVisible.value = true
}

// 运行 SQL 文件执行成功后刷新库节点（文件读取与执行在 RunSqlFileDialog.vue）
const onRunSqlFileDone = () => {
  const db = dbCtxTarget
  if (db) refreshDbNode(db)
}

// 打开转储弹窗（对象列表的拉取与导出逻辑已随 DbDumpDialog.vue 一并拆出）
const dbCtxDumpSql = () => {
  const d = treeCtxMenu.value.data
  if (!d) return
  ensureDbConn(d)
  dbCtxTarget = d.db
  closeTreeCtxMenu()
  dbDumpVisible.value = true
}

const dbCtxSearch = () => {
  const d = treeCtxMenu.value.data
  if (!d) return
  ensureDbConn(d)
  dbCtxTarget = d.db
  closeTreeCtxMenu()
  dbSearchVisible.value = true
}

// 打开「可视化 ER 关系图」tab（基于外键元数据自动布局 + 外键连线）
const dbCtxEr = () => {
  const d = treeCtxMenu.value.data
  if (!d) return
  closeTreeCtxMenu()
  openErTab(d.connId, d.db || d.label)
}
const openErTab = (connId, db) => {
  const cid = connId ? String(connId) : ''
  const id = 'er:' + cid + ':' + (db || '')
  openTab({ id, type: 'er', label: t('mv.erDiagramLabel', { db: (db || 'ER') }), connId: cid, database: db })
}

const dbCtxDrop = () => {
  const d = treeCtxMenu.value.data
  if (!d) return
  ensureDbConn(d)
  closeTreeCtxMenu()
  ElMessageBox.confirm(
    t('mv.dropDbBody', { name: d.db }),
    t('mv.dropDbTitle'),
    { type: 'error', confirmButtonText: t('mv.dropConfirm'), cancelButtonText: t('common.cancel') }
  ).then(() => doDbDrop(d)).catch(() => {})
}

/**
 * 哪些类型真有 `DROP DATABASE` 语法 —— 声明在各类型定义的 `canDropDatabase` 上
 * （见 types/index.js 的 canDropDatabaseOf）。
 *
 * 之前这里对所有类型都拼 `DROP DATABASE`，于是 Oracle / DM / H2 / Derby / SQLite 上
 * 用户点了「删除数据库」只会拿到一句数据库语法错误 —— 那既不是用户的问题，也帮不上他。
 * 现在这些类型直接说清「为什么没有这条语句、该怎么做」。
 */
const dropDbHint = (type) => {
  const ty = String(type || '').toUpperCase()
  if (ty === 'SQLITE') return t('mv.dropDbSqlite')
  if (ty === 'ORACLE' || ty === 'DM') return t('mv.dropDbOracle')
  if (ty === 'H2' || ty === 'DERBY') return t('mv.dropDbH2')
  if (ty === 'DB2') return t('mv.dropDbDb2')
  return t('mv.dropDbNone')
}

/**
 * 执行一条**库级 DDL**（CREATE / DROP DATABASE 这类）。
 *
 * 为什么走 `/query`（executeSql）而不是 `/alter`：
 *  - `alter` 会把整批语句包进事务（PG / Kingbase / openGauss / DB2 这些「DDL 可回滚」的方言），
 *    而 PG 系在事务块里**直接拒绝** `CREATE/DROP DATABASE`
 *    （"CREATE DATABASE cannot run inside a transaction block"，实验室 PG / Kingbase / openGauss 实测）；
 *  - `alter` 失败时返回 HTTP 200 + `success:false`，不检查就会「删库失败却提示已删除」。
 * 「新建数据库」走的就是 executeSql（见 NewDbDialog），两边口径一致。
 */
const execDbDdl = async (cid, sql) => {
  const res = await executeSql(cid, sql, null, null, null, 1, 2000, true)
  if (res && res.success === false) throw new Error(res.message || t('common.unknownError'))
  return res
}

const doDbDrop = async (d) => {
  const cid = ctxConnId(d)
  const type = String(connFor(cid)?.type || '').toUpperCase()
  if (!canDropDatabaseOf(type)) {
    ElMessage.warning(`${labelOf(type)}：${dropDbHint(type)}`)
    return
  }
  try {
    // catalog 层级（Doris）的库名是 `internal.bg_tgt` **全限定** —— 必须分段引号：
    // 整体引住会被当成一个叫 "internal.bg_tgt" 的名字找（真机踩过：报 doesn't exist）。
    // 删库也不需要「切到该库」（切进去反而可能阻止删除），database 参数留空
    const qualified = d.db.includes('.')
    const dropSql = qualified
      ? `DROP DATABASE ${d.db.split('.').map(p => quoteIdent(p)).join('.')}`
      : `DROP DATABASE ${quoteIdent(d.db)}`
    const bare = qualified ? d.db.split('.').pop() : d.db
    // **先清占用会话**：库被占用时 SQL Server / PG 会拒绝删除（3702 / "being accessed"）——
    // 我们自己的浏览/同步会话就占着，必须先踢掉：
    // - SQL Server：踢成单用户（ROLLBACK IMMEDIATE 回滚未提交事务）→ 再 DROP。
    //   `/query` 的默认会话是稳定的一条（ui_session_key 的兜底），两次请求仍在同一会话上，
    //   实测 SET SINGLE_USER 之后单独发 DROP 能进得去。
    // - PG 系（`pg_terminate_backend`，见类型定义的 dropDbKickSessions）：terminate 该库上
    //   除自身外的所有后端 → 再 DROP。RisingWave 没有这个函数，声明为 false。
    if (type === 'SQLSERVER') {
      await execDbDdl(cid, `ALTER DATABASE ${quoteIdent(bare)} SET SINGLE_USER WITH ROLLBACK IMMEDIATE`)
    } else if (dropDbKickSessionsOf(type)) {
      await execDbDdl(cid,
        `SELECT pg_terminate_backend(pid) FROM pg_stat_activity WHERE datname = '${bare.replace(/'/g, "''")}' AND pid <> pg_backend_pid()`)
    }
    // MySQL 系 / ClickHouse / Doris / PG 系：删库不受连接占用限制（SINGLE_USER 已在上面处理）
    await execDbDdl(cid, dropSql)
    ElMessage.success(t('mv.dbDeleted', { name: d.db }))
    refreshTree()
  } catch (e) {
    ElMessage.error(t('mv.deleteFailed', { detail: (e?.message || e) }))
  }
}

const dbCtxRefresh = () => {
  const d = treeCtxMenu.value.data
  if (!d) return
  closeTreeCtxMenu()
  // 模式节点的右键菜单复用的是「库」那一套，但动作必须只作用在这个模式上：
  // 菜单里的 d.db 已经被换成库名，而节点 id 里那段是 `realDb`（没有库层时是空串，见 dbOrSchemaNodes）
  if (d.kind === 'schema' && d.schema) {
    refreshSchemaNode(d.realDb || '', d.schema, d.connId)
    return
  }
  refreshDbNode(d.db, d.connId)
}

// ====== catalog 节点右键菜单操作（Doris）======
/**
 * 刷新一个 catalog 下的库列表。
 *
 * 与「刷新连接」刻意不同：那个清的是**连接级**缓存（库列表 + 各库表清单），
 * 而 catalog 这一层库压根不经过 `dbsByConn` —— 它是 `?catalog=` 单独查的
 * （见 lazyLoad 的 catalog 分支）。用连接级去清，结果是把别的 catalog 的东西
 * 一起冲掉，而这里真正要刷的那份反而没动。
 */
const catalogCtxRefresh = async () => {
  const d = treeCtxMenu.value.data
  if (!d) return
  closeTreeCtxMenu()
  const node = treeRef.value?.getNode(d.id)
  if (node && !node.loaded) {
    // 还没展开过：直接展开就是最新的（懒加载会现查一次），不必再走"替换子节点"
    expandNode(d.id)
    return
  }
  try {
    const list = await listDatabases(String(d.connId), d.catalog)
    const children = await dbOrSchemaNodes(String(d.connId), d.connType, list, d.catalog)
    d.children = children
    treeRef.value?.updateKeyChildren(d.id, children)
    // 换了一整批库节点：同样要重新过一遍顶部搜索词
    reapplyTreeFilter()
    ElMessage.success(t('mv.refreshed'))
  } catch (e) {
    ElMessage.error(t('mv.refreshFailed', { detail: errMsg(e) }))
  }
}

/** catalog 上「新建查询」：catalog 不参与"当前库"，直接复用连接的建查询逻辑。 */
const catalogCtxNewQuery = () => {
  const d = treeCtxMenu.value.data
  if (!d) return
  closeTreeCtxMenu()
  treeCtxNewQueryConn(d.connId)
}

/** catalog 上「删除」：`DROP CATALOG`。只删 Doris 里的**映射**，
 *  外部数据库（如 mysql_216 背后的 MySQL）里的数据原封不动，之后可重建。
 *  内置 internal 装着用户真正的库，Doris 不允许删 —— 菜单层已门控不显示。 */
const catalogCtxDrop = () => {
  const d = treeCtxMenu.value.data
  if (!d) return
  closeTreeCtxMenu()
  ElMessageBox.confirm(
    t('mv.dropCatalogBody', { name: d.catalog }),
    t('mv.dropCatalogTitle'),
    { type: 'warning', confirmButtonText: t('common.confirm'), cancelButtonText: t('common.cancel') }
  ).then(async () => {
    try {
      const res = await executeSql(String(d.connId), `DROP CATALOG ${quoteIdent(d.catalog)}`, '', null, null, null, null, true)
      if (!res.success) throw new Error(res.message || t('common.unknownError'))
      ElMessage.success(t('mv.catalogDropped', { name: d.catalog }))
      // 从树上摘掉该 catalog 节点（它下面的库/表节点随子树一起消失）
      treeRef.value?.remove(d.id)
      // **内存里那份 catalog 清单也要作废**：只摘节点的话，收起再展开连接时
      // lazyLoad 会拿旧清单把刚删掉的 catalog 又画回来（连上去才报错）。
      // 库清单缓存同理 —— 2 个 catalog 掉到 1 个会改变"平铺裸库名"的那套取值。
      delete catalogsByConn.value[String(d.connId)]
      removeSchemaCache('dbs:' + String(d.connId))
    } catch (e) {
      ElMessage.error(t('mv.dropCatalogFailed', { detail: errMsg(e) }))
    }
  }).catch(() => {})
}

onMounted(async () => {
  window.addEventListener('dc-scripts-changed', onScriptsChanged)
  // 设置页保存「安全与会话」后立即重读生产保护开关（不等页面重载）
  window.addEventListener('dbmind-safety-changed', loadSafetyFlags)
  window.addEventListener('keydown', onGlobalKey)
  await loadAllConnections()
  // 仅渲染树（展示所有配置好的连接），不自动连接任何数据源
  await buildTree()
  // 先把上次的页签快照灌回内存，再走「恢复连接」——
  // selectConn 内部会按连接取出页签，顺序反了就只能拿回一个空列表
  restoreSession()
  // 只有「刷新」这种加载才会走到这里（restoreSession 已保证）：把记忆里的连接自动 test 并展开
  //
  // ⚠️ 必须**自己包一层 try/catch**：这里失败（记忆里的连接已经连不上是最常见的）以前会
  // 直接把整个 onMounted 打断 —— 后面的初始化全都不执行，而且一点痕迹都没有。
  // 实测踩到：末尾那句「静默预热」的 setTimeout 因此从未注册，预热等于没做。
  const memId = sessionStorage.getItem('dbmind.currentConnId')
  if (memId) {
    const c = allConnections.value.find(x => String(x.id) === String(memId))
    if (c) {
      try {
        await selectConn(c.id)
        await nextTick()
        expandNode('conn:' + c.id)
      } catch (e) {
        console.warn('[启动] 自动展开上次的连接失败（不影响其它初始化）', e)
      }
    }
  }
  // 没有记忆连接时也要把常驻页签摆回来（AI 助手 / 知识库那类与连接无关的）
  if (!memId && Object.keys(globalTabState.value).length) {
    for (const g of openGlobalTabs()) {
      if (!tabs.value.some(t => t.id === g.id)) tabs.value.push({ ...g })
    }
  }
  // 每次启动都摆出「AI 助手」页签：新开软件直接进 AI，刷新时只补不抢焦点
  ensureAiStudioTab()
  // 静默预热（不 await）：延迟 2.5 秒再发，避开首屏渲染最忙的那一下。
  // 这一步让"用户手动点开第一条连接"从 5~10 秒变成 ~250ms —— 上面那条自动展开
  // 走的是同一条路，所以它仍要等一次冷启动（那本来就是"第一次"，绕不过去）。
  clearTimeout(warmupTimer)
  warmupTimer = setTimeout(() => { warmUpBeforeFirstClick() }, 2500)
})

// 页签变化就落盘：关掉浏览器再打开（或刷新）时能原样回来
watch([tabs, activeTab, globalTabState], scheduleSaveSession, { deep: true })
onBeforeUnmount(() => {
  clearTimeout(sessionTimer)
  saveSession()   // 离开前补一次，避免防抖窗口内的改动丢失

  // 摘掉挂在 window 上的监听。这些原本是「注册了就不管」的，
  // 而 MainView 在某些页签切换场景下会整个卸载再挂回来，
  // 于是每重挂一次就多叠一份回调 —— 表现是点一下、滚一下，同一段逻辑被执行 N 次。
  window.removeEventListener('click', ctxOutsideGuard, true)
  window.removeEventListener('mousedown', ctxOutsideGuard, true)
  window.removeEventListener('scroll', closeTreeCtxMenu, true)
  window.removeEventListener('scroll', closeTabCtxMenu, true)
  window.removeEventListener('keydown', onCtxMenuEscape)
  window.removeEventListener('dc-scripts-changed', onScriptsChanged)
  window.removeEventListener('dbmind-safety-changed', loadSafetyFlags)
  window.removeEventListener('keydown', onGlobalKey)
  // 网络恢复回调与启动定时器同样要收：MainView 会整个卸载再挂回来（见上面密钥一行），
  // 留着的话每重挂一次就多一份 online 回调、多一轮静默预热请求。
  window.removeEventListener('online', onWindowOnline)
  cancelPrefetch()
  if (prewarmTimer) { clearTimeout(prewarmTimer); prewarmTimer = 0 }
  if (warmupTimer) { clearTimeout(warmupTimer); warmupTimer = 0 }
  if (exportPollTimer) { clearInterval(exportPollTimer); exportPollTimer = null }
  // 定时器也要停。这几个原本是"设了就不管"的：
  //  · bgTick 每秒 +1（重挂一次多一个心跳 → 后台任务的"已运行时长"会越走越快）
  //  · bgRefresh 每 5 秒打一次后台任务接口（重挂一次就多打一轮）
  //  · dangerTimer/dangerShowTimer 是危险操作（清表/删库）的确认倒计时
  //  · dlTimer/filterTimer 是下载进度与搜索防抖
  if (bgTickTimer) clearInterval(bgTickTimer)
  if (bgRefreshTimer) clearInterval(bgRefreshTimer)
  if (dangerTimer) { clearInterval(dangerTimer); dangerTimer = null }
  if (dangerShowTimer) { clearTimeout(dangerShowTimer); dangerShowTimer = null }
  if (dlTimer) { clearInterval(dlTimer); dlTimer = null }
  if (filterTimer) { clearTimeout(filterTimer); filterTimer = null }
})

// 监听 URL id 变化（如外部链接跳转）
watch(() => route.query.id, (id) => {
  if (id && id !== conn.value?.id && allConnections.value.find(c => c.id === id)) {
    selectConn(id)
  }
})

// ---------- 首页 KPI：总连接数 / 已连接数 / 连接类型 ----------
// 已连接的口径与树里连接名旁的绿点一致（连上且没报过错）——
// 同一个「连上了」不该有两套判断。
const connectedCount = computed(() =>
  allConnections.value.filter(c => isConnOpen(c.id) && !connErrorSet.value.has(String(c.id))).length
)
const connTypeCount = computed(() => new Set(allConnections.value.map(c => String(c.type || ''))).size)
// 悬停看具体类型名：数量是概览，名字才是想确认的东西
const connTypeSummary = computed(() =>
  [...new Set(allConnections.value.map(c => typeLabel(c.type)))].join(' / ')
)
</script>

<style scoped>
.main-view { height: 100%; display: flex; flex-direction: column; }
.dlg-title { display: flex; align-items: center; gap: 8px; flex: 1; }
.dlg-title > span:nth-child(2) { flex: 1; }
/* 注：标题栏里原来有个「复制」按钮（.dlg-copy-btn，还要 margin-right: 48px 给全屏图标让位）。
   现在所有"代码块 + 复制"弹窗的复制按钮统一放在**右下角 footer**（与「生成 SQL」一致），
   标题栏只留图标 + 标题，那条让位规则也就一并删掉了。 */
.dlg-title-ic {
  width: 26px; height: 26px; border-radius: 7px; display: inline-flex;
  align-items: center; justify-content: center; color: var(--dc-on-primary);
  background: linear-gradient(135deg, var(--dc-primary), var(--dc-primary-deep));
  box-shadow: 0 2px 8px var(--dc-primary-glow);
}
.topbar {
  /* 顶栏高度 48 → 40px：这一条只有「图标 + 文字」的导航（约 32px 高），48 显得空。
     整页是 flex 纵向布局，高度变化会自动让给下方内容，没有任何按 48px 硬算的偏移。 */
  height: 40px; display: flex; align-items: center; justify-content: flex-start;
  padding: 0 16px 0 10px; flex-shrink: 0;
  background: linear-gradient(180deg, var(--dc-bg-card), var(--dc-bg-soft));
  border-bottom: 1px solid var(--dc-border);
  box-shadow: 0 1px 8px var(--dc-shadow-sm);
  position: relative; z-index: 5;
}
/* ---- 桌面壳：系统标题栏已隐藏，这一条顶栏充当标题栏 ----
   右侧窗口按钮贴边排布，悬停态与系统标题栏保持一致的习惯。
   拖动的实现在 script 里（onTopbarMouseDown / Move / Up 三段式 → 壳的 startDragging）。
   ⚠️ 这里**刻意不写 `-webkit-app-region`**：它是 Chromium 的私有拖动特性，WebView2 同为
   Chromium 内核，写上去会被当成"系统级拖动区"与那套三段式互相打架（实测拖不动），
   而它原本只是留给**已不在仓库里的 Electron 壳**用的 —— 留着弊大于利。 */
.topbar.is-desktop { padding-right: 0; }
/* macOS 的系统红绿灯按钮占着左上角，给品牌区让位 */
/* macOS：窗口用 Overlay（见 dbmind-desktop/src/main.rs 的注释）—— 系统那三个红绿灯浮在
   顶栏上、**与菜单同一行**（用户要的就是这个：不要单独占一行）。
   代价是它们的纵向位置由系统钉在标题栏那条 **28pt** 条带里（圆点中心距顶 14pt），
   而 wry 的 inset_traffic_lights 只让改横向 —— 所以这里把顶栏高度定成 **28px**，
   内容中心（align-items: center）也落在 14px，两边才是同一条水平线。
   （40px 时中心在 20px，比圆点低 6px，看着就是"三个圆点飘在上边"。）
   左边 84px 是给那三个圆点让位；全屏时系统会把它们连同条带一起收走，
   那段留白必须撤掉，否则左上角空一块 —— 见下面的 .is-mac-fs。 */
.topbar.is-mac { height: 28px; padding-left: 84px; }
.topbar.is-mac.is-mac-fs { padding-left: 10px; }
/* 28px 的条带里，导航项原本 6px 的上下内边距会把行高撑到 ~29px，收紧一档才不挤 */
.topbar.is-mac .top-nav-item { padding: 3px 10px; }.win-acts { margin-left: auto; align-self: stretch; display: flex; align-items: stretch; }
/* 窗口按钮：图标 16px 与左侧图标组一致（真机反馈 14px 偏小不协调） */
.win-act {
  width: 56px; height: 100%; flex-shrink: 0;
  display: inline-flex; align-items: center; justify-content: center;
  border: none; background: transparent; padding: 0; cursor: pointer;
  color: var(--dc-text-dim);
  transition: background .15s ease, color .15s ease;
}
/* 窗口按钮（– □ ✕）也跟「顶栏图标」走：它们本来就是按"和左侧图标组一致"定的尺寸
   （见上面那条注释），写死 16px 的话改了图标大小这一排就不协调了 */
.win-act svg { width: var(--dc-nav-icon, 16px); height: var(--dc-nav-icon, 16px); fill: none; stroke: currentColor; stroke-width: 1.4; }
.win-act:hover { background: var(--dc-bg-hover); color: var(--dc-text); }
.win-act.is-close:hover { background: #e81123; color: #fff; }
/* 顶栏右侧 10 个图标统一走 NavIcon（common/NavIcon.vue）：SVG 当 mask、颜色取
   currentColor，尺寸由组件里的 `--dc-nav-icon` 决定（与「设置 → 界面尺寸 → 顶栏右侧图标」
   同一个变量）。别在这里再加 width/height —— 两处尺寸规则迟早打架。 */
.top-nav { display: flex; align-items: center; gap: 6px; min-width: 0; }
.top-nav-item {
  display: inline-flex; align-items: center; gap: 5px;
  flex-shrink: 0;
  padding: 6px 11px; margin-right: 2px;
  /* 居中基准统一成"紧行盒"（min-height 保住原来的可点区域/悬停高度，约 6+21+6）：
     原来文字用的是继承来的行盒（≈1.5 倍字号），图标用的是紧盒（line-height:1），
     两个盒子等心对齐时**字形在行盒里并不居中**（字体上下留白不对称），
     于是文字看着偏高、图标像没对齐（用户反馈）。两边都收紧后按字形居中才准。 */
  min-height: 33px;
  line-height: 1;
  /* 字号/图标走「设置 → 通用 → 界面尺寸」写的 CSS 变量（见 utils/appearance.js），
     没设过时用后面的默认值兜底 —— 大小与原来完全一致 */
  font-size: var(--dc-nav-fs, 14px); font-weight: 500; color: var(--dc-text);
  border-radius: 6px; cursor: pointer; transition: all .15s;
  user-select: none;
}
.top-nav-item:hover { background: var(--dc-primary-wash); color: var(--dc-text-strong); }
.top-nav-item.dc-top-active { color: var(--dc-primary); font-weight: 600; }
/* 当前停留的功能入口（脚本管理 / 数据传输 / 用户管理……）：颜色 + 底纹点亮。
   **不加 font-weight** —— 顶栏放不放得下由 fitTopNav 按实测宽度收口，字重一变宽度就跳，
   会连带把「更多」菜单的折叠位置也抖一下。 */
.top-nav-item.top-menu-item.is-current,
.top-nav-item.top-nav-more.is-current {
  color: var(--dc-primary);
  background: var(--dc-primary-wash);
}
/* 收成图标的菜单项（fitTopNav，窗口窄时从右往左逐项收）：文字藏掉、对称 padding 让图标居中，
   文字提示走 v-fast-tip（120ms）。 */
.top-nav-item.icon-only { padding: 6px 9px; }
.top-nav-item.icon-only .nav-tx { display: none; }
/* 「更多」下拉的触发项：与普通菜单项同款，仅补个收起的箭头 */
.top-nav-more .more-caret { font-size: 12px; margin-left: 1px; transition: transform .15s; }
.top-nav-more:hover .more-caret { transform: rotate(180deg); }
/* el-dropdown 的触发元素可获得焦点：鼠标移走后浏览器默认的黑色 focus outline
   会一直留在框上（用户反馈的"黑框"）—— 只在顶栏这一处去掉，不影响全局可达性 */
.topbar .el-dropdown:focus,
.topbar .el-dropdown:focus-visible,
.topbar .el-dropdown:focus-within,
.topbar .top-nav-more:focus,
.topbar .top-nav-more:focus-visible,
.topbar .top-nav-more:focus-within { outline: none; box-shadow: none; }
.top-nav-arrow { font-size: var(--dc-nav-fs, 14px); color: var(--dc-text-dim); }
/* 顶栏图标分两类，各跟各的设置（用户明确的分工）：
   · 左侧菜单项里的图标（.top-nav-item，但不是 .top-icon-btn）→ 跟「顶栏菜单文字」走：
     图标 = 文字 + 2px（原来 14 → 16 就是这个关系），所以文字调大时图标同步变大，不会一大一小。
   · 右侧那组图标按钮（.top-icon-btn）→ 跟「顶栏右侧图标」走，独立一档。
   两类都顺手把图标盒子收紧（行高 1 + flex 居中）—— el-icon 默认继承外层行高、盒子比字形高，
   居中后视觉中心比文字略低，看着"图标和字没对齐"（用户反馈）。 */
.top-nav-item .el-icon {
  font-size: calc(var(--dc-nav-fs, 14px) + 2px);
  display: inline-flex; align-items: center; justify-content: center;
  line-height: 1; flex: 0 0 auto;
}
/* 右侧那组图标的尺寸由 index.css 的 `.top-icon-btn.top-icon-btn .el-icon` 决定
   （双类名权重更高，这里再写一条也不会生效，只会造成"两处真相"），故此处不重复声明。
   GitHub 的 octicon 现在也包在 el-icon 里，同样吃这条规则，所以不再需要 .gh-mark 的尺寸。 */
.conn-label { display: flex; align-items: center; gap: 6px; font-weight: 500; font-size: var(--dc-tree-fs, 14px); color: var(--dc-text); }
.conn-label.t-mysql { }
.conn-label.t-doris { }
.conn-label.t-postgresql { }
.conn-label.t-sqlite { }
.body { flex: 1; display: flex; min-height: 0; position: relative; }
.sidebar {
  background: linear-gradient(180deg, var(--dc-bg-sidebar), var(--dc-bg-input));
  border-right: 1px solid var(--dc-border);
  display: flex; flex-direction: column; flex-shrink: 0; min-width: 0;
}
.tree-resizer { width: 4px; flex-shrink: 0; cursor: col-resize; background: transparent; transition: background .15s; }
.tree-resizer:hover, body.dc-col-resizing .tree-resizer { background: var(--dc-primary-light); }

/* 浮动折叠按钮：sidebar 显示时贴底部居中，隐藏时贴左边缘中央 */
.sidebar-toggle {
  position: absolute;
  bottom: 10px;
  transform: translateX(-50%);
  width: 28px; height: 28px;
  display: inline-flex; align-items: center; justify-content: center;
  background: var(--dc-bg-card);
  border: 1px solid var(--dc-border);
  border-radius: 6px;
  color: var(--dc-text-dim);
  cursor: pointer;
  transition: all .2s;
  font-size: 16px;
  padding: 0;
  z-index: 6;
}
.sidebar-toggle:hover {
  background: var(--dc-primary-wash);
  border-color: var(--dc-primary);
  color: var(--dc-primary);
}
.sidebar-toggle.toggle-floating {
  top: 50%;
  bottom: auto;
  left: 4px !important;
  transform: translateY(-50%);
}

/* 数据源卡片 */
.ds-card { display: flex; align-items: center; gap: 10px; padding: 12px 12px; border-bottom: 1px solid var(--dc-border); background: linear-gradient(180deg, var(--dc-hover-wash), transparent); }
.ds-info { flex: 1; min-width: 0; }
.ds-name { font-size: 14px; font-weight: 700; color: var(--dc-text); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
.ds-type { font-size: 12px; color: var(--dc-text-dim); margin-top: 3px; }
.ds-host { color: var(--dc-text-dim); font-family: "SF Mono", Consolas, monospace; }
.ds-switch { width: 24px; height: 24px; border: 1px solid var(--dc-border); border-radius: 6px; background: transparent; color: var(--dc-text-dim); cursor: pointer; display: flex; align-items: center; justify-content: center; flex-shrink: 0; }
.ds-switch:hover { color: var(--dc-text); border-color: var(--dc-border-strong); background: var(--dc-bg-soft); }

/* 表树区：整块不滚动，标题/搜索框固定，仅下方树列表内部滚动 */
.tree-area { flex: 1; display: flex; flex-direction: column; overflow: hidden; padding: 10px 6px 8px; min-height: 0; }
.tree-title { display: flex; align-items: center; justify-content: space-between; padding: 0 8px 10px; flex-shrink: 0; }
.tree-title-label {
  display: flex; align-items: center; gap: 6px;
  font-size: 14px; font-weight: 700; color: var(--dc-text);
  letter-spacing: .3px;
}
.tree-title-label .el-icon { font-size: 16px; color: var(--dc-primary); }
.tree-title-btn {
  height: 28px; padding: 0 11px;
  font-size: 14px; font-weight: 500;
  background: var(--dc-primary-wash) !important;
  border: 1px solid var(--dc-primary) !important;
  color: var(--dc-primary) !important;
  border-radius: 6px;
  transition: all .2s ease;
}
.tree-title-btn:hover {
  background: var(--dc-primary-wash) !important;
  border-color: var(--dc-primary-light) !important;
  color: var(--dc-primary-light) !important;
  box-shadow: 0 2px 8px var(--dc-primary-glow);
}
.tree-empty { padding: 20px; text-align: center; color: var(--dc-text-weak); font-size: 13px; }
/* 树列表滚动容器：纵向滚动，横向不外溢（节点名靠省略号收尾） */
.tree-loading { flex: 1; min-height: 0; overflow-y: auto; overflow-x: hidden; position: relative; contain: layout paint; }
.placeholder-spin { animation: spin 1s linear infinite; }
@keyframes spin { from { transform: rotate(0deg); } to { transform: rotate(360deg); } }
/* 左侧树 loading：去掉遮罩背景，只保留旋转图标 */
.tree-loading :deep(.el-loading-mask) { background: transparent; }
.tree-loading :deep(.el-loading-spinner) { background: transparent; }
.tree-search { margin: 0 8px 10px; width: calc(100% - 16px); flex-shrink: 0; }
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
.cat-count { font-size: 11px; color: var(--dc-text-dim); background: var(--dc-bg-soft); border-radius: 999px; padding: 0 7px; height: 16px; display: inline-flex; align-items: center; flex-shrink: 0; margin-left: auto; }
.content { flex: 1; min-width: 0; min-height: 0; display: flex; flex-direction: column; background: linear-gradient(180deg, var(--dc-bg), var(--dc-bg-deep)); }
.conn-empty { flex: 1; display: flex; align-items: center; justify-content: center; }
.conn-switcher { width: 220px; }
.conn-switcher :deep(.el-input__prefix) { color: var(--dc-primary); margin-left: 4px; }
.conn-switcher :deep(.el-input__prefix .cs-icon) { font-size: 14px; }

/* 数据库 Logo 在树中：与树内 14px 的 el-icon 图标视觉一致，去掉灰色方块背景 */
.tree-logo { width: 14px; height: 14px; border-radius: 3px; flex-shrink: 0; }
.tree-logo :deep(img),
.tree-logo :deep(svg) {
  padding: 0 !important;
  background: transparent !important;
  filter: none !important;
  box-shadow: none !important;
  border-radius: 3px !important;
}

/* conn 节点行：与 tree-node 同构，确保 flex 填充 */
.conn-row { display: flex; align-items: center; gap: 5px; flex: 1; min-width: 0; }
.conn-label { flex: 1; min-width: 0; }
/* 拖拽：数据源行可抓取（拖拽换目录仍然可用）—— 但**不用抓取手型**：
   这里原来写的是 grab / grabbing，也就是那个"抓取手"，早先已按需求去掉。
   现在统一成**普通手型**（pointer）：整棵树的节点都是"可点"的
   （数据源=打开连接、库=打开/预览、分类=展开、表=预览），光标就该是同一个手。
   原先只有数据源那一行写了 cursor: default，于是同屏里"数据源是箭头、其余是手"
   （用户反馈"只有放到数据库上是箭头"）—— 现统一为手。 */
.dc-tree :deep(.el-tree-node__content),
.dc-tree :deep(.el-tree-node__content .conn-row),
.dc-tree :deep(.el-tree-node__content:active .conn-row) { cursor: pointer; }
/* 被拖起的节点半透明 */
.dc-tree :deep(.el-tree-node.is-dragging > .el-tree-node__content) { opacity: .45; }
/* 放置目标：目录节点高亮，提示"可放入此文件夹" */
.dc-tree :deep(.el-tree-node.is-drop-inner > .el-tree-node__content) {
  background: var(--dc-primary-wash, rgba(79,140,255,.15)) !important;
  box-shadow: inset 0 0 0 1px var(--dc-primary, #4f8cff);
}

/* logo 容器：承载角标 */
.logo-wrap { position: relative; display: inline-flex; flex-shrink: 0; }

/* 连接名后面的两个角标：「环境」（开发 / 测试 / 生产 …）与「只读」。
   两者**共用同一套度量与字体**，只差颜色 —— 颜色各自表达含义（环境是分类，只读是提醒）。
   用户反馈：它们原先长得像两种东西（只读：10px、无固定高、圆角 4；环境：11px、加粗、高 13、圆角 3，
   连字重都不一样），一眼看过去不像一组。
   现在收敛到同一组数值 —— **改其中一个就要连另一个一起改**。 */
.ro-badge,
.env-corner {
  flex: none;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  min-width: 15px;
  height: 15px;
  padding: 0 5px;
  margin-left: 4px;
  font-family: inherit;
  font-size: 10px;
  font-weight: 600;
  line-height: 1;
  letter-spacing: 0;
  border-radius: 4px;
  border: 1px solid transparent;
  vertical-align: middle;
  user-select: none;
}
/* 「只读」：warning 色系 —— 它是一句**提醒**（这条连接写不进去），不是分类标签 */
.ro-badge {
  color: var(--dc-warning);
  background: var(--dc-warning-wash);
  border-color: var(--dc-warning);
}
/* 环境角标：与「只读」**同一套公式**（文字 = 实色、边框 = 同一个实色、底色 = 16% 淡色），只有色调不同。
   原先每个环境各写一条 `border: 1px solid rgba(hue,.45)`，文字又来自另一个 0.45 的来源 ——
   于是环境角标的文字与边框都只有 45% 不透明度：**尺寸一样却看着又细又淡**，跟只读放一起像两种东西
   （用户反馈"框的样式、框的大小、字体大小看起来还是不一样"，实测盒 31x15、10px/600 都一致，差的就是这个）。 */
.env-corner {
  color: var(--ec, #8b95a3);
  background: var(--ec-bg, rgba(107,114,128,.16));
  border-color: var(--ec, #8b95a3);
}
/* 环境色调：只给两个变量，颜色公式在上一条里（改色只改这里） */
.env-corner-DEV { --ec: var(--dc-env-dev, #3ddc97); --ec-bg: var(--dc-env-dev-wash, rgba(61,220,151,.12)); }
.env-corner-TEST { --ec: var(--dc-env-test, #3b82f6); --ec-bg: var(--dc-env-test-wash, rgba(59,130,246,.14)); }
.env-corner-PROD { --ec: var(--dc-env-prod, #ef4444); --ec-bg: var(--dc-env-prod-wash, rgba(239,68,68,.12)); }
.env-corner-STAGING { --ec: var(--dc-env-staging, #a78bfa); --ec-bg: var(--dc-env-staging-wash, rgba(167,139,250,.12)); }
.env-corner-UAT { --ec: var(--dc-env-uat, #06b6d4); --ec-bg: var(--dc-env-uat-wash, rgba(6,182,212,.12)); }
.env-corner-none { --ec: var(--dc-env-none, #8b95a3); --ec-bg: var(--dc-env-none-wash, rgba(107,114,128,.12)); }
/* 环境文件夹节点：靠文字加粗 + 顶部分隔（通过 el-tree 第一层选择器） */
.dc-tree :deep(.el-tree > .el-tree-node > .el-tree-node__content) {
  border-top: 1px solid var(--dc-border);
  margin-top: 2px;
  background: var(--dc-hover-wash);
}
.dc-tree :deep(.el-tree > .el-tree-node:first-child > .el-tree-node__content) { border-top: none; margin-top: 0; }
.env-folder-label { font-weight: 700; font-size: 14px; letter-spacing: .3px; color: var(--dc-text); }
.env-count { font-size: 11px; color: var(--dc-text-dim); background: var(--dc-bg-soft); border-radius: 999px; padding: 0 7px; height: 16px; display: inline-flex; align-items: center; flex-shrink: 0; margin-left: auto; }


/* 树右键菜单浮层 */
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
.tree-ctx-menu .ctx-item .el-icon { font-size: 14px; }
.tree-ctx-menu .divider { height: 1px; background: var(--dc-border); margin: 4px 6px; }
.tab-ctx-menu {
  position: fixed; z-index: 3000; min-width: 180px;
  background: var(--dc-bg-sidebar); border: 1px solid var(--dc-border);
  border-radius: 6px; padding: 4px 0; box-shadow: var(--dc-shadow);
  list-style: none; margin: 0; font-size: 14px;
}
.tab-ctx-menu .ctx-item {
  display: flex; align-items: center; gap: 8px;
  padding: 7px 14px; cursor: pointer; user-select: none;
  color: var(--dc-text, #e4e6eb);
}
.tab-ctx-menu .ctx-item:hover { background: var(--dc-primary-wash); color: var(--dc-text-strong); }
.tab-ctx-menu .ctx-item .el-icon { font-size: 14px; }
.tab-ctx-menu .divider { height: 1px; background: var(--dc-border); margin: 4px 6px; }
.dc-tabs { flex: 1; min-height: 0; display: flex !important; flex-direction: column; border: none; }
.dc-tabs :deep(.el-tabs__header) { margin: 0; background: var(--dc-bg-input); padding: 0; border: none; border-left: 1px solid var(--dc-border); }
.dc-tabs :deep(.el-tabs__nav-wrap) { margin-bottom: 0; }
.dc-tabs :deep(.el-tabs__nav-prev),
.dc-tabs :deep(.el-tabs__nav-next) {
  top: 0;
  height: 100%;
  line-height: normal !important;
  display: flex;
  align-items: center;
  justify-content: center;
  color: var(--dc-text-mid);
}
/* 两端滚动箭头做成**带圆形背景的小按钮** —— 与语句条的 ‹ › 同一款（用户要求）：
   Element 原生是通栏的光秃箭头，这里给里面的图标套 18px 圆底 + 描边，悬停变主色。 */
.dc-tabs :deep(.el-tabs__nav-prev .el-icon),
.dc-tabs :deep(.el-tabs__nav-next .el-icon) {
  box-sizing: border-box;
  width: 18px;
  height: 18px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  border: 1px solid var(--dc-border);
  border-radius: 50%;
  background: var(--dc-bg-card);
  font-size: 12px;
  transition: color .12s, border-color .12s;
}
.dc-tabs :deep(.el-tabs__nav-prev:hover),
.dc-tabs :deep(.el-tabs__nav-next:hover) { color: var(--dc-text-mid); }
.dc-tabs :deep(.el-tabs__nav-prev:hover .el-icon),
.dc-tabs :deep(.el-tabs__nav-next:hover .el-icon) {
  color: var(--dc-primary);
  border-color: var(--dc-primary);
}
/* 已滚到头的那一侧箭头隐藏（用户要求）：EP 原生就会给到头的箭头打 is-disabled
   （起点→prev、终点→next，随滚动实时切换），直接借这个类隐藏，无需自建监听 */
.dc-tabs :deep(.el-tabs__nav-prev.is-disabled),
.dc-tabs :deep(.el-tabs__nav-next.is-disabled) { display: none; }
.dc-tabs :deep(.el-tabs__nav-wrap::after) { background-color: var(--dc-border); height: 1px; }
.dc-tabs :deep(.el-tabs__item) {
  border: none !important;
  border-radius: 0 !important;
  background: var(--dc-bg-input) !important;
  color: var(--dc-text-dim) !important;
  margin-right: 0 !important;
  height: 34px !important;
  padding: 0 14px !important;
  box-sizing: border-box;
  display: inline-flex !important;
  align-items: center !important;
  justify-content: center;
  line-height: normal;
  /* 字号跟随设置页「界面尺寸 → TAB 栏文字」（--dc-tab-fs 由 utils/appearance.js 注入） */
  font-size: var(--dc-tab-fs, 14px) !important;
  position: relative;
  transition: color .15s, background .15s;
}
.dc-tabs :deep(.el-tabs__item.is-active) {
  background: var(--dc-primary-wash) !important;
  color: var(--dc-primary) !important;
  font-weight: 600;
}

.dc-tabs :deep(.el-tabs__item.is-active:hover) { color: var(--dc-primary) !important; background: var(--dc-primary-wash) !important; }
.dc-tabs :deep(.el-tabs__item .el-icon.is-icon-close) { margin-left: 8px; vertical-align: middle; cursor: default; }
.dc-tabs :deep(.el-tabs__item:not(.is-active):hover) { color: var(--dc-text) !important; background: var(--dc-bg-hover) !important; }
.dc-tabs :deep(.el-tabs__content) { flex: 1 1 auto !important; min-height: 0; overflow: hidden; padding: 0; border: 1px solid var(--dc-border); border-top: none; background: var(--dc-bg-deep); }
.dc-tabs :deep(.el-tab-pane) { height: 100%; display: flex; flex-direction: column; }

/* ---- 页签拖拽排序 ----
   鼠标移到页签上**不要手型光标**：`grab`/`grabbing` 都是"手"，Element 默认给页签的 `pointer`
   同样是"手"，所以这里显式写 `default`。拖拽排序照旧可用 —— 拖动本身不依赖光标形状。 */
.dc-tabs :deep(.el-tabs__item) { cursor: default; }
.dc-tabs :deep(.el-tabs__item:active) { cursor: default; }
.tab-label { display: inline-flex; align-items: center; position: relative; }
/* 类型图标：压一点、淡一点，别跟页签文字抢（在 PROD 红标之后、文字之前） */
.tab-icon { margin-right: 5px; font-size: 13px; opacity: .8; }
/* PROD 连接的页签红 P 标：防误连 */
.tab-prod-dot {
  display: inline-flex; align-items: center; justify-content: center;
  width: 14px; height: 14px; margin-right: 4px;
  border-radius: 4px; background: #e34d4d; color: #fff;
  font-size: 10px; font-weight: 700; line-height: 1;
}
/* 被拎起来的页签：整个页签淡下去（不只是标签文字）、底色抽掉、加一圈虚线 —— 读起来就是
   "它被拎离原位了"。用 :has() 是因为 el-tabs__item 由 Element Plus 渲染，我们没法直接给它加类。 */
.dc-tabs :deep(.el-tabs__item:has(.tab-dragging)) {
  opacity: .42;
  background: transparent !important;
  outline: 1px dashed var(--dc-primary);
  outline-offset: -2px;
}
/* 落点提示：一根"插入指示条"，明确表达**插到左边还是右边** —— 并且**正好落在两个页签中间那条分界线**上。
   为什么不挂在 .tab-label 上按偏移量算：标签外面还夹着右内边距和关闭钮（实测左 14px、右 36px），
   要贴着分界线就得写死 14/36，一旦改主题或改内边距就会偏（之前那几个像素的偏差就是这么来的）。
   改挂到**页签项**上（它本身就是 position: relative，且 ::before/::after 没被 Element 占用），
   于是 left:0 / right:0 天然就是分界线本身，零魔法数字。
   两侧只给匹配的那一侧写 content，另一侧伪元素不存在，所以不会两边同时冒出来。 */
.dc-tabs :deep(.el-tabs__item:has(.tab-drop-target)) { background: var(--dc-primary-wash) !important; }
.dc-tabs :deep(.el-tabs__item:has(.tab-drop-before))::before,
.dc-tabs :deep(.el-tabs__item:has(.tab-drop-after))::after {
  content: ''; position: absolute; top: 50%; transform: translateY(-50%);
  width: 3px; height: 26px; border-radius: 2px; background: var(--dc-primary);
  box-shadow: 0 0 0 1px var(--dc-primary-soft, transparent);
}
/* 位置：**跨在两个页签的分界线上**，而不是贴在某一侧的内边。
   这两条边在布局上是重合的（前一项的右缘 / 后一项的左缘），所以两种情况要落在同一根线上：
   3px 宽的条再向外挪 1px，中心就正好压在分界线（见下方算式）：
     before: [item.left-1, item.left+2] ，after: [item.right-2, item.right+1]
     而 item[1].right ≈ item[2].left + 1，两边中心因此重合在同一处。
   抬高 z-index 是必须的：同一层里 DOM 靠后的页签会盖住靠前的，不提层级的话
   "跨到邻居那一侧"的半截会被邻居的背景吃掉，看起来又变成贴在一侧了。 */
.dc-tabs :deep(.el-tabs__item:has(.tab-drop-before)),
.dc-tabs :deep(.el-tabs__item:has(.tab-drop-after)) { z-index: 3; }
.dc-tabs :deep(.el-tabs__item:has(.tab-drop-before))::before { left: -1px; }
.dc-tabs :deep(.el-tabs__item:has(.tab-drop-after))::after { right: -1px; }


.empty-hint {
  height: 100%;
  /* 内容高于可视区时要能滚：原先垂直居中 + 无法滚动，高出来的部分被上下切掉，
     三个 KPI 卡的标题行就是这么"看不见"的（数字在、标题没了）。 */
  overflow-y: auto;
  display: flex;
  flex-direction: column;
  /* stretch：子块铺满宽度（原来 center 会让它们缩成内容宽，两侧就是大片空白） */
  align-items: stretch;
  justify-content: flex-start;
  gap: 10px;
  text-align: center;
  padding: 10px 14px 12px;
  /* 不再设 1000px：列宽本来就窄，再框一层只会让左右空出来；
     超宽屏由 1680px 兜底，别铺成看不出结构的一条 */
  max-width: 1680px;
  margin: 0 auto;
  width: 100%;
  }
.empty-head { text-align: center; }
.empty-head h3 { font-size: calc(var(--dc-home-fs, 13px) + 5px); font-weight: 650; color: var(--dc-text); margin: 0 0 6px; letter-spacing: .5px; }
.empty-head p { font-size: var(--dc-home-fs, 13px); color: var(--dc-text-dim); margin: 0; }
/* 卡片等分整行：与下面两栏左右对齐（之前是居中，和通栏的两栏对不上，看着就乱） */
.empty-cards {
  display: flex; gap: 14px; flex-wrap: wrap; width: 100%;
}
/* 空态是「第一次打开见到的那一屏」：卡片太小 + 没有阴影时，整块像是浮在空白里。
   放大一点、给一层浅阴影，悬停时图标转主色（点得动这件事要看得出来）。 */
.empty-card {
  /* 等分整行（4 张卡铺满与下方两栏同宽），不再是四个固定宽的小方块 */
  flex: 1 1 0; min-width: 150px; padding: 24px 16px;
  background: var(--dc-bg-card);
  border: 1px solid var(--dc-border);
  border-radius: 12px;
  display: flex; flex-direction: column; align-items: center; gap: 8px;
  color: var(--dc-text-dim);
  cursor: pointer;
  transition: all .2s ease;
  user-select: none;
  box-shadow: 0 1px 2px var(--dc-shadow-sm);
}
.empty-card:hover {
  background: var(--dc-bg-hover);
  border-color: var(--dc-border-hover);
  color: var(--dc-text);
  transform: translateY(-2px);
  box-shadow: 0 6px 18px var(--dc-shadow-sm);
}
.empty-card .el-icon { color: var(--dc-text-dim); }
.empty-card:hover .el-icon { color: var(--dc-primary); }
.empty-card span { font-size: calc(var(--dc-home-fs, 13px) + 1px); font-weight: 600; }
.empty-card small { font-size: calc(var(--dc-home-fs, 13px) - 1px); color: var(--dc-text-dim); opacity: .8; }
/* ---- 首页仪表盘：内容块 / 操作项 / MCP 片段 ----
   .empty-stack 承担行间距并**垂直居中**：内容不满一屏时上下留白均分，
   超出一屏时 margin:auto 归零 + 容器 overflow 可滚，顶部不会被裁。 */
.empty-stack {
  display: flex; flex-direction: column; gap: 10px;
  width: 100%; margin: auto 0; text-align: left;
  /* 首页字号基准（设置 → 界面尺寸 → 首页卡片文字）：其余尺寸都按它加减，
     这样一处调节整页跟着变，不用逐个改 */
  font-size: var(--dc-home-fs, 13px);
}
/* 每个内容块是一张卡：里面的行必须**扁平**（卡里再套卡很难看） */
.empty-block {
  width: 100%; text-align: left; padding: 9px 12px;
  background: var(--dc-bg-card); border: 1px solid var(--dc-border); border-radius: 10px;
}
/* 「常用操作」与左侧「快速开始」保持同一套行距（用户要求两栏看着一致）：
   行高 38px + 行间距 2px，和 .empty-ds / .empty-dss-list 完全对齐。
   38 是**实测值**：左侧声明 36 但被内容顶到 38，所以这里直接按 38 写，别只跟声明值。 */
.empty-acts { display: flex; flex-direction: column; gap: 2px; }
.empty-act {
  display: flex; align-items: center; gap: 9px; width: 100%; text-align: left;
  height: 38px; padding: 0 10px; border: none; border-radius: 8px; cursor: pointer;
  background: transparent; font: inherit; color: var(--dc-text);
  transition: background .15s ease;
}
.empty-act:hover { background: var(--dc-bg-hover); color: var(--dc-primary); }

.mcp-code {
  position: relative; padding: 8px 10px; border-radius: 8px;
  background: var(--dc-bg-soft); border: 1px solid var(--dc-border);
  /* 缩进版 JSON 是固定宽度的：窄屏让它自己横向滚，不撑破版面 */
  overflow-x: auto;
}
.mcp-code code {
  display: block; font-family: 'SF Mono', ui-monospace, Consolas, monospace;
  font-size: calc(var(--dc-home-fs, 13px) - 1px); line-height: 1.4; white-space: pre; color: var(--dc-text);
}
/* 多行文本时按钮放右上角（竖居中的话会压住中间那几行 JSON） */
.mcp-copy { position: absolute; right: 4px; top: 4px; }

/* ---- 数据源速览（空态下半部分）：真实数据 + 点一下即打开 ---- */
.empty-dss { width: 100%; }
.empty-dss-head {
  display: flex; align-items: center; gap: 8px; margin-bottom: 8px;
  font-size: calc(var(--dc-home-fs, 13px) - 1px); color: var(--dc-text-dim); letter-spacing: .06em;
}
/* 标题后面拉一条细线到底，把「分组标题」和卡片区分开 */
.empty-dss-head::after { content: ''; flex: 1; height: 1px; background: var(--dc-border); }
.empty-dss-count {
  order: 3; min-width: 22px; text-align: center; padding: 0 6px; border-radius: 999px;
  background: var(--dc-bg-soft); border: 1px solid var(--dc-border);
}
/* 「清空历史」：排在计数徽标之后（标题与细线由 flex 撑开，这里只定顺序与尺寸）。
   用 text 型按钮 —— 它是卡片标题行上的一个次要动作，不该跟列表抢注意力。 */
.empty-head-btn { order: 4; padding: 0 4px; height: 20px; color: var(--dc-text-dim); }
/* 单列列表：正好显示 4 行（4×36 + 3×2 的间距 = 150px），第 5 个起在块内滚动。
   块本身不随连接数变高 —— 连接再多首页也不会被撑长。 */
.empty-dss-list {
  display: grid; grid-template-columns: 1fr; gap: 2px;
  /* 4 行要 4×38 + 3×2 = 158px：之前写 150px，第 4 行被裁掉一小截（实测行高 38，
     不是声明里的 36 —— 内容把它顶高了）。 */
  max-height: 158px; overflow-y: auto; padding-right: 2px;
}
.empty-ds {
  display: flex; align-items: center; gap: 10px; width: 100%; text-align: left;
  /* 行高按**实测值** 38px 写死（原先声明 36，实际被内容顶到 38，算行数就算不准） */
  height: 38px; padding: 0 10px; border-radius: 8px; cursor: pointer;
  background: transparent; border: none;
  transition: background .15s ease; font: inherit; color: var(--dc-text);
}
/* 斑马纹：行多了靠底色分区比靠间距清楚，也顺便让"列表"这件事一眼可见 */
.empty-ds:nth-child(odd) { background: var(--dc-bg-soft); }
.empty-ds:hover { background: var(--dc-bg-hover); }
.empty-ds:hover .ds-go { color: var(--dc-primary); }
/* 列表形态：名字在左、类型·主机靠右同一行（单列宽度够，一行比两行更好扫读） */
.ds-main { display: flex; flex-direction: row; align-items: baseline; gap: 12px; min-width: 0; flex: 1; }
.ds-sub { margin-left: auto; font-size: calc(var(--dc-home-fs, 13px) - 1.5px); color: var(--dc-text-dim); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.ds-go { color: var(--dc-text-dim); font-size: var(--dc-home-fs, 13px); flex-shrink: 0; }
.ds-name { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: var(--dc-home-fs, 13px); font-weight: 550; flex: 0 1 auto; }
.ds-type { margin-left: auto; font-size: calc(var(--dc-home-fs, 13px) - 1.5px); color: var(--dc-text-dim); flex-shrink: 0; }
.ds-env {
  font-size: calc(var(--dc-home-fs, 13px) - 2px); color: var(--dc-text-dim); flex-shrink: 0;
  background: var(--dc-bg-soft); border: 1px solid var(--dc-border); border-radius: 999px; padding: 0 6px;
}
.empty-ds-more { grid-column: 1 / -1; font-size: calc(var(--dc-home-fs, 13px) - 1px); color: var(--dc-text-dim); opacity: .8; }

/* 下半部分两栏：左边数据源、右边最近查询（都是真实内容，把宽度用起来）
   `minmax(0, 1fr)` 不能写成 `1fr`：grid item 的**自动最小尺寸**由内容决定，
   实测右侧那条长 SQL 会把右列顶到 1218px、左列被压成 195px（两栏直接塌掉）。 */
.empty-grid {
  display: grid; grid-template-columns: minmax(0, 1.08fr) minmax(0, 1fr); gap: 10px;
  /* stretch（默认）：左右两张卡等高，右边不会在底部空出一截 */
  width: 100%; align-items: stretch; text-align: left;
}
@media (max-width: 1100px) { .empty-grid { grid-template-columns: minmax(0, 1fr); } }
/* 第四行常显：与其它行一起压缩竖向空间（行距/内边距/图高），整体塞进一屏 ——
   首页的原则是不出滚动条，也不是大屏专属（矮屏藏掉它下方照样空一大块） */
/* 半栏宽度下，数据源一行一个更清楚（两列会把名字挤断） */
.empty-dss .empty-dss-list { grid-template-columns: 1fr; }
.empty-hist { width: 100%; }
.empty-hist-list { display: flex; flex-direction: column; gap: 4px; }
.empty-hi {
  display: flex; align-items: center; gap: 8px; width: 100%; text-align: left;
  padding: 3px 8px; border-radius: 8px; cursor: pointer;
  background: transparent; border: none;
  transition: background .15s ease; font: inherit; color: var(--dc-text);
}
.empty-hi:hover { background: var(--dc-bg-hover); }
.hi-dot { width: 7px; height: 7px; border-radius: 50%; flex-shrink: 0; background: #cbd5e1; }
.hi-dot.ok { background: #10b981; }
.hi-dot.bad { background: #f43f5e; }
/* 不要 flex:1：那会把「连接·时间」顶到最右边，SQL 与它之间拖出半行空白。
   让 SQL 按内容占位（上限 74%），元信息紧跟其后。 */
.hi-sql {
  flex: 0 1 auto; max-width: 74%; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap;
  font-family: 'SF Mono', ui-monospace, Consolas, monospace; font-size: calc(var(--dc-home-fs, 13px) - 1.5px); color: var(--dc-text);
}

.hi-meta { flex-shrink: 0; font-size: calc(var(--dc-home-fs, 13px) - 2px); color: var(--dc-text-dim); }
.empty-hs-none { font-size: calc(var(--dc-home-fs, 13px) - 1px); color: var(--dc-text-dim); opacity: .85; padding: 10px 2px; }
.tree-node { display: flex; align-items: center; gap: 6px; flex: 1; min-width: 0; padding: 2px 0; }
/* 近 7 天趋势：7 根柱等分一行，成功/失败两段堆叠（失败在下段，红一眼可见）。
   趋势卡与右侧「数据工具」等高（grid stretch），图区 flex:1 吃掉剩余高度、
   内容贴底 —— 柱子和日期沉到卡片下缘，不再悬在半空留一截尾巴 */
.trend-block { display: flex; flex-direction: column; }
/* 「前往 MCP 服务设置」直达链接：主题色小按钮，hover 提亮 */
.mcp-go {
  border: none; background: transparent; cursor: pointer; padding: 2px 6px; border-radius: 6px;
  font: inherit; font-size: 12px; color: var(--dc-primary); white-space: nowrap;
  transition: background .15s ease;
}
.mcp-go:hover { background: var(--dc-bg-soft); }
/* 图例放标题行右端：拉线（::after）order 1、图例 order 2 —— 线在标题与图例之间 */
.trend-block .empty-dss-head::after { order: 1; }
.trend-legend {
  order: 2; display: inline-flex; align-items: center; gap: 4px;
  font-size: 11px; color: var(--dc-text-dim); letter-spacing: 0;
}
.trend-legend .lg { width: 9px; height: 9px; border-radius: 2px; display: inline-block; }
.trend-legend .lg.ok { background: var(--dc-primary); opacity: .75; }
.trend-legend .lg.bad { background: var(--el-color-danger, #e25c5c); }
.trend-block .empty-trend { flex: 1; justify-content: flex-end; padding-bottom: 2px; }
.empty-trend {
  display: flex; align-items: flex-end; justify-content: space-between;
  gap: 8px; padding: 6px 2px 0;
}
.trend-col { flex: 1 1 0; display: flex; flex-direction: column; align-items: center; gap: 3px; min-width: 0; }
.trend-bars {
  display: flex; flex-direction: column; justify-content: flex-end;
  align-items: stretch; width: 26px; height: 72px;
  border-radius: 5px; overflow: hidden; background: var(--dc-bg, transparent);
}
.trend-bar { width: 100%; }
.trend-bar.ok { background: var(--dc-primary); opacity: .75; border-radius: 0; }
.trend-bar.bad { background: var(--el-color-danger, #e25c5c); }
.trend-n { font-size: calc(var(--dc-home-fs, 13px) - 1px); font-weight: 600; color: var(--dc-text-mid); line-height: 1; min-height: 12px; }
.trend-label { font-size: calc(var(--dc-home-fs, 13px) - 2px); color: var(--dc-text-dim); line-height: 1; }

/* 树内重命名：输入框就地替换分组名，宽度跟着名字走、不撑满整行 */
.tree-rename-input { width: 132px; flex-shrink: 0; }
.tree-rename-input :deep(.el-input__wrapper) { padding: 0 6px; }
/* 多选浮条：出现在工具条与树之间；选中的节点整行加一层主色浅底 */
.multi-bar { display: flex; align-items: center; gap: 6px; margin: 6px 8px 0; padding: 4px 6px; border-radius: 6px; background: var(--dc-primary-wash); }
.multi-count { flex: 1; font-size: calc(var(--dc-home-fs, 13px) - 1px); color: var(--dc-primary); white-space: nowrap; }
.multi-act { font-size: calc(var(--dc-home-fs, 13px) - 1px); padding: 2px 8px; border: 1px solid var(--dc-border); border-radius: 4px; background: var(--dc-bg-card); color: var(--dc-text); cursor: pointer; }
.multi-act:hover:not(:disabled) { border-color: var(--dc-primary); color: var(--dc-primary); }
.multi-act.danger:hover:not(:disabled) { border-color: #ef4444; color: #ef4444; }
.multi-act:disabled { opacity: .55; cursor: default; }
.tree-node.multi-sel { background: var(--dc-primary-wash); border-radius: 4px; }
/* 索引元数据弹窗：内容区吃掉正文剩余高度（原来封顶 56vh，全屏后下面空一大块）。
   正文变 flex 纵列 —— 弹窗是 teleport 的，内部元素没有 data-v，必须 :global。 */
:global(.el-dialog.ctx-index-dialog > .el-dialog__body) {
  display: flex; flex-direction: column; overflow: hidden;
}
.ctx-index-wrap { flex: 1 1 auto; min-height: 0; overflow: auto; }
.ctx-index-empty { padding: 24px 4px; font-size: 13px; color: var(--dc-text-dim); text-align: center; }
.tree-icon { font-size: var(--dc-tree-icon, 15px); }
.node-label { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; flex: 1; min-width: 0; font-size: var(--dc-tree-fs, 14px); line-height: 1.4; font-weight: 400; color: var(--dc-text); }
/* 文字轻重分层：连接名比对象名重一档，当前库名再加粗。
   这样"连接 → 库 → 对象"三层在长列表里能一眼分开，不必靠颜色去猜。 */
.conn-label { font-weight: 500; color: var(--dc-text-strong); }
.db-label-current { font-weight: 600; color: var(--dc-text-strong); }
/* 说明性占位行（不是真对象）：小一号、灰一点，一眼看得出"这是一句说明" */
.hint-label { color: var(--dc-text-dim); font-size: 12.5px; font-weight: 400; }
.row-tag {
  font-size: 11px !important; line-height: 16px !important; border: none !important;
  border-radius: 999px !important; padding: 0 7px !important; height: 16px !important;
  display: inline-flex !important; align-items: center !important; margin-left: auto !important;
  background: var(--dc-bg-soft) !important;
  color: var(--dc-text-dim) !important;
}
.dc-tree :deep(.el-tree-node__content) { height: 30px; border-radius: 6px; }
.dc-tree :deep(.el-tree-node__content:hover) { background: var(--dc-bg-hover); }
.dc-tree :deep(.el-tree-node.is-current > .el-tree-node__content) {
  background: linear-gradient(90deg, var(--dc-primary-wash), transparent);
  box-shadow: inset 2px 0 0 var(--dc-primary);
}
.dc-tree { background: transparent; --el-tree-text-color: var(--dc-text); --el-tree-node-hover-bg-color: var(--dc-bg-hover); font-size: var(--dc-tree-fs, 14px); }
/* 字号加大后，行高放宽一点更舒展 */
/* 行高跟着树字号走（14px 时正好 30px，与原来一致），否则字调大了会被挤 */
.dc-tree :deep(.el-tree-node__content) { height: calc(var(--dc-tree-fs, 14px) + 16px); }
/* 树展开/折叠：直接瞬间开合，不要 element 默认 300ms 的 max-height 过渡（旧写法覆盖的 .collapse-transition 类名对 el-tree 无效） */
.dc-tree :deep(.el-collapse-transition-enter-active),
.dc-tree :deep(.el-collapse-transition-leave-active) { transition: none !important; }
/* 自绘展开箭头：固定 15px 位，展开时旋 90°，加载中转圈。
   el-tree 自带的那个箭头必须藏掉 —— 它 pointer-events:none（用户点不动），
   留着就会出现"两个箭头"，而且用户点的恰好是点不动的那一个。 */
.dc-tree :deep(.el-tree-node__expand-icon),
.dc-tree :deep(.el-tree-node__loading-icon) { display: none !important; }
.tree-arrow {
  font-size: 15px; flex-shrink: 0; cursor: pointer; border-radius: 3px;
  color: var(--dc-text-dim); transition: transform .12s ease, color .12s ease;
}
.tree-arrow:hover { color: var(--dc-text-strong); background: var(--dc-bg-soft); }
.tree-arrow-expanded { transform: rotate(90deg); }
.tree-arrow-spin { animation: dc-tree-spin 1s linear infinite; }
.tree-arrow-spacer { width: 15px; flex-shrink: 0; }
@keyframes dc-tree-spin { to { transform: rotate(360deg); } }
/* 图标变暗 = "还没打开"：
   只有库会用，且颜色恒为琥珀 —— 让明暗专门说状态，不再和类型颜色混在一起。 */
.tree-icon-dim { filter: grayscale(100%); opacity: .42; }
/* 行尾状态点：连接=已连接、库=已打开 */
.tree-dot {
  width: 6px; height: 6px; border-radius: 50%; background: #3ddc97;
  flex-shrink: 0; margin-left: 6px;
}

/* 右侧栏形态的 AI 面板：固定宽度不参与收缩。
   用 :not(.is-studio) 排除「中央工作区」形态——那种形态要占满 Tab，不能收缩，
   也不需要左侧分隔线（它自身已带左侧能力导航栏）。 */
.ai-panel:not(.is-studio) { flex-shrink: 0; border-left: 1px solid var(--dc-border); background: var(--dc-bg-sidebar); }

/* 表右键菜单 */
.ctx-menu {
  position: fixed; z-index: 9999; min-width: 180px; padding: 4px 0;
  background: var(--dc-bg-sidebar); border: 1px solid var(--dc-border); border-radius: 6px;
  box-shadow: var(--dc-shadow);
  list-style: none; margin: 0;
}
.ctx-menu li {
  position: relative; display: flex; align-items: center; gap: 8px;
  padding: 7px 12px; font-size: 14px; color: var(--dc-text); cursor: pointer; user-select: none;
}
.ctx-menu li:hover { background: var(--dc-primary-wash); color: var(--dc-text-strong); }
.ctx-menu li .el-icon { font-size: 14px; color: var(--dc-text-dim); flex-shrink: 0; }
.ctx-menu li:hover .el-icon { color: var(--dc-text-strong); }
/* 「刷新」条目走顶栏那枚双箭头 SVG（NavIcon）：颜色/悬停态与 el-icon 对齐 */
.ctx-menu li .nav-ic { color: var(--dc-text-dim); }
.ctx-menu li:hover .nav-ic { color: var(--dc-text-strong); }
.ctx-menu li.danger .nav-ic,
.ctx-menu li.danger:hover .nav-ic { color: var(--dc-danger); }
.ctx-menu li .arrow { margin-left: auto; }
.ctx-menu li.divider { height: 1px; padding: 0; margin: 4px 6px; background: var(--dc-border); cursor: default; }
.ctx-menu li.divider:hover { background: var(--dc-border); }
.ctx-menu li.has-sub { padding-right: 8px; }
.ctx-menu li.danger { color: var(--dc-danger); }
.ctx-menu li.danger:hover { background: var(--dc-danger-wash); color: var(--dc-danger); }
.ctx-menu li.danger .el-icon { color: var(--dc-danger); }
.ctx-menu li.danger:hover .el-icon { color: var(--dc-danger); }
/* AI 入口：沿用原有的紫色强调，和普通项、危险项区分开（不抢危险色的注意力） */
.ctx-menu li.ai-item,
.ctx-menu li.ai-item .el-icon,
.ctx-menu li.ai-item:hover,
.ctx-menu li.ai-item:hover .el-icon { color: #a78bfa; }
.ctx-menu li .el-icon.ai-ic { color: #a78bfa; }
.ctx-submenu {
  position: absolute; left: 100%; top: 0; min-width: 150px; padding: 4px 0;
  background: var(--dc-bg-pop); border: 1px solid var(--dc-border); border-radius: 6px;
  box-shadow: var(--dc-shadow-sm); list-style: none; margin: 0;
}
.ctx-submenu li { padding: 7px 12px; }
/* DDL 代码块的外观与「高度自适应」统一在全局（styles/index.css 的 .dc-code-block /
   .el-dialog.dc-code-dlg）：1px 边框 + 8px 圆角 + --dc-code-bg 底，代码块吃掉正文剩余高度。
   —— 全屏、拖手柄改大小、改变窗口高度三种情况都跟着变；以前只有全屏态有这套规则，
   非全屏时封顶 480px，把弹窗拖高后下面空一大片（真机反馈「没自适应」）。
   另：原来这里是 3px 主色左边条 + 圆角 6px，与「生成 SQL」的 10px 圆角对不齐，
   并排看像两套东西，现在两边共用同一个 class。 */
:global(.el-dialog.ddl-dialog .el-dialog__body) { padding-top: 4px; }
/* 旧的「只有全屏态（.dc-max）才 flex 撑满」那组规则已删除：现在由全局
   .el-dialog.dc-code-dlg + .dc-code-block 统一负责（非全屏、拖手柄改大小、
   改变窗口高度都自适应），继续留着会与全局规则打架。 */
/* ===== AI 解释视图弹窗 ===== */
/* ===== 检查更新弹窗 ===== */
/* el-dialog 是 teleport 渲染的，内部元素不带 scoped 的 data-v —— 原来这里用 :deep() 其实
   一条都没命中（正文高度全靠 1050 行那组内联样式）。这里改成 :global 让它真的生效，
   同时去掉 max-height:50vh：正文已经由内联的 flex:1 + overflowY:auto 负责，再封 50vh
   就等于「全屏后只用到上半屏」。 */
:global(.el-dialog.upd-dialog .el-dialog__body) { padding: 4px 20px 8px; }
:global(.el-dialog.upd-dialog .el-dialog__header) { padding: 16px 20px 12px; }
:global(.el-dialog.upd-dialog .el-dialog__footer) { padding: 10px 20px 14px; }
.upd-lead { margin: 0 0 10px; font-size: 13px; color: var(--dc-text-mid, #555); }
.upd-notes { font-size: 12.5px; line-height: 1.7; color: var(--dc-text, #333); }
.upd-notes :deep(h1), .upd-notes :deep(h2), .upd-notes :deep(h3),
.upd-notes :deep(h4), .upd-notes :deep(h5) { margin: 12px 0 6px; font-size: 13.5px; font-weight: 700; }
.upd-notes :deep(h1:first-child), .upd-notes :deep(h2:first-child), .upd-notes :deep(p:first-child) { margin-top: 0; }
.upd-notes :deep(p) { margin: 0 0 8px; }
.upd-notes :deep(ul), .upd-notes :deep(ol) { margin: 0 0 10px; padding-left: 20px; }
.upd-notes :deep(li) { margin-bottom: 4px; }
.upd-notes :deep(code) {
  background: var(--dc-bg-soft, #f4f5f7); border-radius: 4px; padding: 1px 5px;
  font-family: var(--dc-mono, Consolas, monospace); font-size: 12px;
}
.upd-notes :deep(pre) {
  background: var(--dc-bg-soft, #f4f5f7); border-radius: 6px; padding: 10px 12px;
  overflow-x: auto; margin: 8px 0 12px;
}
.upd-notes :deep(pre code) { background: none; padding: 0; font-size: 11.5px; line-height: 1.6; }
.upd-notes :deep(table) { width: 100%; border-collapse: collapse; margin: 8px 0 12px; font-size: 12.5px; }
.upd-notes :deep(th), .upd-notes :deep(td) {
  border: 1px solid var(--dc-border, #e3e6eb); padding: 6px 10px; text-align: left;
}
.upd-notes :deep(th) { background: var(--dc-bg-soft, #f4f5f7); font-weight: 600; }
.upd-notes :deep(blockquote) {
  margin: 8px 0; padding: 6px 12px; border-left: 3px solid var(--dc-border, #dcdfe6);
  background: var(--dc-bg-soft, #fafbfc); color: var(--dc-text-dim, #888); border-radius: 0 6px 6px 0;
}
.upd-notes :deep(hr) { border: none; border-top: 1px solid var(--dc-border, #e3e6eb); margin: 12px 0; }
.upd-notes :deep(a) { color: var(--dc-link, #409eff); }
.upd-dir { display: flex; align-items: center; gap: 8px; margin: 0 0 12px; padding: 8px 10px; border: 1px solid var(--dc-border, #e3e6eb); border-radius: 8px; background: var(--dc-bg-soft, #fafbfc); }
.upd-dir-hint { margin: 8px 0 0; font-size: 12px; color: var(--dc-text-dim, #999); line-height: 1.6; }
.upd-dir-icon { color: var(--dc-text-dim, #999); font-size: 15px; }
.upd-footer { display: flex; align-items: center; justify-content: flex-end; gap: 8px; }
.upd-dl-body { padding: 10px 8px 6px; }
/* 进度条做细一点（原来是 16px，看着笨重）。条内的百分比要跟着调小、行高压到条高，
   否则细条里塞 12px 的字会顶出来 */
.upd-dl :deep(.el-progress-bar__innerText) { font-size: 10px; line-height: 10px; }
/* 进度条与文字之间留白大一点，别挤在一起；百分比在条内，视线不用来回跳 */
.upd-dl-stats { margin-top: 18px; font-size: 13px; color: var(--dc-text-mid, #666); text-align: center; }
.upd-dl-ok { color: var(--el-color-success, #67c23a); }
.upd-dl-err { color: var(--el-color-danger, #f56c6c); word-break: break-all; line-height: 1.7; }
.upd-dl-sub { margin-top: 10px; font-size: 12px; color: var(--dc-text-dim, #888); text-align: center; line-height: 1.7; word-break: break-all; }
.upd-more {
  display: inline-block; margin-top: 6px; font-size: 12.5px;
  color: var(--dc-link, #409eff); text-decoration: none;
}
.upd-more:hover { text-decoration: underline; }
/* AI 解释弹窗：正文撑满、内容区自己滚（原来 :deep 命中不了 teleport 的 .el-dialog，
   两条规则其实一直是死的；.ai-explain-body 又封顶 520px，全屏后下半屏全空） */
:global(.el-dialog.ai-explain-dialog) {
  display: flex;
  flex-direction: column;
}
:global(.el-dialog.ai-explain-dialog > .el-dialog__body) {
  padding: 0;
  overflow: hidden;
  flex: 1 1 auto;
  min-height: 0;
  display: flex;
  flex-direction: column;
}
.ai-explain-body {
  padding: 20px 24px;
  font-size: 14px;
  line-height: 1.8;
  color: var(--dc-text);
  flex: 1 1 auto;
  min-height: 0;
  overflow-y: auto;
}
.ai-explain-body :deep(h1),
.ai-explain-body :deep(h2),
.ai-explain-body :deep(h3) {
  color: var(--dc-text-strong);
  margin: 16px 0 8px;
  font-weight: 600;
}
.ai-explain-body :deep(p) {
  margin: 8px 0;
}
.ai-explain-body :deep(ul),
.ai-explain-body :deep(ol) {
  margin: 8px 0;
  padding-left: 20px;
}
.ai-explain-body :deep(li) {
  margin: 4px 0;
}
.ai-explain-body :deep(code) {
  background: var(--dc-primary-wash);
  color: var(--dc-link);
  padding: 2px 6px;
  border-radius: 4px;
  font-family: "SF Mono", Consolas, monospace;
  font-size: 13px;
}
.ai-explain-body :deep(pre) {
  background: var(--dc-bg-code);
  border: 1px solid var(--dc-border);
  border-radius: 8px;
  padding: 12px 16px;
  overflow: auto;
  margin: 10px 0;
}
.ai-explain-body :deep(pre code) {
  background: transparent;
  padding: 0;
  color: var(--dc-code-text);
}
/* 引用块同样不画左侧竖条（与 AI 面板口径一致：整块淡底 + 圆角） */
.ai-explain-body :deep(blockquote) {
  border: none;
  margin: 10px 0;
  padding: 9px 14px;
  background: var(--dc-primary-wash);
  border-radius: 8px;
}
</style>

<style>
/* 「更多」下拉里当前停留的那一项：图标与文字点亮。
   dropdown 是 teleport 到 body 的（不带本组件作用域属性），只能写在全局块里。 */
.el-dropdown-menu__item.is-current { color: var(--dc-primary); }
.el-dropdown-menu__item.is-current .el-icon,
.el-dropdown-menu__item.is-current .nav-ic { color: var(--dc-primary); }

/* 「更多」下拉四项的图标对齐：任务中心用自绘 nav-ic（display:block 的 mask <i>），
   其余三项是 Element 线性 SVG（el-icon 的 font-size 体系）。两者盒模型不同 ——
   nav-ic 默认吃 --dc-nav-icon(16px)，比旁边的 14px 线性图标大一号、基线也不齐。
   这里把下拉里的 nav-ic 按 1em 走、与 el-icon 同盒模型，四项尺寸与垂直位置就一致了。 */
.el-dropdown-menu__item .more-item-icon { display: inline-flex; align-items: center; justify-content: center; }
.el-dropdown-menu__item .more-item-icon .nav-ic {
  display: block; width: 1em; height: 1em; font-size: inherit;
  /* nav-ic 嵌在 el-icon 里会继承到 Element 的 margin-right:5px，
     flex 居中时整块右移 2.5px —— 第一项比其余三项明显偏左（实测 x=258.5 vs 261）。
     这里把 margin 清零，四个图标盒的 x 才完全一致。 */
  margin: 0 !important;
  vertical-align: middle;
}

/* 在线更新流程里的消息框，两个共用（customClass: upd-box）：
   更新前的确认框，以及更新成功后的提示框。
   **必须放在全局块**：消息框是 Element 用 JS 创建再 teleport 到 body 的 —— 它不带本组件的
   作用域属性，我们传进去那段 h() 也不是在渲染上下文里建的，放 scoped 里一条都命不中。
   框体 / 标题 / 正文的观感由 index.css 那套全局消息框样式统一负责，这里**不再重复定义**，
   只补两处：① 标题不加粗、正文紧凑一些；② 按钮改成与「前往下载页 / 在线更新」同规格 ——
   MessageBox 默认按钮是 32px/14px 的大号，同一条流程里前后几屏按钮一大一小（用户反馈）。 */
.upd-box .el-message-box__title { font-weight: 400; }
.upd-box .el-message-box__content { padding: 0; }
.upd-confirm-body { font-size: 13.5px; line-height: 1.85; color: var(--dc-text-mid, #666); }
.upd-confirm-body p { margin: 0; }
.upd-box .el-message-box__btns { padding-top: 16px; }
/* 与 Element size="small" 的原值逐项对齐：高 24、字 12、内边距 5×11、圆角 5；
   宽度随文字走（不再写死 min-width），和后面那排一致 */
.upd-box .el-message-box__btns .el-button {
  height: 24px; padding: 5px 11px; font-size: 12px; border-radius: 5px;
}
.upd-box .el-message-box__btns .el-button + .el-button { margin-left: 10px; }

/* 顶栏「数据」下拉菜单（teleport 到 body，需全局样式） */
.dc-top-menu { min-width: 160px; }
.dc-top-menu .el-dropdown-menu__item { min-height: 36px; }
.dc-conn-error-box {
  width: 720px !important;
  max-width: 92vw !important;
  border-radius: 12px !important;
  box-shadow: var(--dc-shadow) !important;
  background: var(--dc-bg-pop) !important;
  border: 1px solid var(--dc-border-strong) !important;
}
.dc-conn-error-box .el-message-box__header {
  padding: 20px 24px 12px !important;
  border-bottom: 1px solid var(--dc-border) !important;
}
.dc-conn-error-box .el-message-box__title {
  font-size: 16px !important;
  font-weight: 600 !important;
  color: var(--dc-danger) !important;
  letter-spacing: .3px;
}
.dc-conn-error-box .el-message-box__headerbtn {
  top: 16px !important;
  right: 18px !important;
}
.dc-conn-error-box .el-message-box__headerbtn .el-message-box__close {
  color: var(--dc-text-dim) !important;
  font-size: 18px !important;
  transition: color .2s;
}
.dc-conn-error-box .el-message-box__headerbtn .el-message-box__close:hover {
  color: var(--dc-text-strong) !important;
}
.dc-conn-error-box .el-message-box__status {
  display: none !important;
}
.dc-conn-error-box .el-message-box__content {
  padding: 18px 24px 22px !important;
}
.dc-conn-error-box .el-message-box__message {
  max-height: 60vh;
  overflow-y: auto;
  white-space: pre-wrap;
  word-break: break-word;
  color: var(--dc-text-mid) !important;
  font-size: 14px !important;
  line-height: 1.7 !important;
}
.dc-conn-error-box .el-message-box__btns {
  padding: 0 24px 20px !important;
}

/* ==================== 后台任务中心（顶栏时钟图标） ==================== */
.bg-task-btn .el-badge__content { z-index: 1; }
.bg-task-btn { position: relative; }
.bg-count { position: absolute; top: -3px; right: -4px; min-width: 14px; height: 14px; line-height: 14px; border-radius: 7px; background: var(--dc-primary); color: #fff; font-size: 10px; text-align: center; padding: 0 3px; box-sizing: border-box; }
.bg-toolbar { display: flex; justify-content: flex-start; margin-bottom: 10px; }
/* 任务中心弹窗：正文 flex 纵列 —— 工具条/分页固定，表格与运行中列表吃掉剩余高度
   （原来表格无高度、运行列表封顶 300px，全屏后下半屏全空） */
/* 本段 <style> 没有 scoped，所以这里**不能写 :global()**（那是 scoped 专用伪类，
   原样输出到 CSS 后浏览器按非法选择器整条丢弃，这几条一直是死的）。
   .el-overlay-dialog 是为了在特异性上压过全局 `.el-dialog.dc-resizable > .el-dialog__body`。 */
.el-overlay-dialog .el-dialog.bg-center-dialog > .el-dialog__body {
  display: flex; flex-direction: column; overflow: hidden;
}
.el-dialog.bg-center-dialog > .el-dialog__body > .bg-toolbar,
.el-dialog.bg-center-dialog > .el-dialog__body > .bg-pager { flex: none; }
.el-dialog.bg-center-dialog .el-dialog__body > .data-table { flex: 1 1 auto; min-height: 0; }
.bg-task-list { flex: 1 1 auto; min-height: 0; overflow-y: auto; }
.bg-task-head { font-size: 13px; font-weight: 600; color: var(--dc-text); padding-bottom: 8px; border-bottom: 1px solid var(--dc-border-soft); margin-bottom: 6px; }
.bg-task-empty { font-size: 12px; color: var(--dc-text-dim); padding: 14px 0; text-align: center; }
/* 执行记录表格：状态点在单元格里内联；行可点（查看） */
.bg-dot-inline { display: inline-block; margin-right: 6px; vertical-align: middle; }
.bg-row-click { cursor: pointer; }
.bg-pager { margin-top: 10px; justify-content: flex-end; }
/* 时钟图标的悬浮下拉：正在执行的任务（纯 CSS hover，挂在图标正下方，不弹窗不飘位） */
.bg-hover { position: relative; display: inline-flex; }
.bg-running-panel {
  display: none;
  position: absolute; top: calc(100% + 8px);
  /* 以图标为轴左右居中：原来 right:0（面板右缘对齐按钮右缘）整块向左铺，
     看着像挂在「剩余 5 个图标」下面而不是这一枚下面。
     右移后右缘距窗口边约 33px（= 右侧那 5 枚图标宽 + 内边距 − 半边面板），
     不会伸出窗口；保持贴着图标下方这一点很关键 —— 鼠标从图标移进面板的路不能断，
     换 fixed 贴右边的话中途会经过别的按钮，hover 一丢面板就没了，任务项点不中。 */
  left: 50%; transform: translateX(-50%);
  width: 380px; z-index: 3000;
  background: var(--dc-bg, #fff);
  border: 1px solid var(--dc-border); border-radius: 10px;
  box-shadow: 0 8px 28px rgba(0, 0, 0, 0.14);
  padding: 12px 14px;
  cursor: default;
}
/* 桥接图标与面板之间的 8px 空隙：鼠标移过去穿过空隙时 hover 不断，
   面板才点得到（否则一移走就消失，任务项根本点不中） */
.bg-running-panel::before {
  content: ''; position: absolute; top: -9px; left: 0; right: 0; height: 9px;
}
.bg-hover:hover .bg-running-panel { display: block; }
.bg-running-head { font-size: 13px; font-weight: 600; color: var(--dc-text); margin-bottom: 8px; }
.bg-task-item { display: flex; align-items: center; gap: 8px; padding: 8px 6px; border-radius: 6px; cursor: pointer; font-size: 13px; }
.bg-task-item:hover { background: var(--dc-bg-hover); }
.bg-dot { width: 8px; height: 8px; border-radius: 50%; flex-shrink: 0; background: var(--dc-primary); }
.bg-dot.success { background: var(--dc-success); }
.bg-dot.error { background: var(--dc-danger); }
.bg-dot.canceled { background: var(--dc-warning); }
/* 停止中：琥珀色呼吸 —— 请求已发出、后端还在收尾 */
.bg-dot.stopping { background: var(--dc-warning); animation: bg-stop-pulse 1.1s ease-in-out infinite; }
@keyframes bg-stop-pulse { 0%, 100% { opacity: 1; } 50% { opacity: .28; } }
/* nowrap 不能省：徽章是行内元素，中文/空格都能断行，表格列一窄就竖排成四行 */
.bg-kind { display: inline-block; max-width: 100%; overflow: hidden; text-overflow: ellipsis; vertical-align: middle; font-size: 11px; line-height: 16px; padding: 1px 6px; border-radius: 4px; flex-shrink: 0; white-space: nowrap; background: rgba(59, 130, 246, 0.14); color: #3b82f6; border: 1px solid rgba(59, 130, 246, 0.4); }
.bg-kind.is-cmp { color: #f59e0b; border-color: rgba(245, 158, 11, 0.45); }
/* 备份 / 还原：绿色，与「对比」的橙色、「数据传输」的蓝色区分开 */
.bg-kind.is-bkp { color: #10b981; border-color: rgba(16, 185, 129, 0.45); }
.bg-title { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; color: var(--dc-text); }
.bg-state { font-size: 12px; color: var(--dc-text-dim); flex-shrink: 0; }

/* ===== 关窗确认弹窗里的任务清单（MessageBox 挂在 body 上，必须是全局样式）===== */
/* 50 条任务名糊成一段话读不了（用户反馈）：一行一条、超高滚动 */
.bg-close-head { margin: 0 0 10px; font-size: 13px; line-height: 1.7; color: var(--dc-text); }
.bg-close-list {
  max-height: 260px; overflow: auto; border: 1px solid var(--dc-border);
  border-radius: 8px; padding: 4px 0; background: var(--dc-bg-soft);
}
.bg-close-row { display: flex; align-items: center; gap: 8px; padding: 5px 12px; min-width: 0; }
.bg-close-row + .bg-close-row { border-top: 1px solid var(--dc-border-soft); }
.bg-close-dot { width: 8px; height: 8px; border-radius: 50%; background: var(--dc-primary); flex-shrink: 0; }
.bg-close-kind {
  font-size: 11px; padding: 1px 6px; border-radius: 4px; flex-shrink: 0;
  background: rgba(59, 130, 246, 0.14); color: #3b82f6; border: 1px solid rgba(59, 130, 246, 0.4);
}
.bg-close-title { flex: 1; min-width: 0; font-size: 12px; color: var(--dc-text-2); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
</style>
