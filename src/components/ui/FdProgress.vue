<script setup lang="ts">
import { computed } from "vue";

const props = withDefaults(
  defineProps<{
    /** 0–100；传入 null 表示"总进度未知"，显示为不确定态 */
    value: number | null;
    tone?: "brand" | "success" | "warning" | "danger";
    /** 高度：hairline 用于表格内，regular 用于详情 */
    size?: "hairline" | "regular";
  }>(),
  { tone: "brand", size: "hairline" },
);

const clamped = computed(() =>
  props.value === null ? null : Math.min(100, Math.max(0, props.value)),
);
</script>

<template>
  <div
    class="fd-progress"
    :class="[`fd-progress--${tone}`, `fd-progress--${size}`]"
    role="progressbar"
    :aria-valuenow="clamped ?? undefined"
    aria-valuemin="0"
    aria-valuemax="100"
  >
    <span
      class="fd-progress__fill"
      :class="{ 'fd-progress__fill--indeterminate': clamped === null }"
      :style="clamped === null ? undefined : { width: `${clamped}%` }"
    />
  </div>
</template>

<style scoped>
.fd-progress {
  position: relative;
  width: 100%;
  border-radius: 999px;
  background-color: var(--fd-bg-app);
  overflow: hidden;
}

.fd-progress--hairline {
  height: 3px;
}

.fd-progress--regular {
  height: 6px;
}

.fd-progress__fill {
  display: block;
  height: 100%;
  border-radius: inherit;
  background-color: var(--fd-brand);
  transition: width var(--fd-motion-slow) var(--fd-ease-out);
}

.fd-progress--success .fd-progress__fill {
  background-color: var(--fd-success);
}

.fd-progress--warning .fd-progress__fill {
  background-color: var(--fd-warning);
}

.fd-progress--danger .fd-progress__fill {
  background-color: var(--fd-danger);
}

.fd-progress__fill--indeterminate {
  width: 35%;
  animation: fd-indeterminate 1200ms var(--fd-ease-out) infinite;
}

@keyframes fd-indeterminate {
  0% {
    transform: translateX(-100%);
  }
  100% {
    transform: translateX(300%);
  }
}

@media (prefers-reduced-motion: reduce) {
  .fd-progress__fill--indeterminate {
    animation-duration: 3200ms;
  }
}
</style>
