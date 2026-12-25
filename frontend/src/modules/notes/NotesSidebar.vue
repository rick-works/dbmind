<template>
  <aside class="notes-side" :style="{ width: state.settings.sideWidth + 'px' }">
    <div class="notes-side-top">
      <button type="button" class="notes-new-btn" @click="onNewNote">
        <el-icon><EditPen /></el-icon>
        <span>{{ tt('notes.newNote') }}</span>
        <kbd>Ctrl N</kbd>
      </button>
      <button
        type="button"
        class="notes-side-collapse"
        :title="$t('plat.collapseSide')"
        @click="setSideHidden(true)"
      >
        <el-icon><Fold /></el-icon>
      </button>
    </div>

    <div class="notes-side-scroll">
      <nav class="notes-nav">
        <button
          type="button"
          class="notes-nav-item"
          :class="{ active: isActive('all') }"
          @click="setFilter({ type: 'all' })"
        >
          <el-icon><Files /></el-icon>
          <span class="notes-row-name">{{ tt('notes.allNotes') }}</span>
          <span class="notes-row-count">{{ counts.all }}</span>
        </button>
        <button
          type="button"
          class="notes-nav-item"
          :class="{ active: isActive('starred') }"
          @click="setFilter({ type: 'starred' })"
        >
          <el-icon><Star /></el-icon>
          <span class="notes-row-name">{{ tt('notes.starred') }}</span>
          <span class="notes-row-count">{{ counts.starred }}</span>
        </button>
        <button
          type="button"
          class="notes-nav-item"
          :class="{ active: isActive('trash') }"
          @click="setFilter({ type: 'trash' })"
        >
          <el-icon><Delete /></el-icon>
          <span class="notes-row-name">{{ tt('notes.trash') }}</span>
          <span class="notes-row-count">{{ counts.trash }}</span>
        </button>
      </nav>

      <section class="notes-sec">
        <div class="notes-sec-head">
          <span>{{ tt('notes.notebooks') }}</span>
          <span class="notes-sec-line"></span>
          <button
            type="button"
            class="notes-sec-add"
            :title="tt('notes.newNotebook')"
            @click="openCreate('notebook')"
          >
            <el-icon><Plus /></el-icon>
          </button>
        </div>
        <div class="notes-sec-list">
          <button
            v-for="nb in state.notebooks"
            :key="nb.id"
            type="button"
            class="notes-row"
            :class="{ active: isActive('notebook', nb.id) }"
            :title="nb.name"
            @click="setFilter({ type: 'notebook', id: nb.id })"
          >
            <span class="notes-row-dot" :style="{ background: nb.color }"></span>
            <span class="notes-row-name">{{ nb.name }}</span>
            <span class="notes-row-count">{{ counts.nb[nb.id] || 0 }}</span>
            <span class="notes-row-actions">
              <span
                class="notes-mini-act"
                role="button"
                :title="tt('notes.rename')"
                @click.stop="openRename('notebook', nb)"
              ><el-icon><Edit /></el-icon></span>
              <span
                v-if="nb.id !== INBOX_ID"
                class="notes-mini-act danger"
                role="button"
                :title="tt('notes.delete')"
                @click.stop="askDeleteNotebook(nb)"
              ><el-icon><Delete /></el-icon></span>
            </span>
          </button>
        </div>
      </section>

      <section class="notes-sec">
        <div class="notes-sec-head">
          <span>{{ tt('notes.tags') }}</span>
          <span class="notes-sec-line"></span>
          <button
            type="button"
            class="notes-sec-add"
            :title="tt('notes.newTag')"
            @click="openCreate('tag')"
          >
            <el-icon><Plus /></el-icon>
          </button>
        </div>
        <div v-if="state.tags.length" class="notes-sec-list">
          <button
            v-for="tg in state.tags"
            :key="tg.id"
            type="button"
            class="notes-row notes-tag-row"
            :class="{ active: isActive('tag', tg.id) }"
            :title="tg.name"
            @click="setFilter({ type: 'tag', id: tg.id })"
          >
            <el-icon class="notes-row-tag-ic" :style="{ color: tg.color }"><PriceTag /></el-icon>
            <span class="notes-row-name">{{ tg.name }}</span>
            <span class="notes-row-count">{{ counts.tg[tg.id] || 0 }}</span>
            <span class="notes-row-actions">
              <span
                class="notes-mini-act"
                role="button"
                :title="tt('notes.rename')"
                @click.stop="openRename('tag', tg)"
              ><el-icon><Edit /></el-icon></span>
              <span
                class="notes-mini-act danger"
                role="button"
                :title="tt('notes.delete')"
                @click.stop="askDeleteTag(tg)"
              ><el-icon><Delete /></el-icon></span>
            </span>
          </button>
        </div>
        <div v-else class="notes-sec-empty">{{ tt('notes.editor.tagPickerEmpty') }}</div>
      </section>
    </div>

    <div class="notes-side-foot">
      <el-dropdown trigger="click" placement="top-start" @command="onImportCmd">
        <button type="button" class="notes-foot-btn">
          <el-icon><Upload /></el-icon>
          <span>{{ tt('notes.import') }}</span>
        </button>
        <template #dropdown>
          <el-dropdown-menu>
            <el-dropdown-item command="json">
              <el-icon><Document /></el-icon>{{ tt('notes.importJson') }}
            </el-dropdown-item>
            <el-dropdown-item command="md">
              <el-icon><DocumentAdd /></el-icon>{{ tt('notes.importMd') }}
            </el-dropdown-item>
          </el-dropdown-menu>
        </template>
      </el-dropdown>
      <button type="button" class="notes-foot-btn" :title="tt('notes.exportAllJson')" @click="onExportAll">
        <el-icon><Download /></el-icon>
        <span>{{ tt('notes.export') }}</span>
      </button>
    </div>

    <input
      ref="fileInput"
      type="file"
      class="notes-file-input"
      :accept="importKind === 'json' ? '.json,application/json' : '.md,.markdown,.txt,text/markdown,text/plain'"
      @change="onFileChange"
    />

    <el-dialog
      v-model="dlg.open"
      :title="dlgTitle"
      width="360px"
      append-to-body
      :close-on-click-modal="false"
      @opened="focusDlgInput"
    >
      <div class="notes-dlg-body">
        <label class="notes-dlg-label">{{ dlg.kind === 'notebook' ? tt('notes.notebookName') : tt('notes.tagName') }}</label>
        <el-input
          ref="dlgInput"
          v-model="dlg.name"
          maxlength="40"
          :placeholder="tt('notes.namePh')"
          @keydown.enter.prevent="submitDlg"
        />
        <label class="notes-dlg-label">{{ tt('notes.notebookColor') }}</label>
        <div class="notes-color-row">
          <button
            v-for="c in NOTE_COLORS"
            :key="c"
            type="button"
            class="notes-color-dot"
            :class="{ active: dlg.color === c }"
            :style="{ background: c }"
            @click="dlg.color = c"
          ></button>
        </div>
      </div>
      <template #footer>
        <el-button size="small" @click="dlg.open = false">{{ tt('notes.cancel') }}</el-button>
        <el-button size="small" type="primary" @click="submitDlg">{{ tt('notes.confirm') }}</el-button>
      </template>
    </el-dialog>
  </aside>
</template>

<script setup>
import { computed, nextTick, reactive, ref } from 'vue'
import { ElMessage, ElMessageBox } from 'element-plus'
import {
  EditPen, Files, Star, Delete, Plus, Edit, PriceTag, Upload, Download, Document, DocumentAdd, Fold
} from '@element-plus/icons-vue'
import { tt } from './notesText'
import {
  state, INBOX_ID, NOTE_COLORS, createNote, setFilter, setSideHidden, notebookName,
  addNotebook, renameNotebook, deleteNotebook, addTag, renameTag, deleteTag
} from './store'
import { exportAllJson, importJsonText, importMarkdownText } from './notesExport'

const counts = computed(() => {
  const nb = {}
  const tg = {}
  let all = 0
  let starred = 0
  let trash = 0
  for (const n of state.notes) {
    if (n.trashed) { trash++; continue }
    all++
    if (n.starred) starred++
    nb[n.notebookId] = (nb[n.notebookId] || 0) + 1
    for (const tid of n.tags) tg[tid] = (tg[tid] || 0) + 1
  }
  return { all, starred, trash, nb, tg }
})

const isActive = (type, id) => {
  const f = state.settings.filter || { type: 'all' }
  return f.type === type && (id == null || f.id === id)
}

const onNewNote = () => { createNote() }

/* 新建 / 重命名对话框 */
const dlg = reactive({ open: false, kind: 'notebook', mode: 'create', id: '', name: '', color: NOTE_COLORS[0] })
const dlgInput = ref(null)
const dlgTitle = computed(() => {
  if (dlg.kind === 'notebook') return dlg.mode === 'create' ? tt('notes.newNotebook') : tt('notes.renameNotebook')
  return dlg.mode === 'create' ? tt('notes.newTag') : tt('notes.renameTag')
})
const focusDlgInput = () => { nextTick(() => { dlgInput.value && dlgInput.value.focus && dlgInput.value.focus() }) }

function openCreate(kind) {
  dlg.kind = kind
  dlg.mode = 'create'
  dlg.id = ''
  dlg.name = ''
  dlg.color = kind === 'notebook'
    ? NOTE_COLORS[state.notebooks.length % NOTE_COLORS.length]
    : NOTE_COLORS[(state.tags.length + 3) % NOTE_COLORS.length]
  dlg.open = true
}

function openRename(kind, item) {
  dlg.kind = kind
  dlg.mode = 'rename'
  dlg.id = item.id
  dlg.name = item.name
  dlg.color = item.color || NOTE_COLORS[0]
  dlg.open = true
}

function submitDlg() {
  let res
  if (dlg.kind === 'notebook') {
    res = dlg.mode === 'create' ? addNotebook(dlg.name, dlg.color) : renameNotebook(dlg.id, dlg.name, dlg.color)
  } else {
    res = dlg.mode === 'create' ? addTag(dlg.name, dlg.color) : renameTag(dlg.id, dlg.name, dlg.color)
  }
  if (res.error) {
    ElMessage.warning(res.error)
    return
  }
  const name = (dlg.kind === 'notebook' ? res.notebook : res.tag).name
  if (dlg.kind === 'notebook') {
    ElMessage.success(dlg.mode === 'create'
      ? tt('notes.notebookCreated', { name })
      : tt('notes.notebookRenamed', { name }))
  } else {
    ElMessage.success(dlg.mode === 'create'
      ? tt('notes.tagCreated', { name })
      : tt('notes.tagRenamed', { name }))
  }
  dlg.open = false
}

function askDeleteNotebook(nb) {
  if (nb.id === INBOX_ID) return
  ElMessageBox.confirm(
    tt('notes.deleteNotebookConfirm', { name: nb.name, fallback: notebookName(INBOX_ID) }),
    tt('notes.deleteNotebookAction'),
    { type: 'warning', confirmButtonText: tt('notes.delete'), cancelButtonText: tt('notes.cancel') }
  ).then(() => {
    deleteNotebook(nb.id)
    ElMessage.success(tt('notes.notebookDeleted', { name: nb.name }))
  }).catch(() => {})
}

function askDeleteTag(tg) {
  ElMessageBox.confirm(
    tt('notes.deleteTagConfirm', { name: tg.name }),
    tt('notes.deleteTagAction'),
    { type: 'warning', confirmButtonText: tt('notes.delete'), cancelButtonText: tt('notes.cancel') }
  ).then(() => {
    deleteTag(tg.id)
    ElMessage.success(tt('notes.tagDeleted', { name: tg.name }))
  }).catch(() => {})
}

/* 导入导出 */
const fileInput = ref(null)
const importKind = ref('json')

function onImportCmd(cmd) {
  importKind.value = cmd === 'md' ? 'md' : 'json'
  nextTick(() => {
    if (!fileInput.value) return
    fileInput.value.value = ''
    fileInput.value.click()
  })
}

async function onFileChange(e) {
  const file = e.target.files && e.target.files[0]
  if (!file) return
  try {
    const text = await file.text()
    if (importKind.value === 'json') {
      const r = await importJsonText(text)
      ElMessage.success(tt('notes.importDone', r))
    } else {
      const r = importMarkdownText(file.name, text)
      ElMessage.success(tt('notes.importMdDone', { title: r.title }))
    }
  } catch (err) {
    ElMessage.error(String((err && err.message) || err))
  }
  e.target.value = ''
}

function onExportAll() {
  try {
    exportAllJson()
    ElMessage.success(tt('notes.exportDone'))
  } catch (e) {
    ElMessage.error(tt('notes.exportFailed', { detail: String((e && e.message) || e) }))
  }
}

defineExpose({ openCreate })
</script>
