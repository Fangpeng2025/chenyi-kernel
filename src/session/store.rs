//! 会话存储
//! 
//! 管理会话元数据

use std::collections::HashMap;
use std::path::PathBuf;
use std::fs;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use super::router::SessionKey;

/// 会话存储
pub struct SessionStore {
    /// 存储路径
    path: PathBuf,
    /// 会话元数据
    sessions: HashMap<String, SessionMeta>,
}

/// 会话元数据
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionMeta {
    /// 会话 ID
    pub session_id: String,
    /// 会话键
    pub session_key: String,
    /// 会话开始时间
    pub started_at: DateTime<Utc>,
    /// 最后交互时间
    pub last_interaction_at: DateTime<Utc>,
    /// 聊天类型
    pub chat_type: String,
    /// 渠道
    #[serde(skip_serializing_if = "Option::is_none")]
    pub channel: Option<String>,
    /// 对等方
    #[serde(skip_serializing_if = "Option::is_none")]
    pub peer: Option<String>,
    /// Token 使用
    pub token_usage: TokenUsage,
    /// 压缩计数
    pub compaction_count: usize,
}

/// Token 使用统计
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TokenUsage {
    pub prompt: u32,
    pub completion: u32,
    pub total: u32,
}

impl Default for SessionMeta {
    fn default() -> Self {
        Self {
            session_id: String::new(),
            session_key: String::new(),
            started_at: Utc::now(),
            last_interaction_at: Utc::now(),
            chat_type: "private".to_string(),
            channel: None,
            peer: None,
            token_usage: TokenUsage::default(),
            compaction_count: 0,
        }
    }
}

impl SessionStore {
    /// 加载会话存储
    pub fn new(data_dir: &PathBuf) -> Result<Self, super::SessionError> {
        let path = data_dir.join("sessions.json");
        
        let sessions = if path.exists() {
            let content = fs::read_to_string(&path)?;
            serde_json::from_str(&content)?
        } else {
            HashMap::new()
        };
        
        Ok(Self { path, sessions })
    }
    
    /// 获取会话元数据
    pub fn get(&self, key: &SessionKey) -> Result<Option<SessionMeta>, super::SessionError> {
        Ok(self.sessions.get(key.as_str()).cloned())
    }
    
    /// 设置会话元数据
    pub fn set(&mut self, key: &SessionKey, meta: &SessionMeta) -> Result<(), super::SessionError> {
        self.sessions.insert(key.as_str().to_string(), meta.clone());
        self.save()
    }
    
    /// 更新会话元数据
    pub fn update(&mut self, key: &SessionKey, meta: &SessionMeta) -> Result<(), super::SessionError> {
        self.sessions.insert(key.as_str().to_string(), meta.clone());
        self.save()
    }
    
    /// 删除会话
    pub fn remove(&mut self, key: &SessionKey) -> Result<(), super::SessionError> {
        self.sessions.remove(key.as_str());
        self.save()
    }
    
    /// 获取会话数量
    pub fn count(&self) -> Result<usize, super::SessionError> {
        Ok(self.sessions.len())
    }
    
    /// 列出所有会话
    pub fn list(&self) -> Vec<SessionMeta> {
        self.sessions.values().cloned().collect()
    }
    
    /// 保存到文件
    fn save(&self) -> Result<(), super::SessionError> {
        let content = serde_json::to_string_pretty(&self.sessions)?;
        fs::write(&self.path, content)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;
    
    #[test]
    fn test_session_store() {
        let dir = tempdir().unwrap();
        let data_dir = dir.path().to_path_buf();
        
        let mut store = SessionStore::new(&data_dir).unwrap();
        
        let key = SessionKey::main();
        let meta = SessionMeta {
            session_id: "test-session".to_string(),
            session_key: key.as_str().to_string(),
            started_at: Utc::now(),
            last_interaction_at: Utc::now(),
            chat_type: "direct".to_string(),
            channel: None,
            peer: None,
            token_usage: Default::default(),
            compaction_count: 0,
        };
        
        store.set(&key, &meta).unwrap();
        
        let loaded = store.get(&key).unwrap();
        assert!(loaded.is_some());
        assert_eq!(loaded.unwrap().session_id, "test-session");
    }
}
