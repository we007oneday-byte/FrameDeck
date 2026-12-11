<script setup lang="ts">
/** 分段标签：用于页面内的视图切换（队列/历史、列表/网格等） */
interface TabItem {
  key: string;
  label: string;
  /** 可选计数气泡，0 也显示，便于确认"确实是空" */
  count?: number;
}

defineProps<{
  items: TabItem[];
  modelValue: string;
}>();

const emit = defineEmits<{ "update:modelValue": [value: string] }>();
</script>

<template>
  <div class="fd-tabs" role="tablist">
    <button
      v-for="item in items"
      :key="item.key"
      type="button"
      role="tab"
      class="fd-tabs__item"
      :class="{ 'fd-tabs__item--active': item.key === modelValue }"
      :aria-selected="item.key === modelValue"
      @click="emit('update:modelValue', item.key)"
    >
      {{ item.label }}
      <span v-if="item.count !== undefined" class="fd-tabs__count fd-mono">{{ item.count }}</span>
    </button>
  </div>
</template>

<style scoped>
.fd-tabs {
  display: inline-flex;
  align-items: center;
  gap: var(--fd-space-1);
  padding: 2px;
  border-radius: var(--fd-radius-control);
  background-color: var(--fd-bg-app);
  border: 1px solid var(--fd-border);
}

.fd-tabs__item {
  display: inline-flex;
  align-items: center;
  gap: var(--fd-space-2);
  height: var(--fd-control-sm);
  padding: 0 var(--fd-space-3);
  border-radius: var(--fd-radius-sm);
  font-size: var(--fd-text-aux);
  color: var(--fd-text-secondary);
  transition: background-color var(--fd-motion-fast) var(--fd-ease-out);
}

.fd-tabs__item:hover {
  color: var(--fd-text-primary);
}

.fd-tabs__item--active {
  background-color: var(--fd-bg-elevated);
  color: var(--fd-text-primary);
  font-weight: 500;
}

.fd-tabs__count {
  font-size: var(--fd-text-micro);
  color: var(--fd-text-muted);
}
</style>
