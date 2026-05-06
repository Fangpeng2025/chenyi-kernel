//! 会话路由器
//! 
//! 将消息路由到正确的会话

use serde::{Deserialize, Serialize};

/// 会话路由器
#[derive(Debug, Clone)]
pub struct SessionRouter {
    /// DM 隔离策略
    dm_scope: DmScope,
}

/// DM 隔离策略
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum DmScope {
    /// 所有 DM 共享一个会话 (单用户)
    Main,
    /// 按用户隔离
    PerPeer,
    /// 按渠道+用户隔离 (推荐)
    PerChannelPeer,
    /// 按账号+渠道+用户隔离
    PerAccountChannelPeer,
}

/// 会话键
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SessionKey(String);

impl SessionKey {
    /// 主会话键
    pub fn main() -> Self {
        Self("main".to_string())
    }
    
    /// 从用户创建
    pub fn from_peer(peer: &str) -> Self {
        Self(format!("peer:{}", peer))
    }
    
    /// 从渠道+用户创建
    pub fn from_channel_peer(channel: &str, peer: &str) -> Self {
        Self(format!("{}:{}", channel, peer))
    }
    
    /// 从账号+渠道+用户创建
    pub fn from_account_channel_peer(account: &str, channel: &str, peer: &str) -> Self {
        Self(format!("{}:{}:{}", account, channel, peer))
    }
    
    /// 从群组创建
    pub fn from_group(channel: &str, group_id: &str) -> Self {
        Self(format!("{}:group:{}", channel, group_id))
    }
    
    /// 从频道创建
    pub fn from_channel(channel: &str, channel_id: &str) -> Self {
        Self(format!("{}:channel:{}", channel, channel_id))
    }
    
    /// 从 Cron 任务创建
    pub fn from_cron(job_id: &str) -> Self {
        Self(format!("cron:{}", job_id))
    }
    
    /// 从 Webhook 创建
    pub fn from_webhook(hook_id: &str) -> Self {
        Self(format!("hook:{}", hook_id))
    }
    
    /// 获取字符串表示
    pub fn as_str(&self) -> &str {
        &self.0
    }
    
    /// 获取聊天类型
    pub fn chat_type(&self) -> ChatType {
        if self.0.contains(":group:") {
            ChatType::Group
        } else if self.0.contains(":channel:") {
            ChatType::Channel
        } else if self.0.starts_with("cron:") {
            ChatType::Cron
        } else if self.0.starts_with("hook:") {
            ChatType::Webhook
        } else {
            ChatType::Direct
        }
    }
    
    /// 获取渠道
    pub fn channel(&self) -> Option<String> {
        let parts: Vec<&str> = self.0.split(':').collect();
        if !parts.is_empty() && !parts[0].starts_with("cron") && !parts[0].starts_with("hook") {
            Some(parts[0].to_string())
        } else {
            None
        }
    }
    
    /// 获取对等方
    pub fn peer(&self) -> Option<String> {
        let parts: Vec<&str> = self.0.split(':').collect();
        if parts.len() >= 2 && !self.0.contains(":group:") && !self.0.contains(":channel:") {
            Some(parts.last().unwrap().to_string())
        } else {
            None
        }
    }
}

/// 聊天类型
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChatType {
    Direct,
    Group,
    Channel,
    Cron,
    Webhook,
}

/// 消息上下文
#[derive(Debug, Clone)]
pub struct MessageContext {
    /// 渠道 (webchat, telegram, discord, etc.)
    pub channel: String,
    /// 发送者 ID
    pub sender: String,
    /// 账号 ID (可选)
    pub account: Option<String>,
    /// 群组 ID (可选)
    pub group: Option<String>,
    /// 频道 ID (可选)
    pub channel_id: Option<String>,
}

impl Default for MessageContext {
    fn default() -> Self {
        Self {
            channel: "webchat".to_string(),
            sender: "anonymous".to_string(),
            account: None,
            group: None,
            channel_id: None,
        }
    }
}

impl SessionRouter {
    /// 创建新的路由器
    pub fn new(dm_scope: DmScope) -> Self {
        Self { dm_scope }
    }
    
    /// 路由消息到会话键
    pub fn route(&self, context: &MessageContext) -> SessionKey {
        // 群组
        if let Some(ref group_id) = context.group {
            return SessionKey::from_group(&context.channel, group_id);
        }
        
        // 频道
        if let Some(ref channel_id) = context.channel_id {
            return SessionKey::from_channel(&context.channel, channel_id);
        }
        
        // DM - 根据隔离策略
        match self.dm_scope {
            DmScope::Main => SessionKey::main(),
            DmScope::PerPeer => SessionKey::from_peer(&context.sender),
            DmScope::PerChannelPeer => {
                SessionKey::from_channel_peer(&context.channel, &context.sender)
            }
            DmScope::PerAccountChannelPeer => {
                let account = context.account.as_deref().unwrap_or("default");
                SessionKey::from_account_channel_peer(account, &context.channel, &context.sender)
            }
        }
    }
    
    /// 设置 DM 隔离策略
    pub fn set_dm_scope(&mut self, scope: DmScope) {
        self.dm_scope = scope;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_route_main() {
        let router = SessionRouter::new(DmScope::Main);
        let context = MessageContext {
            channel: "webchat".to_string(),
            sender: "user1".to_string(),
            ..Default::default()
        };
        
        let key = router.route(&context);
        assert_eq!(key.as_str(), "main");
    }
    
    #[test]
    fn test_route_per_peer() {
        let router = SessionRouter::new(DmScope::PerPeer);
        let context = MessageContext {
            channel: "webchat".to_string(),
            sender: "user1".to_string(),
            ..Default::default()
        };
        
        let key = router.route(&context);
        assert_eq!(key.as_str(), "peer:user1");
    }
    
    #[test]
    fn test_route_per_channel_peer() {
        let router = SessionRouter::new(DmScope::PerChannelPeer);
        let context = MessageContext {
            channel: "telegram".to_string(),
            sender: "user1".to_string(),
            ..Default::default()
        };
        
        let key = router.route(&context);
        assert_eq!(key.as_str(), "telegram:user1");
    }
    
    #[test]
    fn test_route_group() {
        let router = SessionRouter::new(DmScope::PerChannelPeer);
        let context = MessageContext {
            channel: "telegram".to_string(),
            sender: "user1".to_string(),
            group: Some("group123".to_string()),
            ..Default::default()
        };
        
        let key = router.route(&context);
        assert_eq!(key.as_str(), "telegram:group:group123");
        assert_eq!(key.chat_type(), ChatType::Group);
    }
}
