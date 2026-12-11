<script setup lang="ts">
import { computed, ref } from "vue";
import { useRouter } from "vue-router";
import FdButton from "@/components/ui/FdButton.vue";
import FdDrawer from "@/components/ui/FdDrawer.vue";
import FdEmptyState from "@/components/ui/FdEmptyState.vue";
import FdIcon from "@/components/ui/FdIcon.vue";
import FdPanel from "@/components/ui/FdPanel.vue";
import FdProgress from "@/components/ui/FdProgress.vue";
import FdSearchInput from "@/components/ui/FdSearchInput.vue";
import FdStatusBadge from "@/components/ui/FdStatusBadge.vue";
import FdTabs from "@/components/ui/FdTabs.vue";
import { useEngineStore } from "@/stores/engine";
import { useTaskStore, type TaskSummaryView } from "@/stores/task";
import type { TaskStatus } from "@/types/domain";

const router = useRouter();
const tasks = useTaskStore();
const engine = useEngineStore();

const tab = ref("queue");
const keyword = ref("");
const detail = ref<TaskSummaryView | null>(null);

const tabs = computed(() => [
  { key: "queue", label: "队列", count: tasks.queuedCount + tasks.runningCount },
  { key: "history", label: "历史", count: historyTasks.value.length },
]);

const historyStatuses: TaskStatus[] = ["succeeded", "failed", "cancelled", "interrupted"];

const historyTasks = computed(() =>
  tasks.tasks.filter((item) => historyStatuses.includes(item.status)),
);

const activeTasks = computed(() =>
  tasks.tasks.filter((item) => !historyStatuses.includes(item.status)),
);

const visibleTasks = computed(() => {
  const source = tab.value === "queue" ? activeTasks.value : historyTasks.value;
  const text = keyword.value.trim().toLowerCase();
  if (!text) return source;
  return source.filter(
    (item) =>
      item.projectName.toLowerCase().includes(text) || item.taskId.toLowerCase().includes(text),
  );
});

const stats = computed(() => [
  { key: "queued", label: "排队中", value: tasks.queuedCount, tone: "info" as const },
  { key: "running", label: "运行中", value: tasks.runningCount, tone: "brand" as const },
  {
    key: "succeeded",
    label: "已完成",
    value: tasks.tasks.filter((t) => t.status === "succeeded").length,
    tone: "success" as const,
  },
  {
    key: "failed",
    label: "失败",
    value: tasks.tasks.filter((t) => t.status === "failed").length,
    tone: "danger" as const,
  },
]);

const statusLabel: Record<TaskStatus, string> = {
  queued: "排队中",
  preparing: "准备中",
  running: "生成中",
  cancelling: "取消中",
  succeeded: "已完成",
  failed: "失败",
  cancelled: "已取消",
  interrupted: "已中断",
  recovering: "恢复中",
};

function statusTone(status: TaskStatus): "success" | "warning" | "danger" | "info" | "neutral" {
  switch (status) {
    case "succeeded":
      return "success";
    case "running":
    case "preparing":
      return "info";
    case "queued":
    case "cancelling":
    case "recovering":
      return "warning";
    case "failed":
    case "interrupted":
      return "danger";
    default:
      return "neutral";
  }
}

function formatElapsed(ms: number): string {
  if (ms <= 0) return "—";
  const total = Math.round(ms / 1000);
  const minutes = Math.floor(total / 60);
  const seconds = total % 60;
  return minutes > 0 ? `${minutes}m ${seconds}s` : `${seconds}s`;
}
</script>

<template>
  <div class="fd-view tasks">
    <header class="tasks__head">
      <div>
        <h1 class="fd-page-title">任务中心</h1>
        <p class="fd-text-aux">
          所有生成任务在此排队、推进与留档；进度来自引擎回调，未接通时不显示任何推测值。
        </p>
      </div>
      <div class="fd-toolbar">
        <FdButton
          variant="secondary"
          :disabled="!engine.needsInstall || tasks.runningCount === 0"
          disabled-reason="当前没有可暂停的运行中任务"
        >
          <FdIcon name="pause" :size="16" />
          暂停队列
        </FdButton>
        <FdButton variant="ghost" disabled disabled-reason="批量清理依赖任务服务（BE-WP08）">
          <FdIcon name="trash" :size="16" />
          清理历史
        </FdButton>
      </div>
    </header>

    <div class="tasks__stats">
      <article v-for="item in stats" :key="item.key" class="fd-panel tasks__stat">
        <span class="fd-text-micro">{{ item.label }}</span>
        <span class="fd-mono tasks__stat-value" :class="`tasks__stat-value--${item.tone}`">
          {{ item.value }}
        </span>
      </article>
    </div>

    <FdPanel flush>
      <div class="tasks__bar">
        <FdTabs v-model="tab" :items="tabs" />
        <FdSearchInput v-model="keyword" placeholder="搜索项目或任务 ID" width="240px" />
      </div>

      <div class="tasks__body">
        <table v-if="visibleTasks.length > 0" class="fd-table">
          <thead>
            <tr>
              <th>任务</th>
              <th>项目</th>
              <th>状态</th>
              <th>进度</th>
              <th>耗时</th>
              <th />
            </tr>
          </thead>
          <tbody>
            <tr v-for="item in visibleTasks" :key="item.taskId">
              <td>
                <button type="button" class="tasks__link fd-mono" @click="detail = item">
                  {{ item.taskId }}
                </button>
                <p v-if="item.stage" class="fd-text-micro">{{ item.stage }}</p>
              </td>
              <td>{{ item.projectName }}</td>
              <td>
                <FdStatusBadge :tone="statusTone(item.status)" :label="statusLabel[item.status]" />
              </td>
              <td class="tasks__progress-cell">
                <FdProgress
                  :value="item.progress ?? null"
                  :tone="item.status === 'failed' ? 'danger' : 'brand'"
                />
                <span class="fd-mono fd-text-micro">{{ item.progress === undefined ? "—" : `${item.progress}%` }}</span>
              </td>
              <td class="fd-mono">{{ formatElapsed(item.elapsedMs) }}</td>
              <td class="tasks__row-actions">
                <FdButton size="sm" variant="ghost" @click="detail = item">详情</FdButton>
              </td>
            </tr>
          </tbody>
        </table>

        <FdEmptyState
          v-else
          icon="list"
          :title="keyword ? '没有匹配的任务' : tab === 'queue' ? '队列为空' : '还没有历史记录'"
          :description="
            keyword
              ? '换个关键词试试，搜索会匹配项目名与任务 ID。'
              : tab === 'queue'
                ? '任务由工作台的生成操作创建。任务服务（BE-WP08）接入后，排队与运行状态会实时出现在这里。'
                : '任务结束后会归档到历史，保留参数、耗时与失败原因，便于复现。'
          "
          :action-label="tab === 'queue' ? '去工作台' : undefined"
          @action="router.push('/workspace')"
        />
      </div>
    </FdPanel>

    <FdDrawer
      :open="detail !== null"
      title="任务详情"
      :subtitle="detail?.taskId"
      width="420px"
      @close="detail = null"
    >
      <template v-if="detail">
        <FdStatusBadge :tone="statusTone(detail.status)" :label="statusLabel[detail.status]" />

        <dl class="tasks__detail">
          <div>
            <dt class="fd-text-micro">项目</dt>
            <dd>{{ detail.projectName }}</dd>
          </div>
          <div>
            <dt class="fd-text-micro">阶段</dt>
            <dd>{{ detail.stage ?? "—" }}</dd>
          </div>
          <div>
            <dt class="fd-text-micro">进度</dt>
            <dd class="fd-mono">{{ detail.progress === undefined ? "—" : `${detail.progress}%` }}</dd>
          </div>
          <div>
            <dt class="fd-text-micro">耗时</dt>
            <dd class="fd-mono">{{ formatElapsed(detail.elapsedMs) }}</dd>
          </div>
        </dl>

        <FdPanel title="生成参数" dense>
          <p class="tasks__hint">
            参数快照随任务记录一起持久化，包含模型、分辨率、帧数、采样步数与随机种子。
            任务服务接入前不展示占位数值。
          </p>
        </FdPanel>

        <FdPanel title="执行日志" dense>
          <p class="tasks__hint">引擎 stdout/stderr 会按任务切分写入日志文件，可在此查看尾部输出。</p>
        </FdPanel>

        <div class="tasks__detail-actions">
          <FdButton
            variant="secondary"
            disabled
            disabled-reason="重试依赖任务服务（BE-WP08）"
          >
            重试
          </FdButton>
          <FdButton variant="danger" disabled disabled-reason="取消依赖任务服务（BE-WP08）">
            取消任务
          </FdButton>
        </div>
      </template>
    </FdDrawer>
  </div>
</template>

<style scoped>
.tasks {
  display: flex;
  flex-direction: column;
  gap: var(--fd-space-4);
}

.tasks__head {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: var(--fd-space-4);
}

.tasks__stats {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(150px, 1fr));
  gap: var(--fd-space-3);
}

.tasks__stat {
  display: flex;
  flex-direction: column;
  gap: var(--fd-space-1);
  padding: var(--fd-space-3) var(--fd-space-4);
}

.tasks__stat-value {
  font-size: var(--fd-text-title);
  font-weight: 600;
  color: var(--fd-text-primary);
  line-height: 1.2;
}

.tasks__stat-value--brand {
  color: var(--fd-brand);
}

.tasks__stat-value--success {
  color: var(--fd-success);
}

.tasks__stat-value--danger {
  color: var(--fd-danger);
}

.tasks__stat-value--info {
  color: var(--fd-info);
}

.tasks__bar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--fd-space-3);
  padding: var(--fd-space-3) var(--fd-space-4);
  border-bottom: 1px solid var(--fd-border);
  flex-wrap: wrap;
}

.tasks__body {
  padding: var(--fd-space-3) var(--fd-space-4) var(--fd-space-4);
}

.tasks__link {
  color: var(--fd-brand);
  font-size: var(--fd-text-aux);
}

.tasks__link:hover {
  text-decoration: underline;
}

.tasks__progress-cell {
  display: flex;
  align-items: center;
  gap: var(--fd-space-2);
  min-width: 140px;
}

.tasks__row-actions {
  text-align: right;
}

.tasks__detail {
  display: flex;
  flex-direction: column;
  gap: var(--fd-space-2);
  margin: 0;
}

.tasks__detail div {
  display: flex;
  align-items: baseline;
  justify-content: space-between;
  gap: var(--fd-space-2);
  padding-bottom: var(--fd-space-2);
  border-bottom: 1px solid var(--fd-border);
}

.tasks__detail dd {
  margin: 0;
  font-size: var(--fd-text-aux);
  color: var(--fd-text-primary);
}

.tasks__hint {
  font-size: var(--fd-text-micro);
  color: var(--fd-text-muted);
  line-height: 1.7;
}

.tasks__detail-actions {
  display: flex;
  gap: var(--fd-space-2);
  margin-top: auto;
  padding-top: var(--fd-space-3);
}
</style>
