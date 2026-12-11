<script setup lang="ts">
import { computed, onMounted } from "vue";
import { useRouter } from "vue-router";
import FdButton from "@/components/ui/FdButton.vue";
import FdEmptyState from "@/components/ui/FdEmptyState.vue";
import FdIcon from "@/components/ui/FdIcon.vue";
import FdPanel from "@/components/ui/FdPanel.vue";
import FdStatusBadge from "@/components/ui/FdStatusBadge.vue";
import type { IconName } from "@/components/ui/icons";
import { useAppStore } from "@/stores/app";
import { useEngineStore } from "@/stores/engine";
import { useProjectStore } from "@/stores/project";
import { useTaskStore } from "@/stores/task";
import { checkLabel, checkTone } from "@/utils/status";

const router = useRouter();
const app = useAppStore();
const engine = useEngineStore();
const projects = useProjectStore();
const tasks = useTaskStore();

const env = computed(() => app.environment);

const backendTone = computed(() => {
  switch (app.backendState) {
    case "ready":
      return "success" as const;
    case "error":
      return "danger" as const;
    case "checking":
      return "info" as const;
    default:
      return "neutral" as const;
  }
});

const backendLabel = computed(() => {
  switch (app.backendState) {
    case "ready":
      return "后端已连接";
    case "error":
      return "后端连接失败";
    case "checking":
      return "正在检查";
    default:
      return "未检查";
  }
});

const engineTone = computed(() => {
  switch (engine.state) {
    case "ready":
      return "success" as const;
    case "error":
      return "danger" as const;
    case "not_found":
      return "warning" as const;
    default:
      return "neutral" as const;
  }
});

/** 首页只展示需要关注的项目，全量清单在「模型与引擎」页 */
const attentionChecks = computed(
  () => env.value?.checks.filter((check) => check.status !== "pass") ?? [],
);

const highlightChecks = computed(
  () => env.value?.checks.filter((check) => ["os-platform", "gpu-driver", "webview2-runtime"].includes(check.id)) ?? [],
);

const mediaChecks = computed(
  () => env.value?.checks.filter((check) => check.id.startsWith("media-")) ?? [],
);

const shortcuts: { key: string; label: string; desc: string; icon: IconName; to: string }[] = [
  { key: "workspace", label: "创作工作台", desc: "画布、素材库与时间线", icon: "layers", to: "/workspace" },
  { key: "tasks", label: "任务中心", desc: "队列进度与历史记录", icon: "list", to: "/tasks" },
  { key: "engine", label: "模型与引擎", desc: "引擎定位与硬件能力", icon: "cpu", to: "/engine" },
  { key: "logs", label: "日志与诊断", desc: "运行日志与问题定位", icon: "terminal", to: "/logs" },
];

onMounted(() => {
  if (app.backendState === "unknown") void app.bootstrap();
  // 每次进入首页都重新发现引擎：引导完成或外部登记路径后，store 可能仍是旧状态。
  if (!engine.discovering) void engine.discover();
});

function refreshStatus(): void {
  void app.bootstrap();
  void engine.discover();
}
</script>

<template>
  <div class="fd-view home">
    <header class="home__header">
      <div>
        <p class="fd-text-micro">FRAMEDECK · 帧导台</p>
        <h1 class="fd-page-title">本地 AI 视频创作工作站</h1>
        <p class="fd-text-aux">
          剧本、分镜、素材、生成与时间线在同一处协同；所有推理都在本机完成。
        </p>
      </div>
      <div class="home__actions">
        <FdButton variant="secondary" @click="router.push('/projects')">
          <FdIcon name="folder" :size="16" />
          打开项目
        </FdButton>
        <FdButton variant="primary" @click="router.push('/projects')">
          <FdIcon name="plus" :size="16" />
          新建项目
        </FdButton>
      </div>
    </header>

    <section v-if="engine.needsInstall" class="home__notice">
      <div class="home__notice-text">
        <FdIcon name="alert" :size="16" />
        <span>未检测到 Tela 引擎。浏览、编辑与排版不受影响，生成任务不可用。</span>
      </div>
      <FdButton size="sm" variant="secondary" @click="router.push('/setup')">
        打开安装引导
      </FdButton>
    </section>

    <!-- 快捷入口 -->
    <section class="home__shortcuts">
      <button
        v-for="item in shortcuts"
        :key="item.key"
        type="button"
        class="fd-panel home__shortcut"
        @click="router.push(item.to)"
      >
        <span class="home__shortcut-icon">
          <FdIcon :name="item.icon" :size="18" />
        </span>
        <span class="home__shortcut-text">
          <span class="home__shortcut-label">{{ item.label }}</span>
          <span class="fd-text-micro">{{ item.desc }}</span>
        </span>
        <FdIcon name="chevron-right" :size="16" class="home__shortcut-arrow" />
      </button>
    </section>

    <section class="home__grid">
      <FdPanel title="运行状态" subtitle="来自本机真实探测，未接入的项显示为未检测。">
        <template #actions>
          <FdStatusBadge :tone="backendTone" :label="backendLabel" />
          <FdButton size="sm" variant="ghost" :loading="app.backendState === 'checking' || engine.discovering" @click="refreshStatus">
            重新检测
          </FdButton>
        </template>

        <p v-if="app.lastError" class="home__error">
          <FdIcon name="alert" :size="16" />
          {{ app.lastError }}
        </p>

        <div class="home__status-row">
          <div class="home__status-cell">
            <span class="fd-text-micro">引擎</span>
            <FdStatusBadge :tone="engineTone" :label="engine.label" />
          </div>
          <div class="home__status-cell">
            <span class="fd-text-micro">任务</span>
            <span class="fd-mono home__status-value">
              {{ tasks.runningCount }} 运行 / {{ tasks.queuedCount }} 排队
            </span>
          </div>
          <div class="home__status-cell">
            <span class="fd-text-micro">媒体工具</span>
            <span class="home__status-value">
              {{ mediaChecks.every((c) => c.status === "pass") && mediaChecks.length > 0 ? "已就绪" : "待检查" }}
            </span>
          </div>
        </div>

        <ul class="home__checks">
          <li v-for="check in highlightChecks" :key="check.id" class="home__check">
            <div class="home__check-main">
              <span>{{ check.label }}</span>
              <span v-if="check.value" class="fd-mono home__check-value">{{ check.value }}</span>
            </div>
            <FdStatusBadge :tone="checkTone(check.status)" :label="checkLabel(check.status)" />
          </li>
        </ul>

        <div v-if="attentionChecks.length > 0" class="home__attention">
          <p class="home__attention-title">
            <FdIcon name="alert" :size="16" />
            {{ attentionChecks.length }} 项需要关注
          </p>
          <ul class="home__attention-list">
            <li v-for="check in attentionChecks" :key="check.id">
              <span class="fd-text-aux">{{ check.label }}</span>
              <span v-if="check.message" class="fd-text-micro">{{ check.message }}</span>
            </li>
          </ul>
        </div>

        <template #footer>
          <span class="fd-text-micro">
            {{ env ? `${env.checks.length} 项检查 · ${new Date(env.detected_at).toLocaleString()}` : "尚未检测" }}
          </span>
          <FdButton size="sm" variant="ghost" @click="router.push('/engine')">查看全部</FdButton>
        </template>
      </FdPanel>

      <FdPanel title="本机目录" subtitle="路径由后端解析，可写性来自真实写入探针。">
        <ul class="home__dirs">
          <li v-for="dir in env?.directories ?? []" :key="dir.path" class="home__dir">
            <div class="home__dir-head">
              <span class="home__dir-label">{{ dir.label }}</span>
              <FdStatusBadge
                :tone="dir.writable ? 'success' : 'danger'"
                :label="dir.writable ? '可写' : '不可写'"
              />
            </div>
            <span class="fd-mono home__dir-path" data-selectable>{{ dir.path }}</span>
          </li>
        </ul>
        <p v-if="!env" class="fd-text-micro">正在读取本机环境信息…</p>

        <template #footer>
          <span class="fd-text-micro">目录修改随 BE-WP03 落库后开放</span>
          <FdButton size="sm" variant="ghost" @click="router.push('/settings')">打开设置</FdButton>
        </template>
      </FdPanel>
    </section>

    <FdPanel title="最近项目">
      <template #actions>
        <FdButton size="sm" variant="ghost" @click="router.push('/projects')">全部项目</FdButton>
      </template>

      <FdEmptyState
        v-if="projects.projects.length === 0"
        icon="folder"
        title="还没有任何项目"
        description="项目索引由项目服务（BE-WP03）建立。接入后这里会显示最近编辑的项目、缩略图与缺失素材提示。"
        action-label="前往项目页"
        @action="router.push('/projects')"
      />
    </FdPanel>
  </div>
</template>

<style scoped>
.home {
  display: flex;
  flex-direction: column;
  gap: var(--fd-space-4);
}

.home__header {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: var(--fd-space-4);
}

.home__actions {
  display: flex;
  gap: var(--fd-space-2);
}

.home__notice {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--fd-space-4);
  padding: var(--fd-space-3) var(--fd-space-4);
  border: 1px solid var(--fd-warning);
  border-radius: var(--fd-radius-control);
  background-color: var(--fd-warning-soft);
  color: var(--fd-warning);
  font-size: var(--fd-text-aux);
}

.home__notice-text {
  display: flex;
  align-items: center;
  gap: var(--fd-space-2);
}

.home__shortcuts {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(200px, 1fr));
  gap: var(--fd-space-3);
}

.home__shortcut {
  display: flex;
  align-items: center;
  gap: var(--fd-space-3);
  padding: var(--fd-space-4);
  text-align: left;
  transition: border-color var(--fd-motion-fast) var(--fd-ease-out);
}

.home__shortcut:hover {
  border-color: var(--fd-border-strong);
}

.home__shortcut-icon {
  display: grid;
  place-items: center;
  width: 32px;
  height: 32px;
  flex: none;
  border-radius: var(--fd-radius-control);
  background-color: var(--fd-brand-soft);
  color: var(--fd-brand);
}

.home__shortcut-text {
  display: flex;
  flex-direction: column;
  gap: 2px;
  min-width: 0;
}

.home__shortcut-label {
  font-size: var(--fd-text-body);
  color: var(--fd-text-primary);
  font-weight: 500;
}

.home__shortcut-arrow {
  margin-left: auto;
  color: var(--fd-text-muted);
}

.home__grid {
  display: grid;
  grid-template-columns: minmax(0, 1.5fr) minmax(0, 1fr);
  gap: var(--fd-space-4);
  align-items: start;
}

.home__error {
  display: flex;
  align-items: center;
  gap: var(--fd-space-2);
  padding: var(--fd-space-2) var(--fd-space-3);
  border-radius: var(--fd-radius-control);
  background-color: var(--fd-danger-soft);
  color: var(--fd-danger);
  font-size: var(--fd-text-aux);
}

.home__status-row {
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  gap: var(--fd-space-3);
  padding: var(--fd-space-3);
  border-radius: var(--fd-radius-control);
  background-color: var(--fd-bg-app);
  border: 1px solid var(--fd-border);
}

.home__status-cell {
  display: flex;
  flex-direction: column;
  gap: var(--fd-space-1);
  min-width: 0;
}

.home__status-value {
  font-size: var(--fd-text-aux);
  color: var(--fd-text-secondary);
}

.home__checks {
  display: flex;
  flex-direction: column;
}

.home__check {
  display: grid;
  grid-template-columns: minmax(0, 1fr) auto;
  align-items: center;
  gap: var(--fd-space-2) var(--fd-space-3);
  padding: var(--fd-space-2) 0;
  border-bottom: 1px solid var(--fd-border);
}

.home__check:last-child {
  border-bottom: none;
}

.home__check-main {
  display: flex;
  align-items: baseline;
  gap: var(--fd-space-2);
  min-width: 0;
  font-size: var(--fd-text-aux);
  color: var(--fd-text-primary);
}

.home__check-value {
  font-size: var(--fd-text-micro);
  color: var(--fd-text-secondary);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.home__attention {
  display: flex;
  flex-direction: column;
  gap: var(--fd-space-2);
  padding: var(--fd-space-3);
  border-radius: var(--fd-radius-control);
  border: 1px solid var(--fd-warning);
  background-color: var(--fd-warning-soft);
}

.home__attention-title {
  display: flex;
  align-items: center;
  gap: var(--fd-space-2);
  font-size: var(--fd-text-aux);
  color: var(--fd-warning);
}

.home__attention-list {
  display: flex;
  flex-direction: column;
  gap: var(--fd-space-1);
}

.home__attention-list li {
  display: flex;
  flex-direction: column;
  gap: 1px;
}

.home__dirs {
  display: flex;
  flex-direction: column;
  gap: var(--fd-space-3);
}

.home__dir {
  display: flex;
  flex-direction: column;
  gap: 2px;
  min-width: 0;
}

.home__dir-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--fd-space-2);
}

.home__dir-label {
  font-size: var(--fd-text-aux);
  color: var(--fd-text-secondary);
  white-space: nowrap;
}

.home__dir-path {
  font-size: var(--fd-text-micro);
  color: var(--fd-text-muted);
  overflow-wrap: anywhere;
  min-width: 0;
}

@media (max-width: 1280px) {
  .home__grid {
    grid-template-columns: minmax(0, 1fr);
  }
}
</style>
