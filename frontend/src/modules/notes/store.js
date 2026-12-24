// 笔记工作区状态仓库：
// - 笔记 / 笔记本 / 标签 / 界面偏好 的**真身**在 dbmind.db（app_settings `notes.state`），
//   图片附件落数据目录 notes-assets/（见后端 api/notes.rs）——
//   桌面壳端口每次启动可能变，localStorage / IndexedDB 按 origin 隔离会丢数据
// - localStorage 只作同步缓存 + 旧版数据的一次性迁移来源；IndexedDB 里的旧图片
//   启动时搬到后端，搬完删掉旧记录
import { reactive, computed } from 'vue'
import { getNotesState, putNotesState, listNotesAssets, putNotesAsset, deleteNotesAsset } from '../../api'
import { tt } from './notesText'

const STORAGE_KEY = 'dbmind-notes-v1'
const IDB_NAME = 'dbmind-notes-assets'
const IDB_STORE = 'assets'

export const INBOX_ID = 'inbox'
export const NOTE_COLORS = [
  '#4f8cff', '#39b98a', '#f0a020', '#e06c75', '#a371f7',
  '#2bb6c9', '#e8734a', '#d65db1', '#6b8afd', '#5aa9e6'
]
const SORT_KEYS = ['updated-desc', 'updated-asc', 'created-desc', 'title-asc']
const FILTER_TYPES = ['all', 'starred', 'trash', 'notebook', 'tag']

const newId = (prefix) => `${prefix}-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 8)}`
const cleanName = (v) => String(v ?? '').trim().replace(/\s+/g, ' ')
const validHex = (v) => (/^#[0-9a-fA-F]{6}$/.test(String(v || '')) ? String(v) : '')
const cleanNameText = (name) => {
  if (!name) return tt('notes.nameRequired')
  if (name.length > 40) return tt('notes.nameTooLong')
  return ''
}

function defaultSettings() {
  return {
    filter: { type: 'all' },
    sortBy: 'updated-desc',
    viewMode: 'edit',
    selectedId: null,
    sideHidden: false,
    sideWidth: 246,
    listWidth: 304
  }
}

function seedState() {
  const now = Date.now()
  const inboxNb = { id: INBOX_ID, name: tt('notes.defaultNotebook'), color: NOTE_COLORS[0] }
  const ideasNb = { id: 'nb-ideas', name: tt('notes.ideasNotebook'), color: '#a371f7' }
  const tagGuide = { id: 'tag-guide', name: tt('notes.seedGuideTag'), color: '#39b98a' }
  const tagTodo = { id: 'tag-todo', name: tt('notes.seedTodoTag'), color: '#f0a020' }
  const tagIdea = { id: 'tag-idea', name: tt('notes.seedIdeaTag'), color: '#4f8cff' }
  const welcomeId = 'note-welcome'
  const notes = [
    {
      id: welcomeId,
      title: tt('notes.seedWelcomeTitle'),
      content: tt('notes.seedWelcome'),
      notebookId: INBOX_ID,
      tags: [tagGuide.id],
      starred: true,
      pinned: true,
      trashed: false,
      deletedAt: 0,
      createdAt: now - 3 * 3600 * 1000,
      updatedAt: now - 2 * 3600 * 1000
    },
    {
      id: 'note-md-guide',
      title: tt('notes.seedGuideTitle'),
      content: tt('notes.seedGuide'),
      notebookId: INBOX_ID,
      tags: [tagGuide.id],
      starred: false,
      pinned: false,
      trashed: false,
      deletedAt: 0,
      createdAt: now - 26 * 3600 * 1000,
      updatedAt: now - 25 * 3600 * 1000
    },
    {
      id: 'note-todo',
      title: tt('notes.seedTodoTitle'),
      content: tt('notes.seedTodo'),
      notebookId: ideasNb.id,
      tags: [tagTodo.id, tagIdea.id],
      starred: false,
      pinned: false,
      trashed: false,
      deletedAt: 0,
      createdAt: now - 49 * 3600 * 1000,
      updatedAt: now - 48 * 3600 * 1000
    }
  ]
  const settings = { ...defaultSettings(), selectedId: welcomeId }
  return {
    v: 1,
    notebooks: [inboxNb, ideasNb],
    tags: [tagGuide, tagTodo, tagIdea],
    notes,
    settings
  }
}

function normalizeState(raw) {
  const st = {
    v: 1,
    notebooks: [],
    tags: [],
    notes: [],
    settings: { ...defaultSettings(), ...((raw && raw.settings) || {}) }
  }
  if (Array.isArray(raw && raw.notebooks)) {
    for (const nb of raw.notebooks) {
      if (!nb || !nb.id) continue
      const id = String(nb.id)
      if (st.notebooks.some((x) => x.id === id)) continue
      st.notebooks.push({
        id,
        name: cleanName(nb.name) || tt('notes.defaultNotebook'),
        color: validHex(nb.color) || NOTE_COLORS[st.notebooks.length % NOTE_COLORS.length]
      })
    }
  }
  if (!st.notebooks.some((nb) => nb.id === INBOX_ID)) {
    st.notebooks.unshift({ id: INBOX_ID, name: tt('notes.defaultNotebook'), color: NOTE_COLORS[0] })
  }
  if (Array.isArray(raw && raw.tags)) {
    for (const tg of raw.tags) {
      if (!tg || !tg.id) continue
      const id = String(tg.id)
      if (st.tags.some((x) => x.id === id)) continue
      const name = cleanName(tg.name)
      if (!name) continue
      st.tags.push({
        id,
        name,
        color: validHex(tg.color) || NOTE_COLORS[st.tags.length % NOTE_COLORS.length]
      })
    }
  }
  if (Array.isArray(raw && raw.notes)) {
    for (const n of raw.notes) {
      if (!n || !n.id) continue
      const id = String(n.id)
      if (st.notes.some((x) => x.id === id)) continue
      const createdAt = Number(n.createdAt) || Date.now()
      const nbId = String(n.notebookId || INBOX_ID)
      st.notes.push({
        id,
        title: String(n.title ?? ''),
        content: String(n.content ?? ''),
        notebookId: st.notebooks.some((nb) => nb.id === nbId) ? nbId : INBOX_ID,
        tags: Array.isArray(n.tags)
          ? [...new Set(n.tags.map(String).filter((tid) => st.tags.some((tg) => tg.id === tid)))]
          : [],
        starred: !!n.starred,
        pinned: !!n.pinned,
        trashed: !!n.trashed,
        deletedAt: Number(n.deletedAt) || 0,
        createdAt,
        updatedAt: Number(n.updatedAt) || createdAt
      })
    }
  }
  // 设置合法性
  const s = st.settings
  if (!SORT_KEYS.includes(s.sortBy)) s.sortBy = 'updated-desc'
  if (!['edit', 'split', 'preview'].includes(s.viewMode)) s.viewMode = 'edit'
  s.sideHidden = !!s.sideHidden
  s.sideWidth = Math.min(460, Math.max(200, Number(s.sideWidth) || 246))
  s.listWidth = Math.min(560, Math.max(240, Number(s.listWidth) || 304))
  const f = s.filter
  if (!f || !FILTER_TYPES.includes(f.type)) {
    s.filter = { type: 'all' }
  } else if (f.type === 'notebook' && !st.notebooks.some((nb) => nb.id === f.id)) {
    s.filter = { type: 'all' }
  } else if (f.type === 'tag' && !st.tags.some((t) => t.id === f.id)) {
    s.filter = { type: 'all' }
  } else if (f.type === 'notebook' || f.type === 'tag') {
    s.filter = { type: f.type, id: String(f.id) }
  } else {
    s.filter = { type: f.type }
  }
  return st
}

function loadState() {
  try {
    const rawText = window.localStorage.getItem(STORAGE_KEY)
    if (rawText) {
      const raw = JSON.parse(rawText)
      if (raw && Array.isArray(raw.notes)) return normalizeState(raw)
    }
  } catch { /* 读取失败则回退到初始示例数据 */ }
  return seedState()
}

export const state = reactive(loadState())

// 界面瞬态（不持久化）
export const ui = reactive({
  search: '',
  focusTitleTick: 0,
  focusSearchTick: 0
})

// 保存状态（编辑器状态指示）
export const sync = reactive({
  status: 'saved', // saved | saving | error
  error: ''
})

let saveTimer = 0
// 用户已经动过数据（防止后端水合回来把新改动盖掉）
let dirty = false
// 后端状态是否已读过（没读过前的 persistNow 只写本地缓存，等水合判断）
let backendLoaded = false
// 串行写后端，避免连续操作乱序覆盖
let flushChain = Promise.resolve(true)

function snapshotState() {
  return {
    v: 1,
    notebooks: state.notebooks,
    tags: state.tags,
    notes: state.notes,
    settings: state.settings
  }
}

function applyState(next) {
  state.notebooks = next.notebooks
  state.tags = next.tags
  state.notes = next.notes
  state.settings = next.settings
  state.v = 1
}

function flushBackend() {
  if (!backendLoaded) {
    dirty = true
    return Promise.resolve(true)
  }
  sync.status = 'saving'
  flushChain = flushChain.then(async () => {
    try {
      await putNotesState(JSON.stringify(snapshotState()))
      sync.status = 'saved'
      sync.error = ''
      return true
    } catch (e) {
      sync.status = 'error'
      sync.error = String((e && e.message) || e)
      return false
    }
  })
  return flushChain
}

export function persistNow() {
  if (saveTimer) {
    clearTimeout(saveTimer)
    saveTimer = 0
  }
  dirty = true
  // 本地同步缓存（写不进去不阻塞后端保存）
  try {
    window.localStorage.setItem(STORAGE_KEY, JSON.stringify(snapshotState()))
  } catch { /* 配额满/隐私模式：以后端为准 */ }
  return flushBackend()
}

export function persist() {
  sync.status = 'saving'
  dirty = true
  if (saveTimer) return
  saveTimer = setTimeout(() => {
    saveTimer = 0
    persistNow()
  }, 420)
}

/**
 * 启动水合：后端有笔记 → 用后端覆盖本地缓存；后端没有 → 把本地（旧版 localStorage
 * 迁移来的，或初始示例）推上去。水合完成前用户已经动过数据时以本地为准并推后端。
 */
async function hydrateNotes() {
  let remoteRaw = null
  try {
    const res = await getNotesState()
    remoteRaw = res && typeof res.state === 'string' ? res.state : null
  } catch {
    // 后端不可达：沿用本地缓存，后续改动照常尝试写后端
    backendLoaded = true
    return
  }
  backendLoaded = true
  if (remoteRaw) {
    if (!dirty) {
      try {
        const parsed = JSON.parse(remoteRaw)
        if (parsed && Array.isArray(parsed.notes)) {
          applyState(normalizeState(parsed))
          try { window.localStorage.setItem(STORAGE_KEY, JSON.stringify(snapshotState())) } catch { /* ignore */ }
          sync.status = 'saved'
          sync.error = ''
        }
      } catch { /* 后端数据损坏：保留当前状态，下次保存会覆盖 */ }
    }
    if (dirty) flushBackend()
  } else {
    // 后端还没存过笔记：把当前状态（迁移或示例）写上去
    dirty = true
    flushBackend()
  }
}

/* ------------------------------ 图片附件（IndexedDB） ------------------------------ */

export const assets = reactive({})

let dbPromise = null

function openDb() {
  if (dbPromise) return dbPromise
  dbPromise = new Promise((resolve, reject) => {
    if (typeof window === 'undefined' || typeof window.indexedDB === 'undefined') {
      reject(new Error('IndexedDB unavailable'))
      return
    }
    let req
    try {
      req = window.indexedDB.open(IDB_NAME, 1)
    } catch (e) {
      reject(e)
      return
    }
    req.onupgradeneeded = () => {
      const db = req.result
      if (!db.objectStoreNames.contains(IDB_STORE)) db.createObjectStore(IDB_STORE, { keyPath: 'id' })
    }
    req.onsuccess = () => resolve(req.result)
    req.onerror = () => reject(req.error || new Error('IndexedDB open failed'))
  })
  return dbPromise
}

async function idbGetAll() {
  const db = await openDb()
  return new Promise((resolve, reject) => {
    const tx = db.transaction(IDB_STORE, 'readonly')
    const rq = tx.objectStore(IDB_STORE).getAll()
    rq.onsuccess = () => resolve(rq.result || [])
    rq.onerror = () => reject(rq.error || new Error('IndexedDB read failed'))
  })
}

async function idbPut(item) {
  const db = await openDb()
  return new Promise((resolve, reject) => {
    const tx = db.transaction(IDB_STORE, 'readwrite')
    tx.objectStore(IDB_STORE).put(item)
    tx.oncomplete = () => resolve()
    tx.onerror = () => reject(tx.error || new Error('IndexedDB write failed'))
    tx.onabort = () => reject(tx.error || new Error('IndexedDB write aborted'))
  })
}

async function idbDelete(id) {
  const db = await openDb()
  return new Promise((resolve, reject) => {
    const tx = db.transaction(IDB_STORE, 'readwrite')
    tx.objectStore(IDB_STORE).delete(id)
    tx.oncomplete = () => resolve()
    tx.onerror = () => reject(tx.error || new Error('IndexedDB delete failed'))
  })
}

async function loadAssetsFromBackend() {
  try {
    const list = await listNotesAssets()
    const remoteIds = new Set()
    if (Array.isArray(list)) {
      for (const a of list) {
        if (a && a.id && a.dataUrl) {
          assets[a.id] = a
          remoteIds.add(a.id)
        }
      }
    }
    // 旧版存在 IndexedDB 的图片：后端没有的搬上去，搬完删掉旧记录
    try {
      const localList = await idbGetAll()
      for (const a of localList) {
        if (!a || !a.id || !a.dataUrl) continue
        if (!remoteIds.has(a.id)) {
          try {
            await putNotesAsset(a.id, a)
            assets[a.id] = a
            remoteIds.add(a.id)
          } catch {
            continue // 后端写失败：留着旧记录，下次启动再搬
          }
        }
        try { await idbDelete(a.id) } catch { /* 旧记录清不掉也不影响 */ }
      }
    } catch { /* IndexedDB 不可用（已迁移过或隐私模式）忽略 */ }
  } catch { /* 后端读不到图片：保留当前内存，不影响正文 */ }
}

hydrateNotes().then(() => loadAssetsFromBackend())

function readAsDataURL(file) {
  return new Promise((resolve, reject) => {
    const reader = new FileReader()
    reader.onload = () => resolve(String(reader.result || ''))
    reader.onerror = () => reject(reader.error || new Error('read failed'))
    reader.readAsDataURL(file)
  })
}

function loadImageEl(src) {
  return new Promise((resolve, reject) => {
    const img = new Image()
    img.onload = () => resolve(img)
    img.onerror = () => reject(new Error('image decode failed'))
    img.src = src
  })
}

async function compressImage(dataUrl, maxDim = 1600, quality = 0.85) {
  const img = await loadImageEl(dataUrl)
  const w0 = img.naturalWidth || img.width || 0
  const h0 = img.naturalHeight || img.height || 0
  const maxSide = Math.max(w0, h0)
  if (!maxSide) return dataUrl
  const scale = Math.min(1, maxDim / maxSide)
  if (scale === 1 && dataUrl.length < 700000) return dataUrl
  const w = Math.max(1, Math.round(w0 * scale))
  const h = Math.max(1, Math.round(h0 * scale))
  const canvas = document.createElement('canvas')
  canvas.width = w
  canvas.height = h
  const ctx = canvas.getContext('2d')
  if (!ctx) return dataUrl
  ctx.fillStyle = '#ffffff'
  ctx.fillRect(0, 0, w, h)
  ctx.drawImage(img, 0, 0, w, h)
  return canvas.toDataURL('image/jpeg', quality)
}

export async function saveImageFile(file) {
  if (!file) throw new Error(tt('notes.imageNotImage'))
  const type = String(file.type || '')
  const name = String(file.name || '')
  if (!/^image\//i.test(type) && !/\.(png|jpe?g|gif|webp|bmp|svg)$/i.test(name)) {
    throw new Error(tt('notes.imageNotImage'))
  }
  if (file.size > 8 * 1024 * 1024) throw new Error(tt('notes.imageTooLarge', { n: 8 }))
  let dataUrl = await readAsDataURL(file)
  if (!dataUrl && file.size === 0) throw new Error(tt('notes.imageFailed', { detail: 'empty file' }))
  if (/^image\/(png|jpe?g|webp|bmp)$/i.test(type)) {
    try { dataUrl = await compressImage(dataUrl) } catch { /* 压缩失败则保留原图 */ }
  }
  const id = newId('asset')
  const item = {
    id,
    name: name || `${tt('notes.imageAlt')}-${id}.png`,
    type: type || 'image/png',
    size: Math.round(dataUrl.length * 0.75),
    createdAt: Date.now(),
    dataUrl
  }
  try {
    await putNotesAsset(id, item)
  } catch (e) {
    throw new Error(tt('notes.imageSaveFailed', { detail: String((e && e.message) || e) }))
  }
  assets[id] = item
  return { id, name: item.name }
}

function purgeUnusedAssets() {
  const ids = Object.keys(assets)
  for (const id of ids) {
    const used = state.notes.some((n) => String(n.content || '').includes(`asset:${id}`))
    if (!used) {
      delete assets[id]
      deleteNotesAsset(id).catch(() => { /* 忽略清理失败 */ })
    }
  }
}

/* ------------------------------ 查询辅助 ------------------------------ */

export function getNote(id) {
  return state.notes.find((n) => n.id === id) || null
}

export function getNotebook(id) {
  return state.notebooks.find((nb) => nb.id === id) || null
}

export function getTag(id) {
  return state.tags.find((t) => t.id === id) || null
}

export function notebookName(id) {
  return getNotebook(id)?.name || tt('notes.defaultNotebook')
}

export function notebookColor(id) {
  return getNotebook(id)?.color || NOTE_COLORS[0]
}

export function tagName(id) {
  return getTag(id)?.name || ''
}

export function tagColor(id) {
  return getTag(id)?.color || NOTE_COLORS[0]
}

export function withAlpha(hex, alpha) {
  const c = String(hex || '#4f8cff').replace('#', '')
  const full = c.length === 3 ? c.split('').map((x) => x + x).join('') : c.padEnd(6, '0').slice(0, 6)
  const num = parseInt(full, 16)
  if (Number.isNaN(num)) return hex
  const r = (num >> 16) & 255
  const g = (num >> 8) & 255
  const b = num & 255
  return `rgba(${r}, ${g}, ${b}, ${alpha})`
}

export function findTagByName(name) {
  const key = cleanName(name).toLowerCase()
  if (!key) return null
  return state.tags.find((t) => t.name.trim().toLowerCase() === key) || null
}

export const filteredNotes = computed(() => {
  const f = state.settings.filter || { type: 'all' }
  const q = String(ui.search || '').trim().toLowerCase()
  const list = []
  for (const n of state.notes) {
    if (f.type === 'trash') {
      if (!n.trashed) continue
    } else {
      if (n.trashed) continue
      if (f.type === 'starred' && !n.starred) continue
      if (f.type === 'notebook' && n.notebookId !== f.id) continue
      if (f.type === 'tag' && !n.tags.includes(f.id)) continue
    }
    if (q) {
      const hay = `${n.title || ''}\n${n.content || ''}`.toLowerCase()
      let hit = hay.includes(q)
      if (!hit) {
        for (const tid of n.tags) {
          const tg = getTag(tid)
          if (tg && tg.name.toLowerCase().includes(q)) { hit = true; break }
        }
      }
      if (!hit) continue
    }
    list.push(n)
  }
  const dir = state.settings.sortBy || 'updated-desc'
  const titleOf = (n) => String(n.title || '').trim()
  list.sort((a, b) => {
    if (f.type !== 'trash') {
      const pa = a.pinned ? 1 : 0
      const pb = b.pinned ? 1 : 0
      if (pa !== pb) return pb - pa
    }
    if (dir === 'updated-asc') return a.updatedAt - b.updatedAt
    if (dir === 'created-desc') return b.createdAt - a.createdAt
    if (dir === 'title-asc') {
      const ta = titleOf(a)
      const tb = titleOf(b)
      if (ta !== tb) {
        if (!ta) return 1
        if (!tb) return -1
        return ta.localeCompare(tb, undefined, { numeric: true, sensitivity: 'base' })
      }
      return b.updatedAt - a.updatedAt
    }
    return b.updatedAt - a.updatedAt
  })
  return list
})

/** 当前左侧筛选的显示名（列表副标题与顶栏标签共用） */
export const filterTitle = computed(() => {
  const f = state.settings.filter || { type: 'all' }
  if (f.type === 'starred') return tt('notes.starred')
  if (f.type === 'trash') return tt('notes.trash')
  if (f.type === 'notebook') return notebookName(f.id)
  if (f.type === 'tag') return tagName(f.id) || tt('notes.tags')
  return tt('notes.allNotes')
})

/* ------------------------------ 界面状态操作 ------------------------------ */

export function setFilter(filter) {
  const f = filter && filter.type ? { ...filter } : { type: 'all' }
  state.settings.filter = f
  persist()
}

export function selectNote(id) {
  if (state.settings.selectedId === id) return
  state.settings.selectedId = id
  persistNow()
}

export function setSortBy(v) {
  if (!SORT_KEYS.includes(v)) return
  state.settings.sortBy = v
  persistNow()
}

export function setViewMode(v) {
  if (!['edit', 'split', 'preview'].includes(v)) return
  state.settings.viewMode = v
  persistNow()
}

export function setSideHidden(v) {
  state.settings.sideHidden = !!v
  persistNow()
}

/* ------------------------------ 笔记操作 ------------------------------ */

export function createNote({ notebookId, tagId } = {}) {
  const now = Date.now()
  const f0 = state.settings.filter || { type: 'all' }
  if (f0.type === 'trash' || f0.type === 'starred') {
    state.settings.filter = { type: 'all' }
  }
  const f = state.settings.filter
  let nbId = notebookId || (f.type === 'notebook' ? f.id : INBOX_ID)
  if (!getNotebook(nbId)) nbId = getNotebook(INBOX_ID) ? INBOX_ID : (state.notebooks[0]?.id || INBOX_ID)
  let tags = []
  if (tagId && getTag(tagId)) tags = [tagId]
  else if (f.type === 'tag' && getTag(f.id)) tags = [f.id]
  const note = {
    id: newId('note'),
    title: '',
    content: '',
    notebookId: nbId,
    tags,
    starred: false,
    pinned: false,
    trashed: false,
    deletedAt: 0,
    createdAt: now,
    updatedAt: now
  }
  state.notes.unshift(note)
  state.settings.selectedId = note.id
  ui.focusTitleTick++
  persistNow()
  return note
}

export function patchNote(id, patch, { touch = true, immediate = false } = {}) {
  const n = getNote(id)
  if (!n) return
  Object.assign(n, patch)
  if (touch) n.updatedAt = Date.now()
  if (immediate) persistNow()
  else persist()
}

export function toggleStar(id) {
  const n = getNote(id)
  if (!n) return
  n.starred = !n.starred
  persistNow()
}

export function togglePin(id) {
  const n = getNote(id)
  if (!n) return
  n.pinned = !n.pinned
  persistNow()
}

export function trashNote(id) {
  const n = getNote(id)
  if (!n || n.trashed) return
  n.trashed = true
  n.deletedAt = Date.now()
  persistNow()
}

export function restoreNote(id) {
  const n = getNote(id)
  if (!n || !n.trashed) return
  n.trashed = false
  n.deletedAt = 0
  persistNow()
}

export function deleteNoteForever(id) {
  const idx = state.notes.findIndex((n) => n.id === id)
  if (idx < 0) return
  state.notes.splice(idx, 1)
  purgeUnusedAssets()
  persistNow()
}

export function emptyTrash() {
  state.notes = state.notes.filter((n) => !n.trashed)
  purgeUnusedAssets()
  persistNow()
}

export function duplicateNote(id) {
  const src = getNote(id)
  if (!src) return null
  const now = Date.now()
  const base = String(src.title || '').trim() || tt('notes.untitled')
  const copy = {
    id: newId('note'),
    title: `${base} (${tt('notes.duplicatedSuffix')})`,
    content: src.content,
    notebookId: src.notebookId,
    tags: [...src.tags],
    starred: false,
    pinned: false,
    trashed: false,
    deletedAt: 0,
    createdAt: now,
    updatedAt: now
  }
  state.notes.unshift(copy)
  if (state.settings.filter?.type === 'trash') state.settings.filter = { type: 'all' }
  state.settings.selectedId = copy.id
  persistNow()
  return copy
}

/* ------------------------------ 笔记本操作 ------------------------------ */

export function addNotebook(name, color) {
  const nm = cleanName(name)
  const err = cleanNameText(nm)
  if (err) return { error: err }
  if (state.notebooks.some((nb) => nb.name.trim().toLowerCase() === nm.toLowerCase())) {
    return { error: tt('notes.notebookExists') }
  }
  const notebook = {
    id: newId('nb'),
    name: nm,
    color: validHex(color) || NOTE_COLORS[state.notebooks.length % NOTE_COLORS.length]
  }
  state.notebooks.push(notebook)
  persistNow()
  return { notebook }
}

export function renameNotebook(id, name, color) {
  const nb = getNotebook(id)
  if (!nb) return { error: tt('notes.nameRequired') }
  const nm = cleanName(name)
  const err = cleanNameText(nm)
  if (err) return { error: err }
  if (state.notebooks.some((x) => x.id !== id && x.name.trim().toLowerCase() === nm.toLowerCase())) {
    return { error: tt('notes.notebookExists') }
  }
  nb.name = nm
  if (validHex(color)) nb.color = color
  persistNow()
  return { notebook: nb }
}

export function deleteNotebook(id) {
  if (id === INBOX_ID) return false
  const nb = getNotebook(id)
  if (!nb) return false
  for (const n of state.notes) {
    if (n.notebookId === id) n.notebookId = INBOX_ID
  }
  state.notebooks = state.notebooks.filter((x) => x.id !== id)
  if (state.settings.filter?.type === 'notebook' && state.settings.filter.id === id) {
    state.settings.filter = { type: 'all' }
  }
  persistNow()
  return true
}

/* ------------------------------ 标签操作 ------------------------------ */

export function addTag(name, color) {
  const nm = cleanName(name)
  const err = cleanNameText(nm)
  if (err) return { error: err }
  if (findTagByName(nm)) return { error: tt('notes.tagExists') }
  const tag = {
    id: newId('tag'),
    name: nm,
    color: validHex(color) || NOTE_COLORS[(state.tags.length + 3) % NOTE_COLORS.length]
  }
  state.tags.push(tag)
  persistNow()
  return { tag }
}

export function renameTag(id, name, color) {
  const tg = getTag(id)
  if (!tg) return { error: tt('notes.nameRequired') }
  const nm = cleanName(name)
  const err = cleanNameText(nm)
  if (err) return { error: err }
  if (state.tags.some((x) => x.id !== id && x.name.trim().toLowerCase() === nm.toLowerCase())) {
    return { error: tt('notes.tagExists') }
  }
  tg.name = nm
  if (validHex(color)) tg.color = color
  persistNow()
  return { tag: tg }
}

export function deleteTag(id) {
  const tg = getTag(id)
  if (!tg) return false
  for (const n of state.notes) {
    if (n.tags.includes(id)) n.tags = n.tags.filter((t) => t !== id)
  }
  state.tags = state.tags.filter((t) => t.id !== id)
  if (state.settings.filter?.type === 'tag' && state.settings.filter.id === id) {
    state.settings.filter = { type: 'all' }
  }
  persistNow()
  return true
}

export function ensureTag(name, color) {
  const nm = cleanName(name)
  const err = cleanNameText(nm)
  if (err) return { error: err }
  const exist = findTagByName(nm)
  if (exist) return { tag: exist }
  const tag = {
    id: newId('tag'),
    name: nm,
    color: validHex(color) || NOTE_COLORS[(state.tags.length + 3) % NOTE_COLORS.length]
  }
  state.tags.push(tag)
  persistNow()
  return { tag }
}

export function addNoteTag(noteId, tagId) {
  const n = getNote(noteId)
  if (!n || !getTag(tagId) || n.tags.includes(tagId)) return
  n.tags = [...n.tags, tagId]
  persist()
}

export function removeNoteTag(noteId, tagId) {
  const n = getNote(noteId)
  if (!n || !n.tags.includes(tagId)) return
  n.tags = n.tags.filter((t) => t !== tagId)
  persist()
}

export function toggleNoteTag(noteId, tagId) {
  const n = getNote(noteId)
  if (!n) return
  if (n.tags.includes(tagId)) n.tags = n.tags.filter((t) => t !== tagId)
  else if (getTag(tagId)) n.tags = [...n.tags, tagId]
  persist()
}

/* ------------------------------ 导入导出辅助 ------------------------------ */

export function importPayload(payload) {
  if (!payload || !Array.isArray(payload.notes)) {
    return Promise.reject(new Error(tt('notes.importEmpty')))
  }
  const now = Date.now()
  let nbAdded = 0
  let tagAdded = 0
  let noteAdded = 0

  const nbMap = new Map()
  nbMap.set(INBOX_ID, INBOX_ID)
  const importedNbs = Array.isArray(payload.notebooks) ? payload.notebooks : []
  for (const raw of importedNbs) {
    if (!raw || typeof raw !== 'object') continue
    const oldId = String(raw.id || '')
    const nm = cleanName(raw.name)
    if (!nm) continue
    if (oldId === INBOX_ID) {
      nbMap.set(oldId, INBOX_ID)
      continue
    }
    let local = state.notebooks.find((nb) => nb.name.trim().toLowerCase() === nm.toLowerCase())
    if (!local) {
      local = { id: newId('nb'), name: nm.slice(0, 40), color: validHex(raw.color) || NOTE_COLORS[state.notebooks.length % NOTE_COLORS.length] }
      state.notebooks.push(local)
      nbAdded++
    }
    if (oldId) nbMap.set(oldId, local.id)
  }

  const tagMap = new Map()
  const importedTags = Array.isArray(payload.tags) ? payload.tags : []
  for (const raw of importedTags) {
    if (!raw || typeof raw !== 'object') continue
    const oldId = String(raw.id || '')
    const nm = cleanName(raw.name)
    if (!nm) continue
    let local = findTagByName(nm)
    if (!local) {
      local = { id: newId('tag'), name: nm.slice(0, 40), color: validHex(raw.color) || NOTE_COLORS[(state.tags.length + 3) % NOTE_COLORS.length] }
      state.tags.push(local)
      tagAdded++
    }
    if (oldId) tagMap.set(oldId, local.id)
  }

  const assetMap = new Map()
  const importedAssets = Array.isArray(payload.assets) ? payload.assets : []
  const assetJobs = []
  for (const raw of importedAssets) {
    if (!raw || typeof raw !== 'object' || !raw.id || !raw.dataUrl) continue
    const newAssetId = newId('asset')
    const item = {
      id: newAssetId,
      name: String(raw.name || 'image'),
      type: String(raw.type || 'image/png'),
      size: Number(raw.size) || Math.round(String(raw.dataUrl).length * 0.75),
      createdAt: Number(raw.createdAt) || now,
      dataUrl: String(raw.dataUrl)
    }
    assetMap.set(String(raw.id), newAssetId)
    assetJobs.push(
      putNotesAsset(newAssetId, item)
        .then(() => { assets[newAssetId] = item })
        .catch(() => { /* 单张图片写入失败则跳过 */ })
    )
  }

  for (const raw of payload.notes) {
    if (!raw || typeof raw !== 'object') continue
    const oldNb = String(raw.notebookId || INBOX_ID)
    let nbId = nbMap.get(oldNb) || (getNotebook(oldNb) ? oldNb : INBOX_ID)
    if (!getNotebook(nbId)) nbId = INBOX_ID
    const tagIds = (Array.isArray(raw.tags) ? raw.tags : [])
      .map((t) => tagMap.get(String(t)) || (getTag(String(t)) ? String(t) : null))
      .filter(Boolean)
    let content = String(raw.content ?? '')
    content = content.replace(/asset:([A-Za-z0-9_-]+)/g, (m, old) => {
      const mapped = assetMap.get(old)
      return mapped ? `asset:${mapped}` : m
    })
    const createdAt = Number(raw.createdAt) || now
    const updatedAt = Number(raw.updatedAt) || createdAt
    state.notes.unshift({
      id: newId('note'),
      title: String(raw.title ?? ''),
      content,
      notebookId: nbId,
      tags: [...new Set(tagIds)],
      starred: !!raw.starred,
      pinned: !!raw.pinned,
      trashed: !!raw.trashed,
      deletedAt: Number(raw.deletedAt) || 0,
      createdAt,
      updatedAt
    })
    noteAdded++
  }

  persistNow()
  return Promise.all(assetJobs).then(() => ({ notes: noteAdded, notebooks: nbAdded, tags: tagAdded }))
}

export function importMarkdownNote(filename, text) {
  const now = Date.now()
  const base = cleanName(String(filename || '').replace(/\.[^.]+$/, '')) || tt('notes.untitled')
  const nbId = getNotebook(INBOX_ID) ? INBOX_ID : (state.notebooks[0]?.id || INBOX_ID)
  const note = {
    id: newId('note'),
    title: base.slice(0, 120),
    content: String(text ?? ''),
    notebookId: nbId,
    tags: [],
    starred: false,
    pinned: false,
    trashed: false,
    deletedAt: 0,
    createdAt: now,
    updatedAt: now
  }
  state.notes.unshift(note)
  state.settings.filter = { type: 'all' }
  state.settings.selectedId = note.id
  persistNow()
  return note
}
