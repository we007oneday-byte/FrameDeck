<script setup lang="ts">
import { computed } from "vue";

type Variant = "primary" | "secondary" | "ghost" | "danger";
type Size = "sm" | "md" | "lg";

const props = withDefaults(
  defineProps<{
    variant?: Variant;
    size?: Size;
    disabled?: boolean;
    loading?: boolean;
    /** 禁用原因：必须给出，配合 title 提示 */
    disabledReason?: string;
    type?: "button" | "submit";
  }>(),
  { variant: "secondary", size: "md", disabled: false, loading: false, type: "button" },
);

const emit = defineEmits<{ click: [event: MouseEvent] }>();

const blocked = computed(() => props.disabled || props.loading);

function onClick(event: MouseEvent): void {
  if (blocked.value) return;
  emit("click", event);
}
</script>

<template>
  <button
    :type="type"
    class="fd-btn"
    :class="[`fd-btn--${variant}`, `fd-btn--${size}`]"
    :disabled="blocked"
    :aria-busy="loading || undefined"
    :title="disabled && disabledReason ? disabledReason : undefined"
    @click="onClick"
  >
    <span v-if="loading" class="fd-btn__spinner" aria-hidden="true" />
    <slot />
  </button>
</template>

<style scoped>
.fd-btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: var(--fd-space-2);
  border-radius: var(--fd-radius-control);
  border: 1px solid transparent;
  font-weight: 500;
  white-space: nowrap;
  transition:
    background-color var(--fd-motion-fast) var(--fd-ease-out),
    border-color var(--fd-motion-fast) var(--fd-ease-out),
    color var(--fd-motion-fast) var(--fd-ease-out);
}

.fd-btn--sm {
  height: var(--fd-control-sm);
  padding: 0 var(--fd-space-3);
  font-size: var(--fd-text-aux);
}

.fd-btn--md {
  height: var(--fd-control-md);
  padding: 0 var(--fd-space-4);
  font-size: var(--fd-text-body);
}

.fd-btn--lg {
  height: var(--fd-control-lg);
  padding: 0 var(--fd-space-5);
  font-size: var(--fd-text-body);
}

.fd-btn--primary {
  background-color: var(--fd-brand);
  color: var(--fd-bg-app);
  font-weight: 600;
}

.fd-btn--primary:hover:not(:disabled) {
  background-color: var(--fd-brand-hover);
}

.fd-btn--primary:active:not(:disabled) {
  background-color: var(--fd-brand-pressed);
}

.fd-btn--secondary {
  background-color: var(--fd-bg-surface);
  border-color: var(--fd-border);
  color: var(--fd-text-primary);
}

.fd-btn--secondary:hover:not(:disabled) {
  border-color: var(--fd-border-strong);
  background-color: var(--fd-bg-elevated);
}

.fd-btn--ghost {
  background-color: transparent;
  color: var(--fd-text-secondary);
}

.fd-btn--ghost:hover:not(:disabled) {
  background-color: var(--fd-bg-surface);
  color: var(--fd-text-primary);
}

.fd-btn--danger {
  background-color: var(--fd-danger-soft);
  border-color: var(--fd-danger);
  color: var(--fd-danger);
}

.fd-btn--danger:hover:not(:disabled) {
  background-color: var(--fd-danger);
  color: var(--fd-bg-app);
}

.fd-btn:disabled {
  opacity: 0.45;
  cursor: not-allowed;
}

/* 主按钮禁用时保留清晰可读的“不可用”语义，避免仍像可点击的主操作。 */
.fd-btn--primary:disabled {
  background-color: var(--fd-bg-elevated);
  border-color: var(--fd-border);
  color: var(--fd-text-muted);
  opacity: 1;
}

.fd-btn__spinner {
  width: 12px;
  height: 12px;
  border-radius: 50%;
  border: 2px solid currentColor;
  border-top-color: transparent;
  animation: fd-spin 720ms linear infinite;
}

@keyframes fd-spin {
  to {
    transform: rotate(360deg);
  }
}

@media (prefers-reduced-motion: reduce) {
  .fd-btn__spinner {
    animation-duration: 2400ms;
  }
}
</style>
