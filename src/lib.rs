//! 晨翼Agent 内核 - 主入口
//! 
//! 高性能 AI Agent 内核，提供：
//! - 会话管理 (Session Management)
//! - 记忆引擎 (Memory Engine)
//! - 上下文管理 (Context Engine)
//! - 任务调度 (Task Scheduler)
//! - 消息总线 (Message Bus)
//! - 沙箱隔离 (Sandbox)
//! - LLM 客户端 (LLM Client)
//! - 向量引擎 (Vector Engine)
//! - 存储引擎 (Storage Engine)

pub mod session;
pub mod memory;
pub mod context;
pub mod scheduler;
pub mod bus;
pub mod sandbox;
pub mod llm;
pub mod vectors;
pub mod storage;
pub mod permissions;
pub mod plugins;
pub mod types;
pub mod tools;
pub mod skills;

use std::sync::Arc;
use parking_lot::{Mutex, RwLock};
use crate::context::MemoryContext;

/// Agent 内核
pub struct AgentKernel {
    /// 会话管理器
    session: Arc<session::SessionManager>,
    /// 记忆引擎
    memory: Arc<RwLock<memory::MemoryEngine>>,
    /// 上下文引擎
    context: Arc<context::ContextEngine>,
    /// 任务调度器
    scheduler: Arc<Mutex<scheduler::TaskScheduler>>,
    /// 消息总线
    bus: Arc<bus::MessageBus>,
    /// 沙箱
    sandbox: Arc<Mutex<sandbox::Sandbox>>,
    /// 权限管理
    permissions: Arc<permissions::PermissionManager>,
    /// LLM 客户端
    llm: Arc<llm::LLMClient>,
    /// 向量引擎
    vectors: Arc<Mutex<vectors::VectorEngine>>,
    /// 存储引擎
    storage: Arc<storage::StorageEngine>,
    /// 插件加载器
    plugins: Arc<Mutex<plugins::PluginLoader>>,
}

impl AgentKernel {
    /// 创建新的 Agent 内核
    pub fn new(config: KernelConfig) -> Result<Self, KernelError> {
        Ok(Self {
            session: Arc::new(session::SessionManager::new(config.session)?),
            memory: Arc::new(RwLock::new(memory::MemoryEngine::new(config.memory)?)),
            context: Arc::new(context::ContextEngine::new(config.context)),
            scheduler: Arc::new(Mutex::new(scheduler::TaskScheduler::new(config.scheduler))),
            bus: Arc::new(bus::MessageBus::new()),
            sandbox: Arc::new(Mutex::new(sandbox::Sandbox::new(config.sandbox))),
            permissions: Arc::new(permissions::PermissionManager::new()),
            llm: Arc::new(llm::LLMClient::new(config.llm)),
            vectors: Arc::new(Mutex::new(vectors::VectorEngine::new(config.vectors))),
            storage: Arc::new(storage::StorageEngine::new(config.storage)),
            plugins: Arc::new(Mutex::new(plugins::PluginLoader::new())),
        })
    }
    
    /// 处理消息 (核心流程)
    pub async fn process(&self, msg: InboundMessage) -> Result<OutboundMessage, KernelError> {
        // 1. 路由到会话
        let session_key = self.session.route(&msg.context);
        
        // 2. 获取或创建会话
        let session = self.session.get_or_create(&session_key)?;
        
        // 3. Active Memory: 主动检索相关记忆
        let memory_summary = self.memory.read().active_recall(&msg.content).await?;
        
        // 4. 构建上下文消息
        let memory_context = memory_summary.as_ref().map(|s| MemoryContext {
            summary: s.clone(),
            hits: vec![],
        });
        let context_messages = self.context.build(&session, memory_context.as_ref());
        
        // 5. 检查是否需要压缩
        if self.session.needs_compression(&session_key) {
            // TODO: 实现压缩逻辑
            // 需要调用 LLM 生成摘要
        }
        
        // 6. 转换为 LLM 请求格式
        let llm_messages: Vec<llm::Message> = context_messages
            .into_iter()
            .map(|m| llm::Message {
                role: match m.role {
                    session::Role::System => llm::Role::System,
                    session::Role::User => llm::Role::User,
                    session::Role::Assistant => llm::Role::Assistant,
                    session::Role::Tool => llm::Role::Tool,
                },
                content: m.content,
            })
            .collect();
        
        let request = llm::ChatRequest {
            messages: llm_messages,
            model: self.llm.default_model(),
            temperature: 0.7,
            max_tokens: 4096,
            tools: vec![],
        };
        
        // 7. 调用 LLM
        let response = self.llm.chat(request).await?;
        
        // 8. 保存消息
        let user_entry = session::MessageEntry::user(msg.content.clone());
        let assistant_entry = session::MessageEntry::assistant(response.content.clone());
        
        self.session.add_message(&session_key, user_entry)?;
        self.session.add_message(&session_key, assistant_entry)?;
        
        // 9. 索引到记忆
        self.memory.write().index(&msg.content, memory::MemorySource::Session(session.id.as_str().to_string())).await?;
        self.memory.write().index(&response.content, memory::MemorySource::Session(session.id.as_str().to_string())).await?;
        
        Ok(OutboundMessage {
            content: response.content,
            session_key,
        })
    }
    
    /// 发送消息 (兼容旧接口)
    pub async fn chat(&self, message: String) -> Result<String, KernelError> {
        let msg = InboundMessage {
            context: session::MessageContext::default(),
            content: message,
        };
        
        let response = self.process(msg).await?;
        Ok(response.content)
    }
    
    /// 搜索记忆
    pub async fn search_memory(&self, query: &str, k: usize) -> Result<Vec<MemoryHit>, KernelError> {
        let hits = self.memory.read().search(query, k).await?;
        
        Ok(hits.into_iter().map(|hit| MemoryHit {
            id: hit.id,
            score: hit.score,
        }).collect())
    }
    
    /// 获取会话统计
    pub fn session_stats(&self) -> session::SessionStats {
        self.session.stats()
    }
    
    /// 发布事件
    pub fn publish(&self, event_type: bus::EventType, payload: Vec<u8>) {
        self.bus.publish(event_type, payload);
    }
    
    /// 订阅事件
    pub fn subscribe(&self, event_type: bus::EventType, handler: bus::EventHandler) {
        self.bus.subscribe(event_type, handler);
    }
}

/// 内核配置
pub struct KernelConfig {
    pub session: session::SessionConfig,
    pub memory: memory::MemoryConfig,
    pub context: context::ContextConfig,
    pub scheduler: scheduler::SchedulerConfig,
    pub sandbox: sandbox::SandboxConfig,
    pub llm: llm::LLMConfig,
    pub vectors: vectors::VectorConfig,
    pub storage: storage::StorageConfig,
}

impl Default for KernelConfig {
    fn default() -> Self {
        Self {
            session: session::SessionConfig::default(),
            memory: memory::MemoryConfig::default(),
            context: context::ContextConfig::default(),
            scheduler: scheduler::SchedulerConfig::default(),
            sandbox: sandbox::SandboxConfig::default(),
            llm: llm::LLMConfig::default(),
            vectors: vectors::VectorConfig::default(),
            storage: storage::StorageConfig::default(),
        }
    }
}

/// 入站消息
pub struct InboundMessage {
    pub context: session::MessageContext,
    pub content: String,
}

/// 出站消息
pub struct OutboundMessage {
    pub content: String,
    pub session_key: session::SessionKey,
}

/// 内存检索结果
pub struct MemoryHit {
    pub id: u64,
    pub score: f32,
}

/// 内核错误
#[derive(Debug, thiserror::Error)]
pub enum KernelError {
    #[error("Task failed: {0}")]
    TaskFailed(String),
    #[error("Unexpected result")]
    UnexpectedResult,
    #[error("Session error: {0}")]
    SessionError(#[from] session::SessionError),
    #[error("Memory error: {0}")]
    MemoryError(#[from] memory::MemoryError),
    #[error("Scheduler error: {0}")]
    SchedulerError(#[from] scheduler::SchedulerError),
    #[error("Sandbox error: {0}")]
    SandboxError(#[from] sandbox::SandboxError),
    #[error("LLM error: {0}")]
    LLMError(#[from] llm::LLMError),
    #[error("Vector error: {0}")]
    VectorError(#[from] vectors::VectorError),
    #[error("Storage error: {0}")]
    StorageError(#[from] storage::StorageError),
}