//! JWT认证模块

use jsonwebtoken::{decode, encode, DecodingKey, EncodingKey, Header, Validation};
use serde::{Deserialize, Serialize};

/// JWT Claims
#[derive(Debug, Serialize, Deserialize)]
pub struct Claims {
    pub sub: String,        // 用户ID
    pub exp: usize,         // 过期时间
    pub iat: usize,         // 签发时间
    pub role: String,       // 角色
    pub permissions: Vec<String>,  // 权限列表
}

/// 认证配置
pub struct AuthConfig {
    pub jwt_secret: String,
    pub expire_hours: usize,
}

impl AuthConfig {
    pub fn new(jwt_secret: String) -> Self {
        Self {
            jwt_secret,
            expire_hours: 24,
        }
    }
    
    /// 生成JWT Token
    pub fn generate_token(&self, user_id: &str, role: &str, permissions: Vec<String>) -> Result<String, String> {
        let now = chrono::Utc::now().timestamp() as usize;
        let exp = now + self.expire_hours * 3600;
        
        let claims = Claims {
            sub: user_id.to_string(),
            exp,
            iat: now,
            role: role.to_string(),
            permissions,
        };
        
        encode(
            &Header::default(),
            &claims,
            &EncodingKey::from_secret(self.jwt_secret.as_bytes()),
        ).map_err(|e| format!("生成Token失败: {}", e))
    }
    
    /// 验证JWT Token
    pub fn verify_token(&self, token: &str) -> Result<Claims, String> {
        decode::<Claims>(
            token,
            &DecodingKey::from_secret(self.jwt_secret.as_bytes()),
            &Validation::default(),
        )
        .map(|data| data.claims)
        .map_err(|e| format!("Token验证失败: {}", e))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_generate_and_verify_token() {
        let config = AuthConfig::new("test_secret_key".to_string());
        
        let token = config.generate_token(
            "user123",
            "user",
            vec!["session:read".to_string(), "session:write".to_string()]
        ).unwrap();
        
        let claims = config.verify_token(&token).unwrap();
        
        assert_eq!(claims.sub, "user123");
        assert_eq!(claims.role, "user");
        assert_eq!(claims.permissions.len(), 2);
    }
}
