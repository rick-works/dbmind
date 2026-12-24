// 常用工具目录：左侧菜单树按分类渲染，右侧按 comp 选择对应工作面板。
import {
  Document, Lock, EditPen, Refresh, Connection, Grid,
  MagicStick, Search, Timer, Compass, Tools, Key, Brush,
  Coin, Link, Monitor, Calendar, DataAnalysis, List, Filter,
  Operation, Tickets, SetUp, Picture, Promotion, Sort, Switch, Edit, Postcard
} from '@element-plus/icons-vue'
import { locale } from '../../utils/i18n'

export const TOOL_CATEGORIES = [
  { id: 'json', icon: Document, name: ['JSON 工具', 'JSON Tools'] },
  { id: 'enc', icon: Lock, name: ['编码 / 加密', 'Encoding & Crypto'] },
  { id: 'fmt', icon: EditPen, name: ['格式化 / 文本', 'Format & Text'] },
  { id: 'conv', icon: Refresh, name: ['转换工具', 'Converters'] },
  { id: 'net', icon: Connection, name: ['网络 / 开发', 'Network & Dev'] }
]

export const TOOLS = [
  // ---------------- JSON 工具
  {
    id: 'json-format', cat: 'json', icon: Document, comp: 'transform',
    name: ['JSON 格式化 / 校验', 'JSON Format & Validate'],
    desc: ['格式化、压缩并校验 JSON，语法错误时定位到行列', 'Format, minify and validate JSON with line/column hints']
  },
  {
    id: 'json-escape', cat: 'json', icon: Switch, comp: 'transform',
    name: ['JSON 转义 / 去转义', 'JSON Escape / Unescape'],
    desc: ['在原始 JSON 文本与带反斜杠的转义字符串之间转换', 'Convert between raw JSON text and escaped string literals']
  },
  {
    id: 'json-sort', cat: 'json', icon: Sort, comp: 'transform',
    name: ['JSON 键排序', 'JSON Key Sort'],
    desc: ['递归按字典序重排对象键（数组顺序不变）', 'Recursively sort object keys alphabetically (arrays keep order)']
  },
  {
    id: 'json-merge', cat: 'json', icon: Operation, comp: 'json-merge',
    name: ['JSON 合并', 'JSON Merge'],
    desc: ['深度合并两个 JSON 对象，支持数组覆盖或拼接', 'Deep-merge two JSON objects with replace or concat arrays']
  },
  {
    id: 'json-yaml', cat: 'json', icon: Tickets, comp: 'transform',
    name: ['JSON ↔ YAML', 'JSON ↔ YAML'],
    desc: ['JSON 与 YAML 相互转换', 'Convert between JSON and YAML']
  },
  {
    id: 'json-xml', cat: 'json', icon: Grid, comp: 'transform',
    name: ['JSON ↔ XML', 'JSON ↔ XML'],
    desc: ['JSON 与 XML 相互转换，支持属性与文本节点', 'Convert between JSON and XML with attributes and text']
  },
  {
    id: 'json-csv', cat: 'json', icon: List, comp: 'transform',
    name: ['JSON ↔ CSV', 'JSON ↔ CSV'],
    desc: ['对象数组与 CSV 表格相互转换', 'Convert between JSON object arrays and CSV tables']
  },
  {
    id: 'json-query', cat: 'json', icon: Link, comp: 'transform',
    name: ['JSON ↔ URL 参数', 'JSON ↔ Query String'],
    desc: ['JSON 对象与 URL 查询串相互转换', 'Convert between JSON objects and URL query strings']
  },
  {
    id: 'json-schema', cat: 'json', icon: DataAnalysis, comp: 'transform',
    name: ['JSON 转 JSON Schema', 'JSON to JSON Schema'],
    desc: ['根据示例 JSON 推断 JSON Schema（draft-07）', 'Infer a JSON Schema (draft-07) from sample JSON']
  },
  {
    id: 'json-code', cat: 'json', icon: MagicStick, comp: 'transform',
    name: ['JSON 转实体类', 'JSON to Entity Classes'],
    desc: ['生成 TypeScript / Java / Go / C# / Python / Rust / Kotlin / Swift 代码', 'Generate TypeScript, Java, Go, C#, Python, Rust, Kotlin or Swift code']
  },
  {
    id: 'json-jwt', cat: 'json', icon: Key, comp: 'jwt',
    name: ['JWT 解析 / 生成', 'JWT Decode / Sign'],
    desc: ['解码 JWT Header 与 Payload，或用密钥签发 HMAC Token', 'Decode JWT header/payload or sign an HMAC token']
  },

  // ---------------- 编码 / 加密
  {
    id: 'enc-base64', cat: 'enc', icon: Lock, comp: 'transform',
    name: ['Base64 编解码', 'Base64 Encode / Decode'],
    desc: ['UTF-8 文本 Base64 编解码，支持 URL 安全变体', 'UTF-8 Base64 encode/decode with optional URL-safe alphabet']
  },
  {
    id: 'enc-base32', cat: 'enc', icon: Lock, comp: 'transform',
    name: ['Base32 编解码', 'Base32 Encode / Decode'],
    desc: ['RFC 4648 Base32 文本编码与解码', 'RFC 4648 Base32 encode and decode']
  },
  {
    id: 'enc-base58', cat: 'enc', icon: Lock, comp: 'transform',
    name: ['Base58 编解码', 'Base58 Encode / Decode'],
    desc: ['比特币字母表 Base58 编码与解码', 'Base58 encode/decode with the Bitcoin alphabet']
  },
  {
    id: 'enc-url', cat: 'enc', icon: Link, comp: 'transform',
    name: ['URL 编解码', 'URL Encode / Decode'],
    desc: ['encodeURIComponent 或整段 URL 编码解码', 'Encode/decode a component or a whole URL']
  },
  {
    id: 'enc-unicode', cat: 'enc', icon: Edit, comp: 'transform',
    name: ['Unicode 中文互转', 'Unicode Escape / Chinese'],
    desc: ['中文与 \\uXXXX 转义序列相互转换', 'Convert between Chinese text and \\uXXXX escapes']
  },
  {
    id: 'enc-escape', cat: 'enc', icon: Edit, comp: 'transform',
    name: ['Escape 编解码', 'Escape / Unescape'],
    desc: ['JavaScript escape() / unescape() 风格编码解码', 'JavaScript escape() / unescape() style encoding']
  },
  {
    id: 'enc-html', cat: 'enc', icon: Document, comp: 'transform',
    name: ['HTML 实体编解码', 'HTML Entities'],
    desc: ['&lt; &gt; &amp; 等 HTML 实体与文本互转', 'Encode/decode HTML entities like &lt; &gt; &amp;']
  },
  {
    id: 'enc-morse', cat: 'enc', icon: Promotion, comp: 'transform',
    name: ['摩斯电码', 'Morse Code'],
    desc: ['文本与摩斯电码相互转换', 'Convert text to and from Morse code']
  },
  {
    id: 'enc-hash', cat: 'enc', icon: Key, comp: 'transform',
    name: ['哈希计算', 'Hash Digest'],
    desc: ['计算 MD5 / SHA-1 / SHA-256 / SHA-512 / CRC32', 'Compute MD5, SHA-1, SHA-256, SHA-512 or CRC32']
  },
  {
    id: 'enc-aes', cat: 'enc', icon: Lock, comp: 'aes',
    name: ['AES 加解密', 'AES Encrypt / Decrypt'],
    desc: ['基于口令的 AES-256-GCM 本地加解密', 'Passphrase-based AES-256-GCM encryption/decryption']
  },
  {
    id: 'enc-random', cat: 'enc', icon: SetUp, comp: 'random',
    name: ['随机生成', 'Random Generator'],
    desc: ['批量生成 UUID v4、强密码、随机字符串或整数', 'Generate UUID v4, strong passwords, random strings or integers']
  },

  // ---------------- 格式化 / 文本
  {
    id: 'fmt-sql', cat: 'fmt', icon: EditPen, comp: 'transform',
    name: ['SQL 格式化', 'SQL Formatter'],
    desc: ['按标准 SQL / MySQL / PostgreSQL 等方言格式化 SQL', 'Format SQL with Standard, MySQL, PostgreSQL and more dialects']
  },
  {
    id: 'fmt-xml', cat: 'fmt', icon: Grid, comp: 'transform',
    name: ['XML 格式化 / 压缩', 'XML Format / Minify'],
    desc: ['XML / HTML 标签缩进美化或压缩', 'Pretty-print or minify XML']
  },
  {
    id: 'fmt-css', cat: 'fmt', icon: Brush, comp: 'transform',
    name: ['CSS 格式化 / 压缩', 'CSS Format / Minify'],
    desc: ['CSS 样式表格式化与压缩', 'Format or minify CSS stylesheets']
  },
  {
    id: 'fmt-html', cat: 'fmt', icon: Edit, comp: 'transform',
    name: ['HTML 格式化 / 压缩', 'HTML Format / Minify'],
    desc: ['HTML 缩进美化与压缩，保留 script/style 原内容', 'Pretty-print or minify HTML while preserving script/style']
  },
  {
    id: 'fmt-cookie', cat: 'fmt', icon: Postcard, comp: 'parse-table',
    name: ['Cookie 解析', 'Cookie Parser'],
    desc: ['把 Cookie 字符串拆成键值表格并自动 URL 解码', 'Parse a Cookie string into a decoded key/value table']
  },
  {
    id: 'fmt-headers', cat: 'fmt', icon: Tickets, comp: 'parse-table',
    name: ['HTTP Header 解析', 'HTTP Header Parser'],
    desc: ['解析原始请求/响应头为表格', 'Parse raw HTTP request/response headers into a table']
  },
  {
    id: 'fmt-query', cat: 'fmt', icon: Filter, comp: 'parse-table',
    name: ['URL 参数解析', 'Query String Parser'],
    desc: ['把查询字符串拆成参数表格', 'Parse a query string into a parameter table']
  },
  {
    id: 'fmt-text', cat: 'fmt', icon: DataAnalysis, comp: 'text-stats',
    name: ['文本统计', 'Text Statistics'],
    desc: ['统计字符、字节、词数、行数、中英文与标点', 'Count characters, bytes, words, lines and more']
  },
  {
    id: 'fmt-diff', cat: 'fmt', icon: Switch, comp: 'diff',
    name: ['文本对比', 'Text Diff'],
    desc: ['按行对比两段文本并高亮增删', 'Compare two texts line by line with highlights']
  },
  {
    id: 'fmt-lines', cat: 'fmt', icon: List, comp: 'transform',
    name: ['行处理', 'Line Tools'],
    desc: ['去重、去空行、去首尾空白、排序、反转行序', 'Deduplicate, trim, remove empty lines, sort or reverse']
  },
  {
    id: 'fmt-naming', cat: 'fmt', icon: Edit, comp: 'transform',
    name: ['变量命名转换', 'Naming Convention'],
    desc: ['camelCase / PascalCase / snake_case / kebab-case 等互转', 'Convert camelCase, PascalCase, snake_case, kebab-case and more']
  },

  // ---------------- 转换工具
  {
    id: 'conv-timestamp', cat: 'conv', icon: Timer, comp: 'timestamp',
    name: ['时间戳转换', 'Timestamp Converter'],
    desc: ['秒/毫秒时间戳与日期时间互转，实时显示当前时间戳', 'Convert Unix seconds/milliseconds and date strings']
  },
  {
    id: 'conv-radix', cat: 'conv', icon: Coin, comp: 'radix',
    name: ['进制转换', 'Base Converter'],
    desc: ['2-36 进制任意互转，支持大整数', 'Convert numbers between bases 2-36 with BigInt precision']
  },
  {
    id: 'conv-hex', cat: 'conv', icon: Switch, comp: 'transform',
    name: ['十六进制 / 文本互转', 'Hex / Text Converter'],
    desc: ['文本与十六进制字节串互转', 'Convert between text and hex byte strings']
  },
  {
    id: 'conv-case', cat: 'conv', icon: Edit, comp: 'transform',
    name: ['字母大小写转换', 'Case Converter'],
    desc: ['大写、小写、标题格式、句首大写与反转', 'Upper, lower, title, sentence and toggle case']
  },
  {
    id: 'conv-color', cat: 'conv', icon: Brush, comp: 'color',
    name: ['颜色转换', 'Color Converter'],
    desc: ['HEX / RGB / HSL 相互转换并提供取色预览', 'Convert HEX, RGB and HSL with live preview']
  },
  {
    id: 'conv-bytes', cat: 'conv', icon: Coin, comp: 'unit',
    name: ['字节单位换算', 'Byte Unit Converter'],
    desc: ['B / KB / MB / GB / TB / PB 与比特换算', 'Convert B, KB, MB, GB, TB, PB and bits']
  },
  {
    id: 'conv-px', cat: 'conv', icon: Grid, comp: 'unit',
    name: ['px / rem / em 换算', 'px / rem / em Converter'],
    desc: ['按根字号在 px 与 rem/em 之间换算', 'Convert px to rem/em using a base font size']
  },

  // ---------------- 网络 / 开发
  {
    id: 'net-url', cat: 'net', icon: Link, comp: 'url-parse',
    name: ['URL 解析', 'URL Parser'],
    desc: ['拆分协议、主机、端口、路径、查询参数与锚点', 'Inspect protocol, host, port, path, query and hash']
  },
  {
    id: 'net-regex', cat: 'net', icon: Search, comp: 'regex',
    name: ['正则表达式测试', 'Regex Tester'],
    desc: ['实时匹配、高亮结果并列出捕获组', 'Live matching with highlights and capture groups']
  },
  {
    id: 'net-cron', cat: 'net', icon: Calendar, comp: 'cron',
    name: ['Cron 表达式', 'Cron Expression'],
    desc: ['校验 Cron 表达式并计算接下来几次执行时间', 'Validate cron expressions and preview next run times']
  },
  {
    id: 'net-ipv4', cat: 'net', icon: Compass, comp: 'ipv4',
    name: ['IPv4 子网计算', 'IPv4 Subnet Calculator'],
    desc: ['计算网络地址、广播地址、掩码与可用主机范围', 'Compute network, broadcast, mask and usable host range']
  },
  {
    id: 'net-qr', cat: 'net', icon: Picture, comp: 'qr',
    name: ['二维码生成 / 解析', 'QR Code Generate / Decode'],
    desc: ['生成并下载二维码，或上传图片识别二维码内容', 'Generate/download QR codes or decode one from an image']
  },
  {
    id: 'net-ua', cat: 'net', icon: Monitor, comp: 'reference',
    name: ['常用 User-Agent', 'Common User-Agents'],
    desc: ['常见浏览器与设备 UA 速查、一键复制', 'Common browser/device User-Agents with one-click copy']
  },
  {
    id: 'net-status', cat: 'net', icon: Tools, comp: 'reference',
    name: ['HTTP 状态码查询', 'HTTP Status Codes'],
    desc: ['常见 HTTP 状态码含义与分类搜索', 'Search HTTP status codes and meanings']
  }
]

export const TOOL_BY_ID = Object.fromEntries(TOOLS.map((t) => [t.id, t]))
export const loc = (pair) => {
  const arr = Array.isArray(pair) ? pair : [pair, pair]
  return locale.value === 'en-US' ? arr[1] : arr[0]
}
