# 晨翼Agent API设计文档

## 一、API架构概览

### 1.1 技术栈

- **Web框架**: Axum (Rust异步Web框架)
- **序列化**: serde + serde_json
- **认证**: JWT (jsonwebtoken crate)
- **实时通信**: WebSocket (axum::extract::ws)
- **API文档**: utoipa (OpenAPI规范)

### 1.2 API类型

```
┌─────────────────────────────────────┐
│         晨翼Agent API层             │
├─────────────────────────────────────┤
│  RESTful API  │  WebSocket  │ gRPC  │
│  (同步操作)   │  (实时流)   │(高性能)│
└─────────────────────────────────────┘
```

---

## 二、RESTful API设计

### 2.1 基础路由

```
/api/v1/
├── /session      # 会话管理
├── /memory       # 记忆检索
├── /tools        # 工具调用
├── /skills       # 技能管理
├── /tasks        # 任务调度
└── /health       # 健康检查
```

### 2.2 会话管理API

#### 创建会话
```http
POST /api/v1/session
Content-Type: application/json

{
  "channel": "webchat",
  "sender": "user123",
  "config": {
    "max_tokens": 128000,
    "compression_threshold": 0.9
  }
}

Response 200:
{
  "session_id": "sess_abc123",
  "key": "webchat:user123",
  "created_at": "2026-05-06T14:00:00Z"
}
```

#### 发送消息
```http
POST /api/v1/session/{session_id}/messages
Content-Type: application/json

{
  "role": "user",
  "content": "你好，请帮我分析这段代码"
}

Response 200:
{
  "message_id": "msg_xyz789",
  "response": {
    "role": "assistant",
    "content": "好的，我来帮你分析...",
    "timestamp": "2026-05-06T14:01:00Z"
  },
  "token_usage": {
    "prompt": 15,
    "completion": 120,
    "total": 135
  }
}
```

#### 获取会话历史
```http
GET /api/v1/session/{session_id}/messages?limit=50&offset=0

Response 200:
{
  "messages": [
    {
      "id": "msg_001",
      "role": "user",
      "content": "你好",
      "timestamp": "2026-05-06T14:00:00Z"
    },
    {
      "id": "msg_002",
      "role": "assistant",
      "content": "你好！有什么可以帮你的？",
      "timestamp": "2026-05-06T14:00:05Z"
    }
  ],
  "total": 2,
  "has_more": false
}
```

#### 压缩会话
```http
POST /api/v1/session/{session_id}/compact

Response 200:
{
  "compacted": true,
  "summary": "用户询问了代码分析相关的问题...",
  "messages_removed": 10,
  "tokens_saved": 2500
}
```

---

## 三、记忆检索API

### 3.1 存储记忆
```http
POST /api/v1/memory
Content-Type: application/json

{
  "content": "晨翼Agent使用Rust开发，性能优异",
  "metadata": {
    "source": "docs",
    "tags": ["rust", "performance"]
  }
}

Response 200:
{
  "memory_id": "mem_abc123",
  "embedding_generated": true,
  "indexed": true
}
```

### 3.2 检索记忆
```http
POST /api/v1/memory/search
Content-Type: application/json

{
  "query": "Rust性能优化",
  "mode": "hybrid",  // vector | keyword | hybrid
  "limit": 10,
  "threshold": 0.7
}

Response 200:
{
  "results": [
    {
      "memory_id": "mem_abc123",
      "content": "晨翼Agent使用Rust开发，性能优异",
      "score": 0.95,
      "metadata": {
        "source": "docs",
        "tags": ["rust", "performance"]
      }
    }
  ],
  "total": 1,
  "search_time_ms": 12
}
```

---

## 四、工具调用API

### 4.1 列出工具
```http
GET /api/v1/tools

Response 200:
{
  "tools": [
    {
      "name": "echo",
      "description": "回显输入内容",
      "parameters": {
        "type": "object",
        "properties": {
          "message": {
            "type": "string",
            "description": "要回显的消息"
          }
        }
      }
    },
    {
      "name": "calculator",
      "description": "计算数学表达式",
      "parameters": {
        "type": "object",
        "properties": {
          "expression": {
            "type": "string",
            "description": "数学表达式"
          }
        }
      }
    }
  ]
}
```

### 4.2 执行工具
```http
POST /api/v1/tools/{tool_name}/execute
Content-Type: application/json

{
  "parameters": {
    "expression": "2 + 2 * 3"
  }
}

Response 200:
{
  "result": 8,
  "execution_time_ms": 2,
  "status": "success"
}
```

---

## 五、技能管理API

### 5.1 列出技能
```http
GET /api/v1/skills

Response 200:
{
  "skills": [
    {
      "name": "code-review",
      "version": "1.0.0",
      "description": "代码审查技能",
      "enabled": true
    }
  ]
}
```

### 5.2 加载技能
```http
POST /api/v1/skills/{skill_name}/load

Response 200:
{
  "loaded": true,
  "skill": {
    "name": "code-review",
    "version": "1.0.0"
  }
}
```

---

## 六、WebSocket实时通信

### 6.1 连接端点
```
ws://localhost:8080/api/v1/ws?token=jwt_token
```

### 6.2 消息格式

#### 客户端发送
```json
{
  "type": "chat",
  "payload": {
    "content": "你好"
  }
}
```

#### 服务端响应（流式）
```json
{
  "type": "stream_start",
  "payload": {
    "message_id": "msg_123"
  }
}

{
  "type": "stream_chunk",
  "payload": {
    "delta": "你好"
  }
}

{
  "type": "stream_chunk",
  "payload": {
    "delta": "！"
  }
}

{
  "type": "stream_end",
  "payload": {
    "message_id": "msg_123",
    "token_usage": {
      "total": 10
    }
  }
}
```

### 6.3 事件推送
```json
{
  "type": "event",
  "event": "task_completed",
  "payload": {
    "task_id": "task_456",
    "result": "success"
  }
}
```

---

## 七、认证授权

### 7.1 JWT Token结构
```json
{
  "sub": "user123",
  "exp": 1715040000,
  "iat": 1714953600,
  "role": "user",
  "permissions": ["session:read", "session:write", "memory:read"]
}
```

### 7.2 认证流程
```
1. 客户端登录 -> 获取JWT Token
2. 请求携带 Authorization: Bearer <token>
3. 服务端验证Token -> 解析用户信息
4. 权限检查 -> 允许/拒绝访问
```

### 7.3 API密钥认证
```http
X-API-Key: sk_live_abc123...
```

---

## 八、错误处理

### 8.1 错误响应格式
```json
{
  "error": {
    "code": "SESSION_NOT_FOUND",
    "message": "会话不存在",
    "details": {
      "session_id": "sess_abc123"
    }
  }
}
```

### 8.2 错误码定义
```
1000-1999: 客户端错误
  1001: INVALID_REQUEST
  1002: UNAUTHORIZED
  1003: SESSION_NOT_FOUND
  1004: TOOL_NOT_FOUND
  
2000-2999: 服务端错误
  2001: INTERNAL_ERROR
  2002: DATABASE_ERROR
  2003: LLM_ERROR
```

---

## 九、性能优化

### 9.1 响应缓存
```
GET /api/v1/tools -> Cache-Control: public, max-age=3600
```

### 9.2 分页限制
```
最大每页: 100条
默认每页: 20条
```

### 9.3 速率限制
```
普通用户: 100 req/min
VIP用户: 1000 req/min
```

---

## 十、部署配置

### 10.1 服务配置
```yaml
server:
  host: 0.0.0.0
  port: 8080
  workers: 4
  
auth:
  jwt_secret: ${JWT_SECRET}
  api_keys: ${API_KEYS}
  
database:
  url: sqlite://data/chenyi.db
  pool_size: 5
  
logging:
  level: info
  format: json
```

### 10.2 Docker部署
```bash
docker run -d \
  -p 8080:8080 \
  -v /data/chenyi:/app/data \
  -e JWT_SECRET=your_secret \
  chenyi/agent:latest
```

---

*版本: v1.0.0*  
*更新时间: 2026-05-06*
