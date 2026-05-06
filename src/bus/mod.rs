//! 消息总线
//! 
//! 高性能消息传递，支持：
//! - 发布订阅
//! - 多播
//! - 持久化

use std::collections::HashMap;
use std::sync::Arc;
use parking_lot::Mutex;

/// 消息总线
pub struct MessageBus {
    /// 订阅者
    subscribers: Arc<Mutex<HashMap<EventType, Vec<EventHandler>>>>,
    /// 消息历史
    history: Arc<Mutex<Vec<Message>>>,
    /// 最大历史长度
    max_history: usize,
}

impl MessageBus {
    /// 创建新的消息总线
    pub fn new() -> Self {
        Self {
            subscribers: Arc::new(Mutex::new(HashMap::new())),
            history: Arc::new(Mutex::new(Vec::new())),
            max_history: 1000,
        }
    }
    
    /// 发布消息
    pub fn publish(&self, event_type: EventType, payload: Vec<u8>) {
        let message = Message {
            id: MessageId::new(),
            event_type: event_type.clone(),
            payload: payload.clone(),
            timestamp: chrono::Utc::now(),
        };
        
        // 保存历史
        {
            let mut history = self.history.lock();
            history.push(message.clone());
            if history.len() > self.max_history {
                history.remove(0);
            }
        }
        
        // 通知订阅者
        let subscribers = self.subscribers.lock();
        if let Some(handlers) = subscribers.get(&event_type) {
            for handler in handlers {
                handler(message.clone());
            }
        }
    }
    
    /// 订阅事件
    pub fn subscribe(&self, event_type: EventType, handler: EventHandler) {
        let mut subscribers = self.subscribers.lock();
        subscribers
            .entry(event_type)
            .or_insert_with(Vec::new)
            .push(handler);
    }
    
    /// 取消订阅
    pub fn unsubscribe(&self, event_type: &EventType, handler_id: &str) {
        let mut subscribers = self.subscribers.lock();
        if let Some(handlers) = subscribers.get_mut(event_type) {
            handlers.retain(|h| h.id != handler_id);
        }
    }
    
    /// 获取历史消息
    pub fn get_history(&self, event_type: Option<EventType>, limit: usize) -> Vec<Message> {
        let history = self.history.lock();
        match event_type {
            Some(et) => history
                .iter()
                .filter(|m| m.event_type == et)
                .cloned()
                .take(limit)
                .collect(),
            None => history.iter().cloned().take(limit).collect(),
        }
    }
}

impl Default for MessageBus {
    fn default() -> Self {
        Self::new()
    }
}

/// 消息
#[derive(Debug, Clone)]
pub struct Message {
    pub id: MessageId,
    pub event_type: EventType,
    pub payload: Vec<u8>,
    pub timestamp: chrono::DateTime<chrono::Utc>,
}

/// 消息 ID
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MessageId(u64);

impl MessageId {
    pub fn new() -> Self {
        Self(uuid::Uuid::new_v4().as_u128() as u64)
    }
}

/// 事件类型
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum EventType {
    /// 任务创建
    TaskCreated,
    /// 任务完成
    TaskCompleted,
    /// 任务失败
    TaskFailed,
    /// 工具调用
    ToolCall,
    /// 工具结果
    ToolResult,
    /// LLM 请求
    LLMRequest,
    /// LLM 响应
    LLMResponse,
    /// 记忆更新
    MemoryUpdate,
    /// 插件加载
    PluginLoaded,
    /// 自定义事件
    Custom(String),
}

/// 事件处理器
pub struct EventHandler {
    pub id: String,
    pub handler: Box<dyn Fn(Message) + Send + Sync>,
}

impl EventHandler {
    pub fn new<F: Fn(Message) + Send + Sync + 'static>(handler: F) -> Self {
        Self {
            id: uuid::Uuid::new_v4().to_string(),
            handler: Box::new(handler),
        }
    }
}

impl std::ops::Deref for EventHandler {
    type Target = Box<dyn Fn(Message) + Send + Sync>;
    
    fn deref(&self) -> &Self::Target {
        &self.handler
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    
    #[test]
    fn test_publish_subscribe() {
        let bus = MessageBus::new();
        let count = Arc::new(AtomicUsize::new(0));
        
        let count_clone = count.clone();
        bus.subscribe(EventType::TaskCreated, EventHandler::new(move |_| {
            count_clone.fetch_add(1, Ordering::SeqCst);
        }));
        
        bus.publish(EventType::TaskCreated, vec![1, 2, 3]);
        
        assert_eq!(count.load(Ordering::SeqCst), 1);
    }
}
