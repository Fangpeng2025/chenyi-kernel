//! 技能系统模块
//!
//! 该模块提供了技能（Skill）的核心数据结构和管理功能。
//! 技能是可复用的提示词模板，用于增强 AI Agent 的能力。

pub mod registry;
mod parser;

use chrono::{DateTime, Utc};
use std::path::PathBuf;

pub use registry::SkillRegistry;
pub use parser::{parse_frontmatter, parse_skill_markdown};

/// 技能定义
///
/// 表示一个完整的技能实例，包含技能的元数据和内容。
/// 技能通常从 SKILL.md 文件加载。
#[derive(Debug, Clone)]
pub struct Skill {
    /// 技能名称
    pub name: String,
    
    /// 技能版本（语义化版本）
    pub version: String,
    
    /// 技能描述
    pub description: String,
    
    /// 技能作者
    pub author: Option<String>,
    
    /// 技能分类
    pub category: Option<String>,
    
    /// 依赖的其他技能名称列表
    pub requires: Vec<String>,
    
    /// 技能内容（Markdown 格式）
    pub content: String,
    
    /// 技能文件路径
    pub file_path: PathBuf,
    
    /// 创建时间
    pub created_at: DateTime<Utc>,
}

impl Skill {
    /// 创建新的技能实例
    ///
    /// # Arguments
    ///
    /// * `name` - 技能名称
    /// * `version` - 版本号
    /// * `description` - 描述
    /// * `content` - 内容
    /// * `file_path` - 文件路径
    ///
    /// # Returns
    ///
    /// 返回新的 Skill 实例，其他字段设为默认值
    pub fn new(
        name: String,
        version: String,
        description: String,
        content: String,
        file_path: PathBuf,
    ) -> Self {
        Self {
            name,
            version,
            description,
            author: None,
            category: None,
            requires: Vec::new(),
            content,
            file_path,
            created_at: Utc::now(),
        }
    }

    /// 从元数据和内容创建技能实例
    ///
    /// # Arguments
    ///
    /// * `meta` - 技能元数据
    /// * `content` - 技能内容
    /// * `file_path` - 文件路径
    pub fn from_meta(
        meta: SkillMeta,
        content: String,
        file_path: PathBuf,
    ) -> Self {
        Self {
            name: meta.name,
            version: meta.version,
            description: meta.description,
            author: meta.author,
            category: meta.category,
            requires: meta.requires,
            content,
            file_path,
            created_at: Utc::now(),
        }
    }

    /// 提取技能元数据
    ///
    /// # Returns
    ///
    /// 返回不包含内容和文件路径的元数据结构
    pub fn to_meta(&self) -> SkillMeta {
        SkillMeta {
            name: self.name.clone(),
            version: self.version.clone(),
            description: self.description.clone(),
            author: self.author.clone(),
            category: self.category.clone(),
            requires: self.requires.clone(),
        }
    }
}

/// 技能元数据
///
/// 包含技能的基本信息，不包含实际内容。
/// 通常从 SKILL.md 文件的 frontmatter 解析而来。
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct SkillMeta {
    /// 技能名称
    pub name: String,
    
    /// 技能版本（语义化版本）
    pub version: String,
    
    /// 技能描述
    pub description: String,
    
    /// 技能作者
    #[serde(skip_serializing_if = "Option::is_none")]
    pub author: Option<String>,
    
    /// 技能分类
    #[serde(skip_serializing_if = "Option::is_none")]
    pub category: Option<String>,
    
    /// 依赖的其他技能名称列表
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub requires: Vec<String>,
}

impl SkillMeta {
    /// 创建新的技能元数据
    ///
    /// # Arguments
    ///
    /// * `name` - 技能名称
    /// * `version` - 版本号
    /// * `description` - 描述
    pub fn new(name: String, version: String, description: String) -> Self {
        Self {
            name,
            version,
            description,
            author: None,
            category: None,
            requires: Vec::new(),
        }
    }

    /// 设置作者
    pub fn with_author(mut self, author: String) -> Self {
        self.author = Some(author);
        self
    }

    /// 设置分类
    pub fn with_category(mut self, category: String) -> Self {
        self.category = Some(category);
        self
    }

    /// 添加依赖
    pub fn with_require(mut self, skill_name: String) -> Self {
        self.requires.push(skill_name);
        self
    }
}

/// 技能错误类型
///
/// 定义技能系统可能出现的各种错误。
#[derive(Debug, thiserror::Error)]
pub enum SkillError {
    /// 技能未找到
    #[error("Skill not found: {0}")]
    NotFound(String),

    /// 无效的技能格式
    #[error("Invalid skill format: {0}")]
    InvalidFormat(String),

    /// 解析错误
    #[error("Parse error: {0}")]
    ParseError(String),

    /// IO 错误
    #[error("IO error: {0}")]
    IoError(#[from] std::io::Error),

    /// YAML 解析错误
    #[error("YAML parse error: {0}")]
    YamlError(#[from] serde_yaml::Error),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_skill_creation() {
        let skill = Skill::new(
            "test-skill".to_string(),
            "1.0.0".to_string(),
            "A test skill".to_string(),
            "# Test Skill\n\nThis is a test.".to_string(),
            PathBuf::from("/skills/test-skill/SKILL.md"),
        );

        assert_eq!(skill.name, "test-skill");
        assert_eq!(skill.version, "1.0.0");
        assert_eq!(skill.description, "A test skill");
        assert!(skill.author.is_none());
        assert!(skill.category.is_none());
        assert!(skill.requires.is_empty());
        assert!(skill.content.starts_with("# Test Skill"));
    }

    #[test]
    fn test_skill_with_all_fields() {
        let mut skill = Skill::new(
            "advanced-skill".to_string(),
            "2.1.0".to_string(),
            "An advanced skill".to_string(),
            "# Advanced Skill".to_string(),
            PathBuf::from("/skills/advanced/SKILL.md"),
        );

        skill.author = Some("ChenYi Team".to_string());
        skill.category = Some("reasoning".to_string());
        skill.requires = vec!["base-skill".to_string(), "helper-skill".to_string()];

        assert_eq!(skill.author, Some("ChenYi Team".to_string()));
        assert_eq!(skill.category, Some("reasoning".to_string()));
        assert_eq!(skill.requires.len(), 2);
    }

    #[test]
    fn test_skill_to_meta() {
        let mut skill = Skill::new(
            "convert-skill".to_string(),
            "1.0.0".to_string(),
            "Test conversion".to_string(),
            "Content".to_string(),
            PathBuf::from("/skills/convert/SKILL.md"),
        );
        skill.author = Some("Author".to_string());
        skill.category = Some("test".to_string());
        skill.requires = vec!["dep1".to_string()];

        let meta = skill.to_meta();

        assert_eq!(meta.name, "convert-skill");
        assert_eq!(meta.version, "1.0.0");
        assert_eq!(meta.description, "Test conversion");
        assert_eq!(meta.author, Some("Author".to_string()));
        assert_eq!(meta.category, Some("test".to_string()));
        assert_eq!(meta.requires, vec!["dep1"]);
    }

    #[test]
    fn test_skill_meta_from_skill() {
        let meta = SkillMeta::new(
            "meta-skill".to_string(),
            "3.0.0".to_string(),
            "Meta test".to_string(),
        )
        .with_author("Developer".to_string())
        .with_category("utilities".to_string())
        .with_require("base".to_string());

        let skill = Skill::from_meta(
            meta.clone(),
            "Content".to_string(),
            PathBuf::from("/test/SKILL.md"),
        );

        assert_eq!(skill.name, meta.name);
        assert_eq!(skill.version, meta.version);
        assert_eq!(skill.description, meta.description);
        assert_eq!(skill.author, meta.author);
        assert_eq!(skill.category, meta.category);
        assert_eq!(skill.requires, meta.requires);
    }

    #[test]
    fn test_skill_error_messages() {
        let error = SkillError::NotFound("missing-skill".to_string());
        assert_eq!(error.to_string(), "Skill not found: missing-skill");

        let error = SkillError::InvalidFormat("missing frontmatter".to_string());
        assert_eq!(error.to_string(), "Invalid skill format: missing frontmatter");

        let error = SkillError::ParseError("yaml error at line 1".to_string());
        assert_eq!(error.to_string(), "Parse error: yaml error at line 1");
    }

    #[test]
    fn test_skill_meta_builder_pattern() {
        let meta = SkillMeta::new(
            "builder-skill".to_string(),
            "1.0.0".to_string(),
            "Builder pattern test".to_string(),
        )
        .with_author("Test Author".to_string())
        .with_category("testing".to_string())
        .with_require("dep1".to_string())
        .with_require("dep2".to_string());

        assert_eq!(meta.name, "builder-skill");
        assert_eq!(meta.author, Some("Test Author".to_string()));
        assert_eq!(meta.category, Some("testing".to_string()));
        assert_eq!(meta.requires, vec!["dep1", "dep2"]);
    }
}
