import http, { ssePost } from './index'

const base = '/api/ops'

export const listOpsHosts = () => http.get(`${base}/hosts`).then((r) => r.data)
export const getOpsHost = (id) => http.get(`${base}/hosts/${id}`).then((r) => r.data)
export const createOpsHost = (payload) => http.post(`${base}/hosts`, payload).then((r) => r.data)
export const updateOpsHost = (id, payload) => http.put(`${base}/hosts/${id}`, payload).then((r) => r.data)
export const deleteOpsHost = (id) => http.delete(`${base}/hosts/${id}`).then((r) => r.data)
export const moveOpsHostGroup = (id, group) =>
  http.put(`${base}/hosts/${id}/group`, { group }).then((r) => r.data)
export const renameOpsGroup = (payload) => http.post(`${base}/groups/rename`, payload).then((r) => r.data)
export const deleteOpsGroup = (payload) => http.post(`${base}/groups/delete`, payload).then((r) => r.data)
export const testOpsHost = (id) => http.post(`${base}/hosts/${id}/test`).then((r) => r.data)
export const testOpsHostDraft = (payload) => http.post(`${base}/hosts/test`, payload).then((r) => r.data)
export const startOpsRdp = (id, payload = {}) => http.post(`${base}/hosts/${id}/rdp`, payload).then((r) => r.data)
export const cleanupOpsRdp = (id) => http.post(`${base}/hosts/${id}/rdp/cleanup`).then((r) => r.data)
export const saveOpsRdpOptions = (id, rdpOptions) =>
  http.put(`${base}/hosts/${id}/rdp/options`, { rdpOptions }).then((r) => r.data)
export const getOpsRdpWebInfo = (id) => http.post(`${base}/hosts/${id}/rdp/web`).then((r) => r.data)
export const checkOpsRdpCredssp = (id) => http.get(`${base}/hosts/${id}/rdp/credssp`).then((r) => r.data)
export const getOpsOverview = (id) => http.get(`${base}/hosts/${id}/overview`).then((r) => r.data)
export const getOpsTrend = (id) => http.get(`${base}/hosts/${id}/trend`).then((r) => r.data)
export const getOpsMetrics = (id, kind) =>
  http.get(`${base}/hosts/${id}/metrics`, { params: { kind } }).then((r) => r.data)
export const execOpsHost = (id, payload) => http.post(`${base}/hosts/${id}/exec`, payload).then((r) => r.data)
export const completeOpsHost = (id, payload) => http.post(`${base}/hosts/${id}/complete`, payload).then((r) => r.data)
export const listOpsProcesses = (id, params) => http.get(`${base}/hosts/${id}/processes`, { params }).then((r) => r.data)
export const killOpsProcess = (id, payload) => http.post(`${base}/hosts/${id}/processes/kill`, payload).then((r) => r.data)
export const listOpsServices = (id) => http.get(`${base}/hosts/${id}/services`).then((r) => r.data)
export const opsServiceAction = (id, payload) => http.post(`${base}/hosts/${id}/services/action`, payload).then((r) => r.data)
export const listOpsPorts = (id) => http.get(`${base}/hosts/${id}/ports`).then((r) => r.data)
export const getOpsLogs = (id, params) => http.get(`${base}/hosts/${id}/logs`, { params }).then((r) => r.data)
export const planOpsRun = (id, payload) => http.post(`${base}/hosts/${id}/plans`, payload).then((r) => r.data)
// Agent 规划 + 自动执行（SSE）：分析文字逐字推送，创建/更新 run、完成时推 done
export const planOpsRunStream = (id, payload, onEvent, opts = {}) =>
  ssePost(`${base}/hosts/${id}/plans/stream`, payload, onEvent, opts)
// 只读问答（SSE）：后端逐帧推分析文本、只读探测与最终回答
// opts.history / opts.summary 用于多轮上下文（压缩后的历史 + 摘要）
export const askOpsHost = (id, question, onEvent, opts = {}) =>
  ssePost(
    `${base}/hosts/${id}/ask`,
    {
      question,
      modelId: opts.modelId || '',
      history: Array.isArray(opts.history) ? opts.history : [],
      summary: opts.summary || ''
    },
    onEvent,
    opts
  )
export const listOpsRuns = (params) => http.get(`${base}/runs`, { params }).then((r) => r.data)
export const getOpsRun = (id) => http.get(`${base}/runs/${id}`).then((r) => r.data)
export const deleteOpsRun = (id) => http.delete(`${base}/runs/${id}`).then((r) => r.data)
export const clearOpsRuns = (hostId) => http.delete(`${base}/runs`, { params: { hostId } }).then((r) => r.data)
export const approveOpsStep = (runId, stepId) =>
  http.post(`${base}/runs/${runId}/steps/${stepId}/approve`).then((r) => r.data)
export const rejectOpsStep = (runId, stepId) =>
  http.post(`${base}/runs/${runId}/steps/${stepId}/reject`).then((r) => r.data)
export const listOpsAudit = (params) => http.get(`${base}/audit`, { params }).then((r) => r.data)
export const getOpsSettings = () => http.get(`${base}/settings`).then((r) => r.data)
export const saveOpsSettings = (payload) => http.put(`${base}/settings`, payload).then((r) => r.data)

// ---------- 远程文件管理（SFTP）
export const listOpsFiles = (id, path = '') =>
  http.get(`${base}/hosts/${id}/files`, { params: { path } }).then((r) => r.data)
export const readOpsFile = (id, path) =>
  http.get(`${base}/hosts/${id}/files/content`, { params: { path } }).then((r) => r.data)
export const writeOpsFile = (id, path, content) =>
  http
    .put(`${base}/hosts/${id}/files/content`, content, {
      params: { path },
      headers: { 'Content-Type': 'application/octet-stream' }
    })
    .then((r) => r.data)
export const uploadOpsFile = (id, path, file, opts = {}) =>
  http
    .put(`${base}/hosts/${id}/files/content`, file, {
      params: { path },
      headers: { 'Content-Type': 'application/octet-stream' },
      onUploadProgress: (e) => {
        if (typeof opts.onProgress !== 'function') return
        const total = Number(e.total) || Number(file?.size) || 0
        if (total > 0) opts.onProgress(Math.min(100, Math.max(0, Math.round((e.loaded / total) * 100))))
      }
    })
    .then((r) => r.data)
export const downloadOpsFile = async (id, path, opts = {}) => {
  try {
    return await http.get(`${base}/hosts/${id}/files/download`, {
      params: { path },
      responseType: 'blob',
      onDownloadProgress: (e) => {
        if (typeof opts.onProgress !== 'function') return
        const total = Number(e.total) || Number(opts.totalSize) || 0
        if (total > 0) opts.onProgress(Math.min(100, Math.max(0, Math.round((e.loaded / total) * 100))))
      }
    })
  } catch (e) {
    const data = e?.response?.data
    if (data instanceof Blob) {
      try {
        const text = await data.text()
        try {
          const parsed = JSON.parse(text)
          if (parsed?.message) e.message = parsed.message
        } catch {
          if (text) e.message = text
        }
      } catch { /* 保留原错误 */ }
    }
    throw e
  }
}
export const makeOpsDir = (id, path) => http.post(`${base}/hosts/${id}/files/mkdir`, { path }).then((r) => r.data)
export const renameOpsFile = (id, from, to) =>
  http.post(`${base}/hosts/${id}/files/rename`, { from, to }).then((r) => r.data)
export const deleteOpsFile = (id, path) =>
  http.delete(`${base}/hosts/${id}/files`, { params: { path } }).then((r) => r.data)
