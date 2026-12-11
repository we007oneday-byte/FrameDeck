import { describe, expect, it, vi, beforeEach } from "vitest";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
}));

import { invoke } from "@tauri-apps/api/core";
import { callCommand, IpcError, isTauriRuntime } from "@/services/tauri/client";

const mockedInvoke = vi.mocked(
  invoke as unknown as (cmd: string, args?: unknown) => Promise<unknown>,
);

function enterTauriRuntime(): void {
  (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__ = {};
}

function leaveTauriRuntime(): void {
  delete (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__;
}

describe("callCommand", () => {
  beforeEach(() => {
    mockedInvoke.mockReset();
    leaveTauriRuntime();
  });

  it("非 Tauri 环境下直接报错，不伪造后端数据", async () => {
    expect(isTauriRuntime()).toBe(false);
    await expect(callCommand("health")).rejects.toBeInstanceOf(IpcError);
    expect(mockedInvoke).not.toHaveBeenCalled();
  });

  it("成功信封解包为 data", async () => {
    enterTauriRuntime();
    mockedInvoke.mockResolvedValue({
      ok: true,
      data: { status: "ok" },
      request_id: "req-1",
      schema_version: 1,
    });

    await expect(callCommand<{ status: string }>("health")).resolves.toEqual({ status: "ok" });
    expect(mockedInvoke).toHaveBeenCalledWith(
      "health",
      expect.objectContaining({ requestId: expect.any(String) }),
    );
  });

  it("失败信封转为 IpcError 并保留错误码", async () => {
    enterTauriRuntime();
    mockedInvoke.mockResolvedValue({
      ok: false,
      error: {
        code: "ENGINE_NOT_FOUND",
        message: "未检测到 Tela。",
        retryable: false,
      },
      request_id: "req-2",
      schema_version: 1,
    });

    await expect(callCommand("health")).rejects.toMatchObject({
      code: "ENGINE_NOT_FOUND",
      message: "未检测到 Tela。",
    });
  });

  it("契约版本不一致时阻断，避免误读字段", async () => {
    enterTauriRuntime();
    mockedInvoke.mockResolvedValue({
      ok: true,
      data: {},
      request_id: "req-3",
      schema_version: 99,
    });

    await expect(callCommand("health")).rejects.toMatchObject({ code: "APP_INTERNAL" });
  });

  it("后端抛异常时归一为可重试错误", async () => {
    enterTauriRuntime();
    mockedInvoke.mockRejectedValue(new Error("ipc broken"));

    await expect(callCommand("health")).rejects.toMatchObject({
      code: "APP_INTERNAL",
      retryable: true,
    });
  });
});
