import { splitRoutines } from './src/utils/routines.js'

let pass = 0, fail = 0
const eq = (got, want, label) => {
  if (JSON.stringify(got) === JSON.stringify(want)) { pass++; console.log('  ok', label) }
  else { fail++; console.log('  FAIL', label, '\n    got :', JSON.stringify(got), '\n    want:', JSON.stringify(want)) }
}

// 真实后端形状：/procedures 同时返回 PROCEDURE 与 FUNCTION
const mixed = [
  { name: 'p1', routineType: 'PROCEDURE' },
  { name: 'f1', routineType: 'FUNCTION' },
  { name: 'p2', routineType: 'procedure' },
  { name: 'f2', routineType: 'function' },
]
eq(splitRoutines(mixed), { procedures: ['p1', 'p2'], functions: ['f1', 'f2'] }, '混合清单按 routineType 拆开')

eq(splitRoutines([{ name: 'f1', routineType: 'FUNCTION' }]), { procedures: [], functions: ['f1'] }, '只有函数')
eq(splitRoutines([{ name: 'p1', routineType: 'PROCEDURE' }]), { procedures: ['p1'], functions: [] }, '只有存储过程')

// SQL Server 的别名是 routineType；Oracle 回来的是大写键名 ROUTINE_TYPE
eq(splitRoutines([{ name: 'x', ROUTINE_TYPE: 'FUNCTION' }]), { procedures: [], functions: ['x'] }, '大写 ROUTINE_TYPE 也认')
eq(splitRoutines([{ name: 'x', routine_type: 'FUNCTION' }]), { procedures: [], functions: ['x'] }, 'snake_case 也认')

// 没有类型信息（老后端 / 某些方言）时按存储过程处理，与历史行为一致
eq(splitRoutines([{ name: 'p1' }]), { procedures: ['p1'], functions: [] }, '缺 routineType 归到存储过程')
eq(splitRoutines([]), { procedures: [], functions: [] }, '空清单')
eq(splitRoutines(null), { procedures: [], functions: [] }, 'null 不炸')

console.log(`\n${pass} 通过 / ${fail} 失败`)
process.exit(fail ? 1 : 0)
