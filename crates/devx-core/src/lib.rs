//! # devx-core —— DevX 内核
//!
//! 内核**只有逻辑，没有任何传输与界面**：不认识 HTTP、不认识 stdout 协议、不认识窗口。
//! 四个壳（桌面 / Web / CLI / MCP）都只依赖本 crate 的 `DevXEngine`。
//!
//! ```text
//!  壳：src-tauri / devx-cli / devx-mcp / devx-web
//!        └──────────────┬──────────────┘
//!              DevXEngine（本 crate）
//!        ┌──────────────┴──────────────┐
//!   safety 闸门   drivers 驱动   storage 元数据库
//!        └──────────────┬──────────────┘
//!   ConnectionKind（由 plugins/connection-types/*.yaml 编译期生成）
//! ```

mod agent;
mod cancel;
mod drivers;
mod engine;
mod bootstrap;
mod error;
mod es;
mod kind;
// 字段脱敏：大模型 / MCP / 表格三个出口共用一套规则与算法（见模块文档）
pub mod mask;
pub mod secret;
mod mongo;
// 对外公开：壳层要往同一个应用目录里放自己的产物（导出文件、备份），
// 而 `DEVX_HOME` 的重定向规则只能有一份 —— 各自再实现一遍，迟早有一处漏了那个环境变量。
pub mod ops;
pub mod ops_metrics;
pub mod ops_rdp;
pub mod paths;
mod redis;
mod safety;
mod sql;
mod statement;
mod storage;
// SSH 隧道：连接是否要经跳板机，是「连数据库」这件事的一部分，
// 所以放在内核 —— 四个壳共用同一套行为（见模块文档）。
pub mod tunnel;
mod types;

pub use agent::{
    availability_all, bundled_native_auth_dir, driver_artifact_url, driver_artifact_url_with_base,
    driver_dir, driver_dirs, driver_jar_name, driver_upload_target, has_host_for, hide_console,
    install_driver_jar, installed_driver_jars, driver_mirror_base, native_arch, AgentAvailability,
    AgentHost, AgentHostSpec, AGENTS_DIR_ENV, MAVEN_CENTRAL,
};
pub use cancel::{CancelRegistry, CancelToken};
pub use drivers::{
    builtin_kinds, unimplemented_driver, Driver, DriverRegistry, LoadDataCall, PreparedBatchCall,
    QueryCall, TxAction,
};
pub use engine::{DriverEntry, DriverReport, DevXEngine, RuntimeSummary};
pub use error::{query_error, DevXError, ErrorCode, ErrorPayload, Result};
pub use kind::{
    ArgStyle, BackupCli, Capabilities, McpMode, RuntimeMode, RuntimeProtocol, TypeDescriptor,
    TypeTraits,
};
pub mod scope_sql;
pub use safety::SafetyPolicy;
pub use sql::StatementKind;
// 语句判定按协议分派：壳层拿到的 statementKind 也是由这里判出来的
pub use statement::{classify, is_read_only, split_statements, statement_count};
// `global_store` / `install_global_store`：AI 设置这类"环境式"读写要按需取主库句柄，
// 句柄由壳层在启动时显式装一次（不在 Store 构造里自动装，否则单测的内存库会互相串）。
pub use bootstrap::InitReport;
pub use storage::{
    global_store, install_global_store, AiChangeRow, AiEventRow, AiExampleRow, AiGlossaryRow,
    AiJobRow, AiMemoryRow, AiMessageRow, AiModelRow, AiQualityRuleRow, AiSettingsRow, AiTaskRow,
    AiThreadRow, AiUsageRow, DbStats, KbDocRow, KbInfoRow, KbVectorRow, Store,
};
pub use types::{
    AccessContext, BlobBytes, CellValue, ColumnDetail, ColumnMeta, ConnectReport, ConnectionConfig,
    ConnectionRecord, HistoryEntry, HistoryStatus, NewHistoryEntry, QueryOptions, QueryRequest,
    QueryResult, SchemaCacheInfo, TableInfo, TableKind, BLOB_MAX_BYTES, EXTRA_SHADOW_FOR,
};

// `ConnectionKind` 及全部类型元数据由 build.rs 从 YAML 生成，直接展开到 crate 根。
// （用普通注释而非文档注释：rustdoc 不为宏展开生成文档）
include!(concat!(env!("OUT_DIR"), "/connection_types.rs"));

/// 生成一个执行 id（壳层在发起前先拿到，用于取消与前端关联）。
pub fn new_execution_id() -> String {
    storage::new_id("exec")
}

/// 内核版本（与 Cargo 包版本一致，供壳层显示）。
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

#[cfg(test)]
mod backup_cli_tests {
    use super::*;

    /// 命令行备份规格**按方言族继承**：同族品牌不该各自手写一张表。
    #[test]
    fn 命令行备份按方言族继承() {
        assert_eq!(ConnectionKind::Mysql.backup_cli().unwrap().tool, "mysqldump");
        assert_eq!(ConnectionKind::Tidb.backup_cli().unwrap().tool, "mysqldump");
        assert_eq!(ConnectionKind::Databend.backup_cli().unwrap().tool, "mysqldump");
        assert_eq!(ConnectionKind::Risingwave.backup_cli().unwrap().tool, "pg_dump");
        // 金仓 / 达梦用自家客户端，**不**跟随族代表（PG / Oracle）
        assert_eq!(ConnectionKind::Kingbase.backup_cli().unwrap().tool, "sys_dump");
        assert_eq!(ConnectionKind::Dm.backup_cli().unwrap().tool, "dexp");
        // 没有共识本机客户端的类型如实 None —— 界面据此建议「改用内置引擎」
        assert!(ConnectionKind::H2.backup_cli().is_none());
        assert!(ConnectionKind::Db2.backup_cli().is_none());
        assert!(ConnectionKind::Clickhouse.backup_cli().is_none());
        assert!(ConnectionKind::Duckdb.backup_cli().is_none());
        // NoSQL 不走命令行备份
        for kind in ConnectionKind::ALL {
            if !kind.is_jdbc() && kind.key() != "sqlite" {
                assert!(
                    kind.backup_cli().is_none(),
                    "{} 不该有命令行备份规格",
                    kind.key()
                );
            }
        }
    }

    /// 命令模板必须带 `{filePath}` —— 少了它备份会写进标准输出，
    /// 结果就是「命令成功、日志漂亮、备份文件永远是空的」。
    #[test]
    fn 备份命令模板带文件占位符() {
        for kind in ConnectionKind::ALL {
            let Some(cli) = kind.backup_cli() else { continue };
            assert!(
                cli.dump_hint.contains("{filePath}"),
                "{} 的备份命令没有 {{filePath}}：{}",
                kind.key(),
                cli.dump_hint
            );
            assert!(
                cli.restore_hint.contains("{filePath}"),
                "{} 的还原命令没有 {{filePath}}：{}",
                kind.key(),
                cli.restore_hint
            );
        }
    }
}
