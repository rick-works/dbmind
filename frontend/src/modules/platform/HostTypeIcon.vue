<template>
  <el-icon class="host-type-icon">
    <Monitor v-if="rdp" />
    <svg
      v-else
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      stroke-width="1.8"
      stroke-linecap="round"
      stroke-linejoin="round"
      aria-hidden="true"
    >
      <rect x="2.5" y="4" width="19" height="16" rx="2.5" />
      <path d="M7.5 9.3 11 12.2l-3.5 2.9" />
      <path d="M12.8 15.1H17" />
    </svg>
  </el-icon>
</template>

<script setup>
import { computed } from 'vue'
import { Monitor } from '@element-plus/icons-vue'

const props = defineProps({
  os: { type: String, default: 'linux' }
})
const rdp = computed(() => props.os === 'windows')
</script>

<style scoped>
.host-type-icon { flex-shrink: 0; }
</style>
