// 笔记导入导出：Markdown / HTML / 纯文本 / JSON 整库备份
import { tt } from './notesText'
import { renderMarkdown, markdownToPlain } from './markdown'
import { state, assets, importPayload, importMarkdownNote } from './store'

function safeFileName(title, fallback = 'note') {
  const s = String(title || '').trim().replace(/[\\/:*?"<>|\r\n]+/g, '_').replace(/\s+/g, ' ').slice(0, 80).trim()
  return s || fallback
}

function stamp() {
  const d = new Date()
  const p = (n) => String(n).padStart(2, '0')
  return `${d.getFullYear()}${p(d.getMonth() + 1)}${p(d.getDate())}-${p(d.getHours())}${p(d.getMinutes())}`
}

export function downloadText(filename, text, mime = 'text/plain;charset=utf-8') {
  const blob = new Blob([text], { type: mime })
  const url = URL.createObjectURL(blob)
  const a = document.createElement('a')
  a.href = url
  a.download = filename
  a.style.display = 'none'
  document.body.appendChild(a)
  a.click()
  a.remove()
  setTimeout(() => { try { URL.revokeObjectURL(url) } catch { /* 忽略 */ } }, 2000)
}

function resolveAssetsInMarkdown(src) {
  return String(src ?? '').replace(/asset:([A-Za-z0-9_-]+)/g, (m, id) => (assets[id]?.dataUrl ? assets[id].dataUrl : ''))
}

function resolveAsset(id) {
  return assets[id]?.dataUrl || ''
}

export function noteMarkdownForExport(note) {
  return resolveAssetsInMarkdown(note?.content || '')
}

function readableText(src) {
  let s = String(src ?? '').replace(/\r\n?/g, '\n')
  s = s.replace(/!\[([^\]]*)\]\(asset:([^)\s]+)\)/g, (m, alt, id) => (assets[id] ? `[${alt || tt('notes.imageAlt')}]` : ''))
  s = s.replace(/!\[([^\]]*)\]\(([^)]*)\)/g, (m, alt) => (alt ? `[${alt}]` : ''))
  s = s.replace(/\[([^\]]+)\]\(([^)]*)\)/g, '$1')
  s = s.replace(/^\s*(```|~~~)\s*[\w+#.-]*\s*$/gm, '')
  s = s.replace(/^\s{0,3}(#{1,6})\s+/gm, '')
  s = s.replace(/^\s{0,3}>\s?/gm, '')
  s = s.replace(/^\s*[-*+]\s+\[[ xX]\]\s+/gm, '')
  s = s.replace(/^\s*([-*+]|\d+[.)])\s+/gm, '')
  s = s.replace(/^\s*\|?\s*:?-{3,}:?\s*(\|\s*:?-{3,}:?\s*)+\|?\s*$/gm, '')
  s = s.replace(/^\s*([-*_])(\s*\1){2,}\s*$/gm, '')
  s = s.replace(/^\s*\|\s?|\s?\|\s*$/gm, '')
  s = s.replace(/\s*\|\s*/g, '    ')
  s = s.replace(/`([^`\n]+)`/g, '$1')
  s = s.replace(/\*\*\*([^*\n]+)\*\*\*/g, '$1')
  s = s.replace(/\*\*([^*\n]+)\*\*/g, '$1')
  s = s.replace(/__([^_\n]+)__/g, '$1')
  s = s.replace(/~~([^~\n]+)~~/g, '$1')
  s = s.replace(/\*([^*\n]+)\*/g, '$1')
  s = s.replace(/\n{3,}/g, '\n\n')
  return s.trim()
}

function htmlEscape(s) {
  return String(s ?? '')
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;')
}

const EXPORT_CSS = `
  * { box-sizing: border-box; }
  body { margin: 0; background: #f4f6f9; color: #1f2430; font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", "PingFang SC", "Hiragino Sans GB", "Microsoft YaHei", sans-serif; line-height: 1.8; }
  article { max-width: 860px; margin: 32px auto; padding: 40px 46px; background: #fff; border-radius: 12px; box-shadow: 0 6px 28px rgba(15, 23, 42, .07); }
  h1, h2, h3, h4, h5, h6 { color: #111827; line-height: 1.35; margin: 1.1em 0 .5em; }
  h1 { font-size: 1.85em; padding-bottom: .3em; border-bottom: 1px solid #e5e7eb; }
  h2 { font-size: 1.45em; } h3 { font-size: 1.2em; } h4 { font-size: 1.05em; }
  p { margin: .6em 0; }
  a { color: #2563eb; text-decoration: none; border-bottom: 1px solid rgba(37, 99, 235, .35); }
  strong { color: #111827; }
  del { color: #6b7280; }
  .md-code { font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace; font-size: .88em; padding: 1px 5px; border-radius: 4px; background: #f1f4f8; border: 1px solid #e5e7eb; color: #334155; }
  .md-pre { margin: .9em 0; padding: 13px 16px; border-radius: 8px; background: #0f172a; color: #e2e8f0; overflow-x: auto; font-size: 13px; line-height: 1.65; }
  .md-pre code { font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace; background: transparent; padding: 0; border: none; }
  .md-quote { margin: .9em 0; padding: .4em 0 .4em 14px; border-left: 3px solid #3b82f6; background: #eff6ff; border-radius: 0 6px 6px 0; color: #475569; }
  .md-quote p { margin: .3em 0; }
  .md-list { margin: .5em 0; padding-left: 1.55em; }
  .md-list li { margin: .25em 0; }
  .md-task-list { list-style: none; padding-left: .25em; }
  .md-task-item { list-style: none; position: relative; padding-left: 1.45em; }
  .md-check { position: absolute; left: 0; top: .4em; width: 14px; height: 14px; border-radius: 4px; border: 1.5px solid #cbd5e1; background: #fff; }
  .md-check.checked { background: #2563eb; border-color: #2563eb; }
  .md-check.checked::after { content: ''; position: absolute; left: 4px; top: 1px; width: 4px; height: 8px; border: solid #fff; border-width: 0 2px 2px 0; transform: rotate(45deg); }
  .md-img { max-width: 100%; border-radius: 8px; border: 1px solid #e5e7eb; display: block; margin: .7em 0; }
  .md-missing-img { color: #9ca3af; font-size: 12px; }
  .md-table-wrap { overflow-x: auto; margin: .9em 0; }
  .md-table { border-collapse: collapse; width: 100%; font-size: 13.5px; }
  .md-table th, .md-table td { border: 1px solid #e5e7eb; padding: 7px 11px; text-align: left; }
  .md-table th { background: #f8fafc; font-weight: 600; }
  .md-table tr:nth-child(even) td { background: #fafbfc; }
  hr { border: none; border-top: 1px solid #e5e7eb; margin: 1.3em 0; }
  footer { max-width: 860px; margin: -18px auto 32px; padding: 0 46px; color: #94a3b8; font-size: 12px; }
`

export function noteHtmlForExport(note) {
  const title = note?.title || tt('notes.untitled')
  const body = renderMarkdown(note?.content || '', { resolveAsset, missingLabel: tt('notes.imageAlt') })
  return `<!DOCTYPE html>
<html lang="zh-CN">
<head>
<meta charset="utf-8" />
<meta name="viewport" content="width=device-width, initial-scale=1" />
<title>${htmlEscape(title)}</title>
<style>${EXPORT_CSS}</style>
</head>
<body>
<article>
${body}
</article>
<footer>${htmlEscape(tt('notes.title'))} · DBMind · ${new Date().toLocaleString()}</footer>
</body>
</html>`
}

export function exportNote(note, fmt) {
  if (!note) return
  const base = safeFileName(note.title || tt('notes.untitled'))
  if (fmt === 'md') {
    downloadText(`${base}.md`, noteMarkdownForExport(note), 'text/markdown;charset=utf-8')
  } else if (fmt === 'html') {
    downloadText(`${base}.html`, noteHtmlForExport(note), 'text/html;charset=utf-8')
  } else {
    const title = note.title || tt('notes.untitled')
    downloadText(`${base}.txt`, `${title}\n\n${readableText(note.content)}`, 'text/plain;charset=utf-8')
  }
}

export async function copyNoteMarkdown(note) {
  if (!note) return false
  const md = noteMarkdownForExport(note)
  try {
    if (navigator.clipboard && navigator.clipboard.writeText) {
      await navigator.clipboard.writeText(md)
      return true
    }
  } catch { /* 回退到 execCommand */ }
  try {
    const ta = document.createElement('textarea')
    ta.value = md
    ta.style.position = 'fixed'
    ta.style.left = '-9999px'
    document.body.appendChild(ta)
    ta.select()
    const ok = document.execCommand('copy')
    ta.remove()
    return ok
  } catch {
    return false
  }
}

export function exportAllJson() {
  const usedAssets = []
  const used = new Set()
  for (const n of state.notes) {
    const re = /asset:([A-Za-z0-9_-]+)/g
    let m
    while ((m = re.exec(String(n.content || '')))) used.add(m[1])
  }
  for (const id of used) {
    if (assets[id]) usedAssets.push(assets[id])
  }
  const payload = {
    app: 'dbmind-notes',
    version: 1,
    exportedAt: new Date().toISOString(),
    notebooks: state.notebooks.map((nb) => ({ id: nb.id, name: nb.name, color: nb.color })),
    tags: state.tags.map((t) => ({ id: t.id, name: t.name, color: t.color })),
    notes: state.notes.map((n) => ({
      id: n.id,
      title: n.title,
      content: n.content,
      notebookId: n.notebookId,
      tags: [...n.tags],
      starred: !!n.starred,
      pinned: !!n.pinned,
      trashed: !!n.trashed,
      deletedAt: n.deletedAt || 0,
      createdAt: n.createdAt,
      updatedAt: n.updatedAt
    })),
    assets: usedAssets
  }
  downloadText(`dbmind-notes-${stamp()}.json`, JSON.stringify(payload, null, 2), 'application/json;charset=utf-8')
  return { notes: payload.notes.length, assets: usedAssets.length }
}

export async function importJsonText(text) {
  let data
  try {
    data = JSON.parse(String(text || ''))
  } catch (e) {
    throw new Error(tt('notes.importFailed', { detail: String((e && e.message) || e) }))
  }
  let payload = data
  if (Array.isArray(data)) payload = { notes: data }
  if (!payload || !Array.isArray(payload.notes)) {
    throw new Error(tt('notes.importEmpty'))
  }
  try {
    return await importPayload(payload)
  } catch (e) {
    throw new Error(tt('notes.importFailed', { detail: String((e && e.message) || e) }))
  }
}

export function importMarkdownText(filename, text) {
  const note = importMarkdownNote(filename, text)
  return { note, title: note.title }
}

// 供摘要/纯文本相关调用复用
export { markdownToPlain }
