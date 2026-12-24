<template>
  <section class="notes-list" :style="{ width: state.settings.listWidth + 'px' }">
    <div class="notes-list-head">
      <div class="notes-list-search">
        <el-input
          ref="searchInput"
          v-model="ui.search"
          size="small"
          clearable
          spellcheck="false"
          :placeholder="tt('notes.searchPlaceholder')"
        >
          <template #prefix><el-icon><Search /></el-icon></template>
        </el-input>
      </div>
      <el-dropdown trigger="click" placement="bottom-end" @command="setSortBy">
        <button type="button" class="notes-sort-btn" :title="tt('notes.sort')">
          <el-icon><Sort /></el-icon>
          <span>{{ sortLabel }}</span>
        </button>
        <template #dropdown>
          <el-dropdown-menu>
            <el-dropdown-item
              v-for="s in SORTS"
              :key="s.id"
              :command="s.id"
              :class="{ 'is-active': state.settings.sortBy === s.id }"
            >
              <span class="notes-sort-item">{{ tt(s.key) }}</span>
              <el-icon v-if="state.settings.sortBy === s.id" class="notes-sort-check"><Select /></el-icon>
            </el-dropdown-item>
          </el-dropdown-menu>
        </template>
      </el-dropdown>
    </div>

    <div class="notes-list-sub">
      <span class="notes-list-filter" :title="filterTitle">
        <el-icon v-if="filterData.icon" class="notes-list-filter-ic" :style="filterData.style">
          <component :is="filterData.icon" />
        </el-icon>
        <span class="notes-list-filter-name">{{ filterTitle }}</span>
      </span>
      <span class="notes-list-right">
        <button
          v-if="isTrash && counts.trash > 0"
          type="button"
          class="notes-clear-trash"
          @click="askEmptyTrash"
        >{{ tt('notes.emptyTrash') }}</button>
        <span class="notes-list-count">{{ tt('notes.count', { n: filteredNotes.length }) }}</span>
      </span>
    </div>

    <div class="notes-list-scroll">
      <div v-if="isTrash && filteredNotes.length" class="notes-trash-tip">
        <el-icon><Warning /></el-icon>
        <span>{{ tt('notes.trashHint') }}</span>
      </div>

      <template v-if="filteredNotes.length">
        <article
          v-for="n in filteredNotes"
          :key="n.id"
          class="note-card"
          :class="{ active: n.id === state.settings.selectedId, pinned: n.pinned && !n.trashed, trashed: n.trashed }"
          @click="selectNote(n.id)"
        >
          <div class="note-card-top">
            <el-icon v-if="n.pinned && !n.trashed" class="note-mark pin-mark" :title="tt('notes.actions.pin')"><Top /></el-icon>
            <el-icon v-if="n.starred && !n.trashed" class="note-mark star-mark" :title="tt('notes.starred')"><StarFilled /></el-icon>
            <h3 class="note-card-title">{{ n.title || tt('notes.untitled') }}</h3>
            <div class="note-card-actions" @click.stop>
              <template v-if="n.trashed">
                <button type="button" class="note-mini-btn" :title="tt('notes.actions.restore')" @click="onRestore(n)">
                  <el-icon><RefreshLeft /></el-icon>
                </button>
                <button type="button" class="note-mini-btn danger" :title="tt('notes.actions.deleteForever')" @click="askDeleteForever(n)">
                  <el-icon><Delete /></el-icon>
                </button>
              </template>
              <template v-else>
                <button
                  type="button"
                  class="note-mini-btn"
                  :class="{ on: n.pinned }"
                  :title="n.pinned ? tt('notes.actions.unpin') : tt('notes.actions.pin')"
                  @click="togglePin(n.id)"
                >
                  <el-icon><Top /></el-icon>
                </button>
                <button
                  type="button"
                  class="note-mini-btn star-btn"
                  :class="{ on: n.starred }"
                  :title="n.starred ? tt('notes.actions.unstar') : tt('notes.actions.star')"
                  @click="toggleStar(n.id)"
                >
                  <el-icon><component :is="n.starred ? StarFilled : Star" /></el-icon>
                </button>
                <button type="button" class="note-mini-btn danger" :title="tt('notes.actions.trash')" @click="onTrash(n)">
                  <el-icon><Delete /></el-icon>
                </button>
              </template>
            </div>
          </div>

          <p class="note-card-snippet" :class="{ empty: !excerpt(n) }">
            {{ excerpt(n) || tt('notes.noContent') }}
          </p>

          <div class="note-card-foot">
            <span class="note-card-date" :title="fmtFull(n.trashed ? n.deletedAt : n.updatedAt)">
              {{ fmtShort(n.trashed ? n.deletedAt : n.updatedAt) }}
            </span>
            <span class="note-card-nb" :title="notebookName(n.notebookId)">
              <i class="note-card-dot" :style="{ background: notebookColor(n.notebookId) }"></i>
              <span>{{ notebookName(n.notebookId) }}</span>
            </span>
            <span class="note-card-tags">
              <em
                v-for="tid in n.tags.slice(0, 2)"
                :key="tid"
                :style="tagStyle(tid)"
              >{{ tagName(tid) }}</em>
              <em v-if="n.tags.length > 2" class="more">+{{ n.tags.length - 2 }}</em>
            </span>
            <span v-if="hasEmbeddedImage(n.content)" class="note-card-img" :title="tt('notes.toolbar.image')">
              <el-icon><Picture /></el-icon>
            </span>
          </div>
        </article>
      </template>

      <div v-else class="notes-empty-list">
        <div class="notes-empty-ic">
          <el-icon><component :is="emptyState.icon" /></el-icon>
        </div>
        <div class="notes-empty-title">{{ emptyState.title }}</div>
        <div class="notes-empty-sub">{{ emptyState.hint }}</div>
        <button v-if="hasSearch" type="button" class="notes-empty-btn" @click="ui.search = ''">
          {{ tt('notes.clearSearch') }}
        </button>
        <button v-else-if="emptyState.canCreate" type="button" class="notes-empty-btn primary" @click="createNote()">
          <el-icon><Plus /></el-icon>
          <span>{{ tt('notes.newNote') }}</span>
        </button>
      </div>
    </div>
  </section>
</template>

<script setup>
import { computed, nextTick, ref, watch } from 'vue'
import { ElMessage, ElMessageBox } from 'element-plus'
import {
  Search, Sort, Select, Top, Star, StarFilled, Delete, RefreshLeft, Picture,
  Warning, Files, Notebook, PriceTag, Plus, EditPen
} from '@element-plus/icons-vue'
import { tt } from './notesText'
import {
  state, ui, filteredNotes, filterTitle, selectNote, setSortBy, toggleStar, togglePin,
  trashNote, restoreNote, deleteNoteForever, emptyTrash, createNote,
  notebookName, notebookColor, tagName, tagColor, withAlpha, getNotebook, getTag
} from './store'
import { noteExcerpt, hasEmbeddedImage } from './markdown'

const SORTS = [
  { id: 'updated-desc', key: 'notes.sortUpdatedDesc' },
  { id: 'updated-asc', key: 'notes.sortUpdatedAsc' },
  { id: 'created-desc', key: 'notes.sortCreatedDesc' },
  { id: 'title-asc', key: 'notes.sortTitle' }
]

const searchInput = ref(null)

watch(() => ui.focusSearchTick, () => {
  nextTick(() => searchInput.value && searchInput.value.focus && searchInput.value.focus())
})

const sortLabel = computed(() => {
  const item = SORTS.find((s) => s.id === state.settings.sortBy) || SORTS[0]
  return tt(item.key)
})

const isTrash = computed(() => (state.settings.filter || {}).type === 'trash')
const hasSearch = computed(() => String(ui.search || '').trim() !== '')

const counts = computed(() => {
  let trash = 0
  for (const n of state.notes) if (n.trashed) trash++
  return { trash }
})

const filterData = computed(() => {
  const f = state.settings.filter || { type: 'all' }
  if (f.type === 'starred') return { icon: StarFilled, style: { color: 'var(--dc-warning)' } }
  if (f.type === 'trash') return { icon: Delete, style: {} }
  if (f.type === 'notebook') {
    const nb = getNotebook(f.id)
    return { icon: Notebook, style: { color: nb?.color || 'var(--dc-primary)' } }
  }
  if (f.type === 'tag') {
    const tg = getTag(f.id)
    return { icon: PriceTag, style: { color: tg?.color || 'var(--dc-primary)' } }
  }
  return { icon: Files, style: {} }
})

const emptyState = computed(() => {
  const f = state.settings.filter || { type: 'all' }
  if (hasSearch.value) {
    return { icon: Search, title: tt('notes.noMatch'), hint: tt('notes.noMatchHint'), canCreate: false }
  }
  if (f.type === 'trash') {
    return { icon: Delete, title: tt('notes.trashEmpty'), hint: tt('notes.trashEmptyHint'), canCreate: false }
  }
  if (f.type === 'starred') {
    return { icon: Star, title: tt('notes.noStarNotes'), hint: tt('notes.noStarNotesHint'), canCreate: false }
  }
  if (f.type === 'notebook') {
    return { icon: Notebook, title: tt('notes.noNotebookNotes'), hint: tt('notes.noNotebookNotesHint'), canCreate: true }
  }
  if (f.type === 'tag') {
    return { icon: PriceTag, title: tt('notes.noTagNotes'), hint: tt('notes.noTagNotesHint'), canCreate: true }
  }
  return { icon: EditPen, title: tt('notes.noNotes'), hint: tt('notes.noNotesHint'), canCreate: true }
})

const excerpt = (n) => noteExcerpt(n.content)

function fmtShort(ms) {
  if (!ms) return ''
  const d = new Date(ms)
  const now = new Date()
  const p = (v) => String(v).padStart(2, '0')
  if (d.getFullYear() === now.getFullYear() && d.getMonth() === now.getMonth() && d.getDate() === now.getDate()) {
    return `${p(d.getHours())}:${p(d.getMinutes())}`
  }
  if (d.getFullYear() === now.getFullYear()) return `${p(d.getMonth() + 1)}-${p(d.getDate())}`
  return `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())}`
}

function fmtFull(ms) {
  if (!ms) return ''
  const d = new Date(ms)
  const p = (v) => String(v).padStart(2, '0')
  return `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())} ${p(d.getHours())}:${p(d.getMinutes())}`
}

const tagStyle = (tid) => {
  const c = tagColor(tid)
  return { color: c, background: withAlpha(c, 0.14), borderColor: withAlpha(c, 0.34) }
}

function onTrash(n) {
  trashNote(n.id)
  ElMessage.success(tt('notes.trashDone'))
}

function onRestore(n) {
  restoreNote(n.id)
  ElMessage.success(tt('notes.restoreDone'))
}

function askDeleteForever(n) {
  ElMessageBox.confirm(
    tt('notes.deleteForeverConfirm', { title: n.title || tt('notes.untitled') }),
    tt('notes.actions.deleteForever'),
    { type: 'warning', confirmButtonText: tt('notes.delete'), cancelButtonText: tt('notes.cancel') }
  ).then(() => {
    deleteNoteForever(n.id)
    ElMessage.success(tt('notes.deleteForeverDone'))
  }).catch(() => {})
}

function askEmptyTrash() {
  const n = counts.value.trash
  if (!n) return
  ElMessageBox.confirm(
    tt('notes.emptyTrashConfirm', { n }),
    tt('notes.emptyTrash'),
    { type: 'warning', confirmButtonText: tt('notes.emptyTrash'), cancelButtonText: tt('notes.cancel') }
  ).then(() => {
    emptyTrash()
    ElMessage.success(tt('notes.emptyTrashDone'))
  }).catch(() => {})
}
</script>
