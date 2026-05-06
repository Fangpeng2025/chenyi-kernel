//! 数据传输对象 (DTO)

use serde::{Deserialize, Serialize};
use chrono::{DateTime, Utc};

// ==================== 会话相关 ====================

/// 创建会话请求
#[derive(Debug, Deserialize)]
pub struct CreateSessionRequest {
    pub channel: String,
    pub sender: String,
    pub config: Option<SessionConfigDto>,
}

/// 会话配置
#[derive(Debug, Deserialize)]
pub struct SessionConfigDto {
    pub max_tokens: Option<usize>,
    pub compression_threshold: Option<f32>,
}

/// 创建会话响应
#[derive(Debug, Serialize)]
pub struct CreateSessionResponse {
    pub session_id: String,
    pub key: String,
    pub created_at: DateTime<Utc>,
}

/// 发送消息请求
#[derive(Debug, Deserialize)]
pub struct SendMessageRequest {
    pub role: String,
    pub content: String,
}

/// 发送消息响应
#[derive(Debug, Serialize)]
pub struct SendMessageResponse {
    pub message_id: String,
    pub response: MessageDto,
    pub token_usage: TokenUsageDto,
}

/// 消息DTO
#[derive(Debug, Serialize)]
pub struct MessageDto {
    pub role: String,
    pub content: String,
    pub timestamp: DateTime<Utc>,
}

/// Token使用情况
#[derive(Debug, Serialize)]
pub struct TokenUsageDto {
    pub prompt: usize,
    pub completion: usize,
    pub total: usize,
}

// ==================== 记忆相关 ====================

/// 存储记忆请求
#[derive(Debug, Deserialize)]
pub struct StoreMemoryRequest {
    pub content: String,
    pub metadata: Option<serde_json::Value>,
}

/// 存储记忆响应
#[derive(Debug, Serialize)]
pub struct StoreMemoryResponse {
    pub memory_id: String,
    pub embedding_generated: bool,
    pub indexed: bool,
}

/// 检索记忆请求
#[derive(Debug, Deserialize)]
pub struct SearchMemoryRequest {
    pub query: String,
    #[serde(default = "default_search_mode")]
    pub mode: String,
    #[serde(default = "default_limit")]
    pub limit: usize,
    #[serde(default = "default_threshold")]
    pub threshold: f32,
}

fn default_search_mode() -> String { "hybrid".to_string() }
fn default_limit() -> usize { 10 }
fn default_threshold() -> f32 { 0.7 }

/// 检索记忆响应
#[derive(Debug, Serialize)]
pub struct SearchMemoryResponse {
    pub results: Vec<MemoryResultDto>,
    pub total: usize,
    pub search_time_ms: u64,
}

/// 记忆结果
#[derive(Debug, Serialize)]
pub struct MemoryResultDto {
    pub memory_id: String,
    pub content: String,
    pub score: f32,
    pub metadata: serde_json::Value,
}

// ==================== 工具相关 ====================

/// 巧行工具请求
#[derive(Debug, Deserialize)]
pub struct ExecuteToolRequest {
    pub parameters: serde_json::Value,
}

/// 执行工具响应
#[derive(Debug, Serialize)]
pub struct ExecuteToolResponse {
    pub result: serde_json::Value,
    pub execution_time_ms: u64,
    pub status: String,
}

/// 工具信息
#[derive(Debug, Serialize)]
pub struct ToolDto {
    pub name: String,
    pub description: String,
    pub parameters: serde_json::Value,
}

// ==================== 技能相关 ====================

/// 技能信息
#[derive(Debug, Serialize)]
pub struct SkillDto {
    pub name: String,
    pub version: String,
    pub description: String,
    pub enabled: bool,
}
