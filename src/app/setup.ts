/**
 * 初始化引导的持久化标记。
 * 用户选择「稍后设置」后不再自动跳转引导页，但首页仍会提示引擎缺失。
 */
export const SETUP_SKIP_KEY = "fd.setup.dismissed";

export function isSetupDismissed(): boolean {
  return localStorage.getItem(SETUP_SKIP_KEY) === "1";
}

export function resetSetup(): void {
  localStorage.removeItem(SETUP_SKIP_KEY);
}
