//! 工具注册表
//!
//! 管理工具的注册、注销和查询

use std::sync::Arc;
use std::collections::HashMap;
use parking_lot::RwLock;
use super::{Tool, ToolError, ToolInfo};

/// 工具注册表
///
/// 线程安全的工具管理器，支持：
/// - 注册新工具
/// - 注销工具
/// - 查询工具
/// - 列出所有工具
///
/// # 示例
///
/// ```rust
/// use chenyi_kernel::tools::{ToolRegistry, Tool};
/// use std::sync::Arc;
///
/// let registry = ToolRegistry::new();
///
/// // 注册工具
/// registry.register(Arc::new(MyTool::new()));
///
/// // 获取工具
/// if let Some(tool) = registry.get("my_tool") {
///     let result = tool.execute(serde_json::json!({}))?;
/// }
///
/// // 列出所有工具
/// for name in registry.list() {
///     println!("Tool: {}", name);
/// }
/// ```
pub struct ToolRegistry {
    /// 工具存储（名称 -> 工具实例）
    tools: RwLock<HashMap<String, Arc<dyn Tool>>>,
}

impl ToolRegistry {
    /// 创建新的空注册表
    pub fn new() -> Self {
        Self {
            tools: RwLock::new(HashMap::new()),
        }
    }

    /// 注册工具
    ///
    /// 如果同名工具已存在，将覆盖旧工具。
    ///
    /// # 参数
    ///
    /// * `tool` - 工具实例（Arc 包装）
    ///
    /// # 返回
    ///
    /// 如果替换了已有工具，返回旧工具；否则返回 None。
    pub fn register(&self, tool: Arc<dyn Tool>) -> Option<Arc<dyn Tool>> {
        let name = tool.name().to_string();
        self.tools.write().insert(name, tool)
    }

    /// 注销工具
    ///
    /// # 参数
    ///
    /// * `name` - 工具名称
    ///
    /// # 返回
    ///
    /// 如果找到并删除了工具，返回该工具；否则返回 None。
    pub fn unregister(&self, name: &str) -> Option<Arc<dyn Tool>> {
        self.tools.write().remove(name)
    }

    /// 获取工具
    ///
    /// # 参数
    ///
    /// * `name` - 工具名称
    ///
    /// # 返回
    ///
    /// 返回工具的 Arc 引用，如果不存在则返回 None。
    pub fn get(&self, name: &str) -> Option<Arc<dyn Tool>> {
        self.tools.read().get(name).cloned()
    }

    /// 列出所有工具名称
    ///
    /// # 返回
    ///
    /// 返回所有已注册工具名称的列表。
    pub fn list(&self) -> Vec<String> {
        self.tools.read().keys().cloned().collect()
    }

    /// 获取工具数量
    pub fn count(&self) -> usize {
        self.tools.read().len()
    }

    /// 检查工具是否存在
    pub fn contains(&self, name: &str) -> bool {
        self.tools.read().contains_key(name)
    }

    /// 清空所有工具
    pub fn clear(&self) {
        self.tools.write().clear();
    }

    /// 获取所有工具信息
    ///
    /// # 返回
    ///
    /// 返回所有工具的 ToolInfo 列表。
    pub fn list_info(&self) -> Vec<ToolInfo> {
        self.tools
            .read()
            .values()
            .map(|tool| tool.info())
            .collect()
    }

    /// 批量注册工具
    ///
    /// # 参数
    ///
    /// * `tools` - 工具迭代器
    pub fn register_all(&self, tools: impl IntoIterator<Item = Arc<dyn Tool>>) {
        let mut guard = self.tools.write();
        for tool in tools {
            guard.insert(tool.name().to_string(), tool);
        }
    }
}

impl Default for ToolRegistry {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value as JsonValue;
    use crate::tools::ToolResult;

    /// 测试用的简单工具
    struct TestTool {
        name: String,
    }

    impl TestTool {
        fn new(name: &str) -> Self {
            Self { name: name.to_string() }
        }
    }

    impl Tool for TestTool {
        fn name(&self) -> &str {
            &self.name
        }

        fn description(&self) -> &str {
            "测试工具"
        }

        fn input_schema(&self) -> JsonValue {
            serde_json::json!({"type": "object"})
        }

        fn execute(&self, _params: JsonValue) -> ToolResult {
            Ok(serde_json::json!({"success": true}))
        }
    }

    #[test]
    fn test_register_and_get() {
        let registry = ToolRegistry::new();
        let tool = Arc::new(TestTool::new("test_tool"));

        registry.register(tool.clone());

        assert!(registry.contains("test_tool"));
        assert_eq!(registry.count(), 1);

        let retrieved = registry.get("test_tool");
        assert!(retrieved.is_some());
        assert_eq!(retrieved.unwrap().name(), "test_tool");
    }

    #[test]
    fn test_unregister() {
        let registry = ToolRegistry::new();
        let tool = Arc::new(TestTool::new("test_tool"));

        registry.register(tool);
        assert!(registry.contains("test_tool"));

        let removed = registry.unregister("test_tool");
        assert!(removed.is_some());
        assert!(!registry.contains("test_tool"));

        let not_found = registry.unregister("nonexistent");
        assert!(not_found.is_none());
    }

    #[test]
    fn test_list() {
        let registry = ToolRegistry::new();
        
        registry.register(Arc::new(TestTool::new("tool1")));
        registry.register(Arc::new(TestTool::new("tool2")));
        registry.register(Arc::new(TestTool::new("tool3")));

        let names = registry.list();
        assert_eq!(names.len(), 3);
        assert!(names.contains(&"tool1".to_string()));
        assert!(names.contains(&"tool2".to_string()));
        assert!(names.contains(&"tool3".to_string()));
    }

    #[test]
    fn test_list_info() {
        let registry = ToolRegistry::new();
        registry.register(Arc::new(TestTool::new("tool1")));
        registry.register(Arc::new(TestTool::new("tool2")));

        let infos = registry.list_info();
        assert_eq!(infos.len(), 2);
        
        let names: Vec<&str> = infos.iter().map(|i| i.name.as_str()).collect();
        assert!(names.contains(&"tool1"));
        assert!(names.contains(&"tool2"));
    }

    #[test]
    fn test_clear() {
        let registry = ToolRegistry::new();
        registry.register(Arc::new(TestTool::new("tool1")));
        registry.register(Arc::new(TestTool::new("tool2")));

        assert_eq!(registry.count(), 2);
        
        registry.clear();
        assert_eq!(registry.count(), 0);
    }

    #[test]
    fn test_register_all() {
        let registry = ToolRegistry::new();
        
        let tools: Vec<Arc<dyn Tool>> = vec![
            Arc::new(TestTool::new("tool1")) as Arc<dyn Tool>,
            Arc::new(TestTool::new("tool2")) as Arc<dyn Tool>,
        ];
        registry.register_all(tools);

        assert_eq!(registry.count(), 2);
    }

    #[test]
    fn test_overwrite() {
        let registry = ToolRegistry::new();
        
        registry.register(Arc::new(TestTool::new("tool")));
        registry.register(Arc::new(TestTool::new("tool")));

        assert_eq!(registry.count(), 1);
    }
}
