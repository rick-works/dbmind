// 判断编辑器里的文本是不是「自然语言描述」（需要让大模型转成 SQL）而不是 SQL 语句。
//
// 只在用户点执行时用来决定要不要先走 NL→SQL：
// - 先抹掉注释与字符串 / 引号标识符，只看「结构」部分；
// - 结构部分里没有中文 ⇒ 不是自然语言（SQL 字面量里的中文、中文注释都不误判）；
// - 结构部分以 SQL 关键字开头 ⇒ 是 SQL（`SELECT 姓名 FROM 用户` 这种中文标识符照常当 SQL）。
//
// 纯函数、无依赖，配 sqlNl.test.mjs 直测。

const SQL_HEAD_KEYWORDS = [
  'select', 'with', 'insert', 'update', 'delete', 'replace', 'merge',
  'create', 'alter', 'drop', 'truncate', 'rename',
  'grant', 'revoke', 'show', 'desc', 'describe', 'explain',
  'call', 'exec', 'execute', 'prepare', 'deallocate',
  'use', 'set', 'begin', 'start', 'commit', 'rollback', 'savepoint', 'release',
  'lock', 'unlock', 'analyze', 'vacuum', 'pragma', 'copy', 'load', 'values', 'table',
  'declare', 'do', 'handler', 'if', 'while', 'repeat', 'return', 'kill', 'flush', 'reset'
]
const SQL_HEAD_RE = new RegExp('^\\s*\\(*\\s*(?:' + SQL_HEAD_KEYWORDS.join('|') + ')\\b', 'i')

/** 抹掉注释（-- / # / 块注释）与字符串、引号标识符，只留下 SQL 的「骨架」用于意图判断 */
export const stripSqlNoise = (text) => {
  const s = String(text || '')
  const n = s.length
  let out = ''
  let i = 0
  while (i < n) {
    const ch = s[i]
    const next = s[i + 1]
    // 行注释：-- 或 #（MySQL 风格）
    if ((ch === '-' && next === '-') || ch === '#') {
      while (i < n && s[i] !== '\n') i++
      continue
    }
    // 块注释：/* ... */
    if (ch === '/' && next === '*') {
      i += 2
      while (i < n && !(s[i] === '*' && s[i + 1] === '/')) i++
      i = Math.min(n, i + 2)
      out += ' '
      continue
    }
    // 字符串字面量与引号标识符：'…' "…" `…`（反引号内没有反斜杠转义）
    if (ch === "'" || ch === '"' || ch === '`') {
      const quote = ch
      i++
      while (i < n) {
        if (s[i] === '\\' && quote !== '`') { i += 2; continue }
        if (s[i] === quote) {
          if (s[i + 1] === quote) { i += 2; continue }
          i++
          break
        }
        i++
      }
      out += ' '
      continue
    }
    out += ch
    i++
  }
  return out
}

/**
 * 是否是「自然语言输入」：结构里有中文、且不是以 SQL 关键字开头。
 * 例如「查询上个月销量前 10 的商品」=> true；`select * from t where name = '张三'` => false。
 */
export const isNaturalLanguageInput = (text) => {
  const raw = String(text || '').replace(/^\uFEFF/, '').trim()
  if (!raw) return false
  const bare = stripSqlNoise(raw)
  if (!/[\u3400-\u9fff]/.test(bare)) return false
  return !SQL_HEAD_RE.test(bare)
}

/**
 * 文本是不是一条 SQL 语句（与 isNaturalLanguageInput 同一套首关键字口径）。
 * 模型有时不写 SQL 而是回一段说明（「无法生成 SQL：…请补充字段」）——
 * 这种文本不能被回填进编辑器，更不能当成写语句弹二次确认。
 */
export const looksLikeSql = (text) => {
  const raw = String(text || '').replace(/^\uFEFF/, '').trim()
  if (!raw) return false
  return SQL_HEAD_RE.test(stripSqlNoise(raw))
}

/**
 * 把自然语言原句留成 SQL 上方的块注释（`/* 原文 *\/`），避免转换后中文描述被覆盖丢掉。
 * 原文里的 `*\/` 会把注释提前闭合，拆成 `* /`；空描述则只返回 SQL。
 */
export const withNlComment = (description, sql) => {
  const body = String(sql || '').trim()
  const text = String(description || '').replace(/\r\n?/g, '\n').trim()
  if (!text) return body
  // 多行（例如追加了「补充信息」的最新版问题）用对齐块注释更清晰
  if (text.includes('\n')) return `${blockComment(text.split('\n'))}\n${body}`
  return `/* ${text.replace(/\*\//g, '* /')} */\n${body}`
}

/**
 * 把一段说明按显示宽度折行（中文按 2 列算），用来把模型解释排进 SQL 注释块。
 */
export const wrapCommentText = (text, maxWidth = 68) => {
  const out = []
  for (const rawLine of String(text || '').replace(/\r\n?/g, '\n').split('\n')) {
    const line = rawLine.trim()
    if (!line) { out.push(''); continue }
    let cur = ''
    let width = 0
    for (const ch of line) {
      const w = ch.charCodeAt(0) > 0xff ? 2 : 1
      if (width + w > maxWidth && cur) {
        out.push(cur)
        cur = ''
        width = 0
      }
      cur += ch
      width += w
    }
    if (cur) out.push(cur)
  }
  while (out.length && out[0] === '') out.shift()
  while (out.length && out[out.length - 1] === '') out.pop()
  return out
}

/**
 * 把若干行排成块注释 `/* ... *\/`（每行以 ` * ` 开头，空行写 ` *`）。
 * 行内的 `*\/` 拆成 `* /`，避免注释被提前闭合。
 */
export const blockComment = (lines) => {
  const rows = (Array.isArray(lines) ? lines : String(lines || '').split('\n'))
    .map((l) => String(l == null ? '' : l).replace(/\*\//g, '* /').replace(/\s+$/, ''))
  return ['/*', ...rows.map((l) => (l ? ` * ${l}` : ' *')), ' */'].join('\n')
}
