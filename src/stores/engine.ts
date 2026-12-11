import { defineStore } from "pinia";
import { computed, ref } from "vue";
import { discoverEngine } from "@/services/tauri/engine";
import { IpcError } from "@/services/tauri/client";
import type { EngineCandidate, EngineDiscoveryResult, GuidanceStep } from "@/types/domain";

/**
 * 引擎状态与发现结果。
 * 真实状态只能由后端 discover_engine / engine:status 事件驱动，
 * 探测失败时保持 unknown，不伪装成 ready。
 */
export const useEngineStore = defineStore("engine", () => {
  const discovery = ref<EngineDiscoveryResult | null>(null);
  const discovering = ref(false);
  const lastError = ref<string | null>(null);

  const state = computed(() => discovery.value?.state ?? "unknown");
  const candidates = computed<EngineCandidate[]>(() => discovery.value?.candidates ?? []);
  const guidance = computed<GuidanceStep[]>(() => discovery.value?.guidance ?? []);
  const selected = computed(() => discovery.value?.selected ?? null);

  const label = computed(() => {
    switch (state.value) {
      case "ready":
        return "引擎就绪";
      case "not_found":
        return "未检测到 Tela";
      case "error":
        return "引擎异常";
      default:
        return "引擎未检测";
    }
  });

  const needsInstall = computed(() => state.value === "not_found" || state.value === "error");

  async function discover(): Promise<void> {
    discovering.value = true;
    lastError.value = null;
    try {
      discovery.value = await discoverEngine();
    } catch (error) {
      lastError.value =
        error instanceof IpcError ? error.message : "引擎检测失败，请查看日志后重试。";
    } finally {
      discovering.value = false;
    }
  }

  return {
    discovery,
    discovering,
    lastError,
    state,
    candidates,
    guidance,
    selected,
    label,
    needsInstall,
    discover,
  };
});
