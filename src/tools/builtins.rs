//! 内置工具实现
//!
//! 提供常用的示例工具

use chrono::{DateTime, Local, Utc};
use serde_json::Value as JsonValue;

use super::{Tool, ToolError, ToolInfo, ToolResult};

/// 时间工具
///
/// 获取当前时间和日期信息。
///
/// # 功能
///
/// - 获取当前本地时间
/// - 获取当前 UTC 时间
/// - 自定义时间格式
///
/// # 示例
///
/// ```rust
/// use chenyi_kernel::tools::builtins::TimeTool;
///
/// let tool = TimeTool::new();
///
/// // 获取本地时间
/// let result = tool.execute(serde_json::json!({
///     "timezone": "local"
/// }))?;
///
/// // 获取 UTC 时间
/// let result = tool.execute(serde_json::json!({
///     "timezone": "utc"
/// }))?;
/// ```
#[derive(Debug, Clone)]
pub struct TimeTool {
    /// 默认时区
    default_timezone: String,
}

impl TimeTool {
    /// 创建新的时间工具
    pub fn new() -> Self {
        Self {
            default_timezone: "local".to_string(),
        }
    }

    /// 设置默认时区
    pub fn with_timezone(mut self, timezone: impl Into<String>) -> Self {
        self.default_timezone = timezone.into();
        self
    }

    /// 格式化时间
    fn format_time(&self, timezone: &str, format: Option<&str>) -> JsonValue {
        let now = Local::now();
        let utc_now = Utc::now();

        let default_format = "%Y-%m-%d %H:%M:%S";
        let fmt = format.unwrap_or(default_format);

        let (dt, tz_name): (DateTime<Local>, &str) = match timezone.to_lowercase().as_str() {
            "utc" => return serde_json::json!({
                "timezone": "UTC",
                "timestamp": utc_now.timestamp(),
                "datetime": utc_now.format(fmt).to_string(),
                "iso8601": utc_now.to_rfc3339(),
            }),
            "local" | _ => (now, "Local"),
        };

        serde_json::json!({
            "timezone": tz_name,
            "timestamp": dt.timestamp(),
            "datetime": dt.format(fmt).to_string(),
            "iso8601": dt.to_rfc3339(),
        })
    }
}

impl Default for TimeTool {
    fn default() -> Self {
        Self::new()
    }
}

impl Tool for TimeTool {
    fn name(&self) -> &str {
        "time"
    }

    fn description(&self) -> &str {
        "获取当前时间和日期信息。支持本地时间和UTC时间，可自定义输出格式。"
    }

    fn input_schema(&self) -> JsonValue {
        serde_json::json!({
            "type": "object",
            "properties": {
                "timezone": {
                    "type": "string",
                    "enum": ["local", "utc"],
                    "description": "时区选择：local（本地时间）或 utc（协调世界时）",
                    "default": "local"
                },
                "format": {
                    "type": "string",
                    "description": "时间格式字符串（遵循 chrono 格式规范），默认为 '%Y-%m-%d %H:%M:%S'",
                    "default": "%Y-%m-%d %H:%M:%S"
                }
            }
        })
    }

    fn execute(&self, params: JsonValue) -> ToolResult {
        let timezone = params
            .get("timezone")
            .and_then(|v| v.as_str())
            .unwrap_or(&self.default_timezone);

        let format = params.get("format").and_then(|v| v.as_str());

        Ok(self.format_time(timezone, format))
    }

    fn info(&self) -> ToolInfo {
        ToolInfo::new(self.name(), self.description(), self.input_schema())
            .with_timeout(5000) // 5秒超时足够
    }
}

/// 回显工具
///
/// 回显输入消息，常用于测试和调试。
///
/// # 功能
///
/// - 回显文本消息
/// - 可选添加前缀
/// - 支持消息变换（大写、小写、反转）
///
/// # 示例
///
/// ```rust
/// use chenyi_kernel::tools::builtins::EchoTool;
///
/// let tool = EchoTool::new();
///
/// // 简单回显
/// let result = tool.execute(serde_json::json!({
///     "message": "Hello, World!"
/// }))?;
///
/// // 带变换的回显
/// let result = tool.execute(serde_json::json!({
///     "message": "Hello",
///     "transform": "uppercase"
/// }))?;
/// ```
#[derive(Debug, Clone)]
pub struct EchoTool {
    /// 默认前缀
    default_prefix: Option<String>,
}

impl EchoTool {
    /// 创建新的回显工具
    pub fn new() -> Self {
        Self { default_prefix: None }
    }

    /// 设置默认前缀
    pub fn with_prefix(mut self, prefix: impl Into<String>) -> Self {
        self.default_prefix = Some(prefix.into());
        self
    }

    /// 应用文本变换
    fn apply_transform(&self, text: &str, transform: &str) -> String {
        match transform.to_lowercase().as_str() {
            "uppercase" | "upper" => text.to_uppercase(),
            "lowercase" | "lower" => text.to_lowercase(),
            "reverse" => text.chars().rev().collect(),
            "capitalize" => {
                let mut chars = text.chars();
                match chars.next() {
                    None => String::new(),
                    Some(first) => first.to_uppercase().chain(chars).collect(),
                }
            }
            _ => text.to_string(),
        }
    }
}

impl Default for EchoTool {
    fn default() -> Self {
        Self::new()
    }
}

impl Tool for EchoTool {
    fn name(&self) -> &str {
        "echo"
    }

    fn description(&self) -> &str {
        "回显输入消息。支持添加前缀和文本变换（大写、小写、反转、首字母大写）。"
    }

    fn input_schema(&self) -> JsonValue {
        serde_json::json!({
            "type": "object",
            "properties": {
                "message": {
                    "type": "string",
                    "description": "要回显的消息内容"
                },
                "prefix": {
                    "type": "string",
                    "description": "可选的消息前缀"
                },
                "transform": {
                    "type": "string",
                    "enum": ["uppercase", "lowercase", "reverse", "capitalize"],
                    "description": "文本变换方式：uppercase（大写）、lowercase（小写）、reverse（反转）、capitalize（首字母大写）"
                }
            },
            "required": ["message"]
        })
    }

    fn execute(&self, params: JsonValue) -> ToolResult {
        // 获取消息
        let message = params
            .get("message")
            .and_then(|v| v.as_str())
            .ok_or_else(|| ToolError::invalid_params("echo", "缺少 message 参数"))?;

        // 应用变换
        let transformed = params
            .get("transform")
            .and_then(|v| v.as_str())
            .map(|t| self.apply_transform(message, t))
            .unwrap_or_else(|| message.to_string());

        // 添加前缀
        let prefix = params
            .get("prefix")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string())
            .or_else(|| self.default_prefix.clone());

        let result = match prefix {
            Some(p) => format!("{}{}", p, transformed),
            None => transformed,
        };

        Ok(serde_json::json!({
            "echo": result,
            "original": message,
            "length": result.len(),
        }))
    }

    fn info(&self) -> ToolInfo {
        ToolInfo::new(self.name(), self.description(), self.input_schema())
            .with_timeout(1000) // 1秒超时
    }
}

/// 计算器工具
///
/// 执行基本的数学运算。
///
/// # 功能
///
/// - 四则运算（加减乘除）
/// - 幂运算
/// - 取模运算
///
/// # 示例
///
/// ```rust
/// use chenyi_kernel::tools::builtins::CalculatorTool;
///
/// let tool = CalculatorTool::new();
///
/// let result = tool.execute(serde_json::json!({
///     "operation": "add",
///     "a": 10,
///     "b": 5
/// }))?;
/// ```
#[derive(Debug, Clone)]
pub struct CalculatorTool;

impl CalculatorTool {
    /// 创建新的计算器工具
    pub fn new() -> Self {
        Self
    }
}

impl Default for CalculatorTool {
    fn default() -> Self {
        Self::new()
    }
}

impl Tool for CalculatorTool {
    fn name(&self) -> &str {
        "calculator"
    }

    fn description(&self) -> &str {
        "执行基本数学运算：加法、减法、乘法、除法、幂运算、取模。"
    }

    fn input_schema(&self) -> JsonValue {
        serde_json::json!({
            "type": "object",
            "properties": {
                "operation": {
                    "type": "string",
                    "enum": ["add", "subtract", "multiply", "divide", "power", "modulo"],
                    "description": "运算类型"
                },
                "a": {
                    "type": "number",
                    "description": "第一个操作数"
                },
                "b": {
                    "type": "number",
                    "description": "第二个操作数"
                }
            },
            "required": ["operation", "a", "b"]
        })
    }

    fn execute(&self, params: JsonValue) -> ToolResult {
        let operation = params
            .get("operation")
            .and_then(|v| v.as_str())
            .ok_or_else(|| ToolError::invalid_params("calculator", "缺少 operation 参数"))?;

        let a = params
            .get("a")
            .and_then(|v| v.as_f64())
            .ok_or_else(|| ToolError::invalid_params("calculator", "缺少 a 参数或格式错误"))?;

        let b = params
            .get("b")
            .and_then(|v| v.as_f64())
            .ok_or_else(|| ToolError::invalid_params("calculator", "缺少 b 参数或格式错误"))?;

        let result = match operation {
            "add" => a + b,
            "subtract" => a - b,
            "multiply" => a * b,
            "divide" => {
                if b == 0.0 {
                    return Err(ToolError::execution_failed("calculator", "除数不能为零"));
                }
                a / b
            }
            "power" => a.powf(b),
            "modulo" => {
                if b == 0.0 {
                    return Err(ToolError::execution_failed("calculator", "取模运算的除数不能为零"));
                }
                a % b
            }
            _ => {
                return Err(ToolError::invalid_params(
                    "calculator",
                    format!("未知的运算类型: {}", operation),
                ));
            }
        };

        Ok(serde_json::json!({
            "operation": operation,
            "a": a,
            "b": b,
            "result": result,
        }))
    }

    fn info(&self) -> ToolInfo {
        ToolInfo::new(self.name(), self.description(), self.input_schema())
            .with_timeout(1000)
    }
}

/// 注册所有内置工具
pub fn register_builtin_tools(registry: &crate::tools::ToolRegistry) {
    use std::sync::Arc;
    
    registry.register(Arc::new(TimeTool::new()));
    registry.register(Arc::new(EchoTool::new()));
    registry.register(Arc::new(CalculatorTool::new()));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_time_tool_local() {
        let tool = TimeTool::new();
        let result = tool.execute(serde_json::json!({"timezone": "local"})).unwrap();

        assert!(result.get("datetime").is_some());
        assert!(result.get("timestamp").is_some());
        assert!(result.get("iso8601").is_some());
    }

    #[test]
    fn test_time_tool_utc() {
        let tool = TimeTool::new();
        let result = tool.execute(serde_json::json!({"timezone": "utc"})).unwrap();

        assert_eq!(result.get("timezone").unwrap().as_str().unwrap(), "UTC");
    }

    #[test]
    fn test_time_tool_custom_format() {
        let tool = TimeTool::new();
        let result = tool.execute(serde_json::json!({
            "timezone": "local",
            "format": "%Y-%m-%d"
        })).unwrap();

        let datetime = result.get("datetime").unwrap().as_str().unwrap();
        // 格式应为 YYYY-MM-DD
        assert!(datetime.len() <= 10);
    }

    #[test]
    fn test_echo_tool_basic() {
        let tool = EchoTool::new();
        let result = tool.execute(serde_json::json!({"message": "Hello"})).unwrap();

        assert_eq!(result.get("echo").unwrap().as_str().unwrap(), "Hello");
        assert_eq!(result.get("original").unwrap().as_str().unwrap(), "Hello");
        assert_eq!(result.get("length").unwrap().as_u64().unwrap(), 5);
    }

    #[test]
    fn test_echo_tool_with_prefix() {
        let tool = EchoTool::new().with_prefix("[ECHO] ");
        let result = tool.execute(serde_json::json!({"message": "Hello"})).unwrap();

        assert_eq!(result.get("echo").unwrap().as_str().unwrap(), "[ECHO] Hello");
    }

    #[test]
    fn test_echo_tool_transform() {
        let tool = EchoTool::new();

        // 大写
        let result = tool.execute(serde_json::json!({
            "message": "hello",
            "transform": "uppercase"
        })).unwrap();
        assert_eq!(result.get("echo").unwrap().as_str().unwrap(), "HELLO");

        // 小写
        let result = tool.execute(serde_json::json!({
            "message": "HELLO",
            "transform": "lowercase"
        })).unwrap();
        assert_eq!(result.get("echo").unwrap().as_str().unwrap(), "hello");

        // 反转
        let result = tool.execute(serde_json::json!({
            "message": "abc",
            "transform": "reverse"
        })).unwrap();
        assert_eq!(result.get("echo").unwrap().as_str().unwrap(), "cba");

        // 首字母大写
        let result = tool.execute(serde_json::json!({
            "message": "hello world",
            "transform": "capitalize"
        })).unwrap();
        assert_eq!(result.get("echo").unwrap().as_str().unwrap(), "Hello world");
    }

    #[test]
    fn test_echo_tool_missing_message() {
        let tool = EchoTool::new();
        let result = tool.execute(serde_json::json!({}));

        assert!(result.is_err());
        match result.unwrap_err() {
            ToolError::InvalidParameters { tool, message } => {
                assert_eq!(tool, "echo");
                assert!(message.contains("message"));
            }
            _ => panic!("Expected InvalidParameters error"),
        }
    }

    #[test]
    fn test_calculator_tool() {
        let tool = CalculatorTool::new();

        // 加法
        let result = tool.execute(serde_json::json!({
            "operation": "add",
            "a": 10,
            "b": 5
        })).unwrap();
        assert_eq!(result.get("result").unwrap().as_f64().unwrap(), 15.0);

        // 减法
        let result = tool.execute(serde_json::json!({
            "operation": "subtract",
            "a": 10,
            "b": 5
        })).unwrap();
        assert_eq!(result.get("result").unwrap().as_f64().unwrap(), 5.0);

        // 乘法
        let result = tool.execute(serde_json::json!({
            "operation": "multiply",
            "a": 10,
            "b": 5
        })).unwrap();
        assert_eq!(result.get("result").unwrap().as_f64().unwrap(), 50.0);

        // 除法
        let result = tool.execute(serde_json::json!({
            "operation": "divide",
            "a": 10,
            "b": 5
        })).unwrap();
        assert_eq!(result.get("result").unwrap().as_f64().unwrap(), 2.0);

        // 幂运算
        let result = tool.execute(serde_json::json!({
            "operation": "power",
            "a": 2,
            "b": 3
        })).unwrap();
        assert_eq!(result.get("result").unwrap().as_f64().unwrap(), 8.0);

        // 取模
        let result = tool.execute(serde_json::json!({
            "operation": "modulo",
            "a": 10,
            "b": 3
        })).unwrap();
        assert_eq!(result.get("result").unwrap().as_f64().unwrap(), 1.0);
    }

    #[test]
    fn test_calculator_divide_by_zero() {
        let tool = CalculatorTool::new();
        let result = tool.execute(serde_json::json!({
            "operation": "divide",
            "a": 10,
            "b": 0
        }));

        assert!(result.is_err());
    }

    #[test]
    fn test_tool_info() {
        let time_tool = TimeTool::new();
        let info = time_tool.info();

        assert_eq!(info.name, "time");
        assert!(!info.description.is_empty());
        assert_eq!(info.default_timeout_ms, 5000);

        let echo_tool = EchoTool::new();
        let info = echo_tool.info();

        assert_eq!(info.name, "echo");
        assert_eq!(info.default_timeout_ms, 1000);
    }
}
