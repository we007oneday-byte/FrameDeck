<script setup lang="ts">
import FdIcon from "./FdIcon.vue";

interface Option {
  value: string;
  label: string;
}

defineProps<{
  modelValue: string;
  options: Option[];
  ariaLabel?: string;
}>();

const emit = defineEmits<{ "update:modelValue": [value: string] }>();

function onChange(event: Event): void {
  emit("update:modelValue", (event.target as HTMLSelectElement).value);
}
</script>

<template>
  <label class="fd-select">
    <select
      class="fd-select__native"
      :value="modelValue"
      :aria-label="ariaLabel"
      @change="onChange"
    >
      <option v-for="option in options" :key="option.value" :value="option.value">
        {{ option.label }}
      </option>
    </select>
    <FdIcon name="chevron-down" :size="16" />
  </label>
</template>

<style scoped>
.fd-select {
  position: relative;
  display: inline-flex;
  align-items: center;
  height: var(--fd-control-md);
  padding: 0 var(--fd-space-3);
  border-radius: var(--fd-radius-control);
  border: 1px solid var(--fd-border);
  background-color: var(--fd-bg-app);
  color: var(--fd-text-secondary);
  transition: border-color var(--fd-motion-fast) var(--fd-ease-out);
}

.fd-select:focus-within {
  border-color: var(--fd-brand);
}

.fd-select__native {
  appearance: none;
  background: transparent;
  border: none;
  outline: none;
  padding-right: var(--fd-space-4);
  font-size: var(--fd-text-aux);
  color: var(--fd-text-primary);
  cursor: pointer;
}

.fd-select__native option {
  background-color: var(--fd-bg-elevated);
  color: var(--fd-text-primary);
}
</style>
