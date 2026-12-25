//! 内核形状 →上游形状的转换，**只在这一层做**。
//!
//! 为什么必须有这一层：内核与上游是两套各自自洽的模型，字段名和粒度都不同。
//! 转换散落到各 handler 里就会出现「这个接口转了、那个忘了」，界面上表现为
//! 某一列是空的、某个角标不亮 —— 都是看不出原因的那种坏。
//!
//! 三处**最容易错、且错了很难发现**的地方，逐条记在这里：
//!
//! 1. **行是「列名 → 值」的对象，不是数组**。上游的表格组件按列名取值
//!    （`row[col]`），内核给的是按列序的数组。返回数组的后果是**列名对、行数对、
//!    每一格都显示 NULL** —— 只有真跑起来看数据才抓得到。
//! 2. **`executeTime` 不是 `durationMs`**。上游的结果页读 `result.executeTime`，
//!    给别的名字就是「耗时永远是空」。
//! 3. **连接类型必须大写**（`MYSQL`）。前端的类型注册表 `src/types/*.js` 全按大写索引，
//!    给内核的小写 key 会导致 JDBC URL 预览为空、Logo 退化、引用符/默认 schema 全走默认值。

use devx_core::{
    CellValue, ColumnDetail, ConnectionKind, ConnectionRecord, QueryResult, TableInfo, TableKind,
};
use serde_json::{json, Map, Value};

/// 连接分组（树里的「目录」）与「环境角标」存在连接的 `extra` 里。
///
/// 内核的 `extra` 是**透传给驱动**的开放字段（`extra.params` → JDBC Properties），
/// 所以往里放界面偏好是安全的：驱动只读 `params`，其余键无人过问。
///上游把这些放在连接记录本身，这里等价落位，语义一致。
/// 分组键在内核 `types` 里（`EXTRA_GROUP` = "group"，兼容旧键 `environment`），这里不再重复定义。
pub const EXTRA_ENV: &str = "env";
/// 认证方式（SQL Server：`sqlserver` | `windows`）。存在 `extra` 里，见 conn.rs 的说明。
pub const EXTRA_AUTH_TYPE: &str = "authType";

/// 未分组时的默认目录名。
///
/// **不能给空串**：没归组的连接在树上必须有个落点。给空串时前端虽然也有一个「未分组」
/// 节点，但连接编辑弹窗的分组是必填项（空值既不能保存、又会被自动塞进第一个自建目录），
/// 于是「打开看一眼再保存」就会把这些连接悄悄挪走。所以这里给一个**真实的名字**：
/// 叫「未分组」，与导出 / 管理 / 导入三个弹窗里对空分组的叫法（`cm.ungrouped`）一致。
pub const DEFAULT_ENVIRONMENT: &str = "未分组";

pub fn extra_str(record: &ConnectionRecord, key: &str) -> Option<String> {
    record
        .config
        .extra
        .as_ref()
        .and_then(|extra| extra.get(key))
        .and_then(Value::as_str)
        .map(str::to_string)
        .filter(|s| !s.is_empty())
}

/// 内核的 kind（`sqlserver`）→上游的类型码（`SQLSERVER`）。
pub fn type_code(kind: ConnectionKind) -> String {
    kind.key().to_ascii_uppercase()
}

/// 单格值 → `i64`（取不到返回 `None`）。
///
/// 三种形态**都要认**，因为各家驱动回同一个数值的方式并不统一：
/// - 整数：MySQL / SQL Server 的 `count(*)`；
/// - **浮点**：ClickHouse 的 `count(*)` 回来是 `Real`（实测 `t=real v=4.0`）——
///   而 `serde_json` 的 `as_i64()` 对浮点型 Number **返回 None**；
/// - 字符串：有的驱动把大整数当字符串回。
///
/// 以前各处直接写 `...as_i64().unwrap_or(0)`：浮点与字符串都取不出来，于是**静默变成 0**。
/// 后果不是"少一个数字"，而是**把"不知道"伪装成"是 0"**：
/// ClickHouse 上树的每张表都显示 0 行，质量规则则永远判"通过"。
///
/// 所以这里返回 `Option`：调用方必须自己决定取不到时怎么表达（留空 / 报错 / 未知），
/// 而不是拿 0 顶替。
pub fn value_to_i64(value: &Value) -> Option<i64> {
    match value {
        Value::Number(number) => number
            .as_i64()
            .or_else(|| number.as_f64().map(|value| value as i64)),
        Value::String(text) => text.trim().parse::<i64>().ok(),
        _ => None,
    }
}

/// 单格值 → 裸值。二进制只报大小，不尝试解码（解出来也是乱码）。
pub fn cell_to_value(cell: &CellValue) -> Value {
    match cell {
        CellValue::Null => Value::Null,
        CellValue::Integer(v) => json!(v),
        CellValue::Real(v) => json!(v),
        CellValue::Decimal(v) => json!(v),
        CellValue::Text(v) => json!(v),
        CellValue::Bytes(data) => json!(format!("[blob {} B]", data.len())),
        CellValue::Blob { len } => json!(format!("[blob {len} B]")),
    }
}

/// 二进制内容的比较键：长度 + 内容哈希。
///
/// 为什么不是 hex/原文：8 MB 的值每次比较都拼 16 MB 字符串，排序与去重会直接卡死；
/// 长度 + 64 位哈希足以区分（这里只服务比较/去重/展示，不用于还原数据）。
fn blob_digest(data: &[u8]) -> String {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    data.hash(&mut hasher);
    format!("{}:{:016x}", data.len(), hasher.finish())
}

// ==================== 值比较的规范化（跨类型对比 / 同步共用） ====================
//
// 为什么必须有这一层：**同一个逻辑值，不同驱动会给出不同的变体或文本表示**，
// 而"这两个值是不是同一个"必须只看值本身。两类最要命的：
//
// 1. **数值**：MySQL `INT` → `Integer`，Oracle `NUMBER(p,s)` → `Real`
//    （见 agents 侧 `ResultMapper`：BigDecimal 按 scale 分派 integer/real）。
//    于是 `json!(3) != json!(3.0)`、旧键前缀 `i:` 与 `f:` 也不同 ——
//    「MySQL INT ↔ Oracle NUMBER」这种跨类型对比会把**整表**判成"仅源 / 仅目标"，
//    而且**不报错**（静默的错结果，比报错坏得多）。
// 2. **日期时间**：Oracle `DATE` → `2024-01-01T00:00`、MySQL `DATE` → `2024-01-01`、
//    PG `timestamp` → `2024-01-01T00:00:00` —— 同一个时刻三种写法。
//
// 归一之后，比较（`cells_equal`）与建键（`cell_key`）都只认规范形式。

/// 数值 → 规范十进制串：**整型与实数同形**（`3` 与 `3.0` 都得到 `"3"`）。
///
/// 非数值返回 `None`（调用方据此保持原来的"按类型严格比"语义）。
/// 注意 f64 的精度边界：超出 2^53 的整数无法精确表示，两侧都超界时仍可能不等 —— 属已知边界。
pub fn number_key(cell: &CellValue) -> Option<String> {
    match cell {
        CellValue::Integer(value) => canonical_decimal(&value.to_string()),
        CellValue::Real(value) => canonical_decimal(&value.to_string()),
        CellValue::Decimal(value) => canonical_decimal(value),
        _ => None,
    }
}

/// 十进制文本的规范形式：去符号零、去尾随零，指数表示刻度。
///
/// 例如 `12.3400`、`12.34`、`1234e-2` 都归一到同一键。这里只做字符串运算，
/// 不经过 f64，因此 38 位 DECIMAL 不会在比较或建键时丢尾数。
fn canonical_decimal(input: &str) -> Option<String> {
    let text = input.trim();
    if text.is_empty() {
        return None;
    }
    let (negative, body) = match text.as_bytes()[0] {
        b'-' => (true, &text[1..]),
        b'+' => (false, &text[1..]),
        _ => (false, text),
    };
    let (mantissa, exponent) = match body.find(['e', 'E']) {
        Some(index) => {
            let exp = body[index + 1..].parse::<i64>().ok()?;
            (&body[..index], exp)
        }
        None => (body, 0),
    };
    let mut parts = mantissa.split('.');
    let whole = parts.next()?;
    let fraction = parts.next().unwrap_or("");
    if parts.next().is_some()
        || whole.is_empty() && fraction.is_empty()
        || !whole
            .bytes()
            .chain(fraction.bytes())
            .all(|byte| byte.is_ascii_digit())
    {
        return None;
    }
    let mut digits = format!("{whole}{fraction}");
    let first_nonzero = digits.find(|c: char| c != '0');
    let Some(first_nonzero) = first_nonzero else {
        return Some("0".to_string());
    };
    digits.drain(..first_nonzero);
    let mut scale = exponent.checked_sub(fraction.len() as i64)?;
    while digits.ends_with('0') {
        digits.pop();
        scale = scale.checked_add(1)?;
    }
    let mut out = String::with_capacity(digits.len() + 16);
    if negative {
        out.push('-');
    }
    out.push_str(&digits);
    if scale != 0 {
        out.push('e');
        out.push_str(&scale.to_string());
    }
    Some(out)
}

/// **可排序的归一键**（流式对比的双指针用）。
///
/// `row_key` 生成的字符串只保证「相等判断」正确 —— 字典序 ≠ 数值序（`"9"` > `"10"`），
/// 流式对比的两侧行各自按**数据库的排序**流出来，内存里必须用同一种序做双指针比较。
/// 复合键 = 分段逐列比较（Vec 的 Ord 语义），排序规则与常规数据库一致：
/// NULL 最小 → 数值 → 日期时间 → 文本（数值与日期内部按值比）。
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum SortPart {
    Null,
    Num(DecimalKey),
    Time(String),
    Text(String),
}

/// 精确十进制排序键，避免高精度主键在 f64 下折叠成同一个顺序。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecimalKey {
    negative: bool,
    digits: String,
    scale: i64,
}

impl DecimalKey {
    fn from_number_key(key: String) -> Option<Self> {
        let (negative, body) = match key.as_bytes().first() {
            Some(b'-') => (true, &key[1..]),
            _ => (false, key.as_str()),
        };
        let (digits, scale) = match body.split_once('e') {
            Some((digits, scale)) => (digits.to_string(), scale.parse::<i64>().ok()?),
            None => (body.to_string(), 0),
        };
        Some(Self {
            negative: negative && digits != "0",
            digits,
            scale,
        })
    }

    fn is_zero(&self) -> bool {
        self.digits == "0"
    }

    fn magnitude_cmp(&self, other: &Self) -> std::cmp::Ordering {
        let self_order = self.digits.len() as i64 + self.scale;
        let other_order = other.digits.len() as i64 + other.scale;
        match self_order.cmp(&other_order) {
            std::cmp::Ordering::Equal => {
                let width = self.digits.len().max(other.digits.len());
                let left = self
                    .digits
                    .bytes()
                    .chain(std::iter::repeat_n(b'0', width - self.digits.len()));
                let right = other
                    .digits
                    .bytes()
                    .chain(std::iter::repeat_n(b'0', width - other.digits.len()));
                left.cmp(right)
            }
            order => order,
        }
    }

    /// SQL 数值字面量：展开成普通十进制，不用指数形式，避免数据库按浮点字面量解析。
    pub fn to_sql_literal(&self) -> String {
        if self.is_zero() {
            return "0".to_string();
        }
        let integer_digits = self.digits.len() as i64 + self.scale;
        let mut out = String::new();
        if self.negative {
            out.push('-');
        }
        if integer_digits <= 0 {
            out.push_str("0.");
            out.extend(std::iter::repeat_n('0', (-integer_digits) as usize));
            out.push_str(&self.digits);
        } else if integer_digits as usize >= self.digits.len() {
            out.push_str(&self.digits);
            out.extend(std::iter::repeat_n(
                '0',
                integer_digits as usize - self.digits.len(),
            ));
        } else {
            let split = integer_digits as usize;
            out.push_str(&self.digits[..split]);
            out.push('.');
            out.push_str(&self.digits[split..]);
        }
        out
    }
}

impl Ord for DecimalKey {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        match (self.is_zero(), other.is_zero()) {
            (true, true) => std::cmp::Ordering::Equal,
            (true, false) => {
                if other.negative {
                    std::cmp::Ordering::Greater
                } else {
                    std::cmp::Ordering::Less
                }
            }
            (false, true) => {
                if self.negative {
                    std::cmp::Ordering::Less
                } else {
                    std::cmp::Ordering::Greater
                }
            }
            (false, false) if self.negative != other.negative => {
                if self.negative {
                    std::cmp::Ordering::Less
                } else {
                    std::cmp::Ordering::Greater
                }
            }
            (false, false) => {
                let magnitude = self.magnitude_cmp(other);
                if self.negative {
                    magnitude.reverse()
                } else {
                    magnitude
                }
            }
        }
    }
}

impl PartialOrd for DecimalKey {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

/// 行的组合**排序键**（与 `row_key` 的归一规则一致，但用于顺序比较）。
pub fn row_sort_key(row: &[CellValue], indexes: &[usize]) -> Vec<SortPart> {
    indexes
        .iter()
        .map(|index| match row.get(*index) {
            None | Some(CellValue::Null) => SortPart::Null,
            Some(CellValue::Text(text)) => match normalize_datetime(text) {
                Some(normalized) => SortPart::Time(normalized),
                None => SortPart::Text(text.clone()),
            },
            Some(CellValue::Bytes(data)) => SortPart::Text(format!("b:{}", blob_digest(data.as_slice()))),
            Some(CellValue::Blob { len }) => SortPart::Text(format!("b:{len}")),
            Some(other) => match number_key(other).and_then(DecimalKey::from_number_key) {
                Some(number) => SortPart::Num(number),
                None => SortPart::Null,
            },
        })
        .collect()
}

/// 日期/时间文本 → 规范形式 `yyyy-MM-ddTHH:mm:ss[.ffffff]`（没有时间部分的补 `00:00:00`）。
///
/// 只认"长得像日期时间"的文本；其它一律 `None`，调用方按原样比较 ——
/// 也就是说普通字符串列**不受影响**，只有真的像日期时间的值才会被归一。
pub fn normalize_datetime(text: &str) -> Option<String> {
    let trimmed = text.trim();
    let bytes = trimmed.as_bytes();
    if bytes.len() < 10 {
        return None;
    }
    let digit = |index: usize| bytes.get(index).is_some_and(u8::is_ascii_digit);
    // 日期部分必须严格是 yyyy-MM-dd
    if !(digit(0)
        && digit(1)
        && digit(2)
        && digit(3)
        && bytes[4] == b'-'
        && digit(5)
        && digit(6)
        && bytes[7] == b'-'
        && digit(8)
        && digit(9))
    {
        return None;
    }
    let two = |value: &str| value.len() == 2 && value.bytes().all(|c| c.is_ascii_digit());
    // 光看"位数对不对"不够：`2024-13-99` 这种也要挡掉 —— 否则普通文本里长得像日期的串
    // 会被当成时间归一，反而制造假的相等。范围校验够用（02-30 这种不查）。
    let number = |text: &str| text.parse::<u32>().ok();
    let month = number(&trimmed[5..7])?;
    let day = number(&trimmed[8..10])?;
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    let rest = trimmed[10..].trim_start_matches(['T', 't', ' ']).trim();
    let mut out = String::with_capacity(26);
    out.push_str(&trimmed[..10]);
    out.push('T');
    if rest.is_empty() {
        out.push_str("00:00:00");
        return Some(out);
    }
    let (head, frac) = match rest.split_once('.') {
        Some((head, frac)) => (head.trim(), Some(frac)),
        None => (rest, None),
    };
    let mut parts = head.split(':');
    let hour = parts.next()?;
    let minute = parts.next()?;
    let second = parts.next().unwrap_or("00");
    if parts.next().is_some() || !two(hour) || !two(minute) || !two(second) {
        return None;
    }
    // 时间部分同样做范围校验（`25:99:99` 不是时间）
    if number(hour)? > 23 || number(minute)? > 59 || number(second)? > 60 {
        return None;
    }
    out.push_str(hour);
    out.push(':');
    out.push_str(minute);
    out.push(':');
    out.push_str(second);
    if let Some(frac) = frac {
        // 秒的小数部分：最多留 6 位（微秒），并去掉尾随 0（`00` 与 `000000` 都当没有）
        let digits: String = frac.chars().take_while(char::is_ascii_digit).take(6).collect();
        let digits = digits.trim_end_matches('0');
        if !digits.is_empty() {
            out.push('.');
            out.push_str(digits);
        }
    }
    Some(out)
}

/// 单格值 → 比较/建键用的规范串。
///
/// 前缀刻意区分类型：`d:` 数值、`t:` 日期时间、`s:` 其它文本、`n:` 空、`b:` 二进制 ——
/// 所以「INT 3」与「VARCHAR '3'」仍然是**两种值**（这条语义不能被归一冲掉）。
pub fn cell_key(cell: &CellValue) -> String {
    match cell {
        CellValue::Null => "n:".to_string(),
        CellValue::Bytes(data) => format!("b:{}", blob_digest(data.as_slice())),
        CellValue::Blob { len } => format!("b:{len}"),
        CellValue::Text(text) => match normalize_datetime(text) {
            Some(normalized) => format!("t:{normalized}"),
            None => format!("s:{text}"),
        },
        _ => match number_key(cell) {
            Some(number) => format!("d:{number}"),
            None => "n:".to_string(),
        },
    }
}

/// 两格是否相等（跨类型语义）：数值跨变体按数值比、日期时间按规范形式比、
/// 其余仍按"类型严格"比（文本 `'3'` ≠ 数值 `3`）。
pub fn cells_equal(left: Option<&CellValue>, right: Option<&CellValue>) -> bool {
    match (left, right) {
        // 拿到真字节的一侧按字节比：等长不同内容的两个 BLOB 不能算相等
        (Some(CellValue::Bytes(a)), Some(CellValue::Bytes(b))) => a.as_slice() == b.as_slice(),
        (Some(CellValue::Blob { len: a }), Some(CellValue::Blob { len: b })) => a == b,
        (Some(a), Some(b)) => cell_key(a) == cell_key(b),
        (None, None) => true,
        _ => false,
    }
}

/// 组合键：多列主键 → 一个可比较的字符串（分隔符用不可见字符，避免 `a|b` 与 `a|b|c` 撞车）。
pub fn row_key(row: &[CellValue], indexes: &[usize]) -> String {
    indexes
        .iter()
        .map(|index| row.get(*index).map(cell_key).unwrap_or_else(|| "n:".to_string()))
        .collect::<Vec<_>>()
        .join("\u{1f}")
}

#[cfg(test)]
mod value_tests {
    use super::*;

    /// 数值跨变体：MySQL 的 `INT` 回 `Integer`、Oracle 的 `NUMBER(p,s)` 回 `Real` —— 必须是同一个值。
    ///
    /// 这条守着"跨类型对比把整表判成仅源/仅目标"的静默错误。
    #[test]
    fn 数值跨变体的键与比较() {
        let int = CellValue::Integer(3);
        let real = CellValue::Real(3.0);
        assert_eq!(cell_key(&int), cell_key(&real));
        assert!(cells_equal(Some(&int), Some(&real)));
        // 「类型严格」这条不能被归一冲掉：文本 '3' 与数值 3 仍是两种值
        let text = CellValue::Text("3".to_string());
        assert_ne!(cell_key(&text), cell_key(&int));
        assert!(!cells_equal(Some(&text), Some(&int)));
        // 真正不同的数值仍然不等
        assert!(!cells_equal(Some(&int), Some(&CellValue::Real(3.5))));
        // 组合键同理
        assert_eq!(
            row_key(&[CellValue::Integer(3), CellValue::Text("a".into())], &[0, 1]),
            row_key(&[CellValue::Real(3.0), CellValue::Text("a".into())], &[0, 1])
        );
    }

    #[test]
    fn 高精度小数归一时不丢尾数() {
        let exact = CellValue::Decimal("12345678901234567890.1234567890".to_string());
        let trailing = CellValue::Decimal("12345678901234567890.123456789000".to_string());
        let changed = CellValue::Decimal("12345678901234567890.1234567891".to_string());
        assert!(cells_equal(Some(&exact), Some(&trailing)));
        assert!(!cells_equal(Some(&exact), Some(&changed)));
        assert!(!cells_equal(
            Some(&exact),
            Some(&CellValue::Real("12345678901234567000".parse().unwrap()))
        ));
        assert_ne!(
            cell_key(&exact),
            cell_key(&CellValue::Text("12345678901234567890.1234567890".to_string()))
        );
        let low = row_sort_key(&[exact.clone()], &[0]);
        let high = row_sort_key(&[changed.clone()], &[0]);
        assert!(low < high, "高精度小数排序不能经过 f64");
        let negative = row_sort_key(&[CellValue::Decimal("-99999999999999999999".into())], &[0]);
        let positive = row_sort_key(&[exact], &[0]);
        assert!(negative < positive);
    }

    /// 日期时间跨表示：`2024-01-01` / `2024-01-01T00:00` / `...T00:00:00` / `... 00:00:00` 是同一个值。
    #[test]
    fn 日期时间跨表示的归一() {
        let a = CellValue::Text("2024-01-01".to_string());
        let b = CellValue::Text("2024-01-01T00:00".to_string());
        let c = CellValue::Text("2024-01-01T00:00:00".to_string());
        let d = CellValue::Text("2024-01-01 00:00:00".to_string());
        assert_eq!(cell_key(&a), cell_key(&b));
        assert_eq!(cell_key(&b), cell_key(&c));
        assert_eq!(cell_key(&c), cell_key(&d));
        assert!(cells_equal(Some(&a), Some(&d)));
        // 秒的小数尾随 0 也要归一
        assert_eq!(
            cell_key(&CellValue::Text("2024-01-01T10:20:30.500".to_string())),
            cell_key(&CellValue::Text("2024-01-01T10:20:30.5".to_string()))
        );
        // 真的不同时刻仍然不等
        assert!(!cells_equal(
            Some(&a),
            Some(&CellValue::Text("2024-01-02T00:00:00".to_string()))
        ));
        // 普通文本不受影响（不会被误当日期）
        assert_ne!(cell_key(&CellValue::Text("abc".to_string())), cell_key(&a));
        assert_eq!(normalize_datetime("abc"), None);
        assert_eq!(normalize_datetime("2024-13-99"), None);
    }
}

/// 内核 `QueryResult` →上游`QueryResult`（见 `上游-core` 的 entity 类）。
pub fn query_result_json(result: &QueryResult) -> Value {
    // 列名去重：数据库允许结果集输出**重名列**（`SELECT *, now(), now()` 这种没起
    // 别名的重复表达式是合法 SQL），而行的形状是「列名 → 值」的对象（见模块头第 1 条），
    // 同名键后写盖先写 —— 14 列的结果只剩 13 份数据，末尾的列全部错位。
    // 第 2 次出现起追加 `_2`/`_3`（撞上已有列名就继续往后找空位），行与表头按同一个
    // 新名字走，数据一个不丢。多数客户端（DBeaver/DataGrip）对重名列也是这么做的。
    let mut used: std::collections::HashSet<String> = std::collections::HashSet::new();
    let columns: Vec<String> = result
        .columns
        .iter()
        .map(|c| {
            let base = if c.name.is_empty() { "_1" } else { c.name.as_str() };
            let mut name = base.to_string();
            let mut n = 1usize;
            while !used.insert(name.clone()) {
                n += 1;
                name = format!("{base}_{n}");
            }
            name
        })
        .collect();
    let column_types: Vec<String> = result
        .columns
        .iter()
        .map(|c| c.type_name.clone().unwrap_or_default())
        .collect();
    let rows: Vec<Value> = result
        .rows
        .iter()
        .map(|raw| {
            let mut row = Map::new();
            for (i, name) in columns.iter().enumerate() {
                let value = raw.get(i).map(cell_to_value).unwrap_or(Value::Null);
                row.insert(name.clone(), value);
            }
            Value::Object(row)
        })
        .collect();

    //上游用 `affectedRows >= 0 && message` 判定「这是一条影响行数的语句」；
    // 内核在只读语句上给 None，这里翻成 -1，语义与它一致。
    let affected_rows = result.affected_rows.map(|rows| rows as i64).unwrap_or(-1);
    json!({
        "columns": columns,
        "columnTypes": column_types,
        "rows": rows,
        "rowCount": result.row_count as i64,
        "totalCount": if result.truncated { -1 } else { result.row_count as i64 },
        "affectedRows": affected_rows,
        "executeTime": result.duration_ms as i64,
        "message": message_of(result, affected_rows),
        "success": true,
        "notices": result.notices,
        "failedSql": Value::Null,
        "sqlState": Value::Null,
        "errorCode": 0,
        "hasMore": result.truncated,
    })
}

fn message_of(result: &QueryResult, affected_rows: i64) -> String {
    if affected_rows >= 0 {
        return format!("Query OK, {affected_rows} rows affected");
    }
    format!("Query OK, {} rows returned", result.row_count)
}

/// 失败时的上游`QueryResult`（前端会把它当结果渲染并显示红色错误块）。
pub fn query_failure_json(message: &str, execute_time: u64) -> Value {
    // 结果网格里显示的是「数据库原话」——原话里的 `ClientConnectionId: <guid>` 这类
    // 内部标识对用户没有任何意义，统一在这一层剪掉（连接测试弹窗走 error::scrub_noise）
    let message = crate::api::error::scrub_noise(message);
    let message = message.as_str();
    json!({
        "columns": [],
        "columnTypes": [],
        "rows": [],
        "rowCount": 0,
        "totalCount": -1,
        "affectedRows": -1,
        "executeTime": execute_time as i64,
        "message": message,
        "success": false,
        "notices": [],
        "failedSql": Value::Null,
        "sqlState": Value::Null,
        "errorCode": 0,
        "hasMore": false,
    })
}

/// 内核 `TableInfo` →上游`TableInfo`（树的「表 / 视图」分类按 `type === 'VIEW'` 分）。
pub fn table_json(info: &TableInfo) -> Value {
    json!({
        "schema": Value::Null,
        "name": info.name,
        "type": if info.kind == TableKind::View { "VIEW" } else { "TABLE" },
        "comment": Value::Null,
        // 行数：内核拿不到就是 null（**不是 0**）。0 表示「这张表是空的」，
        // null 表示「不知道」—— 两者在界面上必须能区分（留空 vs 显示 0）。
        // 精确值由前端展开后的批量 COUNT(*) 回填（见 `/table-count`）。
        "rows": info.row_estimate,
        "engine": Value::Null,
        "charset": Value::Null,
        // ClickHouse 的排序键 / 分区键：建表时确定、之后改不了，界面只读展示。
        // 初值 null，由 `/tables` 的表选项富化按方言回填（拿不到就一直是 null）。
        "sortingKey": Value::Null,
        "partitionKey": Value::Null,
        "createTime": Value::Null,
        "columns": [],
    })
}

/// 内核 `ColumnDetail` →上游`DbColumn`。
pub fn column_json(detail: &ColumnDetail) -> Value {
    let type_name = detail.type_name.clone().unwrap_or_default();
    json!({
        "name": detail.name,
        "type": type_name,
        "nullable": detail.nullable,
        "key": if detail.primary_key { "PRI" } else { "" },
        "defaultValue": detail.default_value,
        "comment": Value::Null,
        "extra": "",
        "autoIncrement": false,
        "primaryKey": detail.primary_key,
        "sortKey": false,
        "ordinal": 0,
    })
}

/// 内核连接记录 →上游`ConnectionInfo`。
///
/// 关于 `hasPassword`：上游用它来决定「留空表示不修改」，而**口令本身从不回传**
/// （内核的 `ConnectionConfig::password` 标了 `skip_serializing`）。
/// 所以这里用 `username` 是否存在来判断「这条连接配过凭证」—— 对需要认证的库这是等价信息，
/// 对 SQLite 这类无凭证的类型则恒为 false，符合事实。
pub fn connection_json(record: &ConnectionRecord) -> Value {
    let config = &record.config;
    let params: Vec<Value> = config
        .extra
        .as_ref()
        .and_then(|extra| extra.get("params"))
        .and_then(Value::as_object)
        .map(|map| {
            map.iter()
                .map(|(k, v)| json!({ "name": k, "value": v.as_str().unwrap_or_default() }))
                .collect()
        })
        .unwrap_or_default();
    // 结构化连接选项（只改 URL 形状的那几项）：编辑表单要能回显，否则重新打开就跑回默认值。
    // `urlOverride` 单独走 `jdbcUrl` 字段（见下），不混在这里，免得前端把它当成一个普通选项。
    let (options, url_override) = {
        let mut map = config
            .extra
            .as_ref()
            .and_then(|extra| extra.get("options"))
            .and_then(|v| v.as_object())
            .cloned()
            .unwrap_or_default();
        let url = map
            .remove("urlOverride")
            .and_then(|v| v.as_str().map(str::to_string))
            .unwrap_or_default();
        (Value::Object(map), url)
    };
    // 分组：新键 `group`，旧数据回落到 `environment`（对上游只暴露 `group` 一个名字）
    let group = record.group().unwrap_or_else(|| DEFAULT_ENVIRONMENT.to_string());
    let env = extra_str(record, EXTRA_ENV).unwrap_or_default();
    // SSH 隧道：地址 / 端口 / 用户 / 认证方式 / 私钥路径都回显（编辑页要能改），
    // 但**口令与私钥口令短语一个都不外发** —— 与主口令同一条规矩（只写不读）。
    // 界面据此把输入框留空并用 `hasSshPassword` 提示「已保存，留空则不修改」。
    let ssh = config
        .extra
        .as_ref()
        .and_then(|extra| extra.get(devx_core::tunnel::EXTRA_SSH));
    let ssh_str = |key: &str| -> String {
        ssh.and_then(|value| value.get(key))
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string()
    };
    let ssh_secret_saved = ["password", "keyPassphrase"]
        .iter()
        .any(|key| !ssh_str(key).is_empty());
    let ssh_auth_type = {
        let value = ssh_str("authType");
        if value.is_empty() {
            "password".to_string()
        } else {
            value
        }
    };
    let ssh_enabled = ssh
        .and_then(|value| value.get("enabled"))
        .and_then(Value::as_bool)
        .unwrap_or(false);
    // 代理方式：none / ssh / socks5 / http。兼容旧数据（无 kind：有 host 视为 ssh）。
    let ssh_type = if !ssh_enabled {
        "none".to_string()
    } else {
        let kind = ssh_str("kind").trim().to_ascii_lowercase();
        if matches!(kind.as_str(), "ssh" | "socks5" | "http") {
            kind
        } else if ssh_str("host").trim().is_empty() {
            "none".to_string()
        } else {
            "ssh".to_string()
        }
    };

    json!({
        "id": record.id,
        "name": config.name,
        "type": type_code(record.kind()),
        // 同步/对比对话框直接用它过滤连接；NoSQL 尚未实现专用 Reader/Writer，
        // 不能只是“看起来可选、点开始才失败”。
        "dataTransfer": record.kind().capabilities().data_transfer,
        "host": config.host.clone().unwrap_or_default(),
        "port": config.port,
        "database": config.database.clone().unwrap_or_default(),
        "username": config.username.clone().unwrap_or_default(),
        "authType": extra_str(record, EXTRA_AUTH_TYPE).unwrap_or_default(),
        "filePath": config.file_path.clone().unwrap_or_default(),
        "charset": "UTF-8",
        "remark": "",
        "group": group,
        "env": env,
        // 手改过的 URL 原样回显（编辑页据此进入「手改」状态）；没手改就是空串
        "jdbcUrl": url_override,
        "params": params,
        "options": options,
        "connectTimeout": 10,
        "socketTimeout": 600,
        "writeTimeout": 300,
        "esProtocol": "http",
        "sshEnabled": ssh_enabled,
        "sshType": ssh_type,
        "sshHost": ssh_str("host"),
        "sshPort": ssh
            .and_then(|value| value.get("port"))
            .and_then(Value::as_u64)
            .map(Value::from)
            .unwrap_or(Value::Null),
        "sshUser": ssh_str("user"),
        "sshAuthType": ssh_auth_type,
        // 两个机密字段恒为空串：口令只写不读
        "sshPassword": "",
        "sshKeyPath": ssh_str("keyPath"),
        "sshKeyPassphrase": "",
        "hasPassword": config.username.as_deref().map(|u| !u.is_empty()).unwrap_or(false),
        // 已存过 SSH 口令/口令短语？界面据此把输入框提示成「已保存，留空则不修改」。
        // 之所以不看 `sshEnabled`：关掉隧道也照样保留配置，下次打开不必重填。
        "hasSshPassword": ssh_secret_saved,
        // 备注：存在 `extra.note` 里（与 environment/env 同一处），没写就是空串
        "note": config
            .extra
            .as_ref()
            .and_then(|extra| extra.get("note"))
            .and_then(Value::as_str)
            .unwrap_or(""),
        // 并发会话上限按连接类型声明（`plugins/connection-types/*.yaml` 的
        // `maxConnections`），连接级不再对外暴露 —— 这里不回传，
        // 免得界面又把 extra 里的旧值带回去。
        "readOnly": record.read_only,
        "color": config.color.clone().unwrap_or_default(),
        "createTime": record.created_at,
        "updateTime": record.updated_at,
    })
}

/// 把内核 `TableInfo` 列表转成上游形状的数组。
pub fn tables_json(tables: &[TableInfo]) -> Value {
    Value::Array(tables.iter().map(table_json).collect())
}

pub fn columns_json(columns: &[ColumnDetail]) -> Value {
    Value::Array(columns.iter().map(column_json).collect())
}

/// 把 ROWNUM 分页包装（`Dialect::wrap_paging`，Oracle 11g 分页）带来的**辅助列**
/// `rn__` 从结果 JSON 里剥掉 —— 不剥的话数据网格会多出一列行号。
///
/// 列名匹配大小写不敏感（Oracle 会折成 `RN__`）。若用户语句本身就有叫 `rn__` 的列
/// 会被误剥 —— 这个概率远小于「每一条分页结果都多一列」，接受。
pub fn strip_paging_aux(json: &mut Value) {
    let Some(object) = json.as_object_mut() else {
        return;
    };
    // columns 是字符串数组：找到辅助列并移除
    let present = object
        .get_mut("columns")
        .and_then(Value::as_array_mut)
        .is_some_and(|cols| {
            let idx = cols.iter().position(|c| {
                c.as_str()
                    .map(|n| n.eq_ignore_ascii_case("rn__"))
                    .unwrap_or(false)
            });
            match idx {
                Some(i) => {
                    cols.remove(i);
                    true
                }
                None => false,
            }
        });
    if !present {
        return;
    }
    // rows 是「列名 → 值」的对象数组：按 key（大小写不敏感）移除
    if let Some(rows) = object.get_mut("rows").and_then(Value::as_array_mut) {
        for row in rows.iter_mut() {
            if let Some(map) = row.as_object_mut() {
                let key = map.keys().find(|k| k.eq_ignore_ascii_case("rn__")).cloned();
                if let Some(key) = key {
                    map.remove(&key);
                }
            }
        }
    }
}

/// 把方言查出来的**表选项**并入 `/tables` 的每个表对象。
///
/// 为什么抽成纯函数：`meta::tables` 产出表清单有**三条**路径（catalog 层级 / schema 层级 /
/// 内核 `DatabaseMetaData`），每条形都要补一次。三处各写一遍早晚会漂，而漏掉一处的后果
/// 已经实测过了：那条路上的「表注释」永远空，用户改完保存明明成功（库里值确实变了），
/// 重开却又是空的 —— 看起来就是"修改表注释没用"。
///
/// 入参 `rows` 是方言 SQL 的结果集：`table_name` 用于配对，其余列名由 SQL 里的
/// `as <JSON 键>` 定死（`engine` / `charset` / `collation` / `comment` /
/// `sortingKey` / `partitionKey`）。**按查到什么补什么**，空串按「没有」处理 ——
/// 各家能拿到的项本来就不同（MySQL 有引擎/排序规则、ClickHouse 还有排序键/分区键、
/// PG/Oracle/SQL Server 只有注释），不硬凑、也不让方言 SQL 里的杂列漏进接口。
pub fn merge_table_options(payload: &mut Value, rows: &[serde_json::Map<String, Value>]) {
    const OPTION_KEYS: [&str; 12] = [
        "engine",
        "charset",
        "collation",
        "comment",
        "sortingKey",
        "partitionKey",
        "createTime",
        "rows",
        "owner",
        "size",
        "tablespace",
        "lastAnalyzed",
    ];
    let mut options: std::collections::HashMap<String, serde_json::Map<String, Value>> =
        std::collections::HashMap::new();
    for row in rows {
        // 配对的列名**必须大小写不敏感**：H2 / Oracle / DB2 的元数据视图回来的是
        // `TABLE_NAME`（DB2 的 `tabname as table_name` 也被折成大写），原样 `get("table_name")`
        // 只有小写列名的方言（MySQL / PG / ClickHouse）能命中 —— 其余方言整行被 continue 跳过，
        // 症状正是「表注释改完保存成功、重开又是空的」（真机实测 H2 / Oracle / DB2 三条全中）。
        let name = row
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case("table_name"))
            .and_then(|(_, value)| value.as_str())
            .unwrap_or("")
            .trim()
            .to_ascii_lowercase();
        if name.is_empty() {
            continue;
        }
        let mut item = serde_json::Map::new();
        for (key, value) in row.iter() {
            let Some(canonical) = OPTION_KEYS.iter().find(|known| known.eq_ignore_ascii_case(key)) else {
                continue;
            };
            let text = value.as_str().unwrap_or("").trim().to_string();
            if !text.is_empty() {
                item.insert((*canonical).to_string(), json!(text));
            }
        }
        options.insert(name, item);
    }
    let Some(list) = payload.as_array_mut() else {
        return;
    };
    for item in list.iter_mut() {
        let Some(object) = item.as_object_mut() else {
            continue;
        };
        let name = object
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_lowercase();
        let Some(extra) = options.get(&name) else {
            continue;
        };
        for (key, value) in extra {
            object.insert(key.clone(), value.clone());
        }
    }
}

#[cfg(test)]
mod table_option_tests {
    use super::*;

    fn row(pairs: &[(&str, &str)]) -> serde_json::Map<String, Value> {
        pairs
            .iter()
            .map(|(key, value)| ((*key).to_string(), json!(*value)))
            .collect()
    }

    /// 表名配对要**大小写不敏感**、方言 SQL 里的杂列不能漏进接口、空串按「没有」处理。
    ///
    /// 这三条正是"改了注释重开还是空"的反面：配对不上 ⇒ 一行都补不进去。
    #[test]
    fn 表选项按表名并入() {
        let mut payload = json!([{ "name": "Orders", "comment": null }, { "name": "users" }]);
        let rows = vec![
            row(&[
                ("table_name", "orders"),
                ("comment", "订单表"),
                ("table_type", "BASE TABLE"),
            ]),
            row(&[("table_name", "USERS"), ("comment", ""), ("engine", "InnoDB")]),
        ];
        merge_table_options(&mut payload, &rows);
        let list = payload.as_array().unwrap();
        assert_eq!(list[0]["comment"], json!("订单表"));
        assert!(list[0].get("table_type").is_none(), "方言 SQL 的杂列漏进了接口");
        // 空串不写：界面据此留空，而不是被一个空字符串顶掉默认值
        assert!(list[1].get("comment").is_none());
        assert_eq!(list[1]["engine"], json!("InnoDB"));
    }

    /// H2 / Oracle / DB2 回来的列名是**大写**（`TABLE_NAME` / `COMMENT`）：
    /// 大小写敏感的取值会让整行被跳过，表注释于是永远补不进去（保存成功、重开仍空）。
    #[test]
    fn 表选项并入认大写列名() {
        let mut payload = json!([{ "name": "demo_t" }, { "name": "bench_src" }]);
        let rows = vec![
            row(&[("TABLE_NAME", "DEMO_T"), ("COMMENT", "1111111111111")]),
            row(&[("TABLE_NAME", "BENCH_SRC"), ("REMARKS", "x")]),
        ];
        merge_table_options(&mut payload, &rows);
        let list = payload.as_array().unwrap();
        assert_eq!(list[0]["comment"], json!("1111111111111"));
        // `REMARKS` 不是已知的表选项键 —— 不能因为大小写不敏感就漏进接口
        assert!(list[1].get("REMARKS").is_none() && list[1].get("remarks").is_none());
    }

    /// 不是数组 / 行里没有 `table_name` 时都要**原样放过**，不能让清单本身挂掉。
    #[test]
    fn 表选项并入的兜底() {
        let mut payload = json!({ "name": "orders" });
        merge_table_options(
            &mut payload,
            &[row(&[("table_name", "orders"), ("comment", "x")])],
        );
        assert_eq!(payload, json!({ "name": "orders" }));

        let mut payload = json!([{ "name": "orders" }]);
        merge_table_options(&mut payload, &[row(&[("table_name", " "), ("comment", "x")])]);
        assert_eq!(payload, json!([{ "name": "orders" }]));
    }
}
