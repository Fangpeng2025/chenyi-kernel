//! 压缩引擎
//! 
//! 自动压缩对话历史

use super::transcript::MessageEntry;

/// 压缩引擎
#[derive(Debug, Clone)]
pub struct CompactionEngine {
    config: CompactionConfig,
}

/// 压缩配置
#[derive(Debug, Clone)]
pub struct CompactionConfig {
    /// 最大 Token 数
    pub max_tokens: usize,
    /// 压缩阈值
    pub compression_threshold: f32,
    /// 保留比例 (保留最近多少比例的消息)
    pub keep_ratio: f32,
}

impl Default for CompactionConfig {
    fn default() -> Self {
        Self {
            max_tokens: 128000,
            compression_threshold: 0.9,
            keep_ratio: 0.2,
        }
    }
}

/// 压缩结果
#[derive(Debug, Clone)]
pub struct CompactionResult {
    /// 压缩后的消息
    pub messages: Vec<MessageEntry>,
    /// 摘要
    pub summary: String,
    /// Token 数
    pub token_count: usize,
}

impl CompactionEngine {
    /// 创建新的压缩引擎
    pub fn new(config: CompactionConfig) -> Self {
        Self { config }
    }
    
    /// 检查是否需要压缩
    pub fn needs_compression(&self, token_count: usize) -> bool {
        let ratio = token_count as f32 / self.config.max_tokens as f32;
        ratio >= self.config.compression_threshold
    }
    
    /// 计算 Token 数
    pub fn count_tokens(&self, messages: &[MessageEntry]) -> usize {
        messages.iter().map(|m| self.count_message_tokens(m)).sum()
    }
    
    /// 计算单条消息的 Token 数
    pub fn count_message_tokens(&self, message: &MessageEntry) -> usize {
        // 简单估算：中文 2 字符/token，英文 4 字符/token
        let content = &message.content;
        let chinese_chars = content.chars().filter(|c| '\u{4e00}' <= *c && *c <= '\u{9fff}').count();
        let other_chars = content.len() - chinese_chars;
        (chinese_chars / 2 + other_chars / 4).max(1)
    }
    
    /// 执行压缩
    pub fn compact<F>(
        &self,
        messages: &[MessageEntry],
        summarizer: F,
    ) -> Result<CompactionResult, String>
    where
        F: Fn(&[MessageEntry]) -> Result<String, String>
    {
        if messages.is_empty() {
            return Ok(CompactionResult {
                messages: Vec::new(),
                summary: String::new(),
                token_count: 0,
            });
        }
        
        // 计算保留数量
        let keep_count = (messages.len() as f32 * self.config.keep_ratio).ceil() as usize;
        let keep_count = keep_count.max(1);
        
        // 分割消息
        let to_compress = &messages[..messages.len() - keep_count];
        let to_keep = &messages[messages.len() - keep_count..];
        
        if to_compress.is_empty() {
            return Ok(CompactionResult {
                messages: messages.to_vec(),
                summary: String::new(),
                token_count: self.count_tokens(messages),
            });
        }
        
        // 生成摘要
        let summary = summarizer(to_compress)?;
        
        // 创建摘要消息
        let summary_message = MessageEntry::system(format!("[历史对话摘要]\n{}", summary));
        
        // 组合新消息
        let mut new_messages = vec![summary_message];
        new_messages.extend(to_keep.to_vec());
        
        // 计算 Token 数
        let token_count = self.count_tokens(&new_messages);
        
        Ok(CompactionResult {
            messages: new_messages,
            summary,
            token_count,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_needs_compression() {
        let config = CompactionConfig {
            max_tokens: 1000,
            compression_threshold: 0.9,
            ..Default::default()
        };
        
        let engine = CompactionEngine::new(config);
        
        assert!(!engine.needs_compression(800));
        assert!(engine.needs_compression(900));
        assert!(engine.needs_compression(1000));
    }
    
    #[test]
    fn test_count_tokens() {
        let engine = CompactionEngine::new(CompactionConfig::default());
        
        let message = MessageEntry::user("你好世界 hello world".to_string());
        let tokens = engine.count_message_tokens(&message);
        
        // 中文 4 字符 ≈ 2 tokens, 英文 11 字符 ≈ 3 tokens
        assert!(tokens > 0);
    }
    
    #[test]
    fn test_compact() {
        let engine = CompactionEngine::new(CompactionConfig::default());
        
        let messages: Vec<MessageEntry> = (0..10)
            .map(|i| MessageEntry::user(format!("消息 {}", i)))
            .collect();
        
        let result = engine.compact(&messages, |msgs| {
            Ok(format!("压缩了 {} 条消息", msgs.len()))
        }).unwrap();
        
        // 应该保留 20% + 1 条摘要
        assert!(result.messages.len() < messages.len());
        assert!(!result.summary.is_empty());
    }
}
