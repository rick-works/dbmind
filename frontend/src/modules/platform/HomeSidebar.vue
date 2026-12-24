<template>
  <div class="home-side">
    <div class="hs-head">
      <div class="hs-title-wrap">
        <span class="hs-title">{{ $t('plat.myConnections') }}</span>
        <span class="hs-count">{{ shownTotal }}</span>
      </div>
    </div>

    <div class="hs-tools">
      <el-input
        v-model="search"
        clearable
        :prefix-icon="Search"
        class="tree-search"
        :placeholder="$t('plat.home.searchConns')"
        spellcheck="false"
      />
      <el-tooltip :content="$t('plat.ops.refresh')" placement="bottom">
        <button class="tree-tool" @click="onRefresh">
          <el-icon :class="{ 'is-spinning': spinning }"><Refresh /></el-icon>
        </button>
      </el-tooltip>
      <el-tooltip :content="$t('plat.collapseSide')" placement="bottom">
        <button class="tree-tool" @click="$emit('collapse')">
          <el-icon><Fold /></el-icon>
        </button>
      </el-tooltip>
    </div>

    <div class="hs-list">
      <template v-if="shownTotal">
        <button
          v-for="h in shownHosts"
          :key="'host-' + h.id"
          class="hs-row server"
          :title="`${h.name} · ${h.username}@${h.host}:${h.port}`"
          @click="$emit('open-host', h)"
        >
          <span class="hs-ic server"><HostTypeIcon :os="h.os" /></span>
          <span class="hs-main">
            <span class="hs-name">
              <span class="hs-name-text">{{ h.name }}</span>
              <em v-if="h.env" class="hs-env" :style="{ color: envColor(h.env), background: envColor(h.env) + '22' }">{{ envShort(h.env) }}</em>
            </span>
            <span class="hs-sub">{{ h.username }}@{{ h.host }}:{{ h.port }}</span>
          </span>
        </button>

        <button
          v-for="c in shownConns"
          :key="'conn-' + c.id"
          class="hs-row db"
          :title="c.host ? `${c.name} · ${c.host}:${c.port}` : c.name"
          @click="$emit('open-connection', c)"
        >
          <span class="hs-ic db"><DbLogo :type="c.type" :size="16" /></span>
          <span class="hs-main">
            <span class="hs-name">
              <span class="hs-name-text">{{ c.name }}</span>
              <em v-if="c.env" class="hs-env" :style="{ color: envColor(c.env), background: envColor(c.env) + '22' }">{{ envShort(c.env) }}</em>
            </span>
            <span class="hs-sub">{{ typeLabel(c.type) }}<template v-if="c.host"> · {{ c.host }}:{{ c.port }}</template></span>
          </span>
        </button>
      </template>

      <div v-else class="hs-empty">
        <div class="hs-empty-art"><el-icon><Connection /></el-icon></div>
        <p>{{ total ? $t('common.noMatch') : $t('plat.home.noConnections') }}</p>
        <span v-if="!total">{{ $t('plat.home.noConnectionsHint') }}</span>
      </div>
    </div>
  </div>
</template>

<script setup>
import { computed, ref, watch } from 'vue'
import { Fold, Refresh, Search, Connection } from '@element-plus/icons-vue'
import HostTypeIcon from './HostTypeIcon.vue'
import DbLogo from '../../common/DbLogo.vue'
import { envColor, envShort } from '../../utils/envs'
import { labelOf } from '../../types'

const props = defineProps({
  hosts: { type: Array, default: () => [] },
  connections: { type: Array, default: () => [] }
})
const emit = defineEmits(['open-host', 'open-connection', 'collapse', 'refresh'])

const search = ref('')
const spinning = ref(false)

const typeLabel = (type) => labelOf(type)
const total = computed(() => props.hosts.length + props.connections.length)

const q = computed(() => search.value.trim().toLowerCase())
const shownHosts = computed(() => {
  const k = q.value
  if (!k) return props.hosts
  return props.hosts.filter((h) =>
    [h.name, h.host, h.username, h.group, String(h.port ?? ''), h.os]
      .some((v) => String(v ?? '').toLowerCase().includes(k)))
})
const shownConns = computed(() => {
  const k = q.value
  if (!k) return props.connections
  return props.connections.filter((c) =>
    [c.name, c.host, c.type, typeLabel(c.type), c.group, String(c.port ?? '')]
      .some((v) => String(v ?? '').toLowerCase().includes(k)))
})
const shownTotal = computed(() => shownHosts.value.length + shownConns.value.length)

const onRefresh = () => {
  spinning.value = true
  emit('refresh')
}
// 数据重新加载后停转（props 引用随刷新更新）
watch(() => [props.hosts, props.connections], () => { spinning.value = false })
</script>

<style scoped>
.home-side { flex: 1; min-height: 0; display: flex; flex-direction: column; overflow: hidden; }
.hs-head { flex-shrink: 0; display: flex; align-items: center; justify-content: space-between; gap: 8px; height: 40px; padding: 0 14px; border-bottom: 1px solid var(--dc-border); }
.hs-title-wrap { display: flex; align-items: center; gap: 7px; min-width: 0; }
.hs-title { font-size: 13.5px; font-weight: 650; color: var(--dc-text-strong); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
.hs-count { flex-shrink: 0; font-size: 11px; line-height: 16px; padding: 0 7px; border-radius: 999px; color: var(--dc-text-dim); background: var(--dc-bg-hover); font-variant-numeric: tabular-nums; }

.hs-tools { flex-shrink: 0; display: flex; align-items: center; gap: 6px; padding: 8px 8px 9px; border-bottom: 1px solid var(--dc-border); }
.hs-tools .tree-tool { flex: 0 0 auto; width: 26px; height: 26px; box-sizing: border-box; padding: 0; border: 1px solid var(--dc-border); border-radius: 6px; background: var(--dc-bg-input); color: var(--dc-text-dim); cursor: pointer; display: inline-flex; align-items: center; justify-content: center; transition: color .15s, border-color .15s, background .15s; }
.hs-tools .tree-tool:hover { color: var(--dc-primary); border-color: var(--dc-primary-light); background: var(--dc-primary-wash); }
.hs-tools .tree-tool .el-icon { font-size: 14px; }
.hs-tools .tree-search :deep(.el-input__wrapper) {
  background: var(--dc-bg-input);
  box-shadow: inset 0 0 0 1px var(--dc-border-strong), 0 1px 3px var(--dc-shadow-sm);
  border-radius: 8px;
  padding: 2px 10px;
  transition: box-shadow .2s, border-color .2s;
}
.hs-tools .tree-search :deep(.el-input__wrapper:hover) { box-shadow: inset 0 0 0 1px var(--dc-border-hover), 0 1px 3px var(--dc-shadow-sm); }
.hs-tools .tree-search :deep(.el-input__wrapper.is-focus) { box-shadow: inset 0 0 0 1px var(--dc-primary), 0 0 0 3px var(--dc-primary-wash); }
.hs-tools .tree-search :deep(.el-input__inner) { font-size: 13px; color: var(--dc-text); }
.hs-tools .tree-search :deep(.el-input__prefix-inner) { color: var(--dc-text-weak); font-size: 14px; }
.hs-tools .tree-search :deep(.el-input__inner::placeholder) { color: var(--dc-text-weak); font-size: 13px; }
.hs-tools .tree-search :deep(.el-input__clear) { color: var(--dc-text-weak); }
.hs-tools .tree-search :deep(.el-input__clear:hover) { color: var(--dc-text-dim); }
.is-spinning { animation: hs-spin .9s linear infinite; }
@keyframes hs-spin { to { transform: rotate(360deg); } }

.hs-list { flex: 1; min-height: 0; overflow-y: auto; overflow-x: hidden; padding: 8px; display: flex; flex-direction: column; gap: 6px; }
.hs-row { display: flex; align-items: center; gap: 9px; width: 100%; min-width: 0; padding: 8px 9px; border: 1px solid var(--dc-border-soft); border-radius: 9px; background: var(--dc-bg-soft); color: inherit; font: inherit; text-align: left; cursor: pointer; transition: border-color .15s, background .15s; }
.hs-row:hover { border-color: var(--dc-primary); background: var(--dc-bg-hover); }
.hs-ic { width: 28px; height: 28px; flex-shrink: 0; display: flex; align-items: center; justify-content: center; border-radius: 8px; }
.hs-ic.server { color: var(--dc-primary); background: var(--dc-primary-wash); font-size: 15px; }
.hs-ic.db { background: rgba(74, 222, 128, .13); }
.hs-main { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 1px; }
.hs-name { display: flex; align-items: center; gap: 5px; min-width: 0; }
.hs-name-text { font-size: 12.5px; font-weight: 600; color: var(--dc-text-strong); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.hs-env { flex-shrink: 0; font-style: normal; font-weight: 600; font-size: 10px; line-height: 15px; padding: 0 5px; border-radius: 4px; }
.hs-sub { font-size: 11px; line-height: 1.35; color: var(--dc-text-dim); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }

.hs-empty { display: flex; flex-direction: column; align-items: center; gap: 6px; padding: 36px 14px; text-align: center; font-size: 12px; color: var(--dc-text-dim); }
.hs-empty-art { width: 42px; height: 42px; display: flex; align-items: center; justify-content: center; border-radius: 13px; font-size: 20px; color: var(--dc-primary); background: var(--dc-primary-wash); }
.hs-empty p { margin: 4px 0 0; font-size: 13px; font-weight: 600; color: var(--dc-text); }
.hs-empty span { line-height: 1.55; }
</style>
