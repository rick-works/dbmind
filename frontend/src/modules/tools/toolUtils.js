// 常用工具（/tools）纯函数实现：不依赖 Vue / DOM，方便直接测试。
// 只放能在浏览器本地独立完成的逻辑；需要网络的抓取/在线编译类功能不在这里。

const encoder = new TextEncoder()
const decoder = new TextDecoder('utf-8', { fatal: false })

export const utf8Bytes = (text) => encoder.encode(String(text ?? ''))
export const utf8Decode = (bytes) => decoder.decode(bytes)
export const byteLength = (text) => utf8Bytes(text).length

// ------------------------------------------------------------------ 十六进制 / Base64 / Base32

export function bytesToHex(bytes, upper = false) {
  let out = ''
  for (const b of bytes) out += b.toString(16).padStart(2, '0')
  return upper ? out.toUpperCase() : out
}

export function hexToBytes(input) {
  let hex = String(input ?? '').replace(/0x/gi, '').replace(/[\s:,_-]+/g, '')
  if (!hex) return new Uint8Array(0)
  if (!/^[0-9a-fA-F]+$/.test(hex)) throw new Error('包含非十六进制字符')
  if (hex.length % 2) hex = '0' + hex
  const out = new Uint8Array(hex.length / 2)
  for (let i = 0; i < out.length; i++) out[i] = parseInt(hex.slice(i * 2, i * 2 + 2), 16)
  return out
}

export const textToHex = (text, upper = false) => bytesToHex(utf8Bytes(text), upper)
export const hexToText = (hex) => utf8Decode(hexToBytes(hex))

const B64_ALPHABET = 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/'
const B64URL_ALPHABET = 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_'

export function bytesToBase64(bytes, urlSafe = false) {
  const table = urlSafe ? B64URL_ALPHABET : B64_ALPHABET
  let out = ''
  for (let i = 0; i < bytes.length; i += 3) {
    const b0 = bytes[i]
    const b1 = i + 1 < bytes.length ? bytes[i + 1] : 0
    const b2 = i + 2 < bytes.length ? bytes[i + 2] : 0
    out += table[b0 >> 2]
    out += table[((b0 & 3) << 4) | (b1 >> 4)]
    out += i + 1 < bytes.length ? table[((b1 & 15) << 2) | (b2 >> 6)] : (urlSafe ? '' : '=')
    out += i + 2 < bytes.length ? table[b2 & 63] : (urlSafe ? '' : '=')
  }
  return out
}

export function base64ToBytes(input, urlSafe = false) {
  let s = String(input ?? '').replace(/\s+/g, '')
  if (!s) return new Uint8Array(0)
  if (urlSafe || /[-_]/.test(s)) {
    s = s.replace(/-/g, '+').replace(/_/g, '/')
  }
  s = s.replace(/=+$/, '')
  if (!/^[A-Za-z0-9+/]*$/.test(s)) throw new Error('Base64 格式无效')
  if (s.length % 4 === 1) throw new Error('Base64 长度无效')
  const reverse = {}
  for (let i = 0; i < B64_ALPHABET.length; i++) reverse[B64_ALPHABET[i]] = i
  const out = []
  for (let i = 0; i < s.length; i += 4) {
    const c0 = reverse[s[i]]
    const c1 = reverse[s[i + 1]]
    const c2 = i + 2 < s.length ? reverse[s[i + 2]] : null
    const c3 = i + 3 < s.length ? reverse[s[i + 3]] : null
    if (c0 === undefined || c1 === undefined) throw new Error('Base64 格式无效')
    out.push((c0 << 2) | (c1 >> 4))
    if (c2 !== null) out.push(((c1 & 15) << 4) | (c2 >> 2))
    if (c3 !== null) out.push(((c2 & 3) << 6) | c3)
  }
  return new Uint8Array(out)
}

export const base64Encode = (text, urlSafe = false) => bytesToBase64(utf8Bytes(text), urlSafe)
export const base64Decode = (text, urlSafe = false) => utf8Decode(base64ToBytes(text, urlSafe))

const B32_ALPHABET = 'ABCDEFGHIJKLMNOPQRSTUVWXYZ234567'

export function base32Encode(text) {
  const bytes = utf8Bytes(text)
  let bits = 0
  let value = 0
  let out = ''
  for (const b of bytes) {
    value = (value << 8) | b
    bits += 8
    while (bits >= 5) {
      out += B32_ALPHABET[(value >>> (bits - 5)) & 31]
      bits -= 5
    }
  }
  if (bits > 0) out += B32_ALPHABET[(value << (5 - bits)) & 31]
  while (out.length % 8) out += '='
  return out
}

export function base32Decode(input) {
  const s = String(input ?? '').replace(/\s+/g, '').replace(/=+$/, '').toUpperCase()
  if (!s) return ''
  const map = {}
  for (let i = 0; i < B32_ALPHABET.length; i++) map[B32_ALPHABET[i]] = i
  let bits = 0
  let value = 0
  const bytes = []
  for (const ch of s) {
    const v = map[ch]
    if (v === undefined) throw new Error(`Base32 包含非法字符：${ch}`)
    value = (value << 5) | v
    bits += 5
    if (bits >= 8) {
      bytes.push((value >>> (bits - 8)) & 255)
      bits -= 8
    }
  }
  return utf8Decode(new Uint8Array(bytes))
}

export function base58Encode(text) {
  const alphabet = '123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz'
  const bytes = utf8Bytes(text)
  if (!bytes.length) return ''
  const digits = [0]
  for (const b of bytes) {
    let carry = b
    for (let i = 0; i < digits.length; i++) {
      carry += digits[i] << 8
      digits[i] = carry % 58
      carry = Math.floor(carry / 58)
    }
    while (carry) { digits.push(carry % 58); carry = Math.floor(carry / 58) }
  }
  let out = ''
  for (const b of bytes) { if (b === 0) out += alphabet[0]; else break }
  for (let i = digits.length - 1; i >= 0; i--) out += alphabet[digits[i]]
  return out
}

export function base58Decode(input) {
  const alphabet = '123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz'
  const s = String(input ?? '').replace(/\s+/g, '')
  if (!s) return ''
  const bytes = [0]
  for (const ch of s) {
    const v = alphabet.indexOf(ch)
    if (v < 0) throw new Error(`Base58 包含非法字符：${ch}`)
    let carry = v
    for (let i = 0; i < bytes.length; i++) {
      carry += bytes[i] * 58
      bytes[i] = carry & 255
      carry >>= 8
    }
    while (carry) { bytes.push(carry & 255); carry >>= 8 }
  }
  let zeros = 0
  for (const ch of s) { if (ch === alphabet[0]) zeros++; else break }
  const out = []
  for (let i = 0; i < zeros; i++) out.push(0)
  for (let i = bytes.length - 1; i >= 0; i--) out.push(bytes[i])
  return utf8Decode(new Uint8Array(out))
}

// ------------------------------------------------------------------ URL / Unicode / Escape / HTML

export const urlEncode = (text, whole = false) => (whole ? encodeURI(String(text ?? '')) : encodeURIComponent(String(text ?? '')))
export const urlDecode = (text, whole = false) => (whole ? decodeURI(String(text ?? '')) : decodeURIComponent(String(text ?? '').replace(/\+/g, ' ')))

export function stringToUnicode(text, all = false) {
  let out = ''
  for (let i = 0; i < String(text ?? '').length; i++) {
    const code = text.charCodeAt(i)
    if (all || code > 127) out += '\\u' + code.toString(16).padStart(4, '0')
    else out += text[i]
  }
  return out
}

export function unicodeToString(text) {
  return String(text ?? '')
    .replace(/\\u\{([0-9a-fA-F]+)\}/g, (_, hex) => {
      try { return String.fromCodePoint(parseInt(hex, 16)) } catch { return _ }
    })
    .replace(/\\u([0-9a-fA-F]{4})/g, (_, hex) => String.fromCharCode(parseInt(hex, 16)))
}

export function escapeJs(text) {
  const safe = 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789@*_+-./'
  let out = ''
  for (let i = 0; i < String(text ?? '').length; i++) {
    const ch = text[i]
    const code = text.charCodeAt(i)
    if (safe.includes(ch)) out += ch
    else if (code < 256) out += '%' + code.toString(16).padStart(2, '0').toUpperCase()
    else out += '%u' + code.toString(16).padStart(4, '0').toUpperCase()
  }
  return out
}

export function unescapeJs(text) {
  return String(text ?? '')
    .replace(/%u([0-9a-fA-F]{4})/g, (_, hex) => String.fromCharCode(parseInt(hex, 16)))
    .replace(/%([0-9a-fA-F]{2})/g, (_, hex) => String.fromCharCode(parseInt(hex, 16)))
}

const HTML_ENTITIES = {
  '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;', ' ': '&nbsp;'
}
const HTML_ENTITY_NAMES = {
  amp: '&', lt: '<', gt: '>', quot: '"', apos: "'", nbsp: ' ', copy: '©', reg: '®', trade: '™',
  hellip: '…', mdash: '—', ndash: '–', lsquo: '‘', rsquo: '’', ldquo: '“', rdquo: '”', middot: '·',
  times: '×', divide: '÷', plusmn: '±', laquo: '«', raquo: '»', yen: '¥', euro: '€', pound: '£', cent: '¢'
}

export function escapeHtml(text) {
  return String(text ?? '').replace(/[&<>"']/g, (ch) => HTML_ENTITIES[ch])
}

export function unescapeHtml(text) {
  return String(text ?? '').replace(/&(#x?[0-9a-fA-F]+|[a-zA-Z]+);/g, (whole, body) => {
    if (body[0] === '#') {
      const hex = body[1].toLowerCase() === 'x'
      const code = parseInt(body.slice(hex ? 2 : 1), hex ? 16 : 10)
      if (!Number.isFinite(code)) return whole
      try { return String.fromCodePoint(code) } catch { return whole }
    }
    const ch = HTML_ENTITY_NAMES[body.toLowerCase()]
    return ch !== undefined ? ch : whole
  })
}

// ------------------------------------------------------------------ 哈希（MD5 / SHA / CRC32）

const MD5_S = [
  7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22,
  5, 9, 14, 20, 5, 9, 14, 20, 5, 9, 14, 20, 5, 9, 14, 20,
  4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23,
  6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21
]
let md5KCache = null
function md5K() {
  if (md5KCache) return md5KCache
  md5KCache = new Uint32Array(64)
  for (let i = 0; i < 64; i++) md5KCache[i] = Math.floor(Math.abs(Math.sin(i + 1)) * 4294967296) >>> 0
  return md5KCache
}

export function md5(text) {
  const bytes = utf8Bytes(text)
  const bitLen = BigInt(bytes.length) * 8n
  const padLen = (((bytes.length + 8) >> 6) + 1) << 6
  const buf = new Uint8Array(padLen)
  buf.set(bytes)
  buf[bytes.length] = 0x80
  let len = bitLen
  for (let i = 0; i < 8; i++) { buf[padLen - 8 + i] = Number(len & 0xffn); len >>= 8n }
  let h0 = 0x67452301
  let h1 = 0xefcdab89
  let h2 = 0x98badcfe
  let h3 = 0x10325476
  const K = md5K()
  const M = new Uint32Array(16)
  for (let off = 0; off < padLen; off += 64) {
    for (let i = 0; i < 16; i++) {
      const p = off + i * 4
      M[i] = (buf[p] | (buf[p + 1] << 8) | (buf[p + 2] << 16) | (buf[p + 3] << 24)) >>> 0
    }
    let a = h0, b = h1, c = h2, d = h3
    for (let i = 0; i < 64; i++) {
      let f, g
      if (i < 16) { f = (b & c) | (~b & d); g = i }
      else if (i < 32) { f = (d & b) | (~d & c); g = (5 * i + 1) % 16 }
      else if (i < 48) { f = b ^ c ^ d; g = (3 * i + 5) % 16 }
      else { f = c ^ (b | ~d); g = (7 * i) % 16 }
      f = (f + a + K[i] + M[g]) >>> 0
      const tmp = d
      d = c
      c = b
      const x = (f << MD5_S[i]) | (f >>> (32 - MD5_S[i]))
      b = (b + x) >>> 0
      a = tmp
    }
    h0 = (h0 + a) >>> 0
    h1 = (h1 + b) >>> 0
    h2 = (h2 + c) >>> 0
    h3 = (h3 + d) >>> 0
  }
  const out = new Uint8Array(16)
  ;[h0, h1, h2, h3].forEach((v, i) => {
    out[i * 4] = v & 255
    out[i * 4 + 1] = (v >>> 8) & 255
    out[i * 4 + 2] = (v >>> 16) & 255
    out[i * 4 + 3] = (v >>> 24) & 255
  })
  return bytesToHex(out)
}

let crcTable = null
export function crc32(text) {
  if (!crcTable) {
    crcTable = new Uint32Array(256)
    for (let i = 0; i < 256; i++) {
      let c = i
      for (let k = 0; k < 8; k++) c = c & 1 ? (0xedb88320 ^ (c >>> 1)) : (c >>> 1)
      crcTable[i] = c >>> 0
    }
  }
  let crc = 0xffffffff
  for (const b of utf8Bytes(text)) crc = (crc >>> 8) ^ crcTable[(crc ^ b) & 0xff]
  return ((crc ^ 0xffffffff) >>> 0).toString(16).padStart(8, '0')
}

const subtle = () => {
  const c = globalThis.crypto
  if (!c?.subtle) throw new Error('当前环境不支持 Web Crypto')
  return c.subtle
}

export async function hashText(algo, text) {
  const name = String(algo || '').toLowerCase()
  if (name === 'md5') return md5(text)
  if (name === 'crc32') return crc32(text)
  const map = { sha1: 'SHA-1', sha256: 'SHA-256', sha384: 'SHA-384', sha512: 'SHA-512' }
  const alg = map[name]
  if (!alg) throw new Error(`不支持的哈希算法：${algo}`)
  const digest = await subtle().digest(alg, utf8Bytes(text))
  return bytesToHex(new Uint8Array(digest))
}

// ------------------------------------------------------------------ AES-GCM 加解密（口令派生）

async function deriveAesKey(password, salt, usage) {
  const base = await subtle().importKey('raw', utf8Bytes(password), 'PBKDF2', false, ['deriveKey'])
  return subtle().deriveKey(
    { name: 'PBKDF2', salt, iterations: 100000, hash: 'SHA-256' },
    base,
    { name: 'AES-GCM', length: 256 },
    false,
    [usage]
  )
}

export async function aesEncrypt(text, password) {
  const pass = String(password ?? '')
  if (!pass) throw new Error('请输入密码')
  const salt = globalThis.crypto.getRandomValues(new Uint8Array(16))
  const iv = globalThis.crypto.getRandomValues(new Uint8Array(12))
  const key = await deriveAesKey(pass, salt, 'encrypt')
  const ct = new Uint8Array(await subtle().encrypt({ name: 'AES-GCM', iv }, key, utf8Bytes(text)))
  return `DBMIND-AES1.${bytesToBase64(salt)}.${bytesToBase64(iv)}.${bytesToBase64(ct)}`
}

export async function aesDecrypt(payload, password) {
  const pass = String(password ?? '')
  if (!pass) throw new Error('请输入密码')
  const parts = String(payload ?? '').trim().split('.')
  if (parts.length !== 4 || parts[0] !== 'DBMIND-AES1') throw new Error('密文格式不正确，应为 DBMIND-AES1.<salt>.<iv>.<data>')
  try {
    const salt = base64ToBytes(parts[1])
    const iv = base64ToBytes(parts[2])
    const ct = base64ToBytes(parts[3])
    const key = await deriveAesKey(pass, salt, 'decrypt')
    const plain = await subtle().decrypt({ name: 'AES-GCM', iv }, key, ct)
    return utf8Decode(new Uint8Array(plain))
  } catch {
    throw new Error('解密失败：密码错误或密文已损坏')
  }
}

// ------------------------------------------------------------------ JWT

export const base64UrlEncode = (text) => bytesToBase64(utf8Bytes(typeof text === 'string' ? text : JSON.stringify(text)), true).replace(/=+$/, '')
export const base64UrlDecode = (text) => utf8Decode(base64ToBytes(String(text ?? '').replace(/=+$/, ''), true))

export function jwtDecode(token) {
  const parts = String(token ?? '').trim().split('.')
  if (parts.length < 2) throw new Error('JWT 格式不正确，应为 header.payload.signature')
  let header, payload
  try { header = JSON.parse(base64UrlDecode(parts[0])) } catch { throw new Error('JWT Header 不是合法的 JSON') }
  try { payload = JSON.parse(base64UrlDecode(parts[1])) } catch { throw new Error('JWT Payload 不是合法的 JSON') }
  const now = Math.floor(Date.now() / 1000)
  let expState = 'none'
  if (payload && typeof payload.exp === 'number') expState = payload.exp <= now ? 'expired' : 'valid'
  return {
    header,
    payload,
    signature: parts[2] || '',
    signingInput: `${parts[0]}.${parts[1]}`,
    expState,
    headerText: JSON.stringify(header, null, 2),
    payloadText: JSON.stringify(payload, null, 2)
  }
}

export async function jwtEncode(header, payload, secret, alg = 'HS256') {
  const hashMap = { HS256: 'SHA-256', HS384: 'SHA-384', HS512: 'SHA-512' }
  const hash = hashMap[alg]
  if (!hash) throw new Error('仅支持 HS256 / HS384 / HS512 签名')
  if (!secret) throw new Error('请输入签名密钥')
  const h = { ...(header || {}), alg }
  const signingInput = `${base64UrlEncode(h)}.${base64UrlEncode(payload ?? {})}`
  const key = await subtle().importKey('raw', utf8Bytes(secret), { name: 'HMAC', hash }, false, ['sign'])
  const sig = await subtle().sign('HMAC', key, utf8Bytes(signingInput))
  return `${signingInput}.${bytesToBase64(new Uint8Array(sig), true).replace(/=+$/, '')}`
}

// ------------------------------------------------------------------ 摩斯电码 / 随机字符串

const MORSE_MAP = {
  A: '.-', B: '-...', C: '-.-.', D: '-..', E: '.', F: '..-.', G: '--.', H: '....', I: '..', J: '.---',
  K: '-.-', L: '.-..', M: '--', N: '-.', O: '---', P: '.--.', Q: '--.-', R: '.-.', S: '...', T: '-',
  U: '..-', V: '...-', W: '.--', X: '-..-', Y: '-.--', Z: '--..',
  0: '-----', 1: '.----', 2: '..---', 3: '...--', 4: '....-',
  5: '.....', 6: '-....', 7: '--...', 8: '---..', 9: '----.',
  '.': '.-.-.-', ',': '--..--', '?': '..--..', "'": '.----.', '!': '-.-.--', '/': '-..-.',
  '(': '-.--.', ')': '-.--.-', '&': '.-...', ':': '---...', ';': '-.-.-.', '=': '-...-',
  '+': '.-.-.', '-': '-....-', '_': '..--.-', '"': '.-..-.', '$': '...-..-', '@': '.--.-.'
}
const MORSE_REVERSE = Object.fromEntries(Object.entries(MORSE_MAP).map(([k, v]) => [v, k]))

export function morseEncode(text) {
  const s = String(text ?? '').toUpperCase().trim()
  if (!s) return ''
  return s.split(/\r?\n/).map((line) => line.split(/\s+/).filter(Boolean).map((word) =>
    [...word].map((ch) => {
      const code = MORSE_MAP[ch]
      if (!code) throw new Error(`无法编码字符：${ch}`)
      return code
    }).join(' ')
  ).join(' / ')).join('\n')
}

export function morseDecode(text) {
  const s = String(text ?? '').trim()
  if (!s) return ''
  return s.split(/\r?\n/).map((line) => line.split(/\s*\/\s*/).map((word) =>
    word.trim().split(/\s+/).filter(Boolean).map((code) => {
      const ch = MORSE_REVERSE[code]
      if (!ch) throw new Error(`无法识别的摩斯电码：${code}`)
      return ch
    }).join('')
  ).join(' ')).join('\n')
}

function randomBytes(n) {
  const arr = new Uint8Array(n)
  globalThis.crypto.getRandomValues(arr)
  return arr
}

function randomIndex(max) {
  if (max <= 0) return 0
  const limit = Math.floor(256 / max) * max
  while (true) {
    const b = randomBytes(1)[0]
    if (b < limit) return b % max
  }
}

export function uuidV4() {
  const b = randomBytes(16)
  b[6] = (b[6] & 0x0f) | 0x40
  b[8] = (b[8] & 0x3f) | 0x80
  const h = bytesToHex(b)
  return `${h.slice(0, 8)}-${h.slice(8, 12)}-${h.slice(12, 16)}-${h.slice(16, 20)}-${h.slice(20)}`
}

export function randomString(length, pool) {
  const chars = String(pool ?? '')
  if (!chars) throw new Error('字符池为空')
  const len = Math.max(0, Math.min(4096, Math.floor(Number(length) || 0)))
  let out = ''
  for (let i = 0; i < len; i++) out += chars[randomIndex(chars.length)]
  return out
}

export function randomPassword(opts = {}) {
  const length = Math.max(1, Math.min(256, Math.floor(Number(opts.length) || 16)))
  const upper = 'ABCDEFGHJKLMNPQRSTUVWXYZ'
  const lower = 'abcdefghijkmnopqrstuvwxyz'
  const digits = '23456789'
  const symbols = '!@#$%^&*()-_=+[]{}:;,.?'
  const pools = []
  if (opts.upper !== false) pools.push(upper)
  if (opts.lower !== false) pools.push(lower)
  if (opts.digits !== false) pools.push(digits)
  if (opts.symbols) pools.push(symbols)
  if (!pools.length) throw new Error('至少选择一种字符类型')
  const all = pools.join('')
  const chars = []
  for (const pool of pools) {
    if (chars.length < length) chars.push(pool[randomIndex(pool.length)])
  }
  while (chars.length < length) chars.push(all[randomIndex(all.length)])
  for (let i = chars.length - 1; i > 0; i--) {
    const j = randomIndex(i + 1)
    ;[chars[i], chars[j]] = [chars[j], chars[i]]
  }
  return chars.slice(0, length).join('')
}

export function randomInt(min, max) {
  const lo = Math.ceil(Math.min(min, max))
  const hi = Math.floor(Math.max(min, max))
  const range = hi - lo + 1
  if (range <= 0) throw new Error('范围无效')
  if (range > 2 ** 32) return lo + Number((globalThis.crypto.getRandomValues(new Uint32Array(1))[0] / 2 ** 32) * range)
  return lo + randomIndex(range)
}

// ------------------------------------------------------------------ 颜色

export function rgbToHex(r, g, b) {
  const h = (n) => Math.max(0, Math.min(255, Math.round(n))).toString(16).padStart(2, '0')
  return `#${h(r)}${h(g)}${h(b)}`
}

export function hslToRgb(h, s, l) {
  const hh = ((h % 360) + 360) % 360 / 360
  const ss = Math.max(0, Math.min(100, s)) / 100
  const ll = Math.max(0, Math.min(100, l)) / 100
  if (ss === 0) {
    const v = Math.round(ll * 255)
    return { r: v, g: v, b: v }
  }
  const q = ll < 0.5 ? ll * (1 + ss) : ll + ss - ll * ss
  const p = 2 * ll - q
  const hue = (t) => {
    let x = t
    if (x < 0) x += 1
    if (x > 1) x -= 1
    if (x < 1 / 6) return p + (q - p) * 6 * x
    if (x < 1 / 2) return q
    if (x < 2 / 3) return p + (q - p) * (2 / 3 - x) * 6
    return p
  }
  return {
    r: Math.round(hue(hh + 1 / 3) * 255),
    g: Math.round(hue(hh) * 255),
    b: Math.round(hue(hh - 1 / 3) * 255)
  }
}

export function rgbToHsl(r, g, b) {
  const rr = r / 255, gg = g / 255, bb = b / 255
  const max = Math.max(rr, gg, bb), min = Math.min(rr, gg, bb)
  const l = (max + min) / 2
  let h = 0, s = 0
  if (max !== min) {
    const d = max - min
    s = l > 0.5 ? d / (2 - max - min) : d / (max + min)
    switch (max) {
      case rr: h = (gg - bb) / d + (gg < bb ? 6 : 0); break
      case gg: h = (bb - rr) / d + 2; break
      default: h = (rr - gg) / d + 4
    }
    h *= 60
  }
  return { h: Math.round(h), s: Math.round(s * 100), l: Math.round(l * 100) }
}

export function parseColor(input) {
  const s = String(input ?? '').trim()
  if (!s) throw new Error('请输入颜色值')
  let m = s.match(/^#?([0-9a-fA-F]{3}|[0-9a-fA-F]{6})$/)
  if (m) {
    let hex = m[1]
    if (hex.length === 3) hex = hex.split('').map((c) => c + c).join('')
    return {
      r: parseInt(hex.slice(0, 2), 16),
      g: parseInt(hex.slice(2, 4), 16),
      b: parseInt(hex.slice(4, 6), 16),
      a: 1
    }
  }
  m = s.match(/^rgba?\(\s*([0-9.]+)\s*[, ]\s*([0-9.]+)\s*[, ]\s*([0-9.]+)(?:\s*[,/]\s*([0-9.]+%?))?\s*\)$/i)
  if (m) {
    let a = 1
    if (m[4] !== undefined) a = m[4].endsWith('%') ? parseFloat(m[4]) / 100 : parseFloat(m[4])
    return {
      r: Math.max(0, Math.min(255, Math.round(+m[1]))),
      g: Math.max(0, Math.min(255, Math.round(+m[2]))),
      b: Math.max(0, Math.min(255, Math.round(+m[3]))),
      a: Math.max(0, Math.min(1, a))
    }
  }
  m = s.match(/^hsla?\(\s*(-?[0-9.]+)(?:deg)?\s*[, ]\s*([0-9.]+)%\s*[, ]\s*([0-9.]+)%(?:\s*[,/]\s*([0-9.]+%?))?\s*\)$/i)
  if (m) {
    const { r, g, b } = hslToRgb(+m[1], +m[2], +m[3])
    let a = 1
    if (m[4] !== undefined) a = m[4].endsWith('%') ? parseFloat(m[4]) / 100 : parseFloat(m[4])
    return { r, g, b, a: Math.max(0, Math.min(1, a)) }
  }
  throw new Error('无法识别颜色值，支持 #RGB / #RRGGBB / rgb() / hsl()')
}

export function colorToText(c) {
  const hex = rgbToHex(c.r, c.g, c.b)
  const hsl = rgbToHsl(c.r, c.g, c.b)
  const alpha = c.a !== undefined && c.a < 1 ? ` / ${+c.a.toFixed(2)}` : ''
  return {
    hex,
    hexUpper: hex.toUpperCase(),
    rgb: c.a !== undefined && c.a < 1 ? `rgba(${c.r}, ${c.g}, ${c.b}, ${+c.a.toFixed(2)})` : `rgb(${c.r}, ${c.g}, ${c.b})`,
    hsl: `hsl(${hsl.h}, ${hsl.s}%, ${hsl.l}%${alpha})`,
    h: hsl.h, s: hsl.s, l: hsl.l
  }
}

export function textOnColor(c) {
  const lum = (0.299 * c.r + 0.587 * c.g + 0.114 * c.b) / 255
  return lum > 0.62 ? '#1b1d24' : '#ffffff'
}

// ------------------------------------------------------------------ 时间戳 / 日期

const pad2 = (n) => String(n).padStart(2, '0')

export function formatDateParts(date, utc = false) {
  if (!(date instanceof Date) || Number.isNaN(date.getTime())) throw new Error('无效日期')
  const get = (n) => (utc ? date[`getUTC${n}`]() : date[`get${n}`]())
  const Y = get('FullYear')
  const M = get('Month') + 1
  const D = get('Date')
  const h = get('Hours')
  const m = get('Minutes')
  const s = get('Seconds')
  return {
    year: Y, month: M, day: D, hour: h, minute: m, second: s,
    date: `${Y}-${pad2(M)}-${pad2(D)}`,
    time: `${pad2(h)}:${pad2(m)}:${pad2(s)}`,
    datetime: `${Y}-${pad2(M)}-${pad2(D)} ${pad2(h)}:${pad2(m)}:${pad2(s)}`,
    iso: utc ? date.toISOString() : null
  }
}

export function timestampToDate(ts, unit = 'auto') {
  const raw = String(ts ?? '').trim()
  if (!raw) throw new Error('请输入时间戳')
  if (!/^-?\d+(\.\d+)?$/.test(raw)) throw new Error('时间戳必须是数字')
  const n = Number(raw)
  let ms
  if (unit === 's') ms = n * 1000
  else if (unit === 'ms') ms = n
  else ms = Math.abs(n) >= 1e12 || raw.includes('.') && Math.abs(n) >= 1e9 ? n : n * 1000
  const d = new Date(ms)
  if (Number.isNaN(d.getTime())) throw new Error('时间戳超出可表示范围')
  const local = formatDateParts(d, false)
  const utc = formatDateParts(d, true)
  const diffSec = Math.round((d.getTime() - Date.now()) / 1000)
  return {
    ms,
    local: local.datetime,
    utc: utc.datetime,
    iso: d.toISOString(),
    date: local.date,
    time: local.time,
    weekday: ['周日', '周一', '周二', '周三', '周四', '周五', '周六'][d.getDay()],
    relative: relativeTime(diffSec)
  }
}

function relativeTime(sec) {
  const abs = Math.abs(sec)
  const suffix = sec >= 0 ? '后' : '前'
  if (abs < 5) return '刚刚'
  const units = [[31536000, '年'], [2592000, '月'], [86400, '天'], [3600, '小时'], [60, '分钟'], [1, '秒']]
  for (const [n, label] of units) {
    if (abs >= n) return `${Math.floor(abs / n)} ${label}${suffix}`
  }
  return `${abs} 秒${suffix}`
}

export function dateInputToTimestamp(input) {
  const raw = String(input ?? '').trim()
  if (!raw) throw new Error('请输入日期时间')
  let d
  if (/^\d{13}$/.test(raw)) d = new Date(Number(raw))
  else if (/^\d{10}$/.test(raw)) d = new Date(Number(raw) * 1000)
  else {
    // 把 "2024-01-02 03:04:05" 当作本地时间解析；ISO 带 Z/偏移交给原生解析
    const normalized = raw.replace(/\//g, '-')
    const m = normalized.match(/^(\d{4})-(\d{1,2})-(\d{1,2})(?:[ T](\d{1,2}):(\d{2})(?::(\d{2}))?)?$/)
    if (m) d = new Date(+m[1], +m[2] - 1, +m[3], +(m[4] || 0), +(m[5] || 0), +(m[6] || 0))
    else d = new Date(raw)
  }
  if (Number.isNaN(d.getTime())) throw new Error('无法解析日期时间')
  return {
    seconds: Math.floor(d.getTime() / 1000),
    ms: d.getTime(),
    local: formatDateParts(d, false).datetime,
    utc: formatDateParts(d, true).datetime,
    iso: d.toISOString()
  }
}

// ------------------------------------------------------------------ 进制 / 单元换算

export function radixConvert(value, fromBase, toBase) {
  const from = Math.max(2, Math.min(36, Math.floor(Number(fromBase) || 10)))
  const to = Math.max(2, Math.min(36, Math.floor(Number(toBase) || 10)))
  let raw = String(value ?? '').trim().replace(/[_\s]/g, '').toLowerCase()
  if (!raw) throw new Error('请输入数值')
  let sign = ''
  if (raw.startsWith('-')) { sign = '-'; raw = raw.slice(1) }
  else if (raw.startsWith('+')) raw = raw.slice(1)
  raw = raw.replace(/^0[xbo]/, '')
  if (!raw) throw new Error('请输入数值')
  const digits = '0123456789abcdefghijklmnopqrstuvwxyz'
  let n = 0n
  const big = BigInt(from)
  for (const ch of raw) {
    const d = digits.indexOf(ch)
    if (d < 0 || d >= from) throw new Error(`数字 ${ch} 不属于 ${from} 进制`)
    n = n * big + BigInt(d)
  }
  let out = n.toString(to).toUpperCase()
  if (sign && n !== 0n) out = sign + out
  return out
}

export function bytesUnitConvert(value, fromUnit) {
  const n = Number(value)
  if (!Number.isFinite(n)) throw new Error('请输入有效数字')
  const mult = { B: 1, KB: 1024, MB: 1024 ** 2, GB: 1024 ** 3, TB: 1024 ** 4, PB: 1024 ** 5 }
  const f = mult[fromUnit] || 1
  const bytes = n * f
  const fmt = (v) => {
    if (v === 0) return '0'
    const s = Math.abs(v) >= 1e15 || Math.abs(v) < 1e-9 ? v.toExponential(6) : Number(v.toPrecision(10)).toString()
    return s
  }
  return {
    B: fmt(bytes),
    KB: fmt(bytes / mult.KB),
    MB: fmt(bytes / mult.MB),
    GB: fmt(bytes / mult.GB),
    TB: fmt(bytes / mult.TB),
    PB: fmt(bytes / mult.PB),
    bit: fmt(bytes * 8)
  }
}

// ------------------------------------------------------------------ 文本统计 / 对比 / 行处理 / 命名

export function textStats(text) {
  const s = String(text ?? '')
  const chars = [...s].length
  const noSpace = s.replace(/\s/g, '').length
  const lines = s ? s.split(/\r?\n/).length : 0
  const nonEmptyLines = s ? s.split(/\r?\n/).filter((l) => l.trim()).length : 0
  const chinese = (s.match(/[\u3400-\u9fff\uf900-\ufaff]/g) || []).length
  const letters = (s.match(/[A-Za-z]/g) || []).length
  const digits = (s.match(/[0-9]/g) || []).length
  const spaces = (s.match(/[ \t\u3000]/g) || []).length
  const punctuation = (s.match(/[!-\/:-@\[-`{-~\u3000-\u303f\uff00-\uffef]/g) || []).length
  const words = (s.trim().match(/[A-Za-z0-9_]+|[\u3400-\u9fff]/g) || []).length
  return {
    chars, noSpace, bytes: byteLength(s), lines, nonEmptyLines,
    chinese, letters, digits, spaces, punctuation, words
  }
}

/** 按行 LCS 对比，返回 [{ type: 'same'|'add'|'del', a, b, text }] */
export function diffLines(aText, bText) {
  const a = String(aText ?? '').replace(/\r\n/g, '\n').split('\n')
  const b = String(bText ?? '').replace(/\r\n/g, '\n').split('\n')
  if (aText === '' && bText === '') return []
  if (a.length > 2000 || b.length > 2000) throw new Error('文本行数过多（单侧上限 2000 行），请分段对比')
  const n = a.length, m = b.length
  const dp = new Uint32Array((n + 1) * (m + 1))
  const W = m + 1
  for (let i = n - 1; i >= 0; i--) {
    for (let j = m - 1; j >= 0; j--) {
      dp[i * W + j] = a[i] === b[j] ? dp[(i + 1) * W + j + 1] + 1 : Math.max(dp[(i + 1) * W + j], dp[i * W + j + 1])
    }
  }
  const ops = []
  let i = 0, j = 0
  while (i < n && j < m) {
    if (a[i] === b[j]) { ops.push({ type: 'same', a: i + 1, b: j + 1, text: a[i] }); i++; j++ }
    else if (dp[(i + 1) * W + j] >= dp[i * W + j + 1]) { ops.push({ type: 'del', a: i + 1, b: null, text: a[i] }); i++ }
    else { ops.push({ type: 'add', a: null, b: j + 1, text: b[j] }); j++ }
  }
  while (i < n) { ops.push({ type: 'del', a: i + 1, b: null, text: a[i] }); i++ }
  while (j < m) { ops.push({ type: 'add', a: null, b: j + 1, text: b[j] }); j++ }
  return ops
}

export function transformLines(text, opts = {}) {
  let lines = String(text ?? '').replace(/\r\n/g, '\n').split('\n')
  if (opts.trim) lines = lines.map((l) => l.trim())
  if (opts.removeEmpty) lines = lines.filter((l) => l.trim() !== '')
  if (opts.dedupe) {
    const seen = new Set()
    lines = lines.filter((l) => {
      const key = opts.caseInsensitive ? l.toLowerCase() : l
      if (seen.has(key)) return false
      seen.add(key)
      return true
    })
  }
  if (opts.sort === 'asc') lines.sort((x, y) => x.localeCompare(y, undefined, { numeric: true }))
  else if (opts.sort === 'desc') lines.sort((x, y) => y.localeCompare(x, undefined, { numeric: true }))
  else if (opts.sort === 'length') lines.sort((x, y) => x.length - y.length || x.localeCompare(y))
  else if (opts.reverse) lines.reverse()
  return lines.join('\n')
}

export const CASE_MODES = ['upper', 'lower', 'title', 'sentence', 'toggle']

export function convertCase(text, mode) {
  const s = String(text ?? '')
  if (mode === 'upper') return s.toUpperCase()
  if (mode === 'lower') return s.toLowerCase()
  if (mode === 'title') return s.replace(/\b([a-zA-Z])([a-zA-Z]*)/g, (_, a, b) => a.toUpperCase() + b.toLowerCase())
  if (mode === 'sentence') return s.replace(/(^|[.!?。！？]\s*)([a-zA-Z])/g, (_, pre, ch) => pre + ch.toUpperCase())
  if (mode === 'toggle') return [...s].map((ch) => (ch === ch.toUpperCase() ? ch.toLowerCase() : ch.toUpperCase())).join('')
  return s
}

function splitWords(input) {
  return String(input ?? '')
    .replace(/([a-z0-9])([A-Z])/g, '$1 $2')
    .replace(/([A-Z]+)([A-Z][a-z])/g, '$1 $2')
    .split(/[^A-Za-z0-9\u4e00-\u9fff]+/)
    .filter(Boolean)
    .map((w) => w.toLowerCase())
}

export function convertNaming(input, target) {
  const words = splitWords(input)
  if (!words.length) return ''
  const cap = (w) => w.charAt(0).toUpperCase() + w.slice(1)
  switch (target) {
    case 'camel': return words[0] + words.slice(1).map(cap).join('')
    case 'pascal': return words.map(cap).join('')
    case 'snake': return words.join('_')
    case 'constant': return words.join('_').toUpperCase()
    case 'kebab': return words.join('-')
    case 'dot': return words.join('.')
    case 'path': return words.join('/')
    case 'space': return words.join(' ')
    default: throw new Error(`不支持的命名风格：${target}`)
  }
}

export const NAMING_STYLES = ['camel', 'pascal', 'snake', 'constant', 'kebab', 'dot', 'path', 'space']

// ------------------------------------------------------------------ Cron（5 段标准表达式）

const CRON_MONTHS = ['JAN', 'FEB', 'MAR', 'APR', 'MAY', 'JUN', 'JUL', 'AUG', 'SEP', 'OCT', 'NOV', 'DEC']
const CRON_DAYS = ['SUN', 'MON', 'TUE', 'WED', 'THU', 'FRI', 'SAT']

function parseCronField(raw, min, max, names = null) {
  const s = String(raw ?? '').trim().toUpperCase()
  if (!s) throw new Error('字段为空')
  if (s === '?' || s === '*') return new Set(Array.from({ length: max - min + 1 }, (_, i) => min + i))
  const values = []
  const normVal = (tok) => {
    let t = tok.trim()
    if (names && names.includes(t)) return names.indexOf(t) + (names === CRON_DAYS ? 0 : 1)
    if (!/^\d+$/.test(t)) throw new Error(`无法识别的值：${tok}`)
    const n = Number(t)
    const lo = names === CRON_DAYS ? 0 : min
    if (n < lo || n > max) throw new Error(`取值超出范围（${lo}-${max}）：${tok}`)
    return n
  }
  for (const part of s.split(',')) {
    const p = part.trim()
    if (!p) throw new Error('存在空项')
    const [rangePart, stepPart] = p.split('/')
    const step = stepPart === undefined ? 1 : Number(stepPart)
    if (!Number.isInteger(step) || step <= 0) throw new Error(`步长无效：${p}`)
    let start, end
    if (rangePart === '*') { start = names === CRON_DAYS ? 0 : min; end = max }
    else if (rangePart.includes('-')) {
      const [x, y] = rangePart.split('-')
      start = normVal(x); end = normVal(y)
      if (end < start) throw new Error(`范围起点大于终点：${p}`)
    } else {
      start = normVal(rangePart)
      end = stepPart === undefined ? start : max
    }
    for (let v = start; v <= end; v += step) values.push(v)
  }
  if (!values.length) throw new Error('无有效取值')
  return new Set(values)
}

export function parseCron(expr) {
  const parts = String(expr ?? '').trim().split(/\s+/)
  if (parts.length !== 5) throw new Error('Cron 表达式需要 5 段：分 时 日 月 周')
  const [minStr, hourStr, domStr, monStr, dowStr] = parts
  const minute = parseCronField(minStr, 0, 59)
  const hour = parseCronField(hourStr, 0, 23)
  const dom = parseCronField(domStr, 1, 31)
  const month = parseCronField(monStr, 1, 12, CRON_MONTHS)
  const dowRaw = parseCronField(dowStr, 0, 7, CRON_DAYS)
  const dow = new Set([...dowRaw].map((d) => (d === 7 ? 0 : d)))
  // 问号语义：DOM 或 DOW 任一为 ? 时另一位生效；都为 * 时每天
  const domWildcard = domStr === '*' || domStr === '?'
  const dowWildcard = dowStr === '*' || dowStr === '?'
  return {
    expr: parts.join(' '), minute, hour, dom, month, dow,
    domWildcard, dowWildcard,
    domValues: [...dom].sort((a, b) => a - b),
    dowValues: [...dow].sort((a, b) => a - b)
  }
}

function cronDayMatches(c, d) {
  if (c.domWildcard && c.dowWildcard) return true
  if (c.domWildcard) return c.dow.has(d.getDay())
  if (c.dowWildcard) return c.dom.has(d.getDate())
  // 标准 cron：日和周同时受限时任一匹配即可
  return c.dom.has(d.getDate()) || c.dow.has(d.getDay())
}

export function nextCronRuns(expr, count = 5, from = new Date()) {
  const c = parseCron(expr)
  const n = Math.max(1, Math.min(50, Math.floor(Number(count) || 5)))
  const out = []
  const d = new Date(from.getTime())
  d.setSeconds(0, 0)
  d.setMinutes(d.getMinutes() + 1)
  const limit = from.getTime() + 366 * 24 * 3600 * 1000 * 5
  while (out.length < n && d.getTime() <= limit) {
    if (!c.month.has(d.getMonth() + 1)) {
      d.setMonth(d.getMonth() + 1, 1)
      d.setHours(0, 0, 0, 0)
      continue
    }
    if (!cronDayMatches(c, d)) {
      d.setDate(d.getDate() + 1)
      d.setHours(0, 0, 0, 0)
      continue
    }
    if (!c.hour.has(d.getHours())) {
      d.setHours(d.getHours() + 1, 0, 0, 0)
      continue
    }
    if (!c.minute.has(d.getMinutes())) {
      d.setMinutes(d.getMinutes() + 1, 0, 0)
      continue
    }
    out.push(new Date(d.getTime()))
    d.setMinutes(d.getMinutes() + 1, 0, 0)
  }
  return out
}

// ------------------------------------------------------------------ IPv4 子网

export function ipv4ToInt(ip) {
  const parts = String(ip ?? '').trim().split('.')
  if (parts.length !== 4) throw new Error('IPv4 地址格式不正确')
  let n = 0
  for (const p of parts) {
    if (!/^\d{1,3}$/.test(p)) throw new Error('IPv4 地址格式不正确')
    const v = Number(p)
    if (v < 0 || v > 255) throw new Error('IPv4 每段取值 0-255')
    n = (n << 8) | v
  }
  return n >>> 0
}

export function intToIpv4(n) {
  const v = Number(n) >>> 0
  return `${(v >>> 24) & 255}.${(v >>> 16) & 255}.${(v >>> 8) & 255}.${v & 255}`
}

export function ipv4Subnet(ip, prefixOrMask) {
  const ipInt = ipv4ToInt(ip)
  let prefix
  const raw = String(prefixOrMask ?? '').trim().replace(/^\//, '')
  if (/^\d{1,2}$/.test(raw)) prefix = Number(raw)
  else if (/^\d+\.\d+\.\d+\.\d+$/.test(raw)) {
    const mask = ipv4ToInt(raw)
    const bits = mask.toString(2).padStart(32, '0')
    if (!/^1*0*$/.test(bits)) throw new Error('子网掩码不连续')
    prefix = bits.replace(/0/g, '').length
  } else throw new Error('请输入子网前缀（0-32）或点分十进制掩码')
  if (prefix < 0 || prefix > 32) throw new Error('子网前缀应在 0-32 之间')
  const mask = prefix === 0 ? 0 : (0xffffffff << (32 - prefix)) >>> 0
  const network = (ipInt & mask) >>> 0
  const broadcast = (network | (~mask >>> 0)) >>> 0
  const size = 2 ** (32 - prefix)
  const total = size
  let usableFirst = network
  let usableLast = broadcast
  let usableCount = total
  if (prefix <= 30) {
    usableFirst = (network + 1) >>> 0
    usableLast = (broadcast - 1) >>> 0
    usableCount = total - 2
  } else if (prefix === 31) {
    usableCount = 2
  } else if (prefix === 32) {
    usableCount = 1
  }
  const binary = (v) => intToIpv4(v).split('.').map((p) => Number(p).toString(2).padStart(8, '0')).join('.')
  const ipClass = (() => {
    const first = (ipInt >>> 24) & 255
    if (first < 128) return 'A'
    if (first < 192) return 'B'
    if (first < 224) return 'C'
    if (first < 240) return 'D'
    return 'E'
  })()
  return {
    cidr: `${intToIpv4(network)}/${prefix}`,
    network: intToIpv4(network),
    broadcast: intToIpv4(broadcast),
    netmask: intToIpv4(mask),
    wildcard: intToIpv4(~mask >>> 0),
    first: intToIpv4(usableFirst),
    last: intToIpv4(usableLast),
    usable: usableCount,
    total,
    prefix,
    binary: binary(ipInt),
    ipClass,
    isPrivate: ipInt >= ipv4ToInt('10.0.0.0') && ipInt <= ipv4ToInt('10.255.255.255') ||
      ipInt >= ipv4ToInt('172.16.0.0') && ipInt <= ipv4ToInt('172.31.255.255') ||
      ipInt >= ipv4ToInt('192.168.0.0') && ipInt <= ipv4ToInt('192.168.255.255')
  }
}

// ------------------------------------------------------------------ URL 解析

export function parseUrlInfo(input) {
  const raw = String(input ?? '').trim()
  if (!raw) throw new Error('请输入 URL')
  let candidate = raw
  if (!/^[a-zA-Z][a-zA-Z0-9+.-]*:\/\//.test(candidate)) candidate = 'http://' + candidate
  let u
  try { u = new URL(candidate) } catch { throw new Error('URL 格式不正确') }
  const params = []
  u.searchParams.forEach((value, key) => params.push({ key, value }))
  const decode = (v) => { try { return decodeURIComponent(v) } catch { return v } }
  return {
    protocol: u.protocol.replace(/:$/, ''),
    host: u.host,
    hostname: u.hostname,
    port: u.port || '',
    pathname: u.pathname,
    search: u.search,
    hash: u.hash,
    origin: u.origin,
    username: decode(u.username || ''),
    password: decode(u.password || ''),
    params,
    normalized: (u.protocol === 'http:' || u.protocol === 'https:' || /:\/\//.test(raw)) ? u.toString() : candidate
  }
}
