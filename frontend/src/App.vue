<template>
  <el-config-provider :locale="epLocale">
    <!-- 工作区常驻：首页/服务器/设置/数据库之间切换只做激活/隐藏，不卸载组件，
         回来时原来的页签、输入、终端输出、滚动态等都还在（keep-alive 按组件类型缓存）。 -->
    <router-view v-slot="{ Component }">
      <keep-alive>
        <component :is="Component" />
      </keep-alive>
    </router-view>
  </el-config-provider>
</template>

<script setup>
import { computed } from 'vue'
import zhCn from 'element-plus/es/locale/lang/zh-cn'
import en from 'element-plus/es/locale/lang/en'
import { locale } from './utils/i18n'

// Element Plus 自带组件的文案（分页器、日期选择器、表格空态、确认框按钮…）
// 与业务文案是**两套**东西：业务文案走 utils/i18n 的字典，这里必须同步切过去，
// 否则切到英文后分页器、"暂无数据"这些还留着中文 —— 界面上就像"只切了一半"。
// 原来这里的 `:locale="zhCn"` 是写死的，等于把语言永久钉在中文上。
const epLocale = computed(() => (locale.value === 'en-US' ? en : zhCn))
</script>
