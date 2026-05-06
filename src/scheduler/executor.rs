//! 任务执行器
//!
//! 执行任务并管理执行状态

use std::collections::{HashMap, VecDeque};
use std::sync::Arc;
use std::time::Duration;
use parking_lot::{Mutex, RwLock};
use tokio::time::timeout;
use serde::{Deserialize, Serialize};
use chrono::{DateTime, Utc};

use super::{TaskType, TaskFlow, FlowStep};
use super::registry::TaskRegistry;

/// 任务执行结果
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaskResult {
    pub task_id: String,
    pub status: TaskStatus,
    pub output: Option<serde_json::Value>,
    pub error: Option<String>,
    pub started_at: DateTime<Utc>,
    pub completed_at: Option<DateTime<Utc>>,
    pub duration_ms: u64,
}

/// 任务状态
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TaskStatus {
    Pending,
    Running,
    Completed,
    Failed,
    Cancelled,
}

/// 执行器配置
#[derive(Debug, Clone)]
pub struct ExecutorConfig {
    /// 最大并发任务数
    pub max_concurrent: usize,
    /// 任务超时（秒）
    pub task_timeout_secs: u64,
    /// 最大重试次数
    pub max_retries: u32,
    /// 重试延迟（毫秒）
    pub retry_delay_ms: u64,
}

impl Default for ExecutorConfig {
    fn default() -> Self {
        Self {
            max_concurrent: 10,
            task_timeout_secs: 300,
            max_retries: 3,
            retry_delay_ms: 1000,
        }
    }
}

/// 任务执行器
pub struct TaskExecutor {
    /// 任务注册表
    registry: Arc<TaskRegistry>,
    /// 任务队列
    task_queue: Arc<Mutex<VecDeque<String>>>,
    /// 执行结果
    results: Arc<RwLock<HashMap<String, TaskResult>>>,
    /// 配置
    config: ExecutorConfig,
}

impl TaskExecutor {
    /// 创建新的执行器
    pub fn new(registry: Arc<TaskRegistry>, config: ExecutorConfig) -> Self {
        Self {
            registry,
            task_queue: Arc::new(Mutex::new(VecDeque::new())),
            results: Arc::new(RwLock::new(HashMap::new())),
            config,
        }
    }
    
    /// 提交任务
    pub fn submit(&self, task_id: String) {
        self.task_queue.lock().push_back(task_id);
    }
    
    /// 执行单个任务
    pub async fn execute(&self, task_id: &str) -> TaskResult {
        let start = Utc::now();
        
        // 获取任务类型
        let task_type = match self.registry.get(task_id) {
            Some(t) => t,
            None => {
                return TaskResult {
                    task_id: task_id.to_string(),
                    status: TaskStatus::Failed,
                    output: None,
                    error: Some(format!("Task type not found: {}", task_id)),
                    started_at: start,
                    completed_at: Some(Utc::now()),
                    duration_ms: 0,
                };
            }
        };
        
        // 执行任务（带超时和重试）
        let mut last_error = None;
        let mut attempt = 0;
        
        while attempt <= self.config.max_retries {
            match timeout(
                Duration::from_secs(self.config.task_timeout_secs),
                self.execute_task(&task_type)
            ).await {
                Ok(Ok(output)) => {
                    let completed = Utc::now();
                    return TaskResult {
                        task_id: task_id.to_string(),
                        status: TaskStatus::Completed,
                        output: Some(output),
                        error: None,
                        started_at: start,
                        completed_at: Some(completed),
                        duration_ms: (completed - start).num_milliseconds() as u64,
                    };
                }
                Ok(Err(e)) => {
                    last_error = Some(e);
                    attempt += 1;
                    if attempt <= self.config.max_retries {
                        tokio::time::sleep(Duration::from_millis(
                            self.config.retry_delay_ms * 2u64.pow(attempt - 1)
                        )).await;
                    }
                }
                Err(_) => {
                    last_error = Some("Task timeout".to_string());
                    break;
                }
            }
        }
        
        let completed = Utc::now();
        TaskResult {
            task_id: task_id.to_string(),
            status: TaskStatus::Failed,
            output: None,
            error: last_error,
            started_at: start,
            completed_at: Some(completed),
            duration_ms: (completed - start).num_milliseconds() as u64,
        }
    }
    
    /// 执行任务（实际执行逻辑）
    async fn execute_task(&self, task_type: &TaskType) -> Result<serde_json::Value, String> {
        // TODO: 实际执行逻辑需要根据任务类型调用对应的执行器
        // 这里只是示例实现
        
        // 模拟执行
        tokio::time::sleep(Duration::from_millis(100)).await;
        
        Ok(serde_json::json!({
            "task": task_type.name,
            "status": "completed"
        }))
    }
    
    /// 执行流程
    pub async fn execute_flow(&self, flow: &TaskFlow) -> Result<HashMap<String, TaskResult>, String> {
        // 验证流程
        flow.validate()?;
        
        // 获取执行顺序
        let order = flow.execution_order()?;
        
        let mut results = HashMap::new();
        
        // 按顺序执行（TODO: 实现并行执行）
        for step_id in order {
            let step = flow.get_step(&step_id).unwrap();
            
            // 执行任务
            let result = self.execute(&step.task_id).await;
            results.insert(step_id, result);
        }
        
        Ok(results)
    }
    
    /// 获取结果
    pub fn get_result(&self, task_id: &str) -> Option<TaskResult> {
        self.results.read().get(task_id).cloned()
    }
    
    /// 获取所有结果
    pub fn get_all_results(&self) -> HashMap<String, TaskResult> {
        self.results.read().clone()
    }
    
    /// 清空结果
    pub fn clear_results(&self) {
        self.results.write().clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_executor_create() {
        let registry = Arc::new(TaskRegistry::new());
        let executor = TaskExecutor::new(registry, ExecutorConfig::default());
        
        assert_eq!(executor.config.max_concurrent, 10);
    }
    
    #[tokio::test]
    async fn test_execute_not_found() {
        let registry = Arc::new(TaskRegistry::new());
        let executor = TaskExecutor::new(registry, ExecutorConfig::default());
        
        let result = executor.execute("nonexistent").await;
        assert_eq!(result.status, TaskStatus::Failed);
        assert!(result.error.unwrap().contains("not found"));
    }
    
    #[tokio::test]
    async fn test_execute_task() {
        let registry = Arc::new(TaskRegistry::new());
        
        let task = TaskType::new("test.task", "Test Task", "test");
        registry.register(task).unwrap();
        
        let executor = TaskExecutor::new(registry, ExecutorConfig::default());
        
        let result = executor.execute("test.task").await;
        assert_eq!(result.status, TaskStatus::Completed);
    }
    
    #[test]
    fn test_submit_task() {
        let registry = Arc::new(TaskRegistry::new());
        let executor = TaskExecutor::new(registry, ExecutorConfig::default());
        
        executor.submit("task1".to_string());
        executor.submit("task2".to_string());
        
        let queue = executor.task_queue.lock();
        assert_eq!(queue.len(), 2);
    }
    
    #[test]
    fn test_result_storage() {
        let registry = Arc::new(TaskRegistry::new());
        let executor = TaskExecutor::new(registry, ExecutorConfig::default());
        
        let result = TaskResult {
            task_id: "test".to_string(),
            status: TaskStatus::Completed,
            output: None,
            error: None,
            started_at: Utc::now(),
            completed_at: Some(Utc::now()),
            duration_ms: 100,
        };
        
        executor.results.write().insert("test".to_string(), result);
        
        assert!(executor.get_result("test").is_some());
        assert!(executor.get_result("other").is_none());
    }
}
