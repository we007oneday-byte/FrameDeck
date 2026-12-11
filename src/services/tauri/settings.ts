import { callCommand } from "@/services/tauri/client";
import type { AppSettings } from "@/types/domain";

/** 设置域命令（FD-IC-001 3 settings 命令域） */
export function getAppSettings(): Promise<AppSettings> {
  return callCommand<AppSettings>("get_app_settings");
}

/**
 * 保存或清除引擎路径。
 * 传 null 表示清除配置；校验全部在 Rust 侧完成。
 */
export function setEnginePath(path: string | null): Promise<AppSettings> {
  return callCommand<AppSettings>("set_engine_path", { path });
}
