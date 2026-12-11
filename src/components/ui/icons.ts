/**
 * 线性图标路径表（24×24 视框，stroke 1.6）
 * 依据 FD-FE-001 3.3：统一 16px 常规 / 18px 重要操作 / 20px 空状态
 * 自研内联 SVG，不引入第三方图标库。
 */
export type IconName =
  | "home"
  | "folder"
  | "layers"
  | "list"
  | "cpu"
  | "box"
  | "file-text"
  | "settings"
  | "chevron-left"
  | "chevron-right"
  | "chevron-down"
  | "check"
  | "alert"
  | "x"
  | "info"
  | "plus"
  | "search"
  | "refresh"
  | "play"
  | "pause"
  | "stop"
  | "trash"
  | "download"
  | "upload"
  | "clock"
  | "film"
  | "image"
  | "music"
  | "grid"
  | "rows"
  | "filter"
  | "more"
  | "copy"
  | "external"
  | "database"
  | "terminal"
  | "shield"
  | "palette"
  | "keyboard"
  | "sparkles"
  | "target"
  | "zap";

export const iconPaths: Record<IconName, string> = {
  home: "M3 10.5 12 3l9 7.5M5.5 9.5V20h13V9.5",
  folder: "M3 7.5A2 2 0 0 1 5 5.5h4l2 2.5h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z",
  layers: "m12 3 9 5-9 5-9-5 9-5Zm9 9-9 5-9-5m18 4-9 5-9-5",
  list: "M8 6h13M8 12h13M8 18h13M3.5 6h.01M3.5 12h.01M3.5 18h.01",
  cpu: "M6 6h12v12H6zM9.5 9.5h5v5h-5zM12 3v3m0 12v3M3 12h3m12 0h3",
  box: "m12 3 8.5 4.5v9L12 21l-8.5-4.5v-9L12 3Zm0 0v18m8.5-13.5L12 12 3.5 7.5",
  "file-text":
    "M14 3v5h5M14 3H7a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V8l-5-5ZM9 13h6M9 17h4",
  settings:
    "M12 15.5a3.5 3.5 0 1 0 0-7 3.5 3.5 0 0 0 0 7Zm8-3.5a8 8 0 0 0-.1-1.2l2-1.5-2-3.5-2.3 1a8 8 0 0 0-2-1.2L15.2 3H8.8l-.4 2.6a8 8 0 0 0-2 1.2l-2.3-1-2 3.5 2 1.5a8 8 0 0 0 0 2.4l-2 1.5 2 3.5 2.3-1a8 8 0 0 0 2 1.2l.4 2.6h6.4l.4-2.6a8 8 0 0 0 2-1.2l2.3 1 2-3.5-2-1.5c.1-.4.1-.8.1-1.2Z",
  "chevron-left": "m14 6-6 6 6 6",
  "chevron-right": "m10 6 6 6-6 6",
  "chevron-down": "m6 10 6 6 6-6",
  check: "m4 12.5 5 5L20 6.5",
  alert: "M12 4 2.5 20h19L12 4Zm0 6v5m0 3h.01",
  x: "M6 6l12 12M18 6 6 18",
  info: "M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18Zm0-13h.01M11 12h1v5h1",
  plus: "M12 5v14M5 12h14",
  search: "M11 4a7 7 0 1 0 0 14 7 7 0 0 0 0-14Zm5 12 4.5 4.5",
  refresh: "M20 11a8 8 0 1 0-2.5 6.4M20 5v6h-6",
  play: "M7 4.5 19 12 7 19.5z",
  pause: "M9 5v14M15 5v14",
  stop: "M6 6h12v12H6z",
  trash: "M4 7h16M9 7V5h6v2m-8 0 1 13h8l1-13M10 11v6M14 11v6",
  download: "M12 4v11m0 0 4-4m-4 4-4-4M4 19h16",
  upload: "M12 20V9m0 0 4 4m-4-4-4 4M4 5h16",
  clock: "M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18Zm0-13v5l3.5 2",
  film: "M3 5h18v14H3zM7.5 5v14M16.5 5v14M3 12h18",
  image: "M3.5 5h17v14h-17zM8 11a1.5 1.5 0 1 0 0-3 1.5 1.5 0 0 0 0 3Zm11.5 5-5-5-6.5 7",
  music: "M9 18V6l10-2v12M9 18a2.5 2.5 0 1 1-5 0 2.5 2.5 0 0 1 5 0Zm10-2a2.5 2.5 0 1 1-5 0 2.5 2.5 0 0 1 5 0Z",
  grid: "M4 4h7v7H4zM13 4h7v7h-7zM4 13h7v7H4zM13 13h7v7h-7z",
  rows: "M4 6h16M4 12h16M4 18h16",
  filter: "M4 5h16l-6 7v7l-4-2v-5z",
  more: "M6 12h.01M12 12h.01M18 12h.01",
  copy: "M9 9V5h10v10h-4M5 9h10v10H5z",
  external: "M14 4h6v6M20 4l-9 9M18 14v5H5V6h5",
  database:
    "M4 6c0-1.7 3.6-3 8-3s8 1.3 8 3-3.6 3-8 3-8-1.3-8-3Zm0 0v12c0 1.7 3.6 3 8 3s8-1.3 8-3V6M4 12c0 1.7 3.6 3 8 3s8-1.3 8-3",
  terminal: "M4 5h16v14H4zM7.5 10l2.5 2-2.5 2M13 14h4",
  shield: "M12 3l8 3v6c0 4.5-3.4 7.6-8 9-4.6-1.4-8-4.5-8-9V6z",
  palette:
    "M12 21a9 9 0 1 1 9-9c0 2.2-1.8 3-3.5 3H16a2 2 0 0 0-1.4 3.4c.5.6.1 1.6-.7 1.6H12Zm-4.5-9h.01M10 7.5h.01M14.5 7.5h.01",
  keyboard: "M3 7h18v10H3zM7 11h.01M11 11h.01M15 11h.01M8 14h8",
  sparkles:
    "M12 3l1.8 4.7L18.5 9l-4.7 1.8L12 15.5l-1.8-4.7L5.5 9l4.7-1.3L12 3ZM18 15l.9 2.1 2.1.9-2.1.9L18 21l-.9-2.1-2.1-.9 2.1-.9L18 15Z",
  target:
    "M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18Zm0-4.5a4.5 4.5 0 1 0 0-9 4.5 4.5 0 0 0 0 9ZM12 13a1 1 0 1 0 0-2 1 1 0 0 0 0 2Z",
  zap: "M13 3 5 14h6l-1 7 8-11h-6z",
};
