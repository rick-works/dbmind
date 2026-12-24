<template>
  <WelcomeBoard>
    <button type="button" class="action-card host" @click="$emit('new-host')">
      <span class="ac-ic"><Monitor /></span>
      <span class="ac-body">
        <span class="ac-title">{{ $t('plat.home.actHost') }}</span>
        <span class="ac-hint">{{ $t('plat.home.actHostHint') }}</span>
      </span>
      <el-icon class="ac-arrow"><ArrowRight /></el-icon>
    </button>

    <button type="button" class="action-card db" @click="$emit('new-db')">
      <span class="ac-ic"><Coin /></span>
      <span class="ac-body">
        <span class="ac-title">{{ $t('plat.home.actDb') }}</span>
        <span class="ac-hint">{{ $t('plat.home.actDbHint') }}</span>
      </span>
      <el-icon class="ac-arrow"><ArrowRight /></el-icon>
    </button>

    <button type="button" class="action-card settings" @click="$emit('settings')">
      <span class="ac-ic"><Setting /></span>
      <span class="ac-body">
        <span class="ac-title">{{ $t('plat.home.actSettings') }}</span>
        <span class="ac-hint">{{ $t('plat.home.actSettingsHint') }}</span>
      </span>
      <el-icon class="ac-arrow"><ArrowRight /></el-icon>
    </button>
  </WelcomeBoard>
</template>

<script setup>
import { Monitor, Coin, ArrowRight, Setting } from '@element-plus/icons-vue'
import WelcomeBoard from './WelcomeBoard.vue'

defineEmits(['new-host', 'new-db', 'settings'])
</script>
