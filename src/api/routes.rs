//! API路由定义

use axum::{
    routing::{get, post},
    Router,
};
use tower_http::cors::{Any, CorsLayer};

use super::handlers;

/// 创建API路由
pub fn create_routes() -> Router {
    Router::new()
        // 健康检查
        .route("/health", get(handlers::health::health_check))
        .route("/ready", get(handlers::health::readiness_check))
        
        // 会话管理
        .route("/api/v1/session", post(handlers::session::create_session))
        .route("/api/v1/session/:id/messages", post(handlers::session::send_message))
        .route("/api/v1/session/:id/messages", get(handlers::session::get_messages))
        .route("/api/v1/session/:id/compact", post(handlers::session::compact_session))
        
        // 记忆检索
        .route("/api/v1/memory", post(handlers::memory::store_memory))
        .route("/api/v1/memory/search", post(handlers::memory::search_memory))
        
        // 工具调用
        .route("/api/v1/tools", get(handlers::tools::list_tools))
        .route("/api/v1/tools/:name/execute", post(handlers::tools::execute_tool))
        
        // 技能管理
        .route("/api/v1/skills", get(handlers::skills::list_skills))
        .route("/api/v1/skills/:name/load", post(handlers::skills::load_skill))
        
        // CORS支持
        .layer(CorsLayer::new().allow_origin(Any))
}
