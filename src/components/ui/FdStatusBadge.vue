<script setup lang="ts">
/**
 * 状态标签：颜色 + 文字 + 图标三重表达，满足 FE-008 不依赖颜色的要求
 */
import { computed } from "vue";
import FdIcon from "./FdIcon.vue";
import type { BadgeTone } from "@/utils/status";

const props = withDefaults(
  defineProps<{
    tone?: BadgeTone;
    label: string;
  }>(),
  { tone: "neutral" },
);

const iconName = computed(() => {
  switch (props.tone) {
    case "success":
      return "check" as const;
    case "warning":
    case "danger":
      return "alert" as const;
    case "info":
      return "info" as const;
    default:
      return null;
  }
});
</script>

<template>
  <span class="fd-badge" :class="`fd-badge--${tone}`">
    <FdIcon v-if="iconName" :name="iconName" :size="16" />
    {{ label }}
  </span>
</template>

<style scoped>
.fd-badge {
  display: inline-flex;
  align-items: center;
  gap: var(--fd-space-1);
  height: 22px;
  padding: 0 var(--fd-space-2);
  border-radius: var(--fd-radius-sm);
  border: 1px solid transparent;
  font-size: var(--fd-text-micro);
  font-weight: 500;
  letter-spacing: 0.01em;
  white-space: nowrap;
}

.fd-badge--neutral {
  background-color: var(--fd-bg-surface);
  border-color: var(--fd-border);
  color: var(--fd-text-secondary);
}

.fd-badge--brand {
  background-color: var(--fd-brand-soft);
  border-color: var(--fd-brand);
  color: var(--fd-brand);
}

.fd-badge--success {
  background-color: var(--fd-success-soft);
  border-color: var(--fd-success);
  color: var(--fd-success);
}

.fd-badge--warning {
  background-color: var(--fd-warning-soft);
  border-color: var(--fd-warning);
  color: var(--fd-warning);
}

.fd-badge--danger {
  background-color: var(--fd-danger-soft);
  border-color: var(--fd-danger);
  color: var(--fd-danger);
}

.fd-badge--info {
  background-color: var(--fd-info-soft);
  border-color: var(--fd-info);
  color: var(--fd-info);
}
</style>
