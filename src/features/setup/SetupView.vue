<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, reactive, ref } from "vue";
import { useRouter } from "vue-router";
import FdButton from "@/components/ui/FdButton.vue";
import FdIcon from "@/components/ui/FdIcon.vue";
import FdModal from "@/components/ui/FdModal.vue";
import FdProgress from "@/components/ui/FdProgress.vue";
import FdStatusBadge from "@/components/ui/FdStatusBadge.vue";
import { SETUP_SKIP_KEY } from "@/app/setup";
import { useEngineStore } from "@/stores/engine";
import { IpcError } from "@/services/tauri/client";
import { subscribe } from "@/services/events/bus";
import {
  cancelTelaInstall,
  completeSetup,
  detectInstalledTela,
  getSetupBootstrap,
  getSetupConfig,
  getSetupSummary,
  getTelaDeployBrief,
  getTelaHealth,
  inspectSetupDirectory,
  openOfficialUrl,
  openSetupDirectory,
  pickAndInstallTelaArchive,
  pickAndRegisterTela,
  pickSetupDirectory,
  resolveTelaRelease,
  saveSetupDirectories,
  startTelaInstall,
  startTelaRuntime,
  stopTelaRuntime,
} from "@/services/tauri/setup";
import type {
  DirectoryInspection,
  InstallPhase,
  InstallProgress,
  PreflightReport,
  SetupConfig,
  SetupDirectories,
  SetupSummary,
  TelaHealth,
  TelaProbe,
  TelaRelease,
} from "@/types/domain";
import { checkLabel, checkTone } from "@/utils/status";

const router = useRouter();

const totalSteps = 4;
// 仅开发环境：允许用 #/setup?previewStep=3 直接查看某一步的界面状态，
// 方便设计走查与截图。生产构建忽略该参数，不改变真实引导流程。
const initialStep = (() => {
  if (!import.meta.env.DEV) return 1;
  const match = window.location.hash.match(/[?&]previewStep=([1-4])\b/);
  return match ? Number(match[1]) : 1;
})();
const step = ref(initialStep);
const loading = ref(true);
const loadError = ref<string | null>(null);
const actionError = ref<string | null>(null);
const notice = ref<string | null>(null);

const preflight = ref<PreflightReport | null>(null);
const config = ref<SetupConfig | null>(null);
const defaults = ref<SetupDirectories | null>(null);
const dirs = reactive<SetupDirectories>({
  project_dir: "",
  assets_dir: "",
  exports_dir: "",
  cache_dir: "",
  tela_dir: "",
  model_dir: "",
});
const allowSystemDrive = ref(false);
const allowSystemDirs = ref(false);
const inspections = reactive<Partial<Record<keyof SetupDirectories, DirectoryInspection>>>({});
const savingDirs = ref(false);
const dirWarnings = ref<string[]>([]);
const systemModalOpen = ref(false);

const mode = ref<"install" | "locate">("install");
const release = ref<TelaRelease | null>(null);
const releaseError = ref<string | null>(null);
const resolving = ref(false);
const probe = ref<TelaProbe | null>(null);
const probing = ref(false);
const probeError = ref<string | null>(null);
const health = ref<TelaHealth | null>(null);
const serviceBusy = ref(false);
const install = ref<InstallProgress | null>(null);
const installing = ref(false);
const installError = ref<string | null>(null);
const allowUnsupported = ref(false);

const brief = ref("");
const briefLoading = ref(false);
const briefOpen = ref(false);
const summary = ref<SetupSummary | null>(null);
const summaryLoading = ref(false);
const summaryError = ref<string | null>(null);
const finishing = ref(false);

let unlisten: (() => void) | null = null;

const OFFICIAL = {
  repo: "https://github.com/sfumato-ai/tela",
  readme: "https://github.com/sfumato-ai/tela/blob/main/README.md",
  install: "https://github.com/sfumato-ai/tela/blob/main/install.ps1",
  releases: "https://github.com/sfumato-ai/tela/releases/latest",
};

const dirRows: Array<{
  key: keyof SetupDirectories;
  label: string;
  hint: string;
}> = [
  { key: "project_dir", label: "项目目录", hint: "剧本、分镜、工程文件" },
  { key: "assets_dir", label: "资源库", hint: "生成的图片、视频与上传素材" },
  { key: "exports_dir", label: "视频输出", hint: "最终导出的成片" },
  { key: "cache_dir", label: "临时缓存", hint: "解码缓存与中间文件" },
  { key: "tela_dir", label: "Tela 运行目录", hint: "推理引擎本体，与模型分离" },
  { key: "model_dir", label: "Tela 模型目录", hint: "diffusion_models / text_encoders / vae" },
];

const checks = computed(() => preflight.value?.checks ?? []);
const attentionCount = computed(
  () => checks.value.filter((c) => c.status === "fail" || c.status === "warning").length,
);
const installDir = computed(() => dirs.tela_dir || defaults.value?.tela_dir || "");
const installOnSystemDrive = computed(() => {
  const path = installDir.value.toUpperCase();
  const system = (preflight.value?.system_drive ?? "C:").toUpperCase();
  return path.startsWith(system);
});
const hasSystemDirSelection = computed(() => {
  const system = (preflight.value?.system_drive ?? "C:").toUpperCase();
  return Object.values(dirs).some((path) => path.trim().toUpperCase().startsWith(system));
});
const gpuUnsupported = computed(() => preflight.value?.gpu?.supported === false);
const installed = computed(() => Boolean(config.value?.tela_exe) || Boolean(probe.value?.exe_path));
const installTone = computed(() => {
  switch (install.value?.phase) {
    case "done":
      return "success" as const;
    case "failed":
      return "danger" as const;
    case "cancelled":
      return "warning" as const;
    default:
      return "brand" as const;
  }
});
const installBadgeTone = computed(() => {
  switch (install.value?.phase) {
    case "done":
      return "success" as const;
    case "failed":
      return "danger" as const;
    case "cancelled":
      return "warning" as const;
    default:
      return "info" as const;
  }
});
const phaseLabel: Record<InstallPhase, string> = {
  resolving: "解析官方发布包",
  downloading: "下载安装包",
  verifying: "校验安装包",
  extracting: "解压到目标目录",
  checking_binary: "执行 tela --help",
  registering: "登记安装位置",
  done: "安装完成",
  failed: "安装失败",
  cancelled: "已取消",
};

const step2BlockedReason = computed(() => {
  if (!installed.value) return "请先完成 Tela 下载安装，或定位已有的 tela.exe";
  return "";
});
const canFinish = computed(() => (summary.value?.blocking_count ?? 1) === 0);

const summaryGroups = computed(() => {
  const items = summary.value?.items ?? [];
  return {
    blocking: items.filter((item) => item.level === "blocking"),
    optional: items.filter((item) => item.level === "optional"),
    done: items.filter((item) => item.level === "done"),
  };
});

function messageOf(error: unknown, fallback: string): string {
  if (error instanceof IpcError) return error.message;
  if (error instanceof Error) return error.message;
  return fallback;
}

function formatBytes(value?: number | null): string {
  if (value === undefined || value === null) return "未知";
  if (value < 1024) return `${value} B`;
  const units = ["KiB", "MiB", "GiB", "TiB"];
  let size = value / 1024;
  let index = 0;
  while (size >= 1024 && index < units.length - 1) {
    size /= 1024;
    index += 1;
  }
  return `${size.toFixed(1)} ${units[index]}`;
}

function formatSpeed(value?: number | null): string {
  if (!value) return "—";
  return `${formatBytes(value)}/s`;
}

function summaryTone(level: "done" | "optional" | "blocking") {
  if (level === "blocking") return "danger" as const;
  if (level === "optional") return "warning" as const;
  return "success" as const;
}

function summaryLabel(level: "done" | "optional" | "blocking"): string {
  if (level === "blocking") return "阻塞";
  if (level === "optional") return "可选未完成";
  return "已完成";
}

async function loadBootstrap(): Promise<void> {
  loading.value = true;
  loadError.value = null;
  try {
    const data = await getSetupBootstrap();
    preflight.value = data.preflight;
    config.value = data.config;
    defaults.value = data.defaults;
    applyDirectories(data.config.directories, data.defaults);
    await refreshAllInspections();
    if (data.config.tela_exe) {
      mode.value = "locate";
      await refreshHealth();
    }
    if (step.value === 2) await ensureRelease();
    if (step.value === 4) await refreshSummary();
  } catch (error) {
    loadError.value = messageOf(error, "无法读取本机环境，请查看日志。");
  } finally {
    loading.value = false;
  }
}

function applyDirectories(saved: SetupDirectories, fallback: SetupDirectories): void {
  const pick = (key: keyof SetupDirectories) => saved[key]?.trim() || fallback[key] || "";
  for (const key of Object.keys(dirs) as Array<keyof SetupDirectories>) {
    dirs[key] = pick(key);
  }
}

async function refreshInspection(key: keyof SetupDirectories): Promise<void> {
  const path = dirs[key];
  if (!path) return;
  try {
    inspections[key] = await inspectSetupDirectory(path);
  } catch {
    delete inspections[key];
  }
}

async function refreshAllInspections(): Promise<void> {
  await Promise.all((Object.keys(dirs) as Array<keyof SetupDirectories>).map(refreshInspection));
}

async function chooseDirectory(key: keyof SetupDirectories): Promise<void> {
  actionError.value = null;
  const row = dirRows.find((item) => item.key === key);
  try {
    const picked = await pickSetupDirectory(row?.label ?? "选择目录", dirs[key] || undefined);
    if (!picked) return;
    dirs[key] = picked;
    if (key === "tela_dir") allowSystemDrive.value = false;
    allowSystemDirs.value = false;
    await refreshInspection(key);
  } catch (error) {
    actionError.value = messageOf(error, "无法打开目录选择器。");
  }
}

async function revealDirectory(key: keyof SetupDirectories): Promise<void> {
  actionError.value = null;
  try {
    await openSetupDirectory(dirs[key]);
  } catch (error) {
    actionError.value = messageOf(error, "无法打开目录。");
  }
}

async function ensureRelease(): Promise<void> {
  if (release.value || resolving.value) return;
  resolving.value = true;
  releaseError.value = null;
  try {
    release.value = await resolveTelaRelease();
  } catch (error) {
    releaseError.value = messageOf(error, "无法获取官方发布信息，请检查网络后重试。");
  } finally {
    resolving.value = false;
  }
}

async function copy(text: string, label: string): Promise<void> {
  actionError.value = null;
  try {
    await navigator.clipboard.writeText(text);
    notice.value = `${label}已复制`;
    window.setTimeout(() => (notice.value = null), 1800);
  } catch {
    actionError.value = "剪贴板不可用，请手动输入地址。";
  }
}

async function openUrl(url: string): Promise<void> {
  try {
    await openOfficialUrl(url);
  } catch (error) {
    actionError.value = messageOf(error, "无法打开系统浏览器，请复制链接手动访问。");
  }
}

function onInstallEvent(payload: InstallProgress): void {
  install.value = payload;
  if (payload.phase === "done") {
    installing.value = false;
    actionError.value = null;
    void (async () => {
      await refreshConfig();
      await refreshHealth();
      await ensureServiceAfterInstall();
    })();
  } else if (payload.phase === "failed") {
    installing.value = false;
    installError.value = payload.error ?? "安装失败，请重试或手动安装。";
  } else if (payload.phase === "cancelled") {
    installing.value = false;
    notice.value = "安装已取消，未写入任何安装结果。";
  }
}

async function refreshConfig(): Promise<void> {
  try {
    config.value = await getSetupConfig();
    if (config.value.tela_exe) mode.value = "locate";
  } catch {
    /* 安装完成后配置读取失败会在健康检查里体现，不覆盖安装结果 */
  }
}

async function refreshHealth(): Promise<void> {
  try {
    health.value = await getTelaHealth();
  } catch {
    health.value = null;
  }
}

async function ensureServiceAfterInstall(): Promise<void> {
  // 没装模型时 serve 会真实失败；这里只在“有检查点”时自动拉起，避免制造假象
  if (!health.value?.checkpoints_found) {
    notice.value = "Tela 已安装。尚未安装模型权重，因此没有自动启动服务。";
    return;
  }
  await startService();
}

async function startInstall(): Promise<void> {
  actionError.value = null;
  installError.value = null;
  if (!release.value) {
    await ensureRelease();
    if (!release.value) return;
  }
  if (installOnSystemDrive.value && !allowSystemDrive.value) {
    actionError.value = "默认不允许部署到系统盘。请更改目录，或勾选“仍使用系统盘”。";
    return;
  }

  installing.value = true;
  install.value = null;
  try {
    await startTelaInstall({
      installDir: installDir.value,
      allowSystemDrive: allowSystemDrive.value,
      acknowledgeUnsupported: allowUnsupported.value,
    });
  } catch (error) {
    installing.value = false;
    installError.value = messageOf(error, "无法开始安装。");
  }
}

async function cancelInstall(): Promise<void> {
  try {
    await cancelTelaInstall();
  } catch (error) {
    actionError.value = messageOf(error, "取消失败，请查看日志。");
  }
}

async function installFromArchive(): Promise<void> {
  actionError.value = null;
  installError.value = null;
  try {
    const result = await pickAndInstallTelaArchive(installDir.value, allowSystemDrive.value);
    if (!result) return;
    probe.value = result;
    mode.value = "locate";
    notice.value = "本地安装包已验证并完成部署。";
    await refreshConfig();
    await refreshHealth();
  } catch (error) {
    installError.value = messageOf(error, "本地安装包部署失败。");
  }
}

async function detectTela(): Promise<void> {
  probing.value = true;
  probeError.value = null;
  actionError.value = null;
  try {
    const result = await detectInstalledTela();
    if (!result) {
      probeError.value =
        "PATH 与常见安装位置中未找到可用的 tela.exe。请点击“选择 tela.exe”手动定位。";
      return;
    }
    probe.value = result;
    mode.value = "locate";
    await refreshConfig();
    await refreshHealth();
  } catch (error) {
    probeError.value = messageOf(error, "自动检测失败。");
  } finally {
    probing.value = false;
  }
}

async function locateTela(): Promise<void> {
  probing.value = true;
  probeError.value = null;
  actionError.value = null;
  try {
    const result = await pickAndRegisterTela();
    if (!result) return;
    probe.value = result;
    mode.value = "locate";
    await refreshConfig();
    await refreshHealth();
  } catch (error) {
    probeError.value = messageOf(error, "探测 tela.exe 失败。");
  } finally {
    probing.value = false;
  }
}

async function startService(): Promise<void> {
  serviceBusy.value = true;
  actionError.value = null;
  try {
    health.value = await startTelaRuntime();
    if (!health.value.running) {
      actionError.value = health.value.error ?? "服务未通过 /health 检查。";
    }
  } catch (error) {
    actionError.value = messageOf(error, "无法启动 Tela 本地服务。");
    await refreshHealth();
  } finally {
    serviceBusy.value = false;
  }
}

async function stopService(): Promise<void> {
  serviceBusy.value = true;
  try {
    await stopTelaRuntime();
    await refreshHealth();
  } catch (error) {
    actionError.value = messageOf(error, "无法停止 Tela 服务。");
  } finally {
    serviceBusy.value = false;
  }
}

async function openBrief(): Promise<void> {
  briefOpen.value = true;
  if (brief.value) return;
  briefLoading.value = true;
  try {
    brief.value = await getTelaDeployBrief(installDir.value);
  } catch (error) {
    brief.value = `无法生成部署说明：${messageOf(error, "未知错误")}。请直接访问 ${OFFICIAL.repo}。`;
  } finally {
    briefLoading.value = false;
  }
}

async function copyBrief(): Promise<void> {
  await copy(brief.value, "部署指令");
}

async function saveDirs(forceSystem = false): Promise<boolean> {
  savingDirs.value = true;
  actionError.value = null;
  dirWarnings.value = [];
  try {
    const result = await saveSetupDirectories({ ...dirs }, allowSystemDirs.value || forceSystem);
    dirWarnings.value = result.warnings;
    if (result.blocked) {
      const onlySystem =
        !forceSystem &&
        !allowSystemDirs.value &&
        result.warnings.some((warning) => warning.includes("系统盘"));
      if (onlySystem) {
        systemModalOpen.value = true;
        return false;
      }
      actionError.value =
        result.warnings[0] ?? "目录校验未通过，请修正后重试。";
      return false;
    }
    config.value = result.config;
    notice.value = "目录已保存并完成创建。";
    await refreshAllInspections();
    return true;
  } catch (error) {
    actionError.value = messageOf(error, "保存目录失败。");
    return false;
  } finally {
    savingDirs.value = false;
  }
}

async function confirmSystemDrive(): Promise<void> {
  allowSystemDirs.value = true;
  systemModalOpen.value = false;
  const saved = await saveDirs(true);
  if (saved) step.value = 4;
}

async function refreshSummary(): Promise<void> {
  summaryLoading.value = true;
  summaryError.value = null;
  try {
    summary.value = await getSetupSummary();
  } catch (error) {
    summaryError.value = messageOf(error, "无法汇总环境能力。");
  } finally {
    summaryLoading.value = false;
  }
}

async function goTo(target: number): Promise<void> {
  actionError.value = null;
  if (target === 2) {
    step.value = 2;
    await ensureRelease();
    await refreshHealth();
    return;
  }
  if (target === 3) {
    if (step2BlockedReason.value) {
      actionError.value = step2BlockedReason.value;
      return;
    }
    step.value = 3;
    await refreshAllInspections();
    return;
  }
  if (target === 4) {
    const saved = await saveDirs();
    if (!saved) return;
    step.value = 4;
    await refreshSummary();
    return;
  }
  step.value = target;
}

function selectLocate(): void {
  mode.value = "locate";
  if (!probe.value && !config.value?.tela_exe) void detectTela();
}

async function finish(): Promise<void> {
  if (!canFinish.value) {
    actionError.value = "仍存在阻塞项，请先返回对应步骤处理。";
    return;
  }
  finishing.value = true;
  actionError.value = null;
  try {
    await completeSetup();
    localStorage.setItem(SETUP_SKIP_KEY, "1");
    // 引导过程中登记的引擎只会写入设置库；引擎 store 还停留在旧的 not_found。
    // 完成引导后必须重新发现一次，否则首页会误报“未检测到 Tela”。
    void useEngineStore().discover();
    router.push("/home");
  } catch (error) {
    actionError.value = messageOf(error, "保存引导状态失败。");
  } finally {
    finishing.value = false;
  }
}

function skip(): void {
  localStorage.setItem(SETUP_SKIP_KEY, "1");
  router.push("/home");
}

onMounted(async () => {
  unlisten = await subscribe("setup:install", onInstallEvent);
  await loadBootstrap();
});

onBeforeUnmount(() => {
  unlisten?.();
});
</script>

<template>
  <div class="setup">
    <header class="setup__head">
      <div class="setup__title-block">
        <p class="fd-text-micro">FRAMEDECK 首次引导 · 本地部署</p>
        <h1 class="fd-page-title">准备本机创作环境</h1>
        <p class="fd-text-aux setup__subtitle">
          四步完成环境预检、Tela 部署与目录设置。所有结果来自本机真实探测，不使用模拟数据。
        </p>
      </div>
      <ol class="setup__steps" aria-label="引导进度">
        <li
          v-for="index in totalSteps"
          :key="index"
          class="setup__step"
          :class="{
            'setup__step--active': index === step,
            'setup__step--done': index < step,
          }"
        >
          <span class="setup__step-index">
            <FdIcon v-if="index < step" name="check" :size="16" />
            <template v-else>{{ index }}</template>
          </span>
          <span class="setup__step-label">
            {{ ["环境预检", "部署 Tela", "本地目录", "能力摘要"][index - 1] }}
          </span>
        </li>
      </ol>
    </header>

    <main class="setup__body">
      <div v-if="loadError" class="setup__alert setup__alert--danger">
        <FdIcon name="alert" :size="16" />
        <div>
          <p>{{ loadError }}</p>
          <p class="setup__alert-hint">
            初始化引导必须在 FrameDeck 桌面容器中运行；浏览器直开 Vite 页面时无法读取本机环境。
          </p>
        </div>
      </div>
      <div v-if="actionError" class="setup__alert setup__alert--danger">
        <FdIcon name="alert" :size="16" />
        <span>{{ actionError }}</span>
      </div>
      <div v-if="notice" class="setup__alert setup__alert--info">
        <FdIcon name="info" :size="16" />
        <span>{{ notice }}</span>
      </div>

      <!-- 第一步：环境预检 -->
      <section v-if="step === 1" class="setup__panel">
        <div class="setup__panel-head">
          <div>
            <h2 class="fd-section-title">检查本机运行条件</h2>
            <p class="fd-text-aux">
              Tela 官方支持 RTX 30 / 40 / 50 系、RTX PRO 6000 与 DGX Spark；仅检测到 NVIDIA 显卡并不等于兼容。
            </p>
          </div>
          <FdButton size="sm" variant="secondary" :loading="loading" @click="loadBootstrap">
            <FdIcon name="refresh" :size="16" />重新检测
          </FdButton>
        </div>

        <div v-if="preflight" class="setup__hero">
          <article class="setup__stat">
            <p class="fd-text-micro">操作系统</p>
            <p class="setup__stat-value">{{ preflight.os_version }}</p>
            <p class="fd-text-aux">{{ preflight.arch }} · FrameDeck {{ preflight.app_version }}</p>
          </article>
          <article class="setup__stat">
            <p class="fd-text-micro">CPU</p>
            <p class="setup__stat-value">{{ preflight.cpu?.name ?? "未读取到" }}</p>
            <p class="fd-text-aux">
              {{ preflight.cpu?.logical_cores ? `${preflight.cpu.logical_cores} 逻辑核心` : "核心数未知" }}
            </p>
          </article>
          <article class="setup__stat">
            <p class="fd-text-micro">NVIDIA GPU</p>
            <p class="setup__stat-value">{{ preflight.gpu?.name ?? "未检测到" }}</p>
            <p class="fd-text-aux">
              <template v-if="preflight.gpu">
                驱动 {{ preflight.gpu.driver_version }} · {{ preflight.gpu.memory_mib }} MiB
                <template v-if="preflight.gpu.cuda_version"> · CUDA {{ preflight.gpu.cuda_version }}</template>
              </template>
              <template v-else>未通过 nvidia-smi 获取到显卡信息</template>
            </p>
          </article>
          <article class="setup__stat">
            <p class="fd-text-micro">本地磁盘</p>
            <p class="setup__stat-value">
              {{ preflight.disks.length ? `${preflight.disks.length} 个固定磁盘` : "未枚举到" }}
            </p>
            <p class="fd-text-aux">
              {{
                preflight.disks
                  .map((disk) => `${disk.root} 剩余 ${formatBytes(disk.free_bytes)}`)
                  .join(" · ") || "无法读取磁盘剩余空间"
              }}
            </p>
          </article>
        </div>

        <div class="setup__panel setup__panel--inner">
          <div class="setup__panel-head">
            <h3 class="fd-section-title">检测项</h3>
            <span v-if="attentionCount" class="setup__count">{{ attentionCount }} 项需关注</span>
          </div>

          <ul v-if="checks.length" class="setup__checks">
            <li v-for="check in checks" :key="check.id" class="setup__check">
              <div class="setup__check-main">
                <span class="setup__check-label">{{ check.label }}</span>
                <span v-if="check.value" class="fd-mono setup__check-value">{{ check.value }}</span>
              </div>
              <FdStatusBadge :tone="checkTone(check.status)" :label="checkLabel(check.status)" />
              <p v-if="check.message" class="setup__check-msg">{{ check.message }}</p>
              <p class="setup__check-source fd-mono">{{ check.source }}</p>
            </li>
          </ul>
          <p v-else class="fd-text-aux">{{ loading ? "正在读取环境信息…" : "没有可展示的检测项。" }}</p>

          <p v-if="gpuUnsupported" class="setup__hint setup__hint--danger">
            当前 GPU 不在 Tela 官方支持列表。继续安装会在部署前被阻止；如需在别的机器上生成，可以先完成目录设置，但本机不能执行推理。
          </p>
          <p v-else class="setup__hint">
            警告项不阻止继续，但会影响对应功能。未检测到的项目会明确标为“未检测”，不会当成通过。
          </p>
        </div>
      </section>

      <!-- 第二步：Tela 下载与本地部署 -->
      <section v-else-if="step === 2" class="setup__panel">
        <div class="setup__panel-head">
          <div>
            <h2 class="fd-section-title">Tela 下载与本地部署</h2>
            <p class="fd-text-aux">
              FrameDeck 不内置 Tela。安装包来自官方 GitHub Releases，下载与解压都在本机完成。
            </p>
          </div>
          <FdStatusBadge
            :tone="installed ? 'success' : 'warning'"
            :label="installed ? '已安装 Tela' : '尚未安装'"
          />
        </div>

        <div class="setup__modes">
          <button
            type="button"
            class="setup__mode"
            :class="{ 'setup__mode--active': mode === 'install' }"
            @click="mode = 'install'"
          >
            <span class="setup__mode-icon"><FdIcon name="download" :size="18" /></span>
            <span>
              <strong>下载并安装 Tela</strong>
              <small>从官方 Releases 获取 Windows x86_64 包，安装到你选择的目录</small>
            </span>
            <span class="setup__mode-badge">推荐</span>
          </button>
          <button
            type="button"
            class="setup__mode"
            :class="{ 'setup__mode--active': mode === 'locate' }"
            @click="selectLocate"
          >
            <span class="setup__mode-icon"><FdIcon name="folder" :size="18" /></span>
            <span>
              <strong>我已经安装 Tela，定位现有版本</strong>
              <small>扫描 PATH 与常见位置，或直接选择 tela.exe</small>
            </span>
          </button>
        </div>

        <div v-if="mode === 'install'" class="setup__stack">
          <div class="setup__alert setup__alert--warning">
            <FdIcon name="alert" :size="16" />
            <div>
              <p>安装包托管于 GitHub，部分网络环境可能无法正常访问或下载。建议在网络条件允许的情况下开启 VPN，并保持网络连接稳定。</p>
              <p class="setup__alert-hint">
                VPN 不是安装前提；是否可访问以本次真实请求结果为准。下载失败时可以重试，或手动下载 ZIP 后选择本地安装包。
              </p>
              <div class="setup__links">
                <button type="button" class="setup__link" @click="openUrl(OFFICIAL.repo)">
                  <FdIcon name="external" :size="16" />官方仓库
                </button>
                <button type="button" class="setup__link" @click="openUrl(OFFICIAL.releases)">
                  <FdIcon name="external" :size="16" />最新 Releases
                </button>
                <button type="button" class="setup__link" @click="openUrl(OFFICIAL.readme)">
                  <FdIcon name="external" :size="16" />安装说明
                </button>
                <button type="button" class="setup__link" @click="copy(OFFICIAL.releases, 'Releases 地址')">
                  <FdIcon name="copy" :size="16" />复制地址
                </button>
              </div>
            </div>
          </div>

          <div class="setup__panel setup__panel--inner">
            <div class="setup__panel-head">
              <h3 class="fd-section-title">官方发布包</h3>
              <FdButton size="sm" variant="ghost" :loading="resolving" @click="release = null; ensureRelease()">
                <FdIcon name="refresh" :size="16" />重新解析
              </FdButton>
            </div>
            <p v-if="releaseError" class="setup__error">{{ releaseError }}</p>
            <p v-else-if="resolving && !release" class="fd-text-aux">正在向 GitHub 查询最新发布…</p>
            <dl v-else-if="release" class="setup__kv">
              <div>
                <dt class="fd-text-micro">版本</dt>
                <dd class="fd-mono">{{ release.tag }}</dd>
              </div>
              <div>
                <dt class="fd-text-micro">资产</dt>
                <dd class="fd-mono">{{ release.asset_name }}</dd>
              </div>
              <div>
                <dt class="fd-text-micro">大小</dt>
                <dd>{{ formatBytes(release.size_bytes) }}</dd>
              </div>
              <div>
                <dt class="fd-text-micro">CUDA 变体</dt>
                <dd>
                  <span class="fd-mono">{{ release.cuda_variant }}</span>
                  <span class="fd-text-aux">
                    （{{
                      release.cuda_source === "driver-cuda"
                        ? `驱动 CUDA ${release.cuda_version ?? ""}`
                        : release.cuda_source === "explicit"
                          ? "手动指定"
                          : "官方回退"
                    }}）
                  </span>
                </dd>
              </div>
            </dl>
            <ul v-if="release?.notes.length" class="setup__notes">
              <li v-for="note in release.notes" :key="note">{{ note }}</li>
            </ul>
          </div>

          <div class="setup__panel setup__panel--inner">
            <div class="setup__panel-head">
              <h3 class="fd-section-title">安装位置</h3>
              <span class="fd-text-aux">预计占用约 2 GiB（不含模型权重）</span>
            </div>
            <div class="setup__dir-line">
              <FdIcon name="folder" :size="16" />
              <span class="fd-mono setup__path">{{ installDir || "尚未选择" }}</span>
              <FdButton size="sm" variant="secondary" @click="chooseDirectory('tela_dir')">更改目录</FdButton>
              <FdButton
                size="sm"
                variant="ghost"
                :disabled="!installDir || !inspections.tela_dir?.exists"
                disabled-reason="安装目录尚未创建，安装完成后可打开"
                @click="revealDirectory('tela_dir')"
              >
                打开目录
              </FdButton>
            </div>
            <p v-if="installOnSystemDrive" class="setup__hint setup__hint--danger">
              当前安装在系统盘。模型与缓存可能占用数十 GB，建议改到其他磁盘。
              <label class="setup__check-inline">
                <input v-model="allowSystemDrive" type="checkbox" />
                我确认仍使用系统盘
              </label>
            </p>
            <p v-if="gpuUnsupported" class="setup__hint setup__hint--danger">
              当前 GPU 不在官方支持范围。仍要在此机器安装（仅做部署验证）：
              <label class="setup__check-inline">
                <input v-model="allowUnsupported" type="checkbox" />
                我确认继续
              </label>
            </p>
          </div>

          <div class="setup__install-actions">
            <FdButton
              variant="primary"
              :loading="installing"
              :disabled="!release || (installOnSystemDrive && !allowSystemDrive) || (gpuUnsupported && !allowUnsupported)"
              :disabled-reason="
                !release
                  ? '尚未取得官方发布信息'
                  : installOnSystemDrive && !allowSystemDrive
                    ? '默认不允许部署到系统盘，请更改目录或勾选确认'
                    : gpuUnsupported && !allowUnsupported
                      ? '当前 GPU 不在官方支持范围'
                      : undefined
              "
              @click="startInstall"
            >
              <FdIcon name="download" :size="16" />
              {{ installing ? "正在安装…" : "下载并安装 Tela" }}
            </FdButton>
            <FdButton variant="secondary" :disabled="installing" disabled-reason="安装进行中" @click="installFromArchive">
              选择本地安装包
            </FdButton>
            <FdButton variant="ghost" @click="openUrl(OFFICIAL.releases)">
              <FdIcon name="external" :size="16" />手动下载
            </FdButton>
          </div>

          <div v-if="install" class="setup__progress" :class="`setup__progress--${installTone}`">
            <div class="setup__progress-head">
              <span class="setup__progress-phase">{{ phaseLabel[install.phase] }}</span>
              <span class="fd-mono setup__progress-percent">
                {{ install.percent !== undefined ? `${install.percent.toFixed(1)}%` : "总进度未知" }}
              </span>
              <FdStatusBadge
                :tone="installBadgeTone"
                :label="install.phase === 'done' ? (install.doctor_ok ? 'doctor 通过' : 'doctor 未通过') : install.phase === 'failed' ? '失败' : '进行中'"
              />
            </div>
            <FdProgress
              :value="install.percent ?? null"
              :tone="installTone === 'brand' ? 'brand' : installTone"
              size="regular"
            />
            <div class="setup__progress-meta">
              <span>{{ install.message ?? phaseLabel[install.phase] }}</span>
              <span class="fd-mono">
                {{ formatBytes(install.downloaded_bytes) }}
                <template v-if="install.total_bytes"> / {{ formatBytes(install.total_bytes) }}</template>
                · {{ formatSpeed(install.bytes_per_second) }}
              </span>
            </div>
            <p v-if="install.error" class="setup__error">{{ install.error }}</p>
            <p v-if="install.tela_exe" class="fd-mono setup__check-value">{{ install.tela_exe }}</p>
            <div class="setup__progress-actions">
              <FdButton v-if="installing" size="sm" variant="danger" @click="cancelInstall">取消安装</FdButton>
              <FdButton
                v-else-if="install.phase === 'failed' || install.phase === 'cancelled'"
                size="sm"
                variant="secondary"
                @click="startInstall"
              >
                重试
              </FdButton>
            </div>
          </div>
          <p v-if="installError" class="setup__error">{{ installError }}</p>

          <div class="setup__assist">
            <div>
              <p class="setup__assist-title">没有可用 VPN？使用豆包工作协助部署</p>
              <p class="fd-text-aux">
                生成一份只引用 Tela 官方仓库的部署任务说明，复制给豆包工作执行；无法直接操作本机时会给出人工步骤，不会假装已安装。
              </p>
            </div>
            <FdButton variant="secondary" @click="openBrief">生成部署指令</FdButton>
          </div>
        </div>

        <div v-else class="setup__stack">
          <div class="setup__panel setup__panel--inner">
            <p class="fd-text-aux">
              选择 B 后会先扫描系统 PATH、%LOCALAPPDATA%\tela\bin、%USERPROFILE%\.tela\bin 等位置，并真实执行 <code>tela --help</code> 与 <code>tela doctor --json</code>。
            </p>
            <div class="setup__install-actions">
              <FdButton variant="primary" :loading="probing" @click="detectTela">
                <FdIcon name="search" :size="16" />自动检测已安装版本
              </FdButton>
              <FdButton variant="secondary" :loading="probing" @click="locateTela">
                <FdIcon name="folder" :size="16" />选择 tela.exe
              </FdButton>
            </div>
            <p v-if="probeError" class="setup__error">{{ probeError }}</p>
            <div v-if="probe" class="setup__probe">
              <div class="setup__probe-head">
                <FdStatusBadge tone="success" label="可用" />
                <span class="fd-mono">{{ probe.version ?? "版本未报告" }}</span>
              </div>
              <p class="fd-mono setup__check-value">{{ probe.exe_path }}</p>
              <p class="fd-text-aux">
                --help 通过 · doctor {{ probe.doctor_ok ? "通过" : "未通过" }}
                <template v-if="probe.doctor_summary"> · {{ probe.doctor_summary }}</template>
              </p>
            </div>
            <p v-if="config?.tela_exe && !probe" class="setup__hint">
              已登记：<span class="fd-mono">{{ config.tela_exe }}</span>。点击“自动检测”可重新验证并读取真实版本。
            </p>
          </div>
        </div>

        <div class="setup__panel setup__panel--inner">
          <div class="setup__panel-head">
            <h3 class="fd-section-title">运行时状态</h3>
            <div class="setup__panel-actions">
              <FdButton size="sm" variant="secondary" :loading="serviceBusy" @click="refreshHealth">刷新</FdButton>
              <FdButton v-if="health?.running" size="sm" variant="ghost" :disabled="serviceBusy" @click="stopService">
                停止服务
              </FdButton>
              <FdButton
                v-else
                size="sm"
                variant="secondary"
                :disabled="!installed || serviceBusy"
                :disabled-reason="installed ? undefined : '尚未安装或登记 Tela'"
                :loading="serviceBusy"
                @click="startService"
              >
                启动并检查服务
              </FdButton>
            </div>
          </div>
          <div class="setup__health">
            <span :class="['setup__dot', health?.installed ? 'setup__dot--ok' : 'setup__dot--off']">
              已安装
            </span>
            <span :class="['setup__dot', health?.running ? 'setup__dot--ok' : 'setup__dot--off']">
              服务{{ health?.running ? "运行中" : "未运行" }}
            </span>
            <span :class="['setup__dot', (health?.checkpoints_found ?? 0) > 0 ? 'setup__dot--ok' : 'setup__dot--warn']">
              模型 {{ health?.checkpoints_found ?? 0 }} 个
            </span>
            <span class="fd-mono setup__health-url">{{ health?.base_url ?? "http://127.0.0.1:18765" }}</span>
          </div>
          <ul v-if="health?.missing.length" class="setup__notes">
            <li v-for="item in health.missing" :key="item">{{ item }}</li>
          </ul>
          <p v-if="health?.error" class="setup__error">{{ health.error }}</p>
          <p class="fd-text-aux">
            Tela Runtime 安装成功不等于模型权重已安装；没有权重时不能生成视频。权重不会在引导中自动下载。
          </p>
        </div>
      </section>

      <!-- 第三步：本地目录 -->
      <section v-else-if="step === 3" class="setup__panel">
        <div class="setup__panel-head">
          <div>
            <h2 class="fd-section-title">本地目录设置</h2>
            <p class="fd-text-aux">
              全部使用 Windows 原生目录选择器，不需要复制或输入路径。默认优先非系统盘。
            </p>
          </div>
          <FdButton size="sm" variant="secondary" :loading="savingDirs" @click="saveDirs()">保存并创建</FdButton>
        </div>

        <div class="setup__dirs">
          <div v-for="row in dirRows" :key="row.key" class="setup__dir-row">
            <div class="setup__dir-info">
              <span class="setup__dir-label">{{ row.label }}</span>
              <span class="fd-text-aux">{{ row.hint }}</span>
            </div>
            <div class="setup__dir-path">
              <span class="fd-mono setup__path">{{ dirs[row.key] || "尚未选择" }}</span>
              <div class="setup__dir-badges">
                <FdStatusBadge
                  v-if="inspections[row.key]"
                  :tone="inspections[row.key]?.writable ? 'success' : inspections[row.key]?.exists ? 'danger' : 'warning'"
                  :label="
                    inspections[row.key]?.writable
                      ? '可写'
                      : inspections[row.key]?.exists
                        ? '不可写'
                        : '尚不存在'
                  "
                />
                <FdStatusBadge
                  v-if="inspections[row.key]?.is_system_drive"
                  tone="warning"
                  label="系统盘"
                />
                <span v-if="inspections[row.key]?.free_bytes !== undefined" class="fd-text-aux">
                  剩余 {{ formatBytes(inspections[row.key]?.free_bytes) }}
                </span>
              </div>
              <p v-if="inspections[row.key]?.message" class="setup__check-msg">
                {{ inspections[row.key]?.message }}
              </p>
              <p v-if="inspections[row.key]?.has_existing_content" class="fd-text-aux">
                该目录已有内容，保存不会覆盖或删除既有文件。
              </p>
            </div>
            <div class="setup__dir-actions">
              <FdButton size="sm" variant="secondary" @click="chooseDirectory(row.key)">更改目录</FdButton>
              <FdButton
                size="sm"
                variant="ghost"
                :disabled="!dirs[row.key] || !inspections[row.key]?.exists"
                disabled-reason="目录尚未创建，保存后可打开"
                @click="revealDirectory(row.key)"
              >
                打开目录
              </FdButton>
            </div>
          </div>
        </div>

        <label v-if="hasSystemDirSelection" class="setup__check-inline setup__system-check">
          <input v-model="allowSystemDirs" type="checkbox" />
          明确允许使用系统盘 {{ preflight?.system_drive }}（模型与缓存可能挤占系统空间）
        </label>

        <div v-if="dirWarnings.length" class="setup__alert setup__alert--warning">
          <FdIcon name="alert" :size="16" />
          <ul class="setup__notes">
            <li v-for="warning in dirWarnings" :key="warning">{{ warning }}</li>
          </ul>
        </div>

        <p class="setup__hint">
          保存时会验证每个目录的写权限与剩余空间，并自动创建缺失层级；不会删除或覆盖任何已有文件。模型权重与 Tela Runtime 分开存放。
        </p>
      </section>

      <!-- 第四步：能力摘要 -->
      <section v-else class="setup__panel">
        <div class="setup__panel-head">
          <div>
            <h2 class="fd-section-title">能力摘要</h2>
            <p class="fd-text-aux">汇总本次真实检测与部署结果；点“完成并进入”才正式保存引导状态。</p>
          </div>
          <FdButton size="sm" variant="secondary" :loading="summaryLoading" @click="refreshSummary">
            <FdIcon name="refresh" :size="16" />重新汇总
          </FdButton>
        </div>

        <p v-if="summaryError" class="setup__error">{{ summaryError }}</p>
        <p v-else-if="summaryLoading && !summary" class="fd-text-aux">正在汇总…</p>

        <template v-else-if="summary">
          <div
            class="setup__verdict"
            :class="summary.can_generate_video ? 'setup__verdict--ok' : 'setup__verdict--warn'"
          >
            <FdIcon :name="summary.can_generate_video ? 'check' : 'alert'" :size="18" />
            <div>
              <p class="setup__verdict-title">
                {{ summary.can_generate_video ? "本机已具备生成条件" : "本机当前不能生成视频" }}
              </p>
              <p class="fd-text-aux">
                <template v-if="summary.can_generate_video">
                  GPU、Tela 服务与模型检查点均已就绪。
                </template>
                <template v-else>
                  阻塞项 {{ summary.blocking_count }} 个，可选缺项 {{ summary.optional_count }} 个。未安装模型权重或服务未启动时，仍可进入应用管理项目与素材。
                </template>
              </p>
            </div>
          </div>

          <div v-for="group in [
            { key: 'blocking', items: summaryGroups.blocking, title: '阻塞性问题' },
            { key: 'optional', items: summaryGroups.optional, title: '可选配置未完成' },
            { key: 'done', items: summaryGroups.done, title: '已完成' },
          ]" :key="group.key">
            <div v-if="group.items.length" class="setup__summary-group">
              <h3 class="fd-section-title">{{ group.title }}</h3>
              <ul class="setup__summary">
                <li v-for="item in group.items" :key="item.id" class="setup__summary-row">
                  <div class="setup__check-main">
                    <span class="setup__check-label">{{ item.label }}</span>
                    <span class="fd-mono setup__check-value">{{ item.value }}</span>
                    <span v-if="item.detail" class="fd-text-aux">{{ item.detail }}</span>
                  </div>
                  <FdStatusBadge :tone="summaryTone(item.level)" :label="summaryLabel(item.level)" />
                </li>
              </ul>
            </div>
          </div>

          <p class="setup__hint">
            可以返回任意步骤修改。存在阻塞项时“完成并进入”不可用；也可以选择“稍后设置”，但下次启动仍会提示补齐。
          </p>
        </template>
      </section>
    </main>

    <footer class="setup__foot">
      <div class="setup__foot-left">
        <FdButton variant="ghost" @click="skip">稍后设置</FdButton>
        <span class="fd-text-aux">第 {{ step }} / {{ totalSteps }} 步</span>
      </div>
      <div class="setup__foot-right">
        <FdButton v-if="step > 1" variant="secondary" @click="step -= 1">上一步</FdButton>
        <FdButton
          v-if="step < 3"
          variant="primary"
          :disabled="loading || (step === 2 && Boolean(step2BlockedReason))"
          :disabled-reason="
            loading
              ? '环境仍在读取'
              : step === 2 && step2BlockedReason
                ? step2BlockedReason
                : undefined
          "
          @click="goTo(step + 1)"
        >
          下一步
        </FdButton>
        <FdButton v-else-if="step === 3" variant="primary" :loading="savingDirs" @click="goTo(4)">
          保存并继续
        </FdButton>
        <FdButton
          v-else
          variant="primary"
          :loading="finishing"
          :disabled="!canFinish"
          :disabled-reason="canFinish ? undefined : '仍存在阻塞项，请返回对应步骤处理'"
          @click="finish"
        >
          完成并进入
        </FdButton>
      </div>
    </footer>

    <FdModal
      :open="systemModalOpen"
      title="确认使用系统盘？"
      description="Tela 运行时、模型权重与缓存可能占用数十 GB。继续后仍可在设置中更改目录。"
      confirm-label="仍使用系统盘"
      @close="systemModalOpen = false"
      @confirm="confirmSystemDrive"
    >
      <ul class="setup__notes">
        <li>系统盘空间不足会影响 Windows 更新与其他软件。</li>
        <li>已有文件不会被删除，本次只会创建缺失的目录层级。</li>
        <li>模型权重默认不会自动下载。</li>
      </ul>
    </FdModal>

    <FdModal
      :open="briefOpen"
      title="豆包工作协助部署"
      description="复制以下指令给豆包工作。它只在获得本机授权且当前环境可访问时执行；否则会给出人工步骤。"
      confirm-label="复制部署指令"
      :confirm-disabled="briefLoading || !brief"
      confirm-disabled-reason="部署说明尚未生成"
      width="640px"
      @close="briefOpen = false"
      @confirm="copyBrief"
    >
      <p v-if="briefLoading" class="fd-text-aux">正在生成…</p>
      <pre v-else class="setup__brief">{{ brief }}</pre>
      <p class="setup__hint">
        指令只引用官方仓库与安装脚本；不会引入第三方下载源，也不会未经确认下载模型。
      </p>
    </FdModal>
  </div>
</template>

<style scoped>
.setup {
  display: flex;
  flex-direction: column;
  height: 100%;
  min-height: 0;
  background-color: var(--fd-bg-app);
}

.setup__head {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: var(--fd-space-6);
  padding: var(--fd-space-6) var(--fd-space-6) var(--fd-space-4);
  border-bottom: 1px solid var(--fd-border);
}

.setup__title-block {
  min-width: 0;
}

.setup__subtitle {
  margin-top: var(--fd-space-2);
  max-width: 560px;
  line-height: 1.7;
}

.setup__steps {
  display: flex;
  gap: var(--fd-space-3);
  flex: none;
}

.setup__step {
  display: flex;
  align-items: center;
  gap: var(--fd-space-2);
  color: var(--fd-text-muted);
  font-size: var(--fd-text-aux);
}

.setup__step-index {
  display: grid;
  place-items: center;
  width: 24px;
  height: 24px;
  border-radius: 50%;
  border: 1px solid var(--fd-border-strong, var(--fd-border));
  font-size: var(--fd-text-micro);
  font-family: var(--fd-font-mono);
}

.setup__step--active {
  color: var(--fd-text-primary);
}

.setup__step--active .setup__step-index {
  border-color: var(--fd-brand);
  background-color: var(--fd-brand-soft);
  color: var(--fd-brand);
}

.setup__step--done .setup__step-index {
  border-color: var(--fd-success);
  background-color: var(--fd-success-soft);
  color: var(--fd-success);
}

.setup__body {
  flex: 1;
  min-height: 0;
  overflow-y: auto;
  padding: var(--fd-space-5) var(--fd-space-6);
  display: flex;
  flex-direction: column;
  gap: var(--fd-space-4);
}

.setup__panel {
  width: 100%;
  max-width: 1080px;
  margin: 0 auto;
  display: flex;
  flex-direction: column;
  gap: var(--fd-space-4);
}

.setup__panel--inner {
  padding: var(--fd-space-4);
  border: 1px solid var(--fd-border);
  border-radius: var(--fd-radius-panel);
  background-color: var(--fd-bg-surface);
}

.setup__panel-head {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: var(--fd-space-4);
}

.setup__panel-head > div:first-child {
  min-width: 0;
}

.setup__panel-actions {
  display: flex;
  align-items: center;
  gap: var(--fd-space-2);
  flex: none;
}

.setup__hero {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(220px, 1fr));
  gap: var(--fd-space-3);
}

.setup__stat {
  padding: var(--fd-space-4);
  border: 1px solid var(--fd-border);
  border-radius: var(--fd-radius-panel);
  background-color: var(--fd-bg-surface);
  min-width: 0;
}

.setup__stat-value {
  margin: var(--fd-space-1) 0;
  font-size: var(--fd-text-body);
  color: var(--fd-text-primary);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.setup__checks {
  display: flex;
  flex-direction: column;
}

.setup__check {
  display: grid;
  grid-template-columns: minmax(0, 1fr) auto;
  gap: 4px var(--fd-space-3);
  padding: var(--fd-space-3) 0;
  border-bottom: 1px solid var(--fd-border);
}

.setup__check:last-child {
  border-bottom: none;
}

.setup__check-main {
  display: flex;
  flex-direction: column;
  gap: 2px;
  min-width: 0;
}

.setup__check-label {
  color: var(--fd-text-primary);
  font-size: var(--fd-text-aux);
}

.setup__check-value {
  font-size: var(--fd-text-micro);
  color: var(--fd-text-secondary);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.setup__check-msg {
  grid-column: 1 / -1;
  font-size: var(--fd-text-aux);
  color: var(--fd-text-muted);
  line-height: 1.6;
}

.setup__check-source {
  grid-column: 1 / -1;
  font-size: var(--fd-text-micro);
  color: var(--fd-text-muted);
  opacity: 0.8;
}

.setup__count {
  font-size: var(--fd-text-aux);
  color: var(--fd-warning);
}

.setup__modes {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: var(--fd-space-3);
}

.setup__mode {
  display: flex;
  align-items: flex-start;
  gap: var(--fd-space-3);
  padding: var(--fd-space-4);
  border: 1px solid var(--fd-border);
  border-radius: var(--fd-radius-panel);
  background-color: var(--fd-bg-surface);
  text-align: left;
  color: var(--fd-text-primary);
  cursor: pointer;
  transition: border-color var(--fd-motion-fast) var(--fd-ease-out);
}

.setup__mode:hover {
  border-color: var(--fd-border-strong, var(--fd-brand));
}

.setup__mode--active {
  border-color: var(--fd-brand);
  box-shadow: inset 0 0 0 1px var(--fd-brand-soft);
}

.setup__mode strong {
  display: block;
  font-size: var(--fd-text-body);
}

.setup__mode small {
  display: block;
  margin-top: 2px;
  color: var(--fd-text-muted);
  font-size: var(--fd-text-aux);
  line-height: 1.6;
}

.setup__mode-icon {
  display: grid;
  place-items: center;
  width: 32px;
  height: 32px;
  flex: none;
  border-radius: var(--fd-radius-control);
  background-color: var(--fd-brand-soft);
  color: var(--fd-brand);
}

.setup__mode-badge {
  margin-left: auto;
  flex: none;
  padding: 2px 6px;
  border-radius: 999px;
  background-color: var(--fd-brand-soft);
  color: var(--fd-brand);
  font-size: var(--fd-text-micro);
}

.setup__stack {
  display: flex;
  flex-direction: column;
  gap: var(--fd-space-3);
}

.setup__alert {
  display: flex;
  gap: var(--fd-space-2);
  padding: var(--fd-space-3) var(--fd-space-4);
  border-radius: var(--fd-radius-control);
  border: 1px solid var(--fd-border);
  background-color: var(--fd-bg-surface);
  font-size: var(--fd-text-aux);
  line-height: 1.7;
}

.setup__alert--danger {
  border-color: var(--fd-danger);
  background-color: var(--fd-danger-soft);
  color: var(--fd-danger);
}

.setup__alert--warning {
  border-color: var(--fd-warning);
  background-color: var(--fd-warning-soft);
  color: var(--fd-warning);
}

.setup__alert--info {
  border-color: var(--fd-brand);
  background-color: var(--fd-brand-soft);
  color: var(--fd-text-secondary);
}

.setup__alert-hint {
  color: var(--fd-text-muted);
}

.setup__links {
  display: flex;
  flex-wrap: wrap;
  gap: var(--fd-space-3);
  margin-top: var(--fd-space-2);
}

.setup__link {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  border: none;
  background: none;
  padding: 0;
  color: var(--fd-brand);
  font-size: var(--fd-text-aux);
  cursor: pointer;
}

.setup__kv {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(160px, 1fr));
  gap: var(--fd-space-3);
  margin: 0;
}

.setup__kv dd {
  margin: var(--fd-space-1) 0 0;
  font-size: var(--fd-text-aux);
  color: var(--fd-text-secondary);
  overflow-wrap: anywhere;
}

.setup__notes {
  display: flex;
  flex-direction: column;
  gap: var(--fd-space-1);
  padding-left: var(--fd-space-4);
  list-style: disc;
  color: var(--fd-text-muted);
  font-size: var(--fd-text-aux);
  line-height: 1.7;
}

.setup__dir-line {
  display: flex;
  align-items: center;
  gap: var(--fd-space-2);
  padding: var(--fd-space-2) var(--fd-space-3);
  border: 1px solid var(--fd-border);
  border-radius: var(--fd-radius-control);
  background-color: var(--fd-bg-app);
}

.setup__path {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-size: var(--fd-text-micro);
  color: var(--fd-text-secondary);
}

.setup__install-actions {
  display: flex;
  flex-wrap: wrap;
  gap: var(--fd-space-2);
}

.setup__progress {
  display: flex;
  flex-direction: column;
  gap: var(--fd-space-2);
  padding: var(--fd-space-4);
  border: 1px solid var(--fd-border);
  border-radius: var(--fd-radius-panel);
  background-color: var(--fd-bg-surface);
}

.setup__progress--danger {
  border-color: var(--fd-danger);
}

.setup__progress--success {
  border-color: var(--fd-success);
}

.setup__progress-head {
  display: flex;
  align-items: center;
  gap: var(--fd-space-2);
}

.setup__progress-phase {
  font-size: var(--fd-text-body);
  color: var(--fd-text-primary);
}

.setup__progress-percent {
  margin-left: auto;
  color: var(--fd-text-secondary);
}

.setup__progress-meta {
  display: flex;
  justify-content: space-between;
  gap: var(--fd-space-3);
  font-size: var(--fd-text-aux);
  color: var(--fd-text-muted);
}

.setup__progress-actions {
  display: flex;
  gap: var(--fd-space-2);
}

.setup__assist {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--fd-space-4);
  padding: var(--fd-space-4);
  border: 1px dashed var(--fd-border);
  border-radius: var(--fd-radius-panel);
}

.setup__assist-title {
  color: var(--fd-text-primary);
  font-size: var(--fd-text-aux);
  margin-bottom: 2px;
}

.setup__probe {
  display: flex;
  flex-direction: column;
  gap: var(--fd-space-2);
  padding: var(--fd-space-3);
  border: 1px solid var(--fd-success);
  border-radius: var(--fd-radius-control);
  background-color: var(--fd-success-soft);
}

.setup__probe-head {
  display: flex;
  align-items: center;
  gap: var(--fd-space-2);
}

.setup__health {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: var(--fd-space-2);
  font-size: var(--fd-text-aux);
}

.setup__dot {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  padding: 2px 8px;
  border-radius: 999px;
  border: 1px solid var(--fd-border);
  color: var(--fd-text-muted);
}

.setup__dot::before {
  content: "";
  width: 6px;
  height: 6px;
  border-radius: 50%;
  background-color: currentColor;
}

.setup__dot--ok {
  color: var(--fd-success);
  border-color: var(--fd-success);
  background-color: var(--fd-success-soft);
}

.setup__dot--warn {
  color: var(--fd-warning);
  border-color: var(--fd-warning);
  background-color: var(--fd-warning-soft);
}

.setup__dot--off {
  color: var(--fd-text-muted);
}

.setup__health-url {
  margin-left: auto;
  color: var(--fd-text-secondary);
  font-size: var(--fd-text-micro);
}

.setup__dirs {
  display: flex;
  flex-direction: column;
  border: 1px solid var(--fd-border);
  border-radius: var(--fd-radius-panel);
  background-color: var(--fd-bg-surface);
}

.setup__dir-row {
  display: grid;
  grid-template-columns: 180px minmax(0, 1fr) auto;
  gap: var(--fd-space-3);
  align-items: start;
  padding: var(--fd-space-3) var(--fd-space-4);
  border-bottom: 1px solid var(--fd-border);
}

.setup__dir-row:last-child {
  border-bottom: none;
}

.setup__dir-info {
  display: flex;
  flex-direction: column;
  gap: 2px;
}

.setup__dir-label {
  color: var(--fd-text-primary);
  font-size: var(--fd-text-aux);
}

.setup__dir-path {
  display: flex;
  flex-direction: column;
  gap: var(--fd-space-1);
  min-width: 0;
}

.setup__dir-badges {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: var(--fd-space-2);
}

.setup__dir-actions {
  display: flex;
  gap: var(--fd-space-2);
  flex: none;
}

.setup__system-check {
  display: inline-flex;
  align-items: center;
  gap: var(--fd-space-2);
  font-size: var(--fd-text-aux);
  color: var(--fd-text-secondary);
}

.setup__check-inline {
  display: inline-flex;
  align-items: center;
  gap: var(--fd-space-2);
  font-size: var(--fd-text-aux);
  color: var(--fd-text-primary);
}

.setup__hint {
  padding: var(--fd-space-3);
  border: 1px solid var(--fd-border);
  border-radius: var(--fd-radius-control);
  background-color: var(--fd-bg-app);
  color: var(--fd-text-muted);
  font-size: var(--fd-text-aux);
  line-height: 1.7;
}

.setup__hint--danger {
  border-color: var(--fd-danger);
  background-color: var(--fd-danger-soft);
  color: var(--fd-danger);
}

.setup__error {
  color: var(--fd-danger);
  font-size: var(--fd-text-aux);
  line-height: 1.6;
}

.setup__verdict {
  display: flex;
  align-items: flex-start;
  gap: var(--fd-space-3);
  padding: var(--fd-space-4);
  border-radius: var(--fd-radius-panel);
  border: 1px solid var(--fd-border);
}

.setup__verdict--ok {
  border-color: var(--fd-success);
  background-color: var(--fd-success-soft);
}

.setup__verdict--warn {
  border-color: var(--fd-warning);
  background-color: var(--fd-warning-soft);
}

.setup__verdict-title {
  font-size: var(--fd-text-body);
  color: var(--fd-text-primary);
}

.setup__summary-group {
  display: flex;
  flex-direction: column;
  gap: var(--fd-space-2);
  margin-top: var(--fd-space-3);
}

.setup__summary {
  display: flex;
  flex-direction: column;
  border: 1px solid var(--fd-border);
  border-radius: var(--fd-radius-panel);
  background-color: var(--fd-bg-surface);
}

.setup__summary-row {
  display: grid;
  grid-template-columns: minmax(0, 1fr) auto;
  gap: var(--fd-space-3);
  padding: var(--fd-space-3) var(--fd-space-4);
  border-bottom: 1px solid var(--fd-border);
}

.setup__summary-row:last-child {
  border-bottom: none;
}

.setup__brief {
  max-height: 320px;
  overflow: auto;
  padding: var(--fd-space-3);
  border: 1px solid var(--fd-border);
  border-radius: var(--fd-radius-control);
  background-color: var(--fd-bg-app);
  color: var(--fd-text-secondary);
  font-family: var(--fd-font-mono);
  font-size: var(--fd-text-micro);
  line-height: 1.7;
  white-space: pre-wrap;
  overflow-wrap: anywhere;
}

.setup__foot {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--fd-space-4);
  padding: var(--fd-space-4) var(--fd-space-6);
  border-top: 1px solid var(--fd-border);
  background-color: var(--fd-bg-surface);
  flex: none;
}

.setup__foot-left,
.setup__foot-right {
  display: flex;
  align-items: center;
  gap: var(--fd-space-3);
}

@media (max-width: 1100px) {
  .setup__head {
    flex-direction: column;
  }

  .setup__modes {
    grid-template-columns: 1fr;
  }

  .setup__dir-row {
    grid-template-columns: 1fr;
  }

  .setup__dir-actions {
    justify-content: flex-start;
  }
}
</style>

