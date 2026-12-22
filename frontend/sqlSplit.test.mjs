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
  [
    "SELECT XF_MONTH, SUM(XF_NETAMOUNT) AS 销售额\nFROM etl_wide_sale\nWHERE XF_TXDATE >= '2025-01-01'\nGROUP BY XF_MONTH\nORDER BY 销售额 ASC\nLIMIT 10\n\n帮我查2025年度销售额，按照月份分组，按照销售额大小升序，查询前10条",
    2,
    '首条 SQL 无分号 + 行首中文描述分段'
  ],
  ['SELECT 1\n帮我统计 etl_wide_sale 表的总行数', 2, '首条 SQL 无分号 + 动词开头中文描述分段'],
  ['SELECT\n  销售额\nFROM 订单', 1, '多行 SQL 的中文列名不误切'],
  ['SELECT *\nFROM 订单', 1, 'FROM 后的中文表名不误切'],
  ['SELECT * FROM 订单\n订单', 1, '中文标识符续行不误切'],
  ['SELECT\n  查询日志\nFROM t', 1, 'SELECT 后换行的中文列名不误切'],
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

// 隐式分段（无分号）时：下一条语句上方独立成行的注释应归入新语句，行尾注释仍属上一条
{
  const sql = 'SELECT 1\n\n/*\n * 帮我统计销售额\n */\nSELECT COUNT(*) FROM t'
  const ranges = splitSqlStatementRanges(sql)
  const ok = ranges.length === 2
    && ranges[0].text === 'SELECT 1'
    && ranges[1].text.startsWith('/*') && /SELECT COUNT\(\*\) FROM t$/.test(ranges[1].text)
  console.log(`${ok ? 'ok' : 'FAIL'}  块注释归下一条语句: ${ranges.length}`)
  if (!ok) { bad++; ranges.forEach((r) => console.log('   ', JSON.stringify(r.text))) }

  const sql2 = 'SELECT 1 -- 本行尾注\nSELECT 2'
  const r2 = splitSqlStatementRanges(sql2)
  const ok2 = r2.length === 2 && r2[0].text === 'SELECT 1 -- 本行尾注' && r2[1].text === 'SELECT 2'
  console.log(`${ok2 ? 'ok' : 'FAIL'}  行尾注释留在上一条: ${r2.length}`)
  if (!ok2) { bad++; r2.forEach((r) => console.log('   ', JSON.stringify(r.text))) }

  const sql3 = 'SELECT 1\n-- 说明一\n-- 说明二\nSELECT 2'
  const r3 = splitSqlStatementRanges(sql3)
  const ok3 = r3.length === 2 && r3[0].text === 'SELECT 1' && r3[1].text.startsWith('-- 说明一')
  console.log(`${ok3 ? 'ok' : 'FAIL'}  连续行注释归下一条语句: ${r3.length}`)
  if (!ok3) { bad++; r3.forEach((r) => console.log('   ', JSON.stringify(r.text))) }

  const sql4 = 'SELECT 1\n\n/* 说明 */\n帮我统计 etl_wide_sale 表的总行数'
  const r4 = splitSqlStatementRanges(sql4)
  const ok4 = r4.length === 2 && r4[0].text === 'SELECT 1' && r4[1].text.startsWith('/* 说明 */')
  console.log(`${ok4 ? 'ok' : 'FAIL'}  中文描述语句上方的注释归新语句: ${r4.length}`)
  if (!ok4) { bad++; r4.forEach((r) => console.log('   ', JSON.stringify(r.text))) }
}
process.exit(bad ? 1 : 0)
