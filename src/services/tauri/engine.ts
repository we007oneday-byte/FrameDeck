import { callCommand } from "@/services/tauri/client";
import type { EngineBinarySelection, EngineDiscoveryResult } from "@/types/domain";

/** 引擎域命令（FD-IC-001 3 engine 命令域） */
export function discoverEngine(): Promise<EngineDiscoveryResult> {
  return callCommand<EngineDiscoveryResult>("discover_engine");
}

/**
 * 打开系统原生文件选择框，由 Rust 侧完成选择与校验。
 * 用户取消时返回 null，不是错误。
 */
export function pickEngineBinary(): Promise<EngineBinarySelection | null> {
  return callCommand<EngineBinarySelection | null>("pick_engine_binary");
}
