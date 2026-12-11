<script setup lang="ts">
import { onMounted, onUnmounted } from "vue";
import FdButton from "./FdButton.vue";
import FdIcon from "./FdIcon.vue";

const props = withDefaults(
  defineProps<{
    open: boolean;
    title: string;
    description?: string;
    confirmLabel?: string;
    cancelLabel?: string;
    /** 主操作是否可用；不可用时必须给原因 */
    confirmDisabled?: boolean;
    confirmDisabledReason?: string;
    width?: string;
  }>(),
  { confirmLabel: "确定", cancelLabel: "取消", confirmDisabled: false, width: "520px" },
);

const emit = defineEmits<{ close: []; confirm: [] }>();

function onKeydown(event: KeyboardEvent): void {
  if (!props.open) return;
  if (event.key === "Escape") emit("close");
}

onMounted(() => window.addEventListener("keydown", onKeydown));
onUnmounted(() => window.removeEventListener("keydown", onKeydown));
</script>

<template>
  <Teleport to="body">
    <Transition name="fd-modal">
      <div v-if="open" class="fd-modal" @click.self="emit('close')">
        <div class="fd-modal__dialog" :style="{ width }" role="dialog" aria-modal="true">
          <header class="fd-modal__head">
            <div class="fd-modal__titles">
              <h2 class="fd-section-title">{{ title }}</h2>
              <p v-if="description" class="fd-modal__desc">{{ description }}</p>
            </div>
            <button type="button" class="fd-modal__close" aria-label="关闭" @click="emit('close')">
              <FdIcon name="x" :size="18" />
            </button>
          </header>

          <div class="fd-modal__body">
            <slot />
          </div>

          <footer class="fd-modal__foot">
            <slot name="footer">
              <FdButton variant="ghost" @click="emit('close')">{{ cancelLabel }}</FdButton>
              <FdButton
                variant="primary"
                :disabled="confirmDisabled"
                :disabled-reason="confirmDisabledReason"
                @click="emit('confirm')"
              >
                {{ confirmLabel }}
              </FdButton>
            </slot>
          </footer>
        </div>
      </div>
    </Transition>
  </Teleport>
</template>

<style scoped>
.fd-modal {
  position: fixed;
  inset: 0;
  z-index: 100;
  display: grid;
  place-items: center;
  padding: var(--fd-space-6);
  background-color: rgba(5, 7, 11, 0.66);
  backdrop-filter: blur(2px);
}

.fd-modal__dialog {
  display: flex;
  flex-direction: column;
  max-width: 100%;
  max-height: 100%;
  border-radius: var(--fd-radius-lg);
  border: 1px solid var(--fd-border-strong);
  background-color: var(--fd-bg-panel);
  box-shadow: var(--fd-shadow-overlay);
  overflow: hidden;
}

.fd-modal__head {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: var(--fd-space-3);
  padding: var(--fd-space-5);
  border-bottom: 1px solid var(--fd-border);
}

.fd-modal__titles {
  display: flex;
  flex-direction: column;
  gap: var(--fd-space-1);
  min-width: 0;
}

.fd-modal__desc {
  font-size: var(--fd-text-aux);
  color: var(--fd-text-secondary);
  line-height: 1.6;
}

.fd-modal__close {
  display: grid;
  place-items: center;
  width: var(--fd-control-sm);
  height: var(--fd-control-sm);
  border-radius: var(--fd-radius-sm);
  color: var(--fd-text-muted);
}

.fd-modal__close:hover {
  background-color: var(--fd-bg-surface);
  color: var(--fd-text-primary);
}

.fd-modal__body {
  padding: var(--fd-space-5);
  overflow-y: auto;
  display: flex;
  flex-direction: column;
  gap: var(--fd-space-4);
}

.fd-modal__foot {
  display: flex;
  align-items: center;
  justify-content: flex-end;
  gap: var(--fd-space-2);
  padding: var(--fd-space-3) var(--fd-space-5);
  border-top: 1px solid var(--fd-border);
  background-color: var(--fd-bg-app);
}

.fd-modal-enter-active,
.fd-modal-leave-active {
  transition: opacity var(--fd-motion-base) var(--fd-ease-out);
}

.fd-modal-enter-from,
.fd-modal-leave-to {
  opacity: 0;
}
</style>
