//! 稳定错误码与统一错误结构。
//!
//! 依据 FD-IC-001 第 6 章：前端只消费 `code` 做分支，`message` 面向用户，
//! `detail` 仅用于诊断折叠区，禁止把 Rust debug 字符串直接透出。

pub mod app_error;

pub use app_error::{AppError, ErrorAction, ErrorCode};
