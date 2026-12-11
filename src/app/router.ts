import { createRouter, createWebHashHistory, type RouteRecordRaw } from "vue-router";
import { isSetupDismissed } from "@/app/setup";
import { useEngineStore } from "@/stores/engine";

/**
 * 路由表：桌面端使用 hash 模式，避免 Tauri 自定义协议下的 history 回退问题。
 * 视图全部懒加载，保证启动阶段不加载重模块（FD-FE-001 第 10 章）。
 */
const routes: RouteRecordRaw[] = [
  { path: "/", redirect: "/home" },
  {
    path: "/setup",
    name: "setup",
    component: () => import("@/features/setup/SetupView.vue"),
    meta: { title: "初始化引导", standalone: true },
  },
  {
    path: "/home",
    name: "home",
    component: () => import("@/features/home/HomeView.vue"),
    meta: { title: "首页" },
  },
  {
    path: "/projects",
    name: "projects",
    component: () => import("@/features/projects/ProjectsView.vue"),
    meta: { title: "项目" },
  },
  {
    path: "/workspace",
    name: "workspace",
    component: () => import("@/features/workspace/WorkspaceView.vue"),
    meta: { title: "创作工作台" },
  },
  {
    path: "/tasks",
    name: "tasks",
    component: () => import("@/features/tasks/TasksView.vue"),
    meta: { title: "任务中心" },
  },
  {
    path: "/engine",
    redirect: "/engine/runtime",
  },
  {
    path: "/engine/runtime",
    name: "engine-runtime",
    component: () => import("@/features/engine/EngineView.vue"),
    meta: { title: "模型与引擎 · 运行状态", engineSection: "runtime" },
  },
  {
    path: "/engine/models",
    name: "engine-models",
    component: () => import("@/features/engine/EngineView.vue"),
    meta: { title: "模型与引擎 · 模型库", engineSection: "models" },
  },
  {
    path: "/engine/capabilities",
    name: "engine-capabilities",
    component: () => import("@/features/engine/EngineView.vue"),
    meta: { title: "模型与引擎 · 能力与依赖", engineSection: "capabilities" },
  },
  {
    path: "/resources",
    name: "resources",
    component: () => import("@/features/resources/ResourcesView.vue"),
    meta: { title: "资源中心" },
  },
  {
    path: "/logs",
    name: "logs",
    component: () => import("@/features/logs/LogsView.vue"),
    meta: { title: "日志与诊断" },
  },
  {
    path: "/settings",
    redirect: "/settings/general",
  },
  {
    path: "/settings/general",
    name: "settings-general",
    component: () => import("@/features/settings/SettingsView.vue"),
    meta: { title: "设置 · 常规", settingsSection: "general" },
  },
  {
    path: "/settings/storage",
    name: "settings-storage",
    component: () => import("@/features/settings/SettingsView.vue"),
    meta: { title: "设置 · 存储路径", settingsSection: "storage" },
  },
  {
    path: "/settings/engine",
    name: "settings-engine",
    component: () => import("@/features/settings/SettingsView.vue"),
    meta: { title: "设置 · 引擎与模型", settingsSection: "engine" },
  },
  {
    path: "/settings/shortcuts",
    name: "settings-shortcuts",
    component: () => import("@/features/settings/SettingsView.vue"),
    meta: { title: "设置 · 快捷键", settingsSection: "shortcuts" },
  },
  {
    path: "/settings/about",
    name: "settings-about",
    component: () => import("@/features/settings/SettingsView.vue"),
    meta: { title: "设置 · 关于与诊断", settingsSection: "about" },
  },
  { path: "/:pathMatch(.*)*", redirect: "/home" },
];

export const router = createRouter({
  history: createWebHashHistory(),
  routes,
});

/**
 * 首次启动引导（FD-FE-001 8.1）：
 * 环境检测发现引擎缺失且用户未选择「稍后设置」时，进入初始化引导。
 * 引导页本身与离线浏览不受限制——FR-002 要求缺引擎不能阻塞查看已有项目。
 */
router.beforeEach(async (to) => {
  if (to.meta.standalone) return true;

  const engine = useEngineStore();
  if (!engine.discovery && !engine.discovering) {
    await engine.discover();
  }

  if (engine.needsInstall && !isSetupDismissed()) {
    return { path: "/setup", query: { from: to.fullPath } };
  }

  return true;
});
