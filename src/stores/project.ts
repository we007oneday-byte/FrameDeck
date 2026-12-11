import { defineStore } from "pinia";
import { ref } from "vue";

export interface ProjectSummaryView {
  projectId: string;
  name: string;
  rootPath: string;
  updatedAt: string;
  thumbnailUrl?: string;
  missingAssets: number;
}

/**
 * 项目索引。真实数据来自 project 命令域（BE-WP04）。
 * 当前为空集合：首页据此展示空状态，不展示示例项目。
 */
export const useProjectStore = defineStore("project", () => {
  const projects = ref<ProjectSummaryView[]>([]);
  const loading = ref(false);

  return { projects, loading };
});
