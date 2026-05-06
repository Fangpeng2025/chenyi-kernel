//! 混合搜索
//! 
//! 结合向量和全文搜索结果

use std::collections::HashMap;

/// 混合搜索
pub struct HybridSearch;

/// 混合搜索结果
pub type HybridSearchResult = Vec<(u64, f32)>;

impl HybridSearch {
    /// 合并向量和全文搜索结果
    pub fn merge(
        vector_results: Vec<(u64, f32)>,
        fts_results: Vec<(u64, f32)>,
        vector_weight: f32,
        fts_weight: f32,
        k: usize,
    ) -> HybridSearchResult {
        let mut scores: HashMap<u64, f32> = HashMap::new();
        
        // 归一化并加权向量结果
        let vector_max = vector_results.iter()
            .map(|(_, s)| *s)
            .fold(0.0_f32, f32::max);
        
        for (id, score) in vector_results {
            let normalized = if vector_max > 0.0 {
                score / vector_max
            } else {
                score
            };
            *scores.entry(id).or_insert(0.0) += normalized * vector_weight;
        }
        
        // 归一化并加权全文结果
        let fts_max = fts_results.iter()
            .map(|(_, s)| *s)
            .fold(0.0_f32, f32::max);
        
        for (id, score) in fts_results {
            let normalized = if fts_max > 0.0 {
                score / fts_max
            } else {
                score
            };
            *scores.entry(id).or_insert(0.0) += normalized * fts_weight;
        }
        
        // 排序并返回 top-k
        let mut results: Vec<_> = scores.into_iter().collect();
        results.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
        results.truncate(k);
        
        results
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_hybrid_merge() {
        let vector_results = vec![
            (1, 0.9),
            (2, 0.8),
            (3, 0.7),
        ];
        
        let fts_results = vec![
            (2, 5.0),
            (3, 4.0),
            (4, 3.0),
        ];
        
        let merged = HybridSearch::merge(vector_results, fts_results, 0.7, 0.3, 5);
        
        assert!(merged.len() <= 5);
        // ID 2 和 3 应该排在前面（两个搜索都有）
        assert!(merged.iter().take(2).any(|(id, _)| *id == 2 || *id == 3));
    }
}
