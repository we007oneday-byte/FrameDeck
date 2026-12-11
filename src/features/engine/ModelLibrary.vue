<script setup lang="ts">
/**
 * 模型库：由 Tela 官方清单驱动，按角色分组，生成模型必须配齐解码器才算可用。
 *
 * 事实边界：
 * - 「官方清单」条目全部来自 Tela 官方 README / CLI 文档与 MiniMax-H3 模型卡；
 * - 「社区浏览」只读，不提供安装，避免把任意 HF 模型伪装成 Tela 可运行模型；
 * - 一切可用性判断来自后端探测，前端不猜测依赖是否满足。
 */
import { computed, onErrorCaptured, onMounted, ref } from "vue";
import FdButton from "@/components/ui/FdButton.vue";
import FdEmptyState from "@/components/ui/FdEmptyState.vue";
import FdIcon from "@/components/ui/FdIcon.vue";
import FdPanel from "@/components/ui/FdPanel.vue";
import FdProgress from "@/components/ui/FdProgress.vue";
import FdSearchInput from "@/components/ui/FdSearchInput.vue";
import FdSelect from "@/components/ui/FdSelect.vue";
import FdStatusBadge from "@/components/ui/FdStatusBadge.vue";
import FdTabs from "@/components/ui/FdTabs.vue";
import ModelRoleGroup from "@/features/engine/ModelRoleGroup.vue";
import { useModelInstall } from "@/features/engine/useModelInstall";
import { getCommunityModelDetail, searchCommunityModels } from "@/services/tauri/models";
import { formatBytes, formatDateTime } from "@/utils/format";
import type { BadgeTone } from "@/utils/status";
import type { ModelDetail, ModelSearchResult, ModelSource, StackStatus } from "@/types/domain";

const { models, revealError, roleLabel, installIds, installOne, openRoot, stackTone } =
  useModelInstall();

const tab = ref<"catalog" | "community" | "jobs">("catalog");
const communitySource = ref<ModelSource>("huggingface");
const communityQuery = ref("");
const communityResult = ref<ModelSearchResult | null>(null);
const communityDetail = ref<ModelDetail | null>(null);
const communityLoading = ref(false);
const communityError = ref<string | null>(null);

const tabs = computed(() => [
  { key: "catalog", label: "官方清单", count: models.items.length },
  { key: "community", label: "社区浏览" },
  { key: "jobs", label: "安装任务", count: models.activeJobs.length },
]);

const usableCount = computed(() => models.items.filter((item) => item.usable).length);
const installedCount = computed(() => models.items.filter((item) => item.installed).length);

const selectedSummary = computed(() => {
  let bytes = 0;
  for (const id of models.selectedIds) {
    const status = models.items.find((item) => item.item.id === id);
    if (status?.installed) continue;
    bytes += status?.item.size_bytes ?? 0;
  }
  return { count: models.selectedIds.length, bytes };
});

const sourceOptions = [
  { value: "huggingface", label: "HuggingFace（镜像）" },
  { value: "modelscope", label: "魔搭 ModelScope" },
];

onMounted(() => {
  if (!models.library) void models.init();
});

/**
 * 渲染兜底：分组表格的数据结构一旦与 IPC 契约不一致，
 * 让用户看到一句可行动的提示，而不是整块白屏。
 */
const renderError = ref<string | null>(null);
onErrorCaptured((error) => {
  renderError.value = error instanceof Error ? error.message : String(error);
  return false;
});

function jobPercent(job: { downloaded_bytes: number; total_bytes?: number }): number | null {
  if (!job.total_bytes || job.total_bytes <= 0) return null;
  return (job.downloaded_bytes / job.total_bytes) * 100;
}

function jobTone(state: string): BadgeTone {
  switch (state) {
    case "succeeded":
      return "success";
    case "running":
      return "brand";
    case "failed":
      return "danger";
    case "cancelled":
      return "neutral";
    default:
      return "info";
  }
}

function jobLabel(state: string): string {
  switch (state) {
    case "queued":
      return "排队中";
    case "running":
      return "下载中";
    case "succeeded":
      return "已完成";
    case "failed":
      return "失败";
    case "cancelled":
      return "已取消";
    default:
      return state;
  }
}

async function installSelected(): Promise<void> {
  const ok = await installIds([...models.selectedIds], "自定义组合");
  if (ok) models.clearSelected();
}

function installStack(stack: StackStatus): void {
  void installIds([...stack.stack.items], stack.stack.label);
}

async function runSearch(): Promise<void> {
  communityLoading.value = true;
  communityError.value = null;
  communityDetail.value = null;
  try {
    communityResult.value = await searchCommunityModels(
      communitySource.value,
      communityQuery.value.trim(),
    );
  } catch (error) {
    communityError.value = error instanceof Error ? error.message : "检索失败，请查看日志。";
    communityResult.value = null;
  } finally {
    communityLoading.value = false;
  }
}

async function openCommunityDetail(repoId: string): Promise<void> {
  communityLoading.value = true;
  communityError.value = null;
  try {
    communityDetail.value = await getCommunityModelDetail(communitySource.value, repoId);
  } catch (error) {
    communityError.value = error instanceof Error ? error.message : "读取仓库详情失败。";
  } finally {
    communityLoading.value = false;
  }
}
</script>

<template>
  <div class="models">
    <FdPanel
      title="模型库"
      subtitle="清单来自 Tela 官方文档；「可用」由本机文件 + 解码器依赖共同判定。"
    >
      <template #actions>
        <FdButton size="sm" variant="ghost" :loading="models.loading" @click="models.refresh()">
          <FdIcon name="refresh" :size="16" />
          重新扫描
        </FdButton>
        <FdButton size="sm" variant="secondary" @click="openRoot()">打开模型目录</FdButton>
      </template>

      <div class="models__summary">
        <div class="models__summary-item models__summary-item--path">
          <span class="fd-text-micro">模型根目录（TELA_MODELS 结构）</span>
          <span class="fd-mono models__path" data-selectable>{{ models.root || "—" }}</span>
        </div>
        <div class="models__summary-item">
          <span class="fd-text-micro">可用 / 已装 / 条目</span>
          <span class="fd-mono">{{ usableCount }} / {{ installedCount }} / {{ models.items.length }}</span>
        </div>
        <div class="models__summary-item">
          <span class="fd-text-micro">已安装占用</span>
          <span class="fd-mono">{{ formatBytes(models.installedBytes) }}</span>
        </div>
      </div>

      <p v-if="models.lastError" class="models__error">
        <FdIcon name="alert" :size="16" />
        {{ models.lastError }}
      </p>
      <p v-if="revealError" class="models__error">
        <FdIcon name="alert" :size="16" />
        {{ revealError }}
      </p>

      <!-- 防呆提示：有生成模型但缺解码器 -->
      <div v-if="models.brokenGenerators.length" class="models__blocker">
        <p class="models__blocker-title">
          <FdIcon name="alert" :size="16" />
          {{ models.brokenGenerators.length }} 个生成模型缺少必需的解码器，Tela 无法直接运行
        </p>
        <ul class="models__blocker-list">
          <li v-for="status in models.brokenGenerators" :key="status.item.id">
            <strong>{{ status.item.label }}</strong>
            缺 {{ status.missing_roles.map(roleLabel).join("、") }}
            <FdButton
              size="sm"
              variant="ghost"
              :loading="models.installing"
              @click="installOne(status.item.id)"
            >
              补齐
            </FdButton>
          </li>
        </ul>
      </div>

      <FdTabs v-model="tab" :items="tabs" />
    </FdPanel>

    <!-- 官方清单：按角色分组 -->
    <template v-if="tab === 'catalog'">
      <p v-if="renderError" class="models__error">
        <FdIcon name="alert" :size="16" />
        模型清单显示异常：{{ renderError }}。请点「重新扫描」重试，或到「日志与诊断」导出诊断报告。
      </p>
      <ModelRoleGroup
        v-for="group in models.byRole"
        :key="group.role"
        :role="group.role"
        :label="group.label"
        :items="group.items"
      />

      <FdPanel
        title="官方组合"
        subtitle="一次装齐「生成模型 + 文本编码器 + 解码器」，避免只装了一半。"
      >
        <div class="models__stacks">
          <article v-for="stack in models.stacks" :key="stack.stack.id" class="models__stack">
            <header class="models__stack-head">
              <div class="models__stack-titles">
                <h3 class="models__stack-title">{{ stack.stack.label }}</h3>
                <p class="models__stack-desc">{{ stack.stack.description }}</p>
              </div>
              <FdStatusBadge
                :tone="stackTone(stack)"
                :label="stack.usable ? '可直接使用' : `${stack.installed_items} / ${stack.total_items}`"
              />
            </header>

            <ul class="models__stack-items">
              <li
                v-for="id in stack.stack.items"
                :key="id"
                :class="{
                  'models__stack-item--done': models.items.find((s) => s.item.id === id)?.installed,
                }"
              >
                <FdIcon
                  :name="models.items.find((s) => s.item.id === id)?.installed ? 'check' : 'box'"
                  :size="16"
                />
                {{ models.items.find((s) => s.item.id === id)?.item.label ?? id }}
              </li>
            </ul>

            <footer class="models__stack-foot">
              <FdButton
                size="sm"
                :variant="stack.usable ? 'ghost' : 'primary'"
                :loading="models.installing"
                @click="installStack(stack)"
              >
                <FdIcon name="download" :size="16" />
                {{
                  stack.usable
                    ? "重新校验并补齐"
                    : `安装缺失的 ${stack.total_items - stack.installed_items} 项`
                }}
              </FdButton>
            </footer>
          </article>
        </div>
      </FdPanel>

      <div v-if="models.selectedIds.length" class="models__submit">
        <span class="fd-text-aux">
          已选 {{ selectedSummary.count }} 项，待下载约 {{ formatBytes(selectedSummary.bytes) }}（体积未知的条目不计入）
        </span>
        <div class="models__submit-actions">
          <FdButton variant="ghost" @click="models.clearSelected()">清空</FdButton>
          <FdButton variant="primary" :loading="models.installing" @click="installSelected()">
            <FdIcon name="download" :size="16" />
            安装并补齐依赖
          </FdButton>
        </div>
      </div>
    </template>

    <!-- 社区浏览 -->
    <FdPanel
      v-else-if="tab === 'community'"
      title="社区浏览"
      subtitle="只读核对：Tela 仅支持 MiniMax-H3 系列，社区模型不会作为可安装条目出现。"
    >
      <div class="models__search">
        <FdSelect v-model="communitySource" :options="sourceOptions" aria-label="模型来源" />
        <FdSearchInput
          v-model="communityQuery"
          placeholder="按仓库名检索，例如 MiniMax-H3"
          width="320px"
        />
        <FdButton variant="secondary" :loading="communityLoading" @click="runSearch()">
          <FdIcon name="search" :size="16" />
          检索
        </FdButton>
      </div>

      <p v-if="communityResult?.note" class="models__hint">
        <FdIcon name="info" :size="16" />
        {{ communityResult.note }}
      </p>
      <p v-if="communityError" class="models__error">
        <FdIcon name="alert" :size="16" />
        {{ communityError }}
      </p>

      <table v-if="communityResult?.items.length" class="fd-table">
        <thead>
          <tr>
            <th>仓库</th>
            <th>任务</th>
            <th>下载</th>
            <th>许可</th>
            <th class="models__col-action"><span class="models__sr">操作</span></th>
          </tr>
        </thead>
        <tbody>
          <tr v-for="item in communityResult.items" :key="item.repo_id">
            <td class="fd-mono models__repo">{{ item.repo_id }}</td>
            <td>{{ item.task ?? "—" }}</td>
            <td class="fd-mono">{{ item.downloads ?? "—" }}</td>
            <td>{{ item.license ?? "—" }}</td>
            <td class="models__col-action">
              <FdButton size="sm" variant="ghost" @click="openCommunityDetail(item.repo_id)">
                查看文件
              </FdButton>
            </td>
          </tr>
        </tbody>
      </table>

      <FdEmptyState
        v-else-if="!communityLoading"
        icon="search"
        title="还没有检索结果"
        description="输入仓库名后检索；结果仅用于核对文件清单与许可，不支持一键安装。"
      />

      <div v-if="communityDetail" class="models__detail">
        <header class="models__detail-head">
          <div>
            <h3 class="models__stack-title">{{ communityDetail.display_name }}</h3>
            <span class="fd-mono fd-text-micro">{{ communityDetail.repo_id }}</span>
          </div>
          <div class="models__detail-meta">
            <span class="fd-text-micro">文件 {{ communityDetail.files.length }} 个</span>
            <span class="fd-text-micro">合计 {{ formatBytes(communityDetail.total_size_bytes) }}</span>
            <span class="fd-text-micro">更新 {{ formatDateTime(communityDetail.updated_at) }}</span>
          </div>
        </header>
        <ul class="models__files">
          <li v-for="file in communityDetail.files" :key="file.path">
            <span class="fd-mono models__repo">{{ file.path }}</span>
            <span class="fd-mono fd-text-micro">{{ formatBytes(file.size_bytes) }}</span>
          </li>
        </ul>
      </div>
    </FdPanel>

    <!-- 安装任务 -->
    <FdPanel v-else title="安装任务" subtitle="进度按磁盘真实写入字节统计，不做估算。">
      <FdEmptyState
        v-if="models.jobs.length === 0"
        icon="download"
        title="还没有安装任务"
        description="在「官方清单」里选择条目后开始安装，任务会在这里显示进度与结果。"
      />

      <ul v-else class="models__jobs">
        <li v-for="job in models.jobs" :key="job.job_id" class="models__job">
          <div class="models__job-head">
            <div class="models__job-titles">
              <span class="fd-table__primary">{{ job.label }}</span>
              <span class="fd-text-micro models__job-sub">
                文件 {{ job.files_done }} / {{ job.files_total }} ·
                {{ formatBytes(job.downloaded_bytes) }}
                <template v-if="job.total_bytes"> / {{ formatBytes(job.total_bytes) }}</template>
              </span>
            </div>
            <FdStatusBadge :tone="jobTone(job.state)" :label="jobLabel(job.state)" />
            <FdButton
              v-if="job.state === 'running' || job.state === 'queued'"
              size="sm"
              variant="ghost"
              @click="models.cancel(job.job_id)"
            >
              取消
            </FdButton>
          </div>

          <FdProgress :value="jobPercent(job)" size="regular" />

          <p class="fd-mono models__job-file">{{ job.current_file ?? job.finished_at ?? "" }}</p>
          <p v-if="job.error_message" class="models__error">
            <FdIcon name="alert" :size="16" />
            {{ job.error_message }}
          </p>
        </li>
      </ul>
    </FdPanel>
  </div>
</template>

<style scoped>
.models {
  display: flex;
  flex-direction: column;
  gap: var(--fd-space-4);
}

.models__summary {
  display: grid;
  grid-template-columns: minmax(0, 2.2fr) minmax(0, 1fr) minmax(0, 1fr);
  gap: var(--fd-space-3);
  padding: var(--fd-space-3);
  margin-bottom: var(--fd-space-3);
  border: 1px solid var(--fd-border);
  border-radius: var(--fd-radius-control);
  background-color: var(--fd-bg-app);
}

.models__summary-item {
  display: flex;
  flex-direction: column;
  gap: 2px;
  min-width: 0;
}

.models__path {
  font-size: var(--fd-text-micro);
  color: var(--fd-text-secondary);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.models__error,
.models__hint {
  display: flex;
  align-items: center;
  gap: var(--fd-space-2);
  padding: var(--fd-space-2) var(--fd-space-3);
  margin-top: var(--fd-space-2);
  border-radius: var(--fd-radius-control);
  font-size: var(--fd-text-aux);
}

.models__error {
  background-color: var(--fd-danger-soft);
  color: var(--fd-danger);
}

.models__hint {
  background-color: var(--fd-bg-app);
  border: 1px solid var(--fd-border);
  color: var(--fd-text-secondary);
}

.models__blocker {
  display: flex;
  flex-direction: column;
  gap: var(--fd-space-2);
  padding: var(--fd-space-3) var(--fd-space-4);
  margin-bottom: var(--fd-space-3);
  border: 1px solid var(--fd-danger);
  border-radius: var(--fd-radius-control);
  background-color: var(--fd-danger-soft);
}

.models__blocker-title {
  display: flex;
  align-items: center;
  gap: var(--fd-space-2);
  font-size: var(--fd-text-aux);
  font-weight: 500;
  color: var(--fd-danger);
}

.models__blocker-list {
  display: flex;
  flex-direction: column;
  gap: var(--fd-space-1);
  font-size: var(--fd-text-aux);
  color: var(--fd-text-secondary);
}

.models__blocker-list li {
  display: flex;
  align-items: center;
  gap: var(--fd-space-2);
  flex-wrap: wrap;
}

.models__sr {
  position: absolute;
  width: 1px;
  height: 1px;
  overflow: hidden;
  clip: rect(0 0 0 0);
  white-space: nowrap;
}

.models__col-action {
  width: 1%;
  white-space: nowrap;
}

.models__stacks {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(320px, 1fr));
  gap: var(--fd-space-3);
}

.models__stack {
  display: flex;
  flex-direction: column;
  gap: var(--fd-space-3);
  padding: var(--fd-space-4);
  border: 1px solid var(--fd-border);
  border-radius: var(--fd-radius-control);
  background-color: var(--fd-bg-app);
}

.models__stack-head {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: var(--fd-space-3);
}

.models__stack-titles {
  display: flex;
  flex-direction: column;
  gap: 2px;
  min-width: 0;
}

.models__stack-title {
  font-size: var(--fd-text-body);
  font-weight: 600;
  color: var(--fd-text-primary);
}

.models__stack-desc {
  font-size: var(--fd-text-micro);
  color: var(--fd-text-muted);
  line-height: 1.6;
}

.models__stack-items {
  display: flex;
  flex-direction: column;
  gap: var(--fd-space-1);
  font-size: var(--fd-text-aux);
  color: var(--fd-text-muted);
}

.models__stack-items li {
  display: flex;
  align-items: center;
  gap: var(--fd-space-2);
}

.models__stack-item--done {
  color: var(--fd-success);
}

.models__stack-foot {
  display: flex;
  justify-content: flex-end;
}

.models__submit {
  position: sticky;
  bottom: 0;
  z-index: 2;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--fd-space-4);
  padding: var(--fd-space-3) var(--fd-space-4);
  border: 1px solid var(--fd-border-strong);
  border-radius: var(--fd-radius-panel);
  background-color: var(--fd-bg-panel);
  box-shadow: var(--fd-shadow-panel);
}

.models__submit-actions {
  display: flex;
  align-items: center;
  gap: var(--fd-space-2);
}

.models__search {
  display: flex;
  align-items: center;
  gap: var(--fd-space-2);
  flex-wrap: wrap;
}

.models__repo {
  font-size: var(--fd-text-micro);
  color: var(--fd-text-secondary);
  word-break: break-all;
}

.models__detail {
  display: flex;
  flex-direction: column;
  gap: var(--fd-space-3);
  margin-top: var(--fd-space-4);
  padding-top: var(--fd-space-3);
  border-top: 1px solid var(--fd-border);
}

.models__detail-head {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: var(--fd-space-3);
}

.models__detail-meta {
  display: flex;
  align-items: center;
  gap: var(--fd-space-3);
}

.models__files {
  display: flex;
  flex-direction: column;
  max-height: 260px;
  overflow-y: auto;
  border: 1px solid var(--fd-border);
  border-radius: var(--fd-radius-control);
}

.models__files li {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--fd-space-3);
  padding: var(--fd-space-2) var(--fd-space-3);
  border-bottom: 1px solid var(--fd-border);
}

.models__files li:last-child {
  border-bottom: none;
}

.models__jobs {
  display: flex;
  flex-direction: column;
  gap: var(--fd-space-3);
}

.models__job {
  display: flex;
  flex-direction: column;
  gap: var(--fd-space-2);
  padding: var(--fd-space-3);
  border: 1px solid var(--fd-border);
  border-radius: var(--fd-radius-control);
  background-color: var(--fd-bg-app);
}

.models__job-head {
  display: flex;
  align-items: center;
  gap: var(--fd-space-3);
}

.models__job-titles {
  display: flex;
  flex-direction: column;
  flex: 1;
  gap: 2px;
  min-width: 0;
}

.models__job-sub {
  color: var(--fd-text-muted);
}

.models__job-file {
  font-size: var(--fd-text-micro);
  color: var(--fd-text-muted);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
</style>
