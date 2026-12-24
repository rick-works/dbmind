<template>
  <el-dialog v-model="visible" width="820px" :close-on-click-modal="false" append-to-body class="main-dialog dump-dialog">
    <template #header>
      <div class="dlg-title">
        <span class="dlg-title-ic"><el-icon :size="16"><Download /></el-icon></span>
        <span>{{ $t('dump.title') }}</span>
      </div>
    </template>
    <el-form label-width="80px" size="small" v-loading="loading" :element-loading-text="$t('dump.loadingObjects')">
        <!-- 导出格式：SQL（结构+数据）已含数据，无需再单独勾「表数据」 -->
        <el-form-item :label="$t('dump.exportFormat')">
          <el-radio-group v-model="format">
            <el-radio-button value="sql">{{ $t('dump.fmtSql') }}</el-radio-button>
            <el-radio-button value="sql-ddl">{{ $t('dump.fmtDdl') }}</el-radio-button>
          </el-radio-group>
        </el-form-item>

        <!-- 通用选项 -->
        <el-form-item :label="$t('dump.commonOptions')">
          <div style="display:flex;flex-wrap:wrap;gap:4px 14px;">
            <el-checkbox v-model="opts.includeDrop">DROP IF EXISTS</el-checkbox>
          </div>
        </el-form-item>

        <!-- 对象选择：类型即页签（带「已选/总数」），列表按多列网格铺开 ——
             一屏能看到几十个对象，比原来一列滚到底快得多；类型为空的页签置灰 -->
        <el-form-item :label="$t('dump.chooseObjects')">
          <el-tabs v-model="activeTab" type="border-card" size="small" style="width:100%;background:transparent;" class="dump-tabs">
            <el-tab-pane v-for="g in dumpGroups" :key="g.key" :name="g.key"
                         :disabled="g.key !== 'table' && !g.list.length">
              <template #label>
                <span class="dump-tab-label">
                  {{ $t(g.labelKey) }}<span class="dump-tab-n">{{ g.selected.value.length }}/{{ g.list.length }}</span>
                </span>
              </template>
              <div class="dump-obj-list">
                <div class="dump-obj-head">
                  <el-checkbox v-model="g.all.value" @change="(v) => toggleAllByType(g.key, v)">
                    {{ $t('common.selectAll') }}
                  </el-checkbox>
                  <span class="dump-obj-count">{{ $t('dmp.selected', { n: g.selected.value.length, total: g.list.length }) }}</span>
                </div>
                <el-checkbox-group v-model="g.selected.value" class="dump-obj-grid">
                  <el-checkbox v-for="t in g.list" :key="t" :value="t" :title="t" class="dump-obj-cell">{{ t }}</el-checkbox>
                </el-checkbox-group>
              </div>
            </el-tab-pane>
          </el-tabs>
        </el-form-item>

      </el-form>
    <template #footer>
      <div style="display:flex;align-items:center;justify-content:space-between;width:100%;">
        <span style="color:var(--dc-muted);font-size: 13px;">{{ $t('dmp.selectedObjects', { n: totalSelected }) }}</span>
        <div>
          <el-button :disabled="exportTask.status === 'running'" @click="visible = false">{{ $t('common.close') }}</el-button>
          <el-button type="primary" :disabled="totalSelected === 0 || exportTask.status === 'running'" @click="doDump">{{ $t('dump.startExport') }}</el-button>
        </div>
      </div>
    </template>

    <TaskProgressDialog
      v-model:visible="exportTask.visible"
      task-kind="dump"
      :target-name="$t('dump.dbTarget')"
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
      @cancel="exportTask.cancel(ctx.connId)"
      @close="onTaskClose"
    />
  </el-dialog>
</template>

<script setup>
// 数据库转储弹窗（从 MainView 拆出）：打开时自动拉取各类型对象列表，本地生成 SQL/DDL 并下载。
import { ref, computed, watch, onBeforeUnmount } from 'vue'
import { ElMessage } from 'element-plus'
import { t } from '../../utils/i18n'
import { readBackendSetting, writeBackendSetting, writeBackendSettingNow } from '../../utils/backendPrefs'
import { listTables, listProcedures, listTriggers, listEvents, exportDbStart } from '../../api'
import { splitRoutines } from '../../utils/routines'
import TaskProgressDialog from '../../common/TaskProgressDialog.vue'
import { useExportTask } from '../../utils/useExportTask'

const props = defineProps({
  modelValue: { type: Boolean, default: false },
  conn: { type: Object, default: null },
  database: { type: String, default: '' }
})
const emit = defineEmits(['update:modelValue'])

const visible = computed({
  get: () => props.modelValue,
  set: (v) => emit('update:modelValue', v)
})

const loading = ref(false)
// 记住上一次的导出选择（真身存 app_settings `data.dumpPrefs`，localStorage 作缓存与迁移来源）：
// 转储是个高频重复动作，每次都重置回默认等于逼用户天天重选一遍格式和对象类型
const DUMP_KEY = 'dbmind_dump'
const DUMP_BACKEND_KEY = 'data.dumpPrefs'
const loadDumpPrefs = () => {
  try { return JSON.parse(localStorage.getItem(DUMP_KEY) || '{}') } catch { return {} }
}
const lastPrefs = loadDumpPrefs()
const format = ref(lastPrefs.format || 'sql')
const opts = ref({ includeDrop: lastPrefs.includeDrop ?? true })
let dumpPrefsTouched = false
readBackendSetting(DUMP_BACKEND_KEY).then((raw) => {
  if (dumpPrefsTouched) return
  if (typeof raw === 'string' && raw) {
    try {
      const saved = JSON.parse(raw)
      if (saved && typeof saved === 'object') {
        if (typeof saved.format === 'string' && saved.format) format.value = saved.format
        if (typeof saved.includeDrop === 'boolean') opts.value.includeDrop = saved.includeDrop
        try { localStorage.setItem(DUMP_KEY, raw) } catch { /* ignore */ }
      }
    } catch { /* 后端数据损坏：保留本地 */ }
  } else if (lastPrefs.format || typeof lastPrefs.includeDrop === 'boolean') {
    writeBackendSettingNow(DUMP_BACKEND_KEY, JSON.stringify({ format: format.value, includeDrop: opts.value.includeDrop }))
  }
}).catch(() => { /* 后端不可达：沿用本地 */ })
const activeTab = ref('table')
const tables = ref([])
const views = ref([])
const funcs = ref([])
const procs = ref([])
const triggers = ref([])
const events = ref([])
const selectedTable = ref([])
const selectedView = ref([])
const selectedFunc = ref([])
const selectedProc = ref([])
const selectedTrigger = ref([])
const selectedEvent = ref([])
const allTable = ref(false)
const allView = ref(false)
const allFunc = ref(false)
const allProc = ref(false)
const allTrigger = ref(false)
const allEvent = ref(false)

/**
 * 打开那一刻钉住的连接与库。
 *
 * 弹窗开着的时候主界面仍可能切换连接（树的懒加载完成、标签页联动都会改 currentConnId），
 * 各处请求若各读各的 `props.conn`，就会出现「表清单来自 A 连接、例程清单来自 B 连接」
 * 的串台（真机：MySQL 的 demo 库配上一个 PostgreSQL 连接去查 events）。
 * 所有请求与导出参数都用这份快照，与外部当前选中项解耦。
 */
const ctx = ref({ connId: '', connName: '', database: '' })
// 转储走异步任务，显示进度条 + 实时日志 + 可取消 + 完成后自动下载
const exportTask = useExportTask()
// 转储进行中被卸载（换页、关窗）：关掉任务，别留一个孤儿轮询
onBeforeUnmount(() => exportTask.close())
const totalSelected = computed(() =>
  selectedTable.value.length +
  selectedView.value.length +
  selectedFunc.value.length +
  selectedProc.value.length +
  selectedTrigger.value.length +
  selectedEvent.value.length
)
/** 页签 = 对象类型：列表与选中项都是 ref，模板里按 g.selected.value 读写 */
const dumpGroups = computed(() => [
  { key: 'table', labelKey: 'dump.objTable', list: tables.value, selected: selectedTable, all: allTable },
  { key: 'view', labelKey: 'dump.objView', list: views.value, selected: selectedView, all: allView },
  { key: 'function', labelKey: 'dump.objFunction', list: funcs.value, selected: selectedFunc, all: allFunc },
  { key: 'procedure', labelKey: 'dump.objProcedure', list: procs.value, selected: selectedProc, all: allProc },
  { key: 'trigger', labelKey: 'dump.objTrigger', list: triggers.value, selected: selectedTrigger, all: allTrigger },
  { key: 'event', labelKey: 'dump.objEvent', list: events.value, selected: selectedEvent, all: allEvent }
])

const reset = () => {
  format.value = 'sql'
  opts.value = { includeDrop: true }
  activeTab.value = 'table'
  tables.value = []; views.value = []; funcs.value = []
  procs.value = []; triggers.value = []; events.value = []
  selectedTable.value = []; selectedView.value = []; selectedFunc.value = []
  selectedProc.value = []; selectedTrigger.value = []; selectedEvent.value = []
  allTable.value = false; allView.value = false; allFunc.value = false
  allProc.value = false; allTrigger.value = false; allEvent.value = false
}

const loadObjects = async (type) => {
  const db = ctx.value.database
  const connId = ctx.value.connId
  if (!db || !connId) return
  try {
    switch (type) {
      case 'function':
        // 函数与存储过程共用同一个清单接口（返回里带 routineType），
        // 由下面 procedure 那一支一起填，这里不用再请求一次
        break
      case 'procedure':
        { const list = await listProcedures(connId, db)
          // 这个清单同时包含存储过程与函数：以前全塞进「存储过程」，函数页签永远是 0/0，
          // 而勾了函数会按「存储过程」去取定义（show create procedure 找不到）—— 按类型分开
          const { procedures, functions } = splitRoutines(list)
          procs.value = procedures
          funcs.value = functions }
        break
      case 'trigger':
        { const list = await listTriggers(connId, db)
          triggers.value = list.map(o => o.name || o.Name || o.TRIGGER_NAME || String(o)) }
        break
      case 'event':
        { const list = await listEvents(connId, db)
          events.value = list.map(o => o.name || o.Name || o.EVENT_NAME || String(o)) }
        break
    }
  } catch (e) {
    // 忽略不支持的对象类型
  }
}

// 打开弹窗时重置状态并拉取对象列表
//
// 请求代次：快速「关闭再打开」、或打开期间切库时，上一次的 listTables 可能**后到**，
// 把 tables/views 覆盖成**上一个库**的清单 —— 那会按错误的清单去导出（选了 A 库的表、
// 实际去 dump B 库）。每次打开自增，回来的不是最新代次就整段丢弃。
let loadSeq = 0
watch(() => props.modelValue, (open) => {
  if (!open || !props.database || !props.conn) return
  const seq = ++loadSeq
  // 钉住本次要导的连接与库，后面所有请求 / 导出都只认这份快照
  ctx.value = { connId: props.conn.id, connName: props.conn.name || '', database: props.database }
  reset()
  loading.value = true
  ;(async () => {
    try {
      const list = await listTables(ctx.value.connId, ctx.value.database)
      if (seq !== loadSeq) return
      tables.value = list.filter(t => (t.type || 'TABLE') === 'TABLE').map(t => t.name)
      views.value = list.filter(t => t.type === 'VIEW').map(t => t.name)
    } catch (e) {
      if (seq !== loadSeq) return
      tables.value = []
      ElMessage.error(t('dump.loadTablesFailed'))
    }
    if (seq !== loadSeq) return
    // 异步加载其他对象
    loadObjects('function')
    loadObjects('procedure')
    loadObjects('trigger')
    loadObjects('event')
  })().finally(() => { if (seq === loadSeq) loading.value = false })
})

// 切换导出格式不再需要联动别的复选框：格式本身就决定了带不带数据

const toggleAllByType = (type, val) => {
  switch (type) {
    case 'table': selectedTable.value = val ? [...tables.value] : []; break
    case 'view': selectedView.value = val ? [...views.value] : []; break
    case 'function': selectedFunc.value = val ? [...funcs.value] : []; break
    case 'procedure': selectedProc.value = val ? [...procs.value] : []; break
    case 'trigger': selectedTrigger.value = val ? [...triggers.value] : []; break
    case 'event': selectedEvent.value = val ? [...events.value] : []; break
  }
}

const doDump = async () => {
  const db = ctx.value.database
  const connId = ctx.value.connId
  if (!db || !connId || totalSelected.value === 0) return
  const fmt = format.value
  // 落盘本次选择，下次打开沿用
  dumpPrefsTouched = true
  const prefsRaw = JSON.stringify({ format: fmt, includeDrop: opts.value.includeDrop })
  try { localStorage.setItem(DUMP_KEY, prefsRaw) } catch { /* 存不进就只当本次没记 */ }
  writeBackendSetting(DUMP_BACKEND_KEY, prefsRaw, 250)
  const payload = {
    database: db,
    format: fmt,
    // 对象清单就是用户勾的这些：明确告诉后端「表为空」不等于「整库全部表」，
    // 否则只勾视图时会被当成「全部表 + 这些视图」
    allTables: false,
    tables: selectedTable.value,
    views: selectedView.value,
    functions: selectedFunc.value,
    procedures: selectedProc.value,
    triggers: selectedTrigger.value,
    events: selectedEvent.value,
    options: {
      includeDrop: opts.value.includeDrop,
      // 数据只由格式决定：SQL（结构+数据）带数据，仅 DDL 不带（后端也按 format 兜底）
      includeData: fmt === 'sql'
    }
  }
  // zip 类（csv/json/excel）下载文件扩展名为 .zip，sql 类为 .sql
  const dlFormat = (fmt === 'csv' || fmt === 'json' || fmt === 'excel') ? 'zip' : 'sql'
  // kind='dump'：任务中心把「整库 SQL 转存」与「表/查询结果导出」分开列；
  // title 带连接名与库名 —— 关掉弹窗之后，任务中心里这是唯一能认出它的信息
  await exportTask.start(connId, payload, db, dlFormat, exportDbStart, {
    kind: 'dump',
    title: `${ctx.value.connName || ''} / ${db} · ${t('sync.kindDump')}`,
    database: db
  })
}

// 任务结束（完成/失败/取消）：关闭进度弹窗并关闭本弹窗
const onTaskClose = () => {
  exportTask.close()
  visible.value = false
}
</script>

<style scoped>
.dlg-title { display: flex; align-items: center; gap: 8px; }
.dlg-title-ic {
  width: 26px; height: 26px; border-radius: 7px; display: inline-flex;
  align-items: center; justify-content: center; color: var(--dc-on-primary);
  background: linear-gradient(135deg, var(--dc-primary), var(--dc-primary-deep));
  box-shadow: 0 2px 8px var(--dc-primary-glow);
}
/* ===== 全屏 / 拖大后对象列表要吃掉剩余高度 =====
   原来 6 个页签各自写死 max-height:clamp(200px,34vh,420px)，弹窗拉高后下面空一大块。
   改成一条 flex 链：正文 → 表单 → 最后一个 form-item → tabs → tab-pane → .dump-obj-list。
   弹窗根节点/内部元素是 teleport 出来的，不带 data-v，所以整条链必须写成 :global。 */
:global(.el-dialog.dump-dialog > .el-dialog__body) {
  display: flex; flex-direction: column; overflow: hidden;
}
:global(.el-dialog.dump-dialog > .el-dialog__body > .el-form) {
  flex: 1 1 auto; min-height: 0; display: flex; flex-direction: column;
}
/* 前三个表单项（格式/选项/对象类型）按内容高度，剩下的全给最后一个（对象列表） */
:global(.el-dialog.dump-dialog > .el-dialog__body > .el-form > .el-form-item) { flex: none; }
/* 最后一个表单项保持 Element 默认的「标签在左、控件在右」行布局（别改成 column，
   那样标签会跑到 tabs 上面，和上面三个表单项不一致），只让它吃掉剩余高度 */
:global(.el-dialog.dump-dialog .el-form > .el-form-item:last-child) {
  flex: 1 1 auto; min-height: 0;
  /* Element 给表单项留了 18px 下边距；最后一个吃掉剩余高度后这段空白就变成
     「列表底部到正文底部」的一条缝（实测 20px），去掉 */
  margin-bottom: 0;
}
/* 关键两个属性缺一不可：
   ① Element 给 __content 的是 align-items:center，交叉轴居中会让里面的 tabs
      按自身内容高度（实测 2649px）撑出去、而不是被拉伸到本行可用高度 —— 必须 stretch；
   ② Element 还给 __content 加了 flex-wrap:wrap，换行的 flex 行高取「行内最高子项」，
      照样是 2649 —— 必须 nowrap，单行才会按容器高度拉伸。 */
:global(.el-dialog.dump-dialog .el-form-item:last-child > .el-form-item__content) {
  flex: 1 1 auto; min-height: 0; align-items: stretch; flex-wrap: nowrap;
}
:global(.el-dialog.dump-dialog .el-form-item:last-child .el-form-item__content > .el-tabs) {
  flex: 1 1 auto; min-height: 0; display: flex; flex-direction: column;
}
/* 再往下两层才是真正的「没接上」：el-tabs__content 默认是 block，flex 高度在这里断掉；
   el-tab-pane 默认不参与拉伸。两层都补成纵向 flex + min-height:0 才能一路传到列表 */
:global(.el-dialog.dump-dialog .dump-tabs > .el-tabs__content) {
  flex: 1 1 auto; min-height: 0; display: flex; flex-direction: column; overflow: hidden;
}
:global(.el-dialog.dump-dialog .dump-tabs .el-tab-pane) {
  flex: 1 1 auto; min-height: 0; display: flex; flex-direction: column; overflow: hidden;
}
/* 列表自己滚：min-height 必须是 0（原来写 160px，空间不够时会被它顶出去） */
.dump-obj-list { flex: 1 1 auto; min-height: 0; overflow: auto; padding: 6px 8px; }
/* 多列网格：宽屏一屏能看几十个对象；名字过长用省略号，悬浮 title 看全名 */
.dump-obj-grid {
  display: grid; align-content: start;
  grid-template-columns: repeat(auto-fill, minmax(190px, 1fr));
  gap: 2px 14px;
}
.dump-obj-cell { margin: 0; min-width: 0; }
.dump-obj-cell :deep(.el-checkbox__label) {
  display: block; width: 100%;
  overflow: hidden; text-overflow: ellipsis; white-space: nowrap;
}
.dump-obj-head { display: flex; align-items: center; gap: 8px; margin-bottom: 6px; }
.dump-obj-count { margin-left: auto; font-size: 12px; color: var(--dc-text-dim); font-variant-numeric: tabular-nums; }
/* 页签上带「已选/总数」，不用切进去也知道选了多少 */
.dump-tab-label { display: inline-flex; align-items: center; gap: 6px; }
.dump-tab-n { font-size: 11px; opacity: .75; font-variant-numeric: tabular-nums; }
/* 转储弹窗 tabs 深色适配 */
.dump-tabs :deep(.el-tabs__header) { background: var(--dc-bg-input); border: 1px solid var(--dc-border); border-bottom: none; }
.dump-tabs :deep(.el-tabs__nav-wrap::after) { background-color: var(--dc-border); }
.dump-tabs :deep(.el-tabs__item) {
  border: 1px solid var(--dc-border) !important;
  border-bottom: none !important;
  background: var(--dc-bg-card) !important;
  color: var(--dc-text-dim) !important;
  margin-right: 2px;
  border-radius: 4px 4px 0 0;
  transition: color .15s, background .15s;
}
.dump-tabs :deep(.el-tabs__item.is-active) {
  background: linear-gradient(135deg, var(--dc-primary), var(--dc-primary-deep)) !important;
  color: var(--dc-on-primary) !important;
  border-color: var(--dc-primary-deep) !important;
}
.dump-tabs :deep(.el-tabs__item:not(.is-active):hover) { color: var(--dc-text) !important; background: var(--dc-bg-hover) !important; }
.dump-tabs :deep(.el-tabs__content) {
  background: var(--dc-bg-input);
  border: 1px solid var(--dc-border);
  border-top: none;
  padding: 0;
}
</style>
