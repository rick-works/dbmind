/**
 * SQL 脚本的持久化读写（「脚本管理」弹窗 / 左侧树脚本节点 / 编辑器保存共用一份口径）。
 *
 * 存储：真身在 dbmind.db 的 app_settings（`data.scripts`，JSON 映射
 * `<connId>:<db>` → `[{ id, name, content, time }]`）；localStorage 的
 * `dc_scripts:<connId>:<db>` 仅作同步缓存与旧数据迁移来源 / 兼容遍历（脚本管理弹窗）。
 * 桌面壳端口每次启动可能变，只存 localStorage 换个端口脚本就全丢。
 *
 * 为什么要单独一层：脚本的读、写、改名、删除原先分散在编辑器（保存）、脚本管理弹窗（删除）、
 * 左侧树（删除）三处各写一遍，key 的拼法、同名判定、变更通知稍有出入就会「一处改了另一处看不见」。
 * 这里只做存储本身，**不碰 UI**（提示语与确认框留在调用方）。
 */
import { loadBackendSettings, writeBackendSetting } from './backendPrefs'

export const SCRIPT_PREFIX = 'dc_scripts:'
const BACKEND_KEY = 'data.scripts'
const FLUSH_DELAY = 300

/** 存储键：`<连接 id>:<库>`；有模式层级的库传 `库.模式`（与编辑器保存时一致） */
export const scriptKey = (connId, db) => `${SCRIPT_PREFIX}${connId}:${db}`

let cache = null // { 'connId:db': [ ...scripts ] }
let hydrated = false
let dirty = false

function parseList(raw) {
  try {
    const list = JSON.parse(raw)
    return Array.isArray(list) ? list.filter(Boolean) : []
  } catch { return [] }
}

function readLocalMap() {
  const map = {}
  try {
    for (let i = 0; i < localStorage.length; i++) {
      const key = localStorage.key(i)
      if (!key || !key.startsWith(SCRIPT_PREFIX)) continue
      const rest = key.slice(SCRIPT_PREFIX.length)
      if (!rest || !rest.includes(':')) continue
      const list = parseList(localStorage.getItem(key) || '[]')
      if (list.length) map[rest] = list
    }
  } catch { /* localStorage 不可用时给空 */ }
  return map
}

function mirrorToLocal(map) {
  try {
    const keys = []
    for (let i = 0; i < localStorage.length; i++) {
      const key = localStorage.key(i)
      if (key && key.startsWith(SCRIPT_PREFIX)) keys.push(key)
    }
    keys.forEach((k) => localStorage.removeItem(k))
    for (const rest of Object.keys(map || {})) {
      const list = map[rest]
      if (Array.isArray(list) && list.length) localStorage.setItem(SCRIPT_PREFIX + rest, JSON.stringify(list))
    }
  } catch { /* 本地缓存写失败不影响后端保存 */ }
}

function getMap() {
  if (!cache) cache = readLocalMap()
  return cache
}

function scheduleSave() {
  dirty = true
  if (!hydrated) return // 等水合结束决定以哪边为准
  writeBackendSetting(BACKEND_KEY, JSON.stringify(cache || {}), FLUSH_DELAY)
}

function normalizeMap(raw) {
  if (!raw || typeof raw !== 'object' || Array.isArray(raw)) return {}
  const out = {}
  for (const rest of Object.keys(raw)) {
    if (!rest || !rest.includes(':')) continue
    const list = Array.isArray(raw[rest]) ? raw[rest].filter(Boolean) : []
    if (list.length) out[rest] = list
  }
  return out
}

/** 启动水合：后端有脚本 → 覆盖缓存并镜像回 localStorage；后端没有 → 把本地旧数据迁上去 */
export async function hydrateScripts() {
  if (hydrated) return
  let all = {}
  try { all = (await loadBackendSettings()) || {} } catch { all = {} }
  const raw = typeof all[BACKEND_KEY] === 'string' ? all[BACKEND_KEY] : ''
  if (dirty) {
    // 水合前用户已经动过：以本地为准推上去
    hydrated = true
    writeBackendSetting(BACKEND_KEY, JSON.stringify(cache || {}), FLUSH_DELAY)
    return
  }
  if (raw) {
    try {
      const parsed = normalizeMap(JSON.parse(raw))
      cache = parsed
      mirrorToLocal(cache)
      hydrated = true
      return
    } catch { /* 后端数据损坏：沿用本地缓存并回写 */ }
  }
  hydrated = true
  const local = getMap()
  if (Object.keys(local).length) {
    writeBackendSetting(BACKEND_KEY, JSON.stringify(local), FLUSH_DELAY)
  }
}

/** 读某个连接某个库下的脚本清单（读不出来就是空数组，不抛） */
export const readScripts = (connId, db) => {
  const list = getMap()[`${connId}:${db}`]
  return Array.isArray(list) ? list.filter(Boolean) : []
}

export const writeScripts = (connId, db, list) => {
  const next = Array.isArray(list) ? list.filter(Boolean) : []
  const map = getMap()
  const rest = `${connId}:${db}`
  if (next.length) map[rest] = next
  else delete map[rest]
  try {
    if (next.length) localStorage.setItem(SCRIPT_PREFIX + rest, JSON.stringify(next))
    else localStorage.removeItem(SCRIPT_PREFIX + rest)
  } catch { /* 本地缓存写失败：以后端为准 */ }
  scheduleSave()
  return true
}

/// 同一连接同一库下是否已有同名脚本（`exceptId` = 改名时排除自己）
export const hasSameName = (connId, db, name, exceptId) =>
  readScripts(connId, db).some(s => s.id !== exceptId && String(s.name || '') === String(name))

/**
 * 重命名。返回值：
 * - `'ok'`   改成功（`time` 保持不动 —— 它表示脚本**内容**的更新时间，改名不该把它顶到最前）
 * - `'empty'` 新名字是空串
 * - `'dup'`  同一库下已有同名脚本
 * - `'gone'` 脚本已经不在了（另一处刚删掉）
 */
export const renameScript = (connId, db, scriptId, nextName) => {
  const name = String(nextName || '').trim()
  if (!name) return 'empty'
  if (hasSameName(connId, db, name, scriptId)) return 'dup'
  const list = readScripts(connId, db)
  if (!list.some(s => s.id === scriptId)) return 'gone'
  writeScripts(connId, db, list.map(s => (s.id === scriptId ? { ...s, name } : s)))
  return 'ok'
}

/// 删除。返回值：`true` 写盘成功；`false` 写盘失败（脚本其实还在，调用方不能报「已删除」）。
/// 脚本本来就不在时也算成功（幂等，批量删除不会因为一条没了就中断）。
export const removeScript = (connId, db, scriptId) =>
  writeScripts(connId, db, readScripts(connId, db).filter(s => s.id !== scriptId))

/// 通知树 / 编辑器刷新（MainView 与 SqlQueryView 都在监听）
export const notifyScriptsChanged = (connId, db) => {
  try {
    window.dispatchEvent(new CustomEvent('dc-scripts-changed', { detail: { connId, db } }))
  } catch { /* 非浏览器环境忽略 */ }
}

hydrateScripts()
