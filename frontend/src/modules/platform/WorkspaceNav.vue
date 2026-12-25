<template>
  <div class="ws-nav" role="navigation">
    <el-tooltip
      v-if="showSideToggle && (!expandOnly || sideHidden)"
      :content="$t(sideHidden ? expandLabel : collapseLabel)"
      placement="bottom"
    >
      <button
        type="button"
        class="ws-nav-item ws-side-toggle"
        @click="$emit('toggle-side')"
      >
        <el-icon><component :is="sideHidden ? Expand : Fold" /></el-icon>
      </button>
    </el-tooltip>
    <button
      v-for="w in items"
      :key="w.id"
      type="button"
      class="ws-nav-item"
      :class="{ active: active === w.id }"
      :title="$t(w.label)"
      @click="go(w.id)"
    >
      <el-icon><component :is="w.icon" /></el-icon>
      <span class="ws-nav-label">{{ $t(w.label) }}</span>
    </button>
  </div>
</template>

<script setup>
import { useRouter } from 'vue-router'
import { Odometer, Monitor, Coin, Link, Tools, Notebook, Fold, Expand } from '@element-plus/icons-vue'

defineProps({
  active: { type: String, default: '' },
  showSideToggle: { type: Boolean, default: false },
  sideHidden: { type: Boolean, default: false },
  expandOnly: { type: Boolean, default: false },
  collapseLabel: { type: String, default: 'tree.collapseTree' },
  expandLabel: { type: String, default: 'nav.expandSidebar' }
})
defineEmits(['toggle-side'])

const router = useRouter()
const items = [
  { id: 'home', label: 'plat.nav.home', icon: Odometer },
  { id: 'ops', label: 'plat.nav.servers', icon: Monitor },
  { id: 'database', label: 'plat.nav.database', icon: Coin },
  { id: 'api', label: 'plat.nav.api', icon: Link },
  { id: 'tools', label: 'plat.nav.tools', icon: Tools },
  { id: 'notes', label: 'plat.nav.notes', icon: Notebook }
]

const go = (id) => {
  if (id === 'database') {
    router.push('/main')
    return
  }
  if (id === 'api') {
    router.push('/api-test')
    return
  }
  if (id === 'tools') {
    router.push('/tools')
    return
  }
  if (id === 'notes') {
    router.push('/notes')
    return
  }
  router.push({ path: '/platform', query: id === 'home' ? {} : { tab: id } })
}
</script>

<style scoped>
.ws-nav {
  display: inline-flex; align-items: center; gap: 2px; flex-shrink: 0;
}
.ws-nav-item {
  display: inline-flex; align-items: center; gap: 5px;
  flex-shrink: 0; padding: 0 11px; height: 30px; min-height: 30px; line-height: 1;
  font-size: var(--dc-nav-fs, 14px); font-weight: 500; color: var(--dc-text);
  border: none; background: transparent; border-radius: 7px; cursor: pointer;
  transition: background .15s, color .15s; user-select: none;
}
.ws-nav-item:hover { background: var(--dc-bg-hover); color: var(--dc-text-strong); }
.ws-nav-item.active { color: var(--dc-primary); font-weight: 600; background: var(--dc-primary-wash); }
.ws-nav-item.active:hover { color: var(--dc-primary); background: var(--dc-primary-wash); }
.ws-nav-item .el-icon { font-size: calc(var(--dc-nav-fs, 14px) + 1px); line-height: 1; display: inline-flex; align-items: center; justify-content: center; flex: 0 0 auto; }
.ws-side-toggle { width: 30px; padding: 0; justify-content: center; color: var(--dc-text-dim); }
.ws-side-toggle:hover { color: var(--dc-primary); }
/* 窄屏（如 1024 / 小尺寸窗口）：工作区入口收成纯图标（悬停 title 提示），给同排的功能菜单和
   右侧图标组留出空间 —— 否则功能菜单连「更多」都放不下、被 overflow 裁掉 */
@media (max-width: 1160px) {
  .ws-nav { gap: 2px; }
  .ws-nav-item { padding: 0 7px; }
  .ws-nav-item .ws-nav-label { display: none; }
}
</style>
