<template>
  <aside class="ai-panel">
    <header class="ai-head">
      <div class="ai-brand">
        <span class="ai-brand-ic"><AiMark :size="13" /></span>
        <span class="ai-brand-name">{{ $t('plat.ai.title') }}</span>
      </div>
      <div class="ai-head-right">
        <el-tooltip v-if="host" :content="$t('plat.ai.newChat')" placement="bottom">
          <button class="dc-btn-icon" type="button" :disabled="working" @click="newSession">
            <el-icon><EditPen /></el-icon>
          </button>
        </el-tooltip>
        <el-tooltip v-if="host" :content="$t('plat.ai.mateTip')" placement="bottom">
          <button class="dc-btn-icon ai-head-mate" type="button" :aria-label="$t('plat.ai.memory')" @click="openMate">
            <el-icon><Bell /></el-icon>
          </button>
        </el-tooltip>
        <el-tooltip v-if="host" :content="$t('plat.ai.history')" placement="bottom">
          <button class="dc-btn-icon" :class="{ active: histOpen }" type="button" @click="histOpen = !histOpen">
            <el-icon><Clock /></el-icon>
          </button>
        </el-tooltip>
        <slot name="close" />
      </div>
    </header>

    <div v-if="!host" class="ai-empty">
      <span class="empty-ic" aria-hidden="true"><AiMark :size="22" /></span>
      <div class="empty-title">{{ $t('plat.ai.noHost') }}</div>
      <div class="empty-points">
        <div class="empty-point">{{ $t('plat.ai.noHostPoint1') }}</div>
        <div class="empty-point">{{ $t('plat.ai.noHostPoint2') }}</div>
        <div class="empty-point">{{ $t('plat.ai.noHostPoint3') }}</div>
      </div>
    </div>

    <template v-else>
      <div class="ai-context">
        <span class="ctx-dot"></span>
        <span class="ctx-label">{{ $t('plat.ai.context') }}</span>
        <span class="ctx-host">{{ host.name }}</span>
        <span class="ctx-addr">{{ host.username }}@{{ host.host }}</span>
      </div>

      <!-- 历史会话浮层：窄面板里用抽屉而不是常驻侧栏，避免把对话区挤没 -->
      <div v-if="histOpen" class="hist-mask" @click="histOpen = false">
        <div class="hist-drawer" @click.stop>
          <div class="hist-head">
            <span class="hist-title">{{ $t('plat.ai.history') }}</span>
            <button type="button" class="hist-close" @click="histOpen = false">
              <el-icon><Close /></el-icon>
            </button>
          </div>
          <div class="hist-list">
            <button
              v-for="s in sessionsSorted"
              :key="s.id"
              type="button"
              class="hist-item"
              :class="{ active: s.id === activeSessionId }"
              :title="s.title || $t('plat.ai.newChat')"
              @click="openSession(s.id)"
            >
              <span class="hist-item-tx">{{ s.title || $t('plat.ai.newChat') }}</span>
              <span class="hist-item-day">{{ dayOf(s.updatedAt) }}</span>
              <span
                class="hist-del"
                :title="$t('plat.ai.deleteSession')"
                @click.stop="deleteSession(s.id)"
              >
                <el-icon><Delete /></el-icon>
              </span>
            </button>
            <div v-if="!sessionsSorted.length" class="hist-empty">{{ $t('plat.ai.historyEmpty') }}</div>
          </div>
        </div>
      </div>

      <div ref="scrollEl" class="ai-view">
        <!-- 欢迎态：不放 logo，标题 + 示例（Ask / Agent 各一组） -->
        <div v-if="!session.messages.length && !working && !errText" class="ai-welcome">
          <div class="welcome-hero">
            <span class="welcome-kicker">DBMind</span>
            <div class="welcome-title">{{ $t('plat.ai.emptyTitle') }}</div>
            <div class="welcome-sub">{{ $t('plat.ai.empty') }}</div>
          </div>
          <div class="ai-samples">
            <div class="sample-group">
              <div class="sample-group-title">{{ $t('plat.ai.modeAsk') }} · {{ $t('plat.ai.modeAskHint') }}</div>
              <button v-for="s in askSamples" :key="s" class="sample-chip" @click="pickSample(s, 'ask')">{{ s }}</button>
            </div>
            <div class="sample-group">
              <div class="sample-group-title">{{ $t('plat.ai.modeAct') }} · {{ $t('plat.ai.modeActHint') }}</div>
              <button v-for="s in actSamples" :key="s" class="sample-chip sample-act" @click="pickSample(s, 'act')">{{ s }}</button>
            </div>
          </div>
        </div>

        <!-- 上下文压缩提示条：更早的对话已压成摘要 -->
        <div v-if="session.summary && session.messages.length" class="ctx-summary-bar">
          <div class="ctx-summary-row">
            <el-icon class="ctx-summary-ic"><DocumentCopy /></el-icon>
            <span class="ctx-summary-tx">
              {{ summaryCount ? $t('ai.ctxCompressed', { n: summaryCount }) : $t('ai.ctxCompressedGeneric') }}
            </span>
            <button type="button" class="ctx-summary-link" @click="summaryOpen = !summaryOpen">
              {{ summaryOpen ? $t('ai.ctxSummaryHide') : $t('ai.ctxSummaryShow') }}
            </button>
          </div>
          <div v-if="summaryOpen" class="ctx-summary-body">
            <div class="ctx-summary-hint">{{ $t('ai.ctxSummaryHint') }}</div>
            <div class="ctx-summary-md md-body" v-html="renderMd(session.summary)"></div>
          </div>
        </div>

        <!-- 对话消息流：消息上方一行头像 + 角色名；用户气泡靠右，助手内容靠左铺开 -->
        <template v-for="(m, mi) in session.messages" :key="m.id">
          <div v-if="m.role === 'user'" class="turn user-turn">
            <div class="turn-head">
              <span class="turn-avatar" aria-hidden="true"><el-icon :size="12"><User /></el-icon></span>
              <span class="turn-role">{{ $t('ai.me') }}</span>
            </div>
            <!-- 编辑态：改完直接按原模式重发，这条之后的问答全部作废 -->
            <div v-if="editingIndex === mi" class="turn-edit">
              <el-input v-model="editingText" type="textarea" :rows="4" resize="none"
                        class="turn-edit-input" @keydown.enter.exact.prevent="submitEdit" />
              <div class="turn-edit-acts">
                <el-button size="small" text @click="cancelEdit">{{ $t('common.cancel') }}</el-button>
                <el-button size="small" type="primary" :disabled="!editingText.trim() || working"
                           @click="submitEdit">{{ $t('ai.resend') }}</el-button>
              </div>
            </div>
            <template v-else>
              <div class="user-bubble">
                <span class="turn-mode" :class="'m-' + m.mode">{{ m.mode === 'ask' ? $t('plat.ai.modeAsk') : $t('plat.ai.modeAct') }}</span>
                <span class="msg-text">{{ m.content }}</span>
              </div>
              <!-- 气泡下方：编辑 / 复制（悬停出现，与数据库 AI 面板一致） -->
              <div class="turn-tools">
                <button type="button" class="turn-tool" :title="$t('ai.editMsg')" :disabled="working" @click="startEdit(mi)">
                  <el-icon><EditPen /></el-icon>
                </button>
                <button type="button" class="turn-tool" :title="$t('ai.copyMsg')" @click="copyMsg(m)">
                  <el-icon><DocumentCopy /></el-icon>
                </button>
              </div>
            </template>
          </div>

          <div v-else class="turn ai-turn">
            <div class="turn-head">
              <span class="turn-avatar is-ai" aria-hidden="true"><AiMark :size="13" /></span>
              <span class="turn-role">{{ $t('nav.ai') }}</span>
            </div>
            <!-- 问答 -->
            <template v-if="m.kind === 'ask'">
              <!-- 深度思考 / 工具行：CodeBuddy 风活动时间线（只往下追加）：
                   深度思考折叠成一行，展开是左侧细竖线 + 缩进灰字；只读排查是一行工具行，点开看输出。 -->
              <div v-if="askActivity(m).length || m.streaming" class="think-list">
                <template v-for="(it, i) in askActivity(m)" :key="i">
                  <div v-if="it.kind === 'think'" class="think-wrap"
                       :class="{ 'is-open': it.open, 'is-live': it.live }">
                    <button type="button" class="think-head" @click="it.open = !it.open">
                      <span class="think-ic" aria-hidden="true">
                        <svg viewBox="0 0 24 24" width="15" height="15" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">
                          <rect x="3.2" y="3.2" width="17.6" height="17.6" rx="5" />
                          <circle cx="12" cy="12" r="1.5" fill="currentColor" stroke="none" />
                          <path d="M7.2 10.4c.5-1.9 1.9-3.3 3.8-3.8" />
                          <path d="M13.6 7.1c1.9.5 3.3 1.9 3.8 3.8" />
                          <path d="M16.9 13.6c-.5 1.9-1.9 3.3-3.8 3.8" />
                          <path d="M10.4 16.9c-1.9-.5-3.3-1.9-3.8-3.8" />
                        </svg>
                      </span>
                      <span class="think-label">{{ $t('plat.ai.deepThink') }}</span>
                      <el-icon class="think-caret"><ArrowRight /></el-icon>
                    </button>
                    <div v-if="it.open" class="think-body">
                      <div v-if="it.text" class="think-text">{{ it.text }}</div>
                      <div v-else class="think-text is-wait">{{ $t('plat.ai.analysisRunning') }}</div>
                    </div>
                  </div>
                  <div v-else-if="it.kind === 'probe'" class="probe-wrap"
                       :class="{ 'is-open': it.open, 'is-bad': it.ok === false }">
                    <button type="button" class="probe-row" @click="it.open = !it.open">
                      <span class="probe-ic" aria-hidden="true">
                        <svg viewBox="0 0 24 24" width="15" height="15" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">
                          <rect x="3.2" y="3.2" width="17.6" height="17.6" rx="4" />
                          <path d="m7.5 9.5 3.2 2.5-3.2 2.5" />
                          <path d="M12.6 14.5h3.6" />
                        </svg>
                      </span>
                      <span class="probe-cmd">{{ it.command }}</span>
                      <el-icon class="probe-caret"><ArrowRight /></el-icon>
                      <span v-if="it.durationMs" class="probe-ms">{{ it.durationMs }}ms</span>
                    </button>
                    <div v-if="it.open" class="probe-card">
                      <pre class="probe-out">{{ it.stdout || '' }}</pre>
                    </div>
                  </div>
                </template>
              </div>
              <div v-if="m.content || m.liveAnswer" class="ai-answer md-body" v-html="renderMd(m.liveAnswer || m.content)"></div>
              <div v-else-if="m.streaming" class="stream-wait">
                <span class="dot"></span><span class="dot"></span><span class="dot"></span>
              </div>
              <div v-if="m.error" class="msg-note">{{ m.error }}</div>
              <AiUsageNote v-if="m.usage" :usage="m.usage" align="left" />
            </template>

            <!-- 执行计划（Agent） -->
            <template v-else>
              <div v-if="m.analysis || m.liveThink || m.streaming" class="think-wrap"
                   :class="{ 'is-open': isAnaOpen(m.id) || (m.streaming && !m.run), 'is-live': m.streaming && !m.run }">
                <button
                  type="button"
                  class="think-head"
                  :class="{ 'as-static': m.streaming && !m.run }"
                  :title="isAnaOpen(m.id) ? $t('plat.ai.collapse') : $t('plat.ai.expand')"
                  @click="!(m.streaming && !m.run) && toggleAna(m.id)"
                >
                  <span class="think-ic" aria-hidden="true">
                    <svg viewBox="0 0 24 24" width="15" height="15" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">
                      <rect x="3.2" y="3.2" width="17.6" height="17.6" rx="5" />
                      <circle cx="12" cy="12" r="1.5" fill="currentColor" stroke="none" />
                      <path d="M7.2 10.4c.5-1.9 1.9-3.3 3.8-3.8" />
                      <path d="M13.6 7.1c1.9.5 3.3 1.9 3.8 3.8" />
                      <path d="M16.9 13.6c-.5 1.9-1.9 3.3-3.8 3.8" />
                      <path d="M10.4 16.9c-1.9-.5-3.3-1.9-3.8-3.8" />
                    </svg>
                  </span>
                  <span class="think-label">{{ $t('plat.ai.deepThink') }}</span>
                  <el-icon class="think-caret"><ArrowRight /></el-icon>
                </button>
                <div v-if="isAnaOpen(m.id) || (m.streaming && !m.run)" class="think-body">
                  <template v-for="(part, i) in actThinkingParts(m)" :key="i">
                    <div class="think-text">{{ part }}</div>
                  </template>
                  <div v-if="!actThinkingParts(m).length" class="think-text is-wait">{{ $t('plat.ai.analysisRunning') }}</div>
                </div>
              </div>

              <template v-if="m.run">
                <div class="ai-plan-head">
                  <span class="status-badge" :class="'st-' + m.run.status">{{ $t('plat.status.' + m.run.status) }}</span>
                  <span class="plan-summary">{{ m.run.summary || $t('plat.ai.planDone', { n: (m.run.steps || []).length }) }}</span>
                </div>
                <div class="plan-hint">
                  <el-icon><Warning /></el-icon>
                  <span>{{ m.run.autoRun ? $t('plat.ai.actHint') : $t('plat.ai.planOnly') }}</span>
                </div>

                <div
                  v-for="step in visibleSteps(m.run)"
                  :key="step.id"
                  class="step-card"
                  :class="['sc-' + step.risk, 'ss-' + step.status]"
                >
                  <div class="sc-head">
                    <span class="sc-seq">{{ step.seq }}</span>
                    <span class="sc-title">{{ step.title }}</span>
                    <span class="risk-badge" :class="'rk-' + step.risk">{{ $t('plat.risk.' + step.risk) }}</span>
                    <span class="step-status" :class="'st-' + step.status">{{ $t('plat.step.' + step.status) }}</span>
                  </div>
                  <pre class="sc-cmd">{{ step.command }}</pre>
                  <div v-if="step.explain" class="sc-explain">{{ step.explain }}</div>
                  <div v-if="step.verifyCommand" class="sc-verify">
                    <span>{{ $t('plat.ai.verify') }}</span>
                    <code>{{ step.verifyCommand }}</code>
                  </div>
                  <template v-if="step.status === 'pending'">
                    <div v-if="step.id === firstPendingId(m.run)" class="confirm-bar">
                      <span class="cf-prompt">
                        <el-icon><WarningFilled /></el-icon>
                        <span>{{ $t('plat.ai.confirmCommand') }}</span>
                      </span>
                      <div class="cf-actions">
                        <button type="button" class="cf-btn" :disabled="busyId !== ''" @click="rejectStep(m, step)">
                          {{ $t('plat.step.reject') }}
                        </button>
                        <button type="button" class="cf-btn" :disabled="busyId !== ''" @click="allowSessionStep(m, step)">
                          {{ $t('plat.ai.allowSession') }}
                        </button>
                        <button type="button" class="cf-btn cf-primary" :disabled="busyId !== ''" @click="approveStep(m, step)">
                          <el-icon v-if="busyId === step.id" class="spin"><Loading /></el-icon>
                          <span>{{ $t('plat.step.allow') }}</span>
                          <span class="cf-key" aria-hidden="true">↵</span>
                        </button>
                      </div>
                    </div>
                    <div v-else class="sc-confirm-tip">{{ $t('plat.step.waitingPrev') }}</div>
                  </template>
                  <template v-else>
                    <pre v-if="step.stdout" class="sc-out">{{ step.stdout }}</pre>
                    <div v-if="step.error" class="sc-error">{{ step.error }}</div>
                    <div v-if="step.status === 'rejected'" class="sc-rejected">{{ $t('plat.step.rejectedHint') }}</div>
                  </template>
                </div>
              </template>

              <div v-if="m.streaming" class="planning">
                <el-icon class="spin"><Loading /></el-icon>
                <span>{{ m.run ? $t('plat.ai.actRunning') : $t('plat.ai.planning') }}</span>
              </div>
              <div v-if="m.error" class="msg-note">{{ m.error }}</div>
              <AiUsageNote v-if="m.usage || (m.run && m.run.usage)" :usage="m.usage || m.run.usage" align="left" />
            </template>
          </div>
        </template>

        <div v-if="errText" class="plan-error">
          <div class="err-title"><el-icon><Warning /></el-icon>{{ $t('plat.ai.planFail') }}</div>
          <pre>{{ errText }}</pre>
          <el-button v-if="aiHint" size="small" @click="$emit('open-settings')">{{ $t('plat.ai.goSettings') }}</el-button>
        </div>
      </div>

      <div class="ai-composer">
        <div class="composer-box">
          <el-input
            v-model="goal"
            type="textarea"
            :rows="3"
            resize="none"
            class="composer-textarea"
            :disabled="working"
            :placeholder="mode === 'ask' ? $t('plat.ai.askPlaceholder') : $t('plat.ai.actPlaceholder')"
            @keydown="onKeydown"
          />
          <div class="composer-bar">
            <div class="mode-switch">
              <button
                type="button"
                class="mode-btn"
                :class="{ active: mode === 'ask' }"
                :title="$t('plat.ai.modeAskHint')"
                @click="mode = 'ask'"
              >
                <el-icon><ChatDotRound /></el-icon>
                <span>{{ $t('plat.ai.modeAsk') }}</span>
              </button>
              <button
                type="button"
                class="mode-btn"
                :class="{ active: mode === 'act' }"
                :title="$t('plat.ai.modeActHint')"
                @click="mode = 'act'"
              >
                <el-icon><Aim /></el-icon>
                <span>{{ $t('plat.ai.modeAct') }}</span>
              </button>
            </div>
            <el-dropdown trigger="click" placement="top-end" popper-class="ai-model-dropdown" @command="pickModel">
              <button class="composer-pick" type="button" :title="currentModelLabel">
                <el-icon><Cpu /></el-icon>
                <span class="composer-pick-tx">{{ currentModelLabel }}</span>
                <el-icon class="composer-pick-caret"><ArrowDown /></el-icon>
              </button>
              <template #dropdown>
                <div class="ai-dd-head">{{ $t('ai.pickModel') }}</div>
                <el-dropdown-menu class="ai-model-menu">
                  <el-dropdown-item command="auto" :class="{ active: selectedModelId === 'auto' }">
                    <span class="skills-name">{{ $t('ai.modelAuto') }}</span>
                    <el-icon v-if="selectedModelId === 'auto'" class="skills-check"><Select /></el-icon>
                  </el-dropdown-item>
                  <el-dropdown-item
                    v-for="m in aiModels"
                    :key="m.id"
                    :command="m.id"
                    :class="{ active: selectedModelId === m.id }"
                  >
                    <span class="skills-name">{{ m.name || m.model }}</span>
                    <el-icon v-if="selectedModelId === m.id" class="skills-check"><Select /></el-icon>
                  </el-dropdown-item>
                </el-dropdown-menu>
              </template>
            </el-dropdown>
            <AiContextMeter
              :usage="ctxUsage"
              :busy="compressing"
              :can-compress="canCompress"
              @compress="compressContext(false)"
            />
            <!-- 语音输入：与数据库 AI 面板同一套（Web Speech API，仅浏览器且 API 可用时显示） -->
            <button v-if="voiceUsable" class="voice-btn" :class="{ listening }" type="button"
                    :title="listening ? $t('ai.voiceStop') : $t('ai.voiceStart')" @click="toggleVoice">
              <el-icon :size="14"><Microphone /></el-icon>
            </button>
            <el-button
              type="primary"
              class="composer-run"
              :class="{ 'is-stop': working }"
              :disabled="!working && !goal.trim()"
              :title="working ? $t('ai.stopGen') : $t('plat.ai.plan')"
              :aria-label="working ? $t('ai.stopGen') : $t('plat.ai.plan')"
              @click="working ? stopWorking() : submit()"
            >
              <span v-if="working" class="stop-sq" />
              <el-icon v-else><Promotion /></el-icon>
            </el-button>
          </div>
        </div>
        <div class="composer-hint">{{ $t('plat.ai.disclaimer') }}</div>
      </div>
    </template>

    <!-- 记忆抽屉：与数据库 AI 面板的「记忆」同一套视觉，管理全局长期约定（服务器对话自动生效） -->
    <el-drawer v-model="mateOpen" size="560px" append-to-body class="mate-drawer">
      <template #header>
        <div class="mate-head">
          <span>{{ $t('plat.ai.memory') }}</span>
        </div>
      </template>
      <div class="mate-body" v-loading="mateLoading">
        <div v-if="mateError" class="mate-error">
          <span class="mate-error-txt">{{ mateError }}</span>
          <el-button size="small" text type="primary" @click="loadMemories">{{ $t('common.retry') }}</el-button>
        </div>
        <div class="mem-add">
          <el-input v-model="memDraft" size="small" :placeholder="$t('plat.ai.memoryPlaceholder')"
                    @keyup.enter="addMemory" />
          <el-button size="small" type="primary" @click="addMemory">{{ $t('ai.memoryAdd') }}</el-button>
        </div>
        <div v-if="!globalMemories.length && !mateError" class="mate-empty">{{ $t('ai.memoryEmpty') }}</div>
        <div v-for="row in globalMemories" :key="row.id" class="mem-card">
          <div class="mem-fact" :title="row.fact">{{ row.fact }}</div>
          <div class="mem-meta">
            <span v-if="row.createdAt" class="mem-date">{{ String(row.createdAt).slice(0, 10) }}</span>
            <button class="mem-del" type="button" :title="$t('ai.memoryDelete')" @click="removeMemory(row)">
              <el-icon :size="13"><Delete /></el-icon>
            </button>
          </div>
        </div>
      </div>
    </el-drawer>
  </aside>
</template>

<script setup>
import { computed, nextTick, onBeforeUnmount, onMounted, reactive, ref, watch } from 'vue'
import { ElMessage } from 'element-plus'
import {
  Close, Loading, ChatDotRound, Aim, Promotion, Cpu, ArrowDown, ArrowRight, Select,
  Warning, WarningFilled, Delete, Clock, EditPen, DocumentCopy, User, Microphone, Bell
} from '@element-plus/icons-vue'
import AiMark from '../../common/AiMark.vue'
import AiUsageNote from '../../common/AiUsageNote.vue'
import AiContextMeter from '../../common/AiContextMeter.vue'
import { t, locale } from '../../utils/i18n'
import { errMsg } from '../../utils/errMsg'
import { renderMarkdown } from '../../utils/markdown'
import { getAiConfig, aiContextUsage, aiCompress, aiMemoryList, aiMemoryAdd, aiMemoryDelete } from '../../api'
import { approveOpsStep, askOpsHost, listOpsRuns, planOpsRunStream, rejectOpsStep } from '../../api/ops'
import { readBackendSetting, writeBackendSetting, writeBackendSettingNow } from '../../utils/backendPrefs'

const props = defineProps({
  host: { type: Object, default: null },
  // 面板当前是否可见：每次从隐藏变为可见都开一个新会话（历史会话仍保留在抽屉里）
  active: { type: Boolean, default: true }
})
const emit = defineEmits(['open-settings', 'changed'])

// ------------------------------------------------------------------ 本地会话存储
// 服务器 AI 会话由前端持久化（按 hostId 分 key），摘要 / 用量也随会话存下：
// 后端只负责每次请求的问答/规划与 ops_run 审批记录，不存聊天历史。
// 真身存 dbmind.db 的 app_settings（`ai.opsSessions`），localStorage 仅作同步缓存与迁移来源
// —— 桌面壳端口每次启动可能变，只存 localStorage 换个端口历史会话就全丢。
const STORE_KEY = 'dbmind-ops-ai-v1'
const BACKEND_STORE_KEY = 'ai.opsSessions'
let opsStoreHydrated = false
let opsStoreHydrating = null
let opsStoreDirty = false
const hydrateOpsStore = () => {
  if (opsStoreHydrated) return Promise.resolve()
  if (opsStoreHydrating) return opsStoreHydrating
  opsStoreHydrating = (async () => {
    try {
      const raw = await readBackendSetting(BACKEND_STORE_KEY)
      if (typeof raw === 'string' && raw) {
        if (!opsStoreDirty) {
          try { localStorage.setItem(STORE_KEY, raw) } catch { /* ignore */ }
        } else {
          writeBackendSettingNow(BACKEND_STORE_KEY, JSON.stringify(loadStore()))
        }
      } else {
        const cur = localStorage.getItem(STORE_KEY)
        if (cur) writeBackendSettingNow(BACKEND_STORE_KEY, cur)
      }
      opsStoreHydrated = true
    } catch { /* 后端不可达：沿用本地缓存，后续保存再试 */ } finally { opsStoreHydrating = null }
  })()
  return opsStoreHydrating
}
const uid = () => 'm_' + Date.now().toString(36) + Math.random().toString(36).slice(2, 7)
const makeSession = () => ({
  id: 's_' + Date.now().toString(36) + Math.random().toString(36).slice(2, 6),
  title: '',
  createdAt: Date.now(),
  updatedAt: Date.now(),
  messages: [],
  summary: '',
  summaryMeta: null,
  ctx: null
})
const loadStore = () => {
  try {
    const raw = JSON.parse(localStorage.getItem(STORE_KEY) || '{}')
    return raw && typeof raw === 'object' ? raw : {}
  } catch {
    return {}
  }
}
const saveHostStore = (hostId, data) => {
  if (!hostId) return
  let all = {}
  try {
    all = loadStore()
    all[hostId] = data
    localStorage.setItem(STORE_KEY, JSON.stringify(all))
  } catch {
    try { all[hostId] = data } catch { /* ignore */ }
  }
  opsStoreDirty = true
  writeBackendSetting(BACKEND_STORE_KEY, JSON.stringify(all), 300)
}

const sessions = ref([])
const activeSessionId = ref('')
const histOpen = ref(false)
const summaryOpen = ref(false)
const ctxUsage = ref(null)
const compressing = ref(false)
const mode = ref('ask')
const planning = ref(false)
const asking = ref(false)
const errText = ref('')
const goal = ref('')

// ===== 记忆：全局长期约定（与数据库 AI 面板的「记忆」同一份数据，服务器对话只取全局项） =====
const mateOpen = ref(false)
const mateLoading = ref(false)
const mateError = ref('')
const memDraft = ref('')
const memories = ref([])
const globalMemories = computed(() => memories.value.filter((m) => m.scope === 'global'))
const loadMemories = async () => {
  mateLoading.value = true
  mateError.value = ''
  try {
    const res = await aiMemoryList({ limit: 200 })
    memories.value = res?.memories || []
  } catch (e) {
    memories.value = []
    mateError.value = errMsg(e)
  } finally {
    mateLoading.value = false
  }
}
const openMate = async () => {
  mateOpen.value = true
  await loadMemories()
}
const addMemory = async () => {
  const fact = String(memDraft.value || '').trim()
  if (!fact) return
  try {
    const res = await aiMemoryAdd({ fact, scope: 'global', source: 'user' })
    if (!res?.success) throw new Error(res?.message || t('ai.requestFailed'))
    memDraft.value = ''
    await loadMemories()
  } catch (e) {
    ElMessage.error(errMsg(e))
  }
}
const removeMemory = async (row) => {
  try {
    await aiMemoryDelete(row.id)
    memories.value = memories.value.filter((item) => item.id !== row.id)
  } catch (e) {
    ElMessage.error(errMsg(e))
  }
}

// ===== 语音输入：浏览器 Web Speech API（与数据库 AI 面板同一套实现） =====
const voiceSupported = !!(window.SpeechRecognition || window.webkitSpeechRecognition)
// Electron 的 Chromium 默认未配置语音服务密钥，识别必然失败 —— 桌面版直接不显示语音按钮
const voiceInDesktop = navigator.userAgent.toLowerCase().includes('electron')
const voiceUsable = voiceSupported && !voiceInDesktop
const listening = ref(false)
let recognizer = null
let voiceBase = ''   // 开始识别时输入框已有的内容，识别文本追加在其后
let voiceFinal = ''  // 已确定的识别片段（interim 之外的部分，逐段累积）
const stopVoice = () => {
  listening.value = false
  if (recognizer) { try { recognizer.stop() } catch (_) { /* 已停止则忽略 */ } recognizer = null }
}
const toggleVoice = () => {
  if (listening.value) { stopVoice(); return }
  const SR = window.SpeechRecognition || window.webkitSpeechRecognition
  if (!SR) return
  const rec = new SR()
  recognizer = rec
  rec.lang = 'zh-CN'
  rec.continuous = true      // 持续识别，支持长句
  rec.interimResults = true  // 中间结果实时上屏，像打字一样有反馈
  voiceBase = goal.value ? goal.value.replace(/\s+$/, '') + ' ' : ''
  voiceFinal = ''
  rec.onresult = (e) => {
    let fin = '', interim = ''
    for (let i = e.resultIndex; i < e.results.length; i++) {
      const text = e.results[i][0].transcript
      if (e.results[i].isFinal) fin += text; else interim += text
    }
    voiceFinal += fin
    goal.value = voiceBase + voiceFinal + interim
  }
  rec.onerror = (e) => {
    // no-speech / aborted 属正常暂停，onend 会续上，不必打扰用户
    if (e.error === 'no-speech' || e.error === 'aborted') return
    if (e.error === 'not-allowed' || e.error === 'service-not-allowed') {
      ElMessage.error(t('ai.micDenied'))
    } else {
      ElMessage.warning(t('ai.voiceUnavailable', { detail: e.error }))
    }
    stopVoice()
  }
  rec.onend = () => {
    // 识别完一段后 Chrome 会自动结束；只要用户没有主动停止就续上，支持连续说话
    if (listening.value && recognizer === rec) {
      try { rec.start() } catch (_) { listening.value = false }
    }
  }
  try { rec.start(); listening.value = true } catch (_) { ElMessage.warning(t('ai.voiceStartFailed')) }
}
onBeforeUnmount(stopVoice)
const busyId = ref('')
const scrollEl = ref(null)
const anaOpen = ref(new Set())
// 用户消息编辑态（-1 = 没有在编辑）
const editingIndex = ref(-1)
const editingText = ref('')
// 本次会话内始终允许：为 true 时后续待确认步骤自动批准（切主机或刷新后失效）
const sessionAllowAll = ref(false)
let askAbort = null
let actAbort = null

const working = computed(() => planning.value || asking.value)
// 历史抽屉只列有内容的会话；刚新建的空白会话不占一条
const sessionsSorted = computed(() => [...sessions.value]
  .filter((s) => (s.messages || []).length)
  .sort((a, b) => (b.updatedAt || 0) - (a.updatedAt || 0)))
const activeSession = computed(() => sessions.value.find((s) => s.id === activeSessionId.value) || sessions.value[0])
/** 模板里统一用 session：保证任何时刻都有对象可读（不会因空数组渲染报错） */
const session = computed(() => activeSession.value || {
  id: '', title: '', createdAt: 0, updatedAt: 0, messages: [], summary: '', summaryMeta: null, ctx: null
})

const dayOf = (value) => {
  const ts = typeof value === 'number' ? value : Date.parse(value || '')
  if (!Number.isFinite(ts)) return ''
  const d = new Date(ts)
  if (Number.isNaN(d.getTime())) return ''
  const p = (n) => String(n).padStart(2, '0')
  return `${p(d.getMonth() + 1)}-${p(d.getDate())}`
}

const persistHost = () => {
  if (!props.host?.id) return
  saveHostStore(props.host.id, { activeId: activeSessionId.value, sessions: sessions.value })
}
const touchSession = (sess) => {
  if (!sess) return
  sess.updatedAt = Date.now()
  if (!sess.title) {
    const firstUser = (sess.messages || []).find((m) => m.role === 'user' && m.content)
    if (firstUser) sess.title = firstUser.content.trim().slice(0, 40)
  }
}
const ensureSession = () => {
  if (!sessions.value.length) {
    const s = makeSession()
    sessions.value.push(s)
    activeSessionId.value = s.id
  }
  if (!sessions.value.some((s) => s.id === activeSessionId.value)) {
    activeSessionId.value = sessions.value[0].id
  }
  return activeSession.value
}

const isAnaOpen = (id) => anaOpen.value.has(id)
const toggleAna = (id) => {
  const next = new Set(anaOpen.value)
  if (next.has(id)) next.delete(id)
  else next.add(id)
  anaOpen.value = next
}

// 回答内容按 markdown 渲染（与数据库 AI 助手同口径：先转义再拼受控标签）
const mdCache = new Map()
const renderMd = (text) => {
  const src = text == null ? '' : String(text)
  const hit = mdCache.get(src)
  if (hit !== undefined) return hit
  const html = renderMarkdown(src)
  if (mdCache.size > 300) mdCache.clear()
  mdCache.set(src, html)
  return html
}

// CodeBuddy 风活动流：问答的深度思考块与只读排查工具行按事件顺序排在一起
const askActivity = (m) => (Array.isArray(m.activity) ? m.activity : [])
const actThinkingParts = (m) => [String(m.liveThink || '').trim(), String(m.analysis || '').trim()].filter(Boolean)
/** 合并推理与正文分析：空段丢弃，完全相同的段只留一份（done 里 run.analysis 与流出的正文可能同源） */
const mergeThinkParts = (...parts) => {
  const out = []
  for (const p of parts) {
    const s = String(p || '').trim()
    if (s && !out.includes(s)) out.push(s)
  }
  return out.join('\n\n')
}
/** 把还在流式的深度思考块收起来（自动折叠成一行），空白块直接移除 */
const sealThinkItems = (msg) => {
  const list = Array.isArray(msg?.activity) ? msg.activity : []
  for (const it of list) {
    if (it && it.kind === 'think' && it.live) { it.live = false; it.open = false }
  }
  for (let i = list.length - 1; i >= 0; i -= 1) {
    if (list[i].kind === 'think' && !list[i].live && !String(list[i].text || '').trim()) list.splice(i, 1)
  }
}
/** 老会话只有 analysis / probes 字符串时，还原成活动流（不丢内容，也能点开探针输出） */
const normalizeAskMessage = (m) => {
  if (!m || m.kind !== 'ask') return m
  const hasList = Array.isArray(m.activity)
  if (hasList && (m.activity.length || (!m.analysis && !(m.probes && m.probes.length)))) return m
  const out = []
  if (m.analysis) out.push({ kind: 'think', text: m.analysis, live: false, open: false })
  for (const p of m.probes || []) {
    out.push({ kind: 'probe', command: p.command, stdout: p.stdout, ok: p.ok, durationMs: Number(p.durationMs) || 0, open: false })
  }
  m.activity = out
  return m
}

// ------------------------------------------------------------------ 模型选择
const MODEL_LS_KEY = 'dbmind-ops-model-id'
const BACKEND_MODEL_KEY = 'ai.opsModel'
const aiModels = ref([])
const selectedModelId = ref(localStorage.getItem(MODEL_LS_KEY) || 'auto')
let modelTouched = false
readBackendSetting(BACKEND_MODEL_KEY).then((v) => {
  if (modelTouched) return
  if (v) {
    selectedModelId.value = v
    try { localStorage.setItem(MODEL_LS_KEY, v) } catch { /* ignore */ }
  } else if (selectedModelId.value && selectedModelId.value !== 'auto') {
    writeBackendSettingNow(BACKEND_MODEL_KEY, selectedModelId.value)
  }
}).catch(() => { /* 后端不可达：沿用本地缓存 */ })
const currentModelLabel = computed(() => {
  if (!selectedModelId.value || selectedModelId.value === 'auto') return 'Auto'
  const m = aiModels.value.find((x) => x.id === selectedModelId.value)
  return (m && (m.name || m.model)) || 'Auto'
})
const pickModel = (cmd) => {
  if (!cmd) return
  modelTouched = true
  selectedModelId.value = cmd
  try { localStorage.setItem(MODEL_LS_KEY, cmd) } catch { /* ignore */ }
  writeBackendSettingNow(BACKEND_MODEL_KEY, cmd)
  scheduleCtxRefresh(0)
}
const loadAiModels = async () => {
  try {
    const cfg = await getAiConfig()
    aiModels.value = Array.isArray(cfg?.models) ? cfg.models : []
    if (selectedModelId.value !== 'auto' && !aiModels.value.some((m) => m.id === selectedModelId.value)) {
      selectedModelId.value = 'auto'
    }
  } catch { /* 保留当前列表 */ }
}
const onAiConfigChanged = () => { loadAiModels() }

const askSamples = computed(() => [t('plat.ai.sampleAsk1'), t('plat.ai.sampleAsk2'), t('plat.ai.sampleAsk3')])
const actSamples = computed(() => [t('plat.ai.sampleAct1'), t('plat.ai.sampleAct2'), t('plat.ai.sampleAct3')])
const aiHint = computed(() => /AI|设置|configure|enable/i.test(errText.value))

// ------------------------------------------------------------------ 上下文用量与压缩
const historyTextOf = (m) => {
  if (m.role === 'user') return String(m.content || '').trim()
  if (m.kind === 'ask') return String(m.content || '').trim()
  // 执行计划消息：把分析文字与运行摘要给模型，不把整段命令/输出当历史
  return [m.analysis, m.run?.summary].map((x) => String(x || '').trim()).filter(Boolean).join('\n')
}
const keptMessages = () => (session.value.messages || []).filter(
  (m) => (m.role === 'user' || m.role === 'assistant') && historyTextOf(m) && !m.compressed
)
const modelHistory = (limit = 24) => keptMessages()
  .slice(-limit)
  .map((m) => ({ role: m.role, content: historyTextOf(m) }))
const compressCandidates = () => {
  const kept = keptMessages()
  if (kept.length > 2) return kept.slice(0, kept.length - 2)
  if (kept.length === 2) return kept.slice(0, 1)
  return []
}
const canCompress = computed(() => compressCandidates().length > 0)
const summaryCount = computed(() => Number(session.value.summaryMeta?.count) || 0)

let ctxSeq = 0
const refreshCtxUsage = async () => {
  const sess = activeSession.value
  if (!props.host?.id || !sess) { ctxUsage.value = null; return }
  const seq = ++ctxSeq
  try {
    const res = await aiContextUsage({
      prompt: '',
      modelId: selectedModelId.value,
      history: modelHistory(),
      summary: sess.summary || undefined,
      lang: String(locale.value || '').toLowerCase().startsWith('en') ? 'en' : 'zh'
    })
    if (seq !== ctxSeq) return
    if (res && res.context) {
      ctxUsage.value = res.context
      sess.ctx = res.context
    }
  } catch { /* 预览失败不打扰，发送时 SSE 的 context 帧会补上 */ }
}

let ctxTimer = null
const scheduleCtxRefresh = (delay = 260) => {
  if (ctxTimer) clearTimeout(ctxTimer)
  ctxTimer = setTimeout(() => {
    ctxTimer = null
    refreshCtxUsage()
  }, delay)
}

const applyCtx = (ctx) => {
  if (!ctx) return
  ctxUsage.value = ctx
  const sess = activeSession.value
  if (sess) sess.ctx = ctx
}

const compressContext = async (auto = false) => {
  if (compressing.value) return false
  const sess = activeSession.value
  const candidates = compressCandidates()
  if (!sess || !candidates.length) {
    if (!auto) ElMessage.info(t('ai.ctxNothingToCompress'))
    return false
  }
  compressing.value = true
  try {
    const res = await aiCompress({
      modelId: selectedModelId.value,
      history: candidates.map((m) => ({ role: m.role, content: historyTextOf(m) })),
      summary: sess.summary || undefined,
      lang: String(locale.value || '').toLowerCase().startsWith('en') ? 'en' : 'zh'
    })
    if (!res || !res.summary) throw new Error(t('ai.ctxCompressFail', { msg: '' }))
    sess.summary = String(res.summary).trim()
    for (const m of candidates) m.compressed = true
    sess.summaryMeta = {
      count: (Number(sess.summaryMeta?.count) || 0) + candidates.length,
      at: Date.now()
    }
    touchSession(sess)
    persistHost()
    await refreshCtxUsage()
    if (!auto) ElMessage.success(t('ai.ctxCompressDone'))
    return true
  } catch (e) {
    ElMessage.error(t('ai.ctxCompressFail', { msg: (e && e.message) || String(e || '') }))
    return false
  } finally {
    compressing.value = false
  }
}

const maybeAutoCompress = async () => {
  const u = ctxUsage.value
  if (!u || compressing.value || working.value) return
  const pct = Number(u.percent) || 0
  const threshold = Number(u.threshold) || 80
  if (pct >= threshold && compressCandidates().length) await compressContext(true)
}

const ensureContextRoom = async () => {
  const u = ctxUsage.value
  if (!u) return
  const pct = Number(u.percent) || 0
  const threshold = Number(u.threshold) || 80
  if (pct >= threshold && compressCandidates().length) await compressContext(true)
}

// ------------------------------------------------------------------ 会话管理
const resetLive = () => {
  errText.value = ''
  goal.value = ''
  editingIndex.value = -1
  editingText.value = ''
  asking.value = false
  planning.value = false
  try { askAbort?.abort() } catch { /* ignore */ }
  try { actAbort?.abort() } catch { /* ignore */ }
  askAbort = null
  actAbort = null
  for (const s of sessions.value) {
    for (const m of s.messages || []) {
      if (m.streaming) m.streaming = false
    }
  }
}
const openSession = (id) => {
  if (!id || id === activeSessionId.value) { histOpen.value = false; return }
  activeSessionId.value = id
  histOpen.value = false
  summaryOpen.value = false
  resetLive()
  const sess = activeSession.value
  ctxUsage.value = sess?.ctx || null
  persistHost()
  scheduleCtxRefresh(0)
  scrollBottom()
}
const newSession = () => {
  if (working.value) return
  const s = makeSession()
  sessions.value.push(s)
  activeSessionId.value = s.id
  histOpen.value = false
  summaryOpen.value = false
  resetLive()
  ctxUsage.value = null
  persistHost()
  scheduleCtxRefresh(0)
  scrollBottom()
}
/** 新开一个空白会话并设为当前：历史会话保留，不在每次打开面板时自动恢复上一次对话 */
const startFreshSession = () => {
  const blank = makeSession()
  sessions.value = [...sessions.value.filter((s) => (s.messages || []).length), blank]
  activeSessionId.value = blank.id
  histOpen.value = false
  summaryOpen.value = false
  resetLive()
  ctxUsage.value = null
  persistHost()
  scheduleCtxRefresh(0)
  scrollBottom()
}
const deleteSession = (id) => {
  const idx = sessions.value.findIndex((s) => s.id === id)
  if (idx < 0) return
  sessions.value.splice(idx, 1)
  if (!sessions.value.length) {
    sessions.value.push(makeSession())
  }
  if (activeSessionId.value === id) {
    activeSessionId.value = sessions.value[0].id
    resetLive()
    ctxUsage.value = activeSession.value?.ctx || null
    scheduleCtxRefresh(0)
  }
  persistHost()
}

const loadHost = async () => {
  resetLive()
  histOpen.value = false
  summaryOpen.value = false
  errText.value = ''
  await hydrateOpsStore()
  const hostId = props.host?.id
  if (!hostId) {
    sessions.value = []
    activeSessionId.value = ''
    ctxUsage.value = null
    return
  }
  const stored = loadStore()[hostId]
  if (stored && Array.isArray(stored.sessions) && stored.sessions.length) {
    sessions.value = stored.sessions.map((s) => {
      const sess = {
        summary: '',
        summaryMeta: null,
        ctx: null,
        createdAt: Date.now(),
        updatedAt: Date.now(),
        title: '',
        messages: [],
        ...s
      }
      if (Array.isArray(sess.messages)) sess.messages = sess.messages.map(normalizeAskMessage)
      return sess
    }).filter((s) => (s.messages || []).length)
    // 每次打开都从空白会话开始：旧会话只作为历史保留在抽屉里
    const fresh = makeSession()
    sessions.value.push(fresh)
    activeSessionId.value = fresh.id
    persistHost()
  } else {
    const fresh = makeSession()
    sessions.value = [fresh]
    activeSessionId.value = fresh.id
    // 迁移旧版后端记录（ops runs）到本地会话，老用户的历史不会凭空消失
    try {
      const runs = (await listOpsRuns({ hostId, limit: 20 })) || []
      if (runs.length && props.host?.id === hostId) {
        const msgs = []
        for (const run of [...runs].reverse()) {
          msgs.push({
            id: uid(),
            role: 'user',
            content: run.goal || '',
            mode: run.kind === 'ask' ? 'ask' : 'act',
            at: run.createdAt || ''
          })
          if (run.kind === 'ask') {
            msgs.push({
              id: uid(),
              role: 'assistant',
              kind: 'ask',
              content: run.answer || '',
              analysis: run.analysis || '',
              analysisParts: [],
              probes: run.probes || [],
              activity: [
                ...(run.analysis ? [{ kind: 'think', text: run.analysis, live: false, open: false }] : []),
                ...((run.probes || []).map((p) => ({ kind: 'probe', command: p.command, stdout: p.stdout, ok: p.ok, durationMs: Number(p.durationMs) || 0, open: false })))
              ],
              usage: run.usage || null,
              at: run.finishedAt || run.createdAt || ''
            })
          } else {
            msgs.push({
              id: uid(),
              role: 'assistant',
              kind: 'act',
              analysis: run.analysis || '',
              run,
              usage: run.usage || null,
              at: run.finishedAt || run.createdAt || ''
            })
          }
        }
        fresh.messages = msgs
        touchSession(fresh)
        persistHost()
      }
    } catch { /* 后端旧记录拉不到不影响新会话 */ }
  }
  ctxUsage.value = activeSession.value?.ctx || null
  scheduleCtxRefresh(0)
  scrollBottom()
}

const pickSample = (text, m) => {
  mode.value = m
  goal.value = text
}

const scrollBottom = async () => {
  await nextTick()
  const el = scrollEl.value
  if (el) el.scrollTop = el.scrollHeight
}

// ------------------------------------------------------------------ 发送：Ask（只读问答）
const doAsk = async (text) => {
  errText.value = ''
  const sess = ensureSession()
  if (sess.summary) summaryOpen.value = false
  await ensureContextRoom()
  // 历史在推入本轮提问之前取：否则当前问题会既在 history 里又被当作 question 传一次
  const history = modelHistory()
  const summary = sess.summary || ''
  asking.value = true
  goal.value = ''
  const userMsg = { id: uid(), role: 'user', content: text, mode: 'ask', at: Date.now() }
  sess.messages.push(userMsg)
  touchSession(sess)
  const msg = reactive({
    id: uid(),
    role: 'assistant',
    kind: 'ask',
    content: '',
    liveAnswer: '',
    analysis: '',
    analysisParts: [],
    probes: [],
    // 活动流：深度思考块与只读排查工具行按事件顺序排列（CodeBuddy 风）
    activity: [{ kind: 'think', text: '', live: true, open: true }],
    usage: null,
    streaming: true,
    at: Date.now()
  })
  sess.messages.push(msg)
  persistHost()
  scrollBottom()
  const ctrl = typeof AbortController !== 'undefined' ? new AbortController() : null
  askAbort = ctrl
  try {
    await askOpsHost(
      props.host.id,
      text,
      (ev) => {
        if (!ev) return
        if (ev.t === 'context') {
          applyCtx(ev.context)
          return
        }
        if (ev.t === 'think') {
          const token = ev.text || ''
          if (!token) return
          const list = msg.activity
          const last = list[list.length - 1]
          if (last && last.kind === 'think' && last.live) last.text += token
          else list.push({ kind: 'think', text: token, live: true, open: true })
          scrollBottom()
        } else if (ev.t === 'probe') {
          const durationMs = Number(ev.durationMs) || 0
          msg.probes.push({ command: ev.command, stdout: ev.stdout, ok: ev.ok, durationMs })
          msg.activity.push({ kind: 'probe', command: ev.command, stdout: ev.stdout, ok: ev.ok, durationMs, open: false })
          scrollBottom()
        } else if (ev.t === 'delta') {
          // 正文开始流出：推理结束，把还在流式的深度思考块自动折叠成一行
          const list = msg.activity
          const last = list[list.length - 1]
          if (last && last.kind === 'think' && last.live && String(last.text || '').trim()) {
            last.live = false
            last.open = false
          }
          msg.liveAnswer += ev.text || ''
          scrollBottom()
        } else if (ev.t === 'round') {
          sealThinkItems(msg)
          // 本轮结束且调了工具：刚流出的文字是分析过程，收成折叠的「深度思考」行，后面另起回答
          if (ev.calls > 0) {
            const part = String(msg.liveAnswer || '').trim()
            if (part) {
              const list = msg.activity
              const last = list[list.length - 1]
              if (last && last.kind === 'think' && !last.live) {
                last.text = [last.text, part].filter((x) => String(x || '').trim()).join('\n\n')
              } else {
                list.push({ kind: 'think', text: part, live: false, open: false })
              }
              msg.analysisParts.push(part)
            }
            msg.liveAnswer = ''
          }
        } else if (ev.t === 'done' && ev.run) {
          const run = ev.run
          sealThinkItems(msg)
          msg.content = run.answer || msg.liveAnswer || ''
          msg.liveAnswer = ''
          const parts = msg.analysisParts.filter(Boolean)
          if (parts.length) msg.analysis = parts.join('\n\n')
          else if (run.analysis) msg.analysis = run.analysis
          else msg.analysis = ''
          msg.analysisParts = []
          if (run.probes && run.probes.length) {
            msg.probes = run.probes
            if (!msg.activity.some((it) => it.kind === 'probe')) {
              for (const p of run.probes) {
                msg.activity.push({ kind: 'probe', command: p.command, stdout: p.stdout, ok: p.ok, durationMs: Number(p.durationMs) || 0, open: false })
              }
            }
          }
          if (msg.analysis && !msg.activity.some((it) => it.kind === 'think')) {
            msg.activity.push({ kind: 'think', text: msg.analysis, live: false, open: false })
          }
          msg.usage = run.usage || null
          msg.streaming = false
          touchSession(sess)
          persistHost()
          emit('changed')
        } else if (ev.t === 'error') {
          errText.value = ev.message || ''
          msg.streaming = false
        }
      },
      {
        signal: ctrl ? ctrl.signal : undefined,
        modelId: selectedModelId.value === 'auto' ? '' : selectedModelId.value,
        history,
        summary
      }
    )
  } catch (e) {
    if (isCanceled(e)) msg.error = t('api.generationStopped')
    else errText.value = errMsg(e)
  } finally {
    msg.streaming = false
    sealThinkItems(msg)
    if (msg.liveAnswer && !msg.content) {
      // 中断时保底：已流出的字收进回答
      msg.content = msg.liveAnswer
      msg.liveAnswer = ''
    }
    if (!msg.analysis && msg.analysisParts?.length) {
      msg.analysis = msg.analysisParts.filter(Boolean).join('\n\n')
      msg.analysisParts = []
    }
    touchSession(sess)
    persistHost()
    asking.value = false
    askAbort = null
    scrollBottom()
    refreshCtxUsage().then(maybeAutoCompress).catch(() => {})
  }
}

// ------------------------------------------------------------------ 发送：Agent（规划 + 自动执行）
const doAct = async (text) => {
  errText.value = ''
  const sess = ensureSession()
  if (sess.summary) summaryOpen.value = false
  await ensureContextRoom()
  const history = modelHistory()
  const summary = sess.summary || ''
  planning.value = true
  goal.value = ''
  const userMsg = { id: uid(), role: 'user', content: text, mode: 'act', at: Date.now() }
  sess.messages.push(userMsg)
  touchSession(sess)
  const msg = reactive({
    id: uid(),
    role: 'assistant',
    kind: 'act',
    analysis: '',
    liveThink: '',
    run: null,
    usage: null,
    streaming: true,
    at: Date.now()
  })
  sess.messages.push(msg)
  persistHost()
  scrollBottom()
  const ctrl = typeof AbortController !== 'undefined' ? new AbortController() : null
  actAbort = ctrl
  try {
    await planOpsRunStream(
      props.host.id,
      {
        goal: text,
        autoRun: true,
        modelId: selectedModelId.value === 'auto' ? '' : selectedModelId.value,
        history,
        summary
      },
      (ev) => {
        if (!ev) return
        if (ev.t === 'context') {
          applyCtx(ev.context)
          return
        }
        if (ev.t === 'think') {
          msg.liveThink = (msg.liveThink || '') + (ev.text || '')
          scrollBottom()
        } else if (ev.t === 'delta') {
          msg.analysis += ev.text || ''
          scrollBottom()
        } else if (ev.t === 'run' && ev.run) {
          // 计划已生成 / 某一步执行完：实时更新步骤卡片状态
          msg.run = ev.run
          msg.usage = ev.run.usage || msg.usage
          persistHost()
          scrollBottom()
        } else if (ev.t === 'done' && ev.run) {
          const run = ev.run
          const think = String(msg.liveThink || '').trim()
          const ana = String(msg.analysis || run.analysis || '').trim()
          msg.analysis = mergeThinkParts(think, ana)
          msg.liveThink = ''
          msg.run = run
          msg.usage = run.usage || msg.usage
          msg.streaming = false
          touchSession(sess)
          persistHost()
          emit('changed')
          // 已开启「本次会话内始终允许」：新产生的待确认步骤直接继续批准
          if (sessionAllowAll.value && firstPendingId(ev.run)) {
            approveRemaining(msg, ev.run)
              .catch((e) => ElMessage.error(errMsg(e)))
              .finally(() => { busyId.value = '' })
          }
          scrollBottom()
        } else if (ev.t === 'error') {
          errText.value = ev.message || ''
          msg.streaming = false
        }
      },
      { signal: ctrl ? ctrl.signal : undefined }
    )
  } catch (e) {
    if (isCanceled(e)) msg.error = t('api.generationStopped')
    else errText.value = errMsg(e)
    scrollBottom()
  } finally {
    msg.streaming = false
    const think = String(msg.liveThink || '').trim()
    if (think) {
      msg.analysis = mergeThinkParts(think, msg.analysis)
      msg.liveThink = ''
    }
    touchSession(sess)
    persistHost()
    planning.value = false
    actAbort = null
    scrollBottom()
    refreshCtxUsage().then(maybeAutoCompress).catch(() => {})
  }
}

const stopWorking = () => {
  try { askAbort?.abort() } catch { /* ignore */ }
  try { actAbort?.abort() } catch { /* ignore */ }
}

const submit = async () => {
  const text = goal.value.trim()
  if (!text || working.value || !props.host?.id) return
  if (mode.value === 'ask') await doAsk(text)
  else await doAct(text)
}

// ------------------------------------------------------------------ 用户消息：编辑 / 复制
const startEdit = (i) => {
  const m = (activeSession.value?.messages || [])[i]
  if (!m || m.role !== 'user' || working.value) return
  editingIndex.value = i
  editingText.value = m.content || ''
  nextTick(() => {
    const el = document.querySelector('.ai-panel .turn-edit-input textarea')
    if (el) { el.focus(); el.setSelectionRange(el.value.length, el.value.length) }
  })
}
const cancelEdit = () => {
  editingIndex.value = -1
  editingText.value = ''
}
/**
 * 编辑后按原模式重发：这条提问及之后的问答全部作废。
 * 本地会话里同时清掉压缩摘要与压缩标记（旧摘要对应的是被删掉的对话）。
 */
const submitEdit = async () => {
  const text = editingText.value.trim()
  const idx = editingIndex.value
  if (!text || idx < 0 || working.value) return
  const sess = activeSession.value
  const old = (sess?.messages || [])[idx]
  if (!old || old.role !== 'user') return
  const msgMode = old.mode === 'act' ? 'act' : 'ask'
  sess.messages.splice(idx)
  for (const m of sess.messages) if (m.compressed) delete m.compressed
  sess.summary = ''
  sess.summaryMeta = null
  editingIndex.value = -1
  editingText.value = ''
  mode.value = msgMode
  ctxUsage.value = null
  touchSession(sess)
  persistHost()
  scrollBottom()
  if (msgMode === 'act') await doAct(text)
  else await doAsk(text)
}
const copyMsg = async (m) => {
  try {
    await navigator.clipboard.writeText(m.content || '')
    ElMessage.success(t('ai.copied'))
  } catch (e) {
    ElMessage.error(t('sqlq.copyFailed'))
  }
}

// ------------------------------------------------------------------ 执行计划步骤审批
const firstPendingId = (run) => ((run && run.steps) || []).find((s) => s.status === 'pending')?.id || ''
const stepSettled = (s) => s.status === 'success'
  || (s.status === 'failed' && s.risk === 'read' && s.exitCode != null && String(s.error || '').startsWith('命令退出码 '))
const visibleSteps = (run) => {
  const steps = (run && run.steps) || []
  const idx = steps.findIndex((s) => !stepSettled(s))
  return idx < 0 ? steps : steps.slice(0, idx + 1)
}

/** 当前有哪条消息里的执行计划停在了待确认步骤（Enter 快捷键用） */
const pendingTarget = computed(() => {
  const msgs = [...(session.value.messages || [])].reverse()
  for (const m of msgs) {
    if (m.kind !== 'act' || !m.run) continue
    const step = (m.run.steps || []).find((s) => !stepSettled(s))
    if (step) return step.status === 'pending' ? { msg: m, step } : null
  }
  return null
})

const replaceMsgRun = (msg, run) => {
  if (!msg || !run) return
  msg.run = run
  msg.usage = run.usage || msg.usage
  msg.streaming = false
  const sess = activeSession.value
  touchSession(sess)
  persistHost()
  scheduleCtxRefresh()
}

const approveRemaining = async (msg, start) => {
  let current = start
  for (let guard = 0; guard < 30; guard++) {
    const next = ((current && current.steps) || []).find((s) => !stepSettled(s))
    if (!next || next.status !== 'pending') break
    busyId.value = next.id
    current = await approveOpsStep(current.id, next.id)
    replaceMsgRun(msg, current)
    emit('changed')
    scrollBottom()
  }
  return current
}

const approveStep = async (msg, step) => {
  if (busyId.value) return
  busyId.value = step.id
  try {
    let updated = await approveOpsStep(msg.run.id, step.id)
    replaceMsgRun(msg, updated)
    emit('changed')
    if (sessionAllowAll.value) updated = await approveRemaining(msg, updated)
    scrollBottom()
  } catch (e) {
    ElMessage.error(errMsg(e))
  } finally {
    busyId.value = ''
  }
}

const allowSessionStep = async (msg, step) => {
  sessionAllowAll.value = true
  await approveStep(msg, step)
}

const rejectStep = async (msg, step) => {
  if (busyId.value) return
  busyId.value = step.id
  try {
    const updated = await rejectOpsStep(msg.run.id, step.id)
    replaceMsgRun(msg, updated)
    emit('changed')
  } catch (e) {
    ElMessage.error(errMsg(e))
  } finally {
    busyId.value = ''
  }
}

// 有待确认步骤时，按 Enter 允许当前步骤（输入框/对话框聚焦时不拦截）
const onGlobalKeydown = (e) => {
  if (e.key !== 'Enter' || e.defaultPrevented) return
  if (e.isComposing || e.shiftKey || e.altKey || e.ctrlKey || e.metaKey) return
  const target = e.target
  const tag = target && target.tagName
  if (tag === 'TEXTAREA' || tag === 'INPUT' || (target && target.contentEditable === 'true')) return
  const target2 = pendingTarget.value
  if (!target2 || busyId.value || working.value) return
  e.preventDefault()
  approveStep(target2.msg, target2.step)
}

const onKeydown = (e) => {
  if (e.key !== 'Enter') return
  // 输入法组合中按回车只是确认候选词，不触发发送
  if (e.isComposing || e.keyCode === 229) return
  // Shift+Enter 换行；其余（含 Ctrl/Cmd+Enter）直接发送
  if (e.shiftKey || e.altKey) return
  e.preventDefault()
  submit()
}

const isCanceled = (e) => !!e && (
  e.code === 'ERR_CANCELED' || e.name === 'CanceledError'
  || String(e.message || '').includes(t('api.generationStopped'))
)

watch(() => props.host?.id, () => {
  sessionAllowAll.value = false
  loadHost()
})
watch(() => props.active, (v, old) => {
  if (v && old === false) startFreshSession()
})
watch([selectedModelId, mode], () => scheduleCtxRefresh())
watch(() => session.value.id, () => { summaryOpen.value = false })

onMounted(() => {
  loadHost()
  loadAiModels()
  window.addEventListener('dbmind-ai-changed', onAiConfigChanged)
  window.addEventListener('keydown', onGlobalKeydown)
})
onBeforeUnmount(() => {
  window.removeEventListener('dbmind-ai-changed', onAiConfigChanged)
  window.removeEventListener('keydown', onGlobalKeydown)
  if (ctxTimer) clearTimeout(ctxTimer)
  try { askAbort?.abort() } catch { /* ignore */ }
  try { actAbort?.abort() } catch { /* ignore */ }
  persistHost()
})
</script>

<style scoped>
.ai-panel { width: 100%; height: 100%; display: flex; flex-direction: column; min-height: 0; position: relative; background: var(--dc-bg-sidebar); }
/* 头部高 35px：与左侧页签栏（.host-tabbar / .dc-tabs 表头）同高，横向分隔线对齐 */
.ai-head { display: flex; justify-content: space-between; align-items: center; gap: 8px; height: 35px; box-sizing: border-box; padding: 0 10px 0 12px; background: var(--dc-bg-input); position: relative; flex-shrink: 0; border-bottom: 1px solid var(--dc-border); }
.ai-brand { display: flex; align-items: center; gap: 8px; min-width: 0; }
.ai-brand-ic { width: 24px; height: 24px; border-radius: 7px; flex-shrink: 0; display: inline-flex; align-items: center; justify-content: center; color: var(--dc-on-primary); background: linear-gradient(135deg, var(--dc-primary), var(--dc-purple)); box-shadow: 0 2px 8px var(--dc-primary-glow); }
.ai-brand-name { font-size: 14px; font-weight: 700; line-height: 1.15; letter-spacing: .2px; white-space: nowrap; background: linear-gradient(90deg, var(--dc-primary), var(--dc-purple)); -webkit-background-clip: text; -webkit-text-fill-color: transparent; }
.ai-head-right { display: flex; align-items: center; gap: 4px; flex-shrink: 0; }
/* 头部图标按钮统一用全局 .dc-btn-icon（与数据库 AI 面板同款）；这里只补记忆抽屉样式 */
.ai-head-right .dc-btn-icon:disabled { opacity: .5; cursor: default; }
.ai-head-right .dc-btn-icon.active { color: var(--dc-primary); background: var(--dc-primary-wash); }
/* 空态（与数据库 AI 面板空白态同一套样式：图标 + 标题 + 说明） */
.ai-empty { flex: 1; min-height: 0; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 6px; padding: 24px 20px; text-align: center; }
.empty-ic {
  width: 44px; height: 44px; margin-bottom: 8px; border-radius: 12px;
  display: inline-flex; align-items: center; justify-content: center;
  color: #fff;
  background: linear-gradient(135deg, var(--dc-primary), var(--dc-purple));
  box-shadow: 0 6px 16px var(--dc-primary-glow), inset 0 1px 0 rgba(255, 255, 255, .22);
}
.empty-title {
  font-size: 15px; font-weight: 600; line-height: 1.4; letter-spacing: .1px;
  color: var(--dc-text);
  text-wrap: balance;
}
.empty-desc {
  max-width: 268px; font-size: 12px; line-height: 1.7; color: var(--dc-text-dim);
  text-wrap: pretty;
}
/* 未选主机时的能力要点：三条短句左对齐 + 主色小圆点，比一整段居中折行的说明更好扫读 */
.empty-points { display: flex; flex-direction: column; gap: 5px; margin-top: 8px; text-align: left; max-width: 100%; }
.empty-point {
  position: relative; padding-left: 14px;
  font-size: 12px; line-height: 1.65; color: var(--dc-text-dim);
}
.empty-point::before {
  content: ''; position: absolute; left: 3px; top: .68em;
  width: 4px; height: 4px; border-radius: 50%;
  background: var(--dc-primary); opacity: .85;
}
/* 当前主机条：高 30px，与左侧主机内页签栏（.host-tabs）上下边对齐 */
.ai-context { display: flex; align-items: center; gap: 6px; height: 30px; box-sizing: border-box; padding: 0 12px; font-size: 11px; color: var(--dc-text-dim); border-bottom: 1px solid var(--dc-border-soft); flex-shrink: 0; overflow: hidden; white-space: nowrap; }
.ctx-dot { width: 6px; height: 6px; border-radius: 50%; background: #4ade80; flex-shrink: 0; }
.ctx-label { flex-shrink: 0; }
.ctx-host { color: var(--dc-text); font-weight: 600; overflow: hidden; text-overflow: ellipsis; }
.ctx-addr { color: var(--dc-text-dim); font-family: ui-monospace, SFMono-Regular, Consolas, monospace; overflow: hidden; text-overflow: ellipsis; }

/* 历史会话抽屉 */
.hist-mask { position: absolute; inset: 0; z-index: 20; background: rgba(0, 0, 0, .28); display: flex; }
.hist-drawer { width: 82%; max-width: 300px; height: 100%; display: flex; flex-direction: column; background: var(--dc-bg-sidebar); border-right: 1px solid var(--dc-border); box-shadow: 8px 0 24px rgba(0, 0, 0, .18); animation: histIn .18s ease; }
@keyframes histIn { from { transform: translateX(-12px); opacity: .4; } to { transform: translateX(0); opacity: 1; } }
.hist-head { display: flex; align-items: center; justify-content: space-between; padding: 12px 12px 8px; }
.hist-title { font-size: 12.5px; font-weight: 700; color: var(--dc-text); }
.hist-close { width: 24px; height: 24px; padding: 0; border: none; border-radius: 6px; background: transparent; color: var(--dc-text-dim); cursor: pointer; display: inline-flex; align-items: center; justify-content: center; }
.hist-close:hover { color: var(--dc-primary); background: var(--dc-bg-hover); }
.hist-list { flex: 1; min-height: 0; overflow-y: auto; padding: 4px 8px 10px; display: flex; flex-direction: column; gap: 3px; }
.hist-item { display: flex; align-items: center; gap: 6px; width: 100%; padding: 8px 9px; border: 1px solid transparent; border-radius: 8px; background: transparent; color: var(--dc-text); font-family: inherit; font-size: 12px; text-align: left; cursor: pointer; transition: background .15s ease, border-color .15s ease; }
.hist-item:hover { background: var(--dc-bg-hover); }
.hist-item.active { background: var(--dc-primary-wash); border-color: var(--dc-primary); color: var(--dc-primary); }
.hist-item-tx { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.hist-item-day { flex-shrink: 0; font-size: 10.5px; color: var(--dc-text-weak); }
.hist-del { flex-shrink: 0; display: inline-flex; align-items: center; justify-content: center; width: 20px; height: 20px; border-radius: 5px; color: var(--dc-text-weak); opacity: .7; }
.hist-del:hover { color: var(--dc-danger); background: rgba(220, 60, 60, .12); opacity: 1; }
.hist-empty { padding: 16px 8px; text-align: center; font-size: 12px; color: var(--dc-text-dim); }

/* 结果区：与数据库 AI 面板一致（卡片底 + 细描边） */
.ai-view { flex: 1; min-height: 0; overflow-y: auto; overflow-x: hidden; margin: 10px 10px 0; padding: 14px; border-radius: 10px; background: var(--dc-bg-card); border: 1px solid var(--dc-border); display: flex; flex-direction: column; gap: 14px; scrollbar-width: thin; scrollbar-color: var(--dc-border) transparent; }
.ai-view::-webkit-scrollbar { width: 6px; }
.ai-view::-webkit-scrollbar-thumb { background: var(--dc-border); border-radius: 3px; }

/* 欢迎态：无 logo，简洁标题 + 示例 */
.ai-welcome { flex: 1; min-height: 0; display: flex; flex-direction: column; justify-content: center; gap: 18px; padding: 6px 2px; }
.welcome-hero { display: flex; flex-direction: column; gap: 6px; }
.welcome-kicker { font-size: 10.5px; font-weight: 700; letter-spacing: 1.4px; text-transform: uppercase; color: var(--dc-primary); }
.welcome-title { font-size: 20px; font-weight: 760; line-height: 1.3; color: var(--dc-text-strong, var(--dc-text)); }
.welcome-sub { font-size: 12.5px; line-height: 1.65; color: var(--dc-text-dim); }
.ai-samples { display: flex; flex-direction: column; gap: 12px; }
.sample-group { display: flex; flex-direction: column; gap: 6px; }
.sample-group-title { text-align: left; font-size: 11px; font-weight: 600; letter-spacing: .3px; color: var(--dc-text-weak); padding-left: 2px; }
.sample-chip { text-align: left; padding: 9px 11px; border-radius: 10px; border: 1px solid var(--dc-border); background: var(--dc-bg-input); color: var(--dc-text); font-size: 12px; line-height: 1.5; font-family: inherit; cursor: pointer; transition: border-color .15s ease, color .15s ease, background .15s ease; }
.sample-chip:hover { border-color: var(--dc-primary); color: var(--dc-primary); background: var(--dc-primary-wash); }

/* 压缩摘要提示条 */
.ctx-summary-bar { display: flex; flex-direction: column; border: 1px solid var(--dc-border); border-radius: 10px; background: var(--dc-bg-soft, var(--dc-bg-hover)); padding: 7px 11px; flex-shrink: 0; }
.ctx-summary-row { display: flex; align-items: center; gap: 7px; min-width: 0; }
.ctx-summary-ic { font-size: 13px; color: var(--dc-primary); flex-shrink: 0; }
.ctx-summary-tx { flex: 1; min-width: 0; font-size: 12px; color: var(--dc-text-mid, var(--dc-text)); line-height: 1.5; }
.ctx-summary-link { flex-shrink: 0; padding: 0; border: none; background: transparent; cursor: pointer; color: var(--dc-primary); font-size: 11.5px; font-family: inherit; font-weight: 600; }
.ctx-summary-link:hover { text-decoration: underline; }
.ctx-summary-body { margin-top: 8px; padding-top: 8px; border-top: 1px dashed var(--dc-border); display: flex; flex-direction: column; gap: 6px; }
.ctx-summary-hint { font-size: 11px; line-height: 1.5; color: var(--dc-text-dim); }
.ctx-summary-md { font-size: 12px; line-height: 1.65; color: var(--dc-text-mid, var(--dc-text)); max-height: 220px; overflow: auto; }

/* 对话气泡：消息上方一行头像 + 角色名；用户靠右（主色浅底），助手无气泡靠左铺开 */
.turn { min-width: 0; animation: aiFadeIn .2s ease; }
/* 消息头：头像 + 角色名（用户侧靠右且头像在最右：DOM 先头像后名字，row-reverse 交换视觉顺序） */
.turn-head { display: flex; align-items: center; gap: 7px; min-width: 0; }
.user-turn .turn-head { flex-direction: row-reverse; }
.turn-avatar {
  display: inline-flex; align-items: center; justify-content: center;
  width: 22px; height: 22px; flex-shrink: 0; border-radius: 7px;
  color: var(--dc-on-primary, #fff);
  background: linear-gradient(135deg, var(--dc-primary), var(--dc-purple));
  box-shadow: 0 2px 6px var(--dc-primary-glow);
}
.user-turn .turn-avatar {
  border-radius: 50%;
  color: var(--dc-primary);
  background: var(--dc-primary-wash);
  border: 1px solid var(--dc-border);
  box-shadow: none;
}
@supports (background: color-mix(in srgb, #fff, #000)) {
  .user-turn .turn-avatar { border-color: color-mix(in srgb, var(--dc-primary) 30%, var(--dc-border)); }
}
.turn-role {
  font-size: 12px; font-weight: 600; line-height: 1; letter-spacing: .2px;
  color: var(--dc-text-mid); white-space: nowrap;
}
.user-turn { display: flex; flex-direction: column; align-items: flex-end; gap: 6px; }
.ai-turn > .turn-head { margin-bottom: -3px; }
.user-bubble { position: relative; max-width: 88%; display: inline-flex; flex-direction: column; gap: 4px; padding: 8px 12px; border-radius: 12px 12px 4px 12px; font-size: 13px; line-height: 1.6; color: var(--dc-text); background: var(--dc-primary-soft, var(--dc-primary-wash)); border: 1px solid var(--dc-border-soft, var(--dc-border)); }
@supports (background: color-mix(in srgb, #fff, #000)) {
  .user-bubble { background: color-mix(in srgb, var(--dc-primary) 16%, var(--dc-bg-card)); border-color: color-mix(in srgb, var(--dc-primary) 28%, var(--dc-border)); }
}
/* 用户消息下方一排小图标（编辑 / 复制）：悬停才出现，与数据库 AI 面板一致 */
.turn-tools { display: flex; gap: 2px; opacity: 0; transition: opacity .15s ease; }
.turn:hover .turn-tools, .turn-tools:focus-within { opacity: 1; }
.turn-tool {
  display: inline-flex; align-items: center; justify-content: center;
  width: 22px; height: 22px; padding: 0; border: none; border-radius: 6px;
  background: transparent; color: var(--dc-text-dim); cursor: pointer;
  transition: background .15s ease, color .15s ease;
}
.turn-tool:hover:not(:disabled) { background: var(--dc-bg-soft, var(--dc-bg-hover)); color: var(--dc-text); }
.turn-tool:disabled { opacity: .45; cursor: not-allowed; }
.turn-tool .el-icon { font-size: 13px; }
/* 编辑态：输入框 + 取消 / 重新发送 */
.turn-edit { width: 100%; display: flex; flex-direction: column; gap: 8px; }
.turn-edit-input :deep(.el-textarea__inner) { font-size: 13px; line-height: 1.65; padding: 8px 10px; }
.turn-edit-acts { display: flex; justify-content: flex-end; gap: 6px; }
.turn-mode { align-self: flex-end; font-size: 10px; font-weight: 700; letter-spacing: .4px; text-transform: uppercase; color: var(--dc-primary); opacity: .85; }
.turn-mode.m-act { color: #d97706; }
.msg-text { white-space: pre-wrap; word-break: break-word; }

.ai-turn { display: flex; flex-direction: column; gap: 9px; }
.ai-answer { font-size: 13.5px; line-height: 1.72; color: var(--dc-text); white-space: normal; word-break: break-word; }
.ai-plan-head { display: flex; align-items: center; gap: 8px; min-width: 0; }
.plan-summary { font-size: 11.5px; color: var(--dc-text-dim); }
.msg-note { font-size: 11.5px; color: var(--dc-text-dim); line-height: 1.5; }
.stream-wait { display: inline-flex; align-items: center; gap: 4px; height: 18px; }
.stream-wait .dot { width: 4px; height: 4px; border-radius: 50%; background: var(--dc-text-weak); animation: aiDot 1.2s ease-in-out infinite; }
.stream-wait .dot:nth-child(2) { animation-delay: .15s; }
.stream-wait .dot:nth-child(3) { animation-delay: .3s; }
@keyframes aiDot { 0%, 80%, 100% { opacity: .25; transform: translateY(0); } 40% { opacity: 1; transform: translateY(-2px); } }

/* 分析过程：可折叠块 */
/* 深度思考 / 分析过程：CodeBuddy 风格 — 折叠态一行（图标 + 文字 + 小箭头），展开后左侧细竖线 + 缩进灰字 */
.think-list { display: flex; flex-direction: column; gap: 1px; min-width: 0; }
.think-wrap { display: flex; flex-direction: column; min-width: 0; }
.think-head { display: inline-flex; align-items: center; align-self: flex-start; gap: 7px; max-width: 100%; padding: 4px 0; border: none; background: transparent; color: var(--dc-text-dim); font-family: inherit; font-size: 13px; font-weight: 500; line-height: 1.4; text-align: left; cursor: pointer; transition: color .15s ease; }
.think-head:hover:not(.as-static), .think-wrap.is-open .think-head { color: var(--dc-text-mid); }
.think-head.as-static { cursor: default; }
.think-ic { display: inline-flex; flex-shrink: 0; }
.think-label { white-space: nowrap; }
.think-caret { margin-left: -1px; font-size: 11px; color: var(--dc-text-weak); opacity: 0; transition: transform .18s ease, opacity .15s ease; flex-shrink: 0; }
.think-head:hover .think-caret, .think-wrap.is-open .think-caret { opacity: .9; }
.think-wrap.is-open .think-caret { transform: rotate(90deg); }
.think-wrap.is-live .think-caret { display: none; }
/* 正在深度思考：标题流光 + 图标呼吸 */
.think-wrap.is-live .think-label { background: linear-gradient(90deg, var(--dc-text-dim) 0%, var(--dc-text) 45%, var(--dc-text-dim) 90%); background-size: 220% 100%; -webkit-background-clip: text; background-clip: text; color: transparent; -webkit-text-fill-color: transparent; animation: thinkShine 1.8s linear infinite; }
.think-wrap.is-live .think-ic { animation: thinkPulse 1.4s ease-in-out infinite; }
.think-wrap.is-live .think-head { color: var(--dc-text-mid); }
@keyframes thinkShine { from { background-position: 110% 0; } to { background-position: -110% 0; } }
@keyframes thinkPulse { 0%, 100% { opacity: .55; } 50% { opacity: 1; } }
.think-body { margin: 1px 0 6px 7px; padding: 1px 0 1px 14px; border-left: 2px solid var(--dc-border); display: flex; flex-direction: column; gap: 8px; min-width: 0; animation: thinkIn .18s ease; }
@keyframes thinkIn { from { opacity: 0; transform: translateY(-3px); } to { opacity: 1; transform: none; } }
.think-text { font-size: 12.5px; line-height: 1.75; color: var(--dc-text-mid); white-space: pre-wrap; word-break: break-word; }
.think-text.is-wait { color: var(--dc-text-dim); }

/* 回答 markdown 渲染 */
.md-body :deep(p) { margin: 0 0 6px; }
.md-body :deep(p:last-child) { margin-bottom: 0; }
.md-body :deep(ul), .md-body :deep(ol) { margin: 4px 0 6px; padding-left: 20px; }
.md-body :deep(li) { margin: 2px 0; }
.md-body :deep(h1), .md-body :deep(h2), .md-body :deep(h3), .md-body :deep(h4) { margin: 10px 0 5px; font-size: 13.5px; font-weight: 700; line-height: 1.4; color: var(--dc-text); }
.md-body :deep(h1:first-child), .md-body :deep(h2:first-child), .md-body :deep(h3:first-child) { margin-top: 0; }
.md-body :deep(code) { padding: 1px 5px; border-radius: 4px; background: var(--dc-bg-deep); color: var(--dc-text-mid, var(--dc-text)); font-size: 12px; font-family: ui-monospace, SFMono-Regular, Consolas, monospace; word-break: break-word; }
.md-body :deep(pre) { margin: 6px 0; padding: 8px 10px; border-radius: 6px; background: var(--dc-bg-deep); overflow-x: auto; }
.md-body :deep(pre code) { padding: 0; background: transparent; font-size: 11.5px; line-height: 1.55; white-space: pre; word-break: normal; }
.md-body :deep(blockquote) { margin: 6px 0; padding: 4px 10px; border-left: 3px solid var(--dc-primary); background: var(--dc-primary-wash); border-radius: 0 6px 6px 0; color: var(--dc-text-mid, var(--dc-text)); }
.md-body :deep(blockquote p) { margin: 0; }
.md-body :deep(table) { border-collapse: collapse; margin: 6px 0; font-size: 12px; display: block; overflow-x: auto; }
.md-body :deep(th), .md-body :deep(td) { border: 1px solid var(--dc-border); padding: 4px 8px; text-align: left; white-space: nowrap; }
.md-body :deep(th) { background: var(--dc-bg-soft); font-weight: 600; }
.md-body :deep(a) { color: var(--dc-primary); text-decoration: none; }
.md-body :deep(a:hover) { text-decoration: underline; }
.md-body :deep(hr) { border: none; border-top: 1px solid var(--dc-border); margin: 8px 0; }

/* 只读检查 */
/* 只读排查工具行：平时是一行灰色文字（图标 + 命令），点开才变卡片显示输出 */
.probe-wrap { min-width: 0; border: 1px solid transparent; border-radius: 10px; transition: background .15s ease, border-color .15s ease; }
.probe-wrap.is-open { border-color: var(--dc-border-soft, var(--dc-border)); background: var(--ai-inset-bg, var(--dc-bg-soft)); overflow: hidden; }
.probe-row { display: flex; align-items: center; gap: 7px; width: 100%; padding: 4px 0; border: none; border-radius: 8px; background: transparent; color: var(--dc-text-dim); font-family: inherit; font-size: 13px; line-height: 1.4; text-align: left; cursor: pointer; transition: color .15s ease; }
.probe-row:hover, .probe-wrap.is-open .probe-row { color: var(--dc-text-mid); }
.probe-wrap.is-open .probe-row { padding: 6px 10px; }
.probe-ic { display: inline-flex; flex-shrink: 0; }
.probe-cmd { flex: 0 1 auto; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
/* 耗时跟在命令后面（不再推到最右） */
.probe-ms { flex-shrink: 0; font-size: 11px; color: var(--dc-text-weak); white-space: nowrap; }
.probe-caret { flex-shrink: 0; font-size: 11px; color: var(--dc-text-weak); opacity: .6; transition: transform .15s ease, opacity .15s ease; }
.probe-row:hover .probe-caret, .probe-wrap.is-open .probe-caret { opacity: .95; }
.probe-wrap.is-open .probe-caret { transform: rotate(90deg); }
.probe-wrap.is-bad .probe-cmd { color: var(--dc-danger); }
.probe-card { border-top: 1px solid var(--dc-border-soft, var(--dc-border)); padding: 8px 10px 10px; min-width: 0; }
.probe-out { margin: 0; max-height: 220px; overflow: auto; padding: 7px 9px; border-radius: 6px; background: var(--dc-code-bg, var(--dc-bg-deep)); border: 1px solid var(--dc-border); color: var(--dc-text-mid, var(--dc-text)); font-size: 11.5px; line-height: 1.55; white-space: pre-wrap; word-break: break-word; font-family: ui-monospace, SFMono-Regular, Consolas, monospace; }

.plan-hint { display: flex; gap: 6px; align-items: flex-start; padding: 7px 9px; border-radius: 8px; background: rgba(245, 179, 77, .1); border: 1px solid rgba(245, 179, 77, .22); color: var(--dc-warning); font-size: 11px; line-height: 1.45; }
.plan-hint .el-icon { margin-top: 2px; flex-shrink: 0; }

/* 执行步骤卡 */
.step-card { border-radius: 8px; border: 1px solid var(--dc-border); border-left: 3px solid var(--dc-primary); background: var(--dc-bg-card); padding: 8px 10px; }
.step-card.sc-change { border-left-color: #d19a00; }
.step-card.sc-destructive { border-left-color: var(--dc-danger); }
.sc-head { display: flex; align-items: center; gap: 6px; flex-wrap: wrap; }
.sc-seq { width: 18px; height: 18px; border-radius: 999px; background: var(--dc-bg-hover); color: var(--dc-text-mid, var(--dc-text)); font-size: 11px; display: inline-flex; align-items: center; justify-content: center; flex-shrink: 0; }
.sc-title { flex: 1; min-width: 80px; font-size: 12.5px; font-weight: 600; color: var(--dc-text); }
.sc-cmd { margin: 6px 0 0; padding: 6px 8px; border-radius: 4px; background: var(--dc-bg-deep); color: var(--dc-text-mid, var(--dc-text)); font-size: 12px; line-height: 1.5; white-space: pre-wrap; word-break: break-all; font-family: ui-monospace, SFMono-Regular, Consolas, monospace; }
.sc-explain { margin-top: 6px; font-size: 11.5px; line-height: 1.55; color: var(--dc-text-dim); }
.sc-verify { margin-top: 6px; display: flex; gap: 6px; align-items: baseline; font-size: 11px; color: var(--dc-text-dim); }
.sc-verify code { color: var(--dc-text-mid, var(--dc-text)); font-family: ui-monospace, SFMono-Regular, Consolas, monospace; word-break: break-all; }
.sc-confirm-tip { margin-top: 6px; text-align: right; font-size: 10.5px; color: var(--dc-text-dim); }
.confirm-bar { display: flex; align-items: center; justify-content: space-between; gap: 10px; flex-wrap: wrap; margin-top: 10px; padding: 8px 10px; border-radius: 8px; background: rgba(245, 179, 77, .08); border: 1px solid rgba(245, 179, 77, .26); }
.cf-prompt { display: inline-flex; align-items: center; gap: 6px; font-size: 12.5px; font-weight: 600; color: var(--dc-warning); }
.cf-prompt .el-icon { font-size: 14px; }
.cf-actions { display: flex; align-items: center; gap: 6px; flex-wrap: wrap; }
.cf-btn { display: inline-flex; align-items: center; justify-content: center; gap: 5px; height: 28px; padding: 0 10px; border: 1px solid transparent; border-radius: 7px; background: transparent; color: var(--dc-text-mid, var(--dc-text)); font-size: 12px; font-family: inherit; line-height: 1; cursor: pointer; white-space: nowrap; transition: color .15s ease, background .15s ease, border-color .15s ease, opacity .15s ease; }
.cf-btn:hover:not(:disabled) { color: var(--dc-text); background: var(--dc-bg-hover); }
.cf-btn:disabled { opacity: .55; cursor: default; }
.cf-btn.cf-primary { padding: 0 12px; font-weight: 600; color: var(--dc-on-primary); background: var(--dc-primary); border-color: var(--dc-primary); }
.cf-btn.cf-primary:hover:not(:disabled) { color: var(--dc-on-primary); background: var(--dc-primary); filter: brightness(1.08); }
.cf-key { font-size: 11px; opacity: .78; }
.sc-out { margin: 8px 0 0; max-height: 170px; overflow: auto; padding: 6px 8px; border-radius: 4px; background: var(--dc-bg-deep); color: var(--dc-text-mid, var(--dc-text)); font-size: 11.5px; line-height: 1.5; white-space: pre-wrap; word-break: break-word; font-family: ui-monospace, SFMono-Regular, Consolas, monospace; }
.sc-error { margin-top: 6px; font-size: 11.5px; color: var(--dc-danger); white-space: pre-wrap; word-break: break-word; line-height: 1.45; }
.sc-rejected { margin-top: 6px; font-size: 11px; color: var(--dc-text-dim); }
.risk-badge, .status-badge, .step-status { flex: none; padding: 0 6px; border-radius: 4px; line-height: 18px; font-size: 11px; background: var(--dc-primary-soft); color: var(--dc-primary); white-space: nowrap; }
.rk-change { color: #a87900; background: rgba(209, 154, 0, .14); }
.rk-destructive { color: var(--dc-danger); background: rgba(220, 60, 60, .14); }
.step-status, .status-badge { background: var(--dc-bg-soft, var(--dc-bg-hover)); color: var(--dc-text-weak); }
.st-completed, .st-success { color: #16a34a; background: rgba(74, 222, 128, .12); }
.st-failed { color: var(--dc-danger); background: rgba(220, 60, 60, .14); }
.st-running { color: var(--dc-primary); background: var(--dc-primary-wash); }
.st-cancelled, .st-rejected { color: var(--dc-text-dim); }
.st-pending, .st-planned { color: var(--dc-warning); background: rgba(245, 179, 77, .14); }
.planning { display: flex; align-items: center; gap: 8px; font-size: 12px; color: var(--dc-text-dim); padding: 2px 0; }
.spin { animation: spin 1s linear infinite; }
@keyframes spin { to { transform: rotate(360deg); } }
@keyframes aiFadeIn { from { opacity: 0; transform: translateY(6px); } to { opacity: 1; transform: translateY(0); } }
.plan-error { padding: 10px 11px; border-radius: 9px; background: rgba(255, 97, 97, .08); border: 1px solid rgba(255, 97, 97, .25); color: var(--dc-danger); font-size: 12px; }
.err-title { display: flex; align-items: center; gap: 5px; font-weight: 600; margin-bottom: 5px; }
.plan-error pre { margin: 0 0 8px; white-space: pre-wrap; word-break: break-word; font-family: inherit; line-height: 1.5; color: var(--dc-text-mid, var(--dc-text)); }

/* 输入区：CodeBuddy 风格卡片（多行输入 + 底栏：模式 / 模型 / 用量环 / 发送） */
.ai-composer { flex-shrink: 0; padding: 10px 10px 8px; }
.composer-box { border: 1px solid var(--dc-border); border-radius: 12px; background: var(--dc-bg-input); box-shadow: 0 2px 10px rgba(0, 0, 0, .06); overflow: hidden; transition: border-color .2s, box-shadow .2s; }
.composer-box:focus-within { border-color: var(--dc-primary); box-shadow: 0 0 0 3px var(--dc-primary-wash); }
.composer-textarea :deep(.el-textarea__inner) { resize: none; background: transparent !important; border: none !important; box-shadow: none !important; border-radius: 0 !important; color: var(--dc-text); padding: 12px 14px 6px; font-size: 13px; line-height: 1.65; font-family: inherit; }
.composer-textarea :deep(.el-textarea__inner:focus) { box-shadow: none !important; outline: none; }
.composer-textarea :deep(.el-textarea__inner::placeholder) { color: var(--dc-text-weak); }
.composer-textarea :deep(.el-textarea) { border: none !important; box-shadow: none !important; background: transparent !important; }
.composer-bar { display: flex; align-items: center; gap: 6px; padding: 7px 8px 8px; border-top: 1px solid var(--dc-border-soft, var(--dc-border)); overflow: hidden; }
.composer-bar > * { flex-shrink: 0; }
.mode-switch { display: inline-flex; align-items: center; gap: 2px; height: 28px; padding: 2px; box-sizing: border-box; border: 1px solid var(--dc-border); border-radius: 8px; background: var(--dc-bg-soft, var(--dc-bg-hover)); }
.mode-btn { display: inline-flex; align-items: center; gap: 4px; height: 22px; padding: 0 8px; border: none; border-radius: 6px; background: transparent; color: var(--dc-text-dim); font-size: 11.5px; font-weight: 600; font-family: inherit; line-height: 1; cursor: pointer; transition: color .15s ease, background .15s ease, box-shadow .15s ease; }
.mode-btn .el-icon { font-size: 12px; }
.mode-btn:hover { color: var(--dc-primary); }
.mode-btn.active { color: var(--dc-primary); background: var(--dc-primary-wash); box-shadow: inset 0 0 0 1px var(--dc-primary); }
.composer-bar :deep(.el-dropdown) { margin-left: auto; line-height: 1; }
.composer-pick { display: inline-flex; align-items: center; gap: 4px; height: 28px; max-width: 140px; padding: 0 9px; border: 1px solid var(--dc-border); border-radius: 8px; background: transparent; color: var(--dc-text); font-size: 12px; font-family: inherit; cursor: pointer; transition: border-color .15s ease, color .15s ease, background .15s ease; }
.composer-pick:hover { border-color: var(--dc-primary); color: var(--dc-primary); }
.composer-pick :deep(.el-icon) { font-size: 12px; color: currentColor; opacity: .8; }
.composer-pick-tx { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.composer-pick-caret { flex-shrink: 0; }
.composer-run { width: 28px; height: 28px; padding: 0; border-radius: 8px; }
.composer-run :deep(.el-icon) { font-size: 15px; }
.composer-run.is-stop { background: #d64545 !important; border-color: #d64545 !important; }
.composer-run.is-stop:hover { background: #e05a5a !important; border-color: #e05a5a !important; }
.composer-run .stop-sq { display: inline-block; width: 10px; height: 10px; border-radius: 2px; background: #fff; }
/* 语音输入按钮：与发送按钮同规格的圆角图标钮；识别中红色 + 呼吸光圈提示（与数据库面板一致） */
.voice-btn {
  width: 28px; height: 28px; padding: 0; flex-shrink: 0;
  display: inline-flex; align-items: center; justify-content: center;
  border-radius: 8px; cursor: pointer;
  background: transparent; border: 1px solid var(--dc-border);
  color: var(--dc-text); font-family: inherit;
  transition: border-color .15s ease, color .15s ease, background .15s ease;
}
.voice-btn:hover { border-color: var(--dc-primary); color: var(--dc-primary); }
.voice-btn.listening {
  border-color: #f56c6c; color: #f56c6c;
  animation: voice-pulse 1.2s ease-in-out infinite;
}
@keyframes voice-pulse {
  0%, 100% { box-shadow: 0 0 0 0 rgba(245, 108, 108, .35); }
  50% { box-shadow: 0 0 0 4px rgba(245, 108, 108, .12); }
}
.composer-hint { margin-top: 6px; text-align: center; font-size: 10.5px; color: var(--dc-text-weak); line-height: 1.4; }

/* 记忆抽屉（与数据库 AI 面板同一套样式：标题 / 一行记忆卡 / 删除按钮） */
.mate-drawer { max-width: 92vw; }
.mate-head { display: flex; align-items: center; justify-content: space-between; gap: 12px; }
.mate-body { height: 100%; }
.mate-empty { padding: 24px 4px; text-align: center; font-size: 12px; color: var(--dc-text-weak); }
.mate-error {
  display: flex; align-items: center; gap: 8px; margin-bottom: 10px; padding: 6px 10px;
  border: 1px solid var(--dc-danger-soft, #f3c9c9); border-left: 3px solid var(--dc-danger, #d64545);
  border-radius: 6px; background: var(--dc-danger-wash, rgba(214, 69, 69, .06));
  font-size: 12px; color: var(--dc-danger, #d64545);
}
.mate-error-txt { flex: 1; min-width: 0; }
.mem-add { display: flex; gap: 8px; margin-bottom: 12px; }
.mem-add :deep(.el-input) { flex: 1; min-width: 0; }
.mem-card {
  display: flex; align-items: center; gap: 10px;
  margin-bottom: 8px; padding: 6px 8px 6px 14px;
  border: 1px solid var(--dc-border-soft); border-radius: 10px; background: var(--dc-bg-card);
  transition: background .15s ease, border-color .15s ease;
}
.mem-card:hover { border-color: var(--dc-border); background: var(--dc-bg-soft); }
.mem-fact {
  flex: 1 1 auto; min-width: 0;
  font-size: 13px; color: var(--dc-text); line-height: 1.6;
  overflow: hidden; text-overflow: ellipsis; white-space: nowrap;
}
.mem-meta { flex: none; display: flex; align-items: center; gap: 10px; font-size: 11px; color: var(--dc-text-weak); }
.mem-date { flex: none; font-variant-numeric: tabular-nums; letter-spacing: .2px; }
.mem-del {
  flex: none; display: inline-flex; align-items: center; justify-content: center;
  width: 24px; height: 24px; margin-left: 2px;
  border: none; border-radius: 6px; background: transparent;
  color: var(--dc-danger); cursor: pointer; opacity: .55;
  transition: opacity .15s ease, background .15s ease;
}
.mem-card:hover .mem-del { opacity: 1; }
.mem-del:hover { background: rgba(220, 60, 60, .14); }
</style>
