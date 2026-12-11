import { callCommand } from "@/services/tauri/client";
import type {
  DirectoryInspection,
  SetupBootstrap,
  SetupConfig,
  SetupDirectories,
  SetupSaveResult,
  SetupSummary,
  TelaHealth,
  TelaProbe,
  TelaRelease,
} from "@/types/domain";

/**
 * 首次引导命令域（FD-IC-001 3 app/environment 扩展）。
 * 组件不得直接 invoke；所有返回值都是 Rust 侧真实探测结果。
 */
export function getSetupBootstrap(): Promise<SetupBootstrap> {
  return callCommand<SetupBootstrap>("get_setup_bootstrap");
}

export function getSetupConfig(): Promise<SetupConfig> {
  return callCommand<SetupConfig>("get_setup_config");
}

/** 原生目录选择器；取消返回 null，不是错误 */
export function pickSetupDirectory(
  title: string,
  initial?: string,
): Promise<string | null> {
  return callCommand<string | null>("pick_setup_directory", { title, initial });
}

export function inspectSetupDirectory(path: string): Promise<DirectoryInspection> {
  return callCommand<DirectoryInspection>("inspect_setup_directory", { path });
}

export function saveSetupDirectories(
  directories: SetupDirectories,
  allowSystemDrive: boolean,
): Promise<SetupSaveResult> {
  return callCommand<SetupSaveResult>("save_setup_directories", {
    payload: { directories, allowSystemDrive },
  });
}

export function resolveTelaRelease(forceVariant?: string): Promise<TelaRelease> {
  return callCommand<TelaRelease>("resolve_tela_release", { forceVariant });
}

export function startTelaInstall(options: {
  installDir: string;
  forceVariant?: string;
  allowSystemDrive: boolean;
  acknowledgeUnsupported: boolean;
}): Promise<string> {
  return callCommand<string>("start_tela_install", {
    installDir: options.installDir,
    forceVariant: options.forceVariant,
    allowSystemDrive: options.allowSystemDrive,
    acknowledgeUnsupported: options.acknowledgeUnsupported,
  });
}

export function cancelTelaInstall(): Promise<boolean> {
  return callCommand<boolean>("cancel_tela_install");
}

export function pickAndInstallTelaArchive(
  installDir: string,
  allowSystemDrive: boolean,
): Promise<TelaProbe | null> {
  return callCommand<TelaProbe | null>("pick_and_install_tela_archive", {
    installDir,
    allowSystemDrive,
  });
}

export function detectInstalledTela(): Promise<TelaProbe | null> {
  return callCommand<TelaProbe | null>("detect_installed_tela");
}

export function pickAndRegisterTela(): Promise<TelaProbe | null> {
  return callCommand<TelaProbe | null>("pick_and_register_tela");
}

export function getTelaHealth(port?: number): Promise<TelaHealth> {
  return callCommand<TelaHealth>("get_tela_health", { port });
}

export function startTelaRuntime(port?: number): Promise<TelaHealth> {
  return callCommand<TelaHealth>("start_tela_runtime", { port });
}

export function stopTelaRuntime(): Promise<boolean> {
  return callCommand<boolean>("stop_tela_runtime");
}

export function getSetupSummary(port?: number): Promise<SetupSummary> {
  return callCommand<SetupSummary>("get_setup_summary", { port });
}

export function completeSetup(): Promise<SetupConfig> {
  return callCommand<SetupConfig>("complete_setup");
}

export function openSetupDirectory(path: string): Promise<boolean> {
  return callCommand<boolean>("open_setup_directory", { path });
}

export function getTelaDeployBrief(installDir?: string): Promise<string> {
  return callCommand<string>("get_tela_deploy_brief", { installDir });
}

/** 仅允许 Tela 官方 GitHub 地址，由 Rust 侧白名单校验后交给系统浏览器 */
export function openOfficialUrl(url: string): Promise<boolean> {
  return callCommand<boolean>("open_official_url", { url });
}
