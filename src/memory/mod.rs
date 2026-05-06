//! 记忆引擎
//! 
//! 提供智能记忆管理：
//! - 向量索引 (HNSW)
//! - 全文搜索 (BM25 / FTS5)
//! - 混合检索
//! - Active Memory

pub mod vector;
pub mod fts;
pub mod hybrid;
pub mod embedding;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use parking_lot::RwLock;

use crate::storage::{SqliteStorage, SqliteConfig, SearchResult};

pub use hybrid::{HybridSearch, HybridSearchResult};
pub use embedding::{EmbeddingProvider, EmbeddingGenerator, EmbeddingError, CacheStats};

/// 记忆引擎
pub struct MemoryEngine {
    /// 向量索引
    vectors: RwLock<vector::VectorIndex>,
    /// 文档存储
    documents: RwLock<HashMap<u64, MemoryDocument>>,
    /// 全文搜索 (内存 BM25)
    fts: RwLock<fts::FullTextIndex>,
    /// SQLite FTS5 存储 (可选)
    sqlite_fts: Option<Arc<SqliteStorage>>,
    /// 嵌入生成器
    embedding_generator: Option<Arc<EmbeddingGenerator>>,
    /// 配置
    config: MemoryConfig,
}

/// 记忆文档
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemoryDocument {
    /// 文档 ID
    pub id: u64,
    /// 内容
    pub content: String,
    /// 来源
    pub source: MemorySource,
    /// 创建时间
    pub created_at: DateTime<Utc>,
    /// 元数据
    pub metadata: HashMap<String, String>,
}

/// 记忆来源
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum MemorySource {
    /// 长期记忆 (MEMORY.md)
    LongTerm,
    /// 每日笔记
    DailyNote(String),
    /// 会话转录
    Session(String),
    /// 用户明确记忆
    Explicit,
}

/// 记忆配置
#[derive(Debug, Clone)]
pub struct MemoryConfig {
    /// 数据目录
    pub data_dir: PathBuf,
    /// 向量维度
    pub dimension: usize,
    /// 搜索结果数
    pub top_k: usize,
    /// 向量权重
    pub vector_weight: f32,
    /// BM25 权重
    pub bm25_weight: f32,
    /// 启用 SQLite FTS5
    pub use_fts5: bool,
    /// FTS5 表名
    pub fts5_table: String,
}

impl Default for MemoryConfig {
    fn default() -> Self {
        Self {
            data_dir: PathBuf::from("./data/memory"),
            dimension: 1536,
            top_k: 10,
            vector_weight: 0.7,
            bm25_weight: 0.3,
            use_fts5: false,
            fts5_table: "documents_fts".to_string(),
        }
    }
}

/// 记忆错误
#[derive(Debug, thiserror::Error)]
pub enum MemoryError {
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
    
    #[error("Vector error: {0}")]
    Vector(#[from] crate::vectors::VectorError),
    
    #[error("Embedding error: {0}")]
    Embedding(String),
    
    #[error("Document not found: {0}")]
    NotFound(u64),
    
    #[error("Search error: {0}")]
    Search(String),
}

impl From<String> for MemoryError {
    fn from(s: String) -> Self {
        MemoryError::Search(s)
    }
}

/// 记忆检索结果
#[derive(Debug, Clone)]
pub struct MemoryHit {
    pub id: u64,
    pub score: f32,
    pub document: Option<MemoryDocument>,
}

impl MemoryEngine {
    /// 创建新的记忆引擎
    pub fn new(config: MemoryConfig) -> Result<Self, MemoryError> {
        std::fs::create_dir_all(&config.data_dir)?;
        
        // 如果启用 FTS5，初始化 SQLite 存储
        let sqlite_fts = if config.use_fts5 {
            let db_path = config.data_dir.join("memory.db");
            let sqlite_config = SqliteConfig {
                path: db_path,
                ..Default::default()
            };
            let storage = SqliteStorage::new(sqlite_config)
                .map_err(|e| MemoryError::Search(format!("SQLite init failed: {}", e)))?;
            
            // 创建 FTS5 表
            storage.create_fts_table(&config.fts5_table, &["title", "content"], None)
                .map_err(|e| MemoryError::Search(format!("FTS5 table create failed: {}", e)))?;
            
            Some(Arc::new(storage))
        } else {
            None
        };
        
        Ok(Self {
            vectors: RwLock::new(vector::VectorIndex::new(config.dimension)?),
            documents: RwLock::new(HashMap::new()),
            fts: RwLock::new(fts::FullTextIndex::new()),
            sqlite_fts,
            embedding_generator: None,
            config,
        })
    }
    
    /// 创建带嵌入生成器的记忆引擎
    pub fn with_embedding(config: MemoryConfig, generator: EmbeddingGenerator) -> Result<Self, MemoryError> {
        std::fs::create_dir_all(&config.data_dir)?;
        
        // 如果启用 FTS5，初始化 SQLite 存储
        let sqlite_fts = if config.use_fts5 {
            let db_path = config.data_dir.join("memory.db");
            let sqlite_config = SqliteConfig {
                path: db_path,
                ..Default::default()
            };
            let storage = SqliteStorage::new(sqlite_config)
                .map_err(|e| MemoryError::Search(format!("SQLite init failed: {}", e)))?;
            
            // 创建 FTS5 表
            storage.create_fts_table(&config.fts5_table, &["title", "content"], None)
                .map_err(|e| MemoryError::Search(format!("FTS5 table create failed: {}", e)))?;
            
            Some(Arc::new(storage))
        } else {
            None
        };
        
        Ok(Self {
            vectors: RwLock::new(vector::VectorIndex::new(config.dimension)?),
            documents: RwLock::new(HashMap::new()),
            fts: RwLock::new(fts::FullTextIndex::new()),
            sqlite_fts,
            embedding_generator: Some(Arc::new(generator)),
            config,
        })
    }
    
    /// 设置嵌入生成器
    pub fn set_embedding_generator(&mut self, generator: EmbeddingGenerator) {
        self.embedding_generator = Some(Arc::new(generator));
    }
    
    /// 索引记忆
    pub async fn index(&self, content: &str, source: MemorySource) -> Result<u64, MemoryError> {
        // 分块
        let chunks = self.chunk_content(content);
        
        let mut last_id = None;
        for chunk in chunks {
            // 生成 ID
            let id = self.next_id();
            
            // 生成嵌入
            let embedding = if let Some(ref generator) = self.embedding_generator {
                generator.embed(&chunk).await
                    .map_err(|e| MemoryError::Embedding(e.to_string()))?
            } else {
                // 无嵌入生成器时使用零向量
                vec![0.0; self.config.dimension]
            };
            
            // 插入向量索引
            self.vectors.write().insert(id, &embedding)?;
            
            // 生成标题（使用来源类型）
            let title = match &source {
                MemorySource::LongTerm => "长期记忆".to_string(),
                MemorySource::DailyNote(date) => format!("每日笔记: {}", date),
                MemorySource::Session(id) => format!("会话: {}", id),
                MemorySource::Explicit => "用户记忆".to_string(),
            };
            
            // 存储文档
            let doc = MemoryDocument {
                id,
                content: chunk.clone(),
                source: source.clone(),
                created_at: Utc::now(),
                metadata: HashMap::new(),
            };
            self.documents.write().insert(id, doc);
            
            // 更新内存全文索引
            self.fts.write().index(id, &chunk);
            
            // 同步到 SQLite FTS5
            if let Some(ref storage) = self.sqlite_fts {
                let _ = storage.insert_fts_document(
                    &self.config.fts5_table,
                    &[&title as &dyn rusqlite::ToSql, &chunk],
                );
            }
            
            last_id = Some(id);
        }
        
        last_id.ok_or(MemoryError::Embedding("No content to index".to_string()))
    }
    
    /// 搜索记忆
    pub async fn search(&self, query: &str, k: usize) -> Result<Vec<MemoryHit>, MemoryError> {
        // 生成查询嵌入
        let query_embedding = if let Some(ref generator) = self.embedding_generator {
            generator.embed(query).await
                .map_err(|e| MemoryError::Embedding(e.to_string()))?
        } else {
            // 无嵌入生成器时使用零向量
            vec![0.0; self.config.dimension]
        };
        
        // 向量搜索
        let vector_results = self.vectors.read().search(&query_embedding, k * 2)?;
        
        // 全文搜索
        let fts_results = self.fts.read().search(query, k * 2)?;
        
        // 混合合并
        let merged = HybridSearch::merge(
            vector_results,
            fts_results,
            self.config.vector_weight,
            self.config.bm25_weight,
            k,
        );
        
        // 加载文档
        let docs = self.documents.read();
        let hits: Vec<MemoryHit> = merged
            .into_iter()
            .map(|(id, score)| MemoryHit {
                id,
                score,
                document: docs.get(&id).cloned(),
            })
            .collect();
        
        Ok(hits)
    }
    
    /// Active Memory: 主动检索并返回摘要
    pub async fn active_recall(&self, context: &str) -> Result<Option<String>, MemoryError> {
        let hits = self.search(context, 5).await?;
        
        if hits.is_empty() {
            return Ok(None);
        }
        
        // 构建摘要
        let mut summary = String::new();
        for hit in hits.iter().take(3) {
            if let Some(ref doc) = hit.document {
                let truncated = if doc.content.len() > 200 {
                    format!("{}...", &doc.content[..200])
                } else {
                    doc.content.clone()
                };
                summary.push_str(&format!("- {}\n", truncated));
            }
        }
        
        if summary.is_empty() {
            Ok(None)
        } else {
            Ok(Some(summary))
        }
    }
    
    /// 获取文档
    pub fn get(&self, id: u64) -> Option<MemoryDocument> {
        self.documents.read().get(&id).cloned()
    }
    
    /// 删除文档
    pub fn delete(&self, id: u64) -> Result<(), MemoryError> {
        self.documents.write().remove(&id);
        self.vectors.write().remove(id)?;
        self.fts.write().remove(id);
        Ok(())
    }
    
    /// 清空所有记忆
    pub fn clear(&self) -> Result<(), MemoryError> {
        self.documents.write().clear();
        self.vectors.write().clear()?;
        self.fts.write().clear();
        Ok(())
    }
    
    /// 分块内容
    fn chunk_content(&self, content: &str) -> Vec<String> {
        // 简单分块：按段落分割
        let chunks: Vec<String> = content
            .split("\n\n")
            .filter(|s| !s.trim().is_empty())
            .map(|s| s.trim().to_string())
            .collect();
        
        if chunks.is_empty() {
            vec![content.to_string()]
        } else {
            chunks
        }
    }
    
    /// 生成下一个 ID
    fn next_id(&self) -> u64 {
        use std::sync::atomic::{AtomicU64, Ordering};
        static COUNTER: AtomicU64 = AtomicU64::new(1);
        COUNTER.fetch_add(1, Ordering::SeqCst)
    }
    
    // ========== FTS5 全文搜索方法 ==========
    
    /// 使用 FTS5 进行全文搜索
    ///
    /// 当启用 SQLite FTS5 时，直接使用 FTS5 搜索
    /// 否则回退到内存 BM25 实现
    pub fn fts_search(&self, query: &str, limit: usize) -> Result<Vec<SearchResult>, MemoryError> {
        if let Some(ref storage) = self.sqlite_fts {
            // 使用 SQLite FTS5 搜索
            storage.fts_search(&self.config.fts5_table, query, limit)
                .map_err(|e| MemoryError::Search(format!("FTS5 search failed: {}", e)))
        } else {
            // 回退到内存 BM25 搜索
            let results = self.fts.read().search(query, limit)?;
            Ok(results.into_iter().map(|(id, score)| SearchResult {
                rowid: id as i64,
                score,
                title: None,
                content: self.documents.read().get(&id).map(|d| d.content.clone()),
                snippet: None,
                created_at: self.documents.read().get(&id).map(|d| d.created_at),
            }).collect())
        }
    }
    
    /// 混合搜索：向量 + FTS5
    ///
    /// 结合向量语义搜索和全文关键词搜索
    pub async fn hybrid_search(&self, query: &str, k: usize) -> Result<Vec<MemoryHit>, MemoryError> {
        // 生成查询嵌入
        let query_embedding = if let Some(ref generator) = self.embedding_generator {
            generator.embed(query).await
                .map_err(|e| MemoryError::Embedding(e.to_string()))?
        } else {
            vec![0.0; self.config.dimension]
        };
        
        // 向量搜索
        let vector_results = self.vectors.read().search(&query_embedding, k * 2)?;
        
        // FTS5 搜索
        let fts_results = if let Some(ref storage) = self.sqlite_fts {
            let results = storage.fts_search(&self.config.fts5_table, query, k * 2)
                .map_err(|e| MemoryError::Search(format!("FTS5 search failed: {}", e)))?;
            results.into_iter().map(|r| (r.rowid as u64, r.score)).collect()
        } else {
            self.fts.read().search(query, k * 2)?
        };
        
        // 混合合并
        let merged = HybridSearch::merge(
            vector_results,
            fts_results,
            self.config.vector_weight,
            self.config.bm25_weight,
            k,
        );
        
        // 加载文档
        let docs = self.documents.read();
        let hits: Vec<MemoryHit> = merged
            .into_iter()
            .map(|(id, score)| MemoryHit {
                id,
                score,
                document: docs.get(&id).cloned(),
            })
            .collect();
        
        Ok(hits)
    }
    
    /// 优化 FTS5 索引
    pub fn optimize_fts(&self) -> Result<(), MemoryError> {
        if let Some(ref storage) = self.sqlite_fts {
            storage.optimize_fts_index(&self.config.fts5_table)
                .map_err(|e| MemoryError::Search(format!("FTS5 optimize failed: {}", e)))?;
        }
        Ok(())
    }
    
    /// 重建 FTS5 索引
    pub fn rebuild_fts(&self) -> Result<(), MemoryError> {
        if let Some(ref storage) = self.sqlite_fts {
            storage.rebuild_fts_index(&self.config.fts5_table)
                .map_err(|e| MemoryError::Search(format!("FTS5 rebuild failed: {}", e)))?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;
    
    #[test]
    fn test_memory_engine_create() {
        let dir = tempdir().unwrap();
        let config = MemoryConfig {
            data_dir: dir.path().to_path_buf(),
            ..Default::default()
        };
        
        let engine = MemoryEngine::new(config).unwrap();
        
        // 测试索引 (无嵌入器)
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async {
            let id = engine.index("测试内容", MemorySource::Explicit).await.unwrap();
            assert!(id > 0);
        });
    }
    
    #[test]
    fn test_memory_engine_with_embedding() {
        let dir = tempdir().unwrap();
        
        // 创建自定义嵌入提供者（使用假端点）
        let provider = EmbeddingProvider::custom("http://localhost:9999", "test-model");
        let generator = EmbeddingGenerator::new(provider);
        
        let config = MemoryConfig {
            data_dir: dir.path().to_path_buf(),
            dimension: 1536,
            ..Default::default()
        };
        
        let engine = MemoryEngine::with_embedding(config, generator).unwrap();
        
        // 测试创建成功
        assert!(engine.embedding_generator.is_some());
    }
    
    #[test]
    fn test_embedding_provider_dimension() {
        let provider = EmbeddingProvider::openai("test-key");
        assert_eq!(provider.dimension(), 1536);
        
        let provider = EmbeddingProvider::openai_with_model("test-key", "text-embedding-3-large");
        assert_eq!(provider.dimension(), 3072);
        
        let provider = EmbeddingProvider::custom("http://localhost:8080", "custom-model");
        assert_eq!(provider.dimension(), 1536);
    }
    
    #[test]
    fn test_embedding_cache() {
        let provider = EmbeddingProvider::custom("http://localhost:9999", "test-model");
        let generator = EmbeddingGenerator::new(provider);
        
        // 测试 hash 生成
        let hash1 = generator.hash_text("hello world");
        let hash2 = generator.hash_text("hello world");
        let hash3 = generator.hash_text("different text");
        
        assert_eq!(hash1, hash2);
        assert_ne!(hash1, hash3);
        
        // 测试初始缓存状态
        let stats = generator.cache_stats();
        assert_eq!(stats.hits, 0);
        assert_eq!(stats.misses, 0);
        assert_eq!(stats.cache_size, 0);
    }
}