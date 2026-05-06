//! 任务调度器
//! 
//! 高性能任务调度，支持：
//! - 优先级队列
//! - 并行执行
//! - 任务依赖
//! - TaskFlow 流程编排

pub mod registry;
pub mod flow;
pub mod executor;

use std::collections::BinaryHeap;
use std::sync::Arc;
use std::time::{Duration, Instant};
use parking_lot::Mutex;

pub use registry::{TaskRegistry, TaskType, RegistryError};
pub use flow::{TaskFlow, FlowStep, FlowStatus, FlowResult, FlowExecutor};
pub use executor::{TaskExecutor, ExecutorConfig};

/// 任务调度器
pub struct TaskScheduler {
    /// 任务队列
    queue: Arc<Mutex<BinaryHeap<Task>>>,
    /// 任务结果
    results: Arc<Mutex<HashMap<TaskId, TaskResult>>>,
    /// 工作线程数
    worker_count: usize,
    /// 配置
    config: SchedulerConfig,
}

use std::collections::HashMap;

impl TaskScheduler {
    /// 创建新的调度器
    pub fn new(config: SchedulerConfig) -> Self {
        Self {
            queue: Arc::new(Mutex::new(BinaryHeap::new())),
            results: Arc::new(Mutex::new(HashMap::new())),
            worker_count: config.worker_count,
            config,
        }
    }
    
    /// 提交任务
    pub fn submit(&mut self, task: Task) -> Result<TaskId, SchedulerError> {
        let task_id = task.id;
        self.queue.lock().push(task);
        Ok(task_id)
    }
    
    /// 获取下一个任务
    pub fn pop(&mut self) -> Option<Task> {
        self.queue.lock().pop()
    }
    
    /// 设置任务结果
    pub fn set_result(&self, task_id: TaskId, result: TaskResult) {
        self.results.lock().insert(task_id, result);
    }
    
    /// 获取任务结果
    pub fn get_result(&self, task_id: TaskId) -> Option<TaskResult> {
        self.results.lock().remove(&task_id)
    }
    
    /// 获取队列长度
    pub fn len(&self) -> usize {
        self.queue.lock().len()
    }
    
    /// 是否为空
    pub fn is_empty(&self) -> bool {
        self.queue.lock().is_empty()
    }
}

/// 任务
#[derive(Debug, Clone)]
pub struct Task {
    pub id: TaskId,
    pub priority: Priority,
    pub status: TaskStatus,
    pub created_at: Instant,
    pub deadline: Option<Instant>,
    pub payload: TaskPayload,
}

impl Task {
    /// 创建新任务
    pub fn new(priority: Priority, payload: TaskPayload) -> Self {
        Self {
            id: TaskId::new(),
            priority,
            status: TaskStatus::Pending,
            created_at: Instant::now(),
            deadline: None,
            payload,
        }
    }
}

impl Ord for Task {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        // 优先级高的先执行
        self.priority.cmp(&other.priority)
            .then_with(|| other.created_at.cmp(&self.created_at))
    }
}

impl PartialOrd for Task {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl PartialEq for Task {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

impl Eq for Task {}

/// 任务 ID
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TaskId(u64);

impl TaskId {
    pub fn new() -> Self {
        Self(uuid::Uuid::new_v4().as_u128() as u64)
    }
}

/// 优先级
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Priority {
    Low,
    Normal,
    High,
    Critical,
}

/// 任务状态
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskStatus {
    Pending,
    Running,
    Completed,
    Failed,
}

/// 任务负载
#[derive(Debug, Clone)]
pub enum TaskPayload {
    LLMRequest(crate::llm::ChatRequest),
    ToolCall(ToolCall),
    SkillExecution(SkillExecution),
    MemoryOperation(MemoryOperation),
}

/// 任务结果
#[derive(Debug, Clone)]
pub enum TaskResult {
    LLMResponse(crate::llm::ChatResponse),
    ToolResult(serde_json::Value),
    SkillResult(serde_json::Value),
    MemoryResult(serde_json::Value),
    Error(String),
}

/// 工具调用
#[derive(Debug, Clone)]
pub struct ToolCall {
    pub id: String,
    pub name: String,
    pub arguments: serde_json::Value,
}

/// Skill 执行
#[derive(Debug, Clone)]
pub struct SkillExecution {
    pub skill_id: String,
    pub input: serde_json::Value,
}

/// 内存操作
#[derive(Debug, Clone)]
pub enum MemoryOperation {
    Store { key: String, value: Vec<u8> },
    Retrieve { key: String },
    Search { query: Vec<f32>, k: usize },
}

/// 调度器配置
#[derive(Debug, Clone)]
pub struct SchedulerConfig {
    pub worker_count: usize,
    pub max_queue_size: usize,
    pub task_timeout: Duration,
}

impl Default for SchedulerConfig {
    fn default() -> Self {
        Self {
            worker_count: 4,
            max_queue_size: 1000,
            task_timeout: Duration::from_secs(300),
        }
    }
}

/// 调度器错误
#[derive(Debug, thiserror::Error)]
pub enum SchedulerError {
    #[error("Task not found")]
    TaskNotFound,
    #[error("Queue is full")]
    QueueFull,
    #[error("Task timeout")]
    Timeout,
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_task_priority() {
        let task1 = Task::new(Priority::Low, TaskPayload::MemoryOperation(MemoryOperation::Retrieve { key: "test".to_string() }));
        let task2 = Task::new(Priority::High, TaskPayload::MemoryOperation(MemoryOperation::Retrieve { key: "test".to_string() }));
        
        assert!(task2 > task1);
    }
    
    #[test]
    fn test_scheduler_submit() {
        let mut scheduler = TaskScheduler::new(SchedulerConfig::default());
        let task = Task::new(Priority::Normal, TaskPayload::MemoryOperation(MemoryOperation::Retrieve { key: "test".to_string() }));
        
        let id = scheduler.submit(task);
        assert!(id.is_ok());
        assert_eq!(scheduler.len(), 1);
    }
}