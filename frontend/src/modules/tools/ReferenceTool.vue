<template>
  <div class="tool-panel">
    <!-- User-Agent 速查 -->
    <template v-if="kind === 'ua'">
      <div class="tool-toolbar">
        <div class="tool-controls">
          <el-input
            v-model="uaQuery"
            size="small"
            class="ref-search"
            clearable
            spellcheck="false"
            :placeholder="tt('tools.ref.searchUa')"
          >
            <template #prefix><el-icon><Search /></el-icon></template>
          </el-input>
        </div>
        <div class="tool-actions">
          <span class="tool-hint">{{ filteredUas.length }} / {{ UA_LIST.length }}</span>
        </div>
      </div>

      <section class="tool-shell">
        <div class="tool-pane-head">
          <span class="tool-pane-title">{{ tt('tools.ref.label') }}</span>
          <span class="tool-pane-meta">{{ tt('tools.table.rows', { n: filteredUas.length }) }}</span>
        </div>
        <div v-if="!filteredUas.length" class="tool-empty">
          <el-icon><Search /></el-icon>
          <span>{{ tt('tools.ref.empty') }}</span>
        </div>
        <div v-else class="tool-table-wrap">
          <table class="tool-table ua-table">
            <thead>
              <tr>
                <th style="width: 190px">{{ tt('tools.ref.label') }}</th>
                <th>{{ tt('tools.ref.value') }}</th>
                <th style="width: 60px"></th>
              </tr>
            </thead>
            <tbody>
              <tr v-for="(u, i) in filteredUas" :key="i">
                <td>{{ loc(u.name) }}</td>
                <td class="mono">{{ u.value }}</td>
                <td class="actions">
                  <button type="button" class="tool-mini" :title="tt('tools.copy')" @click="copyText(u.value)">
                    <el-icon><CopyDocument /></el-icon>
                  </button>
                </td>
              </tr>
            </tbody>
          </table>
        </div>
      </section>
    </template>

    <!-- HTTP 状态码 -->
    <template v-else>
      <div class="tool-toolbar">
        <div class="tool-controls">
          <el-input
            v-model="statusQuery"
            size="small"
            class="ref-search"
            clearable
            spellcheck="false"
            :placeholder="tt('tools.ref.searchStatus')"
          >
            <template #prefix><el-icon><Search /></el-icon></template>
          </el-input>
        </div>
        <div class="tool-actions">
          <span class="tool-hint">{{ filteredStatusCount }} / {{ STATUS_CODES.length }}</span>
        </div>
      </div>

      <section class="tool-shell">
        <div v-if="!groups.length" class="tool-empty">
          <el-icon><Search /></el-icon>
          <span>{{ tt('tools.ref.empty') }}</span>
        </div>
        <div v-else class="ref-table">
          <div class="ref-head">
            <span>{{ tt('tools.ref.code') }}</span>
            <span>{{ tt('tools.ref.name') }}</span>
            <span>{{ tt('tools.ref.desc') }}</span>
          </div>
          <div class="ref-scroll">
            <template v-for="g in groups" :key="g.digit">
              <div class="ref-group">
                <span>{{ tt(g.labelKey) }}</span>
                <span class="ref-group-count">{{ g.items.length }}</span>
              </div>
              <div v-for="s in g.items" :key="s.code" class="ref-row">
                <span class="ref-code">{{ s.code }}</span>
                <span class="ref-name">{{ s.name }}</span>
                <span class="ref-desc">{{ loc(s.desc) }}</span>
              </div>
            </template>
          </div>
        </div>
      </section>
    </template>
  </div>
</template>

<script setup>
import { computed, ref } from 'vue'
import { Search, CopyDocument } from '@element-plus/icons-vue'
import { tt } from './toolsText'
import { copyText } from './toolsUi'
import { loc } from './toolRegistry'

const props = defineProps({
  tool: { type: Object, default: () => ({}) }
})
const kind = computed(() => (props.tool?.id === 'net-status' ? 'status' : 'ua'))

const UA_LIST = [
  { name: ['Chrome（Windows）', 'Chrome (Windows)'], value: 'Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36' },
  { name: ['Chrome（macOS）', 'Chrome (macOS)'], value: 'Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36' },
  { name: ['Chrome（Android）', 'Chrome (Android)'], value: 'Mozilla/5.0 (Linux; Android 14; Pixel 8) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Mobile Safari/537.36' },
  { name: ['Edge（Windows）', 'Edge (Windows)'], value: 'Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36 Edg/131.0.0.0' },
  { name: ['Firefox（Windows）', 'Firefox (Windows)'], value: 'Mozilla/5.0 (Windows NT 10.0; Win64; x64; rv:133.0) Gecko/20100101 Firefox/133.0' },
  { name: ['Firefox（macOS）', 'Firefox (macOS)'], value: 'Mozilla/5.0 (Macintosh; Intel Mac OS X 10.15; rv:133.0) Gecko/20100101 Firefox/133.0' },
  { name: ['Safari（macOS）', 'Safari (macOS)'], value: 'Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.1 Safari/605.1.15' },
  { name: ['Safari（iPhone）', 'Safari (iPhone)'], value: 'Mozilla/5.0 (iPhone; CPU iPhone OS 18_1 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.1 Mobile/15E148 Safari/604.1' },
  { name: ['Chrome（iPhone）', 'Chrome (iPhone)'], value: 'Mozilla/5.0 (iPhone; CPU iPhone OS 18_1 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) CriOS/131.0.6778.73 Mobile/15E148 Safari/604.1' },
  { name: ['微信内置浏览器（Android）', 'WeChat (Android)'], value: 'Mozilla/5.0 (Linux; Android 14; Pixel 8 Build/AP2A.240805.005) AppleWebKit/537.36 (KHTML, like Gecko) Version/4.0 Chrome/116.0.0.0 Mobile Safari/537.36 MicroMessenger/8.0.50.2701 NetType/WIFI Language/zh_CN' },
  { name: ['微信内置浏览器（iOS）', 'WeChat (iOS)'], value: 'Mozilla/5.0 (iPhone; CPU iPhone OS 18_1 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Mobile/15E148 MicroMessenger/8.0.50(0x1800322d) NetType/WIFI Language/zh_CN' },
  { name: ['curl', 'curl'], value: 'curl/8.10.1' },
  { name: ['Python requests', 'Python requests'], value: 'python-requests/2.32.3' },
  { name: ['Go HTTP Client', 'Go HTTP Client'], value: 'Go-http-client/1.1' },
  { name: ['Postman', 'Postman'], value: 'PostmanRuntime/7.42.0' },
  { name: ['Googlebot', 'Googlebot'], value: 'Mozilla/5.0 (compatible; Googlebot/2.1; +http://www.google.com/bot.html)' }
]

const STATUS_CODES = [
  { code: 100, name: 'Continue', desc: ['继续发送请求体', 'Continue sending the request body'] },
  { code: 101, name: 'Switching Protocols', desc: ['按 Upgrade 头切换协议', 'Switching protocols per Upgrade header'] },
  { code: 102, name: 'Processing', desc: ['WebDAV 请求正在处理', 'WebDAV request is being processed'] },

  { code: 200, name: 'OK', desc: ['请求成功', 'Request succeeded'] },
  { code: 201, name: 'Created', desc: ['已创建新资源', 'New resource created'] },
  { code: 202, name: 'Accepted', desc: ['已接受，处理尚未完成', 'Accepted for processing, not yet completed'] },
  { code: 203, name: 'Non-Authoritative Information', desc: ['返回的元信息来自代理而非源站', 'Metadata from a proxy rather than origin'] },
  { code: 204, name: 'No Content', desc: ['成功但无响应体', 'Success with no response body'] },
  { code: 205, name: 'Reset Content', desc: ['要求客户端重置视图', 'Client should reset the document view'] },
  { code: 206, name: 'Partial Content', desc: ['范围请求成功，返回部分内容', 'Partial content for a range request'] },

  { code: 300, name: 'Multiple Choices', desc: ['存在多个可选资源', 'Multiple options for the resource'] },
  { code: 301, name: 'Moved Permanently', desc: ['资源已永久移动', 'Resource permanently moved'] },
  { code: 302, name: 'Found', desc: ['临时重定向', 'Temporary redirect'] },
  { code: 303, name: 'See Other', desc: ['用 GET 访问 Location 地址', 'Fetch Location with GET'] },
  { code: 304, name: 'Not Modified', desc: ['内容未修改，命中协商缓存', 'Not modified — cached copy is valid'] },
  { code: 307, name: 'Temporary Redirect', desc: ['临时重定向并保持请求方法', 'Temporary redirect preserving method'] },
  { code: 308, name: 'Permanent Redirect', desc: ['永久重定向并保持请求方法', 'Permanent redirect preserving method'] },

  { code: 400, name: 'Bad Request', desc: ['请求参数或格式错误', 'Malformed request syntax or parameters'] },
  { code: 401, name: 'Unauthorized', desc: ['未认证，需要登录凭证', 'Authentication required'] },
  { code: 402, name: 'Payment Required', desc: ['需要付款（保留状态码）', 'Payment required (reserved)'] },
  { code: 403, name: 'Forbidden', desc: ['已认证但无权限访问', 'Authenticated but not permitted'] },
  { code: 404, name: 'Not Found', desc: ['请求的资源不存在', 'Resource not found'] },
  { code: 405, name: 'Method Not Allowed', desc: ['请求方法不被允许', 'Request method not allowed'] },
  { code: 406, name: 'Not Acceptable', desc: ['无法满足 Accept 头的要求', 'Cannot satisfy Accept headers'] },
  { code: 407, name: 'Proxy Authentication Required', desc: ['需要代理身份认证', 'Proxy authentication required'] },
  { code: 408, name: 'Request Timeout', desc: ['请求超时', 'Request timed out'] },
  { code: 409, name: 'Conflict', desc: ['请求与资源当前状态冲突', 'Request conflicts with resource state'] },
  { code: 410, name: 'Gone', desc: ['资源已永久删除', 'Resource permanently gone'] },
  { code: 411, name: 'Length Required', desc: ['缺少 Content-Length 头', 'Content-Length header required'] },
  { code: 412, name: 'Precondition Failed', desc: ['请求前置条件不成立', 'Precondition failed'] },
  { code: 413, name: 'Payload Too Large', desc: ['请求体超过服务器限制', 'Request body too large'] },
  { code: 414, name: 'URI Too Long', desc: ['请求 URI 过长', 'Request URI too long'] },
  { code: 415, name: 'Unsupported Media Type', desc: ['不支持的请求内容类型', 'Unsupported media type'] },
  { code: 416, name: 'Range Not Satisfiable', desc: ['请求范围无法满足', 'Requested range not satisfiable'] },
  { code: 429, name: 'Too Many Requests', desc: ['请求过于频繁，已触发限流', 'Too many requests — rate limited'] },

  { code: 500, name: 'Internal Server Error', desc: ['服务器内部错误', 'Internal server error'] },
  { code: 501, name: 'Not Implemented', desc: ['服务器不支持该功能', 'Functionality not implemented'] },
  { code: 502, name: 'Bad Gateway', desc: ['网关从上游收到无效响应', 'Invalid response from upstream server'] },
  { code: 503, name: 'Service Unavailable', desc: ['服务暂不可用（过载或维护）', 'Service unavailable (overload or maintenance)'] },
  { code: 504, name: 'Gateway Timeout', desc: ['网关等待上游响应超时', 'Gateway timed out waiting for upstream'] },
  { code: 505, name: 'HTTP Version Not Supported', desc: ['不支持的 HTTP 版本', 'HTTP version not supported'] }
]

// ---------- UA ----------
const uaQuery = ref('')
const filteredUas = computed(() => {
  const q = uaQuery.value.trim().toLowerCase()
  if (!q) return UA_LIST
  return UA_LIST.filter((u) =>
    u.value.toLowerCase().includes(q) ||
    u.name[0].toLowerCase().includes(q) ||
    u.name[1].toLowerCase().includes(q)
  )
})

// ---------- 状态码 ----------
const statusQuery = ref('')
const groups = computed(() => {
  const q = statusQuery.value.trim().toLowerCase()
  const out = []
  for (const d of ['1', '2', '3', '4', '5']) {
    const items = STATUS_CODES.filter((s) => {
      if (String(s.code)[0] !== d) return false
      if (!q) return true
      return String(s.code).includes(q) ||
        s.name.toLowerCase().includes(q) ||
        s.desc[0].toLowerCase().includes(q) ||
        s.desc[1].toLowerCase().includes(q)
    })
    if (items.length) out.push({ digit: d, labelKey: `tools.ref.class.${d}`, items })
  }
  return out
})
const filteredStatusCount = computed(() => groups.value.reduce((n, g) => n + g.items.length, 0))
</script>

<style scoped>
.ref-search { width: 320px; max-width: 100%; }
.ua-table td:nth-child(2) { min-width: 320px; }
.ref-table { flex: 1; min-height: 0; display: flex; flex-direction: column; }
.ref-head, .ref-row {
  display: grid; grid-template-columns: 86px 250px minmax(0, 1fr);
  gap: 12px; padding: 8px 14px; align-items: baseline;
}
.ref-head {
  flex-shrink: 0; background: var(--dc-bg-soft); border-bottom: 1px solid var(--dc-border);
  color: var(--dc-text-dim); font-size: 11.5px; font-weight: 600;
}
.ref-scroll { flex: 1; min-height: 0; overflow: auto; }
.ref-group {
  position: sticky; top: 0; z-index: 1;
  display: flex; align-items: center; gap: 6px;
  padding: 6px 14px; background: var(--dc-bg-soft);
  border-bottom: 1px solid var(--dc-border-soft); border-top: 1px solid var(--dc-border-soft);
  color: var(--dc-text-dim); font-size: 11.5px; font-weight: 700; letter-spacing: .3px;
}
.ref-group-count { font-weight: 500; color: var(--dc-text-weak); }
.ref-row { border-bottom: 1px solid var(--dc-border-soft); font-size: 12.5px; }
.ref-row:hover { background: var(--dc-hover-wash); }
.ref-code { font-family: var(--dc-mono-font); font-weight: 700; color: var(--dc-primary); }
.ref-name { color: var(--dc-text); }
.ref-desc { color: var(--dc-text-mid); line-height: 1.5; }
</style>
