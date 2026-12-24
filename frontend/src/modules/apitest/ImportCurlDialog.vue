<template>
  <el-dialog
    :model-value="modelValue"
    :title="$t('apitest.importCurlTitle')"
    width="720px"
    top="8vh"
    append-to-body
    class="import-curl-dialog"
    @update:model-value="$emit('update:modelValue', $event)"
  >
    <div class="ic-body">
      <div class="ic-tip">{{ $t('apitest.importCurlTip') }}</div>
      <el-input
        v-model="text"
        type="textarea"
        :rows="9"
        resize="none"
        class="ic-input"
        spellcheck="false"
        :placeholder="$t('apitest.importCurlPlaceholder')"
      />
      <div v-if="text.trim()" class="ic-result">
        <template v-if="parsed.ok">
          <div class="ic-head">
            <span class="ic-ok"><el-icon><CircleCheckFilled /></el-icon>{{ $t('apitest.importCurlParsed') }}</span>
            <span class="method-tag" :data-method="parsed.req.method">{{ parsed.req.method }}</span>
            <span class="ic-url" :title="parsed.req.url">{{ parsed.req.url }}</span>
          </div>
          <div class="ic-meta">
            <span v-if="parsed.req.headers.length">{{ $t('apitest.importCurlHeaders', { n: parsed.req.headers.length }) }}</span>
            <span v-if="parsed.req.bodyType !== 'none'">{{ $t('apitest.importCurlBody', { type: parsed.req.bodyType }) }}</span>
            <span>{{ $t('apitest.importCurlTimeout', { ms: parsed.req.timeoutMs }) }}</span>
            <span v-if="parsed.req.auth.type !== 'none'">{{ $t('apitest.importCurlAuth', { type: parsed.req.auth.type }) }}</span>
          </div>
        </template>
        <div v-else class="ic-error">
          <el-icon><WarningFilled /></el-icon>
          <span>{{ parsed.error }}</span>
        </div>
      </div>
    </div>
    <template #footer>
      <el-button @click="$emit('update:modelValue', false)">{{ $t('plat.common.cancel') }}</el-button>
      <el-button type="primary" class="ic-submit" :disabled="!parsed.ok" @click="submit">
        {{ $t('apitest.importCurlSubmit') }}
      </el-button>
    </template>
  </el-dialog>
</template>

<script setup>
import { computed, ref, watch } from 'vue'
import { CircleCheckFilled, WarningFilled } from '@element-plus/icons-vue'
import { parseCurl, addParsedRequest } from './store'

const props = defineProps({ modelValue: { type: Boolean, default: false } })
const emit = defineEmits(['update:modelValue', 'imported'])

const text = ref('')
const parsed = computed(() => {
  const raw = text.value.trim()
  if (!raw) return { ok: false, error: '' }
  return parseCurl(raw)
})

watch(() => props.modelValue, (open) => {
  if (open) text.value = ''
})

const submit = () => {
  if (!parsed.value.ok) return
  const req = addParsedRequest(parsed.value.req)
  if (!req) return
  emit('imported', req)
  emit('update:modelValue', false)
}
</script>

<style scoped>
:global(.el-dialog.import-curl-dialog) {
  display: flex; flex-direction: column; overflow: hidden;
  height: min(520px, calc(100vh - 24px));
}
:global(.el-overlay-dialog .el-dialog.import-curl-dialog > .el-dialog__body) {
  flex: 1 1 auto; min-height: 0; display: flex; flex-direction: column; overflow: hidden;
}
.ic-body { flex: 1 1 auto; min-height: 0; display: flex; flex-direction: column; gap: 10px; }
.ic-tip { flex: none; font-size: 12.5px; color: var(--dc-text-dim); line-height: 1.6; }
.ic-input { flex: 1 1 auto; min-height: 140px; display: flex; flex-direction: column; }
.ic-input :deep(.el-textarea__inner) {
  flex: 1 1 auto;
  height: 100%;
  min-height: 140px;
  background: var(--dc-bg-input);
  box-shadow: inset 0 0 0 1px var(--dc-border);
  color: var(--dc-text);
  font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
  font-size: 12.5px;
  line-height: 1.55;
  border-radius: 8px;
}
.ic-input :deep(.el-textarea__inner:focus) { box-shadow: inset 0 0 0 1px var(--dc-primary), 0 0 0 3px var(--dc-primary-wash); }
.ic-result { flex: none; border: 1px solid var(--dc-border); border-radius: 8px; padding: 10px 12px; background: var(--dc-bg-soft); }
.ic-head { display: flex; align-items: center; gap: 8px; min-width: 0; }
.ic-ok { display: inline-flex; align-items: center; gap: 4px; font-size: 12.5px; font-weight: 600; color: var(--dc-success); flex-shrink: 0; }
.ic-url { flex: 1; min-width: 0; font-size: 12.5px; color: var(--dc-text); font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.ic-meta { margin-top: 8px; display: flex; flex-wrap: wrap; gap: 12px; font-size: 12px; color: var(--dc-text-dim); }
.ic-error { display: flex; align-items: center; gap: 6px; color: var(--dc-danger); font-size: 12.5px; }
.method-tag {
  display: inline-flex; align-items: center; justify-content: center; flex-shrink: 0;
  height: 18px; min-width: 44px; padding: 0 5px; border-radius: 4px;
  font-size: 10.5px; font-weight: 700; letter-spacing: .2px;
  font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
  background: var(--dc-bg-soft); color: var(--dc-text-dim);
}
.method-tag[data-method="GET"] { color: var(--dc-success); background: rgba(61, 220, 151, .14); }
.method-tag[data-method="POST"] { color: #f5b34d; background: rgba(245, 179, 77, .16); }
.method-tag[data-method="PUT"] { color: #a78bfa; background: rgba(167, 139, 250, .16); }
.method-tag[data-method="DELETE"] { color: var(--dc-danger); background: rgba(255, 97, 97, .15); }
.method-tag[data-method="PATCH"] { color: #22d3ee; background: rgba(34, 211, 238, .14); }
</style>
