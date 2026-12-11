<script setup lang="ts">
import { computed, onMounted } from "vue";
import { useRoute, useRouter } from "vue-router";
import FdButton from "@/components/ui/FdButton.vue";
import FdIcon from "@/components/ui/FdIcon.vue";
import FdPanel from "@/components/ui/FdPanel.vue";
import FdProgress from "@/components/ui/FdProgress.vue";
import FdStatusBadge from "@/components/ui/FdStatusBadge.vue";
import { useAppStore } from "@/stores/app";
import { useEngineStore } from "@/stores/engine";
import { useSettingsStore } from "@/stores/settings";
import { checkLabel, checkTone } from "@/utils/status";
import ModelLibrary from "@/features/engine/ModelLibrary.vue";

type EngineSection = "runtime" | "models" | "capabilities";

const route = useRoute();
const router = useRouter();
const app = useAppStore();
const engine = useEngineStore();
const settings = useSettingsStore();

const section = computed<EngineSection>(() => {
  const value = route.meta.engineSection;
  return typeof value === "string" ? (value as EngineSection) : "runtime";
});

const sectionSubtitle = computed(() => {
  switch (section.value) {
    case "models":
      return "模型库按 Tela 官方清单分组；安装、依赖与下载任务集中在这里。";
    case "capabilities":
      return "硬件、媒体依赖与生成能力矩阵；状态只来自本机真实探测。";
    default:
      return "运行时检测本机 Tela 安装；路径、候选与安装引导集中在这里。";
  }
});

const engineTone = computed(() => {
  switch (engine.state) {
    case "ready":
      return "success" as const;
    case "error":
      return "danger" as const;
    case "not_found":
      return "warning" as const;
    default:
      return "neutral" as const;
  }
});

const sourceLabel: Record<string, string> = {
  user_configured: "用户指定",
  app_managed: "应用托管",
  system_path: "系统 PATH",
  common_location: "常见位置",
};

const hardwareChecks = computed(
  () =>
    app.environment?.checks.filter((check) =>
      ["os-platform", "gpu-driver", "webview2-runtime", "media-ffmpeg", "media-ffprobe"].includes(
        check.id,
      ),
    ) ?? [],
);

const missingDependencies = computed(
  () => hardwareChecks.value.filter((check) => check.status !== "pass").length,
);

/** 引擎能力：在 doctor 契约测试完成前一律标注未验证，不写“支持” */
const capabilities = computed(() => [
  {
    key: "t2v",
    name: "文本转视频",
    mode: "T2V",
    detail: "以提示词直接出片，参数范围取决于所选模型。",
  },
  {
    key: "fl2va",
    name: "首尾帧生成",
    mode: "FL2VA",
    detail: "给定首帧与尾帧补齐中间运动，需要图像模型配合。",
  },
  {
    key: "ref2va",
    name: "参考素材驱动",
    mode: "Ref2VA",
    detail: "用参考图或短视频控制风格与运动。",
  },
  {
    key: "audio",
    name: "引擎原生音频",
    mode: "Audio",
    detail: "音频能力是否存在取决于引擎版本，需实测确认。",
  },
]);

onMounted(() => {
  if (!engine.discovery && !engine.discovering) void engine.discover();
  if (!app.environment) void app.bootstrap();
  if (!settings.settings) void settings.load();
});

async function chooseEngine(): Promise<void> {
  const saved = await settings.pickAndSaveEngine();
  if (saved) await engine.discover();
}

async function clearEngine(): Promise<void> {
  const cleared = await settings.clearEnginePath();
  if (cleared) await engine.discover();
}
</script>

<template>
  <div class="fd-view engine">
    <header class="engine__head">
      <div>
        <h1 class="fd-page-title">模型与引擎</h1>
        <p class="fd-text-aux">{{ sectionSubtitle }}</p>
      </div>
      <div class="fd-toolbar">
        <FdButton
          v-if="section === 'runtime'"
          variant="secondary"
          :loading="engine.discovering"
          @click="engine.discover()"
        >
          <FdIcon name="refresh" :size="16" />
          重新检测引擎
        </FdButton>
        <FdButton
          v-else-if="section === 'capabilities'"
          variant="secondary"
          :loading="app.backendState === 'checking'"
          @click="app.bootstrap()"
        >
          <FdIcon name="refresh" :size="16" />
          重新检测环境
        </FdButton>
      </div>
    </header>

    <template v-if="section === 'runtime'">
      <!-- 引擎 -->
      <FdPanel title="Tela 引擎" subtitle="FrameDeck 不自带推理引擎，运行时检测本机安装。">
        <template #actions>
          <FdStatusBadge :tone="engineTone" :label="engine.label" />
          <FdButton
            size="sm"
            variant="secondary"
            :loading="settings.saving"
            @click="chooseEngine()"
          >
            选择 tela.exe
          </FdButton>
          <FdButton
            size="sm"
            variant="ghost"
            :disabled="!settings.enginePath"
            disabled-reason="当前没有已保存的引擎路径"
            @click="clearEngine()"
          >
            清除路径
          </FdButton>
        </template>

        <p v-if="settings.lastError" class="engine__error">
          <FdIcon name="alert" :size="16" />
          {{ settings.lastError }}
        </p>

        <div class="engine__summary">
          <div class="engine__summary-item">
            <span class="fd-text-micro">当前使用</span>
            <span class="fd-mono engine__path" data-selectable>
              {{ engine.selected?.path ?? "未指定（按候选顺序自动查找）" }}
            </span>
          </div>
          <div class="engine__summary-item">
            <span class="fd-text-micro">检测时间</span>
            <span class="fd-text-aux">
              {{
                engine.discovery
                  ? new Date(engine.discovery.probed_at).toLocaleString()
                  : "尚未检测"
              }}
            </span>
          </div>
          <div class="engine__summary-item">
            <span class="fd-text-micro">版本探测</span>
            <span class="fd-text-aux">
              {{ engine.discovery?.version_probe_enabled ? "已启用" : "未启用（待 BE-WP05）" }}
            </span>
          </div>
        </div>

        <table v-if="engine.candidates.length" class="fd-table">
          <thead>
            <tr>
              <th>来源</th>
              <th>路径</th>
              <th>体积</th>
              <th>状态</th>
            </tr>
          </thead>
          <tbody>
            <tr v-for="candidate in engine.candidates" :key="candidate.path">
              <td>{{ sourceLabel[candidate.source] ?? candidate.source }}</td>
              <td class="fd-mono engine__path" data-selectable>{{ candidate.path }}</td>
              <td class="fd-mono">
                {{
                  candidate.size_bytes ? `${(candidate.size_bytes / 1048576).toFixed(1)} MB` : "—"
                }}
              </td>
              <td>
                <FdStatusBadge
                  :tone="candidate.exists ? 'success' : 'neutral'"
                  :label="candidate.exists ? '已找到' : '不存在'"
                />
              </td>
            </tr>
          </tbody>
        </table>

        <div v-if="engine.needsInstall" class="engine__guidance">
          <p class="engine__guidance-title">
            <FdIcon name="info" :size="16" />
            未检测到引擎，按以下步骤安装
          </p>
          <ol class="engine__guide-list">
            <li v-for="item in engine.guidance" :key="item.order">
              <strong>{{ item.title }}</strong>
              <span class="engine__guide-detail">{{ item.detail }}</span>
            </li>
          </ol>
          <div class="engine__doc">
            <span class="fd-text-micro">官方仓库</span>
            <code class="fd-mono engine__doc-url" data-selectable>{{
              engine.discovery?.doc_url
            }}</code>
            <FdButton size="sm" variant="ghost" @click="router.push('/setup')"
              >打开安装引导</FdButton
            >
          </div>
        </div>

        <p v-if="engine.lastError" class="engine__error">
          <FdIcon name="alert" :size="16" />
          {{ engine.lastError }}
        </p>
      </FdPanel>
    </template>

    <ModelLibrary v-else-if="section === 'models'" />

    <template v-else>
      <!-- 硬件与依赖 -->
      <FdPanel
        title="硬件与依赖"
        :subtitle="`${hardwareChecks.length - missingDependencies} / ${hardwareChecks.length} 项通过`"
      >
        <template #actions>
          <FdButton
            size="sm"
            variant="ghost"
            :loading="app.backendState === 'checking'"
            @click="app.bootstrap()"
          >
            重新检测
          </FdButton>
        </template>

        <ul class="engine__checks">
          <li v-for="check in hardwareChecks" :key="check.id" class="engine__check">
            <div class="engine__check-text">
              <span>{{ check.label }}</span>
              <span v-if="check.value" class="fd-mono engine__check-value" data-selectable>
                {{ check.value }}
              </span>
            </div>
            <FdStatusBadge :tone="checkTone(check.status)" :label="checkLabel(check.status)" />
            <p v-if="check.message" class="engine__check-msg">{{ check.message }}</p>
          </li>
        </ul>

        <div class="engine__vram">
          <div class="engine__vram-head">
            <span class="fd-text-micro">显存占用</span>
            <span class="fd-text-micro">未加载模型</span>
          </div>
          <FdProgress :value="0" size="regular" />
          <p class="fd-hint">
            显存读数为 0 是因为当前没有加载模型；真实占用会在推理期间由引擎上报，不做估算。
          </p>
        </div>
      </FdPanel>

      <!-- 能力矩阵 -->
      <FdPanel
        title="能力矩阵"
        subtitle="生成模式与参数范围需要读取对应版本 engine doctor 的真实输出后才能确认。"
      >
        <table class="fd-table">
          <thead>
            <tr>
              <th>能力</th>
              <th>模式标识</th>
              <th>状态</th>
              <th>说明</th>
            </tr>
          </thead>
          <tbody>
            <tr v-for="item in capabilities" :key="item.key">
              <td class="fd-table__primary">{{ item.name }}</td>
              <td class="fd-mono">{{ item.mode }}</td>
              <td>
                <FdStatusBadge tone="neutral" label="未验证" />
              </td>
              <td>{{ item.detail }}</td>
            </tr>
          </tbody>
        </table>
        <p class="fd-hint">
          契约测试完成后此处会显示「可用 / 不可用 / 需授权」等真实状态，并附上判定依据的命令输出。
        </p>
      </FdPanel>
    </template>
  </div>
</template>

<style scoped>
.engine {
  display: flex;
  flex-direction: column;
  gap: var(--fd-space-4);
}

.engine__head {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: var(--fd-space-4);
}

.engine__error {
  display: flex;
  align-items: center;
  gap: var(--fd-space-2);
  padding: var(--fd-space-2) var(--fd-space-3);
  border-radius: var(--fd-radius-control);
  background-color: var(--fd-danger-soft);
  color: var(--fd-danger);
  font-size: var(--fd-text-aux);
}

.engine__summary {
  display: grid;
  grid-template-columns: minmax(0, 2fr) minmax(0, 1fr) minmax(0, 1fr);
  gap: var(--fd-space-3);
  padding: var(--fd-space-3);
  border-radius: var(--fd-radius-control);
  background-color: var(--fd-bg-app);
  border: 1px solid var(--fd-border);
}

.engine__summary-item {
  display: flex;
  flex-direction: column;
  gap: 2px;
  min-width: 0;
}

.engine__path {
  font-size: var(--fd-text-micro);
  color: var(--fd-text-secondary);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.engine__guidance {
  display: flex;
  flex-direction: column;
  gap: var(--fd-space-3);
  padding: var(--fd-space-4);
  border-radius: var(--fd-radius-control);
  border: 1px solid var(--fd-warning);
  background-color: var(--fd-warning-soft);
}

.engine__guidance-title {
  display: flex;
  align-items: center;
  gap: var(--fd-space-2);
  font-size: var(--fd-text-aux);
  color: var(--fd-warning);
}

.engine__guide-list {
  display: flex;
  flex-direction: column;
  gap: var(--fd-space-2);
  padding-left: var(--fd-space-4);
  list-style: decimal;
  font-size: var(--fd-text-aux);
  line-height: 1.7;
  color: var(--fd-text-secondary);
}

.engine__guide-list strong {
  color: var(--fd-text-primary);
  font-weight: 600;
  margin-right: var(--fd-space-2);
}

.engine__guide-detail {
  color: var(--fd-text-secondary);
}

.engine__doc {
  display: flex;
  align-items: center;
  gap: var(--fd-space-3);
  padding-top: var(--fd-space-2);
  border-top: 1px solid var(--fd-border);
}

.engine__doc-url {
  font-size: var(--fd-text-micro);
  color: var(--fd-text-secondary);
}

.engine__checks {
  display: flex;
  flex-direction: column;
}

.engine__check {
  display: grid;
  grid-template-columns: minmax(0, 1fr) auto;
  align-items: center;
  gap: var(--fd-space-2) var(--fd-space-3);
  padding: var(--fd-space-2) 0;
  border-bottom: 1px solid var(--fd-border);
}

.engine__check:last-child {
  border-bottom: none;
}

.engine__check-text {
  display: flex;
  align-items: baseline;
  gap: var(--fd-space-3);
  min-width: 0;
}

.engine__check-value {
  font-size: var(--fd-text-micro);
  color: var(--fd-text-secondary);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.engine__check-msg {
  grid-column: 1 / -1;
  font-size: var(--fd-text-aux);
  color: var(--fd-text-muted);
  line-height: 1.6;
}

.engine__vram {
  display: flex;
  flex-direction: column;
  gap: var(--fd-space-2);
  padding-top: var(--fd-space-3);
  border-top: 1px solid var(--fd-border);
}

.engine__vram-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
}
</style>
