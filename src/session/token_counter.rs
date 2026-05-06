//! Token 计数器
//! 
//! 提供简单的 Token 估算功能：
//! - 中文：约 2 字符/token
//! - 英文：约 4 字符/token

use super::transcript::MessageEntry;

/// Token 计数器
#[derive(Debug, Clone)]
pub struct TokenCounter {
    /// 最大 Token 数
    pub max_tokens: usize,
}

impl TokenCounter {
    /// 创建新的 Token 计数器
    pub fn new(max_tokens: usize) -> Self {
        Self { max_tokens }
    }
    
    /// 估算文本的 Token 数
    /// 
    /// 简单估算：中文 2 字符/token，英文 4 字符/token
    pub fn count(text: &str) -> usize {
        // 统计中文字符数
        let chinese = text.chars().filter(|c| '\u{4e00}' <= *c && *c <= '\u{9fff}').count();
        // 其他字符数（用字符数而非字节数）
        let other = text.chars().count() - chinese;
        // 估算 Token 数（至少返回 1）
        (chinese / 2 + other / 4).max(1)
    }
    
    /// 计算消息列表的总 Token 数
    pub fn count_messages(messages: &[MessageEntry]) -> usize {
        messages.iter().map(|m| Self::count(&m.content)).sum()
    }
    
    /// 检查是否超过限制
    pub fn is_over_limit(&self, token_count: usize) -> bool {
        token_count > self.max_tokens
    }
    
    /// 计算剩余可用 Token 数
    pub fn remaining(&self, token_count: usize) -> usize {
        self.max_tokens.saturating_sub(token_count)
    }
    
    /// 计算使用比例 (0.0 - 1.0)
    pub fn usage_ratio(&self, token_count: usize) -> f32 {
        if self.max_tokens == 0 {
            return 0.0;
        }
        (token_count as f32 / self.max_tokens as f32).min(1.0)
    }
}

impl Default for TokenCounter {
    fn default() -> Self {
        Self::new(128000)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_count_chinese() {
        // 中文：4 个字符 ≈ 2 tokens
        let tokens = TokenCounter::count("你好世界");
        assert_eq!(tokens, 2);
        
        // 中文：6 个字符 ≈ 3 tokens
        let tokens = TokenCounter::count("你好世界你好");
        assert_eq!(tokens, 3);
    }
    
    #[test]
    fn test_count_english() {
        // 英文：11 个字符 ≈ 2 tokens
        let tokens = TokenCounter::count("hello world");
        assert_eq!(tokens, 2);
        
        // 英文：16 个字符 ≈ 4 tokens
        let tokens = TokenCounter::count("hello world test");
        assert_eq!(tokens, 4);
    }
    
    #[test]
    fn test_count_mixed() {
        // 混合：中文 4 字符 + 英文 11 字符 = 2 + 2 = 4 tokens
        let tokens = TokenCounter::count("你好世界hello world");
        assert_eq!(tokens, 4);
    }
    
    #[test]
    fn test_count_empty() {
        // 空字符串至少返回 1
        let tokens = TokenCounter::count("");
        assert_eq!(tokens, 1);
    }
    
    #[test]
    fn test_count_short() {
        // 短文本：1 个中文 = 0 tokens，但至少返回 1
        let tokens = TokenCounter::count("你");
        assert_eq!(tokens, 1);
        
        // 短文本：3 个英文 = 0 tokens，但至少返回 1
        let tokens = TokenCounter::count("abc");
        assert_eq!(tokens, 1);
    }
    
    #[test]
    fn test_count_messages() {
        let messages = vec![
            MessageEntry::user("你好".to_string()),
            MessageEntry::assistant("你好！有什么可以帮你的？".to_string()),
        ];
        
        let tokens = TokenCounter::count_messages(&messages);
        assert!(tokens > 0);
    }
    
    #[test]
    fn test_is_over_limit() {
        let counter = TokenCounter::new(1000);
        
        assert!(!counter.is_over_limit(800));
        assert!(!counter.is_over_limit(1000));
        assert!(counter.is_over_limit(1200));
    }
    
    #[test]
    fn test_remaining() {
        let counter = TokenCounter::new(1000);
        
        assert_eq!(counter.remaining(800), 200);
        assert_eq!(counter.remaining(1000), 0);
        assert_eq!(counter.remaining(1200), 0);
    }
    
    #[test]
    fn test_usage_ratio() {
        let counter = TokenCounter::new(1000);
        
        assert!((counter.usage_ratio(500) - 0.5).abs() < 0.01);
        assert!((counter.usage_ratio(800) - 0.8).abs() < 0.01);
        assert!((counter.usage_ratio(1200) - 1.0).abs() < 0.01);
    }
    
    #[test]
    fn test_default() {
        let counter = TokenCounter::default();
        assert_eq!(counter.max_tokens, 128000);
    }
}
