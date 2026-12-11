/**
 * 界面偏好（本地即时生效，不进入后端设置库）。
 *
 * 只保存纯前端表现类选项：这类偏好与业务无关，重启后立刻生效即可，
 * 不需要 IPC 往返；涉及路径/引擎的配置一律走后端 settings 表。
 */

const REDUCED_MOTION_KEY = "fd.ui.reducedMotion";

export function isReducedMotion(): boolean {
  return localStorage.getItem(REDUCED_MOTION_KEY) === "1";
}

export function setReducedMotion(value: boolean): void {
  localStorage.setItem(REDUCED_MOTION_KEY, value ? "1" : "0");
  applyReducedMotion(value);
}

/** 把偏好写到根节点，由 global.css 的 html[data-motion="reduced"] 规则生效 */
export function applyReducedMotion(value = isReducedMotion()): void {
  document.documentElement.dataset.motion = value ? "reduced" : "full";
}
