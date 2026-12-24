<template>
  <main class="notes-editor">
    <template v-if="note">
      <div class="notes-ed-head">
        <input
          ref="titleInput"
          v-model="title"
          class="notes-title-input"
          :placeholder="tt('notes.editor.titlePh')"
          :disabled="note.trashed"
          spellcheck="false"
          @keydown.enter.prevent="focusBody"
        />
        <div class="notes-ed-actions">
          <button
            type="button"
            class="notes-icon-btn"
            :class="{ on: note.starred }"
            :disabled="note.trashed"
            :title="note.starred ? tt('notes.actions.unstar') : tt('notes.actions.star')"
            @click="onToggleStar"
          >
            <el-icon><component :is="note.starred ? StarFilled : Star" /></el-icon>
          </button>
          <button
            type="button"
            class="notes-icon-btn"
            :class="{ on: note.pinned && !note.trashed }"
            :disabled="note.trashed"
            :title="note.pinned ? tt('notes.actions.unpin') : tt('notes.actions.pin')"
            @click="onTogglePin"
          >
            <el-icon><Top /></el-icon>
          </button>
          <el-dropdown trigger="click" placement="bottom-end" @command="onExport">
            <button type="button" class="notes-icon-btn" :title="tt('notes.export')">
              <el-icon><Download /></el-icon>
            </button>
            <template #dropdown>
              <el-dropdown-menu>
                <el-dropdown-item command="md">{{ tt('notes.actions.exportMd') }}</el-dropdown-item>
                <el-dropdown-item command="html">{{ tt('notes.actions.exportHtml') }}</el-dropdown-item>
                <el-dropdown-item command="txt">{{ tt('notes.actions.exportTxt') }}</el-dropdown-item>
              </el-dropdown-menu>
            </template>
          </el-dropdown>
          <el-dropdown trigger="click" placement="bottom-end" @command="onMore">
            <button type="button" class="notes-icon-btn" :title="tt('notes.actions.more')">
              <el-icon><MoreFilled /></el-icon>
            </button>
            <template #dropdown>
              <el-dropdown-menu>
                <template v-if="!note.trashed">
                  <el-dropdown-item command="copy-md">
                    <el-icon><CopyDocument /></el-icon>{{ tt('notes.actions.copyMd') }}
                  </el-dropdown-item>
                  <el-dropdown-item command="duplicate">
                    <el-icon><DocumentCopy /></el-icon>{{ tt('notes.actions.duplicate') }}
                  </el-dropdown-item>
                  <el-dropdown-item command="trash" divided>
                    <el-icon><Delete /></el-icon>{{ tt('notes.actions.trash') }}
                  </el-dropdown-item>
                </template>
                <template v-else>
                  <el-dropdown-item command="restore">
                    <el-icon><RefreshLeft /></el-icon>{{ tt('notes.actions.restore') }}
                  </el-dropdown-item>
                  <el-dropdown-item command="delete-forever" divided>
                    <el-icon><Delete /></el-icon>{{ tt('notes.actions.deleteForever') }}
                  </el-dropdown-item>
                </template>
              </el-dropdown-menu>
            </template>
          </el-dropdown>
        </div>
      </div>

      <div class="notes-meta">
        <el-select
          v-model="notebookModel"
          size="small"
          class="notes-nb-select"
          :disabled="note.trashed"
          :placeholder="tt('notes.editor.notebook')"
        >
          <el-option
            v-for="nb in state.notebooks"
            :key="nb.id"
            :label="nb.name"
            :value="nb.id"
          />
        </el-select>
        <span class="notes-save" :class="sync.status" :title="sync.error || ''">
          {{ saveLabel }}
        </span>
        <span class="notes-meta-spacer"></span>
        <span class="notes-stats">
          {{ tt('notes.editor.words', { n: wordCount }) }} ·
          {{ tt('notes.editor.chars', { n: charCount }) }} ·
          {{ tt('notes.editor.lines', { n: lineCount }) }}
        </span>
      </div>

      <div class="notes-tags-row">
        <button
          v-for="tid in note.tags"
          :key="tid"
          type="button"
          class="notes-tag-chip"
          :style="tagChipStyle(tid)"
          :disabled="note.trashed"
          :title="tt('notes.editor.removeTag')"
          @click="removeTag(tid)"
        >
          <span>{{ tagName(tid) }}</span>
          <el-icon><Close /></el-icon>
        </button>

        <el-popover
          v-model:visible="tagPop"
          trigger="click"
          placement="bottom-start"
          :width="238"
          popper-class="notes-tag-pop"
          :disabled="note.trashed"
        >
          <template #reference>
            <button type="button" class="notes-add-tag" :disabled="note.trashed">
              <el-icon><Plus /></el-icon>
              <span>{{ tt('notes.editor.addTag') }}</span>
            </button>
          </template>
          <div class="notes-tag-pop-body">
            <el-input
              v-model="tagQuery"
              size="small"
              :placeholder="tt('notes.editor.tagInputPh')"
              @keydown.enter.prevent="createAndAddTag"
            />
            <div class="notes-tag-pop-list">
              <button
                v-for="tg in tagCandidates"
                :key="tg.id"
                type="button"
                class="notes-tag-opt"
                :class="{ on: note.tags.includes(tg.id) }"
                @click="toggleTag(tg.id)"
              >
                <span class="notes-tag-opt-dot" :style="{ background: tg.color }"></span>
                <span class="notes-tag-opt-name">{{ tg.name }}</span>
                <el-icon v-if="note.tags.includes(tg.id)" class="notes-tag-opt-check"><Select /></el-icon>
              </button>
              <div v-if="!tagCandidates.length && !canCreateTag" class="notes-tag-pop-empty">
                {{ tt('notes.editor.tagPickerEmpty') }}
              </div>
            </div>
            <button v-if="canCreateTag" type="button" class="notes-tag-create" @click="createAndAddTag">
              <el-icon><Plus /></el-icon>
              <span>{{ tt('notes.editor.createTag', { name: tagQuery.trim() }) }}</span>
            </button>
          </div>
        </el-popover>
      </div>

      <div v-if="note.trashed" class="notes-trash-banner">
        <el-icon><Warning /></el-icon>
        <span>{{ tt('notes.editor.trashedHint') }}</span>
        <button type="button" class="notes-link-btn" @click="onRestore">{{ tt('notes.editor.restore') }}</button>
      </div>

      <div class="notes-toolbar" :class="{ 'is-disabled': note.trashed || viewMode === 'preview' }">
        <template v-for="(b, i) in FMT_BUTTONS" :key="i">
          <span v-if="b.sep" class="ntb-sep"></span>
          <button
            v-else
            type="button"
            class="ntb"
            :class="b.cls"
            :disabled="note.trashed || viewMode === 'preview'"
            :title="tt(b.key)"
            @mousedown.prevent
            @click="applyFormat(b.kind)"
          >{{ b.label }}</button>
        </template>
        <span class="ntb-sep"></span>
        <button
          type="button"
          class="ntb"
          :disabled="note.trashed || viewMode === 'preview'"
          :title="tt('notes.toolbar.link')"
          @mousedown.prevent
          @click="applyFormat('link')"
        ><el-icon><Link /></el-icon></button>
        <button
          type="button"
          class="ntb"
          :disabled="note.trashed || viewMode === 'preview'"
          :title="tt('notes.toolbar.image')"
          @mousedown.prevent
          @click="pickImage"
        ><el-icon><Picture /></el-icon></button>
        <input
          ref="imgInput"
          type="file"
          accept="image/*"
          class="notes-file-input"
          @change="onImagePicked"
        />
        <div class="notes-mode-tabs">
          <button
            v-for="m in MODES"
            :key="m.id"
            type="button"
            class="notes-mode-tab"
            :class="{ active: viewMode === m.id }"
            @click="setViewMode(m.id)"
          >{{ tt(m.key) }}</button>
        </div>
      </div>

      <div class="notes-ed-body" :class="'mode-' + viewMode">
        <div v-if="viewMode === 'preview'" class="notes-preview-wrap">
          <div v-if="content.trim()" class="notes-preview md-scope" v-html="previewHtml"></div>
          <div v-else class="notes-preview md-scope notes-preview-empty">{{ tt('notes.editor.noPreview') }}</div>
        </div>
        <template v-else>
          <textarea
            ref="ta"
            v-model="content"
            class="notes-textarea"
            :readonly="note.trashed"
            :placeholder="tt('notes.editor.placeholder')"
            spellcheck="false"
            @keydown="onEditorKeydown"
            @paste="onPaste"
            @drop="onDrop"
            @dragover.prevent
            @keyup="rememberSel"
            @click="rememberSel"
            @select="rememberSel"
            @blur="rememberSel"
            @input="rememberSel"
          ></textarea>
          <div v-if="viewMode === 'split'" class="notes-preview-split md-scope">
            <div v-if="content.trim()" v-html="previewHtml"></div>
            <div v-else class="notes-preview-empty">{{ tt('notes.editor.noPreview') }}</div>
          </div>
        </template>
      </div>

      <div class="notes-ed-foot">
        <span>{{ tt('notes.editor.created', { time: fmtDateTime(note.createdAt) }) }}</span>
        <span>{{ tt('notes.editor.updated', { time: fmtDateTime(note.updatedAt) }) }}</span>
        <span class="notes-meta-spacer"></span>
        <span class="notes-foot-hint">{{ tt('notes.editor.autosaveHint') }}</span>
      </div>
    </template>

    <div v-else class="notes-editor-empty">
      <div class="notes-empty-hero">
        <el-icon><Notebook /></el-icon>
      </div>
      <div class="notes-editor-empty-title">{{ tt('notes.empty.title') }}</div>
      <p class="notes-editor-empty-desc">{{ tt('notes.empty.desc') }}</p>
      <div class="notes-shortcuts">
        <div class="notes-shortcuts-title">{{ tt('notes.empty.shortcuts') }}</div>
        <div class="notes-shortcut-row">
          <span>{{ tt('notes.empty.scNew') }}</span><kbd>Ctrl + N</kbd>
        </div>
        <div class="notes-shortcut-row">
          <span>{{ tt('notes.empty.scSearch') }}</span><kbd>Ctrl + F</kbd>
        </div>
        <div class="notes-shortcut-row">
          <span>{{ tt('notes.empty.scSave') }}</span><kbd>Ctrl + S</kbd>
        </div>
        <div class="notes-shortcut-row">
          <span>{{ tt('notes.empty.scBold') }}</span><kbd>Ctrl + B</kbd>
        </div>
        <div class="notes-shortcut-row">
          <span>{{ tt('notes.empty.scLink') }}</span><kbd>Ctrl + K</kbd>
        </div>
      </div>
      <button type="button" class="notes-cta-btn" @click="createNote()">
        <el-icon><Plus /></el-icon>
        <span>{{ tt('notes.newNote') }}</span>
      </button>
    </div>
  </main>
</template>

<script setup>
import { computed, nextTick, ref, watch } from 'vue'
import { ElMessage, ElMessageBox } from 'element-plus'
import {
  Star, StarFilled, Top, Download, MoreFilled, Close, Plus, Link, Picture,
  Warning, RefreshLeft, Delete, CopyDocument, DocumentCopy, Select, Notebook
} from '@element-plus/icons-vue'
import { tt } from './notesText'
import {
  state, sync, assets, ui, getNote, getNotebook, tagName, tagColor, withAlpha,
  patchNote, toggleStar, togglePin, trashNote, restoreNote, deleteNoteForever,
  duplicateNote, addNoteTag, removeNoteTag, toggleNoteTag, ensureTag, saveImageFile,
  setViewMode, createNote
} from './store'
import { renderMarkdown, countWords } from './markdown'
import { exportNote, copyNoteMarkdown } from './notesExport'

const MODES = [
  { id: 'edit', key: 'notes.editor.modeEdit' },
  { id: 'split', key: 'notes.editor.modeSplit' },
  { id: 'preview', key: 'notes.editor.modePreview' }
]

const FMT_BUTTONS = [
  { kind: 'h1', label: 'H1', key: 'notes.toolbar.h1', cls: 'fmt-h' },
  { kind: 'h2', label: 'H2', key: 'notes.toolbar.h2', cls: 'fmt-h' },
  { kind: 'h3', label: 'H3', key: 'notes.toolbar.h3', cls: 'fmt-h' },
  { sep: true },
  { kind: 'bold', label: 'B', key: 'notes.toolbar.bold', cls: 'fmt-bold' },
  { kind: 'italic', label: 'I', key: 'notes.toolbar.italic', cls: 'fmt-italic' },
  { kind: 'strike', label: 'S', key: 'notes.toolbar.strike', cls: 'fmt-strike' },
  { kind: 'code', label: '</>', key: 'notes.toolbar.code', cls: 'fmt-code' },
  { sep: true },
  { kind: 'quote', label: '“”', key: 'notes.toolbar.quote', cls: '' },
  { kind: 'ul', label: '•', key: 'notes.toolbar.ul', cls: 'fmt-bullet' },
  { kind: 'ol', label: '1.', key: 'notes.toolbar.ol', cls: '' },
  { kind: 'todo', label: '☑', key: 'notes.toolbar.todo', cls: '' },
  { sep: true },
  { kind: 'codeblock', label: '{}', key: 'notes.toolbar.codeblock', cls: 'fmt-code' },
  { kind: 'table', label: '田', key: 'notes.toolbar.table', cls: '' },
  { kind: 'hr', label: '—', key: 'notes.toolbar.hr', cls: '' }
]

const titleInput = ref(null)
const ta = ref(null)
const imgInput = ref(null)
const selRef = ref(null)
const tagPop = ref(false)
const tagQuery = ref('')

const note = computed(() => getNote(state.settings.selectedId))

const title = computed({
  get: () => (note.value ? note.value.title : ''),
  set: (v) => { if (note.value) patchNote(note.value.id, { title: v }) }
})

const content = computed({
  get: () => (note.value ? note.value.content : ''),
  set: (v) => { if (note.value) patchNote(note.value.id, { content: v }) }
})

const notebookModel = computed({
  get: () => (note.value ? note.value.notebookId : ''),
  set: (v) => {
    if (note.value && getNotebook(v)) {
      patchNote(note.value.id, { notebookId: v }, { touch: false, immediate: true })
    }
  }
})

const viewMode = computed(() => state.settings.viewMode || 'edit')

const previewHtml = computed(() => {
  const n = note.value
  if (!n) return ''
  return renderMarkdown(n.content || '', {
    resolveAsset: (id) => (assets[id] && assets[id].dataUrl) || '',
    missingLabel: tt('notes.imageAlt')
  })
})

const wordCount = computed(() => countWords(content.value))
const charCount = computed(() => content.value.length)
const lineCount = computed(() => (content.value ? content.value.split('\n').length : 0))

const saveLabel = computed(() => {
  if (sync.status === 'error') return tt('notes.editor.saveError')
  if (sync.status === 'saving') return tt('notes.editor.saving')
  return tt('notes.editor.saved')
})

const tagCandidates = computed(() => {
  const q = tagQuery.value.trim().toLowerCase()
  const list = q ? state.tags.filter((t) => t.name.toLowerCase().includes(q)) : state.tags
  return [...list].sort((a, b) => a.name.localeCompare(b.name))
})

const canCreateTag = computed(() => {
  const q = tagQuery.value.trim()
  if (!q) return false
  return !state.tags.some((t) => t.name.trim().toLowerCase() === q.toLowerCase())
})

const tagChipStyle = (tid) => {
  const c = tagColor(tid)
  return { color: c, background: withAlpha(c, 0.14), borderColor: withAlpha(c, 0.38) }
}

watch(() => state.settings.selectedId, () => {
  tagPop.value = false
  tagQuery.value = ''
  selRef.value = null
  nextTick(() => { if (ta.value) ta.value.scrollTop = 0 })
})

watch(() => ui.focusTitleTick, () => {
  nextTick(() => {
    const el = titleInput.value
    if (el) {
      el.focus()
      if (el.select) el.select()
    }
  })
})

function focusBody() {
  if (ta.value) ta.value.focus()
}

function fmtDateTime(ms) {
  if (!ms) return ''
  const d = new Date(ms)
  const p = (v) => String(v).padStart(2, '0')
  return `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())} ${p(d.getHours())}:${p(d.getMinutes())}`
}

function onToggleStar() {
  if (!note.value || note.value.trashed) return
  toggleStar(note.value.id)
}

function onTogglePin() {
  if (!note.value || note.value.trashed) return
  togglePin(note.value.id)
}

function onRestore() {
  if (!note.value) return
  restoreNote(note.value.id)
  ElMessage.success(tt('notes.restoreDone'))
}

function pickImage() {
  if (!note.value || note.value.trashed) return
  if (imgInput.value) {
    imgInput.value.value = ''
    imgInput.value.click()
  }
}

function onExport(cmd) {
  if (!note.value) return
  try {
    exportNote(note.value, cmd)
    ElMessage.success(tt('notes.exportDone'))
  } catch (e) {
    ElMessage.error(tt('notes.exportFailed', { detail: String((e && e.message) || e) }))
  }
}

async function onMore(cmd) {
  const n = note.value
  if (!n) return
  if (cmd === 'copy-md') {
    const ok = await copyNoteMarkdown(n)
    if (ok) ElMessage.success(tt('notes.copied'))
    else ElMessage.error(tt('notes.copyFailed'))
    return
  }
  if (cmd === 'duplicate') {
    duplicateNote(n.id)
    ElMessage.success(tt('notes.duplicateDone'))
    return
  }
  if (cmd === 'restore') {
    restoreNote(n.id)
    ElMessage.success(tt('notes.restoreDone'))
    return
  }
  if (cmd === 'trash') {
    trashNote(n.id)
    ElMessage.success(tt('notes.trashDone'))
    return
  }
  if (cmd === 'delete-forever') {
    ElMessageBox.confirm(
      tt('notes.deleteForeverConfirm', { title: n.title || tt('notes.untitled') }),
      tt('notes.actions.deleteForever'),
      { type: 'warning', confirmButtonText: tt('notes.delete'), cancelButtonText: tt('notes.cancel') }
    ).then(() => {
      deleteNoteForever(n.id)
      ElMessage.success(tt('notes.deleteForeverDone'))
    }).catch(() => {})
  }
}

/* ------------------------------ 标签 ------------------------------ */

function toggleTag(tid) {
  if (note.value) toggleNoteTag(note.value.id, tid)
}

function removeTag(tid) {
  if (note.value) removeNoteTag(note.value.id, tid)
}

function createAndAddTag() {
  if (!note.value || note.value.trashed) return
  const q = tagQuery.value.trim()
  if (!q) return
  const res = ensureTag(q)
  if (res.error) {
    ElMessage.warning(res.error)
    return
  }
  addNoteTag(note.value.id, res.tag.id)
  tagQuery.value = ''
}

/* ------------------------------ 编辑器选区与格式 ------------------------------ */

function rememberSel() {
  const el = ta.value
  if (!el) return
  selRef.value = { start: el.selectionStart, end: el.selectionEnd }
}

function getSel() {
  const el = ta.value
  if (el && document.activeElement === el) {
    return { start: el.selectionStart, end: el.selectionEnd }
  }
  if (el && selRef.value) return { ...selRef.value }
  const len = content.value.length
  return { start: len, end: len }
}

function applyEdit(start, end, text, selStartRel, selEndRel) {
  const v = content.value
  content.value = v.slice(0, start) + text + v.slice(end)
  nextTick(() => {
    const el = ta.value
    if (!el) return
    el.focus()
    const s = Math.min(content.value.length, start + (selStartRel == null ? text.length : selStartRel))
    const e = Math.min(content.value.length, start + (selEndRel == null ? (selStartRel == null ? text.length : selStartRel) : selEndRel))
    try { el.setSelectionRange(s, e) } catch { /* 忽略 */ }
    rememberSel()
  })
}

function wrapInline(before, after, phKey) {
  const n = note.value
  if (!n || n.trashed) return
  const { start, end } = getSel()
  const v = content.value
  const sel = v.slice(start, end)
  if (sel) {
    if (
      start >= before.length &&
      v.slice(start - before.length, start) === before &&
      v.slice(end, end + after.length) === after
    ) {
      const s0 = start - before.length
      const e0 = end + after.length
      applyEdit(s0, e0, sel, 0, sel.length)
      return
    }
    applyEdit(start, end, before + sel + after, before.length, before.length + sel.length)
  } else {
    const ph = tt(phKey)
    applyEdit(start, end, before + ph + after, before.length, before.length + ph.length)
  }
}

function lineRangeOf(v, start, end) {
  const ls = v.lastIndexOf('\n', start - 1) + 1
  const effEnd = end > start && v[end - 1] === '\n' ? end - 1 : end
  let le = v.indexOf('\n', effEnd)
  if (le === -1) le = v.length
  return { ls, le }
}

function applyLinePrefix(kind) {
  const n = note.value
  if (!n || n.trashed) return
  const v = content.value
  const { start, end } = getSel()
  const { ls, le } = lineRangeOf(v, start, end)
  const block = v.slice(ls, le)
  const lines = block.split('\n')
  let nextLines
  const HEAD_PREFIX = /^(#{1,6})\s+/
  if (kind === 'h1' || kind === 'h2' || kind === 'h3') {
    const hashes = kind === 'h1' ? '#' : kind === 'h2' ? '##' : '###'
    const allSame = lines.every((l) => l.startsWith(`${hashes} `))
    nextLines = lines.map((l) => {
      const stripped = l.replace(HEAD_PREFIX, '')
      return allSame ? stripped : `${hashes} ${stripped}`
    })
  } else if (kind === 'quote') {
    const all = lines.every((l) => /^>\s?/.test(l))
    nextLines = lines.map((l) => (all ? l.replace(/^>\s?/, '') : `> ${l.replace(/^>\s?/, '')}`))
  } else if (kind === 'ul') {
    const all = lines.every((l) => /^[-*+]\s+/.test(l))
    nextLines = lines.map((l) => {
      const body = l.replace(/^[-*+]\s+(\[[ xX]\]\s+)?/, '')
      return all ? body : `- ${body}`
    })
  } else if (kind === 'ol') {
    const all = lines.every((l) => /^\d+[.)]\s+/.test(l))
    nextLines = lines.map((l, idx) => {
      const body = l.replace(/^\d+[.)]\s+/, '')
      return all ? body : `${idx + 1}. ${body}`
    })
  } else if (kind === 'todo') {
    const all = lines.every((l) => /^[-*+]\s+\[[ xX]\]\s+/.test(l))
    nextLines = lines.map((l) => {
      const body = l.replace(/^[-*+]\s+(\[[ xX]\]\s+)?/, '')
      return all ? body : `- [ ] ${body}`
    })
  } else {
    return
  }
  const nextBlock = nextLines.join('\n')
  applyEdit(ls, le, nextBlock, nextBlock.length, nextBlock.length)
}

function insertLink() {
  const { start, end } = getSel()
  const v = content.value
  const sel = v.slice(start, end)
  if (sel) {
    const snippet = `[${sel}](https://)`
    applyEdit(start, end, snippet, sel.length + 3, sel.length + 11)
  } else {
    const ph = tt('notes.ph.link')
    const snippet = `[${ph}](https://)`
    applyEdit(start, end, snippet, 1, 1 + ph.length)
  }
}

function insertStandalone(snippet, caretPos) {
  const v = content.value
  const { start, end } = getSel()
  const before = v.slice(0, start)
  const after = v.slice(end)
  const lead = before && !before.endsWith('\n') ? '\n\n' : ''
  const trail = after.length ? (after.startsWith('\n') ? '\n' : '\n\n') : ''
  const full = lead + snippet + trail
  const pos = lead.length + (caretPos == null ? snippet.length : caretPos)
  applyEdit(start, end, full, pos, pos)
}

function insertCodeBlock() {
  const v = content.value
  const { start, end } = getSel()
  const sel = v.slice(start, end)
  const hasSel = end > start
  const body = sel || tt('notes.ph.codeblock')
  const snippet = `\`\`\`\n${body}\n\`\`\``
  const before = v.slice(0, start)
  const after = v.slice(end)
  const lead = before && !before.endsWith('\n') ? '\n\n' : ''
  const trail = after.length ? (after.startsWith('\n') ? '\n' : '\n\n') : ''
  const full = lead + snippet + trail
  const bodyStart = lead.length + 4
  if (hasSel) {
    const pos = lead.length + snippet.length
    applyEdit(start, end, full, pos, pos)
  } else {
    applyEdit(start, end, full, bodyStart, bodyStart + body.length)
  }
}

function insertTable() {
  const h = tt('notes.ph.tableHead')
  const c = tt('notes.ph.tableCell')
  const snippet = `| ${h} 1 | ${h} 2 | ${h} 3 |\n| --- | --- | --- |\n| ${c} | ${c} | ${c} |`
  insertStandalone(snippet)
}

function applyFormat(kind) {
  const n = note.value
  if (!n || n.trashed || viewMode.value === 'preview') return
  if (kind === 'bold') return wrapInline('**', '**', 'notes.ph.bold')
  if (kind === 'italic') return wrapInline('*', '*', 'notes.ph.italic')
  if (kind === 'strike') return wrapInline('~~', '~~', 'notes.ph.strike')
  if (kind === 'code') return wrapInline('`', '`', 'notes.ph.code')
  if (kind === 'link') return insertLink()
  if (kind === 'codeblock') return insertCodeBlock()
  if (kind === 'table') return insertTable()
  if (kind === 'hr') return insertStandalone('---')
  if (kind === 'h1' || kind === 'h2' || kind === 'h3' || kind === 'quote' || kind === 'ul' || kind === 'ol' || kind === 'todo') {
    return applyLinePrefix(kind)
  }
}

function onEditorKeydown(e) {
  if (!note.value || note.value.trashed) return
  if (e.isComposing) return
  if (e.key === 'Tab' && !e.ctrlKey && !e.metaKey && !e.altKey) {
    e.preventDefault()
    const { start, end } = getSel()
    applyEdit(start, end, '  ', 2, 2)
    return
  }
  const mod = e.ctrlKey || e.metaKey
  if (!mod || e.altKey || e.shiftKey) return
  const k = e.key.toLowerCase()
  if (k === 'b') {
    e.preventDefault()
    applyFormat('bold')
  } else if (k === 'i') {
    e.preventDefault()
    applyFormat('italic')
  } else if (k === 'k') {
    e.preventDefault()
    applyFormat('link')
  }
}

/* ------------------------------ 图片插入 ------------------------------ */

async function insertImageFile(file) {
  const n = note.value
  if (!n || n.trashed) return
  try {
    const { id, name } = await saveImageFile(file)
    if (!note.value || note.value.id !== n.id) return
    const alt = String(name || tt('notes.imageAlt'))
      .replace(/\.[^.]+$/, '')
      .replace(/[\[\]]/g, '')
      .trim() || tt('notes.imageAlt')
    const snippet = `![${alt}](asset:${id})`
    const v = content.value
    let start = v.length
    let end = v.length
    if (selRef.value) {
      start = Math.min(v.length, selRef.value.start)
      end = Math.min(v.length, selRef.value.end)
    }
    const before = v.slice(0, start)
    const after = v.slice(end)
    const lead = before && !before.endsWith('\n') ? '\n' : ''
    const trail = '\n'
    const full = lead + snippet + trail
    const pos = lead.length + snippet.length + 1
    applyEdit(start, end, full, pos, pos)
    ElMessage.success(tt('notes.imageAdded'))
  } catch (e) {
    ElMessage.error(String((e && e.message) || e))
  }
}

async function onImagePicked(e) {
  const file = e.target.files && e.target.files[0]
  if (file) await insertImageFile(file)
  e.target.value = ''
}

async function onPaste(e) {
  const n = note.value
  if (!n || n.trashed) return
  const items = e.clipboardData && e.clipboardData.items
  if (!items) return
  for (let i = 0; i < items.length; i++) {
    const it = items[i]
    if (it.kind === 'file' && /^image\//i.test(it.type)) {
      const file = it.getAsFile()
      if (file) {
        e.preventDefault()
        await insertImageFile(file)
        return
      }
    }
  }
}

async function onDrop(e) {
  const n = note.value
  if (!n || n.trashed) return
  const files = e.dataTransfer && e.dataTransfer.files
  if (!files || !files.length) return
  const images = []
  for (let i = 0; i < files.length; i++) {
    const f = files[i]
    if (/^image\//i.test(f.type) || /\.(png|jpe?g|gif|webp|bmp|svg)$/i.test(f.name || '')) images.push(f)
  }
  if (!images.length) return
  e.preventDefault()
  for (const f of images) await insertImageFile(f)
}
</script>
