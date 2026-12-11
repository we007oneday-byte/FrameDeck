//! 外部系统适配层：实现 domain 声明的端口。
//! 所有外部命令通过结构化参数调用，禁止 shell 拼接（FD-BE-001 4.2）。

pub mod common;
pub mod database;
pub mod hardware;
pub mod media;
pub mod tela;
pub mod webview2;
