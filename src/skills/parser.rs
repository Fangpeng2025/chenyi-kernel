//! SKILL.md 解析器模块
//!
//! 提供解析 SKILL.md 文件的功能，包括：
//! - YAML frontmatter 解析
//! - Markdown 内容提取
//! - 技能元数据验证

use super::{SkillError, SkillMeta};
use regex::Regex;

/// 解析 SKILL.md 文件内容
///
/// 从 SKILL.md 格式的内容中提取元数据和 Markdown 内容。
///
/// # Format
///
/// ```markdown
/// ---
/// name: skill-name
/// version: 1.0.0
/// description: 技能描述
/// author: 作者
/// category: 分类
/// requires: [env1, env2]
/// ---
/// # 技能内容
/// ```
///
/// # Arguments
///
/// * `content` - SKILL.md 文件的完整内容
///
/// # Returns
///
/// 返回元组 (SkillMeta, markdown_content)，其中：
/// - SkillMeta: 技能元数据
/// - markdown_content: 去除 frontmatter 后的 Markdown 内容
///
/// # Errors
///
/// 如果内容格式无效或 YAML 解析失败，返回 SkillError
///
/// # Examples
///
/// ```
/// use chenyi_kernel::skills::parse_skill_markdown;
///
/// let content = r#"---
/// name: test-skill
/// version: 1.0.0
/// description: Test skill
/// ---
/// # Test Skill
/// Content here"#;
///
/// let (meta, markdown) = parse_skill_markdown(content).unwrap();
/// assert_eq!(meta.name, "test-skill");
/// assert_eq!(meta.version, "1.0.0");
/// ```
pub fn parse_skill_markdown(content: &str) -> Result<(SkillMeta, String), SkillError> {
    // 提取 frontmatter 和 markdown 内容
    let (frontmatter, markdown) = extract_frontmatter(content)?;
    
    // 解析 frontmatter 为 SkillMeta
    let meta = parse_frontmatter(&frontmatter)?;
    
    Ok((meta, markdown))
}

/// 解析 YAML frontmatter
///
/// 从 YAML 格式的 frontmatter 字符串中解析出 SkillMeta。
///
/// # Arguments
///
/// * `content` - YAML frontmatter 内容（不包含 --- 分隔符）
///
/// # Returns
///
/// 返回解析后的 SkillMeta
///
/// # Errors
///
/// 如果 YAML 格式无效或缺少必需字段，返回 SkillError
pub fn parse_frontmatter(content: &str) -> Result<SkillMeta, SkillError> {
    // 使用 serde_yaml 解析 YAML
    let meta: SkillMeta = serde_yaml::from_str(content)?;
    
    // 验证必需字段
    validate_meta(&meta)?;
    
    Ok(meta)
}

/// 从内容中提取 frontmatter 和 markdown
///
/// 支持 --- 分隔的 YAML frontmatter 格式。
///
/// # Arguments
///
/// * `content` - 完整的 SKILL.md 内容
///
/// # Returns
///
/// 返回元组 (frontmatter, markdown_content)
///
/// # Errors
///
/// 如果没有找到有效的 frontmatter，返回 SkillError::InvalidFormat
fn extract_frontmatter(content: &str) -> Result<(String, String), SkillError> {
    let content = content.trim_start();
    
    // 检查是否以 --- 开头
    if !content.starts_with("---") {
        return Err(SkillError::InvalidFormat(
            "Content must start with '---' frontmatter delimiter".to_string()
        ));
    }
    
    // 使用正则表达式匹配 frontmatter
    // 匹配模式: ---\n<content>\n---
    let re = Regex::new(r"^---\s*\n([\s\S]*?)\n---\s*\n?([\s\S]*)$")
        .map_err(|e| SkillError::ParseError(format!("Regex error: {}", e)))?;
    
    let captures = re.captures(content).ok_or_else(|| {
        SkillError::InvalidFormat(
            "Invalid frontmatter format: missing closing '---' delimiter".to_string()
        )
    })?;
    
    let frontmatter = captures.get(1)
        .map(|m| m.as_str().to_string())
        .unwrap_or_default();
    
    let markdown = captures.get(2)
        .map(|m| m.as_str().to_string())
        .unwrap_or_default();
    
    Ok((frontmatter, markdown))
}

/// 验证技能元数据
///
/// 检查必需字段是否有效。
///
/// # Arguments
///
/// * `meta` - 要验证的技能元数据
///
/// # Errors
///
/// 如果必需字段无效，返回 SkillError::InvalidFormat
fn validate_meta(meta: &SkillMeta) -> Result<(), SkillError> {
    // 检查 name 是否为空
    if meta.name.trim().is_empty() {
        return Err(SkillError::InvalidFormat(
            "Skill name cannot be empty".to_string()
        ));
    }
    
    // 检查 version 是否为空
    if meta.version.trim().is_empty() {
        return Err(SkillError::InvalidFormat(
            "Skill version cannot be empty".to_string()
        ));
    }
    
    // 检查 description 是否为空
    if meta.description.trim().is_empty() {
        return Err(SkillError::InvalidFormat(
            "Skill description cannot be empty".to_string()
        ));
    }
    
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_skill_basic() {
        let content = r#"---
name: test-skill
version: 1.0.0
description: Test skill
---
# Test Skill
Content here"#;
        
        let (meta, markdown) = parse_skill_markdown(content).unwrap();
        
        assert_eq!(meta.name, "test-skill");
        assert_eq!(meta.version, "1.0.0");
        assert_eq!(meta.description, "Test skill");
        assert!(meta.author.is_none());
        assert!(meta.category.is_none());
        assert!(meta.requires.is_empty());
        assert!(markdown.contains("# Test Skill"));
        assert!(markdown.contains("Content here"));
    }

    #[test]
    fn test_parse_skill_with_all_fields() {
        let content = r#"---
name: advanced-skill
version: 2.1.0
description: An advanced skill
author: ChenYi Team
category: reasoning
requires:
  - base-skill
  - helper-skill
---
# Advanced Skill

This is an advanced skill with multiple dependencies."#;
        
        let (meta, markdown) = parse_skill_markdown(content).unwrap();
        
        assert_eq!(meta.name, "advanced-skill");
        assert_eq!(meta.version, "2.1.0");
        assert_eq!(meta.description, "An advanced skill");
        assert_eq!(meta.author, Some("ChenYi Team".to_string()));
        assert_eq!(meta.category, Some("reasoning".to_string()));
        assert_eq!(meta.requires, vec!["base-skill", "helper-skill"]);
        assert!(markdown.contains("# Advanced Skill"));
    }

    #[test]
    fn test_parse_skill_with_requires_array_format() {
        let content = r#"---
name: array-skill
version: 1.0.0
description: Skill with array requires
requires: [dep1, dep2, dep3]
---
# Skill Content"#;
        
        let (meta, _) = parse_skill_markdown(content).unwrap();
        
        assert_eq!(meta.requires, vec!["dep1", "dep2", "dep3"]);
    }

    #[test]
    fn test_parse_skill_without_frontmatter() {
        let content = "# No Frontmatter\n\nThis has no frontmatter.";
        
        let result = parse_skill_markdown(content);
        
        assert!(result.is_err());
        match result.unwrap_err() {
            SkillError::InvalidFormat(msg) => {
                assert!(msg.contains("must start with '---'"));
            }
            _ => panic!("Expected InvalidFormat error"),
        }
    }

    #[test]
    fn test_parse_skill_missing_closing_delimiter() {
        let content = r#"---
name: test-skill
version: 1.0.0
description: Missing closing delimiter
# Content"#;
        
        let result = parse_skill_markdown(content);
        
        assert!(result.is_err());
        match result.unwrap_err() {
            SkillError::InvalidFormat(msg) => {
                assert!(msg.contains("missing closing '---'"));
            }
            _ => panic!("Expected InvalidFormat error"),
        }
    }

    #[test]
    fn test_parse_skill_missing_required_fields() {
        let content = r#"---
name: ""
version: 1.0.0
description: Test
---
# Content"#;
        
        let result = parse_skill_markdown(content);
        
        assert!(result.is_err());
        match result.unwrap_err() {
            SkillError::InvalidFormat(msg) => {
                assert!(msg.contains("name cannot be empty"));
            }
            _ => panic!("Expected InvalidFormat error"),
        }
    }

    #[test]
    fn test_parse_skill_invalid_yaml() {
        let content = r#"---
name: test-skill
version: [invalid
description: Test
---
# Content"#;
        
        let result = parse_skill_markdown(content);
        
        assert!(result.is_err());
        match result.unwrap_err() {
            SkillError::YamlError(_) => {}
            _ => panic!("Expected YamlError"),
        }
    }

    #[test]
    fn test_parse_skill_empty_markdown() {
        let content = r#"---
name: empty-skill
version: 1.0.0
description: Skill with empty markdown
---"#;
        
        let (meta, markdown) = parse_skill_markdown(content).unwrap();
        
        assert_eq!(meta.name, "empty-skill");
        assert_eq!(markdown, "");
    }

    #[test]
    fn test_parse_skill_whitespace_handling() {
        let content = r#"
   ---
name: whitespace-skill
version: 1.0.0
description: Test whitespace handling
---
   # Indented Content   "#;
        
        let (meta, markdown) = parse_skill_markdown(content).unwrap();
        
        assert_eq!(meta.name, "whitespace-skill");
        assert!(markdown.contains("Indented Content"));
    }

    #[test]
    fn test_parse_frontmatter_directly() {
        let yaml = r#"name: direct-skill
version: 3.0.0
description: Direct parse test
author: Test Author"#;
        
        let meta = parse_frontmatter(yaml).unwrap();
        
        assert_eq!(meta.name, "direct-skill");
        assert_eq!(meta.version, "3.0.0");
        assert_eq!(meta.description, "Direct parse test");
        assert_eq!(meta.author, Some("Test Author".to_string()));
    }

    #[test]
    fn test_extract_frontmatter() {
        let content = "---\nname: test\nversion: 1.0\n---\n# Markdown";
        
        let (frontmatter, markdown) = extract_frontmatter(content).unwrap();
        
        assert!(frontmatter.contains("name: test"));
        assert!(frontmatter.contains("version: 1.0"));
        assert_eq!(markdown, "# Markdown");
    }

    #[test]
    fn test_validate_meta_valid() {
        let meta = SkillMeta::new(
            "valid-skill".to_string(),
            "1.0.0".to_string(),
            "A valid skill".to_string(),
        );
        
        assert!(validate_meta(&meta).is_ok());
    }

    #[test]
    fn test_validate_meta_empty_name() {
        let meta = SkillMeta::new(
            "".to_string(),
            "1.0.0".to_string(),
            "Description".to_string(),
        );
        
        let result = validate_meta(&meta);
        assert!(result.is_err());
    }

    #[test]
    fn test_validate_meta_empty_version() {
        let meta = SkillMeta::new(
            "name".to_string(),
            "".to_string(),
            "Description".to_string(),
        );
        
        let result = validate_meta(&meta);
        assert!(result.is_err());
    }

    #[test]
    fn test_validate_meta_empty_description() {
        let meta = SkillMeta::new(
            "name".to_string(),
            "1.0.0".to_string(),
            "".to_string(),
        );
        
        let result = validate_meta(&meta);
        assert!(result.is_err());
    }

    #[test]
    fn test_parse_skill_chinese_content() {
        let content = r#"---
name: 中文技能
version: 1.0.0
description: 这是一个中文技能描述
author: 晨翼团队
category: 推理
---
# 中文技能标题

这是中文内容，包含中文标点符号。"#;
        
        let (meta, markdown) = parse_skill_markdown(content).unwrap();
        
        assert_eq!(meta.name, "中文技能");
        assert_eq!(meta.description, "这是一个中文技能描述");
        assert_eq!(meta.author, Some("晨翼团队".to_string()));
        assert_eq!(meta.category, Some("推理".to_string()));
        assert!(markdown.contains("中文技能标题"));
    }

    #[test]
    fn test_parse_skill_multiline_description() {
        let content = r#"---
name: multiline-skill
version: 1.0.0
description: |
  This is a multiline
  description that spans
  multiple lines.
---
# Content"#;
        
        let (meta, _) = parse_skill_markdown(content).unwrap();
        
        assert!(meta.description.contains("multiline"));
        assert!(meta.description.contains("multiple lines"));
    }
}
