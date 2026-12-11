use serde::{Deserialize, Serialize};

/// 应用静态信息 DTO（FD-IC-001 第 3 章 app 域）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppInfo {
    pub name: String,
    pub display_name: String,
    pub version: String,
    pub identifier: String,
    pub target_os: String,
    pub target_arch: String,
    pub build_profile: String,
    pub schema_version: u32,
}

impl AppInfo {
    pub fn current(schema_version: u32) -> Self {
        Self {
            name: "framedeck".to_string(),
            display_name: "FrameDeck 帧导台".to_string(),
            version: env!("CARGO_PKG_VERSION").to_string(),
            identifier: "com.framedeck.desktop".to_string(),
            target_os: std::env::consts::OS.to_string(),
            target_arch: std::env::consts::ARCH.to_string(),
            build_profile: if cfg!(debug_assertions) {
                "debug".to_string()
            } else {
                "release".to_string()
            },
            schema_version,
        }
    }
}
