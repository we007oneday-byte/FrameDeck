<script setup lang="ts">
/**
 * 单个角色分组表格：视频生成 / 图像生成 / 文本编码器 / 各类解码器 …
 * 依赖列直接写出「还缺哪个解码器」，避免只装生成模型不装解码器。
 */
import FdButton from "@/components/ui/FdButton.vue";
import FdIcon from "@/components/ui/FdIcon.vue";
import FdPanel from "@/components/ui/FdPanel.vue";
import FdStatusBadge from "@/components/ui/FdStatusBadge.vue";
import { useModelInstall } from "@/features/engine/useModelInstall";
import { formatBytes } from "@/utils/format";
import type { CatalogItemStatus, ModelRole } from "@/types/domain";

const props = defineProps<{
  role: ModelRole;
  label: string;
  items: CatalogItemStatus[];
}>();

const { models, itemStatus, dependencyText, installOne, openRoot } = useModelInstall();

function subdirOf(status: CatalogItemStatus): string | undefined {
  return status.item.files[0]?.target.split("/")[0];
}
</script>

<template>
  <FdPanel
    :title="label"
    :subtitle="`${items.filter((item) => item.usable).length} 个可用 / 共 ${items.length} 个条目`"
  >
    <table class="fd-table">
      <thead>
        <tr>
          <th class="rg__col-check"><span class="rg__sr">选择</span></th>
          <th>条目</th>
          <th>体积</th>
          <th>状态</th>
          <th>依赖</th>
          <th class="rg__col-action">操作</th>
        </tr>
      </thead>
      <tbody>
        <tr v-for="status in props.items" :key="status.item.id">
          <td class="rg__col-check">
            <input
              type="checkbox"
              class="rg__check"
              :checked="models.isSelected(status.item.id)"
              :aria-label="`选择 ${status.item.label}`"
              @change="models.toggleSelected(status.item.id)"
            />
          </td>
          <td class="rg__name">
            <span class="fd-table__primary">{{ status.item.label }}</span>
            <span class="rg__tags">
              <span class="rg__tag fd-mono">{{ status.item.precision }}</span>
              <span v-if="status.item.arch !== 'all'" class="rg__tag rg__tag--warn fd-mono">
                {{ status.item.arch }} 专用
              </span>
              <span v-if="!status.item.verified" class="rg__tag rg__tag--warn">体积待联网核对</span>
            </span>
            <span v-if="status.item.note" class="rg__note">{{ status.item.note }}</span>
            <span v-if="status.incomplete_files.length" class="rg__note rg__note--warn">
              {{ status.incomplete_files.length }} 个文件体积不符，需要重新安装
            </span>
          </td>
          <td class="fd-mono">{{ formatBytes(status.item.size_bytes) }}</td>
          <td>
            <FdStatusBadge :tone="itemStatus(status).tone" :label="itemStatus(status).label" />
          </td>
          <td class="rg__dep">{{ dependencyText(status) }}</td>
          <td class="rg__col-action">
            <div class="rg__actions">
              <FdButton
                v-if="!status.installed || status.incomplete_files.length > 0"
                size="sm"
                variant="secondary"
                :loading="models.installing"
                @click="installOne(status.item.id)"
              >
                <FdIcon name="download" :size="16" />
                安装
              </FdButton>
              <FdButton
                v-else-if="status.missing_roles.length > 0"
                size="sm"
                variant="secondary"
                :loading="models.installing"
                @click="installOne(status.item.id)"
              >
                补齐依赖
              </FdButton>
              <FdButton size="sm" variant="ghost" @click="openRoot(subdirOf(status))">
                打开目录
              </FdButton>
            </div>
          </td>
        </tr>
      </tbody>
    </table>
  </FdPanel>
</template>

<style scoped>
.rg__col-check {
  width: 36px;
}

.rg__sr {
  position: absolute;
  width: 1px;
  height: 1px;
  overflow: hidden;
  clip: rect(0 0 0 0);
  white-space: nowrap;
}

.rg__col-action {
  width: 1%;
  white-space: nowrap;
}

.rg__check {
  width: 15px;
  height: 15px;
  accent-color: var(--fd-brand);
  cursor: pointer;
}

.rg__name {
  display: flex;
  flex-direction: column;
  gap: 4px;
  min-width: 0;
}

.rg__tags {
  display: flex;
  align-items: center;
  gap: var(--fd-space-1);
  flex-wrap: wrap;
}

.rg__tag {
  display: inline-flex;
  align-items: center;
  height: 18px;
  padding: 0 6px;
  border-radius: var(--fd-radius-sm);
  border: 1px solid var(--fd-border);
  background-color: var(--fd-bg-app);
  font-size: var(--fd-text-micro);
  color: var(--fd-text-secondary);
}

.rg__tag--warn {
  border-color: var(--fd-warning);
  color: var(--fd-warning);
}

.rg__note {
  max-width: 560px;
  font-size: var(--fd-text-micro);
  color: var(--fd-text-muted);
  line-height: 1.5;
}

.rg__note--warn {
  color: var(--fd-warning);
}

.rg__dep {
  max-width: 300px;
  font-size: var(--fd-text-micro);
  color: var(--fd-text-secondary);
  line-height: 1.6;
}

.rg__actions {
  display: flex;
  align-items: center;
  justify-content: flex-end;
  gap: var(--fd-space-2);
}
</style>
