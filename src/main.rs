//! 晨翼Agent 内核 - 服务入口

use axum::Router;
use std::net::SocketAddr;

mod api;

#[tokio::main]
async fn main() {
    // 初始化日志
    tracing_subscriber::fmt::init();

    println!("晨翼Agent 内核 v0.1.0 启动中...");

    // 创建API路由
    let app = api::routes::create_routes();

    // 绑定地址
    let addr = SocketAddr::from(([0, 0, 0, 0], 8080));
    println!("API服务监听: {}", addr);

    // 启动服务
    let listener = tokio::net::TcpListener::bind(addr).await.unwrap();
    axum::serve(listener, app).await.unwrap();
}