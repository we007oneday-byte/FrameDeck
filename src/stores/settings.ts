import { defineStore } from "pinia";
import { computed, ref } from "vue";
import { pickEngineBinary } from "@/services/tauri/engine";
import { getAppSettings, setEnginePath } from "@/services/tauri/settings";
import { IpcError } from "@/services/tauri/client";
import type { AppSettings } from "@/types/domain";

/**
 * 应用设置（当前仅引擎路径与数据库位置）。
 * 写操作全部由 Rust 侧校验后落库，前端只做乐观刷新。
 */
export const useSettingsStore = defineStore("settings", () => {
  const settings = ref<AppSettings | null>(null);
  const loading = ref(false);
  const saving = ref(false);
  const lastError = ref<string | null>(null);

  const enginePath = computed(() => settings.value?.engine_tela_path ?? null);
  const databasePath = computed(() => settings.value?.database_path ?? "");

  function toMessage(error: unknown, fallback: string): string {
    if (error instanceof IpcError) return error.message;
    return fallback;
  }

  async function load(): Promise<void> {
    loading.value = true;
    lastError.value = null;
    try {
      settings.value = await getAppSettings();
    } catch (error) {
      lastError.value = toMessage(error, "读取设置失败，请查看日志后重试。");
    } finally {
      loading.value = false;
    }
  }

  /** 保存后返回是否成功，便于调用方决定是否继续流程 */
  async function saveEnginePath(path: string | null): Promise<boolean> {
    saving.value = true;
    lastError.value = null;
    try {
      settings.value = await setEnginePath(path);
      return true;
    } catch (error) {
      lastError.value = toMessage(error, "保存引擎路径失败，请检查文件是否可访问。");
      return false;
    } finally {
      saving.value = false;
    }
  }

  /**
   * 弹出原生文件选择框并落库。
   * 返回 true 表示路径已更新；用户取消返回 false 且不产生错误提示。
   */
  async function pickAndSaveEngine(): Promise<boolean> {
    saving.value = true;
    lastError.value = null;
    try {
      const picked = await pickEngineBinary();
      if (!picked) return false;
      settings.value = await setEnginePath(picked.path);
      return true;
    } catch (error) {
      lastError.value = toMessage(error, "选择引擎文件失败，请重试。");
      return false;
    } finally {
      saving.value = false;
    }
  }

  async function clearEnginePath(): Promise<boolean> {
    return saveEnginePath(null);
  }

  return {
    settings,
    loading,
    saving,
    lastError,
    enginePath,
    databasePath,
    load,
    saveEnginePath,
    pickAndSaveEngine,
    clearEnginePath,
  };
});
