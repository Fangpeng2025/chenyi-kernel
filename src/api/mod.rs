//! API层
//! 
//! 提供RESTful API和WebSocket接口

pub mod handlers;
pub mod routes;
pub mod auth;
pub mod error;
pub mod dto;

pub use error::{ApiError, ApiResult};
