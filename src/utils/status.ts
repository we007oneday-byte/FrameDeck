import type { CheckStatus } from "@/types/domain";

export type BadgeTone = "neutral" | "brand" | "success" | "warning" | "danger" | "info";

/** 环境检测项状态 → 标签色调（颜色只是辅助，文字标签必须同时存在） */
export function checkTone(status: CheckStatus): BadgeTone {
  switch (status) {
    case "pass":
      return "success";
    case "warning":
      return "warning";
    case "fail":
      return "danger";
    default:
      return "neutral";
  }
}

/** 环境检测项状态 → 中文标签 */
export function checkLabel(status: CheckStatus): string {
  switch (status) {
    case "pass":
      return "通过";
    case "warning":
      return "需注意";
    case "fail":
      return "未通过";
    default:
      return "未检测";
  }
}
