<template>
  <span class="ga-right">
    <el-tooltip :content="$t('nav.officialSite')" placement="bottom">
      <span class="ga-btn" @click="openExternal('https://www.dbmind.top/')"><NavIcon name="home" /></span>
    </el-tooltip>
    <el-tooltip :content="$t('nav.githubSite')" placement="bottom">
      <span class="ga-btn" @click="openExternal('https://github.com/rick-works/dbmind')"><NavIcon name="github" /></span>
    </el-tooltip>
    <!-- 资料库 / 知识库入口暂时隐藏（与 MainView 的 KNOWLEDGE_ENABLED 同步） -->
    <el-tooltip :content="$t('nav.ai')" placement="bottom">
      <span class="ga-btn" :class="{ active: aiActive }" @click="$emit('ai')">
        <AiMark :size="'calc(var(--dc-nav-icon, 16px) * 1.03)'" />
      </span>
    </el-tooltip>
    <el-tooltip :content="$t('sync.bgCenter')" placement="bottom">
      <span class="ga-btn" @click="goMain('tasks')"><NavIcon name="tasks" /></span>
    </el-tooltip>
    <el-tooltip :content="$t('nav.reloadApp')" placement="bottom">
      <span class="ga-btn" @click="reloadApp"><NavIcon name="refresh" /></span>
    </el-tooltip>
    <!-- 主题：浅色显示太阳、深色显示月亮（图标即当前外观）；点击按 跟随系统 → 浅色 → 深色 循环 -->
    <el-tooltip :content="themeTip" placement="bottom">
      <span class="ga-btn ga-theme-btn" :class="{ active: themeMode !== 'system' }" @click="cycleTheme"><NavIcon :name="themeIcon" /></span>
    </el-tooltip>
    <!-- 语言：中文界面显示「中」、英文界面显示「e」，点一下即切换 -->
    <el-tooltip :content="langTip" placement="bottom">
      <span class="ga-btn ga-lang-btn" @click="toggleLocale"><NavIcon :name="langIcon" /></span>
    </el-tooltip>
    <el-tooltip :content="$t('nav.update')" placement="bottom">
      <span class="ga-btn" @click="goMain('update')"><NavIcon name="update" /></span>
    </el-tooltip>
    <el-tooltip :content="$t('nav.settings')" placement="bottom">
      <span class="ga-btn" @click="$emit('settings')"><NavIcon name="settings" /></span>
    </el-tooltip>
  </span>
</template>

<script setup>
import { computed, onBeforeUnmount, ref } from 'vue'
import { useRouter } from 'vue-router'
import AiMark from './AiMark.vue'
import NavIcon from './NavIcon.vue'
import { openExternal } from '../utils/externalLinks'
import { locale, setLocale, t } from '../utils/i18n'
import {
  getThemeSettings, saveThemeSettings, applyTheme, resolveTheme, onResolvedThemeChange
} from '../utils/theme'

defineProps({
  aiActive: { type: Boolean, default: false }
})
defineEmits(['ai', 'settings'])

const router = useRouter()

const reloadApp = () => location.reload()
const goMain = (open) => router.push({ path: '/main', query: { open } })

// ===== 顶栏右侧：主题 / 语言 快速切换（与数据库工作区顶栏保持一致） =====
const themeMode = ref(getThemeSettings().mode)
const resolvedTheme = ref(resolveTheme(themeMode.value))
const offResolvedTheme = onResolvedThemeChange((v) => {
  resolvedTheme.value = v
  themeMode.value = getThemeSettings().mode
})
onBeforeUnmount(offResolvedTheme)
const themeIcon = computed(() => (resolvedTheme.value === 'dark' ? 'theme-night' : 'theme-day'))
const langIcon = computed(() => (locale.value === 'en-US' ? 'lang-en' : 'lang-zh'))
const themeTip = computed(() => {
  // 读取 locale 让切语言时提示文案跟着刷新
  void locale.value
  const mode = themeMode.value
  return t(mode === 'dark' ? 'nav.themeDark' : mode === 'light' ? 'nav.themeLight' : 'nav.themeSystem')
})
const cycleTheme = () => {
  const order = ['system', 'light', 'dark']
  const cur = getThemeSettings().mode
  const next = order[(order.indexOf(cur) + 1) % order.length]
  themeMode.value = saveThemeSettings({ mode: next }).mode
  applyTheme(themeMode.value)
}
const langTip = computed(() => t('nav.switchLang'))
const toggleLocale = () => setLocale(locale.value === 'en-US' ? 'zh-CN' : 'en-US')
</script>

<style scoped>
.ga-right { display: inline-flex; align-items: center; gap: 12px; margin-left: auto; flex-shrink: 0; padding-left: 14px; }
.ga-btn {
  width: 30px; height: 30px; padding: 0; border-radius: 8px;
  display: inline-flex; align-items: center; justify-content: center;
  cursor: pointer; color: var(--dc-text); transition: all .15s; user-select: none;
}
.ga-btn:hover { background: var(--dc-primary-wash); color: var(--dc-text-strong); }
.ga-btn.active { color: var(--dc-primary); background: var(--dc-primary-wash); }
/* 窄屏：图标间距收小，给同排的工作区入口与功能菜单留出空间（与各工作区顶栏配合） */
@media (max-width: 1160px) {
  .ga-right { gap: 6px; padding-left: 8px; }
  .ga-btn { width: 28px; height: 28px; }
}
</style>
