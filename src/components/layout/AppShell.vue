<script setup lang="ts">
import { onMounted, onUnmounted } from "vue";
import AppSidebar from "@/components/layout/AppSidebar.vue";
import AppStatusBar from "@/components/layout/AppStatusBar.vue";
import AppTopbar from "@/components/layout/AppTopbar.vue";
import { releaseAll } from "@/services/events/bus";
import { useAppStore } from "@/stores/app";

const app = useAppStore();

onMounted(() => {
  void app.bootstrap();
});

onUnmounted(() => {
  // 严禁残留订阅：窗口关闭或热更新前统一回收事件
  releaseAll();
});
</script>

<template>
  <div class="shell">
    <AppSidebar />
    <div class="shell__main">
      <AppTopbar />
      <main class="shell__content">
        <RouterView v-slot="{ Component, route }">
          <!-- 页面切换必须重建视图：各页根节点自带滚动容器，复用会保留上一页的滚动位置 -->
          <component :is="Component" :key="route.path" />
        </RouterView>
      </main>
      <AppStatusBar />
    </div>
  </div>
</template>

<style scoped>
.shell {
  display: flex;
  height: 100%;
  min-width: 100%;
  background-color: var(--fd-bg-app);
}

.shell__main {
  display: flex;
  flex-direction: column;
  flex: 1;
  min-width: 0;
}

.shell__content {
  flex: 1;
  min-height: 0;
  overflow: hidden;
  position: relative;
}
</style>
