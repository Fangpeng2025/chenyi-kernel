//! 会话管理器
//! 
//! 核心功能：
//! - 会话路由 (消息 → sessionKey)
//! - 会话生命周期管理
//! - JSONL 持久化
//! - 自动压缩

pub mod router;
pub mod store;
pub mod transcript;
pub mod compaction;
pub mod token_counter;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use parking_lot::RwLock;
use chrono::{DateTime, Utc, Timelike};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub use router::{SessionRouter, SessionKey, MessageContext, DmScope};
pub use store::{SessionStore, SessionMeta};
pub use transcript::{TranscriptManager, MessageEntry, MessageId, Role};
pub use compaction::{CompactionEngine, CompactionConfig};
pub use token_counter::TokenCounter;

/// 会话管理器
pub struct SessionManager {
    /// 会话存储
    store: RwLock<SessionStore>,
    /// 转录管理器
    transcript: Arc<TranscriptManager>,
    /// 压缩引擎
    compaction: Arc<CompactionEngine>,
    /// 会话路由器
    router: SessionRouter,
    /// 活跃会话缓存
    active_sessions: RwLock<HashMap<SessionKey, Session>>,
    /// 配置
    config: SessionConfig,
}

/// 会话
#[derive(Debug, Clone)]
pub struct Session {
    /// 会话 ID
    pub id: SessionId,
    /// 会话键
    pub key: SessionKey,
    /// 消息历史 (内存缓存)
    pub messages: Vec<MessageEntry>,
    /// 元数据
    pub meta: SessionMeta,
    /// Token 计数
    pub token_count: usize,
    /// 压缩计数
    pub compaction_count: usize,
}

/// 会话 ID
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SessionId(String);

impl SessionId {
    pub fn new() -> Self {
        Self(Uuid::new_v4().to_string())
    }
    
    pub fn from_str(s: &str) -> Self {
        Self(s.to_string())
    }
    
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl Default for SessionId {
    fn default() -> Self {
        Self::new()
    }
}

/// 会话配置
#[derive(Debug, Clone)]
pub struct SessionConfig {
    /// 数据目录
    pub data_dir: PathBuf,
    /// DM 隔离策略
    pub dm_scope: DmScope,
    /// 最大 Token 数
    pub max_tokens: usize,
    /// 压缩阈值 (0.0 - 1.0)
    pub compression_threshold: f32,
    /// 每日重置时间 (小时, 0-23)
    pub daily_reset_hour: u8,
    /// 空闲重置时间 (分钟)
    pub idle_reset_minutes: Option<u64>,
    /// 最大缓存会话数
    pub max_cached_sessions: usize,
}

impl Default for SessionConfig {
    fn default() -> Self {
        Self {
            data_dir: PathBuf::from("./data/sessions"),
            dm_scope: DmScope::PerChannelPeer,
            max_tokens: 128000,
            compression_threshold: 0.9,
            daily_reset_hour: 4,
            idle_reset_minutes: Some(120),
            max_cached_sessions: 100,
        }
    }
}

/// 会话错误
#[derive(Debug, thiserror::Error)]
pub enum SessionError {
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
    
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),
    
    #[error("Session not found: {0}")]
    NotFound(String),
    
    #[error("Session already exists: {0}")]
    AlreadyExists(String),
    
    #[error("Invalid session key: {0}")]
    InvalidKey(String),
    
    #[error("Compaction failed: {0}")]
    CompactionFailed(String),
    
    #[error("Summarization failed: {0}")]
    SummarizationFailed(String),
}

impl From<String> for SessionError {
    fn from(s: String) -> Self {
        SessionError::SummarizationFailed(s)
    }
}

impl SessionManager {
    /// 创建新的会话管理器
    pub fn new(config: SessionConfig) -> Result<Self, SessionError> {
        // 确保数据目录存在
        std::fs::create_dir_all(&config.data_dir)?;
        
        let store = RwLock::new(SessionStore::new(&config.data_dir)?);
        let transcript = Arc::new(TranscriptManager::new(&config.data_dir)?);
        let compaction = Arc::new(CompactionEngine::new(CompactionConfig {
            max_tokens: config.max_tokens,
            compression_threshold: config.compression_threshold,
            keep_ratio: 0.2,
        }));
        let router = SessionRouter::new(config.dm_scope.clone());
        
        Ok(Self {
            store,
            transcript,
            compaction,
            router,
            active_sessions: RwLock::new(HashMap::new()),
            config,
        })
    }
    
    /// 路由消息到会话
    pub fn route(&self, context: &MessageContext) -> SessionKey {
        self.router.route(context)
    }
    
    /// 获取或创建会话
    pub fn get_or_create(&self, key: &SessionKey) -> Result<Session, SessionError> {
        // 先查缓存
        {
            let cache = self.active_sessions.read();
            if let Some(session) = cache.get(key) {
                // 检查是否需要重置
                if self.should_reset(&session.meta) {
                    return self.create_new_session(key);
                }
                return Ok(session.clone());
            }
        }
        
        // 从存储加载
        if let Some(meta) = self.store.read().get(key)? {
            if self.should_reset(&meta) {
                return self.create_new_session(key);
            }
            return self.load_session(key, meta);
        }
        
        // 创建新会话
        self.create_new_session(key)
    }
    
    /// 加载现有会话
    fn load_session(&self, key: &SessionKey, meta: SessionMeta) -> Result<Session, SessionError> {
        // 加载消息历史
        let messages = self.transcript.load(&meta.session_id)?;
        
        // 计算 Token 数
        let token_count = self.compaction.count_tokens(&messages);
        
        let session = Session {
            id: SessionId::from_str(&meta.session_id),
            key: key.clone(),
            messages,
            meta: meta.clone(),
            token_count,
            compaction_count: meta.compaction_count,
        };
        
        // 缓存
        self.cache_session(key, session.clone());
        
        Ok(session)
    }
    
    /// 创建新会话
    fn create_new_session(&self, key: &SessionKey) -> Result<Session, SessionError> {
        let session_id = SessionId::new();
        let now = Utc::now();
        
        let meta = SessionMeta {
            session_id: session_id.as_str().to_string(),
            session_key: key.as_str().to_string(),
            started_at: now,
            last_interaction_at: now,
            chat_type: format!("{:?}", key.chat_type()),
            channel: key.channel(),
            peer: key.peer(),
            token_usage: Default::default(),
            compaction_count: 0,
        };
        
        // 创建转录文件
        self.transcript.create(session_id.as_str(), &meta)?;
        
        // 保存元数据
        self.store.write().set(key, &meta)?;
        
        let session = Session {
            id: session_id,
            key: key.clone(),
            messages: Vec::new(),
            meta: meta.clone(),
            token_count: 0,
            compaction_count: 0,
        };
        
        // 缓存
        self.cache_session(key, session.clone());
        
        Ok(session)
    }
    
    /// 添加消息
    pub fn add_message(&self, key: &SessionKey, message: MessageEntry) -> Result<(), SessionError> {
        let mut cache = self.active_sessions.write();
        
        if let Some(session) = cache.get_mut(key) {
            // 追加到内存
            session.messages.push(message.clone());
            
            // 更新 Token 计数
            session.token_count += self.compaction.count_message_tokens(&message);
            
            // 更新元数据
            session.meta.last_interaction_at = Utc::now();
            session.meta.token_usage.prompt += message.content.len() as u32 / 4;
            
            // 持久化到 JSONL
            self.transcript.append(session.id.as_str(), &message)?;
            
            // 更新存储
            self.store.write().update(key, &session.meta)?;
        }
        
        Ok(())
    }
    
    /// 获取会话消息
    pub fn get_messages(&self, key: &SessionKey) -> Result<Vec<MessageEntry>, SessionError> {
        let cache = self.active_sessions.read();
        
        if let Some(session) = cache.get(key) {
            return Ok(session.messages.clone());
        }
        
        // 从磁盘加载
        if let Some(meta) = self.store.read().get(key)? {
            return self.transcript.load(&meta.session_id);
        }
        
        Ok(Vec::new())
    }
    
    /// 检查是否需要压缩
    pub fn needs_compression(&self, key: &SessionKey) -> bool {
        let cache = self.active_sessions.read();
        
        if let Some(session) = cache.get(key) {
            return self.compaction.needs_compression(session.token_count);
        }
        
        false
    }
    
    /// 压缩会话
    pub async fn compact<F>(&self, key: &SessionKey, summarizer: F) -> Result<(), SessionError>
    where
        F: Fn(&[MessageEntry]) -> Result<String, String>
    {
        let mut cache = self.active_sessions.write();
        
        if let Some(session) = cache.get_mut(key) {
            // 执行压缩
            let result = self.compaction.compact(&session.messages, summarizer)?;
            
            // 更新会话
            session.messages = result.messages;
            session.token_count = result.token_count;
            session.compaction_count += 1;
            session.meta.compaction_count += 1;
            
            // 重新持久化
            self.transcript.rewrite(session.id.as_str(), &session.messages, &result.summary)?;
            self.store.write().update(key, &session.meta)?;
            
            return Ok(());
        }
        
        Err(SessionError::NotFound(key.as_str().to_string()))
    }
    
    /// 清空会话
    pub fn clear(&self, key: &SessionKey) -> Result<(), SessionError> {
        let mut cache = self.active_sessions.write();
        cache.remove(key);
        
        // 创建新会话
        self.create_new_session(key)?;
        
        Ok(())
    }
    
    /// 检查是否需要重置
    fn should_reset(&self, meta: &SessionMeta) -> bool {
        let now = Utc::now();
        
        // 检查每日重置
        if self.should_daily_reset(meta, now) {
            return true;
        }
        
        // 检查空闲重置
        if let Some(idle_minutes) = self.config.idle_reset_minutes {
            if self.should_idle_reset(meta, now, idle_minutes) {
                return true;
            }
        }
        
        false
    }
    
    /// 检查每日重置
    fn should_daily_reset(&self, meta: &SessionMeta, now: DateTime<Utc>) -> bool {
        let started_date = meta.started_at.date_naive();
        let now_date = now.date_naive();
        
        // 如果不是同一天，检查是否过了重置时间
        if now_date > started_date {
            let reset_hour = self.config.daily_reset_hour as u32;
            let now_hour = now.hour();
            
            // 如果当前时间已过重置时间
            return now_hour >= reset_hour;
        }
        
        false
    }
    
    /// 检查空闲重置
    fn should_idle_reset(&self, meta: &SessionMeta, now: DateTime<Utc>, idle_minutes: u64) -> bool {
        let elapsed = now.signed_duration_since(meta.last_interaction_at);
        elapsed.num_minutes() >= idle_minutes as i64
    }
    
    /// 缓存会话
    fn cache_session(&self, key: &SessionKey, session: Session) {
        let mut cache = self.active_sessions.write();
        
        // 如果缓存满了，移除最旧的
        if cache.len() >= self.config.max_cached_sessions {
            let oldest = cache.iter()
                .min_by_key(|(_, s)| s.meta.last_interaction_at)
                .map(|(k, _)| k.clone());
            
            if let Some(key) = oldest {
                cache.remove(&key);
            }
        }
        
        cache.insert(key.clone(), session);
    }
    
    /// 获取统计信息
    pub fn stats(&self) -> SessionStats {
        let cache = self.active_sessions.read();
        SessionStats {
            active_sessions: cache.len(),
            total_sessions: self.store.read().count().unwrap_or(0),
        }
    }
}

/// 会话统计
#[derive(Debug, Clone)]
pub struct SessionStats {
    pub active_sessions: usize,
    pub total_sessions: usize,
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;
    
    #[test]
    fn test_session_manager_create() {
        let dir = tempdir().unwrap();
        let config = SessionConfig {
            data_dir: dir.path().to_path_buf(),
            ..Default::default()
        };
        
        let manager = SessionManager::new(config).unwrap();
        
        let context = MessageContext {
            channel: "webchat".to_string(),
            sender: "user1".to_string(),
            account: None,
            group: None,
            channel_id: None,
        };
        
        let key = manager.route(&context);
        let session = manager.get_or_create(&key).unwrap();
        
        assert!(!session.id.as_str().is_empty());
    }
    
    #[test]
    fn test_add_message() {
        let dir = tempdir().unwrap();
        let config = SessionConfig {
            data_dir: dir.path().to_path_buf(),
            ..Default::default()
        };
        
        let manager = SessionManager::new(config).unwrap();
        
        let context = MessageContext {
            channel: "webchat".to_string(),
            sender: "user1".to_string(),
            account: None,
            group: None,
            channel_id: None,
        };
        
        let key = manager.route(&context);
        
        // 先创建会话
        manager.get_or_create(&key).unwrap();
        
        let message = MessageEntry {
            id: MessageId::new(),
            parent_id: None,
            role: Role::User,
            content: "你好".to_string(),
            timestamp: Utc::now(),
            tool_calls: None,
            tool_result: None,
        };
        
        manager.add_message(&key, message).unwrap();
        
        let messages = manager.get_messages(&key).unwrap();
        assert_eq!(messages.len(), 1);
    }
}
