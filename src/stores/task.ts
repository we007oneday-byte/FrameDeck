import { defineStore } from "pinia";
import { computed, ref } from "vue";
import type { TaskStatus } from "@/types/domain";

export interface TaskSummaryView {
  taskId: string;
  projectName: string;
  status: TaskStatus;
  stage?: string;
  progress?: number;
  elapsedMs: number;
}

/**
 * 任务中心状态。真实任务必须来自后端 list_tasks / task:* 事件（BE-WP08）。
 * S1 阶段保留空集合，禁止注入 mock 进度。
 */
export const useTaskStore = defineStore("task", () => {
  const tasks = ref<TaskSummaryView[]>([]);

  const runningCount = computed(
    () => tasks.value.filter((t) => t.status === "running" || t.status === "preparing").length,
  );

  const queuedCount = computed(() => tasks.value.filter((t) => t.status === "queued").length);

  return { tasks, runningCount, queuedCount };
});
