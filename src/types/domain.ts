/**
 * 领域 DTO —— 前端只消费后端返回的结构，不自行推断状态
 * 依据：FD-IC-001 第 5 章、FD-REQ-001 第 5.1 章
 */

/** 健康检查结果（S1 骨架阶段的连通性验证命令） */
export interface HealthReport {
  status: "ok";
  app_name: string;
  app_version: string;
  schema_version: number;
  uptime_ms: number;
  engine_connected: boolean;
}

/** 应用静态信息 */
export interface AppInfo {
  name: string;
  display_name: string;
  version: string;
  identifier: string;
  target_os: string;
  target_arch: string;
  build_profile: "debug" | "release";
}

/** 环境预检单项状态：unknown 必须显式表达，不得用 pass 顶替 */
export type CheckStatus = "pass" | "warning" | "fail" | "unknown";

export interface EnvironmentCheck {
  id: string;
  label: string;
  status: CheckStatus;
  /** 检测到的实际值 */
  value?: string;
  /** 未通过时的可读说明与恢复指引 */
  message?: string;
  /** 数据来源，便于诊断追溯 */
  source: string;
}

export interface DirectoryStatus {
  label: string;
  path: string;
  exists: boolean;
  writable: boolean;
}

/** 环境预检报告（FR-001 的最小实现，后续由 BE-WP06 扩展 GPU/驱动项） */
export interface EnvironmentReport {
  os_name: string;
  os_version: string;
  arch: string;
  app_version: string;
  directories: DirectoryStatus[];
  checks: EnvironmentCheck[];
  detected_at: string;
}

/** 引擎连接状态占位：未接入时只能是 unknown / not_found */
export type EngineConnectionState = "unknown" | "not_found" | "ready" | "error";

export interface EngineStatus {
  state: EngineConnectionState;
  engine_id?: string;
  version?: string;
  message?: string;
}

/** 候选来源，按可信度排序：用户显式指定 > 应用托管 > 系统 PATH > 常见安装位置 */
export type DiscoverySource = "user_configured" | "app_managed" | "system_path" | "common_location";

export interface EngineCandidate {
  source: DiscoverySource;
  path: string;
  exists: boolean;
  size_bytes?: number;
  version?: string;
  note?: string;
}

export interface GuidanceStep {
  order: number;
  title: string;
  detail: string;
}

/** `discover_engine` 返回值 */
export interface EngineDiscoveryResult {
  state: EngineConnectionState;
  selected?: EngineCandidate;
  candidates: EngineCandidate[];
  /** 未找到引擎时的安装引导；已找到时为空数组 */
  guidance: GuidanceStep[];
  doc_url: string;
  probed_at: string;
  /** 是否已启用版本探测；当前恒为 false（BE-WP05 后置 true） */
  version_probe_enabled: boolean;
}

/** 文件选择框返回的引擎文件（已通过 Rust 侧校验） */
export interface EngineBinarySelection {
  path: string;
  size_bytes?: number;
}

/** `get_app_settings` 返回值 */
export interface AppSettings {
  /** 用户显式指定的 tela.exe；未配置时为 null */
  engine_tela_path: string | null;
  /** 设置数据库实际落盘位置，用于诊断展示 */
  database_path: string;
}

/** 滚动日志文件元信息 */
export interface LogFileInfo {
  name: string;
  size_bytes: number;
  modified_at: string;
}

/** `read_recent_logs` 返回值 */
export interface LogTail {
  /** 日志目录绝对路径 */
  log_dir: string;
  /** 当前读取的文件；没有任何日志文件时为 null */
  file: LogFileInfo | null;
  /** 尾部原始文本行 */
  lines: string[];
  /** 是否因超过上限丢弃了更早的行 */
  truncated: boolean;
}

/** 任务状态机（FD-IC-001 5.2） */
export type TaskStatus =
  | "queued"
  | "preparing"
  | "running"
  | "cancelling"
  | "succeeded"
  | "failed"
  | "cancelled"
  | "interrupted"
  | "recovering";

/* ------------------------------ 模型库 ------------------------------ */

/**
 * 权重在推理流程中的角色。Tela 只针对 MiniMax-H3 构建，
 * 解码器（视频/图像/音频）与生成模型是不同角色，不可互相替代。
 */
export type ModelRole =
  | "video_dit"
  | "image_dit"
  | "text_encoder"
  | "video_vae"
  | "image_vae"
  | "audio_vae"
  | "dwd_adapter"
  | "lora";

export interface CatalogFile {
  /** 站点仓库内路径，用于拼下载直链 */
  remote: string;
  /** 落地到模型根目录下的相对路径（与 Tela 目录结构一致） */
  target: string;
}

export interface CatalogItem {
  id: string;
  role: ModelRole;
  label: string;
  /** HuggingFace 仓库，形如 Comfy-Org/MiniMax-H3 */
  repo: string;
  precision: string;
  /** all 或 sm_120 这类架构要求 */
  arch: string;
  size_bytes?: number;
  files: CatalogFile[];
  /** 必需的角色依赖 */
  requires: ModelRole[];
  supports_audio: boolean;
  /** 文件清单是否已与站点实测核对 */
  verified: boolean;
  note?: string;
  docs_url?: string;
}

export interface CatalogStack {
  id: string;
  label: string;
  description: string;
  items: string[];
}

export interface CatalogSource {
  label: string;
  url: string;
}

export interface Catalog {
  schema: number;
  captured_at: string;
  engine: string;
  engine_repo: string;
  notice: string;
  sources: CatalogSource[];
  stacks: CatalogStack[];
  items: CatalogItem[];
}

export interface CatalogItemStatus {
  item: CatalogItem;
  installed: boolean;
  installed_bytes: number;
  missing_files: string[];
  incomplete_files: string[];
  missing_roles: ModelRole[];
  video_vae_bypassed: boolean;
  audio_decoder_missing: boolean;
  /** 自身齐全 + 依赖齐全，才能被 Tela 直接使用 */
  usable: boolean;
}

export interface StackStatus {
  stack: CatalogStack;
  installed_items: number;
  total_items: number;
  usable: boolean;
  missing_items: string[];
}

export interface CatalogStatus {
  catalog: Catalog;
  items: CatalogItemStatus[];
  stacks: StackStatus[];
  root: string;
  installed_bytes: number;
}

export type ModelSource = "huggingface" | "modelscope";

export interface ModelSummary {
  source: ModelSource;
  repo_id: string;
  display_name: string;
  task?: string;
  downloads?: number;
  likes?: number;
  license?: string;
  tags: string[];
  updated_at?: string;
  gated: boolean;
  private: boolean;
}

export interface ModelFile {
  path: string;
  size_bytes?: number;
  is_lfs: boolean;
}

export interface ModelDetail {
  source: ModelSource;
  repo_id: string;
  display_name: string;
  description?: string;
  task?: string;
  license?: string;
  tags: string[];
  downloads?: number;
  likes?: number;
  updated_at?: string;
  total_size_bytes?: number;
  files: ModelFile[];
  web_url: string;
  local_dir?: string;
  local_size_bytes?: number;
}

export interface ModelSearchResult {
  source: ModelSource;
  query: string;
  items: ModelSummary[];
  /** 站点能力差异说明，原样展示给用户 */
  note?: string;
}

export type ModelInstallState = "queued" | "running" | "succeeded" | "failed" | "cancelled";

export interface ModelDownloadJob {
  job_id: string;
  label: string;
  item_ids: string[];
  state: ModelInstallState;
  files_total: number;
  files_done: number;
  downloaded_bytes: number;
  total_bytes?: number;
  current_file?: string;
  target_dir: string;
  started_at: string;
  finished_at?: string;
  error_message?: string;
}

export interface ModelSettings {
  model_dir: string;
  model_dir_is_default: boolean;
  hf_endpoint: string;
  hf_endpoint_is_default: boolean;
  hf_token_set: boolean;
  modelscope_token_set: boolean;
  /** 代理策略：auto 跟随系统 / off 直连 / manual 使用 proxy_url */
  proxy_mode: ModelProxyMode;
  proxy_url?: string;
  /** 当前实际生效的代理；缺省表示直连 */
  proxy_effective?: string;
}

export type ModelProxyMode = "auto" | "off" | "manual";

// ---------------------------------------------------------------------------
// 首次引导（09 Setup）：与 Rust `domain::setup` 一一对应
// ---------------------------------------------------------------------------

export interface CpuInfo {
  name: string;
  logical_cores: number;
  source: string;
}

export interface DiskInfo {
  root: string;
  label?: string;
  total_bytes: number;
  free_bytes: number;
  is_system: boolean;
}

export interface GpuDetail {
  name: string;
  driver_version: string;
  memory_mib: number;
  cuda_version?: string;
  compute_cap?: string;
  /** null 表示无法判定，不能当成兼容 */
  supported: boolean | null;
  support_note: string;
  source: string;
}

export interface PreflightReport {
  os_name: string;
  os_version: string;
  arch: string;
  app_version: string;
  cpu?: CpuInfo;
  gpu?: GpuDetail;
  disks: DiskInfo[];
  checks: EnvironmentCheck[];
  system_drive: string;
  detected_at: string;
}

export interface DirectoryInspection {
  path: string;
  exists: boolean;
  is_dir: boolean;
  writable: boolean;
  is_system_drive: boolean;
  free_bytes?: number;
  has_existing_content: boolean;
  parent_writable?: boolean;
  message?: string;
}

export interface SetupDirectories {
  project_dir: string;
  assets_dir: string;
  exports_dir: string;
  cache_dir: string;
  tela_dir: string;
  model_dir: string;
}

export interface SetupConfig {
  directories: SetupDirectories;
  tela_exe?: string;
  tela_version?: string;
  tela_source?: string;
  completed_at?: string;
  updated_at?: string;
}

export interface SetupBootstrap {
  preflight: PreflightReport;
  config: SetupConfig;
  defaults: SetupDirectories;
}

export interface DirectoryCreation {
  path: string;
  created: boolean;
  existed: boolean;
  writable: boolean;
  error?: string;
}

export interface SetupSaveResult {
  config: SetupConfig;
  directories: DirectoryCreation[];
  blocked: boolean;
  warnings: string[];
}

export interface TelaRelease {
  tag: string;
  asset_name: string;
  download_url: string;
  size_bytes?: number;
  published_at?: string;
  cuda_variant: string;
  cuda_source: "driver-cuda" | "explicit" | "official-fallback" | string;
  cuda_version?: string;
  notes: string[];
}

export type InstallPhase =
  | "resolving"
  | "downloading"
  | "verifying"
  | "extracting"
  | "checking_binary"
  | "registering"
  | "done"
  | "failed"
  | "cancelled";

export interface InstallProgress {
  job_id: string;
  phase: InstallPhase;
  percent?: number;
  downloaded_bytes: number;
  total_bytes?: number;
  bytes_per_second?: number;
  message?: string;
  error?: string;
  install_dir?: string;
  tela_exe?: string;
  version?: string;
  doctor_ok?: boolean;
}

export interface TelaProbe {
  exe_path: string;
  install_dir: string;
  version?: string;
  help_ok: boolean;
  doctor_ok: boolean;
  doctor_summary?: string;
  doctor_json?: unknown;
  source: string;
}

export interface TelaHealth {
  installed: boolean;
  running: boolean;
  version?: string;
  base_url: string;
  port: number;
  gpu?: string;
  vram?: string;
  service_status?: string;
  models: string[];
  models_dir: string;
  models_dir_exists: boolean;
  checkpoints_found: number;
  missing: string[];
  error?: string;
  checked_at: string;
}

export type SummaryLevel = "done" | "optional" | "blocking";

export interface SummaryItem {
  id: string;
  label: string;
  value: string;
  level: SummaryLevel;
  status: CheckStatus;
  detail?: string;
}

export interface SetupSummary {
  items: SummaryItem[];
  blocking_count: number;
  optional_count: number;
  can_generate_video: boolean;
  generated_at: string;
}
