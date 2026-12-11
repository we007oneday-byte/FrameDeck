<script setup lang="ts">
import { computed } from "vue";
import { useAppStore } from "@/stores/app";
import { useEngineStore } from "@/stores/engine";
import { useTaskStore } from "@/stores/task";

const app = useAppStore();
const engine = useEngineStore();
const tasks = useTaskStore();

const version = computed(() => app.appInfo?.version ?? "0.1.0");
const backendText = computed(() => {
  switch (app.backendState) {
    case "ready":
      return "后端在线";
    case "error":
      return "后端离线";
    case "checking":
      return "检查中";
    default:
      return "未连接";
  }
});
</script>

<template>
  <footer class="statusbar">
    <div class="statusbar__group">
      <span
        class="statusbar__dot"
        :class="`statusbar__dot--${app.backendState}`"
        aria-hidden="true"
      />
      <span>{{ backendText }}</span>
      <span class="statusbar__sep" aria-hidden="true" />
      <span>{{ engine.label }}</span>
      <span class="statusbar__sep" aria-hidden="true" />
      <span>任务 {{ tasks.runningCount }} 运行 / {{ tasks.queuedCount }} 排队</span>
    </div>

    <div class="statusbar__group">
      <span class="fd-mono">v{{ version }}</span>
      <span class="statusbar__sep" aria-hidden="true" />
      <span>本地模式 · 无云端上传</span>
    </div>
  </footer>
</template>

<style scoped>
.statusbar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  height: var(--fd-statusbar-height);
  flex: none;
  padding: 0 var(--fd-space-4);
  background-color: var(--fd-bg-sidebar);
  border-top: 1px solid var(--fd-border);
  font-size: var(--fd-text-micro);
  color: var(--fd-text-muted);
}

.statusbar__group {
  display: flex;
  align-items: center;
  gap: var(--fd-space-2);
}

.statusbar__dot {
  width: 6px;
  height: 6px;
  border-radius: 50%;
  background-color: var(--fd-text-muted);
}

.statusbar__dot--ready {
  background-color: var(--fd-success);
}

.statusbar__dot--error {
  background-color: var(--fd-danger);
}

.statusbar__dot--checking {
  background-color: var(--fd-info);
}

.statusbar__sep {
  width: 1px;
  height: 10px;
  background-color: var(--fd-border);
}
</style>
