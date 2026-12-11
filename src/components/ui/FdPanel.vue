<script setup lang="ts">
/**
 * 面板容器：统一标题区 + 主体 + 可选底部。
 * 页面内的每个功能区都应使用它，避免各页自造卡片样式。
 */
withDefaults(
  defineProps<{
    title?: string;
    subtitle?: string;
    /** 去掉内边距，用于表格/画布等需要贴边的场景 */
    flush?: boolean;
    /** 矮面板：用于列表侧栏 */
    dense?: boolean;
  }>(),
  { flush: false, dense: false },
);
</script>

<template>
  <section class="fd-panel-box" :class="{ 'fd-panel-box--flush': flush, 'fd-panel-box--dense': dense }">
    <header v-if="title || $slots.actions" class="fd-panel-box__head">
      <div class="fd-panel-box__titles">
        <h2 v-if="title" class="fd-section-title">{{ title }}</h2>
        <p v-if="subtitle" class="fd-panel-box__subtitle">{{ subtitle }}</p>
      </div>
      <div v-if="$slots.actions" class="fd-panel-box__actions">
        <slot name="actions" />
      </div>
    </header>
    <div class="fd-panel-box__body">
      <slot />
    </div>
    <footer v-if="$slots.footer" class="fd-panel-box__foot">
      <slot name="footer" />
    </footer>
  </section>
</template>

<style scoped>
.fd-panel-box {
  display: flex;
  flex-direction: column;
  min-width: 0;
  background-color: var(--fd-bg-panel);
  border: 1px solid var(--fd-border);
  border-radius: var(--fd-radius-panel);
  overflow: hidden;
}

.fd-panel-box__head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--fd-space-3);
  padding: var(--fd-space-4) var(--fd-space-5);
  border-bottom: 1px solid var(--fd-border);
}

.fd-panel-box__titles {
  display: flex;
  flex-direction: column;
  gap: 2px;
  min-width: 0;
}

.fd-panel-box__subtitle {
  font-size: var(--fd-text-aux);
  color: var(--fd-text-secondary);
  line-height: 1.5;
}

.fd-panel-box__actions {
  display: flex;
  align-items: center;
  gap: var(--fd-space-2);
  flex: none;
}

.fd-panel-box__body {
  display: flex;
  flex-direction: column;
  gap: var(--fd-space-3);
  padding: var(--fd-space-5);
  min-height: 0;
}

.fd-panel-box--dense .fd-panel-box__body {
  padding: var(--fd-space-3);
}

.fd-panel-box--flush .fd-panel-box__body {
  padding: 0;
  gap: 0;
}

.fd-panel-box__foot {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--fd-space-3);
  padding: var(--fd-space-3) var(--fd-space-5);
  border-top: 1px solid var(--fd-border);
  background-color: var(--fd-bg-app);
}
</style>
