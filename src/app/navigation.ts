/**
 * 主导航信息架构 —— 依据 FD-FE-001 4.2
 * 二级内容随对应工作包逐步落地，此处只声明入口与优先级。
 */

import type { IconName } from "@/components/ui/icons";

export type NavIcon = IconName;

export interface NavChild {
  key: string;
  label: string;
  path: string;
  icon?: NavIcon;
}

export interface NavItem {
  key: string;
  label: string;
  routeName: string;
  path: string;
  icon: NavIcon;
  /** P0 = 首发必须；P1/P2 在界面内以状态标签标注 */
  priority: "P0" | "P1" | "P2";
  /** 对应 WBS 工作包，便于追踪实现进度 */
  workPackage: string;
  /** 进入该主导航后显示的二级入口 */
  children?: NavChild[];
}

export const navItems: NavItem[] = [
  {
    key: "home",
    label: "首页",
    routeName: "home",
    path: "/home",
    icon: "home",
    priority: "P0",
    workPackage: "FE-WP04",
  },
  {
    key: "projects",
    label: "项目",
    routeName: "projects",
    path: "/projects",
    icon: "folder",
    priority: "P0",
    workPackage: "FE-WP04",
  },
  {
    key: "workspace",
    label: "创作工作台",
    routeName: "workspace",
    path: "/workspace",
    icon: "layers",
    priority: "P0",
    workPackage: "FE-WP05",
  },
  {
    key: "tasks",
    label: "任务中心",
    routeName: "tasks",
    path: "/tasks",
    icon: "list",
    priority: "P0",
    workPackage: "FE-WP09",
  },
  {
    key: "engine",
    label: "模型与引擎",
    routeName: "engine-runtime",
    path: "/engine",
    icon: "cpu",
    priority: "P0",
    workPackage: "FE-WP10",
    children: [
      { key: "engine-runtime", label: "运行状态", path: "/engine/runtime", icon: "target" },
      { key: "engine-models", label: "模型库", path: "/engine/models", icon: "box" },
      {
        key: "engine-capabilities",
        label: "能力与依赖",
        path: "/engine/capabilities",
        icon: "sparkles",
      },
    ],
  },
  {
    key: "resources",
    label: "资源中心",
    routeName: "resources",
    path: "/resources",
    icon: "box",
    priority: "P1",
    workPackage: "FE-WP11",
  },
  {
    key: "logs",
    label: "日志与诊断",
    routeName: "logs",
    path: "/logs",
    icon: "file-text",
    priority: "P1",
    workPackage: "BE-WP12",
  },
  {
    key: "settings",
    label: "设置",
    routeName: "settings-general",
    path: "/settings",
    icon: "settings",
    priority: "P0",
    workPackage: "FE-WP10",
    children: [
      { key: "settings-general", label: "常规", path: "/settings/general", icon: "palette" },
      { key: "settings-storage", label: "存储路径", path: "/settings/storage", icon: "database" },
      { key: "settings-engine", label: "引擎与模型", path: "/settings/engine", icon: "cpu" },
      { key: "settings-shortcuts", label: "快捷键", path: "/settings/shortcuts", icon: "keyboard" },
      { key: "settings-about", label: "关于与诊断", path: "/settings/about", icon: "info" },
    ],
  },
];
