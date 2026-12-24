// 轻量 Markdown 渲染器（笔记预览 / 导出用）
// 所有原始 HTML 都会被转义，仅渲染受控的 Markdown 结构，避免 XSS。

const esc = (s) => String(s ?? '')
  .replace(/&/g, '&amp;')
  .replace(/</g, '&lt;')
  .replace(/>/g, '&gt;')
  .replace(/"/g, '&quot;')

const RE_FENCE = /^\s*(```|~~~)\s*([\w+#.-]*)\s*$/
const RE_HEADING = /^(#{1,6})\s+(.+?)\s*#*\s*$/
const RE_HR = /^\s*([-*_])(\s*\1){2,}\s*$/
const RE_QUOTE = /^\s*>\s?(.*)$/
const RE_LIST = /^(\s*)([-*+]|\d+[.)])\s+(.*)$/
const RE_TABLE_SEP = /^\s*\|?\s*:?-{3,}:?\s*(\|\s*:?-{3,}:?\s*)+\|?\s*$/

function splitRow(line) {
  let s = String(line || '').trim()
  if (s.startsWith('|')) s = s.slice(1)
  if (s.endsWith('|')) s = s.slice(0, -1)
  return s.split('|').map((c) => c.trim())
}

function isTableStart(lines, i) {
  const line = lines[i] || ''
  const next = lines[i + 1] || ''
  return line.includes('|') && RE_TABLE_SEP.test(next)
}

function isBlockStart(lines, i) {
  const line = lines[i] || ''
  return RE_FENCE.test(line) ||
    RE_HEADING.test(line) ||
    RE_HR.test(line) ||
    RE_QUOTE.test(line) ||
    RE_LIST.test(line) ||
    isTableStart(lines, i)
}

function renderInline(raw, ctx) {
  const codes = []
  let s = String(raw ?? '')
  s = s.replace(/`([^`\n]+)`/g, (m, c) => {
    codes.push(c)
    return `\u0001${codes.length - 1}\u0002`
  })
  s = esc(s)

  // 图片（asset:<id> 为笔记内嵌图片，由 resolveAsset 解析为 dataURL）
  s = s.replace(/!\[([^\]]*)\]\(([^)\s]+)\)/g, (m, alt, url) => {
    if (/^asset:/i.test(url)) {
      const id = url.slice(6)
      const src = ctx && typeof ctx.resolveAsset === 'function' ? ctx.resolveAsset(id) : ''
      if (!src) return `<span class="md-missing-img">[${alt || (ctx && ctx.missingLabel) || 'image'}]</span>`
      return `<img class="md-img" src="${src}" alt="${alt}" />`
    }
    if (!/^(https?:\/\/|data:image\/|\/)/i.test(url)) {
      return `<span class="md-missing-img">[${alt || 'image'}]</span>`
    }
    return `<img class="md-img" src="${url}" alt="${alt}" />`
  })

  // 链接（仅允许 http/https/mailto/tel/锚点/相对路径）
  s = s.replace(/\[([^\]]+)\]\(([^)\s]+)\)/g, (m, label, url) => {
    if (/^asset:/i.test(url)) return label
    const ok = /^(https?:\/\/|mailto:|tel:|#|\/|\.\/)/i.test(url)
    if (!ok) return label
    const external = /^https?:\/\//i.test(url)
    return `<a href="${url}"${external ? ' target="_blank" rel="noopener noreferrer"' : ''}>${label}</a>`
  })

  // 强调
  s = s.replace(/\*\*\*([^*\n]+)\*\*\*/g, '<strong><em>$1</em></strong>')
  s = s.replace(/\*\*([^*\n]+)\*\*/g, '<strong>$1</strong>')
  s = s.replace(/__([^_\n]+)__/g, '<strong>$1</strong>')
  s = s.replace(/~~([^~\n]+)~~/g, '<del>$1</del>')
  s = s.replace(/(^|[^*\w])\*([^*\n]+)\*(?!\*)/g, '$1<em>$2</em>')
  s = s.replace(/(^|[^_\w])_([^_\n]+)_(?!_)/g, '$1<em>$2</em>')

  // 还原行内代码
  s = s.replace(/\u0001(\d+)\u0002/g, (m, i) => `<code class="md-code">${esc(codes[Number(i)] ?? '')}</code>`)
  return s
}

function renderList(lines, start, ctx) {
  const items = []
  let i = start
  while (i < lines.length) {
    const m = lines[i].match(RE_LIST)
    if (!m) break
    const indent = m[1].replace(/\t/g, '    ').length
    const ordered = /^\d/.test(m[2])
    let text = m[3]
    let task = false
    let checked = false
    const tm = text.match(/^\[([ xX])\]\s+(.*)$/)
    if (tm) {
      task = true
      checked = tm[1].toLowerCase() === 'x'
      text = tm[2]
    }
    items.push({ indent, ordered, task, checked, text, children: [] })
    i++
  }
  const root = { indent: -1, children: [] }
  const stack = [root]
  for (const it of items) {
    while (stack.length > 1 && it.indent <= stack[stack.length - 1].indent) stack.pop()
    stack[stack.length - 1].children.push(it)
    stack.push(it)
  }
  const renderNodes = (nodes, depth) => {
    if (!nodes.length) return ''
    const ordered = nodes[0].ordered
    const tag = ordered ? 'ol' : 'ul'
    const hasTask = nodes.some((n) => n.task)
    let html = `<${tag} class="md-list${hasTask ? ' md-task-list' : ''}">`
    for (const n of nodes) {
      const cls = n.task ? 'md-task-item' : ''
      let inner = n.task ? `<span class="md-check${n.checked ? ' checked' : ''}"></span>` : ''
      inner += `<span class="md-li-text">${renderInline(n.text, ctx)}</span>`
      if (n.children.length) inner += renderNodes(n.children, depth + 1)
      html += `<li class="${cls}">${inner}</li>`
    }
    html += `</${tag}>`
    return html
  }
  return { html: renderNodes(root.children, 0), next: i }
}

function renderTable(lines, start, ctx) {
  const headers = splitRow(lines[start])
  const sep = splitRow(lines[start + 1])
  const aligns = headers.map((_, idx) => {
    const c = sep[idx] || ''
    const l = c.startsWith(':')
    const r = c.endsWith(':')
    return l && r ? 'center' : r ? 'right' : l ? 'left' : ''
  })
  let j = start + 2
  const rows = []
  while (j < lines.length && lines[j].trim() && lines[j].includes('|')) {
    rows.push(splitRow(lines[j]))
    j++
  }
  const alignAttr = (idx) => (aligns[idx] ? ` style="text-align:${aligns[idx]}"` : '')
  const head = headers.map((h, idx) => `<th${alignAttr(idx)}>${renderInline(h, ctx)}</th>`).join('')
  const body = rows.map((r) => `<tr>${headers.map((_, idx) => `<td${alignAttr(idx)}>${renderInline(r[idx] || '', ctx)}</td>`).join('')}</tr>`).join('')
  return {
    html: `<div class="md-table-wrap"><table class="md-table"><thead><tr>${head}</tr></thead><tbody>${body}</tbody></table></div>`,
    next: j
  }
}

export function renderMarkdown(src, ctx = {}) {
  const text = String(src ?? '').replace(/\r\n?/g, '\n')
  const lines = text.split('\n')
  const out = []
  let i = 0
  while (i < lines.length) {
    const line = lines[i]
    if (!line.trim()) { i++; continue }

    const fm = line.match(RE_FENCE)
    if (fm) {
      const fenceChar = fm[1][0]
      const lang = fm[2] || ''
      const code = []
      i++
      const closeRe = new RegExp(`^\\s*${fenceChar === '`' ? '```' : '~~~'}\\s*$`)
      while (i < lines.length && !closeRe.test(lines[i])) {
        code.push(lines[i])
        i++
      }
      if (i < lines.length) i++
      out.push(`<pre class="md-pre"><code${lang ? ` class="lang-${esc(lang)}"` : ''}>${esc(code.join('\n'))}</code></pre>`)
      continue
    }

    const hm = line.match(RE_HEADING)
    if (hm) {
      const lv = hm[1].length
      out.push(`<h${lv}>${renderInline(hm[2], ctx)}</h${lv}>`)
      i++
      continue
    }

    if (RE_HR.test(line)) {
      out.push('<hr />')
      i++
      continue
    }

    if (RE_QUOTE.test(line)) {
      const inner = []
      while (i < lines.length && RE_QUOTE.test(lines[i])) {
        inner.push(lines[i].match(RE_QUOTE)[1])
        i++
      }
      out.push(`<blockquote class="md-quote">${renderMarkdown(inner.join('\n'), ctx)}</blockquote>`)
      continue
    }

    if (RE_LIST.test(line)) {
      const lst = renderList(lines, i, ctx)
      out.push(lst.html)
      i = lst.next
      continue
    }

    if (isTableStart(lines, i)) {
      const tb = renderTable(lines, i, ctx)
      out.push(tb.html)
      i = tb.next
      continue
    }

    const para = [line]
    i++
    while (i < lines.length && lines[i].trim() && !isBlockStart(lines, i)) {
      para.push(lines[i])
      i++
    }
    out.push(`<p>${para.map((l) => renderInline(l, ctx)).join('<br />')}</p>`)
  }
  return out.join('\n')
}

// Markdown → 纯文本（用于列表摘要、纯文本导出）
export function markdownToPlain(src) {
  let s = String(src ?? '').replace(/\r\n?/g, '\n')
  s = s.replace(/!\[([^\]]*)\]\([^)]*\)/g, (m, alt) => alt || '')
  s = s.replace(/\[([^\]]+)\]\([^)]*\)/g, '$1')
  s = s.replace(/```[\s\S]*?```/g, (m) => m.replace(/```[\w+#.-]*\n?/g, ''))
  s = s.replace(/^\s*\|?\s*:?-{3,}:?\s*(\|\s*:?-{3,}:?\s*)+\|?\s*$/gm, '')
  s = s.replace(/^\s{0,3}(#{1,6})\s+/gm, '')
  s = s.replace(/^\s{0,3}>\s?/gm, '')
  s = s.replace(/^\s*[-*+]\s+\[[ xX]\]\s+/gm, '')
  s = s.replace(/^\s*([-*+]|\d+[.)])\s+/gm, '')
  s = s.replace(/^\s*([-*_])(\s*\1){2,}\s*$/gm, '')
  s = s.replace(/\|/g, ' ')
  s = s.replace(/`{1,3}/g, '')
  s = s.replace(/~~/g, '')
  s = s.replace(/\*\*|__/g, '')
  s = s.replace(/\*/g, '')
  s = s.replace(/(^|\s)_([^_\n]+)_(?=\s|$)/g, '$1$2')
  s = s.replace(/\s+/g, ' ').trim()
  return s
}

export function noteExcerpt(content, max = 140) {
  const plain = markdownToPlain(content)
  if (!plain) return ''
  return plain.length > max ? `${plain.slice(0, max).trimEnd()}…` : plain
}

export function countWords(text) {
  const s = String(text ?? '')
  const cjk = (s.match(/[\u3400-\u9fff\uf900-\ufaff]/g) || []).length
  const rest = s.replace(/[\u3400-\u9fff\uf900-\ufaff]/g, ' ')
  const words = (rest.match(/[A-Za-z0-9_]+/g) || []).length
  return cjk + words
}

export function hasEmbeddedImage(content) {
  return /!\[[^\]]*\]\(asset:/i.test(String(content || ''))
}
