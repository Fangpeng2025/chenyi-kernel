//! 工具系统错误定义

use std::time::Duration;
use thiserror::Error;

/// 工具执行错误
#[derive(Debug, Error, Clone)]
pub enum ToolError {
    /// 工具未找到
    #[error("Tool not found: {0}")]
    NotFound(String),

    /// 参数验证失败
    #[error("Invalid parameters for tool '{tool}': {message}")]
    InvalidParameters {
        tool: String,
        message: String,
    },

    /// 执行超时
    #[error("Tool '{tool}' execution timed out after {timeout:?}")]
    Timeout {
        tool: String,
        timeout: Duration,
    },

    /// 执行失败
    #[error("Tool '{tool}' execution failed: {message}")]
    ExecutionFailed {
        tool: String,
        message: String,
    },

    /// 重试次数耗尽
    #[error("Tool '{tool}' failed after {attempts} attempts: {last_error}")]
    RetryExhausted {
        tool: String,
        attempts: u32,
        last_error: String,
    },

    /// JSON 解析错误
    #[error("JSON error: {0}")]
    JsonError(String),

    /// 缓存错误
    #[error("Cache error: {0}")]
    CacheError(String),

    /// 通用错误
    #[error("{0}")]
    Other(String),
}

impl ToolError {
    /// 创建工具未找到错误
    pub fn not_found(name: impl Into<String>) -> Self {
        Self::NotFound(name.into())
    }

    /// 创建参数错误
    pub fn invalid_params(tool: impl Into<String>, message: impl Into<String>) -> Self {
        Self::InvalidParameters {
            tool: tool.into(),
            message: message.into(),
        }
    }

    /// 创建超时错误
    pub fn timeout(tool: impl Into<String>, timeout: Duration) -> Self {
        Self::Timeout {
            tool: tool.into(),
            timeout,
        }
    }

    /// 创建执行失败错误
    pub fn execution_failed(tool: impl Into<String>, message: impl Into<String>) -> Self {
        Self::ExecutionFailed {
            tool: tool.into(),
            message: message.into(),
        }
    }

    /// 创建重试耗尽错误
    pub fn retry_exhausted(
        tool: impl Into<String>,
        attempts: u32,
        last_error: impl Into<String>,
    ) -> Self {
        Self::RetryExhausted {
            tool: tool.into(),
            attempts,
            last_error: last_error.into(),
        }
    }

    /// 检查是否可重试
    pub fn is_retryable(&self) -> bool {
        matches!(self, Self::Timeout { .. } | Self::ExecutionFailed { .. })
    }
}

impl From<serde_json::Error> for ToolError {
    fn from(err: serde_json::Error) -> Self {
        Self::JsonError(err.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_error_creation() {
        let err = ToolError::not_found("test_tool");
        assert!(err.to_string().contains("test_tool"));

        let err = ToolError::invalid_params("tool1", "missing field");
        assert!(err.to_string().contains("tool1"));
        assert!(err.to_string().contains("missing field"));
    }

    #[test]
    fn test_is_retryable() {
        let err = ToolError::timeout("tool", Duration::from_secs(10));
        assert!(err.is_retryable());

        let err = ToolError::not_found("tool");
        assert!(!err.is_retryable());
    }
}
