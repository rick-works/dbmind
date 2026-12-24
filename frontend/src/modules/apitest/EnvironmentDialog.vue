<template>
  <el-dialog
    :model-value="modelValue"
    :title="$t('apitest.envTitle')"
    width="860px"
    top="7vh"
    append-to-body
    class="env-dialog"
    @update:model-value="$emit('update:modelValue', $event)"
  >
    <div class="env-layout">
      <div class="env-side">
        <div class="env-side-head">{{ $t('apitest.envList') }}</div>
        <div class="env-list">
          <div
            v-for="env in apiState.environments"
            :key="env.id"
            class="env-item"
            :class="{ active: env.id === apiState.activeEnvId }"
            @click="apiState.activeEnvId = env.id"
          >
            <span class="env-dot" :class="{ on: env.id === apiState.activeEnvId }"></span>
            <span class="env-item-name" :title="env.name">{{ env.name }}</span>
            <span class="env-item-count">{{ (env.variables || []).length }}</span>
            <button
              v-if="apiState.environments.length > 1"
              type="button"
              class="env-item-del"
              :title="$t('apitest.delete')"
              @click.stop="removeEnv(env)"
            >
              <el-icon><Close /></el-icon>
            </button>
          </div>
        </div>
        <button type="button" class="env-add" @click="addEnv">
          <el-icon><Plus /></el-icon>
          <span>{{ $t('apitest.envAdd') }}</span>
        </button>
      </div>

      <div class="env-main">
        <template v-if="current">
          <div class="env-field">
            <span class="env-field-label">{{ $t('apitest.envName') }}</span>
            <el-input v-model="current.name" size="small" class="env-name-input" maxlength="40" />
          </div>

          <div class="env-hint">
            <el-icon class="env-hint-ic"><InfoFilled /></el-icon>
            <span class="env-hint-text">{{ $t('apitest.envHint') }}</span>
            <span class="env-hint-ex">{{ $t('apitest.envHintExample') }}</span>
            <code v-pre>http://{{host}}/api/users</code>
          </div>

          <div class="env-section">
            <div class="env-section-head">
              <span>{{ $t('apitest.envVars') }}</span>
              <span class="env-count">{{ (current.variables || []).length }}</span>
            </div>
            <div class="env-vars-wrap">
              <KeyValueRows
                v-if="current.variables"
                :rows="current.variables"
                :key-placeholder="$t('apitest.envVarKey')"
                :value-placeholder="$t('apitest.envVarValue')"
              />
            </div>
          </div>

          <div class="env-section">
            <div class="env-section-head">
              <span>{{ $t('apitest.envDynamic') }}</span>
              <span class="env-section-hint">{{ $t('apitest.envDynamicHint') }}</span>
            </div>
            <div class="env-builtin">
              <div v-for="dv in DYNAMIC_VARS" :key="dv.token" class="env-builtin-row">
                <code class="env-builtin-code" v-text="dv.token"></code>
                <span class="env-builtin-desc">{{ $t(dv.descKey) }}</span>
                <button
                  type="button"
                  class="env-builtin-copy"
                  :title="$t('apitest.copy')"
                  @click="copyDynamic(dv.token)"
                >
                  <el-icon><CopyDocument /></el-icon>
                </button>
              </div>
            </div>
          </div>
        </template>
      </div>
    </div>
    <template #footer>
      <el-button type="primary" @click="$emit('update:modelValue', false)">{{ $t('apitest.close') }}</el-button>
    </template>
  </el-dialog>
</template>

<script setup>
import { computed } from 'vue'
import { ElMessage, ElMessageBox } from 'element-plus'
import { Plus, Close, InfoFilled, CopyDocument } from '@element-plus/icons-vue'
import { t } from '../../utils/i18n'
import KeyValueRows from './KeyValueRows.vue'
import { apiState, addEnvironment, removeEnvironment } from './store'

defineProps({ modelValue: { type: Boolean, default: false } })
defineEmits(['update:modelValue'])

const DYNAMIC_VARS = [
  { token: 'timestamp', descKey: 'apitest.dynTimestamp' },
  { token: 'isoTimestamp', descKey: 'apitest.dynIsoTimestamp' },
  { token: 'randomInt', descKey: 'apitest.dynRandomInt' },
  { token: 'randomInt100', descKey: 'apitest.dynRandomInt100' },
  { token: 'randomString', descKey: 'apitest.dynRandomString' },
  { token: 'uuid', descKey: 'apitest.dynUuid' }
]

const current = computed(() => {
  const env = apiState.environments.find((e) => e.id === apiState.activeEnvId) || apiState.environments[0]
  if (env && !Array.isArray(env.variables)) env.variables = []
  return env || null
})

const addEnv = () => {
  const env = addEnvironment()
  if (env && !Array.isArray(env.variables)) env.variables = []
}

const removeEnv = (env) => {
  if (!env || apiState.environments.length <= 1) return
  ElMessageBox.confirm(t('apitest.envDeleteConfirm', { name: env.name }), t('apitest.delete'), {
    type: 'warning',
    confirmButtonText: t('plat.common.delete'),
    cancelButtonText: t('plat.common.cancel')
  }).then(() => {
    removeEnvironment(env.id)
  }).catch(() => { /* 取消 */ })
}

const copyDynamic = async (token) => {
  try {
    await navigator.clipboard.writeText(token)
    ElMessage.success(t('apitest.copied'))
  } catch {
    ElMessage.error(t('apitest.copyFail'))
  }
}
</script>

<style scoped>
/* 弹窗铺满剩余高度的机制：dialog 定高（全屏 / 拖拽时由 dialogMaximize 写内联高度覆盖），
   正文变成纵向 flex，内容区 .env-layout 吃掉全部剩余高度，两栏各自滚动。 */
:global(.el-dialog.env-dialog) {
  display: flex;
  flex-direction: column;
  overflow: hidden;
  height: min(590px, calc(100vh - 24px));
}
:global(.el-overlay-dialog .el-dialog.env-dialog > .el-dialog__body) {
  flex: 1 1 auto;
  min-height: 0;
  display: flex;
  flex-direction: column;
  overflow: hidden;
}
.env-layout { flex: 1 1 auto; min-height: 0; display: flex; gap: 18px; }
.env-side {
  width: 196px; flex-shrink: 0; display: flex; flex-direction: column;
  border-right: 1px solid var(--dc-border); padding-right: 14px;
}
.env-side-head {
  font-size: 12px; font-weight: 600; color: var(--dc-text-dim);
  letter-spacing: .2px; padding: 2px 4px 8px;
}
.env-list { flex: 1; min-height: 0; overflow-y: auto; display: flex; flex-direction: column; gap: 4px; }
.env-item {
  display: flex; align-items: center; gap: 7px; padding: 8px 9px; border-radius: 8px;
  cursor: pointer; border: 1px solid transparent; transition: background .15s, border-color .15s;
}
.env-item:hover { background: var(--dc-bg-hover); }
.env-item.active { background: var(--dc-primary-wash); border-color: var(--dc-primary-light); }
.env-dot { width: 6px; height: 6px; border-radius: 50%; background: var(--dc-border-strong); flex-shrink: 0; }
.env-dot.on { background: var(--dc-primary); box-shadow: 0 0 5px var(--dc-primary); }
.env-item-name { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: 13px; color: var(--dc-text); }
.env-item.active .env-item-name { color: var(--dc-primary); font-weight: 600; }
.env-item-count { font-size: 11px; color: var(--dc-text-weak); font-variant-numeric: tabular-nums; flex-shrink: 0; }
.env-item-del {
  width: 18px; height: 18px; padding: 0; border: none; border-radius: 4px; background: transparent;
  color: var(--dc-text-weak); display: inline-flex; align-items: center; justify-content: center;
  cursor: pointer; flex-shrink: 0; opacity: .6;
}
.env-item-del:hover { color: var(--dc-danger); background: var(--dc-danger-wash); opacity: 1; }
.env-item-del .el-icon { font-size: 11px; }
.env-add {
  display: flex; align-items: center; justify-content: center; gap: 5px;
  width: 100%; height: 32px; margin-top: 10px;
  border: 1px dashed var(--dc-border-strong); border-radius: 8px;
  background: transparent; color: var(--dc-text-dim);
  font-family: inherit; font-size: 12.5px; cursor: pointer;
  transition: color .15s, border-color .15s, background .15s;
}
.env-add:hover { color: var(--dc-primary); border-color: var(--dc-primary-light); background: var(--dc-primary-wash); }
.env-add .el-icon { font-size: 13px; }

.env-main {
  flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 12px;
  overflow-y: auto; padding-right: 4px;
}
.env-field { display: flex; align-items: center; gap: 8px; }
.env-field-label { font-size: 12.5px; color: var(--dc-text-dim); flex-shrink: 0; }
.env-name-input { flex: 1; max-width: 320px; }

.env-hint {
  display: flex; align-items: center; flex-wrap: wrap; gap: 6px;
  padding: 8px 10px; border-radius: 8px;
  background: var(--dc-bg-soft); border: 1px solid var(--dc-border-soft);
  font-size: 12px; line-height: 1.6; color: var(--dc-text-dim);
}
.env-hint-ic { flex-shrink: 0; font-size: 13px; color: var(--dc-primary); }
.env-hint-text { min-width: 0; }
.env-hint-ex { font-size: 11.5px; color: var(--dc-text-weak); }
.env-hint code,
.env-builtin-code {
  padding: 2px 6px; border-radius: 5px; background: var(--dc-bg-input); border: 1px solid var(--dc-border);
  font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace; font-size: 11px; color: var(--dc-text);
}

.env-section { display: flex; flex-direction: column; gap: 8px; }
.env-section-head {
  display: flex; align-items: center; gap: 6px;
  font-size: 12.5px; font-weight: 600; color: var(--dc-text);
}
.env-count {
  min-width: 18px; height: 16px; padding: 0 5px; display: inline-flex; align-items: center; justify-content: center;
  border-radius: 999px; background: var(--dc-primary-wash); color: var(--dc-primary); font-size: 10.5px; font-weight: 600;
}
.env-section-hint {
  margin-left: 2px; font-size: 11px; font-weight: 400; color: var(--dc-text-weak);
  overflow: hidden; text-overflow: ellipsis; white-space: nowrap;
}
.env-vars-wrap { display: flex; flex-direction: column; }

.env-builtin {
  display: flex; flex-direction: column; overflow: hidden;
  border: 1px solid var(--dc-border-soft); border-radius: 9px; background: var(--dc-bg-soft);
}
.env-builtin-row {
  display: flex; align-items: center; gap: 10px; padding: 7px 10px;
  border-bottom: 1px solid var(--dc-border-soft); transition: background .15s;
}
.env-builtin-row:last-child { border-bottom: none; }
.env-builtin-row:hover { background: var(--dc-bg-hover); }
.env-builtin-code { flex-shrink: 0; min-width: 146px; text-align: center; }
.env-builtin-desc { flex: 1; min-width: 0; font-size: 12px; line-height: 1.5; color: var(--dc-text-dim); }
.env-builtin-copy {
  width: 24px; height: 24px; padding: 0; flex-shrink: 0;
  display: inline-flex; align-items: center; justify-content: center;
  border: none; border-radius: 6px; background: transparent;
  color: var(--dc-text-weak); cursor: pointer; transition: color .15s, background .15s;
}
.env-builtin-copy:hover { color: var(--dc-primary); background: var(--dc-primary-wash); }
.env-builtin-copy .el-icon { font-size: 13px; }
</style>
