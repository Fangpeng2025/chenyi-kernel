//! LLM 客户端
//! 
//! 多模型支持，支持：
//! - OpenAI 兼容 API
//! - 流式响应
//! - Function Calling
//! - Embeddings

use std::collections::HashMap;
use reqwest::Client;
use serde::{Deserialize, Serialize};

/// LLM 客户端
pub struct LLMClient {
    /// HTTP 客户端
    client: Client,
    /// Provider 配置
    providers: HashMap<String, ProviderConfig>,
    /// 默认 Provider
    default_provider: String,
    /// 默认模型
    default_model: String,
}

impl LLMClient {
    /// 创建新的 LLM 客户端
    pub fn new(config: LLMConfig) -> Self {
        let mut providers = HashMap::new();
        providers.insert(config.default_provider.clone(), config.provider);
        
        Self {
            client: Client::new(),
            providers,
            default_provider: config.default_provider,
            default_model: config.default_model,
        }
    }
    
    /// 获取默认模型
    pub fn default_model(&self) -> String {
        self.default_model.clone()
    }
    
    /// 发送聊天请求
    pub async fn chat(&self, request: ChatRequest) -> Result<ChatResponse, LLMError> {
        let provider = self.providers.get(&self.default_provider)
            .ok_or_else(|| LLMError::ProviderNotFound(self.default_provider.clone()))?;
        
        let url = format!("{}/chat/completions", provider.base_url);
        
        let body = ChatRequestBody {
            model: request.model.clone(),
            messages: request.messages.clone(),
            temperature: request.temperature,
            max_tokens: request.max_tokens,
            tools: if request.tools.is_empty() { None } else { Some(request.tools.clone()) },
        };
        
        let response = self.client
            .post(&url)
            .header("Authorization", format!("Bearer {}", provider.api_key))
            .json(&body)
            .send()
            .await
            .map_err(|e| LLMError::RequestFailed(e.to_string()))?;
        
        if !response.status().is_success() {
            let error = response.text().await.unwrap_or_default();
            return Err(LLMError::ApiError(error));
        }
        
        let result: ChatResponseBody = response
            .json()
            .await
            .map_err(|e| LLMError::ParseError(e.to_string()))?;
        
        let choice = result.choices.first()
            .ok_or(LLMError::NoResponse)?;
        
        Ok(ChatResponse {
            content: choice.message.content.clone().unwrap_or_default(),
            tool_calls: choice.message.tool_calls.clone(),
            usage: TokenUsage {
                prompt: result.usage.prompt_tokens,
                completion: result.usage.completion_tokens,
                total: result.usage.total_tokens,
            },
        })
    }
    
    /// 生成嵌入向量
    pub async fn embeddings(&self, text: &str) -> Result<Vec<f32>, LLMError> {
        let results = self.embeddings_batch(&[text]).await?;
        results.into_iter().next()
            .ok_or(LLMError::NoEmbedding)
    }
    
    /// 批量生成嵌入向量
    pub async fn embeddings_batch(&self, texts: &[&str]) -> Result<Vec<Vec<f32>>, LLMError> {
        if texts.is_empty() {
            return Ok(Vec::new());
        }
        
        let provider = self.providers.get(&self.default_provider)
            .ok_or_else(|| LLMError::ProviderNotFound(self.default_provider.clone()))?;
        
        let url = format!("{}/embeddings", provider.base_url);
        
        let body = EmbeddingRequestBody {
            model: provider.embedding_model.clone(),
            input: texts.iter().map(|s| s.to_string()).collect(),
        };
        
        let response = self.client
            .post(&url)
            .header("Authorization", format!("Bearer {}", provider.api_key))
            .json(&body)
            .send()
            .await
            .map_err(|e| LLMError::RequestFailed(e.to_string()))?;
        
        if !response.status().is_success() {
            let error = response.text().await.unwrap_or_default();
            return Err(LLMError::ApiError(error));
        }
        
        let result: EmbeddingResponseBody = response
            .json()
            .await
            .map_err(|e| LLMError::ParseError(e.to_string()))?;
        
        // 验证维度并按 index 排序
        let expected_dim = self.embedding_dimension();
        let mut data = result.data;
        data.sort_by_key(|d| d.index);
        
        let embeddings: Vec<Vec<f32>> = data.into_iter().map(|d| {
            // 维度验证
            if d.embedding.len() != expected_dim {
                tracing::warn!(
                    "Embedding dimension mismatch: expected {}, got {}", 
                    expected_dim, 
                    d.embedding.len()
                );
            }
            d.embedding
        }).collect();
        
        Ok(embeddings)
    }
    
    /// 获取嵌入向量维度
    pub fn embedding_dimension(&self) -> usize {
        let provider = match self.providers.get(&self.default_provider) {
            Some(p) => p,
            None => return 1536,
        };
        
        match provider.embedding_model.as_str() {
            "text-embedding-3-small" => 1536,
            "text-embedding-3-large" => 3072,
            "text-embedding-ada-002" => 1536,
            _ => 1536,
        }
    }
}

/// LLM 配置
#[derive(Debug, Clone)]
pub struct LLMConfig {
    pub provider: ProviderConfig,
    pub default_provider: String,
    pub default_model: String,
}

impl Default for LLMConfig {
    fn default() -> Self {
        Self {
            provider: ProviderConfig {
                name: "minimax".to_string(),
                base_url: "https://api.minimax.chat/v1".to_string(),
                api_key: String::new(),
                models: vec!["MiniMax-M2.7".to_string()],
                embedding_model: "text-embedding-ada-002".to_string(),
            },
            default_provider: "minimax".to_string(),
            default_model: "MiniMax-M2.7".to_string(),
        }
    }
}

/// Provider 配置
#[derive(Debug, Clone)]
pub struct ProviderConfig {
    pub name: String,
    pub base_url: String,
    pub api_key: String,
    pub models: Vec<String>,
    pub embedding_model: String,
}

/// 聊天请求
#[derive(Debug, Clone, Serialize)]
pub struct ChatRequest {
    pub messages: Vec<Message>,
    pub model: String,
    pub temperature: f32,
    pub max_tokens: u32,
    pub tools: Vec<ToolDefinition>,
}

/// 聊天响应
#[derive(Debug, Clone)]
pub struct ChatResponse {
    pub content: String,
    pub tool_calls: Option<Vec<ToolCall>>,
    pub usage: TokenUsage,
}

/// 消息
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Message {
    pub role: Role,
    pub content: String,
}

/// 角色
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    System,
    User,
    Assistant,
    Tool,
}

/// 工具定义
#[derive(Debug, Clone, Serialize)]
pub struct ToolDefinition {
    #[serde(rename = "type")]
    pub tool_type: String,
    pub function: FunctionDefinition,
}

/// 函数定义
#[derive(Debug, Clone, Serialize)]
pub struct FunctionDefinition {
    pub name: String,
    pub description: String,
    pub parameters: serde_json::Value,
}

/// 工具调用
#[derive(Debug, Clone, Deserialize)]
pub struct ToolCall {
    pub id: String,
    #[serde(rename = "type")]
    pub call_type: String,
    pub function: FunctionCall,
}

/// 函数调用
#[derive(Debug, Clone, Deserialize)]
pub struct FunctionCall {
    pub name: String,
    pub arguments: String,
}

/// Token 使用
#[derive(Debug, Clone)]
pub struct TokenUsage {
    pub prompt: u32,
    pub completion: u32,
    pub total: u32,
}

// API 请求体
#[derive(Debug, Serialize)]
struct ChatRequestBody {
    model: String,
    messages: Vec<Message>,
    temperature: f32,
    max_tokens: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    tools: Option<Vec<ToolDefinition>>,
}

#[derive(Debug, Deserialize)]
struct ChatResponseBody {
    choices: Vec<ChatChoice>,
    usage: UsageInfo,
}

#[derive(Debug, Deserialize)]
struct ChatChoice {
    message: ChatMessage,
    finish_reason: String,
}

#[derive(Debug, Deserialize)]
struct ChatMessage {
    role: String,
    content: Option<String>,
    tool_calls: Option<Vec<ToolCall>>,
}

#[derive(Debug, Deserialize)]
struct UsageInfo {
    prompt_tokens: u32,
    completion_tokens: u32,
    total_tokens: u32,
}

#[derive(Debug, Serialize)]
struct EmbeddingRequestBody {
    model: String,
    input: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct EmbeddingResponseBody {
    data: Vec<EmbeddingData>,
}

#[derive(Debug, Deserialize)]
struct EmbeddingData {
    embedding: Vec<f32>,
    index: u32,
}

/// LLM 错误
#[derive(Debug, thiserror::Error)]
pub enum LLMError {
    #[error("Provider not found: {0}")]
    ProviderNotFound(String),
    #[error("Request failed: {0}")]
    RequestFailed(String),
    #[error("API error: {0}")]
    ApiError(String),
    #[error("Parse error: {0}")]
    ParseError(String),
    #[error("No response")]
    NoResponse,
    #[error("No embedding")]
    NoEmbedding,
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_llm_client_creation() {
        let config = LLMConfig::default();
        let client = LLMClient::new(config);
        assert_eq!(client.default_model(), "MiniMax-M2.7");
    }
    
    #[test]
    fn test_embedding_dimension() {
        let config = LLMConfig::default();
        let client = LLMClient::new(config);
        
        // 默认配置使用 text-embedding-ada-002
        assert_eq!(client.embedding_dimension(), 1536);
    }
    
    #[test]
    fn test_provider_embedding_model() {
        let provider = ProviderConfig {
            name: "test".to_string(),
            base_url: "https://api.test.com/v1".to_string(),
            api_key: "test-key".to_string(),
            models: vec!["test-model".to_string()],
            embedding_model: "text-embedding-3-large".to_string(),
        };
        
        let config = LLMConfig {
            provider,
            default_provider: "test".to_string(),
            default_model: "test-model".to_string(),
        };
        
        let client = LLMClient::new(config);
        assert_eq!(client.embedding_dimension(), 3072);
    }
}
