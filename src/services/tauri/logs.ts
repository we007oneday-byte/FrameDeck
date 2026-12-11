import { callCommand } from "@/services/tauri/client";
import type { LogFileInfo, LogTail } from "@/types/domain";

/** 日志与诊断命令（FD-IC-001 3 diagnostics 命令域，BE-WP12 起步） */
export function readRecentLogs(lines = 400): Promise<LogTail> {
  return callCommand<LogTail>("read_recent_logs", { lines });
}

export function listLogFiles(): Promise<LogFileInfo[]> {
  return callCommand<LogFileInfo[]>("list_log_files");
}
