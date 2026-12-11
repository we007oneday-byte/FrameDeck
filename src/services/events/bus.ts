import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type { InstallProgress, ModelInstallState, TaskStatus } from "@/types/domain";

/**
 * 事件统一入口：所有 domain:action 事件在此登记类型与生命周期，
 * 组件只能通过 subscribe/subscribeOnce 订阅，避免重复订阅与泄漏。
 * 依据：FD-IC-001 第 4 章、FD-FE-001 9.2
 */

export interface TaskUpdatedPayload {
  task_id: string;
  status: TaskStatus;
  stage?: string;
  /** 引擎未提供可靠进度时必须省略，禁止填估算值 */
  progress?: number;
  elapsed_ms: number;
}

export interface EngineStatusPayload {
  engine_id: string;
  status: "discovered" | "starting" | "ready" | "stopped" | "error";
  version?: string;
  message?: string;
}

/** 模型安装进度载荷（Rust `ModelStatusPayload`） */
export interface ModelStatusPayload {
  job_id: string;
  state: ModelInstallState;
  label: string;
  files_done: number;
  files_total: number;
  downloaded_bytes: number;
  total_bytes?: number;
  current_file?: string;
  message?: string;
}

export interface AppEventMap {
  "task:updated": TaskUpdatedPayload;
  "task:failed": { task_id: string; error_code: string; message: string; log_ref?: string };
  "engine:status": EngineStatusPayload;
  /** 模型安装进度：字节数来自磁盘真实写入量，不是估算 */
  "model:status": ModelStatusPayload;
  /** Tela 部署进度：百分比来自真实下载字节 / 官方资产大小 */
  "setup:install": InstallProgress;
  "project:changed": { project_id: string; revision: number; change_type: string };
}

type Handler<K extends keyof AppEventMap> = (payload: AppEventMap[K]) => void;

const active = new Map<string, UnlistenFn>();

/** 订阅事件，返回取消函数；同名事件多次调用互不影响 */
export async function subscribe<K extends keyof AppEventMap>(
  event: K,
  handler: Handler<K>,
): Promise<UnlistenFn> {
  const key = `${event}:${Math.random().toString(16).slice(2)}`;
  const unlisten = await listen<AppEventMap[K]>(event, (e) => handler(e.payload));
  active.set(key, unlisten);

  return () => {
    const fn = active.get(key);
    if (fn) {
      fn();
      active.delete(key);
    }
  };
}

/** 组件卸载或项目关闭时统一回收，防止热更新叠加订阅 */
export function releaseAll(): void {
  for (const fn of active.values()) fn();
  active.clear();
}

export function activeSubscriptionCount(): number {
  return active.size;
}
