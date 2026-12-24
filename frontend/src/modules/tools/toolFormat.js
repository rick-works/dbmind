// 格式化 / 压缩 / 结构化解析（XML / CSS / HTML / Cookie / Header / Query）

const XML_TOKEN_RE = /<!--[\s\S]*?-->|<!\[CDATA\[[\s\S]*?\]\]>|<\?[\s\S]*?\?>|<!DOCTYPE[^>]*>|<[^>]+>|[^<]+/g

function xmlTokens(text) {
  return String(text ?? '').match(XML_TOKEN_RE) || []
}

const tagNameOf = (tok) => {
  const m = String(tok).match(/^<\s*\/?\s*([^\s/>]+)/)
  return m ? m[1].toLowerCase() : ''
}

export function formatXml(text, indent = '  ') {
  const raw = String(text ?? '').trim()
  if (!raw) return ''
  if (!/<[^>]+>/.test(raw)) throw new Error('未找到 XML/HTML 标签')
  const tokens = xmlTokens(raw)
  const lines = []
  let level = 0
  const pad = () => indent.repeat(Math.max(0, level))
  for (let i = 0; i < tokens.length; i++) {
    const tok = tokens[i]
    const trimmed = tok.trim()
    if (!trimmed) continue
    if (trimmed.startsWith('<?') || trimmed.startsWith('<!DOCTYPE') || trimmed.startsWith('<!--') || trimmed.startsWith('<![CDATA[')) {
      lines.push(pad() + trimmed)
      continue
    }
    if (trimmed.startsWith('</')) {
      level = Math.max(0, level - 1)
      lines.push(pad() + trimmed)
      continue
    }
    if (trimmed.startsWith('<')) {
      const selfClose = /\/>$/.test(trimmed)
      if (!selfClose) {
        // 尝试把 <tag>text</tag> 合并到一行
        const next = tokens[i + 1]?.trim()
        const after = tokens[i + 2]?.trim()
        if (next && !next.startsWith('<') && after && after.startsWith('</') &&
          tagNameOf(trimmed) && tagNameOf(trimmed) === tagNameOf(after)) {
          lines.push(pad() + `${trimmed}${next}${after}`)
          i += 2
          continue
        }
      }
      lines.push(pad() + trimmed)
      if (!selfClose) level++
      continue
    }
    // 纯文本
    const textPart = trimmed
    if (textPart) lines.push(pad() + textPart)
  }
  return lines.join('\n')
}

export function minifyXml(text) {
  const raw = String(text ?? '').trim()
  if (!raw) return ''
  const tokens = xmlTokens(raw)
  const out = []
  for (const tok of tokens) {
    if (tok.startsWith('<!--')) continue
    if (!tok.startsWith('<')) {
      if (!tok.trim()) continue
      // 标签间的空白文本直接去掉；有内容的文本保留（压缩内部换行与连续空白）
      out.push(tok.trim().replace(/\s+/g, ' '))
      continue
    }
    if (tok.startsWith('<![CDATA[') || tok.startsWith('<?')) { out.push(tok); continue }
    out.push(tok.replace(/\s+/g, ' ').replace(/\s*\/>$/, ' />'))
  }
  return out.join('')
}

// ------------------------------------------------------------------ CSS

export function minifyCss(text) {
  const s = String(text ?? '')
  let out = ''
  let i = 0
  while (i < s.length) {
    const ch = s[i]
    if (ch === '/' && s[i + 1] === '*') {
      const end = s.indexOf('*/', i + 2)
      i = end < 0 ? s.length : end + 2
      continue
    }
    if (ch === '"' || ch === "'") {
      let j = i + 1
      while (j < s.length) {
        if (s[j] === '\\') { j += 2; continue }
        if (s[j] === ch) { j++; break }
        j++
      }
      out += s.slice(i, j)
      i = j
      continue
    }
    if (/\s/.test(ch)) {
      while (i < s.length && /\s/.test(s[i])) i++
      if (out && !/[{}:;,>+~(\s]$/.test(out)) out += ' '
      continue
    }
    if ('{}:;,>+~'.includes(ch)) {
      out = out.replace(/\s+$/, '')
      out += ch
      i++
      while (i < s.length && /\s/.test(s[i])) i++
      continue
    }
    out += ch
    i++
  }
  return out.replace(/;}/g, '}').trim()
}

export function formatCss(text, indent = '  ') {
  const s = String(text ?? '')
  let out = ''
  let level = 0
  let buf = ''
  const pad = () => indent.repeat(Math.max(0, level))
  const flushSelector = () => {
    const sel = buf.trim().replace(/\s+/g, ' ')
    if (sel) out += pad() + sel + ' {\n'
    buf = ''
  }
  const flushDecl = () => {
    const decl = buf.trim().replace(/\s+/g, ' ')
    if (decl) out += pad() + decl + ';\n'
    buf = ''
  }
  let i = 0
  while (i < s.length) {
    const ch = s[i]
    if (ch === '/' && s[i + 1] === '*') {
      const end = s.indexOf('*/', i + 2)
      const comment = s.slice(i, end < 0 ? s.length : end + 2)
      if (buf.trim()) flushDeclOrSelector()
      out += pad() + comment.trim() + '\n'
      i = end < 0 ? s.length : end + 2
      continue
    }
    if (ch === '"' || ch === "'") {
      let j = i + 1
      while (j < s.length) {
        if (s[j] === '\\') { j += 2; continue }
        if (s[j] === ch) { j++; break }
        j++
      }
      buf += s.slice(i, j)
      i = j
      continue
    }
    if (ch === '{') {
      flushSelector()
      level++
      i++
      continue
    }
    if (ch === '}') {
      flushDecl()
      level = Math.max(0, level - 1)
      out += pad() + '}\n'
      i++
      continue
    }
    if (ch === ';') {
      flushDecl()
      i++
      continue
    }
    buf += ch
    i++
  }
  flushDecl()
  return out.replace(/\{\n(?=\s*\})/g, '{\n').trim()

  function flushDeclOrSelector() {
    if (buf.includes(':') && level > 0) flushDecl()
    else flushSelector()
  }
}

// ------------------------------------------------------------------ HTML

const HTML_VOID = new Set(['area', 'base', 'br', 'col', 'embed', 'hr', 'img', 'input', 'link', 'meta', 'param', 'source', 'track', 'wbr'])
const HTML_RAW = new Set(['script', 'style', 'pre', 'textarea'])

function htmlTokens(text) {
  const s = String(text ?? '')
  const out = []
  let i = 0
  while (i < s.length) {
    if (s[i] === '<') {
      if (s.startsWith('<!--', i)) {
        const end = s.indexOf('-->', i + 4)
        out.push(s.slice(i, end < 0 ? s.length : end + 3))
        i = end < 0 ? s.length : end + 3
        continue
      }
      const end = s.indexOf('>', i + 1)
      if (end < 0) { out.push(s.slice(i)); break }
      const tag = s.slice(i, end + 1)
      out.push(tag)
      i = end + 1
      const m = tag.match(/^<\s*([A-Za-z][\w:-]*)/)
      if (m && HTML_RAW.has(m[1].toLowerCase()) && !/\/>$/.test(tag)) {
        const closeRe = new RegExp(`</\\s*${m[1]}\\s*>`, 'i')
        const rest = s.slice(i)
        const cm = closeRe.exec(rest)
        if (cm) {
          out.push(rest.slice(0, cm.index))
          out.push(rest.slice(cm.index, cm.index + cm[0].length))
          i += cm.index + cm[0].length
        }
      }
      continue
    }
    const next = s.indexOf('<', i)
    if (next < 0) { out.push(s.slice(i)); break }
    out.push(s.slice(i, next))
    i = next
  }
  return out
}

export function minifyHtml(text) {
  const tokens = htmlTokens(text)
  let out = ''
  let rawTag = ''
  for (let ti = 0; ti < tokens.length; ti++) {
    const tok = tokens[ti]
    if (rawTag) {
      out += tok
      if (new RegExp(`^</\\s*${rawTag}\\s*>$`, 'i').test(tok.trim())) rawTag = ''
      continue
    }
    if (tok.startsWith('<!--')) continue
    if (tok.startsWith('<')) {
      out += tok.replace(/\s+/g, ' ').replace(/\s*\/>$/, ' />')
      const m = tok.match(/^<\s*([A-Za-z][\w:-]*)/)
      if (m && HTML_RAW.has(m[1].toLowerCase()) && !/\/>$/.test(tok)) rawTag = m[1]
      continue
    }
    const collapsed = tok.replace(/\s+/g, ' ')
    if (!collapsed.trim()) {
      // 标签之间仅空白：保留一个空格，避免相邻行内元素粘连；前后是块级/换行则去掉
      if (out && !/[>\s]$/.test(out)) {
        const next = tokens[ti + 1] || ''
        if (next.startsWith('<') && !/^<\/?(div|p|li|ul|ol|tr|td|th|table|h[1-6]|section|article|header|footer|main|nav|br|hr)\b/i.test(next)) out += ' '
      }
      continue
    }
    out += collapsed
  }
  return out.replace(/>\s+</g, '><').replace(/\s{2,}/g, ' ').trim()
}

export function formatHtml(text, indent = '  ') {
  const tokens = htmlTokens(String(text ?? '').trim())
  if (!tokens.length) return ''
  const lines = []
  let level = 0
  let rawTag = ''
  const pad = () => indent.repeat(Math.max(0, level))
  for (let i = 0; i < tokens.length; i++) {
    const tok = tokens[i]
    if (rawTag) {
      lines.push(tok)
      const cm = tok.match(new RegExp(`^</\\s*${rawTag}\\s*>$`, 'i'))
      if (cm) { rawTag = ''; level = Math.max(0, level - 1) }
      continue
    }
    if (!tok.trim()) continue
    if (tok.startsWith('<!--')) { lines.push(pad() + tok.trim()); continue }
    if (tok.startsWith('<!')) { lines.push(pad() + tok.trim()); continue }
    if (tok.startsWith('</')) {
      level = Math.max(0, level - 1)
      lines.push(pad() + tok.trim())
      continue
    }
    if (tok.startsWith('<')) {
      const m = tok.match(/^<\s*([A-Za-z][\w:-]*)/)
      const name = m ? m[1].toLowerCase() : ''
      const selfClose = /\/>$/.test(tok) || HTML_VOID.has(name)
      if (!selfClose) {
        const next = tokens[i + 1]
        const after = tokens[i + 2]
        if (next && !next.startsWith('<') && next.trim() && after && after.startsWith('</') &&
          tagNameOf(after) === name) {
          lines.push(pad() + `${tok.trim()}${next.trim()}${after.trim()}`)
          i += 2
          continue
        }
      }
      lines.push(pad() + tok.trim())
      if (!selfClose) {
        level++
        if (HTML_RAW.has(name)) rawTag = name
      }
      continue
    }
    lines.push(pad() + tok.trim())
  }
  return lines.join('\n')
}

// ------------------------------------------------------------------ Cookie / Header / Query 表格

export function parseCookies(text) {
  const rows = []
  for (const part of String(text ?? '').split(/[;\r\n]+/)) {
    const raw = part.trim()
    if (!raw) continue
    const eq = raw.indexOf('=')
    const name = (eq >= 0 ? raw.slice(0, eq) : raw).trim()
    let value = eq >= 0 ? raw.slice(eq + 1).trim() : ''
    if ((value.startsWith('"') && value.endsWith('"')) || (value.startsWith("'") && value.endsWith("'"))) {
      value = value.slice(1, -1)
    }
    let decoded = value
    try { decoded = decodeURIComponent(value) } catch { /* 保留原值 */ }
    if (name) rows.push({ name, value, decoded })
  }
  return rows
}

export function parseHeaderRows(text) {
  const rows = []
  const lines = String(text ?? '').replace(/\r\n/g, '\n').split('\n')
  let last = null
  for (const line of lines) {
    if (!line.trim()) continue
    if (/^\s+/.test(line) && last) { last.value += ' ' + line.trim(); continue }
    if (line.startsWith(':') || line.startsWith('>')) continue
    const at = line.indexOf(':')
    if (at <= 0) {
      const trimmed = line.trim()
      // 跳过响应状态行 "HTTP/1.1 200 OK" 与请求行 "GET /path HTTP/1.1"
      if (trimmed.startsWith('HTTP/')) continue
      if (/^[A-Z]+ \S+ HTTP\/\d/i.test(trimmed)) continue
      rows.push({ name: trimmed, value: '' })
      last = rows[rows.length - 1]
      continue
    }
    const row = { name: line.slice(0, at).trim(), value: line.slice(at + 1).trim() }
    rows.push(row)
    last = row
  }
  return rows
}

export function parseQueryRows(text) {
  let raw = String(text ?? '').trim()
  if (raw.includes('?')) raw = raw.slice(raw.indexOf('?') + 1)
  const hash = raw.indexOf('#')
  if (hash >= 0) raw = raw.slice(0, hash)
  const rows = []
  if (!raw) return rows
  for (const pair of raw.split('&')) {
    if (!pair) continue
    const at = pair.indexOf('=')
    const dec = (s) => {
      const t = s.replace(/\+/g, ' ')
      try { return decodeURIComponent(t) } catch { return t }
    }
    rows.push({
      name: dec(at >= 0 ? pair.slice(0, at) : pair),
      value: dec(at >= 0 ? pair.slice(at + 1) : '')
    })
  }
  return rows
}
