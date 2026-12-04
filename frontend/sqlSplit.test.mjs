// 前端切句回归用例：与 crates/dbmind-core/src/sql.rs 的同名用例一一对应。
// 直接 node frontend/sqlSplit.test.mjs 运行；前后端口径漂移时这里先挂。
import { splitSqlStatementRanges } from './src/utils/sqlSplit.js'

const B = String.fromCharCode(92) // 反斜杠，避免被 shell / 编辑器转义
const cases = [
  [`INSERT INTO t VALUES (1,'a${B}'b;c', 2); SELECT 1;`, 2, 'mysqldump 反斜杠转义'],
  [`SELECT "a${B}"b;c"; SELECT 2;`, 2, '双引号内反斜杠转义'],
  ["INSERT INTO t VALUES (1,'a''b;c', 2); SELECT 1;", 2, 'SQL 标准双写引号'],
  ['SELECT * FROM 订单\nSELECT 1', 2, '中文标识符 + 无分号换行分段'],
  ['﻿SELECT 1; SELECT 2;', 2, 'BOM'],
  ['CREATE TRIGGER trg BEFORE\nINSERT ON t FOR EACH ROW BEGIN\nINSERT INTO a VALUES (1);\nEND;SELECT 2;', 2, 'BEGIN/END 块'],
  ['-- 注释里有 ;\nSELECT 1;\r\nSELECT 2;\r\n', 2, '注释与 CRLF'],
]

let bad = 0
for (const [sql, want, name] of cases) {
  const ranges = splitSqlStatementRanges(sql)
  const got = ranges.length
  const ok = got === want
  console.log(`${ok ? 'ok' : 'FAIL'}  ${name}: ${got}/${want}`)
  if (!ok) {
    bad++
    for (const r of ranges) console.log('   ', JSON.stringify(r.text.slice(0, 80)))
  }
}
process.exit(bad ? 1 : 0)
