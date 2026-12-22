// sqlNl 直测：自然语言 vs SQL 的判定口径（直接 node frontend/sqlNl.test.mjs）。
import { isNaturalLanguageInput, stripSqlNoise, looksLikeSql, withNlComment, wrapCommentText, blockComment } from './src/utils/sqlNl.js'

let bad = 0
const same = (name, got, want) => {
  if (got !== want) bad++
  console.log((got === want ? 'PASS' : 'FAIL'), name, '=>', JSON.stringify(got))
}

// 中文描述：触发 NL→SQL
same('中文需求', isNaturalLanguageInput('查询上个月销量前 10 的商品'), true)
same('中文需求带数字/英文词', isNaturalLanguageInput('把 orders 表里 status=0 的改成 1'), true)
same('英文+中文句子', isNaturalLanguageInput('帮我写一条 SQL：统计每个地区的订单数'), true)
same('带换行中文', isNaturalLanguageInput('统计 2024 年\n每个月的销售额'), true)

// SQL：不触发
same('纯 SELECT', isNaturalLanguageInput("SELECT * FROM orders WHERE name = '张三'"), false)
same('中文标识符 SQL', isNaturalLanguageInput('SELECT 姓名 FROM 用户 WHERE 年龄 > 18'), false)
same('小写 update', isNaturalLanguageInput("update users set name = '李四' where id = 1"), false)
same('INSERT', isNaturalLanguageInput("INSERT INTO t (a) VALUES ('中文')"), false)
same('DDL', isNaturalLanguageInput('CREATE TABLE 测试 (id INT)'), false)
same('WITH CTE', isNaturalLanguageInput('WITH x AS (SELECT 1) SELECT * FROM x'), false)
same('中文行注释 + SQL', isNaturalLanguageInput('-- 查询订单\nSELECT * FROM orders'), false)
same('块注释 + SQL', isNaturalLanguageInput('/* 订单统计 */ select count(*) from orders'), false)
same('MySQL 井号注释 + SQL', isNaturalLanguageInput('# 订单统计\nselect count(*) from orders'), false)
same('SQL 带中文注释尾', isNaturalLanguageInput('select 1 -- 返回 1'), false)
same('括号开头 SELECT', isNaturalLanguageInput('(SELECT 1) UNION (SELECT 2)'), false)
same('含中文的字符串字面量', isNaturalLanguageInput("select * from t where c = '中文内容'"), false)
same('反引号中文标识符', isNaturalLanguageInput('select `订单号` from `订单`'), false)
same('BOM + SQL', isNaturalLanguageInput('\uFEFFSELECT 1'), false)
same('分号分隔 SQL', isNaturalLanguageInput('show tables; select 1'), false)

// 非中文 / 空：不触发（保持原样，交给 SQL 解析报错）
same('空串', isNaturalLanguageInput(''), false)
same('纯空白', isNaturalLanguageInput('   \n  '), false)
same('英文 SQL 拼错', isNaturalLanguageInput('seelct * from t'), false)
same('纯英文非 SQL', isNaturalLanguageInput('top 10 customers by sales'), false)

// 辅助函数：剥掉注释与字面量
same('strip 注释+字面量', stripSqlNoise("select '中文' -- 注释\nfrom t").replace(/\s+/g, ' ').trim(), 'select from t')

// looksLikeSql：模型输出是不是 SQL（说明文字不能被当成 SQL）
same('SQL：SELECT', looksLikeSql('SELECT COUNT(*) FROM t'), true)
same('SQL：注释+UPDATE', looksLikeSql('-- 注释\nUPDATE t SET a = 1 WHERE id = 2'), true)
same('SQL：括号开头', looksLikeSql('(SELECT 1) UNION (SELECT 2)'), true)
same('说明：无法生成 SQL', looksLikeSql('无法生成 SQL：当前库结构只有表名和注释，没有任何列结构信息。\n请补充以下信息后我再写 SQL：\n1. 具体表名'), false)
same('说明：SQL：请补充', looksLikeSql('SQL：请补充表名和字段名，SELECT 需要这些信息'), false)
same('说明：纯中文', looksLikeSql('帮我查询去年的销售额'), false)
same('空串', looksLikeSql(''), false)

// withNlComment：原句留成 SQL 上方块注释
same('注释放在 SQL 上方', withNlComment('帮我查询去年的销售额', 'SELECT 1'), '/* 帮我查询去年的销售额 */\nSELECT 1')
same('多行描述用块注释排版', withNlComment('第一行\n第二行', 'SELECT 1'), '/*\n * 第一行\n * 第二行\n */\nSELECT 1')
same('追加补充信息后的最新版问题', withNlComment('帮我查询去年的销售额\n\n补充信息（用户已确认）：\n- 要查询哪张表？：etl_wide_sale', 'SELECT 1'), '/*\n * 帮我查询去年的销售额\n *\n * 补充信息（用户已确认）：\n * - 要查询哪张表？：etl_wide_sale\n */\nSELECT 1')
same('描述里的 */ 被拆开', withNlComment('a */ DROP TABLE t; /*', 'SELECT 1'), '/* a * / DROP TABLE t; /* */\nSELECT 1')
same('空描述不加注释', withNlComment('  ', 'SELECT 1'), 'SELECT 1')
same('注释后的 SQL 仍被认作 SQL', looksLikeSql(withNlComment('查询销售额', 'SELECT 1')), true)
same('注释后的 SQL 不再被判为中文描述', isNaturalLanguageInput(withNlComment('查询销售额', 'SELECT 1')), false)

// wrapCommentText / blockComment：生成不了 SQL 时写进编辑器的建议注释
same('中文按 2 列折行', wrapCommentText('一二三四五六七八九十', 10).join('|'), '一二三四五|六七八九十')
same('英文按 1 列折行且去重空行', wrapCommentText('\n\nabcdefghij\n\n', 4).join('|'), 'abcd|efgh|ij')
same('多段保留空行', wrapCommentText('第一段\n\n第二段', 68).join('|'), '第一段||第二段')
same('块注释排版', blockComment(['标题', '', '  - 要点']), '/*\n * 标题\n *\n *   - 要点\n */')
same('块注释里的 */ 不会提前闭合', blockComment(['a */ b']).includes('*/ b'), false)

console.log(bad ? `${bad} 个失败` : '全部通过')
process.exit(bad ? 1 : 0)
