<script setup lang="ts">
import { computed, ref } from "vue";
import FdButton from "@/components/ui/FdButton.vue";
import FdEmptyState from "@/components/ui/FdEmptyState.vue";
import FdIcon from "@/components/ui/FdIcon.vue";
import FdPanel from "@/components/ui/FdPanel.vue";
import FdProgress from "@/components/ui/FdProgress.vue";
import FdSearchInput from "@/components/ui/FdSearchInput.vue";
import FdTabs from "@/components/ui/FdTabs.vue";
import { useAppStore } from "@/stores/app";

const app = useAppStore();

const category = ref("all");
const keyword = ref("");

const categories = [
  { key: "all", label: "全部" },
  { key: "video", label: "视频" },
  { key: "image", label: "图片" },
  { key: "audio", label: "音频" },
];

const tabs = computed(() => categories.map((item) => ({ key: item.key, label: item.label, count: 0 })));

/** 素材目录来自环境预检的真实读数（缓存目录），只做展示，不伪造占用 */
const cacheDir = computed(
  () => app.environment?.directories.find((dir) => dir.label === "缓存") ?? null,
);
</script>

<template>
  <div class="fd-view resources">
    <header class="resources__head">
      <div>
        <h1 class="fd-page-title">资源中心</h1>
        <p class="fd-text-aux">
          统一管理可用素材与模型资产；每次导入都记录来源、哈希与引用关系，避免断链。
        </p>
      </div>
      <div class="fd-toolbar">
        <FdButton variant="secondary" disabled disabled-reason="素材导入随 BE-WP07 接入">
          <FdIcon name="upload" :size="16" />
          导入素材
        </FdButton>
        <FdButton variant="ghost" disabled disabled-reason="素材扫描随 BE-WP07 接入">
          <FdIcon name="refresh" :size="16" />
          重新扫描
        </FdButton>
      </div>
    </header>

    <div class="resources__layout">
      <FdPanel title="分类" dense>
        <ul class="resources__cats">
          <li v-for="item in categories" :key="item.key">
            <button
              type="button"
              class="resources__cat"
              :class="{ 'resources__cat--active': category === item.key }"
              @click="category = item.key"
            >
              <span>{{ item.label }}</span>
              <span class="fd-mono fd-text-micro">0</span>
            </button>
          </li>
        </ul>

        <div class="resources__storage">
          <p class="fd-text-micro">缓存目录</p>
          <p class="fd-mono resources__storage-path" data-selectable>
            {{ cacheDir?.path ?? "读取中…" }}
          </p>
          <FdProgress :value="0" size="regular" />
          <p class="fd-hint">
            占用统计依赖素材索引（BE-WP07），当前不做估算。目录可写性来自环境预检的真实探针。
          </p>
        </div>
      </FdPanel>

      <FdPanel title="素材" subtitle="缩略图、时长与引用计数在索引建立后显示。">
        <template #actions>
          <FdSearchInput v-model="keyword" placeholder="搜索素材" width="220px" />
        </template>

        <FdTabs v-model="category" :items="tabs" />

        <FdEmptyState
          icon="box"
          title="素材库为空"
          description="项目素材、导入素材与生成结果都会汇入这里。素材索引由资源服务（BE-WP07）建立，接入前列表为空。"
          action-label="查看工作台"
          @action="$router.push('/workspace')"
        />

        <div class="resources__legend">
          <div class="resources__legend-item">
            <FdIcon name="film" :size="16" />
            <span>视频：mp4 / mov / mkv，导入时读取时长与首帧</span>
          </div>
          <div class="resources__legend-item">
            <FdIcon name="image" :size="16" />
            <span>图片：png / jpg / webp，作为首尾帧与参考素材</span>
          </div>
          <div class="resources__legend-item">
            <FdIcon name="music" :size="16" />
            <span>音频：wav / mp3，用于时间线配音与对齐</span>
          </div>
        </div>
      </FdPanel>
    </div>
  </div>
</template>

<style scoped>
.resources {
  display: flex;
  flex-direction: column;
  gap: var(--fd-space-4);
}

.resources__head {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: var(--fd-space-4);
}

.resources__layout {
  display: grid;
  grid-template-columns: 260px minmax(0, 1fr);
  gap: var(--fd-space-4);
  align-items: start;
}

.resources__cats {
  display: flex;
  flex-direction: column;
  gap: var(--fd-space-1);
}

.resources__cat {
  display: flex;
  align-items: center;
  justify-content: space-between;
  width: 100%;
  height: var(--fd-control-sm);
  padding: 0 var(--fd-space-2);
  border-radius: var(--fd-radius-sm);
  font-size: var(--fd-text-aux);
  color: var(--fd-text-secondary);
}

.resources__cat:hover {
  background-color: var(--fd-bg-surface);
  color: var(--fd-text-primary);
}

.resources__cat--active {
  background-color: var(--fd-brand-soft);
  color: var(--fd-brand);
}

.resources__storage {
  display: flex;
  flex-direction: column;
  gap: var(--fd-space-2);
  margin-top: var(--fd-space-4);
  padding-top: var(--fd-space-3);
  border-top: 1px solid var(--fd-border);
}

.resources__storage-path {
  font-size: var(--fd-text-micro);
  color: var(--fd-text-secondary);
  word-break: break-all;
}

.resources__legend {
  display: flex;
  flex-direction: column;
  gap: var(--fd-space-2);
  padding-top: var(--fd-space-3);
  border-top: 1px solid var(--fd-border);
}

.resources__legend-item {
  display: flex;
  align-items: center;
  gap: var(--fd-space-2);
  font-size: var(--fd-text-micro);
  color: var(--fd-text-muted);
}

@media (max-width: 1180px) {
  .resources__layout {
    grid-template-columns: minmax(0, 1fr);
  }
}
</style>
