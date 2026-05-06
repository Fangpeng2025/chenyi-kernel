#!/bin/bash
# 晨翼Agent 阿里云部署脚本

set -e

# 配置
SERVER_IP="8.147.232.175"
SERVER_USER="fangpeng"
SSH_KEY="/home/fangpeng/服务器/阿里云pem"
REMOTE_DIR="/home/fangpeng/chenyi-agent"

echo "=== 晨翼Agent 阿里云部署 ==="

# 1. 构建Docker镜像
echo "步骤1: 构建Docker镜像..."
cd ~/projects/chenyi-kernel
docker build -t chenyi-agent:latest .

# 2. 保存镜像为tar文件
echo "步骤2: 保存Docker镜像..."
docker save chenyi-agent:latest -o chenyi-agent.tar

# 3. 上传到服务器
echo "步骤3: 上传到阿里云服务器..."
scp -i "$SSH_KEY" chenyi-agent.tar ${SERVER_USER}@${SERVER_IP}:/tmp/

# 4. 在服务器上部署
echo "步骤4: 在服务器上部署..."
ssh -i "$SSH_KEY" ${SERVER_USER}@${SERVER_IP} << 'ENDSSH'
# 创建目录
mkdir -p ~/chenyi-agent/data

# 加载Docker镜像
docker load -i /tmp/chenyi-agent.tar

# 停止旧容器
docker stop chenyi-agent 2>/dev/null || true
docker rm chenyi-agent 2>/dev/null || true

# 启动新容器
docker run -d \
  --name chenyi-agent \
  --restart unless-stopped \
  -p 8080:8080 \
  -v ~/chenyi-agent/data:/app/data \
  -e RUST_LOG=info \
  -e JWT_SECRET=chenyi_secret_2026 \
  chenyi-agent:latest

# 清理临时文件
rm /tmp/chenyi-agent.tar

# 等待服务启动
sleep 3

# 健康检查
curl -f http://localhost:8080/health || {
  echo "错误: 服务启动失败"
  docker logs chenyi-agent
  exit 1
}

echo "服务启动成功!"
ENDSSH

# 5. 清理本地临时文件
echo "步骤5: 清理临时文件..."
rm chenyi-agent.tar

echo "=== 部署完成 ==="
echo "服务地址: http://${SERVER_IP}:8080"
echo "健康检查: curl http://${SERVER_IP}:8080/health"