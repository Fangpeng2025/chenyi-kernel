//! 存储引擎
//! 
//! 持久化存储，支持：
//! - SQLite 数据库
//! - Key-Value 存储
//! - 内存索引
//! - 数据持久化

pub mod sqlite;

use std::collections::HashMap;
use std::path::PathBuf;
use std::fs;

pub use sqlite::{SqliteStorage, SqliteConfig, SqliteError, SearchResult, FtsConfig};

/// 存储引擎
pub struct StorageEngine {
    /// 内存缓存
    cache: HashMap<String, Vec<u8>>,
    /// 数据目录
    data_dir: PathBuf,
    /// 配置
    config: StorageConfig,
}

impl StorageEngine {
    /// 创建新的存储引擎
    pub fn new(config: StorageConfig) -> Self {
        // 确保数据目录存在
        fs::create_dir_all(&config.data_dir).ok();
        
        Self {
            cache: HashMap::new(),
            data_dir: config.data_dir.clone(),
            config,
        }
    }
    
    /// 存储数据
    pub fn put(&mut self, key: &str, value: Vec<u8>) -> Result<(), StorageError> {
        // 写入缓存
        self.cache.insert(key.to_string(), value.clone());
        
        // 持久化到磁盘
        let path = self.key_to_path(key);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| StorageError::IoError(e.to_string()))?;
        }
        fs::write(&path, &value).map_err(|e| StorageError::IoError(e.to_string()))?;
        
        Ok(())
    }
    
    /// 获取数据
    pub fn get(&mut self, key: &str) -> Result<Option<Vec<u8>>, StorageError> {
        // 先查缓存
        if let Some(value) = self.cache.get(key) {
            return Ok(Some(value.clone()));
        }
        
        // 从磁盘读取
        let path = self.key_to_path(key);
        if path.exists() {
            let value = fs::read(&path).map_err(|e| StorageError::IoError(e.to_string()))?;
            self.cache.insert(key.to_string(), value.clone());
            return Ok(Some(value));
        }
        
        Ok(None)
    }
    
    /// 删除数据
    pub fn delete(&mut self, key: &str) -> Result<(), StorageError> {
        // 从缓存删除
        self.cache.remove(key);
        
        // 从磁盘删除
        let path = self.key_to_path(key);
        if path.exists() {
            fs::remove_file(&path).map_err(|e| StorageError::IoError(e.to_string()))?;
        }
        
        Ok(())
    }
    
    /// 列出所有键
    pub fn list_keys(&self, prefix: &str) -> Result<Vec<String>, StorageError> {
        let mut keys = Vec::new();
        
        // 从缓存获取
        for key in self.cache.keys() {
            if key.starts_with(prefix) {
                keys.push(key.clone());
            }
        }
        
        // 从磁盘获取
        if self.data_dir.exists() {
            list_keys_recursive(&self.data_dir, prefix, &mut keys)?;
        }
        
        keys.sort();
        keys.dedup();
        
        Ok(keys)
    }
    
    /// 清空缓存
    pub fn clear_cache(&mut self) {
        self.cache.clear();
    }
    
    /// 将 key 转换为文件路径
    fn key_to_path(&self, key: &str) -> PathBuf {
        // 将 key 中的 / 转换为目录分隔符
        let safe_key = key.replace(':', "/");
        self.data_dir.join(safe_key)
    }
}

/// 递归列出键
fn list_keys_recursive(dir: &PathBuf, prefix: &str, keys: &mut Vec<String>) -> Result<(), StorageError> {
    let entries = fs::read_dir(dir).map_err(|e| StorageError::IoError(e.to_string()))?;
    
    for entry in entries {
        let entry = entry.map_err(|e| StorageError::IoError(e.to_string()))?;
        let path = entry.path();
        
        if path.is_dir() {
            list_keys_recursive(&path, prefix, keys)?;
        } else if path.is_file() {
            // 将路径转换回 key
            let key = path.strip_prefix(&dir)
                .map_err(|e| StorageError::IoError(e.to_string()))?
                .to_string_lossy()
                .replace('/', ":");
            
            if key.starts_with(prefix) {
                keys.push(key);
            }
        }
    }
    
    Ok(())
}

/// 存储配置
#[derive(Debug, Clone)]
pub struct StorageConfig {
    pub data_dir: PathBuf,
    pub cache_size: usize,
}

impl Default for StorageConfig {
    fn default() -> Self {
        Self {
            data_dir: PathBuf::from("./data"),
            cache_size: 10000,
        }
    }
}

/// 存储错误
#[derive(Debug, thiserror::Error)]
pub enum StorageError {
    #[error("IO error: {0}")]
    IoError(String),
    #[error("Key not found")]
    KeyNotFound,
    #[error("Serialization error: {0}")]
    SerializationError(String),
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;
    
    #[test]
    fn test_storage_put_get() {
        let dir = tempdir().unwrap();
        let mut storage = StorageEngine::new(StorageConfig {
            data_dir: dir.path().to_path_buf(),
            cache_size: 100,
        });
        
        storage.put("test:key", vec![1, 2, 3]).unwrap();
        let value = storage.get("test:key").unwrap();
        
        assert_eq!(value, Some(vec![1, 2, 3]));
    }
    
    #[test]
    fn test_storage_delete() {
        let dir = tempdir().unwrap();
        let mut storage = StorageEngine::new(StorageConfig {
            data_dir: dir.path().to_path_buf(),
            cache_size: 100,
        });
        
        storage.put("test:key", vec![1, 2, 3]).unwrap();
        storage.delete("test:key").unwrap();
        let value = storage.get("test:key").unwrap();
        
        assert_eq!(value, None);
    }
}
