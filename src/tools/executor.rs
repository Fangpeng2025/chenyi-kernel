//! 工具执行器
//!
//! 负责工具的执行、超时控制、重试和缓存

use std::sync::Arc;
use std::time::{Duration, Instant};
use std::collections::HashMap;
use parking_lot::RwLock;
use tokio::sync::Semaphore;
use tokio::time::timeout;
use tracing::{debug, warn, info};

use super::{Tool, ToolRegistry, ToolError, ToolResult};
use serde_json::Value as JsonValue;

/// 执行器配置
#[derive(Debug, Clone)]
pub struct ExecutorConfig {
    /// 默认超时时间（毫秒）
    pub default_timeout_ms: u64,
    /// 最大重试次数
    pub max_retries: u32,
    /// 重试间隔（毫秒）
    pub retry_delay_ms: u64,
    /// 是否启用缓存
    pub enable_cache: bool,
    /// 缓存最大条目数
    pub cache_max_entries: usize,
    /// 缓存过期时间（秒），0 表示永不过期
    pub cache_ttl_secs: u64,
    /// 最大并发执行数
    pub max_concurrency: usize,
}

impl Default for ExecutorConfig {
    fn default() -> Self {
        Self {
            default_timeout_ms: 30000,   // 30秒
            max_retries: 3,               // 最多3次重试
            retry_delay_ms: 100,          // 100毫秒重试间隔
            enable_cache: true,           // 默认启用缓存
            cache_max_entries: 1000,      // 最多1000条缓存
            cache_ttl_secs: 300,          // 5分钟过期
            max_concurrency: 10,          // 最多10个并发
        }
    }
}

/// 缓存条目
#[derive(Clone)]
struct CacheEntry {
    /// 缓存值
    value: JsonValue,
    /// 创建时间
    created_at: Instant,
}

impl CacheEntry {
    fn new(value: JsonValue) -> Self {
        Self {
            value,
            created_at: Instant::now(),
        }
    }

    /// 检查是否过期
    fn is_expired(&self, ttl_secs: u64) -> bool {
        if ttl_secs == 0 {
            return false;
        }
        self.created_at.elapsed() > Duration::from_secs(ttl_secs)
    }
}

/// 执行统计
#[derive(Debug, Clone, Default)]
pub struct ExecutionStats {
    /// 总执行次数
    pub total_executions: u64,
    /// 成功次数
    pub successful_executions: u64,
    /// 失败次数
    pub failed_executions: u64,
    /// 超时次数
    pub timeout_count: u64,
    /// 缓存命中次数
    pub cache_hits: u64,
    /// 缓存未命中次数
    pub cache_misses: u64,
    /// 总执行时间（毫秒）
    pub total_execution_time_ms: u64,
}

impl ExecutionStats {
    /// 计算成功率
    pub fn success_rate(&self) -> f64 {
        if self.total_executions == 0 {
            return 0.0;
        }
        self.successful_executions as f64 / self.total_executions as f64
    }

    /// 计算平均执行时间
    pub fn avg_execution_time_ms(&self) -> f64 {
        if self.total_executions == 0 {
            return 0.0;
        }
        self.total_execution_time_ms as f64 / self.total_executions as f64
    }

    /// 计算缓存命中率
    pub fn cache_hit_rate(&self) -> f64 {
        let total = self.cache_hits + self.cache_misses;
        if total == 0 {
            return 0.0;
        }
        self.cache_hits as f64 / total as f64
    }
}

/// 工具执行器
///
/// 提供工具执行的高级功能：
/// - 超时控制
/// - 自动重试
/// - 结果缓存
/// - 并发控制
/// - 执行统计
///
/// # 示例
///
/// ```rust
/// use chenyi_kernel::tools::{ToolRegistry, ToolExecutor, ExecutorConfig};
/// use std::sync::Arc;
///
/// let registry = Arc::new(ToolRegistry::new());
/// let config = ExecutorConfig::default();
///
/// let executor = ToolExecutor::new_with_config(registry, config);
///
/// // 执行工具
/// let result = executor.execute("my_tool", serde_json::json!({"input": "test"})).await?;
/// ```
pub struct ToolExecutor {
    /// 工具注册表
    registry: Arc<ToolRegistry>,
    /// 配置
    config: ExecutorConfig,
    /// 缓存
    cache: RwLock<HashMap<String, CacheEntry>>,
    /// 并发控制信号量
    semaphore: Semaphore,
    /// 执行统计
    stats: RwLock<ExecutionStats>,
}

impl ToolExecutor {
    /// 创建默认配置的执行器
    pub fn new(registry: Arc<ToolRegistry>) -> Self {
        Self::new_with_config(registry, ExecutorConfig::default())
    }

    /// 创建带配置的执行器
    pub fn new_with_config(registry: Arc<ToolRegistry>, config: ExecutorConfig) -> Self {
        Self {
            registry,
            semaphore: Semaphore::new(config.max_concurrency),
            cache: RwLock::new(HashMap::new()),
            stats: RwLock::new(ExecutionStats::default()),
            config,
        }
    }

    /// 执行工具
    ///
    /// # 参数
    ///
    /// * `name` - 工具名称
    /// * `params` - 输入参数
    ///
    /// # 返回
    ///
    /// 返回执行结果或错误
    pub async fn execute(&self, name: &str, params: JsonValue) -> ToolResult {
        // 获取工具
        let tool = self.registry.get(name).ok_or_else(|| {
            ToolError::not_found(name)
        })?;

        // 验证参数
        tool.validate_params(&params)?;

        // 检查缓存
        if self.config.enable_cache {
            let cache_key = self.cache_key(name, &params);
            if let Some(cached) = self.get_cached(&cache_key) {
                debug!("Tool '{}' cache hit", name);
                self.stats.write().cache_hits += 1;
                return Ok(cached);
            }
            self.stats.write().cache_misses += 1;
        }

        // 执行并处理重试
        let result = self.execute_with_retry(&tool, params.clone()).await;

        // 缓存成功结果
        if self.config.enable_cache && result.is_ok() {
            let cache_key = self.cache_key(name, &params);
            self.set_cached(cache_key, result.clone().unwrap());
        }

        result
    }

    /// 带重试的执行
    async fn execute_with_retry(&self, tool: &Arc<dyn Tool>, params: JsonValue) -> ToolResult {
        let name = tool.name().to_string();
        let mut last_error: Option<ToolError> = None;
        let mut attempts = 0;
        let max_attempts = self.config.max_retries + 1;

        for attempt in 1..=max_attempts {
            attempts = attempt;
            
            match self.execute_once(&name, tool.clone(), params.clone()).await {
                Ok(result) => {
                    if attempt > 1 {
                        info!("Tool '{}' succeeded on attempt {}", name, attempt);
                    }
                    return Ok(result);
                }
                Err(e) => {
                    warn!("Tool '{}' failed on attempt {}: {}", name, attempt, e);
                    last_error = Some(e.clone());

                    // 检查是否可重试
                    if attempt < max_attempts && e.is_retryable() {
                        tokio::time::sleep(Duration::from_millis(self.config.retry_delay_ms)).await;
                    } else {
                        break;
                    }
                }
            }
        }

        // 所有重试失败
        let last_error = last_error.unwrap_or_else(|| ToolError::Other("Unknown error".into()));
        
        if attempts > 1 {
            Err(ToolError::retry_exhausted(&name, attempts, last_error.to_string()))
        } else {
            Err(last_error)
        }
    }

    /// 单次执行
    async fn execute_once(&self, name: &str, tool: Arc<dyn Tool>, params: JsonValue) -> ToolResult {
        // 获取并发许可
        let _permit = self.semaphore.acquire().await
            .map_err(|_| ToolError::Other("Semaphore acquire failed".into()))?;

        let start = Instant::now();
        let timeout_duration = Duration::from_millis(
            tool.info().default_timeout_ms.max(self.config.default_timeout_ms)
        );

        // 带超时执行
        let result = timeout(timeout_duration, async {
            // 使用 spawn_blocking 执行同步工具
            tokio::task::spawn_blocking(move || tool.execute(params)).await
                .map_err(|e| ToolError::execution_failed(name, e.to_string()))?
        }).await;

        // 更新统计
        let elapsed = start.elapsed();
        let mut stats = self.stats.write();
        stats.total_executions += 1;
        stats.total_execution_time_ms += elapsed.as_millis() as u64;

        match result {
            Ok(Ok(value)) => {
                stats.successful_executions += 1;
                debug!("Tool '{}' executed in {:?}", name, elapsed);
                Ok(value)
            }
            Ok(Err(e)) => {
                stats.failed_executions += 1;
                Err(e)
            }
            Err(_) => {
                stats.timeout_count += 1;
                stats.failed_executions += 1;
                Err(ToolError::timeout(name, timeout_duration))
            }
        }
    }

    /// 生成缓存键
    fn cache_key(&self, name: &str, params: &JsonValue) -> String {
        // 简单实现：使用名称和参数序列化
        // 生产环境可考虑使用哈希
        format!("{}:{}", name, params.to_string())
    }

    /// 从缓存获取
    fn get_cached(&self, key: &str) -> Option<JsonValue> {
        let cache = self.cache.read();
        cache.get(key).and_then(|entry| {
            if entry.is_expired(self.config.cache_ttl_secs) {
                None
            } else {
                Some(entry.value.clone())
            }
        })
    }

    /// 设置缓存
    fn set_cached(&self, key: String, value: JsonValue) {
        let mut cache = self.cache.write();
        
        // 检查缓存大小，超过限制时清理
        if cache.len() >= self.config.cache_max_entries {
            // 简单策略：清除一半的缓存
            // 生产环境可使用 LRU 等策略
            let keys: Vec<String> = cache.keys()
                .take(cache.len() / 2)
                .cloned()
                .collect();
            for k in keys {
                cache.remove(&k);
            }
        }
        
        cache.insert(key, CacheEntry::new(value));
    }

    /// 清空缓存
    pub fn clear_cache(&self) {
        self.cache.write().clear();
    }

    /// 获取缓存大小
    pub fn cache_size(&self) -> usize {
        self.cache.read().len()
    }

    /// 获取执行统计
    pub fn stats(&self) -> ExecutionStats {
        self.stats.read().clone()
    }

    /// 重置统计
    pub fn reset_stats(&self) {
        *self.stats.write() = ExecutionStats::default();
    }

    /// 检查工具是否存在
    pub fn has_tool(&self, name: &str) -> bool {
        self.registry.contains(name)
    }

    /// 获取工具信息
    pub fn tool_info(&self, name: &str) -> Option<super::ToolInfo> {
        self.registry.get(name).map(|t| t.info())
    }

    /// 列出所有工具
    pub fn list_tools(&self) -> Vec<String> {
        self.registry.list()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_executor_config_default() {
        let config = ExecutorConfig::default();
        
        assert_eq!(config.default_timeout_ms, 30000);
        assert_eq!(config.max_retries, 3);
        assert!(config.enable_cache);
    }

    #[test]
    fn test_cache_entry() {
        let entry = CacheEntry::new(serde_json::json!({"test": 1}));
        assert!(!entry.is_expired(300));
        assert!(!entry.is_expired(0));
    }

    #[test]
    fn test_execution_stats() {
        let mut stats = ExecutionStats::default();
        
        stats.total_executions = 10;
        stats.successful_executions = 8;
        stats.failed_executions = 2;
        stats.cache_hits = 5;
        stats.cache_misses = 5;
        stats.total_execution_time_ms = 1000;

        assert!((stats.success_rate() - 0.8).abs() < 0.001);
        assert!((stats.avg_execution_time_ms() - 100.0).abs() < 0.001);
        assert!((stats.cache_hit_rate() - 0.5).abs() < 0.001);
    }

    #[tokio::test]
    async fn test_execute_not_found() {
        let registry = Arc::new(ToolRegistry::new());
        let executor = ToolExecutor::new(registry);

        let result = executor.execute("nonexistent", serde_json::json!({})).await;
        assert!(result.is_err());
        
        match result.unwrap_err() {
            ToolError::NotFound(name) => assert_eq!(name, "nonexistent"),
            _ => panic!("Expected NotFound error"),
        }
    }
}
