/**
 * 「存储过程 / 函数」清单的拆分。
 *
 * 后端 `/procedures` 一个接口同时返回例程表里的两类对象（`routineType` 区分
 * PROCEDURE / FUNCTION，MySQL、PostgreSQL、SQL Server、Oracle 都是这样）。
 * 转储弹窗里「存储过程」「函数」是两个页签，必须按类型分开：
 * 以前全部塞进「存储过程」，函数页签恒为 0/0，而勾了函数会按「存储过程」去
 * `show create procedure`，取不到定义。
 */
export function splitRoutines(list) {
  const rows = Array.isArray(list) ? list : []
  const nameOf = (o) => o.name || o.Name || o.PROCEDURE_NAME || String(o)
  const kindOf = (o) => String(o.routineType || o.routine_type || o.ROUTINE_TYPE || '').toUpperCase()
  return {
    procedures: rows.filter((o) => kindOf(o) !== 'FUNCTION').map(nameOf),
    functions: rows.filter((o) => kindOf(o) === 'FUNCTION').map(nameOf),
  }
}
