<template>
  <!-- 桌面壳自绘窗口按钮：仅桌面端且非 macOS 渲染（macOS 保留系统红绿灯，不重复一组）。
       图形用内联 SVG，描边跟随主题色，尺寸与顶栏右侧图标一致（--dc-nav-icon）。 -->
  <div v-if="isDesktop && !isMacShell" class="win-acts">
    <button class="win-act" type="button" :title="$t('win.minimize')" @click="winMinimize">
      <svg viewBox="0 0 12 12" aria-hidden="true"><path d="M2.5 6h7" /></svg>
    </button>
    <button class="win-act" type="button" :title="winMaximized ? $t('win.restore') : $t('win.maximize')" @click="winToggleMax">
      <svg v-if="winMaximized" viewBox="0 0 12 12" aria-hidden="true">
        <path d="M4 4V2.5h5.5V8H8" />
        <rect x="2" y="4.5" width="5.5" height="5.5" rx="0.5" />
      </svg>
      <svg v-else viewBox="0 0 12 12" aria-hidden="true"><rect x="2.5" y="2.5" width="7" height="7" rx="0.5" /></svg>
    </button>
    <button class="win-act is-close" type="button" :title="$t('win.close')" @click="winClose">
      <svg viewBox="0 0 12 12" aria-hidden="true"><path d="M2.8 2.8l6.4 6.4M9.2 2.8l-6.4 6.4" /></svg>
    </button>
  </div>
</template>

<script setup>
import { isDesktop, isMacShell, winMaximized, winMinimize, winToggleMax, winClose } from '../utils/desktopChrome'
</script>

<style scoped>
.win-acts { flex: 0 0 auto; align-self: stretch; display: flex; align-items: stretch; }
/* 窗口按钮：图标 16px 与右侧图标组一致；贴右排布（顶栏在桌面端 padding-right 归零） */
.win-act {
  width: 56px; height: 100%; flex-shrink: 0;
  display: inline-flex; align-items: center; justify-content: center;
  border: none; background: transparent; padding: 0; cursor: pointer;
  color: var(--dc-text-dim);
  transition: background .15s ease, color .15s ease;
}
.win-act svg { width: var(--dc-nav-icon, 16px); height: var(--dc-nav-icon, 16px); fill: none; stroke: currentColor; stroke-width: 1.4; }
.win-act:hover { background: var(--dc-bg-hover); color: var(--dc-text); }
.win-act.is-close:hover { background: #e81123; color: #fff; }
</style>
