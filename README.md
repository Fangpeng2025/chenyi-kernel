# 晨翼Agent 内核

高性能 AI Agent 内核，使用 Rust 编写。

## 特性

- **任务调度** - 优先级队列、并行执行
- **消息总线** - 发布订阅、多播
- **沙箱隔离** - 进程隔离、资源限制
- **LLM 客户端** - 多模型支持、Function Calling
- **向量引擎** - HNSW 索引、相似度搜索
- **存储引擎** - Key-Value 存储、持久化
- **权限管理** - 角色权限、资源访问控制
- **插件系统** - 动态加载、依赖解析

## 架构

```
┌─────────────────────────────────────┐
│           AgentKernel               │
│  ┌───────────────────────────────┐  │
│  │ TaskScheduler (任务调度)      │  │
│  ├───────────────────────────────┤  │
│  │ MessageBus (消息总线)         │  │
│  ├───────────────────────────────┤  │
│  │ Sandbox (沙箱隔离)            │  │
│  ├───────────────────────────────┤  │
│  │ LLMClient (LLM 客户端)        │  │
│  ├───────────────────────────────┤  │
│  │ VectorEngine (向量引擎)       │  │
│  ├───────────────────────────────┤  │
│  │ StorageEngine (存储引擎)      │  │
│  ├───────────────────────────────┤  │
│  │ PermissionManager (权限管理)  │  │
│  ├───────────────────────────────┤  │
│  │ PluginLoader (插件加载器)     │  │
│  └───────────────────────────────┘  │
└─────────────────────────────────────┘
```

## 构建

```bash
# 安装 Rust
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh

# 构建
cd chenyi-kernel
cargo build --release

# 运行
cargo run --release
```

## 测试

```bash
cargo test
```

## 模块

### TaskScheduler

```rust
let mut scheduler = TaskScheduler::new(SchedulerConfig::default());
let task = Task::new(Priority::High, TaskPayload::LLMRequest(request));
let id = scheduler.submit(task)?;
let result = scheduler.wait_for_result(id)?;
```

### MessageBus

```rust
let bus = MessageBus::new();
bus.subscribe(EventType::TaskCreated, EventHandler::new(|msg| {
    println!("收到消息: {:?}", msg);
}));
bus.publish(EventType::TaskCreated, payload);
```

### LLMClient

```rust
let client = LLMClient::new(LLMConfig::default());
let response = client.chat(ChatRequest {
    messages: vec![Message { role: Role::User, content: "Hello" }],
    model: "MiniMax-M2.7",
    temperature: 0.7,
    max_tokens: 4096,
    tools: vec![],
}).await?;
```

### VectorEngine

```rust
let mut engine = VectorEngine::new(VectorConfig::default());
let id = engine.insert(vec![1.0, 0.0, 0.0])?;
let results = engine.search(vec![1.0, 0.0, 0.0], 10)?;
```

## 跨语言绑定

### Node.js (N-API)

```rust
#[napi]
pub struct AgentKernel { ... }

#[napi]
impl AgentKernel {
    #[napi]
    pub async fn chat(&self, message: String) -> Result<String> { ... }
}
```

### Python (PyO3)

```rust
#[pyclass]
pub struct AgentKernel { ... }

#[pymethods]
impl AgentKernel {
    pub fn chat(&self, message: String) -> PyResult<String> { ... }
}
```

## 性能

- 任务调度: < 1ms
- 消息传递: < 100μs
- 向量搜索: < 10ms (100K 向量)
- 内存占用: < 50MB

## 许可证

MIT