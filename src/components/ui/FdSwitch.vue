<script setup lang="ts">
/** 开关：用于设置页的布尔偏好，状态由父级持有 */
const props = withDefaults(
  defineProps<{
    modelValue: boolean;
    disabled?: boolean;
    disabledReason?: string;
    ariaLabel?: string;
  }>(),
  { disabled: false },
);

const emit = defineEmits<{ "update:modelValue": [value: boolean] }>();

function toggle(): void {
  if (props.disabled) return;
  emit("update:modelValue", !props.modelValue);
}
</script>

<template>
  <button
    type="button"
    role="switch"
    class="fd-switch"
    :class="{ 'fd-switch--on': modelValue }"
    :aria-checked="modelValue"
    :aria-label="ariaLabel"
    :disabled="disabled"
    :title="disabled && disabledReason ? disabledReason : undefined"
    @click="toggle()"
  >
    <span class="fd-switch__thumb" />
  </button>
</template>

<style scoped>
.fd-switch {
  position: relative;
  flex: none;
  width: 36px;
  height: 20px;
  border-radius: 999px;
  border: 1px solid var(--fd-border-strong);
  background-color: var(--fd-bg-app);
  transition:
    background-color var(--fd-motion-base) var(--fd-ease-out),
    border-color var(--fd-motion-base) var(--fd-ease-out);
}

.fd-switch--on {
  background-color: var(--fd-brand);
  border-color: var(--fd-brand);
}

.fd-switch__thumb {
  position: absolute;
  top: 2px;
  left: 2px;
  width: 14px;
  height: 14px;
  border-radius: 50%;
  background-color: var(--fd-text-secondary);
  transition:
    transform var(--fd-motion-base) var(--fd-ease-out),
    background-color var(--fd-motion-base) var(--fd-ease-out);
}

.fd-switch--on .fd-switch__thumb {
  transform: translateX(16px);
  background-color: var(--fd-bg-app);
}

.fd-switch:disabled {
  opacity: 0.45;
  cursor: not-allowed;
}
</style>
