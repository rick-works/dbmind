import { ref, reactive } from 'vue'

import { t } from './i18n'
import { ElMessage } from 'element-plus'
import { runSqlFileStart, runSqlFileUpload, runSqlFileStatus, runSqlFileCancel } from '../api'
import { errMsg } from './errMsg'
import { createPollGuard } from './pollGuard'
import { addBgTask, setBgTaskStatus } from '../modules/sync/backgroundTasks'
// 与导出任务共用一套「快照 → 增量日志」逻辑：后端日志按 200 条裁剪并带 logsSeq，
// 每轮重建整份日志既费 DOM 又会让所有时间戳一起跳（见 useExportTask 的注释）
import { applyTaskSnapshot } from './useExportTask'

/**
 * 执行 SQL 文件任务：提交后轮询进度/日志，完成后不下载（仅展示执行结果汇总）。
 * 与 useExportTask 类似但去掉了文件下载逻辑。
 */
export function useSqlFileTask() {
  const visible = ref(false)
  const taskId = ref('')
  const connId = ref('')
  /* 还没有任务时是 idle，**不是** running：运行 SQL 文件弹窗的「关闭 / 执行」按
     `status === 'running'` 禁用，初始写成 running 会让弹窗一打开两个按钮就是灰的
     （任务根本没发起，却像正在跑）。真正的 running 由 start() → reset() 设置。 */
  const status = ref('idle')
  const done = ref(0)
  const total = ref(-1)
  const phase = ref(t('usf.preparing'))
  const message = ref('')
  const logs = ref([])
  const canceling = ref(false)
  const view = { status, done, total, phase, message, logs, seenLogs: 0 }

  let timer = null
  /** 轮询失败计数：连续 3 次没响应才收摊（见 utils/pollGuard） */
  const pollFails = createPollGuard(3)

  const reset = () => {
    status.value = 'running'
    done.value = 0
    total.value = -1
    phase.value = t('usf.preparing')
    message.value = t('usf.submitting')
    logs.value = []
    view.seenLogs = 0
    canceling.value = false
    pollFails.reset()
    if (timer) { clearInterval(timer); timer = null }
  }

  const startPolling = () => {
    if (timer) clearInterval(timer)
    timer = setInterval(async () => {
      if (!taskId.value) return
      try {
        const r = await runSqlFileStatus(connId.value, taskId.value)
        pollFails.ok()
        const finished = applyTaskSnapshot(view, r)
        if (finished) {
          clearInterval(timer)
          timer = null
          // 终态写回任务中心记录：关掉弹窗后那条记录立刻显示成功/失败与日志
          setBgTaskStatus(taskId.value, status.value, {
            status: status.value,
            message: message.value,
            logs: logs.value.map(l => l.text),
            elapsedMs: r.elapsedMs
          })
          if (status.value === 'success') {
            ElMessage.success(message.value || t('usf.done'))
          } else if (status.value === 'canceled') {
            ElMessage.warning(t('usf.canceled'))
          } else {
            ElMessage.error(t('usf.failed', { detail: (message.value || t('common.unknownError')) }))
          }
        }
      } catch (e) {
        // 偶发抖动不打扰；连续 3 次没响应才判定为真断了 —— 否则后端重启后这里会
        // 每 500ms 无限重试，界面永远停在「执行中」
        if (!pollFails.fail()) {
          console.warn('[usf] 任务进度查询失败，重试中：', e?.message || e)
          return
        }
        clearInterval(timer)
        timer = null
        // 连不上状态接口 ≠ 任务失败：后端脚本可能还在跑（几百 MB 的 dump 一跑
        // 就是七八分钟），标成 error 会让任务中心记录与界面自相矛盾。
        status.value = 'pollError'
        message.value = `${t('common.pollFailed', { n: pollFails.limit })}。${t('common.pollFailedStillRunning')}`
        ElMessage.warning(t('common.pollFailedStillRunning'))
      }
    }, 500)
  }

  /**
   * 提交「执行 SQL 文件」任务。opts.title：任务中心里显示的名字（一般带连接/库/文件名）。
   * 提交成功即登记到任务中心 —— 几百 MB 的脚本要跑很久，关掉弹窗不该等于放弃它。
   *
   * payload 两种形态：
   * - `{ file: File, database }`：文件原件直传（大 dump 必须走这条，见 api 里的 runSqlFileUpload）；
   * - `{ sql: '…', database }`：小脚本走 JSON（老调用方）。
   */
  const start = async (id, payload, opts = {}) => {
    connId.value = id
    reset()
    visible.value = true
    try {
      let res
      if (payload && payload.file) {
        // 上传期间给个真实进度：几百 MB 在 U 盘/网络盘上读起来并不快，
        // 一直停在「正在提交任务…」会让人以为卡死
        const onUploadProgress = (e) => {
          if (!e || !e.total) return
          phase.value = `${t('usf.uploading')} ${Math.round((e.loaded / e.total) * 100)}%`
        }
        phase.value = t('usf.uploading')
        res = await runSqlFileUpload(id, payload.file, {
          database: payload.database,
          stopOnError: payload.stopOnError,
          onUploadProgress
        })
      } else {
        res = await runSqlFileStart(id, payload)
      }
      if (!res.success || !res.taskId) {
        throw new Error(res.message || t('usf.submitFailed'))
      }
      taskId.value = res.taskId
      addBgTask({
        id: res.taskId,
        kind: 'runFile',
        title: opts.title || t('sync.kindRunFile'),
        connId: id,
        database: payload?.database || ''
      })
      startPolling()
    } catch (e) {
      status.value = 'error'
      message.value = errMsg(e)
      ElMessage.error(t('usf.submitFailedDetail', { detail: errMsg(e) }))
    }
  }

  const cancel = async () => {
    if (!taskId.value) return
    canceling.value = true
    try {
      await runSqlFileCancel(connId.value, taskId.value)
    } catch (e) {
      ElMessage.error(t('usf.cancelFailed', { detail: errMsg(e) }))
    } finally {
      setTimeout(() => { canceling.value = false }, 2000)
    }
  }

  /** 进度查询断线后重新接回同一个任务（不重提 SQL，绝不重复执行） */
  const retry = () => {
    if (!taskId.value || status.value !== 'pollError') return
    status.value = 'running'
    phase.value = t('usf.submitting')
    pollFails.reset()
    startPolling()
  }

  const close = () => {
    visible.value = false
    // 关窗不等于放弃：几百 MB 的脚本要跑很久，任务中心那条记录必须等到终态
    // 才写回成功/失败与日志。以前这里直接 clearInterval，关窗后任务还在后端跑，
    // 但界面记录永远停在「执行中」（useExportTask 的 close 也是这个口径）。
    if (status.value === 'running') return
    if (timer) { clearInterval(timer); timer = null }
  }

  return reactive({
    visible,
    status,
    done,
    total,
    phase,
    message,
    logs,
    canceling,
    start,
    cancel,
    retry,
    close
  })
}
