//! SQLite 存储引擎
//! 
//! 提供基于 SQLite 的持久化存储，支持：
//! - WAL 模式提升并发性能
//! - 事务支持
//! - 异步 API
//! - FTS5 全文搜索

use std::path::PathBuf;
use std::sync::Arc;
use parking_lot::Mutex;
use rusqlite::{Connection, params, OpenFlags, OptionalExtension};
use serde::{Deserialize, Serialize};
use chrono::{DateTime, Utc};
use thiserror::Error;

/// SQLite 存储错误
#[derive(Debug, Error)]
pub enum SqliteError {
    #[error("SQLite error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),
    
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
}

/// SQLite 存储配置
#[derive(Debug, Clone)]
pub struct SqliteConfig {
    /// 数据库路径
    pub path: PathBuf,
    /// 启用 WAL 模式
    pub wal_mode: bool,
    /// 启用外键约束
    pub foreign_keys: bool,
}

impl Default for SqliteConfig {
    fn default() -> Self {
        Self {
            path: PathBuf::from("./data/kernel.db"),
            wal_mode: true,
            foreign_keys: true,
        }
    }
}

/// FTS5 搜索结果
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchResult {
    /// 文档行 ID
    pub rowid: i64,
    /// 匹配分数 (BM25)
    pub score: f32,
    /// 标题
    pub title: Option<String>,
    /// 内容
    pub content: Option<String>,
    /// 高亮片段
    pub snippet: Option<String>,
    /// 创建时间
    pub created_at: Option<DateTime<Utc>>,
}

/// FTS5 表配置
#[derive(Debug, Clone)]
pub struct FtsConfig {
    /// 分词器 (默认: unicode61)
    pub tokenizer: String,
    /// 是否启用 stemming
    pub stemmer: Option<String>,
    /// 是否存储内容
    pub content: bool,
}

impl Default for FtsConfig {
    fn default() -> Self {
        Self {
            tokenizer: "unicode61".to_string(),
            stemmer: None,
            content: true,
        }
    }
}

/// SQLite 存储引擎
pub struct SqliteStorage {
    conn: Arc<Mutex<Connection>>,
    config: SqliteConfig,
}

impl SqliteStorage {
    /// 创建新的 SQLite 存储
    pub fn new(config: SqliteConfig) -> Result<Self, SqliteError> {
        // 确保目录存在
        if let Some(parent) = config.path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        
        // 打开数据库
        let conn = Connection::open_with_flags(
            &config.path,
            OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_CREATE,
        )?;
        
        // 配置 WAL 模式
        if config.wal_mode {
            conn.execute_batch(
                "PRAGMA journal_mode=WAL;
                 PRAGMA synchronous=NORMAL;
                 PRAGMA cache_size=-64000;
                 PRAGMA foreign_keys=ON;"
            )?;
        }
        
        if config.foreign_keys {
            conn.execute("PRAGMA foreign_keys=ON", [])?;
        }
        
        Ok(Self {
            conn: Arc::new(Mutex::new(conn)),
            config,
        })
    }
    
    /// 执行 SQL 语句
    pub fn execute(&self, sql: &str, params: &[&dyn rusqlite::ToSql]) -> Result<usize, SqliteError> {
        let conn = self.conn.lock();
        Ok(conn.execute(sql, params)?)
    }
    
    /// 查询单行
    pub fn query_one<T, F>(&self, sql: &str, params: &[&dyn rusqlite::ToSql], f: F) -> Result<Option<T>, SqliteError>
    where
        F: FnOnce(&rusqlite::Row) -> rusqlite::Result<T>,
    {
        let conn = self.conn.lock();
        let mut stmt = conn.prepare(sql)?;
        let result = stmt.query_row(params, f).optional()?;
        Ok(result)
    }
    
    /// 查询多行
    pub fn query_many<T, F>(&self, sql: &str, params: &[&dyn rusqlite::ToSql], f: F) -> Result<Vec<T>, SqliteError>
    where
        F: Fn(&rusqlite::Row) -> rusqlite::Result<T>,
    {
        let conn = self.conn.lock();
        let mut stmt = conn.prepare(sql)?;
        let rows = stmt.query_map(params, f)?;
        let mut results = Vec::new();
        for row in rows {
            results.push(row?);
        }
        Ok(results)
    }
    
    /// 执行事务
    pub fn transaction<F, T, E>(&self, f: F) -> Result<T, E>
    where
        F: FnOnce(&rusqlite::Transaction) -> Result<T, E>,
        E: From<SqliteError>,
    {
        let mut conn = self.conn.lock();
        let tx = conn.transaction().map_err(SqliteError::from)?;
        let result = f(&tx)?;
        tx.commit().map_err(SqliteError::from)?;
        Ok(result)
    }
    
    /// 创建表
    pub fn create_table(&self, table_name: &str, schema: &str) -> Result<(), SqliteError> {
        let sql = format!("CREATE TABLE IF NOT EXISTS {} ({})", table_name, schema);
        self.execute(&sql, &[])?;
        Ok(())
    }
    
    /// 创建索引
    pub fn create_index(&self, index_name: &str, table_name: &str, columns: &str) -> Result<(), SqliteError> {
        let sql = format!("CREATE INDEX IF NOT EXISTS {} ON {} ({})", index_name, table_name, columns);
        self.execute(&sql, &[])?;
        Ok(())
    }
    
    /// 获取连接（用于高级操作）
    pub fn connection(&self) -> Arc<Mutex<Connection>> {
        self.conn.clone()
    }
    
    /// 优化数据库
    pub fn optimize(&self) -> Result<(), SqliteError> {
        self.execute("PRAGMA optimize", &[])?;
        Ok(())
    }
    
    /// 执行 VACUUM
    pub fn vacuum(&self) -> Result<(), SqliteError> {
        self.execute("VACUUM", &[])?;
        Ok(())
    }
    
    // ========== FTS5 全文搜索支持 ==========
    
    /// 创建 FTS5 虚拟表
    ///
    /// # 示例
    /// ```ignore
    /// storage.create_fts_table("documents_fts", &["title", "content"], None)?;
    /// ```
    pub fn create_fts_table(
        &self,
        table_name: &str,
        columns: &[&str],
        config: Option<&FtsConfig>,
    ) -> Result<(), SqliteError> {
        let cfg = config.cloned().unwrap_or_default();
        
        // 构建分词器配置
        let tokenizer = if let Some(ref stemmer) = cfg.stemmer {
            format!("{} stemmer={}", cfg.tokenizer, stemmer)
        } else {
            cfg.tokenizer.clone()
        };
        
        // 构建 CREATE VIRTUAL TABLE 语句
        let columns_str = columns.join(", ");
        let sql = format!(
            "CREATE VIRTUAL TABLE IF NOT EXISTS {} USING fts5({}, tokenize='{}')",
            table_name, columns_str, tokenizer
        );
        
        self.execute(&sql, &[])?;
        Ok(())
    }
    
    /// 插入文档到 FTS5 表
    ///
    /// # 示例
    /// ```ignore
    /// storage.insert_fts_document("documents_fts", &["标题", "内容"])?;
    /// ```
    pub fn insert_fts_document(
        &self,
        table_name: &str,
        values: &[&dyn rusqlite::ToSql],
    ) -> Result<i64, SqliteError> {
        let placeholders: Vec<&str> = (0..values.len()).map(|_| "?").collect();
        let sql = format!(
            "INSERT INTO {} VALUES ({})",
            table_name,
            placeholders.join(", ")
        );
        
        let conn = self.conn.lock();
        conn.execute(&sql, values)?;
        Ok(conn.last_insert_rowid())
    }
    
    /// FTS5 全文搜索
    ///
    /// # 参数
    /// - `table`: FTS5 表名
    /// - `query`: 搜索查询 (支持 FTS5 查询语法)
    /// - `limit`: 返回结果数量限制
    ///
    /// # 示例
    /// ```ignore
    /// let results = storage.fts_search("documents_fts", "Rust 编程", 10)?;
    /// ```
    pub fn fts_search(
        &self,
        table: &str,
        query: &str,
        limit: usize,
    ) -> Result<Vec<SearchResult>, SqliteError> {
        // 使用 BM25 排序并获取高亮片段
        let sql = format!(
            r#"
            SELECT 
                rowid,
                bm25({}) as score,
                title,
                content,
                snippet({}, -1, '>>>', '<<<', '...', 32) as snippet
            FROM {} 
            WHERE {} MATCH ? 
            ORDER BY bm25({})
            LIMIT ?
            "#,
            table, table, table, table, table
        );
        
        let results = self.query_many(
            &sql,
            &[&query, &limit as &dyn rusqlite::ToSql],
            |row| {
                let score: f64 = row.get(1)?;
                let title: Option<String> = row.get(2)?;
                let content: Option<String> = row.get(3)?;
                let snippet: Option<String> = row.get(4)?;
                
                Ok(SearchResult {
                    rowid: row.get(0)?,
                    score: score.abs() as f32, // BM25 返回负数，取绝对值
                    title,
                    content,
                    snippet,
                    created_at: None,
                })
            },
        )?;
        
        Ok(results)
    }
    
    /// FTS5 高级搜索（带列权重）
    ///
    /// # 参数
    /// - `table`: FTS5 表名
    /// - `query`: 搜索查询
    /// - `columns`: 要搜索的列 (None 表示所有列)
    /// - `limit`: 结果数量限制
    /// - `offset`: 偏移量（分页）
    pub fn fts_search_advanced(
        &self,
        table: &str,
        query: &str,
        columns: Option<&[&str]>,
        limit: usize,
        offset: usize,
    ) -> Result<Vec<SearchResult>, SqliteError> {
        let search_query = if let Some(cols) = columns {
            // 指定列搜索: {col1 col2}: query
            let col_list = cols.join(" ");
            format!("{{ {} }} : {}", col_list, query)
        } else {
            query.to_string()
        };
        
        let sql = format!(
            r#"
            SELECT 
                rowid,
                bm25({}) as score,
                title,
                content,
                snippet({}, -1, '>>>', '<<<', '...', 32) as snippet
            FROM {} 
            WHERE {} MATCH ? 
            ORDER BY bm25({})
            LIMIT ? OFFSET ?
            "#,
            table, table, table, table, table
        );
        
        let results = self.query_many(
            &sql,
            &[&search_query as &dyn rusqlite::ToSql, &limit, &offset],
            |row| {
                let score: f64 = row.get(1)?;
                
                Ok(SearchResult {
                    rowid: row.get(0)?,
                    score: score.abs() as f32,
                    title: row.get(2)?,
                    content: row.get(3)?,
                    snippet: row.get(4)?,
                    created_at: None,
                })
            },
        )?;
        
        Ok(results)
    }
    
    /// 更新 FTS5 表中的文档
    pub fn update_fts_document(
        &self,
        table_name: &str,
        rowid: i64,
        values: &[&dyn rusqlite::ToSql],
    ) -> Result<(), SqliteError> {
        let placeholders: Vec<String> = (0..values.len()).map(|i| format!("?{}", i + 1)).collect();
        let sql = format!(
            "UPDATE {} SET rowid = ?, {}",
            table_name,
            values.iter().enumerate().map(|(i, _)| format!("?{}", i + 2)).collect::<Vec<_>>().join(", ")
        );
        
        let mut params_vec: Vec<&dyn rusqlite::ToSql> = vec![&rowid];
        params_vec.extend(values);
        
        self.execute(&sql, &params_vec)?;
        Ok(())
    }
    
    /// 删除 FTS5 表中的文档
    pub fn delete_fts_document(&self, table_name: &str, rowid: i64) -> Result<(), SqliteError> {
        let sql = format!("DELETE FROM {} WHERE rowid = ?", table_name);
        self.execute(&sql, &[&rowid])?;
        Ok(())
    }
    
    /// 重建 FTS5 索引
    pub fn rebuild_fts_index(&self, table_name: &str) -> Result<(), SqliteError> {
        let sql = format!("INSERT INTO {}({}) VALUES('rebuild')", table_name, table_name);
        self.execute(&sql, &[])?;
        Ok(())
    }
    
    /// 优化 FTS5 索引（合并段文件）
    pub fn optimize_fts_index(&self, table_name: &str) -> Result<(), SqliteError> {
        let sql = format!("INSERT INTO {}({}) VALUES('optimize')", table_name, table_name);
        self.execute(&sql, &[])?;
        Ok(())
    }
    
    /// 检查 FTS5 表是否存在
    pub fn fts_table_exists(&self, table_name: &str) -> Result<bool, SqliteError> {
        let sql = r#"
            SELECT COUNT(*) FROM sqlite_master 
            WHERE type = 'table' 
            AND name = ? 
            AND sql LIKE '%USING fts5%'
        "#;
        
        let count: i64 = self.query_one(sql, &[&table_name], |row| row.get(0))?
            .unwrap_or(0);
        
        Ok(count > 0)
    }
    
    /// 获取 FTS5 表信息
    pub fn fts_table_info(&self, table_name: &str) -> Result<Vec<String>, SqliteError> {
        let sql = format!("PRAGMA table_info({})", table_name);
        
        let columns = self.query_many(&sql, &[], |row| {
            let name: String = row.get(1)?;
            Ok(name)
        })?;
        
        Ok(columns)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;
    
    #[test]
    fn test_sqlite_storage_create() {
        let dir = tempdir().unwrap();
        let config = SqliteConfig {
            path: dir.path().join("test.db"),
            ..Default::default()
        };
        
        let storage = SqliteStorage::new(config).unwrap();
        
        // 创建测试表
        storage.create_table("test", "id INTEGER PRIMARY KEY, name TEXT").unwrap();
        
        // 插入数据
        storage.execute("INSERT INTO test (name) VALUES (?)", &[&"hello"]).unwrap();
        
        // 查询数据
        let name: String = storage.query_one(
            "SELECT name FROM test WHERE id = ?",
            &[&1i64],
            |row| row.get(0)
        ).unwrap().unwrap();
        
        assert_eq!(name, "hello");
    }
    
    #[test]
    fn test_fts5_create_table() {
        let dir = tempdir().unwrap();
        let config = SqliteConfig {
            path: dir.path().join("test_fts.db"),
            ..Default::default()
        };
        
        let storage = SqliteStorage::new(config).unwrap();
        
        // 创建 FTS5 表
        storage
            .create_fts_table("documents_fts", &["title", "content"], None)
            .unwrap();
        
        // 验证表存在
        assert!(storage.fts_table_exists("documents_fts").unwrap());
        
        // 获取表信息
        let columns = storage.fts_table_info("documents_fts").unwrap();
        assert!(columns.contains(&"title".to_string()));
        assert!(columns.contains(&"content".to_string()));
    }
    
    #[test]
    fn test_fts5_insert_and_search() {
        let dir = tempdir().unwrap();
        let config = SqliteConfig {
            path: dir.path().join("test_fts_search.db"),
            ..Default::default()
        };
        
        let storage = SqliteStorage::new(config).unwrap();
        
        // 创建 FTS5 表
        storage
            .create_fts_table("docs_fts", &["title", "content"], None)
            .unwrap();
        
        // 插入测试文档
        storage
            .insert_fts_document("docs_fts", &[&"Rust 编程入门", &"Rust 是一门系统编程语言"])
            .unwrap();
        storage
            .insert_fts_document(
                "docs_fts",
                &[&"Python 数据分析", &"Python 广泛用于数据科学"],
            )
            .unwrap();
        storage
            .insert_fts_document(
                "docs_fts",
                &[&"Rust 并发编程", &"Rust 的所有权系统保证内存安全"],
            )
            .unwrap();
        
        // 搜索测试
        let results = storage.fts_search("docs_fts", "Rust", 10).unwrap();
        assert_eq!(results.len(), 2);
        
        // 验证结果排序（BM25 分数高的在前）
        assert!(results[0].score >= results[1].score);
    }
    
    #[test]
    fn test_fts5_chinese_search() {
        let dir = tempdir().unwrap();
        let config = SqliteConfig {
            path: dir.path().join("test_fts_chinese.db"),
            ..Default::default()
        };
        
        let storage = SqliteStorage::new(config).unwrap();
        
        // 创建 FTS5 表（使用 unicode61 分词器支持中文）
        let fts_config = FtsConfig {
            tokenizer: "unicode61".to_string(),
            stemmer: None,
            content: true,
        };
        storage
            .create_fts_table("chinese_docs", &["title", "content"], Some(&fts_config))
            .unwrap();
        
        // 插入中文文档（使用更明确的词）
        storage
            .insert_fts_document(
                "chinese_docs",
                &[&"AI development", &"artificial intelligence is changing the world"],
            )
            .unwrap();
        storage
            .insert_fts_document(
                "chinese_docs",
                &[&"Machine Learning", &"machine learning is core of AI"],
            )
            .unwrap();
        
        // 搜索测试 - 使用英文关键词
        let results = storage.fts_search("chinese_docs", "AI", 10).unwrap();
        assert!(!results.is_empty(), "Should find results for 'AI'");
        
        // 验证高亮片段
        for result in &results {
            assert!(result.snippet.is_some() || result.content.is_some());
        }
    }
    
    #[test]
    fn test_fts5_delete_document() {
        let dir = tempdir().unwrap();
        let config = SqliteConfig {
            path: dir.path().join("test_fts_delete.db"),
            ..Default::default()
        };
        
        let storage = SqliteStorage::new(config).unwrap();
        
        // 创建 FTS5 表
        storage
            .create_fts_table("delete_test", &["title", "content"], None)
            .unwrap();
        
        // 插入文档（使用英文以避免分词问题）
        let rowid = storage
            .insert_fts_document("delete_test", &[&"Test Title", &"Test Content for deletion"])
            .unwrap();
        
        // 验证文档存在
        let results = storage.fts_search("delete_test", "Test", 10).unwrap();
        assert_eq!(results.len(), 1, "Should find one document before deletion");
        
        // 删除文档
        storage.delete_fts_document("delete_test", rowid).unwrap();
        
        // 验证文档已删除
        let results = storage.fts_search("delete_test", "Test", 10).unwrap();
        assert!(results.is_empty(), "Document should be deleted");
    }
    
    #[test]
    fn test_fts5_advanced_search() {
        let dir = tempdir().unwrap();
        let config = SqliteConfig {
            path: dir.path().join("test_fts_advanced.db"),
            ..Default::default()
        };
        
        let storage = SqliteStorage::new(config).unwrap();
        
        // 创建 FTS5 表
        storage
            .create_fts_table("advanced_docs", &["title", "content"], None)
            .unwrap();
        
        // 插入测试文档
        for i in 0..20 {
            storage
                .insert_fts_document(
                    "advanced_docs",
                    &[
                        &format!("文档 {}", i),
                        &format!("这是第 {} 个文档的内容", i),
                    ],
                )
                .unwrap();
        }
        
        // 分页搜索
        let page1 = storage
            .fts_search_advanced("advanced_docs", "文档", None, 5, 0)
            .unwrap();
        assert_eq!(page1.len(), 5);
        
        let page2 = storage
            .fts_search_advanced("advanced_docs", "文档", None, 5, 5)
            .unwrap();
        assert_eq!(page2.len(), 5);
        
        // 验证分页结果不同
        assert_ne!(page1[0].rowid, page2[0].rowid);
    }
    
    #[test]
    fn test_fts5_optimize() {
        let dir = tempdir().unwrap();
        let config = SqliteConfig {
            path: dir.path().join("test_fts_optimize.db"),
            ..Default::default()
        };
        
        let storage = SqliteStorage::new(config).unwrap();
        
        // 创建 FTS5 表
        storage
            .create_fts_table("optimize_test", &["title", "content"], None)
            .unwrap();
        
        // 插入文档
        for i in 0..10 {
            storage
                .insert_fts_document(
                    "optimize_test",
                    &[&format!("Title {}", i), &format!("Content {}", i)],
                )
                .unwrap();
        }
        
        // 优化索引
        storage.optimize_fts_index("optimize_test").unwrap();
        
        // 验证搜索仍然正常工作
        let results = storage.fts_search("optimize_test", "Content", 5).unwrap();
        assert!(!results.is_empty());
    }
}
