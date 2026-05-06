#!/bin/bash
# 晨翼Agent 部署脚本

set -e

echo "=== 晨翼Agent 部署脚本 ==="

# 检查Docker是否安装
if ! command -v docker &> /dev/null; then
    echo "错误: Docker未安装"
    exit 1
fi

# 检查docker-compose是否安装
if ! command -v docker-compose &> /dev/null; then
    echo "错误: docker-compose未安装"
    exit 1
fi

# 设置环境变量
if [ -z "$JWT_SECRET" ]; then
    echo "警告: JWT_SECRET未设置，使用默认值"
    export JWT_SECRET="chenyi_default_secret_2026"
fi

# 构建镜像
echo "构建Docker镜像..."
docker-compose build

# 启动服务
echo "启动服务..."
docker-compose up -d

# 等待服务启动
echo "等待服务启动..."
sleep 5

# 检查服务状态
echo "检查服务状态..."
docker-compose ps

# 健康检查
echo "执行健康检查..."
curl -f http://localhost:8080/health || {
    echo "错误: 服务健康检查失败"
    docker-compose logs
    exit 1
}

echo "=== 部署成功 ==="
echo "API服务地址: http://localhost:8080"
echo "健康检查: http://localhost:8080/health"
echo "工具列表: http://localhost:8080/api/v1/tools"