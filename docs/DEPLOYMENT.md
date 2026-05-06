# 晨翼Agent - 完整部署指南

## 项目结构

```
chenyi-agent/
├── chenyi-kernel/          # Rust内核
│   ├── src/                # 源代码（10,096行）
│   ├── Cargo.toml          # Rust配置
│   ├── Dockerfile          # Docker构建
│   └── deploy-aliyun.sh    # 阿里云部署脚本
│
├── chenyi-desktop/         # Electron桌面应用
│   ├── main.js             # 主进程
│   ├── preload.js          # 预加载脚本
│   ├── index.html          # UI界面
│   └── package.json        # Node配置
│
└── docs/                   # 文档
    ├── API_DESIGN.md       # API设计
    ├── COMPLETION_REPORT.md # 完成报告
    └── DEPLOYMENT.md       # 部署指南
```

---

## 一、服务器端部署（阿里云）

### 1.1 前置要求

- 阿里云服务器：8.147.232.175
- Docker已安装
- SSH密钥已配置

### 1.2 部署步骤

```bash
# 1. 进入项目目录
cd ~/projects/chenyi-kernel

# 2. 执行部署脚本
chmod +x deploy-aliyun.sh
./deploy-aliyun.sh

# 3. 验证部署
curl http://8.147.232.175:8080/health
```

### 1.3 Docker管理

```bash
# 查看容器状态
docker ps

# 查看日志
docker logs chenyi-agent

# 重启服务
docker restart chenyi-agent

# 停止服务
docker stop chenyi-agent
```

### 1.4 Nginx配置（可选）

```nginx
server {
    listen 80;
    server_name api.chenyi.com;

    location / {
        proxy_pass http://localhost:8080;
        proxy_set_header Host $host;
        proxy_set_header X-Real-IP $remote_addr;
    }
}
```

---

## 二、本地电脑端部署（Electron）

### 2.1 前置要求

- Node.js v18+
- npm或yarn

### 2.2 安装步骤

```bash
# 1. 进入桌面应用目录
cd ~/projects/chenyi-desktop

# 2. 安装依赖
npm install

# 3. 开发模式运行
npm start

# 4. 构建生产版本
npm run build
```

### 2.3 配置API地址

修改 `preload.js` 中的 `API_URL`：

```javascript
// 本地开发
const API_URL = 'http://localhost:8080/api/v1';

// 生产环境
const API_URL = 'http://8.147.232.175:8080/api/v1';
```

### 2.4 功能特性

- ✅ 会话管理（创建/发送消息）
- ✅ 记忆检索（向量搜索）
- ✅ 工具调用（Echo/Calculator）
- ✅ 技能加载
- ✅ 健康检查
- ✅ 系统托盘集成
- ✅ 实时状态显示

---

## 三、API使用示例

### 3.1 创建会话

```bash
curl -X POST http://localhost:8080/api/v1/session \
  -H "Content-Type: application/json" \
  -d '{"channel":"webchat","sender":"user123"}'
```

### 3.2 发送消息

```bash
curl -X POST http://localhost:8080/api/v1/session/sess_abc123/messages \
  -H "Content-Type: application/json" \
  -d '{"role":"user","content":"你好"}'
```

### 3.3 检索记忆

```bash
curl -X POST http://localhost:8080/api/v1/memory/search \
  -H "Content-Type: application/json" \
  -d '{"query":"Rust性能","mode":"hybrid"}'
```

### 3.4 执行工具

```bash
curl -X POST http://localhost:8080/api/v1/tools/calculator/execute \
  -H "Content-Type: application/json" \
  -d '{"parameters":{"expression":"2+2*3"}}'
```

---

## 四、监控与维护

### 4.1 健康检查

```bash
# API健康检查
curl http://localhost:8080/health

# 就绪检查
curl http://localhost:8080/ready
```

### 4.2 日志查看

```bash
# Docker日志
docker logs -f chenyi-agent

# 系统日志
tail -f /var/log/chenyi-agent.log
```

### 4.3 性能监控

```bash
# 容器资源使用
docker stats chenyi-agent

# API响应时间
curl -w "@curl-format.txt" http://localhost:8080/api/v1/tools
```

---

## 五、故障排查

### 5.1 常见问题

**问题1：容器无法启动**
```bash
# 检查日志
docker logs chenyi-agent

# 检查端口占用
netstat -tulpn | grep 8080
```

**问题2：API连接失败**
```bash
# 检查服务状态
curl http://localhost:8080/health

# 检查防火墙
sudo ufw allow 8080
```

**问题3：Electron无法连接API**
```javascript
// 检查API_URL配置
console.log('API URL:', API_URL);

// 检查CORS设置
// 已在routes.rs中配置CorsLayer
```

---

## 六、下一步计划

### 6.1 功能增强

- [ ] WebSocket实时通信
- [ ] LLM集成（智谱/DeepSeek）
- [ ] 手机APP集成
- [ ] 自动更新机制

### 6.2 性能优化

- [ ] 响应缓存
- [ ] 连接池优化
- [ ] 负载均衡

### 6.3 安全加固

- [ ] JWT认证完善
- [ ] API密钥管理
- [ ] 速率限制

---

*版本: v0.1.0*  
*更新时间: 2026-05-06*