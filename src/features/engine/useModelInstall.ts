import { ref } from "vue";
import { revealModelDir } from "@/services/tauri/models";
import { ROLE_LABELS, useModelsStore } from "@/stores/models";
import type { BadgeTone } from "@/utils/status";
import type { CatalogItemStatus, ModelRole, StackStatus } from "@/types/domain";

/**
 * 模型库的展示与安装编排：把「依赖补全」这类规则收敛在一处，
 * 角色分组表格与组合卡片共用，避免两份逻辑漂移。
 */
export function useModelInstall() {
  const models = useModelsStore();
  const revealError = ref<string | null>(null);

  function roleLabel(role: ModelRole): string {
    return ROLE_LABELS[role] ?? role;
  }

  function itemStatus(status: CatalogItemStatus): { tone: BadgeTone; label: string } {
    if (status.usable) return { tone: "success", label: "可用" };
    if (status.installed && status.missing_roles.length > 0) {
      return { tone: "danger", label: "缺解码器" };
    }
    if (status.incomplete_files.length > 0) return { tone: "warning", label: "文件不完整" };
    if (status.installed) return { tone: "brand", label: "已安装" };
    return { tone: "neutral", label: "未安装" };
  }

  /** 依赖链一句话：直接说明这个条目还需要什么 */
  function dependencyText(status: CatalogItemStatus): string {
    if (status.item.requires.length === 0) return "无额外依赖";
    const parts = status.item.requires.map((role) => {
      const satisfied = status.missing_roles.includes(role) === false;
      if (role === "audio_vae" && status.audio_decoder_missing) return `${roleLabel(role)}（缺）`;
      if (role === "video_vae" && status.video_vae_bypassed) {
        return `${roleLabel(role)}（DWD 已替代）`;
      }
      return `${roleLabel(role)}${satisfied ? "✓" : "（缺）"}`;
    });
    return `需要 ${parts.join(" + ")}`;
  }

  function stackTone(stack: StackStatus): BadgeTone {
    if (stack.usable) return "success";
    if (stack.installed_items > 0) return "warning";
    return "neutral";
  }

  /** 同一角色里优先挑「可用 → 已装 → 已核对」的条目作为依赖补全候选 */
  function pickForRole(role: ModelRole): string | null {
    const candidates = models.items.filter((item) => item.item.role === role);
    if (candidates.length === 0) return null;
    const preferred =
      candidates.find((item) => item.usable) ??
      candidates.find((item) => item.installed) ??
      candidates.find((item) => item.item.verified) ??
      candidates[0];
    return preferred.item.id;
  }

  /** 补齐到「生成模型 + 所需解码器」的完整集合；缺角色时返回 unresolved */
  function withDependencies(ids: string[]): { ids: string[]; unresolved: ModelRole[] } {
    const result = new Set(ids);
    const unresolved: ModelRole[] = [];

    for (const id of ids) {
      const status = models.items.find((item) => item.item.id === id);
      if (!status) continue;

      const covered = new Set<ModelRole>();
      for (const selectedId of result) {
        const selected = models.items.find((item) => item.item.id === selectedId);
        if (selected) covered.add(selected.item.role);
      }

      for (const role of status.missing_roles) {
        if (covered.has(role)) continue;
        const candidate = pickForRole(role);
        if (candidate) {
          result.add(candidate);
          covered.add(role);
        } else {
          unresolved.push(role);
        }
      }
    }

    return { ids: [...result], unresolved };
  }

  async function installIds(ids: string[], label?: string): Promise<boolean> {
    const { ids: complete, unresolved } = withDependencies(ids);
    if (unresolved.length > 0) {
      models.lastError = `官方清单里没有可用的${unresolved.map(roleLabel).join("、")}，无法组成完整链路。`;
      return false;
    }
    return models.install(complete, label);
  }

  async function installOne(id: string): Promise<void> {
    const ok = await installIds([id]);
    if (ok) models.clearSelected();
  }

  async function openRoot(subdir?: string): Promise<void> {
    revealError.value = null;
    try {
      await revealModelDir(subdir);
    } catch (error) {
      revealError.value = error instanceof Error ? error.message : "打开目录失败。";
    }
  }

  return {
    models,
    revealError,
    roleLabel,
    itemStatus,
    dependencyText,
    stackTone,
    withDependencies,
    installIds,
    installOne,
    openRoot,
  };
}
