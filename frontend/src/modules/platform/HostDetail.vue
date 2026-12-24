<template>
  <section ref="rootEl" class="host-detail">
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
              <b>{{ cpuPercent === null ? '--' : cpuPercent + '%' }}</b>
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
              <b>{{ memPercent }}%</b>
            </div>
            <div class="bar"><i :style="{ width: memPercent + '%' }" :class="{ warn: memPercent >= 85 }"></i></div>
            <div class="ov-facts">
              <div class="ov-fact"><span>{{ $t('plat.ops.used') }}</span><b>{{ formatBytes(overview.memUsed) }}</b></div>
              <div class="ov-fact"><span>{{ $t('plat.ops.total') }}</span><b>{{ formatBytes(overview.memTotal) }}</b></div>
              <div class="ov-fact"><span>{{ $t('plat.ops.avail') }}</span><b>{{ formatBytes(overview.memAvail) }}</b></div>
              <div v-if="overview.swapTotal" class="ov-fact">
                <span>{{ $t('plat.ops.swap') }}</span>
                <b>{{ formatBytes(overview.swapUsed) }} / {{ formatBytes(overview.swapTotal) }} · {{ swapPercent }}%</b>
              </div>
            </div>
          </div>
          <div class="ov-card">
            <div class="ov-card-head">
              <span>{{ $t('plat.ops.disk') }}</span>
              <b>{{ diskPercent }}%</b>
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
        <div class="ov-trends">
          <div class="ov-card ov-trend-card">
            <div class="ov-card-head">
              <span>{{ $t('plat.ops.trend.cpu') }}</span>
              <b>{{ trendPctText('cpu') }}</b>
            </div>
            <div class="trend-chart" role="img" :aria-label="$t('plat.ops.trend.cpu')">
              <svg class="trend-svg" viewBox="0 0 100 100" preserveAspectRatio="none" aria-hidden="true">
                <polygon class="trend-area is-cpu" :points="trendAreaPoints('cpu')" />
                <polyline class="trend-line is-cpu" :points="trendLinePoints('cpu')" />
              </svg>
              <div class="trend-hits">
                <span v-for="(pt, i) in trendPoints" :key="'c' + i" class="trend-hit" :title="trendTip(pt, 'cpu')"></span>
              </div>
            </div>
            <div class="ov-card-foot">{{ trendSummary('cpu') }}</div>
          </div>
          <div class="ov-card ov-trend-card">
            <div class="ov-card-head">
              <span>{{ $t('plat.ops.trend.mem') }}</span>
              <b>{{ trendPctText('mem') }}</b>
            </div>
            <div class="trend-chart" role="img" :aria-label="$t('plat.ops.trend.mem')">
              <svg class="trend-svg" viewBox="0 0 100 100" preserveAspectRatio="none" aria-hidden="true">
                <polygon class="trend-area is-mem" :points="trendAreaPoints('mem')" />
                <polyline class="trend-line is-mem" :points="trendLinePoints('mem')" />
              </svg>
              <div class="trend-hits">
                <span v-for="(pt, i) in trendPoints" :key="'m' + i" class="trend-hit" :title="trendTip(pt, 'mem')"></span>
              </div>
            </div>
            <div class="ov-card-foot">{{ trendSummary('mem') }}</div>
          </div>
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
            <b class="disk-pct">{{ d.usePct || '-' }}</b>
          </div>
        </div>
      </template>
    </div>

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
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { Terminal } from '@xterm/xterm'
import { FitAddon } from '@xterm/addon-fit'
import '@xterm/xterm/css/xterm.css'
import { ElMessage, ElMessageBox } from 'element-plus'
import {
  Monitor, Connection, Cpu, SetUp, Tickets, Edit, Delete, Loading, Warning, Refresh,
  Document, Folder, FolderAdd, Upload, Download, Close,
  ArrowUp, ArrowDown, EditPen, Search, VideoPlay, CopyDocument
} from '@element-plus/icons-vue'
import AiMark from '../../common/AiMark.vue'
import AiUsageNote from '../../common/AiUsageNote.vue'
import { renderMarkdown } from '../../utils/markdown'
import { t } from '../../utils/i18n'
import { opsTerminalPrefs, opsTerminalTheme, opsTerminalFontStack } from '../../utils/opsTerminal'
import { errMsg } from '../../utils/errMsg'
import {
  getOpsOverview, getOpsTrend, listOpsRuns, deleteOpsRun, clearOpsRuns, execOpsHost, completeOpsHost,
  listOpsProcesses, killOpsProcess, listOpsServices, opsServiceAction,
  listOpsPorts, getOpsLogs, listOpsFiles, readOpsFile, writeOpsFile, uploadOpsFile,
  downloadOpsFile, makeOpsDir, renameOpsFile, deleteOpsFile
} from '../../api/ops'

const props = defineProps({
  host: { type: Object, required: true }
})
// 终端连接状态上报给宿主 tab 栏：已连接=绿点，未连接=灰点
const emit = defineEmits(['term-status'])

const tabs = [
  { id: 'overview', label: 'plat.ops.tab.overview', icon: Monitor },
  { id: 'terminal', label: 'plat.ops.tab.terminal', icon: Document },
  { id: 'files', label: 'plat.ops.tab.files', icon: Folder },
  { id: 'processes', label: 'plat.ops.tab.processes', icon: Cpu },
  { id: 'services', label: 'plat.ops.tab.services', icon: SetUp },
  { id: 'ports', label: 'plat.ops.tab.ports', icon: Connection },
  { id: 'logs', label: 'plat.ops.tab.logs', icon: Tickets },
  { id: 'runs', label: 'plat.ops.tab.runs', icon: null }
]
const svcActions = ['start', 'stop', 'restart', 'enable', 'disable']
const tab = ref('overview')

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
const LIVE_INTERVAL = 5000
const memPercent = computed(() => {
  const o = overview.value
  if (!o?.memTotal) return 0
  return Math.min(100, Math.round((o.memUsed / o.memTotal) * 100))
})
const swapPercent = computed(() => {
  const o = overview.value
  if (!o?.swapTotal) return 0
  return Math.min(100, Math.round((o.swapUsed / o.swapTotal) * 100))
})
const diskPercent = computed(() => {
  const o = overview.value
  if (!o?.diskTotal) return 0
  return Math.min(100, Math.round((o.diskUsed / o.diskTotal) * 100))
})
const cpuPercent = computed(() => {
  const o = overview.value
  if (o?.cpuPercent === null || o?.cpuPercent === undefined) return null
  return Math.max(0, Math.min(100, Math.round(Number(o.cpuPercent) || 0)))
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
  if (trendTimer) return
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
  if (!hostId || overviewFetching.value) return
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

const closePty = () => {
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
  tab.value = 'overview'
  loadOverview()
  loadRuns()
  startTrendSampling()
}

// 供父级页签右键「重新连接」调用：切到终端页签并重建一条全新的 PTY 连接（不复用旧会话）
const reconnect = () => { switchTab('terminal', { fresh: true }) }
defineExpose({ reconnect, switchTab })

watch(() => props.host?.id, (id, old) => { if (id && id !== old) resetForHost() })
onMounted(() => { loadOverview(); loadRuns(); startTrendSampling() })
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
</style>
