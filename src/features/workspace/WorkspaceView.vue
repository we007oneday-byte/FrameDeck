<script setup lang="ts">
import { computed, ref } from "vue";
import { useRouter } from "vue-router";
import FdButton from "@/components/ui/FdButton.vue";
import FdIcon from "@/components/ui/FdIcon.vue";
import FdPanel from "@/components/ui/FdPanel.vue";
import FdTabs from "@/components/ui/FdTabs.vue";
import { useEngineStore } from "@/stores/engine";

const router = useRouter();
const engine = useEngineStore();

const libraryTab = ref("assets");
const libraryOpen = ref(true);
const inspectorOpen = ref(true);
const timelineOpen = ref(true);

const libraryTabs = [
  { key: "assets", label: "素材" },
  { key: "script", label: "剧本" },
  { key: "shots", label: "分镜" },
];

const librarySections = [
  { key: "video", label: "视频", icon: "film" as const },
  { key: "image", label: "图片", icon: "image" as const },
  { key: "audio", label: "音频", icon: "music" as const },
];

const tracks = [
  { key: "video", label: "视频轨", tone: "brand" },
  { key: "ref", label: "参考轨", tone: "info" },
  { key: "audio", label: "音频轨", tone: "success" },
];

const zoom = ref(100);
const engineReady = computed(() => engine.state === "ready");

function zoomBy(delta: number): void {
  zoom.value = Math.min(200, Math.max(25, zoom.value + delta));
}
</script>

<template>
  <div class="workspace">
    <!-- 工作区工具条 -->
    <div class="workspace__bar">
      <div class="workspace__bar-left">
        <span class="workspace__project">未打开项目</span>
        <span class="workspace__divider" />
        <span class="fd-text-micro">保存状态：—</span>
      </div>

      <div class="workspace__bar-center">
        <button type="button" class="workspace__icon-btn" disabled title="上一帧（时间线接入后可用）">
          <FdIcon name="chevron-left" :size="16" />
        </button>
        <button type="button" class="workspace__icon-btn" disabled title="播放（时间线接入后可用）">
          <FdIcon name="play" :size="16" />
        </button>
        <button type="button" class="workspace__icon-btn" disabled title="下一帧（时间线接入后可用）">
          <FdIcon name="chevron-right" :size="16" />
        </button>
        <span class="fd-mono workspace__time">00:00:00:00</span>
      </div>

      <div class="workspace__bar-right">
        <span class="fd-text-micro">缩放</span>
        <button type="button" class="workspace__icon-btn" @click="zoomBy(-10)">
          <FdIcon name="chevron-down" :size="16" />
        </button>
        <span class="fd-mono workspace__zoom">{{ zoom }}%</span>
        <button type="button" class="workspace__icon-btn" @click="zoomBy(10)">
          <FdIcon name="chevron-down" :size="16" class="workspace__rotate" />
        </button>
        <span class="workspace__divider" />
        <button
          type="button"
          class="workspace__icon-btn"
          :class="{ 'workspace__icon-btn--on': libraryOpen }"
          title="素材库"
          @click="libraryOpen = !libraryOpen"
        >
          <FdIcon name="box" :size="16" />
        </button>
        <button
          type="button"
          class="workspace__icon-btn"
          :class="{ 'workspace__icon-btn--on': inspectorOpen }"
          title="属性检查器"
          @click="inspectorOpen = !inspectorOpen"
        >
          <FdIcon name="settings" :size="16" />
        </button>
        <button
          type="button"
          class="workspace__icon-btn"
          :class="{ 'workspace__icon-btn--on': timelineOpen }"
          title="时间线"
          @click="timelineOpen = !timelineOpen"
        >
          <FdIcon name="list" :size="16" />
        </button>
      </div>
    </div>

    <div class="workspace__body">
      <!-- 左：素材库 -->
      <aside v-if="libraryOpen" class="workspace__library">
        <div class="workspace__zone-head">
          <span class="fd-text-micro">素材库</span>
          <FdButton size="sm" variant="ghost" disabled disabled-reason="素材导入依赖资源服务（BE-WP07）">
            <FdIcon name="plus" :size="16" />
          </FdButton>
        </div>
        <div class="workspace__zone-tabs">
          <FdTabs v-model="libraryTab" :items="libraryTabs" />
        </div>

        <div class="workspace__zone-body fd-scroll">
          <template v-if="libraryTab === 'assets'">
            <div v-for="section in librarySections" :key="section.key" class="workspace__group">
              <p class="workspace__group-title">
                <FdIcon :name="section.icon" :size="16" />
                {{ section.label }}
                <span class="fd-mono workspace__count">0</span>
              </p>
              <p class="fd-text-micro workspace__group-empty">暂无素材</p>
            </div>
            <p class="workspace__tip">
              素材由项目目录扫描得到；项目服务接入后，这里会显示缩略图、时长与缺失状态。
            </p>
          </template>

          <template v-else-if="libraryTab === 'script'">
            <p class="workspace__tip">
              剧本编辑器支持分场、角色与台词结构；当前没有打开的项目，编辑器不可用。
            </p>
          </template>

          <template v-else>
            <p class="workspace__tip">
              分镜列表与画布节点一一对应，用于把文字镜头转换为生成任务。
            </p>
          </template>
        </div>
      </aside>

      <!-- 中：画布 -->
      <section class="workspace__canvas">
        <div class="workspace__canvas-grid" aria-hidden="true" />
        <div class="workspace__canvas-stage">
          <FdIcon name="layers" :size="20" />
          <p class="workspace__canvas-title">画布为空</p>
          <p class="workspace__canvas-desc">
            节点画布用于组织文本、图片、视频与生成任务之间的关系。节点编辑与连线随
            <span class="fd-mono">FE-WP06</span> 接入，当前仅提供布局与交互骨架。
          </p>
          <div class="workspace__canvas-actions">
            <FdButton variant="secondary" @click="router.push('/projects')">打开项目</FdButton>
            <FdButton
              variant="ghost"
              disabled
              disabled-reason="添加节点依赖画布编辑器（FE-WP06）"
            >
              添加节点
            </FdButton>
          </div>
        </div>

        <div v-if="!engineReady" class="workspace__canvas-notice">
          <FdIcon name="alert" :size="16" />
          引擎未就绪：可以编辑与排版，但无法排队生成。
          <button type="button" class="workspace__link" @click="router.push('/setup')">去安装</button>
        </div>
      </section>

      <!-- 右：属性检查器 -->
      <aside v-if="inspectorOpen" class="workspace__inspector">
        <div class="workspace__zone-head">
          <span class="fd-text-micro">属性</span>
        </div>
        <div class="workspace__zone-body fd-scroll">
          <p class="workspace__tip">未选中任何对象。选中节点、素材或片段后在此编辑参数。</p>

          <dl class="workspace__props">
            <div>
              <dt class="fd-text-micro">对象类型</dt>
              <dd class="fd-text-aux">—</dd>
            </div>
            <div>
              <dt class="fd-text-micro">生成模式</dt>
              <dd class="fd-text-aux">—</dd>
            </div>
            <div>
              <dt class="fd-text-micro">分辨率 / 帧率</dt>
              <dd class="fd-text-aux">—</dd>
            </div>
            <div>
              <dt class="fd-text-micro">显存预算</dt>
              <dd class="fd-text-aux">—</dd>
            </div>
          </dl>

          <FdPanel title="生成参数" subtitle="参数范围需要读取引擎 doctor 输出，当前不可编辑。" dense>
            <p class="workspace__tip">选中可生成的节点后，这里会显示模型、步数、引导强度与随机种子。</p>
          </FdPanel>
        </div>
      </aside>
    </div>

    <!-- 底：时间线 -->
    <section v-if="timelineOpen" class="workspace__timeline">
      <div class="workspace__zone-head">
        <span class="fd-text-micro">时间线</span>
        <span class="fd-text-micro">时间线编排随 FE-WP08 接入</span>
      </div>
      <div class="workspace__timeline-body">
        <div class="workspace__ruler" aria-hidden="true">
          <span v-for="tick in 8" :key="tick" class="workspace__tick fd-mono">{{ (tick - 1) * 5 }}s</span>
        </div>
        <div v-for="track in tracks" :key="track.key" class="workspace__track">
          <span class="workspace__track-label">{{ track.label }}</span>
          <div class="workspace__track-lane" />
        </div>
      </div>
    </section>
  </div>
</template>

<style scoped>
.workspace {
  display: flex;
  flex-direction: column;
  height: 100%;
  background-color: var(--fd-bg-app);
}

/* ---------- 工具条 ---------- */
.workspace__bar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--fd-space-3);
  height: var(--fd-workspace-bar-height);
  flex: none;
  padding: 0 var(--fd-space-3);
  border-bottom: 1px solid var(--fd-border);
  background-color: var(--fd-bg-sidebar);
}

.workspace__bar-left,
.workspace__bar-center,
.workspace__bar-right {
  display: flex;
  align-items: center;
  gap: var(--fd-space-2);
  min-width: 0;
}

.workspace__project {
  font-size: var(--fd-text-aux);
  color: var(--fd-text-primary);
  font-weight: 500;
}

.workspace__divider {
  width: 1px;
  height: 16px;
  background-color: var(--fd-border);
}

.workspace__icon-btn {
  display: grid;
  place-items: center;
  width: var(--fd-control-sm);
  height: var(--fd-control-sm);
  border-radius: var(--fd-radius-sm);
  color: var(--fd-text-secondary);
  transition: background-color var(--fd-motion-fast) var(--fd-ease-out);
}

.workspace__icon-btn:hover:not(:disabled) {
  background-color: var(--fd-bg-surface);
  color: var(--fd-text-primary);
}

.workspace__icon-btn--on {
  background-color: var(--fd-brand-soft);
  color: var(--fd-brand);
}

.workspace__icon-btn:disabled {
  opacity: 0.4;
  cursor: not-allowed;
}

.workspace__rotate {
  transform: rotate(180deg);
}

.workspace__time,
.workspace__zoom {
  font-size: var(--fd-text-aux);
  color: var(--fd-text-secondary);
}

/* ---------- 三栏主体 ---------- */
.workspace__body {
  display: flex;
  flex: 1;
  min-height: 0;
}

.workspace__library,
.workspace__inspector {
  display: flex;
  flex-direction: column;
  flex: none;
  min-height: 0;
  background-color: var(--fd-bg-sidebar);
}

.workspace__library {
  width: 240px;
  border-right: 1px solid var(--fd-border);
}

.workspace__inspector {
  width: var(--fd-inspector-width);
  border-left: 1px solid var(--fd-border);
}

.workspace__zone-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--fd-space-2);
  height: 34px;
  padding: 0 var(--fd-space-3);
  flex: none;
  border-bottom: 1px solid var(--fd-border);
}

.workspace__zone-tabs {
  padding: var(--fd-space-2) var(--fd-space-3);
  flex: none;
}

.workspace__zone-body {
  flex: 1;
  padding: var(--fd-space-3);
  display: flex;
  flex-direction: column;
  gap: var(--fd-space-3);
}

.workspace__group {
  display: flex;
  flex-direction: column;
  gap: var(--fd-space-1);
}

.workspace__group-title {
  display: flex;
  align-items: center;
  gap: var(--fd-space-2);
  font-size: var(--fd-text-aux);
  color: var(--fd-text-secondary);
}

.workspace__count {
  margin-left: auto;
  font-size: var(--fd-text-micro);
  color: var(--fd-text-muted);
}

.workspace__group-empty {
  padding-left: var(--fd-space-6);
}

.workspace__tip {
  font-size: var(--fd-text-micro);
  color: var(--fd-text-muted);
  line-height: 1.7;
}

/* ---------- 画布 ---------- */
.workspace__canvas {
  position: relative;
  flex: 1;
  min-width: 0;
  overflow: hidden;
  display: grid;
  place-items: center;
  background-color: var(--fd-bg-app);
}

.workspace__canvas-grid {
  position: absolute;
  inset: 0;
  background-image: radial-gradient(var(--fd-border) 1px, transparent 1px);
  background-size: 24px 24px;
  opacity: 0.55;
}

.workspace__canvas-stage {
  position: relative;
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: var(--fd-space-2);
  max-width: 420px;
  padding: var(--fd-space-6);
  text-align: center;
  color: var(--fd-text-muted);
}

.workspace__canvas-title {
  font-size: var(--fd-text-section);
  font-weight: 600;
  color: var(--fd-text-secondary);
}

.workspace__canvas-desc {
  font-size: var(--fd-text-aux);
  line-height: 1.7;
  color: var(--fd-text-muted);
}

.workspace__canvas-actions {
  display: flex;
  gap: var(--fd-space-2);
  margin-top: var(--fd-space-2);
}

.workspace__canvas-notice {
  position: absolute;
  left: var(--fd-space-3);
  bottom: var(--fd-space-3);
  display: flex;
  align-items: center;
  gap: var(--fd-space-2);
  padding: var(--fd-space-2) var(--fd-space-3);
  border-radius: var(--fd-radius-control);
  border: 1px solid var(--fd-warning);
  background-color: var(--fd-warning-soft);
  color: var(--fd-warning);
  font-size: var(--fd-text-micro);
}

.workspace__link {
  color: var(--fd-brand);
  font-size: var(--fd-text-micro);
  text-decoration: underline;
}

/* ---------- 属性 ---------- */
.workspace__props {
  display: flex;
  flex-direction: column;
  gap: var(--fd-space-2);
  margin: 0;
}

.workspace__props div {
  display: flex;
  align-items: baseline;
  justify-content: space-between;
  gap: var(--fd-space-2);
  padding-bottom: var(--fd-space-2);
  border-bottom: 1px solid var(--fd-border);
}

/* ---------- 时间线 ---------- */
.workspace__timeline {
  flex: none;
  height: 184px;
  display: flex;
  flex-direction: column;
  border-top: 1px solid var(--fd-border);
  background-color: var(--fd-bg-sidebar);
}

.workspace__timeline-body {
  flex: 1;
  min-height: 0;
  padding: var(--fd-space-2) var(--fd-space-3);
  display: flex;
  flex-direction: column;
  gap: var(--fd-space-2);
  overflow: auto;
}

.workspace__ruler {
  display: flex;
  justify-content: space-between;
  padding: 0 var(--fd-space-1);
  border-bottom: 1px solid var(--fd-border);
  padding-bottom: var(--fd-space-1);
}

.workspace__tick {
  font-size: var(--fd-text-micro);
  color: var(--fd-text-muted);
}

.workspace__track {
  display: grid;
  grid-template-columns: 88px minmax(0, 1fr);
  align-items: center;
  gap: var(--fd-space-2);
}

.workspace__track-label {
  font-size: var(--fd-text-micro);
  color: var(--fd-text-secondary);
}

.workspace__track-lane {
  height: 26px;
  border-radius: var(--fd-radius-sm);
  border: 1px dashed var(--fd-border);
  background-color: var(--fd-bg-app);
}
</style>
