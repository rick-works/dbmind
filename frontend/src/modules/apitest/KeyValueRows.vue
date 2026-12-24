<template>
  <div class="kv-rows">
    <div v-if="rows.length" class="kv-head">
      <span class="kv-col-check"></span>
      <span class="kv-col-key">{{ $t('apitest.key') }}</span>
      <span class="kv-col-val">{{ $t('apitest.value') }}</span>
      <span class="kv-col-del"></span>
    </div>
    <div v-for="(row, i) in rows" :key="row.uid || i" class="kv-row">
      <el-checkbox v-model="row.enabled" class="kv-check" />
      <el-input
        v-model="row.key"
        class="kv-input"
        :placeholder="keyPlaceholder || $t('apitest.keyPlaceholder')"
        spellcheck="false"
      />
      <el-input
        v-model="row.value"
        class="kv-input"
        :placeholder="valuePlaceholder || $t('apitest.valuePlaceholder')"
        spellcheck="false"
      />
      <button class="kv-del" type="button" :title="$t('apitest.delete')" @click="rows.splice(i, 1)">
        <el-icon><Close /></el-icon>
      </button>
    </div>
    <button class="kv-add" type="button" @click="addRow">
      <el-icon><Plus /></el-icon>
      <span>{{ $t('apitest.addRow') }}</span>
    </button>
  </div>
</template>

<script setup>
import { Plus, Close } from '@element-plus/icons-vue'
import { kvRow } from './store'

const props = defineProps({
  rows: { type: Array, required: true },
  keyPlaceholder: { type: String, default: '' },
  valuePlaceholder: { type: String, default: '' }
})

const addRow = () => {
  props.rows.push(kvRow())
}
</script>

<style scoped>
.kv-rows { display: flex; flex-direction: column; gap: 6px; }
.kv-head,
.kv-row {
  display: grid;
  grid-template-columns: 24px minmax(0, 1fr) minmax(0, 1.4fr) 26px;
  align-items: center;
  gap: 8px;
}
.kv-head {
  font-size: 12px;
  color: var(--dc-text-dim);
  padding: 0 2px;
}
.kv-check { margin: 0; justify-self: center; }
.kv-row :deep(.el-input__wrapper) {
  background: var(--dc-bg-input);
  box-shadow: inset 0 0 0 1px var(--dc-border);
  border-radius: 6px;
}
.kv-row :deep(.el-input__wrapper:hover) { box-shadow: inset 0 0 0 1px var(--dc-border-hover); }
.kv-row :deep(.el-input__wrapper.is-focus) { box-shadow: inset 0 0 0 1px var(--dc-primary), 0 0 0 3px var(--dc-primary-wash); }
.kv-row :deep(.el-input__inner) { font-size: 13px; color: var(--dc-text); font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace; }
.kv-del {
  width: 24px;
  height: 24px;
  padding: 0;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  border: none;
  border-radius: 6px;
  background: transparent;
  color: var(--dc-text-weak);
  cursor: pointer;
  transition: color .15s, background .15s;
}
.kv-del:hover { color: var(--dc-danger); background: var(--dc-danger-wash); }
.kv-del .el-icon { font-size: 13px; }
.kv-add {
  align-self: flex-start;
  display: inline-flex;
  align-items: center;
  gap: 5px;
  margin-top: 2px;
  padding: 5px 10px;
  border: 1px dashed var(--dc-border-strong);
  border-radius: 6px;
  background: transparent;
  color: var(--dc-text-dim);
  font-family: inherit;
  font-size: 12.5px;
  cursor: pointer;
  transition: color .15s, border-color .15s, background .15s;
}
.kv-add:hover { color: var(--dc-primary); border-color: var(--dc-primary-light); background: var(--dc-primary-wash); }
.kv-add .el-icon { font-size: 13px; }
</style>
