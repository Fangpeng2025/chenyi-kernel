//! 会话处理器

use axum::{extract::Path, Json};
use crate::api::dto::*;
use crate::api::error::ApiResult;
use chrono::Utc;

/// 创建会话
pub async fn create_session(
    Json(_req): Json<CreateSessionRequest>,
) -> Json<CreateSessionResponse> {
    let session_id = format!("sess_{}", uuid::Uuid::new_v4());
    let key = format!("{}:{}", _req.channel, _req.sender);
    
    Json(CreateSessionResponse {
        session_id,
        key,
        created_at: Utc::now(),
    })
}

/// 发送消息
pub async fn send_message(
    Path(_session_id): Path<String>,
    Json(_req): Json<SendMessageRequest>,
) -> Json<SendMessageResponse> {
    let message_id = format!("msg_{}", uuid::Uuid::new_v4());
    
    Json(SendMessageResponse {
        message_id,
        response: MessageDto {
            role: "assistant".to_string(),
            content: "收到消息，正在处理...".to_string(),
            timestamp: Utc::now(),
        },
        token_usage: TokenUsageDto {
            prompt: 10,
            completion: 20,
            total: 30,
        },
    })
}

/// 获取会话历史
pub async fn get_messages(
    Path(_session_id): Path<String>,
) -> Json<serde_json::Value> {
    Json(serde_json::json!({
        "messages": [],
        "total": 0,
        "has_more": false
    }))
}

/// 压缩会话
pub async fn compact_session(
    Path(_session_id): Path<String>,
) -> Json<serde_json::Value> {
    Json(serde_json::json!({
        "compacted": true,
        "summary": "会话已压缩",
        "messages_removed": 5,
        "tokens_saved": 100
    }))
}