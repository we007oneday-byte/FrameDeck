<script setup lang="ts">
/** 表单行：统一 label 宽度、必填标记与说明文字 */
withDefaults(
  defineProps<{
    label: string;
    hint?: string;
    required?: boolean;
    /** 说明文字使用警示色（用于"暂不可用"一类原因） */
    warn?: boolean;
  }>(),
  { required: false, warn: false },
);
</script>

<template>
  <div class="fd-field">
    <label class="fd-field__label">
      {{ label }}
      <span v-if="required" class="fd-field__required" aria-hidden="true">*</span>
    </label>
    <div class="fd-field__control">
      <slot />
      <p v-if="hint" class="fd-field__hint" :class="{ 'fd-field__hint--warn': warn }">{{ hint }}</p>
    </div>
  </div>
</template>

<style scoped>
.fd-field {
  display: grid;
  grid-template-columns: 96px minmax(0, 1fr);
  align-items: start;
  gap: var(--fd-space-3);
}

.fd-field__label {
  padding-top: var(--fd-space-2);
  font-size: var(--fd-text-aux);
  color: var(--fd-text-secondary);
}

.fd-field__required {
  color: var(--fd-danger);
}

.fd-field__control {
  display: flex;
  flex-direction: column;
  gap: var(--fd-space-1);
  min-width: 0;
}

.fd-field__hint {
  font-size: var(--fd-text-micro);
  color: var(--fd-text-muted);
  line-height: 1.6;
}

.fd-field__hint--warn {
  color: var(--fd-warning);
}
</style>
