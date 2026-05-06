//! 工具 Trait 定义
//!
//! 定义工具系统的核心接口

use serde_json::Value as JsonValue;
use super::ToolError;

/// 工具执行结果
pub type ToolResult = Result<JsonValue, ToolError>;

/// 工具信息
#[derive(Debug, Clone)]
pub struct ToolInfo {
    /// 工具名称
    pub name: String,
    /// 工具描述
    pub description: String,
    /// 输入参数 JSON Schema
    pub input_schema: JsonValue,
    /// 是否需要权限
    pub requires_permission: bool,
    /// 默认超时时间（毫秒）
    pub default_timeout_ms: u64,
}

impl ToolInfo {
    /// 创建新的工具信息
    pub fn new(
        name: impl Into<String>,
        description: impl Into<String>,
        input_schema: JsonValue,
    ) -> Self {
        Self {
            name: name.into(),
            description: description.into(),
            input_schema,
            requires_permission: false,
            default_timeout_ms: 30000, // 30秒默认超时
        }
    }

    /// 设置需要权限
    pub fn with_permission(mut self) -> Self {
        self.requires_permission = true;
        self
    }

    /// 设置超时时间
    pub fn with_timeout(mut self, timeout_ms: u64) -> Self {
        self.default_timeout_ms = timeout_ms;
        self
    }
}

/// 工具 Trait
///
/// 所有工具必须实现此 trait。
///
/// # 线程安全
///
/// 工具实现必须是 `Send + Sync`，以支持多线程环境。
///
/// # 示例
///
/// ```rust
/// use chenyi_kernel::tools::{Tool, ToolResult, ToolInfo};
/// use serde_json::Value as JsonValue;
///
/// struct MyTool;
///
/// impl Tool for MyTool {
///     fn name(&self) -> &str {
///         "my_tool"
///     }
///
///     fn description(&self) -> &str {
///         "我的自定义工具"
///     }
///
///     fn input_schema(&self) -> JsonValue {
///         serde_json::json!({
///             "type": "object",
///             "properties": {
///                 "input": {
///                     "type": "string",
///                     "description": "输入参数"
///                 }
///             },
///             "required": ["input"]
///         })
///     }
///
///     fn execute(&self, params: JsonValue) -> ToolResult {
///         let input = params["input"].as_str()
///             .ok_or_else(|| chenyi_kernel::tools::ToolError::invalid_params(
///                 "my_tool",
///                 "缺少 input 参数"
///             ))?;
///         
///         Ok(serde_json::json!({
///             "result": format!("处理: {}", input)
///         }))
///     }
/// }
/// ```
pub trait Tool: Send + Sync {
    /// 获取工具名称
    ///
    /// 名称应该是唯一的标识符，推荐使用 snake_case 格式。
    fn name(&self) -> &str;

    /// 获取工具描述
    ///
    /// 描述应该清晰说明工具的功能和用途。
    fn description(&self) -> &str;

    /// 获取输入参数 JSON Schema
    ///
    /// 返回 JSON Schema 格式的参数定义。
    fn input_schema(&self) -> JsonValue;

    /// 执行工具
    ///
    /// # 参数
    ///
    /// * `params` - JSON 格式的输入参数
    ///
    /// # 返回
    ///
    /// 成功返回 JSON 结果，失败返回 ToolError。
    fn execute(&self, params: JsonValue) -> ToolResult;

    /// 获取工具信息
    ///
    /// 默认实现基于其他方法构建 ToolInfo。
    fn info(&self) -> ToolInfo {
        ToolInfo::new(
            self.name(),
            self.description(),
            self.input_schema(),
        )
    }

    /// 验证参数
    ///
    /// 默认实现只检查必需字段，子类可以覆盖实现更复杂的验证。
    fn validate_params(&self, params: &JsonValue) -> Result<(), ToolError> {
        let schema = self.input_schema();
        
        // 检查必需字段
        if let Some(required) = schema.get("required").and_then(|r| r.as_array()) {
            if let Some(properties) = params.as_object() {
                for field in required {
                    if let Some(field_name) = field.as_str() {
                        if !properties.contains_key(field_name) {
                            return Err(ToolError::invalid_params(
                                self.name(),
                                format!("缺少必需参数: {}", field_name),
                            ));
                        }
                    }
                }
            }
        }
        
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_tool_info() {
        let info = ToolInfo::new(
            "test",
            "测试工具",
            serde_json::json!({"type": "object"}),
        );

        assert_eq!(info.name, "test");
        assert_eq!(info.description, "测试工具");
        assert!(!info.requires_permission);
        assert_eq!(info.default_timeout_ms, 30000);

        let info = info.with_permission().with_timeout(5000);
        assert!(info.requires_permission);
        assert_eq!(info.default_timeout_ms, 5000);
    }

    #[test]
    fn test_tool_info_clone() {
        let info = ToolInfo::new("test", "desc", serde_json::json!({}));
        let cloned = info.clone();
        
        assert_eq!(info.name, cloned.name);
    }
}
