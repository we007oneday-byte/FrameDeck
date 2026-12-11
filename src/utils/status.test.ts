import { describe, expect, it } from "vitest";
import { checkLabel, checkTone } from "@/utils/status";

describe("checkTone / checkLabel", () => {
  it("未检测状态不得映射为成功色", () => {
    expect(checkTone("unknown")).toBe("neutral");
    expect(checkLabel("unknown")).toBe("未检测");
  });

  it("四态一一对应", () => {
    expect(checkTone("pass")).toBe("success");
    expect(checkTone("warning")).toBe("warning");
    expect(checkTone("fail")).toBe("danger");
    expect(checkLabel("pass")).toBe("通过");
    expect(checkLabel("warning")).toBe("需注意");
    expect(checkLabel("fail")).toBe("未通过");
  });

  it("状态标签必须带文字，不能只靠颜色", () => {
    for (const status of ["pass", "warning", "fail", "unknown"] as const) {
      expect(checkLabel(status).length).toBeGreaterThan(0);
    }
  });
});
