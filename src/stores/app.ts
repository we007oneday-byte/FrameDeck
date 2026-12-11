import { defineStore } from "pinia";
import { ref } from "vue";
import { getAppInfo, getEnvironmentReport, getHealth } from "@/services/tauri/app";
import { IpcError } from "@/services/tauri/client";
import type { AppInfo, EnvironmentReport, HealthReport } from "@/types/domain";

const SIDEBAR_KEY = "fd.shell.sidebarCollapsed";

export type BackendState = "unknown" | "checking" | "ready" | "error";

/** 应用壳层状态：导航折叠、后端连通性、环境预检结果 */
export const useAppStore = defineStore("app", () => {
  const sidebarCollapsed = ref(localStorage.getItem(SIDEBAR_KEY) === "1");
  const backendState = ref<BackendState>("unknown");
  const appInfo = ref<AppInfo | null>(null);
  const environment = ref<EnvironmentReport | null>(null);
  const health = ref<HealthReport | null>(null);
  const lastError = ref<string | null>(null);

  function toggleSidebar(): void {
    sidebarCollapsed.value = !sidebarCollapsed.value;
    localStorage.setItem(SIDEBAR_KEY, sidebarCollapsed.value ? "1" : "0");
  }

  async function bootstrap(): Promise<void> {
    backendState.value = "checking";
    lastError.value = null;
    try {
      health.value = await getHealth();
      appInfo.value = await getAppInfo();
      environment.value = await getEnvironmentReport();
      backendState.value = "ready";
    } catch (error) {
      backendState.value = "error";
      lastError.value =
        error instanceof IpcError ? error.message : "与本地后端建立连接失败，请查看日志。";
    }
  }

  return {
    sidebarCollapsed,
    backendState,
    appInfo,
    environment,
    health,
    lastError,
    toggleSidebar,
    bootstrap,
  };
});
