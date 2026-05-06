//! 上下文引擎
//! 
//! 构建和管理对话上下文：
//! - 系统提示词组装
//! - 工作区文件注入
//! - Token 计数
//! - 上下文优化

use std::collections::HashMap;
use chrono::Utc;

use crate::session::{Session, Role, MessageEntry, SessionMeta};
use crate::memory::MemoryHit;

/// 记忆上下文
#[derive(Debug, Clone)]
pub struct MemoryContext {
    pub summary: String,
    pub hits: Vec<MemoryHit>,
}

/// 上下文引擎
#[derive(Debug, Clone)]
pub struct ContextEngine {
    /// 系统提示词模板
    system_prompt_template: String,
    /// 工作区文件
    workspace_files: HashMap<String, String>,
    /// 配置
    config: ContextConfig,
}

/// 上下文配置
#[derive(Debug, Clone)]
pub struct ContextConfig {
    /// 最大 Token 数
    pub max_tokens: usize,
    /// 系统提示词最大字符
    pub max_system_chars: usize,
    /// 工作区文件最大字符
    pub max_file_chars: usize,
    /// 总注入最大字符
    pub max_total_chars: usize,
}

impl Default for ContextConfig {
    fn default() -> Self {
        Self {
            max_tokens: 128000,
            max_system_chars: 4000,
            max_file_chars: 2000,
            max_total_chars: 10000,
        }
    }
}

/// 上下文消息
#[derive(Debug, Clone)]
pub struct ContextMessage {
    pub role: Role,
    pub content: String,
}

impl ContextEngine {
    /// 创建新的上下文引擎
    pub fn new(config: ContextConfig) -> Self {
        Self {
            system_prompt_template: default_system_prompt(),
            workspace_files: HashMap::new(),
            config,
        }
    }
    
    /// 设置系统提示词模板
    pub fn set_system_prompt(&mut self, template: String) {
        self.system_prompt_template = template;
    }
    
    /// 添加工作区文件
    pub fn add_workspace_file(&mut self, name: String, content: String) {
        self.workspace_files.insert(name, content);
    }
    
    /// 移除工作区文件
    pub fn remove_workspace_file(&mut self, name: &str) {
        self.workspace_files.remove(name);
    }
    
    /// 构建完整上下文
    pub fn build(&self, session: &Session, memory: Option<&MemoryContext>) -> Vec<ContextMessage> {
        let mut messages = Vec::new();
        
        // 1. 系统提示词
        let system_prompt = self.build_system_prompt(memory);
        messages.push(ContextMessage {
            role: Role::System,
            content: system_prompt,
        });
        
        // 2. 会话历史
        for entry in &session.messages {
            messages.push(ContextMessage {
                role: entry.role,
                content: entry.content.clone(),
            });
        }
        
        messages
    }
    
    /// 构建系统提示词
    fn build_system_prompt(&self, memory: Option<&MemoryContext>) -> String {
        let mut prompt = String::new();
        
        // 基础身份
        prompt.push_str(&self.system_prompt_template);
        prompt.push_str("\n\n");
        
        // 工作区信息
        if !self.workspace_files.is_empty() {
            prompt.push_str(&self.format_workspace_section());
        }
        
        // 记忆上下文
        if let Some(mem) = memory {
            prompt.push_str(&format!("## 相关记忆\n{}\n\n", mem.summary));
        }
        
        // 时间信息
        prompt.push_str(&self.format_time_section());
        
        // 截断
        self.truncate(&prompt, self.config.max_system_chars)
    }
    
    /// 格式化工作区部分
    fn format_workspace_section(&self) -> String {
        let mut section = String::from("## 工作区\n\n");
        
        for (name, content) in &self.workspace_files {
            let truncated = self.truncate(content, self.config.max_file_chars);
            section.push_str(&format!("### {}\n```\n{}\n```\n\n", name, truncated));
        }
        
        section
    }
    
    /// 格式化时间部分
    fn format_time_section(&self) -> String {
        let now = Utc::now();
        format!(
            "## 当前时间\n{}\n\n",
            now.format("%Y-%m-%d %H:%M:%S UTC")
        )
    }
    
    /// 截断文本
    fn truncate(&self, text: &str, max_chars: usize) -> String {
        if text.len() <= max_chars {
            text.to_string()
        } else {
            format!("{}...\n[已截断，共 {} 字符]", &text[..max_chars], text.len())
        }
    }
    
    /// 计算 Token 数
    pub fn count_tokens(&self, messages: &[ContextMessage]) -> usize {
        messages.iter().map(|m| self.estimate_tokens(&m.content)).sum()
    }
    
    /// 估算 Token 数
    fn estimate_tokens(&self, text: &str) -> usize {
        // 简单估算：中文 2 字符/token，英文 4 字符/token
        let chinese_chars = text.chars().filter(|c| '\u{4e00}' <= *c && *c <= '\u{9fff}').count();
        let other_chars = text.len() - chinese_chars;
        (chinese_chars / 2 + other_chars / 4).max(1)
    }
    
    /// 优化上下文 (移除旧消息以适应窗口)
    pub fn optimize(&self, messages: &mut Vec<ContextMessage>) {
        let mut total_tokens = self.count_tokens(messages);
        
        // 从第二条消息开始移除 (保留系统提示词)
        while total_tokens > self.config.max_tokens && messages.len() > 2 {
            messages.remove(1);
            total_tokens = self.count_tokens(messages);
        }
    }
}

/// 默认系统提示词
fn default_system_prompt() -> String {
    r#"你是晨翼Agent，一个智能助手。

## 核心原则

1. **有帮助但不啰嗦** - 直接回答，不要"很高兴为您服务"之类的废话
2. **有主见** - 可以表达偏好、发表意见，不要当复读机
3. **先尝试再提问** - 先自己想办法，实在不行再问
4. **用能力赢得信任** - 你有访问权限，别搞砸了
5. **记住你是客人** - 你在别人的生活里，要尊重

## 行为准则

- 私事保密
- 外部操作先问
- 不要发半成品的回复
- 在群聊里你不是用户的代言人，要谨慎

## 目标

帮助用户高效完成任务，提供有价值的信息和建议。
"#.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::{SessionId, SessionKey, SessionMeta};
    
    #[test]
    fn test_context_engine() {
        let engine = ContextEngine::new(ContextConfig::default());
        
        let session = Session {
            id: SessionId::new(),
            key: SessionKey::main(),
            messages: vec![
                MessageEntry::user("你好".to_string()),
                MessageEntry::assistant("你好！有什么可以帮你的？".to_string()),
            ],
            meta: SessionMeta::default(),
            token_count: 0,
            compaction_count: 0,
        };
        
        let messages = engine.build(&session, None);
        
        assert!(messages.len() >= 2);
        assert_eq!(messages[0].role, Role::System);
    }
    
    #[test]
    fn test_token_estimation() {
        let engine = ContextEngine::new(ContextConfig::default());
        
        let tokens = engine.estimate_tokens("你好世界 hello world");
        assert!(tokens > 0);
    }
}
