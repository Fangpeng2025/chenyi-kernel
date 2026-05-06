//! HNSW 向量索引实现
//! 
//! 基于 instant-distance 的真正 HNSW (Hierarchical Navigable Small World) 向量索引
//! 提供高效的近似最近邻搜索

use std::collections::HashMap;
use std::fs::File;
use std::io::{BufReader, BufWriter};
use std::path::Path;

use instant_distance::{Hnsw, Point as HnswPoint, Search, Builder};

use super::VectorError;

/// HNSW 向量索引
pub struct HnswIndex {
    /// HNSW 索引
    index: Option<Hnsw<Point>>,
    /// 向量维度
    dimension: usize,
    /// ID 到向量的映射
    id_to_vector: HashMap<String, Vec<f32>>,
    /// 点集合
    points: Vec<Point>,
    /// HNSW 配置
    config: HnswConfig,
}

/// HNSW 配置
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct HnswConfig {
    /// 向量维度
    pub dimension: usize,
    /// EF 构建参数（构建时搜索的范围）
    pub ef_construction: usize,
    /// EF 搜索参数
    pub ef_search: usize,
}

impl Default for HnswConfig {
    fn default() -> Self {
        Self {
            dimension: 1536, // OpenAI embedding dimension
            ef_construction: 200,
            ef_search: 100,
        }
    }
}

/// 向量点（实现 instant-distance 的 Point trait）
#[derive(Debug, Clone)]
pub struct Point {
    /// 向量数据
    vector: Vec<f32>,
    /// 关联的 ID
    id: String,
}

impl Point {
    /// 创建新的点
    pub fn new(id: String, vector: Vec<f32>) -> Self {
        Self { vector, id }
    }
}

impl HnswPoint for Point {
    fn distance(&self, other: &Self) -> f32 {
        // 使用余弦距离
        let similarity = cosine_similarity(&self.vector, &other.vector);
        // 转换为距离（距离 = 1 - 相似度）
        1.0 - similarity
    }
}

/// 搜索结果
#[derive(Debug, Clone)]
pub struct SearchResult {
    /// 向量 ID
    pub id: String,
    /// 相似度分数 (0-1, 越高越相似)
    pub score: f32,
}

impl HnswIndex {
    /// 创建新的 HNSW 索引
    pub fn new(dimension: usize) -> Self {
        Self {
            index: None,
            dimension,
            id_to_vector: HashMap::new(),
            points: Vec::new(),
            config: HnswConfig {
                dimension,
                ..Default::default()
            },
        }
    }

    /// 使用自定义配置创建索引
    pub fn with_config(config: HnswConfig) -> Self {
        Self {
            index: None,
            dimension: config.dimension,
            id_to_vector: HashMap::new(),
            points: Vec::new(),
            config,
        }
    }

    /// 插入向量
    pub fn insert(&mut self, id: String, vector: Vec<f32>) -> Result<(), VectorError> {
        if vector.len() != self.dimension {
            return Err(VectorError::DimensionMismatch {
                expected: self.dimension,
                actual: vector.len(),
            });
        }

        // 保存向量映射
        self.id_to_vector.insert(id.clone(), vector.clone());
        
        // 创建点
        let point = Point::new(id.clone(), vector);
        self.points.push(point);

        // 标记索引需要重建
        self.index = None;

        Ok(())
    }

    /// 批量插入向量
    pub fn insert_batch(&mut self, items: Vec<(String, Vec<f32>)>) -> Result<(), VectorError> {
        for (id, vector) in items {
            self.insert(id, vector)?;
        }
        Ok(())
    }

    /// 构建索引（必须在搜索前调用）
    pub fn build(&mut self) -> Result<(), VectorError> {
        if self.points.is_empty() {
            return Ok(());
        }

        let (hnsw, _) = Builder::default()
            .ef_construction(self.config.ef_construction)
            .ef_search(self.config.ef_search)
            .build_hnsw(self.points.clone());

        self.index = Some(hnsw);
        Ok(())
    }

    /// 搜索相似向量
    pub fn search(&self, query: &[f32], k: usize) -> Result<Vec<SearchResult>, VectorError> {
        if query.len() != self.dimension {
            return Err(VectorError::DimensionMismatch {
                expected: self.dimension,
                actual: query.len(),
            });
        }

        let index = self.index.as_ref()
            .ok_or(VectorError::IndexNotBuilt)?;

        let query_point = Point::new(String::new(), query.to_vec());
        let mut search = Search::default();
        
        let results: Vec<SearchResult> = index
            .search(&query_point, &mut search)
            .take(k)
            .map(|item| {
                let score = 1.0 - item.distance; // 转换距离为相似度
                SearchResult {
                    id: item.point.id.clone(),
                    score,
                }
            })
            .collect();

        Ok(results)
    }

    /// 删除向量
    pub fn remove(&mut self, id: &str) -> Result<(), VectorError> {
        if self.id_to_vector.remove(id).is_none() {
            return Err(VectorError::VectorNotFound);
        }

        // 从点集合中移除
        self.points.retain(|p| &p.id != id);

        // 标记索引需要重建
        self.index = None;

        Ok(())
    }

    /// 保存索引到文件
    pub fn save(&self, path: &Path) -> Result<(), VectorError> {
        let file = File::create(path)
            .map_err(|e| VectorError::IoError(e.to_string()))?;
        let writer = BufWriter::new(file);

        // 保存元数据和向量
        let data = HnswData {
            dimension: self.dimension,
            id_to_vector: self.id_to_vector.clone(),
            config: self.config.clone(),
        };

        serde_json::to_writer(writer, &data)
            .map_err(|e| VectorError::SerializeError(e.to_string()))?;

        Ok(())
    }

    /// 从文件加载索引
    pub fn load(path: &Path) -> Result<Self, VectorError> {
        let file = File::open(path)
            .map_err(|e| VectorError::IoError(e.to_string()))?;
        let reader = BufReader::new(file);

        let data: HnswData = serde_json::from_reader(reader)
            .map_err(|e| VectorError::DeserializeError(e.to_string()))?;

        let mut index = Self::with_config(data.config);
        
        // 重建点集合
        for (id, vector) in data.id_to_vector {
            let point = Point::new(id.clone(), vector.clone());
            index.points.push(point);
            index.id_to_vector.insert(id, vector);
        }

        index.dimension = data.dimension;

        // 重建 HNSW 索引
        index.build()?;

        Ok(index)
    }

    /// 获取向量数量
    pub fn len(&self) -> usize {
        self.id_to_vector.len()
    }

    /// 是否为空
    pub fn is_empty(&self) -> bool {
        self.id_to_vector.is_empty()
    }

    /// 获取维度
    pub fn dimension(&self) -> usize {
        self.dimension
    }

    /// 获取向量
    pub fn get(&self, id: &str) -> Option<&Vec<f32>> {
        self.id_to_vector.get(id)
    }
}

/// 序列化数据结构
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
struct HnswData {
    dimension: usize,
    id_to_vector: HashMap<String, Vec<f32>>,
    config: HnswConfig,
}

/// 计算余弦相似度
fn cosine_similarity(a: &[f32], b: &[f32]) -> f32 {
    let dot: f32 = a.iter().zip(b.iter()).map(|(x, y)| x * y).sum();
    let norm_a: f32 = a.iter().map(|x| x * x).sum::<f32>().sqrt();
    let norm_b: f32 = b.iter().map(|x| x * x).sum::<f32>().sqrt();

    if norm_a == 0.0 || norm_b == 0.0 {
        0.0
    } else {
        dot / (norm_a * norm_b)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::NamedTempFile;

    #[test]
    fn test_hnsw_insert_and_search() {
        let mut index = HnswIndex::new(3);
        
        // 插入向量
        index.insert("a".to_string(), vec![1.0, 0.0, 0.0]).unwrap();
        index.insert("b".to_string(), vec![0.0, 1.0, 0.0]).unwrap();
        index.insert("c".to_string(), vec![0.0, 0.0, 1.0]).unwrap();
        
        // 构建索引
        index.build().unwrap();
        
        // 搜索
        let results = index.search(&[1.0, 0.0, 0.0], 2).unwrap();
        
        assert_eq!(results.len(), 2);
        assert_eq!(results[0].id, "a");
        assert!(results[0].score > 0.99);
    }

    #[test]
    fn test_hnsw_remove() {
        let mut index = HnswIndex::new(3);
        
        index.insert("a".to_string(), vec![1.0, 0.0, 0.0]).unwrap();
        index.insert("b".to_string(), vec![0.0, 1.0, 0.0]).unwrap();
        
        index.build().unwrap();
        
        // 删除
        index.remove("a").unwrap();
        
        assert_eq!(index.len(), 1);
        
        // 重建并搜索
        index.build().unwrap();
        let results = index.search(&[1.0, 0.0, 0.0], 1).unwrap();
        assert_eq!(results[0].id, "b"); // a 已被删除
    }

    #[test]
    fn test_hnsw_save_and_load() {
        let mut index = HnswIndex::new(3);
        
        index.insert("a".to_string(), vec![1.0, 0.0, 0.0]).unwrap();
        index.insert("b".to_string(), vec![0.0, 1.0, 0.0]).unwrap();
        
        index.build().unwrap();
        
        // 保存
        let temp_file = NamedTempFile::new().unwrap();
        index.save(temp_file.path()).unwrap();
        
        // 加载
        let loaded_index = HnswIndex::load(temp_file.path()).unwrap();
        
        assert_eq!(loaded_index.len(), 2);
        assert_eq!(loaded_index.dimension(), 3);
        
        // 搜索
        let results = loaded_index.search(&[1.0, 0.0, 0.0], 1).unwrap();
        assert_eq!(results[0].id, "a");
    }

    #[test]
    fn test_cosine_similarity() {
        let a = vec![1.0, 0.0, 0.0];
        let b = vec![1.0, 0.0, 0.0];
        assert!((cosine_similarity(&a, &b) - 1.0).abs() < 0.001);
        
        let c = vec![0.0, 1.0, 0.0];
        assert!((cosine_similarity(&a, &c) - 0.0).abs() < 0.001);
    }

    #[test]
    fn test_dimension_mismatch() {
        let mut index = HnswIndex::new(3);
        
        let result = index.insert("a".to_string(), vec![1.0, 0.0]); // 维度不匹配
        assert!(result.is_err());
    }
}
