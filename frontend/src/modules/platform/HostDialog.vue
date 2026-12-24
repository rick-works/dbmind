<template>
  <el-dialog
    v-model="visible"
    width="min(700px, 94vw)"
    append-to-body
    destroy-on-close
    :close-on-click-modal="false"
    class="host-dialog"
  >
    <template #header>
      <div class="dlg-title">
        <span class="dlg-title-ic"><HostTypeIcon :os="form.os" style="font-size: 16px" /></span>
        <span>{{ host ? $t('plat.host.edit') : $t('plat.host.newTitle') }}</span>
      </div>
    </template>

    <el-form :model="form" :label-width="activeTab === 'ssh' ? '132px' : '112px'" label-position="left" @submit.prevent>
      <el-tabs v-model="activeTab" class="host-tabs" :class="{ 'is-rdp': form.os === 'windows' }">
        <el-tab-pane :label="$t('plat.host.tabBasic')" name="basic">
          <div class="form-grid">
            <el-form-item :label="$t('plat.host.name')" required>
              <el-input v-model="form.name" :placeholder="$t('plat.host.namePlaceholder')" maxlength="60" />
            </el-form-item>
            <el-form-item :label="$t('plat.host.osHint')">
              <el-select v-model="form.os" style="width: 100%" @change="onKindChange">
                <el-option :label="$t('plat.host.osLinux')" value="linux" />
                <el-option :label="$t('plat.host.osWindows')" value="windows" />
              </el-select>
            </el-form-item>

            <el-form-item :label="$t('plat.host.env')" required>
              <el-select v-model="form.env" style="width: 100%">
                <el-option value="DEV" :label="$t('env.dev')">
                  <span class="env-dot env-dev"></span>{{ $t('env.dev') }}
                </el-option>
                <el-option value="TEST" :label="$t('env.test')">
                  <span class="env-dot env-test"></span>{{ $t('env.test') }}
                </el-option>
                <el-option value="PROD" :label="$t('env.prod')">
                  <span class="env-dot env-prod"></span>{{ $t('env.prod') }}
                </el-option>
              </el-select>
            </el-form-item>
            <el-form-item :label="$t('plat.host.group')">
              <div class="group-line">
                <el-select
                  v-model="form.group"
                  class="group-select"
                  filterable
                  allow-create
                  clearable
                  default-first-option
                  :placeholder="$t('plat.host.groupPlaceholder')"
                >
                  <el-option v-for="g in groupOptions" :key="g" :label="g" :value="g">
                    <el-icon style="vertical-align: -2px; margin-right: 4px; color: var(--el-color-primary)"><FolderOpened /></el-icon>{{ g }}
                  </el-option>
                </el-select>
                <el-tooltip :content="$t('cd.newGroup')" placement="top" :show-after="200">
                  <el-button
                    type="primary"
                    plain
                    :icon="Plus"
                    circle
                    size="small"
                    class="group-add"
                    @click="createGroup"
                  />
                </el-tooltip>
              </div>
            </el-form-item>

            <el-form-item :label="$t('plat.host.host')" required>
              <el-input v-model="form.host" :placeholder="$t('plat.host.hostPlaceholder')" />
            </el-form-item>
            <el-form-item :label="$t('plat.host.port')" required>
              <el-input-number
                v-model="form.port"
                :min="1"
                :max="65535"
                controls-position="right"
                style="width: 100%"
              />
            </el-form-item>

            <el-form-item :label="$t('plat.host.username')" required>
              <el-input
                v-model="form.username"
                :placeholder="form.os === 'windows' ? $t('plat.host.usernamePlaceholderRdp') : $t('plat.host.usernamePlaceholder')"
              />
            </el-form-item>
            <el-form-item v-if="form.os !== 'windows'" :label="$t('plat.host.authType')">
              <el-select v-model="form.authType" style="width: 100%">
                <el-option :label="$t('plat.host.authPassword')" value="password" />
                <el-option :label="$t('plat.host.key')" value="key" />
              </el-select>
            </el-form-item>

            <template v-if="form.os === 'windows' || form.authType === 'password'">
              <el-form-item :label="$t('plat.host.password')" :required="passwordRequired" :class="{ 'span-2': form.os !== 'windows' }">
                <el-input
                  v-model="form.password"
                  type="password"
                  show-password
                  autocomplete="new-password"
                  :placeholder="host && host.authType === 'password' ? $t('plat.host.passwordKeep') : $t(form.os === 'windows' ? 'plat.host.passwordPlaceholderRdp' : 'plat.host.passwordPlaceholder')"
                />
              </el-form-item>
            </template>
            <template v-else>
              <el-form-item :label="$t('plat.host.keyPath')" required>
                <el-input v-model="form.keyPath" :placeholder="$t('plat.host.keyPathPlaceholder')" />
              </el-form-item>
              <el-form-item :label="$t('plat.host.passphrase')">
                <el-input
                  v-model="form.passphrase"
                  type="password"
                  show-password
                  autocomplete="new-password"
                  :placeholder="host ? $t('plat.host.passphraseKeep') : $t('plat.host.passphrasePlaceholder')"
                />
              </el-form-item>
            </template>

            <el-form-item :label="$t('plat.host.note')" class="span-2">
              <el-input v-model="form.note" type="textarea" :rows="2" maxlength="200" />
            </el-form-item>
          </div>
        </el-tab-pane>

        <el-tab-pane v-if="form.os !== 'windows'" :label="$t('plat.host.tabSsh')" name="ssh">
          <div class="form-grid">
            <el-form-item :label="$t('plat.host.useJump')" class="span-2">
              <el-switch v-model="form.jumpEnabled" />
            </el-form-item>
            <template v-if="form.jumpEnabled">
              <el-form-item :label="$t('plat.host.jumpHost')" required>
                <el-input v-model="form.jumpHost" :placeholder="$t('plat.host.jumpHostPlaceholder')" />
              </el-form-item>
              <el-form-item :label="$t('plat.host.jumpPort')" required>
                <el-input-number
                  v-model="form.jumpPort"
                  :min="1"
                  :max="65535"
                  controls-position="right"
                  style="width: 100%"
                />
              </el-form-item>
              <el-form-item :label="$t('plat.host.jumpUser')" required>
                <el-input v-model="form.jumpUser" :placeholder="$t('plat.host.jumpUserPlaceholder')" />
              </el-form-item>
              <el-form-item :label="$t('plat.host.jumpAuthType')" required>
                <el-select v-model="form.jumpAuthType" style="width: 100%">
                  <el-option :label="$t('plat.host.authPassword')" value="password" />
                  <el-option :label="$t('plat.host.key')" value="key" />
                </el-select>
              </el-form-item>
              <template v-if="form.jumpAuthType === 'password'">
                <el-form-item :label="$t('plat.host.jumpPassword')" :required="!host?.hasJumpPassword">
                  <el-input
                    v-model="form.jumpPassword"
                    type="password"
                    show-password
                    autocomplete="new-password"
                    :placeholder="host?.hasJumpPassword ? $t('plat.host.jumpPasswordKeep') : ''"
                  />
                </el-form-item>
              </template>
              <template v-else>
                <el-form-item :label="$t('plat.host.jumpKeyPath')" required>
                  <el-input v-model="form.jumpKeyPath" :placeholder="$t('plat.host.keyPathPlaceholder')" />
                </el-form-item>
                <el-form-item :label="$t('plat.host.jumpPassphrase')">
                  <el-input
                    v-model="form.jumpPassphrase"
                    type="password"
                    show-password
                    autocomplete="new-password"
                    :placeholder="host?.hasJumpPassphrase ? $t('plat.host.jumpPassphraseKeep') : ''"
                  />
                </el-form-item>
              </template>
            </template>
          </div>
        </el-tab-pane>
      </el-tabs>
    </el-form>

    <template #footer>
      <div class="dlg-foot">
        <el-button :loading="testing" @click="testHost">
          <el-icon v-if="!testing" style="margin-right: 4px"><Connection /></el-icon>{{ $t('plat.host.test') }}
        </el-button>
        <div class="foot-btns">
          <el-button @click="visible = false">{{ $t('plat.common.cancel') }}</el-button>
          <el-button type="primary" :loading="saving" @click="save">{{ $t('plat.common.save') }}</el-button>
        </div>
      </div>
    </template>
  </el-dialog>
</template>

<script setup>
import { computed, reactive, ref, watch } from 'vue'
import { ElMessage, ElMessageBox } from 'element-plus'
import { Connection, FolderOpened, Plus } from '@element-plus/icons-vue'
import { t } from '../../utils/i18n'
import { errMsg } from '../../utils/errMsg'
import { createOpsHost, updateOpsHost, testOpsHostDraft } from '../../api/ops'
import HostTypeIcon from './HostTypeIcon.vue'

const props = defineProps({
  modelValue: { type: Boolean, default: false },
  host: { type: Object, default: null },
  groups: { type: Array, default: () => [] },
  defaultGroup: { type: String, default: '' }
})
const emit = defineEmits(['update:modelValue', 'saved', 'group-created'])

const activeTab = ref('basic')
const saving = ref(false)
const testing = ref(false)
const form = reactive({
  name: '',
  host: '',
  port: 22,
  username: 'root',
  authType: 'password',
  password: '',
  keyPath: '',
  passphrase: '',
  os: 'linux',
  env: 'DEV',
  group: '',
  note: '',
  jumpEnabled: false,
  jumpHost: '',
  jumpPort: 22,
  jumpUser: '',
  jumpAuthType: 'password',
  jumpPassword: '',
  jumpKeyPath: '',
  jumpPassphrase: ''
})

const passwordRequired = computed(() => !props.host || props.host.authType !== 'password')

const groupOptions = computed(() => {
  const list = Array.isArray(props.groups) ? [...props.groups] : []
  const cur = String(form.group || '').trim()
  if (cur && !list.includes(cur)) list.push(cur)
  return list
})

const visible = computed({
  get: () => props.modelValue,
  set: (v) => emit('update:modelValue', v)
})

const resetForm = () => {
  const h = props.host
  form.name = h?.name || ''
  form.host = h?.host || ''
  form.port = h?.port || 22
  form.username = h?.username || 'root'
  form.authType = h?.authType || 'password'
  form.password = ''
  form.keyPath = h?.keyPath || ''
  form.passphrase = ''
  form.os = h?.os || 'linux'
  if (form.os === 'windows') form.authType = 'password'
  form.env = h?.env || 'DEV'
  form.group = h ? (h.group || '') : (props.defaultGroup || '')
  form.note = h?.note || ''
  form.jumpEnabled = !!h?.jumpHost
  form.jumpHost = h?.jumpHost || ''
  form.jumpPort = Number(h?.jumpPort) || 22
  form.jumpUser = h?.jumpUser || ''
  form.jumpAuthType = h?.jumpAuthType || 'password'
  form.jumpPassword = ''
  form.jumpKeyPath = h?.jumpKeyPath || ''
  form.jumpPassphrase = ''
}

watch(() => [props.modelValue, props.host], ([open]) => {
  if (open) {
    activeTab.value = 'basic'
    resetForm()
  }
})

// SSH / RDP 切换：端口、默认用户、认证方式与隧道随连接类型走
const onKindChange = (val) => {
  if (val === 'windows') {
    if (!form.port || Number(form.port) === 22) form.port = 3389
    if (!form.username || form.username === 'root') form.username = 'Administrator'
    form.authType = 'password'
    form.jumpEnabled = false
    if (activeTab.value === 'ssh') activeTab.value = 'basic'
  } else {
    if (Number(form.port) === 3389) form.port = 22
    if (form.username === 'Administrator') form.username = 'root'
  }
}

const createGroup = async () => {
  try {
    const { value } = await ElMessageBox.prompt(t('plat.host.folderPrompt'), t('fd.newTitle'), {
      confirmButtonText: t('common.confirm'),
      cancelButtonText: t('common.cancel'),
      inputPattern: /^\S+$/,
      inputErrorMessage: t('fd.needName'),
      inputValue: t('plat.host.unnamedFolder')
    })
    const name = String(value || '').trim().replace(/^\/+|\/+$/g, '')
    if (!name) return
    form.group = name
    emit('group-created', name)
  } catch { /* 用户取消 */ }
}

const buildPayload = () => {
  const rdp = form.os === 'windows'
  const authType = rdp ? 'password' : form.authType
  const jumpEnabled = !rdp && form.jumpEnabled
  const payload = {
    name: form.name.trim(),
    host: form.host.trim(),
    port: Number(form.port) || (rdp ? 3389 : 22),
    username: form.username.trim(),
    authType,
    keyPath: rdp ? '' : form.keyPath.trim(),
    os: form.os,
    env: form.env || 'DEV',
    group: String(form.group || '').trim(),
    note: form.note.trim(),
    jumpHost: jumpEnabled ? form.jumpHost.trim() : '',
    jumpPort: jumpEnabled ? (Number(form.jumpPort) || 22) : 22,
    jumpUser: jumpEnabled ? form.jumpUser.trim() : '',
    jumpAuthType: jumpEnabled ? form.jumpAuthType : 'password',
    jumpKeyPath: jumpEnabled ? form.jumpKeyPath.trim() : ''
  }
  if (authType === 'password') {
    if (form.password) payload.password = form.password
  } else if (form.passphrase) {
    payload.passphrase = form.passphrase
  }
  if (jumpEnabled) {
    if (form.jumpAuthType === 'password') {
      if (form.jumpPassword) payload.jumpPassword = form.jumpPassword
    } else if (form.jumpPassphrase) {
      payload.jumpPassphrase = form.jumpPassphrase
    }
  }
  return payload
}

const validate = () => {
  if (!form.name.trim() || !form.host.trim() || !form.username.trim()) {
    ElMessage.warning(t('plat.host.required'))
    return false
  }
  if (!form.env) {
    ElMessage.warning(t('plat.host.needEnv'))
    return false
  }
  const rdp = form.os === 'windows'
  if (rdp || form.authType === 'password') {
    if (passwordRequired.value && !form.password) {
      ElMessage.warning(t('plat.host.passwordRequired'))
      return false
    }
  } else if (!form.keyPath.trim()) {
    ElMessage.warning(t('plat.host.keyRequired'))
    return false
  }
  if (!rdp && form.jumpEnabled) {
    if (!form.jumpHost.trim() || !form.jumpUser.trim()) {
      ElMessage.warning(t('plat.host.needJumpHostUser'))
      return false
    }
    const jp = Number(form.jumpPort)
    if (!Number.isFinite(jp) || jp < 1 || jp > 65535) {
      ElMessage.warning(t('plat.host.needJumpPort'))
      return false
    }
    if (form.jumpAuthType === 'password') {
      if (!form.jumpPassword && !props.host?.hasJumpPassword) {
        ElMessage.warning(t('plat.host.needJumpPassword'))
        return false
      }
    } else if (!form.jumpKeyPath.trim()) {
      ElMessage.warning(t('plat.host.needJumpKeyPath'))
      return false
    }
  }
  return true
}

const showTestFailure = (message) => {
  ElMessageBox.alert(String(message || t('plat.host.testFail')), t('plat.host.testFail'), {
    confirmButtonText: t('common.gotIt'),
    customStyle: { whiteSpace: 'pre-line', maxWidth: '560px' }
  }).catch(() => {})
}

const testHost = async () => {
  if (!validate()) return
  testing.value = true
  try {
    const payload = buildPayload()
    if (props.host?.id) payload.id = props.host.id
    const res = await testOpsHostDraft(payload)
    if (res?.ok) ElMessage.success(t('plat.host.testOk', { ms: res.durationMs ?? 0 }))
    else showTestFailure(res?.message)
  } catch (e) {
    showTestFailure(errMsg(e))
  } finally {
    testing.value = false
  }
}

const save = async () => {
  if (!validate()) return
  const payload = buildPayload()
  saving.value = true
  try {
    const saved = props.host
      ? await updateOpsHost(props.host.id, payload)
      : await createOpsHost(payload)
    ElMessage.success(t('plat.host.saved'))
    emit('saved', saved)
    visible.value = false
  } catch (e) {
    ElMessage.error(errMsg(e))
  } finally {
    saving.value = false
  }
}
</script>

<style scoped>
.dlg-title { display: flex; align-items: center; gap: 8px; }
.dlg-title-ic {
  width: 26px; height: 26px; border-radius: 7px; display: inline-flex;
  align-items: center; justify-content: center; color: var(--dc-on-primary);
  background: linear-gradient(135deg, var(--dc-primary), var(--dc-primary-deep));
  box-shadow: 0 2px 8px var(--dc-primary-glow);
}
:global(.el-dialog.host-dialog > .el-dialog__body) {
  display: flex; flex-direction: column; overflow: hidden;
}
.host-tabs :deep(.el-tabs__header) { margin-bottom: 14px; }
.host-tabs.is-rdp :deep(.el-tabs__header) { display: none; }
.host-tabs { display: flex; flex-direction: column; }
.form-grid {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  column-gap: 20px;
  align-items: start;
}
.form-grid > .el-form-item { min-width: 0; margin-right: 0; }
.form-grid > .span-2 { grid-column: 1 / -1; }
.group-line { display: flex; gap: 8px; width: 100%; align-items: center; }
.group-line .group-select { flex: 1; min-width: 0; }
.group-line .group-add { flex: none; }
.group-line .group-add :deep(.el-icon) { font-size: 12px; }
.env-dot { display: inline-block; width: 8px; height: 8px; border-radius: 50%; margin-right: 6px; vertical-align: 0; }
.env-dev { background: var(--dc-accent); box-shadow: 0 0 6px rgba(61, 220, 151, .6); }
.env-test { background: var(--dc-warning); box-shadow: 0 0 6px rgba(245, 158, 11, .6); }
.env-prod { background: var(--dc-danger); box-shadow: 0 0 6px rgba(239, 68, 68, .6); }
:global(.host-dialog .el-form-item) { margin-bottom: 16px; }
:global(.host-dialog .el-form-item__label) {
  height: 32px; line-height: 32px; padding-right: 12px;
  display: flex; align-items: center; justify-content: flex-start;
  white-space: nowrap; overflow: hidden; text-overflow: ellipsis;
}
.dlg-foot { display: flex; align-items: center; gap: 12px; width: 100%; }
.foot-btns { display: flex; align-items: center; gap: 8px; flex: none; margin-left: auto; }
.foot-btns :deep(.el-button + .el-button) { margin-left: 0; }
</style>
