//! 权限管理
//! 
//! 安全的权限控制，支持：
//! - 角色权限
//! - 资源访问控制
//! - 操作审计

use std::collections::{HashMap, HashSet};

/// 权限管理器
pub struct PermissionManager {
    /// 角色定义
    roles: HashMap<String, Role>,
    /// 用户角色映射
    user_roles: HashMap<String, HashSet<String>>,
    /// 资源权限
    resource_permissions: HashMap<String, ResourcePermission>,
}

impl PermissionManager {
    /// 创建新的权限管理器
    pub fn new() -> Self {
        let mut roles = HashMap::new();
        
        // 默认角色
        roles.insert("admin".to_string(), Role {
            name: "admin".to_string(),
            permissions: vec![
                Permission::All,
            ],
        });
        
        roles.insert("user".to_string(), Role {
            name: "user".to_string(),
            permissions: vec![
                Permission::Chat,
                Permission::ReadMemory,
                Permission::WriteMemory,
                Permission::ExecuteTool,
            ],
        });
        
        roles.insert("guest".to_string(), Role {
            name: "guest".to_string(),
            permissions: vec![
                Permission::Chat,
                Permission::ReadMemory,
            ],
        });
        
        Self {
            roles,
            user_roles: HashMap::new(),
            resource_permissions: HashMap::new(),
        }
    }
    
    /// 检查权限
    pub fn check(&self, user_id: &str, permission: &Permission) -> bool {
        // 获取用户角色
        let empty_roles = HashSet::new();
        let roles = self.user_roles.get(user_id).unwrap_or(&empty_roles);
        
        // 检查每个角色的权限
        for role_name in roles {
            if let Some(role) = self.roles.get(role_name) {
                for p in &role.permissions {
                    if p.implies(permission) {
                        return true;
                    }
                }
            }
        }
        
        false
    }
    
    /// 授予角色
    pub fn grant_role(&mut self, user_id: &str, role_name: &str) -> Result<(), PermissionError> {
        if !self.roles.contains_key(role_name) {
            return Err(PermissionError::RoleNotFound(role_name.to_string()));
        }
        
        self.user_roles
            .entry(user_id.to_string())
            .or_insert_with(HashSet::new)
            .insert(role_name.to_string());
        
        Ok(())
    }
    
    /// 撤销角色
    pub fn revoke_role(&mut self, user_id: &str, role_name: &str) {
        if let Some(roles) = self.user_roles.get_mut(user_id) {
            roles.remove(role_name);
        }
    }
    
    /// 创建角色
    pub fn create_role(&mut self, name: &str, permissions: Vec<Permission>) {
        self.roles.insert(name.to_string(), Role {
            name: name.to_string(),
            permissions,
        });
    }
    
    /// 设置资源权限
    pub fn set_resource_permission(&mut self, resource: &str, permission: ResourcePermission) {
        self.resource_permissions.insert(resource.to_string(), permission);
    }
    
    /// 检查资源访问
    pub fn check_resource_access(&self, user_id: &str, resource: &str, _action: ResourceAction) -> bool {
        // 检查资源权限
        if let Some(perm) = self.resource_permissions.get(resource) {
            // 检查用户是否在允许列表
            if perm.allowed_users.contains(user_id) {
                return true;
            }
            
            // 检查角色
            let empty_roles = HashSet::new();
            let roles = self.user_roles.get(user_id).unwrap_or(&empty_roles);
            for role_name in roles {
                if perm.allowed_roles.contains(role_name) {
                    return true;
                }
            }
            
            return false;
        }
        
        // 默认允许
        true
    }
}

impl Default for PermissionManager {
    fn default() -> Self {
        Self::new()
    }
}

/// 角色
#[derive(Debug, Clone)]
pub struct Role {
    pub name: String,
    pub permissions: Vec<Permission>,
}

/// 权限
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Permission {
    /// 所有权限
    All,
    /// 聊天
    Chat,
    /// 读取记忆
    ReadMemory,
    /// 写入记忆
    WriteMemory,
    /// 执行工具
    ExecuteTool,
    /// 管理用户
    ManageUsers,
    /// 管理角色
    ManageRoles,
    /// 管理插件
    ManagePlugins,
}

impl Permission {
    /// 检查是否包含另一个权限
    fn implies(&self, other: &Permission) -> bool {
        match self {
            Permission::All => true,
            _ => self == other,
        }
    }
}

/// 资源权限
#[derive(Debug, Clone)]
pub struct ResourcePermission {
    pub allowed_users: HashSet<String>,
    pub allowed_roles: HashSet<String>,
}

/// 资源操作
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResourceAction {
    Read,
    Write,
    Execute,
    Delete,
}

/// 权限错误
#[derive(Debug, thiserror::Error)]
pub enum PermissionError {
    #[error("Role not found: {0}")]
    RoleNotFound(String),
    #[error("Permission denied")]
    PermissionDenied,
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_grant_role() {
        let mut pm = PermissionManager::new();
        pm.grant_role("user1", "admin").unwrap();
        
        assert!(pm.check("user1", &Permission::Chat));
        assert!(pm.check("user1", &Permission::ManageUsers));
    }
    
    #[test]
    fn test_revoke_role() {
        let mut pm = PermissionManager::new();
        pm.grant_role("user1", "admin").unwrap();
        pm.revoke_role("user1", "admin");
        
        assert!(!pm.check("user1", &Permission::ManageUsers));
    }
}
