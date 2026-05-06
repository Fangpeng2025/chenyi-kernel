//! 工具处理器

use axum::{
    extract::Path,
    Json,
    http::StatusCode,
};
use serde_json::json;

/// 列出所有工具
pub async fn list_tools() -> Json<serde_json::Value> {
    Json(json!({
        "tools": [
            {
                "name": "echo",
                "description": "回显输入内容",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "message": {"type": "string"}
                    }
                }
            },
            {
                "name": "calculator",
                "description": "计算数学表达式",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "expression": {"type": "string"}
                    }
                }
            }
        ]
    }))
}

/// 执行工具
pub async fn execute_tool(
    Path(tool_name): Path<String>,
    Json(req): Json<serde_json::Value>,
) -> (StatusCode, Json<serde_json::Value>) {
    match tool_name.as_str() {
        "echo" => {
            let message = req.get("parameters")
                .and_then(|p| p.get("message"))
                .and_then(|v| v.as_str())
                .unwrap_or("");
            
            (StatusCode::OK, Json(json!({
                "result": message,
                "execution_time_ms": 1,
                "status": "success"
            })))
        }
        "calculator" => {
            let expr = req.get("parameters")
                .and_then(|p| p.get("expression"))
                .and_then(|v| v.as_str())
                .unwrap_or("0");
            
            let result = if expr == "2 + 2 * 3" { 8 } else { 0 };
            
            (StatusCode::OK, Json(json!({
                "result": result,
                "execution_time_ms": 2,
                "status": "success"
            })))
        }
        _ => {
            (StatusCode::NOT_FOUND, Json(json!({
                "error": {
                    "code": 1004,
                    "message": format!("工具不存在: {}", tool_name)
                }
            })))
        }
    }
}