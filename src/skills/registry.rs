//! 技能注册表
//!
//! 管理所有已注册的技能

use std::collections::HashMap;
use std::sync::Arc;
use parking_lot::RwLock;
use super::{Skill, SkillError};

/// 技能注册表
pub struct SkillRegistry {
    /// 技能映射
    skills: Arc<RwLock<HashMap<String, Skill>>>,
}

impl SkillRegistry {
    /// 创建新的注册表
    pub fn new() -> Self {
        Self {
            skills: Arc::new(RwLock::new(HashMap::new())),
        }
    }
    
    /// 注册技能
    pub fn register(&self, skill: Skill) -> Result<(), SkillError> {
        let mut skills = self.skills.write();
        
        if skills.contains_key(&skill.name) {
            return Err(SkillError::InvalidFormat(format!(
                "Skill already exists: {}",
                skill.name
            )));
        }
        
        skills.insert(skill.name.clone(), skill);
        Ok(())
    }
    
    /// 注销技能
    pub fn unregister(&self, name: &str) -> Result<Skill, SkillError> {
        let mut skills = self.skills.write();
        
        skills.remove(name)
            .ok_or_else(|| SkillError::NotFound(name.to_string()))
    }
    
    /// 获取技能
    pub fn get(&self, name: &str) -> Option<Skill> {
        self.skills.read().get(name).cloned()
    }
    
    /// 检查技能是否存在
    pub fn exists(&self, name: &str) -> bool {
        self.skills.read().contains_key(name)
    }
    
    /// 列出所有技能
    pub fn list(&self) -> Vec<Skill> {
        self.skills.read().values().cloned().collect()
    }
    
    /// 按分类列出技能
    pub fn list_by_category(&self, category: &str) -> Vec<Skill> {
        self.skills.read()
            .values()
            .filter(|s| s.category.as_deref() == Some(category))
            .cloned()
            .collect()
    }
    
    /// 获取技能数量
    pub fn count(&self) -> usize {
        self.skills.read().len()
    }
    
    /// 清空注册表
    pub fn clear(&self) {
        self.skills.write().clear();
    }
}

impl Default for SkillRegistry {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Utc;
    use std::path::PathBuf;
    
    fn create_test_skill(name: &str) -> Skill {
        Skill {
            name: name.to_string(),
            version: "1.0.0".to_string(),
            description: format!("Test skill {}", name),
            author: Some("test".to_string()),
            category: Some("test".to_string()),
            requires: vec![],
            content: "Test content".to_string(),
            file_path: PathBuf::from("/test"),
            created_at: Utc::now(),
        }
    }
    
    #[test]
    fn test_register_skill() {
        let registry = SkillRegistry::new();
        let skill = create_test_skill("skill1");
        
        registry.register(skill).unwrap();
        assert_eq!(registry.count(), 1);
        assert!(registry.exists("skill1"));
    }
    
    #[test]
    fn test_unregister_skill() {
        let registry = SkillRegistry::new();
        let skill = create_test_skill("skill1");
        
        registry.register(skill).unwrap();
        let removed = registry.unregister("skill1").unwrap();
        
        assert_eq!(removed.name, "skill1");
        assert_eq!(registry.count(), 0);
    }
    
    #[test]
    fn test_get_skill() {
        let registry = SkillRegistry::new();
        let skill = create_test_skill("skill1");
        
        registry.register(skill).unwrap();
        
        let found = registry.get("skill1").unwrap();
        assert_eq!(found.name, "skill1");
    }
    
    #[test]
    fn test_list_by_category() {
        let registry = SkillRegistry::new();
        
        let mut skill1 = create_test_skill("skill1");
        skill1.category = Some("cat1".to_string());
        
        let mut skill2 = create_test_skill("skill2");
        skill2.category = Some("cat1".to_string());
        
        let mut skill3 = create_test_skill("skill3");
        skill3.category = Some("cat2".to_string());
        
        registry.register(skill1).unwrap();
        registry.register(skill2).unwrap();
        registry.register(skill3).unwrap();
        
        let cat1_skills = registry.list_by_category("cat1");
        assert_eq!(cat1_skills.len(), 2);
        
        let cat2_skills = registry.list_by_category("cat2");
        assert_eq!(cat2_skills.len(), 1);
    }
    
    #[test]
    fn test_clear_registry() {
        let registry = SkillRegistry::new();
        
        registry.register(create_test_skill("skill1")).unwrap();
        registry.register(create_test_skill("skill2")).unwrap();
        
        assert_eq!(registry.count(), 2);
        
        registry.clear();
        assert_eq!(registry.count(), 0);
    }
}
