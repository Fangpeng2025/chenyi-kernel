//! 转录管理器
//! 
//! 管理 JSONL 格式的对话转录

use std::fs::{self, File, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::store::SessionMeta;

/// 转录管理器
pub struct TranscriptManager {
    /// 数据目录
    data_dir: PathBuf,
}

/// 消息 ID
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct MessageId(String);

impl MessageId {
    pub fn new() -> Self {
        Self(Uuid::new_v4().to_string())
    }
    
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl Default for MessageId {
    fn default() -> Self {
        Self::new()
    }
}

/// 消息条目
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MessageEntry {
    /// 消息 ID
    pub id: MessageId,
    /// 父消息 ID
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parent_id: Option<MessageId>,
    /// 角色
    pub role: Role,
    /// 内容
    pub content: String,
    /// 时间戳
    pub timestamp: DateTime<Utc>,
    /// 工具调用
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tool_calls: Option<Vec<ToolCall>>,
    /// 工具结果
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tool_result: Option<ToolResult>,
}

/// 角色
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Role {
    System,
    User,
    Assistant,
    Tool,
}

/// 工具调用
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolCall {
    pub id: String,
    pub name: String,
    pub arguments: serde_json::Value,
}

/// 工具结果
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolResult {
    pub tool_call_id: String,
    pub content: String,
    pub success: bool,
}

/// 压缩条目
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompactionEntry {
    #[serde(rename = "type")]
    pub entry_type: String,
    pub id: String,
    pub timestamp: DateTime<Utc>,
    pub summary: String,
    pub tokens_before: usize,
    pub first_kept_id: Option<String>,
}

impl MessageEntry {
    /// 创建用户消息
    pub fn user(content: String) -> Self {
        Self {
            id: MessageId::new(),
            parent_id: None,
            role: Role::User,
            content,
            timestamp: Utc::now(),
            tool_calls: None,
            tool_result: None,
        }
    }
    
    /// 创建助手消息
    pub fn assistant(content: String) -> Self {
        Self {
            id: MessageId::new(),
            parent_id: None,
            role: Role::Assistant,
            content,
            timestamp: Utc::now(),
            tool_calls: None,
            tool_result: None,
        }
    }
    
    /// 创建工具调用消息
    pub fn tool_call(calls: Vec<ToolCall>) -> Self {
        Self {
            id: MessageId::new(),
            parent_id: None,
            role: Role::Assistant,
            content: String::new(),
            timestamp: Utc::now(),
            tool_calls: Some(calls),
            tool_result: None,
        }
    }
    
    /// 创建工具结果消息
    pub fn tool_result(tool_call_id: String, content: String, success: bool) -> Self {
        let content_clone = content.clone();
        Self {
            id: MessageId::new(),
            parent_id: None,
            role: Role::Tool,
            content,
            timestamp: Utc::now(),
            tool_calls: None,
            tool_result: Some(ToolResult {
                tool_call_id,
                content: content_clone,
                success,
            }),
        }
    }
    
    /// 创建系统消息
    pub fn system(content: String) -> Self {
        Self {
            id: MessageId::new(),
            parent_id: None,
            role: Role::System,
            content,
            timestamp: Utc::now(),
            tool_calls: None,
            tool_result: None,
        }
    }
}

impl TranscriptManager {
    /// 创建新的转录管理器
    pub fn new(data_dir: &PathBuf) -> Result<Self, super::SessionError> {
        Ok(Self {
            data_dir: data_dir.clone(),
        })
    }
    
    /// 获取转录文件路径
    fn transcript_path(&self, session_id: &str) -> PathBuf {
        self.data_dir.join(format!("{}.jsonl", session_id))
    }
    
    /// 创建新的转录文件
    pub fn create(&self, session_id: &str, meta: &SessionMeta) -> Result<(), super::SessionError> {
        let path = self.transcript_path(session_id);
        
        let mut file = File::create(&path)?;
        
        // 写入会话头
        let header = serde_json::json!({
            "type": "session",
            "id": session_id,
            "timestamp": meta.started_at.to_rfc3339(),
            "chat_type": meta.chat_type,
        });
        
        writeln!(file, "{}", serde_json::to_string(&header)?)?;
        
        Ok(())
    }
    
    /// 追加消息
    pub fn append(&self, session_id: &str, entry: &MessageEntry) -> Result<(), super::SessionError> {
        let path = self.transcript_path(session_id);
        
        let mut file = OpenOptions::new()
            .append(true)
            .open(&path)?;
        
        writeln!(file, "{}", serde_json::to_string(entry)?)?;
        
        Ok(())
    }
    
    /// 加载转录
    pub fn load(&self, session_id: &str) -> Result<Vec<MessageEntry>, super::SessionError> {
        let path = self.transcript_path(session_id);
        
        if !path.exists() {
            return Ok(Vec::new());
        }
        
        let file = File::open(&path)?;
        let reader = BufReader::new(file);
        let mut messages = Vec::new();
        
        for line in reader.lines() {
            let line = line?;
            
            // 跳过会话头
            if line.contains("\"type\":\"session\"") {
                continue;
            }
            
            // 跳过压缩条目
            if line.contains("\"type\":\"compaction\"") {
                continue;
            }
            
            // 解析消息
            if let Ok(entry) = serde_json::from_str::<MessageEntry>(&line) {
                messages.push(entry);
            }
        }
        
        Ok(messages)
    }
    
    /// 重写转录 (压缩后)
    pub fn rewrite(
        &self,
        session_id: &str,
        messages: &[MessageEntry],
        summary: &str,
    ) -> Result<(), super::SessionError> {
        let path = self.transcript_path(session_id);
        
        // 创建备份
        let backup_path = path.with_extension("jsonl.bak");
        if path.exists() {
            fs::copy(&path, &backup_path)?;
        }
        
        // 重写文件
        let mut file = File::create(&path)?;
        
        // 写入会话头
        let header = serde_json::json!({
            "type": "session",
            "id": session_id,
            "timestamp": Utc::now().to_rfc3339(),
        });
        writeln!(file, "{}", serde_json::to_string(&header)?)?;
        
        // 写入压缩条目
        let compaction = CompactionEntry {
            entry_type: "compaction".to_string(),
            id: Uuid::new_v4().to_string(),
            timestamp: Utc::now(),
            summary: summary.to_string(),
            tokens_before: 0,
            first_kept_id: messages.first().map(|m| m.id.as_str().to_string()),
        };
        writeln!(file, "{}", serde_json::to_string(&compaction)?)?;
        
        // 写入消息
        for entry in messages {
            writeln!(file, "{}", serde_json::to_string(entry)?)?;
        }
        
        // 删除备份
        if backup_path.exists() {
            fs::remove_file(&backup_path)?;
        }
        
        Ok(())
    }
    
    /// 删除转录
    pub fn delete(&self, session_id: &str) -> Result<(), super::SessionError> {
        let path = self.transcript_path(session_id);
        if path.exists() {
            fs::remove_file(&path)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;
    
    #[test]
    fn test_transcript_create_and_load() {
        let dir = tempdir().unwrap();
        let data_dir = dir.path().to_path_buf();
        
        let manager = TranscriptManager::new(&data_dir).unwrap();
        
        let meta = SessionMeta {
            session_id: "test-session".to_string(),
            session_key: "main".to_string(),
            started_at: Utc::now(),
            last_interaction_at: Utc::now(),
            chat_type: "direct".to_string(),
            channel: None,
            peer: None,
            token_usage: Default::default(),
            compaction_count: 0,
        };
        
        manager.create("test-session", &meta).unwrap();
        
        let message = MessageEntry::user("你好".to_string());
        manager.append("test-session", &message).unwrap();
        
        let messages = manager.load("test-session").unwrap();
        assert_eq!(messages.len(), 1);
        assert_eq!(messages[0].content, "你好");
    }
}
