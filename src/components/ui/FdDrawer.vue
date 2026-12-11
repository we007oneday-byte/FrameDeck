<script setup lang="ts">
import { onMounted, onUnmounted } from "vue";
import FdIcon from "./FdIcon.vue";

const props = withDefaults(
  defineProps<{
    open: boolean;
    title: string;
    subtitle?: string;
    width?: string;
  }>(),
  { width: "380px" },
);

const emit = defineEmits<{ close: [] }>();

function onKeydown(event: KeyboardEvent): void {
  if (props.open && event.key === "Escape") emit("close");
}

onMounted(() => window.addEventListener("keydown", onKeydown));
onUnmounted(() => window.removeEventListener("keydown", onKeydown));
</script>

<template>
  <Teleport to="body">
    <Transition name="fd-drawer">
      <div v-if="open" class="fd-drawer" @click.self="emit('close')">
        <aside class="fd-drawer__panel" :style="{ width }" role="dialog" aria-modal="true">
          <header class="fd-drawer__head">
            <div class="fd-drawer__titles">
              <h2 class="fd-section-title">{{ title }}</h2>
              <p v-if="subtitle" class="fd-drawer__subtitle">{{ subtitle }}</p>
            </div>
            <button type="button" class="fd-drawer__close" aria-label="关闭" @click="emit('close')">
              <FdIcon name="x" :size="18" />
            </button>
          </header>
          <div class="fd-drawer__body fd-scroll">
            <slot />
          </div>
        </aside>
      </div>
    </Transition>
  </Teleport>
</template>

<style scoped>
.fd-drawer {
  position: fixed;
  inset: 0;
  z-index: 90;
  display: flex;
  justify-content: flex-end;
  background-color: rgba(5, 7, 11, 0.5);
}

.fd-drawer__panel {
  display: flex;
  flex-direction: column;
  max-width: 100%;
  height: 100%;
  border-left: 1px solid var(--fd-border-strong);
  background-color: var(--fd-bg-panel);
  box-shadow: var(--fd-shadow-overlay);
}

.fd-drawer__head {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: var(--fd-space-3);
  padding: var(--fd-space-5);
  border-bottom: 1px solid var(--fd-border);
}

.fd-drawer__titles {
  display: flex;
  flex-direction: column;
  gap: var(--fd-space-1);
  min-width: 0;
}

.fd-drawer__subtitle {
  font-size: var(--fd-text-aux);
  color: var(--fd-text-secondary);
}

.fd-drawer__close {
  display: grid;
  place-items: center;
  width: var(--fd-control-sm);
  height: var(--fd-control-sm);
  border-radius: var(--fd-radius-sm);
  color: var(--fd-text-muted);
}

.fd-drawer__close:hover {
  background-color: var(--fd-bg-surface);
  color: var(--fd-text-primary);
}

.fd-drawer__body {
  flex: 1;
  padding: var(--fd-space-5);
  display: flex;
  flex-direction: column;
  gap: var(--fd-space-4);
}

.fd-drawer-enter-active,
.fd-drawer-leave-active {
  transition: opacity var(--fd-motion-base) var(--fd-ease-out);
}

.fd-drawer-enter-active .fd-drawer__panel,
.fd-drawer-leave-active .fd-drawer__panel {
  transition: transform var(--fd-motion-base) var(--fd-ease-out);
}

.fd-drawer-enter-from,
.fd-drawer-leave-to {
  opacity: 0;
}

.fd-drawer-enter-from .fd-drawer__panel,
.fd-drawer-leave-to .fd-drawer__panel {
  transform: translateX(24px);
}
</style>
