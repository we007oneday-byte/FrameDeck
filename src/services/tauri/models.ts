import { callCommand } from "@/services/tauri/client";
import type {
  CatalogStatus,
  ModelDetail,
  ModelDownloadJob,
  ModelProxyMode,
  ModelSearchResult,
  ModelSettings,
  ModelSource,
} from "@/types/domain";

/** 模型域命令（按 Tela 官方清单驱动，不做「任意 HF 模型都能装」的假设） */

/** 官方清单 + 本机文件探测结果（含解码器依赖是否齐全） */
export function getModelLibrary(): Promise<CatalogStatus> {
  return callCommand<CatalogStatus>("get_model_library");
}

/**
 * 按清单条目安装。一次可传多个条目（生成模型 + 需要配套的视频/音频解码器）。
 * 返回的 job 通过 model:status 事件推进度。
 */
export function installModelItems(itemIds: string[], label?: string): Promise<ModelDownloadJob> {
  return callCommand<ModelDownloadJob>("install_model_items", { itemIds, label });
}

export function cancelModelInstall(jobId: string): Promise<boolean> {
  return callCommand<boolean>("cancel_model_install", { jobId });
}

export function listModelJobs(): Promise<ModelDownloadJob[]> {
  return callCommand<ModelDownloadJob[]>("list_model_jobs");
}

/** 社区检索：只读浏览，不提供安装入口 */
export function searchCommunityModels(
  source: ModelSource,
  query: string,
  limit = 20,
): Promise<ModelSearchResult> {
  return callCommand<ModelSearchResult>("search_community_models", { source, query, limit });
}

export function getCommunityModelDetail(
  source: ModelSource,
  repoId: string,
): Promise<ModelDetail> {
  return callCommand<ModelDetail>("get_community_model_detail", { source, repoId });
}

export function getModelSettings(): Promise<ModelSettings> {
  return callCommand<ModelSettings>("get_model_settings");
}

/** `path = null` 表示恢复默认目录 */
export function setModelDir(path: string | null): Promise<ModelSettings> {
  return callCommand<ModelSettings>("set_model_dir", { path });
}

/** `endpoint = null` 表示恢复默认镜像端点 */
export function setModelHfEndpoint(endpoint: string | null): Promise<ModelSettings> {
  return callCommand<ModelSettings>("set_model_hf_endpoint", { endpoint });
}

/** `token = null` 或空串表示清除 */
export function setModelToken(
  source: ModelSource,
  token: string | null,
): Promise<ModelSettings> {
  return callCommand<ModelSettings>("set_model_token", { source, token });
}

/** 代理策略：auto 跟随系统 / off 直连 / manual 使用 url */
export function setModelProxy(
  mode: ModelProxyMode,
  url: string | null,
): Promise<ModelSettings> {
  return callCommand<ModelSettings>("set_model_proxy", { mode, url });
}

export function pickModelDir(): Promise<string | null> {
  return callCommand<string | null>("pick_model_dir");
}

/** subdir 省略时打开模型根目录 */
export function revealModelDir(subdir?: string): Promise<string> {
  return callCommand<string>("reveal_model_dir", { subdir: subdir ?? null });
}
