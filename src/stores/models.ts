import { defineStore } from "pinia";
import { computed, ref } from "vue";
import { IpcError } from "@/services/tauri/client";
import {
  cancelModelInstall,
  getModelLibrary,
  getModelSettings,
  installModelItems,
  listModelJobs,
  setModelDir,
  setModelHfEndpoint,
  setModelProxy,
  setModelToken,
} from "@/services/tauri/models";
import { subscribe } from "@/services/events/bus";
import type { UnlistenFn } from "@tauri-apps/api/event";
import type {
  CatalogItemStatus,
  CatalogStatus,
  ModelDownloadJob,
  ModelProxyMode,
  ModelRole,
  ModelSettings,
  ModelSource,
} from "@/types/domain";

/** 模型角色 → 中文名（顺序即界面分组顺序） */
export const ROLE_LABELS: Record<ModelRole, string> = {
  video_dit: "视频生成",
  image_dit: "图像生成",
  text_encoder: "文本 / 视觉编码器",
  video_vae: "视频解码器",
  image_vae: "图像解码器",
  audio_vae: "音频解码器",
  dwd_adapter: "DWD 适配器",
  lora: "LoRA / 蒸馏",
};

export const ROLE_ORDER: ModelRole[] = [
  "video_dit",
  "image_dit",
  "text_encoder",
  "video_vae",
  "image_vae",
  "audio_vae",
  "dwd_adapter",
  "lora",
];

const GENERATOR_ROLES: ModelRole[] = ["video_dit", "image_dit"];

/**
 * 模型库状态。
 *
 * 关键约束：所有「能不能用」的判断都来自后端清单与本机文件探测，
 * 前端不得自行推断依赖是否齐全（否则又会回到「有生成模型、没解码器」）。
 */
export const useModelsStore = defineStore("models", () => {
  const library = ref<CatalogStatus | null>(null);
  const settings = ref<ModelSettings | null>(null);
  const jobs = ref<ModelDownloadJob[]>([]);
  const loading = ref(false);
  const installing = ref(false);
  const lastError = ref<string | null>(null);
  const selectedIds = ref<string[]>([]);

  let unlisten: UnlistenFn | null = null;

  const items = computed<CatalogItemStatus[]>(() => library.value?.items ?? []);
  const stacks = computed(() => library.value?.stacks ?? []);
  const root = computed(() => library.value?.root ?? "");
  const installedBytes = computed(() => library.value?.installed_bytes ?? 0);

  /** 按角色分组；同角色内「可用 → 已装 → 其他」排序，便于直接挑能跑的 */
  const byRole = computed(() => {
    const groups = new Map<ModelRole, CatalogItemStatus[]>();
    for (const role of ROLE_ORDER) groups.set(role, []);
    for (const status of items.value) groups.get(status.item.role)?.push(status);

    for (const list of groups.values()) {
      list.sort((a, b) => {
        if (a.usable !== b.usable) return a.usable ? -1 : 1;
        if (a.installed !== b.installed) return a.installed ? -1 : 1;
        return a.item.label.localeCompare(b.item.label);
      });
    }

    return ROLE_ORDER.map((role) => ({
      role,
      label: ROLE_LABELS[role],
      items: groups.get(role) ?? [],
    })).filter((group) => group.items.length > 0);
  });

  /** 已装齐自身文件、但缺依赖解码器的生成模型：这是必须高亮的防呆点 */
  const brokenGenerators = computed(() =>
    items.value.filter(
      (status) =>
        GENERATOR_ROLES.includes(status.item.role) &&
        status.installed &&
        status.missing_roles.length > 0,
    ),
  );

  const activeJobs = computed(() =>
    jobs.value.filter((job) => job.state === "queued" || job.state === "running"),
  );

  const finishedJobs = computed(() =>
    jobs.value.filter((job) => job.state !== "queued" && job.state !== "running"),
  );

  function toMessage(error: unknown, fallback: string): string {
    return error instanceof IpcError ? error.message : fallback;
  }

  function mergeJob(job: ModelDownloadJob): void {
    const index = jobs.value.findIndex((item) => item.job_id === job.job_id);
    if (index >= 0) {
      jobs.value[index] = job;
    } else {
      jobs.value = [job, ...jobs.value];
    }
  }

  /** 事件只携带进度片段，合并进对应任务，不凭空造任务 */
  function patchJob(patch: {
    job_id: string;
    state: ModelDownloadJob["state"];
    label: string;
    files_done: number;
    files_total: number;
    downloaded_bytes: number;
    total_bytes?: number;
    current_file?: string;
    message?: string;
  }): void {
    const job = jobs.value.find((item) => item.job_id === patch.job_id);
    if (!job) return;

    job.state = patch.state;
    job.label = patch.label || job.label;
    job.files_done = patch.files_done;
    job.files_total = patch.files_total;
    job.downloaded_bytes = patch.downloaded_bytes;
    job.total_bytes = patch.total_bytes;
    job.current_file = patch.current_file;
    if (patch.state === "failed") job.error_message = patch.message ?? job.error_message;
    if (patch.state === "succeeded" || patch.state === "failed" || patch.state === "cancelled") {
      job.finished_at = job.finished_at ?? new Date().toISOString();
    }
  }

  /** 订阅 model:status：进度只信后端上报的真实字节数 */
  async function ensureEvents(): Promise<void> {
    if (unlisten) return;
    unlisten = await subscribe("model:status", (payload) => {
      patchJob(payload);
      if (payload.state === "succeeded") void refresh();
    });
  }

  /**
   * 归一化：把后端可能省略的数组字段补成 `[]`。
   *
   * IPC 契约要求这些字段始终存在；这里再兜一层，避免单个字段缺失
   * 触发渲染期异常、导致整页白屏（真实踩过的坑）。
   */
  function normalizeLibrary(status: CatalogStatus): CatalogStatus {
    return {
      ...status,
      items: (status.items ?? []).map((entry) => ({
        ...entry,
        missing_files: entry.missing_files ?? [],
        incomplete_files: entry.incomplete_files ?? [],
        missing_roles: entry.missing_roles ?? [],
      })),
      stacks: (status.stacks ?? []).map((stack) => ({
        ...stack,
        missing_items: stack.missing_items ?? [],
      })),
    };
  }

  async function refresh(): Promise<void> {
    loading.value = true;
    lastError.value = null;
    try {
      library.value = normalizeLibrary(await getModelLibrary());
    } catch (error) {
      lastError.value = toMessage(error, "读取模型库失败，请查看日志后重试。");
    } finally {
      loading.value = false;
    }
  }

  async function loadJobs(): Promise<void> {
    try {
      jobs.value = await listModelJobs();
    } catch (error) {
      lastError.value = toMessage(error, "读取安装任务失败。");
    }
  }

  async function loadSettings(): Promise<void> {
    try {
      settings.value = await getModelSettings();
    } catch (error) {
      lastError.value = toMessage(error, "读取模型设置失败。");
    }
  }

  async function init(): Promise<void> {
    await ensureEvents();
    await Promise.all([refresh(), loadJobs(), loadSettings()]);
  }

  function toggleSelected(id: string): void {
    const index = selectedIds.value.indexOf(id);
    if (index >= 0) {
      selectedIds.value.splice(index, 1);
    } else {
      selectedIds.value.push(id);
    }
  }

  function isSelected(id: string): boolean {
    return selectedIds.value.includes(id);
  }

  function selectMany(ids: string[]): void {
    const merged = new Set(selectedIds.value);
    for (const id of ids) merged.add(id);
    selectedIds.value = [...merged];
  }

  function clearSelected(): void {
    selectedIds.value = [];
  }

  /** 安装指定条目；返回是否成功创建任务 */
  async function install(ids: string[], label?: string): Promise<boolean> {
    if (ids.length === 0) return false;
    installing.value = true;
    lastError.value = null;
    try {
      const job = await installModelItems(ids, label);
      mergeJob(job);
      return true;
    } catch (error) {
      lastError.value = toMessage(error, "创建安装任务失败，请检查网络与磁盘空间。");
      return false;
    } finally {
      installing.value = false;
    }
  }

  async function cancel(jobId: string): Promise<void> {
    try {
      await cancelModelInstall(jobId);
    } catch (error) {
      lastError.value = toMessage(error, "取消安装失败。");
    }
  }

  async function saveDir(path: string | null): Promise<boolean> {
    try {
      settings.value = await setModelDir(path);
      await refresh();
      return true;
    } catch (error) {
      lastError.value = toMessage(error, "保存模型目录失败，请确认目录已存在且可写。");
      return false;
    }
  }

  async function saveEndpoint(endpoint: string | null): Promise<boolean> {
    try {
      settings.value = await setModelHfEndpoint(endpoint);
      return true;
    } catch (error) {
      lastError.value = toMessage(error, "保存 HuggingFace 端点失败，只接受 http/https 地址。");
      return false;
    }
  }

  async function saveToken(source: ModelSource, token: string | null): Promise<boolean> {
    try {
      settings.value = await setModelToken(source, token);
      return true;
    } catch (error) {
      lastError.value = toMessage(error, "保存 Token 失败。");
      return false;
    }
  }

  async function saveProxy(mode: ModelProxyMode, url: string | null): Promise<boolean> {
    try {
      settings.value = await setModelProxy(mode, url);
      return true;
    } catch (error) {
      lastError.value = toMessage(error, "保存代理设置失败。");
      return false;
    }
  }

  return {
    library,
    settings,
    jobs,
    loading,
    installing,
    lastError,
    selectedIds,
    items,
    stacks,
    root,
    installedBytes,
    byRole,
    brokenGenerators,
    activeJobs,
    finishedJobs,
    init,
    refresh,
    loadJobs,
    loadSettings,
    toggleSelected,
    isSelected,
    selectMany,
    clearSelected,
    install,
    cancel,
    saveDir,
    saveEndpoint,
    saveToken,
    saveProxy,
  };
});
