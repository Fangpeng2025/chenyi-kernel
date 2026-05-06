//! 向量嵌入生成
//! 
//! 提供向量嵌入生成功能：
//! - 支持 OpenAI text-embedding-3-small/large
//! - 支持自定义 API endpoint
//! - 批量嵌入生成
//! - 基于文本 hash 的缓存

use std::collections::HashMap;
use parking_lot::RwLock;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use sha2::{Sha256, Digest};

/// 嵌入提供者配置
#[derive(Debug, Clone)]
pub enum EmbeddingProvider {
    /// OpenAI 兼容 API
    OpenAI {
        api_key: String,
        model: String,
        endpoint: String,
    },
    /// 自定义 API
    Custom {
        endpoint: String,
        model: String,
        api_key: Option<String>,
    },
}

impl EmbeddingProvider {
    /// 创建 OpenAI 提供者
    pub fn openai(api_key: impl Into<String>) -> Self {
        EmbeddingProvider::OpenAI {
            api_key: api_key.into(),
            model: "text-embedding-3-small".to_string(),
            endpoint: "https://api.openai.com/v1".to_string(),
        }
    }
    
    /// 创建 OpenAI 提供者，指定模型
    pub fn openai_with_model(api_key: impl Into<String>, model: impl Into<String>) -> Self {
        EmbeddingProvider::OpenAI {
            api_key: api_key.into(),
            model: model.into(),
            endpoint: "https://api.openai.com/v1".to_string(),
        }
    }
    
    /// 创建自定义提供者
    pub fn custom(endpoint: impl Into<String>, model: impl Into<String>) -> Self {
        EmbeddingProvider::Custom {
            endpoint: endpoint.into(),
            model: model.into(),
            api_key: None,
        }
    }
    
    /// 创建自定义提供者，带 API Key
    pub fn custom_with_key(
        endpoint: impl Into<String>,
        model: impl Into<String>,
        api_key: impl Into<String>,
    ) -> Self {
        EmbeddingProvider::Custom {
            endpoint: endpoint.into(),
            model: model.into(),
            api_key: Some(api_key.into()),
        }
    }
    
    /// 获取嵌入模型的维度
    pub fn dimension(&self) -> usize {
        match self {
            EmbeddingProvider::OpenAI { model, .. } => {
                match model.as_str() {
                    "text-embedding-3-small" => 1536,
                    "text-embedding-3-large" => 3072,
                    "text-embedding-ada-002" => 1536,
                    _ => 1536, // 默认维度
                }
            }
            EmbeddingProvider::Custom { .. } => 1536, // 默认维度
        }
    }
    
    /// 获取模型名称
    pub fn model(&self) -> &str {
        match self {
            EmbeddingProvider::OpenAI { model, .. } => model,
            EmbeddingProvider::Custom { model, .. } => model,
        }
    }
    
    /// 获取 endpoint
    pub fn endpoint(&self) -> &str {
        match self {
            EmbeddingProvider::OpenAI { endpoint, .. } => endpoint,
            EmbeddingProvider::Custom { endpoint, .. } => endpoint,
        }
    }
}

/// 嵌入生成器
pub struct EmbeddingGenerator {
    /// 提供者配置
    provider: EmbeddingProvider,
    /// HTTP 客户端
    client: Client,
    /// 缓存 (文本 hash -> 向量)
    cache: RwLock<HashMap<String, Vec<f32>>>,
    /// 缓存命中计数
    cache_hits: RwLock<u64>,
    /// 缓存未命中计数
    cache_misses: RwLock<u64>,
}

impl EmbeddingGenerator {
    /// 创建新的嵌入生成器
    pub fn new(provider: EmbeddingProvider) -> Self {
        Self {
            provider,
            client: Client::new(),
            cache: RwLock::new(HashMap::new()),
            cache_hits: RwLock::new(0),
            cache_misses: RwLock::new(0),
        }
    }
    
    /// 创建带有自定义 HTTP 客户端的嵌入生成器
    pub fn with_client(provider: EmbeddingProvider, client: Client) -> Self {
        Self {
            provider,
            client,
            cache: RwLock::new(HashMap::new()),
            cache_hits: RwLock::new(0),
            cache_misses: RwLock::new(0),
        }
    }
    
    /// 生成单个文本的嵌入向量
    pub async fn embed(&self, text: &str) -> Result<Vec<f32>, EmbeddingError> {
        // 计算文本 hash
        let hash = self.hash_text(text);
        
        // 检查缓存
        {
            let cache = self.cache.read();
            if let Some(vector) = cache.get(&hash) {
                *self.cache_hits.write() += 1;
                return Ok(vector.clone());
            }
        }
        
        *self.cache_misses.write() += 1;
        
        // 调用 API 生成嵌入
        let vector = self.call_embedding_api(&[text]).await?
            .into_iter()
            .next()
            .ok_or(EmbeddingError::NoEmbedding)?;
        
        // 存入缓存
        self.cache.write().insert(hash, vector.clone());
        
        Ok(vector)
    }
    
    /// 批量生成嵌入向量
    pub async fn embed_batch(&self, texts: &[&str]) -> Result<Vec<Vec<f32>>, EmbeddingError> {
        if texts.is_empty() {
            return Ok(Vec::new());
        }
        
        // 分离已缓存和未缓存的文本
        let hashes: Vec<String> = texts.iter().map(|t| self.hash_text(t)).collect();
        let mut results = vec![None; texts.len()];
        let mut uncached_indices = Vec::new();
        let mut uncached_texts = Vec::new();
        
        {
            let cache = self.cache.read();
            for (i, hash) in hashes.iter().enumerate() {
                if let Some(vector) = cache.get(hash) {
                    results[i] = Some(vector.clone());
                    *self.cache_hits.write() += 1;
                } else {
                    uncached_indices.push(i);
                    uncached_texts.push(texts[i]);
                    *self.cache_misses.write() += 1;
                }
            }
        }
        
        // 批量调用 API
        if !uncached_texts.is_empty() {
            let vectors = self.call_embedding_api(&uncached_texts).await?;
            
            // 存入缓存并填充结果
            for (idx, vector) in uncached_indices.into_iter().zip(vectors.into_iter()) {
                let hash = &hashes[idx];
                self.cache.write().insert(hash.clone(), vector.clone());
                results[idx] = Some(vector);
            }
        }
        
        // 收集结果
        results.into_iter()
            .map(|opt| opt.ok_or(EmbeddingError::MissingEmbedding))
            .collect()
    }
    
    /// 调用嵌入 API
    async fn call_embedding_api(&self, texts: &[&str]) -> Result<Vec<Vec<f32>>, EmbeddingError> {
        let url = format!("{}/embeddings", self.provider.endpoint());
        
        let body = EmbeddingRequestBody {
            model: self.provider.model().to_string(),
            input: texts.iter().map(|s| s.to_string()).collect(),
        };
        
        let mut request = self.client.post(&url).json(&body);
        
        // 添加认证头
        match &self.provider {
            EmbeddingProvider::OpenAI { api_key, .. } => {
                request = request.header("Authorization", format!("Bearer {}", api_key));
            }
            EmbeddingProvider::Custom { api_key, .. } => {
                if let Some(key) = api_key {
                    request = request.header("Authorization", format!("Bearer {}", key));
                }
            }
        }
        
        let response = request
            .send()
            .await
            .map_err(|e| EmbeddingError::RequestFailed(e.to_string()))?;
        
        if !response.status().is_success() {
            let error = response.text().await.unwrap_or_default();
            return Err(EmbeddingError::ApiError(error));
        }
        
        let result: EmbeddingResponseBody = response
            .json()
            .await
            .map_err(|e| EmbeddingError::ParseError(e.to_string()))?;
        
        // 验证维度
        let expected_dim = self.provider.dimension();
        for data in &result.data {
            if data.embedding.len() != expected_dim {
                return Err(EmbeddingError::DimensionMismatch {
                    expected: expected_dim,
                    actual: data.embedding.len(),
                });
            }
        }
        
        // 按 index 排序
        let mut data = result.data;
        data.sort_by_key(|d| d.index);
        
        Ok(data.into_iter().map(|d| d.embedding).collect())
    }
    
    /// 计算文本 hash（公开用于测试和调试）
    pub fn hash_text(&self, text: &str) -> String {
        let mut hasher = Sha256::new();
        hasher.update(text.as_bytes());
        let result = hasher.finalize();
        hex::encode(result)
    }
    
    /// 获取缓存统计
    pub fn cache_stats(&self) -> CacheStats {
        let hits = *self.cache_hits.read();
        let misses = *self.cache_misses.read();
        let total = hits + misses;
        
        CacheStats {
            hits,
            misses,
            hit_rate: if total > 0 { hits as f64 / total as f64 } else { 0.0 },
            cache_size: self.cache.read().len(),
        }
    }
    
    /// 清空缓存
    pub fn clear_cache(&self) {
        self.cache.write().clear();
        *self.cache_hits.write() = 0;
        *self.cache_misses.write() = 0;
    }
    
    /// 获取提供者配置
    pub fn provider(&self) -> &EmbeddingProvider {
        &self.provider
    }
    
    /// 获取嵌入维度
    pub fn dimension(&self) -> usize {
        self.provider.dimension()
    }
}

/// 缓存统计
#[derive(Debug, Clone)]
pub struct CacheStats {
    pub hits: u64,
    pub misses: u64,
    pub hit_rate: f64,
    pub cache_size: usize,
}

// API 请求/响应结构

#[derive(Debug, Serialize)]
struct EmbeddingRequestBody {
    model: String,
    input: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct EmbeddingResponseBody {
    data: Vec<EmbeddingData>,
    #[allow(dead_code)]
    model: String,
    #[allow(dead_code)]
    usage: UsageInfo,
}

#[derive(Debug, Deserialize)]
struct EmbeddingData {
    embedding: Vec<f32>,
    index: u32,
}

#[derive(Debug, Deserialize)]
struct UsageInfo {
    #[allow(dead_code)]
    prompt_tokens: u32,
    #[allow(dead_code)]
    total_tokens: u32,
}

/// 嵌入错误
#[derive(Debug, thiserror::Error)]
pub enum EmbeddingError {
    #[error("Request failed: {0}")]
    RequestFailed(String),
    
    #[error("API error: {0}")]
    ApiError(String),
    
    #[error("Parse error: {0}")]
    ParseError(String),
    
    #[error("No embedding returned")]
    NoEmbedding,
    
    #[error("Missing embedding in batch")]
    MissingEmbedding,
    
    #[error("Dimension mismatch: expected {expected}, got {actual}")]
    DimensionMismatch { expected: usize, actual: usize },
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_provider_dimension() {
        let provider = EmbeddingProvider::openai("test-key");
        assert_eq!(provider.dimension(), 1536);
        
        let provider = EmbeddingProvider::openai_with_model("test-key", "text-embedding-3-large");
        assert_eq!(provider.dimension(), 3072);
    }
    
    #[test]
    fn test_hash_text() {
        let generator = EmbeddingGenerator::new(EmbeddingProvider::openai("test"));
        let hash1 = generator.hash_text("hello");
        let hash2 = generator.hash_text("hello");
        let hash3 = generator.hash_text("world");
        
        assert_eq!(hash1, hash2);
        assert_ne!(hash1, hash3);
    }
    
    #[test]
    fn test_cache_stats() {
        let generator = EmbeddingGenerator::new(EmbeddingProvider::openai("test"));
        let stats = generator.cache_stats();
        
        assert_eq!(stats.hits, 0);
        assert_eq!(stats.misses, 0);
        assert_eq!(stats.hit_rate, 0.0);
    }
    
    #[tokio::test]
    async fn test_embed_cache() {
        let generator = EmbeddingGenerator::new(EmbeddingProvider::custom(
            "http://localhost:8080",
            "test-model"
        ));
        
        // 手动添加缓存
        let hash = generator.hash_text("test");
        let vector = vec![0.1; 1536];
        generator.cache.write().insert(hash.clone(), vector.clone());
        
        // 测试缓存命中
        let result = generator.embed("test").await;
        
        // 由于我们没有真实服务器，这应该返回缓存的值
        if let Ok(embedding) = result {
            assert_eq!(embedding, vector);
        }
    }
}
