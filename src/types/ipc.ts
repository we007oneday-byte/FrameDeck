/**
 * IPC 通用契约 —— 与 FD-IC-001《前后端接口与数据契约》V1.1 第 2 章保持一致
 */

/** 契约版本：任何破坏性字段变更都必须提升该值并同步 Rust 侧常量 */
export const IPC_SCHEMA_VERSION = 1;

/** 统一错误动作提示，前端按此决定给用户的恢复入口 */
export type AppErrorAction =
  "open_settings" | "open_engine_settings" | "view_logs" | "retry" | "relocate_path";

export interface AppErrorPayload {
  /** 稳定机器可读错误码，见 AppErrorCode */
  code: AppErrorCode;
  /** 面向用户的中文说明 */
  message: string;
  /** 技术细节，仅用于诊断折叠区 */
  detail?: string;
  retryable: boolean;
  action?: AppErrorAction;
}

/** FD-IC-001 第 6 章统一错误码 */
export type AppErrorCode =
  | "APP_INVALID_ARGUMENT"
  | "APP_PERMISSION_DENIED"
  | "APP_PATH_OUTSIDE_SCOPE"
  | "ENGINE_NOT_FOUND"
  | "ENGINE_VERSION_UNSUPPORTED"
  | "ENGINE_CAPABILITY_MISSING"
  | "ENGINE_START_FAILED"
  | "ENGINE_PROCESS_CRASHED"
  | "RESOURCE_INSUFFICIENT"
  | "MODEL_MISSING"
  | "MODEL_CORRUPT"
  | "WORKFLOW_INVALID"
  | "WORKFLOW_NODE_UNSUPPORTED"
  | "TASK_CANCEL_TIMEOUT"
  | "MEDIA_EXPORT_FAILED"
  | "STORAGE_DISK_FULL"
  | "DB_MIGRATION_FAILED"
  | "APP_INTERNAL";

/** 后端统一返回信封 */
export type Result<T> =
  | {
      ok: true;
      data: T;
      request_id: string;
      schema_version: number;
    }
  | {
      ok: false;
      error: AppErrorPayload;
      request_id: string;
      schema_version: number;
    };
