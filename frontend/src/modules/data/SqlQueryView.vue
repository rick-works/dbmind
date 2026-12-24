<template>
  <div class="sql-query-view" :class="{ 'with-result': resultVisible }" ref="rootRef"
       :style="resultVisible ? { '--editor-ratio': String(editorRatio) } : null">
    <div class="editor-area">
      <div class="editor-head" ref="editorHeadEl">
        <!-- 连接选择器 -->
        <div class="selector-group">
          <!-- 连接选择：**分组 → 连接 两级**，组头可点开/收起（组件见 common/ConnectionSelect.vue，
               全项目「选择连接」的地方共用同一份实现，分组口径与字号样式天然一致） -->
          <ConnectionSelect ref="connSelRef" v-model="selectedConnId" class="conn-select"
                            :connections="allConnections" :width-min="160" :width-max="280"
                            @change="onConnChange">
            <template #prefix>
              <DbLogo v-if="selectedConn" :type="selectedConn.type" :size="16" class="sel-logo" />
              <el-icon v-else class="sel-icon"><Connection /></el-icon>
            </template>
          </ConnectionSelect>

          <!-- Catalog 选择器（仅 catalog 方言，如 Doris）：与库拆成两个下拉，和左侧树同一结构 -->
          <el-select v-if="dbCatalogs.length" ref="catalogSelRef" v-model="selectedCatalog" size="small"
                     class="db-catalog-select" @change="onCatalogChange">
            <template #prefix>
              <ScopeIcon kind="catalog" />
            </template>
            <el-option v-for="c in dbCatalogs" :key="c" :label="c" :value="c" />
          </el-select>

          <!-- 数据库选择器（catalog 方言下显示的是当前 catalog 内的裸库名） -->
          <el-select v-if="!hideDbSelect" ref="dbSelRef" v-model="selectedDbShort" size="small" class="db-select"
                     :loading="loadingDbs" @change="onDbShortChange">
            <template #prefix>
              <ScopeIcon kind="db" :conn-type="connType" />
            </template>
            <!-- 显示名走 dbLabelOf：NoSQL 的占位库 `(default)` 显示成「默认」，值仍是原值 -->
            <el-option v-for="db in dbOptions" :key="db" :label="dbLabelOf(db)" :value="db" />
          </el-select>

          <!-- Schema 选择器（仅 SQL Server / PostgreSQL） -->
          <el-select v-if="showSchemaSelect" ref="schemaSelRef" v-model="selectedSchema" size="small"
                     class="schema-select" :loading="loadingSchemas" :placeholder="$t('sqlq.schemaDefault')"
                     @change="onSchemaChange">
            <template #prefix>
              <ScopeIcon kind="schema" />
            </template>
            <el-option v-for="s in schemas" :key="s" :label="s" :value="s" />
          </el-select>
        </div>

        <span class="flex-spacer"></span>
        <div class="head-actions">
          <el-button v-if="running" size="small" type="danger" class="act-run" data-g="9" v-fast-tip="() => $t('sqlq.stop')" @click="stopSql">
            <el-icon class="run-ic"><VideoPause /></el-icon><span class="bt-tx">{{ $t('sqlq.stop') }}</span> </el-button>
          <!-- 无选区时执行的是**光标所在的那一段**（编辑器里框线标出的就是它），
               文案与快捷键表里的「执行当前 SQL」对齐；跑整段脚本走「执行全部」。
               悬浮提示走 v-fast-tip（120ms、只在收成图标时出现），不用慢半拍的原生 title。 -->
          <el-button v-else size="small" type="primary" class="act-run" data-g="9" v-fast-tip="() => hasEditorSelection ? $t('sqlq.runSelTitle', { n: selChars }) : $t('sqlq.runCurTitle')" @click="() => runSql()">
            <el-icon class="run-ic"><CaretRight /></el-icon><span class="bt-tx">{{ hasEditorSelection ? $t('sqlq.runSel') : $t('sqlq.run') }}</span>
          </el-button>
          <el-button size="small" class="act-runall" data-g="8" v-fast-tip="() => $t('sqlq.runAllTitle')" @click="runSqlAll">
            <el-icon class="run-ic"><DArrowRight /></el-icon><span class="bt-tx">{{ $t('sqlq.runAll') }}</span>
          </el-button>
          <el-button v-if="!isNoSql" size="small" class="act-secondary" data-g="6" :icon="Brush" v-fast-tip="() => hasEditorSelection ? $t('sqlq.fmtSelTitle') : $t('sqlq.fmtAllTitle')" @click="formatSql"><span class="bt-tx">{{ hasEditorSelection ? $t('sqlq.fmtSel') : $t('sce.format') }}</span></el-button>
          <!-- 事务模式：begin 关掉编辑器会话的 autocommit，之后的写语句都挂在事务里；
               提交/回滚收尾。只有 agent(JDBC 宿主)链路的类型支持（SQLite 走内核原生驱动，
               没有会话级事务能力 —— 按钮直接不显示，免得点了报「不支持」） -->
          <template v-if="supportsTx">
            <el-button size="small" class="act-secondary" data-g="7" :type="txMode ? 'warning' : 'default'" :icon="SwitchIcon" :loading="txBusy"
                       v-fast-tip="() => $t('sqlq.txToggleTip')" @click="toggleTxMode"><span class="bt-tx">{{ $t('sqlq.txMode') }}</span></el-button>
            <el-button v-if="txMode" size="small" class="act-secondary" data-g="7" type="success" :icon="Select" :loading="txBusy"
                       v-fast-tip="() => $t('sqlq.txCommitTip')" @click="txCommit"><span class="bt-tx">{{ $t('sqlq.txCommit') }}</span></el-button>
            <el-button v-if="txMode" size="small" class="act-secondary" data-g="7" type="danger" plain :icon="RefreshLeft" :loading="txBusy"
                       v-fast-tip="() => $t('sqlq.txRollback')" @click="txRollback"><span class="bt-tx">{{ $t('sqlq.txRollback') }}</span></el-button>
          </template>
          <!-- SQL 片段库：点开查看 / 插入已存片段。
               保存走编辑器右键「保存片段」（那里能直接对选中内容命名保存），
               所以这里**不再放「存为片段」按钮** —— 同一个动作不留两个入口。 -->
          <el-dropdown v-if="!isNoSql" trigger="click" placement="bottom-end" popper-class="hist-dropdown" :hide-on-click="false">
            <el-button size="small" class="act-secondary" data-g="5" :icon="Collection" v-fast-tip="() => $t('sqlq.snippets')"><span class="bt-tx">{{ $t('sqlq.snippets') }}</span></el-button>
            <template #dropdown>
              <div class="hist-head">
                <span>{{ $t('sqlq.snippets') }}</span>
              </div>
              <div class="hist-list" v-if="snippets.length">
                <div class="hist-item" v-for="(s, i) in snippets" :key="s.id" @click="applySnippet(s)">
                  <div class="hist-meta">
                    <span class="hist-db">{{ s.name }}</span>
                    <span class="hist-time">{{ new Date(s.ts).toLocaleString() }}</span>
                  </div>
                  <div class="hist-sql" :title="s.sql">{{ s.sql }}</div>
                  <div class="hist-ops" @click.stop>
                    <el-button size="small" text type="danger" @click="removeSnippet(i)">{{ $t('common.delete') }}</el-button>
                  </div>
                </div>
              </div>
              <div class="hist-empty" v-else>{{ $t('sqlq.snipEmptyList') }}</div>
            </template>
          </el-dropdown>
          <!-- 模板变量：预定义变量库（变量名/默认值/备注）。执行弹窗里没记住过的变量
               用默认值预填；编辑器里打 : 也按这份名单弹补全。管理入口就这一个按钮。 -->
          <el-button v-if="!isNoSql" size="small" class="act-secondary" data-g="5" :icon="Key"
                     v-fast-tip="() => $t('sqlq.tplVars')" @click="tplVarOpen = true"><span class="bt-tx">{{ $t('sqlq.tplVars') }}</span></el-button>
          <!-- SQL 执行历史：本地保存最近执行的 SQL，一键回填复用 -->
          <el-dropdown trigger="click" placement="bottom-end" popper-class="hist-dropdown" :hide-on-click="false">
            <el-button size="small" class="act-secondary" data-g="4" :icon="Clock" v-fast-tip="() => $t('sqlq.history')"><span class="bt-tx">{{ $t('sqlq.history') }}</span></el-button>
            <template #dropdown>
              <div class="hist-head">
                <span>{{ $t('sqlq.history') }}</span>
                <el-button size="small" text type="danger" @click.stop="clearHistory" :disabled="!historyList.length">{{ $t('common.clear') }}</el-button>
              </div>
              <div class="hist-list" v-if="historyList.length">
                <div class="hist-item" v-for="(h, i) in historyList" :key="h.id" @click="applyHistory(h)">
                  <div class="hist-meta">
                    <span class="hist-db">{{ histDbText(h) }}</span>
                    <span class="hist-time">{{ formatHistTime(h.ts) }}</span>
                    <span class="hist-cost" v-if="h.cost">{{ h.cost }}ms</span>
                  </div>
                  <div class="hist-sql" :title="h.sql">{{ h.sql }}</div>
                  <div class="hist-ops" @click.stop>
                    <el-button size="small" text type="danger" @click="removeHistory(i)">{{ $t('common.delete') }}</el-button>
                  </div>
                </div>
              </div>
              <div class="hist-empty" v-else>{{ $t('sqlq.historyEmpty') }}</div>
            </template>
          </el-dropdown>
          <!-- AI 模型：紧靠 AI 功能按钮（与 AI 面板「选择模型」同一套下拉，popper-class 复用全局样式） -->
          <el-dropdown v-if="aiModels.length > 0" trigger="click" placement="bottom-end" data-g="3"
                       popper-class="ai-model-dropdown" @command="onPickAiModel">
            <button class="model-btn" type="button" v-fast-tip="() => 'AI 模型：' + currentAiModelLabel">
              <el-icon class="model-btn-ic"><Cpu /></el-icon>
              <span class="model-btn-tx">{{ currentAiModelLabel }}</span>
              <el-icon class="model-btn-caret"><ArrowDown /></el-icon>
            </button>
            <template #dropdown>
              <div class="ai-dd-head">{{ $t('ai.pickModel') }}</div>
              <el-dropdown-menu>
                <el-dropdown-item command="auto" :class="{ active: selectedAiModelId === 'auto' }">
                  <span class="skills-name">{{ $t('ai.modelAuto') }}</span>
                  <el-icon v-if="selectedAiModelId === 'auto'" class="skills-check"><Select /></el-icon>
                </el-dropdown-item>
                <el-dropdown-item v-for="m in aiModels" :key="m.id" :command="m.id"
                                  :class="{ active: selectedAiModelId === m.id }">
                  <span class="skills-name">{{ m.name || m.model }}</span>
                  <el-icon v-if="selectedAiModelId === m.id" class="skills-check"><Select /></el-icon>
                </el-dropdown-item>
              </el-dropdown-menu>
            </template>
          </el-dropdown>
          <!-- AI 助手：解释 / 优化 / 诊断 / 改写 整合成一个入口，避免工具栏按钮堆积 -->
          <el-dropdown trigger="click" placement="bottom-end" popper-class="ai-model-dropdown" data-g="2"
                       @command="onAiAction">
            <button class="ai-act-btn" type="button" v-fast-tip="() => $t('nav.ai')">
              <AiMark class="ai-act-btn-ic" />
              <span class="bt-tx">{{ $t('nav.ai') }}</span>
              <el-icon class="ai-act-btn-caret"><ArrowDown /></el-icon>
            </button>
            <template #dropdown>
              <div class="ai-dd-head">{{ $t('nav.ai') }}</div>
              <el-dropdown-menu>
                <el-dropdown-item command="explain">
                  <!-- 与其它项同结构：图标装进 el-icon 的 20px 底框，AiMark 自带 vertical-align
                       直接挂在 .skills-ic 上会和 flex 居中冲突，导致「解释 SQL」偏高 -->
                  <el-icon class="skills-ic"><AiMark /></el-icon>
                  <span class="skills-name">{{ $t('sqlq.aiExplain') }}</span>
                </el-dropdown-item>
                <el-dropdown-item command="optimize">
                  <el-icon class="skills-ic"><TrendCharts /></el-icon>
                  <span class="skills-name">{{ $t('sqlq.aiOptimize') }}</span>
                </el-dropdown-item>
                <el-dropdown-item command="diagnose">
                  <el-icon class="skills-ic"><DataAnalysis /></el-icon>
                  <span class="skills-name">{{ $t('sqlq.aiDiagnose') }}</span>
                </el-dropdown-item>
                <el-dropdown-item command="rewrite">
                  <el-icon class="skills-ic"><EditPen /></el-icon>
                  <span class="skills-name">{{ $t('sqlq.aiRewrite') }}</span>
                </el-dropdown-item>
              </el-dropdown-menu>
            </template>
          </el-dropdown>
          <!-- 保存按钮全项目统一用 Check（数据浏览 / 设置页都是它），Document 是「文档」不是「保存」 -->
          <el-button size="small" class="act-secondary" data-g="1" type="success" :icon="Check" v-fast-tip="() => $t('common.save')" @click="onSaveClick"><span class="bt-tx">{{ $t('common.save') }}</span></el-button>
        </div>
      </div>
      <div class="editor-body" @contextmenu.prevent="onEditorContextMenu">
        <!-- 「生成 SQL」列加载中：盖一层提示并置灰编辑器（readOnly 见 editorOptions） -->
        <div v-if="sqlLoading" class="sql-loading-mask">{{ $t('sqlq.sqlLoading') }}</div>
        <!-- 编辑器里写的是中文描述：正在让模型转成 SQL（同样置灰，防边转边改） -->
        <div v-else-if="nlConverting" class="sql-loading-mask">{{ $t('sqlq.nl2sqlLoading') }}</div>
        <!-- 语句面包屑：多段脚本时列出每条语句，点击选中并定位；悬停 ▶ 只执行那一条。
             **永远一行**：放不下不换行，两端出 ‹ › 箭头横向滚动（用户要求）。 -->
        <div class="stmt-bar" v-if="stmtBreadcrumbs.length">
          <button v-if="stmtScroll.left" type="button" class="stmt-nav" @click="scrollStmt(-1)">
            <el-icon :size="12"><CaretLeft /></el-icon>
          </button>
          <span class="stmt-bar-label">{{ $t('sqlq.stmtCount', { n: stmtBreadcrumbs.length }) }}</span>
          <div class="stmt-strip" ref="stmtStripEl" @scroll="updateStmtScroll">
            <button v-for="s in stmtBreadcrumbs" :key="s.i" type="button" class="stmt-chip"
                    :title="s.firstLine" @click="gotoStatement(s)">
              语句 {{ s.i }}
              <span class="stmt-run" :title="$t('sqlq.runThisStmt')" @click.stop="runStatement(s)"><el-icon :size="10"><CaretRight /></el-icon></span>
            </button>
          </div>
          <button v-if="stmtScroll.right" type="button" class="stmt-nav" @click="scrollStmt(1)">
            <el-icon :size="12"><CaretRight /></el-icon>
          </button>
        </div>
        <!-- 拖放宿主：必须是**真实 DOM** —— @guolao/vue-monaco-editor 是多根 fragment 且不透传
             attrs，直接写在组件标签上的 @drop 永远挂不上（真机踩过）。display:contents 不参与
             布局，编辑器自身样式不动；树里拖对象名进来在 onIdentDrop 插到光标处。
             注意 v-if/v-else-if 链要整体收在宿主里，拆断会让 rolldown 直接构建失败。 -->
        <div class="editor-drop-host" @dragover.prevent @drop.capture="onIdentDrop">
          <VueMonacoEditor
            v-if="monacoReady"
            ref="editorRef"
            v-model:value="sql"
            :theme="editorTheme"
            language="sql"
            :options="editorOptions"
            class="vue-monaco-editor"
            @mount="onEditorMount"
          />
          <div v-else-if="monacoFailed" class="editor-loading">
            <span>{{ $t('sce.loadFailed', { detail: monacoError }) }}</span>
            <el-button text type="primary" size="small" @click="reloadUi">{{ $t('sce.reload') }}</el-button>
          </div>
          <div v-else class="editor-loading">{{ $t('sce.loading') }}</div>
        </div>
      </div>
      <!-- 底部状态栏：光标位置 / 选中信息 / 总行数 / 格式化方言 -->
      <div class="editor-status">
        <span class="st-item">行 {{ cursorLine }}，列 {{ cursorColumn }}</span>
        <span v-if="hasEditorSelection" class="st-item st-hl">选中 {{ selChars }} 字符 / {{ selLines }} 行</span>
        <span class="st-item st-dim">{{ $t('sqlq.editorLineCount', { n: sqlLineCount }) }}</span>
        <span class="flex-spacer"></span>
        <span v-if="!isNoSql" class="st-item st-dim" :title="$t('sqlq.dialectTitle')">{{ String(fmtDialect || 'sql').toUpperCase() }}</span>
      </div>
    </div>

    <!-- 分隔条：拖动调整高度；双击在「结果最大化 → 编辑器最大化 → 还原」之间循环 -->
    <div v-if="resultVisible" class="resizer" @mousedown="onResizerStart"
         @dblclick="onResizerDblClick"
         :title="$t('sqlq.resizerTitle')"></div>

    <div class="result-area" v-if="resultVisible">
      <div class="result-head">
        <span class="result-title">{{ showResultTabs ? ('结果集 ' + resultItems.length) : $t('sqlq.result') }}</span>
        <span class="flex-spacer"></span>
        <el-dropdown trigger="click" :hide-on-click="false" popper-class="col-vis-dropdown">
          <el-button size="small" text :icon="Operation"
                     :title="$t('sqlq.visibleColsTitle', { shown: resultVisibleCols.length, total: (result.columns || []).length })" />
          <template #dropdown>
            <div class="col-vis" @mousedown.stop>
              <div class="col-vis-head">
                <span>{{ $t('sqlq.visibleCols') }}</span>
                <el-button size="small" text type="primary" @click="showAllResultCols">{{ $t('common.selectAll') }}</el-button>
              </div>
              <el-checkbox v-for="c in result.columns" :key="c" :model-value="!hiddenResultCols.has(c)"
                           @change="toggleResultColVisible(c)" class="col-vis-item">{{ c }}</el-checkbox>
            </div>
          </template>
        </el-dropdown>
        <el-dropdown @command="onExport">
          <el-button size="small" text :icon="Download" :title="$t('qa.exportBtn')" />
          <template #dropdown>
            <el-dropdown-menu>
              <el-dropdown-item command="current-csv">{{ $t('qa.exportCurCsv') }}</el-dropdown-item>
              <el-dropdown-item command="current-excel">{{ $t('qa.exportCurExcel') }}</el-dropdown-item>
              <el-dropdown-item divided command="all-csv">{{ $t('qa.exportAllCsv') }}</el-dropdown-item>
              <el-dropdown-item command="all-excel">{{ $t('qa.exportAllExcel') }}</el-dropdown-item>
            </el-dropdown-menu>
          </template>
        </el-dropdown>
        <el-button size="small" text :icon="DataAnalysis" :title="$t('sqlq.pivotTitle')"
                   @click="openPivot" :disabled="!result?.rows?.length" />
        <el-button size="small" text :icon="Close" @click="resultVisible = false" :title="$t('sqlq.closeResult')" />
      </div>
      <div class="result-tabs" v-if="showResultTabs">
        <button v-for="(item, i) in resultItems" :key="'tab' + i" type="button"
                class="result-tab" :class="{ active: i === activeResultIdx }"
                @click="selectResultTab(i)" :title="item.res.message || item.res.failedSql || ''">
          <span class="result-tab-dot" :class="item.res && !item.res.success ? 'err' : 'ok'"></span>
          {{ item.label }}
          <!-- 耗时并入 tab：哪个结果慢一眼可见，不再单开一块条形图 -->
          <span class="result-tab-ms" v-if="item.res && item.res.executeTime"
                :title="$t('sqlq.msServerTip')">{{ item.res.executeTime }}ms</span>
        </button>
      </div>
      <!-- 结果区字号/行高变量挂在**这一层**（表格与底栏的共同父级）：
           贴在 .data-table-wrap 上的话，兄弟节点 .result-footer（耗时 / 总计 / 分页）就吃不到，
           表现是"改了结果表格字号，底栏文字没变"（用户反馈）。 -->
      <div class="result-grid"
        :style="{ '--grid-fs': 'var(--dc-data-fs, 14px)', '--grid-row-h': (editorSettings.gridRowHeight || 26) + 'px' }">
        <!-- 加载遮罩：查询/翻页时可取消（与数据表一致） -->
        <div v-if="running" class="grid-loading-overlay">
          <div class="grid-loading-box">
            <el-icon class="is-loading" :size="26"><Loading /></el-icon>
            <span class="grid-loading-text">{{ $t('sqlq.querying') }}</span>
            <el-button size="small" @click="stopSql">
              <el-icon style="margin-right:4px"><VideoPause /></el-icon>{{ $t('tree.multiCancel') }} </el-button>
          </div>
        </div>
        <!-- 数据表格（模板里 ref 自动解包：editorSettings 已是设置对象，.value 反而是 undefined —— 真机崩过） -->
        <div v-if="result?.success && result?.rows?.length" class="data-table-wrap" ref="resultTableWrapRef" tabindex="0"
             @paste="onResPaste"
             @scroll.passive="onResultTableScroll"
             @mousemove="onResultTableMove" @mousedown="onResultTableDown" @mouseleave="onResultTableLeave"
             @contextmenu.prevent="onResultGridContextMenu">
          <table class="data-table" :class="{ 'col-resizing': resultColResizing, 'head-stuck': headStuck }"
                 :style="{ width: resultTableWidth + 'px' }">
            <colgroup>
              <col class="row-sel-col" style="width: 40px" />
              <col v-for="c in resultVisibleCols" :key="'c' + c.idx"
                   :style="{ width: (resultColWidths[c.idx] || resultDefaultColWidth(c.name)) + 'px' }" />
            </colgroup>
            <thead>
              <tr :class="{ 'selected': headerSelected, 'row-sel-top': headerSelected, 'row-sel-bottom': selEdges.headerBottom }">
                <!-- 左上角（原全选复选框位置）= 标题行的行头：单击选中标题行，按住往下拖可连选数据行 -->
                <th class="row-sel-th" :class="{ 'row-num-on': headerSelected }"
                    :title="$t('sqlq.headerRowTitle')"
                    @mousedown.prevent="onResultHeaderRowDown($event)"><span class="row-num-tx">#</span></th>
                <th v-for="c in resultVisibleCols" :key="'h' + c.idx" :data-gkey="'0:' + c.idx"
                    :title="c.name + $t('sqlq.colTitleSuffix')"
                    :class="{ 'col-selected': selectedCols.has(c.name), 'col-sel-l': selEdges.colLeft.has(c.name), 'col-sel-r': selEdges.colRight.has(c.name),
                              'sort-asc': resultSortDirOf(c.name) === 'ASC',
                              'sort-desc': resultSortDirOf(c.name) === 'DESC' }"
                    @mousedown="onResultColDragStart(c.idx, $event)"
                    @click="onResultHeaderClickOrSelect(c.name, $event)"
                    @contextmenu.prevent.stop="onResultHeaderContextMenu($event, c.name)"
                    @dblclick="onResultHeaderDblClick($event, c.idx)">
                  <span class="th-text">
                    <span class="th-line1">
                      <span class="th-type-ic" :class="resultTypeClass(c.idx)" :title="resultTypeOf(c.idx) || resultKindOf(c.idx)">
                        <el-icon><component :is="resultTypeIcon(c.idx)" /></el-icon>
                      </span>
                      <span class="th-label">{{ c.name }}</span>
                    </span>
                    <!-- 第二行：字段注释（单表 SELECT 时后端按方言取，JOIN/聚合不猜） -->
                    <span v-if="resComment(c.name)" class="th-comment" :title="resComment(c.name)">{{ resComment(c.name) }}</span>
                  </span>
                  <!-- 排序：直接点=追加为下一级排序（图标旁标序号）；已排过的列循环 ASC→DESC→移出 -->
                  <span class="th-sort" :class="{ 'is-sorted': !!resultSortDirOf(c.name) }"
                        :title="resultSortTitle(c.name)"
                        @mousedown.stop @click.stop="onResultHeaderClick(c.name, $event)">
                    <SortGlyph :state="resultSortDirOf(c.name) === 'ASC' ? 'asc' : (resultSortDirOf(c.name) === 'DESC' ? 'desc' : '')" />
                    <span v-if="resultSortKeys.length > 1 && resultSortNo(c.name)" class="sort-no">{{ resultSortNo(c.name) }}</span>
                  </span>
                </th>
              </tr>
            </thead>
            <tbody>
              <tr v-if="vtGapTop > 0" class="vt-gap">
                <td :colspan="resultVisibleCols.length + 1" :style="{ height: vtGapTop + 'px' }"></td>
              </tr>
              <tr v-for="(row, idx) in vtVisibleRows" :key="'r' + (vtStart + idx)" :data-rid="vtStart + idx"
                  :class="{
                    'selected': resultSelectedSet.has(vtStart + idx),
                    'row-sel-top': selEdges.rowTop.has(vtStart + idx),
                    'row-sel-bottom': selEdges.rowBottom.has(vtStart + idx),
                    'col-sel-bottom': (vtStart + idx) === lastResultRowIdx
                  }">
                <!-- 行号列（Excel 行头）：单击选中该行、Ctrl 切换、Shift 连选、按住拖动连选多行；双击/右键查看整行详情 -->
                <td class="row-sel-td" :class="{ 'row-num-on': resultSelectedSet.has(vtStart + idx) }"
                    :title="'第 ' + (vtStart + idx + 1) + ' 行（按住拖动可连选多行；双击查看整行详情）'"
                    @mousedown.prevent="onResultRowNumDown(vtStart + idx, $event)"
                    @dblclick.stop="openRowDetail(vtStart + idx)"
                    @contextmenu.prevent.stop="onResultRowContextMenu($event, vtStart + idx)">
                  <span class="row-num-tx">{{ vtStart + idx + 1 }}</span>
                </td>
                <!-- 左侧被回收的列：只撑宽度（colspan），且**不给 data-gkey** —— 它不参与框选，
                     否则鼠标停在这里会被当成"某一格"（选框会以它为锚点）。 -->
                <td v-if="resultColLead > 0" class="col-gap" :colspan="resultColLead"></td>
                <td v-for="c in resultColsSlice" :key="'d' + (vtStart + idx) + '_' + c.idx"
                    :class="[resultCellAlign(row[c.name], c.idx, c.name), { 'null-cell': row[c.name] == null, 'col-selected': selectedCols.has(c.name), 'col-sel-l': selEdges.colLeft.has(c.name), 'col-sel-r': selEdges.colRight.has(c.name), 'active-cell': resultActiveCell && resultActiveCell.rowIdx === (vtStart + idx) && resultActiveCell.col === c.name && noResultBulkSelection, 'cell-editing': resEditing && resEditing.rowIdx === (vtStart + idx) && resEditing.col === c.name, 'cell-edited': isResCellEdited(vtStart + idx, c.name) }]"
                    :title="formatResCell(row[c.name], c.name)" :data-gkey="(vtStart + idx + 1) + ':' + c.idx"
                    @click="onResultCellClick(vtStart + idx, c.name)"
                    @dblclick.stop="startResEdit(vtStart + idx, c.name, $event)"
                    @contextmenu.prevent.stop="onResultContextMenu($event, vtStart + idx, c.name)">
                  <!-- 双击 = 就地编辑（不弹窗），与「查看数据」页签的表格编辑同一套手感；
                       Ctrl+V 的多行多列粘贴由容器上的 @paste 接管（见 onResPaste） -->
                  <input v-if="resEditing && resEditing.rowIdx === (vtStart + idx) && resEditing.col === c.name"
                         v-model="resEditing.value" class="cell-input"
                         @keydown.enter.prevent="confirmResEdit({ dr: 1, dc: 0 })"
                         @keydown.tab.prevent="confirmResEdit({ dr: 0, dc: $event.shiftKey ? -1 : 1 })"
                         @keydown.esc.prevent.stop="cancelResEdit"
                         @blur="confirmResEdit()" />
                  <!-- 展示走 formatDbValue（ISO 时间戳的 T 换空格），原始值不动（复制/编辑仍拿原文） -->
                  <!-- ⚠️ 同 TableDataView：不要在这里加 v-memo（与分支切换冲突会让补丁抛 insertBefore 而失效） -->
<span v-else>{{ formatResCell(row[c.name], c.name) }}</span>
                </td>
                <!-- 右侧被回收的列：同上，占位撑宽 -->
                <td v-if="resultColEnd < resultVisibleCols.length" class="col-gap"
                    :colspan="resultVisibleCols.length - resultColEnd"></td>
              </tr>
              <tr v-if="vtGapBottom > 0" class="vt-gap">
                <td :colspan="resultVisibleCols.length + 1" :style="{ height: vtGapBottom + 'px' }"></td>
              </tr>
            </tbody>
          </table>
        </div>
        <div v-else-if="result && !result.success" class="error-block">
          <div class="error-head">
            <div class="error-head-left">
              <el-icon class="error-icon"><CircleCloseFilled /></el-icon>
              <span class="error-title">{{ isNoSql ? $t('sqlq.cmdFailed') : $t('sqlq.sqlFailed') }}</span>
              <span class="error-time" v-if="Math.max(elapsedTime || 0, result.executeTime || 0)">耗时 {{ Math.max(elapsedTime || 0, result.executeTime || 0) }}ms</span>
            </div>
            <el-button v-if="!isNoSql" size="small" type="primary" :icon="AiMark" :loading="aiFixLoading" @click="askAiFix">{{ $t('sqlq.aiFix') }}</el-button>
          </div>
          <div class="error-message">{{ result.message || $t('common.unknownError') }}</div>
        </div>
        <el-empty v-else :description="(result && result.affectedRows >= 0) ? $t('sqlq.affectedOk', { n: result.affectedRows }) : $t('sqlq.noResult')" />
        <!-- 单元格编辑缓冲：双击改过的值先攒在这里，确认后一次提交
             （事务模式开着就落在事务里；快照守卫保证翻页/重跑后的过期缓冲不会误提交） -->
        <div v-if="pendingEdits.length" class="edit-bar">
          <el-icon :size="14" color="var(--el-color-warning)"><EditPen /></el-icon>
          <!-- 多表（JOIN）查询：改的是哪张表由用户定，放在底栏选，不再弹窗打断 -->
          <template v-if="resEditTables.length > 1">
            <span class="edit-bar-text">{{ $t('sqlq.editTarget') }}</span>
            <el-select v-model="resEditTablePick" size="small" style="width:170px" filterable
                       :placeholder="$t('common.pleaseSelect')">
              <el-option v-for="tb in resEditTables" :key="tb" :label="tb" :value="tb" />
            </el-select>
          </template>
          <span class="edit-bar-text">{{ $t('sqlq.editsRowsN', { rows: pendingEdits.length, cells: pendingEditCells }) }}</span>
          <el-button size="small" type="primary" :loading="editsBusy" @click="commitEdits">{{ $t('sqlq.commitEdits') }}</el-button>
          <el-button size="small" :disabled="editsBusy" @click="discardEdits">{{ $t('sqlq.discardEdits') }}</el-button>
        </div>
        <div v-if="result?.success && result?.rows?.length" class="result-footer">
          <span class="result-time" :title="$t('sqlq.msE2eTip')">
            <!-- 耗时取「前端实测」与「服务端」的较大值：服务端 executeTime 只计执行段，
                 不含网络往返/连接获取，真实耗时要远大于它（真机反馈 244ms 之谜） -->
            {{ running ? formatElapsed(elapsedTime) : formatElapsed(Math.max(elapsedTime || 0, result.executeTime || 0)) }}
          </span>
          <!-- 排序链（当前结果在内存里排的）：与表预览/NoSQL 同一套胶囊，
               按优先级从左到右列出（A ↑ → B ↓），与表头序号一一对应；
               点某一项只移除那一列、「取消」清空全部并回到原始行序。
               追加多列排序直接点各列表头的排序箭头（见 onResultHeaderClick）。 -->
          <SortChip :keys="resultSortKeys" @remove="removeResultSortKey" @clear="clearResultSort" />
          <!-- 选中区汇总（底栏状态区）：框选单元格、选中整行或整列时给出
               格子数 / 求和 / 均值 / 最小 / 最大（只统计数值列），排查数据时不用自己算 -->
          <span v-if="resultSelectionSummary" class="result-summary" :title="$t('sqlq.summaryTitle')">
            <span class="rs-item">选中 <b>{{ resultSelectionSummary.cells }}</b> 格</span>
            <template v-if="resultSelectionSummary.nums">
              <span class="rs-item">{{ $t('sqlq.sum') }} <b>{{ fmtNum(resultSelectionSummary.sum) }}</b></span>
              <span class="rs-item">{{ $t('sqlq.avg') }} <b>{{ fmtNum(resultSelectionSummary.avg) }}</b></span>
              <span class="rs-item">{{ $t('sqlq.min') }} <b>{{ fmtNum(resultSelectionSummary.min) }}</b></span>
              <span class="rs-item">{{ $t('sqlq.max') }} <b>{{ fmtNum(resultSelectionSummary.max) }}</b></span>
            </template>
          </span>
          <!-- 总数未知（后端没统计，totalCount 为 -1）时不显示总数：
               那个数字取的是本页行数，等于把「这一页取回多少行」说成「总共多少行」。
               异步计数在跑时给一条「总数统计中…」的状态（COUNT 移出了主链路，
               数据先回显、总数后到，这里补上过渡期的口径）；算不出（超时）就安静消失。
               总数是自己渲染的（不用分页器自带的 total 段）：可点击重新统计、
               悬停有「点我重新统计」提示 —— 表数据被别人改过时手动刷一下。 -->
          <span v-if="countPending && displayTotal === null" class="count-pending">
            <el-icon class="is-loading"><Loading /></el-icon> {{ $t('sqlq.counting') }}
          </span>
          <span v-else-if="displayTotal !== null" class="total-refresh"
                :title="$t('sqlq.recountTip')" @click="recountTotal">
            {{ $t('sqlq.totalN', { n: Number(displayTotal).toLocaleString() }) }}
          </span>
          <el-pagination
            v-model:current-page="currentPage"
            :page-size="pageSize"
            :total="pageTotal"
            :page-sizes="queryPageSizes"
            layout="sizes, prev, pager, next, jumper"
            size="small"
            background
            @current-change="onPageChange"
            @size-change="onPageSizeChange"
          />
        </div>
      </div>
    </div>

    <!-- top 与「执行计划 / 试跑」弹窗（SqlProbeDialog）对齐，保证上下级弹窗位置一致 -->
    <el-dialog v-model="aiDialogVisible" width="640px" top="8vh" class="sqlq-dialog sqlq-ai-dialog">
      <template #header>
        <div class="dlg-title">
          <span class="dlg-title-ic"><AiMark :size="16" /></span>
          <span>{{ aiDialogTitle }}</span>
        </div>
      </template>
      <div class="ai-dialog-body">
        <div v-if="aiLoading" class="ai-loading">
          <el-icon class="is-loading" :size="28"><Loading /></el-icon>
          <p>{{ $t('sqlq.aiThinking') }}</p>
        </div>
        <template v-else-if="aiResult">
          <div v-if="aiErrorReason" class="ai-error-reason">
            <span class="ai-reason-label">{{ $t('sqlq.errorReason') }}</span>{{ aiErrorReason }}
          </div>
          <!-- 结论一律按 Markdown 渲染；含 SQL 时代码块右上角自带「插入编辑器 / 复制」图标按钮 -->
          <div class="ai-markdown" v-html="renderMarkdown(aiResultMd, { sqlActions: true })"
               @click="onAiMdAction($event)"></div>
          <!-- 证据链：AI 说「修好了」，这里给出它到底跑没跑、回来多少行 / 报什么错。
               没验证就不渲染（宁可缺一块，也不替模型打勾）。 -->
          <div v-if="aiEvidence" class="ai-evidence" :class="'ev-' + aiEvidenceTone">
            <div class="ev-head">
              <el-icon :size="14">
                <CircleCheckFilled v-if="aiEvidenceTone !== 'bad'" />
                <CircleCloseFilled v-else />
              </el-icon>
              <span class="ev-title">{{ aiEvidenceLabel }}</span>
              <span class="ev-msg">{{ aiEvidence.message }}</span>
              <span v-if="aiEvidence.elapsed_ms" class="ev-ms">{{ aiEvidence.elapsed_ms }}ms</span>
            </div>
            <div v-if="aiEvidence.rows && aiEvidence.rows.length" class="ev-table-wrap">
              <table class="ev-table">
                <thead>
                  <tr><th v-for="c in aiEvidence.columns" :key="c">{{ c }}</th></tr>
                </thead>
                <tbody>
                  <tr v-for="(row, i) in aiEvidence.rows" :key="i">
                    <td v-for="c in aiEvidence.columns" :key="c">{{ row[c] == null ? '' : row[c] }}</td>
                  </tr>
                </tbody>
              </table>
            </div>
          </div>
          <!-- 用量脚注：与 AI 助手对话共用同一个组件（common/AiUsageNote.vue），
               同一个数字不再有第二种长相；上游没回 usage 就整块不渲染 -->
          <AiUsageNote :usage="aiUsage" />
        </template>
      </div>
    </el-dialog>

    <!-- 保存脚本弹窗 -->
    <el-dialog v-model="saveDialogVisible" width="400px" class="sqlq-dialog">
      <template #header>
        <div class="dlg-title">
          <span class="dlg-title-ic"><el-icon :size="16"><Document /></el-icon></span>
          <span>{{ $t('shortcut.query.save.label') }}</span>
        </div>
      </template>
      <el-input v-model="saveName" clearable @keyup.enter="doSaveScript" />
      <template #footer>
        <el-button @click="cancelSaveDialog">{{ $t('tree.multiCancel') }}</el-button>
        <el-button type="primary" @click="doSaveScript">{{ $t('common.save') }}</el-button>
      </template>
    </el-dialog>
  </div>

  <!-- 结果表格右键上下文菜单（支持二级子菜单） -->
  <teleport to="body">
    <div v-if="resCtx.visible" class="grid-ctx-menu" :style="{ left: resCtx.x + 'px', top: resCtx.y + 'px' }"
         @contextmenu.prevent @mousedown.stop>
      <div v-for="(item, i) in resCtx.items" :key="i"
           :class="['ctx-item', { 'ctx-disabled': item.disabled, 'ctx-sep': item.sep, 'ctx-active': item.sub && resCtxSub && resCtxSub.parentIndex === i }]"
           @click="(item.sep || item.sub || item.disabled) ? null : onResultCtxItem(item)"
           @mouseenter="onResCtxItemHover(item, i, $event)">
        <span class="ctx-label">{{ item.label }}</span>
        <span v-if="item.shortcut" class="ctx-shortcut">{{ item.shortcut }}</span>
        <span v-if="item.sub" class="ctx-arrow">›</span>
      </div>
    </div>
    <div v-if="resCtx.visible && resCtxSub && resCtxSub.items && resCtxSub.items.length" class="grid-ctx-menu grid-ctx-sub"
         :style="{ left: resCtxSub.x + 'px', top: resCtxSub.y + 'px' }"
         @contextmenu.prevent @mousedown.stop>
      <div v-for="(item, i) in resCtxSub.items" :key="i"
           :class="['ctx-item', { 'ctx-disabled': item.disabled, 'ctx-sep': item.sep }]"
           @click="(item.sep || item.disabled) ? null : onResultCtxItem(item)">
        <span class="ctx-label">{{ item.label }}</span>
        <span v-if="item.shortcut" class="ctx-shortcut">{{ item.shortcut }}</span>
      </div>
    </div>
  </teleport>

  <!-- SQL 编辑器右键菜单（与表格右键同一套样式，支持二级子菜单）
       注：Monaco 内置右键菜单未随按需加载引入（utils/monaco.js 的 contrib 白名单里没有它），
       所以这里由应用自己接管编辑器区域的 contextmenu -->
  <teleport to="body">
    <div v-if="edCtx.visible" class="grid-ctx-menu ed-ctx-menu" :style="{ left: edCtx.x + 'px', top: edCtx.y + 'px' }"
         @contextmenu.prevent @mousedown.stop>
      <div v-for="(item, i) in edCtx.items" :key="i"
           :class="['ctx-item', { 'ctx-disabled': item.disabled, 'ctx-sep': item.sep, 'ctx-active': item.sub && edCtxSub && edCtxSub.parentIndex === i }]"
           @click="(item.sep || item.sub || item.disabled) ? null : onEdCtxItem(item)"
           @mouseenter="onEdCtxItemHover(item, i, $event)">
        <span class="ctx-label">{{ item.label }}</span>
        <span v-if="item.shortcut" class="ctx-shortcut">{{ item.shortcut }}</span>
        <span v-if="item.sub" class="ctx-arrow">›</span>
      </div>
    </div>
    <div v-if="edCtx.visible && edCtxSub && edCtxSub.items && edCtxSub.items.length" class="grid-ctx-menu grid-ctx-sub"
         :style="{ left: edCtxSub.x + 'px', top: edCtxSub.y + 'px' }"
         @contextmenu.prevent @mousedown.stop>
      <div v-for="(item, i) in edCtxSub.items" :key="i"
           :class="['ctx-item', { 'ctx-disabled': item.disabled, 'ctx-sep': item.sep }]"
           @click="(item.sep || item.disabled) ? null : onEdCtxItem(item)">
        <span class="ctx-label">{{ item.label }}</span>
        <span v-if="item.shortcut" class="ctx-shortcut">{{ item.shortcut }}</span>
      </div>
    </div>
  </teleport>

  <TaskProgressDialog
    v-model:visible="exportTask.visible"
    task-kind="export"
    :target-name="props.scriptName || $t('sqlq.queryResult')"
    :status="exportTask.status"
    :done="exportTask.done"
    :total="exportTask.total"
    :phase="exportTask.phase"
    :message="exportTask.message"
    :logs="exportTask.logs"
    :canceling="exportTask.canceling"
    :backgroundable="true"
    :retryable="true"
    @retry="exportTask.retry()"
    @cancel="exportTask.cancel(selectedConnId || props.conn.id)"
    @close="exportTask.close"
  />

  <!-- SQL 快捷验证：AI 给的 SQL 先看执行计划 / 试跑一次（不消耗 AI 调用） -->
  <SqlProbeDialog v-model="probeVisible" :sql="probeSql" :conn-id="selectedConnId || props.conn?.id"
                  :database="dbScope" :mode="probeMode" @insert="onProbeInsert" />
  <!-- 模板变量填参：只收「变量库里没有默认值」的变量；填过自动存入变量库（下次不再弹） -->
  <el-dialog v-model="varDialog.visible" :title="$t('sqlq.varDialogTitle')" width="460" append-to-body
             :close-on-click-modal="false" class="var-dialog" @keyup.enter="onVarConfirm">
    <!-- 先一句"要填几个"，用户一眼知道还差多少；下面每行：占位符胶囊 + 输入框 -->
    <div class="var-lead">{{ $t('sqlq.varLead', { n: varDialog.vars.length }) }}</div>
    <div class="var-row" v-for="v in varDialog.vars" :key="v">
      <span class="var-name" :title="':' + v">:{{ v }}</span>
      <el-input v-model="varDialog.values[v]" :placeholder="$t('sqlq.varValuePh')" clearable />
      <!-- 该变量最终按什么类型生成字面量（列推断/变量库显式声明）：值与类型不匹配一眼能看到 -->
      <span class="var-kind" v-if="varDialog.hints && varDialog.hints[v]">{{ $t(varKindHintKey(varDialog.hints[v])) }}</span>
    </div>
    <template #footer>
      <el-button @click="onVarCancel">{{ $t('common.cancel') }}</el-button>
      <el-button type="primary" @click="onVarConfirm">{{ $t('sqlq.varRun') }}</el-button>
    </template>
  </el-dialog>
  <!-- 模板变量管理：变量名/默认值/备注，存 dbmind.db（编辑器 : 补全 + 执行弹窗预填都读它） -->
  <TplVarDialog v-model="tplVarOpen" @saved="scheduleTplVarDecos" />
  <!-- AI 生成 SQL 时信息不足（不确定用哪张表/哪个字段/口径）：弹窗让用户点选或输入，再继续生成 -->
  <NlClarifyDialog
    :visible="nlClarify.visible"
    :items="nlClarify.items"
    :origin="nlClarify.origin"
    :submitting="nlClarify.submitting"
    @submit="onNlClarifySubmit"
    @cancel="onNlClarifyCancel"
  />
  <!-- 查询结果数据透视：复用当前结果网格做分组汇总 / 计数 / 下钻，纯前端不消耗后端 -->
  <DataPivotDialog v-model="pivotVisible" :columns="pivotColumns" :rows="pivotRows" />
  <!-- 行详情：双击 / 右键行号查看整行字段明细 -->
  <CellDetailDialog v-model="rowDetail.visible" :title="rowDetail.title" :text="rowDetail.text" />
</template>

<script setup>
import { ref, computed, onMounted, onBeforeUnmount, watch, nextTick } from 'vue'
import { t, tMsg } from '../../utils/i18n'
import VueMonacoEditor from '@guolao/vue-monaco-editor'
import { ensureMonaco } from '../../utils/monaco'
import TaskProgressDialog from '../../common/TaskProgressDialog.vue'
import SqlProbeDialog from '../../common/SqlProbeDialog.vue'
import CellDetailDialog from '../../common/CellDetailDialog.vue'
import DataPivotDialog from './DataPivotDialog.vue'
import { useExportTask, saveExportBlob, pickExportTarget } from '../../utils/useExportTask'
import { exportData } from '../../api'
import { ElMessage, ElMessageBox } from 'element-plus'
import { editorSettingsLive, getEditorSettings, getQuerySettings, querySettingsLive } from '../../utils/settings'
import { PAGE_SIZE_OPTIONS } from '../../utils/settings'
import { getResolvedTheme, monacoTheme, onResolvedThemeChange } from '../../utils/theme'
import { formatSql as smartFormatSql, formatSqlEx as smartFormatSqlEx, connDialectOf } from '../../utils/sqlFormat'
import { builtinFunctions, functionInsertText, smartCase } from '../../utils/sqlCompletions'
import { formatDbValue, nullDisplay } from '../../utils/cellValue'
// 字段脱敏的「结果表格」出口：前端同算法打码，只改显示这一层
import { ensureMaskConfig, peekMaskConfig, gridMethods, maskTextSync, maskTextAsync } from '../../utils/masking'
import { useShortcutScope } from '../../utils/useShortcuts'
import { loadShortcuts } from '../../utils/shortcuts'
import { errMsg } from '../../utils/errMsg'
import { guardConnWrite, loadProtectProd } from '../../utils/connGuard'
import { renderMarkdown, extractCodeBlocks } from '../../utils/markdown'
import { splitSqlStatements, splitSqlStatementRanges, stripLeadingComments } from '../../utils/sqlSplit'
import { isNaturalLanguageInput, looksLikeSql, withNlComment, wrapCommentText, blockComment } from '../../utils/sqlNl'
import { applyTableSort, stripTailSemicolon } from '../../utils/sqlTopLevel'
import { singleTableOf } from '../../utils/sqlTarget'
import { readScripts, writeScripts } from '../../utils/sqlScripts'
import { readBackendSetting, writeBackendSetting } from '../../utils/backendPrefs'
import { useExcelSelection } from '../../utils/excelSelection'
import { columnAlignClasses } from '../../utils/cellAlign'
import SortGlyph from '../../common/SortGlyph.vue'
import SortChip from '../../common/SortChip.vue'
// 多列排序（直接点表头箭头即追加）：与表预览/NoSQL 共用同一套 keys 结构与比较器
import { sortDirOf, sortIndexOf, toggleSortKey, normalizeSortKeys, makeRowComparator } from '../../utils/multiSort'
import { rowWindow } from '../../utils/rowWindow'
import { readSchemaCache, writeSchemaCache } from '../../utils/schemaCache'
import { readDbListCache, writeDbListCache } from '../../utils/dbListCache'
import {
  CaretRight, CaretLeft, Download, TrendCharts, Loading,
  Close, CircleCloseFilled, CircleCheckFilled, Coin, Brush, Clock,
  Document, VideoPause, Connection, Folder, DataAnalysis, EditPen,
  Cpu, ArrowDown, Select, Histogram, Calendar, Switch as SwitchIcon, Tickets, Grid, Operation,
  Collection, RefreshLeft, DArrowRight, Key, Check
} from '@element-plus/icons-vue'
import AiMark from '../../common/AiMark.vue'
import TplVarDialog from './TplVarDialog.vue'
import NlClarifyDialog from './NlClarifyDialog.vue'
import { findTplVar, readTplVars, saveTplVars, ensureSqlVarStore, readVarValues, saveVarValues, isRawSqlValue } from '../../utils/sqlTplVars'
import { replaceVars, classifyColType, varContextOf } from '../../utils/sqlLiteral'
import { executeSql, executeSqlCount, executeSqlBatch, executeNoSql, cancelSql, aiExplain, aiOptimize, aiFix, aiDiagnose, aiChat, aiNl2sql, listDatabases, listCatalogs, noSqlDatabases, listSchemas, listTables, listProcedures, listTriggers, listConnections, listColumns, getColumnComments, getAiConfig, txControl } from '../../api'
import { isNoSql as isNoSqlType, schemaLevelOf, hideDbLevelOf, byType, dbDisplayOf, quoteStyleOf } from '../../types'
import DbLogo from '../../common/DbLogo.vue'
// AI 用量脚注：与右侧 AI 助手对话共用（同一个数字只有一种长相）
import AiUsageNote from '../../common/AiUsageNote.vue'
// 连接下拉（分组 → 连接 两级，组头可展开/收起）：全项目共用这一个组件
import ConnectionSelect from '../../common/ConnectionSelect.vue'
// 「范围」图标：与左侧树同色同形（库=Folder/Coin、模式=Coin、目录=Collection）
import ScopeIcon from '../../common/ScopeIcon.vue'
// 占位库 `(default)` 的显示名（值仍是原值，见 utils/dbLabel）
import { dbLabelOf } from '../../utils/dbLabel'
import { fitSelectWidth } from '../../utils/selectAutoWidth'
import fastTip from '../../utils/fastTip'
// 模板里的 v-fast-tip（工具条收成图标后的快速悬浮提示，120ms）
const vFastTip = fastTip
import { rememberConnNames, connNameOf } from '../../utils/connNames'

const props = defineProps({ conn: Object, database: String, scriptName: String, tabConnId: String, tabConnName: String, tabDatabase: String, initialSql: String, sqlLoading: Boolean })
const emit = defineEmits(['save', 'dirty-change', 'conn-change', 'conn-rebind', 'db-change', 'sql-change'])

const sqlLoading = computed(() => !!props.sqlLoading)
// 本标签页的数据库会话键：同一条连接上「一个页面的慢语句把其它页面全堵住」的根源，
// 是所有页面共用一把钥匙（后端默认 `ui:上游`）。这里给每个编辑器一个稳定键，
// 事务（begin/commit）也用它 —— 事务必须落在发起它的那条会话上。
// 异步补总数（count）单独一把钥匙：那是后台补数，不该占着编辑器的会话。
const uiSession = `ui:tab-${Math.random().toString(36).slice(2, 10)}`
const uiSessionCount = `${uiSession}:cnt`
const sql = ref(props.initialSql || '')
const lastSavedSql = ref(props.initialSql || '')
const isDirty = ref(false)
// 「生成 SQL」：列加载完成后父级会更新 initialSql —— 用户还没动过编辑器（非 dirty）
// 就跟着换成完整 SQL；动过就不覆盖，避免抹掉用户正在敲的内容
watch(() => props.initialSql, (v) => {
  // 注意不拦 sqlLoading：生成 SQL 时父级先回填 initialSql、随后才翻 sqlLoading=false，
  // 若在这里拦掉，SQL 就永远进不了编辑器（先显示、等加载位翻 false 后才可编辑）
  if (v == null || isDirty.value || sql.value === v) return
  sql.value = v
  lastSavedSql.value = v
})

// 内容变化 → 防抖通知父级：父级据此更新页签快照，刷新后才不会退回「打开这份页签时」的内容
let sqlChangeTimer = null
watch(sql, (val) => {
  const dirty = val !== lastSavedSql.value
  if (dirty !== isDirty.value) {
    isDirty.value = dirty
    emit('dirty-change', dirty)
  }
  clearStmtError() // 内容改了：上一轮的报错标红已过期
  if (sqlChangeTimer) clearTimeout(sqlChangeTimer)
  sqlChangeTimer = setTimeout(() => { sqlChangeTimer = null; emit('sql-change', sql.value) }, 600)
  scheduleAutoSave(val, dirty)
})
const result = ref({ columns: [], rows: [], success: true, message: '', executeTime: 0 })
// 列显示/隐藏：hiddenResultCols 存被隐藏的列名，resultVisibleCols 为实际渲染的列（带原始下标）
const hiddenResultCols = ref(new Set())
const resultVisibleCols = computed(() => {
  const cols = result.value?.columns || []
  return cols.map((name, idx) => ({ name, idx })).filter(c => !hiddenResultCols.value.has(c.name))
})
const toggleResultColVisible = (name) => {
  const s = new Set(hiddenResultCols.value)
  if (s.has(name)) {
    s.delete(name)
  } else {
    if ((result.value?.columns?.length || 0) - s.size <= 1) { ElMessage.warning(t('sqlq.keepOneCol')); return }
    s.add(name)
  }
  hiddenResultCols.value = s
}
const showAllResultCols = () => { hiddenResultCols.value = new Set() }

// 结果表头字段类型（类型来自后端 columnTypes；**查询端点经常不带** ——
// 此时按首个非空值推断，保证 SQL 编辑器结果与表预览/NoSQL 的表头图标一致）
// 列类型判定统一走 utils/dbType（能认 UInt64 / Nullable(Decimal(18, 2)) 这类带包装的写法）
import { numericTypeHint, isNumericLiteral } from '../../utils/dbType'
const resultTypeOf = (ci) => (result.value?.columnTypes || [])[ci] || ''
const resultKindOf = (ci) => {
  const t = resultTypeOf(ci).toLowerCase()
  if (/bool/.test(t)) return 'bool'
  if (/json/.test(t)) return 'json'
  if (/(blob|binary|bytea|image|raw|byte)/.test(t)) return 'blob'
  if (numericTypeHint(t) === true) return 'num'
  if (/date|time|year/.test(t)) return 'date'
  if (t) return 'text'
  const col = (result.value?.columns || [])[ci]
  for (const r of (result.value?.rows || [])) {
    const v = r ? r[col] : null
    if (v === null || v === undefined || v === '') continue
    if (typeof v === 'number') return 'num'
    if (typeof v === 'object') return 'json'
    if (/^\d{4}-\d{2}-\d{2}/.test(String(v))) return 'date'
    return 'text'
  }
  return 'text'
}
// 类型族 → 徽章配色类（与 resultTypeIcon 同一套判定；全局 CSS 按类着色）
const KIND_CLASS = { bool: 'th-t-bool', json: 'th-t-json', blob: 'th-t-blob', num: 'th-t-num', date: 'th-t-date', text: 'th-t-text' }
const KIND_ICON = { bool: SwitchIcon, json: Tickets, blob: Document, num: Histogram, date: Calendar, text: Document }
const resultTypeClass = (ci) => KIND_CLASS[resultKindOf(ci)] || 'th-t-text'
const resultTypeIcon = (ci) => KIND_ICON[resultKindOf(ci)] || Grid
/**
 * NULL 单元格的对齐：**按列算一次、缓存住**（见 utils/cellAlign.columnAlignClasses）。
 *
 * 这里不能沿用 `resultTypeOf`：它取的是**后端给的** columnTypes，而查询端点经常不带类型，
 * 于是 NULL 落到左对齐（alignByType('') → 空串），同一列的值却按"看着像数字"判成右对齐 ——
 * 一列里数字靠右、NULL 靠左（用户反馈"null 和数字对齐呀"）。
 * 表头那个类型图标早就有兜底推断（resultKindOf 看首个非空值），但对齐没跟上；
 * 现在改成看**这一列的值整体怎么排**，两边就一致了。
 */
const resultNullAlign = computed(() =>
  columnAlignClasses(
    result.value?.rows || [],
    resultVisibleCols.value.map((c) => ({ name: c.name, type: resultTypeOf(c.idx) }))
  )
)
/**
 * 单元格对齐：**整列一个结论**（表头字段类型说了算：数值靠右、其余靠左，不再居中）。
 *
 * 不再按单个值判 —— 以前 `VARCHAR` 列里存成 `8888` 这种"看着像数字"的值会单独靠右，
 * 同一列里 `user1` 靠左、`8888` 靠右，很乱；NULL 也跟这一列走，不会一半左一半右。
 * @param _v 原始值（未使用，保留形参以匹配模板里的调用）
 * @param _ci 列下标（未使用，列级结论已经算好）
 * @param name 列名（查上面的列级缓存）
 */
const resultCellAlign = (_v, _ci, name) => resultNullAlign.value[name] || ''
// 多段 SQL 结果：一次执行返回多条结果集时，以「结果1/结果2…」tab 逐条展示
const resultItems = ref([]) // [{ label, res }]
const activeResultIdx = ref(0)
const showResultTabs = computed(() => resultItems.value.length > 1)
const running = ref(false)
const loading = ref(false)
// 中文自然语言 → SQL 的模型调用进行中：盖遮罩、编辑器置灰，期间不接受第二次执行
const nlConverting = ref(false)
const resultVisible = ref(false)
const editorRatio = ref(1)
// 首次出结果时编辑器/结果区的默认分割：各占一半（可通过分隔条拖动或双击调整）
const DEFAULT_EDITOR_RATIO = 0.5

// 执行取消
const execId = ref('')
const cancelRequested = ref(false)
let cancelController = null
// 查询代次：切连接 / 新一轮执行都递增，过期响应必须丢弃（见 runSql）
let queryGeneration = 0

// 编辑器 / 查询设置（提前读取，避免在 setup 中访问时出现 TDZ）。
// editorSettings 用**共享响应式快照**：设置页保存后即时生效（wrapper 会 updateOptions），
// 以前是 setup 一次性快照 —— 改字号/换行对已打开的标签毫无作用，得重开。
const editorSettings = editorSettingsLive
const querySettings = getQuerySettings()
// 编辑器配色跟随应用主题
const editorTheme = ref(monacoTheme())
let offEditorTheme = null

// 分页（默认每页行数取设置项 t('settings.query.pageSize')）
const pageSize = ref(querySettings.pageSize || 200)
const currentPage = ref(1)
// 分页选项：保证当前默认值始终可选，其余保留大数据量浏览档位。
// 读**响应式**快照：设置页改完「每页条数」，下拉档位当场跟着变。
const queryPageSizes = computed(() => {
  const cur = querySettingsLive.value.pageSize
  const base = [...PAGE_SIZE_OPTIONS]
  if (cur > 0 && !base.includes(cur)) base.unshift(cur)
  return base.sort((a, b) => a - b)
})
// 设置页改了「每页条数」：本页还停在**旧默认值**（没手动换过）就跟着换；
// 用户已经在底栏手动选过档位的，保持他的选择不打断。
watch(() => querySettingsLive.value.pageSize, (nv, ov) => {
  if (nv > 0 && pageSize.value === ov) pageSize.value = nv
})
const elapsedTime = ref(0)
let queryTimer = null
const formatElapsed = (ms) => {
  if (ms < 1000) return `${ms}ms`
  return `${(ms / 1000).toFixed(2)}s`
}
// 后端已分页，直接展示返回的 rows 即可
const paginatedRows = computed(() => result.value?.rows || [])
// 真实总条数（后端统计；未知时返回 null）
const displayTotal = computed(() => {
  const t = result.value.totalCount
  return typeof t === 'number' && t >= 0 ? t : null
})
// 本页已加载行数
const loadedRows = computed(() => result.value?.rows?.length || 0)
// 分页 total：真实总条数优先。
//
// 未知时退回「本页行数」只是为了给分页器一个能算页码的数；模板那边会把自带的
// 「共 N 条」去掉，免得把本页行数当成总数展示。
const pageTotal = computed(() => {
  if (displayTotal.value !== null) return displayTotal.value
  // 总数未知：给分页器一个「刚好能翻下一页」的虚拟值 —— 当前页装满就多给 1 行的余量，
  // 没装满说明已是末页。真实总数由异步计数回填后覆盖（见 fetchCountFor）。
  const base = (currentPage.value - 1) * pageSize.value + loadedRows.value
  return loadedRows.value >= pageSize.value ? base + 1 : base
})

// ========== 总数异步补齐 ==========
// 主执行接口已把 COUNT 移出主链路（大 JOIN 的计数三层兜底串行能拖百秒级，
// 真机：数据 1s 就绪却等计数等了 163s+）：数据先回（totalCount=-1 表示未知），
// 这里再拿原句单独发计数请求，回来后回填分页器。后端不限时（原 10s 预算已放开），
// 内部失败保持 -1。
// seq 守卫：期间又跑了新查询/翻页的话，过期的计数结果直接丢弃。
// countPending：计数在途时底栏给一条「总数统计中…」状态；回填/放弃/被新查询作废时熄灭。
//
// **res 必须传响应式代理**（result.value / resultItems[i].res 暴露出来的那个），
// 不能传 HTTP 返回的原始对象：ref 深层代理后页面读的是 proxy，直接改原始对象
// 不触发任何更新 —— 表现就是「总数早就算完了，分页器却一直不动」。
let countSeq = 0
const countPending = ref(false)
const invalidateCount = () => { countSeq++; countPending.value = false }
// 当前展示结果对应的计数 SQL（fetchCountFor 每次都会刷新）：
// 「点击总数重新统计」靠它知道要重数哪条语句
const lastCountSql = ref('')

// 计数缓存：同一份 SQL 翻页时不重算（大表 COUNT 要秒级，每翻一页重跑一遍纯浪费）。
// 键 = 连接|库|归一化 SQL（压空白、去尾分号）；10 分钟过期（期间数据可能变了）。
// 只缓存**成功**的计数（>=0）：失败/-1 不缓存，下次还重试。
const countCache = new Map()
const COUNT_TTL = 10 * 60 * 1000
const countCacheKey = (connId, db, sqlText) =>
  `${connId}|${db || ''}|${String(sqlText).replace(/\s+/g, ' ').trim().replace(/;+\s*$/, '')}`

const fetchCountFor = (res, sqlText) => {
  if (!res || !res.success) return
  // 先记 SQL 再走后面的早退分支：切到「总数已知」的 tab 时也要更新，
  // 否则「重新统计」会拿上一条语句去数当前结果
  if (sqlText) lastCountSql.value = sqlText
  if (typeof res.totalCount === 'number' && res.totalCount >= 0) { countPending.value = false; return }
  if (!sqlText || !(res.rows && res.rows.length)) return
  const connId = selectedConnId.value || props.conn.id
  const db = selectedSchema.value
    ? `${selectedDatabase.value}.${selectedSchema.value}`
    : selectedDatabase.value || undefined
  const key = countCacheKey(connId, db, sqlText)
  const hit = countCache.get(key)
  if (hit && Date.now() - hit.t < COUNT_TTL) {
    // 命中缓存：立即回填，不发请求、不亮「统计中」
    res.totalCount = hit.n
    return
  }
  const seq = ++countSeq
  countPending.value = true
  executeSqlCount(connId, sqlText, db, (res.columns || []).length)
    .then((r) => {
      if (seq !== countSeq) return
      const n = r && typeof r.totalCount === 'number' ? r.totalCount : -1
      res.totalCount = n
      countPending.value = false
      if (n >= 0) {
        countCache.set(key, { t: Date.now(), n })
        // 简单容量上限：超了按插入序丢最老的（Map 迭代序 = 插入序）
        if (countCache.size > 100) countCache.delete(countCache.keys().next().value)
      }
    })
    .catch(() => { if (seq === countSeq) countPending.value = false })
}

/** 点击「共 N 条」重新统计：绕过缓存强制重数一次（表数据被别人改过时手动刷）。 */
const recountTotal = () => {
  const res = result.value
  const sqlText = lastCountSql.value
  if (!res || !res.success || !sqlText) return
  const connId = selectedConnId.value || props.conn.id
  const db = selectedSchema.value
    ? `${selectedDatabase.value}.${selectedSchema.value}`
    : selectedDatabase.value || undefined
  countCache.delete(countCacheKey(connId, db, sqlText))
  res.totalCount = -1
  fetchCountFor(res, sqlText)
}

// ========== 结果表：选中区汇总（底栏状态区）==========
// 优先级：单元格区域 > 选中行 > 选中列（同一时刻只会存在一块选区，见 focusResult* 那几个函数）。
// 计数按"格子数"给（和 Excel 一致），求和/均值只统计**数值类型**的列 —— 把字符串硬加起来没有意义。
// 数值判定见 utils/dbType：类型只用来**否决**（明确是文本/时间就不算），
// 其余情况（ClickHouse 的 UInt64、Nullable(Decimal…)，或类型拿不到）一律让值自己说话
// —— 以前要求"类型必须以 int/decimal 开头"，于是这些数字格全被判成非数值，只出"选中 N 格"。
/** 数字显示：整数不带小数点，小数最多两位（汇总值常常是除出来的） */
const fmtNum = (n) => (n == null || !Number.isFinite(n)) ? '' : (Number.isInteger(n) ? String(n) : Number(n.toFixed(2)).toLocaleString())

const resultSelectionSummary = computed(() => {
  const rows = result.value?.rows || []
  const cols = result.value?.columns || []
  // gridSel.range 是框选模块暴露的响应式矩形，框选/键盘扩选都会更新它
  const rect = gridSel.range ? gridSel.range.value : null
  const acc = { cells: 0, nums: 0, sum: 0, min: null, max: null }
  const addCell = (r, c) => {
    if (r === 0) return                      // gkey 的行 0 是表头行，不计入
    const name = cols[c]
    if (name === undefined) return
    const row = rows[r - 1]                  // 与 valueAt 同一套映射：数据行 = rows[r-1]
    if (!row) return
    acc.cells++
    const v = row[name]
    if (v == null) return
    // 类型只用来否决（明确是文本/时间/二进制 → 不算），其余让值说话：必须是严格数字字面量
    if (numericTypeHint(resultTypeOf(c)) === false) return
    if (!isNumericLiteral(v)) return
    const n = Number(v)
    if (!Number.isFinite(n)) return
    acc.nums++
    acc.sum += n
    acc.min = acc.min == null ? n : Math.min(acc.min, n)
    acc.max = acc.max == null ? n : Math.max(acc.max, n)
  }
  if (rect) {
    for (let r = Math.max(1, rect.r1); r <= rect.r2; r++) {
      for (let c = rect.c1; c <= rect.c2; c++) addCell(r, c)
    }
  } else if (resultSelectedSet.value && resultSelectedSet.value.size) {
    for (const ri of resultSelectedSet.value) {
      if (typeof ri !== 'number') continue   // 行选集合若是别的形态就不硬算，宁可不出汇总
      for (let c = 0; c < cols.length; c++) addCell(ri + 1, c)
    }
  } else if (selectedCols.value && selectedCols.value.size) {
    for (let r = 0; r < rows.length; r++) {
      for (let c = 0; c < cols.length; c++) if (selectedCols.value.has(cols[c])) addCell(r + 1, c)
    }
  } else {
    return null
  }
  if (!acc.cells) return null
  return {
    cells: acc.cells,
    nums: acc.nums,
    sum: acc.sum,
    avg: acc.nums ? acc.sum / acc.nums : null,
    min: acc.min,
    max: acc.max
  }
})
// 翻到批量结果某一段的第 N 页：**只重跑这一段**（executeSql 带页码走后端分页+统计），
// 其余段的结果原样保留。整批重跑会把写入类语句再执行一遍，绝对不行。
const loadSegment = async (item, p, size, overrideSql = '') => {
  if (!item || !item.segmentSql) return
  // 有未提交的单元格修改：分段翻页同样使行号失效 —— 确认放弃才继续
  if (pendingEdits.value.length) {
    try {
      await ElMessageBox.confirm(t('sqlq.editsLoseWarn', { n: pendingEdits.value.length }), t('sqlq.editsLoseTitle'), {
        confirmButtonText: t('sqlq.discardEdits'),
        cancelButtonText: t('common.cancel'),
        type: 'warning'
      })
    } catch { return }
    discardEdits()
  }
  running.value = true
  loading.value = true
  cancelRequested.value = false
  invalidateCount()
  cancelController = new AbortController()
  try {
    const connId = selectedConnId.value || props.conn.id
    const db = selectedSchema.value
      ? `${selectedDatabase.value}.${selectedSchema.value}`
      : selectedDatabase.value || undefined
    // overrideSql：表头排序时这一段要带 ORDER BY 重跑（段原文仍留在 item.segmentSql 里，
    // 取消排序/翻页时还能回到它）
    const res = await executeSql(connId, overrideSql || item.segmentSql, db, execId.value, cancelController.signal, p, size, false, uiSession)
    item.res = res
    item.page = p
    result.value = res
    // 总数未知时异步补齐（后端已不同步 COUNT，见 fetchCountFor）
    fetchCountFor(result.value, item.segmentSql)
  } catch (e) {
    // 安全拦截（生产保护 / 只读连接）已在 api 拦截器里统一弹出右上角通知，这里不再叠一条红字
    if (!cancelRequested.value && !e?.safetyNotified) ElMessage.error(e?.message || t('common.unknownError'))
  } finally {
    cancelController = null
    running.value = false
    loading.value = false
  }
}
const onPageChange = (p) => {
  const item = resultItems.value[activeResultIdx.value]
  // 排序已下推：翻页要沿用同一条 ORDER BY（否则第 2 页又回到"没排序"的原始顺序）
  if (item && item.segmentSql) { loadSegment(item, p, pageSize.value, sortPagingSql()); return }
  runSql(p, pageSize.value, false, sortPagingSql())
}
const onPageSizeChange = (s) => {
  const item = resultItems.value[activeResultIdx.value]
  if (item && item.segmentSql) { loadSegment(item, 1, s, sortPagingSql()); return }
  runSql(1, s, false, sortPagingSql())
}

// ========== 结果表格列宽拖拽（任意竖线均可拖动） ==========
const resultTableWrapRef = ref(null)
const resultColWidths = ref({})
const resultColResizing = ref(false)
const RESULT_LEAD = 1 // 首列复选框列，数据列 DOM 索引需 +RESULT_LEAD
let resultDrag = null
let resultLastResizeAt = 0
let resultLastDragAt = 0
let resultLastHover = null

const MIN_RESULT_COL_WIDTH = 60
const MAX_RESULT_COL_WIDTH = 480
// 表头那一格除文字外还要放下：左右内边距 20px + 左右边框 2px + 类型/主键图标 ~18px + 排序图标 ~20px
const RESULT_HEADER_EXTRA = 60
// 数据格：左右内边距 20px + 边框 2px + 一点余量
const RESULT_CELL_EXTRA = 24
// 首列（复选框 / 行号）宽度，与 CSS .row-sel-col / .row-sel-td 的 40px 保持一致
const RESULT_LEAD_COL_WIDTH = 40

const resultDefaultColWidth = (name) => {
  let w = 0
  for (const ch of String(name || '')) w += /[\u3000-\u9fff\uff00-\uffef]/.test(ch) ? 13 : 7
  // 兜底也按「表头放得下」给宽：测量完成前后不会先闪一下被截断的表头
  return Math.max(MIN_RESULT_COL_WIDTH, Math.min(MAX_RESULT_COL_WIDTH, Math.round(w) + RESULT_HEADER_EXTRA))
}

// 表格总宽 = 首列 + 各可见列宽之和，用内联 width 显式给出。
// 不能依赖 CSS 的 width: max-content：table-layout: fixed 下浏览器是按「内容」算 max-content 的，
// 再把多出来的空间摊回到各列上，于是 <col> 上写的小宽度（比如拖到 8px）会被撑回去，
// 表现就是「列宽拖不窄」。
const resultTableWidth = computed(() => {
  let w = RESULT_LEAD_COL_WIDTH
  for (const c of resultVisibleCols.value) w += resultColWidths.value[c.idx] || resultDefaultColWidth(c.name)
  return Math.round(w)
})

// 用 canvas 精确测量文本宽度，避免 table-layout:fixed 下 scrollWidth 被当前列宽污染
let resultMeasureCtx = null
let resultMeasureFont = ''
// 表格真实字体（含字号），由 measureResultColumns 从 DOM 现取。
// 原来写死 12px，而 .data-table 渲染 13px —— 文本被低估约 8%，表头正好差几像素被截。
let resultMeasureFontSpec = { size: 13, family: 'sans-serif' }
const measureResultText = (text, bold, fontFamily) => {
  if (!resultMeasureCtx) resultMeasureCtx = document.createElement('canvas').getContext('2d')
  const family = fontFamily || resultMeasureFontSpec.family
  const font = `${bold ? 600 : 400} ${resultMeasureFontSpec.size}px ${family}`
  if (font !== resultMeasureFont) { resultMeasureCtx.font = font; resultMeasureFont = font }
  return resultMeasureCtx.measureText(text == null ? '' : String(text)).width
}

// 用户手动拖拽过的列（按索引），自动测量不再覆盖
const resultManualCols = ref(new Set())

// ========== 列宽的**唯一一条公式** ==========
// 自动测量（新查询/换列后）、双击表头右缘、右键「列宽自适应」三条路径全部走它。
// 以前自适应那条单独留着一份实现（旧的 +42 预算 + 800 上限 + 50 行采样），
// 于是"双击自适应"得到的宽度和"默认宽度"对不上，看着像没生效。
const RESULT_SAMPLE_ROWS = 30

/** 测量用的字体必须与表格真实字体一致（字号曾被写死 12px，比实际的 13px 小一号） */
const syncResultFontSpec = (wrap) => {
  const tableEl = wrap ? wrap.querySelector('table') : null
  const cs = tableEl ? getComputedStyle(tableEl) : null
  const fontFamily = cs ? cs.fontFamily : 'sans-serif'
  const fontSize = cs ? (parseFloat(cs.fontSize) || 13) : 13
  if (fontSize !== resultMeasureFontSpec.size || fontFamily !== resultMeasureFontSpec.family) {
    resultMeasureFontSpec = { size: fontSize, family: fontFamily }
    resultMeasureFont = ''
  }
  return fontFamily
}

/** 一列「正好放得下」的宽度：表头按最大值、内容按 **P95**，取大者
 *  （一行里的超长值不该把整列撑到上限、把别的列挤出屏幕） */
const RESULT_CONTENT_PERCENTILE = 0.95
const naturalResultColWidth = (col, fontFamily, rows) => {
  const headerW = measureResultText(col, true, fontFamily) + RESULT_HEADER_EXTRA
  const widths = []
  for (const row of rows) {
    const v = row[col]
    widths.push(measureResultText(v == null ? 'NULL' : String(v), false, fontFamily))
  }
  let cellW = 0
  if (widths.length) {
    widths.sort((a, b) => a - b)
    const idx = Math.min(widths.length - 1, Math.floor(widths.length * RESULT_CONTENT_PERCENTILE))
    cellW = widths[idx]
  }
  const need = Math.max(headerW, cellW + RESULT_CELL_EXTRA)
  return Math.max(MIN_RESULT_COL_WIDTH, Math.min(MAX_RESULT_COL_WIDTH, Math.ceil(need)))
}

// 智能列宽：clamp(表头与前 30 行内容的真实文本宽 + 内边距, MIN, MAX)；不刻意撑满容器，右边留白
const measureResultColumns = () => {
  const wrap = resultTableWrapRef.value
  const cols = result.value?.columns || []
  const count = cols.length
  if (!wrap || !count) return
  const fontFamily = syncResultFontSpec(wrap)
  const sample = (result.value?.rows || []).slice(0, RESULT_SAMPLE_ROWS)

  // 与双击 / 右键「列宽自适应」共用同一个 naturalResultColWidth：默认宽度与自适应宽度必然相等
  const natural = cols.map((col) => naturalResultColWidth(col, fontFamily, sample))

  // 列宽只取内容自然宽度（手动拖过 / 右键自适应的列保持不动），
  // 不再为「撑满容器」而放大列 —— 字段少时表格就窄一些，右边留白
  const next = {}
  cols.forEach((c, i) => {
    next[i] = Math.round(resultManualCols.value.has(i) ? (resultColWidths.value[i] || natural[i]) : natural[i])
  })
  resultColWidths.value = next
}
// 新查询（列发生变化）时重新测量
watch(() => (result.value?.columns || []).join('\u0001'), async () => {
  resultColWidths.value = {}
  resultManualCols.value = new Set()
  hiddenResultCols.value = new Set()
  if ((result.value?.rows || []).length) {
    await nextTick()
    measureResultColumns()
  }
})
// 字段显示/隐藏变化后重新按可见列测量宽度
watch(() => resultVisibleCols.value.map(c => c.idx).join(','), () => {
  nextTick(() => {
    if ((result.value?.rows || []).length) measureResultColumns()
    // 列集合变了（显隐 / 换位）→ 各列宽随之变，横向窗口必须跟着重算，否则会停在旧切片上
    syncResultColWindow()
  })
})
// 列宽变了 → 窗口边界跟着挪（测量完成、拖宽松手、双击自适应、重置列宽都会替换整个对象）
// flush: 'post' —— 等 DOM 更新完再读 scrollLeft，浏览器在布局后可能已把它夹到新范围内；
// 拖宽期间本对象是逐帧整体替换的，这里就逐帧算一次 —— 窗口没变会立刻 return，几乎零开销。
watch(resultColWidths, () => syncResultColWindow(), { flush: 'post' })

// ========== 结果表格虚拟滚动：仅渲染可视区行，大幅减少 DOM 与内存 ==========
// 行高由设置页「结果表格行高」驱动。**必须**与 CSS（.data-table td 的 height/line-height）
// 同源：这里是虚拟滚动占位行的换算基准，两边不等就会让滚动定位与"到底"判定都漂。
const VT_ROW_H = computed(() => editorSettings.gridRowHeight || 26)
const VT_BUFFER = 12
const vtStart = ref(0)
const vtEnd = ref(0)
const vtGapTop = ref(0)
const vtGapBottom = ref(0)
const vtVisibleRows = computed(() => {
  const rows = result.value?.rows || []
  return rows.slice(vtStart.value, vtEnd.value)
})
// 上一次算窗口时的滚动位置：交给 rowWindow 判断「这一跳跨了多少行」，跳得远就多渲染前方几行
let vtLastScroll = 0
// ⚠️ 这里**不能**用 requestAnimationFrame 节流（老实现就是那样，症状是快速滚动时白屏）：
// rAF 回调要等下一帧才跑，浏览器会先按新的 scrollTop 把**旧内容**滚过去并画出来，下一帧才补上该出现的行。
// 拖滚动条 / PageDown 一帧就能跳几百上千像素，可视区整段落在已渲染窗口之外 → 一条空白
//（浅色主题下就是"白色闪一下"）。改成**同步**算：Vue 的更新走微任务，会在同一帧绘制之前刷完，
// 行先补好再画。（窗口没变时写 ref 是空操作 —— Vue 的 ref 会先比较值，所以慢速滚动几乎零开销。）
// ========== 结果表格列窗口化：只渲染可视区那几列（表头与 colgroup 仍全量） ==========
// 为什么横着也要窗口化：开销在**单元格总数** —— 行窗口只解决了纵向。100 列 × 40 行仍是四千格，
// 每格都带内容、对齐类与选中/悬浮判定，横向拖滚动条时就是几千次 patch（表数据那边同一个结论）。
// 为什么**表头与 `<colgroup>` 不窗口化**：
//   ① 一行而已，开销可忽略；
//   ② 列宽拖拽热区是按**表头 cellIndex** 定位的（见 resultEdgeColIdx），表头若只渲染切片，列号换算全错；
//   ③ colgroup 全量出 <col>，总宽才不会被压回去（table-layout: fixed 下少写一列宽就错一分）。
// 数据行里用左右两个占位格（col-gap + colspan）撑住被回收列的宽度，否则后面的列会左移串位。
// ⚠️ `data-gkey` 必须继续用**原始列下标 c.idx**（隐藏列会跳号，框选定位与取值都按这套坐标走），
//    所以这里切片切的是 resultVisibleCols 数组本身、而 gkey 仍取 c.idx —— 与表数据的 colLead+ci 不同。
const COL_CHUNK = 4        // 换窗粒度（列）：同块内不重建 DOM，避免横向每滚一像素就 patch 一次
const COL_BUFFER_PX = 600  // 窗口左右各多留的缓冲（像素）：拖一次滚动条的跳跃也就几百像素
const resultColLead = ref(0)
const resultColEnd = ref(0)
const resultColsSlice = computed(() => resultVisibleCols.value.slice(resultColLead.value, resultColEnd.value))
const resultColWidthOf = (c) => resultColWidths.value[c.idx] || resultDefaultColWidth(c.name)
const syncResultColWindow = () => {
  const host = resultTableWrapRef.value
  const total = resultVisibleCols.value.length
  if (!host || !total) { resultColLead.value = 0; resultColEnd.value = total; return }
  const vw = host.clientWidth || 0
  // 页签在 display:none 期间容器尺寸是 0：这时若照 0 算，窗口会被压成空窗口（切回来像"列全没了"）。
  // 干脆不动，靠 ResizeObserver 与 dc-tab-change 的重算兜回来。
  if (!vw) return
  const cols = resultVisibleCols.value
  const left = host.scrollLeft - COL_BUFFER_PX
  const right = host.scrollLeft + vw + COL_BUFFER_PX
  let start = 0
  let x = 0
  while (start < total && x + resultColWidthOf(cols[start]) <= left) { x += resultColWidthOf(cols[start]); start++ }
  let acc = x
  let end = start
  while (end < total && acc < right) { acc += resultColWidthOf(cols[end]); end++ }
  end = Math.min(total, end + 1)  // 多留一列：右侧还有余量时不会立刻露白
  // 块化吸附：同块内不换窗，横向滚动不会每像素重建 DOM；窗口没变则直接 return（不写 ref＝整表不重建）
  const s0 = Math.max(0, Math.floor(start / COL_CHUNK) * COL_CHUNK)
  const e0 = Math.min(total, Math.ceil(end / COL_CHUNK) * COL_CHUNK)
  if (s0 === resultColLead.value && e0 === resultColEnd.value) return
  resultColLead.value = s0
  resultColEnd.value = e0
}
// 吸顶浮起感：滚动量 > 0 时表头下沿投一道很轻的影（规则见 styles/index.css 的 .head-stuck）。
// 阈值留 2px 死区，免得 1px 的抖动让影子闪烁。
const headStuck = ref(false)
const onResultTableScroll = () => {
  const wrap = resultTableWrapRef.value
  const total = (result.value?.rows || []).length
  if (!wrap || !total) return
  headStuck.value = (wrap.scrollTop || 0) > 2
  const s = wrap.scrollTop
  const { start: first, end: last } = rowWindow({
    scrollTop: s,
    clientHeight: wrap.clientHeight || 1,
    rowH: VT_ROW_H.value,
    total,
    prevScrollTop: vtLastScroll,
    buffer: VT_BUFFER
  })
  vtLastScroll = s
  vtStart.value = first
  vtEnd.value = last
  vtGapTop.value = first * VT_ROW_H.value
  vtGapBottom.value = (total - last) * VT_ROW_H.value
  // 横向的同款：一个 scroll 事件里顺带把"该显示哪几列"也同步算掉（同样不能放到下一帧 ——
  // 放到下一帧就会出现"该补的列还没补上"的空窗，理由见上面那段 rAF 注释）
  syncResultColWindow()
  // 发生过滚动：下一次 mousemove 即便指针没动也要重判一次热区（鼠标底下那行/那列已被回收）
  resultScrolledSinceMove = true
  // 但滚动过程中先别真去判（那要读 rect = 强制布局，每帧一次就发涩）—— 见 markResultScrolling
  markResultScrolling()
}
// 行高改了：已渲染的上下占位行是按旧行高算的，按当前滚动位置重算一次（否则会跳一下）
watch(VT_ROW_H, () => { nextTick(() => onResultTableScroll()) })
// 切页签后重新解析"谁在滚动"并重算可视窗口。
// 为什么必须做：页签在 display:none 期间容器尺寸是 0 —— 那时解析出的滚动容器与可视窗口
// 都是按 0 尺寸算的（甚至可能缓存成外层容器），切回来若不重来一遍，就可能一直读错容器的
// scrollTop，窗口永不更新，表现就是「表格像卡死了」。MainView 在切换后立即广播一次、
// 80ms 后再补一次（应付布局尚未稳定），这里跟着重解析一次即可。
const onTabChangeResync = () => { onResultTableScroll() }
onMounted(() => window.addEventListener('dc-tab-change', onTabChangeResync))
onBeforeUnmount(() => window.removeEventListener('dc-tab-change', onTabChangeResync))
// 新结果集（行数变化）时回到顶部并初始化可视区间
watch(() => (result.value?.rows || []).length, () => {
  const wrap = resultTableWrapRef.value
  if (wrap) wrap.scrollTop = 0
  // 复位"上次滚动位置"：换了结果集要按新位置重新判断跳跃距离，
  // 否则会拿上一页滚到底的位置算出巨额缓冲（一次渲染上千行）
  vtLastScroll = 0
  const n = result.value?.rows?.length || 0
  vtStart.value = 0
  vtEnd.value = Math.min(n, 100)
  vtGapTop.value = 0
  vtGapBottom.value = (n - vtEnd.value) * VT_ROW_H.value
  clearResultRowSelection()
  resultActiveCell.value = null
  // 排序下推：重跑出来的结果本身就是库排好的序，表头箭头要留着（sortPushing 期间不清）
  if (!sortPushing) resultSortKeys.value = []
  // 快照原始行序：取消排序（第三次点击）时还原
  unsortedRows.value = (result.value?.rows || []).slice()
  nextTick(() => onResultTableScroll())
})
// 结果区显示时初始化可视区间
watch(resultVisible, (v) => {
  if (v) nextTick(() => onResultTableScroll())
})
// 结果容器尺寸变化（拖拽分栏等）时重算可视区间
let vtObserver = null
watch(() => resultTableWrapRef.value, (wrap) => {
  if (vtObserver) { vtObserver.disconnect(); vtObserver = null }
  if (!wrap) return
  vtObserver = new ResizeObserver(() => onResultTableScroll())
  vtObserver.observe(wrap)
})
onBeforeUnmount(() => {
  if (resultMoveRaf) cancelAnimationFrame(resultMoveRaf)
  if (vtObserver) { vtObserver.disconnect(); vtObserver = null }
})

// 列宽拖拽热区：只在**表头**上判定，且热区很窄（Excel / DataGrip 同款）。
// 之前在数据格上也按 ±8~10px 判定，窄列两侧热区几乎盖满整格，
// 鼠标"放进单元格里"就会变成左右箭头，和普通单元格（手型）不一致
// 贴右缘多少像素算"要调列宽"。7px → 边界两侧共 14px 的带子，比原来的 ±5 好抓；
// 再大就会侵入窄列（60px 的列里两条边界就占掉近一半，鼠标放中间也变箭头）。
const RESULT_EDGE_GAP = 7
const resultEdgeColIdx = (e) => {
  const cell = e.target.closest('th')
  if (!cell || !cell.closest('table')) return -1
  const rect = cell.getBoundingClientRect()
  const x = e.clientX
  const vis = resultVisibleCols.value
  const lead = cell.cellIndex - RESULT_LEAD // 可见列位置
  // 判定带子**随列宽缩窄**：原先写死 ±7px，60px 的窄列上两条中线各占 14px，
  // 鼠标停在格子中间也会变 ↔（用户反馈："没放到竖线上 有的列头 也显示 ↔"）。
  // 现在按列宽 8% 取，上限仍是 RESULT_EDGE_GAP（7px），下限 2px（再小就抓不住）——
  // 窄列中间一定留得出手型区，宽列仍保持好抓的 ±7。
  const gap = Math.max(2, Math.min(RESULT_EDGE_GAP, Math.round(rect.width * 0.08)))
  let k = -1
  if (x >= rect.right - gap && x <= rect.right + gap) k = lead
  else if (lead - 1 >= 0 && x >= rect.left - gap && x <= rect.left + gap) k = lead - 1
  if (k < 0 || k >= vis.length) return -1
  return vis[k].idx
}
// mousemove 每帧最多处理一次，且"指针没动、期间也没滚动"时直接丢弃：
// 浏览器在滚动后会补发若干 mousemove（指针没动、坐标没变），而下面的命中判定要读
// getBoundingClientRect（**强制布局**）—— 虚拟滚动刚改完 DOM 时这一下最贵。
// 把这些没意义的事件丢掉，滚动期间就不会被它们拖住。
let resultMoveRaf = 0
let resultMoveEvent = null
let resultMoveXY = ''
let resultScrolledSinceMove = false
// 滚动中（尤其是拖滚动条 / 拖窗口边缘）先不做悬浮判定：
// applyResultTableHover 要读 getBoundingClientRect（**强制布局**），而滚动这一帧刚改过 DOM
// （行窗口、列窗口都在换），每帧一次强制布局就是"拖起来发涩"的来源。
// 停手（120ms 没有新的 scroll）后再补判一次 —— 鼠标底下的热区不会漏，滚动过程里也不白花这笔钱。
let resultScrolling = false
let resultScrollIdleTimer = 0
const markResultScrolling = () => {
  resultScrolling = true
  if (resultScrollIdleTimer) clearTimeout(resultScrollIdleTimer)
  resultScrollIdleTimer = setTimeout(() => {
    resultScrollIdleTimer = 0
    resultScrolling = false
    if (resultMoveEvent) applyResultTableHover(resultMoveEvent)
  }, 120)
}
onBeforeUnmount(() => { if (resultScrollIdleTimer) clearTimeout(resultScrollIdleTimer) })
const onResultTableMove = (e) => {
  const xy = e.clientX + ':' + e.clientY
  if (xy === resultMoveXY && !resultScrolledSinceMove) return
  resultMoveXY = xy
  resultMoveEvent = e
  if (resultMoveRaf) return
  resultMoveRaf = requestAnimationFrame(() => {
    resultMoveRaf = 0
    resultScrolledSinceMove = false
    if (resultMoveEvent) applyResultTableHover(resultMoveEvent)
  })
}
const applyResultTableHover = (e) => {
  const wrap = resultTableWrapRef.value
  if (!wrap) return
  // 滚动中直接跳过：见 markResultScrolling 的注释（读 rect 会强制布局，滚动每帧一次就是拖拽发涩的来源）。
  // 注意这里**不能**顺手把 cursor 清掉 —— 滚动期间指针多半压在滚动条上，清/设来回切反而会闪。
  if (resultScrolling) return
  if (isResultColDragging()) return
  if (resultDrag) { wrap.style.cursor = 'col-resize'; return }
  // 光标口径（用户最终口径；前两版把它改反过，这里定死）：
  //   · 列头**整格**是手型（可点：单击选列、排序图标切排序）—— 由 CSS 给，不在这里写；
  //   · 只在**列与列之间的中线**附近显示列宽调整的 ↔（离开就清掉，让 CSS 的手型露出来）。
  // 中线本身只有 1px 宽，照 1px 判定鼠标根本抓不住，所以留 ±RESULT_EDGE_GAP 的带子。
  // 真正拖起来后由 document.body 强制 ↔，与这里一致，不会有跳变。
  const cell = e.target.closest('th, td')
  if (resultLastHover && resultLastHover !== cell) resultLastHover.style.cursor = ''
  const ci = resultEdgeColIdx(e)
  if (ci >= 0 && cell) {
    cell.style.cursor = 'col-resize'
    resultLastHover = cell
  } else {
    // ⚠️ 这里必须把**当前格**的内联 cursor 也清掉：指针从列中线挪到**同一格**的中间时，
    // cell 与 resultLastHover 是同一个，上面那句"换了格子才清"不会触发 ——
    // 于是这一格会一直挂着 ↔，表现就是"有时候放到表头中间也是 ↔"、且看着没规律
    //（必须先经过这一列的中线才会复发，用户反馈）。
    if (cell && cell.style.cursor) cell.style.cursor = ''
    resultLastHover = null
  }
  wrap.style.cursor = ci >= 0 ? 'col-resize' : ''
}
const onResultTableLeave = () => {
  if (resultTableWrapRef.value) {
    if (!resultDrag) resultTableWrapRef.value.style.cursor = ''
    if (resultLastHover) { resultLastHover.style.cursor = ''; resultLastHover = null }
  }
}
const onResultTableDown = (e) => {
  if (e.button !== 0) return
  const ci = resultEdgeColIdx(e)
  if (ci < 0) {
    // 在数据格上按下 = 开始「单元格区域」这块选区：先清掉行/列选择。
    // Shift+按下 = 扩展已有区域（由框选模块处理），保留当前选区，这里不清
    if (!e.shiftKey && e.target && e.target.closest && e.target.closest('td[data-gkey]')) focusResultCells()
    return
  }
  e.preventDefault()
  const wrap = resultTableWrapRef.value
  // 首次拖拽前完成测量，避免列宽跳动
  if (!Object.keys(resultColWidths.value).length) measureResultColumns()
  const startW = resultColWidths.value[ci] || resultDefaultColWidth((result.value?.columns || [])[ci])
  // 同 TableDataView：**不再创建竖直参考线**。列宽实时跟随光标，已经足够说明拖动结果，
  // 再叠一根蓝线只会喧宾夺主（两处一起去掉，保持一致）。
  resultDrag = { ci, startW, startX: e.clientX, lastX: e.clientX }
  // 拖拽一开始就标记为「用户手动列」，后续自动测量不再覆盖（避免松手后被测量打回自然宽度）
  resultManualCols.value = new Set(resultManualCols.value).add(ci)
  document.body.style.cursor = 'col-resize'
  document.body.style.userSelect = 'none'
  if (wrap) wrap.classList.add('col-resizing')
  document.addEventListener('mousemove', onResultDragMove)
  document.addEventListener('mouseup', onResultDragEnd)
}
const onResultDragMove = (e) => {
  if (!resultDrag) return
  resultDrag.lastX = e.clientX
  // 实时应用列宽：列跟随光标变化，松手即最终值（不再回落到原始宽度）
  const liveW = Math.max(8, Math.round(resultDrag.startW + (e.clientX - resultDrag.startX)))
  resultColWidths.value = { ...resultColWidths.value, [resultDrag.ci]: liveW }
}
const onResultDragEnd = () => {
  if (resultDrag) {
    const finalW = Math.max(8, Math.round(resultDrag.startW + (resultDrag.lastX - resultDrag.startX)))
    resultColWidths.value = { ...resultColWidths.value, [resultDrag.ci]: finalW }
    resultManualCols.value = new Set(resultManualCols.value).add(resultDrag.ci)
  }
  resultDrag = null
  resultLastResizeAt = Date.now()
  resultColResizing.value = false
  document.body.style.cursor = ''
  document.body.style.userSelect = ''
  const wrap = resultTableWrapRef.value
  if (wrap) {
    wrap.classList.remove('col-resizing')
    wrap.style.cursor = ''
    if (resultLastHover) { resultLastHover.style.cursor = ''; resultLastHover = null }
  }
  document.removeEventListener('mousemove', onResultDragMove)
  document.removeEventListener('mouseup', onResultDragEnd)
}
onBeforeUnmount(() => { onResultDragEnd() })

// 框选区域复制完成（Ctrl+C 由框选模块自己的 copy 事件处理，这里只负责提示）
const onGridCopied = ({ rows, cols, header }) => {
  ElMessage.success(`已复制选区（${rows} 行 × ${cols} 列${header ? '，含列名' : ''}）`)
}

// 结果表格框选复制（类 Excel）：排除列宽拖拽边缘与表头（表头留给拖拽换列）
const gridSel = useExcelSelection({
  container: resultTableWrapRef,
  // 无修饰键拖动 = 新起一块区域；Shift+点击/拖动 = 扩展已有区域（模块内部先处理，见 onDown）
  shouldStart: (e) => !e.shiftKey && !e.target.closest('th') && resultEdgeColIdx(e) < 0,
  // 复制按数据取值（NULL 记为空串）：窗口化渲染下跨屏大选区也能完整复制
  valueAt: (r, c) => {
    if (r === 0) return (result.value?.columns || [])[c] || ''
    const row = (result.value?.rows || [])[r - 1]
    const name = (result.value?.columns || [])[c]
    if (!row || name === undefined) return ''
    return row[name] == null ? '' : String(row[name])
  },
  // 复制完成 → 按场景提示
  onCopied: onGridCopied
})
// 框选存在时不再单独画活动单元格描边，否则屏幕上会同时出现「两块选区」
const hasResultGridSelection = computed(() => !!gridSel?.range?.value)
/** 「当前没有行 / 列 / 框选」——活动单元格描边的前提条件（收成一个布尔，别让每格读 .size） */
const noResultBulkSelection = computed(() =>
  !resultSelectedSet.value.size && !selectedCols.value.size && !hasResultGridSelection.value)
// 三类选区（行 / 列 / 单元格框选）只能同时存在一块：框选区域一出现就清掉行、列选中。
// 否则「行选中」和「框选」会各自画各自的边线，看起来像碎成好几块
// （典型症状：全选若干行后又在某一行拖出一个小框，那一行会套一个额外的框）
watch(() => gridSel?.range?.value, (r) => {
  if (!r) return
  if (resultSelectedSet.value.size) resultSelectedSet.value = new Set()
  if (headerSelected.value) headerSelected.value = false
  if (selectedCols.value.size) clearColSelect()
})

// 点击结果表以外的界面 → 取消当前选中（活动单元格描边 / 选中列；框选由框选模块自己清）
const onDocClearResultPick = (e) => {
  const t = e.target
  if (!t || !t.closest) return
  if (t.closest('.grid-ctx-menu, .el-popper')) return // 菜单 / 弹层内部不处理
  // 只有落在「单元格 / 表头」上才算表格内点击（交给表格自己的逻辑切换选区）；
  // 滚动容器的空白处（表格右侧、下方留白）算外部 → 取消选中
  if (t.closest('.data-table-wrap') && t.closest('th, td')) return
  if (resultActiveCell.value) resultActiveCell.value = null
  if (selectedCols.value.size) clearColSelect()
  // 点结果表以外的界面：整块选中状态一起消失。
  // 例外只有「操作栏上的交互控件」——按钮 / 下拉 / 复选 / 分页，它们要用当前选择
  // （导出、列显示、分页、收起…），其余位置（标题空白、页脚空白、输入框…）一律取消
  if ((resultSelectedSet.value.size || headerSelected.value) &&
      !t.closest('button, .el-button, .el-dropdown, .el-checkbox, .el-radio, .el-switch, .el-pagination')) {
    clearResultRowSelection()
  }
}
document.addEventListener('mousedown', onDocClearResultPick)
onBeforeUnmount(() => document.removeEventListener('mousedown', onDocClearResultPick))

// ========== 结果表：行多选 ==========
const resultSelectedSet = ref(new Set())
// 行选择锚点：null = 无，-1 = 标题行，>=0 = 结果行下标
const resultLastAnchor = ref(null)
const headerSelected = ref(false) // 标题行是否也被选中（点/拖左侧行号列最上面那格）
const toggleResultRow = (idx) => {
  const s = new Set(resultSelectedSet.value)
  if (s.has(idx)) s.delete(idx); else s.add(idx)
  resultSelectedSet.value = s
}
const onResultRowClick = (idx, e) => {
  if (e.shiftKey && resultLastAnchor.value != null) {
    // Shift 连选：只做扩展，**锚点保持不动** ——
    // 否则第二次 Shift+点会以「上一次点到的那行」为起点（1~8 后再点 9 会变成 8~9）
    // 连选可能从标题行(-1)开始，交给 selectResultRowRange（它会正确设置 headerSelected）
    selectResultRowRange(resultLastAnchor.value, idx)
    return
  }
  if (e.ctrlKey || e.metaKey) {
    // 加减选也算「重新选数据行」：标题行的高亮要一起撤掉
    headerSelected.value = false
    toggleResultRow(idx)
  } else {
    // 单击选中数据行：标题行不能还亮着（否则看着像两块选区）
    headerSelected.value = false
    resultSelectedSet.value = new Set([idx])
  }
  resultLastAnchor.value = idx
}

// ========== 结果表：行号列按住拖动连选多行（Excel 行头）==========
let resRowDrag = null
// a/b 为结果行下标：-1 表示标题行
const selectResultRowRange = (a, b) => {
  const n = result.value?.rows?.length || 0
  const lo = Math.min(a, b)
  const hi = Math.max(a, b)
  headerSelected.value = lo <= -1 // 范围含标题行 → 标题行一起选中
  const i1 = Math.max(0, lo)
  const i2 = Math.min(n - 1, hi)
  // 拖选时增量增删（只碰区间两端变化的那几行）：每帧重建整段 Set 并替换 ref，
  // 会让所有读过它的单元格（可视区上千格）每帧重渲染一次。
  // 区间状态挂在本次拖拽对象上，每轮拖拽都是新对象，不会串到上一次的区间。
  const drag = resRowDrag
  if (drag && drag.lo != null && drag.count === n) {
    const s = resultSelectedSet.value
    for (let i = drag.lo; i < i1; i++) s.delete(i)
    for (let i = Math.max(i2 + 1, drag.lo); i <= drag.hi; i++) s.delete(i)
    for (let i = i1; i <= i2; i++) s.add(i)
    drag.lo = i1
    drag.hi = i2
    drag.count = n
    return
  }
  const s = new Set()
  for (let i = i1; i <= i2; i++) s.add(i)
  resultSelectedSet.value = s
  if (drag) { drag.lo = i1; drag.hi = i2; drag.count = n }
}
// 左上角（原全选复选框位置）= 标题行的行头：单击选中标题行，按住往下拖连选数据行
const onResultHeaderRowDown = (e) => {
  if (e.button !== 0) return // 右键交给 contextmenu 处理，别当成左键单击去打散选中
  if (gridSel && gridSel.suppressClick()) return
  focusResultRows()
  if (e.ctrlKey || e.metaKey) {
    headerSelected.value = !headerSelected.value
    resultLastAnchor.value = -1
    return
  }
  if (e.shiftKey && resultLastAnchor.value != null) {
    selectResultRowRange(resultLastAnchor.value, -1)
  } else {
    headerSelected.value = true
    resultSelectedSet.value = new Set()
    resultLastAnchor.value = -1
    resRowDrag = { anchor: -1, last: -1 }
    document.addEventListener('mousemove', onResultRowNumDragMove)
    document.addEventListener('mouseup', onResultRowNumDragEnd, { once: true })
  }
  if (resultTableWrapRef.value?.focus) resultTableWrapRef.value.focus({ preventScroll: true })
}
/**
 * 框选区域是否盖到标题行（第 0 行）。
 *
 * selEdges 只依赖这个布尔值，**不能让它直接读 range 对象**：
 * 框选拖动/自动滚动时 paint() 每帧都会重绘，range 的新旧值一旦参与依赖，
 * selEdges 就会每帧重算并返回新对象，进而把可视区上千个单元格全部重渲染一次。
 * 布尔值在「没变」时不会传播（Vue 的 computed 值稳定性），所以这里挡得住。
 */
const rangeCoversHeader = computed(() => {
  const r = gridSel?.range?.value
  return !!r && r.r1 === 0
})

// 行/列选中的「外沿」：连续选中的行段、列段只给首尾两端加边线，整块合起来是一个框
// （与单元格框选同一套观感），中间不画内部线
const selEdges = computed(() => {
  const n = result.value?.rows?.length || 0
  const rowTop = new Set()
  const rowBottom = new Set()
  // 标题行算「同一块选区的一部分」的两种情况：点/拖标题行行头选中它，
  // 或者框选区域覆盖到了第 0 行（Shift+点表头就会这样）——
  // 两种都要让首行数据的上边线让给标题行，否则会画出上下两条线、看着像两块
  const headOn = headerSelected.value || rangeCoversHeader.value
  // 只扫「当前真正渲染出来的那一段」：结果集可能上万行，全表扫描每次重绘都要走一遍，
  // 拖选/滚动时按帧重算就是白烧 CPU（扫窗口 ±1 行是为了让首尾行能读到相邻行）
  const from = Math.max(0, vtStart.value - 1)
  const to = Math.min(n, Math.max(vtEnd.value + 1, from + 1))
  for (let i = from; i < to; i++) {
    if (!resultSelectedSet.value.has(i)) continue
    // 上方相邻为「标题行（也选中）」时，首行的上边线让给标题行
    if (i === 0 ? !headOn : !resultSelectedSet.value.has(i - 1)) rowTop.add(i)
    if (i === n - 1 || !resultSelectedSet.value.has(i + 1)) rowBottom.add(i)
  }
  const cols = resultVisibleCols.value
  const colLeft = new Set()
  const colRight = new Set()
  let prevOn = false
  cols.forEach((c, i) => {
    const on = selectedCols.value.has(c.name)
    if (on && !prevOn) colLeft.add(c.name)
    if (!on && prevOn) colRight.add(cols[i - 1].name)
    prevOn = on
  })
  if (prevOn && cols.length) colRight.add(cols[cols.length - 1].name)
  // 标题行被选中：上边线永远在它自己身上；下边线只在「紧邻的首个数据行没被选中」时收口
  const headerBottom = headOn && !resultSelectedSet.value.has(0)
  return { rowTop, rowBottom, colLeft, colRight, headerBottom }
})
// 列选中时，只在「最后一行」收底边（中间行不封口）
const lastResultRowIdx = computed(() => (result.value?.rows?.length || 0) - 1)

// ===== 结果表也只有一块选中区域：三类选择互斥（行 / 列 / 单元格框选）=====
const clearResultRowSelection = () => {
  if (resultSelectedSet.value.size) resultSelectedSet.value = new Set()
  if (headerSelected.value) headerSelected.value = false
}
const clearResultColSelection = () => { if (selectedCols.value.size) clearColSelect() }
const clearResultGridRange = () => { if (gridSel && gridSel.hasSelection()) gridSel.clearRange() }
// 选中行 / 列：同时清掉活动单元格 —— 任何时候都只能有一块选区
const focusResultRows = () => { clearResultColSelection(); clearResultGridRange(); resultActiveCell.value = null }
const focusResultCols = () => { clearResultRowSelection(); clearResultGridRange(); resultActiveCell.value = null }
const focusResultCells = () => { clearResultRowSelection(); clearResultColSelection() }

const onResultRowNumDown = (idx, e) => {
  if (e.button !== 0) return // 右键交给 contextmenu 处理，别当成左键单击去打散选中
  if (gridSel && gridSel.suppressClick()) return
  focusResultRows()
  const prevAnchor = resultLastAnchor.value
  onResultRowClick(idx, e) // 复用：Shift 连选 / Ctrl 切换 / 单击单选
  if (resultTableWrapRef.value?.focus) resultTableWrapRef.value.focus({ preventScroll: true })
  if (e.ctrlKey || e.metaKey) return // Ctrl 单击是加减选，不进入拖拽
  resRowDrag = { anchor: e.shiftKey && prevAnchor != null ? prevAnchor : idx }
  document.addEventListener('mousemove', onResultRowNumDragMove)
  document.addEventListener('mouseup', onResultRowNumDragEnd, { once: true })
}
let resRowDragRaf = 0
let resRowDragMoved = false
const onResultRowNumDragMove = (e) => {
  if (!resRowDrag) return
  resRowDragPoint = { x: e.clientX, y: e.clientY }
  resRowDragMoved = true
  // 自动滚动的调度每次都走：它到边缘才开始循环、离开边缘就停，重新贴回边缘要能再被唤醒
  if (!resRowScrollRaf) resRowScrollRaf = requestAnimationFrame(resRowAutoScroll)
  if (resRowDragRaf) return
  // 合并到一帧：mousemove 可能远高于刷新率，而 elementFromPoint 会强制同步布局
  resRowDragRaf = requestAnimationFrame(() => {
    resRowDragRaf = 0
    if (resRowDrag) extendResultRowDragTo(resRowDragPoint.x, resRowDragPoint.y)
  })
}
// 指针下的行 → 从锚点连选到该行；指针拖出表格（拖到编辑器/分页栏）时按首/末行处理
const extendResultRowDragTo = (x, y) => {
  if (!resRowDrag) return
  const n = result.value?.rows?.length || 0
  if (!n) return
  const el = document.elementFromPoint(x, y)
  const tr = el && el.closest ? el.closest('tr[data-rid]') : null
  const rid = tr ? tr.getAttribute('data-rid') : null
  let idx = rid == null ? -1 : Number(rid) // 结果表的 data-rid 就是行下标
  if (!Number.isFinite(idx) || idx < 0 || idx >= n) {
    const host = resultTableWrapRef.value
    if (!host) return
    const rect = host.getBoundingClientRect()
    if (y >= rect.bottom) idx = n - 1
    else if (y <= rect.top) idx = 0
  }
  if (idx < 0 || idx === resRowDrag.last) return
  resRowDrag.last = idx
  selectResultRowRange(resRowDrag.anchor, idx)
}
// 拖到结果表上下边缘附近时自动滚动，长结果集也能一路拖到底
let resRowScrollRaf = 0
let resRowDragPoint = { x: 0, y: 0 }
const resRowAutoScroll = () => {
  resRowScrollRaf = 0
  if (!resRowDrag) return
  const host = resultTableWrapRef.value
  if (!host) return
  const rect = host.getBoundingClientRect()
  const EDGE = 26
  let dy = 0
  if (resRowDragPoint.y < rect.top + EDGE) dy = -1
  else if (resRowDragPoint.y > rect.bottom - EDGE) dy = 1
  if (!dy) return
  host.scrollTop += dy * 24
  extendResultRowDragTo(resRowDragPoint.x, resRowDragPoint.y)
  resRowScrollRaf = requestAnimationFrame(resRowAutoScroll)
}
const onResultRowNumDragEnd = () => {
  // 松手时补上还没落到选区里的最后一帧（拖得快时鼠标先松开、帧还没跑）
  if (resRowDragRaf) {
    cancelAnimationFrame(resRowDragRaf)
    resRowDragRaf = 0
    if (resRowDrag && resRowDragMoved) extendResultRowDragTo(resRowDragPoint.x, resRowDragPoint.y)
  }
  resRowDrag = null
  resRowDragMoved = false
  if (resRowScrollRaf) { cancelAnimationFrame(resRowScrollRaf); resRowScrollRaf = 0 }
  document.removeEventListener('mousemove', onResultRowNumDragMove)
}
onBeforeUnmount(onResultRowNumDragEnd)

// ========== 结果表：列拖拽排序（鼠标事件实现，避免原生 drag 在 sticky 表头上的卡顿） ==========
let resultColDragState = null // { fromIdx, startX, startY, moved, sourceEl, overEl, toIdx }
const RESULT_DRAG_THRESHOLD = 5
const isResultColDragging = () => !!(resultColDragState && resultColDragState.moved)
const onResultColDragStart = (ci, e) => {
  if (e.button !== 0) return
  // Shift+点击表头 = 扩展「单元格区域」（含标题行），交给框选模块，别切到列选中
  if (e.shiftKey && gridSel && gridSel.hasSelection()) return
  if (resultEdgeColIdx(e) >= 0) return // 靠近列右缘交给列宽拖拽
  // 直接拖动 = 连选多列（Excel 表头行为）；Alt+拖动 = 调整列顺序
  if (!e.altKey) { onResColSelectDown(ci, e); return }
  resultColDragState = { fromIdx: ci, startX: e.clientX, startY: e.clientY, moved: false, sourceEl: e.currentTarget, overEl: null, toIdx: -1 }
  document.addEventListener('mousemove', onResultColDragMoveDoc)
  document.addEventListener('mouseup', onResultColDragEndDoc)
}
const onResultColDragMoveDoc = (e) => {
  const st = resultColDragState
  if (!st) return
  if (!st.moved) {
    if (Math.abs(e.clientX - st.startX) < RESULT_DRAG_THRESHOLD && Math.abs(e.clientY - st.startY) < RESULT_DRAG_THRESHOLD) return
    st.moved = true
    if (st.sourceEl) st.sourceEl.classList.add('col-dragging')
    document.body.style.cursor = 'grabbing'
  }
  const el = document.elementFromPoint(e.clientX, e.clientY)
  const th = el && el.closest ? el.closest('th') : null
  if (st.overEl && st.overEl !== th) { st.overEl.classList.remove('col-drag-over'); st.overEl = null }
  const gk = th && th.getAttribute ? th.getAttribute('data-gkey') : null
  if (th && gk && gk.startsWith('0:')) {
    const toIdx = Number(gk.slice(2))
    st.toIdx = toIdx
    if (toIdx !== st.fromIdx) { th.classList.add('col-drag-over'); st.overEl = th }
  }
  e.preventDefault()
}
const onResultColDragEndDoc = () => {
  const st = resultColDragState
  if (!st) return
  if (st.overEl) st.overEl.classList.remove('col-drag-over')
  if (st.sourceEl) st.sourceEl.classList.remove('col-dragging')
  if (st.moved) {
    document.body.style.cursor = ''
    if (st.toIdx >= 0 && st.toIdx !== st.fromIdx) reorderResultColumns(st.fromIdx, st.toIdx)
  }
  resultColDragState = null
  resultLastDragAt = Date.now()
  document.removeEventListener('mousemove', onResultColDragMoveDoc)
  document.removeEventListener('mouseup', onResultColDragEndDoc)
}
const reorderResultColumns = (from, to) => {
  const r = result.value
  if (!r || !r.columns) return
  const oldCols = [...r.columns]
  const vis = [...resultVisibleCols.value] // [{ name, idx }]，idx 为原下标
  const fromPos = vis.findIndex(c => c.idx === from)
  const toPos = vis.findIndex(c => c.idx === to)
  if (fromPos < 0 || toPos < 0 || fromPos === toPos) return
  const moved = vis.splice(fromPos, 1)[0]
  vis.splice(toPos, 0, moved)
  // 生成新的整列顺序：隐藏列保持原位，可见槽位按新顺序填充
  const hidden = oldCols.map(n => hiddenResultCols.value.has(n))
  const order = [] // 新位置 -> 旧下标
  let vi = 0
  oldCols.forEach((n, i) => { order.push(hidden[i] ? i : vis[vi++].idx) })
  const newCols = order.map(i => oldCols[i])
  // 用下标置换重映射列宽与「手动列」标记，跟随列移动（对重名列也安全）
  const oldW = { ...resultColWidths.value }
  const newW = {}
  const newManual = new Set()
  order.forEach((oldIdx, newIdx) => {
    if (oldW[oldIdx] != null) newW[newIdx] = oldW[oldIdx]
    if (resultManualCols.value.has(oldIdx)) newManual.add(newIdx)
  })
  result.value = { ...r, columns: newCols }
  resultColWidths.value = newW
  resultManualCols.value = newManual
}

// ========== 结果表：列宽双击右缘自适应 ==========
// 它算出来的就是「默认宽度」：和自动测量共用 naturalResultColWidth，两条路不可能再各算一个值。
// （历史差异：这里以前是 +42 的旧预算、上限 800、采样 50 行 —— 所以双击完跟默认宽度不一样。）
// 按内容自适应列宽（右键菜单「列宽自适应」与双击表头右缘共用）
const autoFitResultCol = (ci) => {
  const wrap = resultTableWrapRef.value
  const col = (result.value?.columns || [])[ci]
  if (!wrap || !col) return
  const fontFamily = syncResultFontSpec(wrap)
  const rows = (result.value?.rows || []).slice(0, RESULT_SAMPLE_ROWS)
  const w = naturalResultColWidth(col, fontFamily, rows)
  resultColWidths.value = { ...resultColWidths.value, [ci]: w }
  resultManualCols.value = new Set(resultManualCols.value).add(ci)
}
// 选中多列时一起自适应
const autoFitSelectedResultCols = () => {
  for (const c of resultVisibleCols.value) {
    if (selectedCols.value.has(c.name)) autoFitResultCol(c.idx)
  }
}
const onResultHeaderDblClick = (e, ci) => {
  const rect = e.currentTarget.getBoundingClientRect()
  if (e.clientX < rect.right - 12) return // 只有双击右缘才自适应，避免误触
  autoFitResultCol(ci)
}

// ========== 结果表：活动单元格 + 键盘导航（类 Excel）==========
const resultActiveCell = ref(null) // { rowIdx, col }
const onResultCellClick = (rowIdx, col) => {
  // 左键点单元格 = 离开「选中列」上下文，回到单元格上下文（否则右键菜单会一直是列操作）
  if (selectedCols.value.size) clearColSelect()
  resultActiveCell.value = { rowIdx, col }
  if (resultTableWrapRef.value?.focus) resultTableWrapRef.value.focus({ preventScroll: true })
}
// 可见列位置 ↔ 原始列下标（data-gkey 用的是原始下标 c.idx，隐藏列会跳号）
const resVisibleIdxOf = (name) => resultVisibleCols.value.findIndex(v => v.name === name)
const resGkeyColOf = (name) => {
  const i = resVisibleIdxOf(name)
  return i < 0 ? -1 : resultVisibleCols.value[i].idx
}
const resGkeyOf = (rowIdx, name) => {
  const c = resGkeyColOf(name)
  return (rowIdx < 0 || c < 0) ? null : { r: rowIdx + 1, c }
}
// 把活动单元格落到 (rIdx, visIdx)（rIdx 为结果行下标，visIdx 为可见列下标）
const applyResActive = (rIdx, visIdx, extend) => {
  const rows = result.value?.rows || []
  const vis = resultVisibleCols.value
  if (!rows.length || !vis.length) return
  const r = Math.max(0, Math.min(rows.length - 1, rIdx))
  const ci = Math.max(0, Math.min(vis.length - 1, visIdx))
  const from = resultActiveCell.value
  const anchorG = extend ? (gridSel.anchor() || (from ? resGkeyOf(from.rowIdx, from.col) : null)) : null
  if (extend) focusResultCells() // Shift+方向键扩出的区域也是「唯一那块选区」，清掉行/列选择
  resultActiveCell.value = { rowIdx: r, col: vis[ci].name }
  if (anchorG) gridSel.setRange(anchorG.r, anchorG.c, r + 1, vis[ci].idx)
  else gridSel.clearRange()
  ensureResultActiveVisible()
}
// 移动活动单元格：edge = 跳到数据边缘（Ctrl+方向键），extend = 扩展选区（Shift+方向键）
const moveResultActive = (dr, dc, { edge = false, extend = false } = {}) => {
  const from = resultActiveCell.value
  if (!from) return
  const rows = result.value?.rows || []
  const vis = resultVisibleCols.value
  const c0 = resVisibleIdxOf(from.col)
  if (c0 < 0) return
  let r = from.rowIdx + dr
  let c = c0 + dc
  if (edge) {
    if (dr) r = dr > 0 ? rows.length - 1 : 0
    if (dc) c = dc > 0 ? vis.length - 1 : 0
  }
  applyResActive(r, c, extend)
}
// Tab / Shift+Tab：左右移动，行末换行
const tabMoveResult = (dir) => {
  const from = resultActiveCell.value
  if (!from) return
  const vis = resultVisibleCols.value
  let c = resVisibleIdxOf(from.col) + dir
  let r = from.rowIdx
  if (c >= vis.length) { c = 0; r += 1 }
  else if (c < 0) { c = vis.length - 1; r -= 1 }
  applyResActive(r, c, false)
}
const pageRowStepResult = () => Math.max(1, Math.floor((resultTableWrapRef.value?.clientHeight || 400) / 32) - 1)
// 让活动单元格可见。列窗口化后目标列**可能还没渲染**（被回收成占位格了）——
// 那时 querySelector 必然落空，原来的写法会"按下方向键，活动格跑到屏幕外"。
// 因此补一条：先按列宽累加算出它该在的水平位置，把 scrollLeft 挪过去，下一帧窗口补上这列后再重试一次。
// retry 只给一次：万一滚不动（已在两端），也不会无限递归。
const ensureResultActiveVisible = (retry = true) => {
  nextTick(() => {
    const a = resultActiveCell.value
    const host = resultTableWrapRef.value
    if (!a || !host) return
    const ci = resGkeyColOf(a.col)
    if (ci < 0) return
    const el = host.querySelector(`[data-gkey="${(a.rowIdx + 1)}:${ci}"]`)
    if (el) { el.scrollIntoView({ block: 'nearest', inline: 'nearest' }); return }
    if (!retry) return
    const visIdx = resVisibleIdxOf(a.col)
    if (visIdx < 0) return
    const cols = resultVisibleCols.value
    let x = RESULT_LEAD_COL_WIDTH
    for (let i = 0; i < visIdx; i++) x += resultColWidthOf(cols[i])
    const colW = resultColWidthOf(cols[visIdx])
    if (x < host.scrollLeft) host.scrollLeft = Math.max(0, x)
    else if (x + colW > host.scrollLeft + host.clientWidth) host.scrollLeft = x + colW - host.clientWidth
    syncResultColWindow()
    nextTick(() => ensureResultActiveVisible(false))
  })
}
const onResultKeyDown = (e) => {
  if (!rootRef.value) return
  const active = document.activeElement
  if (active && active.closest && active.closest('input, textarea, .el-select, .el-dropdown, .monaco-editor')) return
  // Ctrl/Cmd+A：全选结果行（右键菜单里的「全选」已移除，改走快捷键）
  if ((e.ctrlKey || e.metaKey) && (e.key === 'a' || e.key === 'A')) {
    const inRoot = rootRef.value.contains(active)
    const onBodyVisible = active === document.body && rootRef.value.getClientRects().length > 0
    if (!inRoot && !onBodyVisible) return
    if (!resultVisible.value) return
    e.preventDefault()
    focusResultRows()
    headerSelected.value = false // 全选的是数据行，标题行不跟着亮
    const n = result.value?.rows?.length || 0
    resultSelectedSet.value = n ? new Set(Array.from({ length: n }, (_, i) => i)) : new Set()
    return
  }
  if (!rootRef.value.contains(active)) return
  // Esc：清空当前这块选区（行 / 列 / 框选）
  if (e.key === 'Escape' &&
      (resultSelectedSet.value.size || headerSelected.value || selectedCols.value.size || gridSel.hasSelection())) {
    e.preventDefault()
    clearResultRowSelection()
    clearResultColSelection()
    clearResultGridRange()
    return
  }
  if (!resultVisible.value) return
  const mod = e.ctrlKey || e.metaKey
  // Ctrl+C：复制当前这块选区。主路径是浏览器派发的 copy 事件（见 onDocCopy，任何焦点下都能用）；
  // 这里只兜底 —— 个别环境不派发 copy 事件时，用 navigator.clipboard 补写一次。
  // 注意不能 preventDefault，否则会把 copy 事件本身掐掉
  if (mod && !e.shiftKey && (e.key === 'c' || e.key === 'C')) {
    const startedAt = Date.now()
    setTimeout(() => {
      if (copyEventAt >= startedAt) return          // copy 事件已经处理过
      if (gridSel && gridSel.hasSelection()) return // 框选模块自己会处理
      if (inEditableFocus()) return
      const text = selectionAsTsv()
      if (text) writeClipboard(text, copyHint())
    }, 0)
    return
  }
  if (!resultActiveCell.value) return
  // 方向键：Shift 扩展选区，Ctrl 跳到数据边缘，两者可叠加
  if (e.key.startsWith('Arrow')) {
    e.preventDefault()
    const dr = e.key === 'ArrowUp' ? -1 : e.key === 'ArrowDown' ? 1 : 0
    const dc = e.key === 'ArrowLeft' ? -1 : e.key === 'ArrowRight' ? 1 : 0
    moveResultActive(dr, dc, { edge: mod, extend: e.shiftKey })
    return
  }
  // Home / End / PageUp / PageDown
  if (e.key === 'Home' || e.key === 'End' || e.key === 'PageUp' || e.key === 'PageDown') {
    e.preventDefault()
    const vis = resultVisibleCols.value
    const rows = result.value?.rows || []
    const cur = resultActiveCell.value.rowIdx
    if (e.key === 'Home') applyResActive(mod ? 0 : cur, 0, e.shiftKey)
    else if (e.key === 'End') applyResActive(mod ? rows.length - 1 : cur, vis.length - 1, e.shiftKey)
    else moveResultActive(e.key === 'PageDown' ? pageRowStepResult() : -pageRowStepResult(), 0, { extend: e.shiftKey })
    return
  }
  // Tab / Shift+Tab：左右移动，行末换行
  if (e.key === 'Tab') {
    e.preventDefault()
    tabMoveResult(e.shiftKey ? -1 : 1)
  }
}

// ========== 结果表：右键菜单 ==========
const resCtx = ref({ visible: false, x: 0, y: 0, items: [], rowIdx: -1, col: '' })
const resCtxSub = ref(null)
let resCtxFrom = 'cell' // 右键来源，决定菜单给「列 / 行 / 区域 / 单元格」哪一套
const closeResCtx = () => { resCtx.value = { ...resCtx.value, visible: false }; resCtxSub.value = null }
const closeResCtxSub = () => { resCtxSub.value = null }
// 二级子菜单：悬停带 sub 的项时在其右侧弹出
const onResCtxItemHover = (item, i, e) => {
  if (!item.sub || !item.sub.length) { closeResCtxSub(); return }
  const el = e && e.currentTarget
  if (!el) return
  const menuEl = el.closest('.grid-ctx-menu')
  const menuRect = menuEl ? menuEl.getBoundingClientRect() : { left: 0, right: 0, top: 0 }
  const itemRect = el.getBoundingClientRect()
  resCtxSub.value = { parentIndex: i, items: item.sub, x: menuRect.right + 2, y: itemRect.top, menuLeft: menuRect.left }
  nextTick(() => {
    const subEl = document.querySelector('.grid-ctx-sub')
    if (!subEl || !resCtxSub.value) return
    const r = subEl.getBoundingClientRect()
    let x = resCtxSub.value.x
    let y = resCtxSub.value.y
    if (x + r.width > window.innerWidth - 4) x = Math.max(4, resCtxSub.value.menuLeft - r.width - 2)
    if (y + r.height > window.innerHeight - 4) y = Math.max(4, window.innerHeight - r.height - 4)
    resCtxSub.value = { ...resCtxSub.value, x, y }
  })
}
const writeClipboard = (text, msg) => {
  if (!text) return
  const done = () => { if (msg) ElMessage.success(msg) }
  // 降级：非安全上下文（http 且非 localhost）里 navigator.clipboard 不可用，
  // 用临时 textarea + execCommand 兜底，保证「复制」在哪都能用
  const fallback = () => {
    try {
      const ta = document.createElement('textarea')
      ta.value = text
      ta.setAttribute('readonly', '')
      ta.style.cssText = 'position:fixed;left:-9999px;top:0;opacity:0'
      document.body.appendChild(ta)
      ta.select()
      const ok = document.execCommand('copy')
      document.body.removeChild(ta)
      if (ok) done()
      else if (msg) ElMessage.error(t('sqlq.copyFailed'))
    } catch { if (msg) ElMessage.error(t('sqlq.copyFailed')) }
  }
  if (navigator.clipboard?.writeText) navigator.clipboard.writeText(text).then(done).catch(fallback)
  else fallback()
}
const onResultGridContextMenu = (e) => { e.preventDefault(); openResCtx(e.clientX, e.clientY, -1, '', 'grid') }
const onResultHeaderContextMenu = (e, col) => { e.preventDefault(); openResCtx(e.clientX, e.clientY, -1, col, 'header') }
const onResultRowContextMenu = (e, rowIdx) => { e.preventDefault(); openResCtx(e.clientX, e.clientY, rowIdx, '', 'row') }
const onResultContextMenu = (e, rowIdx, col) => { e.preventDefault(); openResCtx(e.clientX, e.clientY, rowIdx, col, 'cell') }

// ========== 行详情：双击 / 右键行号查看整行字段明细（复用单元格详情弹窗） ==========
// ===== 单元格快捷编辑：双击数据格（或右键「编辑此单元格」）→ 改值 → 生成 UPDATE 回填编辑器 =====
// **不执行**，回填后由用户确认再跑（配合写操作影响行预览双保险）。
// 更新哪张表：单表查询直接用 FROM 的表；JOIN 结果列出 FROM/JOIN 的全部表让用户挑
// （列归属只有用户知道，工具不猜）。WHERE：行里有名为 id 的列按主键定位；
// 否则用「其余全部列」拼 AND 条件（NULL → IS NULL），总是精确命中本行，安全但可能较长。
const quickEditTablesOf = () => {
  const text = lastExecSql || sql.value || ''
  if (!text) return []
  const tables = []
  // 允许中文/日文等非 ASCII 标识符，否则中文表名进不了「编辑目标表」下拉。
  const re = /\b(?:from|join)\s+[`"']?([\p{L}_][\p{L}\p{N}_$]*(?:\.[\p{L}_][\p{L}\p{N}_$]*)?)/giu
  let m
  while ((m = re.exec(text))) {
    if (!tables.includes(m[1])) tables.push(m[1])
  }
  return tables
}
// 内联编辑态：{ rowIdx, col, value, initial }
const resEditing = ref(null)
// 多表（JOIN）时「这次改的是哪张表」：底栏下拉里选，默认第一张 —— 不再弹窗打断输入
const resEditTablePick = ref('')
const resEditTables = computed(() => {
  void result.value // 结果换了要重算（SQL 是普通变量，靠 result 触发）
  return quickEditTablesOf()
})
const resEditTable = computed(() => resEditTablePick.value || resEditTables.value[0] || '')
// ⚠️ 这里**不能** watch(resEditTables)：watch 即使不 immediate，创建时也会跑一次 getter
// （Vue 内部 oldValue = effect.run()），而 getter 会读 `lastExecSql` —— 那个变量在文件后面
// 才声明，setup 期间读它就是 TDZ ReferenceError，整个查询页签直接挂掉（连 Monaco 都不出来）。
// 改为「第一次真的要编辑时再落默认值」：见 ensureResEditTable()。
const ensureResEditTable = () => {
  const list = resEditTables.value
  if (!resEditTablePick.value || !list.includes(resEditTablePick.value)) resEditTablePick.value = list[0] || ''
  return resEditTablePick.value
}
// 编辑框里的文本 → 提交值。空串 = NULL；"null" 也当 NULL（与旧弹窗一致）；
// 其余保持**字符串原样**（不按列类型强转：结果集没有类型信息，且字符串在各方言里
// 由数据库自己隐式转换 —— 强转反而会把 '00123' 这种前导零吃掉）
const parseResCellValue = (raw) => {
  const s = String(raw == null ? '' : raw)
  if (s === '') return null
  if (/^\s*null\s*$/i.test(s)) return null
  return s
}
const resGroupOf = (rowIdx) => pendingEdits.value.find(g => g.rowIdx === rowIdx)
// 该格是否已改（用于给单元格加底色，和「查看数据」页签的已修改标记一致）
const isResCellEdited = (rowIdx, col) => {
  const g = resGroupOf(rowIdx)
  return !!(g && g.changes && col in g.changes)
}
// 改一个格：值写回行数据（立即看到），同时记进该行的改动组（提交时一条 UPDATE）
const setResCellChange = (rowIdx, col, raw) => {
  const row = result.value?.rows?.[rowIdx]
  const table = resEditTable.value
  if (!row || !table) return false
  const v = parseResCellValue(raw)
  const before = row[col] === undefined ? null : row[col]
  let g = resGroupOf(rowIdx)
  if (!g) {
    if (v === before) return false
    // original 必须在动 row 之前拍快照：WHERE 要用「改之前的原值」定位
    g = { rowIdx, table, changes: {}, original: { ...row }, snapshot: result.value, rowsRef: result.value?.rows }
    pendingEdits.value.push(g)
  }
  row[col] = v
  if (v === g.original[col]) delete g.changes[col]
  else g.changes[col] = v
  if (!Object.keys(g.changes).length) pendingEdits.value = pendingEdits.value.filter(x => x !== g)
  return true
}
// 双击（或右键「编辑此单元格」）：就在格子里编辑，不再弹窗
const startResEdit = (rowIdx, col, event) => {
  const row = result.value?.rows?.[rowIdx]
  if (!row) return
  if (!ensureResEditTable()) { ElMessage.warning(t('sqlq.cellEditNoTable')); return }
  resultActiveCell.value = { rowIdx, col }
  const raw = row[col]
  resEditing.value = { rowIdx, col, value: raw == null ? '' : String(raw), initial: raw == null ? '' : String(raw) }
  nextTick(() => {
    // 取输入框走当前格子里那个（ref 在 v-for 里只会记最后一个，不能用来聚焦）
    const fromCell = event && event.target && event.target.querySelector ? event.target.querySelector('.cell-input') : null
    const input = fromCell || (resultTableWrapRef.value ? resultTableWrapRef.value.querySelector('input.cell-input') : null)
    if (input) { input.focus(); input.select() }
  })
}
// move: Enter/Tab 提交后顺带移动活动格（Excel 习惯）；点别处（blur）只提交不移动
const confirmResEdit = (move) => {
  const e = resEditing.value
  if (!e) return
  resEditing.value = null
  if (e.value !== e.initial) setResCellChange(e.rowIdx, e.col, e.value)
  if (move) moveResultActive(move.dr, move.dc)
}
const cancelResEdit = () => { resEditing.value = null }
// 从 Excel 粘贴：TSV，多行多列从当前活动格开始铺开；每格都记进缓冲，最后一次性提交。
// 焦点在编辑框里时不接管（让浏览器把单格文本粘进输入框）。
const onResPaste = (e) => {
  if (resEditing.value) return
  const text = e.clipboardData ? e.clipboardData.getData('text/plain') : ''
  if (!text) return
  const rows = result.value?.rows || []
  const vis0 = resultVisibleCols.value
  // 还没点过格子就粘贴：默认从第一行第一列开始，不要求先点一下
  const a = resultActiveCell.value || (vis0.length ? { rowIdx: 0, col: vis0[0].name } : null)
  if (!rows.length || !a) return
  if (!ensureResEditTable()) { ElMessage.warning(t('sqlq.cellEditNoTable')); return }
  e.preventDefault()
  const block = String(text).replace(/\r\n?/g, '\n').replace(/\n+$/, '').split('\n').map(line => line.split('\t'))
  const vis = resultVisibleCols.value
  const c0 = resVisibleIdxOf(a.col)
  if (c0 < 0) return
  let n = 0
  for (let ri = 0; ri < block.length; ri++) {
    const row = rows[a.rowIdx + ri]
    if (!row) break
    for (let ci = 0; ci < block[ri].length; ci++) {
      const vc = vis[c0 + ci]
      if (!vc) break
      if (setResCellChange(a.rowIdx + ri, vc.name, block[ri][ci])) n++
    }
  }
  ElMessage.success(n ? t('sqlq.pastedCells', { n }) : t('sqlq.pastedSame'))
}

// ===== 编辑缓冲与提交（结果集直接编辑）=====
// 快照守卫：编辑期间翻页/新查询/重排过（rows 数组被换掉）⇒ 行号不可信，提交直接拒绝。
const pendingEdits = ref([])
const editsBusy = ref(false)
// 底栏显示「N 行 / M 处」
const pendingEditCells = computed(() =>
  pendingEdits.value.reduce((n, g) => n + Object.keys(g.changes || {}).length, 0))
// 放弃：把行数据恢复成 original（只清缓冲会让界面留着"没提交的假值"）
const discardEdits = () => {
  for (const g of pendingEdits.value) {
    const row = result.value?.rows?.[g.rowIdx]
    if (!row) continue
    for (const [col, v] of Object.entries(g.original || {})) row[col] = v
  }
  pendingEdits.value = []
  resEditing.value = null
}
// 一行的 WHERE：用「本次没改动的列」原值拼 AND（NULL → IS NULL），保证只命中这一行
// （改过的列不能进 WHERE，否则用新值去匹配旧数据）。
// 以前优先拿名为 id 的列当主键，但 JOIN / 子查询里 id 可能是别名的、或不唯一，
// 生成 UPDATE ... WHERE id=? 会误更新多行 —— 结果集没有列元数据，不能猜主键。
const resWhereOf = (g) => {
  const keys = Object.keys(g.original || {})
  const pick = (list) => list
    .map(k => g.original[k] == null ? `${resIdent(k)} IS NULL` : `${resIdent(k)} = ${resSqlVal(g.original[k])}`)
    .join('\n  AND ')
  const rest = keys.filter(k => !(k in (g.changes || {})))
  const parts = rest.length ? pick(rest) : pick(keys)
  return parts
}
const commitEdits = async () => {
  // 这里以前是 `if (editsBusy || !pendingEdits.length) return`：上一次提交还没回来（按钮在转圈）
  // 时再点，界面上**什么都不发生、也没有任何提示** —— 真机反馈的「点提交没反应」就有这一种。
  if (editsBusy.value) { ElMessage.info(t('sqlq.editBusy')); return }
  if (!pendingEdits.value.length) return
  // 整段都进 try：生成 UPDATE（resWhereOf / resIdent / resSqlVal）以前在 try 之外，
  // 那里一旦抛错就是「未捕获的 Promise 异常」—— 控制台有红字，界面上一点提示都没有。
  editsBusy.value = true
  try {
    // 只读连接 / 生产保护：点击那一刻就拦下并弹右上角通知（与用户管理、表单同一闸门），
    // 不然只读数据源上点「提交修改」毫无反应 —— 后端拦了但这里把失败吞得无声无息
    await loadProtectProd()
    if (!guardConnWrite(connForGuard.value, t('sqlq.commitEdits'))) return
    const first = pendingEdits.value[0]
    if (!first || result.value !== first.snapshot || result.value?.rows !== first.rowsRef) {
      ElMessage.warning(t('sqlq.editsStale'))
      pendingEdits.value = []
      return
    }
    const connId = selectedConnId.value || props.conn.id
    const db = selectedSchema.value
      ? `${selectedDatabase.value}.${selectedSchema.value}`
      : selectedDatabase.value || undefined
    // 每行一条 UPDATE（同一行的多列合成一条 SET），一次批量下发 ⇒ 一次提交多条
    const sqlText = pendingEdits.value
      .map(g => {
        const sets = Object.entries(g.changes || {}).map(([col, v]) => `${resIdent(col)} = ${resSqlVal(v)}`).join(', ')
        const where = resWhereOf(g)
        if (!sets || !where) return ''
        return `UPDATE ${resIdent(g.table)}\nSET ${sets}\nWHERE ${where};`
      })
      .filter(Boolean)
      .join('\n')
    if (!sqlText) { ElMessage.warning(t('sqlq.cellEditNoWhere')); return }
    execId.value = 'e_' + Date.now() + '_' + Math.random().toString(36).slice(2, 8)
    const b = await executeSqlBatch(connId, sqlText, db, execId.value, null, undefined, uiSession)
    const results = (b && Array.isArray(b.results)) ? b.results : []
    // 「服务端没回结果」以前会被当成成功（results 空 ⇒ failed 找不到 ⇒ 弹「已更新 0 行」）
    if (!results.length) { notifyActionError(t('sqlq.editsNoResult')); return }
    const failed = results.find(r => !r.success)
    if (failed) { notifyActionError(failed.message || t('ai.runFailed'), 'sqlq.commitFailed'); return }
    // 成功：新值早已写回行数据（编辑时就地更新），这里只清空缓冲
    pendingEdits.value = []
    const affected = results.reduce((m, r) => m + (r.affectedRows || 0), 0)
    if (!affected) {
      // 语句过了但一行没动（被别处改过 / WHERE 不匹配）：说清楚，别报「已更新 0 行」糊弄过去
      ElMessage.warning(t('sqlq.editsNoRow'))
    } else {
      ElMessage.success(t('sqlq.editsCommitted', { n: affected })
        + (txMode.value ? ' ' + t('sqlq.rememberCommit') : ''))
    }
  } catch (e) {
    notifyActionError(e?.message || t('ai.runFailed'), 'sqlq.commitFailed')
  } finally {
    editsBusy.value = false
  }
}

// ===== 事务模式 =====
// begin → 后端关掉编辑器会话（亲和泳道）的 autocommit，之后的写语句都挂在事务里；
// 提交/回滚 → 收尾并交回 autocommit。全 agent 数据源通用（宿主走 JDBC 标准接口）。
const txMode = ref(false)
const txDirty = ref(false)
const txBusy = ref(false)
// 会话事务只有 agent(JDBC 宿主)链路支持；SQLite 走内核原生驱动（tx 端点会明确返回不支持）
// —— 这类类型直接不显示事务按钮。computed 惰性求值，引用后面声明的 connType 没问题。
const supportsTx = computed(() => {
  const kind = String(connType.value || '').toLowerCase()
  return !isNoSql.value && kind !== 'sqlite'
})
// 事务动作要带「与执行查询相同的库」：后端据此解析同一目标（影子连接等），泳道才对得上
const txDatabaseOf = () => selectedSchema.value
  ? `${selectedDatabase.value}.${selectedSchema.value}`
  : selectedDatabase.value || ''
const txEnd = async (action) => {
  if (txBusy.value || !txMode.value) return
  const connId = selectedConnId.value || props.conn.id
  txBusy.value = true
  try {
    const r = await txControl(connId, action, txDatabaseOf(), uiSession)
    if (r && r.success) {
      txMode.value = false
      txDirty.value = false
      ElMessage.success(action === 'commit' ? t('sqlq.txCommitted') : t('sqlq.txRolledBack'))
    } else {
      notifyActionError((r && r.message) || t('sqlq.txFail'), 'sqlq.txActionFailed')
    }
  } catch (e) {
    notifyActionError(e?.message || t('sqlq.txFail'), 'sqlq.txActionFailed')
  } finally {
    txBusy.value = false
  }
}
const txCommit = () => txEnd('commit')
const txRollback = () => txEnd('rollback')
const toggleTxMode = async () => {
  if (txBusy.value) return
  const connId = selectedConnId.value || props.conn.id
  txBusy.value = true
  try {
    if (txMode.value) {
      // 关闭事务模式：挂着未提交事务先回滚，不留一个悬着的事务占着连接
      if (txDirty.value) {
        try { await txControl(connId, 'rollback', txDatabaseOf(), uiSession) } catch { /* 连接可能已断 */ }
      }
      txMode.value = false
      txDirty.value = false
      ElMessage.success(t('sqlq.txOff'))
    } else {
      const r = await txControl(connId, 'begin', txDatabaseOf(), uiSession)
      if (r && r.success) {
        txMode.value = true
        ElMessage.success(t('sqlq.txOn'))
      } else {
        notifyActionError((r && r.message) || t('sqlq.txFail'), 'sqlq.txActionFailed')
      }
    }
  } catch (e) {
    notifyActionError(e?.message || t('sqlq.txFail'), 'sqlq.txActionFailed')
  } finally {
    txBusy.value = false
  }
}
// 切换连接：事务绑定在旧连接的会话上 —— 回滚收尾并把状态复位
//（watch 注册在 selectedConnId 声明之后 —— 注册时会立刻读 .value，放前面就是 TDZ 崩溃）

// ===== SQL 片段库：命名保存常用 SQL，双击插入（真身在后端 app_settings `sql.snippets`，
// localStorage 仅作同步缓存与旧数据迁移来源） =====
const SNIP_LS = 'dbmind_snippets'
const SNIP_BACKEND_KEY = 'sql.snippets'
let snippetsTouched = false
const snippets = ref([])
const persistSnippets = (delay = 300) => {
  snippetsTouched = true
  try { localStorage.setItem(SNIP_LS, JSON.stringify(snippets.value)) } catch { /* 本地缓存写不进不影响后端保存 */ }
  writeBackendSetting(SNIP_BACKEND_KEY, JSON.stringify(snippets.value), delay)
}
const loadSnippets = () => {
  try { snippets.value = JSON.parse(localStorage.getItem(SNIP_LS) || '[]') } catch { snippets.value = [] }
  // 后端为准：后端有值覆盖本地；后端没有则把本地旧数据迁上去
  readBackendSetting(SNIP_BACKEND_KEY).then((raw) => {
    if (snippetsTouched) return
    if (typeof raw === 'string' && raw) {
      try {
        const list = JSON.parse(raw)
        if (Array.isArray(list)) {
          snippets.value = list
          try { localStorage.setItem(SNIP_LS, JSON.stringify(list)) } catch { /* ignore */ }
        }
      } catch { /* 后端数据损坏：保留本地 */ }
    } else if (snippets.value.length) {
      writeBackendSetting(SNIP_BACKEND_KEY, JSON.stringify(snippets.value), 300)
    }
  }).catch(() => { /* 后端不可达：沿用本地 */ })
}
loadSnippets()
const saveSnippet = async () => {
  const text = (selTextOf(editorInstance) || sql.value || '').trim()
  if (!text) { ElMessage.warning(t('sqlq.snipEmpty')); return }
  // 命名弹窗的「取消」与写盘失败必须分开处理：放在同一个 try 里，写盘异常会被
  // 当成「用户取消」静默吞掉 —— 用户以为存上了，重开就没了（持久化最怕这种假成功）
  let name = ''
  try {
    const firstLine = text.split('\n').find(l => l.trim()) || ''
    const r = await ElMessageBox.prompt(firstLine.slice(0, 60), t('sqlq.snipSaveTitle'), {
      inputValue: firstLine.trim().slice(0, 30),
      inputPlaceholder: t('sqlq.snipNamePh'),
      confirmButtonText: t('common.save'),
      cancelButtonText: t('common.cancel'),
      closeOnClickModal: false
    })
    name = String(r.value || '').trim()
  } catch {
    return // 用户取消
  }
  if (!name) return
  snippets.value.unshift({ id: 's_' + Date.now(), name, sql: text, ts: Date.now() })
  if (snippets.value.length > 100) snippets.value.pop()
  try {
    persistSnippets(200)
  } catch {
    // 存储不可用 / 配额满：说清楚，别让人以为已经持久化
    ElMessage.error(t('sqlq.snipSaveFailed'))
    return
  }
  ElMessage.success(t('sqlq.snipSaved'))
}
const removeSnippet = (i) => {
  snippets.value.splice(i, 1)
  try { persistSnippets() } catch { /* 写盘失败不打扰：界面上已删，下次改动会再同步 */ }
}
/** 插入片段：编辑器有选区就替换，否则插到光标处 */
const applySnippet = (sn) => {
  const ed = editorInstance
  if (!ed) return
  const sel = ed.getSelection()
  const range = (sel && !sel.isEmpty()) ? sel : ed.getModel().getFullModelRange().setStartPosition(
    ed.getPosition().lineNumber, ed.getPosition().column
  ).setEndPosition(ed.getPosition().lineNumber, ed.getPosition().column)
  ed.executeEdits('dbmind-sql', [{ range, text: sn.sql, forceMoveMarkers: true }])
  ed.pushUndoStop()
  ed.focus()
}

const rowDetail = ref({ visible: false, title: '', text: '' })
const openRowDetail = (rowIdx) => {
  const rows = result.value?.rows || []
  const cols = result.value?.columns || []
  const row = rows[rowIdx]
  if (!row) return
  const lines = cols.map(c => {
    const v = row[c]
    // 与网格同口径：ISO 时间串的 `T` 换成空格；命中脱敏规则的列在详情里也是打码值
    // （详情只是「换个地方看同一张表」，不该成为绕开打码的旁路）
    return c + '：' + (v == null ? nullDisplay() : String(formatResCell(v, c)))
  })
  rowDetail.value = { visible: true, title: t('sqlq.rowDetailTitle', { n: rowIdx + 1 }), text: lines.join('\n') }
}

// 右键目标的行/列集合：右键落在框选区域内用选区，否则用当前单元格/行
const resCtxSelection = () => {
  const { rowIdx, col } = resCtx.value
  const allCols = result.value?.columns || []
  const allRows = result.value?.rows || []
  const visCols = resultVisibleCols.value
  const range = gridSel?.range?.value || null
  // 只有拖出「多格」的框选才算区域；单击产生的单格不算，避免盖掉显式的选中列
  const rangeHasArea = !!range && (range.r1 !== range.r2 || range.c1 !== range.c2)
  // 数据区 / 表格空白处右键：只要存在框选区域就按框选取
  // （右键落在框选外也不降级成单元格 —— 有选中就按选中给功能）
  if (rangeHasArea && (resCtxFrom === 'cell' || resCtxFrom === 'grid')) {
    const rows = []
    for (let r = Math.max(range.r1, 1); r <= range.r2; r++) {
      const row = allRows[r - 1]
      if (row) rows.push(row)
    }
    const cols = visCols.filter(c => c.idx >= range.c1 && c.idx <= range.c2).map(c => c.name)
    if (rows.length && cols.length) return { rows, cols }
  }
  // 勾选行 / 选中列 决定复制范围（Ctrl+A 全选行即「复制全部」）
  const checkedIdx = [...resultSelectedSet.value].sort((a, b) => a - b)
  const pickedCols = visCols.filter(c => selectedCols.value.has(c.name)).map(c => c.name)
  if (checkedIdx.length || pickedCols.length) {
    const rows = checkedIdx.length ? checkedIdx.map(i => allRows[i]).filter(Boolean) : allRows
    const cols = pickedCols.length ? pickedCols : visCols.map(c => c.name)
    if (rows.length && cols.length) return { rows, cols }
  }
  const row = rowIdx >= 0 ? allRows[rowIdx] : null
  return row ? { rows: [row], cols: col ? [col] : visCols.map(c => c.name) } : { rows: [], cols: [] }
}
const BACKSLASH_DIALECTS = new Set(['mysql', 'mariadb', 'clickhouse', 'doris'])
const resSqlVal = (v) => {
  if (v === null || v === undefined) return 'NULL'
  if (typeof v === 'number') return String(v)
  // boolean 不能一律 1/0：PG / Kingbase / Oracle 的 boolean 列会报类型不匹配
  if (typeof v === 'boolean') {
    return ['postgresql', 'postgres', 'pg', 'kingbase', 'opengauss'].includes(fmtDialect.value)
      ? (v ? 'TRUE' : 'FALSE') : (v ? '1' : '0')
  }
  let text = String(v)
  // MySQL / ClickHouse / Doris 默认把反斜杠当转义符；只翻倍单引号会把值悄悄改掉。
  if (BACKSLASH_DIALECTS.has(fmtDialect.value)) {
    text = text.replace(/\\/g, '\\\\')
  }
  return `'${text.replace(/'/g, "''")}'`
}

// 结果集就地编辑会自己拼 UPDATE/DELETE，标识符也必须按目标方言加引号。
const RESERVED_IDENTIFIERS = new Set([
  'ADD', 'ALL', 'ALTER', 'AND', 'AS', 'ASC', 'BETWEEN', 'BY', 'CASE', 'CHECK', 'COLUMN',
  'CREATE', 'CROSS', 'CURRENT', 'DATABASE', 'DEFAULT', 'DELETE', 'DESC', 'DISTINCT', 'DROP',
  'ELSE', 'END', 'EXISTS', 'FALSE', 'FOR', 'FOREIGN', 'FROM', 'FULL', 'GROUP', 'HAVING',
  'IN', 'INDEX', 'INNER', 'INSERT', 'INTO', 'IS', 'JOIN', 'KEY', 'LEFT', 'LIKE', 'LIMIT',
  'NOT', 'NULL', 'OFFSET', 'ON', 'OR', 'ORDER', 'OUTER', 'PRIMARY', 'REFERENCES', 'RIGHT',
  'SELECT', 'SET', 'TABLE', 'THEN', 'TRUE', 'UNION', 'UNIQUE', 'UPDATE', 'VALUES', 'WHEN',
  'WHERE', 'WITH', 'USER', 'CURRENT_USER', 'SESSION_USER', 'PROCEDURE', 'FUNCTION',
  'TRIGGER', 'VIEW', 'EXEC', 'EXECUTE', 'USE', 'SHOW', 'DESCRIBE', 'EXPLAIN', 'BEGIN',
  'LOOP', 'WHILE', 'RETURNING', 'FETCH', 'ONLY'
])
const resIdentPart = (part) => {
  if (!part) return part
  // 只放过「小写、纯 ASCII、非保留字」：Oracle / PostgreSQL 会把不带引号的大写名
  // 折叠成小写，引号才能保持原样；中文、空格、保留字一律加引号。
  const simple = /^[a-z_][a-z0-9_$]*$/.test(part)
  if (simple && !RESERVED_IDENTIFIERS.has(part.toUpperCase())) return part
  const style = quoteStyleOf(connType.value)
  if (style === 'BACKTICK') return `\`${part.replace(/`/g, '``')}\``
  if (style === 'BRACKET') return '[' + part.replace(/]/g, ']]') + ']'
  return `"${part.replace(/"/g, '""')}"`
}
const resIdent = (name) => String(name || '').split('.').map(resIdentPart).join('.')
// 当前结果集对应的那条 SQL：批量结果取当前结果段的原文，单条结果取本次实际执行的 SQL。
// 绝不能读整篇 sql.value —— 多语句脚本里「执行第二条」时它会把第一条的 FROM 当成表名。
const resultSourceSql = () => {
  const item = resultItems.value[activeResultIdx.value]
  return item && (item.segmentSql || item.res?.sql)
    || resMaskSql.value || lastExecSql || sql.value || ''
}
// 从**当前结果对应的 SQL** 猜表名，猜不到用占位符（查询结果可能来自多表 JOIN）
const guessTableName = () => {
  const s = String(resultSourceSql()).replace(/\s+/g, ' ')
  const m = /\bfrom\s+([`"[\].\w]+)/i.exec(s)
  return m ? m[1].replace(/[`"[\]]/g, '') : 'your_table'
}
// 结果集多列排序（对当前已加载的结果行做前端排序，不改动 SQL / 后端分页）
// keys 结构与表预览完全一致（见 utils/multiSort.js）：A↑①、B↓② → 先比 A 再比 B
const applyResultSort = () => {
  const rows = result.value?.rows
  if (!rows) return
  const keys = normalizeSortKeys(resultSortKeys.value)
  const cmp = makeRowComparator(keys)
  // 取消排序 = 回到载入时的原始行序（内存里留了快照）
  const next = cmp ? [...rows].sort(cmp) : unsortedRows.value.slice()
  // 原地改 rows，不换对象：结果对象被异步计数引用着（fetchCountFor 回填 totalCount），
  // 整个替换会让在途的计数写进旧对象 —— 总数就再也不显示了
  result.value.rows = next
  // 行序变化后，按索引维护的选中/活动单元格已失效，清空避免错位
  resultSelectedSet.value = new Set()
  resultActiveCell.value = null
  resultLastAnchor.value = -1
}
// 结果表表头点击排序：直接点=追加为下一级排序（多列时标序号），已排过的列循环 升→降→移出
const resultSortKeys = ref([])
// ===== 排序下推：把 ORDER BY 交给数据库（这才是"全部结果排序"）=====
// 规则很简单：**只要是单段 SELECT，就把这条 SQL 的顶层 ORDER BY 换成表头点出来的那组**
// （原来没有就追加，有 limit/offset/fetch 就插在它们前面）。不再包派生表 —— 包一层在 Oracle
// 这类方言上会因"子查询内 order by"报错，也会让执行历史/报错定位指向用户没写过的 SQL。
// 原 SQL 里已经写了 order by 也没关系：点表头排序就是要覆盖它。
// 多段语句（; 分隔）时，每个结果集本来就对应其中一条 SQL —— 排序作用于**当前显示的那一段**，
// 只重跑这一段（其余段的结果原样保留，也不会把写入语句再执行一遍）。
const SORT_IDENT_RE = /^[A-Za-z_][A-Za-z0-9_$]*$/
const sortPageOnlyTipped = ref(false)
// 排序基准 SQL：多段结果取当前段的原文，单段取上一次真正执行的那条
const sortBaseText = () => {
  const item = resultItems.value[activeResultIdx.value]
  if (item && item.segmentSql) return item.segmentSql
  return sortBaseSql
}
const canPushResultSort = () => {
  const base = stripTailSemicolon(sortBaseText())
  if (!base || isNoSql.value) return false
  if (!/^\s*(select|with)\b/i.test(base)) return false
  // 剥掉尾分号后仍有分号 = 这条本身还是多语句，往里插 ORDER BY 会插错位置
  if (base.includes(';')) return false
  if (!result.value || result.value.success === false) return false
  // 列名得能裸写进 ORDER BY（结果列名一般是合法标识符；带空格/中文的不下推）
  return normalizeSortKeys(resultSortKeys.value).every(k => SORT_IDENT_RE.test(k.col))
}
const buildSortedSql = () => applyTableSort(sortBaseText(), normalizeSortKeys(resultSortKeys.value))
// 翻页 / 改每页条数：排序已下推时必须继续带着同一条 ORDER BY 跑，否则翻过去又是没排的原始顺序
const sortPagingSql = () => (resultSortKeys.value.length && canPushResultSort() ? buildSortedSql() : '')
const applySortChoice = () => {
  if (canPushResultSort()) {
    sortPushing = true
    // 排序变了就回第 1 页：否则还是同一页的行被重排，跟没排一样
    // 取消排序（keys 已空）就传空串，走各条链路原本的"执行原 SQL"分支
    const sorted = resultSortKeys.value.length ? buildSortedSql() : ''
    const item = resultItems.value[activeResultIdx.value]
    const job = (item && item.segmentSql)
      ? loadSegment(item, 1, pageSize.value, sorted)   // 多段：只重跑当前这一段
      : runSql(1, pageSize.value, false, sorted)
    Promise.resolve(job).finally(() => { sortPushing = false })
    return
  }
  applyResultSort()
  if (!sortPageOnlyTipped.value) {
    sortPageOnlyTipped.value = true
    ElMessage.info(t('sqlq.sortPageOnly', { n: (result.value?.rows || []).length }))
  }
}
const resultSortDirOf = (name) => sortDirOf(resultSortKeys.value, name)
const resultSortNo = (name) => sortIndexOf(resultSortKeys.value, name)
const resultSortTitle = (name) => {
  const dir = resultSortDirOf(name)
  const base = dir === 'ASC' ? t('sqlq.sortAscTitle') : (dir === 'DESC' ? t('sqlq.sortDescTitle') : t('sqlq.sortNoneTitle'))
  return base + ' · ' + t('sqlq.sortMultiTip')
}
// 载入时的原始行序快照：取消排序时还原
const unsortedRows = ref([])
// ===== 结果表头的**字段注释**：单表 SELECT 时后端按方言取（MySQL/Doris 走
// information_schema、PG/Kingbase 走 pg_description、SQL Server 走 extended_properties、
// Oracle/DM 走 all_col_comments、ClickHouse 走 system.columns……），表头第二行显示。
// 只对「无 JOIN / 聚合 / 去重的单表查询」生效 —— 猜错表名的注释张冠李戴比没有更糟。
const resultColComments = ref({})
// 注释读取失败只提示一次（每个编辑器实例一次）：放在函数**之前**声明，
// 免得后来有人在模块初始化阶段就调用 loadResColumnComments 时撞上 TDZ
let colCommentWarned = false
const resComment = (name) => (result.value?.columnComments || {})[String(name).toLowerCase()] || ''
const loadResColumnComments = (execSql, connId, db) => {
  resultColComments.value = {}
  const text = String(execSql || '').replace(/\s+/g, ' ')
  const fromM = /\bfrom\s+([`"[\]\w.]+)\s*(?:;|$)/i.exec(text)
  const multi = /\bjoin\b|\bunion\b|\bgroup\s+by\b|\bdistinct\b/i.test(text)
  if (!fromM || multi) return
  const raw = fromM[1].replace(/[`"[\]]/g, '')
  const tableName = raw.split('.').pop()
  const snapshot = result.value
  getColumnComments(connId, db || '', tableName)
    .then((map) => {
      if (result.value !== snapshot || !map) return
      resultColComments.value = map
      // 原地写 columnComments，不换对象：注释请求与异步计数并发，整对象替换会让
      // 晚一步回来的计数写进旧对象 —— 大表计数慢（~1s）被注释（快）抢先替换，
      // 总数永远显示不出来（小表计数快、碰巧先到才显得"正常"）
      result.value.columnComments = map
    })
    .catch((e) => {
      // 注释读不到 ≠ 这张表没注释：不提示的话用户会去重新补一遍注释。
      // 但每条查询都弹一次太吵 —— 一次会话只提示一次，细节留在控制台。
      console.warn('[sqlq] 列注释读取失败：', tableName, e?.message || e)
      if (!colCommentWarned) {
        colCommentWarned = true
        ElMessage.warning(t('sqlq.commentLoadFailed'))
      }
    })
}
// ========== 选中整列（Excel 式）：单击表头选中整列，Ctrl/Cmd 加减选，Shift 连选一段 ==========
const selectedCols = ref(new Set())
const lastColAnchor = ref('')
const clearColSelect = () => { selectedCols.value = new Set(); lastColAnchor.value = '' }
const toggleColSelect = (name) => {
  const s = new Set(selectedCols.value)
  if (s.has(name)) s.delete(name); else s.add(name)
  selectedCols.value = s
  lastColAnchor.value = name
}
const selectSingleCol = (name) => {
  selectedCols.value = new Set([name])
  lastColAnchor.value = name
}
const selectColRange = (name) => {
  const cols = resultVisibleCols.value.map(c => c.name)
  const a = cols.indexOf(lastColAnchor.value)
  const b = cols.indexOf(name)
  if (a < 0 || b < 0) { selectSingleCol(name); return }
  selectedCols.value = new Set(cols.slice(Math.min(a, b), Math.max(a, b) + 1))
}
// 表头点击：单击选中整列、Ctrl/Cmd 加/减选、Shift 连选一段（排序改点表头右侧的按钮）
const onResultHeaderClickOrSelect = (name, e) => {
  if (Date.now() < resColSelClickUntil) return // 刚拖过连选，紧接着的这次 click 忽略
  // Shift+点击表头 = 扩展单元格区域（框选模块负责），不要再切列选中
  if (e.shiftKey && gridSel && gridSel.hasSelection()) return
  focusResultCols() // 列选择这块选区生效时，清掉行选择与框选
  if (e.ctrlKey || e.metaKey) { toggleColSelect(name); return }
  if (e.shiftKey) { selectColRange(name); return }
  selectSingleCol(name)
}

// ========== 结果表：列头拖动连选多列（Excel 表头行为）==========
let resColSelDrag = null
let resColSelClickUntil = 0
const onResColSelectDown = (ci, e) => {
  const cols = resultVisibleCols.value
  const hit = cols.find(c => c.idx === ci)
  if (!hit) return
  focusResultCols() // 拖表头连选列前先清掉行选择与框选
  // 结果表的 data-gkey 用的是原始列下标（c.idx），锚点也存 idx
  resColSelDrag = { anchor: hit.name, anchorC: hit.idx, mode: 'cols', moved: false }
  document.addEventListener('mousemove', onResColSelectMove)
  document.addEventListener('mouseup', onResColSelectEnd, { once: true })
  e.preventDefault() // 拖动时不要选中表头文字
}
const onResColSelectMove = (e) => {
  const st = resColSelDrag
  if (!st) return
  const el = document.elementFromPoint(e.clientX, e.clientY)
  if (!el || !el.closest) return
  const gkeyOf = (node) => {
    const g = node && node.getAttribute ? node.getAttribute('data-gkey') : null
    if (!g) return null
    const p = g.split(':')
    return { r: Number(p[0]), c: Number(p[1]) }
  }
  // 从表头往下拖进数据区 → 从「连选列」切成「含标题行(行0)的区域框选」
  if (st.mode === 'cols' && el.closest('td[data-gkey]')) {
    st.mode = 'cells'
    focusResultCells()
  }
  if (st.mode === 'cells') {
    const cell = el.closest('td[data-gkey]') || el.closest('th[data-gkey]')
    const g = gkeyOf(cell)
    if (!g || st.anchorC < 0) return
    st.moved = true
    gridSel.setRange(0, st.anchorC, g.r, g.c) // 锚点固定在标题行，范围自然包含列名
    e.preventDefault()
    return
  }
  // 表头内左右拖：连选多列
  const g = gkeyOf(el.closest('th[data-gkey]'))
  if (!g) return
  const cols = resultVisibleCols.value
  const a = cols.findIndex(c => c.name === st.anchor)
  const b = cols.findIndex(c => c.idx === g.c)
  if (a < 0 || b < 0) return
  st.moved = true
  selectedCols.value = new Set(cols.slice(Math.min(a, b), Math.max(a, b) + 1).map(c => c.name))
  lastColAnchor.value = st.anchor
  e.preventDefault()
}
const onResColSelectEnd = () => {
  const st = resColSelDrag
  resColSelDrag = null
  document.removeEventListener('mousemove', onResColSelectMove)
  if (st && st.moved) resColSelClickUntil = Date.now() + 250
}
onBeforeUnmount(() => {
  resColSelDrag = null
  document.removeEventListener('mousemove', onResColSelectMove)
})
const onResultHeaderClick = (name, e) => {
  if (!name) return
  if (Date.now() - resultLastResizeAt < 300) return // 拖列宽后的 click 不触发排序
  if (Date.now() - resultLastDragAt < 300) return   // 拖拽换列后的 click 不触发排序
  // 直接点箭头就是多列排序（不需要 Shift）：没排过的列追加到末尾（默认升序），
  // 已排过的列在自己位置上循环 升→降→移出，其余列不动。
  // 「A 升序 + B 降序」= 点 A（A↑①）→ 点 B（B↑②）→ 再点 B（B↓②）。
  resultSortKeys.value = toggleSortKey(resultSortKeys.value, name)
  applySortChoice()
}
// 底栏排序链胶囊：点某一项只移除那一列（后面的列自动前移，序号不会出现空号），点「取消」清空全部
const removeResultSortKey = (col) => {
  const next = resultSortKeys.value.filter(k => k.col !== col)
  if (next.length === resultSortKeys.value.length) return
  resultSortKeys.value = next
  applySortChoice()
}
const clearResultSort = () => {
  if (!resultSortKeys.value.length) return
  resultSortKeys.value = []
  applySortChoice()
}
// 当前选区的 TSV 文本（Excel 可直接粘贴）：
// 列选中 = 列名 + 该列全部已加载行；行选中 = 所选行的全部可见列；否则 = 当前单元格
// 行选中：仅当标题行也在选中范围内时，第一行输出列名
const selectionAsTsv = () => {
  const rows = result.value?.rows || []
  const vis = resultVisibleCols.value
  if (selectedCols.value.size) {
    const picked = vis.filter(c => selectedCols.value.has(c.name))
    if (!picked.length) return ''
    const lines = [picked.map(c => c.name).join('\t')]
    for (const r of rows) lines.push(picked.map(c => r[c.name] == null ? '' : String(r[c.name])).join('\t'))
    return lines.join('\n')
  }
  if (resultSelectedSet.value.size || headerSelected.value) {
    const lines = []
    // 标题行被选中 → 第一行输出列名（与「含表头」复制一致）；没选中就不带
    if (headerSelected.value) lines.push(vis.map(c => c.name).join('\t'))
    const picked = [...resultSelectedSet.value].sort((a, b) => a - b).map(i => rows[i]).filter(Boolean)
    for (const r of picked) lines.push(vis.map(c => r[c.name] == null ? '' : String(r[c.name])).join('\t'))
    return lines.join('\n')
  }
  if (resultActiveCell.value) {
    const { rowIdx, col } = resultActiveCell.value
    const row = rows[rowIdx]
    if (row) return row[col] == null ? '' : String(row[col])
  }
  return ''
}
// 右键「复制」：与 Ctrl+C 完全同一条路 —— 有框选就复制框选区域（按数据全量取值），
// 否则复制当前行/列选中的区域（表头只在选中范围内才带）
const copyLikeCtrlC = () => {
  if (gridSel && gridSel.hasSelection()) {
    const t = gridSel.copy()
    if (t) writeClipboard(t, `已复制选区（${t.split('\n').length} 行）`)
    return
  }
  const text = selectionAsTsv()
  if (!text) { ElMessage.warning(t('sqlq.nothingToCopy')); return }
  writeClipboard(text, `已复制 ${text.split('\n').length} 行`)
}
// Ctrl+C 的场景化提示：让人明确这次到底复制了什么
const copyHint = () => {
  if (selectedCols.value.size) return `已复制 ${selectedCols.value.size} 列（含列名）`
  if (resultSelectedSet.value.size) return `已复制 ${resultSelectedSet.value.size} 行${headerSelected.value ? '（含列名）' : ''}`
  if (headerSelected.value) return t('sqlq.copyColNames')
  return t('sqlq.copyCell')
}
// 焦点是否在输入类控件（含 Monaco 编辑器）里：此时复制的是用户自己的文字，别抢
const inEditableFocus = () => {
  const ae = document.activeElement
  if (!ae || ae === document.body) return false
  if (ae.closest && ae.closest('.monaco-editor')) return true
  const tag = (ae.tagName || '').toLowerCase()
  return tag === 'input' || tag === 'textarea' || ae.isContentEditable === true
}
// Ctrl+C 的主路径：浏览器派发的 copy 事件。
// 不要求焦点在表格里 —— Ctrl+A 全选后焦点常在 body，只挂在 keydown 上会「按了没反应」
let copyEventAt = 0
const onDocCopy = (e) => {
  if (inEditableFocus()) { e.stopImmediatePropagation(); return } // 编辑器/输入框里的复制不抢
  if (gridSel && gridSel.hasSelection()) return // 框选交给框选模块（按数据全量取值）
  if (!resultVisible.value) return
  const text = selectionAsTsv()
  if (!text) return
  copyEventAt = Date.now()
  e.clipboardData.setData('text/plain', text)
  ElMessage.success(copyHint())
  e.preventDefault()
}
document.addEventListener('copy', onDocCopy)
onBeforeUnmount(() => document.removeEventListener('copy', onDocCopy))
const copyResCtx = (mode) => {
  const { rows, cols } = resCtxSelection()
  if (!rows.length || !cols.length) { ElMessage.warning(t('sqlq.nothingToCopy')); return }
  const table = guessTableName()
  const val = (r, c) => (r && r[c] != null) ? String(r[c]) : ''
  if (mode === 'csv') {
    const esc = (s) => /[",\n\r]/.test(s) ? `"${s.replace(/"/g, '""')}"` : s
    const lines = [cols.map(esc).join(',')]
    for (const r of rows) lines.push(cols.map(c => esc(val(r, c))).join(','))
    writeClipboard(lines.join('\n'), t('sqlq.copyCsv', { n: rows.length }))
    return
  }
  if (mode === 'json') {
    const obj = rows.map(r => {
      const o = {}
      for (const c of cols) o[c] = r[c] === undefined ? null : r[c]
      return o
    })
    writeClipboard(JSON.stringify(obj.length === 1 ? obj[0] : obj, null, 2), t('sqlq.copyJson', { n: rows.length }))
    return
  }
  if (mode === 'insert') {
    const text = rows.map(r => `INSERT INTO ${resIdent(table)} (${cols.map(resIdent).join(', ')}) VALUES (${cols.map(c => resSqlVal(r[c])).join(', ')});`).join('\n')
    writeClipboard(text, t('sqlq.copyInsert', { n: rows.length, table: table }))
    return
  }
  if (mode === 'update') {
    // 结果集没有主键信息，用选中列做 WHERE（请自行核对）
    const text = rows.map(r => {
      const setClause = cols.map(c => `${resIdent(c)} = ${resSqlVal(r[c])}`).join(', ')
      const whereClause = cols.map(c => `${resIdent(c)} = ${resSqlVal(r[c])}`).join(' AND ')
      return `UPDATE ${resIdent(table)} SET ${setClause} WHERE ${whereClause};`
    }).join('\n')
    writeClipboard(text, t('sqlq.copyUpdate', { n: rows.length, table: table }))
  }
}
const copyResMarkdown = () => {
  const { rows, cols } = resCtxSelection()
  if (!rows.length || !cols.length) return
  const esc = (s) => String(s).replace(/\|/g, '\\|').replace(/\r?\n/g, ' ')
  const head = `| ${cols.map(esc).join(' | ')} |`
  const sep = `| ${cols.map(() => '---').join(' | ')} |`
  const body = rows.map(r => `| ${cols.map(c => esc(r[c] == null ? '' : r[c])).join(' | ')} |`)
  writeClipboard([head, sep, ...body].join('\n'), t('sqlq.copyMarkdown', { n: rows.length }))
}
// 复制为 IN (...) 列表：把选区的值拼成 SQL 的 IN 参数，直接贴进 where。
// 原来只能「复制为 CSV」再自己补引号、逗号 —— 上百个 id 就是纯手工活，还容易漏一个引号。
// 多列时每列各出一段、段前标列名（否则贴回去分不清哪个 IN 是哪一列）。
const copyResInList = () => {
  const { rows, cols } = resCtxSelection()
  if (!rows.length || !cols.length) { ElMessage.warning(t('sqlq.nothingToCopy')); return }
  const block = (c) => {
    const items = rows.map(r => resSqlVal(r[c]))
    if (!items.length) return ''
    const body = `IN (\n${items.map(v => `  ${v}`).join(',\n')}\n)`
    return cols.length > 1 ? `-- ${c}\n${body}` : body
  }
  const text = cols.map(block).filter(Boolean).join('\n\n')
  if (!text) return
  writeClipboard(text, t('sqlq.copyInListDone', { n: rows.length }))
}
// 结果集没有主键信息，用选中列做 WHERE，复制后请自行核对
const copyResDelete = () => {
  const { rows, cols } = resCtxSelection()
  if (!rows.length || !cols.length) return
  const table = guessTableName()
  const sql = rows.map(r => `DELETE FROM ${resIdent(table)} WHERE ${cols.map(c => `${resIdent(c)} = ${resSqlVal(r[c])}`).join(' AND ')};`).join('\n')
  writeClipboard(sql, t('sqlq.copyDelete', { n: rows.length, table: table }))
}
// 复制为 SELECT：选中列逐列生成条件；单值 =，多值 IN，NULL 走 IS NULL。
// 不按行拆成多条语句 —— 多值列合并成 IN 正是用户要的「条件自行判断」。
const copyResSelect = () => {
  const { rows, cols } = resCtxSelection()
  if (!rows.length || !cols.length) { ElMessage.warning(t('sqlq.nothingToCopy')); return }
  const table = guessTableName()
  const conds = cols.map(c => {
    const hasNull = rows.some(r => r[c] === null || r[c] === undefined)
    const vals = []
    for (const r of rows) {
      const v = r[c]
      if (v === null || v === undefined) continue
      const lit = resSqlVal(v)
      if (!vals.includes(lit)) vals.push(lit)
    }
    const ident = resIdent(c)
    let cond = !vals.length ? `${ident} IS NULL`
      : vals.length === 1 ? `${ident} = ${vals[0]}`
        : `${ident} IN (${vals.join(', ')})`
    if (hasNull && vals.length) cond = `(${cond} OR ${ident} IS NULL)`
    return cond
  })
  const selectSql = `SELECT * FROM ${resIdent(table)} WHERE ${conds.join(' AND ')};`
  writeClipboard(selectSql, t('common.copied'))
}
// 复制表头（列名）：有选中的列就复制选中的，否则复制右键那一列。
// 多列用制表符分隔 —— 与 Excel 一致，粘到 Excel 里是横向多个单元格（不是一整串文本）
const copyColHeader = () => {
  const picked = resultVisibleCols.value.filter(c => selectedCols.value.has(c.name)).map(c => c.name)
  const names = picked.length ? picked : (resCtx.value.col ? [resCtx.value.col] : [])
  if (!names.length) return
  writeClipboard(names.join('\t'), names.length > 1 ? t('sqlq.copyColNamesN', { n: names.length }) : t('sqlq.copyColNameOne', { name: names[0] }))
}

const hideResultColumn = (name) => {
  if (!name) return
  if (resultVisibleCols.value.length <= 1) { ElMessage.warning(t('sqlq.keepOneCol')); return }
  hiddenResultCols.value = new Set(hiddenResultCols.value).add(name)
}
// 「隐藏列」：有选中的列就隐藏全部选中列（单选/多选都支持）；没选任何列时隐藏右键那一列
const hideResultColumnSmart = (name) => {
  const picked = resultVisibleCols.value.filter(c => selectedCols.value.has(c.name)).map(c => c.name)
  if (!picked.length) { hideResultColumn(name); return }
  if (resultVisibleCols.value.length - picked.length < 1) { ElMessage.warning(t('sqlq.keepOneCol')); return }
  hiddenResultCols.value = new Set([...hiddenResultCols.value, ...picked])
  clearColSelect()
}
const openResCtx = (x, y, rowIdx, col, from = 'cell') => {
  resCtx.value = { visible: false, x, y, items: [], rowIdx, col }
  resCtxFrom = from
  // 表头右键：该列不在选中列里时，切换为只选这一列（Excel 行为）
  // 当前是否存在「真正的选区」：框选区域（单格不算）/ 选中行 / 选中列
  const fr = gridSel?.range?.value || null
  const frameOn = !!fr && (fr.r1 !== fr.r2 || fr.c1 !== fr.c2)
  const hasSelection = frameOn || resultSelectedSet.value.size > 0 || selectedCols.value.size > 0 || headerSelected.value
  // 表头 / 行头右键**只在完全没有选中时**才把选中切过去。已有选区就保持不动，
  // 这样「选中若干行后在数据区右键」与「在行头右键」拿到的菜单完全一致（菜单由选中决定）
  if (from === 'header' && col && !hasSelection) {
    focusResultCols() // 列选择是唯一选区：清掉行选择与框选
    selectSingleCol(col)
  }
  if (from === 'row' && rowIdx >= 0 && !hasSelection) {
    focusResultRows() // 行选择是唯一选区：清掉列选择与框选
    resultSelectedSet.value = new Set([rowIdx])
    resultLastAnchor.value = rowIdx
  }
  const sel = resCtxSelection()
  if (!col && !sel.rows.length) return
  const items = []
  // 只在确有内容时插分隔线，避免菜单顶部出现孤立分隔线
  const sep = () => { if (items.length && !items[items.length - 1].sep) items.push({ sep: true }) }
  // 排序走表头点击，不再占用右键菜单
  // 复制为 ▸：各上下文共用的格式项
  const formatSub = [
    { label: 'CSV', command: 'copy-csv' },
    { label: 'JSON', command: 'copy-json' },
    { label: 'MARKDOWN', command: 'copy-markdown' },
    { label: 'IN (...)', command: 'copy-in-list' },
    { label: 'SELECT', command: 'copy-select' },
    { label: 'INSERT', command: 'copy-insert' },
    { label: 'UPDATE', command: 'copy-update' },
    { label: 'DELETE', command: 'copy-delete' }
  ]
  const selColCount = selectedCols.value.size
  const selRowCount = resultSelectedSet.value.size
  // 菜单内容由**当前选中**决定，与右键落在哪无关（选中行时，数据区与行头给的菜单必须一模一样）：
  //   框选区域 → 区域功能；选中行 → 行功能；选中列 → 列功能；
  //   完全没有选中时才看「点在哪里」：表头→列、行头→行、数据区→单元格。
  //   只选中一个单元格不算"有选区"，那时给的就是单元格功能。
  const mode = frameOn ? 'range'
    : (selRowCount || headerSelected.value) ? 'rows'
      : selColCount ? 'columns'
        : from === 'header' ? 'columns'
          : from === 'row' ? 'rows'
            : from === 'grid' ? 'range'
              : 'cell'
  // 表格空白处右键但没有任何框选 → 没东西可操作
  if (from === 'grid' && !frameOn) return

  if (mode === 'range') {
    // —— 区域操作 ——
    // 「复制」= 与 Ctrl+C 完全一致（照选中范围原样复制，表头只在选中范围内才带）
    items.push({ label: t('mdk.copy'), command: 'copy-sel', shortcut: 'Ctrl+C' })
    items.push({ label: t('sqlq.ctxCopyAs'), sub: formatSub })
  } else if (mode === 'columns') {
    // —— 列操作 ——
    items.push({ label: t('mdk.copy'), command: 'copy-sel', shortcut: 'Ctrl+C' })
    items.push({ label: t('sqlq.ctxCopyAs'), sub: formatSub })
    // 只要列名（不含数据）：贴进 SELECT / WHERE 用；选了几列就复制几列的名字
    items.push({ label: t('sqlq.ctxCopyHeader'), command: 'copy-col-header' })
    sep()
    items.push({ label: t('sqlq.ctxColFit'), command: 'col-fit' })
    items.push({ label: t('sqlq.ctxColFitAll'), command: 'col-fit-all' })
    items.push({ label: t('sqlq.ctxResetColW'), command: 'reset-colw' })
    items.push({ label: t('sqlq.ctxHideCol'), command: 'hide-col' })
    if (hiddenResultCols.value.size) items.push({ label: t('sqlq.ctxShowAllCols'), command: 'show-all-cols' })
  } else if (mode === 'rows') {
    // —— 行操作（结果表只读，没有编辑类操作） ——
    items.push({ label: t('sqlq.ctxRowDetail'), command: 'row-detail' })
    items.push({ label: t('mdk.copy'), command: 'copy-sel', shortcut: 'Ctrl+C' })
    items.push({ label: t('sqlq.ctxCopyAs'), sub: formatSub })
  } else {
    // —— 单元格操作（只放作用在这一格上的操作；行/列操作先选中行/列再右键） ——
    // 与「表数据」页签保持一致：复制 / 复制为 ▸ / 编辑，单格也能拿到 SELECT、INSERT 等格式。
    // 注意这里要自己取行：`row` 只存在于 onResultCtxItem 里，早先在 openResCtx 直接引用它
    // 会抛 ReferenceError，导致单格右键「点了没反应」。
    const cellRow = rowIdx >= 0 ? (result.value?.rows || [])[rowIdx] : null
    if (col) items.push({ label: t('mdk.copy'), command: 'copy-cell', shortcut: 'Ctrl+C' })
    items.push({ label: t('sqlq.ctxCopyAs'), sub: formatSub })
    if (col && cellRow) {
      sep()
      items.push({ label: t('sqlq.ctxCellEdit'), command: 'cell-edit' })
    }
  }
  // 全选/取消全选走 Ctrl+A 与表头复选框，不再占用右键菜单
  if (!items.length) return
  // 只有一个子项的二级菜单没必要，直接提升为一级
  const flat = items.map(it => (it.sub && it.sub.length <= 1 ? it.sub[0] : it))
  resCtx.value = { visible: true, x, y, items: flat, rowIdx, col }
  resCtxSub.value = null
  nextTick(() => {
    const el = document.querySelector('.grid-ctx-menu')
    if (el) {
      const r = el.getBoundingClientRect()
      if (r.right > window.innerWidth) resCtx.value.x = window.innerWidth - r.width - 8
      if (r.bottom > window.innerHeight) resCtx.value.y = window.innerHeight - r.height - 8
    }
  })
}
const onResultCtxItem = (item) => {
  const { rowIdx, col } = resCtx.value
  const rows = result.value?.rows || []
  const row = rowIdx >= 0 ? rows[rowIdx] : null
  const val = (r, c) => (r && r[c] != null) ? String(r[c]) : ''
  switch (item.command) {
    case 'row-detail': if (rowIdx >= 0) openRowDetail(rowIdx); break
    case 'copy-cell': if (row) writeClipboard(val(row, col), t('sqlq.copyCell')); break
    case 'cell-edit': if (row) startResEdit(rowIdx, col, { target: resultTableWrapRef.value }); break
    case 'copy-sel': copyLikeCtrlC(); break
    case 'copy-col-header': copyColHeader(); break
    case 'copy-csv': copyResCtx('csv'); break
    case 'copy-json': copyResCtx('json'); break
    case 'copy-select': copyResSelect(); break
    case 'copy-insert': copyResCtx('insert'); break
    case 'copy-update': copyResCtx('update'); break
    case 'copy-markdown': copyResMarkdown(); break
    case 'copy-in-list': copyResInList(); break
    case 'show-all-cols': showAllResultCols(); break
    case 'copy-delete': copyResDelete(); break
    case 'col-fit': {
      if (selectedCols.value.size > 1) { autoFitSelectedResultCols(); break }
      const ci = (result.value?.columns || []).indexOf(col)
      if (ci >= 0) autoFitResultCol(ci)
      break
    }
    case 'col-fit-all': {
      const cols = result.value?.columns || []
      const vis = new Set(resultVisibleCols.value.map(c => c.name))
      cols.forEach((name, i) => { if (vis.has(name)) autoFitResultCol(i) })
      break
    }
    case 'reset-colw':
      resultColWidths.value = {}
      resultManualCols.value = new Set()
      nextTick(() => measureResultColumns())
      break
    case 'hide-col': hideResultColumnSmart(col); break
  }
  closeResCtx()
}
const onDocResCtxClose = (e) => {
  const inMenu = e.target.closest && e.target.closest('.grid-ctx-menu')
  if (resCtx.value.visible && !inMenu) closeResCtx()
  if (edCtx.value.visible && !inMenu) closeEdCtx()
}
// Esc 关闭编辑器右键菜单（捕获阶段，避免先被 Monaco 内部处理掉）
const onEdCtxKeyDown = (e) => {
  if (e.key === 'Escape' && edCtx.value.visible) closeEdCtx()
}

// 连接 / 数据库 / Schema 选择
const allConnections = ref([])
const selectedConnId = ref('')
// 切换连接：事务绑定在旧连接的会话上 —— 回滚收尾并把状态复位（编辑缓冲也随连接作废）。
// 注意 watch 注册时立刻读 source 的 .value —— 必须放在声明之后，否则 setup 直接 TDZ 崩溃
watch(selectedConnId, (nv, ov) => {
  if (txMode.value && ov) {
    txControl(ov, 'rollback', txDatabaseOf(), uiSession).catch(() => {})
    txMode.value = false
    txDirty.value = false
    ElMessage.info(t('sqlq.txReset'))
  }
  // 旧连接上的在途查询必须作废：否则它的响应回来会写进新连接的界面
  queryGeneration++
  if (cancelController) cancelController.abort()
  cancelRequested.value = true
  running.value = false
  loading.value = false
  discardEdits()
})
const databases = ref([])
const selectedDatabase = ref('')
// catalog 方言（Doris）：catalog 与库拆成两个下拉。databases 存储仍是全限定名
// `catalog.库`（历史/预设/useDatabase 全都不用动），下面三个只是下拉的显示状态。
// dbCatalogs 为空 = 普通方言，库下拉直接用 databases（行为与从前完全一致）。
const dbCatalogs = ref([])
const selectedCatalog = ref('')
const selectedDbShort = ref('')
const lastDbByCatalog = ref({}) // catalog → 上次选过的库：切回来回到原位，而不是字母序第一
const dbOptions = computed(() => {
  if (!dbCatalogs.value.length) return databases.value
  const p = selectedCatalog.value + '.'
  return databases.value.filter(d => d.startsWith(p)).map(d => d.slice(p.length))
})
/** 把全限定名 selectedDatabase 同步到（可选的）双下拉显示状态 */
const syncCatalogUi = () => {
  if (!dbCatalogs.value.length) { selectedDbShort.value = selectedDatabase.value; return }
  const q = String(selectedDatabase.value || '')
  const i = q.indexOf('.')
  const cat = i > 0 ? q.slice(0, i) : ''
  if (cat && dbCatalogs.value.includes(cat)) {
    selectedCatalog.value = cat
  } else if (!selectedCatalog.value || !dbCatalogs.value.includes(selectedCatalog.value)) {
    selectedCatalog.value = dbCatalogs.value[0] || ''
  }
  const p = selectedCatalog.value + '.'
  selectedDbShort.value = q.startsWith(p) ? q.slice(p.length) : (dbOptions.value[0] || '')
  if (q.startsWith(p) && q.slice(p.length)) lastDbByCatalog.value[selectedCatalog.value] = q
}
/** 库下拉（裸名）变更 → 还原成全限定名走原有 onDbChange */
const onDbShortChange = (short) => {
  onDbChange(dbCatalogs.value.length ? selectedCatalog.value + '.' + (short || '') : (short || ''))
}
/** catalog 下拉变更：优先回到该 catalog 上次用过的库，没有才选第一个 */
const onCatalogChange = () => {
  const p = selectedCatalog.value + '.'
  if (!String(selectedDatabase.value || '').startsWith(p)) {
    const remembered = lastDbByCatalog.value[selectedCatalog.value] || ''
    if (remembered && databases.value.includes(remembered)) {
      onDbShortChange(remembered.slice(p.length))
    } else {
      onDbShortChange(dbOptions.value[0] || '')
    }
  }
}
const loadingDbs = ref(false)
const schemas = ref([])
const selectedSchema = ref('')
const loadingSchemas = ref(false)
/** 当前作用域（`库` 或 `库.模式`）：执行、AI、试跑弹窗必须用**同一个**口径。
 *  以前 AI 那几个入口写死 props.database —— 在「新建查询」这类没带库的页签里它是空串：
 *  模型拿不到任何表结构（只能瞎猜字段），后端验证也在「没选库」的会话上执行，
 *  直接回一句 `No database selected`，用户看到的就是「验证未通过，可库里明明有这张表」。 */
const dbScope = computed(() => {
  const db = selectedDatabase.value || props.database || ''
  if (!db || !selectedSchema.value) return db
  return `${db}.${selectedSchema.value}`
})
const tableNames = ref([]) // 当前库的表名缓存（用于编辑器补全）

// ========== 字段脱敏（结果表格出口） ==========
// 只打「显示」这一层：复制、导出、就地编辑拿到的仍是原文。
//
// 规则的「表」是否命中，取决于这次结果来自哪张表：
//  - 「查看表数据」那条路表名确定，钉表规则照常命中；
//  - SQL 编辑器以前**一律传空表名**，于是针对具体表的脱敏规则（设置里最常见的配法）
//    在查询结果上永远不生效 —— 表双击看得见哈希、写 SELECT * 却是明文，就是这个原因。
//  现在从**本次实际执行的 SQL** 保守解析：只有确定是单表 SELECT 才带表名，
//  JOIN / 子查询 / 多表一律留空（宁可不打码，也不能把 A 表的规则贴到 B 表列上）。
const resMaskCols = ref({}) // 列名 → 处理方式
const resMaskAes = ref({}) // AES 异步：`列\0原文` → 密文
const resMaskPending = new Set()
// 本次执行用的 SQL（在 runSql 里和 lastExecSql 一起写）。放在这里声明避免 watch
// immediate 时读到后面才声明的 lastExecSql 触发 TDZ。
const resMaskSql = ref('')

const refreshResMask = async () => {
  const cfg = await ensureMaskConfig()
  if (!cfg) {
    resMaskCols.value = {}
    return
  }
  // dbScope 有两种带点形态：catalog 方言是 `catalog.库`（规则按裸库名配 → 取后段），
  // 普通方言是 `库.schema`（规则按库名配 → 取前段）。按 selectedCatalog 区分。
  const dbRaw = dbScope.value || ''
  const dot = dbRaw.indexOf('.')
  let dbForMask = dbRaw
  if (dot > 0) {
    dbForMask = selectedCatalog.value ? dbRaw.slice(dot + 1) : dbRaw.slice(0, dot)
  }
  resMaskCols.value = gridMethods({
    connectionId: selectedConnId.value || props.conn?.id,
    database: dbForMask,
    table: singleTableOf(resMaskSql.value),
    columns: result.value?.columns || []
  }, cfg)
}

watch(
  [() => selectedConnId.value, () => dbScope.value, () => selectedCatalog.value,
   () => resMaskSql.value, () => result.value?.columns, () => result.value?.rows],
  () => { refreshResMask() },
  { immediate: true }
)

/** 命中规则时返回代换值；没命中（或 NULL）返回 null，交给原来的格式化 */
const maskedResCell = (value, column) => {
  const method = column ? resMaskCols.value[column] : ''
  if (!method || value === null || value === undefined) return null
  const text = String(value)
  if (method !== 'aes') return maskTextSync(text, method)
  const key = column + '\u0000' + text
  if (resMaskAes.value[key] !== undefined) return resMaskAes.value[key]
  if (!resMaskPending.has(key)) {
    resMaskPending.add(key)
    maskTextAsync(text, 'aes', peekMaskConfig()?.aesKey || '')
      .then((masked) => { resMaskAes.value[key] = masked })
      .catch(() => { resMaskAes.value[key] = '***' })
      .finally(() => resMaskPending.delete(key))
  }
  return '***' // 还没算完：给占位，不显示原文
}

/** 单元格展示（含悬停 title）：打码看的是它，复制/编辑仍走 row[col] 的原文 */
const formatResCell = (value, column) => {
  const masked = maskedResCell(value, column)
  if (masked !== null) return masked
  return value === null || value === undefined ? nullDisplay() : formatDbValue(value)
}

// ---- 顶栏四个下拉（连接 / catalog / 库 / schema）的宽度自适应 ----
// 名字很长时原来固定 180/130/160/140px 会把 `qj_x_dmp_yingxiao_be…` 截断，看不出选的是哪个。
// 纯 CSS 的 width: max-content 在 Element 里算不出文本宽度，所以挂载后实测（见 utils/selectAutoWidth）。
const connSelRef = ref(null)
const catalogSelRef = ref(null)
const dbSelRef = ref(null)
const schemaSelRef = ref(null)
const fitHeadSelects = () => nextTick(() => {
  // 上限刻意压在 240~280：再长就会把右边的「执行 / 格式化」那一排按钮顶走
  // 连接下拉的宽度由 ConnectionSelect 自己算（width-min / width-max），这里不再插手
  // 文字按当前值传（读 DOM 在首帧可能是空的，见 utils/selectAutoWidth）
  fitSelectWidth(catalogSelRef.value?.$el, { min: 120, max: 200, text: selectedCatalog.value || '' })
  fitSelectWidth(dbSelRef.value?.$el, { min: 140, max: 280, text: dbLabelOf(selectedDbShort.value) || '' })
  fitSelectWidth(schemaSelRef.value?.$el, { min: 120, max: 220, text: selectedSchema.value || '' })
})
watch(() => [selectedConnId.value, selectedCatalog.value, selectedDbShort.value, selectedSchema.value,
  dbOptions.value.length, dbCatalogs.value.length, schemas.value.length, editorSettings.value.fontSize],
  fitHeadSelects)
onMounted(fitHeadSelects)

// ===== 工具条单行压缩：永远一行，放不下按级把按钮收成纯图标（悬停看 title 提示） =====
// 收级次序（data-g 越小越先收）：1 保存 → 2 AI 助手 → 3 模型 → 4 历史 → 5 片段 →
// 6 格式化 → 7 事务组 → 8 执行全部；「执行」永不收（最高频）。图标保持居中。
// 用 ResizeObserver 实测，不猜断点 —— 字体、语言（中/英）、事务按钮是否在场的差异都自动适配。
const editorHeadEl = ref(null)
const HEAD_MAX_G = 10
const applyHeadLv = (lv) => {
  const head = editorHeadEl.value
  if (!head) return
  // 级数没变就别碰 DOM：classList.toggle 即使值不变也可能让 RO 再报一次尺寸，
  // 拖窗口时会自激成死循环（Server 2012 R2 上 WebView2 尤其明显）。
  if (head.dataset.lv === String(lv)) return
  head.dataset.lv = String(lv)
  head.querySelectorAll('[data-g]').forEach((el) => {
    el.classList.toggle('icon-only', Number(el.dataset.g) <= lv)
  })
}
const headOverflow = () => {
  const head = editorHeadEl.value
  if (!head) return false
  const act = head.querySelector('.head-actions')
  if (!act) return false
  // 头部右内沿 = border box 右 - 右 padding(12)；操作组最右元素越沿即溢出
  return act.getBoundingClientRect().right > head.getBoundingClientRect().right - 12 + 0.5
}
const fitHeadActions = () => {
  const head = editorHeadEl.value
  if (!head || !head.offsetParent) return
  // 二分找「放得下」的最小级数。headOverflow 对 lv 单调（lv 越大按钮越窄），
  // 最多 4 次 apply；原来从 0 逐级加到 10 要 11 次强制重排，拖窗口/点按钮时会卡死。
  let lo = 0, hi = HEAD_MAX_G
  while (lo < hi) {
    const mid = (lo + hi) >> 1
    applyHeadLv(mid)
    if (headOverflow()) lo = mid + 1
    else hi = mid
  }
  applyHeadLv(lo)
}
let headRo = null
let headFitRaf = 0
/** 拖窗口时 RO 每帧会报好几次；合并到 rAF，一帧只量一次，避免逐级重排把 UI 线程拖死 */
const scheduleHeadFit = () => {
  if (headFitRaf) return
  headFitRaf = requestAnimationFrame(() => { headFitRaf = 0; fitHeadActions() })
}
onMounted(() => {
  // 只观察容器 head 的宽度。绝不能再观察 .head-actions —— 它的宽度正是
  // applyHeadLv 改 class 后的结果，观察它 = 改内容触发自己 = 拖窗口时无限自激。
  // 内容变化（新页签/字体/按钮增减）由 dc-tab-change、fonts.ready、下面的 watch 兜底。
  headRo = new ResizeObserver(() => scheduleHeadFit())
  if (editorHeadEl.value) headRo.observe(editorHeadEl.value)
  nextTick(fitHeadActions)
  // 字体就绪后文字宽度会变（首帧用的是回退字体），再量一次
  if (document.fonts?.ready) document.fonts.ready.then(() => fitHeadActions()).catch(() => {})
})
onBeforeUnmount(() => {
  if (headRo) { headRo.disconnect(); headRo = null }
  if (headFitRaf) { cancelAnimationFrame(headFitRaf); headFitRaf = 0 }
})
// 页签切换回来（display 从 none 到可见）也要重测：隐藏期间 offsetParent 为空会跳过量测
window.addEventListener('dc-tab-change', onTabChangeFitHead)
onBeforeUnmount(() => window.removeEventListener('dc-tab-change', onTabChangeFitHead))
function onTabChangeFitHead() { nextTick(fitHeadActions) }
// 按钮集合变化（开始/停止执行、事务模式开关、AI 模型列表）都要重新量一次；
// aiModels 声明在后面（见 3578 附近），所以这条 watch 放在那边注册

const selectedConn = computed(() => allConnections.value.find(c => String(c.id) === String(selectedConnId.value)))
// 写操作闸门（只读 / 生产保护）用的连接对象：优先用**列表里最新的那条**。
// props.conn 是页签创建时的快照 —— 用户在连接弹窗里把「只读」关掉后它不会变，
// guardConnWrite 就会一直按 readOnly=true 拦人（真机反馈）。列表在收到
// dbmind-conns-changed 时会重拉（见 onMounted），这里按 id 取到的就是新对象。
const connForGuard = computed(() => selectedConn.value
  || allConnections.value.find(c => String(c.id) === String(props.conn?.id))
  || props.conn
  || {})
const connType = computed(() => selectedConn.value?.type || '')
const isNoSql = computed(() => isNoSqlType(connType.value))
// SQL 格式化方言：跟随当前连接类型自动识别（未知类型回退标准 SQL）
const fmtDialect = computed(() => connDialectOf(connType.value))
const showSchemaSelect = computed(() => schemaLevelOf(connType.value) === 'schema')
// 「库」下拉要不要画：Oracle 不画 —— 它的库就是连接里填的服务名 / PDB（换 PDB 得换连接），
// 永远只有一条，多一个下拉纯属噪音。与左侧树同一口径（标记见 types/oracle.js 的 hideDbLevel）。
const hideDbSelect = computed(() => hideDbLevelOf(connType.value))
// 连接下拉的分组（按连接目录）由 common/ConnectionSelect 内部处理，与左侧对象树同一口径

const mounted = ref(false)
const editorRef = ref(null)
// Monaco 约 2.6MB，按需加载：就绪前渲染占位，首屏不再打包它
const monacoReady = ref(false)

// 导出走异步任务，显示进度条和实时日志
const exportTask = useExportTask()
// 加载失败不能停在"加载中"（那会让人以为它一直在加载）：给出原因 + 一个出口。
// 「重新加载」= location.reload()：会把 index.html 与新的 chunk 一起重取 —— 前端刚被替换过时
// （旧 chunk 404）这是唯一有效的办法；只是偶发抖动的话，重开一个脚本页签也会重新 import
// （utils/monaco.js 不再缓存失败）。
const monacoFailed = ref(false)
const monacoError = ref('')
const reloadUi = () => { try { location.reload() } catch { } }
ensureMonaco().then(() => { monacoReady.value = true })
  .catch((e) => {
    monacoFailed.value = true
    monacoError.value = (e && e.message) ? e.message : String(e)
  })
let editorInstance = null

// ===== 语句面包屑 + 报错语句标红（多段脚本的定位能力）=====
// 每条语句的原文区间（splitSqlStatementRanges 给字符偏移，转 Monaco 位置用）
const stmtBreadcrumbs = computed(() => {
  // 切句与编号一律以**编辑器模型**的文本为准（拿不到才退回 sql.value）。
  // 两者不同源时（典型：你刚在编辑器里把第一条注释掉，而 sql 还没同步回来），
  // 顶部会显示旧条数（如"共 7 条"）而结果却有 8 个 —— 编号和结果就错位了，
  // 于是点「结果1」看起来"跳错了"（其实跳的是第一条**可执行**语句）。
  const ed = editorInstance
  const model = ed && ed.getModel ? ed.getModel() : null
  // sql.value 必须**无条件**读一次：editorInstance 不是响应式的，model.getValue()
  // 的结果 Vue 也追踪不到 —— 原来的 `model.getValue() || sql.value` 在模型非空时
  // 短路掉了 sql.value，computed 没有任何依赖，打字时永不重算，「语句1/语句2」
  // 块要等刷新才出现。编辑器输入正是通过 v-model 同步进 sql 这条路驱动的。
  const synced = sql.value
  const text = ((model && model.getValue) ? model.getValue() : '') || synced || ''
  const ranges = splitSqlStatementRanges(text)
  if (ranges.length <= 1) return []
  return ranges.map((r, i) => ({
    i: i + 1, start: r.start, end: r.end,
    firstLine: (r.text.split('\n')[0] || '').slice(0, 120)
  }))
})
// ===== 每条语句首行的绿色「▶ 执行」标记：点一下只跑那一条（用户要求） =====
// 实现：给每条语句的起始行挂 beforeContentClassName 装饰（CSS ::before 画绿色 ▶），
// 鼠标按下命中该装饰元素时，选中那条语句并走 runSql 的既有链路 ——
// 变量弹窗 / 危险 SQL 确认 / 只读拦截 / 历史记录全部照常生效，不另起一条执行通道。
let stmtGlyphDecos = []
let stmtGlyphTimer = 0
// 执行失败的语句行（红 ▶）+ 完整报错（hover 展示）：与绿色 ▶ **共用同一个标记位**，
// 错误行把 ▶ 染红而不是并排放两个图标 —— glyph 边栏只有一条 ~20px 带，并排必然重叠。
let stmtErrorLines = new Set()
let stmtErrMsg = ''
// 语句级 ▶ 的本次执行内容：非空时 getExecutableSql 直接用它（绕开选区/整段）
let stmtRunSql = null
const updateStmtGlyphs = () => {
  const ed = editorInstance
  const model = ed && ed.getModel ? ed.getModel() : null
  if (!ed || !model) return
  // SQL 还在加载（编辑器置灰）时不画：等 initialSql 注入后内容变化会再触发一次
  if (props.sqlLoading) {
    stmtGlyphDecos = ed.deltaDecorations(stmtGlyphDecos, [])
    return
  }
  const text = model.getValue() || sql.value || ''
  const decos = splitSqlStatementRanges(text).map((r) => {
    const p = model.getPositionAt(r.start)
    const isErr = stmtErrorLines.has(p.lineNumber)
    return {
      range: { startLineNumber: p.lineNumber, startColumn: 1, endLineNumber: p.lineNumber, endColumn: 1 },
      // 挂在**行号左侧的 glyph 边栏**：默认绿 ▶（可执行），报错行红 ▶（hover 看报错，点击重跑）
      options: {
        glyphMarginClassName: isErr ? 'sqlq-sql-run-glyph sqlq-sql-run-err' : 'sqlq-sql-run-glyph',
        glyphMarginHoverMessage: isErr && stmtErrMsg
          ? { value: '**SQL 执行失败**\n\n' + stmtErrMsg.replace(/\n/g, '\n\n') }
          : { value: t('sqlq.stmtRunTip') },
        stickiness: 1,
        overviewRuler: null
      }
    }
  })
  stmtGlyphDecos = ed.deltaDecorations(stmtGlyphDecos, decos)
}
// ===== 模板变量着色：青色 = 变量库里有（执行时直接用默认值不弹窗），橙色 = 库里没有（执行时会弹窗问） =====
// 用行内装饰实现（不动 tokenizer）：内容变化 350ms 防抖重算，与语句 ▶ 同一节奏。
// 变量库清单一次扫描只读一遍 localStorage，避免大脚本里逐变量重复 JSON.parse。
let tplVarDecos = []
let tplVarTimer = 0
const TPLVAR_SCAN_RE = /(?<![:@\w]):([A-Za-z_][\w$]*)/g
const updateTplVarDecos = () => {
  const ed = editorInstance
  const model = ed && ed.getModel ? ed.getModel() : null
  if (!ed || !model) return
  const text = model.getValue() || ''
  const lib = new Set(readTplVars().map((v) => String(v.name || '').toLowerCase()))
  const decos = []
  let m
  TPLVAR_SCAN_RE.lastIndex = 0
  while ((m = TPLVAR_SCAN_RE.exec(text))) {
    const p = model.getPositionAt(m.index)
    const q = model.getPositionAt(m.index + m[0].length)
    decos.push({
      range: {
        startLineNumber: p.lineNumber, startColumn: p.column,
        endLineNumber: q.lineNumber, endColumn: q.column
      },
      options: { inlineClassName: lib.has(m[1].toLowerCase()) ? 'tv-var-hit' : 'tv-var-miss' }
    })
  }
  tplVarDecos = ed.deltaDecorations(tplVarDecos, decos)
}
const scheduleTplVarDecos = () => {
  if (tplVarTimer) clearTimeout(tplVarTimer)
  tplVarTimer = setTimeout(updateTplVarDecos, 350)
}
// ===== 「执行」的目标段：四周画框（用户要求）=====
// 目的：一眼看出「执行」会跑哪一段 —— 框线与 getExecutableSql **共用同一个判定**
// （选区优先，其次 statementAtCursor），所以框住的永远就是真正会被执行的那段，
// 不会"框一段、跑另一段"。判定规则见 stmtBoxTarget 的注释。
// 实现：给目标**每一行**挂 isWholeLine 装饰（左右边线），首行补上边线、末行补下边线，
// 拼起来正好是一个框；Monaco 生成的 DOM 不带组件 scoped 属性 ⇒ 样式写在文件末尾的全局块里。
let stmtBoxDecos = []
let stmtBoxKey = ''
let stmtBoxTimer = 0
const clearStmtBox = () => {
  const ed = editorInstance
  if (ed && stmtBoxDecos.length) {
    try { ed.deltaDecorations(stmtBoxDecos, []) } catch { /* 编辑器可能已销毁 */ }
  }
  stmtBoxDecos = []
  stmtBoxKey = ''
}
/**
 * 光标**落在**的语句区间（splitSqlStatementRanges 的字符偏移区间）；没落在任何一段上返回 null。
 *
 * 判定口径（用户要求："光标不在语句上就别画框；多段 SQL 才画"）：
 *   - 单段脚本直接 null —— 只有一段时框住整篇只是噪音（与上方语句面包屑同口径），
 *     执行链路同样退回"跑整段"，行为与以前完全一致；
 *   - 偏移落在 [start, end] 内，或光标所在**行**在该段的起止行之间（行尾空白、末句分号之后仍算）；
 *   - **不再**"落到两段之间就取它前面那一段"：空行、两段之间、末尾之外都算"不在语句上"。
 *     旧规则下光标挪到空行/文末，框线仍亮着前一段，用户看到的是一条"没人看"的框（截图反馈）；
 *   - 首尾"贴边"宽容：光标与语句之间只隔**紧邻的空白**（写完 SQL 顺手回车停在末尾空行、
 *     或程序化插入后停在文首空行）时，仍算在这一段上 —— 这是最常见的"写完就执行"姿势；
 *     隔出空行就算不在语句上（见函数体里的 nearBlank）。
 */
const statementAtCursor = () => {
  const ed = editorInstance
  const model = ed && ed.getModel ? ed.getModel() : null
  if (!ed || !model) return null
  const text = model.getValue() || ''
  const ranges = splitSqlStatementRanges(text)
  if (ranges.length <= 1) return null
  const pos = ed.getPosition()
  if (!pos) return null
  const offset = model.getOffsetAt(pos)
  const hit = ranges.find((r) => {
    if (offset >= r.start && offset <= r.end) return true
    return pos.lineNumber >= model.getPositionAt(r.start).lineNumber
      && pos.lineNumber <= model.getPositionAt(r.end).lineNumber
  })
  if (hit) return hit
  // 首尾"贴边"宽容：只有**紧邻**语句的空白（允许整行空白，但不允许隔出空行）才算"还在这一段上"。
  //   - 末尾：写完 SQL 顺手回车，光标停在末尾那个空行上 —— 最常见，不能判成不在语句上；
  //   - 开头：程序化插入 SQL 后光标停在 (1,1) 而脚本前面带空行（AI 结果「插入编辑器」链路）。
  // 光标再往里走（中间隔了空行）就算不在语句上：框线消失 —— 用户要求"光标都移走了就别画框"。
  // 换行符三种都要认（\n / \r\n / 单独 \r）：CRLF 脚本（从文件导入、或外部带 CR 的内容）里
  // 模型的分隔符就是 \r\n，只认 \n 会让"贴边"判定失效 —— 末尾回车停在空行上反而没框。
  const nearBlank = (from, to) => /^[ \t]*(?:\r\n|\r|\n)?[ \t]*$/.test(text.slice(from, to))
  const tail = ranges[ranges.length - 1]
  // 语句区间是「正文」（splitSqlStatementRanges 在**分号处**切开，end 指向分号本身，不含它）。
  // 于是从 end 起算的"间隔"永远以 ';' 开头，"末尾空行贴边"这条分支从来没生效过 ——
  // 真机现象：写完最后一条 SQL 顺手回车停在末尾空行，框反而没了。贴边判定要从**分号之后**起算。
  const tailAfter = text[tail.end] === ';' ? tail.end + 1 : tail.end
  if (offset > tail.end && nearBlank(tailAfter, offset)) return tail
  const head = ranges[0]
  if (offset < head.start && nearBlank(offset, head.start)) return head
  return null
}
/**
 * 框线要覆盖的行区间（= 点「执行」会跑的那段）；null 表示**不画框**。
 *
 * 规则（用户要求："全选时框住全部的选中；光标不在语句上就不画；多段 SQL 才画"）：
 *   1. 有选区 ⇒ 框住选区覆盖的行（Ctrl+A 就是整篇）—— 选中什么就跑什么，
 *      框住的与会跑的是同一段；
 *   2. 无选区 ⇒ 框光标所在的那一段（statementAtCursor）；**不在任何一段上就不画**
 *      （空行、两段之间、末尾空白之外）；
 *   3. 单段脚本一律不画（整篇一个框没有信息量）。
 */
const stmtBoxTarget = () => {
  const ed = editorInstance
  const model = ed && ed.getModel ? ed.getModel() : null
  if (!ed || !model) return null
  // SQL 还在加载（编辑器置灰）时不画：等 initialSql 注入后内容变化会再触发一次
  if (props.sqlLoading) return null
  if (splitSqlStatementRanges(model.getValue() || '').length <= 1) return null
  const sel = ed.getSelection()
  if (sel && !sel.isEmpty()) {
    const l1 = sel.startLineNumber
    // 选区停在行首时末行其实一个字符都没选中（Ctrl+A 常见），不算进框里
    const l2 = (sel.endColumn === 1 && sel.endLineNumber > l1) ? sel.endLineNumber - 1 : sel.endLineNumber
    return { l1, l2, key: 'sel:' + l1 + ':' + l2 }
  }
  const r = statementAtCursor()
  if (!r) return null
  return {
    l1: model.getPositionAt(r.start).lineNumber,
    l2: model.getPositionAt(r.end).lineNumber,
    key: r.start + ':' + r.end
  }
}
/** 目标跨几千行时不必逐行挂装饰（重建代价实打实，观感上也只是整屏一个底色）：超限就不画 */
const STMT_BOX_MAX_LINES = 1500
const updateStmtBox = () => {
  const ed = editorInstance
  const model = ed && ed.getModel ? ed.getModel() : null
  if (!ed || !model) return
  const t = stmtBoxTarget()
  if (!t || t.l2 - t.l1 > STMT_BOX_MAX_LINES) { clearStmtBox(); return }
  // 同一段/同一选区上重复调用（打字、点选、滚动都会触发）直接返回：装饰不必要地重建会打断选区
  if (t.key === stmtBoxKey) return
  const decos = []
  for (let ln = t.l1; ln <= t.l2; ln++) {
    const cls = ['sqlq-stmt-box']
    if (ln === t.l1) cls.push('sqlq-stmt-box-first')
    if (ln === t.l2) cls.push('sqlq-stmt-box-last')
    decos.push({
      range: { startLineNumber: ln, startColumn: 1, endLineNumber: ln, endColumn: 1 },
      options: { isWholeLine: true, className: cls.join(' '), stickiness: 1, overviewRuler: null }
    })
  }
  stmtBoxDecos = ed.deltaDecorations(stmtBoxDecos, decos)
  stmtBoxKey = t.key
}
/**
 * 「执行」前的目标校验（只对**首次执行**生效；翻页沿用上次 SQL，不再判定）。
 *
 * 多段脚本、无选区、光标又不在任何语句上时**拒绝执行**：这时 getExecutableSql 会退回整篇，
 * 静默把整个脚本跑出去 —— 对写操作太危险。框线在这时也是空的（框住的才是会跑的），
 * 用户有"现在没东西可跑"的视觉预期，这里给一句话点明出口（执行全部）。
 */
const ensureRunTarget = () => {
  if (forceRunAll || stmtRunSql) return true
  const ed = editorInstance
  const model = ed && ed.getModel ? ed.getModel() : null
  if (!ed || !model) return true
  if (splitSqlStatementRanges(model.getValue() || '').length <= 1) return true
  const sel = ed.getSelection()
  if (sel && !sel.isEmpty()) return true
  if (statementAtCursor()) return true
  ElMessage.warning(t('sqlq.noStmtAtCursor'))
  return false
}
// 光标每动一次都重算代价不小（大脚本下 deltaDecorations 会打乱输入节奏），挪动时给个小延时
const scheduleStmtBox = () => {
  if (stmtBoxTimer) clearTimeout(stmtBoxTimer)
  stmtBoxTimer = setTimeout(updateStmtBox, 60)
}
const runStatementAt = (lineNumber) => {
  const ed = editorInstance
  const model = ed && ed.getModel ? ed.getModel() : null
  if (!ed || !model || running.value) return
  const hit = splitSqlStatementRanges(model.getValue() || sql.value || '')
    .map((r) => ({ r, p1: model.getPositionAt(r.start) }))
    .find((x) => x.p1.lineNumber === lineNumber)
  if (!hit) return
  // **不走选区**：以前这里把语句 setSelection 再借「选中优先」执行 —— 但选区会一直留在
  // 编辑器里（多行选区左缘顶到边栏，用户看到一条竖线，反馈"重新设计"）。改为直接把
  // 这条语句塞给本次执行（stmtRunSql 在 getExecutableSql 里最优先），编辑器不动。
  ed.revealLineInCenter(hit.p1.lineNumber)
  stmtRunSql = hit.r.text
  Promise.resolve(runSql()).finally(() => { stmtRunSql = null })
}
watch(() => props.sqlLoading, () => nextTick(() => { updateStmtGlyphs(); updateStmtBox() }))
onBeforeUnmount(() => {
  if (stmtGlyphTimer) clearTimeout(stmtGlyphTimer)
  if (stmtBoxTimer) clearTimeout(stmtBoxTimer)
  if (tplVarTimer) clearTimeout(tplVarTimer)
})
// ===== 语句条的横向滚动：永远一行，放不下出 ‹ › 箭头（用户要求） =====
const stmtStripEl = ref(null)
const stmtScroll = ref({ left: false, right: false })
const updateStmtScroll = () => {
  const el = stmtStripEl.value
  if (!el) {
    stmtScroll.value = { left: false, right: false }
    return
  }
  stmtScroll.value = {
    left: el.scrollLeft > 1,
    right: el.scrollLeft + el.clientWidth < el.scrollWidth - 1,
  }
}
const scrollStmt = (dir) => {
  const el = stmtStripEl.value
  if (el) el.scrollBy({ left: dir * 240, behavior: 'smooth' })
}
// 语句数量变化 / 窗口宽度变化都要重算两端箭头的显隐
watch(stmtBreadcrumbs, () => nextTick(updateStmtScroll))
const onStmtResize = () => updateStmtScroll()
onMounted(() => window.addEventListener('resize', onStmtResize))
onBeforeUnmount(() => window.removeEventListener('resize', onStmtResize))
const gotoStatement = (s) => {
  const ed = editorInstance
  const model = ed && ed.getModel()
  if (!ed || !model) return
  // 偏移量必须以**编辑器模型自己的文本**为准：面包屑是用 sql.value 算偏移的，
  // 一旦两者不同源（换行符 CRLF/LF 差异、编辑后没同步回 sql 等），getPositionAt 就会落到
  // 另一条语句上（真机现象：点「结果1」跳去了第 3 条）。这里按序号在模型文本里重算区间，
  // 重算不出来（模型与面包屑数量对不上）才退回原偏移。
  let startOff = s.start
  let endOff = s.end
  if (s && s.i >= 1) {
    const ranges = splitSqlStatementRanges(model.getValue())
    const r = ranges[s.i - 1]
    if (r) {
      startOff = r.start
      endOff = r.end
    }
  }
  const start = model.getPositionAt(startOff)
  const end = model.getPositionAt(endOff)
  const range = {
    startLineNumber: start.lineNumber, startColumn: start.column,
    endLineNumber: end.lineNumber, endColumn: end.column
  }
  ed.setSelection(range)
  ed.revealRangeInCenter(range)
  ed.focus()
}
/** 面包屑 ▶：选中该语句并只执行它（选中即 getExecutableSql 的取材口径） */
const runStatement = (s) => {
  gotoStatement(s)
  runSql()
}
// 报错语句标红：decorations 用裸对象 range（Monaco 内部 DOM 不带组件 scoped 属性，样式放全局块）
let stmtErrorDecorations = []
const clearStmtError = () => {
  const ed = editorInstance
  if (ed && stmtErrorDecorations.length) {
    try { ed.deltaDecorations(stmtErrorDecorations, []) } catch { /* 编辑器可能已销毁 */ }
  }
  stmtErrorDecorations = []
  // 错误行标记一并清掉（红 ▶ 恢复成绿 ▶，见 updateStmtGlyphs）
  if (stmtErrorLines.size) {
    stmtErrorLines = new Set()
    stmtErrMsg = ''
    updateStmtGlyphs()
  }
}
/** 执行失败后定位出错语句：不整条爆红 —— 只在语句首行标红点（悬停看完整报错），
 *  且尽量把「报错里提到的标识符」（如 Unknown column 'j' 的 j）单独划红线。
 *  preferSql：本轮实际执行的 SQL（执行选中场景 = 选中的那条语句），用于匹配目标 */
const markErrorStatement = (res, stmtIndex, preferSql) => {
  clearStmtError()
  const ed = editorInstance
  const model = ed && ed.getModel()
  if (!ed || !model) return
  const ranges = splitSqlStatementRanges(sql.value || '')
  if (!ranges.length) return
  let target = -1
  if (Number.isInteger(stmtIndex) && stmtIndex >= 0 && stmtIndex < ranges.length) target = stmtIndex
  if (target < 0) {
    const failedSql = String(res?.failedSql || '').trim()
    if (failedSql) {
      const norm = (s) => String(s).replace(/\s+/g, ' ').toLowerCase()
      target = ranges.findIndex((r) => norm(r.text) === norm(failedSql))
    }
  }
  if (target < 0 && preferSql) {
    // 执行选中场景：执行的 SQL 就是那条语句 —— 规范化后精确匹配；
    // 选了半条语句时按「包含」兜底
    const np = preferSql.replace(/\s+/g, ' ').toLowerCase()
    if (np) {
      target = ranges.findIndex((r) => r.text.replace(/\s+/g, ' ').toLowerCase() === np)
      if (target < 0) target = ranges.findIndex((r) => np.includes(r.text.replace(/\s+/g, ' ').toLowerCase()))
    }
  }
  if (target < 0 && ranges.length === 1) target = 0
  if (target < 0) return
  const r = ranges[target]
  const startPos = model.getPositionAt(r.start)
  const endPos = model.getPositionAt(r.end)
  const fullRange = {
    startLineNumber: startPos.lineNumber, startColumn: startPos.column,
    endLineNumber: endPos.lineNumber, endColumn: endPos.column
  }
  const msg = String(res?.message || '')
  const decos = []
  // ① 错误行指示：不再单独画红点（会和绿 ▶ 重叠）—— 改为把该行的 ▶ 染红
  //    （见 updateStmtGlyphs 的 stmtErrorLines 分支）：hover 显示完整报错，点击重跑该条。
  stmtErrorLines = new Set([startPos.lineNumber])
  stmtErrMsg = msg
  updateStmtGlyphs()
  // ② 精确到出错标识符：报错信息里第一个引号包住的词（如 'j'）在语句内按整词匹配
  const tm = /'([^'\n]{1,64})'/.exec(msg)
  if (tm && /[a-z_]/i.test(tm[1])) {
    const word = tm[1].replace(/^[`"'\[\]]+|[`"'\[\]]+$/g, '')
    if (word.length >= 1) {
      const stmtRaw = (sql.value || '').slice(r.start, r.end)
      const re = new RegExp('(?<![\\w$`"\'])' + word.replace(/[.*+?^${}()|[\]\\]/g, '\\$&') + '(?![\\w$`"\'])', 'i')
      const m = re.exec(stmtRaw)
      if (m) {
        const tp = model.getPositionAt(r.start + m.index)
        const tp2 = model.getPositionAt(r.start + m.index + m[0].length)
        decos.push({
          range: { startLineNumber: tp.lineNumber, startColumn: tp.column, endLineNumber: tp2.lineNumber, endColumn: tp2.column },
          options: {
            inlineClassName: 'stmt-err-token',
            hoverMessage: { value: '**SQL 报错**\n\n' + msg.replace(/\n/g, '\n\n') },
            stickiness: 1
          }
        })
      }
    }
  }
  try {
    stmtErrorDecorations = ed.deltaDecorations([], decos)
  } catch { /* 编辑器销毁竞态忽略 */ }
  ed.revealRangeInCenter(fullRange)
}

const aiDialogVisible = ref(false)
const aiDialogTitle = ref('')
const aiLoading = ref(false)
const aiFixLoading = ref(false)
const aiResult = ref('')
const aiResultIsSql = ref(false)
const aiErrorReason = ref('')
const aiUsage = ref(null)
/** 证据链：后端把 AI 修复结果真的跑了一遍（只读）或取了执行计划（写语句），
 *  返回 { kind, ok, message, elapsed_ms, columns, rows }。没验证就是 null —— 界面
 *  宁可显示「未验证」，也不能替模型打勾。 */
const aiEvidence = ref(null)
const aiEvidenceTone = computed(() => {
  const ev = aiEvidence.value
  if (!ev) return ''
  if (ev.kind === 'skipped') return 'skip'
  return ev.ok ? 'ok' : 'bad'
})
const aiEvidenceLabel = computed(() => {
  const ev = aiEvidence.value
  if (!ev) return ''
  if (ev.kind === 'skipped') return t('sqlq.evSkipped')
  if (!ev.ok) return t('sqlq.evFailed')
  return ev.kind === 'plan' ? t('sqlq.evPlan') : t('sqlq.evRun')
})

const aiModels = ref([])
const selectedAiModelId = ref('')
// 按钮集合变化（开始/停止执行、事务模式开关、AI 模型列表）都要重新量一次工具条；
// 这里注册是因为 aiModels 声明在这附近，工具条压缩块（fitHeadActions）在它之前
watch([running, supportsTx, txMode, () => aiModels.value.length], () => nextTick(fitHeadActions))

/** 对话框内容：一律按 Markdown 渲染。
 *  改写 / 修复返回的是裸 SQL，包成 ```sql 围栏后才能复用「每段 SQL 各自插入 / 复制」的按钮 */
const aiResultMd = computed(() => {
  const t = aiResult.value
  if (!t) return ''
  if (!aiResultIsSql.value || t.includes('```')) return t
  return '```sql\n' + t.trim() + '\n```'
})
/** AI 助手菜单分发：改写需要先问要求，其余直接发起 */
const onAiAction = (cmd) => {
  if (cmd === 'rewrite') askAiRewrite()
  else if (cmd) askAi(cmd)
}

/** SQL 快捷验证弹窗：plan = 执行计划，run = 试跑取前 100 行（都不消耗 AI 调用） */
const probeVisible = ref(false)
const probeMode = ref('run')
const probeSql = ref('')

// ===== SQL 执行历史（后端 app_settings `sql.history.<cid>` 按连接隔离，localStorage 作缓存；
// 最近执行一键回填）=====
const historyList = ref([])
/** 历史条目的「库」显示：没有库层的类型（Oracle / DM）只显示模式 —— 服务名不进界面。
 *  历史是按连接隔离存的，所以类型直接取当前连接（条目自带 connType 时优先）。 */
const histDbText = (h) => dbDisplayOf(h.connType || connType.value, h.db) || t('sqlq.defaultDb')
const HISTORY_KEY = (cid) => 'xplore:sql-history:' + cid
const HISTORY_BACKEND_KEY = (cid) => 'sql.history.' + cid
const historyTouched = new Set()
const loadHistory = () => {
  const cid = selectedConnId.value || props.conn?.id
  if (!cid) { historyList.value = []; return }
  try { historyList.value = JSON.parse(localStorage.getItem(HISTORY_KEY(cid)) || '[]') } catch { historyList.value = [] }
  readBackendSetting(HISTORY_BACKEND_KEY(cid)).then((raw) => {
    const curCid = selectedConnId.value || props.conn?.id
    if (curCid !== cid || historyTouched.has(cid)) return
    if (typeof raw === 'string' && raw) {
      try {
        const list = JSON.parse(raw)
        if (Array.isArray(list)) {
          historyList.value = list
          try { localStorage.setItem(HISTORY_KEY(cid), JSON.stringify(list)) } catch { /* ignore */ }
        }
      } catch { /* 后端数据损坏：保留本地 */ }
    } else if (historyList.value.length) {
      writeBackendSetting(HISTORY_BACKEND_KEY(cid), JSON.stringify(historyList.value), 300)
    }
  }).catch(() => { /* 后端不可达：沿用本地 */ })
}
const persistHistory = () => {
  const cid = selectedConnId.value || props.conn?.id
  if (!cid) return
  historyTouched.add(cid)
  try { localStorage.setItem(HISTORY_KEY(cid), JSON.stringify(historyList.value)) } catch { /* 忽略配额 */ }
  writeBackendSetting(HISTORY_BACKEND_KEY(cid), JSON.stringify(historyList.value), 300)
}
/** 执行成功后调用：把本次 SQL 记录到本地历史（连接内隔离，最多保留 50 条，同 SQL+同库去重） */
const recordHistory = (sqlText, db, cost) => {
  const text = (sqlText || '').trim()
  if (!text) return
  const cid = selectedConnId.value || props.conn?.id
  if (!cid) return
  const list = historyList.value.filter(h => !(h.sql === text && (h.db || '') === (db || '')))
  list.unshift({ id: Date.now() + '_' + Math.random().toString(36).slice(2, 6), sql: text, db: db || '', ts: Date.now(), cost: cost || 0 })
  historyList.value = list.slice(0, 50)
  persistHistory()
}
const applyHistory = (h) => {
  if (!h) return
  sql.value = h.sql
  // 若历史记录的目标库当前下拉里有，则顺带切过去，否则仅回填 SQL
  if (h.db && h.db !== selectedDatabase.value && databases.value.includes(h.db)) selectedDatabase.value = h.db
}
const removeHistory = (i) => { const list = historyList.value.slice(); list.splice(i, 1); historyList.value = list; persistHistory() }
const clearHistory = () => { historyList.value = []; persistHistory() }
const formatHistTime = (ts) => {
  const d = new Date(ts); const p = (n) => String(n).padStart(2, '0')
  return `${p(d.getMonth() + 1)}-${p(d.getDate())} ${p(d.getHours())}:${p(d.getMinutes())}`
}
watch([selectedConnId, () => props.conn?.id], loadHistory, { immediate: true })

// ===== 查询结果数据透视（复用当前结果集，纯前端分组汇总 / 计数 / 下钻）=====
const pivotVisible = ref(false)
const pivotColumns = ref([])
const pivotRows = ref([])
const openPivot = () => {
  const r = result.value
  if (!r || !r.rows || !r.rows.length) { ElMessage.warning(t('sqlq.noRowsToExport')); return }
  pivotColumns.value = (r.columns || []).slice()
  pivotRows.value = r.rows.map(row => ({ ...row })) // 快照，避免后续翻页/排序改动影响透视
  pivotVisible.value = true
}
/** 弹窗里点「插入编辑器」：只写入不自动执行，跑不跑由用户决定 */
const onProbeInsert = (text) => {
  probeVisible.value = false
  onInsert({ detail: text })
}

/** markdown 内 SQL 代码块的按钮：v-html 无法绑定 Vue 事件，这里做点击委托 */
const onAiMdAction = (e) => {
  const btn = e.target instanceof Element ? e.target.closest('[data-sql-act]') : null
  if (!btn) return
  e.preventDefault(); e.stopPropagation()
  const block = extractCodeBlocks(aiResultMd.value)[Number(btn.dataset.sqlIdx)]
  const sqlText = block ? block.code : ''
  if (!sqlText) return
  const act = btn.dataset.sqlAct
  if (act === 'run' || act === 'plan') {
    // 先验证再用：只读护栏在后端，这里只负责把结果摊给用户看
    probeMode.value = act === 'plan' ? 'plan' : 'run'
    probeSql.value = sqlText
    probeVisible.value = true
    return
  }
  if (act === 'copy') copySql(sqlText)
  else replaceSql(sqlText) // 插入编辑器：只写入、不执行
}

const loadAiModels = async () => {
  try {
    const cfg = await getAiConfig()
    if (cfg && Array.isArray(cfg.models)) {
      aiModels.value = cfg.models
      // 默认使用 Auto 自动选择模式（后端自动挑选最优可用模型，失败自动切换）
      if (!selectedAiModelId.value) selectedAiModelId.value = 'auto'
    }
  } catch (e) { /* ignore */ }
}

/** 模型下拉按钮上显示的文案（Auto 或具体模型名） */
const currentAiModelLabel = computed(() => {
  if (!selectedAiModelId.value || selectedAiModelId.value === 'auto') return 'Auto'
  const m = aiModels.value.find(x => x.id === selectedAiModelId.value)
  return (m && (m.name || m.model)) || 'Auto'
})
/** 选择模型：command 即模型 id，auto 表示由后端自动挑选 */
const onPickAiModel = (cmd) => { if (cmd) selectedAiModelId.value = cmd }

// 脚本保存/加载（按 连接+数据库 隔离，保存在左侧树对应库的 Scripts 目录下）
const saveDialogVisible = ref(false)
const saveName = ref('')
const savedScripts = ref([])

// 当前脚本存储范围：连接 id + 库标识（有 schema 层级时用 库.schema，与对象树一致），
// 真身存后端 app_settings（见 utils/sqlScripts.js），localStorage 只是缓存
const scriptScope = () => {
  const connId = selectedConnId.value || props.conn?.id || ''
  const db = selectedSchema.value
    ? `${selectedDatabase.value}.${selectedSchema.value}`
    : (selectedDatabase.value || props.database || '')
  return [connId, db]
}

// 保存/删除脚本后通知 MainView 刷新树中对应库的 Scripts 目录
const notifyScriptsChanged = () => {
  window.dispatchEvent(new CustomEvent('dc-scripts-changed', {
    detail: { connId: selectedConnId.value || props.conn?.id, db: selectedDatabase.value || props.database || '' }
  }))
}

const editorOptions = computed(() => ({
  automaticLayout: true,
  // 「生成 SQL」列加载中：编辑器**置灰不可编辑**（用户要求），列到了由父级
  // 更新 initialSql 并把 sqlLoading 翻回 false —— 这里的 computed 会随之恢复可编辑
  // 中文转 SQL 的模型调用期间同样置灰：避免转换回来覆盖用户正在敲的内容
  readOnly: props.sqlLoading || nlConverting.value,
  // 左侧 glyphMargin：语句「▶ 执行」标记与报错红 ▶ 都画在这里（同一标记位，错误行染红）
  glyphMargin: true,
  // 空编辑器的引导提示（contrib/placeholderText）：一眼知道这里写什么、怎么执行
  placeholder: t('sqlq.editorPlaceholder'),
  // 补全列表**收归 provider 独家供给**：词建议（文档里出现过的词）混进来会让列表
  // 忽多忽少、看着「时而提示时而不提示」；provider 本身稳定返回关键字/函数/表名
  wordBasedSuggestions: 'off',
  // 显式固定触发行为：输入即弹、点号/触发符也弹，不随内置默认值漂移
  suggestOnTriggerCharacters: true,
  suggestSelection: 'first',
  // 括号自动补齐（设置可关）：SQL 语言定义里没有 autoClosingPairs（默认 languageDefined
  // 不生效），所以开着时强制 always —— 输入 ( [ ' 自动带上另一半，覆盖输入不会重复
  autoClosingBrackets: editorSettings.value.autoCloseBrackets ? 'always' : 'never',
  fontSize: editorSettings.value.fontSize,
  mouseWheelZoom: true,

  // 小地图已下线（用户反馈没啥用）：**必须显式关** —— Monaco 的 minimap 默认就是
  // enabled=true，当初误以为默认关、把显式配置删了，小地图反而全回来了（真机踩过）。
  minimap: { enabled: false },
  scrollBeyondLastLine: false,
  wordWrap: editorSettings.value.wordWrap ? 'on' : 'off',
  tabSize: editorSettings.value.tabSize,
  lineNumbers: editorSettings.value.lineNumbers ? 'on' : 'off',
  lineNumbersMinChars: 2,
  lineDecorationsWidth: 0,
  // 当前编辑行不做任何高亮：失焦时 'line'/'all' 会把当前行画成一个边框（用户不要这个框）
  renderLineHighlight: 'none',
  // snippetsPreventQuickSuggestions 默认 true：片段类建议（我们的函数补全是片段）
  // 会被排除在**自动弹出**之外 —— 表现就是「输入函数名没有任何提示」。关掉它。
  // 智能补全（设置可关）：关掉时连建议 widget 一起收（showSuggestions: false）
  suggest: editorSettings.value.quickSuggest
    ? { preview: true, showSnippets: false, snippetsPreventQuickSuggestions: false }
    : { showSuggestions: false },
  quickSuggestions: editorSettings.value.quickSuggest ? { other: true, comments: false, strings: false } : false,
  acceptSuggestionOnEnter: 'on',
  snippetSuggestions: 'bottom',
  fixedOverflowWidgets: true,
  folding: true,
  foldingHighlight: true,
  bracketPairColorization: { enabled: true },
  // 缩进引导线**关掉**：SQL 常见写法是「SELECT 顶格、字段缩进若干格」，缩进量够一个 Tab 宽度时
  // Monaco 会在正文左缘画一条竖直灰线（indent guide，颜色走主题灰、与语句框无关），
  // 用户把它当成「框线没闭合留下的那条线」要求去掉（截图反馈）。括号配对引导保留 ——
  // 它只在真有 () [] {} 配对时才出现，能帮着看嵌套；本就在用的 matchBrackets 不受影响。
  guides: { bracketPairs: true, indentation: false },
  matchBrackets: 'always',
  autoClosingQuotes: 'always',
  formatOnPaste: true,
  formatOnType: true,
  smoothScrolling: true,
  cursorBlinking: 'smooth',
  cursorSmoothCaretAnimation: 'on',
  renderWhitespace: 'boundary',
  // 让 Tab 键触发补全而不是插入制表符
  tabCompletion: 'on',
  scrollbar: {
    vertical: 'auto',
    horizontal: 'auto',
    useShadows: false,
    verticalHasArrows: false,
    horizontalHasArrows: false,
    verticalScrollbarSize: 8,
    horizontalScrollbarSize: 8,
    arrowSize: 0
  }
}))

// SQL 关键字列表（保留常用子集，避免补全列表过于庞杂）
const SQL_KEYWORDS = [
  'SELECT', 'FROM', 'WHERE', 'JOIN', 'LEFT', 'RIGHT', 'INNER', 'ON', 'GROUP', 'BY',
  'ORDER', 'HAVING', 'LIMIT', 'OFFSET', 'INSERT', 'INTO', 'VALUES', 'UPDATE', 'SET',
  'DELETE', 'CREATE', 'TABLE', 'ALTER', 'DROP', 'AS', 'AND', 'OR', 'NOT', 'IN', 'EXISTS',
  'BETWEEN', 'LIKE', 'IS', 'NULL', 'DISTINCT', 'UNION', 'ALL', 'CASE', 'WHEN', 'THEN',
  'ELSE', 'END', 'COUNT', 'SUM', 'AVG', 'MIN', 'MAX', 'ASC', 'DESC'
]

// 注册到全局 monaco.languages 上的 provider：返回值必须 dispose。
// 否则反复开关 SQL 页签会不断叠加（补全里出现重复项、每次输入被重复回调），长会话越来越卡
const monacoProviders = []

// ===== 列名懒加载缓存：补全「表.列」与「引用到的表的列」用 =====
// 键 = 连接|库|小写表名：同名表跨库/跨连接不能共用列清单
const columnsCache = {}
const columnsLoading = new Map()
const colKey = (table) => [
  selectedConnId.value || props.conn?.id || '',
  selectedDatabase.value || props.database || '',
  String(table || '').toLowerCase()
].join('|')

// ===== 库名. 前缀补全：该库的表/视图/存储过程/函数/触发器 =====
// 键 = `${connId}:${db}`。首触发现场拉（表/视图 + 例程 + 触发器三路并发，不阻塞本轮），
// 结果留在会话缓存里，下一个字符继续输入时就能看到；表/视图清单顺带喂给对象树缓存。
const dbObjectsCache = {}
const loadDbObjects = (cid, db) => {
  const key = `${cid}:${db}`
  if (dbObjectsCache[key]) return dbObjectsCache[key]
  const entry = { tables: [], views: [], procs: [], fns: [], triggers: [] }
  dbObjectsCache[key] = entry
  const nameOf = (x) => (x && typeof x === 'object' ? (x.name || x.routineName || x.triggerName || x.table || '') : String(x || ''))
  // 预热失败只影响补全候选（库里明明有表却补不出来，用户会以为工具坏了）——
  // 界面不打扰，但控制台要留痕，否则这类"补全少了几个"永远查不出原因
  const warmFailed = (what) => (e) => {
    console.warn(`[sqlq] ${what}预热失败（只影响自动补全）：`, db, e?.message || e)
  }
  listTables(cid, db).then((list) => {
    const arr = Array.isArray(list) ? list : []
    entry.tables = arr.filter((t) => (t.type || 'TABLE') === 'TABLE').map(nameOf).filter(Boolean)
    entry.views = arr.filter((t) => (t.type || '') === 'VIEW').map(nameOf).filter(Boolean)
    writeSchemaCache('tables:' + cid + ':' + db, arr) // 与对象树同一份缓存，展开树时直接复用
  }).catch(warmFailed('表/视图'))
  listProcedures(cid, db).then((list) => {
    const arr = Array.isArray(list) ? list : []
    entry.procs = arr.filter((r) => (r.routineType || 'PROCEDURE') === 'PROCEDURE').map(nameOf).filter(Boolean)
    entry.fns = arr.filter((r) => (r.routineType || '') === 'FUNCTION').map(nameOf).filter(Boolean)
  }).catch(warmFailed('存储过程/函数'))
  listTriggers(cid, db).then((list) => {
    entry.triggers = (Array.isArray(list) ? list : []).map(nameOf).filter(Boolean)
  }).catch(warmFailed('触发器'))
  return entry
}
const loadColumns = (table) => {
  const name = String(table || '')
  if (!name) return Promise.resolve([])
  const key = colKey(table)
  if (columnsCache[key]) return Promise.resolve(columnsCache[key])
  if (columnsLoading.has(key)) return columnsLoading.get(key)
  // 返回 Promise：WHERE 后的裸列名补全会 await 它，首字符输入就能看到真实列；
  // 点号级联仍走同步读缓存，不为每次输入阻塞。
  const pending = listColumns(selectedConnId.value || props.conn?.id, selectedDatabase.value || props.database, table)
    .then((cols) => {
      columnsCache[key] = (Array.isArray(cols) ? cols : [])
        .map((c) => (typeof c === 'string' ? c : c.name || c.columnName))
        .filter(Boolean)
      return columnsCache[key]
    })
    .catch((e) => {
      console.warn('[sqlq] 列名补全缓存预热失败（只影响自动补全）：', table, e?.message || e)
      return []
    })
    .finally(() => columnsLoading.delete(key))
  columnsLoading.set(key, pending)
  return pending
}

// ON 子句关联列提示：把与「JOIN 另一侧表」**同名的列**排到最前（大概率是外键），
// detail 会标「同名列」。另一侧尚未缓存列时现场拉，下一轮补全即可置顶。
// 同时返回另一侧的前缀（otherPrefix），供「一键补全整段 a.x = b.x」用。
const decorateOnColumns = (cols, lineText, typedPrefix, aliasMap) => {
  const plain = (c) => ({ name: c, same: false })
  if (!/\bon\b[^\n]*$/i.test(lineText)) return { list: cols.map(plain), otherPrefix: null }
  const m = /\bon\s+([\w$]+)\s*\./i.exec(lineText)
  if (!m) return { list: cols.map(plain), otherPrefix: null }
  const typed = String(typedPrefix || '').toLowerCase()
  const p = m[1].toLowerCase()
  if (p === typed) return { list: cols.map(plain), otherPrefix: null } // 另一侧还没写到
  const other = aliasMap[p]
    || (tableNames.value.find((x) => String(x).toLowerCase() === p) || p)
  if (!other) return { list: cols.map(plain), otherPrefix: null, onStartCol: 0 }
  loadColumns(other)
  const oc = columnsCache[colKey(other)] || []
  let list = cols.map(plain)
  if (oc && oc.length) {
    const os = new Set(oc.map((c) => String(c).toLowerCase()))
    list = cols
      .map((c) => ({ name: c, same: os.has(String(c).toLowerCase()) }))
      .sort((x, y) => (x.same === y.same ? 0 : x.same ? -1 : 1))
  }
  // ON 关键字之后在本行内的列号（1-based）：「一键整段」用它把已输入的条件整个替换
  return { list, otherPrefix: m[1], onStartCol: m.index + m[0].length + 1 }
}

const onEditorMount = (editor) => {
  editorInstance = editor
  // 语句级「▶ 执行」：点击行号左侧 glyph 边栏里的绿色标记只跑那一条。
  // 注意：@guolao 封装的 @mount 回调在本项目配置下**不传第二个 monaco 参数**
  // （实测 undefined，此前用 monaco.MouseTargetType 直接抛错被吞 = 点了没反应），
  // 所以这里用数值字面量 2（= MouseTargetType.GUTTER_GLYPH_MARGIN，Monaco 0.56 定值），
  // 并配 x 坐标兜底 —— gutter 命中时 target.position 也可能为 null，不能只信它。
  editor.onMouseDown((e) => {
    try {
      const t = e?.target
      if (!t) return
      const layout = editor.getLayoutInfo()
      const x = e?.event?.posx
      const inGlyphByX = typeof x === 'number'
        && x >= layout.glyphMarginLeft
        && x < layout.glyphMarginLeft + layout.glyphMarginWidth
      const GUTTER_GLYPH_MARGIN = 2
      const inGlyph = t.type === GUTTER_GLYPH_MARGIN || inGlyphByX
      if (!inGlyph) return
      const line = t.position?.lineNumber ?? t.range?.startLineNumber
      if (line) runStatementAt(line)
    } catch { /* 判定失败不影响编辑器 */ }
  })
  editor.onDidChangeModelContent(() => {
    clearTimeout(stmtGlyphTimer)
    stmtGlyphTimer = setTimeout(() => { updateStmtGlyphs(); updateStmtBox() }, 350)
    scheduleTplVarDecos()
  })
  updateStmtGlyphs()
  updateStmtBox()
  updateTplVarDecos()
  // 注册自定义补全/格式化 provider：**必须走 ensureMonaco()** —— @guolao 封装的 @mount
  // 回调在本项目配置下不传 monaco 参数（实测 undefined），旧写法 `if (monaco)` 恒假，
  // 补全与格式化 provider 从未注册过（静默失效）。ensureMonaco 是单例 Promise，直接拿现成的。
  ensureMonaco().then((monaco) => {
    monacoProviders.push(monaco.languages.registerCompletionItemProvider('sql', {
      // 仅在点号/冒号处强制触发（点号=库.schema.表 级联，冒号=模板变量）；避免输入空格/换行时无谓弹出
      triggerCharacters: ['.', ':'],
      provideCompletionItems: async (model, position) => {
        const word = model.getWordUntilPosition(position)
        const range = {
          startLineNumber: position.lineNumber,
          endLineNumber: position.lineNumber,
          startColumn: word.startColumn,
          endColumn: word.endColumn
        }

        // suggestions 提到 try 外：提供器中途抛错（哪怕一个候选计算出错）也不能
        // 让整轮补全报废 —— 真机症状就是「表名提示只剩文档里碰巧出现的那一个词」
        const suggestions = []
        try {

        // 0) 点号级联：`表.` → 该表的列；`库.` → 该库的表。
        //    列名没缓存就现场拉（fire-and-forget），下次触发时就能看到
        const lineText = model.getValueInRange({
          startLineNumber: position.lineNumber, startColumn: 1,
          endLineNumber: position.lineNumber, endColumn: position.column
        })
        // 0-) 冒号变量：刚敲 : 或 :xxx 前缀 → 弹预定义变量库（模板变量）。
        //    (?<![:@\w]) 与执行链路 extractSqlVars 同口径：`::` 强转（PostgreSQL）
        //    天然不命中（: 前面还是 :）；冒号紧贴单词也不命中。没有变量库就回空，
        //    不弹空框（执行链路提取变量才走 mapOutsideQuotes，这里只看行前缀，足够用）。
        const varPrefix = lineText.match(/(?<![:@\w]):([a-z_][\w$]*)?$/i)
        if (varPrefix) {
          const tplVars = readTplVars()
          if (!tplVars.length) return { suggestions: [] }
          const vRange = {
            startLineNumber: position.lineNumber,
            endLineNumber: position.lineNumber,
            startColumn: position.column - varPrefix[0].length,
            endColumn: position.column
          }
          return {
            suggestions: tplVars.map((v) => ({
              // label 带上冒号（一眼对上 SQL 里的写法）；range 从 : 起整段替换，
              // 选了 `:na` 这种半截前缀也会被换成完整的 :name
              label: ':' + v.name,
              kind: monaco.languages.CompletionItemKind.Variable,
              insertText: ':' + v.name,
              range: vRange,
              sortText: '0' + v.name,
              detail: [v.note, v.value !== '' ? (t('sqlq.tplVarDefault') + ' ' + v.value) : ''].filter(Boolean).join(' · ')
            }))
          }
        }
        // 别名映射：FROM t a / JOIN u AS b → 别名 → 表名。`别名.` 补该表的列
        //（排除保留字 —— `from x` 后跟换行 where 会被误当别名）
        const allText = model.getValue()
        const aliasMap = {}
        const ALIAS_RESERVED = new Set(['where', 'group', 'order', 'on', 'set', 'left', 'right', 'inner', 'outer', 'join', 'limit', 'union', 'select', 'as', 'into', 'update', 'values', 'having', 'cross', 'using', 'when', 'then'])
        const aliasRe = /(?:from|join|into|update)\s+[`"']?([\w.]+)[`"']?\s+(?:as\s+)?([a-z_][\w$]*)/gi
        let am
        while ((am = aliasRe.exec(allText))) {
          if (ALIAS_RESERVED.has(am[2].toLowerCase())) continue
          aliasMap[am[2].toLowerCase()] = am[1].split('.').pop()
        }
        const dotMatch = lineText.match(/([A-Za-z_][\w$]*)\.\w*$/)
        if (dotMatch) {
          const prefix = dotMatch[1].toLowerCase()
          const dbNames = databases.value.map((d) => String(d).toLowerCase())
          if (dbNames.includes(prefix)) {
            // `库名.` → **该库**的对象：表/视图/存储过程/函数/触发器。
            // 以前这里错误地弹了当前库的表名 —— 语义是按写下的库限定，不是当前下拉
            const dbOriginal = databases.value.find((d) => String(d).toLowerCase() === prefix) || prefix
            const cid = selectedConnId.value || props.conn?.id
            const objs = loadDbObjects(cid, dbOriginal)
            const push = (name, kind, detail) => {
              if (!name) return
              suggestions.push({
                label: name,
                kind: monaco.languages.CompletionItemKind[kind],
                insertText: name,
                range,
                sortText: '1' + name,
                detail
              })
            }
            objs.tables.forEach((n) => push(n, 'Class', t('tree.cat.tables')))
            objs.views.forEach((n) => push(n, 'Interface', t('tree.cat.views')))
            objs.procs.forEach((n) => push(n, 'Function', t('tree.cat.procs')))
            objs.fns.forEach((n) => push(n, 'Function', t('tree.cat.functions')))
            objs.triggers.forEach((n) => push(n, 'Event', t('tree.cat.triggers')))
            return { suggestions }
          }
          const tableHit = tableNames.value.find((tn) => String(tn).toLowerCase() === String(prefix).toLowerCase())
            || (Object.keys(columnsCache).some((k) => k.endsWith('|' + String(prefix).toLowerCase())) ? prefix : null)
          if (tableHit) {
            loadColumns(tableHit)
            const colDeco = decorateOnColumns(columnsCache[colKey(tableHit)] || [], lineText, prefix, aliasMap)
            colDeco.list.forEach((c) => suggestions.push({
              label: c.name,
              kind: monaco.languages.CompletionItemKind.Field,
              insertText: c.name,
              range,
              sortText: (c.same ? '0bbb' : '0ccc') + c.name,
              detail: (c.same ? t('sqlq.joinSameCol') + ' · ' : '') + t('sqlq.completionColumn')
            }))
            // 一键补全整段关联条件：把 `ON` 之后已输入的部分整个替换为 `a.x = b.x`
            const fs1 = colDeco.list.find((c) => c.same)
            if (fs1 && colDeco.otherPrefix && colDeco.onStartCol) {
              suggestions.push({
                label: `ON ${colDeco.otherPrefix}.${fs1.name} = ${prefix}.${fs1.name}`,
                kind: monaco.languages.CompletionItemKind.Snippet,
                insertText: `${colDeco.otherPrefix}.${fs1.name} = ${prefix}.${fs1.name}`,
                range: {
                  startLineNumber: position.lineNumber, startColumn: colDeco.onStartCol,
                  endLineNumber: position.lineNumber, endColumn: position.column
                },
                sortText: '0aaa' + fs1.name,
                detail: t('sqlq.joinFullSnippet')
              })
            }
            return { suggestions }
          }
          // 别名命中：`a.` → 别名对应的表 → 补该表的列（detail 标出来源表）
          const aliasTable = aliasMap[prefix]
          if (aliasTable) {
            loadColumns(aliasTable)
            const colDeco = decorateOnColumns(columnsCache[colKey(aliasTable)] || [], lineText, prefix, aliasMap)
            colDeco.list.forEach((c) => suggestions.push({
              label: c.name,
              kind: monaco.languages.CompletionItemKind.Field,
              insertText: c.name,
              range,
              sortText: (c.same ? '0bbb' : '0ccc') + c.name,
              detail: aliasTable + ' · ' + (c.same ? t('sqlq.joinSameCol') + ' · ' : '') + t('sqlq.completionColumn')
            }))
            const fs2 = colDeco.list.find((c) => c.same)
            if (fs2 && colDeco.otherPrefix && colDeco.onStartCol) {
              suggestions.push({
                label: `ON ${colDeco.otherPrefix}.${fs2.name} = ${prefix}.${fs2.name}`,
                kind: monaco.languages.CompletionItemKind.Snippet,
                insertText: `${colDeco.otherPrefix}.${fs2.name} = ${prefix}.${fs2.name}`,
                range: {
                  startLineNumber: position.lineNumber, startColumn: colDeco.onStartCol,
                  endLineNumber: position.lineNumber, endColumn: position.column
                },
                sortText: '0aaa' + fs2.name,
                detail: t('sqlq.joinFullSnippet')
              })
            }
            return { suggestions }
          }
        }

        // 1) SQL 关键字（常用子集）：插入大小写跟随用户已敲的词
        SQL_KEYWORDS.forEach(kw => {
          suggestions.push({
            label: kw,
            kind: monaco.languages.CompletionItemKind.Keyword,
            insertText: smartCase(kw, word.word),
            range,
            sortText: '0fff' + kw,
            detail: t('settings.format.keyword')
          })
        })

        // 1.5) 内置函数（按连接方言）：代码片段插入 `FN(参数占位)`，
        //      光标落在第一个参数上，Tab 逐个跳；右括号已在片段里，无需手敲
        builtinFunctions(fmtDialect.value).forEach(fn => {
          suggestions.push({
            label: fn,
            kind: monaco.languages.CompletionItemKind.Function,
            insertText: functionInsertText(fn, word.word),
            insertTextRules: monaco.languages.CompletionItemInsertTextRule.InsertAsSnippet,
            range,
            sortText: '0eee' + fn,
            detail: t('sqlq.completionFunction')
          })
        })

        // 2) 表名：优先当前库真实表，其次从编辑器已引用的表提取
        const nameSet = new Set()
        tableNames.value.forEach(t => nameSet.add(t))
        // 对象树的结构缓存兜底：tableNames 还没就绪（刚切库/页签恢复中）时也能给全表名，
        // 否则补全列表里只剩文档里碰巧出现过的词（真机症状）
        if (!nameSet.size) {
          const cid = selectedConnId.value || props.conn?.id
          const hit = readSchemaCache('tables:' + cid + ':' + (selectedDatabase.value || props.database || ''))
          const cached = hit && Array.isArray(hit.value) ? hit.value : []
          cached.forEach((tb) => {
            const n = tb && typeof tb === 'object' ? (tb.name || tb.table || '') : String(tb || '')
            if (n) nameSet.add(n)
          })
        }
        const tableMatches = allText.match(/(?:FROM|JOIN|INTO|UPDATE|TABLE)\s+[`"']?([\w.]+)[`"']?/gi) || []
        const refTables = []
        tableMatches.forEach(m => {
          const name = m.replace(/(?:FROM|JOIN|INTO|UPDATE|TABLE)\s+/i, '').replace(/[`"']/g, '').trim()
          const base = name.split('.').pop()
          if (base) { nameSet.add(base); refTables.push(base) }
        })
        // WHERE / SELECT 后的裸列名：首次现场等一次列元数据，后续走缓存。
        // 旧实现 fire-and-forget，第一次弹补全时列还没到，用户只看到函数/关键字。
        await Promise.allSettled(refTables.map(loadColumns))
        const seenCols = new Set()
        refTables.forEach((tbl) => {
          ;(columnsCache[colKey(tbl)] || []).forEach((c) => {
            if (seenCols.has(c)) return
            seenCols.add(c)
            suggestions.push({
              label: c,
              kind: monaco.languages.CompletionItemKind.Field,
              insertText: c,
              range,
              sortText: '0ddd' + c,
              detail: t('sqlq.completionColumn')
            })
          })
        })
        nameSet.forEach(name => {
          suggestions.push({
            label: name,
            kind: monaco.languages.CompletionItemKind.Class,
            insertText: name,
            range,
            sortText: '1aaa' + name,
            detail: t('tree.cat.tables')
          })
        })

        // 3) 数据库名
        databases.value.forEach(db => {
          suggestions.push({
            label: db,
            kind: monaco.languages.CompletionItemKind.Module,
            insertText: db,
            range,
            sortText: '1bbb' + db,
            detail: t('sqlq.snippetDatabase')
          })
        })

        // 4) 仅保留最常用的 SQL 片段，避免列表繁杂
        const snippets = [
          { label: 'SELECT * FROM', insertText: 'SELECT * FROM ${1:table_name};', detail: t('sqlq.snippetSelectAll') },
          { label: 'INSERT INTO', insertText: 'INSERT INTO ${1:table_name} (${2:columns}) VALUES (${3:values});', detail: '插入数据' },
          { label: 'UPDATE', insertText: 'UPDATE ${1:table_name} SET ${2:column} = ${3:value} WHERE ${4:condition};', detail: '更新数据' },
          { label: 'DELETE FROM', insertText: 'DELETE FROM ${1:table_name} WHERE ${2:condition};', detail: t('sqlq.snippetDelete') }
        ]
        snippets.forEach(s => {
          suggestions.push({
            label: s.label,
            kind: monaco.languages.CompletionItemKind.Snippet,
            insertText: s.insertText,
            insertTextRules: monaco.languages.CompletionItemInsertTextRule.InsertAsSnippet,
            range,
            sortText: '2' + s.label,
            detail: s.detail
          })
        })

        return { suggestions }
        } catch (err) {
          // 提供器抛错时 Monaco 会整轮丢弃补全、只剩文档词建议 —— 落日志并保住
          // 已生成的候选，绝不让「表名提示不行」变成无声的
          console.warn('[sqlq] SQL 补全提供器异常：', err)
        }
        return { suggestions }
      }
    }))

    // 模板变量悬浮提示：鼠标停在 :变量名 上，显示变量库里的默认值 / 备注 ——
    // 不用开管理弹窗就能确认「这个变量执行时会填什么」。库里没有的变量提示执行时会弹窗询问。
    monacoProviders.push(monaco.languages.registerHoverProvider('sql', {
      provideHover: (model, position) => {
        const word = model.getWordAtPosition(position)
        const line = model.getLineContent(position.lineNumber)
        // 两种落点都命中：① 停在变量名上（必须把词本身截进来 —— 之前截到词首，
        // 切片结尾是 ":"，:name$ 永远匹配不上 = 悬浮没反应的根因）；② 停在冒号上
        // （冒号不是词字符，getWordAtPosition 返回 null，向后取标识符）。
        let name = null
        let startColumn = 0
        let endColumn = 0
        if (word) {
          const m = /(?<![:@\w]):([A-Za-z_][\w$]*)$/.exec(line.slice(0, word.endColumn - 1))
          if (!m) return null
          name = m[1]; startColumn = word.startColumn - 1; endColumn = word.endColumn
        } else {
          const col = position.column
          if (line.charAt(col - 1) !== ':') return null
          const m = /^:([A-Za-z_][\w$]*)/.exec(line.slice(col - 1))
          if (!m) return null
          name = m[1]; startColumn = col; endColumn = col + m[0].length
        }
        const tv = findTplVar(name)
        const range = {
          startLineNumber: position.lineNumber,
          endLineNumber: position.lineNumber,
          startColumn,
          endColumn
        }
        if (!tv) {
          return { range, contents: [{ value: `**:${name}** — ${t('sqlq.varHoverMissing')}` }] }
        }
        const contents = [{ value: `**:${tv.name}**` }]
        if (String(tv.value || '') !== '') {
          // 默认值展示：函数/数字/NULL 原样写入，写法与默认值一字不差，不再重复一遍
          // （"NOW() → NOW()" 被用户指出重复）；只有文本值执行时会带引号，才补「写入形态」。
          // 值一律走纯文本：包反引号会被 Markdown 渲染成深底代码块（用户不要那个黑背景）
          const val = String(tv.value).trim()
          let defLine = t('sqlq.tplVarDefault') + ': ' + tv.value
          if (!isRawSqlValue(val)) {
            defLine += ' → ' + "'" + val.replace(/'/g, "''") + "'"
          }
          contents.push({ value: defLine })
        } else {
          contents.push({ value: t('sqlq.varHoverEmpty') })
        }
        if (tv.note) contents.push({ value: tv.note })
        return { range, contents }
      }
    }))

    // 注册格式化提供者
    monacoProviders.push(monaco.languages.registerDocumentFormattingEditProvider('sql', {
      provideDocumentFormattingEdits: (model) => {
        const formatted = smartFormatSql(model.getValue(), getEditorSettings(), fmtDialect.value)
        return [{
          range: model.getFullModelRange(),
          text: formatted
        }]
      }
    }))

    // 快捷键不再在此硬绑定：统一由下方 useShortcutScope 分发，
    // 键位可在「设置 → 快捷键」中自定义
  }).catch(() => { /* monaco 加载失败时编辑器本身也会失败，这里不再重复报 */ })

  // 光标 / 选中状态，供底部状态栏显示；同时刷新「光标所在语句」的框线
  editor.onDidChangeCursorPosition((e) => {
    cursorLine.value = e.position.lineNumber
    cursorColumn.value = e.position.column
    scheduleStmtBox()
  })
  // 选区变化也要重算框线（有选区时框住的是选区；Ctrl+A 就得框住整篇）
  editor.onDidChangeCursorSelection((e) => { updateEditorStatus(e.selection); scheduleStmtBox() })
  updateEditorStatus(editor.getSelection())

  // 菜单开着时编辑器滚动（滚轮 / 光标移动带滚动）就把菜单关掉，避免菜单与代码行错位
  editor.onDidScrollChange(() => closeEdCtx())
}

// ========== 编辑器状态栏 ==========
const cursorLine = ref(1)
const cursorColumn = ref(1)
const selChars = ref(0)
const selLines = ref(0)
const hasEditorSelection = computed(() => selChars.value > 0)
const sqlLineCount = computed(() => (sql.value ? sql.value.split('\n').length : 1))
const updateEditorStatus = (selection) => {
  if (!selection || selection.isEmpty() || !editorInstance) {
    selChars.value = 0
    selLines.value = 0
    return
  }
  const text = editorInstance.getModel().getValueInRange(selection)
  selChars.value = text.length
  selLines.value = text ? text.split('\n').length : 0
}

// ========== 编辑器右键：SQL 常用操作 ==========
const selTextOf = (ed) => {
  if (!ed) return ''
  const s = ed.getSelection()
  if (!s || s.isEmpty()) return ''
  return ed.getModel().getValueInRange(s)
}
const replaceSelText = (ed, text) => {
  const s = ed.getSelection()
  if (!s || s.isEmpty()) return
  ed.executeEdits('dbmind-sql', [{ range: s, text, forceMoveMarkers: true }])
  ed.pushUndoStop()
  ed.focus()
}
/**
 * 只处理引号外的片段：'...' / "..." / `...` / [...] 内的内容原样保留。
 * 「转大写 / 转小写 / 压缩成一行」都走它，避免把字符串字面量里的数据一起改掉。
 */
const mapOutsideQuotes = (text, fn) => {
  let out = ''
  let i = 0
  while (i < text.length) {
    const ch = text[i]
    if (ch === "'" || ch === '"' || ch === '`') {
      let j = i + 1
      while (j < text.length) {
        if (text[j] === ch) {
          if (text[j + 1] === ch) { j += 2; continue } // '' / "" 转义
          break
        }
        j++
      }
      out += text.slice(i, Math.min(j + 1, text.length))
      i = j + 1
    } else if (ch === '[') {
      const j = text.indexOf(']', i)
      if (j < 0) { out += fn(text.slice(i)); break }
      out += text.slice(i, j + 1)
      i = j + 1
    } else {
      let j = i
      while (j < text.length && "'\"`[".indexOf(text[j]) < 0) j++
      out += fn(text.slice(i, j))
      i = j
    }
  }
  return out
}
const collapseSqlWs = (s) => String(s).replace(/[ \t]*\r?\n[ \t]*/g, ' ').replace(/[ \t]{2,}/g, ' ')
const transformSelectedSql = (fn, msg) => {
  const ed = editorInstance
  // 局部变量**不能**叫 t：i18n 的 t() 会被遮蔽，下面 t('sqlq.pickSqlFirst') 就变成
  // 「字符串当函数调」→ 报 `t is not a function`（选中片段点「格式化」就是这么炸的）
  const sel = selTextOf(ed)
  if (!sel) { ElMessage.warning(t('sqlq.pickSqlFirst')); return }
  replaceSelText(ed, fn(sel))
  if (msg) ElMessage.success(msg)
}
const formatSelectedSql = () => {
  const ed = editorInstance
  const sel = selTextOf(ed)
  if (!sel.trim()) { ElMessage.warning(t('sqlq.pickSqlToFormat')); return }
  try {
    const r = smartFormatSqlEx(sel, getEditorSettings(), fmtDialect.value)
    replaceSelText(ed, r.text)
    // 降级（所有方言都没解析成功）时不能报「已格式化」—— 用户会以为规则没生效
    if (r.degraded) ElMessage.warning(t('sqlq.fmtDegraded'))
    else ElMessage.success(t('sqlq.formattedSelection'))
  } catch (e) {
    ElMessage.error(t('sqlq.formatFailed', { detail: e?.message || e?.toString?.() || t('common.unknownError') }))
  }
}
// 复制为 IN (...) 列表：按行取值，自动去掉行尾逗号与包裹引号（贴列名/值列表都能用）
const copySelectionAsInList = () => {
  // 同 transformSelectedSql：局部变量别叫 t，否则 i18n 的 t() 被遮蔽
  const sel = selTextOf(editorInstance)
  if (!sel.trim()) { ElMessage.warning(t('sqlq.pickContentToConvert')); return }
  const items = sel.split(/\r?\n/)
    .map(v => v.trim().replace(/,\s*$/, '').trim())
    .filter(Boolean)
    .map(v => v.replace(/^(['"`])([\s\S]*)\1$/, '$2').replace(/''/g, "'"))
  if (!items.length) return
  const body = items.map(v => `  '${String(v).replace(/'/g, "''")}'`).join(',\n')
  writeClipboard(`IN (\n${body}\n)`, `已复制 IN 列表（${items.length} 项）`)
}
// 选中光标所在的整条语句（按分号拆分，引号/注释内的分号不算）
const selectCurrentStatement = () => {
  const ed = editorInstance
  const model = ed && ed.getModel()
  if (!model) return
  const offset = model.getOffsetAt(ed.getPosition())
  const ranges = splitSqlStatementRanges(model.getValue())
  if (!ranges.length) return
  const hit = ranges.find(r => offset >= r.start && offset <= r.end) || ranges[ranges.length - 1]
  const start = model.getPositionAt(hit.start)
  const end = model.getPositionAt(hit.end)
  ed.setSelection({
    startLineNumber: start.lineNumber, startColumn: start.column,
    endLineNumber: end.lineNumber, endColumn: end.column
  })
  ed.revealRangeInCenterIfOutsideViewport(ed.getSelection())
  updateEditorStatus(ed.getSelection())
  ed.focus()
}
// ========== SQL 编辑器：右键菜单 ==========
// 说明：utils/monaco.js 是按需加载 Monaco（contrib 白名单），其中没有 contextmenu，
// 因此 Monaco 不会接管编辑器右键（浏览器原生菜单会直接弹出来）。这里由应用接管，
// 菜单样式与表格右键保持一致，并复用其二级子菜单交互。
const edCtx = ref({ visible: false, x: 0, y: 0, items: [] })
const edCtxSub = ref(null)
const closeEdCtxSub = () => { edCtxSub.value = null }
const closeEdCtx = () => {
  if (!edCtx.value.visible && !edCtxSub.value) return
  edCtx.value = { ...edCtx.value, visible: false }
  edCtxSub.value = null
}
// 二级子菜单：悬停带 sub 的项时在其右侧弹出（与结果表右键同一套逻辑）
const onEdCtxItemHover = (item, i, e) => {
  if (!item.sub || !item.sub.length) { closeEdCtxSub(); return }
  const el = e && e.currentTarget
  if (!el) return
  const menuEl = el.closest('.grid-ctx-menu')
  const menuRect = menuEl ? menuEl.getBoundingClientRect() : { left: 0, right: 0, top: 0 }
  const itemRect = el.getBoundingClientRect()
  edCtxSub.value = { parentIndex: i, items: item.sub, x: menuRect.right + 2, y: itemRect.top, menuLeft: menuRect.left }
  nextTick(() => {
    const subEl = document.querySelector('.grid-ctx-sub')
    if (!subEl || !edCtxSub.value) return
    const r = subEl.getBoundingClientRect()
    let x = edCtxSub.value.x
    let y = edCtxSub.value.y
    if (x + r.width > window.innerWidth - 4) x = Math.max(4, edCtxSub.value.menuLeft - r.width - 2)
    if (y + r.height > window.innerHeight - 4) y = Math.max(4, window.innerHeight - r.height - 4)
    edCtxSub.value = { ...edCtxSub.value, x, y }
  })
}
const onEditorContextMenu = (e) => {
  const ed = editorInstance
  if (!ed || !ed.getModel()) return
  // 右键点不在当前选中范围内 → 光标移到右键处（与主流编辑器一致，避免误操作到上一处选区）
  const target = ed.getTargetAtClientPoint(e.clientX, e.clientY)
  const pos = target && target.position
  const sel = ed.getSelection()
  const inSel = pos && sel && !sel.isEmpty() &&
    pos.lineNumber >= sel.startLineNumber && pos.lineNumber <= sel.endLineNumber
  if (pos && !inSel) {
    ed.setSelection({
      startLineNumber: pos.lineNumber, startColumn: pos.column,
      endLineNumber: pos.lineNumber, endColumn: pos.column
    })
  }
  ed.focus()
  updateEditorStatus(ed.getSelection())

  const text = selTextOf(ed)
  const hasSel = !!text
  // 菜单右侧的键位提示取自「设置 → 快捷键」的实时配置，改键后提示同步变化
  const sc = loadShortcuts()
  const key = (id) => sc[id] || ''
  const items = []
  const sep = () => { if (items.length && !items[items.length - 1].sep) items.push({ sep: true }) }
  // —— 执行 ——
  items.push({ label: t('sqlq.ctxRunSel'), command: 'run-sel', shortcut: key('query.run'), disabled: !hasSel })
  items.push({ label: t('shortcut.query.runAll.label'), command: 'run-all', shortcut: key('query.runAll') })
  // —— 处理选中片段 ——
  sep()
  items.push({ label: t('sqlq.ctxFmtSel'), command: 'format-sel', shortcut: key('query.format'), disabled: !hasSel })
  items.push({ label: t('shortcut.query.upper.label'), command: 'upper', shortcut: key('query.upper'), disabled: !hasSel })
  items.push({ label: t('shortcut.query.lower.label'), command: 'lower', shortcut: key('query.lower'), disabled: !hasSel })
  items.push({ label: t('shortcut.query.oneLine.label'), command: 'one-line', shortcut: key('query.oneLine'), disabled: !hasSel })
  items.push({ label: t('shortcut.query.comment.label'), command: 'comment', shortcut: key('query.comment') })
  // —— 复制 / 选中 ——
  sep()
  items.push({ label: t('sqlq.ctxCopyAs'), sub: [
    { label: t('sqlq.ctxInList'), command: 'copy-in', shortcut: key('query.copyInList'), disabled: !hasSel },
    { label: t('sqlq.ctxOneLine'), command: 'copy-one-line', shortcut: key('query.copyOneLine'), disabled: !hasSel }
  ] })
  items.push({ label: t('shortcut.query.selectStatement.label'), command: 'select-stmt', shortcut: key('query.selectStatement') })
  // —— 片段库 ——
  // 顶部那个「片段」下拉已经去掉（一键保存/插入都在这里，工具栏少一个按钮）：
  // 选中一段 SQL 直接存成片段；存过的片段从「插入片段」里挑一个插进光标处。
  items.push({ label: t('sqlq.snipSave'), command: 'save-snippet' })
  const snipItems = snippets.value.slice(0, 12).map(s => ({ label: s.name, command: 'apply-snippet', snipId: s.id }))
  if (snipItems.length) {
    snipItems.push({ sep: true })
    snipItems.push({ label: t('sqlq.snipClear'), command: 'clear-snippets' })
  } else {
    snipItems.push({ label: t('sqlq.snipNone'), command: 'noop', disabled: true })
  }
  items.push({ label: t('sqlq.snipInsert'), sub: snipItems })
  // —— 通用编辑（Monaco / 系统级键位，固定不可改，这里只做提示）——
  sep()
  items.push({ label: t('tdv.revert'), command: 'undo', shortcut: 'Ctrl+Z' })
  items.push({ label: t('common.redo'), command: 'redo', shortcut: 'Ctrl+Y' })
  items.push({ label: t('common.cut'), command: 'cut', shortcut: 'Ctrl+X', disabled: !hasSel })
  items.push({ label: t('mdk.copy'), command: 'copy', shortcut: 'Ctrl+C', disabled: !hasSel })
  items.push({ label: t('common.paste'), command: 'paste', shortcut: 'Ctrl+V' })
  items.push({ label: t('common.selectAll'), command: 'select-all', shortcut: 'Ctrl+A' })
  // —— 设置（直达对应页签）：格式化效果不满意时，第一反应就是"去哪儿调"，
  //     手边这个右键菜单里能直接跳过去，不用再去翻右上角齿轮。
  sep()
  items.push({ label: t('sqlq.ctxEditorSettings'), command: 'open-editor-settings' })
  items.push({ label: t('sqlq.ctxFormatSettings'), command: 'open-format-settings' })

  edCtxSub.value = null
  edCtx.value = { visible: true, x: e.clientX, y: e.clientY, items }
  // 贴近视口边缘时自动回退，避免菜单被裁掉
  nextTick(() => {
    const el = document.querySelector('.ed-ctx-menu')
    if (!el) return
    const r = el.getBoundingClientRect()
    let x = edCtx.value.x
    let y = edCtx.value.y
    if (x + r.width > window.innerWidth - 4) x = Math.max(4, window.innerWidth - r.width - 4)
    if (y + r.height > window.innerHeight - 4) y = Math.max(4, window.innerHeight - r.height - 4)
    edCtx.value = { ...edCtx.value, x, y }
  })
}
const onEdCtxItem = (item) => {
  if (!item || item.sep || item.sub || item.disabled) return
  const ed = editorInstance
  closeEdCtx()
  // 设置类命令**不依赖编辑器实例**，所以放在 if (!ed) 之前 —— 编辑器还没就绪也照样能打开设置。
  // 走 MainView 监听的那个全局事件（dc-open-settings），与首页 MCP 卡「前往设置」同一条链路。
  if (item.command === 'open-editor-settings' || item.command === 'open-format-settings') {
    window.dispatchEvent(new CustomEvent('dc-open-settings', {
      detail: { tab: item.command === 'open-editor-settings' ? 'editor' : 'format' }
    }))
    return
  }
  if (!ed) return
  // **先还焦点再执行**：粘贴/剪切等剪贴板操作要求编辑器持有焦点
  //（navigator.clipboard.readText 在无焦点时直接失败，此前是先 trigger 后 focus，
  // 于是「粘贴」从自定义菜单触发时永远静默无效）
  ed.focus()
  const trigger = (id) => ed.trigger('ed-ctx', id, null)
  switch (item.command) {
    case 'run-sel': runSql(); break
    case 'run-all': runSqlAll(); break
    case 'format-sel': formatSelectedSql(); break
    case 'upper': transformSelectedSql(t => mapOutsideQuotes(t, seg => seg.toUpperCase())); break
    case 'lower': transformSelectedSql(t => mapOutsideQuotes(t, seg => seg.toLowerCase())); break
    case 'one-line': transformSelectedSql(t => mapOutsideQuotes(t, collapseSqlWs).trim()); break
    case 'comment': {
      const a = ed.getAction('editor.action.commentLine')
      if (a) a.run()
      break
    }
    case 'copy-in': copySelectionAsInList(); break
    case 'copy-one-line': {
      const sel = selTextOf(ed)
      if (sel) writeClipboard(collapseSqlWs(sel).trim(), t('sqlq.copyOneLineDone'))
      break
    }
    case 'select-stmt': selectCurrentStatement(); break
    case 'save-snippet': saveSnippet(); break
    case 'apply-snippet': {
      const sn = snippets.value.find(s => s.id === item.snipId)
      if (sn) applySnippet(sn)
      break
    }
    case 'clear-snippets':
      ElMessageBox.confirm(t('sqlq.snipClearConfirm'), t('sqlq.snipClear'), {
        confirmButtonText: t('common.delete'),
        cancelButtonText: t('common.cancel'),
        type: 'warning'
      }).then(() => {
        snippets.value = []
        snippetsTouched = true
        try { localStorage.removeItem(SNIP_LS) } catch { /* 存储不可用：本次界面上已清空 */ }
        writeBackendSetting(SNIP_BACKEND_KEY, '[]', 100)
      }).catch(() => { /* 取消 */ })
      break
    case 'undo': trigger('undo'); break
    case 'redo': trigger('redo'); break
    case 'cut': trigger('editor.action.clipboardCutAction'); break
    case 'copy': trigger('editor.action.clipboardCopyAction'); break
    case 'paste': {
      // 自实现粘贴：Monaco 内置粘贴动作依赖浏览器原生右键链路，自定义菜单下
      // navigator.clipboard.readText 需要「焦点 + 权限」，上面已补焦点；首次会弹
      // 一次剪贴板权限询问（允许后记住），拒绝或失败则回落到内置动作
      navigator.clipboard?.readText?.()
        .then((text) => {
          if (text) {
            ed.executeEdits('ed-ctx', [{ range: ed.getSelection(), text, forceMoveMarkers: true }])
          } else {
            trigger('editor.action.clipboardPasteAction')
          }
        })
        .catch(() => trigger('editor.action.clipboardPasteAction'))
      break
    }
    case 'select-all': trigger('editor.action.selectAll'); break
    default: break
  }
  ed.focus()
}

// 获取当前要执行的 SQL（语句级 ▶ > 翻页沿用 > 选中 > **光标所在语句**）
// reuseLast：翻页时沿用上次执行的 SQL。否则「执行全部 / 执行选中」之后翻页会再读一次
// 编辑器选区，出现「明明跑的是全部，翻到第 2 页却只跑了选中片段」的错位。
let lastExecSql = ''
// 结果表头排序的**下推基准**：不含 ORDER BY 的那条执行 SQL。
// 原来结果视图的排序只是对"已取回的这一页"做内存排序 —— 200 行里的最大值跟全表无关，
// 于是用户点日期列降序，看到的却还是几年前的数据（实测 362 万行的表里最新是 2026-11-06，
// 界面上停在 2022-09）。现在默认把 ORDER BY 交给数据库，翻页也沿用同一条。
let sortBaseSql = ''
// 正在用「带排序的 SQL」重跑：结果的 watch 别把表头排序状态清掉（否则箭头一闪就没）
let sortPushing = false
const getExecutableSql = (reuseLast = false) => {
  // 语句级 ▶ 的本次执行：最优先 —— 点击绿 ▶ 只跑那一条，且不动编辑器选区
  if (stmtRunSql) return stmtRunSql
  if (reuseLast && lastExecSql) return lastExecSql
  if (forceRunAll || !editorInstance) return sql.value.trim()
  const selection = editorInstance.getSelection()
  const selectedText = editorInstance.getModel().getValueInRange(selection).trim()
  if (selectedText) return selectedText
  // 没有选区时**默认只跑光标所在的那一段**（用户要求）：多段脚本里不必先全选再执行。
  // 与框线用同一判定（statementAtCursor）⇒ 框住的就是会跑的。要跑整段脚本用
  // 「执行全部」（右键菜单 / 快捷键），单段脚本这里返回 null，行为与以前完全一致。
  // 注意：光标不在任何语句上时这里会**退回整篇**（保证 AI 改写/单段脚本等调用方有兜底），
  // 「执行」按钮那条路另有 ensureRunTarget 把关，不会真的把整篇静默跑出去。
  const cur = statementAtCursor()
  return cur ? cur.text : sql.value.trim()
}

// 「执行全部」：忽略当前选中，强制跑整段脚本（右键菜单用）
let forceRunAll = false
const runSqlAll = () => {
  if (running.value) return
  forceRunAll = true
  Promise.resolve(runSql()).finally(() => { forceRunAll = false })
}

/**
 * 空编辑器统一拦截。
 *
 * 执行 / 格式化 / AI 分析都依赖编辑器里有内容，原来这几处是静默 return ——
 * 点完没有任何反馈，最容易被当成「按钮坏了」。
 */
const requireSql = () => {
  if (sql.value.trim()) return true
  ElMessage.warning(t('sqlq.editorEmptyInput'))
  return false
}

const setResultCancelled = () => {
  resultItems.value = []
  activeResultIdx.value = 0
  result.value = { columns: [], rows: [], success: false, message: t('sqlq.canceled'), executeTime: elapsedTime.value }
}

// 展示单条结果（原有执行路径）
const showSingleResult = (res) => {
  resultItems.value = []
  activeResultIdx.value = 0
  if (res && res.success) {
    result.value = res
    if (res.rowCount === 0 && !res.columns.length && res.affectedRows >= 0) {
      // 后端的 message 是英文（"Query OK, N rows affected"）—— 提示按界面语言走词典
      ElMessage.success(t('sqlq.affectedOk', { n: res.affectedRows }))
    }
  } else {
    result.value = res || { columns: [], rows: [], success: false, message: t('ai.runFailed'), executeTime: 0 }
    if (result.value.message === t('sqlq.canceled')) return
    // 执行失败不弹全局浮窗，完整错误交由下方结果面板展示（避免编辑器中部堆叠提示）
    ElMessageBoxWithFix(result.value.message || t('ai.runFailed'))
  }
}

// 展示批量（多段）结果：每段语句一个 tab，tab 之间切换仅切换数据源展示。
// 每段带 `sql`（段落原文）与真实 totalCount（后端统计）—— 支持按段翻页
const showBatchResult = (b) => {
  const results = (b && Array.isArray(b.results)) ? b.results : []
  if (!results.length) {
    showSingleResult(b || { columns: [], rows: [], success: false, message: t('ai.runFailed'), executeTime: 0 })
    return
  }
  resultItems.value = results.map((r, i) => ({
    label: t('sqlq.resultN', { n: i + 1 }),
    res: r,
    // 段落原文：翻到第 N 页时只重跑这一段（整批重跑会把写入语句再执行一遍）
    segmentSql: r.sql || '',
    page: 1
  }))
  activeResultIdx.value = 0
  result.value = results[0]
  resMaskSql.value = results[0].sql || ''
  // 首个 tab 若总数未知，异步补齐（后端批量路径也不再同步 COUNT）
  fetchCountFor(result.value, results[0].sql || '')
  // 编辑器文本含多段但实际仅拆出单段（例程块 / 注释等）：按单结果做收尾提示
  if (results.length === 1) {
    const only = results[0]
    if (only.success && only.rowCount === 0 && !only.columns.length && only.affectedRows >= 0) {
      // 与单条路径同口径：后端的英文回执按界面语言走词典
      ElMessage.success(t('sqlq.affectedOk', { n: only.affectedRows }))
    } else if (!only.success && only.message !== t('sqlq.canceled')) {
      ElMessageBoxWithFix(only.message || t('ai.runFailed'))
    }
  }
}

// 切换到第 i 条结果 tab（resultItems 数据源切换，表格列宽/虚拟滚动自动重算）
const selectResultTab = (i) => {
  const item = resultItems.value[i]
  if (!item) return
  if (i === activeResultIdx.value && result.value === item.res) return
  // 结果页签 ↔ 语句页签联动：点「结果 N」就把编辑器定位并选中第 N 条语句 ——
  // 与顶部「语句 N」用的是同一个 gotoStatement（选中整段 + 滚动居中 + 聚焦），行为完全一致。
  // 对应关系靠**顺序**：两边都出自同一套"按分号切句"，results 是 statements 的有序前缀
  //（某条失败即中断，见后端 query.rs），所以下标天然一一对应。
  // 注意：若执行的是"选中的片段"，下标是片段内的序号 —— 与整篇语句列表会有偏差，
  // 这种情况定位可能不准（与执行失败时的 markErrorStatement 是同一处历史偏差，暂不处理）。
  const stmt = stmtBreadcrumbs.value[i]
  if (stmt) gotoStatement(stmt)
  activeResultIdx.value = i
  result.value = item.res
  resMaskSql.value = item.segmentSql || item.res?.sql || '' // 每个结果段的脱敏按自己的表命中
  // 换结果集 ⇒ 行号基准变了，编辑缓冲作废（快照守卫也会拦过期提交）
  discardEdits()
  // 切到的 tab 若总数未知，异步补齐（只数当前展示的段，不并发数全部）
  fetchCountFor(result.value, item.segmentSql || item.res?.sql || '')
  // 不同结果集独立分页：切换 tab 恢复到该段自己的页码
  currentPage.value = item.page || 1
  clearResultRowSelection()
  resultActiveCell.value = null
  resultSortKeys.value = []
  unsortedRows.value = (result.value?.rows || []).slice()
  hiddenResultCols.value = new Set()
  clearColSelect()
}

// ===== 写语句识别 =====
// 「写 SQL 拦截」看的是**语句**（见 WRITE_SQL_RE），执行前的拦截判定在 runSql 里走
// guardConnWrite（只读连接一律拦；生产连接跟随「生产库保护」开关）。
// 另有一条独立的「危险 SQL 确认」（DELETE/DROP/TRUNCATE…，设置里可关）仍在后面生效。
const WRITE_SQL_RE = /^\s*(insert|update|delete|replace|merge|truncate|drop|alter|create|rename|grant|revoke|load\s+data|set\s+(global|persist|password))\b/i
// 过程调用（EXEC / CALL）单独判：生产库排障要跑 sp_who2 / sp_helpdb / sp_lock 这类
// **只读**系统过程，一律按写拦掉的话，运维连"谁在锁表"都查不了（与后端 sql::classify 同一口径）。
const PROC_CALL_RE = /^\s*(exec|execute|call)\b/i
const READ_ONLY_PROC_RE = /\b(sp_who2?|sp_whoisactive|sp_lock|sp_help\w*|sp_columns|sp_tables|sp_spaceused|sp_databases|sp_server_info|sp_statistics|sp_pkeys|sp_fkeys|sp_stored_procedures)\b/i
// DBCC 的只读子命令（查日志空间 / 统计信息 / 连接在跑什么）
const READ_ONLY_DBCC_RE = /^\s*dbcc\s+(sqlperf|show_statistics|inputbuffer|outputbuffer|opentran|proccache|showcontig|checkdb|checktable|checkalloc|checkcatalog|checkfilegroup|checkident|dbinfo|useroptions|tracestatus|errlog|showfilestats)\b/i
const BARE_PROC_RE = /^\s*sp_[a-z0-9_]+\s*(;|$)/i
const isWriteSql = (text) => String(text || '')
  .split('\n')
  .map(line => line.replace(/--.*$/, '').trim())
  .filter(Boolean)
  .some((line) => {
    if (READ_ONLY_DBCC_RE.test(line)) return false
    if (PROC_CALL_RE.test(line)) return !READ_ONLY_PROC_RE.test(line)
    // SQL Server 允许省略 EXEC 直接写过程名（sp_who2）
    if (BARE_PROC_RE.test(line)) return !READ_ONLY_PROC_RE.test(line)
    return WRITE_SQL_RE.test(line)
  })
// NoSQL（Mongo/Redis）写命令识别：比 SQL 宽松 —— 方法名（insertOne/updateMany/drop…）
// 与 Redis 写动词（SET/DEL/HSET/EXPIRE…）。只用于闸门判定：连接既非只读也未标生产时无感。
const WRITE_NOSQL_RE = /\.(insert|insertone|insertmany|update|updateone|updatemany|replaceone|delete|deleteone|deletemany|remove|drop|renamecollection|createindex|createcollection|bulkwrite|findandmodify)\b|\b(set|setnx|setex|getset|getdel|del|unlink|hset|hsetnx|hmset|hdel|lpush|rpush|lpushx|rpushx|lset|linsert|ltrim|lpop|rpop|sadd|srem|spop|sinterstore|sunionstore|sdiffstore|zadd|zincrby|zrem|zremrangebyrank|zremrangebyscore|zinterstore|zunionstore|incr|incrby|incrbyfloat|decr|decrby|append|setrange|mset|msetnx|expire|pexpire|expireat|persist|rename|renamenx|flushdb|flushall|swapdb|move|migrate|restore|copy)\b/i
const isWriteNoSql = (text) => WRITE_NOSQL_RE.test(String(text || ''))

// ===== 写操作影响行预览：UPDATE/DELETE 执行前先算「将影响多少行」=====
// DELETE → 直接包一层 COUNT；UPDATE → 截取 WHERE 段包 COUNT（字符串里再出现 where 的
// 概率很低，估算口径，弹窗里标明「预估」）。无 WHERE 条件时特别提示全表影响。
const writeCountSql = (stmt) => {
  const s = stripLeadingComments(stmt).replace(/;\s*$/, '')
  let m = s.match(/^delete\s+from\s+(`[^`]+`|"[^"]+"|\[[^\]]+\]|[\w.]+)\s*(where[\s\S]*)?$/i)
  if (m) return `select count(*) as cnt from ${m[1]} ${m[2] || ''}`.trim()
  m = s.match(/^update\s+(`[^`]+`|"[^"]+"|\[[^\]]+\]|[\w.]+)\s+set\s+[\s\S]*$/i)
  if (m) {
    const wm = s.match(/\swhere\s([\s\S]*)$/i)
    return wm
      ? `select count(*) as cnt from ${m[1]} where ${wm[1]}`
      : `select count(*) as cnt from ${m[1]}`
  }
  return null
}
/** 语句类型（摘要里用）：只取首关键字，白名单之外一律算「其它写操作」 */
const writeKindOf = (stmt) => {
  const m = stripLeadingComments(stmt).trim().replace(/^\(\s*/, '')
    .match(/^(update|delete|insert|replace|merge|truncate|drop|alter|create|rename|grant|revoke|call|exec|execute|load)\b/i)
  return m ? m[1].toUpperCase() : 'OTHER'
}

const escHtml = (s) => String(s == null ? '' : s).replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]))

/**
 * 写操作确认（**只在「安全确认」开启时调用**，关系型）。
 *
 * 两个问题一起改掉了：
 * 1. 原来这里对任何写 SQL **无条件**弹窗 —— 用户把「生产保护」「安全确认」都关掉也照弹，
 *    设置看着像没生效（真机反馈）。现在由 `confirmDanger` 控制；它也是设置页那句话
 *    「DELETE / DROP / TRUNCATE 等操作前二次确认」的唯一出口。
 * 2. 原来弹窗里贴 SQL 原文（截断 90 字符）—— 一条 UPDATE 动辄几百字符，塞进对话框只看得到
 *    半句，反而看不清重点。现在只讲**是什么操作、会动多少行、有没有不带条件的**。
 *
 * opts.ai = 这次语句是 AI 从中文描述转出来的（`opts.origin` 原始描述）：用户还没见过这条 SQL，
 * 弹窗里把描述与生成语句都摆出来，确认后才会执行。
 *
 * 返回 true=继续执行；false=用户取消。
 */
const confirmWriteBeforeRun = async (execSql, connId, db, opts = {}) => {
  const stmts = splitSqlStatements(execSql)
  if (!stmts.length) return true
  const kinds = new Map()
  const previews = []
  let noWhere = 0
  let destructive = false
  for (const stmt of stmts) {
    const kind = writeKindOf(stmt)
    kinds.set(kind, (kinds.get(kind) || 0) + 1)
    if (kind === 'DROP' || kind === 'TRUNCATE') destructive = true
    const countSql = writeCountSql(stmt)
    if (!countSql) continue
    // 无筛选条件的 UPDATE / DELETE：全表受影响，必须单独提一句
    const bare = (kind === 'DELETE' && !/\bwhere\b/i.test(stmt))
      || (kind === 'UPDATE' && !/\bwhere\b/i.test(stmt))
    if (bare) noWhere += 1
    let count = null
    try {
      const r = await executeSql(connId, countSql, db, null, null, 1, 10, true, uiSessionCount)
      const v = r && r.rows && r.rows[0] ? Object.values(r.rows[0])[0] : null
      if (typeof v === 'number') count = v
      else if (v != null && !isNaN(Number(v))) count = Number(v)
    } catch { /* 预估失败按未知处理 */ }
    previews.push({ kind, count })
  }

  const summary = [...kinds.entries()]
    .map(([kind, n]) => t('sqlq.writePreviewKind', { n, kind: kind === 'OTHER' ? t('sqlq.writePreviewOther') : kind }))
    .join(t('sqlq.writePreviewSep'))

  const lines = previews.map(({ kind, count }) => (count == null
    ? t('sqlq.writePreviewRowUnknown', { kind })
    : t('sqlq.writePreviewRow', { kind, count: count.toLocaleString() })))

  const warns = []
  if (noWhere) warns.push(t('sqlq.writePreviewNoWhere', { n: noWhere }))
  if (destructive) warns.push(t('sqlq.writePreviewDestructive'))

  const block = (text, bg, color) => `<div style="margin-top:10px;padding:8px 10px;border-radius:6px;background:${bg};color:${color};line-height:1.7">${text}</div>`
  const ai = !!(opts && opts.ai)
  // AI 生成的语句：把原始中文描述与生成 SQL 原样摆出来（转义后再进 HTML），
  // 让用户在确认前真正看见这条写语句 —— 而不是只看到「1 条 UPDATE」。
  const preBox = (text, mono) => `<div style="margin-top:6px;padding:8px 10px;border-radius:6px;background:#f5f7fa;color:#303133;line-height:1.6;white-space:pre-wrap;word-break:break-word;max-height:240px;overflow:auto;${mono ? 'font-family:Consolas,Menlo,monospace;font-size:12px;' : ''}">${escHtml(text)}</div>`
  const aiBlocks = ai ? [
    opts.origin ? `<div style="margin-top:10px;font-size:12px;color:#909399">${escHtml(t('sqlq.writePreviewAiOrigin'))}</div>${preBox(opts.origin, false)}` : '',
    `<div style="margin-top:10px;font-size:12px;color:#909399">${escHtml(t('sqlq.writePreviewAiSql'))}</div>${preBox(execSql, true)}`
  ].join('') : ''
  const html = [
    '<div style="text-align:left;line-height:1.75">',
    `<div>${t(ai ? 'sqlq.writePreviewAiLead' : 'sqlq.writePreviewLead', { n: stmts.length, summary })}</div>`,
    aiBlocks,
    lines.length ? block(lines.join('<br>'), '#f5f7fa', '#606266') : '',
    ...warns.map((w) => block(`⚠ ${w}`, '#fef0f0', '#e34d4d')),
    `<div style="margin-top:12px;font-size:12px;color:#909399">${t('sqlq.writePreviewNote')}</div>`,
    '</div>'
  ].join('')

  try {
    await ElMessageBox.confirm(html, ai ? t('sqlq.writePreviewAiTitle') : t('sqlq.writePreviewTitle'), {
      type: 'warning',
      dangerouslyUseHTMLString: true,
      customClass: 'sqlq-wide-box',
      confirmButtonText: t('sqlq.writePreviewRun'),
      cancelButtonText: t('common.cancel'),
      closeOnClickModal: false,
      closeOnPressEscape: false
    })
    return true
  } catch { return false }
}

// ===== 模板变量：SQL 里带 :name 占位符时，执行前弹窗填参 =====
// 提取/替换都走 mapOutsideQuotes（字符串字面量里的 "12:30" 不会被当成变量）。
// 值按名称记忆（localStorage），数字直写、null 置 NULL、其余按字符串字面量转义。
let varValuesOnce = null
let pendingRunParams = null
let pendingDefaults = null
const varDialog = ref({ visible: false, vars: [], values: {}, defs: {}, hints: {} })
// 变量管理弹窗（预定义变量库：变量名/默认值/备注；存 dbmind.db，见 utils/sqlTplVars）
const tplVarOpen = ref(false)
const extractSqlVars = (text) => {
  const found = []
  const seen = new Set()
  mapOutsideQuotes(text, (seg) => {
    const re = /(?<![:@\w]):([a-z_][\w$]*)/gi
    let m
    while ((m = re.exec(seg))) {
      if (!seen.has(m[1].toLowerCase())) { seen.add(m[1].toLowerCase()); found.push(m[1]) }
    }
    return seg
  })
  return found
}
// 类型感知替换：字面量形态由「变量库显式类型 > :var 前面的列类型 > 输入推断」决定。
// 纯函数实现在 utils/sqlLiteral.js（56 组直测用例）；opts 见 buildVarSubOpts。
const substituteVars = (text, values, opts) => replaceVars(text, values, opts)

// —— 执行前的类型上下文 ——
// `:var` 关联到的列（col = :v / col in (:v)）按列元数据分类；变量库显式类型优先。
// 列查询失败（无权限/连接抖动）静默退回输入推断，不挡执行。
let varSubOpts = { dialect: '', colTypes: {}, varTypes: {}, hints: {}, warnings: [] }
const varKindHintKey = (k) => ({ string: 'sqlq.varKindString', number: 'sqlq.varKindNumber', bool: 'sqlq.varKindBool' }[k] || '')
const flushVarWarns = () => {
  const ws = [...new Set(varSubOpts.warnings || [])]
  varSubOpts = { ...varSubOpts, warnings: [] }
  if (ws.length) ElMessage.warning(t('sqlq.varKindFallback', { names: ws.join(', ') }))
}
const buildVarSubOpts = async (sql, vars) => {
  const connId = selectedConnId.value || props.conn?.id
  const conn = connForGuard.value || props.conn
  const opts = { dialect: connDialectOf(conn?.type), colTypes: {}, varTypes: {}, hints: {}, warnings: [] }
  // 变量库显式类型（用户意志最高）
  vars.forEach((v) => {
    const ty = String(findTplVar(v)?.type || '').toLowerCase()
    if (ty === 'string' || ty === 'number' || ty === 'bool') {
      opts.varTypes[v.toLowerCase()] = ty
      opts.hints[v] = ty
    }
  })
  // `:var` 前面的列 → FROM/JOIN 表 → 列元数据
  const colByVar = {}
  const tables = new Set()
  mapOutsideQuotes(sql, (seg) => {
    const tre = /\b(?:from|join)\s+([`"\[]?[\w$]+[`"\]]?(?:\s*[.:]\s*[`"\[]?[\w$]+)*)/gi
    let m
    while ((m = tre.exec(seg))) {
      const last = m[1].replace(/[`"\[\]]/g, '').split(/[.:]/).pop()
      if (last && !/^(select|dual)$/i.test(last)) tables.add(last)
    }
    const vre = /(?<![:@\w]):([a-z_][\w$]*)/gi
    let vm
    while ((vm = vre.exec(seg))) {
      const ctx = varContextOf(seg.slice(0, vm.index))
      if (ctx?.col) colByVar[vm[1].toLowerCase()] = ctx.col
    }
    return seg
  })
  const need = [...new Set(Object.values(colByVar))].filter((c) => !opts.colTypes[c])
  if (need.length && tables.size) {
    const lists = await Promise.all([...tables].map((t) =>
      listColumns(connId, dbScope.value, t).catch(() => [])))
    const colKind = {}
    lists.forEach((list) => (Array.isArray(list) ? list : []).forEach((c) => {
      if (!c || typeof c === 'string' || !c.name || !c.type) return
      colKind[String(c.name).toLowerCase()] = classifyColType(c.type)
    }))
    vars.forEach((v) => {
      // colTypes 以**列名**为键（replaceVars 的 kindOf 用 :var 左侧列名查表），不是变量名
      const col = colByVar[v.toLowerCase()]
      const k = col && colKind[col]
      if (k && !opts.varTypes[v.toLowerCase()]) { opts.colTypes[col] = k; opts.hints[v] = k }
    })
  }
  return opts
}
const openVarDialog = (vars, known = {}, hints = {}) => {
  // known = 变量库里已有默认值的那些变量（本轮执行直接用，不进弹窗）；弹窗只收缺失的
  pendingDefaults = known || {}
  const remembered = readVarValues()
  const values = {}
  const defs = {}
  vars.forEach((v) => {
    values[v] = remembered[v] || ''
    defs[v] = ''
  })
  // hints：每个变量最终按什么类型生成字面量（列推断/变量库显式），填错类型一眼能看到
  varDialog.value = { visible: true, vars, values, defs, hints }
}
const onVarConfirm = () => {
  const d = varDialog.value
  const missing = d.vars.filter((v) => !(d.values[v] || '').trim())
  if (missing.length) { ElMessage.warning(t('sqlq.varMissing', { n: missing.length })); return }
  // 记住这次填的值（落 dbmind.db，按变量名），并把填过的值补进变量库的「默认值」列：
  // 下次执行同变量不再弹窗。两条都是写库，失败只影响"下次还要再填"，不挡这次执行。
  const vals = {}
  d.vars.forEach((v) => { vals[v] = d.values[v] })
  const list = readTplVars().map((x) => ({ name: x.name, value: x.value, note: x.note }))
  d.vars.forEach((v) => {
    const val = String(d.values[v] || '').trim()
    const hit = list.find((x) => String(x.name || '').toLowerCase() === v.toLowerCase())
    if (hit) hit.value = val
    else list.push({ name: v, value: val, note: '' })
  })
  Promise.all([saveVarValues(vals), saveTplVars(list)])
    .then(() => scheduleTplVarDecos())
    .catch(() => { /* 写库失败：这次照常执行，值已在 varValuesOnce 里 */ })
  varValuesOnce = { ...(pendingDefaults || {}), ...d.values }
  pendingDefaults = null
  d.visible = false
  const p = pendingRunParams || {}
  pendingRunParams = null
  runSql(p.page || 1, p.size || pageSize.value, p.batchable !== false)
}
const onVarCancel = () => {
  varDialog.value.visible = false
  pendingRunParams = null
  pendingDefaults = null
}

// ===== 中文描述直接转 SQL（NL→SQL）=====
// 编辑器里写的不是 SQL 而是中文描述时（判定见 utils/sqlNl.isNaturalLanguageInput），
// 点「执行 / Ctrl+Enter」先用大模型转成 SQL：生成结果回填编辑器（替换掉中文描述，可看、可改），
// 再走下面**同一条执行链路** —— 只读/生产闸门、模板变量、写操作确认、执行历史全部照旧。
// 增删改语句在这里额外**无条件**弹一次写操作确认（哪怕设置里关了「安全确认」）：
// 用户写的是中文，动手前必须先看见 AI 生成的那条写 SQL。
let nlSeq = 0

/** 本次「执行」要先转 SQL 的自然语言目标：选中优先（与执行选区同口径）→ 光标所在语句 → 整篇。
 *
 *  范围里可能只有一段中文描述，也可能是「已有 SQL + 多条中文描述」的混合脚本：
 *  - 整段就是中文描述：整段作为一个目标替换（保持原来的选区/语句/整篇替换语义，`whole: true`）；
 *  - 混合/多语句：逐段挑出中文描述的语句分别转换，已有 SQL 语句原样保留。
 *  返回的目标按原偏移从前往后排列；外层在逐段编辑时同步平移后续偏移。 */
const nlPlan = () => {
  const ed = editorInstance
  const model = ed && ed.getModel ? ed.getModel() : null
  if (!ed || !model) {
    const full = sql.value.trim()
    if (!full || !isNaturalLanguageInput(full)) return null
    return { scope: 'all', scopeStart: 0, scopeEnd: full.length, whole: true, targets: [{ text: full, mode: 'all' }] }
  }
  let scope = 'all'
  let raw = ''
  let base = 0
  let replaceMode = 'all'
  let stmtHit = null
  if (!forceRunAll) {
    const sel = ed.getSelection()
    if (sel && !sel.isEmpty()) {
      const selected = model.getValueInRange(sel)
      if (selected.trim()) {
        scope = 'sel'
        raw = selected
        base = model.getOffsetAt(sel.getStartPosition())
        replaceMode = 'sel'
      }
    }
    if (!raw) {
      const cur = statementAtCursor()
      if (cur && String(cur.text || '').trim()) {
        scope = 'stmt'
        raw = cur.text
        base = cur.start
        replaceMode = 'stmt'
        stmtHit = cur
      }
    }
  }
  if (!raw) {
    raw = model.getValue() || ''
    base = 0
    scope = 'all'
    replaceMode = 'all'
  }
  const trimmed = raw.trim()
  if (!trimmed) return null
  // 多条语句：逐段处理 —— 中文描述的段各自转 SQL，已有 SQL 原样保留
  // （即使整段以中文开头，只要用分号分成了多条语句，也应按条分别生成）
  const ranges = splitSqlStatementRanges(raw)
  if (ranges.length > 1) {
    const targets = ranges
      .filter((r) => isNaturalLanguageInput(r.text))
      .map((r) => ({
        text: r.text,
        mode: 'range',
        range: { start: base + r.start, end: base + r.end }
      }))
    if (!targets.length) return null
    return { scope, scopeStart: base, scopeEnd: base + raw.length, whole: false, targets }
  }
  if (!isNaturalLanguageInput(trimmed)) return null
  const target = replaceMode === 'stmt' && stmtHit
    ? { text: trimmed, mode: 'stmt', range: stmtHit }
    : replaceMode === 'sel'
      ? { text: trimmed, mode: 'sel' }
      : { text: trimmed, mode: 'all' }
  return { scope, scopeStart: base, scopeEnd: base + raw.length, whole: true, targets: [target] }
}

/** 模型没能生成 SQL：把原因和「建议这样提问」排成清晰的块注释写进编辑器，原句留在下面可直接改 */
const buildNlFailText = (reason, origin) => {
  const lines = [
    t('sqlq.nl2sqlFailHeading'),
    t('sqlq.nl2sqlFailLead'),
    '',
    t('sqlq.nl2sqlFailReasonLabel'),
    ...wrapCommentText(reason, 64).map((l) => (l ? '  ' + l : '')),
    '',
    t('sqlq.nl2sqlFailTipsLabel'),
    '  ' + t('sqlq.nl2sqlFailTip1'),
    '  ' + t('sqlq.nl2sqlFailTip2'),
    '  ' + t('sqlq.nl2sqlFailTip3'),
    '  ' + t('sqlq.nl2sqlFailTip4')
  ]
  return `${blockComment(lines)}\n${origin}`
}

/** 模型没法确定要用的表/字段/口径时：弹窗（候选胶囊 + 可搜索/自定义下拉）收集补充信息 */
const nlClarify = ref({ visible: false, items: [], origin: '', submitting: false })
let nlClarifyResolve = null
const askNlClarify = (items, origin) => new Promise((resolve) => {
  nlClarifyResolve = resolve
  nlClarify.value = { visible: true, items, origin, submitting: false }
})
const onNlClarifySubmit = (payload) => {
  const resolve = nlClarifyResolve
  nlClarifyResolve = null
  nlClarify.value.visible = false
  if (resolve) resolve(payload)
}
const onNlClarifyCancel = () => {
  const resolve = nlClarifyResolve
  nlClarifyResolve = null
  nlClarify.value.visible = false
  if (resolve) resolve(null)
}
/** 把用户的补充答案拼进原始描述：保留原句 + 逐条列出已确认的信息 */
const buildNlClarifyPrompt = (desc, answered) => {
  if (!answered.length) return desc
  const lines = answered.map((x) => `- ${x.label}：${x.value}`)
  return `${desc}\n\n补充信息（用户已确认）：\n${lines.join('\n')}`
}

/** 调 /api/ai/nl2sql：
 *  成功 → { sql, write }；信息不足需追问 → { clarify, message }；模型没写 SQL 只给说明 → { nosql: true, message }；
 *  请求失败已提示 → null */
const convertNlToSql = async (text, opts = {}) => {
  const seq = ++nlSeq
  nlConverting.value = true
  try {
    const payload = {
      prompt: text,
      connectionId: selectedConnId.value || props.conn?.id,
      database: dbScope.value || undefined,
      modelId: selectedAiModelId.value || undefined
    }
    if (Array.isArray(opts.tables) && opts.tables.length) payload.tables = opts.tables
    const res = await aiNl2sql(payload)
    if (seq !== nlSeq) return null
    const generated = String(res?.sql || '').trim()
    if (res && res.success && generated) {
      // 后端已校验过；这里再兜一层：不是 SQL 的说明文字绝不进执行链路
      if (!looksLikeSql(generated)) return { nosql: true, message: res.message || generated }
      return { sql: generated, write: res.write === true }
    }
    const clarify = Array.isArray(res?.clarify) ? res.clarify.filter((x) => x && x.key) : []
    if (clarify.length) return { clarify, message: res?.message || '' }
    const why = res?.message || (generated && !looksLikeSql(generated) ? generated : '')
    if (why) return { nosql: true, message: why }
    ElMessage.error(t('sqlq.nl2sqlFailed'))
    return null
  } catch (e) {
    if (seq === nlSeq) ElMessage.error(e?.message || e?.toString?.() || t('sqlq.nl2sqlFailed'))
    return null
  } finally {
    if (seq === nlSeq) nlConverting.value = false
  }
}

/** 把编辑器里的中文描述替换成生成的 SQL：走编辑器编辑保留 Ctrl+Z 撤销；光标落到 SQL 末尾 */
const replaceNlText = (target, newSql) => {
  const ed = editorInstance
  const model = ed && ed.getModel ? ed.getModel() : null
  if (!ed || !model) { sql.value = newSql; return }
  let range = model.getFullModelRange()
  if (target.mode === 'sel') {
    const sel = ed.getSelection()
    if (sel && !sel.isEmpty() && model.getValueInRange(sel).trim() === target.text) range = sel
  } else if (target.mode === 'range' && target.range && typeof target.range.start === 'number') {
    // 上一轮已替换过（例如补充信息后把原句更新成最新版）：按上次写入的偏移继续替换同一段
    const p1 = model.getPositionAt(target.range.start)
    const p2 = model.getPositionAt(target.range.end)
    range = model.getFullModelRange().setStartPosition(p1.lineNumber, p1.column).setEndPosition(p2.lineNumber, p2.column)
  } else if (target.mode === 'stmt' && target.range && typeof target.range.start === 'number') {
    const p1 = model.getPositionAt(target.range.start)
    const p2 = model.getPositionAt(target.range.end)
    range = model.getFullModelRange().setStartPosition(p1.lineNumber, p1.column).setEndPosition(p2.lineNumber, p2.column)
  } else if ((model.getValue() || '').trim() !== target.text) {
    range = model.getFullModelRange()
  }
  const startOffset = model.getOffsetAt(range.getStartPosition())
  const lenBefore = model.getValueLength()
  const oldEnd = model.getOffsetAt(range.getEndPosition())
  ed.pushUndoStop()
  ed.executeEdits('dbmind-nl2sql', [{ range, text: newSql, forceMoveMarkers: true }])
  ed.pushUndoStop()
  sql.value = model.getValue()
  // 编辑器可能把换行规范成 CRLF：用编辑前后的模型长度差算真实写入长度，
  // 直接拿 newSql.length 会少算换行，下一次替换只覆盖一段，旧文本尾巴会残留
  const newEnd = oldEnd + (model.getValueLength() - lenBefore)
  // 记住刚写入的这一段：后续同一次「执行」里再回填（补充信息更新 / 最终 SQL）仍替换同一段
  target.mode = 'range'
  target.range = { start: startOffset, end: newEnd }
  target.text = newSql
  const endPos = model.getPositionAt(Math.min(newEnd, model.getValueLength()))
  ed.setPosition(endPos)
  ed.revealLineInCenter(endPos.lineNumber)
  ed.focus()
}

/** 把单个中文描述目标转成 SQL 并回填编辑器；成功返回 `{ origin, sql, write }`，取消/失败返回 null */
const convertNlTarget = async (target) => {
  // 编辑器里可能带着上一轮的建议注释：只把用户描述（去掉注释）发给模型
  const desc = stripLeadingComments(target.text).trim() || target.text
  const answered = []
  const focusTables = []
  let latestPrompt = desc
  let conv = null
  for (let round = 0; round < 3; round++) {
    conv = await convertNlToSql(latestPrompt, { tables: focusTables })
    if (!conv) return null
    if (!conv.clarify) break
    if (round === 2) {
      // 连续追问两轮仍写不出：落到编辑器注释，不再无限追问
      replaceNlText(target, buildNlFailText(conv.message || t('sqlq.nl2sqlClarifyMax'), latestPrompt))
      ElMessage.warning(t('sqlq.nl2sqlNoSqlToast'))
      return null
    }
    const picked = await askNlClarify(conv.clarify, latestPrompt)
    if (!picked) return null
    for (const item of conv.clarify) {
      const value = picked.answers ? picked.answers[item.key] : null
      if (value == null || value === '' || (Array.isArray(value) && !value.length)) continue
      const label = item.label || item.key
      const valueText = Array.isArray(value) ? value.join(t('sqlq.writePreviewSep')) : String(value)
      const hit = answered.find((x) => x.label === label)
      if (hit) hit.value = valueText
      else answered.push({ label, value: valueText })
    }
    for (const tb of (picked.tables || [])) {
      if (!focusTables.some((x) => String(x).toLowerCase() === String(tb).toLowerCase())) focusTables.push(tb)
    }
    // 选完就先把编辑器里的原问题更新成最新版（含已确认的补充信息），
    // 后续若取消或再追问，用户看到的始终是最新描述
    latestPrompt = buildNlClarifyPrompt(desc, answered)
    replaceNlText(target, latestPrompt)
  }
  if (!conv) return null
  if (conv.nosql) {
    replaceNlText(target, buildNlFailText(conv.message, latestPrompt))
    ElMessage.warning(t('sqlq.nl2sqlNoSqlToast'))
    return null
  }
  // 生成的 SQL 先按「格式化」按钮同一套规则排版再回填；格式化失败就用原文
  let formattedSql = conv.sql
  try {
    const fmt = smartFormatSqlEx(conv.sql, getEditorSettings(), fmtDialect.value)
    if (fmt && fmt.text && fmt.text.trim()) formattedSql = fmt.text
  } catch (e) { /* 保持原文 */ }
  formattedSql = formattedSql.trim()
  // AI 生成的 SQL 自动补分号：多条描述混排时每段边界明确，也方便用户继续追加语句
  if (formattedSql && !/;\s*$/.test(formattedSql)) formattedSql += ';'
  // 最新版问题（原句 + 补充信息）留成 SQL 上方的块注释；执行仍用纯 SQL，注释不影响执行
  replaceNlText(target, withNlComment(latestPrompt, formattedSql))
  return { origin: latestPrompt, sql: formattedSql, write: conv.write === true }
}

// overrideSql：本次要执行的 SQL（排序下推 / 翻页沿用排序时由外部给），不给就走编辑器
const runSql = async (page = 1, size = pageSize.value, batchable = true, overrideSql = '') => {
  // 未选数据源：温和提示后直接返回 —— 别让 props.conn 的空指针异常跑进错误面板
  if (!(selectedConnId.value || props.conn?.id)) { ElMessage.info(t('sqlq.pickConnFirst')); return }
  if (running.value || nlConverting.value) return

  if (!overrideSql && !requireSql()) return
  // 首次执行先过一道「目标段」校验：多段脚本 + 无选区 + 光标不在任何语句上 ⇒ 拒绝
  // （排序重跑/翻页用的是外部给的 SQL，不参与这条校验）
  if (page === 1 && !overrideSql && !ensureRunTarget()) return

  // 中文描述 → SQL：只在「首次执行、非外部指定 SQL、非单语句 ▶」时判断；选定范围内已有 SQL
  // 原样保留，只把中文描述的语句逐段转 SQL（多条混排也各自转换）。模型信息不足时弹窗让用户
  // 选表/字段/补口径（最多追问 2 轮）；仍写不出 SQL 就把原因 + 提问建议以注释写进编辑器，
  // 原句留在下面让用户改（不弹窗、不执行）。
  let nlInput = ''
  let nlSql = ''
  let nlWriteHint = false
  if (page === 1 && !overrideSql && !stmtRunSql) {
    const plan = nlPlan()
    if (plan && plan.targets.length) {
      if (isNoSql.value) { ElMessage.info(t('sqlq.nl2sqlUnsupported')); return }
      // AI 没配置时与其它 AI 按钮一致：弹「去设置」而不是静默失败
      if (!(await ensureAiConfigured())) return
      const ed = editorInstance
      const model = ed && ed.getModel ? ed.getModel() : null
      const origins = []
      let singleSql = ''
      let delta = 0
      // 多段目标按原顺序逐个转换：前面段落下标变了，后面的偏移同步平移
      for (const target of plan.targets) {
        if (target.range) {
          target.range.start += delta
          target.range.end += delta
        }
        const lenBefore = model ? model.getValueLength() : 0
        const res = await convertNlTarget(target)
        if (!res) return
        if (model) delta += model.getValueLength() - lenBefore
        origins.push(res.origin)
        if (res.write) nlWriteHint = true
        singleSql = res.sql
      }
      nlInput = origins.join('\n\n')
      if (plan.targets.length === 1 && plan.whole) {
        nlSql = singleSql
      } else if (model) {
        // 混合脚本：回填后的整段（选区/整篇）就是本次要执行的 SQL
        nlSql = model.getValue().slice(plan.scopeStart, plan.scopeEnd + delta).trim()
      } else {
        nlSql = singleSql
      }
      ElMessage.success(t('sqlq.nl2sqlDone'))
    }
  }
  const nlConverted = !!nlInput
  // 有未提交的单元格修改：翻页/重跑会使行号失效 —— 确认放弃才继续
  if (pendingEdits.value.length) {
    try {
      await ElMessageBox.confirm(t('sqlq.editsLoseWarn', { n: pendingEdits.value.length }), t('sqlq.editsLoseTitle'), {
        confirmButtonText: t('sqlq.discardEdits'),
        cancelButtonText: t('common.cancel'),
        type: 'warning'
      })
    } catch { return }
    discardEdits()
  }
  let execSql = nlSql || overrideSql || getExecutableSql(page !== 1)
  if (!execSql) return
  // 模板变量：一次性值已在手（确认弹窗后重入）就替换；否则变量库有默认值的直接套用，
  // 缺的才弹窗收参（确认后自动存入变量库，下次同变量不再弹）
  if (varValuesOnce) {
    execSql = substituteVars(execSql, varValuesOnce, varSubOpts)
    varValuesOnce = null
    flushVarWarns()
  } else {
    const vars = extractSqlVars(execSql)
    if (vars.length) {
      // 类型上下文：`:var` 关联列 → 列元数据分类（失败静默退输入推断）
      varSubOpts = await buildVarSubOpts(execSql, vars)
      const defs = {}
      const missing = []
      vars.forEach((v) => {
        const tv = findTplVar(v)
        const dv = tv && String(tv.value || '').trim()
        if (dv) defs[v] = dv
        else missing.push(v)
      })
      if (missing.length) {
        pendingRunParams = { page, size, batchable }
        openVarDialog(missing, defs, varSubOpts.hints)
        return
      }
      execSql = substituteVars(execSql, defs, varSubOpts)
      flushVarWarns()
    }
  }
  lastExecSql = execSql
  resMaskSql.value = execSql // 结果表格的钉表脱敏规则按本次实际 SQL 解析表名
  // 用户重新执行（不是翻页、也不是排序重跑）⇒ 换一条排序基准 SQL，旧的排序状态一起清掉
  if (!overrideSql) {
    sortBaseSql = execSql
    if (resultSortKeys.value.length) resultSortKeys.value = []
  }
  // 只读连接 / 生产库保护：写语句（含 NoSQL 的 Mongo/Redis 写命令）在**点击那一刻**就拦下
  // （与「提交修改」、用户管理同一个闸门、同一款右上角通知）。只读一律拦；标注生产的连接
  // 在「生产库保护」开启时拦（保护关掉就放行 —— 开关在 设置 → 安全与会话）。
  // 中文描述转出的语句以后端 same 口径的 write 标记为准（`WITH … DELETE` 这类前端正则认不出）。
  const isExecWrite = isNoSql.value ? isWriteNoSql(execSql) : (isWriteSql(execSql) || (nlConverted && nlWriteHint))
  if (isExecWrite) {
    await loadProtectProd()
    if (!guardConnWrite(connForGuard.value, t('sqlq.writeAct'))) return
  }
  // 危险 SQL 的二次确认原来在这里单弹一次（DELETE/DROP/TRUNCATE）；已并入上面的
  // 「写操作确认」—— 同一个开关下弹两个框没有意义，用户点两次"继续"才执行。
  // 代次令牌：切连接 / 下一次执行都会让本轮失效，过期响应一律丢弃。
  // 以前 cancelRequested 是全局布尔、下一轮会重置 false，A 连接的慢响应会写进 B 的界面。
  const myGen = ++queryGeneration
  running.value = true
  loading.value = true
  resultVisible.value = true
  resultItems.value = []
  activeResultIdx.value = 0
  currentPage.value = page
  pageSize.value = size
  const queryStart = Date.now()
  elapsedTime.value = 0
  cancelRequested.value = false
  invalidateCount()
  clearStmtError() // 新一轮执行：上一轮的报错标红清掉
  execId.value = 'q_' + Date.now() + '_' + Math.random().toString(36).slice(2, 8)
  cancelController = new AbortController()
  if (queryTimer) clearInterval(queryTimer)
  queryTimer = setInterval(() => { elapsedTime.value = Date.now() - queryStart }, 100)
  // 首次出结果时把"只有编辑器"的布局切成上下分栏。
  // 现在比例 1 也可能是用户**亲手**拉到底（编辑器铺满）的结果，那种情况下别去动他。
  if (editorRatio.value === 1 && !ratioTouched) { editorRatio.value = DEFAULT_EDITOR_RATIO; ratioCycle = 0 }
  try {
    const connId = selectedConnId.value || props.conn?.id
    if (isNoSql.value) {
      const res = await executeNoSql(connId, selectedDatabase.value || undefined, execSql)
      if (myGen !== queryGeneration) return
      if (cancelRequested.value) { setResultCancelled(); return }
      showSingleResult(res)
    } else {
      const db = selectedSchema.value
        ? `${selectedDatabase.value}.${selectedSchema.value}`
        : selectedDatabase.value || undefined
      // 写操作确认：**跟随「设置 → 安全与会话 → 安全确认」**（`confirmDanger`）。
      // 以前这里无条件弹，两个安全开关全关也照弹 —— 用户看到的就是"设置没生效"。
      // 危险语句（DELETE/DROP/TRUNCATE）原来还会再弹一次，现在合并进这一个确认里。
      // 例外：中文描述转出来的写语句**一律确认**（不管设置开关）—— 用户写的是中文描述，
      // 还没见过 AI 生成的这条 SQL；弹窗里会把原始描述与生成语句一起摆出来。
      if (isExecWrite && (nlConverted || getQuerySettings().confirmDanger)) {
        const go = await confirmWriteBeforeRun(execSql, connId, db, nlConverted ? { ai: true, origin: nlInput } : undefined)
        if (!go) {
          if (nlConverted) ElMessage.info(t('sqlq.nl2sqlKept'))
          return
        }
      }
      // 多段 SQL：批量执行（同连接顺序执行），每段结果以 tab 展示；
      // 分页翻页或单条语句仍走 executeSql，保留原分页能力
      const statements = batchable ? splitSqlStatements(execSql) : []
      if (statements.length > 1) {
        // size 传分页大小：每段只取一页（见 executeSqlBatch 的注释），与单段执行同一口径
        const b = await executeSqlBatch(connId, execSql, db, execId.value, cancelController.signal, size, uiSession)
        if (myGen !== queryGeneration) return
        if (cancelRequested.value) { setResultCancelled(); return }
        showBatchResult(b)
        // 事务模式：批量里有写语句成功 ⇒ 有未提交变更
        if (txMode.value && (b && Array.isArray(b.results)) && b.results.some((r) => r && r.success && (r.affectedRows || 0) > 0)) txDirty.value = true
        // 批量失败：定位并标红出错的那条语句（序号与前端切分一致）
        const failIdx = (b && Array.isArray(b.results)) ? b.results.findIndex((r) => r && r.success === false) : -1
        if (failIdx >= 0) markErrorStatement(b.results[failIdx], failIdx)
        const histCost = (b && Array.isArray(b.results)) ? b.results.reduce((m, r) => Math.max(m, (r.executeTime) || 0), 0) : 0
        recordHistory(execSql, db, histCost)
      } else {
        // 排序下推时 execSql 是包了派生表的包装体：计数 / 执行历史 / 字段注释 / 报错定位
        // 都要基于**用户那条原始 SQL** —— 包装体既不是用户写的语句，也不在编辑器里
        const baseSql = sortBaseSql || execSql
        const res = await executeSql(connId, execSql, db, execId.value, cancelController.signal, page, size, false, uiSession)
        if (myGen !== queryGeneration) return
        if (cancelRequested.value) { setResultCancelled(); return }
        showSingleResult(res)
        // 事务模式：写语句成功 ⇒ 有未提交变更（提示条点亮，提醒 COMMIT/ROLLBACK）
        if (txMode.value && res && res.success && (res.affectedRows || 0) > 0) txDirty.value = true
        // 总数未知时异步补齐（后端已不同步 COUNT，见 fetchCountFor）
        fetchCountFor(result.value, baseSql)
        // 失败 → 编辑器里把出错语句标红定位（execSql = 选中的那条或整段单条）
        if (!res.success) markErrorStatement(res, undefined, baseSql)
        recordHistory(baseSql, db, res.executeTime || 0)
        loadResColumnComments(baseSql, connId, db)
      }
    }
  } catch (e) {
    if (myGen !== queryGeneration) return
    if (cancelRequested.value) { setResultCancelled(); return }
    const msg = e?.message || e?.toString?.() || t('common.unknownError')
    resultItems.value = []
    activeResultIdx.value = 0
    result.value = { columns: [], rows: [], success: false, message: msg, executeTime: 0 }
  } finally {
    // 只有本轮还有效时才收尾：旧请求的后到响应不能停掉新请求的计时器/运行态
    if (myGen === queryGeneration) {
      if (queryTimer) { clearInterval(queryTimer); queryTimer = null }
      cancelController = null
      running.value = false
      loading.value = false
    }
  }
}

// 停止/取消正在执行的 SQL
const stopSql = async () => {
  if (!running.value) return
  cancelRequested.value = true
  const id = execId.value
  if (id) cancelSql(id).catch(() => {})
  if (cancelController) cancelController.abort()
  loading.value = false
  running.value = false
}

const formatSql = () => {
  // NoSQL 不适用 SQL 格式化，这里不是「内容为空」，不弹提示
  if (isNoSql.value) return
  if (!requireSql()) return
  // 有选中就只格式化选中片段（与「执行」的选中优先语义一致）
  const sel = editorInstance ? selTextOf(editorInstance) : ''
  if (sel.trim()) { formatSelectedSql(); return }
  try {
    const r = smartFormatSqlEx(sql.value, getEditorSettings(), fmtDialect.value)
    sql.value = r.text
    if (r.degraded) ElMessage.warning(t('sqlq.fmtDegraded'))
    else ElMessage.success(t('sce.formatDone'))
  } catch (e) {
    ElMessage.error(t('sqlq.msgFormatFailed') + (e?.message || e?.toString?.() || t('common.unknownError')))
  }
}

// 脚本保存/加载
const loadSavedScripts = () => {
  try {
    const [connId, db] = scriptScope()
    savedScripts.value = connId ? readScripts(connId, db) : []
  } catch {
    savedScripts.value = []
  }
}

// 关闭带未保存改动的脚本时使用：返回 Promise<boolean>，true=已保存 / false=用户取消
let closeSaveResolve = null
const saveForClose = () => new Promise((resolve) => {
  if (props.scriptName) {
    resolve(doSaveScript(props.scriptName, true))
    return
  }
  closeSaveResolve = resolve
  saveDialogVisible.value = true
  saveName.value = '脚本 ' + new Date().toLocaleString('zh-CN', { month: 'numeric', day: 'numeric', hour: '2-digit', minute: '2-digit' })
})
const cancelSaveDialog = () => {
  saveDialogVisible.value = false
  if (closeSaveResolve) { closeSaveResolve(false); closeSaveResolve = null }
}

// nameOverride 可能来自 @click 直接绑定（会是 MouseEvent 对象），仅字符串才当作脚本名，否则用输入框
const doSaveScript = (nameOverride, silent = false) => {
  const name = (typeof nameOverride === 'string' && nameOverride ? nameOverride : saveName.value).trim()
  if (!name) { if (!silent) ElMessage.warning(t('sqlq.enterScriptName')); return false }
  if (!sql.value.trim()) { if (!silent) ElMessage.warning(t('sqlq.editorEmpty')); return false }
  const db = selectedDatabase.value || props.database
  if (!db) { if (!silent) ElMessage.warning(t('sqlq.pickDatabase')); return false }
  loadSavedScripts()
  // 同名脚本视为"覆盖更新"，避免重复条目（自动保存依赖此语义）
  const existing = savedScripts.value.find(x => x.name === name)
  if (existing) {
    existing.content = sql.value
    existing.time = Date.now()
  } else {
    savedScripts.value.unshift({ id: 'script_' + Date.now(), name, content: sql.value, time: Date.now() })
  }
  const [scriptConnId, scriptDb] = scriptScope()
  try {
    writeScripts(scriptConnId, scriptDb, savedScripts.value.slice(0, 50))
  } catch (e) {
    // 写入失败：别让人以为已经持久化（Ctrl+S 静默失败 / 关闭前保存 Promise 永不 resolve 都是旧坑）
    if (!silent) ElMessage.error(t('sqlq.scriptStoreFailed'))
    else console.warn('[sqlq] 脚本写入持久化存储失败：', e)
    return false
  }
  saveDialogVisible.value = false
  saveName.value = ''
  lastSavedSql.value = sql.value
  isDirty.value = false
  emit('dirty-change', false)
  emit('save', name)
  if (closeSaveResolve) { closeSaveResolve(true); closeSaveResolve = null }
  if (!silent) ElMessage.success(t('sqlq.scriptSaved', { db: db }))
  notifyScriptsChanged()
  return true
}
// ===== 关闭页签/窗口前的事务守卫 =====
// txOpenDirty：同步探针（父级列「哪些页签有未提交事务」用）
const txOpenDirty = () => txMode.value && txDirty.value
// txForClose：异步守卫 —— 事务未提交时弹窗（回滚并关闭 / 留下来处理），返回 true=可以关。
// 默认动作是**回滚**而不是提交：销毁性动作必须显式点，提交请回编辑器自己来（看得见影响）。
const txForClose = async () => {
  if (!txOpenDirty()) return true
  try {
    await ElMessageBox.confirm(t('sqlq.txCloseWarn'), t('sqlq.txCloseTitle'), {
      type: 'warning',
      confirmButtonText: t('sqlq.txCloseRollback'),
      cancelButtonText: t('common.cancel'),
      closeOnClickModal: false
    })
  } catch { return false }
  await txEnd('rollback')
  return true
}
// getSql 供父级在保存会话快照时读取实时内容（兜底：即使 sql-change 还没触发也能取到最新）
defineExpose({ saveForClose, getSql: () => sql.value, txOpenDirty, txForClose })

// 自动保存：停止输入 1.5s 后静默保存。已命名脚本按原名覆盖更新；
// 未命名的新脚本在**第一次**自动保存时按「脚本 + 时间」自动建档（后续沿用同一个名字，
// 覆盖更新同一条 —— 否则开关打开也没东西可存，等于摆设）。
let autoSaveTimer = null
let autoDraftName = ''
const scheduleAutoSave = (val, dirty) => {
  if (autoSaveTimer) { clearTimeout(autoSaveTimer); autoSaveTimer = null }
  if (!dirty || !val.trim()) return
  if (!editorSettings.value.autoSave) return
  autoSaveTimer = setTimeout(() => {
    autoSaveTimer = null
    if (!sql.value || sql.value === lastSavedSql.value) return
    if (!props.scriptName && !autoDraftName) {
      autoDraftName = '脚本 ' + new Date().toLocaleString('zh-CN', { month: 'numeric', day: 'numeric', hour: '2-digit', minute: '2-digit' })
    }
    const name = props.scriptName || autoDraftName
    if (name) doSaveScript(name, true)
  }, 1500)
}

const onSaveClick = () => {
  if (!requireSql()) return
  if (props.scriptName) {
    doSaveScript(props.scriptName)
  } else {
    saveDialogVisible.value = true
    saveName.value = '脚本 ' + new Date().toLocaleString('zh-CN', { month: 'numeric', day: 'numeric', hour: '2-digit', minute: '2-digit' })
  }
}

const ElMessageBoxWithFix = (errMsg) => {
  lastError.value = errMsg
}

/**
 * 「按钮触发的写操作」失败提示（提交修改 / 事务提交回滚）。
 *
 * 为什么不能再用 ElMessageBoxWithFix：它名字像弹框，实际只是把文案丢进 lastError，
 * 靠结果区的「SQL 执行失败」面板渲染。而这几处按钮点下去时结果区仍是上一次成功的查询，
 * 面板压根不显示 —— 错误就这么凭空消失了（真机就是这么「点提交没反应、也没报错」的，
 * 后端其实已经返回 Code: 420 Cannot UPDATE key column）。
 * 这里改成右上角 error toast（与「查看数据 → 保存修改」同一款），顺手也写 lastError，
 * 结果区恰好处于失败态时仍能配合 AI 修复。
 */
const notifyActionError = (msg, prefixKey) => {
  const text = String(msg || t('ai.runFailed'))
  lastError.value = text
  ElMessage({ type: 'error', message: prefixKey ? t(prefixKey, { msg: text }) : text, duration: 8000, showClose: true })
}

const lastError = ref('')

// AI 预检（所有 AI 入口共用）：没配置就直接一句提示返回，调用方不要再弹任何框
const ensureAiConfigured = async () => {
  try {
    const cfg = await getAiConfig()
    if (cfg && cfg.enabled && (cfg.models || []).length) return true
    ElMessageBox.confirm(t('sqlq.aiNotConfigured'), t('sqlq.aiNotConfiguredTitle'), {
      confirmButtonText: t('sqlq.gotoAiSettings'),
      cancelButtonText: t('common.cancel'),
      type: 'warning',
    }).then(() => window.dispatchEvent(new CustomEvent('dc-open-settings', { detail: { tab: 'ai' } }))).catch(() => {})
    return false
  } catch { return true /* 配置读不到就照旧走原流程，由后端给出准确原因 */ }
}

const askAi = async (mode) => {
  // 先拦在弹窗之前：没内容还弹出一个转圈的对话框，比不弹更让人困惑
  if (!requireSql()) return
  // AI 没配置时**连对话框都不弹**：空框 + 一条错误气泡，比单纯一句提示更让人困惑
  if (!(await ensureAiConfigured())) return
  aiDialogTitle.value = mode === 'explain' ? t('sqlq.aiTitleExplain')
    : mode === 'fix' ? t('sqlq.aiTitleFix')
    : mode === 'diagnose' ? t('sqlq.aiTitleDiagnose') : t('sqlq.aiTitleOptimize')
  aiDialogVisible.value = true
  aiLoading.value = true
  aiResult.value = ''
  aiUsage.value = null
  aiEvidence.value = null

  aiResultIsSql.value = false
  aiErrorReason.value = ''
  try {
    // 库必须与「执行」同口径（dbScope）：空库会让模型看不到表结构、验证也在无库会话上跑
    const payload = { sql: sql.value, connectionId: selectedConnId.value || props.conn.id, database: dbScope.value, modelId: selectedAiModelId.value }
    const res = mode === 'explain' ? await aiExplain(payload)
      : mode === 'fix' ? await aiFix({ ...payload, error: result.value.message })
      : mode === 'diagnose' ? await aiDiagnose(payload)
      : await aiOptimize(payload)
    if (res && res.success) {
      if (mode === 'fix') {
        aiErrorReason.value = res.errorReason || ''
        aiResult.value = res.sql || res.content || ''
        // 后端验证结果（只读真跑 / 写语句看执行计划）：有就展示，没有就不假装验证过
        aiEvidence.value = res.evidence || null
      }
else { aiResult.value = res.content }
      aiResultIsSql.value = mode === 'fix'
          aiUsage.value = res.usage || null

    }
    else ElMessage.error(res?.message || t('ai.requestFailed'))
  } catch (e) { ElMessage.error(e?.message || e?.toString?.() || t('ai.requestFailed')) }
  aiLoading.value = false
}

// 行内 AI 改写：对选中内容（无选中则全文）按自然语言要求重写
const askAiRewrite = async () => {
  // 文案与其它入口统一：原来写「请先选中要改写的 SQL」会让人以为必须先划选，
  // 其实无选中时就是对全文改写，真正缺的是内容本身
  if (!requireSql()) return
  // 同 askAi：AI 没配置时改写输入框也不该弹出来
  if (!(await ensureAiConfigured())) return
  const target = getExecutableSql()
  if (!target) return
  let instruction = ''
  try {
    const r = await ElMessageBox.prompt(t('sqlq.rewriteAskBody'), t('sqlq.aiTitleRewrite'), {
      confirmButtonText: t('sqlq.rewriteAskConfirm'),
      cancelButtonText: t('tree.multiCancel'),
      inputValue: t('sqlq.rewriteAskDefault'),
      inputPlaceholder: t('sqlq.rewriteAskPlaceholder')
    })
    instruction = (r && r.value) || ''
  } catch (e) {
    return
  }
  aiDialogTitle.value = t('sqlq.aiTitleRewrite')
  aiDialogVisible.value = true
  aiLoading.value = true
  aiResult.value = ''
  aiErrorReason.value = ''
  aiResultIsSql.value = true
  try {
    const res = await aiChat({
      system: '你是资深数据库工程师：按用户要求改写 SQL，只输出完整 SQL（不解释、不用代码块）。',
      prompt: t('sqlq.aiRewriteAsk') + instruction + '\n\n### 原始 SQL\n' + target,
      connectionId: selectedConnId.value || props.conn.id,
      database: dbScope.value,
      modelId: selectedAiModelId.value
    })
if (res && res.success) { aiResult.value = res.content; aiUsage.value = res.usage || null }
    else ElMessage.error(res?.message || t('ai.requestFailed'))
  } catch (e) {
    ElMessage.error(e?.message || e?.toString?.() || t('ai.requestFailed'))
  }
  aiLoading.value = false
}

const askAiFix = async () => {
  aiFixLoading.value = true
  await askAi('fix')
  aiFixLoading.value = false
}

const onExport = async (cmd) => {
  const [scope, format] = String(cmd || '').split('-')
  if (!['csv', 'excel'].includes(format)) return
  const connId = selectedConnId.value || props.conn.id
  if (!connId) { ElMessage.warning(t('mv.pickConn')); return }
  const database = selectedSchema.value
    ? `${selectedDatabase.value}.${selectedSchema.value}`
    : (selectedDatabase.value || props.database || undefined)
  // 导出**当前展示的那条 SQL**，不是编辑器全文（sql.value）：
  // 多段脚本是 executeSqlBatch 逐段执行的，每段一个结果 tab；导出必须拿当前 tab 的
  // segmentSql，否则把 23 条语句当一条发过去，后端解析失败只回一个空 {}（「导出失败：{}」）。
  // sortBaseText() 已优先取当前 tab 的 segmentSql，单段取 sortBaseSql —— 与翻页/排序同源。
  // 有表头排序下推时导出排好序的结果，跟界面所见一致。
  const exportSql = resultSortKeys.value.length ? buildSortedSql() : sortBaseText()
  if (!exportSql || !String(exportSql).trim()) {
    ElMessage.warning(t('sqlq.noResult'))
    return
  }
  // 导出的表名：后端导出出口（ExportMask）按「连接+库+表+列」命中脱敏规则。
  // 以前 SQL 查询导出不带 table，钉表规则在这里永远不生效 —— 表格里看着是哈希，
  // 导出的 CSV 却是明文。单表 SELECT 解析得出表名就带上；JOIN 等保守留空（不误打）。
  const exportTable = singleTableOf(exportSql)
  if (scope === 'all') {
    // 导出全部走异步任务，后端流式分页导出，前端实时显示进度与日志
    const payload = { sql: exportSql, format, database, table: exportTable }
    // 登记到任务中心：长查询结果导出常常要跑几分钟，关掉进度窗不该等于放弃它
    await exportTask.start(connId, payload, props.scriptName || t('sqlq.queryResult'), format, null, {
      title: `${props.scriptName || t('sqlq.queryResult')} · ${String(format).toUpperCase()}`,
      database
    })
    return
  }
  // 当前页：走**同步单页接口**（后端只查这一页就回字节）。
  //
  // 不能走 exportTask.start —— 它默认提交到 /export/task（异步导出【全部】），
  // payload 里的 page/size 会被后端忽略，于是「导出当前页」变成「导出全表」。
  const payload = {
    sql: exportSql,
    format,
    database,
    table: exportTable,
    page: Math.max(1, currentPage.value),
    size: Math.max(1, pageSize.value)
  }
  const exportName = props.scriptName || t('sqlq.queryResult')
  // 先选保存位置，再向后端要这一页的字节（用户手势内先弹另存为）
  const target = await pickExportTarget(exportName, format)
  if (target && target.canceled) return
  if (target && target.failed) { ElMessage.error(t('mv.saveDialogFailed')); return }
  try {
    const blob = await exportData(connId, payload)
    const saved = await saveExportBlob(blob, exportName, format, target)
    if (saved.canceled || saved.ok === false) return
    ElMessage.success(t('mv.exportSavedAs', { name: saved.name }))
  } catch (e) {
    ElMessage.error(t('mv.exportFailed', { detail: errMsg(e) }))
  }
}

const copySql = async (text) => {
  try { await navigator.clipboard.writeText(text); ElMessage.success(t('common.copied')) } catch (e) { ElMessage.error(t('sqlq.copyFailed')) }
}

/** 只插入、不执行：AI 给的这段可能是改数据的语句，跑不跑由人点「执行」决定 */
const replaceSql = (text) => {
  sql.value = text
  aiDialogVisible.value = false
  ElMessage.success(t('sqlq.inserted'))
}

const onInsert = (e) => {
  sql.value = e.detail
  // 注入已保存的脚本内容时以注入值为基线，避免误触发 dirty/自动保存
  lastSavedSql.value = e.detail
  // Monaco 编辑器可能尚未初始化完成，直接调用 setValue 确保内容写入
  if (editorInstance) {
    editorInstance.setValue(e.detail)
  }
}

/** 树里拖对象名进编辑器：**插到当前光标处**（有选区则替换选区，等价打字），不执行。
 *  只认树侧拖拽带的私有类型 application/x-上游-sql-ident（MainView onTreeDragStart 写入）：
 *  带别的 dataTransfer（编辑器内部拖字、外部文件）不拦，交回 Monaco/浏览器默认行为。
 *  用捕获阶段拦：① 抢在 Monaco 自己的 dropIntoEditor 之前，保证「插光标处」这一口径
 *  （而不是按鼠标落点插）；② preventDefault 掉浏览器默认（text/plain 落进 iframe 不会导航，但别赌）。 */
const onIdentDrop = (e) => {
  const dt = e?.dataTransfer
  if (!dt || !editorInstance) return
  let name = ''
  try { name = dt.getData('application/x-上游-sql-ident') || '' } catch { /* 未授权类型读不到，忽略 */ }
  if (!name) return
  e.preventDefault()
  e.stopPropagation()
  const ed = editorInstance
  // 选区非空 = 替换选区（与打字一致）；否则收成光标处的零长区间
  const sel = ed.getSelection()
  const p = ed.getPosition()
  const range = (sel && !sel.isEmpty()) ? sel
    : ed.getModel().getFullModelRange().setStartPosition(p.lineNumber, p.column).setEndPosition(p.lineNumber, p.column)
  ed.executeEdits('dbmind-drag', [{ range, text: name, forceMoveMarkers: true }])
  ed.pushUndoStop()
  ed.focus()
}

// 加载所有连接
const loadAllConnections = async () => {
  try {
    allConnections.value = await listConnections()
    rememberConnNames(allConnections.value)
  } catch (e) {
    allConnections.value = []
  }
}
// 连接被改过（只读/分组/主机…）：MainView 保存后会广播，这里重拉自己那份清单
const onConnsChanged = () => { loadAllConnections() }

// 切换连接（仅改编辑器自身上下文，不触发全局连接切换，避免 tab 被清空）
const onConnChange = async (connId) => {
  selectedDatabase.value = ''
  databases.value = []
  dbCatalogs.value = []
  selectedCatalog.value = ''
  selectedDbShort.value = ''
  selectedSchema.value = ''
  schemas.value = []
  tableNames.value = []
  if (connId) {
    // 告知父级：页签的连接变了，要写回页签（否则刷新后仍按旧连接还原）
    emit('conn-change', String(connId))
    await loadDatabases()
  }
}

// 切换数据库（仅改编辑器自身上下文）
const onDbChange = (val) => {
  selectedDatabase.value = val || ''
  // 双下拉显示状态同步回全限定名（切 catalog 自动带第一个库就靠它回写裸名下拉；
  // 程序改 v-model 不会触发 el-select 的 @change，不会递归）
  syncCatalogUi()
  selectedSchema.value = ''
  schemas.value = []
  if (val && showSchemaSelect.value) {
    loadSchemas()
  }
  loadTableNames()
}

// 切换 Schema
const onSchemaChange = (val) => {
  selectedSchema.value = val || ''
}

/** 库清单：catalog 方言（Doris）按「catalog.库」全限定列出，与左侧树完全一致 ——
 *  只列默认 catalog 的裸名，右键生成的 internal.ods 在下拉里既显示不出也选不中
 *  （真机踩过：下拉全是 __internal_schema / ods 这种裸名）。其余类型原样返回裸名。 */
const loadDbList = async (cid) => {
  dbCatalogs.value = []
  try {
    const cats = await listCatalogs(cid)
    const names = Array.isArray(cats) ? cats : []
    // **用户建了自定义 catalog 才**出「catalog + 库」双下拉（全限定名，与树一致）。
    // 只有默认 internal 时不折腾 —— 单下拉裸库名，与"没建过 catalog"完全一样
    // （为一张 internal 名单多一个下拉，纯噪音）。两种形态并存于同一套页签逻辑。
    if (names.length > 1) {
      const all = []
      for (const c of names) {
        const dbs = await listDatabases(cid, c).catch(() => [])
        for (const d of (Array.isArray(dbs) ? dbs : [])) all.push(c + '.' + d)
      }
      if (all.length) { dbCatalogs.value = names; return all }
    }
  } catch { /* catalog 接口失败则回退默认清单 */ }
  return await listDatabases(cid)
}

const loadDatabases = async () => {
  const cid = selectedConnId.value || props.conn?.id
  if (!cid) { databases.value = []; selectedDatabase.value = ''; return }
  // Oracle 这类「库就是连接固有目标」的类型：**不去列库、也不给它下拉** ——
  // 库值直接用连接自己的 database（页签带过来的全限定名若属于同一连接则优先），
  // 于是模式下拉与查询请求（database + schema）都照常工作。
  if (hideDbSelect.value) {
    databases.value = []
    dbCatalogs.value = []
    const own = String(selectedConn.value?.database || '').trim()
    const fromTab = String(props.database || '').trim()
    selectedDatabase.value = own && fromTab.startsWith(own) ? fromTab : (own || fromTab)
    // ⚠ 这里**不能直接 return**：下面 loadAfterDb() 才是"库定下来之后"的正事。
    // 曾经的代价很直观 —— 模式下拉永远「无数据」、编辑器补全没有表名
    // （真机：MySQL 生成 SQL 后把连接切到 Oracle，模式选不到、SQL 也就跑不了）。
    // 库层只是**不画**，请求口径与有库层的类型完全一样（database 仍是 服务名[.模式]）。
    await loadAfterDb()
    return
  }
  const cached = readDbListCache(sessionStorage, cid)
  if (cached) {
    databases.value = cached.list               // 有缓存先渲染
    dbCatalogs.value = cached.cats              // catalog 拆分状态也要立刻就位
    syncCatalogUi()
  }
  // 与左侧树同口径（schemaCache 的 stale-while-revalidate）：缓存只负责秒开，
  // 数据由后端说了算 —— **命中缓存也必须发校准请求**。以前 TTL 内一次都不拉，
  // 于是树早已刷新、下拉却停在上一次的清单（甚至内部拼错的脏值）长期对不上。
  loadingDbs.value = !!cached                    // 有缓存时后台校准，不挡住用户
  try {
    const list = isNoSql.value ? await noSqlDatabases(cid) : await loadDbList(cid)
    databases.value = list || []
    writeDbListCache(sessionStorage, cid, databases.value, dbCatalogs.value)
  } catch (e) {
    if (!cached) {
      databases.value = []
      const msg = e?.message || e?.toString?.() || t('common.unknownError')
      //「连接不存在或类型未知」对用户是句黑话，说白就是"这个连接已经不在连接列表里了"
      ElMessage.error(/连接不存在或类型未知/.test(String(msg))
        ? t('sqlq.connMissing')
        : '加载数据库失败：' + msg)
    }
    // 有缓存时保留旧清单（校准失败不应让用户眼前一空），但形态校验已保证它不是脏值
  } finally {
    loadingDbs.value = false
  }
  if (!databases.value.length) return
  syncCatalogUi()
  if (!selectedDatabase.value || !databases.value.includes(selectedDatabase.value)) {
    // 页签带来的库可能**不在默认库名清单里**：Doris 是 catalog 方言，表节点带的库是
    // 全限定名 `internal.ods`，而清单来自默认 catalog 的 SHOW DATABASES（ods 这些裸名）。
    // 这种情况要**保留并补进清单** —— 后端按全限定名解析完全有效；兜底改选第一项
    // 会静默切到错误的库（真机踩过：选中了按字母序第一的 __internal_schema）。
    // 只有页签根本没带库时才选第一项。
    const want = selectedDatabase.value || props.database || ''
    if (want && !databases.value.includes(want)) databases.value.push(want)
    selectedDatabase.value = want || (databases.value[0] || '')
  }
  // schema 与表名互不依赖：并行加载。原来在这里串行 await loadSchemas()，
  // 导致“数据库下拉”要等 schema（新库首次连接 ~1s）才结束转圈。
  await loadAfterDb()
}

/** 库定下来之后的正事：加载模式清单（要画模式下拉时）+ 补全用表名。
 *  两条载入路径（有库层 / 无库层）**共用** —— 曾经无库层那条提前 return 漏掉了它，
 *  于是 Oracle 的模式下拉恒为「无数据」。 */
const loadAfterDb = async () => {
  const tasks = [loadTableNames()]
  if (showSchemaSelect.value && selectedDatabase.value) tasks.push(loadSchemas())
  await Promise.all(tasks)
}

// 加载当前库表名（用于编辑器补全；NoSQL 无表概念，忽略）
const loadTableNames = async () => {
  const cid = selectedConnId.value || props.conn?.id
  const db = selectedDatabase.value
  if (isNoSql.value || !cid || !db) { tableNames.value = []; return }
  try {
    const list = await listTables(cid, db)
    // listTables 返回对象数组（{ name, type, ... }），这里统一提取成字符串，
    // 否则 Monaco 补全拿不到可渲染的表名文本
    tableNames.value = (Array.isArray(list) ? list : [])
      .map(t => (t && typeof t === 'object' ? t.name || t.table || '' : (t || '').toString()))
      .filter(Boolean)
  } catch (e) {
    tableNames.value = []
  }
}

const loadSchemas = async () => {
  const cid = selectedConnId.value || props.conn?.id
  const db = selectedDatabase.value
  if (!cid || !db) { schemas.value = []; selectedSchema.value = ''; return }
  loadingSchemas.value = true
  try {
    const list = await listSchemas(cid, db)
    schemas.value = list || []
    // 有默认 schema（SQL Server 的 dbo / PG 的 public）就**恒定选中它**：模式选择器不允许
    // 为空，而执行语义必须明确 —— 「空」在 SQL Server 上等于"按登录名的默认模式"，用户
    // 看到的却是 dbo 的数据，等于把选择器当摆设。列表里暂时没有它也照样用（同名模式可能
    // 还没建，选着它才能把表建进去）。
    const defSch = byType(connType.value).defaultSchema
    if (defSch) {
      selectedSchema.value = defSch
    } else if (hideDbSelect.value) {
      // 没有库层的类型（Oracle / DM）：**不替用户选**。
      // 只带服务名（不带模式）表示"按登录用户的默认模式执行"，这是既有口径；
      // 而模式清单是按字母序的，替用户选第一个很可能落到 ANONYMOUS 这类系统账号上 ——
      // 等于悄悄把执行语义改了。用户要具体模式自己在下拉里挑（页签带过来的模式仍会带出）。
      selectedSchema.value = ''
    } else {
      selectedSchema.value = schemas.value[0] || ''
    }
  } catch (e) {
    schemas.value = []
  }
  loadingSchemas.value = false
}

const rootRef = ref(null)

// 可自定义快捷键分发（键位在「设置 → 快捷键」中调整），
// 仅在当前视图可见且焦点在其中时响应；原 Monaco addCommand 硬绑定已移除
useShortcutScope(rootRef, {
  'query.run': () => runSql(),
  'query.runAll': () => runSqlAll(),
  'query.format': () => formatSql(),
  'query.save': () => onSaveClick(),
  'query.stop': () => stopSql(),
  // 选中片段类操作（键位可在「设置 → 快捷键」中改，右键菜单里的提示同步跟随）
  'query.upper': () => transformSelectedSql(t => mapOutsideQuotes(t, seg => seg.toUpperCase())),
  'query.lower': () => transformSelectedSql(t => mapOutsideQuotes(t, seg => seg.toLowerCase())),
  'query.oneLine': () => transformSelectedSql(t => mapOutsideQuotes(t, collapseSqlWs).trim()),
  'query.comment': () => {
    const a = editorInstance && editorInstance.getAction('editor.action.commentLine')
    if (a) a.run()
  },
  'query.copyInList': () => copySelectionAsInList(),
  'query.copyOneLine': () => {
    const sel = selTextOf(editorInstance)
    if (sel) writeClipboard(collapseSqlWs(sel).trim(), t('sqlq.copyOneLineDone'))
  },
  'query.selectStatement': () => selectCurrentStatement(),
  // 结果表（只读）也能用的表格动作
  'data.autoFit': () => {
    if (selectedCols.value.size) autoFitSelectedResultCols()
    else resultVisibleCols.value.forEach(c => autoFitResultCol(c.idx))
  }
})
// 编辑器区高度占比的两个端点：拖动与双击**共用**这两个数字，免得两处各写一套。
// 这里**不设软限制**：允许一路贴到两端（0 = 编辑器完全收起 / 1 = 结果区完全收起）。
// 敢放开的前提是 grid 模板把那 6px 分隔条**排除在比例之外**
// （见 .sql-query-view.with-result 里的 calc(... * (100% - 6px))）——
// 否则比例取到 1 时分隔条会被顶出容器，用户再也抓不回来。
const EDITOR_RATIO_MIN = 0
const EDITOR_RATIO_MAX = 1
// 双击循环的状态：0 = 不在循环内，1 = 已到最上，2 = 已到最下
let ratioCycle = 0
let ratioBeforeCycle = DEFAULT_EDITOR_RATIO  // 进入循环前的比例，第三次双击还原到这里
let ratioTouched = false        // 用户是否亲手调过比例（决定 runSql 还要不要套用"首次出结果 0.6"）
let dragState = null
const onResizerStart = (e) => {
  if (!rootRef.value) return
  const rect = rootRef.value.getBoundingClientRect()
  dragState = { startY: e.clientY, startRatio: editorRatio.value, totalH: rect.height }
  document.body.style.cursor = 'row-resize'
  document.body.style.userSelect = 'none'
  window.addEventListener('mousemove', onResizerMove)
  window.addEventListener('mouseup', onResizerEnd)
  e.preventDefault()
}
const onResizerMove = (e) => {
  if (!dragState) return
  const { startY, startRatio, totalH } = dragState
  if (totalH <= 0) return
  const dy = e.clientY - startY
  let ratio = startRatio + dy / totalH
  ratio = Math.min(EDITOR_RATIO_MAX, Math.max(EDITOR_RATIO_MIN, ratio))
  // 真的拖动了才退出双击循环（注意不能放在 mousedown 里：双击也会先来一次 mousedown，
  // 在那里重置会让循环永远停在第一步）
  ratioCycle = 0
  ratioTouched = true
  editorRatio.value = ratio
}

/**
 * 双击分隔条：在「结果最大化（贴最上）→ 编辑器最大化（贴最下）→ 还原」之间循环。
 *
 * 两端用的是**与拖动相同的钳制值**：编辑器至少要留得下工具栏与几行 SQL，
 * 结果区至少要留得下表头，所以"最上 / 最下"就是 0.15 / 0.9，而不是 0 / 1。
 *
 * 用一个小状态机，而不是"按当前比例就近取极值"——后者在 0.6 处双击会跳到最下，
 * 与"双击就是想让结果区铺满"的直觉正好相反。
 */
const onResizerDblClick = () => {
  ratioTouched = true
  if (ratioCycle === 0) {
    ratioBeforeCycle = editorRatio.value || DEFAULT_EDITOR_RATIO
    editorRatio.value = EDITOR_RATIO_MIN
    ratioCycle = 1
    return
  }
  if (ratioCycle === 1) {
    editorRatio.value = EDITOR_RATIO_MAX
    ratioCycle = 2
    return
  }
  editorRatio.value = ratioBeforeCycle
  ratioCycle = 0
}
const onResizerEnd = () => {
  dragState = null
  document.body.style.cursor = ''
  document.body.style.userSelect = ''
  window.removeEventListener('mousemove', onResizerMove)
  window.removeEventListener('mouseup', onResizerEnd)
}

// 库标识可能是「库.schema」复合串：schema 层级类型（SQL Server / PostgreSQL / KingbaseES 等）
// 的树里，schema 节点及其下的对象节点都用这个复合串作为库标识。
// 「筛选器」按数据库类型决定是否拆出 schema 下拉；非 schema 层级类型的库名本身可能含点号，原样保留。
const splitDbSchema = (raw, type) => {
  const s = String(raw || '')
  if (schemaLevelOf(type) !== 'schema') return { db: s, schema: '' }
  const i = s.indexOf('.')
  if (i <= 0 || i === s.length - 1) return { db: s, schema: '' }
  return { db: s.slice(0, i), schema: s.slice(i + 1) }
}

// 目标连接的类型：优先查连接列表（onMounted 已先加载连接），兜底用当前 conn
const connTypeOfId = (connId) =>
  (allConnections.value.find(c => String(c.id) === String(connId))?.type) || connType.value

// 按上下文带出「连接 / 库 / Schema」筛选器：
// 右键对象「编辑」打开脚本、切换脚本页签时，筛选器自动对齐到该对象所属的连接与库
// （schema 层级类型同时对齐 schema，例如 SQL Server 的 dbo）
const applyContext = async (rawConnId, rawDb) => {
  const wanted = rawConnId ? String(rawConnId) : ''
  // 页签带来的连接 id 可能已经失效（首页「最近查询」里存的历史连接、刷新后还原的页签快照，
  // 它们引用的连接被删掉重建过就会换 id）：**列表非空却查不到**时不要拿它去请求 ——
  // 那会一路报「连接不存在或类型未知」，连接下拉还会显示一串原始 id。
  //
  // 但「id 失效」≠「连接不在」：删除后重新导入（或换机器导入同一套连接）会生成新 id，
  // 名字却一模一样。用户看到连接明明在树里，却被提示"已不存在"—— 所以先按名字找回，
  // 找不回再退回 props.conn，最后才提示重选。
  const known = !!wanted && allConnections.value.some(c => String(c.id) === wanted)
  const wantName = props.tabConnName || connNameOf(wanted)
  const byName = (!known && wanted && wantName)
    ? allConnections.value.find(c => c.name === wantName)
    : null
  const stale = !!wanted && allConnections.value.length > 0 && !known && !byName
  const targetConnId = known ? wanted : (byName ? String(byName.id) : String(props.conn?.id || ''))
  // 按名字接回成功：通知父级把页签里的旧 id 换成新的（下次刷新就不必再靠名字兜底）
  if (byName) emit('conn-rebind', String(byName.id))
  if (stale) ElMessage.warning(t('sqlq.staleConn'))
  const { db, schema } = splitDbSchema(rawDb, connTypeOfId(targetConnId))

  if (targetConnId && targetConnId !== String(selectedConnId.value)) {
    selectedConnId.value = targetConnId
    // 预置目标库：loadDatabases 内部会保留仍在列表中的预置值（否则会兜底成列表首个库）
    if (db) { selectedDatabase.value = db; selectedSchema.value = ''; schemas.value = [] }
    await loadDatabases()
  }

  if (db && databases.value.includes(db) && db !== selectedDatabase.value) {
    selectedDatabase.value = db
    if (showSchemaSelect.value) { schemas.value = []; selectedSchema.value = '' }
    loadTableNames()
    if (showSchemaSelect.value) await loadSchemas()
  }

  if (schema && showSchemaSelect.value) {
    if (!schemas.value.length) await loadSchemas()
    if (schemas.value.includes(schema)) selectedSchema.value = schema
  }
}

// 初始化选择器：优先使用 tab 自带的上下文，其次用当前主界面状态
const initSelectors = async () => {
  await applyContext(props.tabConnId || props.conn?.id, props.tabDatabase || props.database)
}

onMounted(() => {
  mounted.value = true
  lastSavedSql.value = sql.value
  window.addEventListener('dc-insert-sql', onInsert)
  // 连接被修改（只读/分组/主机…）：重拉本页签自己那份连接清单，
  // 否则下拉里的连接对象一直是旧的（只读已关掉，这里还留着 true）
  window.addEventListener('dbmind-conns-changed', onConnsChanged)
  loadAllConnections().then(() => {
    initSelectors()
  })
  loadAiModels()
  // 变量库 / 记住的执行值在 dbmind.db 里，进页面先拉一次（同步路径：补全、装饰、执行前预填）。
  // 拉完补一遍装饰与补全清单，避免首屏那几秒里 :变量 既不高亮也不提示。
  ensureSqlVarStore().then(() => { updateTplVarDecos(); scheduleTplVarDecos() })
  window.addEventListener('keydown', onResultKeyDown)
  window.addEventListener('keydown', onEdCtxKeyDown, true)
  document.addEventListener('mousedown', onDocResCtxClose)
  // 编辑器配色跟随应用主题
  offEditorTheme = onResolvedThemeChange((r) => {
    editorTheme.value = monacoTheme()
  })
})

// 当 tab 的上下文变化时（新建查询后），重新初始化选择器
watch(() => props.tabConnId, (val) => {
  if (val) initSelectors()
})
watch(() => props.tabDatabase, (val) => {
  if (val) applyContext(props.tabConnId || props.conn?.id, val)
})

watch(() => props.conn?.id, (val) => {
  if (val && String(val) !== String(selectedConnId.value) && !props.tabConnId) {
    selectedConnId.value = String(val)
    loadDatabases()
  }
})
watch(() => props.database, (val) => {
  if (!val || props.tabDatabase) return
  const { db, schema } = splitDbSchema(val, connType.value)
  if (db && databases.value.includes(db) && !selectedDatabase.value) {
    selectedDatabase.value = db
    if (showSchemaSelect.value) {
      loadSchemas().then(() => {
        if (schema && schemas.value.includes(schema)) selectedSchema.value = schema
      })
    }
  }
})
onBeforeUnmount(() => {
  // 导出还在跑时页签可能被直接关掉：关掉任务（清轮询 + 避免任务跑完在已卸载的页签里触发下载/提示）
  try { exportTask.close() } catch { /* 忽略 */ }
  // 摘掉注册到全局 monaco.languages 的补全/格式化 provider（见 onEditorMount）
  monacoProviders.splice(0).forEach((d) => { try { d?.dispose?.() } catch { /* ignore */ } })
  if (queryTimer) { clearInterval(queryTimer); queryTimer = null }
  if (running.value) stopSql() // 卸载时中止进行中的查询并清理计时器
  // 事务模式还开着：回滚收尾（fire-and-forget），别留一个悬着的事务占着会话
  if (txMode.value) txControl(selectedConnId.value || props.conn.id, 'rollback', txDatabaseOf(), uiSession).catch(() => {})
  if (autoSaveTimer) { clearTimeout(autoSaveTimer); autoSaveTimer = null }
  // sql-change 的防抖定时器也得摘：否则页签关掉后 600ms 内还会向父级 emit
  if (sqlChangeTimer) { clearTimeout(sqlChangeTimer); sqlChangeTimer = null }
  window.removeEventListener('dc-insert-sql', onInsert)
  window.removeEventListener('dbmind-conns-changed', onConnsChanged)
  window.removeEventListener('keydown', onResultKeyDown)
  window.removeEventListener('keydown', onEdCtxKeyDown, true)
  document.removeEventListener('mousedown', onDocResCtxClose)
  document.removeEventListener('mousemove', onResultColDragMoveDoc)
  document.removeEventListener('mouseup', onResultColDragEndDoc)
  window.removeEventListener('mousemove', onResizerMove)
  window.removeEventListener('mouseup', onResizerEnd)
  document.body.style.cursor = ''
  document.body.style.userSelect = ''
  if (offEditorTheme) offEditorTheme()
})
</script>

<style scoped>
.sql-query-view { height: 100%; display: grid; grid-template-rows: 1fr; gap: 6px; padding: 5px; }
.dlg-title { display: flex; align-items: center; gap: 8px; }
.dlg-title-ic {
  width: 26px; height: 26px; border-radius: 7px; display: inline-flex;
  align-items: center; justify-content: center; color: var(--dc-on-primary);
  background: linear-gradient(135deg, var(--dc-primary), var(--dc-primary-deep));
  box-shadow: 0 2px 8px var(--dc-primary-glow);
}
.sql-query-view.no-conn { padding: 0; }
.sql-no-conn { display: flex; align-items: center; justify-content: center; color: var(--dc-text-dim); font-size: 14px; height: 100%; }
/* 两段高度按 (100% - 5px) 分配：把分隔条那 5px 排除在比例之外。
   好处一：比例拉到 0 / 1 时（两端拉满）分隔条仍留在可视区内，不会"贴出去"再也抓不到；
   好处二：三行加起来正好 100%，不再多出那 5px 把底部顶出去。
   （5px 是产品要求的缝宽：与「修改表结构」页的视觉一致，比原来的 6px 再收 1px。） */
.sql-query-view.with-result {
  /* `gap: 0` 是**必须**的：外层 .sql-query-view 上有 `gap: 6px`，而 grid 的 gap 会在
     **每两行之间**都生效 —— 于是实际缝 = 6(gap) + 5(分隔条那行) + 6(gap) = 17px，
     比设计值宽出两倍多（这就是截图里那条偏宽的缝）。缝宽只由中间那一行决定。 */
  gap: 0;
  grid-template-rows:
    minmax(0, calc(var(--editor-ratio, 0.5) * (100% - 6px)))
    6px
    minmax(0, calc((1 - var(--editor-ratio, 0.5)) * (100% - 6px)));
}
.editor-area { min-height: 0; display: flex; flex-direction: column; background: var(--dc-bg-card); border: 1px solid var(--dc-border); border-radius: var(--dc-radius); overflow: hidden; box-shadow: var(--dc-shadow-sm); }
/* ===== 工具条单行压缩（JS 按级标 .icon-only，见 fitHeadActions）=====
   收成图标的按钮：文字（含 Element 自动包的外层 span）全隐藏、对称 padding 让图标居中，
   悬浮提示走 v-fast-tip（120ms）。深级时选择器也收窄，把宽度让给按钮。 */
.head-actions .run-ic { margin-right: 4px; }
.editor-head .icon-only .bt-tx { display: none; }
/* 两类按钮结构不同，不能一刀切：
   · :icon 形式（格式化/事务/片段/历史/保存）：icon 是 button 的直接子 <i>，Element 的包装
     span 在图标后面、带主题给的 4px 左 margin —— 收图标后把它清零（span 里只剩隐藏的
     .bt-tx，宽度为 0），图标才居中。
   · slot 形式（执行/执行全部/停止）：**图标就在包装 span 里面**，绝不能 display:none 整个
     span —— 否则连图标一起藏掉、按钮变成 18px 空壳（真机踩过）；.bt-tx 已单独隐藏，
     图标居中由对称 padding 保证。另外这些 span 是 Element 内部节点（无 data-v），
   scoped 规则必须 :deep() 穿透才匹配得上。 */
.editor-head .icon-only.el-button :deep(span:not(:has(.el-icon))),
.editor-head .el-dropdown.icon-only .el-button :deep(span:not(:has(.el-icon))) { margin: 0 !important; }
.editor-head .icon-only.el-button,
.editor-head .el-dropdown.icon-only .el-button { padding: 5px 9px; }
.editor-head .icon-only .run-ic { margin-right: 0; }
.editor-head .el-dropdown.icon-only .model-btn-tx,
.editor-head .el-dropdown.icon-only .ai-act-btn .bt-tx { display: none; }
.editor-head .el-dropdown.icon-only .model-btn,
.editor-head .el-dropdown.icon-only .ai-act-btn { padding: 0 7px; }
/* 深级：选择器也收窄（conn 是 ConnectionSelect 组件，宽度写在**内联 style** 里，
   必须 !important 才压得住）；间距同步收紧。 */
.editor-head[data-lv='7'] .conn-select { width: 150px !important; }
.editor-head[data-lv='7'] .db-select, .editor-head[data-lv='7'] .schema-select { width: 130px !important; }
.editor-head[data-lv='8'] .head-actions { gap: 4px; }
.editor-head[data-lv='8'] .conn-select { width: 140px !important; }
.editor-head[data-lv='8'] .db-select, .editor-head[data-lv='8'] .schema-select { width: 120px !important; }
.editor-head[data-lv='9'] .conn-select { width: 130px !important; }
.editor-head[data-lv='9'] .db-select, .editor-head[data-lv='9'] .schema-select { width: 110px !important; }
.editor-head[data-lv='9'] .head-actions { gap: 3px; }
/* lv9 连「执行」也收（最高频动作最后收） */
.editor-head[data-lv='9'] .act-run .bt-tx { display: none; }
.editor-head[data-lv='9'] .act-run.el-button { padding: 5px 9px; }
.editor-head[data-lv='9'] .act-run .run-ic { margin-right: 0; }
.editor-head[data-lv='9'] .el-dropdown.icon-only .model-btn,
.editor-head[data-lv='9'] .el-dropdown.icon-only .ai-act-btn { padding: 0 5px; }
/* lv10（极端窄，如 900px 窗口编辑卡只剩 ~520px）：选择器收到最小，操作区允许横向
   滚动兜底 —— 图标已经到底了，宁可滚一下也不换行/丢按钮。正常宽度到不了这级。 */
.editor-head[data-lv='10'] .conn-select { width: 110px !important; }
.editor-head[data-lv='10'] .db-select, .editor-head[data-lv='10'] .schema-select { width: 96px !important; }
.editor-head[data-lv='10'] .head-actions { overflow-x: auto; scrollbar-width: none; }
.editor-head[data-lv='10'] .head-actions::-webkit-scrollbar { display: none; }
/* 标题条与「编辑表结构」同一口径：**一档浅底**（原来是纯白 + 一条下边框，看着是"另一块"）。
   它住在编辑器卡（.editor-area，自身 8px 圆角 + overflow: hidden）里，所以上两角跟着卡圆即可。 */
.editor-head {
  display: flex; justify-content: space-between; align-items: center;
  /* 不换行：放不下由 fitHeadActions 按级收图标解决，收满 8 级还放不下才会裁切（正常到不了） */
  flex-wrap: nowrap;
  padding: 8px 12px;
  background: var(--dc-bg-soft);
  border-bottom: 1px solid var(--dc-border);
  /* 上两角与编辑器卡自身的圆角一致（卡是 var(--dc-radius)=10px） */
  border-radius: var(--dc-radius) var(--dc-radius) 0 0;
  gap: 10px;
}
.editor-title { font-weight: 600; font-size: 14px; }

/* 选择器组 */
.selector-group { display: flex; align-items: center; gap: 8px; flex-shrink: 0; }
.conn-select { width: 180px; }
.db-catalog-select { width: 130px; }
.db-select { width: 160px; }
.schema-select { width: 140px; }

.sel-logo { margin-right: 4px; }
.sel-icon { font-size: 14px; color: var(--dc-primary); margin-right: 4px; }
/* 下拉浮层（分组头 / 成员行 / 字号）的样式统一在 styles/index.css 的 `.conn-tree-popper` 段，
   组件见 common/ConnectionSelect.vue —— 这里不再重复定义。 */

/* 覆盖 el-select 前缀样式 */
.conn-select :deep(.el-input__prefix) { display: flex; align-items: center; margin-left: 6px; }
.db-select :deep(.el-input__prefix) { display: flex; align-items: center; margin-left: 6px; }
.schema-select :deep(.el-input__prefix) { display: flex; align-items: center; margin-left: 6px; }

.head-actions {
  display: flex; align-items: center; gap: 6px;
  flex-shrink: 0; margin-left: auto;
}
/* 子项不可收缩 —— 否则按钮各自被压扁、整组永远「放得下」，editor-head 的换行永远不触发 */
.head-actions > * { flex-shrink: 0; }
/* 小屏换行后操作组独占一行：右对齐（margin-left:auto 在第二行同样生效），
   并把按钮间距略收紧，尽量一行放下全部动作 —— 任何按钮都不消失、不用二级菜单 */
/* 间距只认 flex gap：Element Plus 会给相邻 el-button 追加 margin-left:12px，
   事务组三个按钮直接相邻时与「下拉触发器」们间距不一致 —— 统一清零 */
.head-actions .el-button { margin-left: 0 !important; }
/* 下拉触发按钮（模型 / AI 助手）：与同行 el-button（24px 高）同规格，图标用主色；
   弹层样式复用全局 .ai-model-dropdown（与 AI 面板的三个下拉完全一致） */
.model-btn,
.ai-act-btn {
  display: inline-flex; align-items: center; gap: 5px; flex-shrink: 0;
  height: 24px; padding: 0 8px; border-radius: 6px; cursor: pointer;
  border: 1px solid var(--dc-border); background: var(--dc-bg-card); color: var(--dc-text);
  font-size: 13px; font-family: inherit;
  transition: color .15s ease, border-color .15s ease, background .15s ease;
}
.model-btn:hover,
.ai-act-btn:hover { color: var(--dc-primary); border-color: var(--dc-primary); }
.model-btn-ic,
.ai-act-btn-ic { color: var(--dc-primary); font-size: 14px; }
.model-btn-tx { max-width: 96px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.model-btn-caret,
.ai-act-btn-caret { font-size: 13px; color: var(--dc-text-weak); }
.kbd { background: var(--dc-bg-soft); border: 1px solid var(--dc-border); border-radius: 4px; padding: 1px 5px; font-size: 11px; margin-left: 6px; }
.editor-body { flex: 1; min-height: 0; padding: 6px; position: relative; }
/* 「生成 SQL」列加载中：编辑器上方的半透明遮罩 + 提示文案（编辑器本身 readOnly 置灰） */
.sql-loading-mask {
  position: absolute; inset: 0; z-index: 5;
  display: flex; align-items: center; justify-content: center;
  background: color-mix(in srgb, var(--dc-bg-card) 62%, transparent);
  color: var(--dc-text-mid); font-size: 13px; letter-spacing: .05em;
  pointer-events: none;
}
/* 编辑器底部状态栏 */
.editor-status {
  flex: 0 0 auto; display: flex; align-items: center; gap: 14px;
  padding: 4px 10px; border-top: 1px solid var(--dc-border);
  background: var(--dc-bg-soft); font-size: 11.5px; color: var(--dc-text-mid);
  white-space: nowrap; overflow: hidden;
}
.editor-status .st-item { flex: 0 0 auto; }
.editor-status .st-dim { color: var(--dc-text-dim); }
.editor-status .st-hl { color: var(--dc-primary); font-weight: 600; }
.editor-loading { height: 100%; display: flex; align-items: center; justify-content: center; color: var(--dc-text-dim); font-size: 13px; }
.result-area { min-height: 0; display: flex; flex-direction: column; background: var(--dc-bg-card); border: 1px solid var(--dc-border); border-radius: var(--dc-radius); overflow: hidden; box-shadow: var(--dc-shadow-sm); }
/* 与「修改表结构」页的 SQL 预览分隔条（TableDetailView 的 .sql-resizer）**完全同一套**：
   48×4 的细条、平时 45% 透明（很淡，不抢视觉）、悬停才提亮成主色。
   之前这里少了 opacity、条更粗（5px），容器还带了 `margin: -2px 0` —— 于是它比对面那条
   实、比对面那条粗，还会浮到相邻面板上，看着像"压着内容"。 */
.resizer { height: 6px; cursor: row-resize; flex: 0 0 6px; position: relative; z-index: 2; }
.resizer::before {
  content: ''; position: absolute; left: 50%; top: 50%;
  transform: translate(-50%, -50%);
  width: 48px; height: 4px; border-radius: 3px;
  background: var(--dc-text-dim); opacity: .45;
  transition: background .15s ease, opacity .15s ease;
}
.resizer:hover::before { background: var(--dc-primary); opacity: 1; }
.result-head { display: flex; align-items: center; gap: 10px; padding: 8px 12px; border-bottom: 1px solid var(--dc-border); }
.result-title { font-weight: 600; font-size: 14px; }
.result-tabs { display: flex; align-items: center; gap: 6px; padding: 6px 12px; border-bottom: 1px solid var(--dc-border); background: var(--dc-bg-soft); flex-shrink: 0; overflow-x: auto; }
.result-tab { display: inline-flex; align-items: center; gap: 6px; padding: 4px 14px; font-size: 13px; line-height: 1; border: 1px solid var(--dc-border); border-radius: 999px; background: var(--dc-bg); color: var(--dc-text-dim); cursor: pointer; transition: all .15s; white-space: nowrap; }
.result-tab:hover { color: var(--dc-primary); border-color: var(--dc-primary-soft); background: var(--dc-primary-soft); }
.result-tab.active { color: var(--dc-primary); border-color: var(--dc-primary); background: var(--dc-primary-soft); font-weight: 600; }
.result-tab-dot { width: 6px; height: 6px; border-radius: 50%; flex-shrink: 0; }
.result-tab-dot.ok { background: var(--dc-success); }
.result-tab-dot.err { background: var(--dc-danger); }
.result-tab-ms { font-size: 11px; color: var(--dc-text-dim); font-weight: 400; }
.result-tab.active .result-tab-ms { color: var(--dc-primary); opacity: .8; }
.flex-spacer { flex: 1; }
.loading-text { display: flex; align-items: center; gap: 6px; color: var(--dc-primary); font-size: 13px; }
.result-grid { flex: 1; min-height: 0; position: relative; overflow: hidden; display: flex; flex-direction: column; }
.result-grid .el-empty { flex: 1; display: flex; flex-direction: column; justify-content: center; }
/* 加载遮罩（与数据表一致） */
.grid-loading-overlay {
  position: absolute; inset: 0; z-index: 20;
  display: flex; align-items: center; justify-content: center;
  background: var(--dc-bg-card);
  background: color-mix(in srgb, var(--dc-bg-card) 78%, transparent);
}
.grid-loading-box {
  display: flex; align-items: center; gap: 10px;
  padding: 12px 18px; border-radius: 10px;
  background: var(--dc-bg-card); border: 1px solid var(--dc-border);
  box-shadow: var(--dc-shadow-sm, 0 2px 12px rgba(0, 0, 0, 0.08));
  color: var(--dc-primary);
}
.grid-loading-text { font-size: var(--grid-fs, 14px); color: var(--dc-text-mid); }
/* overflow-anchor: none —— 关掉浏览器的"滚动锚定"。
   虚拟滚动每帧都在改上下占位行的高度，锚定机制会据此**反过来调 scrollTop**，
   两者打架的表现就是小幅度跳动 / 闪烁；虚拟列表一律关掉它。 */
.data-table-wrap { flex: 1; overflow: auto; contain: layout paint; overflow-anchor: none; }
.result-chart-wrap { flex: 1; min-height: 0; display: flex; flex-direction: column; }
.data-table .fill-col { padding: 0; border: none; background: transparent !important; min-width: 1px; }
.data-table-wrap.col-resizing, .data-table-wrap.col-resizing * { cursor: col-resize !important; user-select: none; }
/* 底栏布局与数据表一致：耗时 + 选中统计**同在左侧**，分页器 margin-left:auto 靠右
   （以前 space-between 把统计挤到正中间，两边看起来不是一个产品） */
.result-footer { display: flex; align-items: center; padding: 6px 12px; border-top: 1px solid var(--dc-border); background: var(--dc-bg-soft); flex-shrink: 0; gap: 12px; font-size: var(--grid-fs, var(--dc-data-fs, 14px)); }
.result-footer > .el-pagination { margin-left: auto; }
/* 底栏文字统一跟「结果表格字号」走（--grid-fs 由 .result-grid 提供）：
   与表格同字号，次要信息（统计 / 选中汇总）比它小 1px，层级关系保留 */
.result-time { font-size: var(--grid-fs, 14px); color: var(--dc-text-dim); font-weight: 500; }
/* 排序链胶囊（样式在 common/SortChip.vue 里，三张网格共用） */
/* 分页器字号：**整个子树统一**，不再逐个列举内部件。
   原因：Element 把字号分别写在 wrapper / selected-item / placeholder / input__inner /
   pager / btn 等多个元素上（还按 size 分级），逐条列举漏过两次 ——
   先是「200条/页」的文字、接着是跳页输入框，都是"看着列全了其实漏了"。
   这里直接对 .el-pagination 及其后代统一，一次到位；!important 用来压过 Element 的
   按尺寸分级样式（.el-pagination--small 等）。作用域只在结果区底栏，不影响别处分页器。 */
.result-footer :deep(.el-pagination),
.result-footer :deep(.el-pagination *) { font-size: var(--grid-fs, 14px) !important; }
/* 总数统计中：紧贴分页器左侧，弱化显示（计数是后台补的，别抢注意力） */
.count-pending {
  margin-left: auto; display: inline-flex; align-items: center; gap: 4px;
  font-size: calc(var(--grid-fs, 14px) - 1px); color: var(--dc-text-dim);
}
.count-pending + .el-pagination { margin-left: 0; }
/* 可点击的总数：悬停变主色 + 提示「点我重新统计」，点击强制重数一次。
   margin-left:auto 把自己推到右侧、紧贴分页器（分页器遇它就让出 auto 边距） */
.total-refresh {
  margin-left: auto; display: inline-flex; align-items: center;
  font-size: var(--grid-fs, 14px); color: var(--dc-text-dim); cursor: pointer;
  user-select: none; border-radius: 4px; padding: 0 4px;
  transition: color .12s, background .12s;
}
.total-refresh:hover { color: var(--dc-primary); background: var(--dc-bg-hover); }
.total-refresh + .el-pagination { margin-left: 0; }
/* 选中区汇总：夹在耗时与分页之间，弱化显示、数字加粗，避免抢分页的注意力 */
.result-summary { display: inline-flex; align-items: center; gap: 10px; font-size: calc(var(--grid-fs, 14px) - 1px); color: var(--dc-text-dim); flex-wrap: wrap; }
.result-summary .rs-item { white-space: nowrap; }
.result-summary .rs-item b { color: var(--dc-text); font-weight: 600; font-variant-numeric: tabular-nums; }
/* 表格宽度 = 首列 + 各列宽度之和，由模板上的内联 width（resultTableWidth）给出，不再 width:100%：
   —— 字段少时不会被拉伸去"撑满"容器（序号列也稳定在 40px）
   —— 字段多时自然超出容器，由 .data-table-wrap 横向滚动
   注意：这里不能写 width: max-content —— 固定布局下浏览器按「内容」计算 max-content，
   多出的空间会摊回各列，列宽就永远拖不窄（详见 resultTableWidth 的注释） */
/* 字号来自设置（编辑器页签的「结果表格字号」），变量挂在 .data-table-wrap 上 */
.data-table { position: relative; table-layout: fixed; border-collapse: collapse; font-size: var(--grid-fs, var(--dc-data-fs, 14px)); }
/* 吸顶表头：`top: -1px` 盖住滚动时表头上方那道 1px 的缝 ——
   border-collapse: collapse 下上边框属于 table，不跟着吸顶走，那 1px 会露出下层底色。 */
.data-table thead { position: sticky; top: -1px; z-index: 2; }
/* 表头：保留竖向分隔线（用户口径）；右侧多留 26px 给绝对定位的排序图标，
   字段名省略号在图标前收住（窄列不重叠）。有注释时表头两行，高度交给内容 */
/* 表头底的对比靠主题变量（浅色 #e4ebf8 / 深色 #2b3242，比数据区明显一档）；
   这里再加一条 2px 压边线把"表头 / 数据"分开 —— 这是"一眼看出是表头"最有效的一笔。
   用 inset 阴影而不是 border-bottom：表是 border-collapse: collapse，折叠后的下边框由 table 画，
   不跟着吸顶走（同上面 thead 那段注释说的"上边缝"是一个道理）。
   注意排序态会用自己的主色 2px 条覆盖它（见下面 .sort-asc/.sort-desc），那是对的。 */
/* 上下内边距刻意不对称（上 3 / 下 7，和为 10 与原来一致 —— 表头高度不变）：
   底部压着 2px 表头分隔线，按"到分隔线"而不是"到单元格底边"算，文字才在视觉上居中；
   内容中心 = (H + 上 - 下) / 2，所以把上下差从 2-8 改成 3-7，图标与文字整体再下移 1px（用户口径）。 */
.data-table th { position: relative; background: var(--dc-bg-table-head); color: var(--dc-text-strong); font-weight: 600; text-align: left; padding: 3px 26px 7px 10px; height: auto; line-height: 1.3; vertical-align: middle; border: 1px solid var(--dc-border); white-space: nowrap; overflow: hidden; box-shadow: inset 0 -2px 0 var(--dc-table-head-line); }
/* 表头文字块：竖排两行 —— 第一行「类型图标 + 字段名」，第二行注释顶格 */
.data-table th .th-text {
  display: inline-flex; flex-direction: column; justify-content: center;
  vertical-align: middle; overflow: hidden; min-width: 0; max-width: 100%;
}
.data-table th .th-line1 { display: flex; align-items: center; min-width: 0; }
.data-table th .th-label { overflow: hidden; text-overflow: ellipsis; min-width: 0; }
.data-table th .th-comment {
  /* 表头内部的字号都跟「结果表格字号」走（比正文小 2px，层级不变） */
  font-size: calc(var(--grid-fs, 14px) - 2px); font-weight: 400; color: var(--dc-text-dim);
  overflow: hidden; text-overflow: ellipsis; white-space: nowrap; min-width: 0;
}
/* 行高来自设置（编辑器页签的「结果表格行高」，变量挂在 .data-table-wrap 上）；
   必须与 JS 里的 VT_ROW_H 同源，否则虚拟滚动占位行高度不符 */
/* 数据格 = 手型：单元格可单击选中、双击快捷编辑、按住拖框选，手型是诚实的暗示；
   表头同为手型，于是鼠标在整张表上不再来回变（三个网格统一口径）。
   例外：列宽把手（贴列缘 ±5px）仍是 col-resize —— 那是有意的（Excel/DataGrip 同款）。 */
.data-table td { padding: 0 10px; height: var(--grid-row-h, 26px); line-height: var(--grid-row-h, 26px); border: 1px solid var(--dc-border); color: var(--dc-text); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; cursor: pointer; }
/* 表头字段类型图标：裸图标（无底色/无固定盒子，与表预览/NoSQL 统一）；
   vertical-align: middle 让图标与字段名垂直居中在同一条线上。
   颜色由全局 th-t-* 按类型族给，这里不写 color（scoped 优先级会压掉全局配色）。
   也不写 cursor：图标是**表头单元格的一部分**，点它同样会选中整列/切排序，
   所以让它继承表头的手型 —— 写 default 会让表头里又冒出一种箭头（用户反馈过"表头符号不统一"）。 */
/* position/top：图标单独下移 1px（用户口径）—— 12px 图标几何居中但字面重心偏上，
   与字段名的视觉中线差一档；relative 偏移不参与 flex 布局，不影响行高列宽 */
.data-table th .th-type-ic { display: inline-flex; align-items: center; flex: 0 0 auto; vertical-align: middle; margin-right: 5px; position: relative; top: 1px; }
.data-table th .th-type-ic .el-icon { font-size: calc(var(--grid-fs, 14px) - 1px); }
/* 表头排序按钮：固定在列头右缘垂直居中（右侧 26px 已预留，与表预览/NoSQL 同款） */
.data-table th .th-sort {
  position: absolute; right: 8px; top: 50%; transform: translateY(-50%);
  display: inline-flex; align-items: center;
  font-size: var(--grid-fs, 14px); color: var(--dc-text); z-index: 3;
  opacity: .92; cursor: pointer; transition: opacity .16s ease, color .16s ease;
}
.data-table th:hover .th-sort { opacity: 1; }
.data-table th .th-sort:hover { opacity: 1; color: var(--dc-primary); }
.data-table th .th-sort.is-sorted { opacity: 1; color: var(--dc-primary); }
/* 多列排序的优先级序号（1/2/3）：跟在排序图标右侧，9px 不额外占位 */
.data-table th .sort-no { font-size: 9px; line-height: 1; margin-left: 1px; color: inherit; }
/* 已排序列：文字主色 + 底部 2px 主色条（与表预览/NoSQL 同款） */
.data-table th.sort-asc, .data-table th.sort-desc { color: var(--dc-primary); box-shadow: inset 0 -2px 0 var(--dc-primary); }
.data-table tbody tr.vt-gap td { padding: 0; height: auto; line-height: 0; border: none; background: transparent !important; font-size: 0; }
/* 列窗口化的左右占位格：只负责撑住被回收列的宽度（colspan），保证表格总宽与各列位置不变。
   不能有边框 / 内边距 / 背景 —— 否则会沿占位格露出多余的线；它也不带 data-gkey，不参与框选。 */
.data-table tbody td.col-gap { padding: 0; border: none; background: transparent; }
/* 斑马纹：一律用 background-color —— background 简写会把行/列选中的外沿渐变线（background-image）清掉 */
.data-table tbody tr:nth-child(even) td { background-color: var(--dc-bg-soft); }
/* ===== 行 / 列选中：与单元格框选同一套观感（整块淡色填充 + 沿整块外沿画 2px 主色边线）
   边线只画在整块的外沿：连续选中的行段/列段由 selEdges 标出首尾两端，中间不画内部线 ===== */
.data-table tbody tr.selected td,
.data-table thead tr.selected th,
.data-table tbody tr td.col-selected,
.data-table th.col-selected {
  --sel-t: 0px; --sel-b: 0px; --sel-l: 0px; --sel-r: 0px;
  background-image:
    linear-gradient(var(--dc-primary), var(--dc-primary)),
    linear-gradient(var(--dc-primary), var(--dc-primary)),
    linear-gradient(var(--dc-primary), var(--dc-primary)),
    linear-gradient(var(--dc-primary), var(--dc-primary));
  background-position: top, bottom, left, right;
  background-size: 100% var(--sel-t), 100% var(--sel-b), var(--sel-l) 100%, var(--sel-r) 100%;
  background-repeat: no-repeat;
}
/* 行选中：整行淡色底，整块四周一个框 */
.data-table tbody tr.selected td { background-color: var(--dc-primary-soft) !important; }
/* ⚠️ 表头（thead）是 position: sticky + z-index: 2，它**盖在数据行上面**；而 --dc-primary-soft 是半透明色
   （浅色 rgba(37, 99, 235, .1) / 深色 rgba(79, 140, 255, .15)）。表体用它毫无问题 —— 底下就是表格底色；
   表头若直接用，滚动时下面的数据会从表头里"透"出来，看着像表头里也有数据、很乱（用户反馈）。
   所以表头这一档改成：**不透明的表头底色打底**（background-color），淡色改用最上层的渐变叠上去。
   图层顺序要留意 —— background-image 里写在前面的在最上面：四条 2px 边线在上、淡色垫在它们下面，
   于是边线依旧是干净的主色。`--sel-t/b/l/r` 仍由下面几条按需置为 2px：自定义属性按 used value 解析，
   写在后面的 --sel-* 声明照样作用到这上面来。 */
.data-table thead tr.selected th {
  background-color: var(--dc-bg-table-head);
  background-image:
    linear-gradient(var(--dc-primary), var(--dc-primary)),
    linear-gradient(var(--dc-primary), var(--dc-primary)),
    linear-gradient(var(--dc-primary), var(--dc-primary)),
    linear-gradient(var(--dc-primary), var(--dc-primary)),
    /* 表头淡色叠**两层** ≈ 两倍浓度（浅色 10% → 约 19%，深色 15% → 约 28%）：
       表头是 sticky 的、上沿压着一整列数据，太淡就看不出这列被选中了。
       要更浓 / 更淡，增删这一层即可 —— 注意 background-position / background-size 的列表要同步增减。 */
    linear-gradient(var(--dc-primary-soft), var(--dc-primary-soft)),
    linear-gradient(var(--dc-primary-soft), var(--dc-primary-soft));
  background-position: top, bottom, left, right, center, center;
  background-size: 100% var(--sel-t), 100% var(--sel-b), var(--sel-l) 100%, var(--sel-r) 100%, 100% 100%, 100% 100%;
  background-repeat: no-repeat;
}
.data-table tbody tr.selected.row-sel-top td,
.data-table thead tr.selected.row-sel-top th { --sel-t: 2px; }
.data-table tbody tr.selected.row-sel-bottom td,
.data-table thead tr.selected.row-sel-bottom th { --sel-b: 2px; }
.data-table tbody tr.selected td:first-child,
.data-table thead tr.selected th:first-child { --sel-l: 2px; }
.data-table tbody tr.selected td:last-child,
.data-table thead tr.selected th:last-child { --sel-r: 2px; }
/* 列选中：表体单元格保持半透明淡色（底下的表格底色透一点上来，无妨）；表头就是这块的顶边，
   到「最后一行」收底边。表头**必须不透明** —— 同上，它是 sticky 的，否则数据会从列头上透出来。 */
.data-table tbody tr td.col-selected { background-color: var(--dc-primary-soft); }
.data-table th.col-selected {
  --sel-t: 2px;
  background-color: var(--dc-bg-table-head);
  background-image:
    linear-gradient(var(--dc-primary), var(--dc-primary)),
    linear-gradient(var(--dc-primary), var(--dc-primary)),
    linear-gradient(var(--dc-primary), var(--dc-primary)),
    linear-gradient(var(--dc-primary), var(--dc-primary)),
    /* 表头淡色叠**两层** ≈ 两倍浓度（浅色 10% → 约 19%，深色 15% → 约 28%）：
       表头是 sticky 的、上沿压着一整列数据，太淡就看不出这列被选中了。
       要更浓 / 更淡，增删这一层即可 —— 注意 background-position / background-size 的列表要同步增减。 */
    linear-gradient(var(--dc-primary-soft), var(--dc-primary-soft)),
    linear-gradient(var(--dc-primary-soft), var(--dc-primary-soft));
  background-position: top, bottom, left, right, center, center;
  background-size: 100% var(--sel-t), 100% var(--sel-b), var(--sel-l) 100%, var(--sel-r) 100%, 100% 100%, 100% 100%;
  background-repeat: no-repeat;
}
/* 选中整列：四边都收口成完整矩形（与表预览/NoSQL 同一套框线语言，用户口径） */
.data-table th.col-selected.col-sel-l, .data-table td.col-selected.col-sel-l { --sel-l: 2px; }
.data-table th.col-selected.col-sel-r, .data-table td.col-selected.col-sel-r { --sel-r: 2px; }
.data-table tr.col-sel-bottom td.col-selected { --sel-b: 2px; }
.data-table tbody tr:hover td { background-color: var(--dc-primary-wash); }
/* NULL：灰 + 斜体，明显区别于真实数据。
   对齐不在这里定死 —— 跟着字段类型走（见 utils/cellAlign.js 的 alignByType），
   所以下面的 .al-r 必须写在本条之后，靠后者压住它 */
.data-table td.null-cell {
  color: var(--dc-text-weak, var(--dc-text-dim));
  font-style: italic;
}
/* 对齐按 Excel 标准、只认表头字段类型：数字 / 日期右对齐、布尔居中、其余（文本 / 二进制）左对齐
   （判定见 utils/cellAlign.js）；NULL 与同列其它单元格共用同一个列级结论。
   就地编辑用的是原生 input（不继承 text-align），这里显式跟上，编辑框才和单元格同一侧 */
.data-table td.al-r { text-align: right; }
.data-table td.al-c { text-align: center; }
.data-table td.al-r .cell-input { text-align: right; }
.data-table td.al-c .cell-input { text-align: center; }
/* 结果表首列复选框列：提高选择器优先级覆盖 .data-table th/td 的 padding 与 line-height，
   否则复选框会停在 34px 行高的基线上，看起来偏上（没居中） */
.row-sel-col { width: 40px; }
.data-table th.row-sel-th, .data-table td.row-sel-td {
  width: 40px; min-width: 40px; max-width: 40px;
  padding: 0; text-align: center; vertical-align: middle; line-height: 1;
}
.data-table th.row-sel-th { background-color: var(--dc-bg-table-head); cursor: pointer; }
/* 列头整格可点（单击选中整列、右缘排序图标切排序）→ 手型。
   表数据 / NoSQL 的列头有 .sortable 给 cursor: pointer，结果表格这边漏了 ——
   于是同屏里"排序图标是手、距列边界 ±5px 的列宽热区是横竖箭头、中间是默认箭头"，
   看着像三套规矩（用户反馈）。
   注意：列宽热区那条不受影响 —— 它在 JS 里写的是**内联** cursor（内联优先级高于这里），
   离开热区时置空 → 自然落回这里的手型；贴边 ±5px 那一档是有意的（Excel/DataGrip 同款）。 */
.data-table th[data-gkey] { cursor: pointer; }
/* 数据格一律手型（三处网格口径一致）—— 单元格可单击选中、双击快捷编辑、按住拖框选。
   本视图的 td 规则里没写 cursor，靠这条从 tr 继承（另两个网格是直接写在 .data-table td 上）。
   ⚠️ 原来这里写的是"表数据/NoSQL 的 tbody tr 一直是手型"——不准确：它们虽然也有
   `tbody tr { cursor: pointer }`，但被同一份样式里的 `.data-table td { cursor: default }`
   盖掉了（td 铺满整行），所以那两个网格的数据格一直是箭头，与表头的手型不一致（用户反馈）。
   现已把三处的数据格统一为手型。
   窗口占位行（vt-gap）只是撑高的空行，排除掉，别让它也变手（col-gap 占位格在可视区外）。 */
.data-table tbody tr:not(.vt-gap) { cursor: pointer; }
.data-table th.row-sel-th :deep(.el-checkbox), .data-table td.row-sel-td :deep(.el-checkbox) { margin-right: 0; }
.lead-check { height: 18px; display: inline-flex; }
/* 行号列（Excel 行头）：显示序号，点/拖选行；选中行时行号一起高亮
   注意：这里必须用 background-color，不能用 background 简写 ——
   简写会把「行/列选中」那套外沿渐变线（background-image）一并清掉，
   表现就是序号列缺边线、看着没被选中 */
.data-table td.row-sel-td {
  cursor: pointer; user-select: none;
  color: var(--dc-text-dim); font-size: calc(var(--grid-fs, 14px) - 1px);
}
.data-table td.row-sel-td:hover { background-color: var(--dc-primary-wash); color: var(--dc-text); }
.data-table td.row-sel-td.row-num-on {
  background-color: var(--dc-primary-soft);
  color: var(--dc-primary); font-weight: 600;
}
.row-num-tx { display: inline-block; }
/* 拖拽列排序反馈 */
/* 拖列落点提示：同样是表头（sticky），不能透 —— 不透明底色 + 一层 wash 渐变。
   原来用 `background` 简写：既让数据透出来，又会把上面那套 background-image（选中边线）清掉；
   而且 background-position/size 不重置的话，会接着用上面 5 个值的列表（size 第一项是 100% var(--sel-t)，
   对单层图就是 100% 0 = 高度 0，完全看不见），所以这里必须把它们显式写回单值。 */
.data-table th.col-drag-over {
  box-shadow: inset 2px 0 0 var(--dc-primary);
  background-color: var(--dc-bg-table-head);
  background-image: linear-gradient(var(--dc-primary-wash), var(--dc-primary-wash));
  background-position: center;
  background-size: 100% 100%;
  background-repeat: no-repeat;
}
/* 选中的列（Ctrl/Cmd 点表头加选、Shift 连选）：表头高亮 + 底部主色条 */
/* 选中的列：底色与外沿边线见上方「行 / 列选中」样式块 */
.data-table th.col-dragging { opacity: 0.5; }
/* 行选中的填充与边线见上方「行 / 列选中」样式块（这里不能再写 background 简写，会清掉外沿线） */
.data-table td.active-cell { outline: 2px solid var(--dc-primary); outline-offset: -2px; }
/* 就地编辑（双击进入）：输入框铺满格子，与「查看数据」页签一致 */
.data-table td.cell-editing { padding: 0; }
.data-table td.cell-editing .cell-input {
  width: 100%; height: 100%; box-sizing: border-box; border: none; outline: none;
  padding: 0 9px; font: inherit; color: var(--dc-text); background: var(--dc-bg);
}
.data-table td.cell-edited { background: var(--dc-warning-wash, rgba(230,162,60,.14)); }
.data-table td.cell-edited::after {
  content: ''; position: absolute; top: 0; right: 0; width: 0; height: 0;
  border-top: 7px solid var(--dc-warning, #e6a23c); border-left: 7px solid transparent;
}
.data-table td { position: relative; }
.data-table-wrap:focus { outline: none; }
.error-block { margin: 14px; padding: 14px 16px; background: var(--dc-danger-wash); border: 1px solid var(--dc-danger); border-radius: 8px; color: var(--dc-danger); font-size: 13px; line-height: 1.7; }
.error-head { display: flex; align-items: center; justify-content: space-between; gap: 8px; margin-bottom: 10px; }
.error-head-left { display: flex; align-items: center; gap: 8px; }
.error-icon { color: var(--dc-danger); font-size: 18px; }
.error-title { font-weight: 600; color: var(--dc-danger); font-size: 14px; }
.error-time { color: var(--dc-text-dim); font-size: 13px; margin-left: auto; }
.error-message { font-family: "SF Mono", Consolas, monospace; white-space: pre-wrap; word-break: break-all; background: var(--dc-bg-soft); padding: 12px 14px; border-radius: 6px; color: var(--dc-danger); font-size: 14px; line-height: 1.8; max-height: 420px; overflow: auto; }
.has-more-alert { margin: 6px 10px 0; flex-shrink: 0; }
/* AI 优化/解释弹窗：正文撑满、内容区自己滚（原来封顶 440px，全屏后下半屏全空） */
:global(.el-dialog.sqlq-ai-dialog > .el-dialog__body) {
  display: flex; flex-direction: column; overflow: hidden;
}
.ai-dialog-body { flex: 1 1 auto; min-height: 160px; overflow: auto; }
.ai-loading { display: flex; flex-direction: column; align-items: center; gap: 10px; padding: 40px 0; color: var(--dc-text-dim); }
/* 错误原因：不再整块刷成黄色。
   深色主题下高饱和底色 + 同色边框 + 同色正文，一整块黄压在灰底上非常刺眼（真机反馈）。
   改成中性卡片 + 左侧 3px 琥珀引导条：颜色只做「提示」，正文仍用正常文字色，读起来不累。 */
.ai-error-reason {
  position: relative; padding: 9px 12px 9px 15px; margin-bottom: 12px;
  border: 1px solid var(--dc-border); border-radius: 8px;
  background: var(--dc-bg-soft);
  font-size: 13.5px; line-height: 1.7; color: var(--dc-text-mid);
}
.ai-error-reason::before {
  content: ''; position: absolute; left: 0; top: 9px; bottom: 9px; width: 3px;
  border-radius: 0 3px 3px 0; background: var(--dc-warning);
}
.ai-reason-label { font-weight: 600; color: var(--dc-warning); margin-right: 4px; }
/* 结论统一走 .ai-markdown（全局样式），这里只补对话框内的滚动留白 */
.ai-dialog-body .ai-markdown { font-size: 14px; }

/* 证据链卡片：AI 修复结果到底跑没跑、回来多少行 / 报什么错。
   三种色调：ok（真的跑通了）/ bad（说修好了但跑还是错）/ skip（没法验，别假装验过）。

   配色只做点缀：底色一律用中性卡片色，成功/失败只体现在左侧 3px 引导条和标题文字上。
   之前是「同色边框 + 同色底 + 整行同色文字」，深色主题里一块纯绿/纯红糊在弹窗中间，
   比结论本身还抢眼 —— 这里要表达的是"验过了"，不是报警。 */
.ai-evidence {
  position: relative; margin-top: 12px;
  border: 1px solid var(--dc-border); border-radius: 8px;
  background: var(--dc-bg-soft); overflow: hidden;
}
.ai-evidence::before {
  content: ''; position: absolute; left: 0; top: 0; bottom: 0; width: 3px;
  background: var(--dc-border);
}
.ai-evidence.ev-ok::before { background: var(--dc-success); }
.ai-evidence.ev-bad::before { background: var(--dc-danger); }
.ev-head {
  display: flex; align-items: center; gap: 8px; padding: 8px 12px 8px 15px;
  font-size: 13px; line-height: 1.5; color: var(--dc-text-dim);
}
.ev-ok .ev-head :deep(.el-icon), .ev-ok .ev-title { color: var(--dc-success); }
.ev-bad .ev-head :deep(.el-icon), .ev-bad .ev-title { color: var(--dc-danger); }
.ev-title { font-weight: 600; flex: none; }
.ev-msg { flex: 1 1 auto; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.ev-ms { flex: none; color: var(--dc-text-dim); font-variant-numeric: tabular-nums; }
.ev-table-wrap { max-height: 180px; overflow: auto; border-top: 1px solid var(--dc-border); background: var(--dc-code-bg); }
.ev-table { width: 100%; border-collapse: collapse; font-size: 12px; }
.ev-table th, .ev-table td {
  padding: 4px 10px; text-align: left; white-space: nowrap;
  border-bottom: 1px solid var(--dc-border-soft);
}
.ev-table th { position: sticky; top: 0; background: var(--dc-bg-card); color: var(--dc-text-dim); font-weight: 600; }

/* 用量脚注的样式统一在 common/AiUsageNote.vue（AI 助手对话用的是同一个组件） */

/* 脚本列表 */
.script-list { max-height: 320px; overflow: auto; }
.script-item { display: flex; align-items: center; gap: 10px; padding: 10px 12px; border-radius: 6px; cursor: pointer; transition: background .15s; }
.script-item:hover { background: var(--dc-bg-hover); }
.script-name { flex: 1; font-size: 14px; color: var(--dc-text); }
.script-time { font-size: 12px; color: var(--dc-text-dim); }

/* SQL 执行历史下拉 */
.hist-dropdown .el-dropdown-menu { padding: 0; }
.hist-head { display: flex; align-items: center; justify-content: space-between; padding: 8px 12px; border-bottom: 1px solid var(--dc-border); font-size: 14px; font-weight: 600; }
.hist-list { max-height: 62vh; overflow: auto; min-width: 480px; max-width: 720px; }
.hist-item { padding: 8px 12px; border-bottom: 1px solid var(--dc-border); cursor: pointer; }
.hist-item:hover { background: var(--dc-hover); }
.hist-meta { display: flex; gap: 10px; align-items: center; font-size: 12px; color: var(--dc-text-dim); margin-bottom: 4px; }
.hist-db { color: var(--dc-primary); font-weight: 600; }
.hist-sql { font-family: monospace; font-size: 13px; color: var(--dc-text); display: -webkit-box; -webkit-line-clamp: 8; -webkit-box-orient: vertical; overflow: hidden; white-space: pre-wrap; word-break: break-all; }
.hist-ops { margin-top: 4px; text-align: right; }
.hist-empty { padding: 20px; text-align: center; color: var(--dc-text-dim); font-size: 14px; }
</style>

<style>
/* 语句起始行在行号左侧 glyph 边栏里的「▶ 执行」标记：
   挂在 Monaco 生成的 DOM 上，必须用全局样式。::before 画三角形，hover 提亮放大。
   绿 = 可执行；红（.sqlq-sql-run-err）= 该条执行失败（hover 看报错，点击重跑）。 */
.sqlq-sql-run-glyph::before {
  content: '\25B6';
  color: #16a34a;
  font-size: 10px;
  margin-left: 5px;
  cursor: pointer;
  transition: transform .12s, color .12s;
  display: inline-block;
}
.sqlq-sql-run-glyph:hover::before {
  color: #22c55e;
  transform: scale(1.3);
}
.sqlq-sql-run-glyph.sqlq-sql-run-err::before { color: #dc2626; }
.sqlq-sql-run-glyph.sqlq-sql-run-err:hover::before { color: #ef4444; transform: scale(1.3); }

/* 光标所在语句的框（见 updateStmtBox）：一眼看出「执行」会跑哪一段。
   整行装饰挂的是 Monaco 内部 DOM，**必须全局样式**。
   四条边拆给两种行：每行出左右边线，首行补上、末行补下，拼成一个框；单行语句两个类都带。
   **不要再把左边线往外挪**（曾经的 margin-left:-3px + padding-left:3px）：整行装饰挂在
   .view-line 里，而 view-lines 这一层会按**正文左缘**裁剪，负偏移画出去的左边线（连同首行
   上边线的左端 3px）会被裁掉 —— 表现就是「蓝框缺了左边、不闭合」（用户截图反馈）。
   左边线落在正文左缘即可：与上下边线同一个 x，四边自然闭合。

   样式（用户要求「简约好看」）：**不铺底色，只留一圈细虚线**。
   底色版把整段代码染成蓝色，读代码时像被荧光笔涂过一遍 —— 长语句尤其"重"，且与选中高亮、
   查找高亮叠在一起会糊成一片。改成虚线后：框只负责"划出范围"，文字保持原本的底色与对比度；
   虚线本身是"临时边界"的通用语汇（选区、裁剪框），一眼就知道是提示而不是内容。
   颜色用 primary-light 而不是 primary：虚线比实线视觉重量大，降一档亮度正好，深浅主题都成立。 */
.monaco-editor .sqlq-stmt-box {
  border-left: 1px dashed var(--dc-primary-light);
  border-right: 1px dashed var(--dc-primary-light);
}
.monaco-editor .sqlq-stmt-box.sqlq-stmt-box-first {
  border-top: 1px dashed var(--dc-primary-light);
  border-top-left-radius: 5px;
  border-top-right-radius: 5px;
}
.monaco-editor .sqlq-stmt-box.sqlq-stmt-box-last {
  border-bottom: 1px dashed var(--dc-primary-light);
  border-bottom-left-radius: 5px;
  border-bottom-right-radius: 5px;
}
/* 单行语句：上下边线落在同一行，四角都要圆 */
.monaco-editor .sqlq-stmt-box.sqlq-stmt-box-first.sqlq-stmt-box-last { border-radius: 5px; }

/* 写操作确认弹窗（AI 生成 / 手工编写）：生成 SQL 动辄多行，默认 420px 会把语句挤成
   窄条竖着滚，加宽到 700px（窄屏仍收在 92vw 内）；正文区高度放宽到 68vh。 */
.el-message-box.sqlq-wide-box {
  --el-messagebox-width: 700px;
  max-width: min(700px, 92vw);
}
.sqlq-wide-box .el-message-box__message p { max-height: 68vh; }

/* 结果表右键菜单（teleport 到 body，需全局样式） */
.grid-ctx-menu {
  position: fixed; z-index: 3000; min-width: 168px;
  max-height: calc(100vh - 16px); overflow: auto;
  background: var(--dc-bg-card, #fff);
  border: 1px solid var(--dc-border, #dcdfe6);
  border-radius: 8px; padding: 4px;
  box-shadow: 0 6px 20px rgba(0, 0, 0, 0.16);
  font-size: 13px; color: var(--dc-text, #303133);
  user-select: none;
}
.grid-ctx-menu .ctx-item { display: flex; align-items: center; gap: 10px; padding: 6px 10px; border-radius: 5px; cursor: pointer; white-space: nowrap; }
.grid-ctx-menu .ctx-item:hover,
.grid-ctx-menu .ctx-item.ctx-active { background: var(--dc-primary-wash, #ecf5ff); }
.grid-ctx-menu .ctx-item.ctx-disabled { opacity: 0.45; cursor: not-allowed; }
.grid-ctx-menu .ctx-item.ctx-disabled:hover { background: transparent; }
.grid-ctx-menu .ctx-item.ctx-sep { height: 1px; padding: 0; margin: 4px 6px; background: var(--dc-border, #dcdfe6); cursor: default; }
.grid-ctx-menu .ctx-item.ctx-sep:hover { background: var(--dc-border, #dcdfe6); }
.grid-ctx-menu .ctx-label { flex: 1 1 auto; }
.grid-ctx-menu .ctx-shortcut { flex: 0 0 auto; font-size: 12px; color: var(--dc-text-dim, #909399); }
.grid-ctx-menu .ctx-arrow { flex: 0 0 auto; color: var(--dc-text-dim, #909399); }
.grid-ctx-menu.grid-ctx-sub { z-index: 3100; }


/* 「选择显示字段」下拉（popper 挂到 body，需全局样式，与数据表一致） */
.col-vis-dropdown .col-vis { max-height: 340px; overflow: auto; padding: 4px; min-width: 190px; }
.col-vis-dropdown .col-vis-head {
  display: flex; align-items: center; justify-content: space-between;
  padding: 2px 8px 8px; font-size: 13px; font-weight: 600; color: var(--dc-text-mid, #606266);
  border-bottom: 1px solid var(--dc-border, #ebeef5); margin-bottom: 4px;
}
.col-vis-dropdown .col-vis-item {
  display: flex; width: 100%; margin: 0; padding: 4px 8px; box-sizing: border-box;
  border-radius: 4px; height: auto;
}
.col-vis-dropdown .col-vis-item:hover { background: var(--dc-bg-hover, #f5f7fa); }
.col-vis-dropdown .col-vis-item .el-checkbox__label {
  overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: 13px;
}
</style>

<!-- 报错语句标红 + 语句面包屑：decorations/chips 落在 Monaco 内部 DOM 与全局层，须用非 scoped 样式 -->
<style>
/* 报错语句：行内出错标识符红波浪线（行首的指示与绿 ▶ 合并为红 ▶，样式见 .sqlq-sql-run-err） */
.stmt-err-token {
  text-decoration: underline wavy #e34d4d;
  text-underline-offset: 3px;
}
/* 模板变量行内着色（updateTplVarDecos 挂的装饰）：青 = 变量库里有（执行时直接用默认值，
   不弹窗）；橙 = 库里没有（执行时会弹窗询问）。!important 压过 Monaco 的 .mtk token 色，
   否则主题的语法高亮会把装饰色盖掉。 */
.tv-var-hit { color: #35d0c5 !important; }
.tv-var-miss { color: #ff9f5a !important; }
.stmt-bar {
  display: flex; align-items: center; gap: 4px; flex-wrap: nowrap;
  padding: 3px 8px; flex-shrink: 0;
  border-bottom: 1px solid var(--dc-border);
  background: var(--dc-bg-soft);
  overflow: hidden;
}
.stmt-bar-label { font-size: 12px; color: var(--dc-text-dim); margin-right: 2px; white-space: nowrap; flex-shrink: 0; }
/* 语句带：一行放多少是多少，超出横向滚（滚动条隐藏，用两端箭头导航） */
.stmt-strip {
  display: flex; align-items: center; gap: 4px;
  flex: 1 1 auto; min-width: 0;
  overflow-x: auto; scrollbar-width: none;
}
.stmt-strip::-webkit-scrollbar { display: none; }
/* 两端 ‹ › 箭头：只在对应方向还有内容时出现 */
.stmt-nav {
  display: inline-flex; align-items: center; justify-content: center;
  width: 18px; height: 18px; flex-shrink: 0;
  border: 1px solid var(--dc-border); border-radius: 9px;
  background: var(--dc-bg-card); color: var(--dc-text-mid);
  cursor: pointer;
  transition: color .12s, border-color .12s;
}
.stmt-nav:hover { color: var(--dc-primary); border-color: var(--dc-primary); }
.stmt-chip {
  font-size: 12px; line-height: 1; padding: 4px 8px;
  border: 1px solid var(--dc-border); border-radius: 10px;
  background: var(--dc-bg-card); color: var(--dc-text-mid);
  cursor: pointer; white-space: nowrap;
  transition: color .12s, border-color .12s;
}
.stmt-chip:hover { color: var(--dc-primary); border-color: var(--dc-primary); }
/* 面包屑 ▶：悬停该 chip 时才出现，点击只执行那一条 */
.stmt-run {
  display: none; align-items: center; justify-content: center;
  margin-left: 2px; width: 14px; height: 14px; border-radius: 50%;
  background: var(--dc-primary); color: #fff; vertical-align: -2px;
}
.stmt-chip:hover .stmt-run { display: inline-flex; }
.stmt-run:hover { opacity: .8; }
/* 模板变量填参弹窗：参数名做成"占位符胶囊"（一眼看出它是 SQL 里的 :name），
   输入框吃掉剩余宽度；说明放一条浅底提示条，两行分开说"记住"与"转义"。 */
.var-lead { font-size: 12.5px; color: var(--dc-text-dim); margin: -2px 0 12px; }
.var-row { display: flex; align-items: center; gap: 10px; margin-bottom: 8px; }
.var-row:last-of-type { margin-bottom: 0; }
/* 类型提示：该变量将按什么形态写入 SQL（列推断/显式声明），浅底小字不抢焦点 */
.var-kind {
  flex-shrink: 0; padding: 2px 8px; border-radius: 6px; font-size: 12px;
  color: var(--dc-text-dim); background: var(--dc-bg-soft, rgba(127,127,127,.08));
  border: 1px solid var(--dc-border, rgba(127,127,127,.15));
}
.var-name {
  flex-shrink: 0; min-width: 76px; max-width: 42%; padding: 3px 9px; border-radius: 6px;
  text-align: center; font-family: 'SF Mono', ui-monospace, Consolas, monospace; font-size: 12.5px;
  color: var(--dc-primary); background: var(--dc-primary-wash); border: 1px solid var(--dc-primary-light);
  overflow: hidden; text-overflow: ellipsis; white-space: nowrap;
}
.var-row .el-input { flex: 1; }
/* 单元格编辑缓冲条：贴在底栏上方，弱底色提醒还有改动没落地。
   底色用主题令牌 --dc-warning-wash，**别用 Element 的 --el-color-warning-light-9** ——
   那是 Element 浅色主题的色阶，而本项目的深色是默认主题、并没有引入 Element 的深色变量表，
   于是深色下这条只有它亮成一片浅黄（用户反馈"深色模式修改数据的提示背景太亮"）。
   --dc-warning-wash 在深色是 rgba(245,179,77,.16)、浅色是 rgba(217,119,6,.12)，两边都合适。 */
.edit-bar { display: flex; align-items: center; gap: 10px; padding: 4px 12px; border-top: 1px solid var(--dc-border); background: var(--dc-warning-wash); flex-shrink: 0; }
.edit-bar-text { font-size: 12px; color: var(--dc-text); }
</style>
