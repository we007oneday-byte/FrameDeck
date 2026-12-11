<script setup lang="ts">
import type { IconName } from "./icons";
import FdIcon from "./FdIcon.vue";

defineProps<{
  title: string;
  /** 空状态必须说明“为什么为空”并给出下一步主操作 */
  description: string;
  icon?: IconName;
  actionLabel?: string;
}>();

const emit = defineEmits<{ action: [] }>();
</script>

<template>
  <div class="fd-empty">
    <FdIcon :name="icon ?? 'info'" :size="20" />
    <p class="fd-empty__title">{{ title }}</p>
    <p class="fd-empty__desc">{{ description }}</p>
    <button v-if="actionLabel" type="button" class="fd-empty__action" @click="emit('action')">
      {{ actionLabel }}
    </button>
  </div>
</template>

<style scoped>
.fd-empty {
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: var(--fd-space-2);
  padding: var(--fd-space-10) var(--fd-space-6);
  border: 1px dashed var(--fd-border);
  border-radius: var(--fd-radius-panel);
  background-color: var(--fd-bg-panel);
  color: var(--fd-text-muted);
  text-align: center;
}

.fd-empty__title {
  font-size: var(--fd-text-body);
  font-weight: 600;
  color: var(--fd-text-secondary);
}

.fd-empty__desc {
  max-width: 420px;
  font-size: var(--fd-text-aux);
  line-height: 1.6;
}

.fd-empty__action {
  margin-top: var(--fd-space-2);
  height: var(--fd-control-md);
  padding: 0 var(--fd-space-4);
  border-radius: var(--fd-radius-control);
  background-color: var(--fd-bg-surface);
  border: 1px solid var(--fd-border);
  color: var(--fd-text-primary);
  font-size: var(--fd-text-body);
  transition: border-color var(--fd-motion-fast) var(--fd-ease-out);
}

.fd-empty__action:hover {
  border-color: var(--fd-border-strong);
}
</style>
