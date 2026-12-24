// JSON 相关工具：格式化/校验、排序、转义、YAML/XML/CSV/Query 互转、Schema 与多语言实体类生成、深合并。
import { parse as yamlParse, stringify as yamlStringify } from 'yaml'

// ------------------------------------------------------------------ 解析与格式化

// 原生 JSON.parse 报错不带位置时（新版 V8 会把位置信息吞掉），用轻量校验器定位错误字符。
function locateJsonError(src) {
  let i = 0
  const n = src.length
  const fail = (idx, msg) => { throw { __jsonPos: idx, message: msg } }
  const ws = () => {
    while (i < n && (src[i] === ' ' || src[i] === '\t' || src[i] === '\n' || src[i] === '\r' || src[i] === '\uFEFF')) i++
  }
  const parseString = () => {
    if (src[i] !== '"') fail(i, '期望用双引号包裹的字符串')
    i++
    while (i < n) {
      const ch = src[i]
      if (ch === '"') { i++; return }
      if (ch === '\\') {
        i++
        const esc = src[i]
        if (!esc) fail(i, '转义序列不完整')
        if (esc === 'u') {
          if (!/^[0-9a-fA-F]{4}$/.test(src.slice(i + 1, i + 5))) fail(i, '无效的 Unicode 转义')
          i += 5
        } else if ('"\\/bfnrt'.includes(esc)) {
          i++
        } else {
          fail(i, `无效的转义字符 \\${esc}`)
        }
      } else if (ch === '\n' || ch === '\r') {
        fail(i, '字符串内不能直接换行')
      } else {
        i++
      }
    }
    fail(n, '字符串未闭合')
  }
  const parseNumber = () => {
    const start = i
    if (src[i] === '-') i++
    if (src[i] === '0') i++
    else if (src[i] >= '1' && src[i] <= '9') { while (src[i] >= '0' && src[i] <= '9') i++ }
    else fail(start, '数字格式错误')
    if (src[i] === '.') {
      i++
      if (!(src[i] >= '0' && src[i] <= '9')) fail(i, '数字格式错误')
      while (src[i] >= '0' && src[i] <= '9') i++
    }
    if (src[i] === 'e' || src[i] === 'E') {
      i++
      if (src[i] === '+' || src[i] === '-') i++
      if (!(src[i] >= '0' && src[i] <= '9')) fail(i, '指数格式错误')
      while (src[i] >= '0' && src[i] <= '9') i++
    }
  }
  const parseValue = () => {
    ws()
    if (i >= n) fail(i, '意外的输入结束')
    const ch = src[i]
    if (ch === '{') return parseObject()
    if (ch === '[') return parseArray()
    if (ch === '"') return parseString()
    if (ch === '-' || (ch >= '0' && ch <= '9')) return parseNumber()
    if (src.startsWith('true', i)) { i += 4; return }
    if (src.startsWith('false', i)) { i += 5; return }
    if (src.startsWith('null', i)) { i += 4; return }
    fail(i, `意外的字符 ${JSON.stringify(ch)}`)
  }
  const parseObject = () => {
    i++
    ws()
    if (src[i] === '}') { i++; return }
    while (true) {
      ws()
      if (src[i] !== '"') fail(i, src[i] === '}' ? '存在多余的逗号' : '期望用双引号包裹的属性名')
      parseString()
      ws()
      if (src[i] !== ':') fail(i, "期望 ':'")
      i++
      parseValue()
      ws()
      if (src[i] === ',') {
        i++
        ws()
        if (src[i] === '}') fail(i, '存在多余的逗号')
        continue
      }
      if (src[i] === '}') { i++; return }
      fail(i, "期望 ',' 或 '}'")
    }
  }
  const parseArray = () => {
    i++
    ws()
    if (src[i] === ']') { i++; return }
    while (true) {
      ws()
      if (src[i] === ']') fail(i, '存在多余的逗号')
      parseValue()
      ws()
      if (src[i] === ',') { i++; continue }
      if (src[i] === ']') { i++; return }
      fail(i, "期望 ',' 或 ']'")
    }
  }
  try {
    parseValue()
    ws()
    if (i < n) fail(i, `多余的内容 ${JSON.stringify(src.slice(i, i + 1))}`)
    return null
  } catch (e) {
    if (e && typeof e.__jsonPos === 'number') {
      const idx = Math.max(0, Math.min(n, e.__jsonPos))
      const before = src.slice(0, idx)
      const lines = before.split('\n')
      return { line: lines.length, col: lines[lines.length - 1].length + 1, message: e.message }
    }
    return null
  }
}

export function parseJsonStrict(text) {
  const raw = String(text ?? '')
  const trimmed = raw.trim()
  if (!trimmed) throw new Error('请输入 JSON')
  try {
    return JSON.parse(trimmed)
  } catch (e) {
    const msg = String(e?.message || e)
    let line = null
    let col = null
    let detail = msg.replace(/^JSON\.parse:\s*/, '')
    const posMatch = msg.match(/position\s+(\d+)/i)
    const lineMatch = msg.match(/line\s+(\d+)\s+column\s+(\d+)/i)
    if (lineMatch) {
      line = Number(lineMatch[1])
      col = Number(lineMatch[2])
    } else if (posMatch) {
      const pos = Math.min(trimmed.length, Number(posMatch[1]))
      const before = trimmed.slice(0, pos)
      const lines = before.split('\n')
      line = lines.length
      col = lines[lines.length - 1].length + 1
    }
    if (line === null) {
      const loc = locateJsonError(trimmed)
      if (loc) {
        line = loc.line
        col = loc.col
        detail = loc.message
      }
    }
    const where = line ? `（第 ${line} 行，第 ${col} 列）` : ''
    throw new Error(`JSON 解析失败${where}：${detail}`)
  }
}

export function sortJsonKeys(value, desc = false) {
  if (Array.isArray(value)) return value.map((v) => sortJsonKeys(v, desc))
  if (value && typeof value === 'object') {
    const keys = Object.keys(value).sort((a, b) => (desc ? b.localeCompare(a) : a.localeCompare(b)))
    const out = {}
    for (const k of keys) out[k] = sortJsonKeys(value[k], desc)
    return out
  }
  return value
}

export function formatJsonText(text, opts = {}) {
  const value = parseJsonStrict(text)
  const target = opts.sort ? sortJsonKeys(value, !!opts.sortDesc) : value
  if (opts.minify) return JSON.stringify(target)
  const indentRaw = opts.indent ?? 2
  const indent = indentRaw === 'tab' ? '\t' : Math.max(1, Math.min(8, Math.floor(Number(indentRaw) || 2)))
  return JSON.stringify(target, null, indent)
}

export function escapeJsonText(text) {
  const raw = String(text ?? '')
  if (!raw) return ''
  return JSON.stringify(raw).slice(1, -1)
}

export function unescapeJsonText(text) {
  const raw = String(text ?? '').trim()
  if (!raw) return ''
  try {
    return JSON.parse(`"${raw}"`)
  } catch (e) {
    throw new Error('转义字符串无法还原：请确认引号与反斜杠已正确转义（' + String(e?.message || e).replace(/^JSON\.parse:\s*/, '') + '）')
  }
}

export function deepMergeJson(a, b, opts = {}) {
  const merge = (x, y) => {
    if (y === undefined) return x
    if (Array.isArray(x) && Array.isArray(y)) return opts.concatArrays ? x.concat(y) : y
    if (x && y && typeof x === 'object' && typeof y === 'object' && !Array.isArray(x) && !Array.isArray(y)) {
      const out = { ...x }
      for (const k of Object.keys(y)) {
        out[k] = Object.prototype.hasOwnProperty.call(out, k) ? merge(out[k], y[k]) : y[k]
      }
      return out
    }
    return y
  }
  return merge(a, b)
}

// ------------------------------------------------------------------ 结构推断

function nodeKind(v) {
  if (v === null) return 'null'
  if (Array.isArray(v)) return 'array'
  if (typeof v === 'number') return Number.isInteger(v) ? 'integer' : 'number'
  if (typeof v === 'string') return 'string'
  if (typeof v === 'boolean') return 'boolean'
  if (typeof v === 'object') return 'object'
  return 'any'
}

function inferNode(v) {
  const kind = nodeKind(v)
  if (kind === 'object') {
    return {
      kind,
      nullable: false,
      fields: Object.keys(v).map((key) => ({ key, node: inferNode(v[key]), required: true }))
    }
  }
  if (kind === 'array') {
    if (!v.length) return { kind: 'array', nullable: false, items: null }
    let items = null
    for (const item of v) items = mergeNode(items, inferNode(item))
    return { kind: 'array', nullable: false, items }
  }
  return { kind, nullable: false }
}

function mergeNode(a, b) {
  if (!a) return b
  if (!b) return a
  if (a.kind === 'null') return { ...b, nullable: true }
  if (b.kind === 'null') return { ...a, nullable: true }
  const nullable = !!(a.nullable || b.nullable)
  if (a.kind === b.kind) {
    if (a.kind === 'object') {
      const map = new Map()
      for (const f of a.fields) map.set(f.key, { key: f.key, node: f.node, required: f.required })
      for (const f of b.fields) {
        const prev = map.get(f.key)
        if (prev) map.set(f.key, { key: f.key, node: mergeNode(prev.node, f.node), required: prev.required && f.required })
        else map.set(f.key, { key: f.key, node: f.node, required: false })
      }
      return { kind: 'object', nullable, fields: [...map.values()] }
    }
    if (a.kind === 'array') {
      return { kind: 'array', nullable, items: a.items && b.items ? mergeNode(a.items, b.items) : (a.items || b.items) }
    }
    return { kind: a.kind, nullable }
  }
  if ((a.kind === 'integer' && b.kind === 'number') || (a.kind === 'number' && b.kind === 'integer')) {
    return { kind: 'number', nullable }
  }
  return { kind: 'any', nullable }
}

export function jsonToSchema(text, title = 'Root') {
  const value = parseJsonStrict(text)
  const root = inferNode(value)
  const toSchema = (node) => {
    if (node.kind === 'array') {
      return {
        type: node.nullable ? ['array', 'null'] : 'array',
        items: node.items ? toSchema(node.items) : {}
      }
    }
    if (node.kind === 'object') {
      const properties = {}
      const required = []
      for (const f of node.fields) {
        properties[f.key] = toSchema(f.node)
        if (f.required && !f.node.nullable) required.push(f.key)
      }
      const out = { type: node.nullable ? ['object', 'null'] : 'object', properties }
      if (required.length) out.required = required
      return out
    }
    if (node.kind === 'any') return {}
    return { type: node.nullable ? [node.kind, 'null'] : node.kind }
  }
  const schema = {
    $schema: 'http://json-schema.org/draft-07/schema#',
    title: String(title || 'Root').trim() || 'Root',
    ...toSchema(root)
  }
  return JSON.stringify(schema, null, 2)
}

// ------------------------------------------------------------------ 多语言实体类生成

const pascal = (s) => String(s ?? '')
  .replace(/[^A-Za-z0-9\u4e00-\u9fff]+/g, ' ')
  .trim()
  .split(/\s+/)
  .filter(Boolean)
  .map((w) => w.charAt(0).toUpperCase() + w.slice(1))
  .join('') || 'Item'

const camel = (s) => {
  const p = pascal(s)
  return p ? p.charAt(0).toLowerCase() + p.slice(1) : 'field'
}

const snake = (s) => {
  const words = String(s ?? '')
    .replace(/([a-z0-9])([A-Z])/g, '$1 $2')
    .replace(/[^A-Za-z0-9\u4e00-\u9fff]+/g, ' ')
    .trim().split(/\s+/).filter(Boolean)
  return (words.length ? words : ['field']).map((w) => w.toLowerCase()).join('_').replace(/^(\d)/, '_$1') || 'field'
}

const safeIdent = (name, fallback = 'field') => {
  let s = String(name ?? '').replace(/[^A-Za-z0-9_$]/g, '_')
  if (!s || /^\d/.test(s)) s = '_' + (s || fallback)
  return s || fallback
}

function singularHint(key) {
  const p = pascal(key)
  if (/ies$/i.test(p)) return p.slice(0, -3) + 'y'
  if (/ses$/i.test(p)) return p.slice(0, -2)
  if (/s$/i.test(p) && p.length > 3) return p.slice(0, -1)
  return p + 'Item'
}

function buildIr(root, rootName) {
  const classes = []
  const used = new Set()
  const alloc = (hint) => {
    const base = pascal(hint || 'Item')
    let name = base
    let i = 2
    while (used.has(name)) name = base + i++
    used.add(name)
    return name
  }
  const walk = (node, hint) => {
    if (node.kind === 'object') {
      const name = alloc(hint)
      const fields = node.fields.map((f) => ({
        key: f.key,
        required: f.required && !f.node.nullable,
        nullable: !!f.node.nullable,
        type: walk(f.node, pascal(f.key))
      }))
      classes.push({ name, fields })
      return { kind: 'ref', name }
    }
    if (node.kind === 'array') {
      return { kind: 'array', items: node.items ? walk(node.items, singularHint(hint)) : null }
    }
    return { kind: node.kind, nullable: !!node.nullable }
  }
  const rootType = walk(root, rootName || 'Root')
  return { classes, rootType }
}

const JAVA_RESERVED = new Set(['abstract', 'assert', 'boolean', 'break', 'byte', 'case', 'catch', 'char', 'class', 'const', 'continue', 'default', 'do', 'double', 'else', 'enum', 'extends', 'final', 'finally', 'float', 'for', 'goto', 'if', 'implements', 'import', 'instanceof', 'int', 'interface', 'long', 'native', 'new', 'package', 'private', 'protected', 'public', 'return', 'short', 'static', 'strictfp', 'super', 'switch', 'synchronized', 'this', 'throw', 'throws', 'transient', 'try', 'void', 'volatile', 'while', 'true', 'false', 'null'])

function genJava(ir) {
  const typeOf = (t) => {
    if (t.kind === 'ref') return t.name
    if (t.kind === 'array') return t.items ? `List<${typeOf(t.items)}>` : 'List<Object>'
    return { string: 'String', integer: 'Integer', number: 'Double', boolean: 'Boolean', null: 'Object', any: 'Object' }[t.kind] || 'Object'
  }
  const out = ['import java.util.List;', '']
  for (const cls of ir.classes) {
    out.push(`public class ${cls.name} {`)
    const fields = cls.fields.map((f) => {
      let name = camel(f.key)
      if (JAVA_RESERVED.has(name)) name += 'Value'
      return { ...f, name }
    })
    for (const f of fields) out.push(`    private ${typeOf(f.type)} ${f.name};`)
    if (fields.length) out.push('')
    for (const f of fields) {
      const cap = f.name.charAt(0).toUpperCase() + f.name.slice(1)
      out.push(`    public ${typeOf(f.type)} get${cap}() { return ${f.name}; }`)
      out.push(`    public void set${cap}(${typeOf(f.type)} ${f.name}) { this.${f.name} = ${f.name}; }`)
      out.push('')
    }
    if (out[out.length - 1] === '') out.pop()
    out.push('}', '')
  }
  return out.join('\n').trim()
}

function genTypeScript(ir) {
  const typeOf = (t) => {
    if (t.kind === 'ref') return t.name
    if (t.kind === 'array') return t.items ? `${typeOf(t.items)}[]` : 'unknown[]'
    return { string: 'string', integer: 'number', number: 'number', boolean: 'boolean', null: 'null', any: 'unknown' }[t.kind] || 'unknown'
  }
  const out = []
  for (const cls of ir.classes) {
    out.push(`export interface ${cls.name} {`)
    for (const f of cls.fields) {
      const key = /^[A-Za-z_$][A-Za-z0-9_$]*$/.test(f.key) ? f.key : JSON.stringify(f.key)
      let t = typeOf(f.type)
      if (f.nullable && !t.endsWith('null')) t += ' | null'
      out.push(`  ${key}${f.required ? '' : '?'}: ${t}`)
    }
    out.push('}', '')
  }
  return out.join('\n').trim()
}

function genGo(ir) {
  const typeOf = (t) => {
    if (t.kind === 'ref') return t.name
    if (t.kind === 'array') return `[]${t.items ? typeOf(t.items) : 'interface{}'}`
    return { string: 'string', integer: 'int64', number: 'float64', boolean: 'bool', null: 'interface{}', any: 'interface{}' }[t.kind] || 'interface{}'
  }
  const out = ['package main', '']
  for (const cls of ir.classes) {
    out.push(`type ${cls.name} struct {`)
    for (const f of cls.fields) {
      const fieldName = pascal(f.key)
      let t = typeOf(f.type)
      if (f.nullable && !t.startsWith('*')) t = '*' + t
      out.push(`    ${fieldName} ${t} \`json:"${f.key.replace(/"/g, '\\"')}"\``)
    }
    out.push('}', '')
  }
  return out.join('\n').trim()
}

function genCSharp(ir) {
  const typeOf = (t) => {
    if (t.kind === 'ref') return t.name
    if (t.kind === 'array') return t.items ? `List<${typeOf(t.items)}>` : 'List<object>'
    return { string: 'string', integer: 'int', number: 'double', boolean: 'bool', null: 'object', any: 'object' }[t.kind] || 'object'
  }
  const out = ['using System.Collections.Generic;', '']
  for (const cls of ir.classes) {
    out.push(`public class ${cls.name}`)
    out.push('{')
    for (const f of cls.fields) {
      let t = typeOf(f.type)
      if (f.nullable && t !== 'string' && !t.endsWith('?')) t += '?'
      out.push(`    public ${t} ${pascal(f.key)} { get; set; }`)
    }
    out.push('}', '')
  }
  return out.join('\n').trim()
}

function genPython(ir) {
  const typeOf = (t) => {
    if (t.kind === 'ref') return t.name
    if (t.kind === 'array') return `List[${t.items ? typeOf(t.items) : 'Any'}]`
    return { string: 'str', integer: 'int', number: 'float', boolean: 'bool', null: 'Any', any: 'Any' }[t.kind] || 'Any'
  }
  const imports = ['from dataclasses import dataclass', 'from typing import Any, List, Optional']
  const out = []
  for (const cls of ir.classes) {
    out.push('@dataclass')
    out.push(`class ${cls.name}:`)
    if (!cls.fields.length) { out.push('    pass'); out.push(''); continue }
    for (const f of cls.fields) {
      const name = snake(f.key)
      let t = typeOf(f.type)
      const optional = !f.required || f.nullable
      if (optional) t = `Optional[${t}]`
      out.push(`    ${name}: ${t}${optional ? ' = None' : ''}`)
    }
    out.push('')
  }
  return [...imports, '', ...out].join('\n').trim()
}

function genRust(ir) {
  const typeOf = (t) => {
    if (t.kind === 'ref') return t.name
    if (t.kind === 'array') return `Vec<${t.items ? typeOf(t.items) : 'serde_json::Value'}>`
    return { string: 'String', integer: 'i64', number: 'f64', boolean: 'bool', null: 'serde_json::Value', any: 'serde_json::Value' }[t.kind] || 'serde_json::Value'
  }
  const out = ['use serde::{Deserialize, Serialize};', '']
  for (const cls of ir.classes) {
    out.push('#[derive(Debug, Clone, Serialize, Deserialize)]')
    out.push(`pub struct ${cls.name} {`)
    for (const f of cls.fields) {
      if (f.key !== snake(f.key)) out.push(`    #[serde(rename = "${f.key.replace(/\\/g, '\\\\').replace(/"/g, '\\"')}")]`)
      const t = typeOf(f.type)
      const ft = (!f.required || f.nullable) ? `Option<${t}>` : t
      out.push(`    pub ${snake(f.key)}: ${ft},`)
    }
    out.push('}', '')
  }
  return out.join('\n').trim()
}

function genKotlin(ir) {
  const typeOf = (t) => {
    if (t.kind === 'ref') return t.name
    if (t.kind === 'array') return `List<${t.items ? typeOf(t.items) : 'Any'}>`
    return { string: 'String', integer: 'Int', number: 'Double', boolean: 'Boolean', null: 'Any', any: 'Any' }[t.kind] || 'Any'
  }
  const out = []
  for (const cls of ir.classes) {
    out.push(`data class ${cls.name}(`)
    const lines = cls.fields.map((f) => {
      let t = typeOf(f.type)
      const name = camel(f.key)
      if (f.nullable) t += '?'
      const def = (!f.required || f.nullable) ? ' = null' : ''
      return `    val ${name}: ${t}${def}`
    })
    out.push(lines.join(',\n'))
    out.push(')', '')
  }
  return out.join('\n').trim()
}

function genSwift(ir) {
  const typeOf = (t) => {
    if (t.kind === 'ref') return t.name
    if (t.kind === 'array') return `[${t.items ? typeOf(t.items) : 'Any'}]`
    return { string: 'String', integer: 'Int', number: 'Double', boolean: 'Bool', null: 'Any', any: 'Any' }[t.kind] || 'Any'
  }
  const out = ['import Foundation', '']
  for (const cls of ir.classes) {
    out.push(`struct ${cls.name}: Codable {`)
    for (const f of cls.fields) {
      let t = typeOf(f.type)
      if (f.nullable) t += '?'
      out.push(`    let ${safeIdent(f.key, 'field')}: ${t}`)
    }
    out.push('}', '')
  }
  return out.join('\n').trim()
}

export const CODE_LANGS = ['typescript', 'java', 'go', 'csharp', 'python', 'rust', 'kotlin', 'swift']

export function jsonToCode(text, lang = 'typescript', rootName = 'Root') {
  const value = parseJsonStrict(text)
  if (!value || typeof value !== 'object' || Array.isArray(value)) {
    throw new Error('JSON 顶层需为对象，才能生成实体类')
  }
  const name = pascal(rootName || 'Root')
  const ir = buildIr(inferNode(value), name)
  switch (lang) {
    case 'java': return genJava(ir)
    case 'typescript': return genTypeScript(ir)
    case 'go': return genGo(ir)
    case 'csharp': return genCSharp(ir)
    case 'python': return genPython(ir)
    case 'rust': return genRust(ir)
    case 'kotlin': return genKotlin(ir)
    case 'swift': return genSwift(ir)
    default: throw new Error(`不支持的代码语言：${lang}`)
  }
}

// ------------------------------------------------------------------ YAML / XML / CSV / Query

export function jsonToYaml(text) {
  const value = parseJsonStrict(text)
  return yamlStringify(value, { indent: 2, lineWidth: 0 }).trimEnd()
}

export function yamlToJson(text) {
  const raw = String(text ?? '')
  if (!raw.trim()) throw new Error('请输入 YAML')
  try {
    const value = yamlParse(raw, { strict: false, uniqueKeys: false })
    if (value === undefined) return ''
    return JSON.stringify(value, null, 2)
  } catch (e) {
    throw new Error('YAML 解析失败：' + String(e?.message || e))
  }
}

const escapeXml = (s) => String(s ?? '')
  .replace(/&/g, '&amp;')
  .replace(/</g, '&lt;')
  .replace(/>/g, '&gt;')
  .replace(/"/g, '&quot;')
  .replace(/'/g, '&apos;')

const safeXmlTag = (name) => {
  let t = String(name ?? '').trim().replace(/[^A-Za-z0-9_.-]/g, '_')
  if (!t || !/^[A-Za-z_]/.test(t)) t = 'item_' + (t || '')
  return t
}

export function jsonToXml(text, opts = {}) {
  const value = parseJsonStrict(text)
  const root = safeXmlTag(opts.rootName || 'root')
  const indentUnit = opts.indent === false ? '' : (opts.indent || '  ')
  const lines = []
  const build = (tag, val, level) => {
    const pad = indentUnit ? indentUnit.repeat(level) : ''
    const nl = indentUnit ? '\n' : ''
    if (val === null || val === undefined) { lines.push(`${pad}<${tag} />${nl}`); return }
    if (Array.isArray(val)) {
      if (!val.length) { lines.push(`${pad}<${tag} />${nl}`); return }
      for (const item of val) build(tag, item, level)
      return
    }
    if (typeof val === 'object') {
      let attrs = ''
      let textValue = null
      const children = []
      for (const key of Object.keys(val)) {
        if (key === '#text') { textValue = val[key]; continue }
        if (key.startsWith('@')) { attrs += ` ${key.slice(1)}="${escapeXml(val[key])}"`; continue }
        children.push([key, val[key]])
      }
      if (!children.length && textValue === null) {
        lines.push(`${pad}<${tag}${attrs} />${nl}`)
        return
      }
      if (!children.length && textValue !== null) {
        lines.push(`${pad}<${tag}${attrs}>${escapeXml(textValue)}</${tag}>${nl}`)
        return
      }
      lines.push(`${pad}<${tag}${attrs}>${nl}`)
      if (textValue !== null) lines.push(`${pad}${indentUnit}${escapeXml(textValue)}${nl}`)
      for (const [k, v] of children) build(safeXmlTag(k), v, level + 1)
      lines.push(`${pad}</${tag}>${nl}`)
      return
    }
    lines.push(`${pad}<${tag}>${escapeXml(val)}</${tag}>${nl}`)
  }
  if (value && typeof value === 'object' && !Array.isArray(value) && Object.keys(value).length === 1) {
    const onlyKey = Object.keys(value)[0]
    if (/^[A-Za-z_][A-Za-z0-9_.-]*$/.test(onlyKey)) build(onlyKey, value[onlyKey], 0)
    else build(root, value, 0)
  } else if (Array.isArray(value)) {
    lines.push(`<${root}>${indentUnit ? '\n' : ''}`)
    for (const item of value) build('item', item, 1)
    lines.push(`</${root}>${indentUnit ? '\n' : ''}`)
  } else build(root, value, 0)
  return lines.join('').trimEnd()
}

export function xmlToJson(xmlText) {
  const raw = String(xmlText ?? '').trim()
  if (!raw) throw new Error('请输入 XML')
  if (typeof DOMParser === 'undefined') throw new Error('当前环境不支持 XML 解析')
  const doc = new DOMParser().parseFromString(raw, 'application/xml')
  const err = doc.querySelector('parsererror')
  if (err) throw new Error('XML 解析失败：' + (err.textContent || '').trim().split('\n')[0])
  const elementToValue = (el) => {
    const obj = {}
    let hasChild = false
    const childMap = new Map()
    for (const attr of el.attributes || []) obj['@' + attr.name] = attr.value
    let text = ''
    for (const node of el.childNodes) {
      if (node.nodeType === 3) text += node.nodeValue
      else if (node.nodeType === 1) {
        hasChild = true
        const name = node.tagName
        const val = elementToValue(node)
        if (childMap.has(name)) {
          const prev = childMap.get(name)
          if (Array.isArray(prev.list)) prev.list.push(val)
          else childMap.set(name, { list: [prev.value, val] })
        } else childMap.set(name, { value: val })
      }
    }
    const textTrim = text.trim()
    if (!hasChild && !Object.keys(obj).some((k) => k.startsWith('@'))) return textTrim
    for (const [name, entry] of childMap) obj[name] = Array.isArray(entry.list) ? entry.list : entry.value
    if (textTrim && hasChild) obj['#text'] = textTrim
    return obj
  }
  const root = doc.documentElement
  const out = {}
  out[root.tagName] = elementToValue(root)
  return JSON.stringify(out, null, 2)
}

export function parseCsvRows(text, delimiter = ',') {
  const s = String(text ?? '').replace(/^\ufeff/, '')
  const rows = []
  let row = []
  let cell = ''
  let inQuote = false
  for (let i = 0; i < s.length; i++) {
    const ch = s[i]
    if (inQuote) {
      if (ch === '"') {
        if (s[i + 1] === '"') { cell += '"'; i++ }
        else inQuote = false
      } else cell += ch
    } else if (ch === '"' && cell === '') {
      inQuote = true
    } else if (ch === delimiter) {
      row.push(cell); cell = ''
    } else if (ch === '\n' || ch === '\r') {
      if (ch === '\r' && s[i + 1] === '\n') i++
      row.push(cell); cell = ''
      rows.push(row); row = []
    } else cell += ch
  }
  if (cell !== '' || row.length) { row.push(cell); rows.push(row) }
  // 去掉末尾完全空白的行
  while (rows.length && rows[rows.length - 1].every((c) => c === '')) rows.pop()
  return rows
}

export function jsonToCsv(text, delimiter = ',') {
  const value = parseJsonStrict(text)
  if (!Array.isArray(value)) throw new Error('JSON 需为数组（对象数组或二维数组）')
  if (!value.length) return ''
  const cellText = (v) => {
    if (v === null || v === undefined) return ''
    if (typeof v === 'object') return JSON.stringify(v)
    return String(v)
  }
  const esc = (v) => {
    const s = cellText(v)
    return /["\n\r]/.test(s) || s.includes(delimiter) ? `"${s.replace(/"/g, '""')}"` : s
  }
  let header = []
  let bodyRows = []
  if (value.every((v) => v && typeof v === 'object' && !Array.isArray(v))) {
    const keys = []
    const seen = new Set()
    for (const row of value) for (const k of Object.keys(row)) if (!seen.has(k)) { seen.add(k); keys.push(k) }
    header = keys
    bodyRows = value.map((row) => keys.map((k) => row[k]))
  } else if (value.every((v) => Array.isArray(v))) {
    bodyRows = value
  } else if (value.every((v) => typeof v !== 'object' || v === null)) {
    header = ['value']
    bodyRows = value.map((v) => [v])
  } else throw new Error('JSON 数组需为对象数组或二维数组')
  const lines = []
  if (header.length) lines.push(header.map((k) => esc(k)).join(delimiter))
  for (const row of bodyRows) lines.push(row.map((v) => esc(v)).join(delimiter))
  return lines.join('\n')
}

export function csvToJson(text, delimiter = ',') {
  const rows = parseCsvRows(text, delimiter)
  if (!rows.length) return '[]'
  const headers = rows[0].map((h, i) => (String(h).trim() || `column${i + 1}`))
  const out = []
  for (let r = 1; r < rows.length; r++) {
    const row = rows[r]
    if (row.length === 1 && row[0] === '') continue
    const obj = {}
    headers.forEach((h, i) => {
      let key = h
      let suffix = 2
      while (Object.prototype.hasOwnProperty.call(obj, key)) key = `${h}_${suffix++}`
      obj[key] = row[i] !== undefined ? row[i] : ''
    })
    out.push(obj)
  }
  return JSON.stringify(out, null, 2)
}

export function jsonToQuery(text) {
  const value = parseJsonStrict(text)
  if (!value || typeof value !== 'object' || Array.isArray(value)) throw new Error('JSON 顶层需为对象')
  const parts = []
  const enc = (v) => encodeURIComponent(v)
  for (const key of Object.keys(value)) {
    const v = value[key]
    if (v === null || v === undefined) continue
    const k = enc(key)
    if (Array.isArray(v)) {
      for (const item of v) parts.push(`${k}=${enc(typeof item === 'object' && item !== null ? JSON.stringify(item) : String(item))}`)
    } else if (typeof v === 'object') {
      parts.push(`${k}=${enc(JSON.stringify(v))}`)
    } else parts.push(`${k}=${enc(String(v))}`)
  }
  return parts.join('&')
}

export function queryToJson(text) {
  let raw = String(text ?? '').trim()
  if (raw.includes('?')) raw = raw.slice(raw.indexOf('?') + 1)
  if (raw.startsWith('#')) return '{}'
  if (raw.includes('#')) raw = raw.slice(0, raw.indexOf('#'))
  if (raw.startsWith('?')) raw = raw.slice(1)
  if (!raw) return '{}'
  const out = {}
  for (const pair of raw.split('&')) {
    if (!pair) continue
    const at = pair.indexOf('=')
    let k = at >= 0 ? pair.slice(0, at) : pair
    let v = at >= 0 ? pair.slice(at + 1) : ''
    const dec = (s) => {
      const t = s.replace(/\+/g, ' ')
      try { return decodeURIComponent(t) } catch { return t }
    }
    k = dec(k); v = dec(v)
    if (Object.prototype.hasOwnProperty.call(out, k)) {
      if (Array.isArray(out[k])) out[k].push(v)
      else out[k] = [out[k], v]
    } else out[k] = v
  }
  return JSON.stringify(out, null, 2)
}
