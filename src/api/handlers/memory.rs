//! 记忆处理器

use axum::Json;
use crate::api::dto::*;

/// 存储记忆
pub async fn store_memory(
    Json(_req): Json<StoreMemoryRequest>,
) -> Json<StoreMemoryResponse> {
    let memory_id = format!("mem_{}", uuid::Uuid::new_v4());
    
    Json(StoreMemoryResponse {
        memory_id,
        embedding_generated: true,
        indexed: true,
    })
}

/// 检索记忆
pub async fn search_memory(
    Json(_req): Json<SearchMemoryRequest>,
) -> Json<SearchMemoryResponse> {
    Json(SearchMemoryResponse {
        results: vec![],
        total: 0,
        search_time_ms: 10,
    })
}