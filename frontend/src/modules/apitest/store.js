import { nextTick, reactive } from 'vue'
import { t } from '../../utils/i18n'
import { loadBackendSettings, writeBackendSetting, writeBackendSettingNow } from '../../utils/backendPrefs'

// 接口测试工作区（集合树 / 打开页签 / 环境 / 历史）以 dbmind.db 的 app_settings 为准，
// localStorage 仅作同步缓存与旧数据迁移来源 —— 桌面壳端口每次启动可能变，
// localStorage 按 origin 隔离，只存本地换个端口就全丢。
// 每个请求的字段（方法 / URL / Params / Headers / Body / Auth / 断言 / 提取）随节点对象一起持久化。
const STORAGE_KEY = 'dbmind-api-test-v1'
const HISTORY_KEY = 'dbmind-api-test-history-v1'
const BACKEND_WS_KEY = 'apitest.workspace'
const BACKEND_HIST_KEY = 'apitest.history'
const HISTORY_MAX = 80

export const HTTP_METHODS = ['GET', 'POST', 'PUT', 'DELETE', 'PATCH', 'HEAD', 'OPTIONS']

export const BODY_TYPES = ['none', 'json', 'xml', 'raw', 'form', 'formdata']
export const RAW_CONTENT_TYPES = [
  'text/plain', 'application/json', 'application/xml', 'text/html',
  'application/javascript', 'text/csv', 'application/x-ndjson'
]
export const AUTH_TYPES = ['none', 'bearer', 'basic', 'apikey']
export const ASSERTION_TYPES = ['status', 'jsonPath', 'header', 'body', 'time']
export const EXTRACTION_TYPES = ['jsonPath', 'header', 'status']

const newId = (prefix) => `${prefix}-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 7)}`

export function kvRow(key = '', value = '', enabled = true) {
  return { uid: newId('kv'), key, value, enabled }
}

export function formRow(key = '', value = '', enabled = true) {
  return { ...kvRow(key, value, enabled), kind: 'text', fileName: '', fileSize: 0 }
}

// 上传的文件二进制只放内存（不写入 localStorage），按行 uid 关联
const formFiles = new Map()
const MAX_FORM_FILE_MB = 20
const MAX_FORM_FILE_BYTES = MAX_FORM_FILE_MB * 1024 * 1024

export async function pickFormFile(row, file) {
  if (!row || !file) return
  if (file.size > MAX_FORM_FILE_BYTES) {
    throw new Error(t('apitest.formFileTooLarge', { mb: MAX_FORM_FILE_MB }))
  }
  const bytes = new Uint8Array(await file.arrayBuffer())
  formFiles.set(row.uid, {
    bytes,
    name: file.name || 'file',
    type: file.type || 'application/octet-stream'
  })
  row.kind = 'file'
  row.fileName = file.name || 'file'
  row.fileSize = bytes.length
}

export function clearFormFile(row) {
  if (!row) return
  formFiles.delete(row.uid)
  row.fileName = ''
  row.fileSize = 0
}

export function dropFormFile(row) {
  if (row) formFiles.delete(row.uid)
}

export function createAuth() {
  return { type: 'none', token: '', username: '', password: '', key: '', value: '', in: 'header' }
}

export function createAssertion(type = 'status') {
  return { uid: newId('as'), enabled: true, type, expr: '', expected: type === 'status' ? '200' : '' }
}

export function createExtraction(type = 'jsonPath') {
  return { uid: newId('ex'), enabled: true, type, expr: '', varName: '' }
}

export function createRequest(name, method = 'GET', url = '', extra = {}) {
  return {
    id: newId('req'),
    kind: 'request',
    name,
    method,
    url,
    params: [],
    headers: [],
    bodyType: 'none',
    body: '',
    rawType: 'text/plain',
    form: [],
    auth: createAuth(),
    assertions: [],
    extractions: [],
    timeoutMs: 30000,
    followRedirects: true,
    description: '',
    ...extra
  }
}

export function createFolder(name, children = []) {
  return { id: newId('dir'), kind: 'folder', name, children }
}

export function createEnvironment(name) {
  return { id: newId('env'), name, variables: [] }
}

/** 兼容旧版本地缓存里缺少的字段 */
export function normalizeRequest(req) {
  if (!req || req.kind !== 'request') return req
  if (!Array.isArray(req.params)) req.params = []
  if (!Array.isArray(req.headers)) req.headers = []
  if (!Array.isArray(req.form)) req.form = []
  req.form.forEach((r) => {
    if (!r || typeof r !== 'object') return
    if (!r.uid) r.uid = newId('kv')
    if (r.kind !== 'file') r.kind = 'text'
    if (typeof r.fileName !== 'string') r.fileName = ''
    if (!Number.isFinite(r.fileSize)) r.fileSize = 0
    // 刷新后内存里没有文件内容，清掉旧的文件名，避免看似已选文件实际发不出去
    if (r.kind === 'file' && !formFiles.has(r.uid)) {
      r.fileName = ''
      r.fileSize = 0
    }
  })
  if (!BODY_TYPES.includes(req.bodyType)) req.bodyType = req.bodyType === 'raw' ? 'raw' : 'none'
  if (!req.rawType) req.rawType = 'text/plain'
  if (!req.auth || typeof req.auth !== 'object') req.auth = createAuth()
  else req.auth = { ...createAuth(), ...req.auth }
  if (!AUTH_TYPES.includes(req.auth.type)) req.auth.type = 'none'
  if (!Array.isArray(req.assertions)) req.assertions = []
  if (!Array.isArray(req.extractions)) req.extractions = []
  req.assertions.forEach((a) => {
    if (!a.uid) a.uid = newId('as')
    if (typeof a.enabled !== 'boolean') a.enabled = true
    if (!ASSERTION_TYPES.includes(a.type)) a.type = 'status'
  })
  req.extractions.forEach((e) => {
    if (!e.uid) e.uid = newId('ex')
    if (typeof e.enabled !== 'boolean') e.enabled = true
    if (!EXTRACTION_TYPES.includes(e.type)) e.type = 'jsonPath'
  })
  const tm = Number(req.timeoutMs)
  req.timeoutMs = Number.isFinite(tm) && tm > 0 ? Math.min(300000, Math.max(100, Math.round(tm))) : 30000
  if (typeof req.followRedirects !== 'boolean') req.followRedirects = true
  if (typeof req.description !== 'string') req.description = ''
  return req
}

export const apiState = reactive({
  tree: [],
  expanded: [],
  tabs: [],
  activeId: '',
  loaded: false,
  environments: [],
  activeEnvId: '',
  mode: 'tree',
  history: []
})

function defaultTree() {
  let origin = 'http://127.0.0.1:20362'
  try {
    origin = window.location.origin
  } catch { /* 非浏览器环境用默认地址 */ }
  return [
    createFolder(t('apitest.sampleFolder'), [
      createRequest(t('apitest.sampleGet'), 'GET', `${origin}/api/drivers/types`, {
        assertions: [{ uid: newId('as'), enabled: true, type: 'status', expr: '', expected: '200' }]
      }),
      createRequest(t('apitest.samplePost'), 'POST', `${origin}/api/apitest/send`, {
        bodyType: 'json',
        body: '{\n  "method": "GET",\n  "url": "' + origin + '/api/drivers/types"\n}',
        headers: [kvRow('Content-Type', 'application/json', true)]
      })
    ])
  ]
}

function defaultEnvironment() {
  return createEnvironment(t('apitest.envDefaultName'))
}

function workspacePayload() {
  return {
    tree: apiState.tree,
    expanded: apiState.expanded,
    tabs: apiState.tabs,
    activeId: apiState.activeId,
    environments: apiState.environments,
    activeEnvId: apiState.activeEnvId,
    mode: apiState.mode
  }
}

function applyWorkspaceData(data) {
  if (!data || !Array.isArray(data.tree)) return false
  apiState.tree = data.tree
  apiState.expanded = Array.isArray(data.expanded) ? data.expanded : []
  apiState.tabs = Array.isArray(data.tabs) ? data.tabs : []
  apiState.activeId = typeof data.activeId === 'string' ? data.activeId : ''
  if (Array.isArray(data.environments) && data.environments.length) {
    apiState.environments = data.environments.map((env) => ({
      id: env.id || newId('env'),
      name: env.name || t('apitest.envDefaultName'),
      variables: Array.isArray(env.variables) ? env.variables : []
    }))
    apiState.activeEnvId = apiState.environments.some((e) => e.id === data.activeEnvId)
      ? data.activeEnvId
      : apiState.environments[0].id
  }
  if (typeof data.mode === 'string' && ['tree', 'capture', 'history'].includes(data.mode)) {
    apiState.mode = data.mode
  }
  walkTree(apiState.tree, (node) => { normalizeRequest(node) })
  return true
}

function applyHistoryData(list) {
  if (!Array.isArray(list)) return
  apiState.history = list.filter((h) => h && h.url).slice(0, HISTORY_MAX)
}

export function loadWorkspace() {
  if (apiState.loaded) return
  apiState.loaded = true
  let loadedTree = false
  try {
    const raw = localStorage.getItem(STORAGE_KEY)
    if (raw) {
      const data = JSON.parse(raw)
      if (data && Array.isArray(data.tree)) {
        loadedTree = applyWorkspaceData(data)
      }
    }
  } catch { /* 损坏的本地缓存直接丢弃，回落到示例树 */ }
  if (!loadedTree) {
    apiState.tree = defaultTree()
    apiState.expanded = apiState.tree.map((n) => n.id)
  }
  if (!apiState.environments.length) {
    apiState.environments = [defaultEnvironment()]
    apiState.activeEnvId = apiState.environments[0].id
  }
  try {
    const rawHistory = localStorage.getItem(HISTORY_KEY)
    if (rawHistory) applyHistoryData(JSON.parse(rawHistory))
  } catch { /* 历史记录损坏就清空 */ }
  hydrateWorkspace()
}

// 水合状态：应用后端数据期间不让 watcher 把同一份又写回去
let hydrating = false
let applying = false
let localChanged = false

export function isApplyingWorkspace() {
  return applying
}

/** 启动时调用：以后端 app_settings 为准；后端没有则把本地（旧数据/示例）迁移上去 */
export async function hydrateWorkspace() {
  if (!apiState.loaded) loadWorkspace()
  if (hydrating) return
  hydrating = true
  let all = {}
  try {
    all = (await loadBackendSettings()) || {}
  } catch { all = {} }
  const wsRaw = typeof all[BACKEND_WS_KEY] === 'string' ? all[BACKEND_WS_KEY] : ''
  const histRaw = typeof all[BACKEND_HIST_KEY] === 'string' ? all[BACKEND_HIST_KEY] : ''
  if (localChanged) {
    // 水合回来之前用户已经改过：以本地为准推上去
    hydrating = false
    persistWorkspace()
    return
  }
  let appliedWs = false
  applying = true
  try {
    if (wsRaw) {
      try {
        const data = JSON.parse(wsRaw)
        appliedWs = applyWorkspaceData(data)
      } catch { appliedWs = false }
    }
    if (histRaw) {
      try { applyHistoryData(JSON.parse(histRaw)) } catch { /* 后端历史损坏则保持本地 */ }
    }
    await nextTick()
  } finally {
    applying = false
    hydrating = false
  }
  try { localStorage.setItem(STORAGE_KEY, JSON.stringify(workspacePayload())) } catch { /* ignore */ }
  try { localStorage.setItem(HISTORY_KEY, JSON.stringify(apiState.history)) } catch { /* ignore */ }
  if (!appliedWs && !wsRaw) {
    writeBackendSettingNow(BACKEND_WS_KEY, JSON.stringify(workspacePayload()))
  }
  if (!histRaw) {
    writeBackendSettingNow(BACKEND_HIST_KEY, JSON.stringify(apiState.history))
  }
}

export function persistWorkspace() {
  if (!apiState.loaded) return
  if (applying) return
  localChanged = true
  const wsRaw = JSON.stringify(workspacePayload())
  const histRaw = JSON.stringify(apiState.history)
  try {
    localStorage.setItem(STORAGE_KEY, wsRaw)
    localStorage.setItem(HISTORY_KEY, histRaw)
  } catch { /* 存储满 / 被禁时忽略本地缓存失败，后端仍会保存 */ }
  writeBackendSetting(BACKEND_WS_KEY, wsRaw, 250)
  writeBackendSetting(BACKEND_HIST_KEY, histRaw, 250)
}

/** 深度遍历集合树：回调拿 (node, parent, index) */
export function walkTree(nodes, fn, parent = null) {
  if (!Array.isArray(nodes)) return
  for (let i = 0; i < nodes.length; i++) {
    const node = nodes[i]
    if (!node) continue
    fn(node, parent, i)
    if (node.kind === 'folder' && Array.isArray(node.children)) walkTree(node.children, fn, node)
  }
}

export function findNode(id) {
  if (!id) return null
  let found = null
  walkTree(apiState.tree, (node) => {
    if (!found && node.id === id) found = node
  })
  return found
}

export function findRequest(id) {
  const node = findNode(id)
  return node && node.kind === 'request' ? node : null
}

export function findParent(id) {
  let parent = null
  walkTree(apiState.tree, (node, p) => {
    if (node.id === id) parent = p
  })
  return parent
}

export function countTree() {
  let folders = 0
  let requests = 0
  walkTree(apiState.tree, (node) => {
    if (node.kind === 'folder') folders += 1
    else requests += 1
  })
  return { folders, requests }
}

function uniqueName(parent, base) {
  const siblings = parent ? (parent.children || []) : apiState.tree
  const names = new Set(siblings.map((n) => String(n.name || '')))
  if (!names.has(base)) return base
  let i = 2
  while (names.has(`${base} ${i}`)) i += 1
  return `${base} ${i}`
}

export function addRequest(folderId = '') {
  const folder = folderId ? findNode(folderId) : null
  const parent = folder && folder.kind === 'folder' ? folder : null
  const req = createRequest(uniqueName(parent, t('apitest.untitledRequest')))
  if (parent) parent.children.push(req)
  else apiState.tree.push(req)
  if (parent && !apiState.expanded.includes(parent.id)) apiState.expanded.push(parent.id)
  return req
}

/** 把解析好的请求（如 cURL 导入）作为新节点追加到根级 */
export function addParsedRequest(parsed) {
  if (!parsed) return null
  const copy = JSON.parse(JSON.stringify(parsed))
  copy.id = newId('req')
  copy.kind = 'request'
  copy.name = uniqueName(null, String(copy.name || t('apitest.untitledRequest')).slice(0, 80))
  normalizeRequest(copy)
  apiState.tree.push(copy)
  return copy
}

export function addFolder(parentId = '') {
  const parentNode = parentId ? findNode(parentId) : null
  const parent = parentNode && parentNode.kind === 'folder' ? parentNode : null
  const folder = createFolder(uniqueName(parent, t('apitest.untitledFolder')))
  if (parent) parent.children.push(folder)
  else apiState.tree.push(folder)
  if (!apiState.expanded.includes(folder.id)) apiState.expanded.push(folder.id)
  return folder
}

export function duplicateRequest(id) {
  const src = findRequest(id)
  if (!src) return null
  const parent = findParent(id)
  const copy = JSON.parse(JSON.stringify(src))
  copy.id = newId('req')
  copy.name = uniqueName(parent, `${src.name}${t('apitest.copySuffix')}`)
  copy.params = (copy.params || []).map((r) => ({ ...r, uid: newId('kv') }))
  copy.headers = (copy.headers || []).map((r) => ({ ...r, uid: newId('kv') }))
  copy.form = (copy.form || []).map((r) => {
    const row = { ...r, uid: newId('kv') }
    if (row.kind === 'file') {
      row.fileName = ''
      row.fileSize = 0
    }
    return row
  })
  copy.assertions = (copy.assertions || []).map((r) => ({ ...r, uid: newId('as') }))
  copy.extractions = (copy.extractions || []).map((r) => ({ ...r, uid: newId('ex') }))
  const siblings = parent ? parent.children : apiState.tree
  const idx = siblings.findIndex((n) => n.id === id)
  siblings.splice(idx >= 0 ? idx + 1 : siblings.length, 0, copy)
  return copy
}

function collectIds(node, out = []) {
  out.push(node.id)
  if (node.kind === 'folder') {
    for (const child of node.children || []) collectIds(child, out)
  }
  return out
}

export function removeNode(id) {
  const parent = findParent(id)
  const siblings = parent ? parent.children : apiState.tree
  const idx = siblings.findIndex((n) => n.id === id)
  if (idx === -1) return
  const [removed] = siblings.splice(idx, 1)
  const removedIds = new Set(collectIds(removed))
  apiState.expanded = apiState.expanded.filter((k) => !removedIds.has(k))
  const wasActive = removedIds.has(apiState.activeId)
  apiState.tabs = apiState.tabs.filter((k) => !removedIds.has(k))
  if (wasActive) apiState.activeId = apiState.tabs[apiState.tabs.length - 1] || ''
}

/** 拒绝把节点拖动到自身或自身子孙下面 */
function isDescendant(ancestor, targetId) {
  if (!ancestor || ancestor.kind !== 'folder') return false
  for (const child of ancestor.children || []) {
    if (child.id === targetId) return true
    if (child.kind === 'folder' && isDescendant(child, targetId)) return true
  }
  return false
}

export function moveNode(dragId, targetFolderId) {
  if (!dragId || !targetFolderId || dragId === targetFolderId) return false
  const drag = findNode(dragId)
  const target = findNode(targetFolderId)
  if (!drag || !target || target.kind !== 'folder') return false
  if (!apiState.expanded.includes(target.id)) apiState.expanded.push(target.id)
  if (isDescendant(drag, targetFolderId)) return false
  const parent = findParent(dragId)
  const siblings = parent ? parent.children : apiState.tree
  const idx = siblings.findIndex((n) => n.id === dragId)
  if (idx === -1) return false
  const parentId = parent ? parent.id : ''
  if (parentId === target.id) return false
  const [moved] = siblings.splice(idx, 1)
  target.children.push(moved)
  return true
}

export function allFolderIds(nodes, out = []) {
  for (const node of nodes || []) {
    if (node.kind === 'folder') {
      out.push(node.id)
      allFolderIds(node.children, out)
    }
  }
  return out
}

/** 收集某个文件夹（或其子孙）下的全部请求，按树顺序 */
export function collectRequests(node, out = []) {
  if (!node) return out
  if (node.kind === 'request') { out.push(node); return out }
  for (const child of node.children || []) collectRequests(child, out)
  return out
}

/** 收集整棵树的全部请求 */
export function allRequests() {
  const out = []
  walkTree(apiState.tree, (node) => { if (node.kind === 'request') out.push(node) })
  return out
}

// ------------------------------------------------------------------ 环境与变量

export function activeEnvironment() {
  let env = apiState.environments.find((e) => e.id === apiState.activeEnvId)
  if (!env) env = apiState.environments[0] || null
  if (!env) {
    env = defaultEnvironment()
    apiState.environments.push(env)
    apiState.activeEnvId = env.id
  }
  return env
}

export function addEnvironment(name) {
  const env = createEnvironment(name || t('apitest.envNewName', { n: apiState.environments.length + 1 }))
  apiState.environments.push(env)
  apiState.activeEnvId = env.id
  return env
}

export function removeEnvironment(id) {
  if (apiState.environments.length <= 1) return false
  const idx = apiState.environments.findIndex((e) => e.id === id)
  if (idx === -1) return false
  apiState.environments.splice(idx, 1)
  if (apiState.activeEnvId === id) {
    apiState.activeEnvId = apiState.environments[Math.max(0, idx - 1)]?.id || apiState.environments[0].id
  }
  return true
}

export function setEnvVar(key, value) {
  const k = String(key || '').trim()
  if (!k) return false
  const env = activeEnvironment()
  if (!Array.isArray(env.variables)) env.variables = []
  const row = env.variables.find((v) => String(v.key || '').trim() === k)
  if (row) {
    row.value = value
    row.enabled = true
  } else {
    env.variables.push(kvRow(k, value, true))
  }
  return true
}

/** 当前环境里启用的变量（纯对象；值支持再引用其他变量） */
export function currentEnvVars() {
  const env = activeEnvironment()
  const base = {}
  for (const row of env?.variables || []) {
    if (!row || row.enabled === false) continue
    const k = String(row.key || '').trim()
    if (!k) continue
    base[k] = String(row.value ?? '')
  }
  const out = {}
  for (const k of Object.keys(base)) {
    out[k] = base[k].replace(/\{\{\s*([^{}]+?)\s*\}\}/g, (whole, raw) => {
      const name = String(raw).trim()
      if (name.startsWith('$')) {
        const dv = dynamicValue(name)
        return dv === undefined ? whole : dv
      }
      if (Object.prototype.hasOwnProperty.call(base, name) && name !== k) return base[name]
      const dv = dynamicValue(name)
      return dv === undefined ? whole : dv
    })
  }
  return out
}

function dynamicValue(name) {
  const key = String(name ?? '').replace(/^\$/, '')
  switch (key) {
    case 'timestamp': return String(Math.floor(Date.now() / 1000))
    case 'isoTimestamp': return new Date().toISOString()
    case 'randomInt': return String(Math.floor(Math.random() * 1000))
    case 'randomInt100': return String(Math.floor(Math.random() * 100))
    case 'randomString': return Math.random().toString(36).slice(2, 10)
    case 'uuid':
      return 'xxxxxxxx-xxxx-4xxx-yxxx-xxxxxxxxxxxx'.replace(/[xy]/g, (c) => {
        const r = Math.random() * 16 | 0
        const v = c === 'x' ? r : (r & 0x3 | 0x8)
        return v.toString(16)
      })
    default: return undefined
  }
}

// 动态变量可直接写名字（兼容旧的 $timestamp 写法）；后面紧跟 : 或 = 的当成字段名/参数名，不替换
const DYNAMIC_PATTERN = /\{\{\s*([^{}]+?)\s*\}\}|(^|[^A-Za-z0-9_$])(\$?)(isoTimestamp|randomInt100|randomInt|timestamp|randomString|uuid)\b(?!\s*["']?\s*[:=])/g

/** 把字符串里的 {{变量}} 占位符与 timestamp 这类动态变量替换掉；未知变量保持原样 */
export function resolveTemplate(text, vars = {}) {
  return String(text ?? '').replace(DYNAMIC_PATTERN, (whole, tplRaw, lead, _dollar, name) => {
    if (tplRaw !== undefined) {
      const key = String(tplRaw).trim()
      if (key.startsWith('$')) {
        const dv = dynamicValue(key)
        return dv === undefined ? whole : dv
      }
      if (Object.prototype.hasOwnProperty.call(vars, key)) return String(vars[key] ?? '')
      const dv = dynamicValue(key)
      return dv === undefined ? whole : dv
    }
    const dv = dynamicValue(name)
    return dv === undefined ? whole : lead + dv
  })
}

const toBase64 = (text) => {
  try { return btoa(unescape(encodeURIComponent(text))) } catch { try { return btoa(text) } catch { return '' } }
}

// ------------------------------------------------------------------ 请求构建

export function buildUrl(rawUrl, params = []) {
  const base = String(rawUrl || '').trim()
  const pairs = (params || [])
    .filter((p) => p && p.enabled !== false && String(p.key ?? '').trim() !== '')
    .map((p) => `${encodeURIComponent(String(p.key).trim())}=${encodeURIComponent(String(p.value ?? ''))}`)
  if (!pairs.length) return base
  const hashIdx = base.indexOf('#')
  const head = hashIdx >= 0 ? base.slice(0, hashIdx) : base
  const hash = hashIdx >= 0 ? base.slice(hashIdx) : ''
  const sep = !head.includes('?') ? '?' : (/[?&]$/.test(head) ? '' : '&')
  return `${head}${sep}${pairs.join('&')}${hash}`
}

const encodeForm = (rows) => (rows || [])
  .filter((f) => f && f.enabled !== false && String(f.key ?? '').trim() !== '')
  .map((f) => `${encodeURIComponent(String(f.key).trim())}=${encodeURIComponent(String(f.value ?? ''))}`)
  .join('&')

const escapeMultipartName = (raw) => String(raw ?? '').replace(/[\r\n]/g, ' ').replace(/"/g, '%22')

const bytesToBinary = (bytes) => {
  let out = ''
  const chunk = 0x8000
  for (let i = 0; i < bytes.length; i += chunk) {
    out += String.fromCharCode.apply(null, bytes.subarray(i, i + chunk))
  }
  return out
}

const textToBinary = (text) => {
  if (typeof TextEncoder !== 'undefined') return bytesToBinary(new TextEncoder().encode(String(text ?? '')))
  return unescape(encodeURIComponent(String(text ?? '')))
}

const buildMultipart = (rows, boundary) => {
  const parts = []
  for (const f of rows || []) {
    if (!f || f.enabled === false || String(f.key ?? '').trim() === '') continue
    const name = escapeMultipartName(String(f.key).trim())
    if (f.kind === 'file') {
      const cached = formFiles.get(f.uid)
      if (!cached) throw new Error(t('apitest.formFileMissing', { name: String(f.key).trim() }))
      const fileName = escapeMultipartName(cached.name || f.fileName || 'file')
      const type = cached.type || 'application/octet-stream'
      parts.push(textToBinary(`--${boundary}\r\nContent-Disposition: form-data; name="${name}"; filename="${fileName}"\r\nContent-Type: ${type}\r\n\r\n`))
      parts.push(bytesToBinary(cached.bytes))
      parts.push('\r\n')
    } else {
      parts.push(textToBinary(`--${boundary}\r\nContent-Disposition: form-data; name="${name}"\r\n\r\n${String(f.value ?? '')}\r\n`))
    }
  }
  parts.push(`--${boundary}--\r\n`)
  return parts.join('')
}

/**
 * 按当前环境变量（或传入的 vars）解析并构建发送载荷：
 * URL / Params / Headers / Body / Auth 里的 {{变量}} 都会被替换；Auth 自动生成对应请求头或查询参数。
 */
export function buildPayload(req, opts = {}) {
  const vars = opts.vars ?? currentEnvVars()
  const method = String(req?.method || 'GET').toUpperCase()
  const rawParams = req?.params || []
  const params = rawParams
    .filter((p) => p && String(p.key ?? '').trim() !== '')
    .map((p) => ({
      key: resolveTemplate(p.key, vars),
      value: resolveTemplate(p.value, vars),
      enabled: p.enabled !== false
    }))
  const headers = (req?.headers || [])
    .filter((h) => h && String(h.key ?? '').trim() !== '')
    .map((h) => ({
      key: resolveTemplate(h.key, vars).trim(),
      value: resolveTemplate(h.value, vars),
      enabled: h.enabled !== false
    }))

  const findHeader = (name) => headers.find((h) => h.enabled !== false && h.key.toLowerCase() === name.toLowerCase())
  const setHeader = (key, value) => {
    const exist = findHeader(key)
    if (exist) exist.value = value
    else headers.push({ key, value, enabled: true })
  }

  // 认证：按 Apifox 的 Auth 思路自动补头 / 补查询参数
  const auth = req?.auth || {}
  const authType = auth.type || 'none'
  if (authType === 'bearer') {
    const token = resolveTemplate(auth.token || '', vars).trim()
    if (token) setHeader('Authorization', `Bearer ${token}`)
  } else if (authType === 'basic') {
    const user = resolveTemplate(auth.username || '', vars)
    const pass = resolveTemplate(auth.password || '', vars)
    if (user || pass) setHeader('Authorization', `Basic ${toBase64(`${user}:${pass}`)}`)
  } else if (authType === 'apikey') {
    const key = resolveTemplate(auth.key || '', vars).trim()
    const value = resolveTemplate(auth.value || '', vars)
    if (key) {
      if (auth.in === 'query') params.push({ key, value, enabled: true })
      else setHeader(key, value)
    }
  }

  let body = ''
  let bodyBase64 = ''
  let formFields = null
  const bodyType = req?.bodyType || 'none'
  if (method !== 'GET' && method !== 'HEAD' && bodyType !== 'none') {
    if (bodyType === 'json') {
      body = resolveTemplate(req?.body ?? '', vars)
      if (!findHeader('content-type')) setHeader('Content-Type', 'application/json')
    } else if (bodyType === 'xml') {
      body = resolveTemplate(req?.body ?? '', vars)
      if (!findHeader('content-type')) setHeader('Content-Type', 'application/xml')
    } else if (bodyType === 'raw') {
      body = resolveTemplate(req?.body ?? '', vars)
      const ct = String(req?.rawType || '').trim()
      if (ct && !findHeader('content-type')) setHeader('Content-Type', ct)
    } else if (bodyType === 'form') {
      body = encodeForm((req?.form || []).map((f) => ({
        key: resolveTemplate(f.key, vars),
        value: resolveTemplate(f.value, vars),
        enabled: f.enabled
      })))
      if (!findHeader('content-type')) setHeader('Content-Type', 'application/x-www-form-urlencoded')
    } else if (bodyType === 'formdata') {
      const boundary = `----DBMindBoundary${Date.now().toString(36)}${Math.random().toString(36).slice(2, 8)}`
      const rows = (req?.form || []).map((f) => ({
        uid: f?.uid,
        kind: f?.kind === 'file' ? 'file' : 'text',
        key: resolveTemplate(f?.key, vars),
        value: resolveTemplate(f?.value, vars),
        enabled: f?.enabled !== false,
        fileName: f?.fileName || ''
      }))
      const binary = buildMultipart(rows, boundary)
      bodyBase64 = btoa(binary)
      setHeader('Content-Type', `multipart/form-data; boundary=${boundary}`)
      formFields = rows
        .filter((f) => String(f.key ?? '').trim() !== '' && f.enabled !== false)
        .map((f) => ({
          key: String(f.key).trim(),
          kind: f.kind,
          value: f.kind === 'file' ? '' : f.value,
          fileName: f.kind === 'file' ? (formFiles.get(f.uid)?.name || f.fileName || 'file') : ''
        }))
    }
  }

  return {
    method,
    url: buildUrl(resolveTemplate(req?.url, vars), params),
    headers: headers.map((h) => ({ key: h.key, value: h.value, enabled: h.enabled })),
    body,
    ...(bodyBase64 ? { bodyBase64 } : {}),
    ...(formFields ? { formFields } : {}),
    timeoutMs: clampTimeout(req?.timeoutMs),
    followRedirects: req?.followRedirects !== false
  }
}

function clampTimeout(raw) {
  const n = Number(raw)
  if (!Number.isFinite(n) || n <= 0) return 30000
  return Math.min(300000, Math.max(100, Math.round(n)))
}

// ------------------------------------------------------------------ 断言与变量提取

function statusMatches(expected, code) {
  const status = Number(code || 0)
  const text = String(expected ?? '').trim()
  if (!text) return status >= 200 && status < 400
  for (const token of text.split(/[,\s;]+/).filter(Boolean)) {
    if (/^[1-5]xx$/i.test(token)) {
      if (Math.floor(status / 100) === Number(token[0])) return true
    } else if (Number(token) === status) return true
  }
  return false
}

/** 极简 JSON Path：支持 a.b[0].c / $.a.b 这类点号路径 */
export function getJsonPath(obj, path) {
  let p = String(path || '').trim()
  if (p.startsWith('$')) p = p.replace(/^\$\.?/, '')
  if (!p) return obj
  const tokens = []
  const re = /([^.[\]]+)|\[(\d+)\]/g
  let m
  while ((m = re.exec(p))) tokens.push(m[1] !== undefined ? m[1] : Number(m[2]))
  let cur = obj
  for (const tk of tokens) {
    if (cur == null) return undefined
    cur = cur[tk]
  }
  return cur
}

const clip = (s, n = 160) => {
  const text = String(s ?? '')
  return text.length > n ? `${text.slice(0, n)}…` : text
}

function headerValue(headers, name) {
  const want = String(name || '').trim().toLowerCase()
  if (!want) return null
  for (const h of headers || []) {
    const n = String(h?.name ?? h?.key ?? '').trim().toLowerCase()
    if (n === want) return String(h?.value ?? '')
  }
  return null
}

function displayValue(v) {
  if (v === undefined) return ''
  if (v === null) return 'null'
  if (typeof v === 'object') return clip(JSON.stringify(v), 160)
  return clip(v, 160)
}

/** 断言求值：返回每条断言的结果（pass / actual），不会抛错 */
export function evaluateAssertions(assertions, res) {
  const list = (assertions || []).filter((a) => a && a.enabled !== false)
  return list.map((a) => {
    let pass = false
    let actual = ''
    try {
      if (a.type === 'status') {
        pass = res?.ok !== false && statusMatches(a.expected, res?.status)
        actual = String(res?.status ?? '')
      } else if (a.type === 'time') {
        const max = Number(a.expected)
        pass = res?.ok !== false && Number.isFinite(max) && Number(res?.timeMs || 0) <= max
        actual = `${res?.timeMs ?? 0} ms`
      } else if (a.type === 'body') {
        const text = String(res?.body ?? '')
        pass = res?.ok !== false && text.includes(String(a.expected ?? ''))
        actual = pass ? t('apitest.assertContains') : t('apitest.assertNotContains')
      } else if (a.type === 'jsonPath') {
        const parsed = JSON.parse(String(res?.body ?? ''))
        const v = getJsonPath(parsed, a.expr)
        const exists = v !== undefined
        const expected = String(a.expected ?? '')
        if (expected.trim() === '') pass = res?.ok !== false && exists
        else pass = res?.ok !== false && exists && displayValue(v) === expected.trim().slice(0, 160)
        actual = exists ? displayValue(v) : t('apitest.assertMissing')
      } else if (a.type === 'header') {
        const hv = headerValue(res?.headers, a.expr)
        const expected = String(a.expected ?? '')
        if (expected.trim() === '') pass = res?.ok !== false && hv !== null
        else pass = res?.ok !== false && hv !== null && hv.includes(expected.trim())
        actual = hv === null ? t('apitest.assertMissing') : clip(hv, 160)
      }
    } catch (e) {
      pass = false
      actual = e?.message ? clip(e.message, 120) : t('apitest.assertEvalError')
    }
    return { uid: a.uid, type: a.type, expr: a.expr, expected: a.expected, pass, actual }
  })
}

/** 后置提取：把响应里的 JSON 字段 / 响应头 / 状态码写入当前环境变量 */
export function runExtractions(extractions, res) {
  const list = (extractions || []).filter((e) => e && e.enabled !== false && String(e.varName || '').trim())
  const results = []
  for (const ex of list) {
    let found = false
    let value = ''
    try {
      if (ex.type === 'header') {
        const hv = headerValue(res?.headers, ex.expr)
        if (hv !== null && res?.ok !== false) { value = hv; found = true }
      } else if (ex.type === 'status') {
        if (res?.ok !== false && res?.status) { value = String(res.status); found = true }
      } else {
        const parsed = JSON.parse(String(res?.body ?? ''))
        const v = getJsonPath(parsed, ex.expr)
        if (v !== undefined && res?.ok !== false) {
          value = typeof v === 'string' ? v : JSON.stringify(v)
          found = true
        }
      }
    } catch { found = false }
    const varName = String(ex.varName || '').trim()
    if (found) setEnvVar(varName, value)
    results.push({ uid: ex.uid, type: ex.type, expr: ex.expr, varName, value: found ? value : '', ok: found })
  }
  return results
}

// ------------------------------------------------------------------ 历史记录

export function pushHistory(req, payload, res) {
  const entry = {
    id: newId('hist'),
    at: Date.now(),
    name: req?.name || '',
    method: payload?.method || req?.method || 'GET',
    url: payload?.url || req?.url || '',
    status: Number(res?.status || 0),
    statusText: res?.statusText || '',
    timeMs: Number(res?.timeMs || 0),
    size: Number(res?.size || 0),
    ok: res?.ok !== false,
    error: res?.error || '',
    curl: payload ? toCurl(payload) : '',
    request: JSON.parse(JSON.stringify(req || {}))
  }
  apiState.history.unshift(entry)
  if (apiState.history.length > HISTORY_MAX) apiState.history.length = HISTORY_MAX
  return entry
}

export function removeHistory(id) {
  const idx = apiState.history.findIndex((h) => h.id === id)
  if (idx !== -1) apiState.history.splice(idx, 1)
}

export function clearHistory() {
  apiState.history.splice(0, apiState.history.length)
}

/** 把历史记录里的请求快照还原成集合树里的新请求节点 */
export function restoreFromHistory(entry) {
  const src = entry?.request || {}
  const copy = JSON.parse(JSON.stringify(src))
  const req = createRequest(
    uniqueName(null, `${copy.name || entry?.name || t('apitest.historyRestoreName')}`),
    HTTP_METHODS.includes(String(copy.method || '').toUpperCase()) ? String(copy.method).toUpperCase() : (entry?.method || 'GET'),
    copy.url || entry?.url || '',
    {}
  )
  Object.assign(req, copy)
  req.id = newId('req')
  req.kind = 'request'
  req.name = uniqueName(null, String(copy.name || entry?.name || t('apitest.historyRestoreName')))
  req.params = (copy.params || []).map((r) => ({ ...r, uid: newId('kv') }))
  req.headers = (copy.headers || []).map((r) => ({ ...r, uid: newId('kv') }))
  req.form = (copy.form || []).map((r) => ({ ...r, uid: newId('kv') }))
  req.assertions = (copy.assertions || []).map((r) => ({ ...r, uid: newId('as') }))
  req.extractions = (copy.extractions || []).map((r) => ({ ...r, uid: newId('ex') }))
  normalizeRequest(req)
  apiState.tree.push(req)
  return req
}

// ------------------------------------------------------------------ cURL 解析

function tokenizeCurl(text) {
  const out = []
  let cur = ''
  let quote = ''
  let i = 0
  while (i < text.length) {
    const ch = text[i]
    if (quote) {
      if (ch === quote) { quote = ''; i++ }
      else if (quote === '"' && ch === '\\' && i + 1 < text.length) {
        const next = text[i + 1]
        cur += next === 'n' ? '\n' : next === 't' ? '\t' : next
        i += 2
      } else { cur += ch; i++ }
    } else if (ch === '"' || ch === "'") {
      quote = ch
      i++
    } else if (/\s/.test(ch)) {
      if (cur) { out.push(cur); cur = '' }
      i++
    } else if (ch === '\\' && i + 1 < text.length && (text[i + 1] === '\n' || text[i + 1] === '\r')) {
      i += 2
    } else {
      cur += ch
      i++
    }
  }
  if (cur) out.push(cur)
  return out
}

/**
 * 解析 curl 命令为请求节点；支持 -X / -H / -d / --data-raw / --json / -F / -u / -G /
 * --url / -A / -e / -b / -m 等常见参数与单双引号、反斜杠折行。
 */
export function parseCurl(text) {
  const raw = String(text || '').trim()
  if (!raw) return { ok: false, error: t('apitest.importCurlEmpty') }
  const tokens = tokenizeCurl(raw.replace(/\r?\n/g, ' '))
  if (!tokens.length) return { ok: false, error: t('apitest.importCurlEmpty') }
  let idx = 0
  if (/^(curl|curl\.exe)$/i.test(tokens[0])) idx = 1
  let method = ''
  let url = ''
  const headerRows = []
  const formRows = []
  const dataParts = []
  let jsonMode = false
  let getMode = false
  let auth = createAuth()
  let timeoutMs = 30000

  const next = () => tokens[++idx]
  for (; idx < tokens.length; idx++) {
    const tk = tokens[idx]
    switch (tk) {
      case '-X': case '--request': method = String(next() || '').toUpperCase(); break
      case '-H': case '--header': {
        const h = String(next() || '')
        const at = h.indexOf(':')
        if (at > 0) headerRows.push(kvRow(h.slice(0, at).trim(), h.slice(at + 1).trim(), true))
        break
      }
      case '-d': case '--data': case '--data-raw': case '--data-binary': case '--data-ascii': {
        const v = String(next() ?? '')
        if (v.startsWith('@')) { dataParts.push(v); break }
        dataParts.push(v)
        break
      }
      case '--data-urlencode': {
        const v = String(next() ?? '')
        const at = v.indexOf('=')
        if (at > 0 && !v.startsWith('=')) {
          dataParts.push(`${encodeURIComponent(v.slice(0, at))}=${encodeURIComponent(v.slice(at + 1))}`)
        } else dataParts.push(v)
        break
      }
      case '--json': {
        jsonMode = true
        dataParts.push(String(next() ?? ''))
        break
      }
      case '-F': case '--form': {
        const v = String(next() ?? '')
        const at = v.indexOf('=')
        if (at > 0) formRows.push(kvRow(v.slice(0, at).trim(), v.slice(at + 1), true))
        break
      }
      case '-u': case '--user': {
        const v = String(next() ?? '')
        const at = v.indexOf(':')
        auth = { ...createAuth(), type: 'basic', username: at >= 0 ? v.slice(0, at) : v, password: at >= 0 ? v.slice(at + 1) : '' }
        break
      }
      case '-A': case '--user-agent': headerRows.push(kvRow('User-Agent', String(next() ?? ''), true)); break
      case '-e': case '--referer': headerRows.push(kvRow('Referer', String(next() ?? ''), true)); break
      case '-b': case '--cookie': headerRows.push(kvRow('Cookie', String(next() ?? ''), true)); break
      case '-G': case '--get': getMode = true; break
      case '--url': url = String(next() ?? ''); break
      case '-m': case '--max-time': {
        const sec = Number(next())
        if (Number.isFinite(sec) && sec > 0) timeoutMs = Math.max(100, Math.round(sec * 1000))
        break
      }
      case '--connect-timeout': case '-x': case '--proxy': case '--resolve': case '-o': case '--output': case '-w': case '--write-out': case '--cacert': case '--cert': case '--key': next(); break
      case '-k': case '--insecure': case '-L': case '--location': case '-s': case '--silent':
      case '-S': case '--show-error': case '-i': case '--include': case '-v': case '--verbose':
      case '--compressed': case '--http1.1': case '--http2': case '-f': case '--fail': case '-I': case '--head':
        if (tk === '-I' || tk === '--head') method = 'HEAD'
        break
      default:
        if (!tk.startsWith('-') && !url && /^(https?:\/\/|[\w.-]+(:\d+)?(\/|$))/.test(tk)) {
          url = tk
        }
        break
    }
  }
  if (!url) return { ok: false, error: t('apitest.importCurlNoUrl') }
  if (!method) method = getMode ? 'GET' : (dataParts.length || formRows.length ? 'POST' : 'GET')
  if (jsonMode) {
    if (!headerRows.some((h) => String(h.key).toLowerCase() === 'content-type')) {
      headerRows.push(kvRow('Content-Type', 'application/json', true))
    }
    if (!headerRows.some((h) => String(h.key).toLowerCase() === 'accept')) {
      headerRows.push(kvRow('Accept', 'application/json', true))
    }
  }
  let bodyType = 'none'
  let body = ''
  let rawType = 'text/plain'
  let form = formRows
  if (getMode && dataParts.length) {
    // -G：把 -d 数据拼到 URL 查询串
    const q = dataParts.join('&')
    url += (url.includes('?') ? (url.endsWith('?') || url.endsWith('&') ? '' : '&') : '?') + q
  } else if (formRows.length) {
    bodyType = 'formdata'
  } else if (dataParts.length) {
    body = dataParts.join('&')
    const ct = (headerRows.find((h) => String(h.key).toLowerCase() === 'content-type')?.value || '').toLowerCase()
    if (ct.includes('json') || jsonMode) bodyType = 'json'
    else if (ct.includes('x-www-form-urlencoded')) {
      bodyType = 'form'
      form = body.split('&').filter(Boolean).map((pair) => {
        const at = pair.indexOf('=')
        const k = at >= 0 ? pair.slice(0, at) : pair
        const v = at >= 0 ? pair.slice(at + 1) : ''
        return kvRow(safeDecode(k), safeDecode(v), true)
      })
      body = ''
    } else if (ct.includes('xml')) bodyType = 'xml'
    else { bodyType = 'raw'; rawType = ct || 'text/plain' }
  }
  const pathName = (() => {
    try {
      const u = new URL(url)
      return `${method} ${u.pathname}`.trim()
    } catch { return `${method} ${url}`.trim() }
  })()
  const req = createRequest(pathName.slice(0, 60), HTTP_METHODS.includes(method) ? method : 'GET', url, {
    headers: headerRows,
    bodyType,
    body,
    rawType,
    form,
    auth,
    timeoutMs
  })
  return { ok: true, req }
}

const safeDecode = (s) => {
  try {
    return decodeURIComponent(String(s).replace(/\+/g, ' '))
  } catch {
    return String(s)
  }
}

const CAPTURE_SKIP_HEADERS = new Set([
  'host', 'content-length', 'connection', 'proxy-connection', 'keep-alive',
  'transfer-encoding', 'accept-encoding', 'upgrade', 'te', 'trailer'
])

/** 抓包记录里的 URL 转成简洁路径（用于生成请求名称） */
export function captureShortPath(entry) {
  const url = String(entry?.url || '')
  const noScheme = url.replace(/^https?:\/\//i, '')
  const slash = noScheme.indexOf('/')
  const path = slash >= 0 ? noScheme.slice(slash) : '/'
  return (path.split('?')[0] || '/').slice(0, 40)
}

/** 把抓包记录导入成集合树里的请求节点（追加到根级） */
export function importCapturedEntry(entry) {
  if (!entry || entry.method === 'CONNECT') return null
  const methodRaw = String(entry.method || 'GET').toUpperCase()
  const method = HTTP_METHODS.includes(methodRaw) ? methodRaw : 'GET'
  const url = String(entry.url || '')
  const srcHeaders = Array.isArray(entry.requestHeaders) ? entry.requestHeaders : []
  const headers = srcHeaders
    .filter((h) => h && h.name && !CAPTURE_SKIP_HEADERS.has(String(h.name).toLowerCase()))
    .map((h) => kvRow(h.name, h.value ?? '', true))
  const contentType = (srcHeaders.find((h) => String(h.name || '').toLowerCase() === 'content-type')?.value || '').toLowerCase()
  const bodyText = String(entry.requestBody || '')
  let bodyType = 'none'
  let body = ''
  let form = []
  if (method !== 'GET' && method !== 'HEAD' && bodyText) {
    if (contentType.includes('json')) {
      bodyType = 'json'
      body = bodyText
    } else if (contentType.includes('x-www-form-urlencoded')) {
      bodyType = 'form'
      form = bodyText.split('&').filter(Boolean).map((pair) => {
        const idx = pair.indexOf('=')
        const k = idx >= 0 ? pair.slice(0, idx) : pair
        const v = idx >= 0 ? pair.slice(idx + 1) : ''
        return kvRow(safeDecode(k), safeDecode(v), true)
      })
    } else {
      bodyType = 'raw'
      body = bodyText
    }
  }
  const baseName = `${method} ${captureShortPath(entry)}`.trim()
  const req = createRequest(baseName.slice(0, 60), method, url, { bodyType, body, form, headers })
  req.name = uniqueName(null, req.name)
  apiState.tree.push(req)
  return req
}

/**
 * 生成 cURL 命令。入参兼容请求节点（headers 为 {key,value,enabled}）与 buildPayload 结果。
 * 复制后可直接在终端里重放。
 */
export function toCurl({ method, url, headers = [], body = '', form = null }) {
  const esc = (s) => String(s).replace(/'/g, `'\\''`)
  const m = String(method || 'GET').toUpperCase()
  const parts = [`curl -X ${m} '${esc(url)}'`]
  const useForm = Array.isArray(form) && m !== 'GET' && m !== 'HEAD'
  for (const h of headers || []) {
    if (!h || h.enabled === false) continue
    const key = h.key ?? h.name
    const val = h.value ?? ''
    if (!String(key || '').trim()) continue
    if (useForm && String(key).toLowerCase() === 'content-type' && String(val).toLowerCase().startsWith('multipart/form-data')) continue
    parts.push(`-H '${esc(`${key}: ${val}`)}'`)
  }
  if (useForm) {
    for (const f of form) {
      if (!f || !String(f.key || '').trim()) continue
      parts.push(f.kind === 'file'
        ? `-F '${esc(`${f.key}=@${f.fileName || 'file'}`)}'`
        : `-F '${esc(`${f.key}=${f.value ?? ''}`)}'`)
    }
  } else if (body && m !== 'GET' && m !== 'HEAD') {
    parts.push(`--data-raw '${esc(body)}'`)
  }
  return parts.join(' ')
}

/** 抓包记录 → cURL 命令（去掉代理/逐跳头） */
export function captureToCurl(entry) {
  if (!entry) return ''
  const headers = (entry.requestHeaders || [])
    .filter((h) => h && h.name && !CAPTURE_SKIP_HEADERS.has(String(h.name).toLowerCase()))
    .map((h) => ({ key: h.name, value: h.value ?? '', enabled: true }))
  return toCurl({ method: entry.method, url: entry.url, headers, body: entry.requestBody || '' })
}

export function formatBytes(n) {
  const num = Number(n || 0)
  if (num < 1024) return `${num} B`
  if (num < 1024 * 1024) return `${(num / 1024).toFixed(1)} KB`
  return `${(num / 1024 / 1024).toFixed(2)} MB`
}

export function formatDuration(ms) {
  const num = Number(ms || 0)
  if (num < 1000) return `${num} ms`
  if (num < 60000) return `${(num / 1000).toFixed(2)} s`
  const m = Math.floor(num / 60000)
  const s = ((num % 60000) / 1000).toFixed(1)
  return `${m}m ${s}s`
}
