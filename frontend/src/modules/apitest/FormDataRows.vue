<template>
  <div class="fd-rows">
    <div v-if="rows.length" class="fd-head">
      <span class="fd-col-check"></span>
      <span>{{ $t('apitest.formFieldName') }}</span>
      <span>{{ $t('apitest.formFieldType') }}</span>
      <span>{{ $t('apitest.value') }}</span>
      <span class="fd-col-del"></span>
    </div>
    <div v-for="(row, i) in rows" :key="row.uid || i" class="fd-row">
      <el-checkbox v-model="row.enabled" class="fd-check" />
      <el-input
        v-model="row.key"
        class="fd-input"
        :placeholder="$t('apitest.formFieldName')"
        spellcheck="false"
      />
      <el-select v-model="row.kind" size="small" class="fd-kind">
        <el-option value="text" :label="$t('apitest.formKindText')" />
        <el-option value="file" :label="$t('apitest.formKindFile')" />
      </el-select>
      <div v-if="row.kind === 'file'" class="fd-file">
        <label class="fd-file-btn" :title="fileTitle(row)">
          <el-icon><Upload /></el-icon>
          <span class="fd-file-name">{{ row.fileName || $t('apitest.chooseFile') }}</span>
          <input type="file" class="fd-file-input" @change="onFileChange(row, $event)" />
        </label>
        <button
          v-if="row.fileName"
          type="button"
          class="fd-file-clear"
          :title="$t('apitest.formClearFile')"
          @click="clear(row)"
        >
          <el-icon><Close /></el-icon>
        </button>
      </div>
      <el-input
        v-else
        v-model="row.value"
        class="fd-input"
        :placeholder="$t('apitest.valuePlaceholder')"
        spellcheck="false"
      />
      <button type="button" class="fd-del" :title="$t('apitest.delete')" @click="removeRow(i)">
        <el-icon><Close /></el-icon>
      </button>
    </div>
    <button type="button" class="fd-add" @click="addRow">
      <el-icon><Plus /></el-icon>
      <span>{{ $t('apitest.addRow') }}</span>
    </button>
  </div>
</template>

<script setup>
import { ElMessage } from 'element-plus'
import { Plus, Close, Upload } from '@element-plus/icons-vue'
import { errMsg } from '../../utils/errMsg'
import {
  formRow, pickFormFile, clearFormFile, dropFormFile, formatBytes
} from './store'

const props = defineProps({
  rows: { type: Array, required: true }
})

const addRow = () => {
  props.rows.push(formRow())
}

const onFileChange = async (row, e) => {
  const file = e?.target?.files?.[0]
  if (e?.target) e.target.value = ''
  if (!file) return
  try {
    await pickFormFile(row, file)
  } catch (err) {
    ElMessage.error(errMsg(err))
  }
}

const clear = (row) => clearFormFile(row)

const removeRow = (i) => {
  const row = props.rows[i]
  if (row) {
    dropFormFile(row)
    props.rows.splice(i, 1)
  }
}

const fileTitle = (row) => {
  if (!row.fileName) return ''
  return row.fileSize ? `${row.fileName} · ${formatBytes(row.fileSize)}` : row.fileName
}
</script>

<style scoped>
.fd-rows { display: flex; flex-direction: column; gap: 6px; }
.fd-head,
.fd-row {
  display: grid;
  grid-template-columns: 24px minmax(0, 1fr) 92px minmax(0, 1.4fr) 26px;
  align-items: center;
  gap: 8px;
}
.fd-head {
  font-size: 12px;
  color: var(--dc-text-dim);
  padding: 0 2px;
}
.fd-check { margin: 0; justify-self: center; }
.fd-row :deep(.el-input__wrapper),
.fd-row :deep(.el-select__wrapper) {
  background: var(--dc-bg-input);
  box-shadow: inset 0 0 0 1px var(--dc-border);
  border-radius: 6px;
}
.fd-row :deep(.el-input__wrapper:hover),
.fd-row :deep(.el-select__wrapper:hover) { box-shadow: inset 0 0 0 1px var(--dc-border-hover); }
.fd-row :deep(.el-input__wrapper.is-focus),
.fd-row :deep(.el-select__wrapper.is-focused) { box-shadow: inset 0 0 0 1px var(--dc-primary), 0 0 0 3px var(--dc-primary-wash); }
.fd-row :deep(.el-input__inner) { font-size: 13px; color: var(--dc-text); font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace; }
.fd-row :deep(.el-select__selected-item) { font-size: 12.5px; color: var(--dc-text); }
.fd-kind { width: 100%; }
.fd-file { display: flex; align-items: center; gap: 4px; min-width: 0; }
.fd-file-btn {
  flex: 1; min-width: 0;
  display: inline-flex; align-items: center; gap: 6px;
  height: 32px; padding: 0 10px;
  border: 1px solid var(--dc-border); border-radius: 6px;
  background: var(--dc-bg-input); color: var(--dc-text-dim);
  font-size: 12.5px; cursor: pointer;
  transition: color .15s, border-color .15s, background .15s;
}
.fd-file-btn:hover { color: var(--dc-primary); border-color: var(--dc-primary-light); background: var(--dc-primary-wash); }
.fd-file-btn .el-icon { font-size: 13px; flex-shrink: 0; }
.fd-file-name { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; text-align: left; }
.fd-file-input { display: none; }
.fd-file-clear {
  width: 24px; height: 24px; padding: 0; flex-shrink: 0;
  display: inline-flex; align-items: center; justify-content: center;
  border: none; border-radius: 6px; background: transparent;
  color: var(--dc-text-weak); cursor: pointer; transition: color .15s, background .15s;
}
.fd-file-clear:hover { color: var(--dc-danger); background: var(--dc-danger-wash); }
.fd-file-clear .el-icon { font-size: 13px; }
.fd-del {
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
.fd-del:hover { color: var(--dc-danger); background: var(--dc-danger-wash); }
.fd-del .el-icon { font-size: 13px; }
.fd-add {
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
.fd-add:hover { color: var(--dc-primary); border-color: var(--dc-primary-light); background: var(--dc-primary-wash); }
.fd-add .el-icon { font-size: 13px; }
</style>
