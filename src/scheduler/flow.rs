//! TaskFlow 流程管理
//! 
//! 支持任务流程编排：
//! - 顺序执行
//! - 并行执行
//! - 条件分支
//! - 循环执行

use std::collections::HashMap;
use serde::{Deserialize, Serialize};
use chrono::{DateTime, Utc};
use uuid::Uuid;

/// 流程步骤
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FlowStep {
    /// 步骤ID
    pub id: String,
    /// 任务ID
    pub task_id: String,
    /// 步骤名称
    pub name: String,
    /// 步骤描述
    pub description: Option<String>,
    /// 依赖的步骤ID列表
    pub depends_on: Vec<String>,
    /// 是否并行执行
    pub parallel: bool,
    /// 条件表达式（可选）
    pub condition: Option<String>,
    /// 重试次数
    pub retries: u32,
    /// 超时时间（秒）
    pub timeout: Option<u64>,
}

impl FlowStep {
    /// 创建新的流程步骤
    pub fn new(id: impl Into<String>, task_id: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            task_id: task_id.into(),
            name: name.into(),
            description: None,
            depends_on: Vec::new(),
            parallel: false,
            condition: None,
            retries: 0,
            timeout: None,
        }
    }
    
    /// 添加依赖
    pub fn depends_on(mut self, step_id: impl Into<String>) -> Self {
        self.depends_on.push(step_id.into());
        self
    }
    
    /// 设置并行执行
    pub fn parallel(mut self) -> Self {
        self.parallel = true;
        self
    }
    
    /// 设置条件
    pub fn with_condition(mut self, condition: impl Into<String>) -> Self {
        self.condition = Some(condition.into());
        self
    }
    
    /// 设置重试次数
    pub fn with_retries(mut self, retries: u32) -> Self {
        self.retries = retries;
        self
    }
    
    /// 设置超时
    pub fn with_timeout(mut self, seconds: u64) -> Self {
        self.timeout = Some(seconds);
        self
    }
}

/// 流程状态
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FlowStatus {
    /// 待执行
    Pending,
    /// 执行中
    Running,
    /// 已完成
    Completed,
    /// 已失败
    Failed,
    /// 已取消
    Cancelled,
}

/// 流程执行结果
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FlowResult {
    /// 步骤ID
    pub step_id: String,
    /// 执行状态
    pub status: FlowStatus,
    /// 输出数据
    pub output: Option<serde_json::Value>,
    /// 错误信息
    pub error: Option<String>,
    /// 执行时间
    pub duration_ms: u64,
}

/// TaskFlow 定义
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaskFlow {
    /// 流程ID
    pub id: String,
    /// 流程名称
    pub name: String,
    /// 流程描述
    pub description: Option<String>,
    /// 步骤列表
    pub steps: Vec<FlowStep>,
    /// 创建时间
    pub created_at: DateTime<Utc>,
    /// 更新时间
    pub updated_at: DateTime<Utc>,
}

impl TaskFlow {
    /// 创建新的流程
    pub fn new(name: impl Into<String>) -> Self {
        let now = Utc::now();
        Self {
            id: Uuid::new_v4().to_string(),
            name: name.into(),
            description: None,
            steps: Vec::new(),
            created_at: now,
            updated_at: now,
        }
    }
    
    /// 设置描述
    pub fn with_description(mut self, desc: impl Into<String>) -> Self {
        self.description = Some(desc.into());
        self
    }
    
    /// 添加步骤
    pub fn add_step(mut self, step: FlowStep) -> Self {
        self.steps.push(step);
        self.updated_at = Utc::now();
        self
    }
    
    /// 获取步骤
    pub fn get_step(&self, step_id: &str) -> Option<&FlowStep> {
        self.steps.iter().find(|s| s.id == step_id)
    }
    
    /// 获取所有依赖步骤
    pub fn get_dependencies(&self, step_id: &str) -> Vec<&FlowStep> {
        let step = match self.get_step(step_id) {
            Some(s) => s,
            None => return Vec::new(),
        };
        
        step.depends_on
            .iter()
            .filter_map(|dep_id| self.get_step(dep_id))
            .collect()
    }
    
    /// 获取入口步骤（无依赖的步骤）
    pub fn get_entry_steps(&self) -> Vec<&FlowStep> {
        self.steps
            .iter()
            .filter(|s| s.depends_on.is_empty())
            .collect()
    }
    
    /// 拓扑排序获取执行顺序
    pub fn execution_order(&self) -> Result<Vec<String>, String> {
        let mut result = Vec::new();
        let mut visited = std::collections::HashSet::new();
        let mut temp = std::collections::HashSet::new();
        
        for step in &self.steps {
            self.visit_step(&step.id, &mut result, &mut visited, &mut temp)?;
        }
        
        Ok(result)
    }
    
    /// 访问步骤（DFS）
    fn visit_step(
        &self,
        step_id: &str,
        result: &mut Vec<String>,
        visited: &mut std::collections::HashSet<String>,
        temp: &mut std::collections::HashSet<String>,
    ) -> Result<(), String> {
        if visited.contains(step_id) {
            return Ok(());
        }
        
        if temp.contains(step_id) {
            return Err(format!("Circular dependency detected at step: {}", step_id));
        }
        
        temp.insert(step_id.to_string());
        
        let step = match self.get_step(step_id) {
            Some(s) => s,
            None => return Err(format!("Step not found: {}", step_id)),
        };
        
        for dep_id in &step.depends_on {
            self.visit_step(dep_id, result, visited, temp)?;
        }
        
        temp.remove(step_id);
        visited.insert(step_id.to_string());
        result.push(step_id.to_string());
        
        Ok(())
    }
    
    /// 验证流程
    pub fn validate(&self) -> Result<(), String> {
        // 检查步骤是否为空
        if self.steps.is_empty() {
            return Err("Flow has no steps".to_string());
        }
        
        // 检查循环依赖
        self.execution_order()?;
        
        // 检查依赖步骤是否存在
        for step in &self.steps {
            for dep_id in &step.depends_on {
                if !self.steps.iter().any(|s| s.id == *dep_id) {
                    return Err(format!("Step {} depends on non-existent step {}", step.id, dep_id));
                }
            }
        }
        
        Ok(())
    }
}

/// 流程执行器
pub struct FlowExecutor {
    /// 流程定义
    flow: TaskFlow,
    /// 执行结果
    results: HashMap<String, FlowResult>,
}

impl FlowExecutor {
    /// 创建新的执行器
    pub fn new(flow: TaskFlow) -> Self {
        Self {
            flow,
            results: HashMap::new(),
        }
    }
    
    /// 执行流程
    pub async fn execute(&mut self) -> Result<HashMap<String, FlowResult>, String> {
        // 验证流程
        self.flow.validate()?;
        
        // 获取执行顺序
        let order = self.flow.execution_order()?;
        
        // 按顺序执行
        for step_id in order {
            let step = self.flow.get_step(&step_id).unwrap().clone();
            
            // 检查依赖是否完成
            let mut can_execute = true;
            for dep_id in &step.depends_on {
                if let Some(result) = self.results.get(dep_id) {
                    if result.status != FlowStatus::Completed {
                        can_execute = false;
                        break;
                    }
                } else {
                    can_execute = false;
                    break;
                }
            }
            
            if !can_execute {
                self.results.insert(step_id.clone(), FlowResult {
                    step_id: step_id.clone(),
                    status: FlowStatus::Failed,
                    output: None,
                    error: Some("Dependencies not satisfied".to_string()),
                    duration_ms: 0,
                });
                continue;
            }
            
            // 执行步骤（这里只是模拟，实际需要调用任务执行器）
            let start = std::time::Instant::now();
            
            // TODO: 实际执行任务
            let result = FlowResult {
                step_id: step_id.clone(),
                status: FlowStatus::Completed,
                output: Some(serde_json::json!({"result": "success"})),
                error: None,
                duration_ms: start.elapsed().as_millis() as u64,
            };
            
            self.results.insert(step_id, result);
        }
        
        Ok(self.results.clone())
    }
    
    /// 获取执行结果
    pub fn get_result(&self, step_id: &str) -> Option<&FlowResult> {
        self.results.get(step_id)
    }
    
    /// 获取所有结果
    pub fn get_all_results(&self) -> &HashMap<String, FlowResult> {
        &self.results
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_flow_creation() {
        let flow = TaskFlow::new("Test Flow")
            .with_description("A test flow")
            .add_step(FlowStep::new("step1", "task1", "Step 1"))
            .add_step(FlowStep::new("step2", "task2", "Step 2").depends_on("step1"));
        
        assert_eq!(flow.steps.len(), 2);
        assert!(flow.validate().is_ok());
    }
    
    #[test]
    fn test_execution_order() {
        let flow = TaskFlow::new("Test Flow")
            .add_step(FlowStep::new("step1", "task1", "Step 1"))
            .add_step(FlowStep::new("step2", "task2", "Step 2").depends_on("step1"))
            .add_step(FlowStep::new("step3", "task3", "Step 3").depends_on("step1"));
        
        let order = flow.execution_order().unwrap();
        assert_eq!(order.len(), 3);
        assert_eq!(order[0], "step1");
    }
    
    #[test]
    fn test_circular_dependency_detection() {
        let flow = TaskFlow::new("Test Flow")
            .add_step(FlowStep::new("step1", "task1", "Step 1").depends_on("step2"))
            .add_step(FlowStep::new("step2", "task2", "Step 2").depends_on("step1"));
        
        assert!(flow.validate().is_err());
    }
}
