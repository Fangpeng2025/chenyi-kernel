//! 向量引擎
//! 
//! 高性能向量检索，支持：
//! - 真正的 HNSW (Hierarchical Navigable Small World) 索引
//! - 高效近似最近邻搜索
//! - 批量插入
//! - 持久化存储

mod hnsw;

pub use hnsw::{HnswIndex, HnswConfig, SearchResult};

use std::collections::HashMap;
use std::sync::Arc;
use parking_lot::RwLock;

/// 向量引擎
pub struct VectorEngine {
    /// HNSW 索引
    index: Arc<RwLock<HnswIndex>>,
    /// 向量维度
    dimension: usize,
    /// 配置
    config: VectorConfig,
}

impl VectorEngine {
    /// 创建新的向量引擎
    pub fn new(config: VectorConfig) -> Self {
        Self {
            index: Arc::new(RwLock::new(HnswIndex::new(config.dimension))),
            dimension: config.dimension,
            config,
        }
    }

    /// 插入向量
    pub fn insert(&mut self, id: String, vector: Vec<f32>) -> Result<(), VectorError> {
        let mut index = self.index.write();
        index.insert(id, vector)?;
        index.build()?; // 每次插入后重建索引
        Ok(())
    }

    /// 批量插入向量
    pub fn insert_batch(&mut self, items: Vec<(String, Vec<f32>)>) -> Result<(), VectorError> {
        let mut index = self.index.write();
        index.insert_batch(items)?;
        index.build()
    }

    /// 搜索相似向量
    pub fn search(&self, query: &[f32], k: usize) -> Result<Vec<SearchResult>, VectorError> {
        self.index.read().search(query, k)
    }

    /// 删除向量
    pub fn delete(&mut self, id: &str) -> Result<(), VectorError> {
        let mut index = self.index.write();
        index.remove(id)?;
        index.build()
    }

    /// 获取向量数量
    pub fn len(&self) -> usize {
        self.index.read().len()
    }

    /// 是否为空
    pub fn is_empty(&self) -> bool {
        self.index.read().is_empty()
    }

    /// 获取维度
    pub fn dimension(&self) -> usize {
        self.dimension
    }

    /// 保存索引
    pub fn save(&self, path: &std::path::Path) -> Result<(), VectorError> {
        self.index.read().save(path)
    }

    /// 加载索引
    pub fn load(&mut self, path: &std::path::Path) -> Result<(), VectorError> {
        let loaded = HnswIndex::load(path)?;
        self.index = Arc::new(RwLock::new(loaded));
        Ok(())
    }

    /// 获取向量
    pub fn get(&self, id: &str) -> Option<Vec<f32>> {
        self.index.read().get(id).cloned()
    }
}

/// 向量配置
#[derive(Debug, Clone)]
pub struct VectorConfig {
    /// 向量维度
    pub dimension: usize,
    /// EF 构建参数
    pub ef_construction: usize,
    /// M 参数
    pub m: usize,
}

impl Default for VectorConfig {
    fn default() -> Self {
        Self {
            dimension: 1536, // OpenAI embedding dimension
            ef_construction: 200,
            m: 16,
        }
    }
}

/// 向量错误
#[derive(Debug, thiserror::Error)]
pub enum VectorError {
    #[error("Dimension mismatch: expected {expected}, got {actual}")]
    DimensionMismatch { expected: usize, actual: usize },

    #[error("Vector not found")]
    VectorNotFound,

    #[error("Index not built, call build() first")]
    IndexNotBuilt,

    #[error("Failed to build index: {0}")]
    BuildError(String),

    #[error("IO error: {0}")]
    IoError(String),

    #[error("Serialize error: {0}")]
    SerializeError(String),

    #[error("Deserialize error: {0}")]
    DeserializeError(String),
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::NamedTempFile;

    #[test]
    fn test_vector_engine_insert() {
        let mut engine = VectorEngine::new(VectorConfig {
            dimension: 3,
            ..Default::default()
        });

        engine.insert("a".to_string(), vec![1.0, 0.0, 0.0]).unwrap();
        assert_eq!(engine.len(), 1);
    }

    #[test]
    fn test_vector_engine_search() {
        let mut engine = VectorEngine::new(VectorConfig {
            dimension: 3,
            ..Default::default()
        });

        engine.insert("a".to_string(), vec![1.0, 0.0, 0.0]).unwrap();
        engine.insert("b".to_string(), vec![0.0, 1.0, 0.0]).unwrap();
        engine.insert("c".to_string(), vec![0.0, 0.0, 1.0]).unwrap();

        let results = engine.search(&[1.0, 0.0, 0.0], 2).unwrap();
        assert_eq!(results.len(), 2);
        assert_eq!(results[0].id, "a");
        assert!(results[0].score > 0.99);
    }

    #[test]
    fn test_vector_engine_batch_insert() {
        let mut engine = VectorEngine::new(VectorConfig {
            dimension: 3,
            ..Default::default()
        });

        let items = vec![
            ("a".to_string(), vec![1.0, 0.0, 0.0]),
            ("b".to_string(), vec![0.0, 1.0, 0.0]),
            ("c".to_string(), vec![0.0, 0.0, 1.0]),
        ];

        engine.insert_batch(items).unwrap();
        assert_eq!(engine.len(), 3);

        let results = engine.search(&[0.0, 1.0, 0.0], 1).unwrap();
        assert_eq!(results[0].id, "b");
    }

    #[test]
    fn test_vector_engine_delete() {
        let mut engine = VectorEngine::new(VectorConfig {
            dimension: 3,
            ..Default::default()
        });

        engine.insert("a".to_string(), vec![1.0, 0.0, 0.0]).unwrap();
        engine.insert("b".to_string(), vec![0.0, 1.0, 0.0]).unwrap();

        engine.delete("a").unwrap();
        assert_eq!(engine.len(), 1);

        let results = engine.search(&[1.0, 0.0, 0.0], 1).unwrap();
        assert_eq!(results[0].id, "b");
    }

    #[test]
    fn test_vector_engine_persistence() {
        let mut engine = VectorEngine::new(VectorConfig {
            dimension: 3,
            ..Default::default()
        });

        engine.insert("a".to_string(), vec![1.0, 0.0, 0.0]).unwrap();
        engine.insert("b".to_string(), vec![0.0, 1.0, 0.0]).unwrap();

        // 保存
        let temp_file = NamedTempFile::new().unwrap();
        engine.save(temp_file.path()).unwrap();

        // 加载到新引擎
        let mut engine2 = VectorEngine::new(VectorConfig {
            dimension: 3,
            ..Default::default()
        });
        engine2.load(temp_file.path()).unwrap();

        assert_eq!(engine2.len(), 2);

        let results = engine2.search(&[1.0, 0.0, 0.0], 1).unwrap();
        assert_eq!(results[0].id, "a");
    }

    #[test]
    fn test_vector_engine_get() {
        let mut engine = VectorEngine::new(VectorConfig {
            dimension: 3,
            ..Default::default()
        });

        engine.insert("a".to_string(), vec![1.0, 2.0, 3.0]).unwrap();

        let vec = engine.get("a").unwrap();
        assert_eq!(vec, vec![1.0, 2.0, 3.0]);

        assert!(engine.get("nonexistent").is_none());
    }
}
