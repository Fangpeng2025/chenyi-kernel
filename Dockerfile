# 晨翼Agent Dockerfile
# 多阶段构建优化镜像大小

# 阶段1: 构建阶段
FROM rust:1.75 as builder

WORKDIR /app

# 复制源代码
COPY Cargo.toml Cargo.lock ./
COPY src ./src

# 安装依赖并构建
RUN cargo build --release

# 阶段2: 运行阶段
FROM debian:bookworm-slim

WORKDIR /app

# 从构建阶段复制可执行文件
COPY --from=builder /app/target/release/chenyi-kernel /app/chenyi-kernel

# 创建数据目录
RUN mkdir -p /app/data

# 设置环境变量
ENV RUST_LOG=info
ENV JWT_SECRET=your_secret_key_here

# 暴露端口
EXPOSE 8080

# 健康检查
HEALTHCHECK --interval=30s --timeout=3s --start-period=5s --retries=3 \
  CMD curl -f http://localhost:8080/health || exit 1

# 启动服务
CMD ["/app/chenyi-kernel"]