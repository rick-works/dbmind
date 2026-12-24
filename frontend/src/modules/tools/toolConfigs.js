// TransformTool 的配置表：左侧输入 → 右侧输出 + 少量选项控件。
import { format as formatSql } from 'sql-formatter'
import {
  base64Encode, base64Decode, base32Encode, base32Decode, base58Encode, base58Decode,
  urlEncode, urlDecode, stringToUnicode, unicodeToString, escapeJs, unescapeJs,
  escapeHtml, unescapeHtml, morseEncode, morseDecode, hashText,
  textToHex, hexToText, convertCase, transformLines, convertNaming, NAMING_STYLES
} from './toolUtils.js'
import {
  formatJsonText, escapeJsonText, unescapeJsonText, jsonToYaml, yamlToJson,
  jsonToXml, xmlToJson, jsonToCsv, csvToJson, jsonToQuery, queryToJson,
  jsonToSchema, jsonToCode, parseJsonStrict, sortJsonKeys
} from './toolJson.js'
import { formatXml, minifyXml, formatCss, minifyCss, formatHtml, minifyHtml } from './toolFormat.js'

const DIR = (a, b, labelA = 'tools.encode', labelB = 'tools.decode') => ({
  key: 'mode', type: 'select', labelKey: 'tools.direction', default: a,
  options: [{ value: a, labelKey: labelA }, { value: b, labelKey: labelB }]
})

export const TRANSFORM_CONFIGS = {
  'json-format': {
    sample: `{\n  "name": "DBMind",\n  "version": "2.5.0",\n  "features": ["SQL", "API Test"],\n  "enabled": true,\n  "meta": { "stars": 1024, "tags": null }\n}`,
    controls: [
      { key: 'mode', type: 'select', labelKey: 'tools.mode', default: 'format', options: [{ value: 'format', labelKey: 'tools.format' }, { value: 'minify', labelKey: 'tools.minify' }] },
      { key: 'indent', type: 'select', labelKey: 'tools.indent', default: '2', options: [{ value: '2', labelKey: 'tools.jsonIndent2' }, { value: '4', labelKey: 'tools.jsonIndent4' }, { value: 'tab', labelKey: 'tools.jsonIndentTab' }] },
      { key: 'sortKeys', type: 'checkbox', labelKey: 'tools.sortKeys', default: false }
    ],
    transform: (text, o) => formatJsonText(text, { minify: o.mode === 'minify', indent: o.indent, sort: o.sortKeys })
  },
  'json-escape': {
    sample: (o) => (o.mode === 'unescape'
      ? escapeJsonText('{"name":"张三","tags":["a","b"],"ok":true}')
      : '{"name":"张三","tags":["a","b"],"ok":true}'),
    controls: [DIR('escape', 'unescape', 'tools.opt.escape', 'tools.opt.unescape')],
    transform: (text, o) => (o.mode === 'unescape' ? unescapeJsonText(text) : escapeJsonText(text))
  },
  'json-sort': {
    sample: '{"z":1,"a":{"y":2,"x":3},"m":[{"b":1,"a":2}]}',
    controls: [
      { key: 'mode', type: 'select', labelKey: 'tools.mode', default: 'asc', options: [{ value: 'asc', labelKey: 'tools.asc' }, { value: 'desc', labelKey: 'tools.desc' }] }
    ],
    transform: (text, o) => JSON.stringify(sortJsonKeys(parseJsonStrict(text), o.mode === 'desc'), null, 2)
  },
  'json-yaml': {
    sample: (o) => (o.mode === 'yamlToJson' ? 'name: DBMind\nversion: 2.5.0\nfeatures:\n  - SQL\n  - API Test\nenabled: true' : '{\n  "name": "DBMind",\n  "version": "2.5.0",\n  "features": ["SQL", "API Test"],\n  "enabled": true\n}'),
    controls: [
      { key: 'mode', type: 'select', labelKey: 'tools.direction', default: 'jsonToYaml', options: [{ value: 'jsonToYaml', labelKey: 'tools.opt.jsonToYaml' }, { value: 'yamlToJson', labelKey: 'tools.opt.yamlToJson' }] }
    ],
    transform: (text, o) => (o.mode === 'yamlToJson' ? yamlToJson(text) : jsonToYaml(text))
  },
  'json-xml': {
    sample: (o) => (o.mode === 'xmlToJson' ? '<root><name>DBMind</name><tags><tag>SQL</tag><tag>API Test</tag></tags></root>' : '{\n  "root": {\n    "name": "DBMind",\n    "tags": { "tag": ["SQL", "API Test"] }\n  }\n}'),
    controls: [
      { key: 'mode', type: 'select', labelKey: 'tools.direction', default: 'jsonToXml', options: [{ value: 'jsonToXml', labelKey: 'tools.opt.jsonToXml' }, { value: 'xmlToJson', labelKey: 'tools.opt.xmlToJson' }] },
      { key: 'rootName', type: 'text', labelKey: 'tools.rootTag', default: 'root' }
    ],
    transform: (text, o) => (o.mode === 'xmlToJson' ? xmlToJson(text) : jsonToXml(text, { rootName: o.rootName || 'root' }))
  },
  'json-csv': {
    sample: (o) => (o.mode === 'csvToJson'
      ? 'name,age,city\n张三,20,北京\n李四,31,"上海, 浦东"'
      : '[\n  { "name": "张三", "age": 20, "city": "北京" },\n  { "name": "李四", "age": 31, "city": "上海, 浦东" }\n]'),
    controls: [
      { key: 'mode', type: 'select', labelKey: 'tools.direction', default: 'jsonToCsv', options: [{ value: 'jsonToCsv', labelKey: 'tools.opt.jsonToCsv' }, { value: 'csvToJson', labelKey: 'tools.opt.csvToJson' }] },
      { key: 'delimiter', type: 'select', labelKey: 'tools.delimiter', default: ',', options: [{ value: ',', labelKey: 'tools.comma' }, { value: '\t', labelKey: 'tools.tabDelim' }, { value: ';', labelKey: 'tools.semicolon' }] }
    ],
    transform: (text, o) => (o.mode === 'csvToJson' ? csvToJson(text, o.delimiter || ',') : jsonToCsv(text, o.delimiter || ','))
  },
  'json-query': {
    sample: (o) => (o.mode === 'queryToJson' ? 'name=DBMind&tags=SQL&tags=API&enabled=true' : '{\n  "name": "DBMind",\n  "tags": ["SQL", "API"],\n  "enabled": true\n}'),
    controls: [
      { key: 'mode', type: 'select', labelKey: 'tools.direction', default: 'jsonToQuery', options: [{ value: 'jsonToQuery', labelKey: 'tools.opt.jsonToQuery' }, { value: 'queryToJson', labelKey: 'tools.opt.queryToJson' }] }
    ],
    transform: (text, o) => (o.mode === 'queryToJson' ? queryToJson(text) : jsonToQuery(text))
  },
  'json-schema': {
    sample: '{\n  "id": 1,\n  "name": "张三",\n  "active": true,\n  "tags": ["vip", "dev"],\n  "profile": { "email": "a@b.com", "score": 9.5 }\n}',
    controls: [{ key: 'title', type: 'text', labelKey: 'tools.rootName', default: 'Root' }],
    transform: (text, o) => jsonToSchema(text, o.title || 'Root')
  },
  'json-code': {
    sample: '{\n  "id": 1,\n  "user_name": "张三",\n  "active": true,\n  "items": [\n    { "sku": "A-1", "price": 12.5 }\n  ]\n}',
    controls: [
      {
        key: 'lang', type: 'select', labelKey: 'tools.language', default: 'typescript',
        options: [
          { value: 'typescript', labelKey: 'tools.code.lang.ts' },
          { value: 'java', labelKey: 'tools.code.lang.java' },
          { value: 'go', labelKey: 'tools.code.lang.go' },
          { value: 'csharp', labelKey: 'tools.code.lang.csharp' },
          { value: 'python', labelKey: 'tools.code.lang.python' },
          { value: 'rust', labelKey: 'tools.code.lang.rust' },
          { value: 'kotlin', labelKey: 'tools.code.lang.kotlin' },
          { value: 'swift', labelKey: 'tools.code.lang.swift' }
        ]
      },
      { key: 'rootName', type: 'text', labelKey: 'tools.rootName', default: 'Root' }
    ],
    transform: (text, o) => jsonToCode(text, o.lang || 'typescript', o.rootName || 'Root')
  },

  'enc-base64': {
    sample: (o) => (o.mode === 'decode' ? base64Encode('你好，DBMind！', o.urlSafe) : '你好，DBMind！'),
    controls: [
      DIR('encode', 'decode'),
      { key: 'urlSafe', type: 'checkbox', labelKey: 'tools.urlSafe', default: false }
    ],
    transform: (text, o) => (o.mode === 'decode' ? base64Decode(text, o.urlSafe) : base64Encode(text, o.urlSafe))
  },
  'enc-base32': {
    sample: (o) => (o.mode === 'decode' ? base32Encode('Hello!') : 'Hello!'),
    controls: [DIR('encode', 'decode')],
    transform: (text, o) => (o.mode === 'decode' ? base32Decode(text) : base32Encode(text))
  },
  'enc-base58': {
    sample: (o) => (o.mode === 'decode' ? base58Encode('hello world') : 'hello world'),
    controls: [DIR('encode', 'decode')],
    transform: (text, o) => (o.mode === 'decode' ? base58Decode(text) : base58Encode(text))
  },
  'enc-url': {
    sample: (o) => (o.mode === 'decode' ? 'https://example.com/a%20b?q=%E4%B8%AD%E6%96%87' : 'https://example.com/a b?q=中文'),
    controls: [
      DIR('encode', 'decode'),
      { key: 'whole', type: 'checkbox', labelKey: 'tools.wholeUrl', default: true }
    ],
    transform: (text, o) => {
      try {
        return o.mode === 'decode' ? urlDecode(text, o.whole) : urlEncode(text, o.whole)
      } catch (e) {
        throw new Error('URL 解码失败：' + String(e?.message || e))
      }
    }
  },
  'enc-unicode': {
    sample: (o) => (o.mode === 'decode' ? 'a\\u4e2d\\u6587\\u6d4b\\u8bd5' : 'a中文测试'),
    controls: [
      DIR('encode', 'decode', 'tools.opt.escape', 'tools.opt.unescape'),
      { key: 'allChars', type: 'checkbox', labelKey: 'tools.allChars', default: false }
    ],
    transform: (text, o) => (o.mode === 'decode' ? unicodeToString(text) : stringToUnicode(text, o.allChars))
  },
  'enc-escape': {
    sample: (o) => (o.mode === 'decode' ? '%u4E2D%u6587%20abc%21' : '中文 abc!'),
    controls: [DIR('encode', 'decode', 'tools.opt.escape', 'tools.opt.unescape')],
    transform: (text, o) => (o.mode === 'decode' ? unescapeJs(text) : escapeJs(text))
  },
  'enc-html': {
    sample: (o) => (o.mode === 'decode' ? '&lt;div class=&quot;a&quot;&gt;中文 &amp; A&lt;/div&gt;' : '<div class="a">中文 & A</div>'),
    controls: [DIR('encode', 'decode', 'tools.opt.escape', 'tools.opt.unescape')],
    transform: (text, o) => (o.mode === 'decode' ? unescapeHtml(text) : escapeHtml(text))
  },
  'enc-morse': {
    sample: (o) => (o.mode === 'decode' ? '... --- ... / .... . .-.. .-.. ---' : 'SOS Hello'),
    controls: [DIR('encode', 'decode')],
    transform: (text, o) => (o.mode === 'decode' ? morseDecode(text) : morseEncode(text))
  },
  'enc-hash': {
    sample: 'hello world',
    controls: [
      {
        key: 'algo', type: 'select', labelKey: 'tools.algorithm', default: 'md5',
        options: [
          { value: 'md5', label: 'MD5' }, { value: 'sha1', label: 'SHA-1' }, { value: 'sha256', label: 'SHA-256' },
          { value: 'sha512', label: 'SHA-512' }, { value: 'crc32', label: 'CRC32' }
        ]
      },
      { key: 'upper', type: 'checkbox', labelKey: 'tools.opt.upper', default: false }
    ],
    transform: async (text, o) => {
      const out = await hashText(o.algo || 'md5', text)
      return o.upper ? String(out).toUpperCase() : out
    }
  },

  'fmt-sql': {
    sample: 'select u.id, u.name, count(*) as cnt from users u left join orders o on o.user_id = u.id where u.status = 1 and o.created_at >= \'2026-01-01\' group by u.id, u.name order by cnt desc limit 20;',
    controls: [
      {
        key: 'dialect', type: 'select', labelKey: 'tools.dialect', default: 'sql',
        options: [
          { value: 'sql', label: 'Standard SQL' }, { value: 'mysql', label: 'MySQL' }, { value: 'postgresql', label: 'PostgreSQL' },
          { value: 'sqlite', label: 'SQLite' }, { value: 'transactsql', label: 'SQL Server' }, { value: 'plsql', label: 'Oracle' },
          { value: 'bigquery', label: 'BigQuery' }, { value: 'clickhouse', label: 'ClickHouse' }
        ]
      },
      {
        key: 'keywordCase', type: 'select', labelKey: 'tools.keywordCase', default: 'upper',
        options: [{ value: 'upper', labelKey: 'tools.upper' }, { value: 'lower', labelKey: 'tools.lower' }, { value: 'preserve', labelKey: 'tools.preserve' }]
      }
    ],
    transform: (text, o) => formatSql(text, { language: o.dialect || 'sql', keywordCase: o.keywordCase || 'upper', tabWidth: 2 })
  },
  'fmt-xml': {
    sample: '<root><item id="1"><name>DBMind</name><desc>常用工具</desc></item><item id="2"><name>Demo</name><empty/></item></root>',
    controls: [
      { key: 'mode', type: 'select', labelKey: 'tools.mode', default: 'format', options: [{ value: 'format', labelKey: 'tools.format' }, { value: 'minify', labelKey: 'tools.minify' }] },
      { key: 'indent', type: 'select', labelKey: 'tools.indent', default: '2', options: [{ value: '2', labelKey: 'tools.jsonIndent2' }, { value: '4', labelKey: 'tools.jsonIndent4' }, { value: 'tab', labelKey: 'tools.jsonIndentTab' }] }
    ],
    transform: (text, o) => {
      if (o.mode === 'minify') return minifyXml(text)
      const unit = o.indent === 'tab' ? '\t' : o.indent === '4' ? '    ' : '  '
      return formatXml(text, unit)
    }
  },
  'fmt-css': {
    sample: '.card{color:#d9dce3;margin:0 12px;padding:10px 14px;background:var(--dc-bg-card)}/* 注释 */\n.card:hover>.title{color:var(--dc-primary);background:url("a b.png") no-repeat}',
    controls: [
      { key: 'mode', type: 'select', labelKey: 'tools.mode', default: 'format', options: [{ value: 'format', labelKey: 'tools.format' }, { value: 'minify', labelKey: 'tools.minify' }] },
      { key: 'indent', type: 'select', labelKey: 'tools.indent', default: '2', options: [{ value: '2', labelKey: 'tools.jsonIndent2' }, { value: '4', labelKey: 'tools.jsonIndent4' }, { value: 'tab', labelKey: 'tools.jsonIndentTab' }] }
    ],
    transform: (text, o) => (o.mode === 'minify' ? minifyCss(text) : formatCss(text, o.indent === 'tab' ? '\t' : o.indent === '4' ? '    ' : '  '))
  },
  'fmt-html': {
    sample: '<!DOCTYPE html><html><head><title>Demo</title><style>.a{color:red}</style></head><body><div class="box"><p>Hello <b>DBMind</b></p><img src="a.png"><br></div><script>if (a < b) { console.log("x"); }</script></body></html>',
    controls: [
      { key: 'mode', type: 'select', labelKey: 'tools.mode', default: 'format', options: [{ value: 'format', labelKey: 'tools.format' }, { value: 'minify', labelKey: 'tools.minify' }] },
      { key: 'indent', type: 'select', labelKey: 'tools.indent', default: '2', options: [{ value: '2', labelKey: 'tools.jsonIndent2' }, { value: '4', labelKey: 'tools.jsonIndent4' }, { value: 'tab', labelKey: 'tools.jsonIndentTab' }] }
    ],
    transform: (text, o) => (o.mode === 'minify' ? minifyHtml(text) : formatHtml(text, o.indent === 'tab' ? '\t' : o.indent === '4' ? '    ' : '  '))
  },
  'fmt-lines': {
    sample: '  banana  \nApple\nbanana\n\nCherry\napple\nDBMind\n\nbanana',
    controls: [
      { key: 'trim', type: 'checkbox', labelKey: 'tools.trim', default: true },
      { key: 'removeEmpty', type: 'checkbox', labelKey: 'tools.removeEmpty', default: true },
      { key: 'dedupe', type: 'checkbox', labelKey: 'tools.dedupe', default: true },
      { key: 'ignoreCase', type: 'checkbox', labelKey: 'tools.ignoreCase', default: false },
      { key: 'sort', type: 'select', labelKey: 'tools.sort', default: 'none', options: [{ value: 'none', labelKey: 'tools.none' }, { value: 'asc', labelKey: 'tools.asc' }, { value: 'desc', labelKey: 'tools.desc' }, { value: 'length', labelKey: 'tools.byLength' }] },
      { key: 'reverse', type: 'checkbox', labelKey: 'tools.reverse', default: false }
    ],
    transform: (text, o) => transformLines(text, o)
  },
  'fmt-naming': {
    sample: 'user_profile_info\nHTTPResponseCode',
    controls: [],
    transform: (text) => String(text ?? '').split(/\r?\n/).filter((l) => l.trim()).map((line) =>
      NAMING_STYLES.map((style) => `${style.padEnd(12)} ${convertNaming(line, style)}`).join('\n')
    ).join('\n\n')
  },
  'conv-hex': {
    sample: (o) => (o.mode === 'hexToText' ? textToHex('你好, DBMind!', true) : '你好, DBMind!'),
    controls: [
      DIR('textToHex', 'hexToText', 'tools.opt.textToHex', 'tools.opt.hexToText'),
      { key: 'upper', type: 'checkbox', labelKey: 'tools.opt.upper', default: true }
    ],
    transform: (text, o) => (o.mode === 'hexToText' ? hexToText(text) : textToHex(text, o.upper))
  },
  'conv-case': {
    sample: 'hello world! This is DBMind tools.',
    controls: [
      {
        key: 'mode', type: 'select', labelKey: 'tools.mode', default: 'upper',
        options: [
          { value: 'upper', labelKey: 'tools.upper' }, { value: 'lower', labelKey: 'tools.lower' },
          { value: 'title', labelKey: 'tools.title' }, { value: 'sentence', labelKey: 'tools.sentence' },
          { value: 'toggle', labelKey: 'tools.toggle' }
        ]
      }
    ],
    transform: (text, o) => convertCase(text, o.mode)
  }
}
