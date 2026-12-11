<script setup lang="ts">
import { computed } from "vue";
import { useRoute } from "vue-router";
import FdIcon from "@/components/ui/FdIcon.vue";

const route = useRoute();
const title = computed(() => (route.meta.title as string | undefined) ?? "FrameDeck");
</script>

<template>
  <header class="topbar">
    <div class="topbar__left">
      <span class="fd-text-micro">FrameDeck</span>
      <span class="topbar__divider" aria-hidden="true">/</span>
      <span class="topbar__title">{{ title }}</span>
    </div>

    <div class="topbar__center">
      <span class="fd-text-aux">未打开项目</span>
      <span class="topbar__sep" aria-hidden="true" />
      <span class="fd-text-micro">保存状态：—</span>
    </div>

    <div class="topbar__right">
      <button type="button" class="topbar__icon-btn" disabled title="撤销（尚未实现：FE-WP06）">
        <FdIcon name="chevron-left" :size="16" />
      </button>
      <span class="fd-text-micro topbar__hint">窗口级操作待接入（FE-WP03）</span>
    </div>
  </header>
</template>

<style scoped>
.topbar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--fd-space-4);
  height: var(--fd-topbar-height);
  flex: none;
  padding: 0 var(--fd-space-4);
  background-color: var(--fd-bg-app);
  border-bottom: 1px solid var(--fd-border);
}

.topbar__left {
  display: flex;
  align-items: center;
  gap: var(--fd-space-2);
  min-width: 0;
}

.topbar__divider {
  color: var(--fd-text-muted);
}

.topbar__title {
  font-size: var(--fd-text-body);
  font-weight: 600;
  color: var(--fd-text-primary);
}

.topbar__center {
  display: flex;
  align-items: center;
  gap: var(--fd-space-2);
}

.topbar__sep {
  width: 1px;
  height: 12px;
  background-color: var(--fd-border);
}

.topbar__right {
  display: flex;
  align-items: center;
  gap: var(--fd-space-2);
}

.topbar__icon-btn {
  display: grid;
  place-items: center;
  width: 28px;
  height: 28px;
  border-radius: var(--fd-radius-control);
  color: var(--fd-text-secondary);
}

.topbar__icon-btn:disabled {
  opacity: 0.4;
  cursor: not-allowed;
}

.topbar__hint {
  color: var(--fd-text-muted);
}
</style>
