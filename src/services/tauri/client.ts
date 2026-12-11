import { invoke } from "@tauri-apps/api/core";
import type { AppErrorCode, AppErrorPayload, Result } from "@/types/ipc";
import { IPC_SCHEMA_VERSION } from "@/types/ipc";

/** 前端侧统一异常：组件只处理这个类型，不接触 Rust debug 字符串 */
export class IpcError extends Error {
  readonly code: AppErrorCode;
  readonly detail?: string;
  readonly retryable: boolean;
  readonly action?: AppErrorPayload["action"];
  readonly requestId?: string;

  constructor(payload: AppErrorPayload, requestId?: string) {
    super(payload.message);
    this.name = "IpcError";
    this.code = payload.code;
    this.detail = payload.detail;
    this.retryable = payload.retryable;
    this.action = payload.action;
    this.requestId = requestId;
  }
}

/** 是否运行在 Tauri 容器内：浏览器直开 vite 时应显示明确的开发提示，而不是伪造数据 */
export function isTauriRuntime(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

export function newRequestId(): string {
  if (typeof crypto !== "undefined" && typeof crypto.randomUUID === "function") {
    return crypto.randomUUID();
  }
  return `req-${Date.now()}-${Math.random().toString(16).slice(2)}`;
}

function toIpcError(error: unknown, requestId: string): IpcError {
  if (error instanceof IpcError) return error;
  const text = error instanceof Error ? error.message : String(error);
  return new IpcError(
    {
      code: "APP_INTERNAL",
      message: "后端命令调用失败，请查看日志后重试。",
      detail: text,
      retryable: true,
      action: "view_logs",
    },
    requestId,
  );
}

/**
 * 唯一 IPC 出口。组件不得直接 import invoke。
 * 统一完成：request_id 注入、信封解包、错误归一。
 */
export async function callCommand<T>(
  command: string,
  payload: Record<string, unknown> = {},
): Promise<T> {
  const requestId = newRequestId();

  if (!isTauriRuntime()) {
    throw new IpcError(
      {
        code: "APP_INTERNAL",
        message:
          "当前不在 FrameDeck 桌面容器中运行，无法调用本地能力。请使用 pnpm tauri dev 启动。",
        retryable: false,
      },
      requestId,
    );
  }

  let raw: Result<T> | undefined;
  try {
    raw = await invoke<Result<T>>(command, { ...payload, requestId });
  } catch (error) {
    throw toIpcError(error, requestId);
  }

  if (!raw || typeof raw !== "object" || typeof raw.ok !== "boolean") {
    throw new IpcError(
      {
        code: "APP_INTERNAL",
        message: "后端返回了无法解析的响应。",
        detail: JSON.stringify(raw),
        retryable: false,
        action: "view_logs",
      },
      requestId,
    );
  }

  if (!raw.ok) {
    throw new IpcError(raw.error, raw.request_id ?? requestId);
  }

  if (raw.schema_version !== IPC_SCHEMA_VERSION) {
    throw new IpcError(
      {
        code: "APP_INTERNAL",
        message: `前后端契约版本不一致（后端 ${raw.schema_version}，前端 ${IPC_SCHEMA_VERSION}）。请重新构建应用。`,
        retryable: false,
      },
      requestId,
    );
  }

  return raw.data;
}
