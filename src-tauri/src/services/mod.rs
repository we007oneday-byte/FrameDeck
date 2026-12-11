//! 服务层：用例编排、事务与策略。可依赖 domain trait，不直接依赖 Tauri 窗口。

pub mod engine;
pub mod environment;
pub mod logs;
pub mod models;
pub mod settings;
pub mod setup;
