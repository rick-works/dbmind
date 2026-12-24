import http from './index'

const base = '/api/apitest'

/** 发送一次接口测试请求（由后端代理，避免浏览器 CORS 限制） */
export const sendApiRequest = (payload, opts = {}) =>
  http
    .post(`${base}/send`, payload, opts.signal ? { signal: opts.signal } : undefined)
    .then((r) => r.data)

/** 启动压测任务（后端线程并发执行，返回任务 id） */
export const startApiLoadTest = (payload) =>
  http.post(`${base}/load/start`, payload).then((r) => r.data)

/** 拉取压测实时统计 */
export const getApiLoadStatus = (id) =>
  http.get(`${base}/load/status/${encodeURIComponent(id)}`).then((r) => r.data)

/** 请求停止压测（停止派发新请求，等待在途请求收尾） */
export const stopApiLoadTest = (id) =>
  http.post(`${base}/load/stop/${encodeURIComponent(id)}`).then((r) => r.data)

// ------------------------------------------------------------------ 抓包代理

/** 弹出系统证书安装向导，把抓包 CA 安装到系统信任区 */
export const installApiCaptureCa = () =>
  http.post(`${base}/capture/ca/install`).then((r) => r.data)

/** 启动本地抓包代理（127.0.0.1:port） */
export const startApiCapture = (port) =>
  http.post(`${base}/capture/start`, { port }).then((r) => r.data)

/** 停止本地抓包代理 */
export const stopApiCapture = () =>
  http.post(`${base}/capture/stop`).then((r) => r.data)

/** 增量拉取抓包记录（since 为已拿到的最大 id，0 表示全量） */
export const listApiCapture = (since = 0) =>
  http.get(`${base}/capture/list`, { params: { since } }).then((r) => r.data)

/** 清空抓包记录 */
export const clearApiCapture = () =>
  http.post(`${base}/capture/clear`).then((r) => r.data)
