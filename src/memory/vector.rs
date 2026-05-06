//! 向量索引
//! 
//! 基于 HNSW 的向量索引

use crate::vectors::{HnswIndex, HnswConfig, SearchResult};
use crate::vectors::VectorError;

/// 向量索引 (使用真正的 HNSW 实现)
pub struct VectorIndex {
    /// HNSW 索引
    index: HnswIndex,
    /// 向量维度
    dimension: usize,
}

impl VectorIndex {
    /// 创建新的向量索引
    pub fn new(dimension: usize) -> Result<Self, VectorError> {
        Ok(Self {
            index: HnswIndex::new(dimension),
            dimension,
        })
    }
    
    /// 使用自定义配置创建索引
    pub fn with_config(config: HnswConfig) -> Result<Self, VectorError> {
        let dimension = config.dimension;
        Ok(Self {
            index: HnswIndex::with_config(config),
            dimension,
        })
    }
    
    /// 插入向量
    pub fn insert(&mut self, id: u64, vector: &[f32]) -> Result<(), VectorError> {
        self.index.insert(id.to_string(), vector.to_vec())?;
        self.index.build()
    }
    
    /// 搜索相似向量
    pub fn search(&self, query: &[f32], k: usize) -> Result<Vec<(u64, f32)>, VectorError> {
        let results = self.index.search(query, k)?;
        Ok(results
            .into_iter()
            .map(|r| {
                let id: u64 = r.id.parse().unwrap_or(0);
                (id, r.score)
            })
            .collect())
    }
    
    /// 删除向量
    pub fn remove(&mut self, id: u64) -> Result<(), VectorError> {
        self.index.remove(&id.to_string())?;
        self.index.build()
    }
    
    /// 清空索引
    pub fn clear(&mut self) -> Result<(), VectorError> {
        // 重新创建索引
        self.index = HnswIndex::new(self.dimension);
        Ok(())
    }
    
    /// 获取向量数量
    pub fn len(&self) -> usize {
        self.index.len()
    }
    
    /// 是否为空
    pub fn is_empty(&self) -> bool {
        self.index.is_empty()
    }

    /// 获取维度
    pub fn dimension(&self) -> usize {
        self.dimension
    }

    /// 保存索引
    pub fn save(&self, path: &std::path::Path) -> Result<(), VectorError> {
        self.index.save(path)
    }

    /// 加载索引
    pub fn load(path: &std::path::Path) -> Result<Self, VectorError> {
        let index = HnswIndex::load(path)?;
        let dimension = index.dimension();
        Ok(Self { index, dimension })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::NamedTempFile;
    
    #[test]
    fn test_vector_index() {
        let mut index = VectorIndex::new(3).unwrap();
        
        // 插入向量
        index.insert(1, &[1.0, 0.0, 0.0]).unwrap();
        index.insert(2, &[0.0, 1.0, 0.0]).unwrap();
        index.insert(3, &[0.0, 0.0, 1.0]).unwrap();
        
        // 搜索
        let results = index.search(&[1.0, 0.0, 0.0], 2).unwrap();
        
        assert_eq!(results.len(), 2);
        assert_eq!(results[0].0, 1);
        assert!(results[0].1 > 0.99);
    }

    #[test]
    fn test_vector_index_persistence() {
        let mut index = VectorIndex::new(3).unwrap();
        
        index.insert(1, &[1.0, 0.0, 0.0]).unwrap();
        index.insert(2, &[0.0, 1.0, 0.0]).unwrap();
        
        // 保存
        let temp_file = NamedTempFile::new().unwrap();
        index.save(temp_file.path()).unwrap();
        
        // 加载
        let loaded = VectorIndex::load(temp_file.path()).unwrap();
        
        assert_eq!(loaded.len(), 2);
        assert_eq!(loaded.dimension(), 3);
    }

    #[test]
    fn test_vector_index_clear() {
        let mut index = VectorIndex::new(3).unwrap();
        
        index.insert(1, &[1.0, 0.0, 0.0]).unwrap();
        assert_eq!(index.len(), 1);
        
        index.clear().unwrap();
        assert!(index.is_empty());
    }
}
