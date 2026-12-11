<script setup lang="ts">
import FdIcon from "./FdIcon.vue";

const props = withDefaults(
  defineProps<{
    modelValue: string;
    placeholder?: string;
    /** 宽度，默认自适应父容器 */
    width?: string;
  }>(),
  { placeholder: "搜索" },
);

const emit = defineEmits<{ "update:modelValue": [value: string] }>();

function onInput(event: Event): void {
  emit("update:modelValue", (event.target as HTMLInputElement).value);
}

function clear(): void {
  emit("update:modelValue", "");
}
</script>

<template>
  <label class="fd-search" :style="props.width ? { width: props.width } : undefined">
    <FdIcon name="search" :size="16" />
    <input
      type="search"
      class="fd-search__input"
      :value="modelValue"
      :placeholder="placeholder"
      @input="onInput"
    />
    <button
      v-if="modelValue"
      type="button"
      class="fd-search__clear"
      aria-label="清除搜索"
      @click="clear()"
    >
      <FdIcon name="x" :size="16" />
    </button>
  </label>
</template>

<style scoped>
.fd-search {
  display: inline-flex;
  align-items: center;
  gap: var(--fd-space-2);
  height: var(--fd-control-md);
  padding: 0 var(--fd-space-3);
  min-width: 0;
  border-radius: var(--fd-radius-control);
  border: 1px solid var(--fd-border);
  background-color: var(--fd-bg-app);
  color: var(--fd-text-muted);
  transition: border-color var(--fd-motion-fast) var(--fd-ease-out);
}

.fd-search:focus-within {
  border-color: var(--fd-brand);
  color: var(--fd-text-secondary);
}

.fd-search__input {
  flex: 1;
  min-width: 0;
  background: transparent;
  border: none;
  outline: none;
  font-size: var(--fd-text-aux);
  color: var(--fd-text-primary);
}

.fd-search__input::placeholder {
  color: var(--fd-text-muted);
}

.fd-search__input::-webkit-search-cancel-button {
  display: none;
}

.fd-search__clear {
  display: inline-flex;
  color: var(--fd-text-muted);
}

.fd-search__clear:hover {
  color: var(--fd-text-primary);
}
</style>
