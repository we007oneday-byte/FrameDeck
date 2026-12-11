import { describe, expect, it } from "vitest";
import { formatBytes, formatDateTime, formatElapsed } from "@/utils/format";

describe("formatBytes", () => {
  it("按 1024 进制换算，未知体积显示占位符而不是 0", () => {
    expect(formatBytes(605254808)).toBe("577.2 MB");
    expect(formatBytes(20970379616)).toBe("19.53 GB");
    expect(formatBytes(undefined)).toBe("—");
    expect(formatBytes(null)).toBe("—");
  });

  it("小于 1KB 时直接用字节", () => {
    expect(formatBytes(0)).toBe("0 B");
    expect(formatBytes(1023)).toBe("1023 B");
  });
});

describe("formatDateTime", () => {
  it("非法输入原样返回，空值返回占位符", () => {
    expect(formatDateTime(undefined)).toBe("—");
    expect(formatDateTime("not-a-date")).toBe("not-a-date");
  });
});

describe("formatElapsed", () => {
  it("0 或负值视为未知", () => {
    expect(formatElapsed(0)).toBe("—");
    expect(formatElapsed(-1)).toBe("—");
    expect(formatElapsed(72_000)).toBe("1 分 12 秒");
    expect(formatElapsed(9_000)).toBe("9 秒");
  });
});
