/**
 * 服务器终端底部工具栏：历史命令、快捷指令（内置默认 + 自定义）、目标/执行模式偏好。
 *
 * 存放：localStorage 的 `devx_ops_toolbar`，并通过 settings.js 的 UI_BACKEND_KEYS
 * 自动镜像到后端 app_settings（ui.opsToolbar），换机器 / 清缓存不丢。
 */
import { ref } from 'vue'
import { persistUI } from './settings'

export const OPS_TOOLBAR_LS = 'devx_ops_toolbar'

/** 与后端 ops_rdp::is_rdp_host 口径一致：Windows 且非 22 端口按 RDP 桌面连接处理 */
export const isRdpHost = (host) =>
  String(host?.os || '').toLowerCase() === 'windows' && Number(host?.port) !== 22

/** 内置快捷指令：name 为 i18n 键（自定义指令 name 为字面量） */
export const BUILTIN_QUICK_COMMANDS = [
  // 系统资源
  { id: 'b-uptime', category: 'sys', name: 'plat.ops.tb.q.uptime', cmd: 'uptime; echo "---"; top -bn1 | head -20' },
  { id: 'b-mem', category: 'sys', name: 'plat.ops.tb.q.mem', cmd: 'free -h; echo "---"; df -h /' },
  { id: 'b-os', category: 'sys', name: 'plat.ops.tb.q.os', cmd: 'uname -a; echo "---"; cat /etc/os-release | head -8' },
  { id: 'b-inode', category: 'sys', name: 'plat.ops.tb.q.inode', cmd: 'df -ih' },
  // 进程与服务
  { id: 'b-topcpu', category: 'proc', name: 'plat.ops.tb.q.topcpu', cmd: 'ps -eo pid,ppid,user,%cpu,%mem,etime,cmd --sort=-%cpu | head -20' },
  { id: 'b-topmem', category: 'proc', name: 'plat.ops.tb.q.topmem', cmd: 'ps -eo pid,ppid,user,%cpu,%mem,etime,cmd --sort=-%mem | head -20' },
  { id: 'b-svc-failed', category: 'proc', name: 'plat.ops.tb.q.svcFailed', cmd: 'systemctl list-units --type=service --state=failed --no-pager' },
  { id: 'b-svc-list', category: 'proc', name: 'plat.ops.tb.q.svcList', cmd: 'systemctl list-units --type=service --state=running --no-pager' },
  // 磁盘与目录
  { id: 'b-disk', category: 'disk', name: 'plat.ops.tb.q.disk', cmd: 'df -hT' },
  { id: 'b-bigdirs', category: 'disk', name: 'plat.ops.tb.q.bigdirs', cmd: 'du -hx --max-depth=2 / 2>/dev/null | sort -rh | head -20' },
  { id: 'b-mount', category: 'disk', name: 'plat.ops.tb.q.mount', cmd: 'mount | column -t' },
  // 网络
  { id: 'b-ip', category: 'net', name: 'plat.ops.tb.q.ip', cmd: 'ip addr; echo "---"; ip route' },
  { id: 'b-ports', category: 'net', name: 'plat.ops.tb.q.ports', cmd: 'ss -lntup 2>/dev/null || netstat -lntup' },
  { id: 'b-conns', category: 'net', name: 'plat.ops.tb.q.conns', cmd: "ss -ant | awk '{print $1}' | sort | uniq -c | sort -rn" },
  { id: 'b-dns', category: 'net', name: 'plat.ops.tb.q.dns', cmd: 'cat /etc/resolv.conf; echo "---"; getent hosts localhost' },
  // 日志
  { id: 'b-dmesg', category: 'log', name: 'plat.ops.tb.q.dmesg', cmd: 'dmesg -T 2>/dev/null | tail -50' },
  { id: 'b-journal-err', category: 'log', name: 'plat.ops.tb.q.journalErr', cmd: 'journalctl -p err -n 100 --no-pager' },
  { id: 'b-authlog', category: 'log', name: 'plat.ops.tb.q.authlog', cmd: 'tail -n 100 /var/log/secure 2>/dev/null || tail -n 100 /var/log/auth.log 2>/dev/null' },
  { id: 'b-syslog', category: 'log', name: 'plat.ops.tb.q.syslog', cmd: 'tail -n 100 /var/log/messages 2>/dev/null || journalctl -n 100 --no-pager' },
  // 中间件 / 容器
  { id: 'b-docker', category: 'app', name: 'plat.ops.tb.q.docker', cmd: "docker ps -a --format 'table {{.Names}}\\t{{.Status}}\\t{{.Ports}}'" },
  { id: 'b-java', category: 'app', name: 'plat.ops.tb.q.java', cmd: "ps -ef | grep -i '[j]ava'" },
  { id: 'b-redis', category: 'app', name: 'plat.ops.tb.q.redis', cmd: 'redis-cli ping 2>&1' },
  { id: 'b-nginx', category: 'app', name: 'plat.ops.tb.q.nginx', cmd: 'nginx -t 2>&1; systemctl status nginx --no-pager 2>/dev/null' }
].map((q) => ({ ...q, builtin: true }))

export const OPS_TOOLBAR_CATEGORIES = ['sys', 'proc', 'disk', 'net', 'log', 'app', 'custom']

export const opsToolbarDefaults = {
  history: [],            // { cmd, at, host, scope } 最新在前，最多 300 条
  quicks: [],             // 自定义快捷指令 { id, name, cmd, category, danger, fav }
  hiddenBuiltins: [],     // 用户隐藏掉的内置快捷指令 id
  favs: [],               // 收藏的内置快捷指令 id
  targetMode: 'all',      // all | selected | custom
  customTargets: [],      // targetMode=custom 时选中的主机 id
  syncInput: false        // 同步输入：当前终端敲键盘广播到所有打开的终端
}

const MAX_HISTORY = 300

const asArray = (v) => (Array.isArray(v) ? v : [])

export const normalizeOpsToolbar = (raw) => {
  const r = raw && typeof raw === 'object' ? raw : {}
  const d = opsToolbarDefaults
  const history = asArray(r.history)
    .filter((h) => h && typeof h.cmd === 'string' && h.cmd.trim())
    .slice(0, MAX_HISTORY)
    .map((h) => ({
      cmd: h.cmd.trim().slice(0, 4000),
      at: Number(h.at) || 0,
      host: typeof h.host === 'string' ? h.host.slice(0, 120) : '',
      scope: typeof h.scope === 'string' ? h.scope.slice(0, 40) : ''
    }))
  const quicks = asArray(r.quicks)
    .filter((q) => q && typeof q.cmd === 'string' && q.cmd.trim())
    .slice(0, 200)
    .map((q, i) => ({
      id: typeof q.id === 'string' && q.id ? q.id.slice(0, 80) : `c-${Date.now()}-${i}`,
      name: typeof q.name === 'string' && q.name.trim() ? q.name.trim().slice(0, 80) : q.cmd.trim().slice(0, 40),
      cmd: q.cmd.trim().slice(0, 4000),
      category: 'custom',
      fav: !!q.fav,
      builtin: false
    }))
  return {
    history,
    quicks,
    hiddenBuiltins: asArray(r.hiddenBuiltins).filter((id) => typeof id === 'string'),
    favs: asArray(r.favs).filter((id) => typeof id === 'string'),
    targetMode: ['all', 'selected', 'custom'].includes(r.targetMode) ? r.targetMode : d.targetMode,
    customTargets: asArray(r.customTargets).filter((id) => typeof id === 'string'),
    syncInput: typeof r.syncInput === 'boolean' ? r.syncInput : d.syncInput
  }
}

const readStored = () => {
  try { return JSON.parse(localStorage.getItem(OPS_TOOLBAR_LS) || '{}') || {} } catch { return {} }
}

export const getOpsToolbarSettings = () => normalizeOpsToolbar(readStored())

export const opsToolbarPrefs = ref(getOpsToolbarSettings())

export const saveOpsToolbarSettings = (next) => {
  const norm = normalizeOpsToolbar(next)
  opsToolbarPrefs.value = norm
  persistUI(OPS_TOOLBAR_LS, JSON.stringify(norm))
  return norm
}

const patchOpsToolbar = (patch) => saveOpsToolbarSettings({ ...opsToolbarPrefs.value, ...patch })

/** 记一条历史：同一条命令连续重复时只更新时间，不刷屏 */
export const addToolbarHistory = (cmd, meta = {}) => {
  const line = String(cmd || '').trim()
  if (!line) return
  const cur = opsToolbarPrefs.value
  const history = cur.history.slice()
  if (history[0]?.cmd === line) {
    history[0] = { ...history[0], at: Date.now() }
  } else {
    const dup = history.findIndex((h) => h.cmd === line)
    if (dup !== -1) history.splice(dup, 1)
    history.unshift({
      cmd: line,
      at: Date.now(),
      host: String(meta.host || '').slice(0, 120),
      scope: String(meta.scope || '').slice(0, 40)
    })
  }
  patchOpsToolbar({ history: history.slice(0, MAX_HISTORY) })
}

export const clearToolbarHistory = () => patchOpsToolbar({ history: [] })

export const removeToolbarHistory = (at) =>
  patchOpsToolbar({ history: opsToolbarPrefs.value.history.filter((h) => h.at !== at) })

/** 快捷指令模板变量：{{host}} / {{name}} / {{user}} / {{port}} */
export const renderQuickCommand = (cmd, host) => {
  return String(cmd || '')
    .replace(/\{\{\s*host\s*\}\}/g, String(host?.host || ''))
    .replace(/\{\{\s*name\s*\}\}/g, String(host?.name || ''))
    .replace(/\{\{\s*user\s*\}\}/g, String(host?.username || ''))
    .replace(/\{\{\s*port\s*\}\}/g, String(host?.port || 22))
}

export const quickDisplayName = (item, tr) => {
  if (!item) return ''
  return item.builtin ? tr(item.name) : item.name
}

const reloadFromStore = () => { opsToolbarPrefs.value = getOpsToolbarSettings() }
if (typeof window !== 'undefined') window.addEventListener('devx-ui-hydrated', reloadFromStore)
