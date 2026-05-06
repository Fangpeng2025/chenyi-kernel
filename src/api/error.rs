//! API错误处理

use serde_json::json;
use thiserror::Error;

/// API错误类型
#[derive(Debug, Error)]
pub enum ApiError {
    #[error("会话不存在: {0}")]
    SessionNotFound(String),
    
    #[error("工具不存在: {0}")]
    ToolNotFound(String),
    
    #[error("技能不存在: {0}")]
    SkillNotFound(String),
    
    #[error("未授权访问")]
    Unauthorized,
    
    #[error("无效请求: {0}")]
    InvalidRequest(String),
    
    #[error("内部错误: {0}")]
    InternalError(String),
}

/// API响应结果
pub type ApiResult<T> = Result<T, ApiError>;

impl ApiError {
    /// 获取错误码
    pub fn code(&self) -> u16 {
        match self {
            ApiError::SessionNotFound(_) => 1003,
            ApiError::ToolNotFound(_) => 1004,
            ApiError::SkillNotFound(_) => 1005,
            ApiError::Unauthorized => 1002,
            ApiError::InvalidRequest(_) => 1001,
            ApiError::InternalError(_) => 2001,
        }
    }
    
    /// 获取HTTP状态码
    pub fn status_code(&self) -> u16 {
        match self {
            ApiError::SessionNotFound(_) => 404,
            ApiError::ToolNotFound(_) => 404,
            ApiError::SkillNotFound(_) => 404,
            ApiError::Unauthorized => 401,
            ApiError::InvalidRequest(_) => 400,
            ApiError::InternalError(_) => 500,
        }
    }
    
    /// 转换为JSON响应
    pub fn to_json(&self) -> serde_json::Value {
        json!({
            "error": {
                "code": self.code(),
                "message": self.to_string()
            }
        })
    }
}