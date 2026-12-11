<script setup lang="ts">
import { computed } from "vue";
import { iconPaths, type IconName } from "./icons";

const props = withDefaults(
  defineProps<{
    name: IconName;
    size?: 16 | 18 | 20;
  }>(),
  { size: 16 },
);

const d = computed(() => iconPaths[props.name]);
</script>

<template>
  <svg
    class="fd-icon"
    :width="size"
    :height="size"
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    stroke-width="1.6"
    stroke-linecap="round"
    stroke-linejoin="round"
    aria-hidden="true"
    focusable="false"
  >
    <path :d="d" />
  </svg>
</template>

<style scoped>
.fd-icon {
  display: block;
  flex: none;
}
</style>
