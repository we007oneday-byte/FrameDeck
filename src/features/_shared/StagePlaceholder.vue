<script setup lang="ts">
/**
 * 阶段占位视图：用于尚未实现的模块。
 * 明确声明“当前没有实现”，不使用 mock 数据伪装功能（FD-FE-001 第 11 章）。
 */
import FdStatusBadge from "@/components/ui/FdStatusBadge.vue";

defineProps<{
  title: string;
  stage: string;
  workPackages: string[];
  description: string;
  scope: string[];
}>();
</script>

<template>
  <div class="fd-view stage">
    <header class="stage__head">
      <h1 class="fd-page-title">{{ title }}</h1>
      <FdStatusBadge tone="neutral" :label="`待实现 · ${stage}`" />
    </header>

    <section class="fd-panel stage__body">
      <p class="stage__desc">{{ description }}</p>

      <div class="stage__meta">
        <span class="fd-text-micro">对应工作包</span>
        <ul class="stage__wp">
          <li v-for="wp in workPackages" :key="wp" class="fd-mono stage__wp-item">{{ wp }}</li>
        </ul>
      </div>

      <div class="stage__meta">
        <span class="fd-text-micro">实现后将包含</span>
        <ul class="stage__list">
          <li v-for="item in scope" :key="item">{{ item }}</li>
        </ul>
      </div>
    </section>
  </div>
</template>

<style scoped>
.stage {
  display: flex;
  flex-direction: column;
  gap: var(--fd-space-5);
}

.stage__head {
  display: flex;
  align-items: center;
  gap: var(--fd-space-3);
}

.stage__body {
  display: flex;
  flex-direction: column;
  gap: var(--fd-space-5);
  padding: var(--fd-space-6);
  max-width: 860px;
}

.stage__desc {
  font-size: var(--fd-text-body);
  line-height: 1.7;
  color: var(--fd-text-secondary);
}

.stage__meta {
  display: flex;
  flex-direction: column;
  gap: var(--fd-space-2);
}

.stage__wp {
  display: flex;
  flex-wrap: wrap;
  gap: var(--fd-space-2);
}

.stage__wp-item {
  padding: 2px var(--fd-space-2);
  border: 1px solid var(--fd-border);
  border-radius: var(--fd-radius-sm);
  background-color: var(--fd-bg-surface);
  font-size: var(--fd-text-micro);
  color: var(--fd-text-secondary);
}

.stage__list {
  display: flex;
  flex-direction: column;
  gap: var(--fd-space-1);
  padding-left: var(--fd-space-4);
  list-style: disc;
  font-size: var(--fd-text-aux);
  line-height: 1.7;
  color: var(--fd-text-secondary);
}

.stage__list li::marker {
  color: var(--fd-text-muted);
}
</style>
