//! 插件加载器
//! 
//! 动态插件管理，支持：
//! - 插件注册
//! - 生命周期管理
//! - 依赖解析

use std::collections::HashMap;

/// 插件加载器
pub struct PluginLoader {
    /// 已加载的插件
    plugins: HashMap<String, Plugin>,
    /// 插件状态
    states: HashMap<String, PluginState>,
}

impl PluginLoader {
    /// 创建新的插件加载器
    pub fn new() -> Self {
        Self {
            plugins: HashMap::new(),
            states: HashMap::new(),
        }
    }
    
    /// 注册插件
    pub fn register(&mut self, plugin: Plugin) -> Result<(), PluginError> {
        let name = plugin.name.clone();
        
        // 检查依赖
        for dep in &plugin.dependencies {
            if !self.plugins.contains_key(dep) {
                return Err(PluginError::DependencyNotFound {
                    plugin: name,
                    dependency: dep.clone(),
                });
            }
        }
        
        self.plugins.insert(name.clone(), plugin);
        self.states.insert(name, PluginState::Registered);
        
        Ok(())
    }
    
    /// 加载插件
    pub fn load(&mut self, name: &str) -> Result<(), PluginError> {
        let plugin = self.plugins.get(name)
            .ok_or_else(|| PluginError::PluginNotFound(name.to_string()))?
            .clone();
        
        // 检查依赖是否已加载
        for dep in &plugin.dependencies {
            let dep_state = self.states.get(dep).copied().unwrap_or(PluginState::Unregistered);
            if dep_state != PluginState::Loaded {
                return Err(PluginError::DependencyNotLoaded {
                    plugin: name.to_string(),
                    dependency: dep.clone(),
                });
            }
        }
        
        // 调用初始化函数
        if let Some(init) = &plugin.on_init {
            init(&plugin)?;
        }
        
        self.states.insert(name.to_string(), PluginState::Loaded);
        
        Ok(())
    }
    
    /// 卸载插件
    pub fn unload(&mut self, name: &str) -> Result<(), PluginError> {
        let plugin = self.plugins.get(name)
            .ok_or_else(|| PluginError::PluginNotFound(name.to_string()))?
            .clone();
        
        // 检查是否有其他插件依赖此插件
        for (plugin_name, p) in &self.plugins {
            if p.dependencies.contains(&name.to_string()) {
                let state = self.states.get(plugin_name).copied().unwrap_or(PluginState::Unregistered);
                if state == PluginState::Loaded {
                    return Err(PluginError::DependencyRequired {
                        plugin: plugin_name.clone(),
                        dependency: name.to_string(),
                    });
                }
            }
        }
        
        // 调用清理函数
        if let Some(cleanup) = &plugin.on_cleanup {
            cleanup(&plugin)?;
        }
        
        self.states.insert(name.to_string(), PluginState::Unloaded);
        
        Ok(())
    }
    
    /// 获取插件
    pub fn get(&self, name: &str) -> Option<&Plugin> {
        self.plugins.get(name)
    }
    
    /// 列出所有插件
    pub fn list(&self) -> Vec<&Plugin> {
        self.plugins.values().collect()
    }
    
    /// 获取插件状态
    pub fn get_state(&self, name: &str) -> Option<PluginState> {
        self.states.get(name).copied()
    }
}

impl Default for PluginLoader {
    fn default() -> Self {
        Self::new()
    }
}

/// 插件
#[derive(Debug, Clone)]
pub struct Plugin {
    /// 插件名称
    pub name: String,
    /// 插件版本
    pub version: String,
    /// 插件描述
    pub description: String,
    /// 依赖
    pub dependencies: Vec<String>,
    /// 提供的工具
    pub tools: Vec<String>,
    /// 提供的 Skills
    pub skills: Vec<String>,
    /// 初始化函数
    pub on_init: Option<PluginHook>,
    /// 清理函数
    pub on_cleanup: Option<PluginHook>,
}

/// 插件钩子
pub type PluginHook = fn(&Plugin) -> Result<(), PluginError>;

/// 插件状态
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PluginState {
    /// 未注册
    Unregistered,
    /// 已注册
    Registered,
    /// 已加载
    Loaded,
    /// 已卸载
    Unloaded,
    /// 错误
    Error,
}

/// 插件错误
#[derive(Debug, thiserror::Error)]
pub enum PluginError {
    #[error("Plugin not found: {0}")]
    PluginNotFound(String),
    #[error("Dependency not found: plugin {plugin} requires {dependency}")]
    DependencyNotFound { plugin: String, dependency: String },
    #[error("Dependency not loaded: plugin {plugin} requires {dependency}")]
    DependencyNotLoaded { plugin: String, dependency: String },
    #[error("Dependency required: plugin {plugin} requires {dependency}")]
    DependencyRequired { plugin: String, dependency: String },
    #[error("Plugin initialization failed: {0}")]
    InitializationFailed(String),
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_register_plugin() {
        let mut loader = PluginLoader::new();
        let plugin = Plugin {
            name: "test".to_string(),
            version: "1.0.0".to_string(),
            description: "Test plugin".to_string(),
            dependencies: vec![],
            tools: vec![],
            skills: vec![],
            on_init: None,
            on_cleanup: None,
        };
        
        assert!(loader.register(plugin).is_ok());
        assert!(loader.get("test").is_some());
    }
    
    #[test]
    fn test_load_plugin() {
        let mut loader = PluginLoader::new();
        let plugin = Plugin {
            name: "test".to_string(),
            version: "1.0.0".to_string(),
            description: "Test plugin".to_string(),
            dependencies: vec![],
            tools: vec![],
            skills: vec![],
            on_init: None,
            on_cleanup: None,
        };
        
        loader.register(plugin).unwrap();
        assert!(loader.load("test").is_ok());
        assert_eq!(loader.get_state("test"), Some(PluginState::Loaded));
    }
}
