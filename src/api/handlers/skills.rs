//! 技能处理器

use axum::{extract::Path, Json};

/// 列出所有技能
pub async fn list_skills() -> Json<serde_json::Value> {
    Json(serde_json::json!({
        "skills": [
            {
                "name": "code-review",
                "version": "1.0.0",
                "description": "代码审查技能",
                "enabled": true
            }
        ]
    }))
}

/// 加载技能
pub async fn load_skill(
    Path(skill_name): Path<String>,
) -> Json<serde_json::Value> {
    Json(serde_json::json!({
        "loaded": true,
        "skill": {
            "name": skill_name,
            "version": "1.0.0"
        }
    }))
}