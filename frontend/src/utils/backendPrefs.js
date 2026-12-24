/**
 * 通用偏好持久化（dbmind.db 的 app_settings 表）。
 *
 * 桌面壳窗口地址是 `http://127.0.0.1:<端口>`，端口每次启动都可能变；localStorage 按
 * origin 隔离，换端口后这些偏好就「凭空消失」。所以需要跨会话保存的数据都以
 * app_settings 为准，localStorage 只当同步可读的缓存（或一次性迁移来源）。
 */
import { getSettings, putAppSetting } from '../api'

let allPromise = null

/** 拉一次全量设置（并发共享；失败会清掉缓存，下次重试） */
export function loadBackendSettings(force = false) {
  if (!allPromise || force) {
    allPromise = getSettings()
      .then((s) => (s && typeof s === 'object' ? s : {}))
      .catch(() => {
        allPromise = null
        return {}
      })
  }
  return allPromise
}

/** 读单个设置项（字符串；库里没有或读取失败返回 null） */
export async function readBackendSetting(key) {
  const all = await loadBackendSettings()
  const v = all && all[key]
  return typeof v === 'string' ? v : null
}

// 按 key 串行写，避免连续保存时后发先至把旧值盖回去
const chains = new Map()
const timers = new Map()

function enqueue(key, raw) {
  const prev = chains.get(key) || Promise.resolve()
  const p = prev
    .catch(() => {})
    .then(() => putAppSetting(key, String(raw)))
  chains.set(key, p.catch(() => {}))
  return p
}

/** 防抖写后端（合并连续操作）；返回写完成的 Promise<boolean> */
export function writeBackendSetting(key, value, delay = 400) {
  clearTimeout(timers.get(key))
  return new Promise((resolve) => {
    timers.set(key, setTimeout(() => {
      timers.delete(key)
      enqueue(key, value)
        .then(() => resolve(true))
        .catch((e) => {
          console.warn('[prefs] 写后端失败：', key, e?.message || e)
          resolve(false)
        })
    }, delay))
  })
}

/** 立即写后端（不等防抖），写失败只警告不抛 */
export function writeBackendSettingNow(key, value) {
  clearTimeout(timers.get(key))
  timers.delete(key)
  return enqueue(key, value)
    .then(() => true)
    .catch((e) => {
      console.warn('[prefs] 写后端失败：', key, e?.message || e)
      return false
    })
}

/** 把某个 localStorage 键的值同步到后端（仅当后端缺失时，用于首次升级迁移） */
export async function migrateLocalToBackend(key, lsKey) {
  let cur = null
  try { cur = localStorage.getItem(lsKey) } catch { /* ignore */ }
  if (!cur) return false
  try {
    const all = await loadBackendSettings()
    if (Object.prototype.hasOwnProperty.call(all || {}, key)) return false
    const ok = await writeBackendSettingNow(key, cur)
    if (ok) all[key] = String(cur)
    return ok
  } catch { return false }
}
