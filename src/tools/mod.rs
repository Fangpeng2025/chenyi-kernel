//! # 工具系统模块
//!
//! 提供可扩展的工具框架，支持：
//! - 工具注册与管理
//! - 执行超时控制
//! - 错误处理与重试
//! - 执行结果缓存
//!
//! ## 示例
//!
//! ```rust
//! use chenyi_kernel::tools::{ToolRegistry, ToolExecutor, builtins::{TimeTool, EchoTool}};
//! use std::sync::Arc;
//!
//! // 创建注册表
//! let registry = ToolRegistry::new();
//!
//! // 注册工具
//! registry.register(Arc::new(TimeTool::new()));
//! registry.register(Arc::new(EchoTool::new()));
//!
//! // 创建执行器
//! let executor = ToolExecutor::new(Arc::new(registry));
//!
//! // 执行工具
//! let result = executor.execute("time", serde_json::json!({})).await?;
//! ```

mod error;
mod traits;
mod registry;
mod executor;
pub mod builtins;

pub use error::ToolError;
pub use traits::{Tool, ToolInfo, ToolResult};
pub use registry::ToolRegistry;
pub use executor::{ToolExecutor, ExecutorConfig};

/// 工具系统的预lude
pub mod prelude {
    pub use crate::tools::{Tool, ToolRegistry, ToolExecutor, ToolError, ToolResult, ToolInfo};
}
