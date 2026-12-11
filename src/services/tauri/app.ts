import { callCommand } from "@/services/tauri/client";
import type { AppInfo, EnvironmentReport, HealthReport } from "@/types/domain";

/** 应用与环境域命令，对应 FD-IC-001 第 3 章 app/environment 命令域 */
export function getHealth(): Promise<HealthReport> {
  return callCommand<HealthReport>("health");
}

export function getAppInfo(): Promise<AppInfo> {
  return callCommand<AppInfo>("get_app_info");
}

export function getEnvironmentReport(): Promise<EnvironmentReport> {
  return callCommand<EnvironmentReport>("get_environment_report");
}
