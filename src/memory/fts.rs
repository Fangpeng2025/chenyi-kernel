//! 全文搜索索引
//! 
//! 简单的 BM25 实现

use std::collections::{HashMap, HashSet};

/// 全文搜索索引
pub struct FullTextIndex {
    /// 文档词频
    doc_terms: HashMap<u64, HashMap<String, usize>>,
    /// 逆文档索引
    inverted: HashMap<String, HashSet<u64>>,
    /// 文档数量
    doc_count: usize,
    /// 文档长度
    doc_lengths: HashMap<u64, usize>,
    /// 平均文档长度
    avg_doc_length: f32,
    /// BM25 参数
    k1: f32,
    b: f32,
}

impl FullTextIndex {
    /// 创建新的全文索引
    pub fn new() -> Self {
        Self {
            doc_terms: HashMap::new(),
            inverted: HashMap::new(),
            doc_count: 0,
            doc_lengths: HashMap::new(),
            avg_doc_length: 0.0,
            k1: 1.5,
            b: 0.75,
        }
    }
    
    /// 索引文档
    pub fn index(&mut self, doc_id: u64, content: &str) {
        // 分词
        let terms = tokenize(content);
        
        // 计算词频
        let mut term_freq: HashMap<String, usize> = HashMap::new();
        for term in &terms {
            *term_freq.entry(term.clone()).or_insert(0) += 1;
        }
        
        // 更新逆文档索引
        for term in term_freq.keys() {
            self.inverted
                .entry(term.clone())
                .or_insert_with(HashSet::new)
                .insert(doc_id);
        }
        
        // 存储文档信息
        let doc_length = terms.len();
        self.doc_terms.insert(doc_id, term_freq);
        self.doc_lengths.insert(doc_id, doc_length);
        
        // 更新统计
        self.doc_count += 1;
        self.update_avg_doc_length();
    }
    
    /// 搜索
    pub fn search(&self, query: &str, k: usize) -> Result<Vec<(u64, f32)>, String> {
        let query_terms = tokenize(query);
        
        if query_terms.is_empty() {
            return Ok(Vec::new());
        }
        
        // 找到相关文档
        let mut candidate_docs: HashSet<u64> = HashSet::new();
        for term in &query_terms {
            if let Some(docs) = self.inverted.get(term) {
                candidate_docs.extend(docs);
            }
        }
        
        // 计算 BM25 分数
        let mut scores: Vec<(u64, f32)> = candidate_docs
            .iter()
            .map(|&doc_id| {
                let score = self.bm25_score(doc_id, &query_terms);
                (doc_id, score)
            })
            .collect();
        
        // 排序
        scores.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
        
        // 返回 top-k
        scores.truncate(k);
        
        Ok(scores)
    }
    
    /// 删除文档
    pub fn remove(&mut self, doc_id: u64) {
        if let Some(terms) = self.doc_terms.remove(&doc_id) {
            for term in terms.keys() {
                if let Some(docs) = self.inverted.get_mut(term) {
                    docs.remove(&doc_id);
                }
            }
        }
        
        self.doc_lengths.remove(&doc_id);
        self.doc_count = self.doc_count.saturating_sub(1);
        self.update_avg_doc_length();
    }
    
    /// 清空索引
    pub fn clear(&mut self) {
        self.doc_terms.clear();
        self.inverted.clear();
        self.doc_count = 0;
        self.doc_lengths.clear();
        self.avg_doc_length = 0.0;
    }
    
    /// 计算 BM25 分数
    fn bm25_score(&self, doc_id: u64, query_terms: &[String]) -> f32 {
        let doc_length = self.doc_lengths.get(&doc_id).copied().unwrap_or(0) as f32;
        let doc_terms = match self.doc_terms.get(&doc_id) {
            Some(t) => t,
            None => return 0.0,
        };
        
        let mut score = 0.0;
        
        for term in query_terms {
            let tf = doc_terms.get(term).copied().unwrap_or(0) as f32;
            let df = self.inverted.get(term).map(|s| s.len()).unwrap_or(0) as f32;
            
            if df == 0.0 {
                continue;
            }
            
            // IDF
            let idf = ((self.doc_count as f32 - df + 0.5) / (df + 0.5) + 1.0).ln();
            
            // TF 部分
            let tf_part = (tf * (self.k1 + 1.0)) 
                / (tf + self.k1 * (1.0 - self.b + self.b * doc_length / self.avg_doc_length));
            
            score += idf * tf_part;
        }
        
        score
    }
    
    /// 更新平均文档长度
    fn update_avg_doc_length(&mut self) {
        if self.doc_count == 0 {
            self.avg_doc_length = 0.0;
        } else {
            let total: usize = self.doc_lengths.values().sum();
            self.avg_doc_length = total as f32 / self.doc_count as f32;
        }
    }
}

impl Default for FullTextIndex {
    fn default() -> Self {
        Self::new()
    }
}

/// 分词
fn tokenize(text: &str) -> Vec<String> {
    // 简单分词：转小写，按空白分割
    text.to_lowercase()
        .split_whitespace()
        .map(|s| s.trim_matches(|c: char| !c.is_alphanumeric()).to_string())
        .filter(|s| !s.is_empty())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_full_text_index() {
        let mut index = FullTextIndex::new();
        
        index.index(1, "hello world");
        index.index(2, "hello rust");
        index.index(3, "world of rust");
        
        let results = index.search("hello", 10).unwrap();
        
        assert_eq!(results.len(), 2);
        assert!(results.iter().any(|(id, _)| *id == 1));
        assert!(results.iter().any(|(id, _)| *id == 2));
    }
}
