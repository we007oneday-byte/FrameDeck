<script setup lang="ts">
import { computed } from "vue";
import { useRoute } from "vue-router";
import { navItems, type NavItem } from "@/app/navigation";
import FdIcon from "@/components/ui/FdIcon.vue";
import { useAppStore } from "@/stores/app";

const app = useAppStore();
const route = useRoute();
const collapsed = computed(() => app.sidebarCollapsed);

function isParentActive(item: NavItem): boolean {
  return route.path === item.path || route.path.startsWith(`${item.path}/`);
}
</script>

<template>
  <aside class="sidebar" :class="{ 'sidebar--collapsed': collapsed }">
    <div class="sidebar__brand">
      <span class="sidebar__logo" aria-hidden="true">FD</span>
      <span v-if="!collapsed" class="sidebar__brand-text">
        <strong>FrameDeck</strong>
        <span class="fd-text-micro">帧导台</span>
      </span>
    </div>

    <nav class="sidebar__nav" aria-label="主导航">
      <template v-for="item in navItems" :key="item.key">
        <RouterLink
          :to="item.path"
          class="sidebar__item"
          :class="{ 'sidebar__item--active': isParentActive(item) }"
          :title="collapsed ? item.label : undefined"
        >
          <FdIcon :name="item.icon" :size="18" />
          <span v-if="!collapsed" class="sidebar__label">{{ item.label }}</span>
          <span
            v-if="!collapsed && item.priority !== 'P0'"
            class="sidebar__tag fd-mono"
            :title="`${item.priority} · ${item.workPackage}`"
          >
            {{ item.priority }}
          </span>
          <FdIcon
            v-if="!collapsed && item.children?.length"
            :name="isParentActive(item) ? 'chevron-down' : 'chevron-right'"
            :size="16"
            class="sidebar__chevron"
          />
        </RouterLink>

        <div
          v-if="!collapsed && item.children?.length && isParentActive(item)"
          class="sidebar__children"
          :aria-label="`${item.label}子导航`"
        >
          <RouterLink
            v-for="child in item.children"
            :key="child.key"
            :to="child.path"
            class="sidebar__child"
            active-class="sidebar__child--active"
          >
            <FdIcon v-if="child.icon" :name="child.icon" :size="16" />
            <span>{{ child.label }}</span>
          </RouterLink>
        </div>
      </template>
    </nav>

    <button
      type="button"
      class="sidebar__collapse"
      :aria-label="collapsed ? '展开导航栏' : '收起导航栏'"
      @click="app.toggleSidebar()"
    >
      <FdIcon
        name="chevron-left"
        :size="16"
        :style="{ transform: collapsed ? 'rotate(180deg)' : 'none' }"
      />
      <span v-if="!collapsed" class="fd-text-micro">收起</span>
    </button>
  </aside>
</template>

<style scoped>
.sidebar {
  display: flex;
  flex-direction: column;
  width: var(--fd-sidebar-width);
  flex: none;
  background-color: var(--fd-bg-sidebar);
  border-right: 1px solid var(--fd-border);
  transition: width var(--fd-motion-base) var(--fd-ease-out);
  overflow: hidden;
}

.sidebar--collapsed {
  width: var(--fd-sidebar-collapsed-width);
}

.sidebar__brand {
  display: flex;
  align-items: center;
  gap: var(--fd-space-3);
  height: var(--fd-topbar-height);
  padding: 0 var(--fd-space-4);
  border-bottom: 1px solid var(--fd-border);
}

.sidebar__logo {
  display: grid;
  place-items: center;
  width: 28px;
  height: 28px;
  flex: none;
  border-radius: var(--fd-radius-control);
  background-color: var(--fd-brand-soft);
  border: 1px solid var(--fd-brand);
  color: var(--fd-brand);
  font-size: var(--fd-text-micro);
  font-weight: 700;
  letter-spacing: 0.04em;
}

.sidebar__brand-text {
  display: flex;
  flex-direction: column;
  line-height: 1.25;
  white-space: nowrap;
}

.sidebar__brand-text strong {
  font-size: var(--fd-text-body);
  font-weight: 600;
}

.sidebar__nav {
  display: flex;
  flex-direction: column;
  gap: 2px;
  padding: var(--fd-space-3) var(--fd-space-2);
  flex: 1;
  overflow-y: auto;
}

.sidebar__item {
  display: flex;
  align-items: center;
  gap: var(--fd-space-3);
  height: 36px;
  padding: 0 var(--fd-space-3);
  border-radius: var(--fd-radius-control);
  color: var(--fd-text-secondary);
  font-size: var(--fd-text-body);
  transition:
    background-color var(--fd-motion-fast) var(--fd-ease-out),
    color var(--fd-motion-fast) var(--fd-ease-out);
}

.sidebar__item:hover {
  background-color: var(--fd-bg-panel);
  color: var(--fd-text-primary);
}

.sidebar__item--active {
  background-color: var(--fd-brand-soft);
  color: var(--fd-brand);
  box-shadow: inset 0 0 0 1px var(--fd-brand);
}

.sidebar__label {
  flex: 1;
  white-space: nowrap;
}

.sidebar__chevron {
  flex: none;
  color: var(--fd-text-muted);
}

.sidebar__item--active .sidebar__chevron {
  color: var(--fd-brand);
}

.sidebar__children {
  display: flex;
  flex-direction: column;
  gap: 1px;
  margin: 0 var(--fd-space-2) var(--fd-space-2) 30px;
  padding-left: var(--fd-space-2);
  border-left: 1px solid var(--fd-border);
}

.sidebar__child {
  display: flex;
  align-items: center;
  gap: var(--fd-space-2);
  height: 30px;
  padding: 0 var(--fd-space-2);
  border-radius: var(--fd-radius-sm);
  color: var(--fd-text-secondary);
  font-size: var(--fd-text-aux);
  white-space: nowrap;
  transition:
    background-color var(--fd-motion-fast) var(--fd-ease-out),
    color var(--fd-motion-fast) var(--fd-ease-out);
}

.sidebar__child:hover {
  background-color: var(--fd-bg-panel);
  color: var(--fd-text-primary);
}

.sidebar__child--active {
  background-color: var(--fd-brand-soft);
  color: var(--fd-brand);
}

.sidebar__tag {
  padding: 0 4px;
  border-radius: var(--fd-radius-sm);
  border: 1px solid var(--fd-border);
  font-size: 10px;
  color: var(--fd-text-muted);
}

.sidebar__collapse {
  display: flex;
  align-items: center;
  justify-content: center;
  gap: var(--fd-space-2);
  height: 34px;
  margin: var(--fd-space-2);
  border-radius: var(--fd-radius-control);
  color: var(--fd-text-muted);
  transition: background-color var(--fd-motion-fast) var(--fd-ease-out);
}

.sidebar__collapse:hover {
  background-color: var(--fd-bg-panel);
  color: var(--fd-text-secondary);
}
</style>
