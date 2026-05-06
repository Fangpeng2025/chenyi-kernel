//! 健康检查处理器

use axum::Json;
use serde_json::json;

/// 健康检查
pub async fn health_check() -> Json<serde_json::Value> {
    Json(json!({
        "status": "ok",
        "service": "chenyi-agent",
        "version": "0.1.0"
    }))
}

/// 就绪检查
pub async fn readiness_check() -> Json<serde_json::Value> {
    Json(json!({
        "ready": true,
        "checks": {
            "database": "ok",
            "memory": "ok"
        }
    }))
}
