<template>
  <el-dialog
    v-model="visible"
    width="min(1200px, 96vw)"
    :close-on-click-modal="true"
    align-center
    class="settings-dialog"
    destroy-on-close
  >
    <template #header>
      <div class="dlg-title">
        <span class="dlg-title-ic"><NavIcon name="settings" size="16" /></span>
        <span>{{ $t('settings.title') }}</span>
      </div>
    </template>
    <div class="settings-body">
      <!-- 左侧 Tab 导航：按「全局 / 服务器 / 数据库」分组 -->
      <div class="settings-tabs">
        <div
          v-for="g in tabGroups"
          :key="g.key"
          class="tabs-group"
          :class="{ 'tabs-group-end': !g.i18nKey }"
        >
          <div v-if="g.i18nKey" class="tabs-group-label">{{ $t(g.i18nKey) }}</div>
          <div
            v-for="tab in g.tabs"
            :key="tab.key"
            class="settings-tab"
            :class="{ active: activeTab === tab.key }"
            @click="activeTab = tab.key"
          >
            <component :is="tab.icon" class="tab-icon" />
            <!-- 页签文案走字典：写死中文的话切英文时这一列整条不会变 -->
            <span class="tab-label">{{ $t(tab.i18nKey) }}</span>
          </div>
        </div>
      </div>

      <!-- 右侧内容区 -->
      <div class="settings-content">
        <!-- 0. 通用（界面语言） -->
        <div v-show="activeTab === 'general'" class="settings-panel">
          <div class="panel-title">{{ $t('settings.language.title') }}</div>
          <div class="panel-desc">{{ $t('settings.language.desc') }}</div>

          <!-- 语言名**故意不翻译**：每个选项用它自己的语言写自己
               （简体中文 / English），否则切到英文后中文选项也跟着变，
               不懂当前语言的人反而找不到自己要选哪个。 -->
          <div class="theme-options">
            <div
              v-for="opt in localeOptions"
              :key="opt.code"
              class="theme-opt"
              :class="{ active: locale === opt.code }"
              @click="setLocale(opt.code)"
            >
              <div class="theme-opt-info">
                <div class="theme-opt-name">{{ opt.label }}</div>
                <div class="theme-opt-desc">{{ opt.enLabel }}</div>
              </div>
              <el-icon v-if="locale === opt.code" class="theme-opt-check"><CircleCheck /></el-icon>
            </div>
          </div>

          <div class="theme-hint">
            <el-icon :size="13"><InfoFilled /></el-icon>{{ $t('settings.language.partialHint') }}
          </div>

          <!-- 主题：原独立页签，并进「通用」并紧跟界面语言（两者最相关）—— 用户要求放在语言下面 -->
          <div class="panel-title topmenu-title">{{ $t('settings.theme.title') }}</div>
          <div class="panel-desc">{{ $t('settings.theme.desc') }}</div>

          <div class="theme-options">
            <div
              v-for="opt in themeOptions"
              :key="opt.mode"
              class="theme-opt"
              :class="{ active: themeForm.mode === opt.mode }"
              @click="setThemeMode(opt.mode)"
            >
              <div class="theme-prev" :class="'prev-' + opt.mode">
                <span class="pv-sidebar"></span>
                <span class="pv-main">
                  <span class="pv-line"></span>
                  <span class="pv-line short"></span>
                  <span class="pv-line"></span>
                  <span class="pv-ctl"></span>
                </span>
              </div>
              <div class="theme-opt-info">
                <div class="theme-opt-name">{{ $t(opt.i18nKey) }}</div>
                <div class="theme-opt-desc">{{ $t(opt.descKey) }}</div>
              </div>
              <el-icon v-if="themeForm.mode === opt.mode" class="theme-opt-check"><CircleCheck /></el-icon>
            </div>
          </div>

          <div v-if="themeForm.mode === 'system'" class="theme-hint">
            <el-icon :size="13"><Timer /></el-icon>{{ $t('settings.theme.followHint', { mode: systemModeText }) }}
          </div>

        </div>

        <!-- 数据库 → 界面尺寸：工作区相关字号（改完立即生效，写 :root 的 CSS 变量，见 utils/appearance.js） -->
        <div v-show="activeTab === 'appearance'" class="settings-panel">
          <div class="panel-title">{{ $t('settings.appearance.title') }}</div>
          <div class="panel-desc">{{ $t('settings.appearance.desc') }}</div>
          <!-- 标签宽度**按内容自适应**（不再固定 200px）：固定宽度下短标签会跟右侧的输入框隔出一大段空白。
               auto 让每行的控件紧贴标签；标签仍是右对齐（EP 默认），长标签由 nowrap 保证不折行。 -->
          <el-form label-width="auto" class="appearance-form" @submit.prevent>
            <el-form-item :label="$t('settings.appearance.navFont')">
              <el-input-number v-model="appearance.navFontSize" :min="12" :max="18" :step="1" @change="onAppearanceChange" />
              <span style="margin-left:8px;font-size:13px;color:var(--dc-text-dim)">px</span>
            </el-form-item>
            <el-form-item :label="$t('settings.appearance.navIcon')">
              <el-input-number v-model="appearance.navIconSize" :min="12" :max="22" :step="1" @change="onAppearanceChange" />
              <span style="margin-left:8px;font-size:13px;color:var(--dc-text-dim)">px</span>
            </el-form-item>
            <el-form-item :label="$t('settings.appearance.treeFont')">
              <el-input-number v-model="appearance.treeFontSize" :min="12" :max="18" :step="1" @change="onAppearanceChange" />
              <span style="margin-left:8px;font-size:13px;color:var(--dc-text-dim)">px</span>
            </el-form-item>
            <el-form-item :label="$t('settings.appearance.homeFont')">
              <el-input-number v-model="appearance.homeFontSize" :min="11" :max="18" :step="1" @change="onAppearanceChange" />
              <span style="margin-left:8px;font-size:13px;color:var(--dc-text-dim)">px</span>
            </el-form-item>
            <el-form-item :label="$t('settings.appearance.dialogFont')">
              <el-input-number v-model="appearance.dialogFontSize" :min="12" :max="20" :step="1" @change="onAppearanceChange" />
              <span style="margin-left:8px;font-size:13px;color:var(--dc-text-dim)">px</span>
            </el-form-item>
            <el-form-item :label="$t('settings.appearance.dataFont')">
              <el-input-number v-model="appearance.dataFontSize" :min="11" :max="18" :step="1" @change="onAppearanceChange" />
              <span style="margin-left:8px;font-size:13px;color:var(--dc-text-dim)">px</span>
            </el-form-item>
            <el-form-item :label="$t('settings.appearance.toastFont')">
              <el-input-number v-model="appearance.toastFontSize" :min="12" :max="18" :step="1" @change="onAppearanceChange" />
              <span style="margin-left:8px;font-size:13px;color:var(--dc-text-dim)">px</span>
            </el-form-item>
            <!-- 工作区页签（脚本 1 × 那一排）的字号 -->
            <el-form-item :label="$t('settings.appearance.tabFont')">
              <el-input-number v-model="appearance.tabFontSize" :min="12" :max="18" :step="1" @change="onAppearanceChange" />
              <span style="margin-left:8px;font-size:13px;color:var(--dc-text-dim)">px</span>
            </el-form-item>
          </el-form>

          <div class="actions">
            <el-button @click="resetAppearance">{{ $t('settings.editor.reset') }}</el-button>
          </div>
        </div>

        <!-- 数据库 → 右侧工具栏：数据库工作区右侧竖栏显示哪些功能入口、顺序（持久化到 dbmind.db） -->
        <div v-show="activeTab === 'toolbar'" class="settings-panel">
          <div class="panel-title">{{ $t('settings.topMenu.title') }}</div>
          <div class="panel-desc">{{ $t('settings.topMenu.desc') }}</div>
          <div class="topmenu-editor">
            <div class="topmenu-row" v-for="(mi, i) in topMenuAll" :key="mi.id">
              <el-checkbox :model-value="!topMenuCfg.hidden.includes(mi.id)" @change="toggleTopMenu(mi.id)" />
              <span class="topmenu-label">
                <el-icon class="topmenu-ic"><component :is="mi.icon" /></el-icon>{{ mi.label() }}
              </span>
              <span class="topmenu-ops">
                <el-button size="small" text :disabled="i === 0" @click="moveTopMenu(i, -1)"><el-icon><ArrowUp /></el-icon></el-button>
                <el-button size="small" text :disabled="i === topMenuAll.length - 1" @click="moveTopMenu(i, 1)"><el-icon><ArrowDown /></el-icon></el-button>
              </span>
            </div>
          </div>
        </div>

        <!-- 数据库 → 消息提示：提示弹出偏好（改动即时生效） -->
        <div v-show="activeTab === 'notify'" class="settings-panel">
          <div class="panel-title">{{ $t('settings.notify.title') }}</div>
          <div class="panel-desc">{{ $t('settings.notify.desc') }}</div>

          <el-form label-width="110px" label-position="left" class="ai-form">
            <el-form-item :label="$t('settings.notify.group')">
              <div class="checkbox-group">
                <el-checkbox v-model="notifyForm.success">{{ $t('settings.notify.onSuccess') }}</el-checkbox>
                <el-checkbox v-model="notifyForm.autoClose">{{ $t('settings.notify.autoClose') }}</el-checkbox>
              </div>
            </el-form-item>
          </el-form>
        </div>

        <!-- 0.4 服务器 → 终端外观（配色/字体/光标/回滚，含实时预览） -->
        <div v-show="activeTab === 'serverTerm'" class="settings-panel">
          <div class="panel-title">{{ $t('settings.server.termSection') }}</div>
          <div class="panel-desc">{{ $t('settings.server.termDesc') }}</div>
          <div class="srv-term-layout">
            <el-form label-width="118px" label-position="left" class="ai-form srv-form">
              <el-form-item :label="$t('settings.server.termTheme')">
                <el-select v-model="terminalForm.theme" style="width:150px">
                  <el-option value="dark" :label="$t('settings.server.termThemeDark')" />
                  <el-option value="light" :label="$t('settings.server.termThemeLight')" />
                </el-select>
              </el-form-item>
              <el-form-item :label="$t('settings.server.termFont')">
                <el-select v-model="terminalForm.fontFamily" filterable allow-create default-first-option clearable
                           :placeholder="$t('settings.server.termFontSystem')" style="width:220px">
                  <el-option value="" :label="$t('settings.server.termFontSystem')" />
                  <el-option v-for="f in terminalFontOptions" :key="f" :value="f" :label="f" />
                </el-select>
                <div class="form-tip">{{ $t('settings.server.termFontTip') }}</div>
              </el-form-item>
              <el-form-item :label="$t('settings.server.termFontSize')">
                <el-input-number v-model="terminalForm.fontSize" :min="12" :max="22" :step="1" />
                <span class="srv-unit">px</span>
              </el-form-item>
              <el-form-item :label="$t('settings.server.termLineHeight')">
                <el-input-number v-model="terminalForm.lineHeight" :min="1" :max="2" :step="0.05" :precision="2" />
                <div class="form-tip">{{ $t('settings.server.termLineHeightTip') }}</div>
              </el-form-item>
              <el-form-item :label="$t('settings.server.termCursorStyle')">
                <el-select v-model="terminalForm.cursorStyle" style="width:150px">
                  <el-option value="block" :label="$t('settings.server.cursorBlock')" />
                  <el-option value="underline" :label="$t('settings.server.cursorUnderline')" />
                  <el-option value="bar" :label="$t('settings.server.cursorBar')" />
                </el-select>
              </el-form-item>
              <el-form-item :label="$t('settings.server.termCursorBlink')">
                <el-switch v-model="terminalForm.cursorBlink" />
              </el-form-item>
              <el-form-item :label="$t('settings.server.termScrollback')">
                <el-input-number v-model="terminalForm.scrollback" :min="500" :max="50000" :step="500" />
                <span class="srv-unit">{{ $t('settings.server.linesUnit') }}</span>
                <div class="form-tip">{{ $t('settings.server.termScrollbackTip') }}</div>
              </el-form-item>
              <el-form-item :label="$t('settings.server.termScrollbar')">
                <el-switch v-model="terminalForm.showScrollbar" />
                <div class="form-tip">{{ $t('settings.server.termScrollbarTip') }}</div>
              </el-form-item>
            </el-form>

            <div class="srv-term-side">
              <div class="srv-preview-label">{{ $t('settings.server.termPreviewTitle') }}</div>
              <div class="srv-preview" :style="terminalPreviewStyle">
                <div class="srv-preview-line">
                  <span class="srv-preview-prompt">root@dbmind:~#</span> {{ $t('settings.server.previewPrompt') }}
                </div>
                <div class="srv-preview-line srv-preview-dim">{{ $t('settings.server.previewOut') }}</div>
                <div class="srv-preview-line">
                  <span class="srv-preview-prompt">root@dbmind:~#</span><span
                    class="srv-preview-cursor"
                    :class="['cur-' + terminalForm.cursorStyle, { blink: terminalForm.cursorBlink }]"
                    :style="{ background: terminalCursorColor }"
                  ></span>
                </div>
              </div>
            </div>
          </div>

          <div class="actions">
            <el-button @click="resetTerminalPrefs">{{ $t('settings.editor.reset') }}</el-button>
          </div>
        </div>

        <!-- 0.4.1 服务器 → 终端交互（鼠标与复制粘贴） -->
        <div v-show="activeTab === 'serverInteract'" class="settings-panel">
          <div class="panel-title">{{ $t('settings.server.termInteract') }}</div>
          <div class="panel-desc">{{ $t('settings.server.interactDesc') }}</div>
          <el-form label-width="150px" label-position="left" class="ai-form srv-form">
            <el-form-item :label="$t('settings.server.copyOnSelect')">
              <el-switch v-model="terminalForm.copyOnSelect" />
              <div class="form-tip">{{ $t('settings.server.copyOnSelectTip') }}</div>
            </el-form-item>
            <el-form-item :label="$t('settings.server.rightClickPaste')">
              <el-switch v-model="terminalForm.rightClickPaste" />
              <div class="form-tip">{{ $t('settings.server.rightClickPasteTip') }}</div>
            </el-form-item>
            <el-form-item :label="$t('settings.server.trimOnCopy')">
              <el-switch v-model="terminalForm.trimOnCopy" />
              <div class="form-tip">{{ $t('settings.server.trimOnCopyTip') }}</div>
            </el-form-item>
            <el-form-item :label="$t('settings.server.confirmPaste')">
              <el-switch v-model="terminalForm.confirmMultiLinePaste" />
              <div class="form-tip">{{ $t('settings.server.confirmPasteTip') }}</div>
            </el-form-item>
          </el-form>
        </div>

        <!-- 0.4.2 服务器 → 文件与日志（只影响服务器工作区里的远程文件编辑器与日志查看器） -->
        <div v-show="activeTab === 'serverFiles'" class="settings-panel">
          <div class="panel-title">{{ $t('settings.server.fileLogTitle') }}</div>
          <div class="panel-desc">{{ $t('settings.server.filesDesc') }}</div>
          <el-form label-width="150px" label-position="left" class="ai-form srv-form">
            <el-form-item :label="$t('settings.server.editorFont')">
              <el-input-number v-model="terminalForm.editorFontSize" :min="11" :max="18" :step="0.5" :precision="1" />
              <span class="srv-unit">px</span>
              <div class="form-tip">{{ $t('settings.server.editorFontTip') }}</div>
            </el-form-item>
            <el-form-item :label="$t('settings.server.logFont')">
              <el-input-number v-model="terminalForm.logFontSize" :min="11" :max="18" :step="0.5" :precision="1" />
              <span class="srv-unit">px</span>
              <div class="form-tip">{{ $t('settings.server.logFontTip') }}</div>
            </el-form-item>
          </el-form>
        </div>

        <!-- 0.5 安全与会话（后端 app_settings：改安全开关与会话上限都会即时生效） -->
        <div v-show="activeTab === 'safety'" class="settings-panel">
          <div class="panel-title">{{ $t('settings.safety.title') }}</div>
          <div class="panel-desc">{{ $t('settings.safety.desc') }}</div>

          <el-form label-width="130px" label-position="left" class="ai-form">
            <el-form-item :label="$t('settings.safety.protectProduction')">
              <!-- 生产保护 = 全局禁止一切写操作，比「只读连接」（连接级，树上挂徽标）更狠一档 -->
              <el-switch v-model="safetyForm.protectProduction" />
              <div class="form-tip">{{ $t('settings.safety.protectProductionTip') }}</div>
            </el-form-item>
            <el-form-item :label="$t('settings.safety.aiWrite')">
              <el-switch v-model="safetyForm.aiWriteEnabled" />
              <div class="form-tip">{{ $t('settings.safety.aiWriteTip') }}</div>
            </el-form-item>
            <!-- AI 月度预算：这是「管得住」的那一半。以前只有 /api/ai/usage 报数字，
                 调用链上没人读它，超了照样全量烧。0 = 不限。 -->
            <el-form-item :label="$t('settings.safety.aiBudget')">
              <el-input-number v-model="safetyForm.monthlyTokens" :min="0" :step="100000"
                               controls-position="right" style="width:180px" />
              <span style="margin-left:8px">{{ $t('settings.safety.aiBudgetUnit') }}</span>
              <div class="form-tip">{{ $t('settings.safety.aiBudgetTip') }}</div>
            </el-form-item>
            <el-form-item :label="$t('settings.safety.aiBudgetOver')">
              <el-switch v-model="safetyForm.budgetDowngrade"
                         :active-text="$t('settings.safety.budgetDowngrade')"
                         :inactive-text="$t('settings.safety.budgetBlock')" />
              <div class="form-tip">{{ $t('settings.safety.aiBudgetOverTip') }}</div>
            </el-form-item>
            <el-form-item v-if="safetyForm.budgetDowngrade" :label="$t('settings.safety.cheapModel')">
              <el-select v-model="safetyForm.cheapModel" clearable filterable allow-create default-first-option
                         :placeholder="$t('settings.safety.cheapModelPh')" style="width:260px">
                <el-option v-for="m in (form.models || [])" :key="m.id" :value="m.id" :label="m.name || m.model || m.id" />
              </el-select>
              <div class="form-tip">{{ $t('settings.safety.cheapModelTip') }}</div>
            </el-form-item>
            <!-- 安全确认（写语句执行前二次确认）：从「查询」页签迁来 —— 它是安全属性。
                 状态仍在 queryForm（localStorage dbmind_query），改动即时持久化。
                 文案要点名**全部写语句**（不只是 DELETE/DROP），并说清弹窗内容口径 -->
            <el-form-item :label="$t('settings.query.confirmDanger')">
              <el-checkbox v-model="queryForm.confirmDanger">
                {{ $t('settings.query.confirmDangerLabel') }}
              </el-checkbox>
              <div class="form-tip">{{ $t('settings.query.confirmDangerTip') }}</div>
            </el-form-item>
            <el-form-item :label="$t('settings.safety.maxSessions')">
              <!-- 数字输入不进词典：任何语言下都是同一个数字 -->
              <el-input-number v-model="safetyForm.maxSessions" :min="0" :max="128" style="width:160px" />
              <div class="form-tip">{{ $t('settings.safety.maxSessionsTip') }}</div>
            </el-form-item>
            <el-form-item :label="$t('settings.safety.idleRecycle')">
              <el-input-number v-model="safetyForm.idleMinutes" :min="0" :max="1440" style="width:160px" />
              <div class="form-tip">{{ $t('settings.safety.idleRecycleTip') }}</div>
            </el-form-item>
            <el-form-item :label="$t('settings.safety.tunnelIdle')">
              <el-input-number v-model="safetyForm.tunnelIdleMinutes" :min="0" :max="1440" style="width:160px" />
              <div class="form-tip">{{ $t('settings.safety.tunnelIdleTip') }}</div>
            </el-form-item>
            <el-form-item :label="$t('settings.safety.blockDangerous')">
              <el-switch v-model="safetyForm.blockDangerous" />
              <div class="form-tip">{{ $t('settings.safety.blockDangerousTip') }}</div>
            </el-form-item>
            <el-form-item :label="$t('settings.safety.maxWriteRows')">
              <el-input-number v-model="safetyForm.maxWriteRows" :min="0" :max="10000000" :step="100" style="width:160px" />
              <div class="form-tip">{{ $t('settings.safety.maxWriteRowsTip') }}</div>
            </el-form-item>
            <el-form-item :label="$t('settings.safety.legacyTls')">
              <el-switch v-model="safetyForm.allowLegacyTls" />
              <div class="form-tip">{{ $t('settings.safety.legacyTlsTip') }}</div>
            </el-form-item>
          </el-form>

          <div class="actions">
            <el-button type="primary" :icon="Check" @click="saveSafety">{{ $t('settings.safety.save') }}</el-button>
            <el-button @click="resetSafety">{{ $t('settings.editor.reset') }}</el-button>
          </div>
        </div>

        <!-- 0.6 数据脱敏：只作用于「发给 AI 的内容」（样例行 + 智能体工具结果），库里的数据一点都不动 -->
        <div v-show="activeTab === 'mask'" class="settings-panel">
          <div class="panel-title">{{ $t('settings.mask.title') }}</div>
          <div class="panel-desc">{{ $t('settings.mask.desc') }}</div>

          <!-- 四个出口各自开关：一处规则、分别决定发到哪儿才打码（库里的数据永远不动） -->
          <div class="mask-head">
            <div v-for="chan in MASK_CHANNELS" :key="chan.key" class="mask-chan">
              <el-switch v-model="maskForm[chan.key]" />
              <span class="mask-chan-label">{{ $t(chan.label) }}</span>
              <span class="mask-chan-hint">{{ $t(chan.hint) }}</span>
            </div>
          </div>

          <!-- 配了规则却没开「AI 上下文」出口：最容易误解的一处 ——
               用户以为「配了脱敏就生效」，实际发给模型的样例仍是原值。
               只提示、不阻止保存（可能真的只想让表格/导出打码），一键就能打开。 -->
          <div v-if="maskRuleCount > 0 && !maskForm.llm" class="mask-warn">
            <el-icon class="mask-warn-ic"><WarningFilled /></el-icon>
            <span class="mask-warn-tx">{{ $t('settings.mask.llmOffWarn', { n: maskRuleCount }) }}</span>
            <el-button size="small" class="mask-warn-btn" @click="maskForm.llm = true">
              {{ $t('settings.mask.llmOffFix') }}
            </el-button>
          </div>

          <!-- AES 密钥：默认给一把，用户可改成自己的口令；同值同密文，拿它可解回原文 -->
          <div class="mask-key">
            <div class="mask-key-title">{{ $t('settings.mask.aesKey') }}</div>
            <div class="mask-key-row">
              <el-input
                v-model="maskAesKey"
                size="small"
                clearable
                class="mask-key-input"
                :placeholder="$t('settings.mask.aesKeyPh')"
              />
              <el-button size="small" :icon="DocumentCopy" @click="copyAesKey">
                {{ $t('settings.mask.aesKeyCopy') }}
              </el-button>
              <el-button size="small" :icon="Refresh" @click="randomAesKey">
                {{ $t('settings.mask.aesKeyRandom') }}
              </el-button>
            </div>
          </div>

          <!-- 规则按「连接 + 库」分组：同一个库的字段规则都在一组里，不用每条都重选一遍库 -->
          <div class="mask-list">
            <div v-for="(group, gi) in maskForm.groups" :key="group.uid" class="mask-group">
              <div class="mask-group-head">
                <!-- 连接用全项目统一的「分组 → 连接」选择器：跟 SQL 编辑器的连接下拉长得一模一样 -->
                <ConnectionSelect
                  v-model="group.connectionId"
                  class="mask-group-conn"
                  :connections="maskConnections"
                  :clearable="true"
                  :width-min="170"
                  :width-max="280"
                  :placeholder="$t('settings.mask.anyConn')"
                  @change="() => onGroupConnChange(group)"
                />
                <el-select
                  v-model="group.database"
                  size="small"
                  clearable
                  filterable
                  allow-create
                  default-first-option
                  class="mask-group-db"
                  :disabled="!group.connectionId"
                  :placeholder="$t('settings.mask.anyDb')"
                  @change="onGroupDbChange(group)"
                >
                  <template #prefix>
                    <el-icon class="mask-sel-icon"><Coin /></el-icon>
                  </template>
                  <el-option v-for="db in maskDbOptionsOf(group)" :key="db" :label="db" :value="db" />
                </el-select>
                <span class="mask-group-count">{{ $t('settings.mask.groupRules', { n: group.rules.length }) }}</span>
                <div class="mask-group-ops">
                  <el-button size="small" :icon="Plus" @click="addRuleToGroup(group)">
                    {{ $t('settings.mask.addRuleInGroup') }}
                  </el-button>
                  <el-button text type="danger" size="small" @click="removeMaskGroup(gi)">
                    {{ $t('settings.mask.removeGroup') }}
                  </el-button>
                </div>
              </div>
              <div class="mask-group-body">
                <div v-for="(rule, ri) in group.rules" :key="rule.uid" class="mask-rule-row">
                  <el-select
                    v-if="maskNeedsSchema(group)"
                    v-model="rule.schema"
                    size="small"
                    clearable
                    filterable
                    allow-create
                    default-first-option
                    class="c-schema"
                    :placeholder="$t('settings.mask.anySchema')"
                    @change="onMaskSchemaChange(group, rule)"
                  >
                    <template #prefix>
                      <el-icon class="mask-sel-icon"><Folder /></el-icon>
                    </template>
                    <el-option v-for="sc in maskSchemaOptionsOf(group)" :key="sc" :label="sc" :value="sc" />
                  </el-select>
                  <el-select
                    v-model="rule.table"
                    size="small"
                    clearable
                    filterable
                    allow-create
                    default-first-option
                    class="c-table"
                    :disabled="!group.database"
                    :placeholder="$t('settings.mask.anyTable')"
                    @change="onMaskTableChange(group, rule)"
                  >
                    <el-option v-for="tb in maskTableOptionsOf(group, rule)" :key="tb" :label="tb" :value="tb" />
                  </el-select>
                  <el-select
                    v-model="rule.column"
                    size="small"
                    filterable
                    allow-create
                    default-first-option
                    class="c-column"
                    :placeholder="$t('settings.mask.columnPh')"
                  >
                    <el-option v-for="col in maskColumnOptionsOf(group, rule)" :key="col" :label="col" :value="col" />
                  </el-select>
                  <el-select v-model="rule.method" size="small" class="c-method">
                    <el-option
                      v-for="m in MASK_METHODS"
                      :key="m"
                      :label="$t('settings.mask.method.' + m)"
                      :value="m"
                    />
                  </el-select>
                  <el-input
                    v-model="rule.note"
                    size="small"
                    clearable
                    class="c-note"
                    :placeholder="$t('settings.mask.notePh')"
                  />
                  <el-button text type="danger" :icon="Delete" @click="removeMaskRule(group, ri)" />
                </div>
                <div v-if="!group.rules.length" class="mask-group-empty">
                  <el-icon><Plus /></el-icon>
                  <span>{{ $t('settings.mask.emptyGroup') }}</span>
                </div>
              </div>
            </div>
            <div v-if="!maskForm.groups.length" class="mask-empty">
              <AiMark class="mask-empty-icon" />
              <span>{{ $t('settings.mask.empty') }}</span>
            </div>
          </div>

          <div class="actions mask-actions">
            <el-button :icon="Plus" @click="addMaskGroup">{{ $t('settings.mask.addGroup') }}</el-button>
            <el-button :icon="AiMark" @click="autoDetectMask">{{ $t('settings.mask.auto') }}</el-button>
            <el-button :icon="Plus" @click="maskWizardOpen = true">{{ $t('settings.mask.wizard') }}</el-button>
            <el-button :icon="Refresh" @click="loadMaskRules">{{ $t('settings.mask.reload') }}</el-button>
          </div>

          <!-- 发送前预览开关：与 AI 面板共用 app_settings ai.sendPreview -->
          <div class="mask-send-pref">
            <el-switch v-model="sendPreviewRequired" @change="onSendPrefChange" />
            <span>{{ $t('settings.mask.sendPreview') }}</span>
            <span class="mask-send-pref-hint">{{ $t('settings.mask.sendPreviewHint') }}</span>
          </div>

          <div class="actions">
            <el-button type="primary" :loading="maskSaving" @click="saveMask">{{ $t('settings.mask.save') }}</el-button>
            <span v-if="maskSaved" class="mask-saved">{{ $t('settings.mask.saved') }}</span>
          </div>

          <!-- 规则向导：选一个常见敏感字段模板，填范围即可生成规则 -->
          <el-dialog v-model="maskWizardOpen" :title="$t('settings.mask.wizardTitle')"
                     width="min(560px, 92vw)" append-to-body>
            <el-form label-width="110px" size="small">
              <el-form-item :label="$t('settings.mask.wizardTpl')">
                <el-select v-model="maskWizard.template" class="wiz-full">
                  <el-option v-for="tpl in MASK_TEMPLATES" :key="tpl.key" :label="$t(tpl.nameKey)" :value="tpl.key" />
                </el-select>
              </el-form-item>
              <el-form-item :label="$t('settings.mask.anyConn')">
                <ConnectionSelect v-model="maskWizard.connectionId" :connections="maskConnections"
                                  :clearable="true" :width-min="170" :width-max="280"
                                  :placeholder="$t('settings.mask.anyConn')" />
              </el-form-item>
              <el-form-item :label="$t('settings.mask.anyDb')">
                <el-input v-model="maskWizard.database" :placeholder="$t('settings.mask.anyDb')" />
              </el-form-item>
              <el-form-item :label="$t('settings.mask.anyTable')">
                <el-input v-model="maskWizard.table" :placeholder="$t('settings.mask.anyTable')" />
              </el-form-item>
              <el-form-item :label="$t('settings.mask.columnPh')">
                <el-input v-model="maskWizard.column" :placeholder="MASK_TEMPLATES.find(x => x.key === maskWizard.template)?.column || ''" />
              </el-form-item>
            </el-form>
            <template #footer>
              <el-button size="small" @click="maskWizardOpen = false">{{ $t('common.cancel') }}</el-button>
              <el-button size="small" type="primary" @click="applyMaskWizard">{{ $t('settings.mask.wizardAdd') }}</el-button>
            </template>
          </el-dialog>
        </div>

        <!-- 1. MCP 服务 -->
        <div v-show="activeTab === 'mcp'" class="settings-panel">
          <div class="panel-title">{{ $t('settings.mcp.title') }}</div>
          <div class="panel-desc">{{ $t('settings.mcp.desc') }}</div>

          <el-form label-width="150px" label-position="left" class="ai-form">
            <el-form-item :label="$t('settings.mcp.defaultConnection')">
              <!-- 与 SQL 编辑器 / 数据传输同一款「分组 → 连接」两级下拉：
                   连接多起来之后平铺在一个原生 el-select 里根本找不到（实测本机 34 条 +
                   一堆同名 host），分组 + 可筛选是必须的 -->
              <!-- size=default：组件默认是 small(24px)，本页其它控件是 32px，一行里会一大一小。
                   宽度跟着选中值走（长连接名 / 长库名不该被截成 "data_admin_…"） -->
              <ConnectionSelect
                v-model="mcpConnId"
                :connections="connOptions"
                size="default"
                :width-min="140"
                :width-max="320"
                :clearable="true"
                :filterable="true"
                :placeholder="$t('common.pleaseSelect')"
              />
              <div class="form-tip">{{ $t('settings.mcp.defaultConnectionTip') }}</div>
            </el-form-item>
            <!-- 默认库：连接的下一级。没有它，AI 遇到「连接没绑库」就只能先问一次
                 「你要哪个库」——MCP 壳那边虽然能自愈，但每次白跑一轮。
                 SQL Server / PG / Kingbase 还有「模式」这一层，同样要能选 —— 存成 `库.模式`。 -->
            <el-form-item :label="$t('settings.mcp.defaultDatabase')">
              <div class="mcp-scope-row">
                <el-select ref="mcpDbRef" v-model="mcpDbPick" class="mcp-db-sel"
                           clearable filterable allow-create default-first-option
                           :placeholder="$t('common.pleaseSelect')"
                           :loading="mcpDbLoading" :disabled="!mcpForm.defaultConnection">
                  <el-option v-for="d in mcpDbOptions" :key="d" :value="d" :label="d" />
                </el-select>
                <el-select ref="mcpSchemaRef" v-if="mcpNeedsSchema" v-model="mcpSchemaPick"
                           class="mcp-schema-sel" clearable filterable allow-create default-first-option
                           :placeholder="$t('common.pleaseSelect')"
                           :loading="mcpSchemaLoading" :disabled="!mcpDbPick">
                  <el-option v-for="s in mcpSchemaOptions" :key="s" :value="s" :label="s" />
                </el-select>
              </div>
              <div class="form-tip">{{ $t('settings.mcp.defaultDatabaseTip') }}</div>
            </el-form-item>
            <el-form-item :label="$t('settings.mcp.maxRows')">
              <el-input-number v-model="mcpForm.maxRows" :min="1" :max="100000" :step="500" style="width:160px" />
              <div class="form-tip">{{ $t('settings.mcp.maxRowsTip') }}</div>
            </el-form-item>
            <el-form-item :label="$t('settings.mcp.timeoutSecs')">
              <el-input-number v-model="mcpForm.timeoutSecs" :min="1" :max="600" style="width:160px" />
              <div class="form-tip">{{ $t('settings.mcp.timeoutSecsTip') }}</div>
            </el-form-item>
            <el-form-item :label="$t('settings.mcp.toolsStructure')">
              <el-switch v-model="mcpForm.toolsStructure" />
              <div class="form-tip">{{ $t('settings.mcp.toolsStructureTip') }}</div>
            </el-form-item>
            <el-form-item :label="$t('settings.mcp.toolsQuery')">
              <el-switch v-model="mcpForm.toolsQuery" />
              <div class="form-tip">{{ $t('settings.mcp.toolsQueryTip') }}</div>
            </el-form-item>
            <el-form-item :label="$t('settings.mcp.toolsHistory')">
              <el-switch v-model="mcpForm.toolsHistory" />
              <div class="form-tip">{{ $t('settings.mcp.toolsHistoryTip') }}</div>
            </el-form-item>
          </el-form>

          <div class="actions">
            <el-button type="primary" :icon="Check" @click="saveMcp">{{ $t('settings.mcp.save') }}</el-button>
            <el-button @click="resetMcp">{{ $t('settings.editor.reset') }}</el-button>
          </div>
        </div>

        <!-- 1. AI 服务 -->
        <div v-show="activeTab === 'ai'" class="settings-panel ai-settings">
          <div class="panel-title">{{ $t('settings.ai.title') }}</div>

          <!-- 页内拆成三个子页签（基础 / 模型服务 / 用量统计）。
               原来三段一路向下堆叠，用量统计得滚到最底才看得见 -->
          <div class="ai-subtabs" role="tablist">
            <button
              v-for="t in aiSubTabs"
              :key="t.key"
              type="button"
              role="tab"
              class="ai-subtab"
              :class="{ active: aiSubTab === t.key }"
              :aria-selected="aiSubTab === t.key"
              @click="aiSubTab = t.key"
            >{{ $t(t.i18nKey) }}</button>
          </div>

          <!-- 基础：三个总开关 -->
          <div v-show="aiSubTab === 'basic'" class="ai-subpane">
            <el-form label-width="96px" label-position="left" class="set-form">
              <el-form-item :label="$t('settings.ai.enabled')">
                <el-switch v-model="form.enabled" />
              </el-form-item>
              <el-form-item :label="$t('settings.ai.privacy')">
                <el-select v-model="form.privacyMode" style="width:220px">
                  <el-option value="allow" :label="$t('settings.ai.privacyAllow')" />
                  <el-option value="localOnly" :label="$t('settings.ai.privacyLocal')" />
                </el-select>
                <div class="form-tip">{{ $t('settings.ai.privacyTip') }}</div>
              </el-form-item>
              <el-form-item :label="$t('settings.ai.audit')">
                <el-switch v-model="form.auditEnabled" />
                <!-- 说明统一换行到第二行（与隐私模式等各行对齐）；tip-inline 的旧偏移已废弃 -->
                <div class="form-tip">{{ $t('settings.ai.auditTip') }}</div>
              </el-form-item>
              <el-form-item :label="$t('settings.ai.contextWindow')">
                <el-input-number
                  v-model="form.contextWindow"
                  :min="0"
                  :max="2000000"
                  :step="8192"
                  controls-position="right"
                  style="width:180px"
                />
                <div class="form-tip">{{ $t('settings.ai.contextWindowTip') }}</div>
              </el-form-item>
            </el-form>
          </div>

          <!-- 模型服务：一个模型一张「卡」，页签是卡头；字段两列排布，
               省掉一半纵向滚动（原来六个字段一路竖排，1920 高的屏也要滚两屏） -->
          <div v-show="aiSubTab === 'model'" class="ai-sub-hint">{{ $t('settings.ai.groupModelTip') }}</div>
          <div v-show="aiSubTab === 'model'" class="model-tabs-wrap">
            <el-tabs v-model="activeModelId" type="card" closable @tab-remove="removeModelById">
              <el-tab-pane
                v-for="(m, idx) in form.models"
                :key="m.id"
                :label="m.name || $t('settings.ai.modelFallbackName', { n: idx + 1 })"
                :name="m.id"
                closable
              >
                <!-- 标签列 112px：「最大生成 Token」在 96px 下会折成两行，
                     整行的基线就歪了 -->
                <!-- 统一两列网格：每行两个等宽字段，标签列要装下「最大 Token + 问号」不裁切 -->
                <el-form label-width="104px" label-position="left" class="set-form model-form">
                  <div class="form-row">
                    <el-form-item :label="$t('settings.ai.name')">
                      <el-input v-model="m.name" :placeholder="$t('settings.ai.namePlaceholder')" />
                    </el-form-item>
                    <el-form-item :label="$t('settings.ai.model')">
                      <el-input v-model="m.model" placeholder="deepseek-chat" />
                    </el-form-item>
                  </div>
                  <div class="form-row">
                    <el-form-item>
                      <template #label>
                        <span class="lbl-q">{{ $t('settings.ai.baseUrl') }}<q-hint :text="$t('settings.ai.baseUrlTip')" /></span>
                      </template>
                      <el-input v-model="m.baseUrl" placeholder="https://api.deepseek.com/v1" />
                    </el-form-item>
                    <el-form-item label="API Key">
                      <!-- 是否已配置由 placeholder 说明（「已配置，留空则不改」），不再占右侧宽度 -->
                      <el-input v-model="m.apiKey" type="password" show-password autocomplete="new-password"
                        :placeholder="m.hasKey ? $t('settings.ai.apiKeyPlaceholderSet') : $t('settings.ai.apiKeyPlaceholderNew')" />
                    </el-form-item>
                  </div>
                  <div class="form-row">
                    <el-form-item>
                      <template #label>
                        <span class="lbl-q">{{ $t('settings.ai.maxTokens') }}<q-hint :text="$t('settings.ai.maxTokensTip')" /></span>
                      </template>
                      <el-input-number v-model="m.maxTokens" :min="0" :max="200000" :step="1024"
                        controls-position="right" style="width:100%" />
                    </el-form-item>
                    <el-form-item>
                      <template #label>
                        <span class="lbl-q">{{ $t('settings.ai.temperature') }}<q-hint :text="$t('settings.ai.temperatureTip')" /></span>
                      </template>
                      <el-input-number v-model="m.temperature" :min="0" :max="2" :step="0.1"
                        controls-position="right" style="width:100%" />
                    </el-form-item>
                  </div>
                  <div class="form-row">
                    <el-form-item>
                      <template #label>
                        <span class="lbl-q">{{ $t('settings.ai.embedding') }}<q-hint :text="$t('settings.ai.embeddingTip')" /></span>
                      </template>
                      <el-switch v-model="m.embedding" />
                    </el-form-item>
                  </div>
                </el-form>
                <div class="presets">
                  <div class="preset-label">{{ $t('settings.ai.presetLabel') }}</div>
                  <div class="preset-btns">
                    <button v-for="p in presets" :key="p.name" type="button" class="preset-chip" @click="applyPreset(idx, p)">
                      <el-icon><Connection /></el-icon>{{ p.name }}
                    </button>
                  </div>
                </div>
              </el-tab-pane>
            </el-tabs>
            </div>

          <!-- 用量统计：每个指标都按模型列出来（调用 / 活跃天数 / 日均 / 三类 token），
               末尾一行合计。原来只有三个全局数字 + 一行"模型：次数 + token"，
               多模型时根本看不出谁在烧 token。 -->
          <div v-show="aiSubTab === 'usage'" class="usage-pane">
            <div class="usage-head">
              <span class="usage-title">{{ $t('settings.ai.byModel') }}</span>
              <span class="usage-note">{{ $t('settings.ai.byModelNote') }}</span>
              <span class="kb-count">{{ $t('settings.ai.usageRange', { n: usageRange }) }}</span>
            </div>

            <table v-if="usageRows.length" class="usage-table">
              <thead>
                <tr>
                  <th class="ut-model">{{ $t('settings.ai.colModel') }}</th>
                  <th>{{ $t('settings.ai.usageCalls') }}</th>
                  <th>{{ $t('settings.ai.usageDays') }}</th>
                  <th>{{ $t('settings.ai.usagePerDay') }}</th>
                  <th>{{ $t('settings.ai.colPrompt') }}</th>
                  <th>{{ $t('settings.ai.colCompletion') }}</th>
                  <th>{{ $t('settings.ai.colTotal') }}</th>
                </tr>
              </thead>
              <tbody>
                <tr v-for="m in usageRows" :key="m.model">
                  <!-- 主名称用**用户自己配的名字**（账本里存的是 API 模型串），
                       没改名/没配名字时两者相同，就只显示一行 -->
                  <td class="ut-model" :title="m.displayName">
                    <span class="ut-name">{{ m.displayName }}</span>
                    <span v-if="m.apiModel && m.apiModel !== m.displayName" class="ut-id">{{ m.apiModel }}</span>
                  </td>
                  <td class="ut-num">{{ fmtTokens(m.calls) }}</td>
                  <td class="ut-num">{{ m.activeDays || '—' }}</td>
                  <td class="ut-num">{{ perDayOf(m) }}</td>
                  <td class="ut-num">{{ fmtTok(m.promptTokens) }}</td>
                  <td class="ut-num">{{ fmtTok(m.completionTokens) }}</td>
                  <td class="ut-num ut-sum">{{ fmtTok(m.totalTokens) }}</td>
                </tr>
              </tbody>
              <tfoot>
                <tr>
                  <td class="ut-model">{{ $t('settings.ai.rowTotal') }}</td>
                  <td class="ut-num">{{ fmtTokens(usageTotals.calls) }}</td>
                  <td class="ut-num">{{ usageTotals.activeDays || '—' }}</td>
                  <td class="ut-num">{{ perDayOf(usageTotals) }}</td>
                  <td class="ut-num">{{ fmtTok(usageTotals.promptTokens) }}</td>
                  <td class="ut-num">{{ fmtTok(usageTotals.completionTokens) }}</td>
                  <td class="ut-num ut-sum">{{ fmtTok(usageTotals.totalTokens) }}</td>
                </tr>
              </tfoot>
            </table>
            <div v-else class="kb-model-empty">{{ $t('settings.ai.noModelRecords') }}</div>

            <div class="usage-foot">{{ $t('settings.ai.perDayTip') }}</div>
          </div>

          <!-- 操作条：与其他设置页一致 —— 内容下方靠左一排，不加边框、不粘底。
               「添加模型 / 测试连接」只在模型服务页出现，另两页留着就是两个死按钮 -->
          <div class="actions">
            <template v-if="aiSubTab === 'model'">
              <el-button :icon="Plus" @click="addModel">{{ $t('settings.ai.addModel') }}</el-button>
              <el-button :loading="!!testingId" @click="testActiveModel">
                <el-icon style="margin-right:4px"><Connection /></el-icon>{{ $t('settings.ai.test') }}
              </el-button>
            </template>
            <el-button type="primary" :loading="saving" @click="save">
              <el-icon style="margin-right:4px"><Check /></el-icon>{{ $t('settings.ai.saveConfig') }}
            </el-button>
            <el-button @click="resetAi">{{ $t('settings.editor.reset') }}</el-button>
          </div>

        </div>

        <!-- 知识库已独立为顶部导航的「知识库」工作台（左栏库列表 + 文档 / 召回测试 / 分段设置），
             设置里不再重复放一份入口与实现 -->

        <!-- 主题已并进「通用」页（内容见上面通用页签里的主题一节） -->

        <!-- 编辑器 -->
        <div v-show="activeTab === 'editor'" class="settings-panel">
          <div class="panel-title">{{ $t('settings.editor.title') }}</div>
          <div class="panel-desc">{{ $t('settings.editor.desc') }}</div>

          <el-form label-width="110px" label-position="left" class="ai-form">
            <el-form-item :label="$t('settings.editor.fontSize')">
              <el-input-number v-model="editorForm.fontSize" :min="10" :max="20" :step="1" controls-position="right" style="width:120px" />
              <span class="unit">px</span>
            </el-form-item>
            <!-- 「结果表格字号」已删：它与「通用 → 界面尺寸 → 数据视图表格」是**同一个值**
                 （appearance.dataFontSize，两边双向同步），摆两个入口用户不知道该调哪个。
                 行高（dataRowHeight）是这里独有的，保留。 -->
            <el-form-item :label="$t('settings.editor.gridRowHeight')">
              <el-input-number v-model="editorForm.gridRowHeight" :min="20" :max="48" :step="2" controls-position="right" style="width:120px" />
              <span class="unit">px</span>
              <div class="form-tip">{{ $t('settings.editor.gridRowHeightTip') }}</div>
            </el-form-item>
            <el-form-item :label="$t('settings.editor.tabSize')">
              <el-select v-model="editorForm.tabSize" style="width:120px">
                <el-option :value="2" :label="$t('settings.editor.spaces', { n: 2 })" />
                <el-option :value="4" :label="$t('settings.editor.spaces', { n: 4 })" />
              </el-select>
            </el-form-item>
            <el-form-item :label="$t('settings.editor.lineNumbers')">
              <el-checkbox v-model="editorForm.lineNumbers" />
            </el-form-item>
            <!-- 自动换行 / 脚本自动保存：之前只有默认值、没有任何开关 —— 用户改不了
                 （autoSave 的逻辑却一直活着，等于一个谁也关不掉/开不上的暗开关）。
                 小地图开关已随功能下线移除 -->
            <el-form-item :label="$t('settings.editor.wordWrap')">
              <el-checkbox v-model="editorForm.wordWrap" />
            </el-form-item>
            <el-form-item :label="$t('settings.editor.autoCloseBrackets')">
              <el-checkbox v-model="editorForm.autoCloseBrackets" />
              <div class="form-tip">{{ $t('settings.editor.autoCloseBracketsTip') }}</div>
            </el-form-item>
            <el-form-item :label="$t('settings.editor.quickSuggest')">
              <el-checkbox v-model="editorForm.quickSuggest" />
              <div class="form-tip">{{ $t('settings.editor.quickSuggestTip') }}</div>
            </el-form-item>
            <el-form-item :label="$t('settings.editor.autoSave')">
              <el-checkbox v-model="editorForm.autoSave" />
              <div class="form-tip">{{ $t('settings.editor.autoSaveTip') }}</div>
            </el-form-item>

          </el-form>

          <div class="actions">
            <el-button @click="resetEditor">{{ $t('settings.editor.reset') }}</el-button>
          </div>
        </div>

        <!-- 3. SQL 格式化 -->
        <div v-show="activeTab === 'format'" class="settings-panel">
          <div class="panel-title">{{ $t('settings.format.title') }}</div>
          <div class="fmt-grid">
            <div class="fmt-card fmt-card-wide">
              <div class="fmt-card-title">
                <el-icon :size="14"><component :is="Brush" /></el-icon>{{ $t('settings.format.globalTitle') }}
                <span class="fmt-card-sub">{{ $t('settings.format.globalSub') }}</span>
              </div>

              <div class="fmt-glob-cols">
                <div class="fmt-glob-col">
                  <div class="fmt-glob-sec">
                    <div class="fmt-glob-sec-title">{{ $t('settings.format.caseSection') }}</div>
                    <div class="fmt-glob-it">
                      <span class="fmt-glob-lb" :title="$t('settings.format.keywordTip')">{{ $t('settings.format.keyword') }}</span>
                      <el-select v-model="editorForm.sqlKeywordCase" class="fmt-glob-sel">
                        <el-option value="upper" :label="$t('settings.format.caseUpper')" />
                        <el-option value="lower" :label="$t('settings.format.caseLower')" />
                        <el-option value="preserve" :label="$t('settings.format.casePreserve')" />
                      </el-select>
                    </div>
                    <div class="fmt-glob-it">
                      <span class="fmt-glob-lb" :title="$t('settings.format.identifierTip')">{{ $t('settings.format.identifier') }}</span>
                      <el-select v-model="editorForm.sqlIdentifierCase" class="fmt-glob-sel">
                        <el-option value="upper" :label="$t('settings.format.caseUpper')" />
                        <el-option value="lower" :label="$t('settings.format.caseLower')" />
                        <el-option value="preserve" :label="$t('settings.format.casePreserve')" />
                      </el-select>
                    </div>
                    <div class="fmt-glob-it">
                      <span class="fmt-glob-lb" :title="$t('settings.format.dataTypeTip')">{{ $t('settings.format.dataType') }}</span>
                      <el-select v-model="editorForm.sqlDataTypeCase" class="fmt-glob-sel">
                        <el-option value="upper" :label="$t('settings.format.caseUpper')" />
                        <el-option value="lower" :label="$t('settings.format.caseLower')" />
                        <el-option value="preserve" :label="$t('settings.format.casePreserve')" />
                      </el-select>
                    </div>
                    <div class="fmt-glob-it">
                      <span class="fmt-glob-lb" :title="$t('settings.format.functionTip')">{{ $t('settings.format.function') }}</span>
                      <el-select v-model="editorForm.sqlFunctionCase" class="fmt-glob-sel">
                        <el-option value="upper" :label="$t('settings.format.caseUpper')" />
                        <el-option value="lower" :label="$t('settings.format.caseLower')" />
                        <el-option value="preserve" :label="$t('settings.format.casePreserve')" />
                      </el-select>
                    </div>
                  </div>

                  <div class="fmt-glob-sec">
                    <div class="fmt-glob-sec-title">{{ $t('settings.format.operatorSection') }}</div>
                    <div class="fmt-glob-it">
                      <span class="fmt-glob-lb" :title="$t('settings.format.logicalNewlineTip')">{{ $t('settings.format.logicalNewline') }}</span>
                      <el-select v-model="editorForm.sqlLogicalOperatorNewline" class="fmt-glob-sel">
                        <el-option value="before" :label="$t('settings.format.lyClause')" />
                        <el-option value="after" :label="$t('settings.format.lyAfterBreak')" />
                      </el-select>
                    </div>
                    <div class="fmt-glob-it">
                      <span class="fmt-glob-lb" :title="$t('settings.format.denseTip')">{{ $t('settings.format.dense') }}</span>
                      <span class="fmt-glob-swslot"><el-switch v-model="editorForm.sqlDenseOperators" /></span>
                    </div>
                  </div>
                </div>

                <div class="fmt-glob-col">
                  <div class="fmt-glob-sec">
                    <div class="fmt-glob-sec-title">{{ $t('settings.format.indentSection') }}</div>
                    <div class="fmt-glob-it">
                      <span class="fmt-glob-lb" :title="$t('settings.format.indentWidthTip')">{{ $t('settings.format.indentWidth') }}</span>
                      <el-input-number v-model="editorForm.sqlTabWidth" :min="1" :max="8" :disabled="editorForm.sqlUseTabs" class="fmt-glob-num" />
                    </div>
                    <!-- 缩进风格：引擎本就支持三种（标准 / 表格左对齐 / 表格右对齐），此前只有默认值、没有入口 -->
                    <div class="fmt-glob-it">
                      <span class="fmt-glob-lb" :title="$t('settings.format.indentStyleTip')">{{ $t('settings.format.indentStyle') }}</span>
                      <el-select v-model="editorForm.sqlIndentStyle" class="fmt-glob-sel">
                        <el-option value="standard" :label="$t('settings.format.indentStandard')" />
                        <el-option value="tabularLeft" :label="$t('settings.format.indentTabularLeft')" />
                        <el-option value="tabularRight" :label="$t('settings.format.indentTabularRight')" />
                      </el-select>
                    </div>
                    <div class="fmt-glob-it">
                      <span class="fmt-glob-lb">{{ $t('settings.format.useTabs') }}</span>
                      <span class="fmt-glob-swslot"><el-switch v-model="editorForm.sqlUseTabs" /></span>
                    </div>
                    <div class="fmt-glob-it">
                      <span class="fmt-glob-lb" :title="$t('settings.format.exprWidthTip')">{{ $t('settings.format.exprWidth') }}</span>
                      <el-input-number v-model="editorForm.sqlExpressionWidth" :min="20" :max="200" :step="10" class="fmt-glob-num" />
                    </div>
                    <!-- 逗号位置：字段后=引擎原样（默认）；字段前=逗号挪到下一字段之前 -->
                    <div class="fmt-glob-it">
                      <span class="fmt-glob-lb" :title="$t('settings.format.commaTip')">{{ $t('settings.format.commaPosition') }}</span>
                      <el-select v-model="editorForm.sqlCommaPosition" class="fmt-glob-sel">
                        <el-option value="after" :label="$t('settings.format.commaAfter')" />
                        <el-option value="before" :label="$t('settings.format.commaBefore')" />
                      </el-select>
                    </div>
                  </div>

                  <div class="fmt-glob-sec">
                    <div class="fmt-glob-sec-title">{{ $t('settings.format.spacingSection') }}</div>
                    <div class="fmt-glob-it">
                      <span class="fmt-glob-lb" :title="$t('settings.format.linesBetweenTip')">{{ $t('settings.format.linesBetween') }}</span>
                      <el-select v-model="editorForm.sqlLinesBetweenQueries" class="fmt-glob-sel">
                        <el-option :value="0" :label="$t('settings.format.linesNone')" />
                        <el-option :value="1" :label="$t('settings.format.linesN', { n: 1 })" />
                        <el-option :value="2" :label="$t('settings.format.linesN', { n: 2 })" />
                        <el-option :value="3" :label="$t('settings.format.linesN', { n: 3 })" />
                      </el-select>
                    </div>
                    <div class="fmt-glob-it">
                      <span class="fmt-glob-lb" :title="$t('settings.format.semicolonTip')">{{ $t('settings.format.semicolon') }}</span>
                      <span class="fmt-glob-swslot"><el-switch v-model="editorForm.sqlNewlineBeforeSemicolon" /></span>
                    </div>
                  </div>
                </div>
              </div>
            </div>

            <div class="fmt-card fmt-card-wide">
              <div class="fmt-card-title">
                <el-icon :size="14"><component :is="Key" /></el-icon>{{ $t('settings.format.rulesTitle') }}
                <span class="fmt-card-sub">{{ $t('settings.format.rulesSub') }}</span>
              </div>

              <!-- 用**表格**渲染：每列（含序号、以及不带缩进时的「-」）都自带格子边框，
                   整块看起来就是一张表 —— 比"一行行悬浮的控件"更容易对齐、也更清楚哪格是哪列 -->
              <table class="fmt-tbl">
                <thead>
                  <tr>
                    <th class="fmt-c-idx">{{ $t('settings.format.colIndex') }}</th>
                    <th class="fmt-c-kw">{{ $t('settings.format.colKeyword') }}</th>
                    <th class="fmt-c-cs">{{ $t('settings.format.colCase') }}</th>
                    <th class="fmt-c-ly">{{ $t('settings.format.colLayout') }}</th>
                    <th class="fmt-c-iw">{{ $t('settings.format.colIndent') }}</th>
                    <th class="fmt-c-op"></th>
                  </tr>
                </thead>
                <tbody>
                  <tr v-if="!editorForm.sqlKeywordRules.length">
                    <td colspan="6" class="fmt-tbl-empty">{{ $t('settings.format.emptyRules') }}</td>
                  </tr>
                  <!-- 关键字规则可增删：key 用对象身份，删中间一行时不会让 el-autocomplete
                       的内部查询态跟错行（这些行还要被序列化保存，所以不能往对象里加 _uid） -->
                  <tr v-for="(rule, i) in editorForm.sqlKeywordRules" :key="rowKey(rule)">
                    <td class="fmt-c-idx">{{ i + 1 }}</td>
                    <td class="fmt-c-kw">
                      <el-autocomplete
                        v-model="rule.kw"
                        :fetch-suggestions="queryKwSuggestions"
                        :placeholder="$t('settings.format.kwPlaceholder')"
                      />
                    </td>
                    <td class="fmt-c-cs">
                      <el-select v-model="rule.cs" :title="$t('settings.format.csKeepTip')">
                        <el-option value="upper" :label="$t('settings.format.caseUpper')" />
                        <el-option value="lower" :label="$t('settings.format.caseLower')" />
                        <el-option value="keep" :label="$t('settings.format.casePreserve')" />
                      </el-select>
                    </td>
                    <td class="fmt-c-ly">
                      <el-select v-model="rule.ly">
                        <el-option value="none" :label="$t('settings.format.lyNone')" />
                        <el-option value="clause" :label="$t('settings.format.lyClause')" />
                        <el-option value="join" :label="$t('settings.format.lyJoin')" />
                        <el-option value="afterBreak" :label="$t('settings.format.lyAfterBreak')" />
                        <el-option value="afterBreakIndent" :label="$t('settings.format.lyAfterBreakIndent')" />
                        <el-option value="setop" :label="$t('settings.format.lySetop')" />
                      </el-select>
                    </td>
                    <td class="fmt-c-iw">
                      <!-- 缩进宽度：只在该排版确实带缩进时可编辑；留空 = 跟随上方全局值（占位符显示的就是它）。
                           不带缩进的排版**显示成「-」**，而不是灰着一个数字 —— 灰框里带数字会被误读成
                           "这个关键字已经配了宽度"（用户反馈）。值本身仍留在数据里，换回带缩进的排版就回来。 -->
                      <div v-if="!ruleHasIndent(rule.ly)" class="fmt-iw-na" :title="$t('settings.format.indentNA')">-</div>
                      <el-input-number
                        v-else
                        v-model="rule.iw"
                        :min="0"
                        :max="12"
                        :step="1"
                        :controls="false"
                        :placeholder="String(editorForm.sqlTabWidth || 2)"
                        :title="$t('settings.format.indentTip', { n: editorForm.sqlTabWidth || 2 })"
                        @change="(v) => onIndentChange(rule, v)"
                      />
                    </td>
                    <td class="fmt-c-op">
                      <el-button type="danger" text :icon="Delete" :title="$t('settings.format.deleteRule')" @click="removeKeywordRule(i)" />
                    </td>
                  </tr>
                </tbody>
              </table>

              <div class="fmt-rule-add">
                <el-button type="primary" plain :icon="Plus" @click="addKeywordRule">{{ $t('settings.format.addRule') }}</el-button>
              </div>
            </div>
          </div>

          <div class="fmt-preview">
            <div class="fmt-preview-head">
              <span class="fmt-preview-title">{{ $t('settings.format.previewTitle') }}</span>
              <span class="fmt-preview-tip">{{ $t('settings.format.previewTip') }}</span>
            </div>
            <pre class="fmt-preview-code" v-html="previewSql"></pre>
          </div>

          <div class="actions">
            <el-button @click="resetEditor">{{ $t('settings.editor.reset') }}</el-button>
          </div>
        </div>

        <!-- 3. 查询 -->
        <div v-show="activeTab === 'query'" class="settings-panel">
          <div class="panel-title">{{ $t('settings.query.title') }}</div>
          <div class="panel-desc">{{ $t('settings.query.desc') }}</div>

          <el-form label-width="110px" label-position="left" class="ai-form">
            <el-form-item :label="$t('settings.query.pageSize')">
              <!-- 页大小是**纯数字**：不放进字典。放进字典就要为每种语言各维护 9 条，
                   而它们在任何语言下都是同一个数字 —— 徒增错漏面。 -->
              <el-select v-model="queryForm.pageSize" style="width:160px">
                <!-- 大表整页看数用（末尾 20 万 / 50 万 / 100 万）；实际取数仍受下面
                     「最大行数」限制，所以调大这里不会把查询拖垮。千分位分隔，100 万档才不至于
                     看成 1000000 一坨 -->
                <el-option v-for="n in PAGE_SIZE_OPTIONS" :key="n"
                           :value="n" :label="$t('settings.query.perPage', { n: n.toLocaleString('en-US') })" />
              </el-select>
              <div class="form-tip">{{ $t('settings.query.pageSizeTip') }}</div>
            </el-form-item>
            <!-- 「安全确认」已迁到「安全与会话」页签：它是安全属性，不该混在查询参数里 -->
            <!-- 下面几项存**后端**（app_settings）：超时/上限由执行入口读，缓存 TTL 由内核读 -->
            <el-form-item :label="$t('settings.query.timeoutSecs')">
              <el-input-number v-model="queryForm.timeoutSecs" :min="1" :max="600" style="width:160px" />
              <div class="form-tip">{{ $t('settings.query.timeoutSecsTip') }}</div>
            </el-form-item>
            <el-form-item :label="$t('settings.query.maxRows')">
              <!-- min 允许 0：0 = 不限制（后端在 max_rows_cap 里把 0 换成极大值） -->
              <el-input-number v-model="queryForm.maxRows" :min="0" :max="100000" :step="500" style="width:160px" />
              <div class="form-tip">{{ $t('settings.query.maxRowsTip') }}</div>
            </el-form-item>
            <el-form-item :label="$t('settings.query.cacheTtl')">
              <el-input-number v-model="queryForm.cacheTtlSecs" :min="30" :max="86400" style="width:160px" />
              <div class="form-tip">{{ $t('settings.query.cacheTtlTip') }}</div>
            </el-form-item>
            <!-- 审计日志不再自动清理，也没有保留上限设置：要清就去「日志」页点「清空日志」 -->
            <!-- NULL 显示样式：本地项（localStorage dbmind_query），watch 即时落盘并热生效 -->
            <el-form-item :label="$t('settings.query.nullStyle')">
              <el-select v-model="queryForm.nullStyle" style="width:160px">
                <el-option value="null" :label="$t('settings.query.nullAsNull')" />
                <el-option value="paren" :label="$t('settings.query.nullAsParen')" />
                <el-option value="blank" :label="$t('settings.query.nullAsBlank')" />
              </el-select>
              <div class="form-tip">{{ $t('settings.query.nullStyleTip') }}</div>
            </el-form-item>
          </el-form>

          <div class="actions">
            <el-button type="primary" @click="saveQuery">
              <el-icon style="margin-right:4px"><Check /></el-icon>{{ $t('settings.query.save') }}
            </el-button>
            <el-button @click="resetQuery">{{ $t('settings.editor.reset') }}</el-button>
            <!-- 维护动作：历史与结构缓存都在无限增长/有有效期，总要有个手动出口 -->
            <el-button type="danger" :icon="Delete" @click="onClearHistory">{{ $t('settings.query.clearHistory') }}</el-button>
            <el-button :icon="Refresh" @click="onRefreshCache">{{ $t('settings.query.refreshCache') }}</el-button>
          </div>
        </div>

        <!-- 4. 驱动管理（顶栏也有直达入口） -->
        <div v-show="activeTab === 'driver'" class="settings-panel">
          <div class="panel-title">{{ $t('settings.driver.title') }}</div>
          <div class="panel-desc">{{ $t('settings.driver.desc') }}</div>

          <el-form label-width="110px" label-position="left" class="ai-form">
            <el-form-item :label="$t('settings.driver.mirror')">
            <el-select v-model="driverForm.mirror" class="driver-mirror-select" :style="{ width: mirrorSelectWidth + 'px' }">
              <!-- 镜像商名是**专有名词**：Maven Central 哪个语言都这么写；
                   阿里云 / 华为云 / 腾讯云 在英文界面下用它们自己的英文名 -->
              <!-- 「自动」是默认：不给用户添选择题 —— 后台按网络实时挑最快的源，
                   用户设过镜像才用他设的（见后端 driver_base_candidates） -->
              <el-option value="auto" :label="$t('settings.driver.mirrorAuto')" />
              <el-option value="maven" label="Maven Central" />
              <el-option value="aliyun" :label="$t('settings.driver.mirrorAliyun')" />
              <el-option value="huawei" :label="$t('settings.driver.mirrorHuawei')" />
              <el-option value="tencent" :label="$t('settings.driver.mirrorTencent')" />
              <el-option value="custom" :label="$t('settings.driver.mirrorCustom')" />
            </el-select>
            </el-form-item>
            <el-form-item v-if="driverForm.mirror === 'custom'" :label="$t('settings.driver.customUrl')">
              <el-input v-model="driverForm.customUrl" :placeholder="$t('settings.driver.customUrlPh')"
                        style="width:420px" clearable />
              <div class="form-tip">{{ $t('settings.driver.customUrlTip') }}</div>
            </el-form-item>
            <el-form-item :label="$t('settings.driver.actualSource')">
              <div class="mirror-link">
                <a v-if="mirrorBase" :href="mirrorBase" target="_blank" rel="noopener">{{ mirrorBase }}</a>
                <!-- 自动模式没有"某一个"仓库根可显示，就说明它会怎么选 —— 空占位等于什么都没说 -->
                <span v-else>{{ $t(driverForm.mirror === 'auto' ? 'settings.driver.actualSourceAuto' : 'settings.driver.actualSourceNone') }}</span>
              </div>
            </el-form-item>
            </el-form>

            <div class="actions">
            <el-button type="primary" @click="saveDriver">
            <el-icon style="margin-right:4px"><Check /></el-icon>{{ $t('settings.driver.saveMirror') }}
            </el-button>
            <el-button @click="resetDriver">{{ $t('settings.editor.reset') }}</el-button>
            <el-button @click="loadDriverList" :loading="driverLoading">
            <el-icon style="margin-right:4px"><Refresh /></el-icon>{{ $t('common.refresh') }}
            </el-button>
            <el-input v-model="driverKeyword" clearable :placeholder="$t('settings.driver.search')"
                    :prefix-icon="Search" class="drv-search" />
            <span class="drv-sum">{{ $t('settings.driver.readySummary', { ready: driverReadyCount, total: driverRows.length }) }}</span>
            </div>

            <!-- 支持的数据源 × 驱动状态：每行都能单独「下载」或「上传」。
             上传这条路是给内网 / 离线机器准备的 —— 拉不到 Maven 时唯一的出路。 -->
            <div v-for="g in driverGroups" :key="g.name" class="drv-group">
            <div class="drv-group-title">{{ g.name }}<span class="drv-group-count">{{ g.items.length }}</span></div>
            <div v-for="t in g.items" :key="t.code" class="drv-row">
            <DbLogo :type="t.code" :size="24" />
            <div class="drv-main">
              <div class="drv-name">
                <span class="drv-label">{{ t.label }}</span>
                <!-- 非关系型（NoSQL）的驱动打在宿主 jar 里，随应用分发 —— 与 SQLite 同样视为内置，
                     不给下载/上传按钮（给了也是无效操作） -->
                <el-tag v-if="t.builtin || t.category === 'NOSQL'" size="small" type="info">{{ $t('settings.driver.tagBuiltin') }}</el-tag>
                <el-tag v-else-if="t.ready" size="small" type="success">{{ $t('settings.driver.tagReady') }}</el-tag>
                <el-tag v-else size="small" type="danger">{{ $t('settings.driver.tagMissing') }}</el-tag>
              </div>
              <!-- t.tip 来自后端（getDriverTypes），前端无从翻译 —— 那是"后端文案"那一档，
                   要翻得后端按 Accept-Language 返回，见 i18n.js 头注释里的说明 -->
              <div class="drv-sub" :title="t.tip">{{ t.category === 'NOSQL' ? $t('settings.driver.tipNoSql') : t.tip }}</div>
              <!-- 下载中：进度条直接挂在行里（后端边下边报数，几十兆也能看出在动） -->
              <div v-if="driverDl && driverDl.code === t.code" class="drv-dl">
                <el-progress :percentage="Math.max(0, Math.min(100, driverDl.percent || 0))" :stroke-width="4" :show-text="false" />
                <span class="drv-dl-txt">
                  <template v-if="driverDl.total">{{ $t('settings.driver.dling', { percent: driverDl.percent || 0, done: fmtBytes(driverDl.received), total: fmtBytes(driverDl.total) }) }}</template>
                  <template v-else>{{ $t('settings.driver.dlingUnknown', { percent: driverDl.percent || 0 }) }}</template>
                </span>
              </div>
            </div>
            <div class="drv-acts">
              <template v-if="!t.builtin && t.category !== 'NOSQL'">
                <el-button size="small" :loading="driverBusy === t.code"
                           @click="downloadDriver(t)">
                  <el-icon style="margin-right:4px"><Download /></el-icon>{{ $t('settings.driver.download') }}
                </el-button>
                <el-button size="small" :loading="driverBusy === t.code + ':up'"
                           @click="pickDriverFile(t)">
                  <el-icon style="margin-right:4px"><Upload /></el-icon>{{ $t('settings.driver.upload') }}
                </el-button>
              </template>
              <el-button v-if="t.dir && t.category !== 'NOSQL'" size="small" text @click="openDriverDir(t)">{{ $t('common.openDir') }}</el-button>
            </div>
            </div>
            </div>
            <el-empty v-if="!driverRows.length" :description="$t('settings.driver.empty')" :image-size="80" />

            <!-- 隐藏的文件选择器：可多选 —— 主驱动与额外依赖（如 ClickHouse 的 slf4j）一次传完 -->
            <input ref="driverFileRef" type="file" accept=".jar" multiple
               style="display:none" @change="onDriverFilePicked" />

            </div>

        <!-- 5. 存储路径 -->
        <div v-show="activeTab === 'paths'" class="settings-panel">
          <div class="panel-title">{{ $t('settings.paths.title') }}</div>
          <div class="panel-desc">{{ $t('settings.paths.desc') }}</div>

          <div class="os-banner">
            <span class="os-tag">{{ osTagText }}</span>
            <span class="os-detail">{{ pathInfo.osLabel }}</span>
          </div>

          <el-form label-width="110px" label-position="left" class="ai-form">
            <el-form-item :label="$t('settings.paths.dataDir')">
              <el-input v-model="pathForm.dataDir" :placeholder="pathInfo.defaultDataDir">
              </el-input>
              <div class="form-tip">{{ $t('settings.paths.dataDirTip') }}</div>
            </el-form-item>
          </el-form>

          <div class="actions">
            <el-button type="primary" :loading="savingPath" @click="savePaths">
              <el-icon style="margin-right:4px"><Check /></el-icon>{{ $t('settings.paths.save') }}
            </el-button>
            <el-button @click="resetDataDir">{{ $t('settings.editor.reset') }}</el-button>
          </div>
        </div>

        <!-- 5.5 缓存 -->
        <div v-show="activeTab === 'cache'" class="settings-panel">
          <div class="panel-title">{{ $t('settings.cache.title') }}</div>
          <div class="panel-desc">{{ $t('settings.cache.desc') }}</div>

          <div class="cache-list" v-loading="cacheLoading">
            <label v-for="item in cacheItems" :key="item.key" class="cache-item">
              <el-checkbox v-model="item.checked" />
              <span class="cache-name">{{ $t('settings.cache.items.' + item.key) }}</span>
              <span class="cache-size">{{ cacheSizeText(item) }}</span>
            </label>
            <div v-if="!cacheItems.length && !cacheLoading" class="cache-empty">{{ $t('settings.cache.empty') }}</div>
          </div>

          <div class="actions">
            <el-button type="danger" plain :loading="cacheClearing" :disabled="!checkedCacheKeys.length" @click="clearCheckedCache">
              <el-icon style="margin-right:4px"><Delete /></el-icon>{{ $t('settings.cache.clear') }}{{ checkedCacheKeys.length ? ` (${checkedCacheKeys.length})` : '' }}
            </el-button>
          </div>
        </div>

        <!-- 全局 → 运行日志：程序自身的诊断输出（tracing），与下面的数据库审计日志是两回事 -->
        <div v-show="activeTab === 'runtime'" class="settings-panel">
          <div class="panel-title log-title">{{ $t('settings.logs.runtimeTitle') }}</div>
          <div class="panel-desc">{{ $t('settings.logs.runtimeDesc') }}</div>
          <div class="log-level-options">
            <div
              v-for="lv in logLevels"
              :key="lv.value"
              class="theme-opt log-opt"
              :class="{ active: logLevel === lv.value }"
              @click="pickLogLevel(lv.value)"
            >
              <div class="theme-opt-info">
                <div class="theme-opt-name">{{ lv.label }}</div>
                <div class="theme-opt-desc">{{ lv.desc }}</div>
              </div>
              <el-icon v-if="logLevel === lv.value" class="theme-opt-check"><CircleCheck /></el-icon>
            </div>
          </div>
          <div class="actions">
            <el-button @click="resetLogLevel">{{ $t('settings.editor.reset') }}</el-button>
          </div>
        </div>

        <!-- 数据库 → 审计日志：查询 / 增删改 / DDL / 事务 / AI 调用，可筛可清 -->
        <div v-show="activeTab === 'logs'" class="settings-panel log-panel">
          <div class="panel-title log-title">{{ $t('settings.logs.auditTitle') }}</div>
          <div class="panel-desc">{{ $t('settings.logs.desc') }}</div>

          <div class="log-filter-row">
            <span class="log-level-label">{{ $t('settings.logs.categoryLabel') }}</span>
            <el-select v-model="auditLevel" size="small" style="width: 168px" @change="onAuditLevelChange">
              <el-option value="all" :label="$t('settings.logs.level.all')" />
              <el-option value="query" :label="$t('settings.logs.level.query')" />
              <el-option value="write" :label="$t('settings.logs.level.write')" />
              <el-option value="ddl" :label="$t('settings.logs.level.ddl')" />
              <el-option value="tx" :label="$t('settings.logs.level.tx')" />
              <el-option value="exec" :label="$t('settings.logs.level.exec')" />
              <el-option value="ai" :label="$t('settings.logs.level.ai')" />
              <el-option value="error" :label="$t('settings.logs.level.error')" />
              <el-option value="off" :label="$t('settings.logs.level.off')" />
            </el-select>
            <el-input v-model="logQuery" size="small" style="width: 220px" clearable
                      :placeholder="$t('settings.logs.searchPh')" @keyup.enter="logPage = 1; loadLogs()" @clear="logPage = 1; loadLogs()" />
            <el-button size="small" :icon="Search" @click="loadLogs">{{ $t('settings.logs.refresh') }}</el-button>
            <el-button size="small" type="danger" plain style="margin-left: auto" @click="clearAllLogs">
              <el-icon style="margin-right:4px"><Delete /></el-icon>{{ $t('settings.logs.clear') }}
            </el-button>
          </div>

          <div class="log-list" v-loading="logLoading">
            <div v-for="(item, i) in logItems" :key="i" class="log-item">
              <span class="log-time">{{ fmtLogTime(item.createdAt) }}</span>
              <span class="log-tag" :class="'k-' + item.kind">{{ $t('settings.logs.kind.' + item.kind) }}</span>
              <span class="log-sql" :title="item.sql">{{ item.sql }}</span>
              <span class="log-conn" :title="item.connection">{{ item.connection }}</span>
              <span class="log-dur" v-if="item.durationMs">{{ item.durationMs }} ms</span>
              <span class="log-status" :class="item.status">{{ item.status }}</span>
              <!-- 复制这条 SQL：hover 行时在右侧浮现 -->
              <el-button
                class="log-copy"
                size="small"
                text
                :icon="DocumentCopy"
                :title="$t('settings.logs.copySql')"
                @click.stop="copyLogSql(item.sql)"
              />
            </div>
            <div v-if="!logItems.length && !logLoading" class="cache-empty">{{ $t('settings.logs.empty') }}</div>
          </div>

          <div class="log-pager">
            <span class="log-count">{{ $t('settings.logs.count', { n: logTotal }) }}</span>
            <el-pagination
              layout="prev, pager, next"
              size="small"
              background
              :page-size="logRows"
              :total="logTotal"
              :current-page="logPage"
              @current-change="(p) => { logPage = p; loadLogs() }"
            />
          </div>
        </div>

        <!-- 通知已并进「通用」页 -->

        <!-- 7. 快捷键 -->
        <div v-show="activeTab === 'shortcut'" class="settings-panel">
          <div class="panel-title">{{ $t('shortcut.title') }}</div>
          <div class="panel-desc">{{ $t('shortcut.desc') }}</div>

          <div class="shortcut-box">
            <div class="scb-head">
              <span class="scb-title">{{ $t('shortcut.bindings') }}</span>
              <span class="flex-spacer"></span>
              <el-button :disabled="!hasCustomShortcuts" @click="resetAllShortcuts">{{ $t('settings.editor.reset') }}</el-button>
            </div>
            <div v-for="g in shortcutGroups" :key="g.key" class="scb-group">
              <!-- 组名与条目文案都在字典里，键名由 id 派生（见 utils/shortcuts.js 头注释） -->
              <div class="scb-group-title">{{ $t('shortcut.group.' + g.key) }}</div>
              <div
                v-for="item in shortcutDefsOfGroup(g.key)"
                :key="item.id"
                class="scb-row"
                :class="{ recording: recordingId === item.id, changed: isCustomShortcut(item.id) }"
                @click="beginRecordShortcut(item.id)"
              >
                <div class="scb-label">
                  {{ $t('shortcut.' + item.id + '.label') }}
                  <span class="scb-desc">{{ $t('shortcut.' + item.id + '.desc') }}</span>
                </div>
                <div class="scb-side">
                  <template v-if="recordingId === item.id">
                    <span class="scb-rec-hint">{{ $t('shortcut.recording') }}</span>
                  </template>
                  <template v-else-if="keysOf(item.id)">
                    <!-- 循环变量原来叫 t 会**遮蔽**全局 t()（模板里也有），改叫 tk；模板一律用 $t -->
                    <kbd v-for="(tk, ti) in tokensOf(item.id)" :key="ti">{{ tk }}</kbd>
                    <span class="scb-clear" :title="$t('shortcut.unbind')" @click.stop="clearShortcut(item.id)">{{ $t('shortcut.clear') }}</span>
                  </template>
                  <span v-else class="scb-none">{{ $t('shortcut.unbound') }}</span>
                </div>
              </div>
            </div>
          </div>
        </div>

        <!-- 配置包：团队之间交接偏好 / 脱敏规则，不含 AES 密钥与连接口令 -->
        <div v-show="activeTab === 'config'" class="settings-panel">
          <div class="panel-title">{{ $t('settings.config.title') }}</div>
          <div class="panel-desc">{{ $t('settings.config.desc') }}</div>
          <div class="config-actions">
            <!-- 与树菜单/其它导出导入统一：导出 Download、导入 Upload -->
            <el-button :icon="Download" @click="doExportConfig">{{ $t('settings.config.export') }}</el-button>
            <el-button :icon="Upload" @click="triggerImportConfig">{{ $t('settings.config.import') }}</el-button>
            <input ref="configFileRef" type="file" accept="application/json,.json" class="config-file" @change="onConfigFile" />
          </div>
          <div class="config-note">{{ $t('settings.config.note') }}</div>
        </div>

        <!-- 9. 关于 -->
        <div v-show="activeTab === 'about'" class="settings-panel">
          <div class="about-hero">
            <span class="about-logo"><img :src="logoMdUrl" alt="DBmind" /></span>
            <div class="about-meta">
              <div class="about-name">{{ $t('settings.about.name') }}</div>
              <!-- 版本号按语义化三段展示：版本 v大版本.小版本.修订，hover 每段看含义 -->
              <div class="about-ver">
                <span class="ver-prefix">{{ $t('settings.about.verLabel') }}</span>
                <span class="ver-seg" :title="$t('settings.about.verMajorTip')">{{ verParts[0] }}</span>
                <span class="ver-dot">.</span>
                <span class="ver-seg" :title="$t('settings.about.verMinorTip')">{{ verParts[1] }}</span>
                <span class="ver-dot">.</span>
                <span class="ver-seg" :title="$t('settings.about.verPatchTip')">{{ verParts[2] }}</span>
              </div>
            </div>
          </div>

          <!-- 目录说明：与「版本说明」同规格的板块标题 -->
          <div class="about-block">
            <div class="about-dbs-title">{{ $t('settings.about.dirsTitle') }}</div>
            <div class="about-rows">
              <div class="about-row">
                <span class="about-k">{{ $t('settings.paths.dataDir') }}</span>
                <code class="about-v">{{ pathInfo.dataDir }}</code>
              </div>
              <div class="about-row">
                <span class="about-k">{{ $t('settings.paths.driverDir') }}</span>
                <code class="about-v">{{ pathInfo.driverDir }}</code>
              </div>
              <div class="about-row">
                <span class="about-k">{{ $t('settings.paths.logDir') }}</span>
                <code class="about-v">{{ pathInfo.logDir || (pathInfo.dataDir + '/logs') }}</code>
              </div>
              <!-- 插件目录跟着数据目录走（后端 paths_json 的 pluginDir），迁移后这一行自动变 -->
              <div class="about-row">
                <span class="about-k">{{ $t('settings.paths.pluginDir') }}</span>
                <code class="about-v">{{ pathInfo.pluginDir || ((pathInfo.dataDir || '') + '/plugins') }}</code>
              </div>
            </div>
          </div>


          <!-- 版本说明：标题外置（与其他板块同规格）；版本号做卡片式下拉头，点击展开说明 -->
          <div class="about-block">
            <div class="about-dbs-title">{{ $t('settings.about.releaseTitle') }}</div>
            <div class="about-fold" :class="{ open: releaseOpen }">
              <button type="button" class="about-fold-head" @click="releaseOpen = !releaseOpen">
                <span>{{ $t('settings.about.releaseVersion') }}</span>
                <el-icon class="about-fold-arrow"><ArrowDown /></el-icon>
              </button>
              <el-collapse-transition>
                <div class="about-fold-body" v-show="releaseOpen">
                  <!-- 版本倒序平铺：1.0.1 在上，1.0.0 在下；每条带自己的类型标签与说明 -->
                  <div class="about-vitem" v-for="rel in releaseList" :key="rel.version">
                    <div class="about-rel-ver">
                      <span class="about-rel-no">{{ rel.version }}</span>
                      <span class="about-rel-tags">
                        <span class="about-rel-tag" :class="'tag-' + rel.level">{{ $t('settings.about.verTag.' + rel.level) }}</span>
                        <span class="about-rel-tag tag-latest" v-if="rel.latest">{{ $t('settings.about.releaseLatest') }}</span>
                      </span>
                      <span class="about-rel-date" v-if="rel.date">{{ rel.date }}</span>
                    </div>
                    <div class="about-release-line" v-for="(line, li) in rel.notes" :key="li">{{ line }}</div>
                  </div>
                </div>
              </el-collapse-transition>
            </div>
          </div>

          <!-- 开源许可：两行说清「能做什么」，细节留在仓库里，界面不铺大段法律文字 -->
          <div class="about-block">
            <div class="about-dbs-title">{{ $t('settings.about.licenseTitle') }}</div>
            <div class="about-block-body">
              <div class="about-license">{{ $t('settings.about.licenseBody') }}</div>
              <div class="about-links">
                <a class="about-link" :href="LICENSE_URL" target="_blank" rel="noopener">{{ $t('settings.about.licenseFull') }}</a>
                <span class="about-sep">·</span>
                <a class="about-link" :href="THIRD_PARTY_URL" target="_blank" rel="noopener">{{ $t('settings.about.licenseThird') }}</a>
                <span class="about-sep">·</span>
                <a class="about-link" :href="REPO_URL" target="_blank" rel="noopener">{{ $t('settings.about.licenseSource') }}</a>
              </div>
            </div>
          </div>

          <!-- 联系信息：微信名片码（含头像与昵称，整图展示），左边码、右边说明（微信 + 邮箱） -->
          <div class="about-block">
            <div class="about-dbs-title">{{ $t('settings.about.contactTitle') }}</div>
            <div class="about-contact">
              <img class="about-qr" src="/wechat-qr.jpg" :alt="$t('settings.about.contactWechat')">
              <div class="about-contact-txt">
                <div class="about-contact-item">
                  <div class="about-contact-k">{{ $t('settings.about.contactWechat') }}</div>
                  <div class="about-contact-d">{{ $t('settings.about.contactWechatHint') }}</div>
                </div>
                <div class="about-contact-item">
                  <div class="about-contact-k">{{ $t('settings.about.contactEmail') }}</div>
                  <div class="about-contact-d">
                    <a class="about-link about-mail" :href="'mailto:' + CONTACT_EMAIL" rel="noopener">{{ CONTACT_EMAIL }}</a>
                    <span class="about-mail-hint">{{ $t('settings.about.contactEmailHint') }}</span>
                  </div>
                </div>
              </div>
            </div>
          </div>
        </div>
      </div>
    </div>
  </el-dialog>

</template>

<script setup>
import { ref, computed, watch, reactive, onMounted, onBeforeUnmount, nextTick, h } from 'vue'
import { ElMessage, ElMessageBox, ElTooltip, ElIcon } from 'element-plus'
import {
  Connection, Brush, Box,
  FolderOpened, EditPen, DataLine, Download, Monitor, Plus, Delete,
  CircleCheck, Timer, Pointer, Refresh, Search, Upload, Flag, InfoFilled, Lock, Check, Key,
  ArrowUp, ArrowDown, Document, DocumentCopy, Coin, Folder, QuestionFilled, Warning, WarningFilled,
  Bell, FullScreen, Menu, Tickets
} from '@element-plus/icons-vue'
import AiMark from '../../common/AiMark.vue'
import NavIcon from '../../common/NavIcon.vue'

// 关于页的链接：许可全文与第三方声明都在主仓库里（与安装目录随包的 LICENSE /
// THIRD-PARTY-NOTICES.md 是同一份内容）；离线时点开会失败，属预期行为。
const REPO_URL = 'https://github.com/rick-works/dbmind'
const LICENSE_URL = REPO_URL + '/blob/master/LICENSE'
// 联系邮箱：写死在模板外层，中英文界面共用同一个地址
const CONTACT_EMAIL = '13604181707@163.com'
const THIRD_PARTY_URL = REPO_URL + '/blob/master/THIRD-PARTY-NOTICES.md'

/** 表单标签旁的问号提示：hover 出说明。界面不再平铺大段小字（看着乱），细节收进气泡里 */
const QHint = (props) => h(ElTooltip, { content: props.text, placement: 'top', showAfter: 120 },
  () => h(ElIcon, { class: 'q-ic' }, () => h(QuestionFilled)))
QHint.props = ['text']
// 连接下拉用全项目统一的那一个（分组 → 连接两级），与 SQL 编辑器 / 数据传输等页面同款样式
import ConnectionSelect from '../../common/ConnectionSelect.vue'
import { topMenuAll, topMenuCfg, toggleTopMenu, moveTopMenu } from '../../utils/topMenu'
import { getAppearance, saveAppearance, appearanceDefaults } from '../../utils/appearance'
import {
  opsTerminalPrefs, saveOpsTerminalSettings, resetOpsTerminalSettings,
  normalizeOpsTerminal, opsTerminalTheme, opsTerminalFontStack, OPS_TERMINAL_FONTS
} from '../../utils/opsTerminal'
// `LOCALES` 直接当语言选项用：它里面每个选项的 label 都写着自己的语言，不需要再包一层
import { LOCALES as localeOptions, locale, setLocale, t } from '../../utils/i18n'
import { formatSql, keywordCandidates, sqlKeywordPattern, ruleHasIndent } from '../../utils/sqlFormat'
import { saveGenerated } from '../../utils/useExportTask'
import { getAiConfig, saveAiConfig, aiChat, getPathSettings, savePathSettings, browseBackupDirs, getDriverMirror, saveDriverMirror, getDriverTypes, getDriverStatus, getDriverProgress, installDriver, uploadDriver, openLocalDir, getAiUsage, getSettings, putSetting, exportConfig, importConfig, clearSchemaCache, clearHistory, getLegacyTls, saveLegacyTls, getCacheItems, clearCaches, listConnections, getLogs, clearLogs, getMaskRules, saveMaskRules, listDatabases, listSchemas, listTables, listColumns, getFeatures } from '../../api'
import { readBackendSetting, writeBackendSettingNow } from '../../utils/backendPrefs'
// 表格里的打码用同一份配置（前端同算法）：设置页保存后顺手同步给 utils/masking 的缓存
import { setMaskConfig as applyMaskRules } from '../../utils/masking'
import { PAGE_SIZE_OPTIONS } from '../../utils/settings'
// 下拉宽度自适应（与 ConnectionSelect 内部同一套量法）
import { fitSelectWidth } from '../../utils/selectAutoWidth'
import { editorDefaults, queryDefaults, notifyDefaults, migrateEditor, reloadEditorSettings, reloadQuerySettings, persistUI, getQuerySettings } from '../../utils/settings'
// 界面尺寸：当前值由 utils/appearance.js 从 localStorage 读；改动即写 :root 的 CSS 变量并落盘，
// 所以顶栏/左侧树当场变化，不需要「保存」也不需要重启
const appearance = ref(getAppearance())
const onAppearanceChange = () => {
  const before = appearance.value.dataFontSize
  appearance.value = saveAppearance(appearance.value)
  // 正向联动：「数据视图表格」与编辑器的「结果表格字号」是同一件事的两个入口
  //（一个查结果、一个看表数据，值不一致时用户不知道该调哪个）—— 这边改了同步过去。
  if (appearance.value.dataFontSize !== before) editorForm.value.gridFontSize = appearance.value.dataFontSize
}
/** 一键恢复默认：把界面尺寸各项打回默认值（与编辑器页的「恢复默认」同一做法，改完立即生效） */
const resetAppearance = () => { appearance.value = saveAppearance({ ...appearanceDefaults }) }

// 「刷新结构缓存」要连**前端那份** localStorage 缓存一起清（内核缓存清了它还在也会显示旧清单）
import { clearSchemaCache as clearLocalSchemaCache } from '../../utils/schemaCache'
import DbLogo from '../../common/DbLogo.vue'
import {
  loadShortcuts, saveShortcuts, resetShortcutCache, SHORTCUT_DEFS, SHORTCUT_GROUPS,
  keysTokens, eventToKeys, setShortcutSuppressed
} from '../../utils/shortcuts'
import { APP_VERSION } from '../../version'
import logoMdUrl from '../../assets/logo-md.png'
import { rowKey } from '../../utils/rowKey'
import {
  getThemeSettings, saveThemeSettings, applyTheme, getResolvedTheme, onResolvedThemeChange
} from '../../utils/theme'

const props = defineProps({ modelValue: Boolean, initialTab: { type: String, default: '' } })
const emit = defineEmits(['update:modelValue'])

const visible = computed({
  get: () => props.modelValue,
  set: (v) => emit('update:modelValue', v)
})

// 页签只存 i18nKey，不存中文原文 —— 文案统一由字典给（见 utils/i18n.js）。
// 存一份中文再「顺便翻译」等于同一句话有两个真相，改文案时必然漏掉一处。
// 排序逻辑：**使用频率从高到低** —— 外观与日常操作（通用/主题/编辑器/格式化/查询）
// 在前，AI 与安全居中，系统级（驱动/存储/缓存）靠后，通知/快捷键/关于收尾
const tabs = [
  // 分组顺序：全局（语言/主题/AI/存储/缓存/运行日志/配置包）→ 服务器（运维策略）→ 数据库（界面/编辑/查询/安全/驱动/审计…）
  // 全局 = 与服务器、数据库功能无关的通用设置；界面尺寸、右侧工具栏、消息提示都跟着数据库工作区走，放「数据库」组
  { key: 'general', i18nKey: 'settings.tab.general', icon: Flag, group: 'global' },
  { key: 'ai', i18nKey: 'settings.tab.ai', icon: AiMark, group: 'global' },
  { key: 'paths', i18nKey: 'settings.tab.paths', icon: FolderOpened, group: 'global' },
  { key: 'cache', i18nKey: 'settings.tab.cache', icon: Delete, group: 'global' },
  { key: 'runtime', i18nKey: 'settings.tab.runtime', icon: Tickets, group: 'global' },
  { key: 'config', i18nKey: 'settings.tab.config', icon: FolderOpened, group: 'global' },
  // 服务器：终端外观 / 终端交互 / 文件与日志（与右侧各区块一一对应，不再挤在单个「服务器」页签里）
  { key: 'serverTerm', i18nKey: 'settings.tab.serverTerm', icon: Monitor, group: 'server' },
  { key: 'serverInteract', i18nKey: 'settings.tab.serverInteract', icon: Pointer, group: 'server' },
  { key: 'serverFiles', i18nKey: 'settings.tab.serverFiles', icon: Document, group: 'server' },
  // 数据库：界面尺寸 / 右侧工具栏 / 消息提示 + 数据库功能配置
  { key: 'appearance', i18nKey: 'settings.tab.appearance', icon: FullScreen, group: 'database' },
  { key: 'toolbar', i18nKey: 'settings.tab.toolbar', icon: Menu, group: 'database' },
  { key: 'notify', i18nKey: 'settings.tab.notify', icon: Bell, group: 'database' },
  { key: 'editor', i18nKey: 'settings.tab.editor', icon: EditPen, group: 'database' },
  { key: 'format', i18nKey: 'settings.tab.format', icon: Brush, group: 'database' },
  { key: 'query', i18nKey: 'settings.tab.query', icon: DataLine, group: 'database' },
  { key: 'safety', i18nKey: 'settings.tab.safety', icon: Lock, group: 'database' },
  // 数据脱敏：规则按「连接 + 库」配，管的是数据库数据发到 AI / MCP / 导出时的出口
  { key: 'mask', i18nKey: 'settings.tab.mask', icon: Key, group: 'database' },
  { key: 'mcp', i18nKey: 'settings.tab.mcp', icon: Connection, group: 'database' },
  // 快捷键：SQL 编辑器与数据表格的操作键位
  { key: 'shortcut', i18nKey: 'settings.tab.shortcut', icon: Pointer, group: 'database' },
  // 图标与数据库右侧工具栏「驱动管理」入口用同一个（utils/topMenu.js 里的 Box）——
  // 同一个功能在两处出现不同图标，用户要对两次才能确认是同一个地方
  { key: 'driver', i18nKey: 'settings.tab.driver', icon: Box, group: 'database' },
  { key: 'logs', i18nKey: 'settings.tab.logs', icon: Document, group: 'database' },
  // 关于放在最底部（单独一组、无分组标题，侧栏有余量时贴在底部）
  { key: 'about', i18nKey: 'settings.tab.about', icon: Monitor, group: 'about' }
]

// 侧栏分组：i18nKey 为空的分组不渲染标题
const TAB_GROUPS = [
  { key: 'global', i18nKey: 'settings.group.global' },
  { key: 'server', i18nKey: 'settings.group.server' },
  { key: 'database', i18nKey: 'settings.group.database' },
  { key: 'about', i18nKey: '' }
]
const tabGroups = computed(() => TAB_GROUPS
  .map((g) => ({ ...g, tabs: tabs.filter((t) => t.group === g.key) }))
  .filter((g) => g.tabs.length))

// 默认落在「通用」；若挂载时就已经带着 initialTab（SettingsView 是 defineAsyncComponent，
// 首页「AI 配置」直达 /main?open=aiSettings 时异步 chunk 加载完才挂载，props 此刻已是
// modelValue=true / initialTab='ai'，watch 不会因"没有变化"触发），直接以它作为初始页签。
const activeTab = ref(
  props.initialTab && tabs.some((t) => t.key === props.initialTab) ? props.initialTab : 'general'
)

// 「关于」页的版本说明：随每次发版更新（i18n 键 settings.about.releaseNote1..N）
const releaseOpen = ref(false) // 版本说明默认收起，点标题栏展开（卡片式下拉）

// 版本号三段（大版本.小版本.修订），缺失段补 0：APP_VERSION 形如 0.1.1
const verParts = computed(() => {
  const p = String(APP_VERSION || '0.0.0').split('.')
  return [p[0] || '0', p[1] || '0', p[2] || '0']
})

// 版本说明：按版本倒序（第一个为最新，标「最新」）。版本号从 1.0.0 起 —— 1.0.0 是首个
// 正式版，之后修 bug 只加修订号（1.0.1）、新增功能加小版本（1.1.0）、不兼容变更才加大版本（2.0.0）。
// 文案在 locales 里按 `settings.about.relN.version` / `relN.noteM` / `relN.level` 组织。
const releaseList = computed(() => {
  const out = []
  // 上限只是"防御性上界"，循环**遇到缺失键就 break** —— 所以放宽不会显示空条目，
  // 只会让更多版本能显示出来。原先写死 10 / 12，结果是：新增版本把它往前挤时，
  // 老版本被 10 截掉；而版本要点一旦超过 12 条（v1.2.20 就是 14 条），后两条永远不显示。
  for (let i = 1; i <= 40; i++) {
    const version = t(`settings.about.rel${i}.version`)
    if (!version || version === `settings.about.rel${i}.version`) break
    const notes = []
    for (let j = 1; j <= 20; j++) {
      const line = t(`settings.about.rel${i}.note${j}`)
      if (!line || line === `settings.about.rel${i}.note${j}`) break
      notes.push(line)
    }
    out.push({
      version,
      notes,
      level: t(`settings.about.rel${i}.level`),
      date: t(`settings.about.rel${i}.date`),
      latest: i === 1
    })
  }
  return out
})

// ---------- AI 用量（展示在「AI 服务」页签）----------
const usage = ref({})

/** AI 用量：知识库已独立成顶部导航的「知识库」工作台，这里只取「AI 服务」页签要展示的用量 */
const loadKnowledge = async () => {
  try { usage.value = (await getAiUsage(30)) || {} } catch (e) { /* ignore */ }
}

/**
 * 卡片标题里的「近 N 天」。
 *
 * `usage.days` 是**逐日明细数组**，不是天数 —— 早前直接渲染它，
 * Vue 会把数组序列化成 JSON，标题就变成「近 [{"calls":0,"date":"…"}] 天」（实测）。
 * 取明细条数才等于窗口天数；接口没给明细时退回请求时的 30 天。
 */
const usageRange = computed(() => {
  const list = Array.isArray(usage.value.days) ? usage.value.days.length : 0
  return list || 30
})

/**
 * 用量表末尾的合计行。
 *
 * 只合计**账本真实有的数据**：次数与 token 直接按模型求和；
 * 「活跃天数」不能用各模型天数相加（同一天两个模型各调一次会算成 2 天），
 * 统一取逐日明细里 calls>0 的天数 —— 与单个模型的口径一致。
 */
const usageTotals = computed(() => {
  const models = usageModels.value
  const days = Array.isArray(usage.value.days) ? usage.value.days : []
  const sum = (key) => models.reduce((n, m) => n + (Number(m[key]) || 0), 0)
  return {
    calls: sum('calls'),
    activeDays: days.filter((day) => (day.calls || 0) > 0).length,
    promptTokens: sum('promptTokens'),
    completionTokens: sum('completionTokens'),
    totalTokens: sum('totalTokens')
  }
})

/** 按模型的用量明细（后端已按总 token 降序排好）。老账本没有 models 字段 → 空数组，不报错。 */
const usageModels = computed(() => (Array.isArray(usage.value.models) ? usage.value.models : []))

/**
 * 表格行：账本里存的是**发出去的 API 模型串**（`deepseek-chat`），
 * 界面要显示用户自己在「模型服务」里起的名字（`DeepSeek 主力`）。
 *
 * 匹配顺序：先按配置里的 model 串，再按名字（配置里没填 model 时账本键就是名字）。
 * 都对不上说明这个模型已经被删掉/改名了 —— 那就老实显示账本里的键，
 * 不能因为找不到配置就把历史用量藏起来。
 */
const usageRows = computed(() => {
  const configured = Array.isArray(form.value.models) ? form.value.models : []
  return usageModels.value.map((row) => {
    const key = String(row.model || '').trim()
    const hit = configured.find((m) => {
      const api = String(m.model || '').trim()
      const name = String(m.name || '').trim()
      return (api && api === key) || (name && name === key)
    })
    const named = String(hit?.name || '').trim()
    return { ...row, apiModel: key, displayName: named || key }
  })
})

/**
 * 日均调用 = 调用次数 ÷ **该模型自己的**活跃天数。
 *
 * 不按窗口天数除：一个只在两天里用过的模型除以 30 天会显示成 6.7，
 * 看着像"几乎没在用"，而它那两天其实一天几十次。
 */
const perDayOf = (row) => {
  const days = Number(row?.activeDays) || 0
  if (!days) return '—'
  return ((Number(row.calls) || 0) / days).toFixed(1)
}

/** 次数的千分位；缺字段显示 —。 */
const fmtTokens = (n) => (n === 0 || n) ? Number(n).toLocaleString() : '—'

/**
 * token 数：**0 显示 —**，不是 0。
 * 模型商不回 usage 时账本里就是 0，写成 0 会被读成"这个模型不花钱"。
 */
const fmtTok = (n) => (Number(n) > 0 ? Number(n).toLocaleString() : '—')

// ---------- 主题 ----------
const themeForm = ref(getThemeSettings())
const themeResolved = ref(getResolvedTheme())
let offThemeChange = null
onMounted(() => {
  offThemeChange = onResolvedThemeChange((r) => { themeResolved.value = r })
  loadSendPref()
})
onBeforeUnmount(() => {
  if (offThemeChange) offThemeChange()
})
// 与 tabs 同理：这里只存键，文案交给字典（切换语言时模板读的是字典，会自动更新）
const themeOptions = [
  { mode: 'system', i18nKey: 'settings.theme.system', descKey: 'settings.theme.systemDesc' },
  { mode: 'light', i18nKey: 'settings.theme.light', descKey: 'settings.theme.lightDesc' },
  { mode: 'dark', i18nKey: 'settings.theme.dark', descKey: 'settings.theme.darkDesc' }
]
// 计算属性里用 t() 而不是 $t：`$t` 只在模板上下文里有
const systemModeText = computed(() =>
  t(themeResolved.value === 'dark' ? 'settings.theme.systemDark' : 'settings.theme.systemLight'))
const setThemeMode = (mode) => {
  themeForm.value.mode = mode
  applyTheme(mode)
  saveThemeSettings({ mode })
}

// ---------- AI 配置 ----------
// 「恢复默认」的**唯一来源**：表单初始化与恢复默认共用同一份常量，避免两处漂移。
// 下面这四组默认值与后端种子（storage.rs / seed_settings）和各自 loadXxx 的兜底值一致。
const aiDefaults = { enabled: false, models: [], privacyMode: 'allow', auditEnabled: false, contextWindow: 0 }
const form = ref({ ...aiDefaults })
const saving = ref(false)
const testingId = ref('')
const activeModelId = ref('')

// 页内子页签：基础 / 模型服务 / 用量统计。默认停在「基础」——
// 启用开关是这页的总闸，先看见它才知道下面配的模型有没有生效
const aiSubTabs = [
  { key: 'basic', i18nKey: 'settings.ai.groupBasic' },
  { key: 'model', i18nKey: 'settings.ai.groupModel' },
  { key: 'usage', i18nKey: 'settings.ai.usageTitle' }
]
const aiSubTab = ref('basic')

// 用 computed：模块级数组只在加载时求值一次，切换语言后预设名不会跟着变。
// 全部是 OpenAI 兼容端点（后端按 /chat/completions 调用）；国内厂商在前，海外在后
const presets = computed(() => [
  { name: 'DeepSeek', baseUrl: 'https://api.deepseek.com/v1', model: 'deepseek-chat' },
  { name: t('settings.ai.presetQwen'), baseUrl: 'https://dashscope.aliyuncs.com/compatible-mode/v1', model: 'qwen-plus' },
  { name: t('settings.ai.presetZhipu'), baseUrl: 'https://open.bigmodel.cn/api/paas/v4', model: 'glm-4-flash' },
  { name: 'Kimi', baseUrl: 'https://api.moonshot.cn/v1', model: 'moonshot-v1-8k' },
  { name: t('settings.ai.presetDoubao'), baseUrl: 'https://ark.cn-beijing.volces.com/api/v3', model: 'doubao-pro-32k' },
  { name: t('settings.ai.presetQianfan'), baseUrl: 'https://qianfan.baidubce.com/v2', model: 'ernie-4.0-turbo-8k' },
  { name: t('settings.ai.presetSpark'), baseUrl: 'https://spark-api-open.xf-yun.com/v1', model: 'generalv3.5' },
  { name: 'MiniMax', baseUrl: 'https://api.minimax.chat/v1', model: 'abab6.5s-chat' },
  { name: t('settings.ai.presetSiliconFlow'), baseUrl: 'https://api.siliconflow.cn/v1', model: 'Qwen/Qwen2.5-7B-Instruct' },
  { name: 'OpenAI', baseUrl: 'https://api.openai.com/v1', model: 'gpt-4o-mini' },
  { name: 'Gemini', baseUrl: 'https://generativelanguage.googleapis.com/v1beta/openai', model: 'gemini-2.0-flash' },
  { name: 'xAI', baseUrl: 'https://api.x.ai/v1', model: 'grok-3-mini' },
  { name: 'Groq', baseUrl: 'https://api.groq.com/openai/v1', model: 'llama-3.3-70b-versatile' },
  { name: 'OpenRouter', baseUrl: 'https://openrouter.ai/api/v1', model: 'openai/gpt-4o-mini' },
  { name: t('settings.ai.presetOllamaLocal'), baseUrl: 'http://localhost:11434/v1', model: 'qwen2.5' }
])

const genId = () => Math.random().toString(36).slice(2, 10)

const addModel = () => {
  const newModel = { id: genId(), name: '', baseUrl: '', apiKey: '', model: '', maxTokens: 0, embedding: false, temperature: 0.2 }
  form.value.models.push(newModel)
  activeModelId.value = newModel.id
  // 新建完跟着切到「模型服务」，否则在基础页点进来会看不到刚加的空模型
  aiSubTab.value = 'model'
}

const removeModel = (idx) => {
  const removed = form.value.models.splice(idx, 1)
  if (activeModelId.value && removed[0]?.id === activeModelId.value) {
    activeModelId.value = form.value.models[0]?.id || ''
  }
}

const removeModelById = (id) => {
  const idx = form.value.models.findIndex(m => m.id === id)
  if (idx !== -1) removeModel(idx)
}

const applyPreset = (idx, p) => {
  const m = form.value.models[idx]
  if (m) {
    m.baseUrl = p.baseUrl
    m.model = p.model
    if (!m.name) m.name = p.name
  }
}

/**
 * 提交给后端的载荷。
 * 后端 config.rs 用 `as_bool()` 读 embedding —— 必须发布尔值；
 * 早期发 'true'/'false' 字符串时 as_bool 恒失败，开关永远存成 false。
 */
const payload = () => ({
  ...form.value,
  models: (form.value.models || []).map(m => ({ ...m, embedding: !!m.embedding }))
})

/** 恢复默认：清掉 AI 配置（模型清单会一起没了，所以先确认一次），确认后立即落盘 */
const resetAi = async () => {
  try {
    await ElMessageBox.confirm(t('settings.ai.resetConfirm'), t('settings.editor.reset'), {
      type: 'warning', confirmButtonText: t('settings.editor.reset'), cancelButtonText: t('common.cancel')
    })
  } catch { return }
  form.value = { ...aiDefaults }
  await save()
}
const save = async () => {
  const names = form.value.models.map(m => m.name?.trim()).filter(Boolean)
  const dup = names.find((n, i) => names.indexOf(n) !== i)
  if (dup) {
    ElMessage.error(t('settings.ai.msgDupName', { name: dup }))
    return
  }
  saving.value = true
  try {
    await saveAiConfig(payload())
    // 已经开着的 AI 面板只在 onMounted 拉过一次配置（aiReady / 模型列表）：
    // 本地存完不广播，它就会一直按「未配置」不发请求，用户得关掉重开面板才生效
    try { window.dispatchEvent(new CustomEvent('dbmind-ai-changed')) } catch { /* 非浏览器环境忽略 */ }
    ElMessage.success(t('settings.ai.msgSaved'))
  } catch (e) {
    console.error('保存配置异常:', e)
    const detail = e && e.message ? e.message : String(e)
    ElMessage.error(t('settings.ai.msgSaveFailed', { detail }))
  } finally {
    saving.value = false
  }
}

const testActiveModel = async () => {
  const modelId = activeModelId.value
  if (!modelId) { ElMessage.warning(t('settings.ai.msgNoModel')); return }
  testingId.value = modelId
  try {
    await saveAiConfig(payload())
    try { window.dispatchEvent(new CustomEvent('dbmind-ai-changed')) } catch { /* 忽略 */ }
    const res = await aiChat({ system: t('settings.ai.testPrompt'), prompt: 'ping', modelId })
    if (res && res.success) {
      // 模型会把它收到的测试提示原样回一句，所以这条提示本身也要跟着语言走 ——
      // 否则英文界面下会弹出一句中文（模型只是照抄，不是界面漏翻）
      ElMessage.success(res.content
        ? t('settings.ai.msgTestOkWith', { detail: String(res.content).slice(0, 60) })
        : t('settings.ai.msgTestOk'))
    } else {
      ElMessage.error(t('settings.ai.msgTestError', { detail: (res && res.message) ? res.message : JSON.stringify(res) }))
    }
  } catch (e) {
    console.error('AI 测试连接异常:', e)
    let detail = ''
    if (e && e.message) detail = e.message
    else if (typeof e === 'string') detail = e
    else detail = String(e)
    ElMessage.error(t('settings.ai.msgTestFailed', { detail }))
  } finally {
    testingId.value = ''
  }
}

const load = async () => {
  try {
    const cfg = await getAiConfig()
    if (!cfg || typeof cfg !== 'object') {
      ElMessage.error(t('settings.ai.msgLoadBadShape'))
      return
    }
    const models = Array.isArray(cfg.models) ? cfg.models : []
    if (models.length === 0 && cfg.baseUrl) {
      // 兼容旧版单模型配置
      models.push({ id: genId(), name: t('settings.ai.defaultModelName'), baseUrl: cfg.baseUrl || '', apiKey: cfg.apiKey || '', model: cfg.model || '' })
    }
    form.value = {
      enabled: cfg.enabled,
      models,
      privacyMode: cfg.privacyMode || 'allow',
      auditEnabled: !!cfg.auditEnabled,
      contextWindow: Number(cfg.contextWindow) || 0
    }
    activeModelId.value = models[0]?.id || ''
  } catch (e) { ElMessage.error(t('settings.ai.msgLoadFailed', { detail: (e?.message || e?.toString?.() || t('common.unknownError')) })) }
}

// ---------- 字段脱敏（一份规则，三个出口各自开关） ----------
// 规则只有一份，出口分四种：发给大模型的内容（上下文样例行 + 智能体工具结果）、
// MCP 服务返回给外部客户端的数据、DBMind 自己的结果表格、导出的文件。
// 四处都靠同一份判定（后端 `dbmind_core::mask`，表格用前端同算法的 utils/masking.js），
// 才不会出现「设置里配了、某一处没生效」。
// 界面状态按「连接 + 库」分组：同一个库的字段规则放在一张卡片里，库/连接只选一次。
// 存下去仍然是后端那份扁平 rules（不改接口），进出各做一次分组/展平。
const maskForm = ref({ llm: false, mcp: false, grid: false, export: false, groups: [] })
const maskSaving = ref(false)
const maskSaved = ref(false)

/// 已配的规则条数（跨分组）：用来提示「配了规则但 AI 上下文出口没开」
const maskRuleCount = computed(() =>
  (maskForm.value.groups || []).reduce((n, group) => n + ((group.rules || []).length), 0)
)

/** 四个出口：key 与后端 `MaskConfig` 字段一一对应 */
const MASK_CHANNELS = [
  { key: 'llm', label: 'settings.mask.chLlm', hint: 'settings.mask.chLlmHint' },
  { key: 'mcp', label: 'settings.mask.chMcp', hint: 'settings.mask.chMcpHint' },
  { key: 'grid', label: 'settings.mask.chGrid', hint: 'settings.mask.chGridHint' },
  { key: 'export', label: 'settings.mask.chExport', hint: 'settings.mask.chExportHint' }
]
// AES 可解回去，密钥得让用户看得到（存在本机设置里，没人用 AES 时为空、这一行不显示）
const maskAesKey = ref('')
const maskConnections = ref([])

/** 内置处理方式：顺序即下拉顺序，默认第一项（都是常见做法，没有自造算法） */
const MASK_METHODS = ['md5', 'sha256', 'aes', 'star', 'last4']

/** 一键加入的常见敏感列：只收「列名足够特征化」的；`*name` 这类模糊模式加进去只会误伤正常字段 */
const MASK_COLUMN_PRESETS = [
  '*phone', '*mobile', 'id_card', 'idcard', 'id_no', 'id_number',
  '*email', '*password', '*passwd', '*token', '*secret',
  'bank_card', '*bank_account'
]

// 选项缓存：连接 → 库 → 模式 → 表 → 列。键里逐层带上层名字，
// 同一条连接被多条规则引用时只加载一次，换连接也不会串味。
const maskFeatures = reactive({})
const maskDbOptions = reactive({})
const maskSchemaOptions = reactive({})
const maskTableOptions = reactive({})
const maskColumnOptions = reactive({})
const maskKey = (...parts) => parts.map(part => part || '').join('|')

/** 有 Schema 层的引擎（PG / 金仓 / SQL Server / Oracle）才多画一个「模式」下拉 —— 名单跟 dialect.is_schema_aware 对齐 */
const maskNeedsSchema = (group) => maskFeatures[group.connectionId]?.supportsSchemas === true
const maskDbOptionsOf = (group) => maskDbOptions[group.connectionId] || []
const maskSchemaOptionsOf = (group) => maskSchemaOptions[maskKey(group.connectionId, group.database)] || []
const maskTableOptionsOf = (group, rule) => maskTableOptions[maskKey(group.connectionId, group.database, rule.schema)] || []
const maskColumnOptionsOf = (group, rule) => maskColumnOptions[maskKey(group.connectionId, group.database, rule.schema, rule.table)] || []

// 组件上的 key 用自增 uid：库里同名同列的两条规则也得各自独立渲染，索引当 key 会在删除时串行
let maskUid = 0
const nextMaskUid = () => ++maskUid

const newMaskRule = (patch = {}) => ({
  uid: nextMaskUid(),
  schema: '',
  table: '',
  column: '',
  method: 'md5',
  note: '',
  ...patch
})

const newMaskGroup = (patch = {}) => ({
  uid: nextMaskUid(),
  connectionId: '',
  database: '',
  rules: [newMaskRule()],
  ...patch
})

const normalizeMaskRule = (rule) => newMaskRule({
  schema: rule.schema || '',
  table: rule.table || '',
  column: rule.column || '',
  method: MASK_METHODS.includes(rule.method) ? rule.method : 'md5',
  note: rule.note || ''
})

/** 扁平规则 → 分组：按「连接 + 库」聚合，顺序按首次出现的先后，不重排用户的规则 */
const buildMaskGroups = (rules) => {
  const groups = []
  const byKey = new Map()
  for (const raw of rules || []) {
    const connectionId = raw.connectionId || ''
    const database = raw.database || ''
    const key = maskKey(connectionId, database)
    let group = byKey.get(key)
    if (!group) {
      group = newMaskGroup({ connectionId, database, rules: [] })
      byKey.set(key, group)
      groups.push(group)
    }
    group.rules.push(normalizeMaskRule(raw))
  }
  return groups
}

/** 分组 → 扁平规则（提交给后端的形状；空列名的行永远匹配不到东西，直接丢掉） */
const flattenMaskGroups = () => {
  const rules = []
  for (const group of maskForm.value.groups) {
    for (const rule of group.rules) {
      const column = (rule.column || '').trim()
      if (!column) continue
      rules.push({
        connectionId: group.connectionId,
        database: group.database,
        schema: rule.schema,
        table: rule.table,
        column,
        method: rule.method,
        note: rule.note
      })
    }
  }
  return rules
}

const loadMaskConnections = async () => {
  if (maskConnections.value.length) return
  try { maskConnections.value = (await listConnections()) || [] } catch { maskConnections.value = [] }
}

const loadMaskFeatures = async (connId) => {
  if (!connId || maskFeatures[connId] !== undefined) return
  try { maskFeatures[connId] = (await getFeatures(connId)) || {} } catch { maskFeatures[connId] = {} }
}

const loadMaskDbs = async (connId) => {
  if (!connId || maskDbOptions[connId]) return
  try { maskDbOptions[connId] = (await listDatabases(connId)) || [] } catch { maskDbOptions[connId] = [] }
}

const loadMaskSchemas = async (connId, database) => {
  const key = maskKey(connId, database)
  if (!connId || !database || maskSchemaOptions[key]) return
  try { maskSchemaOptions[key] = (await listSchemas(connId, database)) || [] } catch { maskSchemaOptions[key] = [] }
}

/** 表清单：有模式层的引擎要把 `库.模式` 作为 database 传（后端 split_db_schema 的约定） */
const loadMaskTables = async (connId, database, schema) => {
  const key = maskKey(connId, database, schema)
  if (!connId || !database || maskTableOptions[key]) return
  try {
    const list = await listTables(connId, schema ? `${database}.${schema}` : database)
    maskTableOptions[key] = (Array.isArray(list) ? list : [])
      .map(item => (typeof item === 'string' ? item : item.name))
      .filter(Boolean)
  } catch { maskTableOptions[key] = [] }
}

const loadMaskColumns = async (connId, database, schema, table) => {
  const key = maskKey(connId, database, schema, table)
  if (!connId || !database || !table || maskColumnOptions[key]) return
  try {
    const list = await listColumns(connId, schema ? `${database}.${schema}` : database, table)
    maskColumnOptions[key] = (Array.isArray(list) ? list : [])
      .map(item => (typeof item === 'string' ? item : item.name))
      .filter(Boolean)
  } catch { maskColumnOptions[key] = [] }
}

/** 已保存的规则：把这一组的库/模式/表/列都预取一遍，否则下拉里只有一个裸值、改不了 */
const prefetchMaskGroup = async (group) => {
  if (!group.connectionId) return
  await loadMaskFeatures(group.connectionId)
  loadMaskDbs(group.connectionId)
  if (!group.database) return
  if (maskNeedsSchema(group)) await loadMaskSchemas(group.connectionId, group.database)
  for (const rule of group.rules) {
    loadMaskTables(group.connectionId, group.database, rule.schema)
    if (rule.table) loadMaskColumns(group.connectionId, group.database, rule.schema, rule.table)
  }
}

const loadMaskRules = async () => {
  try {
    const data = await getMaskRules()
    maskForm.value = {
      llm: !!data.llm,
      mcp: !!data.mcp,
      grid: !!data.grid,
      export: !!data.export,
      groups: buildMaskGroups(data.rules)
    }
    // 规则变了就要重算表格里的打码（表格用的是这份配置的本地副本）
    applyMaskRules(data)
    maskAesKey.value = data.aesKey || ''
    maskForm.value.groups.forEach(prefetchMaskGroup)
  } catch (e) {
    ElMessage.error(t('settings.mask.msgLoadFailed', { detail: e?.message || String(e) }))
  }
}

/** 发送前预览：与 AiPanel 共用同一个 app_settings 键（localStorage 按端口隔离不可靠） */
const sendPreviewRequired = ref(false)
const loadSendPref = async () => {
  try {
    const all = await getSettings()
    const v = all?.['ai.sendPreview']
    sendPreviewRequired.value = v === true || v === 'true'
  } catch (e) { /* 老内核没这个键，默认不拦 */ }
}
const onSendPrefChange = async (v) => {
  try { await putSetting('ai.sendPreview', !!v) }
  catch (e) { ElMessage.error(t('settings.mask.msgPrefFailed', { detail: e?.message || String(e) })) }
}

/** 规则向导：常见敏感字段的列名 / 算法模板，省得用户从零想起该打哪一列。 */
const MASK_TEMPLATES = [
  { key: 'phone', nameKey: 'settings.mask.tplPhone', column: 'phone', method: 'md5' },
  { key: 'idcard', nameKey: 'settings.mask.tplIdcard', column: 'id_card', method: 'aes' },
  { key: 'email', nameKey: 'settings.mask.tplEmail', column: 'email', method: 'md5' },
  { key: 'name', nameKey: 'settings.mask.tplName', column: 'customer_name', method: 'last4' },
  { key: 'amount', nameKey: 'settings.mask.tplAmount', column: 'amount', method: 'star' }
]
const maskWizardOpen = ref(false)
const maskWizard = reactive({ template: 'phone', connectionId: '', database: '', table: '', column: '' })
const applyMaskWizard = () => {
  const tpl = MASK_TEMPLATES.find(x => x.key === maskWizard.template) || MASK_TEMPLATES[0]
  const column = String(maskWizard.column || tpl.column).trim()
  if (!column) { ElMessage.warning(t('settings.mask.wizardNeedColumn')); return }
  let group = maskForm.value.groups.find(g =>
    (g.connectionId || '') === maskWizard.connectionId && (g.database || '') === maskWizard.database)
  if (!group) {
    group = newMaskGroup({ connectionId: maskWizard.connectionId, database: maskWizard.database, rules: [] })
    maskForm.value.groups.push(group)
  }
  group.rules.push(newMaskRule({
    table: maskWizard.table, column, method: tpl.method, note: t(tpl.nameKey)
  }))
  maskWizardOpen.value = false
  ElMessage.success(t('settings.mask.msgWizardAdded', { column }))
}

/** 配置包导出 / 导入（团队共享偏好与规则；密钥、连接口令都不在里面） */
const configFileRef = ref(null)
const doExportConfig = async () => {
  const filename = `dbmind-config-${new Date().toISOString().slice(0, 10)}.json`
  const res = await saveGenerated({
    filename,
    types: [{ description: 'JSON', accept: { 'application/json': ['.json'] } }],
    title: t('settings.config.export'),
    // 选完目录才拉配置、生成内容：既保证"先选后导"，也不会白拉一次接口
    generate: async () => {
      const data = await exportConfig()
      return new Blob([JSON.stringify(data, null, 2)], { type: 'application/json' })
    }
  })
  if (res.canceled || !res.ok) return
  ElMessage.success(t('settings.config.exported'))
}
const triggerImportConfig = () => configFileRef.value?.click()
const onConfigFile = async (e) => {
  const file = e.target?.files?.[0]
  if (!file) return
  try {
    const data = JSON.parse(await file.text())
    if (data?.format !== 'dbmind-config' || !data.settings || typeof data.settings !== 'object') {
      throw new Error(t('settings.config.badFile'))
    }
    const res = await importConfig(data.settings)
    ElMessage.success(t('settings.config.imported', { n: res?.imported || 0 }))
    // 配置包会写多类 app_settings：只重拉发送偏好/脱敏规则的话，其它表单还停在旧值，
    // 用户随后点任意「保存」就会把旧值整表写回、覆盖刚导入的配置。全部重拉。
    await Promise.all([
      load(), loadPaths(), loadEditor(), loadQuery(), loadSafety(), loadMcp(),
      loadCache(), loadDriverList(), loadNotify(), loadKnowledge(),
      loadSendPref(), loadMaskRules()
    ])
    shortcutMap.value = loadShortcuts()
  } catch (err) { ElMessage.error(err?.message || String(err)) }
  finally { e.target.value = '' }
}

const addMaskGroup = () => {
  maskForm.value.groups.push(newMaskGroup())
}

const addRuleToGroup = (group) => {
  group.rules.push(newMaskRule())
}

const removeMaskGroup = (index) => {
  maskForm.value.groups.splice(index, 1)
}

const removeMaskRule = (group, index) => {
  group.rules.splice(index, 1)
}

const autoDetectMask = () => {
  // 预设列放到「全部连接 / 全部库」那一组里：它们本来就是通用列名，钉库只会在别处漏
  let group = maskForm.value.groups.find(item => !item.connectionId && !item.database)
  const existing = new Set(flattenMaskGroups().map(rule => (rule.column || '').trim().toLowerCase()))
  let added = 0
  for (const column of MASK_COLUMN_PRESETS) {
    if (existing.has(column)) continue
    if (!group) {
      group = newMaskGroup({ connectionId: '', database: '', rules: [] })
      maskForm.value.groups.push(group)
    }
    group.rules.push(newMaskRule({ column }))
    existing.add(column)
    added += 1
  }
  if (added) ElMessage.success(t('settings.mask.msgAutoAdded', { n: added }))
  else ElMessage.info(t('settings.mask.msgAutoNone'))
}

// 换连接：先取能力（决定要不要画「模式」），再拉库清单。等 features 回来再判断有没有模式层：
// 不等的话 supportsSchemas 还是 undefined，会把 PG/SQL Server 的模式清成空。
const onGroupConnChange = async (group) => {
  // 上层的值一变，组内每条规则的下层字段都成了「指向不存在对象」，统一清掉
  group.database = ''
  group.rules.forEach(rule => {
    rule.schema = ''
    rule.table = ''
    rule.column = ''
  })
  if (!group.connectionId) return
  await loadMaskFeatures(group.connectionId)
  loadMaskDbs(group.connectionId)
}

const onGroupDbChange = async (group) => {
  group.rules.forEach(rule => {
    rule.schema = ''
    rule.table = ''
    rule.column = ''
  })
  if (!group.database) return
  if (maskNeedsSchema(group)) await loadMaskSchemas(group.connectionId, group.database)
  // 组内所有规则的 schema 都刚被清空，表清单只需要拉一次（同一个 key）
  loadMaskTables(group.connectionId, group.database, '')
}

const onMaskSchemaChange = (group, rule) => {
  rule.table = ''
  rule.column = ''
  loadMaskTables(group.connectionId, group.database, rule.schema)
}

const onMaskTableChange = (group, rule) => {
  rule.column = ''
  loadMaskColumns(group.connectionId, group.database, rule.schema, rule.table)
}

const saveMask = async () => {
  maskSaving.value = true
  maskSaved.value = false
  try {
    const rules = flattenMaskGroups()
    // 密钥跟规则一起提交（后端原样存）；空值表示不改，后端会保留现有那把
    const res = await saveMaskRules({
      llm: maskForm.value.llm,
      mcp: maskForm.value.mcp,
      grid: maskForm.value.grid,
      export: maskForm.value.export,
      rules,
      aesKey: maskAesKey.value
    })
    // 表格用的是这份配置的本地副本：保存后立刻覆盖，不用等下次进设置页
    applyMaskRules({ ...res, rules, aesKey: res?.aesKey || maskAesKey.value })
    // 保存后按后端真正收下的内容重建分组：空列名的行、空组都会被清掉，界面与库里保持一致
    maskForm.value.groups = buildMaskGroups(rules)
    maskForm.value.groups.forEach(prefetchMaskGroup)
    // 有 AES 规则时后端会在保存时把密钥备好并带回，这里立刻显示出来
    if (res?.aesKey) maskAesKey.value = res.aesKey
    maskSaved.value = true
    ElMessage.success(t('settings.mask.msgSaved', { n: res?.count ?? rules.length }))
  } catch (e) {
    ElMessage.error(t('settings.mask.msgSaveFailed', { detail: e?.message || String(e) }))
  } finally {
    maskSaving.value = false
  }
}

const copyAesKey = async () => {
  if (!maskAesKey.value) return
  try {
    await navigator.clipboard.writeText(maskAesKey.value)
    ElMessage.success(t('settings.mask.aesKeyCopied'))
  } catch {
    ElMessage.error(t('settings.mask.aesKeyCopyFailed'))
  }
}

/** 随机生成一把 32 字节密钥（base64）：想换掉默认值又不想自己起口令时用 */
const randomAesKey = () => {
  const bytes = new Uint8Array(32)
  if (window.crypto?.getRandomValues) window.crypto.getRandomValues(bytes)
  else for (let i = 0; i < bytes.length; i += 1) bytes[i] = Math.floor(Math.random() * 256)
  maskAesKey.value = btoa(String.fromCharCode(...bytes))
}

// ---------- 存储路径 ----------
/** 数据目录迁移已接入（后端：快照 + 复制 + 指针文件，热切换立即生效）；驱动跟着数据目录走，不单独设置 */
const pathInfo = ref({ os: '', osLabel: '', homeDir: '', defaultDataDir: '', defaultDriverDir: '', dataDir: '', driverDir: '', pluginDir: '' })
const pathForm = ref({ dataDir: '' })
const savingPath = ref(false)
const osTagText = computed(() => ({ windows: 'Windows', mac: 'macOS', linux: 'Linux', other: t('settings.paths.osOther') }[pathInfo.value.os] || t('settings.paths.osUnknown')))

const loadPaths = async () => {
  try {
    const info = await getPathSettings()
    pathInfo.value = info
    pathForm.value = { dataDir: info.dataDir }
    // 空 = 用默认目录；有值 = 用户指定过
  } catch (e) { ElMessage.error(t('settings.paths.msgLoadFailed', { detail: (e?.message || e?.toString?.() || t('common.unknownError')) })) }
}

const resetDataDir = () => { pathForm.value.dataDir = pathInfo.value.defaultDataDir }

/**
 * 迁移数据目录。
 *
 * 后端语义（sys.rs 的 prepare_and_open）：元数据库做一致性快照、驱动整目录复制到目标、
 * 写下「指针文件」，然后**热切换引擎** —— 立即生效，不用重启（旧引擎的宿主 JVM 由内核回收）。
 * 切换完成后整页刷新一次：连接树等 SPA 状态要重新从新引擎拉取。
 */
const savePaths = async () => {
  const target = (pathForm.value.dataDir || '').trim()
  if (!target || target === pathInfo.value.dataDir) return
  try {
    await ElMessageBox.confirm(
      t('settings.paths.migrateConfirm', { dir: target }),
      t('settings.paths.save'),
      { type: 'warning', confirmButtonText: t('common.confirm'), cancelButtonText: t('common.cancel'), closeOnClickModal: false }
    )
  } catch { return }
  savingPath.value = true
  try {
    const info = await savePathSettings({ dataDir: target })
    ElMessage.success(t('settings.paths.migrated', { dir: info.dataDir }))
    // 引擎已热切换，但页面上的连接树 / 标签页等状态还来自旧引擎 —— 整页刷新拉新
    setTimeout(() => { window.location.reload() }, 1200)
  } catch (e) { ElMessage.error(e?.message || e?.toString?.() || t('common.unknownError')) }
  savingPath.value = false
}

// ---------- localStorage 配置（默认值统一来自 utils/settings.js） ----------
const editorForm = ref({ ...editorDefaults, sqlKeywordRules: [] })
// 只有**成功读取**过设置才允许落盘（见下方那个 deep watcher）。
// 理由：loadEditor 抛错时表单会被兜底成一组默认值，这时只要表单发生任何一次改动，
// watcher 就会把这组默认值写回 localStorage —— 用户的编辑器设置（含关键字排版规则）就没了。
// "读失败 → 写默认值"是设置被清空最经典的一条链路。
let editorLoaded = false
// 载入时「结果表格字号」的值：只有用户**真的改了**它，才回写外观页的「数据视图表格」。
// 不加这个快照的话，Vue 的 watch 是异步的——等它触发时 editorLoaded 已是 true，
// 于是"载入设置"这一步也会被当成用户修改，把外观页刚调好的值又按旧值盖回去（用户踩过）。
let editorLoadedGridFs = null
const loadEditor = () => {
  try {
    const raw = JSON.parse(localStorage.getItem('dbmind_editor') || '{}')
    // 一次性迁移：旧默认值 autoSave=true 已改为 false，清理遗留的旧缓存
    if (raw.autoSave === true && !raw._asMigrated) {
      delete raw.autoSave
      raw._asMigrated = true
      localStorage.setItem('dbmind_editor', JSON.stringify(raw))
    }
    // 一次性迁移：历史「关键字串+排版」/ v2 规则 → v3 结构（{kw, cs, ly}），并清理已下线全局开关
    migrateEditor(raw)
    const rules = Array.isArray(raw.sqlKeywordRules)
      ? raw.sqlKeywordRules.map((r) => ({
        kw: (r && r.kw) || '',
        cs: (r && r.cs) === 'keep' ? 'keep' : (r && r.cs) === 'lower' ? 'lower' : 'upper',
        ly: ['none', 'clause', 'join', 'afterBreak', 'afterBreakIndent', 'setop'].includes(r && r.ly) ? r.ly : 'none',
        // 关键字级缩进宽度：留空/越界一律当作"未配置"（undefined，不写这个键）交给全局；
        // **0 是合法值**（该关键字不缩进），只有空值/非数字/超出 0~12 才丢弃
        iw: (r && String(r.iw ?? '').trim() !== '' && Number.isFinite(Math.round(Number(r.iw)))
          && Math.round(Number(r.iw)) >= 0 && Math.round(Number(r.iw)) <= 12)
          ? Math.round(Number(r.iw))
          : undefined
      }))
      : []
    editorForm.value = { ...editorDefaults, ...raw, sqlKeywordRules: rules }
    editorLoadedGridFs = editorForm.value.gridFontSize
    editorLoaded = true
  } catch (e) {
    editorForm.value = { ...editorDefaults, sqlKeywordRules: [] }
    editorLoadedGridFs = editorForm.value.gridFontSize
    // 读不出来就**说出来**：以前这里是静默兜底，界面上看着像"从来没配过"，
    // 用户根本不知道自己的设置为什么会不见（见 editorLoaded 的注释）
    console.error('[settings] 读取编辑器设置失败：', e)
    try { ElMessage.warning(t('settings.editor.loadFailed')) } catch { }
  }
}
// **改完即生效**：用户最常踩的坑就是切了开关没点保存，回去看编辑器"没反应"。
// 深度监听静默落盘 + 热更新（落盘与刷新只在这一处做），「保存」按钮仅作显式确认。
watch(editorForm, () => {
  // 没成功读过设置就不写：否则"读失败兜底出的默认值"会被一次改动落盘，覆盖掉用户的全部配置
  if (!editorLoaded) return
  persistUI('dbmind_editor', JSON.stringify(editorForm.value))
  // 反向联动：编辑器里的「结果表格字号」同样写回界面尺寸的「数据视图表格」（见 onAppearanceChange）
  // 反向联动只认"用户改的"：与载入时的快照比，一样就说明这次是加载，不动外观页的值
  if (editorForm.value.gridFontSize !== editorLoadedGridFs) {
    editorLoadedGridFs = editorForm.value.gridFontSize
    appearance.value = saveAppearance({ ...appearance.value, dataFontSize: editorForm.value.gridFontSize })
  }
  reloadEditorSettings()
}, { deep: true })
const saveEditor = () => {
  ElMessage.success(t('settings.editor.msgSaved'))
}
const resetEditor = () => { editorForm.value = { ...editorDefaults, sqlKeywordRules: [] }; saveEditor() }
editorLoadedGridFs = editorForm.value.gridFontSize

// ---------- 关键字排版规则（SQL 格式化） ----------
// 每条规则 = { kw: 关键字/短语, cs: upper=大写 | lower=小写 | keep=保持原样, ly: 排版方式 }
const kwLyValues = ['none', 'clause', 'join', 'afterBreak', 'afterBreakIndent', 'setop']
const kwLyLabel = (ly) => ({
  none: t('settings.format.lyNone'),
  clause: t('settings.format.lyClause'),
  join: t('settings.format.lyJoin'),
  afterBreak: t('settings.format.lyAfterBreak'),
  afterBreakIndent: t('settings.format.lyAfterBreakIndent'),
  setop: t('settings.format.lySetop')
})[ly] || t('settings.format.lyNone')
const kwCsLabel = (cs) => (cs === 'keep' ? t('settings.format.casePreserve') : (cs === 'lower' ? t('settings.format.caseLower') : t('settings.format.caseUpper')))
// 新规则不带 iw（= 跟随全局缩进宽度）；只有排到「带缩进」时那一列才可编辑
const addKeywordRule = () => { editorForm.value.sqlKeywordRules.push({ kw: '', cs: 'upper', ly: 'none' }) }
const removeKeywordRule = (index) => { editorForm.value.sqlKeywordRules.splice(index, 1) }
// 清空 = 跟随全局：el-input-number 清空时给的是 null/undefined，统一收敛成"不写这个键"，
// 免得落盘成 null 后又要在格式化里多判一次。**0 是合法值**（该关键字不缩进），必须留下。
const onIndentChange = (rule, v) => {
  const n = Math.round(Number(v))
  rule.iw = String(v ?? '').trim() !== '' && Number.isFinite(n) && n >= 0 && n <= 12 ? n : undefined
}

// 关键字候选：标准 SQL 关键字（含常用短语）的去重列表，输入时实时过滤；
// 其它方言专属关键字（如 T-SQL 的 TOP）也可直接手输，规则在对应连接的编辑器中仍会生效。
const kwCandidates = computed(() => keywordCandidates('sql'))
const queryKwSuggestions = (query, cb) => {
  const q = String(query || '').trim().toUpperCase()
  const hit = q ? kwCandidates.value.filter((w) => w.includes(q)) : kwCandidates.value
  cb(hit.slice(0, 60).map((w) => ({ value: w })))
}

// SQL 格式化动态预览（实时响应配置变化）
// 效果预览：统一渲染同一段示例 SQL。若配置了关键字排版规则，规则直接套用在这段示例上，
// 效果体现在排版里，且被规则管理的关键字会做醒目高亮；关键字不在示例中时仅在备注里提示。
const fmtDemoSql = "select u.id,u.name,count(o.id) as cnt,coalesce(u.age,0) as age from users u join orders o on o.user_id=u.id where u.age>18 and o.status='paid' group by u.id,u.name,u.age order by cnt desc limit 10;"
// 预览用：转义 HTML，并对关键字做语法高亮（内置关键字 + 自定义规则关键字，自定义的更醒目）
const escHtml = (s) => String(s).replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;')
const escapeReg = (s) => String(s).replace(/[.*+?^${}()|[\]\\]/g, '\\$&')
const previewSql = computed(() => {
  const f = editorForm.value
  const rules = (Array.isArray(f.sqlKeywordRules) ? f.sqlKeywordRules : []).filter((r) => r && String(r.kw || '').trim())
  const kwList = rules.map((r) => String(r.kw).trim()).filter(Boolean)
  // 关键字高亮正则：一次构造，同时覆盖内置关键字 + 自定义关键字（预览固定按标准 SQL）
  const kwRe = sqlKeywordPattern('sql', kwList)
  const hl = (text) => text.replace(kwRe, (m) => {
    const up = m.toUpperCase()
    const isCustom = kwList.some((k) => k.split(/\s+/).some((p) => p.toUpperCase() === up))
    return `<span class="${isCustom ? 'fmt-kw-hl' : 'fmt-sql-kw'}">${m}</span>`
  })
  // 始终渲染同一段示例 SQL：无规则走默认排版；有规则则整段套用规则后再格式化
  let out = fmtDemoSql
  try { out = formatSql(fmtDemoSql, f) } catch (e) { /* 格式化失败则保留原文 */ }
  const rendered = hl(escHtml(out))
  if (!rules.length) return rendered
  // 顶部备注列出生效规则；关键字不在示例 SQL 中出现时给出提示，避免误以为规则未生效
  const outUp = out.toUpperCase()
  const notes = rules.map((r) => {
    const k = String(r.kw).trim()
    const cs = r.cs === 'lower' ? 'lower' : (r.cs === 'keep' ? 'keep' : 'upper')
    const ly = kwLyValues.includes(r.ly) ? r.ly : 'none'
    const visible = k.split(/\s+/).every((w) => new RegExp(`\\b${escapeReg(w.toUpperCase())}\\b`).test(outUp))
    return `<span class="fmt-preview-note">${t('settings.format.previewNote', { kw: escHtml(k), cs: kwCsLabel(cs), ly: kwLyLabel(ly) })}${visible ? '' : t('settings.format.previewAbsent')}</span>`
  })
  return notes.join('\n') + '\n' + rendered
})

const queryForm = ref({ ...queryDefaults })
const loadQuery = async () => {
  // 走共享读取口而**不是**直接读 localStorage：默认值迁移（分页 200 → 1000）在
  // getQuerySettings 里做一次性处理，绕过它的话「启动水合把 200 写回本地缓存」
  // 之后设置页又显示回 200
  try { queryForm.value = { ...getQuerySettings() } } catch { queryForm.value = { ...queryDefaults } }
  // 超时/上限/历史保留与缓存 TTL 存**后端**：以服务端为准盖掉占位默认值（拿不到就维持默认）
  try {
    const s = await getSettings()
    const num = (key, fallback) => {
      const n = Number(s?.[key])
      return Number.isFinite(n) && n >= 0 ? n : fallback
    }
    queryForm.value.timeoutSecs = num('query.timeoutSecs', queryForm.value.timeoutSecs)
    queryForm.value.cacheTtlSecs = num('schema.ttlSecs', queryForm.value.cacheTtlSecs)
    queryForm.value.maxRows = num('query.maxRows', queryForm.value.maxRows)

    logLevel.value = (s?.['log.level'] || 'info').trim()
  } catch { /* 后端拿不到就维持本地默认（离线/降级也不该挡住设置页） */ }
}
// 「安全确认」迁到安全页签后，勾选也必须**即时持久化**（不能要求用户去查询页签点保存）
watch(queryForm, () => {
persistUI('dbmind_query', JSON.stringify({ pageSize: queryForm.value.pageSize, confirmDanger: queryForm.value.confirmDanger, nullStyle: queryForm.value.nullStyle }))
reloadQuerySettings()
}, { deep: true })
const saveQuery = async () => {
  // 本地两项由上面的 watch 即时落盘，这里只负责后端几项（改完即时生效）
  // 后端几项：改完即时生效（执行入口每次读、保留策略改完立即清一遍）
  try {
    await putSetting('query.timeoutSecs', Math.round(queryForm.value.timeoutSecs))
    await putSetting('schema.ttlSecs', Math.round(queryForm.value.cacheTtlSecs))
    await putSetting('query.maxRows', Math.round(queryForm.value.maxRows))

  } catch (e) {
    ElMessage.error(t('settings.query.msgSaveFailed', { detail: (e?.message || t('common.unknownError')) }))
    return
  }
  ElMessage.success(t('settings.query.msgSaved'))
}
const resetQuery = async () => {
  queryForm.value = { ...queryDefaults }
  await saveQuery()
}

/** 清空查询历史（后端整表清空 —— 没有"只删一条"的接口，确认框里把话说死） */
const onClearHistory = async () => {
  try {
    await ElMessageBox.confirm(t('settings.query.clearHistoryConfirm'), t('settings.query.clearHistory'), {
      type: 'warning', confirmButtonText: t('common.delete'), cancelButtonText: t('common.cancel'), closeOnClickModal: false
    })
  } catch { return }
  try {
    await clearHistory()
    ElMessage.success(t('settings.query.historyCleared'))
  } catch (e) { ElMessage.error(t('settings.query.msgSaveFailed', { detail: (e?.message || t('common.unknownError')) })) }
}

/** 刷新结构缓存：前端那份 localStorage 缓存与内核缓存要**一起**清，少一半都会看到旧清单 */
const onRefreshCache = async () => {
  try {
    await clearSchemaCache()
    clearLocalSchemaCache()
    ElMessage.success(t('settings.query.cacheRefreshed'))
  } catch (e) { ElMessage.error(t('settings.query.msgSaveFailed', { detail: (e?.message || t('common.unknownError')) })) }
}

// ===== 安全与会话（全部存后端 app_settings；安全开关与会话上限改动即时生效） =====
// protectProduction 默认 true：与后端种子（storage.rs 的 seed_settings）保持一致，
// 否则首次加载、或后端暂时读不到时，开关会显示成"关"，与内核实际策略不符。
const safetyDefaults = { protectProduction: true, aiWriteEnabled: false, maxSessions: 32, idleMinutes: 0, tunnelIdleMinutes: 30, allowLegacyTls: true, blockDangerous: false, maxWriteRows: 0, monthlyTokens: 0, budgetDowngrade: true, cheapModel: '' }
const safetyForm = ref({ ...safetyDefaults })

// ---------- MCP 服务 ----------
// 配置存后端 app_settings：MCP 壳**每次工具调用都现读**，保存后下一次调用即生效，不用重启客户端
const mcpDefaults = { defaultConnection: '', defaultDatabase: '', maxRows: 2000, timeoutSecs: 30, toolsStructure: true, toolsQuery: true, toolsHistory: true }
const mcpForm = ref({ ...mcpDefaults })
const connOptions = ref([])
/** 设置里存的是连接**名字**（配置文件可读，老数据也是名字），而 ConnectionSelect 认的是 id ——
    这里做一次双向映射，两边各自保持自己的口径 */
const mcpConnId = computed({
  get: () => {
    const name = mcpForm.value.defaultConnection
    if (!name) return ''
    return connOptions.value.find(c => c.name === name)?.id || ''
  },
  set: (id) => {
    mcpForm.value.defaultConnection = connOptions.value.find(c => c.id === id)?.name || ''
  },
})
/** 「默认库 / 模式」的下拉项与联动。
    SQL Server / PG / Kingbase 的库下面还有一层模式（存成 `库.模式`），其余类型只有库 ——
    用 /features 的 supportsSchemas 判定，不硬编码类型名（与脱敏页签同一口径）。 */
const mcpDbOptions = ref([])
const mcpDbLoading = ref(false)
const mcpSchemaOptions = ref([])
const mcpSchemaLoading = ref(false)
const mcpFeatures = ref({})
/** 界面上拆成两个选择框，设置里仍然只存一个字符串（库 或 库.模式） */
const mcpDbPick = ref('')
const mcpSchemaPick = ref('')
/** 两个下拉的宽度跟着选中值走（el-select 自己没有自适应，得按文本量 —— 见 utils/selectAutoWidth） */
const mcpDbRef = ref(null)
const mcpSchemaRef = ref(null)
const fitMcpScopeWidths = () => {
  nextTick(() => {
    // 文字按选中值传（读 DOM 在首帧可能是空的，见 utils/selectAutoWidth）
    fitSelectWidth(mcpDbRef.value?.$el, { min: 130, max: 300, text: mcpDbPick.value || '' })
    if (mcpSchemaRef.value) fitSelectWidth(mcpSchemaRef.value.$el, { min: 92, max: 180, text: mcpSchemaPick.value || '' })
  })
}
const mcpNeedsSchema = computed(() => mcpFeatures.value?.supportsSchemas === true)
/** 回显期间屏蔽下面那些 watch：它们会清空选择并自动补一个默认模式，把回显的值覆盖掉 */
let mcpHydrating = false

/** `库.模式` → [库, 模式]；不分层的类型整串都是库名 */
const splitDbSchema = (raw, needSchema) => {
  const text = String(raw || '')
  if (!needSchema) return [text, '']
  const at = text.indexOf('.')
  if (at <= 0 || at === text.length - 1) return [text, '']
  return [text.slice(0, at), text.slice(at + 1)]
}

/** 两个下拉 → 设置值（MCP 壳那边按 `库.模式` 拆成 database + schema） */
const syncMcpDatabase = () => {
  if (mcpHydrating) return
  const db = mcpDbPick.value
  if (!db) { mcpForm.value.defaultDatabase = ''; return }
  mcpForm.value.defaultDatabase = (mcpNeedsSchema.value && mcpSchemaPick.value)
    ? `${db}.${mcpSchemaPick.value}`
    : db
}

const loadMcpDatabases = async (connName) => {
  mcpDbOptions.value = []
  mcpSchemaOptions.value = []
  mcpFeatures.value = {}
  if (!connName) return
  const conn = connOptions.value.find(c => c.name === connName)
  if (!conn?.id) return
  mcpDbLoading.value = true
  try {
    const [list, features] = await Promise.all([
      listDatabases(conn.id).catch(() => []),
      getFeatures(conn.id).catch(() => ({})),
    ])
    mcpDbOptions.value = (Array.isArray(list) ? list : [])
      .map(d => (typeof d === 'string' ? d : (d?.name || '')))
      .filter(Boolean)
    mcpFeatures.value = features || {}
  } catch {
    // 库清单只是下拉的便利项：连不上不该让设置页报错，用户仍能手输
    mcpDbOptions.value = []
  } finally {
    mcpDbLoading.value = false
  }
}

const loadMcpSchemas = async (connName, database) => {
  mcpSchemaOptions.value = []
  if (!connName || !database) return
  const conn = connOptions.value.find(c => c.name === connName)
  if (!conn?.id) return
  mcpSchemaLoading.value = true
  try {
    const list = await listSchemas(conn.id, database).catch(() => [])
    mcpSchemaOptions.value = (Array.isArray(list) ? list : [])
      .map(s => (typeof s === 'string' ? s : (s?.name || s?.schema || '')))
      .filter(Boolean)
  } finally {
    mcpSchemaLoading.value = false
  }
}

// 换默认连接：库与模式一起清空（否则会留一个属于旧连接的库名），再重拉清单
watch(() => mcpForm.value.defaultConnection, async (name) => {
  if (mcpHydrating) return
  mcpDbPick.value = ''
  mcpSchemaPick.value = ''
  mcpForm.value.defaultDatabase = ''
  await loadMcpDatabases(name)
})

// 换库：重拉模式并预选 dbo（没有就第一个）—— SQL Server 绝大多数对象在 dbo
watch(mcpDbPick, async (db) => {
  if (mcpHydrating) return
  mcpSchemaPick.value = ''
  if (mcpNeedsSchema.value && db) {
    await loadMcpSchemas(mcpForm.value.defaultConnection, db)
    if (mcpSchemaOptions.value.length) {
      mcpSchemaPick.value = mcpSchemaOptions.value.includes('dbo') ? 'dbo' : mcpSchemaOptions.value[0]
    }
  }
  syncMcpDatabase()
})

watch(mcpSchemaPick, syncMcpDatabase)

// 选中值 / 模式层有无 一变就重量一次宽度（DOM 文本在 nextTick 后才更新）
watch([mcpDbPick, mcpSchemaPick, mcpNeedsSchema], fitMcpScopeWidths)
const loadMcp = async () => {
  try {
    const [s, conns] = await Promise.all([getSettings(), listConnections().catch(() => [])])
    connOptions.value = Array.isArray(conns) ? conns : []
    const str = (key, fallback) => (typeof s?.[key] === 'string' && s[key] !== '' ? s[key] : fallback)
    mcpForm.value.defaultConnection = str('mcp.defaultConnection', '')
    mcpForm.value.defaultDatabase = str('mcp.defaultDatabase', '')
    mcpForm.value.maxRows = Number(s?.['mcp.maxRows']) > 0 ? Number(s['mcp.maxRows']) : 2000
    mcpForm.value.timeoutSecs = Number(s?.['mcp.timeoutSecs']) > 0 ? Number(s['mcp.timeoutSecs']) : 30
    const flag = (key, fallback) => (s?.[key] === 'true' || s?.[key] === '1' ? true : (s?.[key] === 'false' || s?.[key] === '0' ? false : fallback))
    mcpForm.value.toolsStructure = flag('mcp.toolsStructure', true)
    mcpForm.value.toolsQuery = flag('mcp.toolsQuery', true)
    mcpForm.value.toolsHistory = flag('mcp.toolsHistory', true)
    // 回显「库 / 模式」：要等 features 回来才知道该不该按 `库.模式` 拆
    mcpHydrating = true
    await loadMcpDatabases(mcpForm.value.defaultConnection)
    const [dbPick, schemaPick] = splitDbSchema(mcpForm.value.defaultDatabase, mcpNeedsSchema.value)
    mcpDbPick.value = dbPick
    mcpSchemaPick.value = schemaPick
    if (mcpNeedsSchema.value && dbPick) await loadMcpSchemas(mcpForm.value.defaultConnection, dbPick)
    await nextTick()
    mcpHydrating = false
    // 回显完再量一次：打开设置页时两个框就该按内容撑开，而不是等用户改一次才变
    fitMcpScopeWidths()
  } catch (e) {
    ElMessage.error(t('settings.query.msgSaveFailed', { detail: (e?.message || t('common.unknownError')) }))
  }
}
/** 恢复默认：打回 MCP 服务的出厂值并立即落盘 */
const resetMcp = async () => {
  mcpForm.value = { ...mcpDefaults }
  mcpDbPick.value = ''
  mcpSchemaPick.value = ''
  mcpDbOptions.value = []
  mcpSchemaOptions.value = []
  await saveMcp()
}
const saveMcp = async () => {
  try {
    // 两个下拉是「库 + 模式」，保存前合回一个字符串（`库.模式`）
    syncMcpDatabase()
    await putSetting('mcp.defaultConnection', mcpForm.value.defaultConnection || '')
    await putSetting('mcp.defaultDatabase', mcpForm.value.defaultDatabase || '')
    await putSetting('mcp.maxRows', Math.round(mcpForm.value.maxRows))
    await putSetting('mcp.timeoutSecs', Math.round(mcpForm.value.timeoutSecs))
    await putSetting('mcp.toolsStructure', mcpForm.value.toolsStructure)
    await putSetting('mcp.toolsQuery', mcpForm.value.toolsQuery)
    await putSetting('mcp.toolsHistory', mcpForm.value.toolsHistory)
  } catch (e) {
    ElMessage.error(t('settings.query.msgSaveFailed', { detail: (e?.message || t('common.unknownError')) }))
    return
  }
  ElMessage.success(t('settings.mcp.msgSaved'))
}
// 终端偏好（终端外观/交互 + 远程文件/日志字号）：纯前端偏好，localStorage 为主并镜像到
// app_settings（ui.opsTerminal）；控件改动即保存并生效（HostDetail 的 xterm 会热更新）。
const terminalForm = reactive({ ...opsTerminalPrefs.value })
const terminalFontOptions = computed(() => {
  const list = [...OPS_TERMINAL_FONTS]
  const cur = (terminalForm.fontFamily || '').trim()
  if (cur && !list.includes(cur)) list.unshift(cur)
  return list
})
const terminalPreviewStyle = computed(() => {
  const p = normalizeOpsTerminal(terminalForm)
  const th = opsTerminalTheme(p.theme)
  return {
    fontFamily: opsTerminalFontStack(p.fontFamily),
    fontSize: p.fontSize + 'px',
    lineHeight: String(p.lineHeight),
    background: th.background,
    color: th.foreground,
    '--pv-green': th.green,
    '--pv-dim': th.brightBlack
  }
})
const terminalCursorColor = computed(() => opsTerminalTheme(terminalForm.theme).cursor)
const syncTerminalForm = () => { Object.assign(terminalForm, opsTerminalPrefs.value) }
const resetTerminalPrefs = () => {
  resetOpsTerminalSettings()
  syncTerminalForm()
  ElMessage.success(t('settings.server.msgReset'))
}
watch(terminalForm, (v) => {
  const next = normalizeOpsTerminal(v)
  if (JSON.stringify(next) === JSON.stringify(opsTerminalPrefs.value)) return
  saveOpsTerminalSettings(next)
  if (JSON.stringify(next) !== JSON.stringify({ ...v })) syncTerminalForm()
}, { deep: true })
// 首屏水合（dbmind-ui-hydrated）或其它入口改动偏好后，表单跟着刷新
watch(opsTerminalPrefs, (v) => {
  if (JSON.stringify(normalizeOpsTerminal(terminalForm)) === JSON.stringify(v)) return
  syncTerminalForm()
})

const loadSafety = async () => {
  try {
    const [s, tls] = await Promise.all([getSettings(), getLegacyTls().catch(() => null)])
    // ⚠️ `num` 必须定义在**第一次使用之前**：原先它写在下方，`maxWriteRows` 那行先调用了它
    // → TDZ 抛 ReferenceError → 整个 try 被 catch 吞掉 → 表单永远停在默认值
    //（表象是"设置页显示的开关/数字与实际生效的对不上，一保存还把用户的设置覆盖成默认"）。
    const num = (key, fallback) => {
      const n = Number(s?.[key])
      return Number.isFinite(n) && n >= 0 ? n : fallback
    }
    const flag = (key, fallback) => (s?.[key] === 'true' || s?.[key] === '1') ? true : (s?.[key] === 'false' || s?.[key] === '0' ? false : fallback)
    // 兜底取 true：与后端种子一致（生产保护默认开启）
    safetyForm.value.protectProduction = flag('safety.protectProduction', true)
    safetyForm.value.aiWriteEnabled = flag('safety.aiWriteEnabled', false)
    safetyForm.value.blockDangerous = flag('safety.blockDangerousStatements', false)
    safetyForm.value.maxWriteRows = num('safety.maxWriteRows', 0)
    safetyForm.value.maxSessions = num('session.maxPerHost', 128)
    // 内核按**秒**读；界面用分钟更好读（0 = 不按空闲回收）
    safetyForm.value.idleMinutes = Math.round(num('session.idleTimeoutSecs', 0) / 60)
    // SSH 隧道空闲回收同理（默认 30 分钟）
    safetyForm.value.tunnelIdleMinutes = Math.round(num('tunnel.idleTimeoutSecs', 1800) / 60)
    safetyForm.value.allowLegacyTls = !!(tls && tls.allowLegacyTls)
    // 预算：0 = 不限（后端种子也是 0）；默认允许降级，月中别把人直接挡在门外
    safetyForm.value.monthlyTokens = num('ai.budget.monthlyTokens', 0)
    safetyForm.value.budgetDowngrade = flag('ai.budget.downgrade', true)
    safetyForm.value.cheapModel = s?.['ai.budget.cheapModel'] || ''
  } catch { /* 同上：降级到默认值 */ }
}
/** 恢复默认：打回安全与会话的出厂值并立即落盘（与「查询」页的做法一致：重置即生效） */
const resetSafety = async () => {
  safetyForm.value = { ...safetyDefaults }
  await saveSafety()
}
const saveSafety = async () => {
  try {
    await putSetting('safety.protectProduction', safetyForm.value.protectProduction)
    await putSetting('safety.aiWriteEnabled', safetyForm.value.aiWriteEnabled)
    await putSetting('safety.blockDangerousStatements', safetyForm.value.blockDangerous)
    await putSetting('safety.maxWriteRows', Math.round(safetyForm.value.maxWriteRows))
    // 预算：闸门每次调用现读设置，保存后下一次提问就生效（不用重启）
    await putSetting('ai.budget.monthlyTokens', Math.round(safetyForm.value.monthlyTokens || 0))
    await putSetting('ai.budget.downgrade', safetyForm.value.budgetDowngrade)
    await putSetting('ai.budget.cheapModel', String(safetyForm.value.cheapModel || '').trim())
    await putSetting('session.maxPerHost', safetyForm.value.maxSessions)
    await putSetting('session.idleTimeoutSecs', Math.round(safetyForm.value.idleMinutes) * 60)
    await putSetting('tunnel.idleTimeoutSecs', Math.round(safetyForm.value.tunnelIdleMinutes) * 60)
    // 幂等接口，直接存，不为它维护「上次值」的状态
    await saveLegacyTls(safetyForm.value.allowLegacyTls)
    // 广播给所有挂着的闸门（connGuard / MainView / 用户管理等）：立即重读开关，
    // 不等各自的缓存 TTL 或页面重载 —— 否则关掉保护后马上点保存仍会被旧值拦下
    window.dispatchEvent(new CustomEvent('dbmind-safety-changed'))
    ElMessage.success(t('settings.safety.msgSaved'))
  } catch (e) { ElMessage.error(t('settings.safety.msgSaveFailed', { detail: (e?.message || t('common.unknownError')) })) }
}

// 日志级别：选完即存即生效（web 壳热切换 tracing 过滤器），不用单独的保存按钮
// 运行时日志级别的默认值（前端页面文案也是"平时 info 就够"）
const LOG_LEVEL_DEFAULT = 'info'
const logLevel = ref(LOG_LEVEL_DEFAULT)
/** 恢复默认：日志级别打回 info 并立即生效 */
const resetLogLevel = async () => {
  logLevel.value = LOG_LEVEL_DEFAULT
  await saveLogLevel(LOG_LEVEL_DEFAULT)
}
const saveLogLevel = async (level) => {
  try {
    await putSetting('log.level', level)
    ElMessage.success(t('settings.language.logLevelSaved', { level }))
  } catch (e) { ElMessage.error(t('settings.safety.msgSaveFailed', { detail: (e?.message || t('common.unknownError')) })) }
}
const pickLogLevel = (level) => {
  if (logLevel.value === level) return
  logLevel.value = level
  saveLogLevel(level)
}
// 卡片选项（与界面语言同款视觉）：label 是 tracing 的级别名（专有名词不翻译）
const logLevels = [
  { value: 'error', label: 'error', desc: t('settings.language.logDescError') },
  { value: 'warn', label: 'warn', desc: t('settings.language.logDescWarn') },
  { value: 'info', label: 'info', desc: t('settings.language.logDescInfo') },
  { value: 'debug', label: 'debug', desc: t('settings.language.logDescDebug') },
  { value: 'trace', label: 'trace', desc: t('settings.language.logDescTrace') }
]

// 驱动下载镜像源：后端持久化于主库 dbmind.db 的 app_settings（driver.mirror），保存后立即生效。
// 值可以是关键字（maven/aliyun/huawei/tencent）或自定义内网仓库根（http(s):// 开头的 URL）——
// 关键字 → URL 的映射前后端各有一份（后端是 agent.rs 的 driver_mirror_base），改动要两边同步。
const MIRROR_BASES = {
  // 自动：值本身不代表某个仓库根（后端按网络实时挑），所以这里给空串 ——
  // 关键是**它必须在表里**，否则下面 `MIRROR_BASES[raw] !== undefined` 判定不过，
  // 'auto' 会被当成"旧数据里的自定义 URL"或干脆退化成 Maven Central。
  auto: '',
  // Maven Central 也得给出真实仓库根：以前这里是空串，于是选中它时「实际下载源」什么都不显示，
  // 只剩下方那句通用提示 —— 用户没法确认到底会从哪儿下。（与后端 MAVEN_CENTRAL 常量一致）
  maven: 'https://repo.maven.apache.org/maven2',
  aliyun: 'https://maven.aliyun.com/repository/public/',
  huawei: 'https://repo.huaweicloud.com/repository/maven/',
  tencent: 'https://mirrors.cloud.tencent.com/nexus/repository/maven-public/'
}
const driverDefaults = { mirror: 'auto', customUrl: '' }
const driverForm = ref({ ...driverDefaults })
// 实际生效的仓库根：关键字查表；自定义用填写的 URL（空 = Maven Central）
const mirrorBase = computed(() => {
  if (driverForm.value.mirror === 'custom') {
    return (driverForm.value.customUrl || '').trim()
  }
  return MIRROR_BASES[driverForm.value.mirror] || ''
})
// 下拉宽度跟着**当前选中项**的文字走：选「自动」时那串说明要完整显示，选「华为云」时就该收窄 ——
// 写死一个宽度，不是这次被截断，就是那次空出一大截。用 canvas 量选中项本身的文字 + 箭头余量，
// 字体从下拉自身取；量不出来退回一个"够宽"的值，宁宽不截。
const MIRROR_LABELS = () => ({
  auto: t('settings.driver.mirrorAuto'),
  maven: 'Maven Central',
  aliyun: t('settings.driver.mirrorAliyun'),
  huawei: t('settings.driver.mirrorHuawei'),
  tencent: t('settings.driver.mirrorTencent'),
  custom: t('settings.driver.mirrorCustom')
})
const mirrorSelectWidth = ref(240)
const measureMirrorWidth = () => {
  const text = MIRROR_LABELS()[driverForm.value.mirror] || ''
  let font = '14px sans-serif'
  try {
    const el = document.querySelector('.driver-mirror-select input, .driver-mirror-select .el-select__selected-item')
    if (el) {
      const cs = getComputedStyle(el)
      font = [cs.fontStyle, cs.fontWeight, cs.fontSize, cs.fontFamily].filter(Boolean).join(' ')
    }
  } catch { /* 取不到字体就用默认 */ }
  try {
    const ctx = document.createElement('canvas').getContext('2d')
    ctx.font = font
    // 不要再设下限：下限就是变相的固定宽度（上一版给了 180px，于是选「阿里云」也一直是那么宽）。
    // 宽度只由**当前这条文字**决定，+56 是右侧箭头与左右内边距。
    mirrorSelectWidth.value = Math.ceil(ctx.measureText(String(text)).width) + 56
  } catch {
    mirrorSelectWidth.value = 320
  }
}
// 选中项一变就重新量（下拉里换选项，框宽跟着变）
watch(() => driverForm.value.mirror, () => nextTick(measureMirrorWidth))
onMounted(() => nextTick(measureMirrorWidth))
/** 恢复默认：镜像源打回「自动」（customUrl 一并清空）并立即落盘 */
const resetDriver = async () => {
  driverForm.value = { ...driverDefaults }
  await saveDriver()
}
const saveDriver = async () => {
  // 自定义模式存填写的 URL（必须是 http(s) 开头的仓库根）；关键字模式存关键字
  const value = driverForm.value.mirror === 'custom'
    ? (driverForm.value.customUrl || '').trim()
    : driverForm.value.mirror
  try {
    const d = await saveDriverMirror(value)
    const raw = (d && d.mirror) || 'auto'
    if (MIRROR_BASES[raw] !== undefined) {
      driverForm.value.mirror = raw || 'auto'
      driverForm.value.customUrl = ''
    } else if (raw) {
      driverForm.value.mirror = 'custom'
      driverForm.value.customUrl = raw
    } else {
      driverForm.value.mirror = 'maven'
    }
    ElMessage.success(t('settings.driver.msgSaved'))
  } catch (e) { ElMessage.error(t('settings.driver.msgSaveFailed', { detail: (e?.message || e?.toString?.() || t('common.unknownError')) })) }
}

// ===== 支持的数据源 × 驱动状态（手动下载 / 上传）=====
const driverTypes = ref([])
const driverStatus = ref({})
const driverLoading = ref(false)
const driverBusy = ref('')        // 正在下载/上传的类型 code（上传时是 `<code>:up`）
// 下载进度：后端下载时实时上报 { status, percent, received, total, index, files }
// 以前点「下载」只有一个转圈按钮，几十兆的包在慢镜像下像卡死
const driverDl = ref(null)
let driverDlTimer = null
const stopDriverDlPoll = () => { if (driverDlTimer) { clearInterval(driverDlTimer); driverDlTimer = null } }
const startDriverDlPoll = (code) => {
  stopDriverDlPoll()
  if (!code) return
  const tick = async () => {
    try {
      const p = await getDriverProgress(code)
      driverDl.value = p && p.status && p.status !== 'idle' ? { ...p, code } : null
      if (p && ['done', 'failed'].includes(p.status)) { driverDl.value = { ...p, code }; stopDriverDlPoll() }
    } catch { /* 后端无此接口时忽略 */ }
  }
  tick()
  driverDlTimer = setInterval(tick, 400)
}
const fmtBytes = (v) => {
  const n = Number(v || 0)
  if (!n) return '0 B'
  if (n < 1024) return n + ' B'
  if (n < 1024 * 1024) return (n / 1024).toFixed(0) + ' KB'
  return (n / 1024 / 1024).toFixed(1) + ' MB'
}
const driverKeyword = ref('')
const driverFileRef = ref(null)
const driverUploadCode = ref('')  // 选完文件后要落到哪个类型

/**
 * 类型清单 + 就绪状态合并成列表行。
 * 「还缺什么」在这里一次算好（模板里不再拼字符串），并且**优先说缺件**而不是那句笼统的
 * reason —— 用户在这个页面上要的正是一句话：「把 xxx.jar 放进来就齐了」。
 */
const driverRows = computed(() => {
  const kw = driverKeyword.value.trim().toLowerCase()
  return driverTypes.value
    .map((dt) => {
      const s = driverStatus.value[dt.code] || {}
      const builtin = s.builtin ?? dt.builtin ?? false
      const ready = s.ready === true
      const jars = s.jars || []
      const missing = s.missing || []
      let tip
      if (builtin) tip = t('settings.driver.tipBuiltin')
      else if (ready) tip = jars.length ? t('settings.driver.tipReadyWith', { jars: jars.join(t('common.listSep')) }) : t('settings.driver.tipReady')
      else if (missing.length) tip = t('settings.driver.tipMissing', { jars: missing.join(t('common.listSep')) })
      else tip = s.reason || t('settings.driver.tipNotDownloaded')
      return {
        code: dt.code,
        label: dt.label || s.label || dt.code,
        category: dt.category || '',
        builtin,
        ready,
        dir: s.driverDir || '',
        tip
      }
    })
    .filter((r) => !kw || r.label.toLowerCase().includes(kw) || r.code.toLowerCase().includes(kw))
})
const driverReadyCount = computed(() => driverRows.value.filter((r) => r.ready).length)
const driverGroups = computed(() => {
  const bucket = (name, cat) => ({ name, items: driverRows.value.filter((r) => r.category === cat) })
  return [
    bucket(t('settings.driver.catRelational'), 'RELATIONAL'),
    bucket(t('settings.driver.catOlap'), 'OLAP'),
    bucket(t('settings.driver.catFile'), 'RELATIONAL_FILE'),
    bucket(t('settings.driver.catNoSql'), 'NOSQL')
  ].filter((g) => g.items.length)
})

const loadDriverList = async () => {
  driverLoading.value = true
  try {
    const [types, status] = await Promise.all([getDriverTypes(), getDriverStatus()])
    driverTypes.value = Array.isArray(types) ? types : []
    driverStatus.value = status || {}
  } catch (e) {
    ElMessage.error(t('settings.driver.msgListFailed', { detail: (e?.message || e?.toString?.() || t('common.unknownError')) }))
  } finally {
    driverLoading.value = false
  }
}

/** 下载：走 /install（会清掉失败缓存重新拉）。后端把失败原因写得很具体，原样显示即可 */
const downloadDriver = async (t) => {
  driverBusy.value = t.code
  startDriverDlPoll(t.code)
  try {
    const d = await installDriver(t.code)
    ElMessage.success(d?.message || t('settings.driver.msgDownloaded', { label: t.label }))
    await loadDriverList()
  } catch (e) {
    ElMessage.error(e?.message || t('settings.driver.msgDownloadFailed'))
  } finally {
    driverBusy.value = ''
    // 留一拍把 done/failed 显示完再收进度条
    setTimeout(() => { stopDriverDlPoll(); driverDl.value = null }, 1500)
  }
}

const pickDriverFile = (t) => {
  driverUploadCode.value = t.code
  if (driverFileRef.value) driverFileRef.value.click()
}

const onDriverFilePicked = async (ev) => {
  const files = Array.from(ev.target.files || [])
  ev.target.value = ''   // 清空，允许再次选同一个文件
  const code = driverUploadCode.value
  driverUploadCode.value = ''
  if (!code || !files.length) return
  driverBusy.value = code + ':up'
  try {
    const d = await uploadDriver(code, files)
    // 文件名与类型声明不一致时后端会如实回 ready:false + 还缺哪些 —— 用 warning 说清，别假装成功
    if (d && d.ready === false) ElMessage.warning(d.message || t('settings.driver.msgUploadIncomplete'))
    else ElMessage.success(d?.message || t('settings.driver.msgUploaded'))
    await loadDriverList()
  } catch (e) {
    ElMessage.error(e?.message || t('settings.driver.msgUploadFailed'))
  } finally {
    driverBusy.value = ''
  }
}

// ⚠ 形参别叫 `t`：会遮蔽 i18n 的 t()，出错分支里 t('...') 就变成"拿驱动对象当函数调"
const openDriverDir = async (driver) => {
  try { await openLocalDir(driver.dir) } catch (e) { ElMessage.error(t('settings.driver.msgOpenDirFailed', { detail: (e?.message || e) })) }
}

const notifyForm = ref({ ...notifyDefaults })
const loadNotify = () => {
  try {
    const raw = JSON.parse(localStorage.getItem('dbmind_notify') || '{}')
    notifyForm.value = { ...notifyDefaults, ...raw }
  } catch { notifyForm.value = { ...notifyDefaults } }
}
// 同编辑器：改完即存（main.js 的弹层包装每次弹出实时读），不依赖保存按钮
watch(notifyForm, () => {
  persistUI('dbmind_notify', JSON.stringify(notifyForm.value))
}, { deep: true })

// ===== 缓存（后端列体量，勾选清理） =====
// 知识库文档/向量也在清单里 —— 它们是「占空间的运行产物」，但清掉要重灌，
// 所以确认框的措辞按「清理」而不是「刷新」。
const cacheItems = ref([])
const cacheLoading = ref(false)
const cacheClearing = ref(false)
const checkedCacheKeys = computed(() => cacheItems.value.filter(i => i.checked).map(i => i.key))
const loadCache = async () => {
  cacheLoading.value = true
  try {
    const d = await getCacheItems()
    cacheItems.value = (d.items || []).map(i => ({ ...i, checked: false }))
  } catch { /* 清单拿不到就给空态，不弹错误打断设置页 */ }
  cacheLoading.value = false
}
const cacheSizeText = (item) => {
  const parts = []
  if (item.rows > 0) parts.push(t('settings.cache.rows', { n: item.rows }))
  if (item.files > 0) parts.push(t('settings.cache.files', { n: item.files }))
  if (item.bytes >= 1024 * 1024) parts.push(t('settings.cache.mb', { n: (item.bytes / 1024 / 1024).toFixed(1) }))
  else if (item.bytes >= 1024) parts.push(t('settings.cache.kb', { n: Math.round(item.bytes / 1024) }))
  return parts.join(' · ') || t('settings.cache.itemEmpty')
}
const clearCheckedCache = async () => {
  const keys = checkedCacheKeys.value
  if (!keys.length) return
  try {
    await ElMessageBox.confirm(t('settings.cache.confirm', { n: keys.length }), t('settings.cache.clear'), {
      type: 'warning', confirmButtonText: t('common.confirm'), cancelButtonText: t('common.cancel'), closeOnClickModal: false
    })
  } catch { return }
  cacheClearing.value = true
  try {
    await clearCaches(keys)
    ElMessage.success(t('settings.cache.cleared'))
    await loadCache()
  } catch (e) { ElMessage.error(t('settings.cache.msgFailed', { detail: (e?.message || t('common.unknownError')) })) }
  cacheClearing.value = false
}

// ---------- 日志：全类型审计（查询 / 增删改 / DDL / 事务 / AI 调用） ----------
// 审计类别只做「展示筛选」，记忆在本地即可 —— 不动 audit.level（写入侧范围设置），
// 避免用户为了看历史而把后续记录也一并关掉
const AUDIT_FILTER_KEY = 'dbmind.auditFilter'
const AUDIT_FILTER_BACKEND_KEY = 'ui.auditFilter'
const auditLevel = ref(localStorage.getItem(AUDIT_FILTER_KEY) || 'all')
let auditFilterTouched = false
readBackendSetting(AUDIT_FILTER_BACKEND_KEY).then((v) => {
  if (auditFilterTouched) return
  if (v) {
    auditLevel.value = v
    try { localStorage.setItem(AUDIT_FILTER_KEY, v) } catch { /* ignore */ }
  } else {
    try {
      const cur = localStorage.getItem(AUDIT_FILTER_KEY)
      if (cur) writeBackendSettingNow(AUDIT_FILTER_BACKEND_KEY, cur)
    } catch { /* ignore */ }
  }
}).catch(() => { /* 后端不可达：沿用本地 */ })
const logQuery = ref('')
const logItems = ref([])
const logLoading = ref(false)
const logPage = ref(1)
// 每页 50 条；列表固定高度、内部滚动（表格里允许滚动条）
const logRows = ref(50)
// 总条数由后端按同一筛选条件 count 出来（不再是前端估算）
const logTotal = ref(0)

// 切换审计类别：只改本地记忆 + 重新拉取（写入侧的记录范围设置不动）
const onAuditLevelChange = (v) => {
  auditFilterTouched = true
  try { localStorage.setItem(AUDIT_FILTER_KEY, v) } catch { /* ignore */ }
  writeBackendSettingNow(AUDIT_FILTER_BACKEND_KEY, v)
  logPage.value = 1
  loadLogs()
}
const loadLogs = async () => {
  logLoading.value = true
  try {
    // 每页固定 50 条；后端同时返回同条件下的真实总条数（total）
    const rows = logRows.value
    const r = await getLogs({
      limit: rows,
      offset: (logPage.value - 1) * rows,
      q: logQuery.value || undefined,
      // 审计类别：all / query 查询 / write 数据 / ddl 表 / tx 事务 / exec 其他 / ai AI / error 失败 / off
      level: auditLevel.value || 'all'
    })
    logItems.value = r.items || []
    if (typeof r.total === 'number') logTotal.value = r.total
  } catch { ElMessage.error(t('settings.logs.msgFailed')) }
  logLoading.value = false
}
// 复制一条日志的 SQL：clipboard API 在非 HTTPS 环境下不可用，回落 execCommand
const copyLogSql = async (sql) => {
  const text = sql || ''
  if (!text) return
  try {
    if (navigator.clipboard && window.isSecureContext) {
      await navigator.clipboard.writeText(text)
    } else {
      const ta = document.createElement('textarea')
      ta.value = text
      ta.style.position = 'fixed'
      ta.style.opacity = '0'
      document.body.appendChild(ta)
      ta.select()
      document.execCommand('copy')
      document.body.removeChild(ta)
    }
    ElMessage.success(t('settings.logs.copied'))
  } catch { ElMessage.error(t('settings.logs.msgFailed')) }
}
// 清空全部审计日志（执行历史 + AI 调用，一次全清）。日志不做自动清理，
// 也不做部分保留 —— 要清就一次清干净。
const clearAllLogs = async () => {
  try {
    await ElMessageBox.confirm(t('settings.logs.confirm'), t('settings.logs.clear'), {
      type: 'warning', confirmButtonText: t('common.confirm'), cancelButtonText: t('common.cancel'), closeOnClickModal: false
    })
  } catch { return }
  try {
    await clearLogs()
    ElMessage.success(t('settings.logs.cleared'))
    logPage.value = 1
    loadLogs()
  } catch { ElMessage.error(t('settings.logs.msgFailed')) }
}
// 时间显示：后端给的 ISO 串可能带「Z+08:00」混合时区（非法格式，Date 解析不可靠）——
// 直接正则取 YYYY-MM-DDTHH:mm:ss 重排为 MM-DD HH:mm:ss，解析不了就原样返回
const fmtLogTime = (raw) => {
  const m = /(\d{4})-(\d{2})-(\d{2})T(\d{2}):(\d{2}):(\d{2})/.exec(String(raw || ''))
  return m ? `${m[1]}-${m[2]}-${m[3]} ${m[4]}:${m[5]}:${m[6]}` : String(raw || '')
}
// 切到哪个页签就加载哪个页签的数据。
// 「驱动管理」原来只靠打开设置时那一次 loadDriverList()：那次是在面板还隐藏（v-show 未显示）时跑的，
// 结果列表常常是空的，得手点一下「刷新」才出来（真机反馈）。挂在这里，切过去就一定是新的。
// nextTick：等面板真的显示出来再去加载，避免又踩同样的时机问题。
watch(activeTab, (tab) => {
  if (tab === 'logs') { loadLogs() }
  if (tab === 'driver') { nextTick(loadDriverList) }
  // 脱敏页：规则与连接清单都到用时才拉 —— 大多数人打开设置不看这一页，
  // 开机就多发两个请求没有意义
  if (tab === 'mask') { loadMaskRules(); loadMaskConnections() }
})

// ---------- 快捷键自定义 ----------
const shortcutGroups = SHORTCUT_GROUPS
const shortcutMap = ref(loadShortcuts())
const recordingId = ref('')
let recordingCleanup = null

const shortcutDefsOfGroup = (g) => SHORTCUT_DEFS.filter(d => d.group === g)
const keysOf = (id) => shortcutMap.value[id] || ''
const tokensOf = (id) => keysTokens(shortcutMap.value[id])
const isCustomShortcut = (id) => {
  const d = SHORTCUT_DEFS.find(x => x.id === id)
  return !!d && (shortcutMap.value[id] || '') !== d.default
}
const hasCustomShortcuts = computed(() => SHORTCUT_DEFS.some(d => (shortcutMap.value[d.id] || '') !== d.default))

const stopRecording = () => {
  if (recordingCleanup) { recordingCleanup(); recordingCleanup = null }
  setShortcutSuppressed(false)
  recordingId.value = ''
}

// 点击行开始录制：监听 window keydown（capture），期间抑制所有视图的快捷键分发
const beginRecordShortcut = (id) => {
  stopRecording()
  recordingId.value = id
  setShortcutSuppressed(true)
  const onKey = (e) => {
    e.preventDefault()
    e.stopPropagation()
    if (e.stopImmediatePropagation) e.stopImmediatePropagation()
    if (e.isComposing) return
    if (e.key === 'Escape') { stopRecording(); return }
    const keys = eventToKeys(e)
    if (!keys) return // 纯修饰键（Ctrl/Shift/Alt 单独按下）忽略
    shortcutMap.value = { ...shortcutMap.value, [id]: keys }
    saveShortcuts(shortcutMap.value)
    // 快捷键的消费方（useShortcutScope）读的是模块级缓存，不清的话改完要刷新才生效
    resetShortcutCache()
    // 名称取自字典（键名由 id 派生）；万一 id 对不上就退回 id 本身，别显示空白
    const name = SHORTCUT_DEFS.some(d => d.id === id) ? t(`shortcut.${id}.label`) : id
    ElMessage.success(t('shortcut.msgChanged', { name, keys }))
    stopRecording()
  }
  window.addEventListener('keydown', onKey, true)
  recordingCleanup = () => window.removeEventListener('keydown', onKey, true)
}

const clearShortcut = (id) => {
  stopRecording()
  shortcutMap.value = { ...shortcutMap.value, [id]: '' }
  saveShortcuts(shortcutMap.value)
  resetShortcutCache()
}

const resetAllShortcuts = () => {
  stopRecording()
  const d = {}
  SHORTCUT_DEFS.forEach(x => { d[x.id] = x.default })
  shortcutMap.value = d
  saveShortcuts(d)
  resetShortcutCache()
  ElMessage.success(t('shortcut.msgReset'))
}

onBeforeUnmount(stopRecording)
// 驱动下载的进度轮询也必须在卸载时停：它每 400ms 打一次接口并回写 driverDl，
// 原先只在「下载完成/失败」时自停 —— 下载中关掉设置界面就会留下一个一直跑的定时器
// （组件已卸载，回写的就是幽灵状态）。只停轮询、不取消后端下载（与其它后台任务口径一致）。
onBeforeUnmount(stopDriverDlPoll)

// 弹窗打开时（或挂载时就已经是打开状态）要做的页签定位与数据加载。
// 抽成函数是因为 defineAsyncComponent 首次挂载时可能 modelValue 已经是 true：
// 那种情况下 watch(visible) 不会触发，得靠下面的 onMounted 补跑这一次。
const onDialogOpen = () => {
  // 调用方可以点名页签（首页「AI 配置」直达 AI 服务、MCP 卡「前往设置」直达 MCP 页签、
  // 编辑器右键「格式化设置」等）。页签被合并/改名后旧入口可能传来不存在的名字
  // （如 'theme' / 'notify'）—— 落到「通用」，不要把内容区留白。
  if (props.initialTab) activeTab.value = tabs.some((t) => t.key === props.initialTab) ? props.initialTab : 'general'
  load()
  loadPaths()
  loadEditor()
  loadQuery()
  loadSafety()
  syncTerminalForm()
  loadMcp()
  loadCache()
  // 这里原先多调了一个 loadDriver() —— 全文件根本没有这个函数（是早期改名的遗留），
  // 于是每次打开设置都抛 ReferenceError，**把它后面的 loadDriverList / loadNotify /
  // loadKnowledge / 快捷键 全部带崩**（表现：驱动列表、通知、知识库、快捷键都是空的）。
  // 项目自带的 guard 脚本会报这个"调用了没声明的函数"。
  loadDriverList()
  loadNotify()
  loadKnowledge()
  shortcutMap.value = loadShortcuts()
  // 日志页签：弹窗重开也刷新（activeTab 没变时 watch 不会触发，清空后新执行的日志就看不到）
  if (activeTab.value === 'logs') { loadLogs() }
}

// 弹窗**已经开着**时再次点名页签：上面的 onDialogOpen 只在"打开"这一刻生效，
// 于是"设置本来就没关 + 右键 → 格式化设置"会停在原页签，用户看到的是"点了没反应"。
// 单独盯 initialTab：值一变且弹窗可见就跟着切。
watch(() => props.initialTab, (tab) => {
  // 不存在的页签名统一落到「通用」，别留白
  if (tab && visible.value) activeTab.value = tabs.some((t) => t.key === tab) ? tab : 'general'
})

watch(visible, (v) => {
  if (v) onDialogOpen()
  else stopRecording()
})

// 异步组件首次挂载时若弹窗已打开（首页 ?open=aiSettings 直达），补一次初始化加载
onMounted(() => { if (visible.value) onDialogOpen() })
</script>

<style scoped>
.dlg-title { display: flex; align-items: center; gap: 8px; }
.dlg-title-ic {
  width: 26px; height: 26px; border-radius: 7px; display: inline-flex;
  align-items: center; justify-content: center; color: var(--dc-on-primary);
  background: linear-gradient(135deg, var(--dc-primary), var(--dc-primary-deep));
  box-shadow: 0 2px 8px var(--dc-primary-glow);
}

/* 左右两栏各自滚：弹窗本身定高 → 正文吃掉剩余高度 → .settings-body 填满正文，
   左栏（页签）与右栏（面板）都只在自己的盒子里滚，外壳永不滚动。
   原来 .settings-body 写的是 height: calc(100vh - 190px)，那个 190 是「头部 + 内边距」的
   估算值：一旦标题行变高（字号档位/缩放）、或弹窗被拉大，正文就会比这个高，于是
   .el-dialog__body（overflow:auto 且滚动条被隐藏）接管滚动 —— 滚一下左右一起动，
   左栏自己反而永远不出滚动条。改成按弹窗高度算就没有这个口径问题。
   弹窗根节点（.el-dialog）不在这里写：本组件根节点是 .el-overlay，data-v 落不到
   .el-dialog 上，相关规则统一放在下面那段非 scoped 的 <style> 里。 */
.settings-body { display: flex; flex: 1 1 auto; min-height: 0; min-width: 0; }
.settings-tabs {
  width: 164px; flex-shrink: 0; border-right: 1px solid var(--dc-border);
  padding: 12px 8px 10px; overflow-y: auto;
  /* 滚动条常驻留位（内容不够长时也不跳位），滚动到端点不再把滚轮传给外面 */
  scrollbar-gutter: stable; overscroll-behavior: contain;
  background: var(--dc-bg-soft);
  display: flex; flex-direction: column;
}
.tabs-group { display: flex; flex-direction: column; flex-shrink: 0; }
.tabs-group + .tabs-group { margin-top: 6px; padding-top: 6px; border-top: 1px solid var(--dc-border); }
/* 无标题的末组（关于）：侧栏有余量时贴底，内容超长时随列表正常滚动 */
.tabs-group-end { margin-top: auto; padding-top: 6px; border-top: 1px solid var(--dc-border); }
.tabs-group + .tabs-group-end { margin-top: auto; }
.tabs-group-label {
  padding: 1px 14px 4px; font-size: 11.5px; font-weight: 600;
  letter-spacing: .04em; color: var(--dc-text-weak); user-select: none;
}
.settings-tab {
  display: flex; align-items: center; gap: 10px;
  padding: 8px 10px 8px 14px; border-radius: 6px;
  cursor: pointer; font-size: 14px; color: var(--dc-text-dim);
  transition: all .15s; margin-bottom: 2px;
  position: relative;
}
.settings-tab:hover { background: var(--dc-primary-wash); color: var(--dc-text); }
.settings-tab.active {
  background: var(--dc-primary-wash); color: var(--dc-primary); font-weight: 600;
}
.settings-tab.active::before {
  content: ''; position: absolute; left: 0; top: 50%;
  transform: translateY(-50%);
  width: 3px; height: 18px;
  background: var(--dc-primary); border-radius: 0 3px 3px 0;
}
.tab-icon { width: 18px; height: 18px; flex-shrink: 0; }
.settings-content {
  flex: 1 1 auto; min-width: 0; min-height: 0;
  overflow-y: auto; overscroll-behavior: contain;
  padding: 14px 24px 24px;
}
.settings-panel { animation: dc-fade-in .2s ease; }
.panel-title { font-weight: 700; font-size: 15px; margin-bottom: 6px; color: var(--dc-text-strong); }
.panel-desc { font-size: 13px; color: var(--dc-text-dim); margin-bottom: 18px; line-height: 1.7; }
.panel-desc code { background: var(--dc-bg-soft); padding: 1px 6px; border-radius: 4px; color: var(--dc-link); }

.ai-form { max-width: 800px; }
/* 数据目录只读展示：虚线淡底，样式上就表明「这里点不动」，避免用户反复尝试 */
.path-readonly {
  width: 100%; height: 32px; line-height: 30px;
  padding: 0 11px; border-radius: 6px;
  background: var(--dc-bg-soft); border: 1px dashed var(--dc-border);
  color: var(--dc-text-dim); font-size: 13px;
  overflow: hidden; text-overflow: ellipsis; white-space: nowrap;
  cursor: default; user-select: text;
}
/* 表单提示**统一换行到第二行**：tip 与开关/输入框挤在同一行时会忽左忽右，
   全部占满一行才齐整（el-form-item 的内容区默认不换行，这里放开） */
.ai-form :deep(.el-form-item__content) { flex-wrap: wrap; }
.form-tip { width: 100%; font-size: 12px; color: var(--dc-text-weak); margin-top: 4px; line-height: 1.6; }

/* 服务器设置页：卡片式开关行（沿用原平台设置页的观感） */
.srv-section-title { font-weight: 700; font-size: 14px; color: var(--dc-text-strong); margin: 18px 0 8px; }
.panel-desc + .srv-section-title { margin-top: 0; }
.srv-row {
  display: flex; align-items: center; justify-content: space-between; gap: 16px;
  padding: 12px 14px; border: 1px solid var(--dc-border); border-radius: 8px;
  background: var(--dc-bg-soft); margin-bottom: 8px; max-width: 800px;
}
.srv-row-text { min-width: 0; }
.srv-row-text b { display: block; font-size: 13.5px; font-weight: 600; color: var(--dc-text-strong); }
.srv-row-text p { margin: 4px 0 0; font-size: 12.5px; line-height: 1.65; color: var(--dc-text-dim); }
.srv-row > .el-switch, .srv-row > .el-button { flex-shrink: 0; }
.srv-note { display: flex; align-items: center; gap: 6px; margin-top: 16px; font-size: 12px; color: var(--dc-text-dim); }
.srv-note .el-icon { color: var(--dc-warning); }
/* 服务器页 · 终端外观：左侧表单 + 右侧实时预览 */
.srv-term-layout { display: flex; align-items: flex-start; gap: 22px; flex-wrap: wrap; max-width: 820px; }
.srv-term-layout .srv-form { flex: 1; min-width: 300px; max-width: 470px; margin-bottom: 0; }
.srv-term-side { flex: 0 0 250px; padding-top: 2px; }
.srv-preview-label { font-size: 12px; color: var(--dc-text-dim); margin-bottom: 6px; }
.srv-preview {
  border: 1px solid var(--dc-border); border-radius: 10px; padding: 12px 14px;
  height: 188px; overflow: hidden; transition: background .15s ease, color .15s ease;
}
.srv-preview-line { white-space: pre-wrap; word-break: break-all; }
.srv-preview-prompt { color: var(--pv-green, #4ade80); font-weight: 600; }
.srv-preview-dim { opacity: .62; padding-left: 2px; }
.srv-preview-cursor { display: inline-block; margin-left: 2px; vertical-align: text-bottom; }
.srv-preview-cursor.cur-block { width: .58em; height: 1.1em; }
.srv-preview-cursor.cur-underline { width: .58em; height: 2px; }
.srv-preview-cursor.cur-bar { width: 2px; height: 1.15em; }
.srv-preview-cursor.blink { animation: srv-cursor-blink 1.1s steps(1) infinite; }
@keyframes srv-cursor-blink { 0%, 49% { opacity: 1; } 50%, 100% { opacity: 0; } }
.srv-unit { margin-left: 8px; font-size: 12px; line-height: 32px; color: var(--dc-text-dim); }
/* 顶栏菜单配置（通用页签）：与上一个区块（日志级别）隔开一档 */
.topmenu-title { margin-top: 26px; }
/* 顶栏菜单配置（通用页签） */
.topmenu-editor {
  border: 1px solid var(--dc-border, #dcdfe6); border-radius: 8px;
  padding: 6px; max-width: 460px; background: var(--dc-bg-soft, transparent);
}
.topmenu-row {
  display: flex; align-items: center; gap: 8px;
  padding: 4px 6px; border-radius: 6px;
}
.topmenu-row:hover { background: var(--dc-bg-hover, rgba(125, 125, 125, .08)); }
.topmenu-label {
  flex: 1; font-size: 13px; color: var(--dc-text); display: inline-flex; align-items: center;
  overflow: hidden; text-overflow: ellipsis; white-space: nowrap;
}
.topmenu-ic { margin-right: 4px; color: var(--dc-text-dim); }
/* 「任务中心」是唯一的自绘 mask 图标（tasks.svg）：它的墨迹比 Element 线性图标满得多，
   同为 13px 盒子时视觉上大一圈。只在本列表里缩到 11px，顶栏那枚尺寸不动（用户要求）。 */
.topmenu-ic :deep(.nav-ic) { width: 11px; height: 11px; margin: 0; }
.topmenu-ops { display: inline-flex; }
.topmenu-ops .el-button + .el-button { margin-left: 2px; }
/* 缓存清单：一行一项，名称靠左、体量靠右 */
.cache-list { max-width: 560px; border: 1px solid var(--dc-border); border-radius: 8px; padding: 4px 0; }
.cache-item { display: flex; align-items: center; gap: 10px; padding: 9px 14px; cursor: pointer; }
.cache-item + .cache-item { border-top: 1px solid var(--dc-border); }
.cache-item:hover { background: var(--dc-hover, rgba(0,0,0,.03)); }
.cache-name { flex: 1; font-size: 13px; }
.cache-size { font-size: 12px; color: var(--dc-text-dim); font-variant-numeric: tabular-nums; }
.cache-empty { padding: 18px 14px; text-align: center; font-size: 12px; color: var(--dc-text-dim); }
/* 日志：级别选择行 + 筛选行 + 日志列表 */
.log-level-row { display: flex; align-items: center; gap: 12px; margin: 14px 0 6px; }
.log-level-label { font-size: 13px; color: var(--dc-text-mid); flex-shrink: 0; }
/* 紧凑行样式已随模板一并移除（运行时/审计级别恢复标题+说明+卡片的完整布局） */
.log-filter-row { display: flex; align-items: center; gap: 8px; margin: 10px 0; }
/* 复制按钮：常驻显示（行内最右列），hover 才提亮 */
.log-item .log-copy { flex-shrink: 0; color: var(--dc-text-dim); transition: color .12s; }
.log-item .log-copy:hover { color: var(--dc-primary); }
.log-count { font-size: 12px; color: var(--dc-text-dim); }
/* 日志面板：高度 = 内容区高度（settings-body 跟随视口），面板本身在极端矮视口下
   内部滚动（滚动条落在面板内、不在弹窗右缘），列表吃满剩余空间并在内部滚动，
   分页条紧随列表底部可见 */
.log-panel {
  height: 100%;
  display: flex; flex-direction: column;
  overflow-y: auto;
}
/* 日志页签：内容容器不留底部内边距 —— 面板底边与左侧页签栏底边落在同一条线上，
   列表顺势多占这 24px。:has 按 .log-panel 存在与否区分，其它页签保持原样 */
.settings-content:has(.log-panel) { padding-bottom: 0; }
.log-panel .log-list {
  flex: 1 1 auto;
  min-height: 120px;
  overflow-y: auto;
  border: 1px solid var(--dc-border);
  border-radius: 8px; background: var(--dc-bg-soft);
}
.log-panel .log-pager { display: flex; align-items: center; justify-content: flex-end; gap: 14px; margin: 10px 0 0; }
.log-panel .log-count { font-size: 12.5px; color: var(--dc-text-dim); font-variant-numeric: tabular-nums; }
.log-panel .el-pagination { justify-content: flex-end; }
.log-item {
  display: flex; align-items: center; gap: 10px;
  padding: 7px 12px; border-bottom: 1px solid var(--dc-border); font-size: 12.5px;
}
.log-item:last-child { border-bottom: none; }
.log-item:hover { background: var(--dc-bg-hover, rgba(148,163,184,.08)); }
.log-time { color: var(--dc-text-dim); flex-shrink: 0; font-variant-numeric: tabular-nums; }
.log-tag {
  flex-shrink: 0; padding: 1px 8px; border-radius: 999px; font-size: 11px; font-weight: 600;
  border: 1px solid var(--dc-border); color: var(--dc-text-mid);
}
.log-tag.k-query { color: #4f8cff; border-color: rgba(79,140,255,.4); }
.log-tag.k-write { color: #f59e0b; border-color: rgba(245,158,11,.45); }
.log-tag.k-ddl { color: #a78bfa; border-color: rgba(167,139,250,.45); }
.log-tag.k-tx { color: #2dd4bf; border-color: rgba(45,212,191,.45); }
.log-tag.k-ai { color: #f472b6; border-color: rgba(244,114,182,.45); }
.log-tag.k-exec { color: var(--dc-text-dim); }
.log-sql {
  flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap;
  font-family: "SF Mono", ui-monospace, Consolas, monospace; color: var(--dc-text);
}
.log-conn { flex-shrink: 0; max-width: 130px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; color: var(--dc-text-mid); }
.log-dur { flex-shrink: 0; color: var(--dc-text-dim); font-variant-numeric: tabular-nums; }
.log-status { flex-shrink: 0; font-size: 11px; font-weight: 600; }
.log-status.ok { color: var(--el-color-success); }
.log-status.canceled { color: var(--el-color-warning); }
.log-status.error { color: var(--el-color-danger); }
/* 日志级别：标题与「界面语言设置」同级，卡片整行铺开自动换行 */
/* 段标题的上边距只用于分隔页签内的两段内容；首个标题不留空隙，与其它设置页一致 */
.log-title { margin-top: 22px; }
.log-title:first-child { margin-top: 0; }
.log-level-options { display: flex; gap: 10px; flex-wrap: wrap; width: 100%; max-width: 560px; }
.log-opt { flex: 1 1 96px; min-width: 96px; padding: 9px 12px; }
.log-opt .theme-opt-name { font-family: var(--dc-mono, monospace); font-size: 13px; }
.log-tip { max-width: 560px; margin-top: 10px; }
.unit { font-size: 13px; color: var(--dc-text-mid); margin-left: 8px; }
.presets { margin-top: 8px; padding-top: 16px; border-top: 1px solid var(--dc-border); }
.preset-label { font-size: 12px; color: var(--dc-text-dim); margin-bottom: 8px; }
.preset-btns { display: flex; gap: 8px; flex-wrap: wrap; }
.actions { margin-top: 20px; display: flex; gap: 10px; align-items: center; flex-wrap: wrap; }
/* 次要按钮（「恢复默认」）：去掉边框/底色，悬停也只用下划线 ——
   Element 的 text 按钮悬停会铺一层浅色底，看着像个按钮框（用户反馈「恢复默认变成按钮样式」）。 */
.actions :deep(.el-button.is-text) { border: none; background: transparent; box-shadow: none; }
.actions :deep(.el-button.is-text:hover) {
  background: transparent; color: var(--dc-link); text-decoration: underline;
}

/* ===== 驱动下载：数据源 × 驱动状态列表 ===== */
.drv-search { width: 180px; }
.drv-sum { margin-left: auto; font-size: 12px; color: var(--dc-text-dim); }
/* 实际下载源：展示真正的仓库根，链接样式弱化（可点开验证通不通） */
.mirror-link { font-size: 13px; word-break: break-all; }
.mirror-link a { color: var(--dc-primary, #409eff); text-decoration: none; }
.mirror-link a:hover { text-decoration: underline; }
.drv-group { margin-top: 16px; }
.drv-group-title {
  display: flex; align-items: center; gap: 6px;
  font-size: 12px; color: var(--dc-text-dim); margin-bottom: 6px;
}
.drv-group-count { color: var(--dc-text-dim); }
/* 行底色**不铺** var(--dc-bg-card)：设置弹窗本身是暗底，铺上去每一行都变成一块亮卡片
   （暗色主题下尤其刺眼）。改成透明 + 一条细边框：靠边框分组、靠 hover 提示可点。 */
.drv-row {
  display: flex; align-items: center; gap: 10px;
  padding: 7px 10px; margin-bottom: 6px;
  border: 1px solid var(--dc-border); border-radius: 8px; background: transparent;
  transition: border-color .15s ease, background .15s ease;
}
.drv-row:hover { background: rgba(127, 127, 127, .08); border-color: var(--dc-primary, #409eff); }
.drv-main { flex: 1; min-width: 0; }
.drv-name { display: flex; align-items: center; gap: 8px; font-size: 13px; color: var(--dc-text-strong); }
/* 下载中的行内进度条：与标题左对齐，不挤压右侧按钮 */
.drv-dl { display: flex; align-items: center; gap: 8px; margin-top: 6px; }
.drv-dl .el-progress { flex: 1; }
.drv-dl-txt { font-size: 11.5px; color: var(--dc-text-dim); white-space: nowrap; font-variant-numeric: tabular-nums; }
.drv-sub {
  font-size: 12px; color: var(--dc-text-dim); margin-top: 2px;
  overflow: hidden; text-overflow: ellipsis; white-space: nowrap;
}
.drv-acts { display: flex; gap: 6px; flex-shrink: 0; }
/* 状态标签：不用 Element 的默认配色 —— 默认（含 effect="plain"）在暗底上会是白底/浅底，
   一行行看过去就是一片亮点。这里统一成**半透明底 + 语义色文字**，暗色主题下也不刺眼。
   选择器比 Element 自己的 .el-tag--xxx 多一层，稳妥压过它。 */
.drv-row :deep(.el-tag) {
  background: rgba(127, 127, 127, .14); border-color: transparent;
  color: var(--dc-text-mid);
}
.drv-row :deep(.el-tag.el-tag--success) {
  background: rgba(103, 194, 58, .16); color: var(--dc-success, #67c23a);
}
.drv-row :deep(.el-tag.el-tag--danger) {
  background: rgba(245, 108, 108, .16); color: var(--dc-danger, #f56c6c);
}
.drv-row :deep(.el-tag.el-tag--info) {
  background: rgba(144, 147, 153, .16); color: var(--dc-text-dim);
}

/* AI 模型 Tab 暗色主题 */
.model-tabs-wrap .el-tabs__header { margin-bottom: 12px; }
.model-tabs-wrap .el-tabs--card>.el-tabs__header { border-bottom: 1px solid var(--dc-border); }
.model-tabs-wrap .el-tabs--card>.el-tabs__header .el-tabs__nav { border: 1px solid var(--dc-border); border-radius: 6px; }
.model-tabs-wrap .el-tabs--card>.el-tabs__header .el-tabs__item { border-left: 1px solid var(--dc-border); background: var(--dc-bg-soft); color: var(--dc-text-dim); transition: none; }
.model-tabs-wrap .el-tabs--card>.el-tabs__header .el-tabs__item:first-child { border-left: none; }
.model-tabs-wrap .el-tabs--card>.el-tabs__header .el-tabs__item.is-active { background: var(--dc-bg-raised); color: var(--dc-text); border-bottom-color: var(--dc-border); }
.model-tabs-wrap .el-tabs--card>.el-tabs__header .el-tabs__item:hover { color: var(--dc-text); }
.model-tabs-wrap .el-tabs__item .is-icon-close { color: var(--dc-text-dim); }
.model-tabs-wrap .el-tabs__item .is-icon-close:hover { color: var(--dc-danger); background: transparent; }

/* ===== AI 服务页：页内分段 / 两列表单 / 粘底操作条 / 胶囊页签 ===== */
.ai-settings .panel-title { margin-bottom: 16px; }
/* 页内分段（基础 / 模型服务 / 用量统计）：连成一体的胶囊分段，
   与下面「选哪个模型」的独立胶囊页签区分开 */
.ai-settings .ai-subtabs {
  display: inline-flex; gap: 2px; padding: 3px; margin-bottom: 16px;
  border: 1px solid var(--dc-border); border-radius: 999px; background: var(--dc-bg-soft);
}
.ai-settings .ai-subtab {
  height: 28px; padding: 0 16px; border: none; border-radius: 999px;
  background: transparent; color: var(--dc-text-dim);
  font-size: 13px; cursor: pointer; transition: color .15s, background .15s;
}
.ai-settings .ai-subtab:hover { color: var(--dc-text); }
.ai-settings .ai-subtab.active { background: var(--dc-bg-raised); color: var(--dc-primary); font-weight: 600; }
.ai-settings .ai-subpane { margin-bottom: 20px; }
.ai-settings .ai-sub-hint { font-size: 12px; color: var(--dc-text-weak); margin-bottom: 12px; }
.ai-settings .set-form { max-width: 780px; }
.ai-settings .set-form :deep(.el-form-item) { margin-bottom: 14px; }
.ai-settings .set-form :deep(.el-form-item__label) { color: var(--dc-text-mid); }
/* 单列字段收窄：输入框拉满整行时，标签和值隔得太远，扫读要横穿半屏 */
.ai-settings .set-form :deep(.el-input),
.ai-settings .set-form :deep(.el-select),
.ai-settings .set-form :deep(.el-input-number) { max-width: 520px; }
/* 两列行：两个短字段并排，纵向长度直接砍掉一半 */
.ai-settings .form-row {
  display: grid; grid-template-columns: minmax(0, 1fr) minmax(0, 1fr); gap: 0 18px;
}
/* 标签 + 问号：说明收进气泡，标签行保持单行不折。
   问号用主色（标签本身是灰色，灰色问号会融进去看不见） */
.ai-settings .lbl-q { display: inline-flex; align-items: center; gap: 4px; white-space: nowrap; }
.ai-settings .q-ic { font-size: 14px; color: var(--dc-primary, #4c8dff); cursor: help; opacity: .9; }
.ai-settings .lbl-q:hover .q-ic { opacity: 1; }
.ai-settings .form-row :deep(.el-input),
.ai-settings .form-row :deep(.el-select),
.ai-settings .form-row :deep(.el-input-number) { max-width: none; }
/* API Key：「已配置」徽标 + 输入框同一行，输入框自己撑满剩余宽度 */
/* 服务商预设：方按钮改 chips，不再和主操作按钮抢注意力 */
.ai-settings .preset-chip {
  display: inline-flex; align-items: center; gap: 6px;
  height: 28px; padding: 0 12px; border-radius: 999px;
  border: 1px solid var(--dc-border); background: var(--dc-bg-soft);
  color: var(--dc-text-mid); font-size: 12px; cursor: pointer;
  transition: color .15s, border-color .15s, background .15s;
}
.ai-settings .preset-chip:hover {
  color: var(--dc-primary); border-color: var(--dc-primary); background: var(--dc-primary-wash);
}
/* 操作条：不加边框、不粘底，靠左 —— 与其他设置页同一套（.actions） */
/* 模型页签：带方框的 card 样式改胶囊 —— 页签是「选哪个模型」，不是表单边框 */
.ai-settings .model-tabs-wrap :deep(.el-tabs--card > .el-tabs__header) { border-bottom: none; margin-bottom: 12px; }
.ai-settings .model-tabs-wrap :deep(.el-tabs--card > .el-tabs__header .el-tabs__nav) {
  border: none; display: flex; gap: 8px; flex-wrap: wrap;
}
.ai-settings .model-tabs-wrap :deep(.el-tabs--card > .el-tabs__header .el-tabs__item) {
  height: 30px; line-height: 28px; padding: 0 12px;
  border: 1px solid var(--dc-border); border-radius: 999px;
  background: transparent; color: var(--dc-text-dim); font-size: 13px;
  /* Element 给页签加了 margin-top:-1px（让它压在 header 底线上），
     换成胶囊后这 1px 会把上边线推到容器外被裁掉，圆角看着是断的 */
  margin-top: 0;
}
.ai-settings .model-tabs-wrap :deep(.el-tabs--card > .el-tabs__header .el-tabs__item.is-active) {
  border-color: var(--dc-primary); background: var(--dc-primary-wash); color: var(--dc-primary);
}
/* nav-wrap / nav-scroll 默认 overflow:hidden，胶囊描边有 1px 出了盒子就被裁；
   这里的胶囊靠 flex-wrap 换行，不依赖横向滚动，放开裁剪是安全的 */
.ai-settings .model-tabs-wrap :deep(.el-tabs__nav-wrap),
.ai-settings .model-tabs-wrap :deep(.el-tabs__nav-scroll) { overflow: visible; }
.ai-settings .model-tabs-wrap :deep(.el-tabs__nav-wrap) { margin-bottom: 0; }
.ai-settings .model-tabs-wrap :deep(.el-tabs__nav-wrap::after) { display: none; }
.ai-settings .model-tabs-wrap :deep(.el-tabs__content) { overflow: visible; }


.checkbox-group { display: flex; flex-wrap: wrap; gap: 8px 20px; }
.checkbox-group .el-checkbox { margin-right: 0; }
.settings-divider { margin: 22px 0 10px; border-top-color: var(--dc-border); }
.settings-divider .el-divider__text { font-size: 13px; font-weight: 600; color: var(--dc-text-dim); background: transparent; padding: 0; left: 0; }

.os-banner { display: flex; align-items: center; gap: 10px; margin-bottom: 18px; padding: 10px 14px; background: var(--dc-bg-soft); border: 1px solid var(--dc-border); border-radius: 8px; }
.os-tag { font-size: 12px; font-weight: 700; padding: 2px 10px; border-radius: 10px; background: var(--dc-primary-wash); color: var(--dc-primary); letter-spacing: .5px; flex-shrink: 0; }
.os-detail { font-size: 13px; color: var(--dc-text-dim); word-break: break-all; }

.driver-info { margin-top: 8px; padding: 10px 14px; background: var(--dc-bg-soft); border-radius: 8px; }
.di-row { font-size: 13px; color: var(--dc-text-dim); display: flex; align-items: center; gap: 6px; line-height: 1.8; }
.di-row .el-icon { color: var(--dc-primary); }

.shortcut-box { margin-top: 4px; padding: 12px 14px; background: var(--dc-bg-soft); border: 1px solid var(--dc-border); border-radius: 8px; }
.scb-head { display: flex; align-items: center; gap: 8px; margin-bottom: 2px; }
.scb-head .flex-spacer { flex: 1; }
.scb-title { font-weight: 700; font-size: 14px; color: var(--dc-text); }
.scb-hint { font-size: 12px; color: var(--dc-text-dim); }
.scb-group { margin-top: 14px; }
.scb-group-title { font-size: 12px; font-weight: 600; color: var(--dc-text-dim); letter-spacing: .5px; margin-bottom: 4px; }
.scb-row { display: flex; align-items: center; justify-content: space-between; gap: 12px; padding: 6px 10px; border-radius: 6px; cursor: pointer; font-size: 13px; transition: background .15s; }
.scb-row:hover { background: var(--dc-primary-wash); }
.scb-row.recording { background: var(--dc-primary-wash); box-shadow: inset 0 0 0 1px var(--dc-primary); }
.scb-row.changed .scb-label { color: var(--dc-link); }
.scb-label { display: flex; flex-direction: column; gap: 1px; color: var(--dc-text); }
.scb-desc { font-size: 12px; color: var(--dc-text-weak); }
.scb-side { display: flex; align-items: center; gap: 6px; min-height: 24px; flex-shrink: 0; }
.scb-side kbd { font-family: ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace; font-size: 12px; padding: 2px 6px; border-radius: 4px; background: var(--dc-bg-input); border: 1px solid var(--dc-border-strong); color: var(--dc-text); box-shadow: 0 1px 0 var(--dc-bg-deep); }
.scb-none { color: var(--dc-text-weak); font-size: 13px; }
.scb-rec-hint { color: var(--dc-link); font-size: 13px; }
.scb-clear { color: var(--dc-danger); font-size: 12px; cursor: pointer; margin-left: 4px; user-select: none; }
.scb-clear:hover { text-decoration: underline; }

/* SQL 格式化面板
   ⚠️ 字号基准：整套设置面板是 13px（见全局样式），这一块原来写死 14px，比别的页整整大一档
   （用户反馈"这字体有点大了吧"）。以下统一压回一档：正文 13px、次要说明 12px。 */
.fmt-grid { display: grid; grid-template-columns: 1fr 1fr; gap: 14px; margin-bottom: 18px; }
.fmt-card {
  background: var(--dc-bg-soft); border: 1px solid var(--dc-border); border-radius: 10px;
  padding: 13px 15px 13px;
}
.fmt-card-wide { grid-column: 1 / -1; }
/* 卡片标题用一条虚线分隔（与表头同一套观感）：否则标题和下面一堆设置项糊在一起，
   两个卡片都变成"一大块内容"，看不出层次 */
.fmt-card-title {
  display: flex; align-items: center; gap: 6px;
  font-size: 13px; font-weight: 600; color: var(--dc-text);
  margin: 0 0 11px; padding-bottom: 9px;
  border-bottom: 1px dashed var(--dc-border);
}
.fmt-card-title .el-icon { color: var(--dc-primary); }
.fmt-card-sub { font-size: 12px; font-weight: 400; color: var(--dc-text-dim); margin-left: 2px; }
/* 四个小节放进**同一个网格**（下面 .fmt-glob-col 用 display:contents 拆掉原来的两列容器）：
   原先左列 6 行、右列 7 行各自排，导致「运算符」「语句间隔」两个小节不在同一水平线上，整块发虚。
   现在按行铺：[大小写][运算符] / [缩进与换行][语句间隔]，每个小节的标题自动对齐。 */
.fmt-glob-cols {
  display: grid;
  grid-template-columns: minmax(0, 1fr) minmax(0, 1fr);
  column-gap: 44px;
  row-gap: 18px;
  align-items: start;
  margin-top: 2px;
}
.fmt-glob-col { display: contents; }
/* 两列各自等高（flex 行的默认拉伸），**第二个小节贴底**：左列第一节 4 行、右列 3 行，
   内容排下去第二节的起始位置必然错开 —— 把末节推到底部后，两列末节行数相同（都是 2 行），
   「运算符」与「语句间隔」的标题就齐平了 */
.fmt-glob-col .fmt-glob-sec { min-width: 0; }
/* 小节间距交给外层网格的 row-gap（原先 margin-top: auto 把它们推到列的上下两端，中间空一大块） */
.fmt-glob-col .fmt-glob-sec + .fmt-glob-sec { margin-top: 0; }
.fmt-glob-sec { min-width: 0; }
.fmt-glob-sec-title {
  /* 右对齐到下面的标签列（宽度与 .fmt-glob-lb 的 110px 一致）：
     小标题的右端与「关键字」等标签的右端落在同一条竖线上（用户要求）。
     字号 12 → 13 并用更实的字色 —— 原来又小又淡，四个小节的分组感出不来。 */
  display: flex; align-items: center; justify-content: flex-start; gap: 6px;
  width: 110px;
  font-size: 13px; font-weight: 650; letter-spacing: .3px;
  color: var(--dc-text);
  margin: 0 0 9px;
}
.fmt-glob-sec-title::before { content: ''; width: 3px; height: 12px; background: var(--dc-primary); border-radius: 2px; }
/* 每行 = 左标签 + 右侧 160px 固定槽（下拉/数字/开关都占同一个槽）：
   之前用 space-between，开关被撑到列最右缘、和下拉框（150px）数字框（140px）三种右缘互不对齐，
   开关行中间一大段空白，看着松散。统一槽位后左缘右缘都在一条线上。 */
.fmt-glob-it { display: flex; align-items: center; gap: 12px; margin-bottom: 11px; min-height: 30px; }
.fmt-glob-it:last-child { margin-bottom: 0; }
.fmt-glob-lb {
  font-size: 13px; color: var(--dc-text-mid); white-space: nowrap;
  /* 固定 110px + **右对齐**：所有标签的右端对齐成一条竖线、紧挨右侧控件，
     控件再往右是紧凑定宽（见下面 .fmt-glob-sel/.num）—— 与「界面尺寸」那栏同一套观感
     （用户给的就是那张参考图：标签右对齐 + 控件紧凑）。110px 装得下最长的
     「表达式换行宽度」（13px 字体约 98px）。 */
  flex: 0 0 110px;
  text-align: left;   /* 用户要求换左对齐试试（原来是右对齐） */
  overflow: hidden; text-overflow: ellipsis;
}
/* 控件紧凑定宽（参考图里就是这种"标签 + 小控件"的行，行尾留白是正常的） */
.fmt-glob-sel { flex: 0 0 170px; width: 170px; font-size: 13px; }
.fmt-glob-num { flex: 0 0 170px; width: 170px; font-size: 13px; }
/* 数字框**填满**它那 160px 的槽：元素默认的 el-input-number 比槽窄一点，
   于是同一列里"下拉框满宽、数字框窄一截"，左缘看着参差（截图里差的就是这十几像素） */
.fmt-glob-num :deep(.el-input-number) { width: 100%; }
.fmt-glob-swslot { flex: 0 0 170px; display: flex; align-items: center; }
/* 归一化 Element 控件内部字号，与行标签保持一致 */
.fmt-glob-sel :deep(.el-select__wrapper),
.fmt-glob-sel :deep(.el-select__selected-item),
.fmt-glob-num :deep(.el-input__inner) { font-size: 13px; }
/* 整个格式化区统一基准字号，控件/按钮归一 */
.fmt-grid, .fmt-preview { font-size: 13px; }
.fmt-grid :deep(.el-button), .fmt-rule-add :deep(.el-button) { font-size: 13px; }
/* 关键字排版规则：真表格 —— 每列（含序号、不带缩进时的「-」）都在带边框的格子里，
   列宽固定，多行之间能对齐；控件撑满格子，观感统一 */
.fmt-tbl { width: 100%; border-collapse: collapse; table-layout: fixed; }
.fmt-tbl th, .fmt-tbl td {
  border: 1px solid var(--dc-border);
  padding: 4px 8px;
  vertical-align: middle;
  font-size: 13px;
}
.fmt-tbl th { font-weight: 600; color: var(--dc-text-dim); background: var(--dc-bg-code); }
.fmt-c-idx { width: 56px; text-align: center; color: var(--dc-text-dim); }
.fmt-c-cs { width: 128px; }
.fmt-c-ly { width: 208px; }
.fmt-c-iw { width: 104px; }
.fmt-c-op { width: 52px; }
.fmt-c-op :deep(.el-button) { margin: 0 auto; display: flex; }
.fmt-tbl :deep(.el-autocomplete),
.fmt-tbl :deep(.el-input),
.fmt-tbl :deep(.el-select),
.fmt-tbl :deep(.el-input-number) { width: 100%; }
.fmt-tbl :deep(.el-input__inner),
.fmt-tbl :deep(.el-select__wrapper),
.fmt-tbl :deep(.el-select__selected-item) { font-size: 13px; }
.fmt-c-iw :deep(.el-input__inner) { text-align: center; }
/* 不带缩进的排版：这一列显示「-」。
   外面**必须也套一层框**（尺寸、圆角、描边都对齐可编辑时那个 el-input-number），
   否则同一列里"有框的是能配的、没框的是不能配的"，一行行看下来不齐（用户反馈）。 */
.fmt-iw-na {
  display: flex; align-items: center; justify-content: center;
  min-height: 30px;
  border-radius: var(--el-border-radius-base, 4px);
  box-shadow: 0 0 0 1px var(--dc-border) inset;
  background: var(--dc-bg-code);
  color: var(--dc-text-dim);
  font-size: 13px;
}
/* 空规则提示：整格居中（占满一行的单元格，靠左会像"表格少了一列"） */
.fmt-tbl-empty { font-size: 12px; color: var(--dc-text-dim); background: var(--dc-bg-code); text-align: center; }
/* 「通用 → 界面尺寸」表单：标签一律不换行。
   标签是右边距对齐到输入框的，长一点会被折成两行（「顶栏菜单文字（含图标）」就被折过），
   加宽 label-width 之外再显式 nowrap 兜住 —— 换行比溢出难看得多。 */
/* 标签：宽度交给网格的 max-content（把 EP 注入的行内宽度压掉），文字右对齐、不折行。
   `justify-self: end` 是关键 —— 网格项默认贴左，短标签（如「消息提示文字」）就会跟右边的
   输入框隔出上百像素（用户反复反馈的"标题离框那么远"）。end 让它靠到列右端，紧挨控件。 */
.appearance-form :deep(.el-form-item__label) {
  width: auto !important;
  justify-self: end;
  margin: 0;
  padding-right: 0;
  text-align: right;
  white-space: nowrap;
}
/* 「界面尺寸」= 两列，且标签紧贴控件（照「SQL 格式化」那页的样子，用户指定）：
   网格四列 = [标签][控件][标签][控件]，标签列取**该列最长的标签**（max-content）——
   于是标签右对齐、与控件只隔 12px，同一列的输入框还自动对齐成竖线。
   `display: contents` 让 el-form-item 内部的 label / content 直接成为网格项；
   行距改用 grid 的 row-gap（form-item 自身的 margin 在 contents 下失效）。 */
.appearance-form {
  display: grid;
  grid-template-columns: max-content minmax(0, 1fr) max-content minmax(0, 1fr);
  column-gap: 12px;
  row-gap: 14px;
  align-items: center;
}
.appearance-form :deep(.el-form-item) { display: contents; }
.appearance-form :deep(.el-form-item__content) { margin-left: 0 !important; }
.fmt-rule-add { display: flex; align-items: center; gap: 12px; flex-wrap: wrap; margin: 10px 0 0; }
.fmt-preview {
  background: var(--dc-bg-code); border: 1px solid var(--dc-border); border-radius: 10px;
  padding: 12px 14px;
}
.fmt-preview-head { display: flex; align-items: center; justify-content: space-between; margin-bottom: 8px; }
.fmt-preview-title { font-size: 13px; font-weight: 600; color: var(--dc-text); display: flex; align-items: center; gap: 6px; }
.fmt-preview-tip { font-size: 12px; color: var(--dc-text-dim); }
.fmt-preview-code {
  margin: 0; font-family: 'SF Mono', ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace;
  font-size: 12px; line-height: 1.7; color: var(--dc-code-text); white-space: pre-wrap; word-break: break-word;
}

/* ---- AI 服务页签：用量统计（按模型逐指标列表）----
   表格而不是卡片组：指标从 2 个涨到 6 个，卡片横排会挤成一团，
   而表格天然能竖向比较同一个指标在不同模型上的差异。 */
.usage-pane { max-width: 100%; }
.usage-head { display: flex; align-items: baseline; gap: 10px; margin-bottom: 10px; flex-wrap: wrap; }
.usage-title { font-size: 13px; font-weight: 600; color: var(--dc-text-strong); }
.usage-note { font-size: 11px; color: var(--dc-text-weak); }
.usage-head .kb-count { margin-left: auto; }
.kb-count { font-size: 12px; color: var(--dc-text-weak); font-variant-numeric: tabular-nums; }
.usage-table {
  width: 100%; border-collapse: collapse; font-size: 12px;
  border: 1px solid var(--dc-border); border-radius: 8px; overflow: hidden;
}
.usage-table th,
.usage-table td {
  padding: 8px 10px; text-align: right; white-space: nowrap;
  border-bottom: 1px solid var(--dc-border);
}
.usage-table thead th {
  font-weight: 600; font-size: 12px; color: var(--dc-text-dim);
  background: var(--dc-bg-soft); text-align: right;
}
/* 第一列是名字，左对齐；名字太长就省略，鼠标悬停看全称 */
.usage-table th.ut-model,
.usage-table td.ut-model { text-align: left; }
/* 名字一行、API 模型串一行（仅当两者不同时才有第二行）。
   注意不能把 td 改成 flex/grid —— 那样这个单元格会脱离表格列宽算法，
   后面的数字列会错位；改成让内部的 span 各占一行。 */
.usage-table td.ut-model { max-width: 300px; color: var(--dc-text); white-space: normal; }
.usage-table td.ut-model > span {
  display: block; line-height: 1.5;
  overflow: hidden; text-overflow: ellipsis; white-space: nowrap;
}
.usage-table td.ut-model .ut-id {
  font-size: 11px; color: var(--dc-text-weak); font-variant-numeric: tabular-nums;
}
.usage-table tbody tr:hover td { background: var(--dc-primary-wash); }
/* 数字列等宽：不同位数的 1/7 上下对齐，扫一眼就能比大小 */
.usage-table td.ut-num { font-variant-numeric: tabular-nums; color: var(--dc-text-mid); }
.usage-table td.ut-sum { color: var(--dc-text-strong); font-weight: 600; }
.usage-table tbody tr:last-child td { border-bottom: 1px solid var(--dc-border); }
/* 合计行：与数据行同一套对齐，靠底色区分，不再加一条粗线 */
.usage-table tfoot td {
  background: var(--dc-bg-soft); font-weight: 600; border-bottom: none;
  color: var(--dc-text-strong);
}
.usage-foot { margin-top: 8px; font-size: 11px; color: var(--dc-text-weak); }
.kb-model-empty { font-size: 12px; color: var(--dc-text-weak); padding: 10px 0; }
/* 「开关 + 说明」并排的行（如「调用审计」）：说明文字右移一点，别贴着开关。
   选择器带上 .ai-form 是为了**不受书写顺序影响**地压过 .form-tip 自己的边距 */
.ai-form .form-tip.tip-inline { margin-left: 14px; }

/* 关于 */
.about-hero { display: flex; align-items: center; gap: 12px; margin-bottom: 20px; }
/* 「关于」页的品牌图：这里原本是"蓝色渐变方块 + Element Plus 的 Monitor 矢量图标"
   —— 那个图标不是 logo。现在直接放真正的品牌图：图自带底板，所以去掉渐变与投影，
   尺寸沿用 46px、圆角 13px 与方块时代一致，视觉位置不变。 */
.about-logo {
  width: 46px; height: 46px; border-radius: 13px; display: inline-flex;
  align-items: center; justify-content: center; flex-shrink: 0;
}
.about-logo img {
  width: 46px; height: 46px; border-radius: 13px;
  object-fit: contain; display: block;
}
.about-name { font-size: 17px; font-weight: 700; color: var(--dc-text-strong); letter-spacing: .3px; line-height: 1.2; }
.about-ver {
  font-size: 13px; color: var(--dc-text-dim); margin-top: 2px;
  font-variant-numeric: tabular-nums;
}
.about-rows {
  border: 1px solid var(--dc-border); border-radius: 10px;
  background: var(--dc-bg-soft); overflow: hidden;
}
.about-row { display: flex; align-items: center; gap: 12px; padding: 10px 14px; border-bottom: 1px solid var(--dc-border); }
.about-row:last-child { border-bottom: none; }
.about-k { width: 64px; flex-shrink: 0; font-size: 13px; color: var(--dc-text-dim); }
.about-v {
  font-family: 'SF Mono', ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace;
  font-size: 13px; color: var(--dc-link); overflow-wrap: anywhere; user-select: all;
}

/* 关于页板块标题：与其他设置页签的 .panel-title 同字号同字重（15px/700），无分隔横线 */
.about-dbs-title {
  font-size: 15px; font-weight: 700; color: var(--dc-text-strong, var(--dc-text));
  margin-bottom: 6px;
}
/* 版本说明（折叠）与开源说明块 */
.about-block { margin-top: 20px; }
/* 版本号卡片下拉：整卡圆角底色，头行显示版本号 + 右侧箭头，展开显示说明列表 */
.about-fold {
  border-radius: 10px; background: var(--dc-bg-soft);
  border: 1px solid var(--dc-border); overflow: hidden;
}
.about-fold-head {
  width: 100%; height: 40px; padding: 0 14px;
  display: flex; align-items: center; justify-content: space-between;
  background: transparent; border: none; cursor: pointer;
  font-size: 13px; font-weight: 600; color: var(--dc-text); text-align: left;
  transition: background .15s;
}
.about-fold-head:hover { background: var(--dc-bg-hover, rgba(148,163,184,.12)); }
.about-fold-arrow { color: var(--dc-text-dim); font-size: 14px; transition: transform .2s; }
.about-fold.open .about-fold-arrow { transform: rotate(180deg); }
.about-fold-body { padding: 2px 14px 12px; }
/* 版本号三段式：大版本.小版本.修订，悬停每段看含义 */
.ver-prefix { margin-right: 2px; }
.ver-seg { font-weight: 700; color: var(--dc-text-strong, var(--dc-text)); cursor: help; border-bottom: 1px dotted var(--dc-text-dim); }
.ver-dot { color: var(--dc-text-dim); font-weight: 700; }
/* 版本说明：版本号 + 类型标签 + 说明行 + 左侧时间线竖线 */
.about-vitem { position: relative; padding-left: 16px; }
/* 每个版本项上方一条实线：把各版本横向切齐，扫读更清楚 */
.about-vitem + .about-vitem { margin-top: 14px; padding-top: 14px; }
.about-vitem::after {
  content: ""; position: absolute; left: 16px; right: 0; top: 0; height: 1px;
  background: var(--dc-border);
}
.about-vitem:first-child { padding-top: 14px; }
/* 时间线竖线：从本版本圆点中心向下贯穿到下一版本圆点（top 落在圆点中心，
   所以最新版圆点上方不会露出一小截线头） */
.about-vitem::before {
  content: ""; position: absolute; left: 5px; top: 23px; bottom: -23px;
  width: 1px; background: var(--dc-border);
}
.about-vitem:last-child::before { bottom: 18px; }
/* 节点圆点：与版本号同一水平线，落在左侧缩进区骑在竖线上
   （left 用负值从版本行拉回 vitem 的缩进带，-16px = .about-vitem 的 padding-left） */
.about-rel-ver { position: relative; }
.about-rel-ver::before {
  content: ""; position: absolute; left: -16px; top: 50%;
  width: 11px; height: 11px; margin-top: -5.5px; border-radius: 50%;
  background: var(--dc-primary, #4f8cff); box-shadow: 0 0 0 3px var(--dc-bg-soft);
}
/* 首个正式版用中性灰节点，与后续修订的蓝色区分 */
.about-vitem:first-of-type .about-rel-ver::before { background: var(--dc-text-dim); }
/* 首个正式版（1.0.0）用中性灰，与后续修订的蓝色区分 */
.about-vitem:first-of-type .about-vdot { background: var(--dc-text-dim); }
/* 版本行用四列网格：圆点 | 版本号 | 标签 | 发布日期。
   固定列宽保证「版本号 / 标签 / 日期」在各版本之间垂直对齐（v1.0.1 与 v1.0.0 同一列） */
.about-rel-ver {
  display: grid; grid-template-columns: 58px 128px 1fr;
  align-items: center; column-gap: 8px;
  font-size: 13px; font-weight: 700; color: var(--dc-text); margin-bottom: 8px;
  font-family: var(--dc-mono, ui-monospace, Consolas, monospace);
}
.about-rel-no { white-space: nowrap; }
.about-rel-tags { display: flex; align-items: center; gap: 6px; }
/* 发布日期：右对齐灰色小字 */
.about-rel-date { justify-self: end; font-size: 12px; font-weight: 400; color: var(--dc-text-dim); }
.about-rel-tag {
  font-family: var(--dc-text, inherit); font-size: 11px; font-weight: 600;
  color: var(--dc-primary, #4f8cff); background: var(--dc-primary-wash, rgba(79,140,255,.12));
  border-radius: 999px; padding: 1px 8px;
}
/* 版本类型标签配色：修订=绿、小版本=蓝、大版本=橙、首个版本=灰 */
.about-rel-tag.tag-patch { color: #16a34a; background: rgba(34, 197, 94, .14); }
.about-rel-tag.tag-minor { color: #2563eb; background: rgba(59, 130, 246, .14); }
.about-rel-tag.tag-major { color: #d97706; background: rgba(245, 158, 11, .16); }
.about-rel-tag.tag-first { color: var(--dc-text-dim); background: rgba(148, 163, 184, .16); }
.about-rel-tag.tag-latest { color: var(--dc-primary, #4f8cff); background: var(--dc-primary-wash, rgba(79,140,255,.12)); }
.about-block-body { font-size: 13px; color: var(--dc-text-mid); line-height: 1.8; }
/* 说明行：浅底条目，比裸文字更整齐；左边缘与版本号列对齐（缩进 = 圆点+版本号列宽） */
.about-release-line {
  position: relative; padding: 6px 10px 6px 22px; margin: 0 0 4px 16px;
  background: var(--dc-bg-soft); border-radius: 6px;
  font-size: 13px; color: var(--dc-text-mid, var(--dc-text-dim)); line-height: 1.65;
}
.about-release-line::before { content: '·'; position: absolute; left: 10px; color: var(--dc-primary, #4f8cff); font-weight: 700; }
.about-license { white-space: pre-line; margin-bottom: 8px; }
.about-link { color: var(--dc-primary); text-decoration: none; font-size: 13px; }
.about-link:hover { text-decoration: underline; }
/* 链接组：许可全文 / 第三方声明 / 源码，一行摆下，窄窗口自动折行 */
.about-links { display: flex; flex-wrap: wrap; align-items: center; gap: 6px; }
.about-sep { color: var(--dc-text-dim); font-size: 13px; }
/* 联系信息：二维码是竖图（头像 + 昵称 + 码），给固定宽度、白底圆角，深色主题下也不花 */
.about-contact { display: flex; align-items: flex-start; gap: 18px; }
.about-qr { width: 150px; height: auto; flex: none; border-radius: 10px; background: #fff;
            border: 1px solid var(--dc-border, #e5e7eb); }
.about-contact-txt { display: flex; flex-direction: column; gap: 14px; font-size: 13px;
                     line-height: 1.8; color: var(--dc-text-mid); }
.about-contact-item { display: flex; flex-direction: column; gap: 6px; }
.about-contact-k { font-weight: 600; color: var(--dc-text); }
.about-mail { font-size: 13px; }
.about-mail-hint { margin-left: 8px; color: var(--dc-text-dim); }
/* 数据脱敏：说明沿用全站统一的 .panel-desc 样式，不另做花样 */
/* 四个出口竖排：一行一个开关，名称与作用范围说明跟在后面 —— 竖排比横排更好扫，
   说明也不会被挤到第二行去（横排时四个挤在一行，最后一个的说明常常折行） */
.mask-head { display: flex; flex-direction: column; gap: 8px; margin: 2px 0 14px; }
/* 「配了规则但 AI 上下文出口没开」的提示条：暖橙色，与危险操作的红区分开 */
.mask-warn {
  display: flex; align-items: center; gap: 8px;
  margin: 0 0 14px; padding: 8px 12px; border-radius: 8px;
  border: 1px solid rgba(230, 162, 60, .42); background: rgba(230, 162, 60, .10);
}
.mask-warn-ic { color: #e6a23c; font-size: 15px; }
.mask-warn-tx { flex: 1; min-width: 0; font-size: 12.5px; color: var(--dc-text); line-height: 1.5; }
.mask-warn-btn { flex: none; }
.mask-chan { display: flex; align-items: center; gap: 8px; min-height: 24px; }
.mask-chan-label { font-size: 13px; color: var(--dc-text); }
.mask-chan-hint { font-size: 12px; color: var(--dc-text-dim); }
/* 一张卡片 = 一个库（连接 + 库）。组头把库选一次，组内每行只填 模式/表/列/方式/备注。
   「模式」只在有 Schema 层的引擎出现，所以行内用 flex 换行，不写死列数 */
.mask-list { display: flex; flex-direction: column; gap: 12px; }
.mask-group {
  border: 1px solid var(--dc-border); border-radius: 8px;
  background: var(--dc-bg-soft); overflow: hidden;
}
.mask-group-head {
  display: flex; align-items: center; gap: 8px; flex-wrap: wrap;
  padding: 8px 12px; border-bottom: 1px solid var(--dc-border);
}
/* 连接下拉由 ConnectionSelect 自己算宽度（inline width），所以这里不要给 flex-basis，否则量不出效果 */
.mask-group-conn { flex: none; }
/* MCP「默认库 + 模式」同一行：模式只在 schema 层级的类型上出现 */
.mcp-scope-row { display: flex; align-items: center; gap: 8px; }
/* 宽度由 JS 按选中值量（fitSelectWidth）后写 inline style，这里只是量之前的初始值：
   取与 JS 同一个下限，首帧就从最窄开始、只在名字长时变宽，不会先宽后窄地闪一下 */
.mcp-scope-row .mcp-db-sel { width: 130px; }
.mcp-scope-row .mcp-schema-sel { width: 92px; }
.mask-group-db { flex: 0 0 190px; }
.mask-sel-icon { color: var(--dc-text-dim); font-size: 13px; }
.mask-group-count { font-size: 12px; color: var(--dc-text-dim); }
.mask-group-ops { margin-left: auto; display: flex; align-items: center; gap: 6px; }
.mask-group-body { padding: 6px 12px 10px; }
.mask-rule-row { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; padding: 5px 0; }
.mask-rule-row + .mask-rule-row { border-top: 1px dashed var(--dc-border); }
/* 各列宽度：表/列是主要输入，给宽一点；备注吃剩余空间 */
.mask-rule-row .c-schema { flex: 0 0 130px; }
.mask-rule-row .c-table { flex: 0 0 176px; }
.mask-rule-row .c-column { flex: 0 0 176px; }
.mask-rule-row .c-method { flex: 0 0 158px; }
.mask-rule-row .c-note { flex: 1 1 160px; min-width: 140px; }
/* 空态：虚线框 + 图标，比一行小灰字更像「这里可以点」 */
.mask-group-empty {
  display: flex; align-items: center; justify-content: center; gap: 6px;
  margin: 8px 0 2px; padding: 12px;
  border: 1px dashed var(--dc-border); border-radius: 8px;
  font-size: 12px; color: var(--dc-text-dim);
}
.mask-empty {
  display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 8px;
  padding: 26px 16px; border: 1px dashed var(--dc-border); border-radius: 10px;
  background: var(--dc-bg-soft);
  text-align: center; font-size: 12.5px; line-height: 1.7; color: var(--dc-text-dim);
}
.mask-empty-icon { font-size: 22px; color: var(--dc-primary); opacity: .85; }
.mask-actions { margin-top: 12px; }
.mask-send-pref {
  display: flex; align-items: center; gap: 10px; flex-wrap: wrap;
  margin: 12px 0 4px; padding: 9px 12px;
  border: 1px solid var(--dc-bg-hover); border-radius: 8px; background: var(--dc-bg-soft);
  font-size: 13px; color: var(--dc-text);
}
.mask-send-pref-hint { color: var(--dc-text-dim); font-size: 12px; }
.wiz-full { width: 100%; }
/* 配置包导入导出：两个按钮 + 隐藏的 file input */
.config-actions { display: flex; gap: 10px; flex-wrap: wrap; margin: 14px 0 10px; }
.config-file { display: none; }
.config-note {
  max-width: 760px; padding: 10px 12px; border-radius: 8px;
  border: 1px solid var(--dc-bg-hover); background: var(--dc-bg-soft);
  color: var(--dc-text-dim); font-size: 12.5px; line-height: 1.7;
}
/* AES 密钥：小标题 + 一行「输入框 + 复制 + 随机生成」 */
.mask-key { margin: 0 0 14px; }
.mask-key-title { font-size: 13px; color: var(--dc-text); margin-bottom: 6px; }
.mask-key-row { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; }
.mask-key-input { max-width: 420px; }
/* 密钥是 base64/口令这种机器串，等宽字体更好辨认 */
.mask-key-input :deep(.el-input__inner) { font-family: var(--dc-mono, ui-monospace, Consolas, monospace); font-size: 12px; }

.mask-saved { margin-left: 10px; font-size: 12px; color: var(--dc-text-dim); }
</style>

<style>
/* ---------- 主题选择卡片（仅出现在设置弹窗内） ---------- */
.theme-options { display: flex; gap: 16px; margin-top: 6px; flex-wrap: wrap; }
.theme-opt {
  position: relative; width: 206px; cursor: pointer;
  border: 1.5px solid var(--dc-border); border-radius: 12px;
  background: var(--dc-bg-soft); padding: 10px 10px 12px;
  transition: border-color .18s ease, transform .18s ease, box-shadow .18s ease;
}
.theme-opt:hover { border-color: var(--dc-border-strong); transform: translateY(-1px); }
.theme-opt.active { border-color: var(--dc-primary); box-shadow: 0 0 0 3px var(--dc-primary-wash); }
.theme-prev {
  position: relative; display: flex; height: 84px; margin-bottom: 9px;
  border-radius: 8px; overflow: hidden; border: 1px solid var(--dc-border-soft);
}
.pv-sidebar { width: 34%; height: 100%; }
.pv-main { position: relative; flex: 1; height: 100%; padding: 11px 9px; display: flex; flex-direction: column; gap: 7px; }
.pv-line { display: block; height: 7px; width: 100%; border-radius: 4px; }
.pv-line.short { width: 58%; }
.pv-ctl {
  position: absolute; right: 8px; bottom: 8px; width: 52px; height: 22px;
  border-radius: 11px; border: 1px solid transparent;
}
.pv-ctl::after {
  content: ''; position: absolute; top: 4px; width: 14px; height: 14px; border-radius: 50%;
  background: var(--dc-primary); box-shadow: 0 1px 3px rgba(0, 0, 0, .2);
}
/* 跟随系统：半边浅色半边深色 */
.prev-system .pv-sidebar { background: #1f222b; }
.prev-system .pv-main { background: #eef1f6; }
.prev-system .pv-line { background: #c6cdd8; }
.prev-system .pv-ctl { background: #dfe4ee; border-color: #cfd6e2; }
.prev-system .pv-ctl::after { left: 4px; }
/* 浅色 */
.prev-light .pv-sidebar { background: #e2e7f0; }
.prev-light .pv-main { background: #ffffff; }
.prev-light .pv-line { background: #e6ebf3; }
.prev-light .pv-ctl { background: #f1f4f9; border-color: #cfd6e2; }
.prev-light .pv-ctl::after { left: 4px; }
/* 深色 */
.prev-dark .pv-sidebar { background: #1f222b; }
.prev-dark .pv-main { background: #12151b; }
.prev-dark .pv-line { background: #2c3140; }
.prev-dark .pv-ctl { background: #242833; border-color: #3a3f4f; }
.prev-dark .pv-ctl::after { left: 4px; }
.theme-opt-info { padding-right: 4px; }
.theme-opt-name { color: var(--dc-text-strong); font-size: 14px; font-weight: 600; }
.theme-opt-desc { color: var(--dc-text-dim); font-size: 12px; line-height: 1.5; margin-top: 2px; }
.theme-opt-check {
  position: absolute; top: 8px; right: 8px; font-size: 18px;
  color: var(--dc-primary); background: var(--dc-bg-soft); border-radius: 50%;
}
.theme-hint {
  display: flex; align-items: center; gap: 6px; margin-top: 14px;
  color: var(--dc-text-dim); font-size: 13px;
}

/* 覆盖 el-dialog 在暗色主题下的样式 */
.settings-dialog .el-dialog__header { margin-right: 0; padding: 16px 20px; border-bottom: 1px solid var(--dc-border); }
/* 这一整段没有 scoped（.el-dialog 是本组件之外渲染的节点，带 data-v 的选择器根本命中不了），
   所以这里是**全局**规则，一律用 .settings-dialog 前缀收窄范围。
   弹窗自身定高：正文才有「剩余高度」可分；全屏时 dialogMaximize 会写内联高度覆盖它。 */
.el-dialog.settings-dialog {
  display: flex; flex-direction: column; overflow: hidden;
  height: min(880px, calc(100vh - 48px));
}
/* 正文只负责把高度交给 .settings-body，自己绝不滚动：滚动分别发生在
   左栏（.settings-tabs）和右栏（.settings-content）里。
   多带 .el-overlay-dialog 一层，是为了在特异性上压过全局的
   `.el-dialog.dc-resizable > .el-dialog__body { overflow: auto }`（同权重时靠加载顺序，不可靠）。 */
.el-overlay-dialog .el-dialog.settings-dialog > .el-dialog__body {
  padding: 0;
  flex: 1 1 auto; min-height: 0;
  display: flex; overflow: hidden;
}
.settings-dialog .el-dialog__headerbtn { top: 4px; right: 8px; }
/* 全屏态：弹窗高度被写成「视口 - 24」，覆盖上面的定高；其余规则与非全屏完全一致，
   左右两栏照样各自滚。 */
.settings-dialog.dc-max .settings-body { height: 100%; }
.fmt-preview-note { color: var(--dc-text-dim); }
.fmt-sql-kw { color: var(--dc-sql-kw); font-weight: 600; }
.fmt-kw-hl { background: var(--dc-sql-hl-wash); color: var(--dc-sql-hl); font-weight: 700; text-decoration: underline; text-decoration-color: var(--dc-sql-hl); }
</style>
