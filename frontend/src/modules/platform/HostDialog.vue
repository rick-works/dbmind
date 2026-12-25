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

    <el-form :model="form" :label-width="activeTab === 'rdp' ? '190px' : activeTab === 'ssh' ? '132px' : '116px'" label-position="left" @submit.prevent>
      <el-tabs v-model="activeTab" class="host-tabs" :class="{ 'is-rdp-tab': activeTab === 'rdp' }">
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
            <el-form-item :label="$t('plat.host.port')" required class="host-port-field">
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
                :placeholder="isRdp ? $t('plat.host.usernamePlaceholderRdp') : $t('plat.host.usernamePlaceholder')"
              />
            </el-form-item>
            <el-form-item v-if="!isRdp" :label="$t('plat.host.authType')">
              <el-select v-model="form.authType" style="width: 100%">
                <el-option :label="$t('plat.host.authPassword')" value="password" />
                <el-option :label="$t('plat.host.key')" value="key" />
              </el-select>
            </el-form-item>

            <template v-if="isRdp || form.authType === 'password'">
              <el-form-item :label="$t('plat.host.password')" :required="passwordRequired" :class="{ 'span-2': !isRdp }">
                <el-input
                  v-model="form.password"
                  type="password"
                  show-password
                  autocomplete="new-password"
                  :placeholder="host && host.authType === 'password' ? $t('plat.host.passwordKeep') : $t(isRdp ? 'plat.host.passwordPlaceholderRdp' : 'plat.host.passwordPlaceholder')"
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

        <el-tab-pane :label="$t('plat.host.tabProxy')" name="ssh">
          <div class="form-grid">
            <el-form-item :label="$t('plat.host.proxyType')" class="span-2">
              <el-select v-model="form.proxyType" style="width: 100%" @change="onProxyTypeChange">
                <el-option :label="$t('plat.host.proxyNone')" value="none" />
                <el-option :label="$t('plat.host.proxySocks5')" value="socks5" />
                <el-option :label="$t('plat.host.proxyHttp')" value="http" />
                <el-option :label="$t('plat.host.proxySsh')" value="ssh" />
              </el-select>
            </el-form-item>
            <template v-if="proxyEnabled">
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
              <el-form-item :label="isSshProxy ? $t('plat.host.jumpUser') : $t('plat.host.proxyUser')" :required="isSshProxy">
                <el-input v-model="form.jumpUser" :placeholder="$t('plat.host.jumpUserPlaceholder')" />
              </el-form-item>
              <template v-if="isSshProxy">
                <el-form-item :label="$t('plat.host.jumpAuthType')" required>
                  <el-select v-model="form.jumpAuthType" style="width: 100%">
                    <el-option :label="$t('plat.host.authPassword')" value="password" />
                    <el-option :label="$t('plat.host.key')" value="key" />
                  </el-select>
                </el-form-item>
                <template v-if="form.jumpAuthType === 'password'">
                  <el-form-item :label="$t('plat.host.jumpPassword')" :required="!savedProxyPassword">
                    <el-input
                      v-model="form.jumpPassword"
                      type="password"
                      show-password
                      autocomplete="new-password"
                      :placeholder="savedProxyPassword ? $t('plat.host.jumpPasswordKeep') : ''"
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
                      :placeholder="savedProxyPassphrase ? $t('plat.host.jumpPassphraseKeep') : ''"
                    />
                  </el-form-item>
                </template>
              </template>
              <template v-else>
                <el-form-item :label="$t('plat.host.proxyPassword')" class="span-2">
                  <el-input
                    v-model="form.jumpPassword"
                    type="password"
                    show-password
                    autocomplete="new-password"
                    :placeholder="savedProxyPassword ? $t('plat.host.jumpPasswordKeep') : $t('plat.host.proxyPasswordOptional')"
                  />
                </el-form-item>
              </template>
            </template>
          </div>
        </el-tab-pane>

        <el-tab-pane v-if="isRdp" :label="$t('plat.host.tabRdp')" name="rdp">
          <div class="form-grid">
            <el-form-item>
              <template #label>
                <span class="rdp-lbl">{{ $t('plat.host.rdpFullScreen') }}<q-hint :text="$t('plat.ops.rdp.tip.fullScreen')" /></span>
              </template>
              <el-switch v-model="form.rdp.fullScreen" @change="onRdpFullScreen" />
            </el-form-item>
            <el-form-item>
              <template #label>
                <span class="rdp-lbl">{{ $t('plat.host.rdpMultiMon') }}<q-hint :text="$t('plat.ops.rdp.tip.multiMon')" /></span>
              </template>
              <el-switch v-model="form.rdp.multiMon" @change="onRdpMultiMon" />
            </el-form-item>
            <template v-if="!form.rdp.fullScreen">
              <el-form-item>
                <template #label>
                  <span class="rdp-lbl">{{ $t('plat.host.rdpWidth') }}<q-hint :text="$t('plat.ops.rdp.tip.width')" /></span>
                </template>
                <el-input-number v-model="form.rdp.width" :min="640" :max="7680" controls-position="right" style="width: 100%" />
              </el-form-item>
              <el-form-item>
                <template #label>
                  <span class="rdp-lbl">{{ $t('plat.host.rdpHeight') }}<q-hint :text="$t('plat.ops.rdp.tip.height')" /></span>
                </template>
                <el-input-number v-model="form.rdp.height" :min="480" :max="4320" controls-position="right" style="width: 100%" />
              </el-form-item>
            </template>
            <el-form-item>
              <template #label>
                <span class="rdp-lbl">{{ $t('plat.ops.rdp.smartSizing') }}<q-hint :text="$t('plat.ops.rdp.tip.smartSizing')" /></span>
              </template>
              <el-switch v-model="form.rdp.smartSizing" />
            </el-form-item>
            <el-form-item>
              <template #label>
                <span class="rdp-lbl">{{ $t('plat.ops.rdp.dynamicResolution') }}<q-hint :text="$t('plat.ops.rdp.tip.dynamicResolution')" /></span>
              </template>
              <el-switch v-model="form.rdp.dynamicResolution" />
            </el-form-item>
            <el-form-item class="span-2">
              <template #label>
                <span class="rdp-lbl">{{ $t('plat.ops.rdp.experience') }}<q-hint :text="$t('plat.ops.rdp.tip.experience')" /></span>
              </template>
              <el-select v-model="form.rdp.experience" class="rdp-exp-select">
                <el-option v-for="e in RDP_EXPERIENCES" :key="e" :label="$t('plat.ops.rdp.exp.' + e)" :value="e" />
              </el-select>
            </el-form-item>
            <el-form-item>
              <template #label>
                <span class="rdp-lbl">{{ $t('plat.host.rdpClipboard') }}<q-hint :text="$t('plat.ops.rdp.tip.clipboard')" /></span>
              </template>
              <el-switch v-model="form.rdp.redirectClipboard" />
            </el-form-item>
            <el-form-item>
              <template #label>
                <span class="rdp-lbl">{{ $t('plat.ops.rdp.redirectMic') }}<q-hint :text="$t('plat.ops.rdp.tip.mic')" /></span>
              </template>
              <el-switch v-model="form.rdp.redirectMic" />
            </el-form-item>
            <el-form-item>
              <template #label>
                <span class="rdp-lbl">{{ $t('plat.host.rdpDrives') }}<q-hint :text="$t('plat.ops.rdp.tip.drives')" /></span>
              </template>
              <el-switch v-model="form.rdp.redirectDrives" />
            </el-form-item>
            <el-form-item>
              <template #label>
                <span class="rdp-lbl">{{ $t('plat.host.rdpPrinters') }}<q-hint :text="$t('plat.ops.rdp.tip.printers')" /></span>
              </template>
              <el-switch v-model="form.rdp.redirectPrinters" />
            </el-form-item>
            <el-form-item>
              <template #label>
                <span class="rdp-lbl">{{ $t('plat.host.rdpAudio') }}<q-hint :text="$t('plat.ops.rdp.tip.audio')" /></span>
              </template>
              <el-switch v-model="form.rdp.redirectAudio" />
            </el-form-item>
            <el-form-item>
              <template #label>
                <span class="rdp-lbl">{{ $t('plat.ops.rdp.redirectSmartcards') }}<q-hint :text="$t('plat.ops.rdp.tip.smartcards')" /></span>
              </template>
              <el-switch v-model="form.rdp.redirectSmartcards" />
            </el-form-item>
            <el-form-item>
              <template #label>
                <span class="rdp-lbl">{{ $t('plat.ops.rdp.redirectComports') }}<q-hint :text="$t('plat.ops.rdp.tip.comports')" /></span>
              </template>
              <el-switch v-model="form.rdp.redirectComports" />
            </el-form-item>
            <el-form-item>
              <template #label>
                <span class="rdp-lbl">{{ $t('plat.host.rdpAdmin') }}<q-hint :text="$t('plat.ops.rdp.tip.adminSession')" /></span>
              </template>
              <el-switch v-model="form.rdp.adminSession" />
            </el-form-item>
            <el-form-item>
              <template #label>
                <span class="rdp-lbl">{{ $t('plat.host.rdpNla') }}<q-hint :text="$t('plat.ops.rdp.tip.nla')" /></span>
              </template>
              <el-switch v-model="form.rdp.nla" />
            </el-form-item>
            <el-form-item>
              <template #label>
                <span class="rdp-lbl">{{ $t('plat.ops.rdp.keyboardHook') }}<q-hint :text="$t('plat.ops.rdp.tip.keyboardHook')" /></span>
              </template>
              <el-switch v-model="form.rdp.keyboardHook" />
            </el-form-item>
            <el-form-item>
              <template #label>
                <span class="rdp-lbl">{{ $t('plat.ops.rdp.restrictedAdmin') }}<q-hint :text="$t('plat.ops.rdp.tip.restrictedAdmin')" /></span>
              </template>
              <el-switch v-model="form.rdp.restrictedAdmin" @change="onRdpRestrictedAdmin" />
            </el-form-item>
            <el-form-item>
              <template #label>
                <span class="rdp-lbl">{{ $t('plat.ops.rdp.remoteCredGuard') }}<q-hint :text="$t('plat.ops.rdp.tip.remoteCredGuard')" /></span>
              </template>
              <el-switch v-model="form.rdp.remoteCredGuard" @change="onRdpCredGuard" />
            </el-form-item>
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
import { computed, h, reactive, ref, watch } from 'vue'
import { ElIcon, ElMessage, ElMessageBox, ElTooltip } from 'element-plus'
import { Connection, FolderOpened, Plus, QuestionFilled } from '@element-plus/icons-vue'
import { t } from '../../utils/i18n'
import { errMsg } from '../../utils/errMsg'
import { createOpsHost, updateOpsHost, testOpsHostDraft } from '../../api/ops'
import { RDP_EXPERIENCES, defaultRdpOptions } from '../../utils/rdpOptions'
import HostTypeIcon from './HostTypeIcon.vue'

const props = defineProps({
  modelValue: { type: Boolean, default: false },
  host: { type: Object, default: null },
  groups: { type: Array, default: () => [] },
  defaultGroup: { type: String, default: '' }
})
const emit = defineEmits(['update:modelValue', 'saved', 'group-created'])

/** RDP 设置标签旁的小问号说明 */
const QHint = (props) => h(ElTooltip, { content: props.text, placement: 'top', showAfter: 120 },
  () => h(ElIcon, { class: 'rdp-q-ic' }, () => h(QuestionFilled)))
QHint.props = ['text']

const activeTab = ref('basic')
const saving = ref(false)
const testing = ref(false)

// RDP 设置联动：多屏只在全屏下有跨屏意义；受限管理员与远程凭据保护互斥（后者优先）
const onRdpFullScreen = (val) => { if (!val) form.rdp.multiMon = false }
const onRdpMultiMon = (val) => { if (val) form.rdp.fullScreen = true }
const onRdpRestrictedAdmin = (val) => { if (val) form.rdp.remoteCredGuard = false }
const onRdpCredGuard = (val) => { if (val) form.rdp.restrictedAdmin = false }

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
  proxyType: 'none',
  jumpHost: '',
  jumpPort: 22,
  jumpUser: '',
  jumpAuthType: 'password',
  jumpPassword: '',
  jumpKeyPath: '',
  jumpPassphrase: '',
  rdp: defaultRdpOptions()
})

const isRdp = computed(() => form.os === 'windows' && Number(form.port) !== 22)
const passwordRequired = computed(() => !props.host || props.host.authType !== 'password')
const proxyEnabled = computed(() => form.proxyType !== 'none')
const isSshProxy = computed(() => form.proxyType === 'ssh')

const PROXY_TYPES = ['none', 'ssh', 'socks5', 'http']
const defaultProxyPort = (type) => (type === 'socks5' ? 1080 : type === 'http' ? 8080 : 22)
const storedProxyType = computed(() => {
  const h = props.host
  if (!h) return 'none'
  const raw = String(h.proxyType || '').trim().toLowerCase()
  if (PROXY_TYPES.includes(raw)) return raw
  return h.jumpHost ? 'ssh' : 'none'
})
// 只有已存的是同一种代理方式，留空才表示沿用旧口令（切换方式时后端会清掉旧凭据）
const savedProxyPassword = computed(() => storedProxyType.value === form.proxyType && !!props.host?.hasJumpPassword)
const savedProxyPassphrase = computed(() => storedProxyType.value === 'ssh' && form.proxyType === 'ssh' && !!props.host?.hasJumpPassphrase)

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
  if (form.os === 'windows' && Number(form.port) !== 22) form.authType = 'password'
  form.env = h?.env || 'DEV'
  form.group = h ? (h.group || '') : (props.defaultGroup || '')
  form.note = h?.note || ''
  form.proxyType = storedProxyType.value
  form.jumpHost = h?.jumpHost || ''
  form.jumpPort = Number(h?.jumpPort) || defaultProxyPort(form.proxyType)
  form.jumpUser = h?.jumpUser || ''
  form.jumpAuthType = h?.jumpAuthType || 'password'
  form.jumpPassword = ''
  form.jumpKeyPath = h?.jumpKeyPath || ''
  form.jumpPassphrase = ''
  form.rdp = Object.assign(defaultRdpOptions(), h?.rdpOptions || {})
}

watch(() => [props.modelValue, props.host], ([open]) => {
  if (open) {
    activeTab.value = 'basic'
    resetForm()
  }
})

const onProxyTypeChange = (val) => {
  if (val === 'none') return
  form.jumpPort = defaultProxyPort(val)
  if (val === 'ssh') form.jumpAuthType = form.jumpAuthType || 'password'
}

// SSH / RDP 切换：端口、默认用户、认证方式与隧道随连接类型走
const onKindChange = (val) => {
  if (val === 'windows') {
    if (!form.port || Number(form.port) === 22) form.port = 3389
    if (!form.username || form.username === 'root') form.username = 'Administrator'
    form.authType = 'password'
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
  const rdp = isRdp.value
  const authType = rdp ? 'password' : form.authType
  const proxyType = form.proxyType === 'none' ? 'none' : form.proxyType
  const proxyOn = proxyType !== 'none'
  const sshProxy = proxyType === 'ssh'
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
    proxyType,
    jumpHost: proxyOn ? form.jumpHost.trim() : '',
    jumpPort: proxyOn ? (Number(form.jumpPort) || defaultProxyPort(proxyType)) : defaultProxyPort(proxyType),
    jumpUser: proxyOn ? form.jumpUser.trim() : '',
    jumpAuthType: sshProxy ? form.jumpAuthType : 'password',
    jumpKeyPath: sshProxy ? form.jumpKeyPath.trim() : ''
  }
  if (rdp) payload.rdpOptions = { ...form.rdp }
  if (authType === 'password') {
    if (form.password) payload.password = form.password
  } else if (form.passphrase) {
    payload.passphrase = form.passphrase
  }
  if (proxyOn) {
    if (sshProxy && form.jumpAuthType === 'key') {
      if (form.jumpPassphrase) payload.jumpPassphrase = form.jumpPassphrase
    } else if (form.jumpPassword) {
      payload.jumpPassword = form.jumpPassword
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
  const rdp = isRdp.value
  if (rdp || form.authType === 'password') {
    if (passwordRequired.value && !form.password) {
      ElMessage.warning(t('plat.host.passwordRequired'))
      return false
    }
  } else if (!form.keyPath.trim()) {
    ElMessage.warning(t('plat.host.keyRequired'))
    return false
  }
  if (form.proxyType !== 'none') {
    if (!form.jumpHost.trim()) {
      ElMessage.warning(t('plat.host.needProxyHost'))
      return false
    }
    const jp = Number(form.jumpPort)
    if (!Number.isFinite(jp) || jp < 1 || jp > 65535) {
      ElMessage.warning(t('plat.host.needJumpPort'))
      return false
    }
    if (form.proxyType === 'ssh') {
      if (!form.jumpUser.trim()) {
        ElMessage.warning(t('plat.host.needJumpUser'))
        return false
      }
      if (form.jumpAuthType === 'password') {
        if (!form.jumpPassword && !savedProxyPassword.value) {
          ElMessage.warning(t('plat.host.needJumpPassword'))
          return false
        }
      } else if (!form.jumpKeyPath.trim()) {
        ElMessage.warning(t('plat.host.needJumpKeyPath'))
        return false
      }
    }
  }
  return true
}

const showTestFailure = (message, title = t('plat.host.testFail')) => {
  ElMessageBox.alert(String(message || t('plat.host.testFail')), title, {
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
    const warning = String(res?.warning || '').trim()
    if (res?.ok) {
      ElMessage.success(t('plat.host.testOk', { ms: res.durationMs ?? 0 }))
      // 探测通过但命中 CredSSP 拦截等诊断：把原因和处理方法直接弹出来，别让用户到 mstsc 才看到报错
      if (warning) showTestFailure(warning, t('plat.host.testWarnTitle'))
    } else if (warning) {
      showTestFailure(warning, t('plat.host.testFail'))
    } else {
      showTestFailure(res?.message)
    }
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
.host-tabs { display: flex; flex-direction: column; }
.form-grid {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  column-gap: 20px;
  align-items: start;
}
.form-grid > .el-form-item { min-width: 0; margin-right: 0; }
.form-grid > .span-2 { grid-column: 1 / -1; }
/* 端口号靠左显示（Element Plus 数字输入默认居中，和主机等文本输入观感不一致） */
.host-port-field :deep(.el-input-number .el-input__inner) { text-align: left; }
/* 体验档位只有三档短文案，不需要拉满整行；限宽避免「框太长」 */
.rdp-exp-select { width: 200px; max-width: 100%; }
.host-tabs.is-rdp-tab :deep(.el-form-item__label) {
  height: auto; min-height: 32px; line-height: 1.25;
  white-space: normal; overflow: visible; text-overflow: clip;
}
.rdp-lbl { display: inline-flex; align-items: center; flex-wrap: wrap; gap: 2px 3px; min-width: 0; }
.rdp-lbl :deep(.rdp-q-ic) { font-size: 13px; color: var(--dc-text-dim); cursor: help; opacity: .85; flex-shrink: 0; }
.rdp-lbl:hover :deep(.rdp-q-ic) { color: var(--dc-primary); opacity: 1; }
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
