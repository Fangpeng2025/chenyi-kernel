//! 任务注册表
//! 
//! 管理所有可用任务类型，支持：
//! - 任务注册/注销
//! - 任务查找
//! - 任务元数据管理

use std::collections::HashMap;
use std::sync::Arc;
use parking_lot::RwLock;
use serde::{Deserialize, Serialize};
use chrono::{DateTime, Utc};
use uuid::Uuid;

/// 任务类型定义
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaskType {
    /// 任务类型ID
    pub id: String,
    /// 任务名称
    pub name: String,
    /// 任务描述
    pub description: String,
    /// 任务分类
    pub category: String,
    /// 输入参数schema
    pub input_schema: Option<serde_json::Value>,
    /// 输出参数schema
    pub output_schema: Option<serde_json::Value>,
    /// 超时时间（秒）
    pub timeout: Option<u64>,
    /// 重试次数
    pub max_retries: Option<u32>,
    /// 创建时间
    pub created_at: DateTime<Utc>,
    /// 更新时间
    pub updated_at: DateTime<Utc>,
}

impl TaskType {
    /// 创建新的任务类型
    pub fn new(id: impl Into<String>, name: impl Into<String>, category: impl Into<String>) -> Self {
        let now = Utc::now();
        Self {
            id: id.into(),
            name: name.into(),
            description: String::new(),
            category: category.into(),
            input_schema: None,
            output_schema: None,
            timeout: None,
            max_retries: None,
            created_at: now,
            updated_at: now,
        }
    }
    
    /// 设置描述
    pub fn with_description(mut self, desc: impl Into<String>) -> Self {
        self.description = desc.into();
        self
    }
    
    /// 设置输入schema
    pub fn with_input_schema(mut self, schema: serde_json::Value) -> Self {
        self.input_schema = Some(schema);
        self
    }
    
    /// 设置输出schema
    pub fn with_output_schema(mut self, schema: serde_json::Value) -> Self {
        self.output_schema = Some(schema);
        self
    }
    
    /// 设置超时
    pub fn with_timeout(mut self, seconds: u64) -> Self {
        self.timeout = Some(seconds);
        self
    }
    
    /// 设置重试次数
    pub fn with_max_retries(mut self, retries: u32) -> Self {
        self.max_retries = Some(retries);
        self
    }
}

/// 任务注册表错误
#[derive(Debug, thiserror::Error)]
pub enum RegistryError {
    #[error("Task type already exists: {0}")]
    AlreadyExists(String),
    
    #[error("Task type not found: {0}")]
    NotFound(String),
    
    #[error("Invalid task type: {0}")]
    Invalid(String),
}

/// 任务注册表
pub struct TaskRegistry {
    /// 任务类型映射
    tasks: Arc<RwLock<HashMap<String, TaskType>>>,
}

impl TaskRegistry {
    /// 创建新的注册表
    pub fn new() -> Self {
        Self {
            tasks: Arc::new(RwLock::new(HashMap::new())),
        }
    }
    
    /// 注册任务类型
    pub fn register(&self, task_type: TaskType) -> Result<(), RegistryError> {
        let mut tasks = self.tasks.write();
        
        if tasks.contains_key(&task_type.id) {
            return Err(RegistryError::AlreadyExists(task_type.id.clone()));
        }
        
        tasks.insert(task_type.id.clone(), task_type);
        Ok(())
    }
    
    /// 注销任务类型
    pub fn unregister(&self, task_id: &str) -> Result<TaskType, RegistryError> {
        let mut tasks = self.tasks.write();
        
        tasks.remove(task_id)
            .ok_or_else(|| RegistryError::NotFound(task_id.to_string()))
    }
    
    /// 获取任务类型
    pub fn get(&self, task_id: &str) -> Option<TaskType> {
        self.tasks.read().get(task_id).cloned()
    }
    
    /// 检查任务类型是否存在
    pub fn exists(&self, task_id: &str) -> bool {
        self.tasks.read().contains_key(task_id)
    }
    
    /// 列出所有任务类型
    pub fn list_all(&self) -> Vec<TaskType> {
        self.tasks.read().values().cloned().collect()
    }
    
    /// 按分类列出任务类型
    pub fn list_by_category(&self, category: &str) -> Vec<TaskType> {
        self.tasks.read()
            .values()
            .filter(|t| t.category == category)
            .cloned()
            .collect()
    }
    
    /// 更新任务类型
    pub fn update(&self, task_type: TaskType) -> Result<(), RegistryError> {
        let mut tasks = self.tasks.write();
        
        if !tasks.contains_key(&task_type.id) {
            return Err(RegistryError::NotFound(task_type.id.clone()));
        }
        
        tasks.insert(task_type.id.clone(), task_type);
        Ok(())
    }
    
    /// 获取任务数量
    pub fn count(&self) -> usize {
        self.tasks.read().len()
    }
    
    /// 清空注册表
    pub fn clear(&self) {
        self.tasks.write().clear();
    }
}

impl Default for TaskRegistry {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_register_task() {
        let registry = TaskRegistry::new();
        
        let task = TaskType::new("test.task", "Test Task", "test")
            .with_description("A test task")
            .with_timeout(60);
        
        registry.register(task).unwrap();
        assert!(registry.exists("test.task"));
        assert_eq!(registry.count(), 1);
    }
    
    #[test]
    fn test_unregister_task() {
        let registry = TaskRegistry::new();
        
        let task = TaskType::new("test.task", "Test Task", "test");
        registry.register(task).unwrap();
        
        let removed = registry.unregister("test.task").unwrap();
        assert_eq!(removed.name, "Test Task");
        assert!(!registry.exists("test.task"));
    }
    
    #[test]
    fn test_list_by_category() {
        let registry = TaskRegistry::new();
        
        registry.register(TaskType::new("task1", "Task 1", "cat1")).unwrap();
        registry.register(TaskType::new("task2", "Task 2", "cat1")).unwrap();
        registry.register(TaskType::new("task3", "Task 3", "cat2")).unwrap();
        
        let cat1_tasks = registry.list_by_category("cat1");
        assert_eq!(cat1_tasks.len(), 2);
        
        let cat2_tasks = registry.list_by_category("cat2");
        assert_eq!(cat2_tasks.len(), 1);
    }
}
