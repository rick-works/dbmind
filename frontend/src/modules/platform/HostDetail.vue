<template>
  <!-- Windows RDP 桌面连接：独立面板，不触发任何 SSH PTY / 运维指标接口 -->
  <section v-if="isRdp" class="host-detail rdp-view">
    <div class="rdp-bar">
      <div class="rdp-bar-actions">
        <el-button
          v-if="rdpMode !== 'web'"
          class="rdp-act"
          size="small"
          :class="{ 'is-active': rdpSettingsOpen }"
          @click="rdpSettingsOpen = !rdpSettingsOpen"
        >
          <el-icon><SetUp /></el-icon>{{ $t('plat.ops.rdp.settings') }}
        </el-button>
        <div class="rdp-mode-switch" role="group">
          <button
            type="button"
            class="rdp-mode-btn"
            :class="{ active: rdpMode === 'mstsc' }"
            :title="$t('plat.ops.rdp.modeMstscTip')"
            @click="setRdpMode('mstsc')"
          >{{ $t('plat.ops.rdp.modeMstsc') }}</button>
          <button
            type="button"
            class="rdp-mode-btn"
            :class="{ active: rdpMode === 'web' }"
            :title="$t('plat.ops.rdp.modeWebTip')"
            @click="setRdpMode('web')"
          >{{ $t('plat.ops.rdp.modeWeb') }}</button>
        </div>
        <el-button class="rdp-connect" type="primary" size="small" :loading="rdpConnecting" @click="connectRdp">
          <el-icon v-if="!rdpConnecting"><Monitor /></el-icon>{{ $t('plat.ops.rdp.connect') }}
        </el-button>
      </div>
    </div>

    <div class="rdp-content">
      <div v-if="rdpMessage" class="rdp-notice" :class="{ 'is-err': rdpError }">
        <el-icon><Warning v-if="rdpError" /><CircleCheckFilled v-else /></el-icon>
        <pre>{{ rdpMessage }}</pre>
        <button type="button" class="rdp-notice-close" :title="$t('common.close')" @click="rdpMessage = ''">
          <el-icon><Close /></el-icon>
        </button>
      </div>

      <div class="rdp-top">
        <!-- 连接目标 -->
        <div class="rdp-card rdp-overview">
          <div class="rdp-card-head">
            <span>{{ $t('plat.ops.rdp.targetLabel') }}</span>
            <button type="button" class="rdp-ghost-btn" @click="copyRdpTarget">
              <el-icon><CopyDocument /></el-icon>{{ $t('plat.ops.rdp.copyTarget') }}
            </button>
          </div>
          <div class="rdp-ov-addr">
            <span class="rdp-addr">{{ host.host }}:{{ host.port }}</span>
            <span class="rdp-user-chip">{{ host.username }}</span>
          </div>
          <div class="rdp-status-line" :class="{ ok: rdpProbeOk === true, bad: rdpProbeOk === false }">
            <span class="rdp-status-dot"></span>
            <span class="rdp-status-text" :title="rdpStatusText">{{ rdpStatusText }}</span>
            <span class="rdp-status-actions">
              <button type="button" class="rdp-link" :disabled="rdpProbing" @click="probeRdp">
                <el-icon><Refresh /></el-icon>{{ $t('plat.ops.rdp.recheck') }}
              </button>
              <button
                v-if="rdpState !== 'idle'"
                type="button"
                class="rdp-link is-danger"
                :disabled="rdpCleaning"
                @click="cleanupRdp"
              >
                <el-icon><Close /></el-icon>{{ $t('plat.ops.rdp.cleanup') }}
              </button>
            </span>
          </div>
        </div>

        <!-- 连接信息 -->
        <div class="rdp-card rdp-info">
          <div class="rdp-card-head"><span>{{ $t('plat.ops.rdp.infoTitle') }}</span></div>
          <div class="rdp-kv">
            <div><span>{{ $t('plat.ops.rdp.fieldUser') }}</span><b>{{ host.username }}</b></div>
            <div><span>{{ $t('plat.ops.rdp.fieldAuth') }}</span><b>{{ $t('plat.ops.rdp.authPassword') }}</b></div>
            <div>
              <span>{{ $t('plat.ops.rdp.fieldJump') }}</span>
              <b>{{ rdpProxyEnabled ? rdpProxyStateText + ' · ' + rdpProxyLabel + ' ' + rdpProxyDesc : rdpProxyStateText }}</b>
            </div>
            <div><span>{{ $t('plat.ops.rdp.lastConnect') }}</span><b>{{ rdpLastText }}</b></div>
          </div>
        </div>
      </div>

      <!-- 显示与重定向设置（分三组：显示 / 重定向 / 体验与安全） -->
      <div v-if="rdpSettingsOpen && rdpMode !== 'web'" class="rdp-card rdp-settings">
        <div class="rdp-card-head">
          <span>{{ $t('plat.ops.rdp.configTitle') }}</span>
          <el-button size="small" type="primary" :loading="rdpSaving" @click="saveRdpOptions">
            {{ $t('plat.ops.rdp.savePreset') }}
          </el-button>
        </div>
        <div class="rdp-set-groups">
          <div class="rdp-set-group">
            <div class="rdp-set-title">{{ $t('plat.ops.rdp.groupDisplay') }}</div>
            <label class="rdp-set-row">
              <span class="rdp-set-label">
                <span class="rdp-set-text">{{ $t('plat.host.rdpFullScreen') }}</span>
                <q-hint :text="$t('plat.ops.rdp.tip.fullScreen')" />
              </span>
              <el-switch v-model="rdpOpts.fullScreen" @change="onFullScreenChange" />
            </label>
            <template v-if="!rdpOpts.fullScreen">
              <label class="rdp-set-row">
                <span class="rdp-set-label">
                  <span class="rdp-set-text">{{ $t('plat.host.rdpWidth') }}</span>
                  <q-hint :text="$t('plat.ops.rdp.tip.width')" />
                </span>
                <el-input-number v-model="rdpOpts.width" :min="640" :max="7680" size="small" controls-position="right" />
              </label>
              <label class="rdp-set-row">
                <span class="rdp-set-label">
                  <span class="rdp-set-text">{{ $t('plat.host.rdpHeight') }}</span>
                  <q-hint :text="$t('plat.ops.rdp.tip.height')" />
                </span>
                <el-input-number v-model="rdpOpts.height" :min="480" :max="4320" size="small" controls-position="right" />
              </label>
            </template>
            <label class="rdp-set-row">
              <span class="rdp-set-label">
                <span class="rdp-set-text">{{ $t('plat.host.rdpMultiMon') }}</span>
                <q-hint :text="$t('plat.ops.rdp.tip.multiMon')" />
              </span>
              <el-switch v-model="rdpOpts.multiMon" @change="onMultiMonChange" />
            </label>
            <label class="rdp-set-row">
              <span class="rdp-set-label">
                <span class="rdp-set-text">{{ $t('plat.ops.rdp.smartSizing') }}</span>
                <q-hint :text="$t('plat.ops.rdp.tip.smartSizing')" />
              </span>
              <el-switch v-model="rdpOpts.smartSizing" />
            </label>
            <label class="rdp-set-row">
              <span class="rdp-set-label">
                <span class="rdp-set-text">{{ $t('plat.ops.rdp.dynamicResolution') }}</span>
                <q-hint :text="$t('plat.ops.rdp.tip.dynamicResolution')" />
              </span>
              <el-switch v-model="rdpOpts.dynamicResolution" />
            </label>
          </div>

          <div class="rdp-set-group">
            <div class="rdp-set-title">{{ $t('plat.ops.rdp.groupRedirect') }}</div>
            <label class="rdp-set-row">
              <span class="rdp-set-label">
                <span class="rdp-set-text">{{ $t('plat.host.rdpClipboard') }}</span>
                <q-hint :text="$t('plat.ops.rdp.tip.clipboard')" />
              </span>
              <el-switch v-model="rdpOpts.redirectClipboard" />
            </label>
            <label class="rdp-set-row">
              <span class="rdp-set-label">
                <span class="rdp-set-text">{{ $t('plat.ops.rdp.redirectMic') }}</span>
                <q-hint :text="$t('plat.ops.rdp.tip.mic')" />
              </span>
              <el-switch v-model="rdpOpts.redirectMic" />
            </label>
            <label class="rdp-set-row">
              <span class="rdp-set-label">
                <span class="rdp-set-text">{{ $t('plat.host.rdpDrives') }}</span>
                <q-hint :text="$t('plat.ops.rdp.tip.drives')" />
              </span>
              <el-switch v-model="rdpOpts.redirectDrives" />
            </label>
            <label class="rdp-set-row">
              <span class="rdp-set-label">
                <span class="rdp-set-text">{{ $t('plat.host.rdpPrinters') }}</span>
                <q-hint :text="$t('plat.ops.rdp.tip.printers')" />
              </span>
              <el-switch v-model="rdpOpts.redirectPrinters" />
            </label>
            <label class="rdp-set-row">
              <span class="rdp-set-label">
                <span class="rdp-set-text">{{ $t('plat.host.rdpAudio') }}</span>
                <q-hint :text="$t('plat.ops.rdp.tip.audio')" />
              </span>
              <el-switch v-model="rdpOpts.redirectAudio" />
            </label>
            <label class="rdp-set-row">
              <span class="rdp-set-label">
                <span class="rdp-set-text">{{ $t('plat.ops.rdp.redirectSmartcards') }}</span>
                <q-hint :text="$t('plat.ops.rdp.tip.smartcards')" />
              </span>
              <el-switch v-model="rdpOpts.redirectSmartcards" />
            </label>
            <label class="rdp-set-row">
              <span class="rdp-set-label">
                <span class="rdp-set-text">{{ $t('plat.ops.rdp.redirectComports') }}</span>
                <q-hint :text="$t('plat.ops.rdp.tip.comports')" />
              </span>
              <el-switch v-model="rdpOpts.redirectComports" />
            </label>
          </div>

          <div class="rdp-set-group">
            <div class="rdp-set-title">{{ $t('plat.ops.rdp.groupExperience') }}</div>
            <div class="rdp-set-row is-block">
              <span class="rdp-set-label">
                <span class="rdp-set-text">{{ $t('plat.ops.rdp.experience') }}</span>
                <q-hint :text="$t('plat.ops.rdp.tip.experience')" />
              </span>
              <div class="rdp-seg">
                <button
                  v-for="e in rdpExperienceList"
                  :key="e"
                  type="button"
                  class="rdp-seg-btn"
                  :class="{ active: rdpOpts.experience === e }"
                  @click="rdpOpts.experience = e"
                >{{ $t('plat.ops.rdp.exp.' + e) }}</button>
              </div>
            </div>
            <label class="rdp-set-row">
              <span class="rdp-set-label">
                <span class="rdp-set-text">{{ $t('plat.host.rdpNla') }}</span>
                <q-hint :text="$t('plat.ops.rdp.tip.nla')" />
              </span>
              <el-switch v-model="rdpOpts.nla" />
            </label>
            <label class="rdp-set-row">
              <span class="rdp-set-label">
                <span class="rdp-set-text">{{ $t('plat.ops.rdp.keyboardHook') }}</span>
                <q-hint :text="$t('plat.ops.rdp.tip.keyboardHook')" />
              </span>
              <el-switch v-model="rdpOpts.keyboardHook" />
            </label>
            <label class="rdp-set-row">
              <span class="rdp-set-label">
                <span class="rdp-set-text">{{ $t('plat.host.rdpAdmin') }}</span>
                <q-hint :text="$t('plat.ops.rdp.tip.adminSession')" />
              </span>
              <el-switch v-model="rdpOpts.adminSession" />
            </label>
            <label class="rdp-set-row">
              <span class="rdp-set-label">
                <span class="rdp-set-text">{{ $t('plat.ops.rdp.restrictedAdmin') }}</span>
                <q-hint :text="$t('plat.ops.rdp.tip.restrictedAdmin')" />
              </span>
              <el-switch v-model="rdpOpts.restrictedAdmin" @change="onRestrictedAdminChange" />
            </label>
            <label class="rdp-set-row">
              <span class="rdp-set-label">
                <span class="rdp-set-text">{{ $t('plat.ops.rdp.remoteCredGuard') }}</span>
                <q-hint :text="$t('plat.ops.rdp.tip.remoteCredGuard')" />
              </span>
              <el-switch v-model="rdpOpts.remoteCredGuard" @change="onCredGuardChange" />
            </label>
          </div>
        </div>
      </div>
    </div>

    <!-- 应用内 Web 远程桌面（IronRDP WASM） -->
    <web-rdp-stage v-if="webRdpOpen" :key="host.id" :host="host" @close="closeWebRdp" @status="onWebRdpStatus" />

    <!-- CredSSP 兼容性拦截说明：点击「连接」时弹窗展示，不在页面上常驻 -->
    <el-dialog
      v-model="credsspDialogOpen"
      width="min(580px, 92vw)"
      append-to-body
      destroy-on-close
      class="credssp-dialog"
      @closed="onCredsspDialogClosed"
    >
      <div class="credssp-hero">
        <span class="credssp-hero-ic"><el-icon><WarningFilled /></el-icon></span>
        <div class="credssp-hero-text">
          <div class="credssp-title">{{ $t('plat.ops.rdp.credsspTitle') }}</div>
        </div>
      </div>

      <template v-if="credsspStructured">
        <div class="credssp-info">
          <div class="credssp-fact">
            <span class="credssp-fact-k">{{ $t('plat.ops.rdp.credsspFactTarget') }}</span>
            <span class="credssp-fact-v">{{ credsspTarget }}</span>
          </div>
          <div class="credssp-fact">
            <span class="credssp-fact-k">{{ $t('plat.ops.rdp.credsspFactTime') }}</span>
            <span class="credssp-fact-v">{{ credsspEventText }}</span>
          </div>
          <div class="credssp-fact">
            <span class="credssp-fact-k">{{ $t('plat.ops.rdp.credsspFactPolicy') }}</span>
            <span class="credssp-fact-v">{{ credsspPolicyText }}</span>
          </div>
          <div class="credssp-info-note">
            <div class="credssp-note-row">
              <span class="credssp-note-k">{{ $t('plat.ops.rdp.credsspFactReason') }}</span>
              <span class="credssp-note-v">{{ $t('plat.ops.rdp.credsspReason') }}</span>
            </div>
            <div class="credssp-note-row">
              <span class="credssp-note-k">{{ $t('plat.ops.rdp.credsspFactImpact') }}</span>
              <span class="credssp-note-v">{{ $t('plat.ops.rdp.credsspImpact') }}</span>
            </div>
          </div>
        </div>

        <div class="credssp-fix">
          <div class="credssp-fix-title">{{ $t('plat.ops.rdp.credsspFixTitle') }}</div>
          <div class="credssp-fix-row">
            <span class="credssp-tag is-rec">{{ $t('plat.ops.rdp.credsspTagRec') }}</span>
            <span class="credssp-fix-text">{{ $t('plat.ops.rdp.credsspFixUpdate') }}</span>
          </div>
          <div class="credssp-fix-row">
            <span class="credssp-tag is-temp">{{ $t('plat.ops.rdp.credsspTagTemp') }}</span>
            <span class="credssp-fix-text">{{ $t('plat.ops.rdp.credsspFixReg') }}</span>
          </div>
          <div class="credssp-cmd-box">
            <div class="credssp-cmd-head">
              <span>{{ $t('plat.ops.rdp.credsspCmdLabel') }}</span>
              <el-button size="small" @click="copyCredsspFix">
                <el-icon style="margin-right: 4px"><CopyDocument /></el-icon>{{ $t('plat.ops.rdp.credsspCopyCmd') }}
              </el-button>
            </div>
            <code class="credssp-cmd">{{ credsspFixCmd }}</code>
          </div>
        </div>
      </template>
      <pre v-else class="credssp-detail">{{ credsspDialogText }}</pre>

      <template #footer>
        <div class="credssp-foot">
          <el-button @click="closeCredsspDialog">{{ $t('plat.ops.rdp.credsspCancel') }}</el-button>
          <el-button type="primary" @click="proceedAfterCredssp">{{ $t('plat.ops.rdp.credsspProceed') }}</el-button>
        </div>
      </template>
    </el-dialog>
  </section>

  <section v-else ref="rootEl" class="host-detail">
    <div class="host-tabs">
      <button
        v-for="item in tabs"
        :key="item.id"
        class="host-tab"
        :class="{ active: tab === item.id }"
        @click="switchTab(item.id)"
      >
        <el-icon v-if="item.id !== 'runs'"><component :is="item.icon" /></el-icon>
        <AiMark v-else class="tab-ai-mark" />
        <span>{{ $t(item.label) }}</span>
      </button>
    </div>

    <!-- 概览 -->
    <div v-if="tab === 'overview'" class="pane overview-pane">
      <div v-if="loadingOverview && !overview" class="pane-state">
        <el-icon class="spin"><Loading /></el-icon><span>{{ $t('plat.common.loading') }}</span>
      </div>
      <div v-else-if="overviewError" class="pane-state error">
        <el-icon><Warning /></el-icon>
        <span class="state-text">{{ $t('plat.ops.overview.error') }}</span>
        <pre class="err-pre">{{ overviewError }}</pre>
        <el-button size="small" @click="loadOverview()">{{ $t('plat.common.retry') }}</el-button>
      </div>
      <template v-else-if="overview">
        <div class="ov-hero">
          <div class="ov-hero-main">
            <div class="ov-hostname">{{ overview.hostname || host.name }}</div>
            <div class="ov-os">
              {{ overview.os || $t('plat.ops.os') }} · {{ overview.kernel || '-' }} · {{ overview.arch || '-' }}
            </div>
            <div v-if="overview.addresses && overview.addresses.length" class="ov-addrs">
              <span class="ov-addr-label">{{ $t('plat.ops.addresses') }}</span>
              <span v-for="a in overview.addresses" :key="a" class="ov-addr">{{ a }}</span>
            </div>
          </div>
          <div class="ov-hero-side">
            <div class="ov-kv"><span>{{ $t('plat.ops.uptime') }}</span><b>{{ overview.uptime || '-' }}</b></div>
            <div class="ov-kv"><span>{{ $t('plat.ops.user') }}</span><b>{{ overview.user || host.username }}</b></div>
          </div>
          <div class="ov-hero-actions">
            <el-button
              class="ov-live"
              :class="{ active: liveOverview }"
              size="small"
              :title="$t('plat.ops.overview.liveHint')"
              @click="toggleLiveOverview"
            >
              <i v-if="liveOverview" class="live-dot"></i>
              <el-icon v-else><VideoPlay /></el-icon>
              {{ liveOverview ? $t('plat.ops.overview.liveOn') : $t('plat.ops.overview.liveOff') }}
            </el-button>
            <el-button class="ov-refresh" size="small" :loading="loadingOverview" @click="loadOverview()">
              <el-icon v-if="!loadingOverview"><Refresh /></el-icon>{{ $t('plat.ops.overview.refresh') }}
            </el-button>
          </div>
        </div>
        <div class="ov-grid">
          <div class="ov-card">
            <div class="ov-card-head">
              <span>{{ $t('plat.ops.cpu') }}</span>
              <b>{{ cpuPercent === null ? '--' : cpuPercent.toFixed(2) + '%' }}</b>
            </div>
            <div class="ov-usage">
              <b class="ov-usage-val">{{ overview.cpuCores || '-' }}</b>
              <span v-if="overview.cpuCores" class="ov-usage-unit">{{ $t('plat.ops.coresUnit') }}</span>
            </div>
            <div v-if="loadParts.length" class="ov-loads">
              <div v-for="(v, i) in loadParts" :key="i" class="ov-load-item">
                <span>{{ loadLabels[i] }}</span>
                <b>{{ v }}</b>
              </div>
            </div>
            <div v-else class="ov-loads is-empty">-</div>
            <div class="ov-model" :title="overview.cpuModel">
              {{ $t('plat.ops.cpuModel') }} · {{ overview.cpuModel || '-' }}
            </div>
          </div>
          <div class="ov-card">
            <div class="ov-card-head">
              <span>{{ $t('plat.ops.memory') }}</span>
              <b>{{ memPercent.toFixed(2) }}%</b>
            </div>
            <div class="bar"><i :style="{ width: memPercent + '%' }" :class="{ warn: memPercent >= 85 }"></i></div>
            <div class="ov-facts">
              <div class="ov-fact"><span>{{ $t('plat.ops.used') }}</span><b>{{ formatBytes(overview.memUsed) }}</b></div>
              <div class="ov-fact"><span>{{ $t('plat.ops.total') }}</span><b>{{ formatBytes(overview.memTotal) }}</b></div>
              <div class="ov-fact"><span>{{ $t('plat.ops.avail') }}</span><b>{{ formatBytes(overview.memAvail) }}</b></div>
              <div v-if="overview.swapTotal" class="ov-fact">
                <span>{{ $t('plat.ops.swap') }}</span>
                <b>{{ formatBytes(overview.swapUsed) }} / {{ formatBytes(overview.swapTotal) }} · {{ swapPercent.toFixed(2) }}%</b>
              </div>
            </div>
          </div>
          <div class="ov-card">
            <div class="ov-card-head">
              <span>{{ $t('plat.ops.disk') }}</span>
              <b>{{ diskPercent.toFixed(2) }}%</b>
            </div>
            <div class="bar"><i :style="{ width: diskPercent + '%' }" :class="{ warn: diskPercent >= 85 }"></i></div>
            <div class="ov-facts">
              <div class="ov-fact"><span>{{ $t('plat.ops.used') }}</span><b>{{ formatBytes(overview.diskUsed) }}</b></div>
              <div class="ov-fact"><span>{{ $t('plat.ops.total') }}</span><b>{{ formatBytes(overview.diskTotal) }}</b></div>
              <div class="ov-fact"><span>{{ $t('plat.ops.avail') }}</span><b>{{ formatBytes(overview.diskAvail) }}</b></div>
            </div>
          </div>
          <div class="ov-card">
            <div class="ov-card-head">
              <span>{{ $t('plat.ops.kernel') }}</span>
              <b v-if="overview.arch">{{ overview.arch }}</b>
            </div>
            <div class="ov-kernel">{{ overview.kernel || '-' }}</div>
            <div class="ov-facts">
              <div class="ov-fact"><span>{{ $t('plat.ops.os') }}</span><b>{{ overview.os || '-' }}</b></div>
              <div class="ov-fact"><span>{{ $t('plat.ops.collectedAt') }}</span><b>{{ formatTime(overview.collectedAt) }}</b></div>
            </div>
          </div>
        </div>
        <div class="ov-detail-links">
          <span class="ov-detail-label">{{ $t('plat.ops.metrics.detailHint') }}</span>
          <button v-for="k in metricTabs" :key="k" type="button" class="ov-detail-btn" @click="switchTab(k)">
            {{ $t('plat.ops.metrics.' + k + '.title') }}
            <el-icon><ArrowRight /></el-icon>
          </button>
        </div>
        <div v-if="overview.disks && overview.disks.length" class="ov-card ov-disks">
          <div class="ov-card-head">
            <span>{{ $t('plat.ops.disks') }}</span>
            <span class="panel-count">{{ overview.disks.length }}</span>
          </div>
          <div v-for="d in overview.disks" :key="d.mount" class="disk-row">
            <span class="disk-mount" :title="d.mount">{{ d.mount }}</span>
            <div class="bar disk-bar"><i :style="{ width: pctNum(d.usePct) + '%' }" :class="{ warn: pctNum(d.usePct) >= 85 }"></i></div>
            <span class="disk-size">{{ formatBytes(d.used) }} / {{ formatBytes(d.total) }} · {{ $t('plat.ops.avail') }} {{ formatBytes(d.avail) }}</span>
            <b class="disk-pct">{{ pctNum(d.usePct).toFixed(2) + '%' }}</b>
          </div>
        </div>
      </template>
    </div>

    <!-- CPU / 内存 / 网络 / 磁盘 / 显卡 分项详细监控 -->
    <OpsMetricsPane v-else-if="metricTabs.includes(tab)" :host="host" :kind="tab" />

    <!-- 进程 -->
    <div v-else-if="tab === 'processes'" class="pane">
      <div class="pane-toolbar proc-toolbar">
        <div class="toolbar-actions">
          <el-input v-model="procFilter" size="small" clearable :prefix-icon="Search" class="pane-filter" :placeholder="$t('plat.ops.processes.filterPlaceholder')" />
          <el-radio-group v-model="procSort" size="small" @change="loadProcesses()">
            <el-radio-button value="cpu">{{ $t('plat.ops.processes.sortCpu') }}</el-radio-button>
            <el-radio-button value="mem">{{ $t('plat.ops.processes.sortMem') }}</el-radio-button>
          </el-radio-group>
          <el-button
            class="live-toggle"
            :class="{ active: isLive('processes') }"
            size="small"
            :title="$t('plat.ops.liveRefreshHint')"
            @click="toggleLiveRefresh('processes')"
          >
            <i v-if="isLive('processes')" class="live-dot"></i>
            <el-icon v-else><VideoPlay /></el-icon>
            {{ isLive('processes') ? $t('plat.ops.liveRefreshOn') : $t('plat.ops.liveRefresh') }}
          </el-button>
          <el-button size="small" :loading="loadingProcesses" @click="loadProcesses()">
            <el-icon><Refresh /></el-icon>{{ $t('plat.ops.refresh') }}
          </el-button>
        </div>
      </div>
      <div v-if="loadingProcesses && !processes.length" class="pane-state">
        <el-icon class="spin"><Loading /></el-icon><span>{{ $t('plat.common.loading') }}</span>
      </div>
      <div v-else-if="processesError" class="pane-state error">
        <el-icon><Warning /></el-icon>
        <span class="state-text">{{ $t('plat.ops.processes.error') }}</span>
        <pre class="err-pre">{{ processesError }}</pre>
        <el-button size="small" @click="loadProcesses()">{{ $t('plat.common.retry') }}</el-button>
      </div>
      <div v-else-if="!processes.length" class="pane-state">
        <el-icon><Cpu /></el-icon><span>{{ $t('plat.ops.processes.empty') }}</span>
      </div>
      <div v-else-if="!filteredProcesses.length" class="pane-state">
        <el-icon><Search /></el-icon><span>{{ $t('plat.ops.processes.noMatch') }}</span>
      </div>
      <div v-else class="table-wrap">
        <table class="data-table proc-table">
          <thead>
            <tr>
              <th class="num">{{ $t('plat.ops.processes.pid') }}</th>
              <th>{{ $t('plat.ops.processes.server') }}</th>
              <th>{{ $t('plat.ops.processes.user') }}</th>
              <th class="num">{{ $t('plat.ops.processes.cpu') }}</th>
              <th class="num">{{ $t('plat.ops.processes.mem') }}</th>
              <th class="num">{{ $t('plat.ops.processes.rss') }}</th>
              <th>{{ $t('plat.ops.processes.command') }}</th>
              <th class="actions-cell">{{ $t('plat.ops.processes.actions') }}</th>
            </tr>
          </thead>
          <tbody>
            <tr v-for="p in filteredProcesses" :key="p.pid">
              <td class="mono pid-cell num">{{ p.pid }}</td>
              <td class="mono service-cell" :title="p.service || ''">{{ p.service || '-' }}</td>
              <td class="mono">{{ p.user }}</td>
              <td class="num">{{ Number(p.cpu || 0).toFixed(1) }}</td>
              <td class="num">{{ Number(p.mem || 0).toFixed(1) }}</td>
              <td class="num">{{ formatKb(p.rssKb) }}</td>
              <td class="cmd-cell" :title="p.command">{{ p.command }}</td>
              <td class="actions-cell">
                <el-button size="small" text :disabled="!!procBusy" :loading="procBusy === p.pid" @click="killProc(p, 'TERM')">
                  {{ $t('plat.ops.processes.kill') }}
                </el-button>
                <el-button size="small" text type="danger" :disabled="!!procBusy" :loading="procBusy === p.pid" @click="killProc(p, 'KILL')">
                  {{ $t('plat.ops.processes.forceKill') }}
                </el-button>
              </td>
            </tr>
          </tbody>
        </table>
      </div>
    </div>

    <!-- 服务 -->
    <div v-else-if="tab === 'services'" class="pane">
      <div class="pane-toolbar svc-toolbar">
        <div class="toolbar-actions">
          <el-input v-model="svcFilter" size="small" clearable :prefix-icon="Search" class="pane-filter" :placeholder="$t('plat.ops.services.filterPlaceholder')" />
          <el-select v-model="svcState" size="small" class="state-select">
            <el-option :label="$t('plat.ops.services.allStates')" value="all" />
            <el-option :label="$t('plat.ops.services.stateActive')" value="active" />
            <el-option :label="$t('plat.ops.services.stateFailed')" value="failed" />
            <el-option :label="$t('plat.ops.services.stateInactive')" value="inactive" />
          </el-select>
          <el-button
            class="live-toggle"
            :class="{ active: isLive('services') }"
            size="small"
            :title="$t('plat.ops.liveRefreshHint')"
            @click="toggleLiveRefresh('services')"
          >
            <i v-if="isLive('services')" class="live-dot"></i>
            <el-icon v-else><VideoPlay /></el-icon>
            {{ isLive('services') ? $t('plat.ops.liveRefreshOn') : $t('plat.ops.liveRefresh') }}
          </el-button>
          <el-button size="small" :loading="loadingServices" @click="loadServices()">
            <el-icon><Refresh /></el-icon>{{ $t('plat.ops.refresh') }}
          </el-button>
        </div>
      </div>
      <div v-if="loadingServices && !services.length" class="pane-state">
        <el-icon class="spin"><Loading /></el-icon><span>{{ $t('plat.common.loading') }}</span>
      </div>
      <div v-else-if="servicesError" class="pane-state error">
        <el-icon><Warning /></el-icon>
        <span class="state-text">{{ $t('plat.ops.services.error') }}</span>
        <pre class="err-pre">{{ servicesError }}</pre>
        <el-button size="small" @click="loadServices()">{{ $t('plat.common.retry') }}</el-button>
      </div>
      <div v-else-if="!services.length" class="pane-state">
        <el-icon><SetUp /></el-icon><span>{{ $t('plat.ops.services.empty') }}</span>
      </div>
      <div v-else-if="!filteredServices.length" class="pane-state">
        <el-icon><Search /></el-icon><span>{{ $t('plat.ops.services.noMatch') }}</span>
      </div>
      <div v-else class="table-wrap">
        <table class="data-table svc-table">
          <thead>
            <tr>
              <th>{{ $t('plat.ops.services.unit') }}</th>
              <th class="center">{{ $t('plat.ops.services.state') }}</th>
              <th>{{ $t('plat.ops.services.desc') }}</th>
              <th class="actions-cell">{{ $t('plat.ops.services.actions') }}</th>
            </tr>
          </thead>
          <tbody>
            <tr v-for="s in filteredServices" :key="s.unit">
              <td class="unit-cell" :title="s.unit">
                <span class="unit-name">{{ s.unit }}</span>
                <span class="unit-load">{{ s.load }}</span>
              </td>
              <td class="center">
                <span class="svc-badge" :class="'svc-' + svcTone(s.active)">{{ s.active }} / {{ s.sub }}</span>
              </td>
              <td class="svc-desc" :title="s.description">{{ s.description || '-' }}</td>
              <td class="actions-cell svc-actions">
                <el-button
                  v-for="act in svcActions"
                  :key="act"
                  size="small"
                  text
                  :type="act === 'stop' || act === 'disable' ? 'danger' : ''"
                  :disabled="!!svcBusy"
                  :loading="svcBusy === s.unit + ':' + act"
                  @click="actService(s, act)"
                >{{ $t('plat.ops.services.' + act) }}</el-button>
              </td>
            </tr>
          </tbody>
        </table>
      </div>
    </div>

    <!-- 端口 -->
    <div v-else-if="tab === 'ports'" class="pane">
      <div class="pane-toolbar ports-toolbar">
        <div class="toolbar-actions">
          <el-input v-model="portFilter" size="small" clearable :prefix-icon="Search" class="pane-filter" :placeholder="$t('plat.ops.ports.filterPlaceholder')" />
          <el-select v-model="portProto" size="small" class="proto-select">
            <el-option :label="$t('plat.ops.ports.allProto')" value="all" />
            <el-option label="TCP" value="tcp" />
            <el-option label="UDP" value="udp" />
          </el-select>
          <el-button
            class="live-toggle"
            :class="{ active: isLive('ports') }"
            size="small"
            :title="$t('plat.ops.liveRefreshHint')"
            @click="toggleLiveRefresh('ports')"
          >
            <i v-if="isLive('ports')" class="live-dot"></i>
            <el-icon v-else><VideoPlay /></el-icon>
            {{ isLive('ports') ? $t('plat.ops.liveRefreshOn') : $t('plat.ops.liveRefresh') }}
          </el-button>
          <el-button size="small" :loading="loadingPorts" @click="loadPorts()">
            <el-icon><Refresh /></el-icon>{{ $t('plat.ops.refresh') }}
          </el-button>
        </div>
      </div>
      <div v-if="loadingPorts && !ports.length && !portsRaw" class="pane-state">
        <el-icon class="spin"><Loading /></el-icon><span>{{ $t('plat.common.loading') }}</span>
      </div>
      <div v-else-if="portsError" class="pane-state error">
        <el-icon><Warning /></el-icon>
        <span class="state-text">{{ $t('plat.ops.ports.error') }}</span>
        <pre class="err-pre">{{ portsError }}</pre>
        <el-button size="small" @click="loadPorts()">{{ $t('plat.common.retry') }}</el-button>
      </div>
      <template v-else>
        <div v-if="!ports.length" class="pane-state">
          <el-icon><Connection /></el-icon><span>{{ $t('plat.ops.ports.empty') }}</span>
        </div>
        <div v-else-if="!filteredPorts.length" class="pane-state">
          <el-icon><Search /></el-icon><span>{{ $t('plat.ops.ports.noMatch') }}</span>
        </div>
        <div v-else class="table-wrap">
          <table class="data-table ports-table">
            <thead>
              <tr>
                <th class="center">{{ $t('plat.ops.ports.proto') }}</th>
                <th class="center">{{ $t('plat.ops.ports.state') }}</th>
                <th>{{ $t('plat.ops.ports.local') }}</th>
                <th>{{ $t('plat.ops.ports.peer') }}</th>
                <th>{{ $t('plat.ops.ports.process') }}</th>
              </tr>
            </thead>
            <tbody>
              <tr v-for="(p, i) in filteredPorts" :key="i">
                <td class="mono center">{{ p.proto }}</td>
                <td class="center"><span class="svc-badge" :class="'svc-' + svcTone(p.state === 'LISTEN' ? 'active' : 'inactive')">{{ p.state }}</span></td>
                <td class="mono">{{ p.local }}</td>
                <td class="mono">{{ p.peer || '-' }}</td>
                <td class="cmd-cell" :title="p.process">{{ p.process || '-' }}</td>
              </tr>
            </tbody>
          </table>
        </div>
        <details v-if="portsRaw" class="raw-panel" :open="!ports.length">
          <summary>{{ $t('plat.ops.ports.raw') }}</summary>
          <pre class="raw-pre">{{ portsRaw }}</pre>
        </details>
      </template>
    </div>

    <!-- 日志 -->
    <div v-else-if="tab === 'logs'" class="pane logs-pane">
      <div class="pane-toolbar logs-toolbar">
        <div class="toolbar-actions">
          <el-input v-model="logFilter" size="small" clearable :prefix-icon="Search" class="pane-filter" :placeholder="$t('plat.ops.logs.filterPlaceholder')" />
          <span class="toolbar-label">{{ $t('plat.ops.logs.lines') }}</span>
          <el-select v-model="logLines" size="small" style="width: 108px" @change="loadLogs()">
            <el-option
              v-for="n in logLineOptions"
              :key="n"
              :label="$t('plat.ops.logs.linesOption', { n })"
              :value="n"
            />
          </el-select>
          <el-button size="small" :disabled="!filteredLogText" @click="copyLogs">
            <el-icon><CopyDocument /></el-icon>{{ $t('plat.ops.logs.copy') }}
          </el-button>
          <el-button
            class="live-toggle"
            :class="{ active: isLive('logs') }"
            size="small"
            :title="$t('plat.ops.liveRefreshHint')"
            @click="toggleLiveRefresh('logs')"
          >
            <i v-if="isLive('logs')" class="live-dot"></i>
            <el-icon v-else><VideoPlay /></el-icon>
            {{ isLive('logs') ? $t('plat.ops.liveRefreshOn') : $t('plat.ops.liveRefresh') }}
          </el-button>
          <el-button size="small" :loading="loadingLogs" @click="loadLogs()">
            <el-icon><Refresh /></el-icon>{{ $t('plat.ops.refresh') }}
          </el-button>
        </div>
      </div>
      <div v-if="loadingLogs && !logText" class="pane-state">
        <el-icon class="spin"><Loading /></el-icon><span>{{ $t('plat.common.loading') }}</span>
      </div>
      <div v-else-if="logsError" class="pane-state error">
        <el-icon><Warning /></el-icon>
        <span class="state-text">{{ $t('plat.ops.logs.error') }}</span>
        <pre class="err-pre">{{ logsError }}</pre>
        <el-button size="small" @click="loadLogs()">{{ $t('plat.common.retry') }}</el-button>
      </div>
      <div v-else-if="logText && !filteredLogText" class="pane-state">
        <el-icon><Search /></el-icon><span>{{ $t('plat.ops.logs.noMatch') }}</span>
      </div>
      <pre v-else-if="filteredLogText" class="log-view">{{ filteredLogText }}</pre>
      <div v-else class="pane-state">
        <el-icon><Tickets /></el-icon><span>{{ $t('plat.ops.logs.empty') }}</span>
      </div>
    </div>

    <!-- 文件 -->
    <div v-else-if="tab === 'files'" class="pane files-pane">
      <div class="pane-toolbar files-toolbar">
        <div class="toolbar-actions">
          <el-input v-model="fileFilter" size="small" clearable :prefix-icon="Search" class="pane-filter" :placeholder="$t('plat.ops.files.filterPlaceholder')" />
          <el-button
            class="live-toggle"
            :class="{ active: isLive('files') }"
            size="small"
            :title="$t('plat.ops.liveRefreshHint')"
            @click="toggleLiveRefresh('files')"
          >
            <i v-if="isLive('files')" class="live-dot"></i>
            <el-icon v-else><VideoPlay /></el-icon>
            {{ isLive('files') ? $t('plat.ops.liveRefreshOn') : $t('plat.ops.liveRefresh') }}
          </el-button>
          <el-button size="small" :loading="loadingFiles" @click="loadFiles()">
            <el-icon><Refresh /></el-icon>{{ $t('plat.ops.refresh') }}
          </el-button>
          <el-button size="small" @click="startMkdir">
            <el-icon><FolderAdd /></el-icon>{{ $t('plat.ops.files.newFolder') }}
          </el-button>
          <el-button size="small" :loading="uploading" @click="pickUpload()">
            <el-icon v-if="!uploading"><Upload /></el-icon>{{ uploadButtonLabel }}
          </el-button>
          <input ref="fileInputEl" type="file" multiple class="file-input-hidden" @change="onFilePicked" />
        </div>
      </div>
      <div class="file-pathbar">
        <el-input
          v-model="filePathInput"
          size="small"
          class="file-path-input"
          :placeholder="$t('plat.ops.files.pathPlaceholder')"
          @keydown.enter="goPath"
        />
        <el-button size="small" text :disabled="!filesParent" :title="$t('plat.ops.files.up')" @click="goParent">
          <el-icon><ArrowUp /></el-icon>{{ $t('plat.ops.files.up') }}
        </el-button>
        <el-button size="small" @click="goPath">{{ $t('plat.ops.files.go') }}</el-button>
      </div>
      <div v-if="transfers.length" class="transfer-list">
        <div
          v-for="t in transfers"
          :key="t.id"
          class="transfer-item"
          :class="'is-' + t.status"
        >
          <el-icon><Upload v-if="t.kind === 'upload'" /><Download v-else /></el-icon>
          <span class="transfer-name" :title="t.name">{{ t.name }}</span>
          <span class="transfer-path" :title="t.path">{{ t.path }}</span>
          <div class="transfer-bar"><i :style="{ width: t.percent + '%' }"></i></div>
          <span class="transfer-pct">{{ t.percent }}%</span>
          <span class="transfer-state">{{ transferStateText(t) }}</span>
          <button type="button" class="transfer-close" @click="dismissTransfer(t.id)">
            <el-icon><Close /></el-icon>
          </button>
        </div>
      </div>
      <div v-if="loadingFiles && !fileEntries.length" class="pane-state">
        <el-icon class="spin"><Loading /></el-icon><span>{{ $t('plat.common.loading') }}</span>
      </div>
      <div v-else-if="filesError" class="pane-state error">
        <el-icon><Warning /></el-icon>
        <span class="state-text">{{ $t('plat.ops.files.error') }}</span>
        <pre class="err-pre">{{ filesError }}</pre>
        <el-button size="small" @click="loadFiles()">{{ $t('plat.common.retry') }}</el-button>
      </div>
      <div v-else-if="!fileEntries.length" class="pane-state">
        <el-icon><Folder /></el-icon><span>{{ $t('plat.ops.files.empty') }}</span>
      </div>
      <div v-else-if="!filteredFiles.length" class="pane-state">
        <el-icon><Search /></el-icon><span>{{ $t('plat.ops.files.noMatch') }}</span>
      </div>
      <div v-else class="table-wrap">
        <table class="data-table file-table">
          <thead>
            <tr>
              <th>{{ $t('plat.ops.files.colName') }}</th>
              <th class="num">{{ $t('plat.ops.files.colSize') }}</th>
              <th>{{ $t('plat.ops.files.colModified') }}</th>
              <th class="actions-cell">{{ $t('plat.ops.files.colActions') }}</th>
            </tr>
          </thead>
          <tbody>
            <tr v-for="f in filteredFiles" :key="f.path" :class="{ 'is-dir-row': f.isDir }" @dblclick="onFileDblClick(f, $event)">
              <td class="file-name-cell">
                <button class="file-name-btn" :class="{ dir: f.isDir }" :title="f.path" @click="onFileClick(f)" @keydown.enter="openEntry(f)">
                  <el-icon><component :is="f.isDir ? Folder : Document" /></el-icon>
                  <span>{{ f.name }}</span>
                </button>
              </td>
              <td class="num">{{ f.isDir ? '-' : formatBytes(f.size) }}</td>
              <td class="file-time">{{ formatMtime(f.modified) }}</td>
              <td class="actions-cell file-actions">
                <el-button
                  v-if="!f.isDir"
                  size="small"
                  text
                  :loading="fileBusy === 'download:' + f.path"
                  @click="downloadEntry(f)"
                >
                  <el-icon v-if="downloadPct(f) === null"><Download /></el-icon>{{ downloadLabel(f) }}
                </el-button>
                <el-button v-if="!f.isDir" size="small" text :disabled="!!fileBusy" @click="openEditor(f)">
                  <el-icon><Edit /></el-icon>{{ $t('plat.ops.files.edit') }}
                </el-button>
                <el-button v-if="f.isDir" size="small" text :disabled="uploading" @click="pickUpload(f.path)">
                  <el-icon><Upload /></el-icon>{{ $t('plat.ops.files.upload') }}
                </el-button>
                <el-button size="small" text :disabled="!!fileBusy" @click="renameEntry(f)">
                  <el-icon><EditPen /></el-icon>{{ $t('plat.ops.files.rename') }}
                </el-button>
                <el-button
                  size="small"
                  text
                  type="danger"
                  :disabled="!!fileBusy && fileBusy !== 'delete:' + f.path"
                  :loading="fileBusy === 'delete:' + f.path"
                  @click="deleteEntry(f)"
                >
                  <el-icon><Delete /></el-icon>{{ $t('plat.ops.files.delete') }}
                </el-button>
              </td>
            </tr>
          </tbody>
        </table>
      </div>
    </div>

    <!-- 终端：XShell 风格真 PTY + xterm.js；ls 按窗口宽度多列、真实 PS1、流式输出、
         Ctrl+C / 方向键历史 / Tab 补全全部由远端 shell 原生处理 -->
    <div v-else-if="tab === 'terminal'" class="pane terminal-pane">
      <div
        ref="xtermEl"
        class="xterm-host"
        :class="{ 'with-scrollbar': opsTerminalPrefs.showScrollbar }"
        :style="{ background: termThemeBg }"
        @click="focusTerm"
        @copy.capture="onTermCopy"
        @paste.capture="onTermPasteCapture"
        @contextmenu="onTermContextMenu"
      ></div>
    </div>

    <!-- AI 运行记录：每个对话一条记录，可展开详情、删除单条或清空 -->
    <div v-else class="pane runs-pane">
      <div class="pane-toolbar runs-toolbar">
        <div class="toolbar-actions">
          <el-input v-model="runFilter" size="small" clearable :prefix-icon="Search" class="pane-filter" :placeholder="$t('plat.ops.runs.filterPlaceholder')" />
          <el-button size="small" :loading="loadingRuns" @click="loadRuns">
            <el-icon><Refresh /></el-icon>{{ $t('plat.ops.refresh') }}
          </el-button>
          <el-button size="small" type="danger" plain :loading="clearingRuns" :disabled="!runs.length" @click="clearAllRuns">
            <el-icon><Delete /></el-icon>{{ $t('plat.ops.runs.clear') }}
          </el-button>
        </div>
      </div>
      <div v-if="loadingRuns && !runs.length" class="pane-state">
        <el-icon class="spin"><Loading /></el-icon><span>{{ $t('plat.common.loading') }}</span>
      </div>
      <div v-else-if="!runs.length" class="pane-state">
        <AiMark class="runs-empty-ic" /><span>{{ $t('plat.ops.runs.empty') }}</span>
      </div>
      <div v-else-if="!filteredRuns.length" class="pane-state">
        <el-icon><Search /></el-icon><span>{{ $t('plat.ops.runs.noMatch') }}</span>
      </div>
      <div v-for="run in filteredRuns" :key="run.id" class="run-card" :class="{ open: isRunOpen(run.id) }">
        <div
          class="run-head"
          role="button"
          tabindex="0"
          :title="isRunOpen(run.id) ? $t('plat.ops.runs.collapseDetail') : $t('plat.ops.runs.expandDetail')"
          @click="toggleRun(run.id)"
          @keydown.enter.prevent="toggleRun(run.id)"
        >
          <span class="run-kind" :class="run.kind === 'ask' ? 'kind-ask' : 'kind-act'">{{ run.kind === 'ask' ? $t('plat.ai.modeAsk') : $t('plat.ai.modeAct') }}</span>
          <span class="run-goal" :title="run.goal">{{ run.goal }}</span>
          <span v-if="runPendingCount(run)" class="pending-badge">{{ $t('plat.ops.runs.pending', { n: runPendingCount(run) }) }}</span>
          <span v-else class="status-badge" :class="'st-' + run.status">{{ $t('plat.status.' + run.status) }}</span>
          <span class="run-time">{{ formatTime(run.createdAt) }}</span>
          <button
            type="button"
            class="run-del"
            :title="$t('plat.ops.runs.delete')"
            :disabled="deletingRun === run.id"
            @click.stop="removeRun(run)"
          >
            <el-icon :class="{ spin: deletingRun === run.id }"><Delete /></el-icon>
          </button>
          <el-icon class="run-caret"><ArrowDown /></el-icon>
        </div>
        <div v-if="isRunOpen(run.id)" class="run-body">
          <div v-if="run.summary" class="run-summary">{{ run.summary }}</div>
          <div v-if="run.analysis" class="run-sec">
            <div class="run-sec-title">{{ $t('plat.ai.analysis') }}</div>
            <div class="run-analysis">{{ run.analysis }}</div>
          </div>
          <template v-if="run.kind === 'ask'">
            <div class="run-sec">
              <div class="run-sec-title">{{ $t('plat.ai.answer') }}</div>
              <div class="run-answer md-body" v-html="runMd(run.answer)"></div>
            </div>
            <div v-if="run.probes && run.probes.length" class="run-sec">
              <div class="run-sec-title">{{ $t('plat.ops.runs.probes') }} ({{ run.probes.length }})</div>
              <div v-for="(p, i) in run.probes" :key="i" class="run-probe">
                <code class="run-probe-cmd">{{ p.command }}</code>
                <pre v-if="p.stdout" class="step-out">{{ p.stdout }}</pre>
              </div>
            </div>
          </template>
          <template v-else>
            <div v-for="step in visibleSteps(run)" :key="step.id" class="step-row">
              <div class="step-row-head">
                <span class="step-seq">{{ step.seq }}</span>
                <span class="step-title">{{ step.title }}</span>
                <span class="risk-badge" :class="'rk-' + step.risk">{{ $t('plat.risk.' + step.risk) }}</span>
                <span class="step-status" :class="'st-' + step.status">{{ $t('plat.step.' + step.status) }}</span>
              </div>
              <pre class="step-cmd">{{ step.command }}</pre>
              <div v-if="step.explain" class="step-explain">{{ step.explain }}</div>
              <div v-if="step.verifyCommand" class="step-verify">
                <span>{{ $t('plat.ai.verify') }}</span>
                <code>{{ step.verifyCommand }}</code>
              </div>
              <pre v-if="step.stdout" class="step-out">{{ step.stdout }}</pre>
              <div v-if="step.error" class="step-error">{{ step.error }}</div>
            </div>
          </template>
          <AiUsageNote v-if="run.usage" :usage="run.usage" align="left" />
        </div>
      </div>
    </div>

    <el-dialog
      v-model="editorOpen"
      :title="$t('plat.ops.files.editorTitle')"
      width="min(860px, 92vw)"
      append-to-body
      destroy-on-close
      class="ops-file-dialog"
    >
      <div class="editor-meta">
        <span class="mono">{{ editorPath }}</span>
        <span>{{ formatBytes(editorSize) }}</span>
      </div>
      <el-input
        v-model="editorContent"
        type="textarea"
        :rows="20"
        resize="vertical"
        class="file-editor"
      />
      <template #footer>
        <el-button @click="editorOpen = false">{{ $t('plat.common.close') }}</el-button>
        <el-button type="primary" :loading="savingFile" @click="saveEditor">
          {{ savingFile ? $t('plat.ops.files.saving') : $t('plat.ops.files.save') }}
        </el-button>
      </template>
    </el-dialog>
  </section>
</template>

<script setup>
import { computed, h, nextTick, onBeforeUnmount, onMounted, reactive, ref, watch } from 'vue'
import { Terminal } from '@xterm/xterm'
import { FitAddon } from '@xterm/addon-fit'
import '@xterm/xterm/css/xterm.css'
import { ElIcon, ElMessage, ElMessageBox, ElTooltip } from 'element-plus'
import {
  Monitor, Connection, Cpu, SetUp, Tickets, Edit, Delete, Loading, Warning, WarningFilled, Refresh,
  Document, Folder, FolderAdd, Upload, Download, Close,
  ArrowUp, ArrowDown, EditPen, Search, VideoPlay, CopyDocument, DataLine, FolderOpened, Grid,
  CircleCheckFilled, QuestionFilled
} from '@element-plus/icons-vue'
import AiMark from '../../common/AiMark.vue'
import OpsMetricsPane from './OpsMetricsPane.vue'
import WebRdpStage from './WebRdpStage.vue'
import AiUsageNote from '../../common/AiUsageNote.vue'
import { renderMarkdown } from '../../utils/markdown'
import { t } from '../../utils/i18n'
import { opsTerminalPrefs, opsTerminalTheme, opsTerminalFontStack } from '../../utils/opsTerminal'
import { isRdpHost } from '../../utils/opsToolbar'
import { RDP_EXPERIENCES, defaultRdpOptions } from '../../utils/rdpOptions'
import { errMsg } from '../../utils/errMsg'
import {
  getOpsOverview, getOpsTrend, listOpsRuns, deleteOpsRun, clearOpsRuns, execOpsHost, completeOpsHost,
  testOpsHost, startOpsRdp, cleanupOpsRdp, saveOpsRdpOptions, checkOpsRdpCredssp,
  listOpsProcesses, killOpsProcess, listOpsServices, opsServiceAction,
  listOpsPorts, getOpsLogs, listOpsFiles, readOpsFile, writeOpsFile, uploadOpsFile,
  downloadOpsFile, makeOpsDir, renameOpsFile, deleteOpsFile
} from '../../api/ops'

const props = defineProps({
  host: { type: Object, required: true }
})
// 终端连接状态上报给宿主 tab 栏：已连接=绿点，未连接=灰点；
// term-command / term-input 供底部工具栏记录历史与实现「同步输入」
const emit = defineEmits(['term-status', 'term-command', 'term-input', 'host-updated'])

/** 设置项旁的小问号：悬停显示说明，避免在面板里平铺大段小字；
 *  「?」在整行 <label> 里，点击时阻止默认行为以免误触开关 */
const stopHintClick = (e) => { e.preventDefault(); e.stopPropagation() }
const QHint = (props) => h(ElTooltip, { content: props.text, placement: 'top', showAfter: 120 },
  () => h(ElIcon, { class: 'rdp-q-ic', onClick: stopHintClick }, () => h(QuestionFilled)))
QHint.props = ['text']

// ---------- Windows RDP 桌面会话（凭据托管 + SSH 代理 + mstsc 预设）
const isRdp = computed(() => isRdpHost(props.host))
const rdpState = ref('idle') // idle | connected | error
const rdpConnecting = ref(false)
const rdpProbing = ref(false)
const rdpCleaning = ref(false)
const rdpSaving = ref(false)
const rdpSettingsOpen = ref(true)
const rdpMessage = ref('')
const rdpError = ref(false)
const rdpProbeOk = ref(null) // null=未检测 true=可达 false=不可达
const rdpProbeText = ref('')
const rdpProbeAt = ref(0)
const rdpLastAt = ref(0)
const rdpOpts = reactive(defaultRdpOptions())
const rdpExperienceList = RDP_EXPERIENCES
// 连接方式：mstsc（系统客户端）/ web（应用内 IronRDP），按主机记住选择
const rdpMode = ref('mstsc')
const webRdpOpen = ref(false)
const rdpCredsspWarning = ref('')
let credsspTimer = null
// CredSSP 诊断弹窗状态（点击「连接」时展示，不在面板上常驻红条）
const CREDSSP_FIX_CMD = 'reg add "HKLM\\Software\\Microsoft\\Windows\\CurrentVersion\\Policies\\System\\CredSSP\\Parameters" /v AllowEncryptionOracle /t REG_DWORD /d 2 /f'
// 模板里展示用的别名（复制按钮与命令框共用同一条命令，避免两处文案漂移）
const credsspFixCmd = CREDSSP_FIX_CMD
const credsspDialogOpen = ref(false)
const credsspDialogText = ref('')
const credsspContinue = ref(null)
// 后端结构化的诊断字段（策略值 / 最近拦截时间）：拿得到就用卡片排版，拿不到退回原文
const credsspStructured = ref(false)
const credsspPolicy = ref(null)
const credsspEventAt = ref('')
const credsspTarget = computed(() => {
  const h = props.host || {}
  const name = String(h.host || '').trim()
  if (!name) return '—'
  return `${name}:${Number(h.port) || 3389}`
})
const credsspEventText = computed(() => {
  const raw = credsspEventAt.value
  if (!raw) return '—'
  const d = new Date(raw)
  if (Number.isNaN(d.getTime())) return raw
  const p = (n) => String(n).padStart(2, '0')
  return `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())} ${p(d.getHours())}:${p(d.getMinutes())}:${p(d.getSeconds())}`
})
const credsspPolicyText = computed(() => {
  const v = credsspPolicy.value
  if (v === null || v === undefined) return t('plat.ops.rdp.credsspPolicyUnset')
  if (v === 0) return t('plat.ops.rdp.credsspPolicyForced')
  if (v === 1) return t('plat.ops.rdp.credsspPolicyMitigated')
  return String(v)
})
const showCredsspDialog = (message, onContinue = null, meta = null) => {
  credsspDialogText.value = String(message || '')
  credsspContinue.value = typeof onContinue === 'function' ? onContinue : null
  const m = meta && typeof meta === 'object' ? meta : null
  credsspStructured.value = !!(m && m.eventAt)
  credsspEventAt.value = m && m.eventAt ? String(m.eventAt) : ''
  credsspPolicy.value = m && m.policy !== undefined ? m.policy : null
  credsspDialogOpen.value = true
}
const onCredsspDialogClosed = () => {
  credsspContinue.value = null
}
const closeCredsspDialog = () => {
  credsspDialogOpen.value = false
  credsspContinue.value = null
}
const proceedAfterCredssp = async () => {
  const fn = credsspContinue.value
  credsspDialogOpen.value = false
  credsspContinue.value = null
  if (fn) await fn()
}
const copyCredsspFix = async () => {
  try {
    await navigator.clipboard.writeText(CREDSSP_FIX_CMD)
    ElMessage.success(t('plat.ops.rdp.credsspCopied'))
  } catch {
    ElMessage.error(CREDSSP_FIX_CMD)
  }
}

// 代理状态：不写死「直连」，未启用显示「未启用」，启用后显示「已启用 + 方式」
const RDP_PROXY_LABELS = { ssh: 'SSH', socks5: 'SOCKS5', http: 'HTTP' }
const rdpProxyType = computed(() => {
  const h = props.host || {}
  const raw = String(h.proxyType || '').trim().toLowerCase()
  if (['none', 'ssh', 'socks5', 'http'].includes(raw)) return raw
  return String(h.jumpHost || '').trim() ? 'ssh' : 'none'
})
const rdpProxyEnabled = computed(() => rdpProxyType.value !== 'none')
const rdpProxyLabel = computed(() => RDP_PROXY_LABELS[rdpProxyType.value] || '')
const rdpProxyDesc = computed(() => {
  const h = props.host || {}
  const host = String(h.jumpHost || '').trim()
  const port = Number(h.jumpPort) || (rdpProxyType.value === 'socks5' ? 1080 : rdpProxyType.value === 'http' ? 8080 : 22)
  if (!host) return ''
  const user = String(h.jumpUser || '').trim()
  return `${user ? user + '@' : ''}${host}:${port}`
})
const rdpProxyStateText = computed(() => (rdpProxyEnabled.value
  ? t('plat.ops.rdp.proxyStateOn')
  : t('plat.ops.rdp.proxyStateOff')))
const rdpModeKey = () => (props.host?.id ? `devx_rdp_mode_${props.host.id}` : '')
const loadRdpMode = () => {
  const saved = rdpModeKey() ? localStorage.getItem(rdpModeKey()) : ''
  rdpMode.value = saved === 'web' ? 'web' : 'mstsc'
}
const setRdpMode = (mode) => {
  const next = mode === 'web' ? 'web' : 'mstsc'
  if (rdpMode.value === next) return
  if (webRdpOpen.value) closeWebRdp()
  rdpMode.value = next
  if (rdpModeKey()) localStorage.setItem(rdpModeKey(), next)
}
const closeWebRdp = () => {
  webRdpOpen.value = false
  // 关闭应用内桌面后，标签页状态点回到 mstsc 的真实连接状态（没连就是灰点）
  emit('term-status', rdpState.value === 'connected' ? 'rdp' : 'idle')
}
// 应用内桌面连接状态 → 顶部主机标签页绿点（connected 亮绿，其余还原）
const onWebRdpStatus = (s) => {
  if (!webRdpOpen.value) return
  emit('term-status', s === 'connected' || rdpState.value === 'connected' ? 'rdp' : 'idle')
}
const clearCredsspCheck = () => {
  if (credsspTimer) {
    clearTimeout(credsspTimer)
    credsspTimer = null
  }
}
const scheduleCredsspCheck = (hostId, startedAt) => {
  clearCredsspCheck()
  let attempts = 0
  const run = async () => {
    attempts += 1
    if (props.host?.id !== hostId || rdpMode.value !== 'mstsc' || webRdpOpen.value) return
    try {
      const res = await checkOpsRdpCredssp(hostId)
      if (props.host?.id !== hostId) return
      if (res?.detected && res.warning) {
        const evAt = res.eventAt ? Date.parse(res.eventAt) : 0
        // 只针对本次连接之后产生的拦截事件，避免历史记录干扰
        if (!evAt || Number.isNaN(evAt) || evAt >= startedAt - 120000) {
          rdpCredsspWarning.value = res.warning
          showCredsspDialog(res.warning, null, res)
          return
        }
      }
    } catch { /* 诊断失败不打扰正常连接 */ }
    if (attempts < 5) credsspTimer = setTimeout(run, 1600)
  }
  credsspTimer = setTimeout(run, 1600)
}
// 联动：多屏只在全屏下有跨屏意义；受限管理员与远程凭据保护互斥（后者优先）
const onFullScreenChange = (val) => { if (!val) rdpOpts.multiMon = false }
const onMultiMonChange = (val) => { if (val) rdpOpts.fullScreen = true }
const onRestrictedAdminChange = (val) => { if (val) rdpOpts.remoteCredGuard = false }
const onCredGuardChange = (val) => { if (val) rdpOpts.restrictedAdmin = false }
const rdpLastKey = () => (props.host?.id ? `devx_rdp_last_${props.host.id}` : '')
const loadRdpLast = () => {
  const raw = Number(localStorage.getItem(rdpLastKey()) || 0)
  rdpLastAt.value = Number.isFinite(raw) ? raw : 0
}
const rdpTime = (ms) => {
  if (!ms) return '-'
  const d = new Date(ms)
  const p = (n) => String(n).padStart(2, '0')
  return `${p(d.getMonth() + 1)}-${p(d.getDate())} ${p(d.getHours())}:${p(d.getMinutes())}:${p(d.getSeconds())}`
}
const rdpLastText = computed(() => (rdpLastAt.value ? rdpTime(rdpLastAt.value) : t('plat.ops.rdp.never')))
const rdpStatusText = computed(() => {
  if (rdpProbing.value) return t('plat.ops.rdp.probing')
  if (rdpProbeOk.value === null) return t('plat.ops.rdp.notChecked')
  if (!rdpProbeOk.value) return t('plat.ops.rdp.probeFail') + (rdpProbeText.value ? ' · ' + rdpProbeText.value : '')
  return rdpProbeText.value + (rdpProbeAt.value ? ' · ' + t('plat.ops.rdp.probeAt', { time: rdpTime(rdpProbeAt.value) }) : '')
})
const copyRdpTarget = async () => {
  const h = props.host || {}
  const target = `${h.host}:${h.port}`
  const text = rdpProxyEnabled.value && rdpProxyDesc.value
    ? `${rdpProxyLabel.value} ${rdpProxyDesc.value} → ${target}`
    : target
  try {
    await navigator.clipboard.writeText(text)
    ElMessage.success(t('plat.ops.rdp.copied'))
  } catch {
    ElMessage.error(text)
  }
}
const syncRdpOpts = () => {
  Object.assign(rdpOpts, defaultRdpOptions(), props.host?.rdpOptions || {})
  loadRdpLast()
  loadRdpMode()
  clearCredsspCheck()
  webRdpOpen.value = false
  rdpCredsspWarning.value = ''
  credsspDialogOpen.value = false
  credsspContinue.value = null
  rdpProbeOk.value = null
  rdpProbeText.value = ''
  rdpProbeAt.value = 0
  rdpMessage.value = ''
  rdpError.value = false
  autoProbeRdp(false)
}

const startMstscSession = async (hostId) => {
  clearCredsspCheck()
  rdpConnecting.value = true
  rdpError.value = false
  rdpMessage.value = ''
  const startedAt = Date.now()
  try {
    const res = await startOpsRdp(hostId, { options: { ...rdpOpts } })
    rdpState.value = 'connected'
    rdpMessage.value = res?.message || t('plat.ops.rdp.started')
    const at = Date.now()
    rdpLastAt.value = at
    if (rdpLastKey()) localStorage.setItem(rdpLastKey(), String(at))
    emit('term-status', 'rdp')
    scheduleCredsspCheck(hostId, startedAt)
  } catch (e) {
    rdpState.value = 'error'
    rdpError.value = true
    rdpMessage.value = errMsg(e)
  } finally {
    rdpConnecting.value = false
  }
}

const connectRdp = async () => {
  if (rdpConnecting.value || !props.host?.id) return
  if (rdpMode.value === 'web') {
    rdpError.value = false
    rdpMessage.value = ''
    rdpSettingsOpen.value = false
    webRdpOpen.value = true
    return
  }
  const hostId = props.host.id
  // 点击连接时先查本机最近是否被 CredSSP 拦截过：命中就弹窗说明原因与处理办法
  let warning = ''
  let credsspMeta = null
  rdpConnecting.value = true
  try {
    const res = await checkOpsRdpCredssp(hostId)
    if (props.host?.id !== hostId) return
    if (res?.detected && res.warning) {
      warning = res.warning
      credsspMeta = res
      rdpCredsspWarning.value = warning
    } else {
      rdpCredsspWarning.value = ''
    }
  } catch { /* 诊断失败不阻挡正常连接 */ } finally {
    rdpConnecting.value = false
  }
  if (props.host?.id !== hostId) return
  if (warning) {
    showCredsspDialog(warning, () => startMstscSession(hostId), credsspMeta)
    return
  }
  await startMstscSession(hostId)
}

/** 进入面板时静默探测一次；重新检测的结果只更新面板里的状态行，不再弹提示条 */
const autoProbeRdp = async (verbose = false) => {
  if (rdpProbing.value || !props.host?.id) return
  rdpProbing.value = true
  if (verbose) { rdpError.value = false; rdpMessage.value = '' }
  try {
    const res = await testOpsHost(props.host.id)
    const msg = res?.message || ''
    rdpProbeOk.value = !!res?.ok
    rdpProbeText.value = msg
    rdpProbeAt.value = Date.now()
    if (res?.warning) {
      rdpCredsspWarning.value = res.warning
    } else {
      rdpCredsspWarning.value = ''
    }
  } catch (e) {
    const msg = errMsg(e)
    rdpProbeOk.value = false
    rdpProbeText.value = msg
    rdpProbeAt.value = Date.now()
    rdpCredsspWarning.value = ''
  } finally {
    rdpProbing.value = false
  }
}
const probeRdp = () => autoProbeRdp(true)

const cleanupRdp = async () => {
  if (rdpCleaning.value || !props.host?.id) return
  rdpCleaning.value = true
  try {
    const res = await cleanupOpsRdp(props.host.id)
    rdpState.value = 'idle'
    rdpMessage.value = res?.message || ''
    rdpError.value = false
    emit('term-status', 'idle')
  } catch (e) {
    rdpError.value = true
    rdpMessage.value = errMsg(e)
  } finally {
    rdpCleaning.value = false
  }
}

const saveRdpOptions = async () => {
  if (rdpSaving.value || !props.host?.id) return
  rdpSaving.value = true
  try {
    const saved = await saveOpsRdpOptions(props.host.id, { ...rdpOpts })
    emit('host-updated', saved)
    ElMessage.success(t('plat.host.saved'))
  } catch (e) {
    ElMessage.error(errMsg(e))
  } finally {
    rdpSaving.value = false
  }
}

const metricTabs = ['cpu', 'memory', 'network', 'disk', 'gpu']
const tabs = [
  { id: 'terminal', label: 'plat.ops.tab.terminal', icon: Document },
  { id: 'files', label: 'plat.ops.tab.files', icon: Folder },
  { id: 'overview', label: 'plat.ops.tab.overview', icon: Monitor },
  { id: 'cpu', label: 'plat.ops.metrics.cpu.title', icon: Cpu },
  { id: 'memory', label: 'plat.ops.metrics.memory.title', icon: Monitor },
  { id: 'network', label: 'plat.ops.metrics.network.title', icon: DataLine },
  { id: 'disk', label: 'plat.ops.metrics.disk.title', icon: FolderOpened },
  { id: 'gpu', label: 'plat.ops.metrics.gpu.title', icon: Grid },
  { id: 'processes', label: 'plat.ops.tab.processes', icon: Cpu },
  { id: 'services', label: 'plat.ops.tab.services', icon: SetUp },
  { id: 'ports', label: 'plat.ops.tab.ports', icon: Connection },
  { id: 'logs', label: 'plat.ops.tab.logs', icon: Tickets },
  { id: 'runs', label: 'plat.ops.tab.runs', icon: null }
]
const svcActions = ['start', 'stop', 'restart', 'enable', 'disable']
// 打开主机默认进终端（XShell 风格）；概览等页签仍可随时切换
const tab = ref('terminal')

// ---------- 概览
const overview = ref(null)
const loadingOverview = ref(false)
const overviewFetching = ref(false)
const overviewError = ref('')
const liveTab = ref('')
const liveOverview = computed(() => liveTab.value === 'overview')
const LIVE_TABS = ['overview', 'processes', 'services', 'ports', 'logs', 'files']
const isLive = (id) => liveTab.value === id
const rootEl = ref(null)
let liveTimer = null
const LIVE_INTERVAL = 2000
// 保留 2 位小数：实时刷新时能看到百分比的细微变化（不再四舍五入成整数）
const pct2 = (v) => Math.round(v * 100) / 100
const memPercent = computed(() => {
  const o = overview.value
  if (!o?.memTotal) return 0
  return Math.min(100, pct2((o.memUsed / o.memTotal) * 100))
})
const swapPercent = computed(() => {
  const o = overview.value
  if (!o?.swapTotal) return 0
  return Math.min(100, pct2((o.swapUsed / o.swapTotal) * 100))
})
const diskPercent = computed(() => {
  const o = overview.value
  // 与「磁盘」详细监控同用 df 的使用率（diskUsed/diskTotal 会受 5% 保留块影响而偏低）
  if (o?.diskUsePct) return Math.min(100, pctNum(o.diskUsePct))
  if (!o?.diskTotal) return 0
  return Math.min(100, pct2((o.diskUsed / o.diskTotal) * 100))
})
const cpuPercent = computed(() => {
  const o = overview.value
  if (o?.cpuPercent === null || o?.cpuPercent === undefined) return null
  return Math.max(0, Math.min(100, pct2(Number(o.cpuPercent) || 0)))
})
const loadParts = computed(() =>
  String(overview.value?.load || '').trim().split(/\s+/).filter(Boolean).slice(0, 3)
)
const loadLabels = computed(() => [t('plat.ops.load1m'), t('plat.ops.load5m'), t('plat.ops.load15m')])

// ---------- 概览趋势（CPU / 内存）
const trendPoints = ref([])
const TREND_INTERVAL = 4000
const TREND_MAX = 60
let trendTimer = null
let trendFetching = false
const pushTrendPoint = (pt) => {
  if (!pt) return
  const cpu = Math.round(Number(pt.cpu))
  const mem = Math.round(Number(pt.mem))
  if (!Number.isFinite(cpu) || !Number.isFinite(mem)) return
  const list = trendPoints.value.slice()
  list.push({
    cpu: Math.max(0, Math.min(100, cpu)),
    mem: Math.max(0, Math.min(100, mem)),
    at: Date.now()
  })
  if (list.length > TREND_MAX) list.splice(0, list.length - TREND_MAX)
  trendPoints.value = list
}
const loadTrend = async () => {
  if (!props.host?.id || trendFetching) return
  trendFetching = true
  try {
    const res = await getOpsTrend(props.host.id)
    pushTrendPoint({ cpu: res?.cpuPercent, mem: res?.memPercent })
  } catch {
    // 单次采样失败忽略，下一轮继续
  } finally {
    trendFetching = false
  }
}
const stopTrendSampling = () => {
  if (trendTimer) {
    clearInterval(trendTimer)
    trendTimer = null
  }
}
const startTrendSampling = () => {
  if (trendTimer || isRdp.value) return
  loadTrend()
  trendTimer = setInterval(() => {
    if (tab.value === 'overview' && props.host?.id) loadTrend()
  }, TREND_INTERVAL)
}
const formatClock = (ms) => {
  const d = new Date(ms)
  const p = (x) => String(x).padStart(2, '0')
  return `${p(d.getHours())}:${p(d.getMinutes())}:${p(d.getSeconds())}`
}
const trendPctText = (key) => {
  const pts = trendPoints.value
  if (!pts.length) return '--'
  return `${pts[pts.length - 1][key]}%`
}
const trendSummary = (key) => {
  const pts = trendPoints.value
  if (!pts.length) return t('plat.ops.trend.waiting')
  let sum = 0
  let max = 0
  for (const p of pts) {
    sum += p[key]
    if (p[key] > max) max = p[key]
  }
  return t('plat.ops.trend.summary', { avg: Math.round(sum / pts.length), max })
}
const trendTip = (pt, key) => {
  const label = key === 'cpu' ? 'CPU' : t('plat.ops.memory')
  return `${formatClock(pt.at)} · ${label} ${pt[key]}%`
}
const trendY = (v) => 96 - (Math.max(0, Math.min(100, Number(v) || 0)) * 0.92)
const trendLinePoints = (key) => {
  const pts = trendPoints.value
  if (!pts.length) return ''
  if (pts.length === 1) {
    const y = trendY(pts[0][key]).toFixed(2)
    return `0,${y} 100,${y}`
  }
  return pts
    .map((p, i) => `${((i / (pts.length - 1)) * 100).toFixed(2)},${trendY(p[key]).toFixed(2)}`)
    .join(' ')
}
const trendAreaPoints = (key) => {
  const line = trendLinePoints(key)
  return line ? `0,100 ${line} 100,100` : ''
}

const formatBytes = (n) => {
  const v = Number(n) || 0
  if (v <= 0) return '0 B'
  const units = ['B', 'KB', 'MB', 'GB', 'TB']
  let i = 0
  let x = v
  while (x >= 1024 && i < units.length - 1) { x /= 1024; i++ }
  return `${x >= 100 ? x.toFixed(0) : x.toFixed(1)} ${units[i]}`
}
const formatKb = (kb) => formatBytes((Number(kb) || 0) * 1024)
const pctNum = (s) => Math.max(0, Math.min(100, parseFloat(String(s || '').replace('%', '')) || 0))

const formatTime = (s) => {
  if (!s) return '-'
  return String(s).replace('T', ' ').slice(0, 19)
}

const loadOverview = async (silent = false) => {
  const hostId = props.host?.id
  if (!hostId || overviewFetching.value || isRdp.value) return
  overviewFetching.value = true
  if (!silent) {
    loadingOverview.value = true
    overviewError.value = ''
  }
  try {
    const res = await getOpsOverview(hostId)
    if (props.host?.id !== hostId) return
    overview.value = res
    hostReachable.value = true
    if (silent) overviewError.value = ''
  } catch (e) {
    if (props.host?.id !== hostId) return
    hostReachable.value = false
    if (!silent || !overview.value) {
      overview.value = null
      overviewError.value = errMsg(e)
    }
  } finally {
    overviewFetching.value = false
    loadingOverview.value = false
  }
}

const liveLoaders = {
  overview: () => loadOverview(true),
  processes: () => loadProcesses(true),
  services: () => loadServices(true),
  ports: () => loadPorts(true),
  logs: () => loadLogs(true),
  files: () => loadFiles(filesPath.value, true)
}
let liveFetching = false
const livePaused = () => {
  const id = liveTab.value
  if (id === 'processes' && procBusy.value) return true
  if (id === 'services' && svcBusy.value) return true
  if (id === 'files' && (fileBusy.value || uploading.value || savingFile.value || editorOpen.value)) return true
  return false
}
const liveTabLoading = (id) => {
  if (id === 'overview') return loadingOverview.value || overviewFetching.value
  if (id === 'processes') return loadingProcesses.value
  if (id === 'services') return loadingServices.value
  if (id === 'ports') return loadingPorts.value
  if (id === 'logs') return loadingLogs.value
  if (id === 'files') return loadingFiles.value
  return true
}
const runLiveLoad = async (id) => {
  if (liveFetching || !props.host?.id) return
  if (id !== liveTab.value || tab.value !== id) return
  if (liveTabLoading(id) || livePaused()) return
  if (document.visibilityState === 'hidden') return
  if (!rootEl.value || !rootEl.value.getClientRects().length) return
  const loader = liveLoaders[id]
  if (!loader) return
  liveFetching = true
  try {
    await loader()
  } finally {
    liveFetching = false
  }
}

const stopLiveRefresh = () => {
  if (liveTimer) {
    clearInterval(liveTimer)
    liveTimer = null
  }
}

const startLiveRefresh = () => {
  stopLiveRefresh()
  const id = liveTab.value
  if (!id || tab.value !== id) return
  liveTimer = setInterval(() => { runLiveLoad(id) }, LIVE_INTERVAL)
}

const toggleLiveRefresh = (id) => {
  if (!LIVE_TABS.includes(id)) return
  if (liveTab.value === id) {
    liveTab.value = ''
    stopLiveRefresh()
    return
  }
  stopLiveRefresh()
  liveTab.value = id
  runLiveLoad(id)
  startLiveRefresh()
}

const toggleLiveOverview = () => toggleLiveRefresh('overview')

// ---------- 进程
const procSort = ref('cpu')
const processes = ref([])
const loadingProcesses = ref(false)
const processesError = ref('')
const procBusy = ref(0)
const procFilter = ref('')
const filteredProcesses = computed(() => {
  const kw = procFilter.value.trim().toLowerCase()
  if (!kw) return processes.value
  return processes.value.filter((p) =>
    [p.pid, p.user, p.service, p.command].some((v) => String(v || '').toLowerCase().includes(kw))
  )
})

const loadProcesses = async (silent = false) => {
  const hostId = props.host?.id
  if (!hostId) return
  if (!silent) {
    loadingProcesses.value = true
    processesError.value = ''
  }
  try {
    const res = await listOpsProcesses(hostId, { sort: procSort.value, limit: 30 })
    if (props.host?.id !== hostId) return
    processes.value = res?.items || []
    if (silent) processesError.value = ''
  } catch (e) {
    if (props.host?.id !== hostId) return
    if (!silent) {
      processes.value = []
      processesError.value = errMsg(e)
    }
  } finally {
    if (!silent) loadingProcesses.value = false
  }
}

const killProc = async (p, signal) => {
  if (procBusy.value) return
  const force = signal === 'KILL'
  try {
    await ElMessageBox.confirm(
      t(force ? 'plat.ops.processes.forceKillConfirm' : 'plat.ops.processes.killConfirm', {
        pid: p.pid,
        command: p.command
      }),
      t('plat.ops.processes.killTitle'),
      {
        type: 'warning',
        confirmButtonText: t(force ? 'plat.ops.processes.forceKill' : 'plat.ops.processes.kill'),
        cancelButtonText: t('plat.common.cancel')
      }
    )
  } catch { return }
  procBusy.value = p.pid
  try {
    const res = await killOpsProcess(props.host.id, { pid: p.pid, signal })
    if (res?.ok) ElMessage.success(res.message || t('plat.ops.processes.killOk'))
    else ElMessage.error(res?.message || t('plat.ops.processes.error'))
    await loadProcesses()
  } catch (e) {
    ElMessage.error(errMsg(e))
    await loadProcesses()
  } finally {
    procBusy.value = 0
  }
}

// ---------- 服务
const services = ref([])
const loadingServices = ref(false)
const servicesError = ref('')
const svcBusy = ref('')
const svcFilter = ref('')
const svcState = ref('all')
const filteredServices = computed(() => {
  const kw = svcFilter.value.trim().toLowerCase()
  return services.value.filter((s) => {
    const state = String(s.active || '').toLowerCase()
    if (svcState.value !== 'all' && state !== svcState.value) return false
    if (!kw) return true
    return [s.unit, s.description, s.load, s.active, s.sub]
      .some((v) => String(v || '').toLowerCase().includes(kw))
  })
})

const svcTone = (state) => {
  const v = String(state || '').toLowerCase()
  if (v === 'active' || v === 'listen') return 'ok'
  if (v === 'failed') return 'bad'
  if (v === 'activating' || v === 'deactivating' || v === 'reloading') return 'warn'
  return 'dim'
}

const loadServices = async (silent = false) => {
  const hostId = props.host?.id
  if (!hostId) return
  if (!silent) {
    loadingServices.value = true
    servicesError.value = ''
  }
  try {
    const res = await listOpsServices(hostId)
    if (props.host?.id !== hostId) return
    services.value = res?.items || []
    if (silent) servicesError.value = ''
  } catch (e) {
    if (props.host?.id !== hostId) return
    if (!silent) {
      services.value = []
      servicesError.value = errMsg(e)
    }
  } finally {
    if (!silent) loadingServices.value = false
  }
}

const actService = async (srv, action) => {
  if (svcBusy.value) return
  const label = t('plat.ops.services.' + action)
  try {
    await ElMessageBox.confirm(
      t('plat.ops.services.confirm', { unit: srv.unit, action: label }),
      t('plat.ops.services.confirmTitle'),
      {
        type: ['stop', 'restart', 'disable'].includes(action) ? 'warning' : 'info',
        confirmButtonText: label,
        cancelButtonText: t('plat.common.cancel')
      }
    )
  } catch { return }
  svcBusy.value = `${srv.unit}:${action}`
  try {
    const res = await opsServiceAction(props.host.id, { unit: srv.unit, action })
    if (res?.ok) ElMessage.success(res.message || t('plat.ops.services.done'))
    else ElMessage.error(res?.message || t('plat.ops.services.error'))
    await loadServices()
  } catch (e) {
    ElMessage.error(errMsg(e))
    await loadServices()
  } finally {
    svcBusy.value = ''
  }
}

// ---------- 端口
const ports = ref([])
const portsRaw = ref('')
const loadingPorts = ref(false)
const portsError = ref('')
const portFilter = ref('')
const portProto = ref('all')
const filteredPorts = computed(() => {
  const kw = portFilter.value.trim().toLowerCase()
  return ports.value.filter((p) => {
    if (portProto.value !== 'all' && String(p.proto || '').toLowerCase() !== portProto.value) return false
    if (!kw) return true
    return [p.proto, p.state, p.local, p.peer, p.process]
      .some((v) => String(v || '').toLowerCase().includes(kw))
  })
})

const loadPorts = async (silent = false) => {
  const hostId = props.host?.id
  if (!hostId) return
  if (!silent) {
    loadingPorts.value = true
    portsError.value = ''
  }
  try {
    const res = await listOpsPorts(hostId)
    if (props.host?.id !== hostId) return
    ports.value = res?.ports || []
    portsRaw.value = res?.raw || ''
    if (silent) portsError.value = ''
  } catch (e) {
    if (props.host?.id !== hostId) return
    if (!silent) {
      ports.value = []
      portsRaw.value = ''
      portsError.value = errMsg(e)
    }
  } finally {
    if (!silent) loadingPorts.value = false
  }
}

// ---------- 日志
const logLines = ref(200)
const logLineOptions = [50, 100, 200, 500, 1000]
const logText = ref('')
const loadingLogs = ref(false)
const logsError = ref('')
const logFilter = ref('')
const filteredLogText = computed(() => {
  const text = logText.value || ''
  if (!text) return ''
  const kw = logFilter.value.trim().toLowerCase()
  if (!kw) return text
  return text.split('\n').filter((line) => line.toLowerCase().includes(kw)).join('\n')
})

const copyText = async (text) => {
  const value = String(text || '')
  if (!value) return
  try {
    if (navigator.clipboard?.writeText) {
      await navigator.clipboard.writeText(value)
    } else {
      const ta = document.createElement('textarea')
      ta.value = value
      ta.style.position = 'fixed'
      ta.style.opacity = '0'
      document.body.appendChild(ta)
      ta.select()
      document.execCommand('copy')
      ta.remove()
    }
    ElMessage.success(t('plat.ops.copyOk'))
  } catch {
    ElMessage.error(t('plat.ops.copyFail'))
  }
}

const copyLogs = () => copyText(filteredLogText.value)

const loadLogs = async (silent = false) => {
  const hostId = props.host?.id
  if (!hostId) return
  if (!silent) {
    loadingLogs.value = true
    logsError.value = ''
  }
  try {
    const res = await getOpsLogs(hostId, { lines: logLines.value })
    if (props.host?.id !== hostId) return
    logText.value = res?.text || ''
    if (silent) logsError.value = ''
  } catch (e) {
    if (props.host?.id !== hostId) return
    if (!silent) {
      logText.value = ''
      logsError.value = errMsg(e)
    }
  } finally {
    if (!silent) loadingLogs.value = false
  }
}

// ---------- 文件
const filesPath = ref('')
const filesParent = ref('')
const fileEntries = ref([])
const fileFilter = ref('')
const filteredFiles = computed(() => {
  const kw = fileFilter.value.trim().toLowerCase()
  if (!kw) return fileEntries.value
  return fileEntries.value.filter((f) => String(f.name || '').toLowerCase().includes(kw))
})
const loadingFiles = ref(false)
const filesError = ref('')
const filePathInput = ref('')
const fileBusy = ref('')
const uploading = ref(false)
const fileInputEl = ref(null)
const editorOpen = ref(false)
const editorPath = ref('')
const editorContent = ref('')
const editorSize = ref(0)
const savingFile = ref(false)
const FILE_TRANSFER_LIMIT = 64 * 1024 * 1024
const uploadTargetDir = ref('')
const transfers = ref([])
let transferSeq = 0
const transferTimers = new Map()

const addTransfer = ({ kind, name, path }) => {
  const item = { id: ++transferSeq, kind, name, path, percent: 0, status: 'active', error: '' }
  transfers.value.push(item)
  return item
}
const updateTransfer = (id, patch) => {
  const item = transfers.value.find((t) => t.id === id)
  if (item) Object.assign(item, patch)
}
const setTransferPercent = (id, pct) => {
  const item = transfers.value.find((t) => t.id === id)
  if (!item || item.status !== 'active') return
  const next = Math.min(100, Math.max(0, Number(pct) || 0))
  if (next > item.percent) item.percent = next
}
const clearTransferTimer = (id) => {
  const tm = transferTimers.get(id)
  if (tm) {
    clearTimeout(tm)
    transferTimers.delete(id)
  }
}
const dismissTransfer = (id) => {
  clearTransferTimer(id)
  const i = transfers.value.findIndex((t) => t.id === id)
  if (i !== -1) transfers.value.splice(i, 1)
}
const scheduleTransferDismiss = (id, delay = 2400) => {
  clearTransferTimer(id)
  transferTimers.set(id, setTimeout(() => {
    transferTimers.delete(id)
    dismissTransfer(id)
  }, delay))
}
const clearTransfers = () => {
  for (const tm of transferTimers.values()) clearTimeout(tm)
  transferTimers.clear()
  transfers.value = []
}
const transferStateText = (tr) => {
  if (tr.status === 'done') return t('plat.ops.files.transferDone')
  if (tr.status === 'error') return tr.error || t('plat.ops.files.transferFailed')
  return tr.kind === 'upload' ? t('plat.ops.files.uploading') : t('plat.ops.files.downloading')
}
const activeUploadPct = computed(() => {
  const tr = [...transfers.value].reverse().find((x) => x.kind === 'upload' && x.status === 'active')
  return tr ? tr.percent : 0
})
const uploadButtonLabel = computed(() => {
  if (!uploading.value) return t('plat.ops.files.upload')
  return activeUploadPct.value > 0
    ? `${t('plat.ops.files.uploading')} ${activeUploadPct.value}%`
    : t('plat.ops.files.uploading')
})
const downloadPct = (f) => {
  const tr = transfers.value.find((x) => x.kind === 'download' && x.path === f.path && x.status === 'active')
  return tr ? tr.percent : null
}
const downloadLabel = (f) => {
  const pct = downloadPct(f)
  return pct === null ? t('plat.ops.files.download') : `${t('plat.ops.files.downloading')} ${pct}%`
}

const formatMtime = (sec) => {
  const n = Number(sec) || 0
  if (!n) return '-'
  const d = new Date(n * 1000)
  const p = (x) => String(x).padStart(2, '0')
  return `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())} ${p(d.getHours())}:${p(d.getMinutes())}`
}

const joinRemotePath = (dir, name) => {
  const base = String(dir || '').replace(/\/+$/, '')
  if (!base) return name
  if (base === '/') return '/' + name
  return `${base}/${name}`
}

let filesReqSeq = 0
const loadFiles = async (path, silent = false) => {
  const hostId = props.host?.id
  if (!hostId) return
  const target = path === undefined ? filesPath.value : path
  const seq = ++filesReqSeq
  if (!silent) {
    loadingFiles.value = true
    filesError.value = ''
  }
  try {
    const res = await listOpsFiles(hostId, target || '')
    if (props.host?.id !== hostId || seq !== filesReqSeq) return
    filesPath.value = res?.path || ''
    filesParent.value = res?.parent || ''
    if (!silent) filePathInput.value = filesPath.value
    fileEntries.value = res?.entries || []
    if (silent) filesError.value = ''
  } catch (e) {
    if (props.host?.id !== hostId || seq !== filesReqSeq) return
    if (!silent) {
      filesError.value = errMsg(e)
      fileEntries.value = []
    }
  } finally {
    if (!silent) loadingFiles.value = false
  }
}

const goPath = () => {
  loadFiles(filePathInput.value.trim())
}

const goParent = () => {
  if (filesParent.value) loadFiles(filesParent.value)
}

const openEntry = (f) => {
  if (f?.isDir) loadFiles(f.path)
  else if (f) openEditor(f)
}
// 文件单击打开编辑；文件夹需双击（或键盘回车）进入
const onFileClick = (f) => {
  if (f && !f.isDir) openEditor(f)
}
const onFileDblClick = (f, e) => {
  if (!f?.isDir) return
  if (e?.target?.closest?.('.actions-cell')) return
  loadFiles(f.path)
}

const startMkdir = async () => {
  if (fileBusy.value) return
  try {
    const { value } = await ElMessageBox.prompt(
      t('plat.ops.files.newFolderPlaceholder'),
      t('plat.ops.files.newFolderTitle'),
      {
        confirmButtonText: t('plat.common.save'),
        cancelButtonText: t('plat.common.cancel'),
        inputValidator: (v) => {
          const text = String(v || '').trim()
          if (!text) return t('plat.ops.files.nameRequired')
          if (text.includes('/') || text.includes('\\')) return t('plat.ops.files.nameInvalid')
          return true
        }
      }
    )
    const name = String(value || '').trim()
    if (!name) return
    const dest = joinRemotePath(filesPath.value, name)
    fileBusy.value = 'mkdir:' + dest
    await makeOpsDir(props.host.id, dest)
    ElMessage.success(t('plat.ops.files.mkdirOk'))
    await loadFiles()
  } catch (e) {
    if (e === 'cancel' || e === 'close') return
    if (e?.message) ElMessage.error(errMsg(e))
  } finally {
    fileBusy.value = ''
  }
}

const pickUpload = (dir) => {
  if (uploading.value) return
  const el = fileInputEl.value
  if (!el) return
  uploadTargetDir.value = dir === undefined ? filesPath.value : dir
  el.value = ''
  el.click()
}

const onFilePicked = async (e) => {
  const input = e.target
  const files = Array.from(input.files || [])
  const dir = uploadTargetDir.value
  input.value = ''
  const hostId = props.host?.id
  if (!files.length || !hostId) {
    uploadTargetDir.value = ''
    return
  }
  uploading.value = true
  try {
    for (const file of files) {
      if (file.size > FILE_TRANSFER_LIMIT) {
        ElMessage.error(t('plat.ops.files.tooLarge'))
        continue
      }
      const dest = joinRemotePath(dir, file.name)
      const tr = addTransfer({ kind: 'upload', name: file.name, path: dest })
      try {
        await uploadOpsFile(hostId, dest, file, {
          onProgress: (pct) => setTransferPercent(tr.id, pct)
        })
        updateTransfer(tr.id, { percent: 100, status: 'done' })
        scheduleTransferDismiss(tr.id)
        ElMessage.success(t('plat.ops.files.uploadOk', { name: file.name }))
      } catch (err) {
        const msg = errMsg(err)
        updateTransfer(tr.id, { status: 'error', error: msg })
        scheduleTransferDismiss(tr.id, 6000)
        ElMessage.error(msg)
      }
    }
    if (props.host?.id === hostId) await loadFiles()
  } finally {
    uploading.value = false
    uploadTargetDir.value = ''
  }
}

const downloadEntry = async (f) => {
  if (fileBusy.value) return
  const hostId = props.host?.id
  if (!hostId) return
  const tr = addTransfer({ kind: 'download', name: f.name, path: f.path })
  fileBusy.value = 'download:' + f.path
  try {
    const res = await downloadOpsFile(hostId, f.path, {
      totalSize: f.size,
      onProgress: (pct) => setTransferPercent(tr.id, pct)
    })
    updateTransfer(tr.id, { percent: 100, status: 'done' })
    scheduleTransferDismiss(tr.id)
    const blob = res.data instanceof Blob ? res.data : new Blob([res.data])
    const url = URL.createObjectURL(blob)
    const a = document.createElement('a')
    a.href = url
    a.download = f.name
    document.body.appendChild(a)
    a.click()
    a.remove()
    setTimeout(() => URL.revokeObjectURL(url), 1000)
  } catch (e) {
    const msg = errMsg(e)
    updateTransfer(tr.id, { status: 'error', error: msg })
    scheduleTransferDismiss(tr.id, 6000)
    ElMessage.error(msg)
  } finally {
    fileBusy.value = ''
  }
}

const openEditor = async (f) => {
  if (fileBusy.value || !props.host?.id) return
  fileBusy.value = 'open:' + f.path
  try {
    const res = await readOpsFile(props.host.id, f.path)
    editorPath.value = res?.path || f.path
    editorContent.value = res?.content || ''
    editorSize.value = Number(res?.size || 0)
    editorOpen.value = true
  } catch (e) {
    ElMessage.error(errMsg(e))
  } finally {
    fileBusy.value = ''
  }
}

const saveEditor = async () => {
  if (savingFile.value || !props.host?.id || !editorPath.value) return
  savingFile.value = true
  try {
    const res = await writeOpsFile(props.host.id, editorPath.value, editorContent.value)
    if (res?.entry?.size !== undefined) editorSize.value = Number(res.entry.size) || 0
    editorOpen.value = false
    ElMessage.success(t('plat.ops.files.saved'))
    await loadFiles()
  } catch (e) {
    ElMessage.error(errMsg(e))
  } finally {
    savingFile.value = false
  }
}

const renameEntry = async (f) => {
  if (fileBusy.value) return
  try {
    const { value } = await ElMessageBox.prompt(
      t('plat.ops.files.renamePlaceholder'),
      t('plat.ops.files.renameTitle'),
      {
        inputValue: f.name,
        confirmButtonText: t('plat.common.save'),
        cancelButtonText: t('plat.common.cancel'),
        inputValidator: (v) => {
          const text = String(v || '').trim()
          if (!text) return t('plat.ops.files.nameRequired')
          if (text.includes('/') || text.includes('\\')) return t('plat.ops.files.nameInvalid')
          return true
        }
      }
    )
    const name = String(value || '').trim()
    if (!name || name === f.name) return
    const slash = f.path.lastIndexOf('/')
    const dir = slash < 0 ? '' : (slash === 0 ? '/' : f.path.slice(0, slash))
    const dest = joinRemotePath(dir, name)
    fileBusy.value = 'rename:' + f.path
    await renameOpsFile(props.host.id, f.path, dest)
    ElMessage.success(t('plat.ops.files.renameOk'))
    await loadFiles()
  } catch (e) {
    if (e === 'cancel' || e === 'close') return
    if (e?.message) ElMessage.error(errMsg(e))
  } finally {
    fileBusy.value = ''
  }
}

const deleteEntry = async (f) => {
  if (fileBusy.value) return
  try {
    await ElMessageBox.confirm(
      t('plat.ops.files.deleteConfirm', { path: f.path }),
      t('plat.ops.files.deleteTitle'),
      {
        type: 'warning',
        confirmButtonText: t('plat.common.delete'),
        cancelButtonText: t('plat.common.cancel')
      }
    )
  } catch { return }
  fileBusy.value = 'delete:' + f.path
  try {
    await deleteOpsFile(props.host.id, f.path)
    ElMessage.success(t('plat.ops.files.deleteOk'))
    await loadFiles()
  } catch (e) {
    ElMessage.error(errMsg(e))
  } finally {
    fileBusy.value = ''
  }
}

// ---------- 终端（XShell 风格：真 PTY + xterm.js + WebSocket 原始字节双向透传）
const xtermEl = ref(null)
const termStatus = ref('closed') // connecting | open | closed
// 概览（SSH 采集）成功/失败也反映主机是否连通：连接成功后即使没开终端页签，
// 宿主页签上的状态点也应该是绿点，而不是一直灰着
const hostReachable = ref(false)
let term = null
let fitAddon = null
let ptyWs = null
let ptyResizeObserver = null
// 已同步给后端的终端尺寸；连接 URL 里已带 cols/rows，只有真正变化时才发 resize，
// 否则连接瞬间的重复 resize 会触发远端 SIGWINCH 重绘 PS1，与补回车叠加出两个提示符。
let ptyLastCols = 0
let ptyLastRows = 0
// 记录用户在终端里交互式敲下的命令（供底部工具栏「历史命令」复用）
let termLineBuf = ''

// 状态变化实时上报给宿主 tab 栏（绿点=已连接，灰点=未连接）：
// 终端连通或主机概览采集成功任一成立即视为已连接
watch([termStatus, hostReachable], ([ts, reachable]) => {
  emit('term-status', ts === 'open' || reachable ? 'open' : (ts === 'connecting' ? 'connecting' : 'closed'))
})

// 服务器设置里的终端偏好（外观/交互）在运行中修改会热更新到当前 xterm 实例
const termThemeBg = computed(() => opsTerminalTheme(opsTerminalPrefs.value.theme).background)
watch(opsTerminalPrefs, (p) => {
  if (!term) return
  term.options.cursorBlink = p.cursorBlink
  term.options.cursorStyle = p.cursorStyle
  term.options.fontFamily = opsTerminalFontStack(p.fontFamily)
  term.options.fontSize = p.fontSize
  term.options.lineHeight = p.lineHeight
  term.options.scrollback = p.scrollback
  term.options.theme = { ...opsTerminalTheme(p.theme) }
  nextTick(() => {
    fitPty()
    requestAnimationFrame(() => fitPty())
  })
})

const focusTerm = () => { if (term) term.focus() }

/** 从终端按键流里还原出交互式命令历史（回车/粘贴多行的每一行都记一条） */
const trackTermInput = (data) => {
  if (data === '\r' || data === '\n') {
    const cmd = termLineBuf.trim()
    termLineBuf = ''
    if (cmd) emit('term-command', cmd)
    return
  }
  if (data === '\x03' || data === '\x15' || data === '\x1b') { termLineBuf = ''; return }
  if (data === '\x7f' || data === '\b') { termLineBuf = termLineBuf.slice(0, -1); return }
  if (/[\x00-\x1f]/.test(data)) return
  const parts = data.split(/\r?\n/)
  termLineBuf += parts[0]
  for (let i = 1; i < parts.length; i++) {
    const cmd = termLineBuf.trim()
    termLineBuf = parts[i]
    if (cmd) emit('term-command', cmd)
  }
}

/** 直接向当前 PTY 写原始字节（供工具栏批量执行 / 同步输入广播，不经过 term.onData 避免回环） */
const sendRawInput = (data) => {
  if (isRdp.value) return false
  const ws = ptyWs
  if (!data || !ws || ws.readyState !== WebSocket.OPEN) return false
  try { ws.send(data); return true } catch { return false }
}

/** 供底部工具栏调用：确保切到终端页签并连上 PTY，然后把命令发到这台主机执行 */
const sendToTerminal = async (command) => {
  if (isRdp.value) return false
  const line = String(command || '').trim()
  if (!line || !props.host?.id) return false
  if (tab.value !== 'terminal') tab.value = 'terminal'
  await nextTick()
  if (!term || !ptyWs || ptyWs.readyState !== WebSocket.OPEN) startPty(false)
  for (let i = 0; i < 50; i++) {
    if (ptyWs && ptyWs.readyState === WebSocket.OPEN) break
    await new Promise((r) => setTimeout(r, 100))
  }
  const ok = sendRawInput(line + '\r')
  if (ok) term?.focus()
  return ok
}

const clearTerminal = () => { if (term) { term.clear(); term.focus() } }

const closePty = () => {
  termLineBuf = ''
  if (ptyResizeObserver) { ptyResizeObserver.disconnect(); ptyResizeObserver = null }
  if (ptyWs) {
    const ws = ptyWs
    ptyWs = null
    try { ws.close() } catch { /* ignore */ }
  }
  if (term) { term.dispose(); term = null; fitAddon = null }
  termStatus.value = 'closed'
}

const fitPty = () => {
  if (!fitAddon || !term || !xtermEl.value) return
  try {
    fitAddon.fit()
    if (ptyWs && ptyWs.readyState === WebSocket.OPEN) {
      const c = term.cols, r = term.rows
      if (c !== ptyLastCols || r !== ptyLastRows) {
        ptyLastCols = c
        ptyLastRows = r
        ptyWs.send(JSON.stringify({ type: 'resize', cols: c, rows: r }))
      }
    }
  } catch { /* 容器还没布局好，忽略 */ }
}

const formatCopyText = (sel) => {
  const text = String(sel || '')
  return opsTerminalPrefs.value.trimOnCopy ? text.replace(/[ \t]+$/gm, '') : text
}
// 复制拦截：开启「复制时去掉行尾空白」时覆盖 xterm 默认复制内容（capture 阶段拦下并阻止它再写一遍）
const onTermCopy = (e) => {
  if (!term || !opsTerminalPrefs.value.trimOnCopy) return
  const sel = term.getSelection()
  if (!sel) return
  const trimmed = formatCopyText(sel)
  if (trimmed === sel) return
  e.preventDefault()
  e.stopPropagation()
  try { e.clipboardData?.setData('text/plain', trimmed) } catch { /* ignore */ }
  if (!e.clipboardData && navigator.clipboard) navigator.clipboard.writeText(trimmed).catch(() => {})
}
const confirmAndPaste = async (raw) => {
  const text = String(raw || '')
  if (!text || !term) return
  if (opsTerminalPrefs.value.confirmMultiLinePaste && /[\r\n]/.test(text)) {
    const lines = text.split(/\r?\n/).length
    try {
      await ElMessageBox.confirm(
        t('plat.ops.terminal.pasteConfirm', { lines: String(lines) }),
        t('plat.ops.terminal.pasteConfirmTitle'),
        { confirmButtonText: t('common.confirm'), cancelButtonText: t('common.cancel'), type: 'warning' }
      )
    } catch { return }
  }
  term?.paste(text)
  term?.focus()
}
// Ctrl+V 走 xterm 原生粘贴：多行时先拦下确认
const onTermPasteCapture = (e) => {
  if (!opsTerminalPrefs.value.confirmMultiLinePaste) return
  const text = e.clipboardData?.getData('text/plain') || ''
  if (!/[\r\n]/.test(text)) return
  e.preventDefault()
  e.stopPropagation()
  confirmAndPaste(text)
}
const onTermContextMenu = async (e) => {
  if (!term || !opsTerminalPrefs.value.rightClickPaste) return
  e.preventDefault()
  try {
    const text = await navigator.clipboard.readText()
    if (text) await confirmAndPaste(text)
  } catch {
    ElMessage.warning(t('plat.ops.terminal.pasteDenied'))
  }
}

// fresh=true 用于页签右键「重新连接」：让后端丢弃缓存的旧 PTY 会话、重新建一条 SSH 会话，
// 这样远端 shell 已经退出 / 假死时也能真正恢复；切回终端页签默认复用常驻会话（保留 cwd/历史）。
const startPty = (fresh = false) => {
  if (isRdp.value) return
  closePty()
  if (!xtermEl.value || !props.host?.id) return
  // 重建前清空容器：确保旧 xterm 的 DOM 不残留（避免新终端挂上去后仍显示旧画面）
  xtermEl.value.innerHTML = ''
  const tp = opsTerminalPrefs.value
  term = new Terminal({
    cursorBlink: tp.cursorBlink,
    cursorStyle: tp.cursorStyle,
    fontFamily: opsTerminalFontStack(tp.fontFamily),
    fontSize: tp.fontSize,
    lineHeight: tp.lineHeight,
    scrollback: tp.scrollback,
    allowProposedApi: true,
    theme: { ...opsTerminalTheme(tp.theme) }
  })
  fitAddon = new FitAddon()
  term.loadAddon(fitAddon)
  term.open(xtermEl.value)
  fitPty()

  const proto = location.protocol === 'https:' ? 'wss:' : 'ws:'
  const cols = Math.max(20, term.cols || 120)
  const rows = Math.max(5, term.rows || 32)
  // 建 PTY 时已按此行列初始化，记为「已同步」，避免 onopen/ResizeObserver 首帧重复发 resize
  ptyLastCols = cols
  ptyLastRows = rows
  const url = `${proto}//${location.host}/api/ops/hosts/${encodeURIComponent(props.host.id)}/pty?cols=${cols}&rows=${rows}${fresh ? '&fresh=1' : ''}`
  termStatus.value = 'connecting'
  const ws = new WebSocket(url)
  ptyWs = ws
  ws.binaryType = 'arraybuffer'
  const t0 = term
  term.onData((data) => {
    if (ptyWs === ws && ws.readyState === WebSocket.OPEN) ws.send(data)
    trackTermInput(data)
    emit('term-input', data)
  })
  // 选中即复制：鼠标松开（选区稳定）时自动写入剪贴板
  term.onSelectionChange(() => {
    if (!term || !opsTerminalPrefs.value.copyOnSelect) return
    const sel = term.getSelection()
    if (!sel) return
    const text = formatCopyText(sel)
    try { navigator.clipboard?.writeText(text).catch(() => {}) } catch { /* ignore */ }
  })
  ws.onopen = () => {
    if (ptyWs !== ws) return
    termStatus.value = 'open'
    // 每次连上都先打 XShell 风格的连接信息（无论第几次连接、重连都一样），
    // 与 XShell 一致；真正的 Last login / PS1 由远端 shell 随后输出。
    const hostAddr = props.host?.host || ''
    const hostPort = props.host?.port || 22
    t0.writeln('\x1b[90m' + t('plat.ops.terminal.bannerConnecting', { host: hostAddr, port: hostPort }) + '\x1b[0m')
    t0.writeln('\x1b[90m' + t('plat.ops.terminal.bannerEstablished') + '\x1b[0m')
    t0.writeln('\x1b[90m' + t('plat.ops.terminal.bannerEscape') + '\x1b[0m')
    fitPty()
    nextTick(focusTerm)
  }
  ws.onmessage = (ev) => {
    if (ptyWs !== ws) return
    if (typeof ev.data === 'string') t0.write(ev.data)
    else if (ev.data instanceof ArrayBuffer) t0.write(new Uint8Array(ev.data))
  }
  ws.onclose = () => {
    if (ptyWs !== ws) return
    termStatus.value = 'closed'
    t0.writeln('\r\n\x1b[33m' + t('plat.ops.terminal.bannerClose') + '\x1b[0m')
    t0.writeln('\x1b[33m' + t('plat.ops.terminal.disconnected') + '\x1b[0m')
  }
  ws.onerror = () => { /* onclose 里统一提示 */ }
  ptyResizeObserver = new ResizeObserver(() => fitPty())
  ptyResizeObserver.observe(xtermEl.value)
}

// ---------- AI 运行记录
const runs = ref([])
const loadingRuns = ref(false)
const runFilter = ref('')
const expandedRuns = ref(new Set())
const deletingRun = ref('')
const clearingRuns = ref(false)
const isRunOpen = (id) => expandedRuns.value.has(id)
const toggleRun = (id) => {
  const next = new Set(expandedRuns.value)
  if (next.has(id)) next.delete(id)
  else next.add(id)
  expandedRuns.value = next
}
const runPendingCount = (run) => (run.steps || []).filter((s) => s.status === 'pending').length
// 与后端一致：成功，或只读诊断正常返回非零退出码（如「未安装」）都算已处理完；其余情况都停在这一步
const stepSettled = (s) => s.status === 'success'
  || (s.status === 'failed' && s.risk === 'read' && s.exitCode != null && String(s.error || '').startsWith('命令退出码 '))
// 前面的步骤未成功时后续步骤先不展示，等处理成功再逐个出现（与 AI 面板一致）
const visibleSteps = (run) => {
  const steps = (run && run.steps) || []
  const idx = steps.findIndex((s) => !stepSettled(s))
  return idx < 0 ? steps : steps.slice(0, idx + 1)
}
const filteredRuns = computed(() => {
  const kw = runFilter.value.trim().toLowerCase()
  if (!kw) return runs.value
  return runs.value.filter((r) =>
    [r.goal, r.summary, r.status, r.answer, r.analysis, ...(r.steps || []).map((s) => `${s.title} ${s.command}`)]
      .some((v) => String(v || '').toLowerCase().includes(kw))
  )
})

const mdCache = new Map()
const runMd = (text) => {
  const src = text == null ? '' : String(text)
  const hit = mdCache.get(src)
  if (hit !== undefined) return hit
  const html = renderMarkdown(src)
  if (mdCache.size > 300) mdCache.clear()
  mdCache.set(src, html)
  return html
}

const loadRuns = async () => {
  if (isRdp.value) return
  loadingRuns.value = true
  try {
    runs.value = await listOpsRuns({ hostId: props.host.id, limit: 20 })
  } catch (e) {
    ElMessage.error(errMsg(e))
  } finally {
    loadingRuns.value = false
  }
}

const removeRun = async (run) => {
  try {
    await ElMessageBox.confirm(
      t('plat.ops.runs.deleteConfirmTip'),
      t('plat.ops.runs.deleteConfirm'),
      { type: 'warning', confirmButtonText: t('plat.common.delete'), cancelButtonText: t('plat.common.cancel') }
    )
  } catch { return }
  deletingRun.value = run.id
  try {
    await deleteOpsRun(run.id)
    runs.value = runs.value.filter((r) => r.id !== run.id)
    if (expandedRuns.value.has(run.id)) {
      const next = new Set(expandedRuns.value)
      next.delete(run.id)
      expandedRuns.value = next
    }
    ElMessage.success(t('plat.ops.runs.deleted'))
  } catch (e) {
    ElMessage.error(errMsg(e))
  } finally {
    deletingRun.value = ''
  }
}

const clearAllRuns = async () => {
  if (!runs.value.length) return
  try {
    await ElMessageBox.confirm(
      t('plat.ops.runs.clearConfirmTip'),
      t('plat.ops.runs.clearConfirm'),
      { type: 'warning', confirmButtonText: t('plat.ops.runs.clear'), cancelButtonText: t('plat.common.cancel') }
    )
  } catch { return }
  clearingRuns.value = true
  try {
    await clearOpsRuns(props.host.id)
    runs.value = []
    expandedRuns.value = new Set()
    ElMessage.success(t('plat.ops.runs.cleared'))
  } catch (e) {
    ElMessage.error(errMsg(e))
  } finally {
    clearingRuns.value = false
  }
}

const switchTab = (id, opts = {}) => {
  if (isRdp.value) return
  tab.value = id
  stopLiveRefresh()
  if (id === 'overview' && !overview.value && !loadingOverview.value) loadOverview()
  if (id !== 'overview') stopTrendSampling()
  else startTrendSampling()
  if (id === 'processes') loadProcesses()
  if (id === 'services') loadServices()
  if (id === 'ports') loadPorts()
  if (id === 'logs') loadLogs()
  if (id === 'files') loadFiles()
  if (id === 'terminal') nextTick(() => startPty(!!opts.fresh))
  else closePty()
  if (id === 'runs') loadRuns()
  if (liveTab.value === id) startLiveRefresh()
}

const resetForHost = () => {
  if (isRdp.value) {
    syncRdpOpts()
    rdpState.value = 'idle'
    rdpMessage.value = ''
    rdpError.value = false
    return
  }
  stopLiveRefresh()
  liveTab.value = ''
  stopTrendSampling()
  trendPoints.value = []
  overview.value = null
  overviewError.value = ''
  hostReachable.value = false
  processes.value = []
  processesError.value = ''
  procBusy.value = 0
  procFilter.value = ''
  services.value = []
  servicesError.value = ''
  svcBusy.value = ''
  svcFilter.value = ''
  svcState.value = 'all'
  ports.value = []
  portsRaw.value = ''
  portsError.value = ''
  portFilter.value = ''
  portProto.value = 'all'
  logText.value = ''
  logsError.value = ''
  logFilter.value = ''
  filesPath.value = ''
  filesParent.value = ''
  fileEntries.value = []
  fileFilter.value = ''
  filesError.value = ''
  filePathInput.value = ''
  fileBusy.value = ''
  uploading.value = false
  uploadTargetDir.value = ''
  clearTransfers()
  loadingFiles.value = false
  editorOpen.value = false
  editorPath.value = ''
  editorContent.value = ''
  editorSize.value = 0
  savingFile.value = false
  closePty()
  runs.value = []
  runFilter.value = ''
  expandedRuns.value = new Set()
  deletingRun.value = ''
  clearingRuns.value = false
  tab.value = 'terminal'
  nextTick(() => startPty(false))
  loadOverview()
  loadRuns()
  startTrendSampling()
}

// 供父级页签右键「重新连接」调用：SSH 重建 PTY；RDP 直接重新唤起桌面会话
const reconnect = () => {
  if (isRdp.value) { connectRdp(); return }
  switchTab('terminal', { fresh: true })
}
defineExpose({ reconnect, switchTab, sendRawInput, sendToTerminal, clearTerminal })

// 主机 id 或 SSH/RDP 类型变化（编辑弹窗把端口改成 22 或 3389）都要重新初始化对应面板
watch(() => [props.host?.id, isRdp.value], ([id, rdp], [oldId, oldRdp]) => {
  if (id && (id !== oldId || rdp !== oldRdp)) resetForHost()
})
onMounted(() => {
  if (isRdp.value) { syncRdpOpts(); return }
  loadOverview(); loadRuns(); startTrendSampling(); nextTick(() => startPty(false))
})
onBeforeUnmount(() => { closePty(); stopLiveRefresh(); stopTrendSampling(); clearTransfers() })
</script>

<style scoped>
.host-detail :deep(.el-button > span) { display: inline-flex; align-items: center; gap: 5px; }
.host-detail { height: 100%; display: flex; flex-direction: column; min-height: 0; padding: 0 6px 6px; overflow: hidden; }
/* 内页签条与右侧 AI 面板「当前主机」条同高 30px：两者上下边与分隔线完全对齐 */
.host-tabs { display: flex; gap: 2px; margin-top: 0; height: 30px; box-sizing: border-box; align-items: stretch; border-bottom: 1px solid var(--dc-border-soft); flex-shrink: 0; overflow-x: auto; scrollbar-width: none; }
.host-tabs::-webkit-scrollbar { display: none; }
.host-tab { position: relative; display: inline-flex; align-items: center; gap: 4px; height: 100%; padding: 0 8px; border: none; background: transparent; color: var(--dc-text-dim); cursor: pointer; font-size: 12.5px; border-radius: 6px 6px 0 0; white-space: nowrap; flex-shrink: 0; transition: color .15s, background .15s; }
.host-tab .el-icon { font-size: 13px; }
.host-tab .tab-ai-mark { font-size: 14px; flex-shrink: 0; }
.host-tab:hover { color: var(--dc-text); background: var(--dc-bg-hover); }
.host-tab.active { color: var(--dc-primary); font-weight: 600; }
.host-tab.active::after { content: ''; position: absolute; left: 8px; right: 8px; bottom: 0; height: 2px; background: var(--dc-primary); border-radius: 2px; }
.pane { flex: 1; min-height: 0; overflow: auto; padding-top: 9px; display: flex; flex-direction: column; }
/* 各页签/表格/日志等滚动容器隐藏滚动条（仍可滚轮或触控滚动） */
.pane, .table-wrap, .err-pre, .raw-pre, .log-view, .step-out { scrollbar-width: none; -ms-overflow-style: none; }
.pane::-webkit-scrollbar, .table-wrap::-webkit-scrollbar, .err-pre::-webkit-scrollbar,
.raw-pre::-webkit-scrollbar, .log-view::-webkit-scrollbar, .step-out::-webkit-scrollbar { display: none; }
.pane-state { display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 10px; min-height: 220px; color: var(--dc-text-dim); font-size: 13px; text-align: center; }
.pane-state.error { color: var(--dc-danger); }
.pane-state .state-text { color: var(--dc-text); }
.err-pre { max-width: 640px; max-height: 140px; overflow: auto; padding: 10px 12px; border-radius: 8px; background: var(--dc-bg-code); color: var(--dc-text-mid); font-size: 12px; white-space: pre-wrap; text-align: left; margin: 0; }
.spin { animation: spin 1s linear infinite; }
@keyframes spin { to { transform: rotate(360deg); } }

/* 通用工具栏 */
.pane-toolbar { display: flex; align-items: flex-start; justify-content: space-between; gap: 12px; flex-shrink: 0; margin-bottom: 10px; flex-wrap: wrap; }
.pane-hint { display: flex; align-items: flex-start; gap: 6px; font-size: 12px; line-height: 1.5; color: var(--dc-text-dim); max-width: 640px; }
.pane-hint .el-icon { margin-top: 2px; font-size: 13px; color: var(--dc-primary); flex-shrink: 0; }
.toolbar-actions { display: flex; align-items: center; gap: 8px; flex-shrink: 0; flex-wrap: wrap; }
.toolbar-label { font-size: 12px; color: var(--dc-text-dim); }
.pane-filter { width: 190px; }
.pane-filter :deep(.el-input__wrapper) { border-radius: 8px; }
.state-select { width: 116px; }
.proto-select { width: 108px; }

/* 概览 */
.ov-hero { display: flex; align-items: center; gap: 24px; padding: 16px 18px; border-radius: 12px; background: linear-gradient(135deg, var(--dc-bg-card), var(--dc-bg-soft)); border: 1px solid var(--dc-border-soft); flex-shrink: 0; }
.ov-hero-main { flex: 1; min-width: 0; }
.ov-hostname { font-size: 20px; font-weight: 650; color: var(--dc-text-strong); }
.ov-os { margin-top: 4px; font-size: 12px; color: var(--dc-text-dim); word-break: break-word; }
.ov-addrs { display: flex; align-items: center; gap: 6px; flex-wrap: wrap; margin-top: 7px; }
.ov-addr-label { font-size: 11px; color: var(--dc-text-dim); }
.ov-addr { font-size: 11px; padding: 1px 7px; border-radius: 999px; background: var(--dc-bg-hover); color: var(--dc-text-mid); font-family: ui-monospace, SFMono-Regular, Consolas, monospace; }
.ov-hero-side { display: flex; gap: 22px; }
.ov-kv { display: flex; flex-direction: column; gap: 3px; }
.ov-kv span { font-size: 11px; color: var(--dc-text-dim); }
.ov-kv b { font-size: 12px; font-weight: 550; color: var(--dc-text); max-width: 220px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.ov-hero-actions { display: flex; align-items: center; gap: 8px; flex-shrink: 0; flex-wrap: wrap; justify-content: flex-end; }
.ov-live.active,
.live-toggle.active {
  --el-button-text-color: #4ade80; --el-button-bg-color: rgba(74, 222, 128, .12); --el-button-border-color: rgba(74, 222, 128, .45);
  --el-button-hover-text-color: #4ade80; --el-button-hover-bg-color: rgba(74, 222, 128, .2); --el-button-hover-border-color: rgba(74, 222, 128, .65);
  --el-button-active-text-color: #4ade80; --el-button-active-bg-color: rgba(74, 222, 128, .24); --el-button-active-border-color: rgba(74, 222, 128, .7);
}
.host-detail .el-button.ov-live.active,
.host-detail .el-button.live-toggle.active {
  color: #4ade80;
  background: rgba(74, 222, 128, .12);
}
.host-detail .el-button.ov-live.active:hover,
.host-detail .el-button.live-toggle.active:hover {
  color: #4ade80;
  background: rgba(74, 222, 128, .2);
}
.live-dot { width: 6px; height: 6px; border-radius: 50%; background: #4ade80; margin-right: 5px; box-shadow: 0 0 0 0 rgba(74, 222, 128, .55); animation: live-pulse 1.6s infinite; }
@keyframes live-pulse {
  0% { box-shadow: 0 0 0 0 rgba(74, 222, 128, .55); }
  70% { box-shadow: 0 0 0 5px rgba(74, 222, 128, 0); }
  100% { box-shadow: 0 0 0 0 rgba(74, 222, 128, 0); }
}
.ov-grid { display: grid; grid-template-columns: repeat(auto-fit, minmax(230px, 1fr)); gap: 12px; margin-top: 12px; flex-shrink: 0; }
.ov-detail-links { display: flex; align-items: center; flex-wrap: wrap; gap: 8px; margin-top: 12px; padding: 10px 12px; border: 1px solid var(--dc-border-soft); border-radius: 10px; background: var(--dc-bg-input); flex-shrink: 0; }
.ov-detail-label { font-size: 11.5px; color: var(--dc-text-weak); margin-right: 4px; }
.ov-detail-btn { display: inline-flex; align-items: center; gap: 4px; padding: 5px 10px; border: 1px solid var(--dc-border); border-radius: 6px; background: var(--dc-bg-soft); color: var(--dc-text); font-family: inherit; font-size: 12px; cursor: pointer; transition: all .15s; }
.ov-detail-btn:hover { border-color: var(--dc-primary-light); background: var(--dc-primary-wash); color: var(--dc-primary); }
.ov-detail-btn .el-icon { font-size: 11px; }
.ov-card { padding: 14px 16px; border-radius: 12px; background: var(--dc-bg-card); border: 1px solid var(--dc-border-soft); min-width: 0; }
.ov-card-head { display: flex; align-items: baseline; justify-content: space-between; gap: 8px; font-size: 12px; color: var(--dc-text-dim); }
.ov-card-head b { font-size: 13px; color: var(--dc-text-strong); font-weight: 600; }
.ov-usage { display: flex; align-items: baseline; gap: 3px; margin-top: 8px; }
.ov-usage-val { font-size: 28px; line-height: 1.1; font-weight: 650; color: var(--dc-text-strong); font-variant-numeric: tabular-nums; }
.ov-usage-unit { font-size: 13px; font-weight: 600; color: var(--dc-text-mid); }
.ov-loads { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 6px; margin-top: 10px; }
.ov-loads.is-empty { display: block; font-size: 11px; color: var(--dc-text-dim); }
.ov-load-item { display: flex; flex-direction: column; gap: 2px; padding: 5px 7px; border-radius: 7px; background: var(--dc-bg-soft); min-width: 0; }
.ov-load-item span { font-size: 10.5px; color: var(--dc-text-dim); white-space: nowrap; }
.ov-load-item b { font-size: 13px; font-weight: 600; color: var(--dc-text); font-variant-numeric: tabular-nums; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.ov-model { margin-top: 10px; font-size: 11px; line-height: 1.5; color: var(--dc-text-dim); word-break: break-word; }
.ov-kernel { margin-top: 10px; font-size: 14px; color: var(--dc-text); word-break: break-all; }
.ov-card-foot { margin-top: 8px; font-size: 11px; color: var(--dc-text-dim); }
.ov-facts { display: flex; flex-direction: column; gap: 5px; margin-top: 10px; }
.ov-fact { display: flex; align-items: baseline; justify-content: space-between; gap: 10px; min-width: 0; font-size: 11.5px; }
.ov-fact span { color: var(--dc-text-dim); flex-shrink: 0; }
.ov-fact b { color: var(--dc-text); font-weight: 550; font-variant-numeric: tabular-nums; text-align: right; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.ov-trends { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 12px; margin-top: 12px; flex-shrink: 0; }
.ov-trend-card { min-width: 0; }
.trend-chart { position: relative; height: 104px; margin-top: 12px; border-bottom: 1px solid var(--dc-border-soft); border-radius: 6px 6px 0 0; background-image: linear-gradient(to top, var(--dc-border-soft) 1px, transparent 1px); background-size: 100% 25%; background-position: bottom; overflow: hidden; }
.trend-svg { position: absolute; inset: 0; display: block; width: 100%; height: 100%; }
.trend-line { fill: none; stroke-width: 1.8; stroke-linejoin: round; stroke-linecap: round; vector-effect: non-scaling-stroke; }
.trend-line.is-cpu { stroke: var(--dc-primary-light); }
.trend-line.is-mem { stroke: #4ade80; }
.trend-area { stroke: none; }
.trend-area.is-cpu { fill: var(--dc-primary-wash); }
.trend-area.is-mem { fill: rgba(74, 222, 128, .16); }
.trend-hits { position: absolute; inset: 0; display: flex; align-items: stretch; }
.trend-hit { flex: 1 1 0; min-width: 0; }
@media (max-width: 720px) {
  .ov-trends { grid-template-columns: minmax(0, 1fr); }
}
.panel-count { font-size: 11px; color: var(--dc-text-dim); background: var(--dc-bg-hover); border-radius: 999px; padding: 1px 8px; }
.bar { margin-top: 14px; height: 6px; border-radius: 999px; background: var(--dc-bg-hover); overflow: hidden; }
.bar i { display: block; height: 100%; border-radius: 999px; background: linear-gradient(90deg, var(--dc-primary), var(--dc-primary-light)); transition: width .3s; }
.bar i.warn { background: linear-gradient(90deg, var(--dc-warning), #ff8a4c); }
.ov-disks { margin-top: 12px; flex-shrink: 0; }
.disk-row { display: grid; grid-template-columns: minmax(90px, 140px) minmax(80px, 1fr) minmax(180px, 1.4fr) 46px; align-items: center; gap: 12px; padding: 9px 0 2px; border-top: 1px dashed var(--dc-border-soft); margin-top: 8px; font-size: 12px; }
.disk-row:first-of-type { border-top: none; margin-top: 4px; }
.disk-mount { color: var(--dc-text-strong); font-family: ui-monospace, SFMono-Regular, Consolas, monospace; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.disk-bar { margin-top: 0; }
.disk-size { color: var(--dc-text-dim); font-size: 11.5px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.disk-pct { text-align: right; font-size: 12px; font-weight: 600; color: var(--dc-text); font-variant-numeric: tabular-nums; }

/* 表格 */
.table-wrap { flex: 1; min-height: 0; overflow: auto; border: 1px solid var(--dc-border-soft); border-radius: 10px; background: var(--dc-bg-card); }
.data-table { width: 100%; border-collapse: collapse; font-size: 12px; }
.data-table th { position: sticky; top: 0; z-index: 1; background: var(--dc-bg-soft); color: var(--dc-text-dim); font-weight: 550; font-size: 11px; text-align: left; padding: 8px 10px; border-bottom: 1px solid var(--dc-border-soft); white-space: nowrap; }
.data-table td { padding: 7px 10px; border-bottom: 1px solid var(--dc-border-soft); color: var(--dc-text); vertical-align: middle; }
.data-table tbody tr:hover { background: var(--dc-bg-hover); }
.data-table .num { text-align: right; font-variant-numeric: tabular-nums; white-space: nowrap; }
.data-table .mono { font-family: ui-monospace, SFMono-Regular, Consolas, monospace; white-space: nowrap; }
.data-table th.num { text-align: right; }
.data-table .center { text-align: center; }
.data-table th, .data-table td { border-right: 1px solid var(--dc-border-soft); }
.data-table th:last-child, .data-table td:last-child { border-right: none; }
.cmd-cell { max-width: 420px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-family: ui-monospace, SFMono-Regular, Consolas, monospace; color: var(--dc-text-mid); }
.proc-table { table-layout: fixed; }
.proc-table th:nth-child(1) { width: 76px; }
.proc-table th:nth-child(2) { width: 138px; }
.proc-table th:nth-child(3) { width: 84px; }
.proc-table th:nth-child(4) { width: 60px; }
.proc-table th:nth-child(5) { width: 60px; }
.proc-table th:nth-child(6) { width: 84px; }
.proc-table th:nth-child(8) { width: 96px; }
html[lang="en-US"] .proc-table th:nth-child(8) { width: 152px; }
.proc-table .cmd-cell { max-width: none; }
.proc-table .service-cell { color: var(--dc-text-mid); }
.proc-table td.num, .proc-table td.mono { overflow: hidden; text-overflow: ellipsis; }
.data-table th.actions-cell { text-align: center; }
.actions-cell { white-space: nowrap; text-align: center; }
.data-table .actions-cell .el-button { padding-left: 5px; padding-right: 5px; }
.data-table .actions-cell .el-button + .el-button { margin-left: 2px; }
.svc-table { table-layout: fixed; }
.svc-table th:nth-child(1) { width: 182px; }
.svc-table th:nth-child(2) { width: 108px; }
.svc-table th:nth-child(4) { width: 204px; }
html[lang="en-US"] .svc-table th:nth-child(4) { width: 250px; }
.svc-actions { min-width: 0; }
.unit-cell { white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
.unit-name { font-family: ui-monospace, SFMono-Regular, Consolas, monospace; color: var(--dc-text-strong); font-weight: 550; }
.unit-load { margin-left: 6px; font-size: 10.5px; color: var(--dc-text-weak); }
.svc-desc { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; color: var(--dc-text-mid); }
.svc-badge { display: inline-block; font-size: 11px; padding: 1px 8px; border-radius: 999px; background: var(--dc-bg-hover); color: var(--dc-text-mid); white-space: nowrap; }
.svc-ok { color: #4ade80; background: rgba(74, 222, 128, .12); }
.svc-bad { color: var(--dc-danger); background: rgba(255, 97, 97, .14); }
.svc-warn { color: var(--dc-warning); background: rgba(245, 179, 77, .14); }
.svc-dim { color: var(--dc-text-dim); }
.raw-panel { margin-top: 10px; flex-shrink: 0; border: 1px solid var(--dc-border-soft); border-radius: 10px; background: var(--dc-bg-card); overflow: hidden; }
.raw-panel summary { cursor: pointer; padding: 8px 12px; font-size: 12px; color: var(--dc-text-dim); user-select: none; }
.raw-pre { margin: 0; padding: 10px 12px; max-height: 260px; overflow: auto; background: var(--dc-bg-code); color: var(--dc-text-mid); font-size: 11.5px; line-height: 1.5; white-space: pre-wrap; word-break: break-word; font-family: ui-monospace, SFMono-Regular, Consolas, monospace; }
.log-view { flex: 1; min-height: 0; margin: 0; overflow: auto; padding: 12px 14px; border-radius: 10px; background: var(--dc-bg-code); border: 1px solid var(--dc-border-soft); color: var(--dc-text); font-size: var(--dc-ops-log-fs, 12px); line-height: 1.55; white-space: pre-wrap; word-break: break-word; font-family: ui-monospace, SFMono-Regular, Consolas, monospace; }

/* 文件 */
.files-pane { gap: 10px; }
.files-toolbar { margin-bottom: 0; }
.file-input-hidden { display: none; }
.file-pathbar { display: flex; align-items: center; gap: 8px; flex-shrink: 0; }
.file-path-input { flex: 1; min-width: 0; }
.file-path-input :deep(.el-input__inner) { font-family: ui-monospace, SFMono-Regular, Consolas, monospace; font-size: 12px; }
.transfer-list { display: flex; flex-direction: column; gap: 6px; flex-shrink: 0; margin-bottom: 2px; }
.transfer-item { display: flex; align-items: center; gap: 8px; min-width: 0; padding: 5px 8px 5px 10px; border: 1px solid var(--dc-border-soft); border-radius: 8px; background: var(--dc-bg-card); font-size: 11.5px; }
.transfer-item > .el-icon { font-size: 14px; color: var(--dc-primary); flex-shrink: 0; }
.transfer-name { max-width: 180px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; color: var(--dc-text-strong); flex-shrink: 0; }
.transfer-path { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; color: var(--dc-text-dim); font-family: ui-monospace, SFMono-Regular, Consolas, monospace; font-size: 11px; }
.transfer-bar { width: 120px; height: 5px; border-radius: 999px; background: var(--dc-bg-hover); overflow: hidden; flex-shrink: 0; }
.transfer-bar i { display: block; height: 100%; border-radius: 999px; background: linear-gradient(90deg, var(--dc-primary), var(--dc-primary-light)); transition: width .15s; }
.transfer-pct { width: 36px; text-align: right; color: var(--dc-text-mid); font-variant-numeric: tabular-nums; flex-shrink: 0; }
.transfer-state { max-width: 120px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; color: var(--dc-text-dim); flex-shrink: 0; }
.transfer-item.is-done .transfer-bar i { background: #4ade80; }
.transfer-item.is-done .transfer-state, .transfer-item.is-done > .el-icon { color: #4ade80; }
.transfer-item.is-error .transfer-bar i { background: var(--dc-danger); }
.transfer-item.is-error .transfer-state, .transfer-item.is-error > .el-icon { color: var(--dc-danger); }
.transfer-close { display: inline-flex; align-items: center; justify-content: center; width: 20px; height: 20px; padding: 0; border: none; border-radius: 5px; background: transparent; color: var(--dc-text-dim); cursor: pointer; flex-shrink: 0; transition: all .15s; }
.transfer-close:hover { color: var(--dc-text); background: var(--dc-bg-hover); }
.transfer-close .el-icon { font-size: 12px; }
.file-table .file-name-cell { max-width: 460px; }
.file-name-btn { display: inline-flex; align-items: center; gap: 6px; max-width: 100%; padding: 0; border: none; background: transparent; color: var(--dc-text); cursor: pointer; font-size: 12.5px; text-align: left; }
.file-name-btn .el-icon { font-size: 15px; color: var(--dc-text-dim); flex-shrink: 0; }
.file-name-btn.dir .el-icon { color: var(--dc-warning); }
.file-name-btn span { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.file-name-btn:hover span { color: var(--dc-primary); text-decoration: underline; }
.file-time { font-size: 11.5px; color: var(--dc-text-dim); white-space: nowrap; font-variant-numeric: tabular-nums; }
.file-table th.actions-cell { width: 1%; }
.file-actions { width: 1%; }
.editor-meta { display: flex; align-items: center; justify-content: space-between; gap: 12px; margin-bottom: 8px; font-size: 12px; color: var(--dc-text-dim); }
.editor-meta .mono { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-family: ui-monospace, SFMono-Regular, Consolas, monospace; }
.file-editor :deep(.el-textarea__inner) { font-family: ui-monospace, SFMono-Regular, Consolas, monospace; font-size: var(--dc-ops-editor-fs, 12.5px); line-height: 1.55; }

/* 终端（xterm.js 真 PTY） */
.terminal-pane { display: flex; flex-direction: column; gap: 0; overflow: hidden; padding-top: 8px; }
.pane-note { display: flex; align-items: center; gap: 6px; font-size: 12px; color: var(--dc-text-dim); flex-shrink: 0; }
.xterm-host { flex: 1; min-height: 0; overflow: hidden; border-radius: 10px; background: #0e1117; border: 1px solid var(--dc-border-soft); padding: 8px 10px; }
.xterm-host :deep(.xterm) { height: 100%; }
.xterm-host :deep(.xterm-viewport) { scrollbar-width: none; -ms-overflow-style: none; }
.xterm-host :deep(.xterm-viewport::-webkit-scrollbar) { display: none; }
.xterm-host.with-scrollbar :deep(.xterm-viewport) { scrollbar-width: thin; -ms-overflow-style: auto; scrollbar-color: rgba(148, 163, 184, .5) transparent; }
.xterm-host.with-scrollbar :deep(.xterm-viewport::-webkit-scrollbar) { display: block; width: 8px; height: 8px; }
.xterm-host.with-scrollbar :deep(.xterm-viewport::-webkit-scrollbar-thumb) { background: rgba(148, 163, 184, .5); border-radius: 4px; }
.xterm-host.with-scrollbar :deep(.xterm-viewport::-webkit-scrollbar-track) { background: transparent; }

/* 运行记录：每个对话一条可折叠记录（展开看详情） */
.runs-pane { scrollbar-width: none; -ms-overflow-style: none; }
.runs-pane::-webkit-scrollbar { display: none; }
.runs-toolbar { display: flex; align-items: center; justify-content: space-between; gap: 12px; margin-bottom: 10px; flex-shrink: 0; }
.runs-empty-ic { font-size: 28px; color: var(--dc-text-weak); }
.run-card { border: 1px solid var(--dc-border); border-radius: 10px; background: var(--dc-bg-input); margin-bottom: 8px; flex-shrink: 0; overflow: hidden; transition: border-color .15s ease; }
.run-card:hover { border-color: color-mix(in srgb, var(--dc-primary) 45%, var(--dc-border)); }
.run-card.open { border-color: var(--dc-border-strong, var(--dc-border)); }
.run-head { display: flex; align-items: center; gap: 8px; min-width: 0; height: 44px; padding: 0 12px; cursor: pointer; user-select: none; }
.run-head:focus-visible { outline: 2px solid var(--dc-primary); outline-offset: -2px; border-radius: 10px; }
.run-caret { font-size: 13px; color: var(--dc-text-dim); flex-shrink: 0; transition: transform .18s ease; }
.run-card.open .run-caret { transform: rotate(180deg); color: var(--dc-text-mid); }
.run-kind { flex-shrink: 0; font-size: 10.5px; font-weight: 600; padding: 1px 7px; border-radius: 999px; line-height: 17px; }
.run-kind.kind-ask { color: var(--dc-primary); background: var(--dc-primary-wash); }
.run-kind.kind-act { color: var(--dc-purple, #8b7cf6); background: rgba(139, 124, 246, .14); }
.run-goal { flex: 1; min-width: 0; font-size: 13px; font-weight: 500; color: var(--dc-text); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
.run-head:hover .run-goal { color: var(--dc-primary); }
.pending-badge { flex-shrink: 0; font-size: 11px; padding: 1px 8px; border-radius: 999px; color: var(--dc-warning); background: rgba(245, 179, 77, .14); white-space: nowrap; }
.run-time { flex-shrink: 0; font-size: 11px; color: var(--dc-text-dim); white-space: nowrap; font-variant-numeric: tabular-nums; }
.run-del { flex-shrink: 0; display: inline-flex; align-items: center; justify-content: center; width: 24px; height: 24px; padding: 0; border: none; border-radius: 6px; background: transparent; color: var(--dc-text-dim); cursor: pointer; transition: color .15s ease, background .15s ease; }
.run-del:hover:not(:disabled) { color: var(--dc-danger); background: rgba(255, 97, 97, .12); }
.run-del:disabled { opacity: .5; cursor: default; }
.run-del .el-icon { font-size: 13px; }
.run-body { padding: 10px 14px 12px; border-top: 1px solid var(--dc-border-soft); display: flex; flex-direction: column; gap: 10px; min-width: 0; }
.run-summary { font-size: 11.5px; color: var(--dc-text-dim); line-height: 1.5; word-break: break-word; }
.run-sec { display: flex; flex-direction: column; gap: 5px; min-width: 0; }
.run-sec-title { font-size: 11px; font-weight: 600; color: var(--dc-text-dim); letter-spacing: .2px; }
.run-analysis { font-size: 12px; line-height: 1.6; color: var(--dc-text-dim); white-space: pre-wrap; word-break: break-word; padding: 8px 10px; border-radius: 8px; background: var(--dc-bg-soft); }
.run-answer { font-size: 12.5px; line-height: 1.65; color: var(--dc-text); word-break: break-word; }
.run-probe { display: flex; flex-direction: column; gap: 4px; min-width: 0; }
.run-probe-cmd { font-size: 11.5px; color: var(--dc-link, var(--dc-primary)); font-family: ui-monospace, SFMono-Regular, Consolas, monospace; word-break: break-all; }
.step-row { padding-top: 10px; border-top: 1px dashed var(--dc-border-soft); }
.step-row-head { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; }
.step-seq { width: 18px; height: 18px; border-radius: 999px; background: var(--dc-bg-hover); color: var(--dc-text-mid); font-size: 11px; display: inline-flex; align-items: center; justify-content: center; }
.step-title { font-size: 13px; font-weight: 550; color: var(--dc-text); }
.step-cmd { margin: 7px 0 0; padding: 7px 9px; border-radius: 8px; background: var(--dc-bg-code); color: var(--dc-text); font-size: 12px; white-space: pre-wrap; word-break: break-word; font-family: ui-monospace, SFMono-Regular, Consolas, monospace; }
.step-explain { margin-top: 5px; font-size: 12px; color: var(--dc-text-dim); line-height: 1.5; }
.step-verify { margin-top: 5px; display: flex; gap: 6px; align-items: baseline; font-size: 11px; color: var(--dc-text-dim); }
.step-verify code { color: var(--dc-text-mid); font-family: ui-monospace, SFMono-Regular, Consolas, monospace; word-break: break-all; }
.step-out { margin: 7px 0 0; padding: 8px 9px; max-height: 180px; overflow: auto; border-radius: 8px; background: var(--dc-bg-soft); color: var(--dc-text-mid); font-size: 12px; white-space: pre-wrap; word-break: break-word; font-family: ui-monospace, SFMono-Regular, Consolas, monospace; }
.step-error { margin-top: 6px; font-size: 12px; color: var(--dc-danger); white-space: pre-wrap; }

/* 回答 markdown（v-html 内容不带 scoped 属性，需 :deep 命中） */
.md-body :deep(p) { margin: 0 0 6px; }
.md-body :deep(p:last-child) { margin-bottom: 0; }
.md-body :deep(ul), .md-body :deep(ol) { margin: 4px 0 6px; padding-left: 20px; }
.md-body :deep(li) { margin: 2px 0; }
.md-body :deep(h1), .md-body :deep(h2), .md-body :deep(h3), .md-body :deep(h4) { margin: 10px 0 5px; font-size: 13px; font-weight: 700; line-height: 1.4; color: var(--dc-text); }
.md-body :deep(h1:first-child), .md-body :deep(h2:first-child), .md-body :deep(h3:first-child) { margin-top: 0; }
.md-body :deep(code) { padding: 1px 5px; border-radius: 4px; background: var(--dc-bg-deep); color: var(--dc-text-mid); font-size: 11.5px; font-family: ui-monospace, SFMono-Regular, Consolas, monospace; word-break: break-word; }
.md-body :deep(pre) { margin: 6px 0; padding: 8px 10px; border-radius: 6px; background: var(--dc-bg-deep); overflow-x: auto; }
.md-body :deep(pre code) { padding: 0; background: transparent; font-size: 11.5px; line-height: 1.55; white-space: pre; word-break: normal; }
.md-body :deep(blockquote) { margin: 6px 0; padding: 4px 10px; border-left: 3px solid var(--dc-primary); background: var(--dc-primary-wash); border-radius: 0 6px 6px 0; color: var(--dc-text-mid); }
.md-body :deep(blockquote p) { margin: 0; }
.md-body :deep(table) { border-collapse: collapse; margin: 6px 0; font-size: 12px; display: block; overflow-x: auto; }
.md-body :deep(th), .md-body :deep(td) { border: 1px solid var(--dc-border); padding: 4px 8px; text-align: left; white-space: nowrap; }
.md-body :deep(th) { background: var(--dc-bg-soft); font-weight: 600; }
.md-body :deep(a) { color: var(--dc-primary); text-decoration: none; }
.md-body :deep(hr) { border: none; border-top: 1px solid var(--dc-border); margin: 8px 0; }
.risk-badge, .status-badge, .step-status { font-size: 11px; padding: 1px 8px; border-radius: 999px; background: var(--dc-bg-hover); color: var(--dc-text-mid); white-space: nowrap; }
.rk-read { color: #4ade80; background: rgba(74, 222, 128, .12); }
.rk-change { color: var(--dc-warning); background: rgba(245, 179, 77, .14); }
.rk-destructive { color: var(--dc-danger); background: rgba(255, 97, 97, .14); }
.st-completed, .st-success { color: #4ade80; background: rgba(74, 222, 128, .12); }
.st-failed { color: var(--dc-danger); background: rgba(255, 97, 97, .14); }
.st-running { color: var(--dc-primary); background: var(--dc-primary-wash); }
.st-cancelled, .st-rejected { color: var(--dc-text-dim); }
.st-pending, .st-planned { color: var(--dc-warning); background: rgba(245, 179, 77, .14); }

/* Windows RDP 桌面会话 */
.rdp-view { padding: 0; overflow: hidden; position: relative; }
/* 标题区已去掉，只留右上角操作按钮 */
.rdp-bar {
  display: flex; align-items: center; justify-content: flex-end; flex-wrap: wrap; gap: 8px;
  padding: 12px 20px 0; background: transparent; flex-shrink: 0;
}
.rdp-bar-actions { display: flex; align-items: center; flex-wrap: wrap; gap: 8px; }
.rdp-mode-switch {
  display: inline-flex; align-items: stretch; height: 28px; overflow: hidden;
  border: 1px solid var(--dc-border); border-radius: 7px; background: var(--dc-bg-input);
}
.rdp-mode-btn {
  border: none; background: transparent; padding: 0 10px; cursor: pointer;
  color: var(--dc-text-dim); font-family: inherit; font-size: 12px; line-height: 26px;
  transition: background .15s, color .15s;
}
.rdp-mode-btn + .rdp-mode-btn { border-left: 1px solid var(--dc-border); }
.rdp-mode-btn:hover { color: var(--dc-primary); }
.rdp-mode-btn.active { background: var(--dc-primary-wash); color: var(--dc-primary); font-weight: 600; }
.rdp-bar-actions :deep(.rdp-act.el-button) {
  height: 28px; padding: 0 10px; border-radius: 7px;
  border-color: var(--dc-border); background: var(--dc-bg-input);
  color: var(--dc-text-mid); font-size: 12px;
}
.rdp-bar-actions :deep(.rdp-act.el-button:hover),
.rdp-bar-actions :deep(.rdp-act.el-button.is-active) {
  color: var(--dc-primary); border-color: var(--dc-primary-light); background: var(--dc-primary-wash);
}
.rdp-bar-actions :deep(.rdp-connect.el-button) {
  height: 30px; min-width: 96px; padding: 0 16px; border-radius: 7px; font-size: 12.5px; font-weight: 600;
  box-shadow: 0 2px 10px var(--dc-primary-wash);
}
.rdp-content { flex: 1; min-height: 0; overflow-y: auto; overflow-x: hidden; padding: 16px 20px 28px; scrollbar-width: none; }
.rdp-content::-webkit-scrollbar { display: none; }
.rdp-top { display: grid; grid-template-columns: repeat(auto-fit, minmax(min(300px, 100%), 1fr)); gap: 12px; }
.rdp-card {
  padding: 14px 16px; border: 1px solid var(--dc-border-soft); border-radius: 10px;
  background: var(--dc-bg-card); min-width: 0;
}
.rdp-top + .rdp-card { margin-top: 12px; }
.rdp-card-head {
  display: flex; align-items: center; justify-content: space-between; gap: 10px;
  min-height: 24px;
  font-size: 12.5px; font-weight: 600; color: var(--dc-text-strong); margin-bottom: 10px;
}
.rdp-overview { display: flex; flex-direction: column; }
.rdp-ov-addr { display: flex; align-items: center; flex-wrap: wrap; gap: 6px 10px; min-width: 0; padding: 2px 0 14px; }
.rdp-addr { font-size: 22px; line-height: 1.25; font-weight: 700; letter-spacing: -.01em; color: var(--dc-text-strong); font-family: ui-monospace, SFMono-Regular, Consolas, monospace; word-break: break-all; }
.rdp-user-chip { font-size: 11px; line-height: 18px; color: var(--dc-text-dim); font-family: ui-monospace, SFMono-Regular, Consolas, monospace; padding: 0 7px; border-radius: 5px; background: var(--dc-bg-hover); max-width: 180px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.rdp-ghost-btn {
  display: inline-flex; align-items: center; gap: 4px; flex-shrink: 0; height: 24px; padding: 0 8px;
  border: 1px solid var(--dc-border); border-radius: 6px; background: transparent;
  color: var(--dc-text-dim); font-family: inherit; font-size: 11.5px; font-weight: 400; cursor: pointer;
  transition: color .15s, border-color .15s, background .15s;
}
.rdp-ghost-btn:hover { color: var(--dc-primary); border-color: var(--dc-primary-light); background: var(--dc-primary-wash); }
.rdp-ghost-btn .el-icon { font-size: 12px; }
.rdp-status-line {
  display: flex; align-items: center; gap: 8px; margin-top: auto; padding-top: 10px;
  border-top: 1px solid var(--dc-border-soft); font-size: 11.5px; color: var(--dc-text-dim);
}
.rdp-status-text { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.rdp-status-actions { display: inline-flex; align-items: center; gap: 2px; flex-shrink: 0; margin-left: auto; }
.rdp-status-dot { width: 7px; height: 7px; border-radius: 50%; background: var(--dc-text-weak); flex-shrink: 0; }
.rdp-status-line.ok .rdp-status-dot { background: #4ade80; box-shadow: 0 0 0 3px rgba(74, 222, 128, .16); }
.rdp-status-line.ok .rdp-status-text { color: var(--dc-text-mid); }
.rdp-status-line.bad .rdp-status-dot { background: var(--dc-danger); box-shadow: 0 0 0 3px rgba(255, 97, 97, .14); }
.rdp-link {
  display: inline-flex; align-items: center; gap: 4px; height: 24px; padding: 0 7px;
  border: 1px solid transparent; border-radius: 6px; flex-shrink: 0;
  background: transparent; color: var(--dc-text-mid); font-family: inherit; font-size: 11.5px;
  font-weight: 400; cursor: pointer; transition: color .15s, background .15s, border-color .15s;
}
.rdp-link:hover { color: var(--dc-primary); border-color: var(--dc-primary-light); background: var(--dc-primary-wash); }
.rdp-link:disabled { color: var(--dc-text-weak); cursor: default; border-color: transparent; background: transparent; }
.rdp-link.is-danger { color: var(--dc-text-dim); }
.rdp-link.is-danger:hover { color: var(--dc-danger); border-color: rgba(255, 97, 97, .32); background: rgba(255, 97, 97, .08); }
.rdp-link .el-icon { font-size: 12px; }
.rdp-kv { display: flex; flex-direction: column; }
.rdp-kv > div { display: flex; align-items: center; gap: 10px; min-height: 29px; font-size: 12px; }
.rdp-kv > div + div { border-top: 1px solid var(--dc-border-soft); }
.rdp-kv > div > span { width: 68px; flex-shrink: 0; color: var(--dc-text-dim); }
.rdp-kv > div > b { flex: 1; min-width: 0; font-weight: 500; color: var(--dc-text); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-family: ui-monospace, SFMono-Regular, Consolas, monospace; }
.rdp-set-groups { display: grid; grid-template-columns: repeat(auto-fit, minmax(min(240px, 100%), 1fr)); gap: 10px; }
.rdp-set-group {
  padding: 10px 12px 8px; border: 1px solid var(--dc-border-soft); border-radius: 8px;
  background: var(--dc-bg-input); min-width: 0;
}
.rdp-set-title {
  font-size: 11px; font-weight: 600; color: var(--dc-primary); padding-bottom: 6px; margin-bottom: 2px;
  border-bottom: 1px solid var(--dc-border-soft);
}
.rdp-set-row {
  display: flex; align-items: center; justify-content: space-between; gap: 10px;
  min-height: 32px; font-size: 12px; color: var(--dc-text-mid);
}
.rdp-set-row > .rdp-set-label { flex: 1 1 auto; min-width: 0; overflow: visible; text-overflow: clip; white-space: normal; }
.rdp-set-label { display: inline-flex; align-items: center; gap: 4px; min-width: 0; }
.rdp-set-text { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.rdp-set-row :deep(.rdp-q-ic) { font-size: 13px; color: var(--dc-text-dim); cursor: help; opacity: .85; flex-shrink: 0; transition: color .15s, opacity .15s; }
.rdp-set-row:hover :deep(.rdp-q-ic) { color: var(--dc-primary); opacity: 1; }
.rdp-set-row.is-block { flex-direction: column; align-items: stretch; gap: 6px; padding: 8px 0 6px; min-height: 0; }
.rdp-set-row.is-block > .rdp-set-label { flex: none; }
.rdp-set-row :deep(.el-input-number) { width: 96px; }
.rdp-seg { display: flex; border: 1px solid var(--dc-border); border-radius: 7px; overflow: hidden; background: var(--dc-bg-card); }
.rdp-seg-btn {
  flex: 1; height: 26px; padding: 0 6px; border: none; background: transparent;
  color: var(--dc-text-dim); font-family: inherit; font-size: 11.5px; cursor: pointer; white-space: nowrap;
  transition: background .15s, color .15s;
}
.rdp-seg-btn + .rdp-seg-btn { border-left: 1px solid var(--dc-border); }
.rdp-seg-btn:hover { color: var(--dc-primary); }
.rdp-seg-btn.active { background: var(--dc-primary-wash); color: var(--dc-primary); font-weight: 600; }
.rdp-notice {
  display: flex; align-items: flex-start; gap: 8px; margin-bottom: 12px; padding: 9px 12px;
  border: 1px solid var(--dc-primary-light); border-radius: 8px; background: var(--dc-primary-wash);
  color: var(--dc-text-mid); font-size: 12px;
}
.rdp-notice.is-err { border-color: rgba(255, 97, 97, .4); background: rgba(255, 97, 97, .08); color: var(--dc-danger); }
.rdp-notice > .el-icon { margin-top: 2px; flex-shrink: 0; }
.rdp-notice pre { flex: 1; margin: 0; white-space: pre-wrap; word-break: break-word; font: inherit; line-height: 1.55; }
.rdp-notice-close { border: none; background: transparent; color: inherit; cursor: pointer; padding: 1px; opacity: .7; }
.rdp-notice-close:hover { opacity: 1; }

/* CredSSP 诊断弹窗 */
:global(.credssp-dialog) {
  border-radius: 14px; border: 1px solid var(--dc-border); overflow: hidden;
  background: var(--dc-bg-card); box-shadow: 0 18px 48px rgba(0, 0, 0, .35);
}
/* 保留 Element 自带的关闭 ✕：header 不占高度，按钮定位到弹窗右上角 */
:global(.credssp-dialog .el-dialog__header) {
  padding: 0 !important; margin: 0; height: 0; min-height: 0; overflow: visible;
}
:global(.credssp-dialog .el-dialog__headerbtn) {
  top: 14px; right: 14px; width: 28px; height: 28px;
  display: inline-flex; align-items: center; justify-content: center;
  border-radius: 8px; transition: background-color .15s ease;
}
:global(.credssp-dialog .el-dialog__headerbtn .el-dialog__close) {
  font-size: 16px; color: var(--dc-text-dim); transition: color .15s ease;
}
:global(.credssp-dialog .el-dialog__headerbtn:hover) { background: var(--dc-bg-hover); }
:global(.credssp-dialog .el-dialog__headerbtn:hover .el-dialog__close) { color: var(--dc-text-strong); }
:global(.credssp-dialog .el-dialog__body) { padding: 20px 22px 10px; }
:global(.credssp-dialog .el-dialog__footer) { padding: 0 22px 18px; }
.credssp-hero { display: flex; align-items: center; gap: 12px; padding-right: 24px; }
.credssp-hero-ic {
  width: 42px; height: 42px; border-radius: 12px; flex-shrink: 0;
  display: inline-flex; align-items: center; justify-content: center; font-size: 22px;
  color: var(--dc-warning); background: linear-gradient(135deg, rgba(245, 158, 11, .24), rgba(239, 68, 68, .16));
  border: 1px solid rgba(245, 158, 11, .35);
}
.credssp-hero-text { min-width: 0; }
.credssp-title { font-size: 15px; font-weight: 700; color: var(--dc-text-strong); line-height: 1.35; }
.credssp-info {
  margin-top: 14px; border-radius: 10px; overflow: hidden;
  border: 1px solid var(--dc-border-soft); background: var(--dc-bg-input);
}
.credssp-fact {
  display: grid; grid-template-columns: 76px minmax(0, 1fr); align-items: baseline; gap: 10px;
  padding: 7px 12px; font-size: 12px; line-height: 1.5;
}
.credssp-fact + .credssp-fact { border-top: 1px solid var(--dc-border-soft); }
.credssp-fact-k { color: var(--dc-text-dim); }
.credssp-fact-v { min-width: 0; color: var(--dc-text-strong); font-weight: 500; word-break: break-all; }
/* 原因 / 影响：与元信息同卡，换底色成组展示，不再散落在标题与按钮之间 */
.credssp-info-note {
  padding: 9px 12px 10px; border-top: 1px solid var(--dc-border-soft);
  background: var(--dc-bg-soft);
}
.credssp-note-row {
  display: grid; grid-template-columns: 76px minmax(0, 1fr); align-items: baseline; gap: 10px;
}
.credssp-note-row + .credssp-note-row { margin-top: 5px; }
.credssp-note-k { font-size: 12px; font-weight: 600; color: var(--dc-warning); }
.credssp-note-v { min-width: 0; font-size: 12px; line-height: 1.6; color: var(--dc-text-mid); word-break: break-word; }
.credssp-fix {
  margin-top: 12px; padding: 11px 12px 12px; border-radius: 10px;
  border: 1px solid var(--dc-border-soft); background: var(--dc-bg-input);
}
.credssp-fix-title { font-size: 11.5px; font-weight: 600; color: var(--dc-text-dim); }
.credssp-fix-row { display: flex; align-items: flex-start; gap: 8px; margin-top: 8px; font-size: 12px; line-height: 1.55; }
.credssp-tag {
  flex: none; margin-top: 1px; padding: 0 6px; border-radius: 5px;
  font-size: 11px; line-height: 18px; font-weight: 600; white-space: nowrap;
}
.credssp-tag.is-rec { color: var(--dc-success); background: var(--dc-success-wash); }
.credssp-tag.is-temp { color: var(--dc-warning); background: var(--dc-warning-wash); }
.credssp-fix-text { min-width: 0; color: var(--dc-text-mid); }
.credssp-cmd-box {
  margin-top: 9px; padding: 8px 10px 10px; border-radius: 8px;
  border: 1px solid rgba(245, 158, 11, .28); background: rgba(245, 158, 11, .06);
}
.credssp-cmd-head { display: flex; align-items: center; justify-content: space-between; gap: 10px; margin-bottom: 6px; font-size: 11.5px; color: var(--dc-text-dim); }
.credssp-cmd {
  display: block; padding: 8px 10px; border-radius: 7px; background: var(--dc-bg-card);
  color: var(--dc-text-strong); font-family: ui-monospace, SFMono-Regular, Consolas, monospace;
  font-size: 11.5px; line-height: 1.6; word-break: break-all;
}
.credssp-detail {
  margin: 14px 0 0; padding: 12px 14px; max-height: 190px; overflow: auto;
  white-space: pre-wrap; word-break: break-word; font-family: inherit; font-size: 12px;
  line-height: 1.65; color: var(--dc-text-mid); background: var(--dc-bg-input);
  border: 1px solid var(--dc-border-soft); border-radius: 10px;
}
.credssp-foot { display: flex; justify-content: flex-end; gap: 8px; }
</style>
