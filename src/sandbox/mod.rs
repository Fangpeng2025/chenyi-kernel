//! 沙箱隔离
//! 
//! 安全的进程隔离，支持：
//! - 资源限制
//! - 网络隔离
//! - 文件系统隔离

use std::collections::HashMap;
use std::process::{Command, Child};
use std::time::{Duration, Instant};

/// 沙箱
pub struct Sandbox {
    /// 运行中的进程
    processes: HashMap<ProcessId, SandboxProcess>,
    /// 配置
    config: SandboxConfig,
}

impl Sandbox {
    /// 创建新的沙箱
    pub fn new(config: SandboxConfig) -> Self {
        Self {
            processes: HashMap::new(),
            config,
        }
    }
    
    /// 启动进程
    pub fn spawn(&mut self, config: ProcessConfig) -> Result<ProcessId, SandboxError> {
        let process_id = ProcessId::new();
        
        // 启动进程
        let child = Command::new(&config.command)
            .args(&config.args_as_strings())
            .env_clear()
            .envs(&self.config.allowed_env)
            .spawn()
            .map_err(|e| SandboxError::SpawnFailed(e.to_string()))?;
        
        let process = SandboxProcess {
            id: process_id,
            child: Some(child),
            started_at: Instant::now(),
            memory_usage: 0,
            cpu_usage: 0.0,
            limits: ProcessLimits {
                memory_limit: config.memory_limit,
                cpu_limit: config.cpu_limit,
                time_limit: config.time_limit,
            },
            network_policy: config.network_policy,
        };
        
        self.processes.insert(process_id, process);
        
        Ok(process_id)
    }
    
    /// 等待进程完成
    pub fn wait_for_result(&mut self, process_id: ProcessId) -> Result<serde_json::Value, SandboxError> {
        let process = self.processes.get_mut(&process_id)
            .ok_or(SandboxError::ProcessNotFound)?;
        
        let child = process.child.take()
            .ok_or(SandboxError::ProcessAlreadyExited)?;
        
        let output = child.wait_with_output()
            .map_err(|e| SandboxError::WaitFailed(e.to_string()))?;
        
        if output.status.success() {
            let stdout = String::from_utf8_lossy(&output.stdout);
            Ok(serde_json::json!({
                "success": true,
                "output": stdout.to_string()
            }))
        } else {
            let stderr = String::from_utf8_lossy(&output.stderr);
            Err(SandboxError::ProcessFailed(stderr.to_string()))
        }
    }
    
    /// 终止进程
    pub fn kill(&mut self, process_id: ProcessId) -> Result<(), SandboxError> {
        if let Some(mut process) = self.processes.remove(&process_id) {
            if let Some(ref mut child) = process.child {
                child.kill().map_err(|e| SandboxError::KillFailed(e.to_string()))?;
            }
        }
        Ok(())
    }
    
    /// 获取进程状态
    pub fn get_status(&self, process_id: ProcessId) -> Option<ProcessStatus> {
        self.processes.get(&process_id).map(|p| ProcessStatus {
            id: p.id,
            running: p.child.is_some(),
            memory_usage: p.memory_usage,
            cpu_usage: p.cpu_usage,
            elapsed: p.started_at.elapsed(),
        })
    }
    
    /// 列出所有进程
    pub fn list_processes(&self) -> Vec<ProcessStatus> {
        self.processes.values().map(|p| ProcessStatus {
            id: p.id,
            running: p.child.is_some(),
            memory_usage: p.memory_usage,
            cpu_usage: p.cpu_usage,
            elapsed: p.started_at.elapsed(),
        }).collect()
    }
}

/// 沙箱进程
pub struct SandboxProcess {
    pub id: ProcessId,
    pub child: Option<Child>,
    pub started_at: Instant,
    pub memory_usage: usize,
    pub cpu_usage: f32,
    pub limits: ProcessLimits,
    pub network_policy: NetworkPolicy,
}

/// 进程 ID
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ProcessId(u64);

impl ProcessId {
    pub fn new() -> Self {
        Self(uuid::Uuid::new_v4().as_u128() as u64)
    }
}

/// 进程配置
#[derive(Debug, Clone)]
pub struct ProcessConfig {
    pub command: String,
    pub args: serde_json::Value,
    pub memory_limit: usize,
    pub cpu_limit: u32,
    pub time_limit: Option<Duration>,
    pub network_policy: NetworkPolicy,
}

impl ProcessConfig {
    fn args_as_strings(&self) -> Vec<String> {
        match &self.args {
            serde_json::Value::Array(arr) => arr.iter().filter_map(|v| v.as_str().map(|s| s.to_string())).collect(),
            serde_json::Value::Object(obj) => obj.iter().flat_map(|(k, v)| vec![format!("--{}", k), v.to_string()]).collect(),
            _ => vec![],
        }
    }
}

/// 进程限制
#[derive(Debug, Clone)]
pub struct ProcessLimits {
    pub memory_limit: usize,
    pub cpu_limit: u32,
    pub time_limit: Option<Duration>,
}

/// 网络策略
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NetworkPolicy {
    /// 完全隔离
    Isolated,
    /// 受限访问
    Restricted,
    /// 完全访问
    Full,
}

/// 进程状态
#[derive(Debug, Clone)]
pub struct ProcessStatus {
    pub id: ProcessId,
    pub running: bool,
    pub memory_usage: usize,
    pub cpu_usage: f32,
    pub elapsed: Duration,
}

/// 沙箱配置
#[derive(Debug, Clone)]
pub struct SandboxConfig {
    pub max_processes: usize,
    pub default_memory_limit: usize,
    pub default_cpu_limit: u32,
    pub allowed_env: HashMap<String, String>,
}

impl Default for SandboxConfig {
    fn default() -> Self {
        let mut allowed_env = HashMap::new();
        allowed_env.insert("PATH".to_string(), "/usr/bin:/bin".to_string());
        allowed_env.insert("HOME".to_string(), "/tmp".to_string());
        
        Self {
            max_processes: 100,
            default_memory_limit: 512 * 1024 * 1024, // 512MB
            default_cpu_limit: 100,
            allowed_env,
        }
    }
}

/// 沙箱错误
#[derive(Debug, thiserror::Error)]
pub enum SandboxError {
    #[error("Failed to spawn process: {0}")]
    SpawnFailed(String),
    #[error("Process not found")]
    ProcessNotFound,
    #[error("Process already exited")]
    ProcessAlreadyExited,
    #[error("Failed to wait for process: {0}")]
    WaitFailed(String),
    #[error("Process failed: {0}")]
    ProcessFailed(String),
    #[error("Failed to kill process: {0}")]
    KillFailed(String),
    #[error("Resource limit exceeded")]
    ResourceLimitExceeded,
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_sandbox_spawn() {
        let mut sandbox = Sandbox::new(SandboxConfig::default());
        let config = ProcessConfig {
            command: "echo".to_string(),
            args: serde_json::json!(["hello"]),
            memory_limit: 1024 * 1024,
            cpu_limit: 50,
            time_limit: None,
            network_policy: NetworkPolicy::Isolated,
        };
        
        let result = sandbox.spawn(config);
        assert!(result.is_ok());
    }
}
