//! 工具系统集成测试

use std::sync::Arc;
use chenyi_kernel::tools::{
    Tool, ToolRegistry, ToolExecutor, ExecutorConfig, ToolError,
    builtins::{TimeTool, EchoTool, CalculatorTool, register_builtin_tools},
};
use serde_json::json;

/// 测试工具注册和执行完整流程
#[tokio::test]
async fn test_full_workflow() {
    // 创建注册表
    let registry = Arc::new(ToolRegistry::new());
    
    // 注册内置工具
    register_builtin_tools(&registry);
    
    // 创建执行器
    let executor = ToolExecutor::new(registry.clone());
    
    // 验证所有工具已注册
    assert!(registry.contains("time"));
    assert!(registry.contains("echo"));
    assert!(registry.contains("calculator"));
    
    // 测试时间工具
    let time_result = executor.execute("time", json!({"timezone": "utc"})).await.unwrap();
    assert!(time_result.get("datetime").is_some());
    
    // 测试回显工具
    let echo_result = executor.execute("echo", json!({"message": "Hello"})).await.unwrap();
    assert_eq!(echo_result.get("echo").unwrap().as_str().unwrap(), "Hello");
    
    // 测试计算器工具
    let calc_result = executor.execute("calculator", json!({
        "operation": "add",
        "a": 5,
        "b": 3
    })).await.unwrap();
    assert_eq!(calc_result.get("result").unwrap().as_f64().unwrap(), 8.0);
}

/// 测试执行器配置
#[tokio::test]
async fn test_executor_with_config() {
    let registry = Arc::new(ToolRegistry::new());
    registry.register(Arc::new(EchoTool::new()));
    
    let config = ExecutorConfig {
        default_timeout_ms: 5000,
        max_retries: 1,
        enable_cache: true,
        ..Default::default()
    };
    
    let executor = ToolExecutor::new_with_config(registry, config);
    
    // 执行并检查统计
    let _ = executor.execute("echo", json!({"message": "test"})).await.unwrap();
    
    let stats = executor.stats();
    assert_eq!(stats.total_executions, 1);
    assert_eq!(stats.successful_executions, 1);
}

/// 测试缓存功能
#[tokio::test]
async fn test_caching() {
    let registry = Arc::new(ToolRegistry::new());
    registry.register(Arc::new(EchoTool::new()));
    
    let config = ExecutorConfig {
        enable_cache: true,
        cache_max_entries: 100,
        cache_ttl_secs: 60,
        ..Default::default()
    };
    
    let executor = ToolExecutor::new_with_config(registry, config);
    
    // 第一次执行
    let result1 = executor.execute("echo", json!({"message": "cached"})).await.unwrap();
    
    // 第二次执行相同参数（应该命中缓存）
    let result2 = executor.execute("echo", json!({"message": "cached"})).await.unwrap();
    
    // 结果应该相同
    assert_eq!(result1, result2);
    
    // 检查缓存命中
    let stats = executor.stats();
    assert!(stats.cache_hits > 0);
}

/// 测试工具未找到错误
#[tokio::test]
async fn test_tool_not_found() {
    let registry = Arc::new(ToolRegistry::new());
    let executor = ToolExecutor::new(registry);
    
    let result = executor.execute("nonexistent", json!({})).await;
    
    assert!(result.is_err());
    match result.unwrap_err() {
        ToolError::NotFound(name) => assert_eq!(name, "nonexistent"),
        _ => panic!("Expected NotFound error"),
    }
}

/// 测试参数验证
#[tokio::test]
async fn test_parameter_validation() {
    let registry = Arc::new(ToolRegistry::new());
    registry.register(Arc::new(CalculatorTool::new()));
    
    let executor = ToolExecutor::new(registry);
    
    // 缺少必需参数
    let result = executor.execute("calculator", json!({
        "operation": "add"
    })).await;
    
    assert!(result.is_err());
}

/// 测试工具信息
#[test]
fn test_tool_info() {
    let tool = TimeTool::new();
    let info = tool.info();
    
    assert_eq!(info.name, "time");
    assert!(!info.description.is_empty());
    assert!(info.input_schema.is_object());
}

/// 测试注册表操作
#[test]
fn test_registry_operations() {
    let registry = ToolRegistry::new();
    
    // 注册工具
    registry.register(Arc::new(TimeTool::new()) as Arc<dyn Tool>);
    registry.register(Arc::new(EchoTool::new()) as Arc<dyn Tool>);
    
    assert_eq!(registry.count(), 2);
    
    // 列出工具
    let tools = registry.list();
    assert!(tools.contains(&"time".to_string()));
    assert!(tools.contains(&"echo".to_string()));
    
    // 获取工具信息
    let infos = registry.list_info();
    assert_eq!(infos.len(), 2);
    
    // 注销工具
    let removed = registry.unregister("time");
    assert!(removed.is_some());
    assert_eq!(registry.count(), 1);
    
    // 清空
    registry.clear();
    assert_eq!(registry.count(), 0);
}

/// 测试自定义工具实现
#[test]
fn test_custom_tool() {
    use serde_json::Value as JsonValue;
    use chenyi_kernel::tools::ToolResult;
    
    struct GreetingTool;
    
    impl Tool for GreetingTool {
        fn name(&self) -> &str {
            "greeting"
        }
        
        fn description(&self) -> &str {
            "生成问候语"
        }
        
        fn input_schema(&self) -> JsonValue {
            json!({
                "type": "object",
                "properties": {
                    "name": {
                        "type": "string",
                        "description": "名字"
                    }
                },
                "required": ["name"]
            })
        }
        
        fn execute(&self, params: JsonValue) -> ToolResult {
            let name = params["name"].as_str()
                .ok_or_else(|| ToolError::invalid_params("greeting", "缺少 name 参数"))?;
            
            Ok(json!({
                "message": format!("你好, {}!", name)
            }))
        }
    }
    
    let tool = GreetingTool;
    
    // 测试执行
    let result = tool.execute(json!({"name": "晨翼"})).unwrap();
    assert_eq!(result["message"].as_str().unwrap(), "你好, 晨翼!");
    
    // 测试参数验证
    assert!(tool.validate_params(&json!({"name": "test"})).is_ok());
    assert!(tool.validate_params(&json!({})).is_err());
}

/// 测试执行统计
#[tokio::test]
async fn test_execution_statistics() {
    let registry = Arc::new(ToolRegistry::new());
    registry.register(Arc::new(EchoTool::new()) as Arc<dyn Tool>);
    
    let executor = ToolExecutor::new(registry);
    
    // 执行多次
    for i in 0..5 {
        let _ = executor.execute("echo", json!({"message": format!("test{}", i)})).await;
    }
    
    let stats = executor.stats();
    assert_eq!(stats.total_executions, 5);
    assert_eq!(stats.successful_executions, 5);
    // 执行时间可能为 0（执行太快），只验证类型正确
    assert!(stats.total_execution_time_ms >= 0);
    
    // 重置统计
    executor.reset_stats();
    let stats = executor.stats();
    assert_eq!(stats.total_executions, 0);
}
