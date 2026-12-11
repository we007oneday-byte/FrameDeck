<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import { useRoute, useRouter } from "vue-router";
import FdButton from "@/components/ui/FdButton.vue";
import FdPanel from "@/components/ui/FdPanel.vue";
import FdStatusBadge from "@/components/ui/FdStatusBadge.vue";
import FdSwitch from "@/components/ui/FdSwitch.vue";
import FdSelect from "@/components/ui/FdSelect.vue";
import { isReducedMotion, setReducedMotion } from "@/app/preferences";
import { resetSetup } from "@/app/setup";
import { useAppStore } from "@/stores/app";
import { useModelsStore } from "@/stores/models";
import { useSettingsStore } from "@/stores/settings";
import { pickModelDir } from "@/services/tauri/models";
import type { ModelProxyMode } from "@/types/domain";

type SettingsSection = "general" | "storage" | "engine" | "shortcuts" | "about";

const route = useRoute();
const router = useRouter();
const app = useAppStore();
const settings = useSettingsStore();
const models = useModelsStore();

const section = computed<SettingsSection>(() => {
  const value = route.meta.settingsSection;
  return typeof value === "string" ? (value as SettingsSection) : "general";
});
const reducedMotion = ref(isReducedMotion());
const endpointDraft = ref("");
const proxyUrlDraft = ref("");
const hfTokenDraft = ref("");
const msTokenDraft = ref("");
const modelSaving = ref(false);
const modelMessage = ref<string | null>(null);

const directories = computed(() => app.environment?.directories ?? []);
const appInfo = computed(() => app.appInfo);

const shortcutRows = [
  { keys: ["Ctrl", "N"], action: "新建项目", state: "待项目服务（BE-WP03）" },
  { keys: ["Ctrl", "O"], action: "打开项目", state: "待项目服务（BE-WP03）" },
  { keys: ["Ctrl", "S"], action: "保存项目", state: "待项目服务（BE-WP03）" },
  { keys: ["Ctrl", "Enter"], action: "提交生成任务", state: "待任务服务（BE-WP08）" },
  { keys: ["Space"], action: "时间线播放/暂停", state: "待时间线（FE-WP08）" },
  { keys: ["Esc"], action: "关闭浮层 / 取消选择", state: "已启用" },
];

function onReducedMotion(value: boolean): void {
  reducedMotion.value = value;
  setReducedMotion(value);
}

function rerunSetup(): void {
  resetSetup();
  router.push("/setup");
}

async function chooseEngine(): Promise<void> {
  await settings.pickAndSaveEngine();
}

async function clearEngine(): Promise<void> {
  await settings.clearEnginePath();
}

/* ------------------------------ 模型设置 ------------------------------ */

const modelDir = computed(() => models.settings?.model_dir ?? "读取中…");
const hfEndpoint = computed(() => models.settings?.hf_endpoint ?? "");

async function saveModelDir(path: string | null): Promise<void> {
  modelSaving.value = true;
  modelMessage.value = null;
  const ok = await models.saveDir(path);
  modelMessage.value = ok ? "模型目录已更新。" : models.lastError;
  modelSaving.value = false;
}

async function chooseModelDir(): Promise<void> {
  const picked = await pickModelDir();
  if (!picked) return;
  await saveModelDir(picked);
}

async function saveEndpoint(): Promise<void> {
  modelSaving.value = true;
  modelMessage.value = null;
  const ok = await models.saveEndpoint(endpointDraft.value.trim() || null);
  if (ok) endpointDraft.value = "";
  modelMessage.value = ok ? "端点已保存。" : models.lastError;
  modelSaving.value = false;
}

async function resetEndpoint(): Promise<void> {
  endpointDraft.value = "";
  await saveEndpoint();
}

async function saveToken(source: "huggingface" | "modelscope"): Promise<void> {
  modelSaving.value = true;
  modelMessage.value = null;
  const draft = source === "huggingface" ? hfTokenDraft.value : msTokenDraft.value;
  const ok = await models.saveToken(source, draft.trim() || null);
  if (ok) {
    if (source === "huggingface") hfTokenDraft.value = "";
    else msTokenDraft.value = "";
  }
  modelMessage.value = ok ? "Token 已保存（明文存于本机 SQLite）。" : models.lastError;
  modelSaving.value = false;
}

/** 清除 Token：清空输入框后按 null 落库，不把残留草稿当成新值 */
async function clearToken(source: "huggingface" | "modelscope"): Promise<void> {
  if (source === "huggingface") hfTokenDraft.value = "";
  else msTokenDraft.value = "";
  await saveToken(source);
}

const proxyMode = ref<ModelProxyMode>("auto");
const proxyOptions = [
  { value: "auto", label: "跟随系统代理（推荐）" },
  { value: "off", label: "直连（不使用代理）" },
  { value: "manual", label: "手动指定代理" },
];

const proxyEffectiveText = computed(() => {
  const effective = models.settings?.proxy_effective;
  if (effective) return `当前生效：${effective}`;
  return "当前生效：直连（没有可用的代理）";
});

async function saveProxyMode(mode: ModelProxyMode): Promise<void> {
  proxyMode.value = mode;
  if (mode === "manual") return; // 手动模式等用户填完地址再落库
  modelSaving.value = true;
  modelMessage.value = null;
  const ok = await models.saveProxy(mode, null);
  modelMessage.value = ok ? "代理策略已更新，下载立即按新策略走。" : models.lastError;
  modelSaving.value = false;
}

async function saveProxyUrl(): Promise<void> {
  modelSaving.value = true;
  modelMessage.value = null;
  const ok = await models.saveProxy("manual", proxyUrlDraft.value.trim() || null);
  if (ok) proxyUrlDraft.value = "";
  modelMessage.value = ok ? "代理地址已保存，下载立即按新策略走。" : models.lastError;
  modelSaving.value = false;
}

onMounted(() => {
  if (!app.environment && app.backendState !== "checking") void app.bootstrap();
  if (!settings.settings) void settings.load();
  if (!models.settings) {
    void models.loadSettings().then(() => {
      proxyMode.value = models.settings?.proxy_mode ?? "auto";
      proxyUrlDraft.value = models.settings?.proxy_url ?? "";
    });
  } else {
    proxyMode.value = models.settings.proxy_mode ?? "auto";
    proxyUrlDraft.value = models.settings.proxy_url ?? "";
  }
});
</script>

<template>
  <div class="fd-view settings">
    <header>
      <h1 class="fd-page-title">设置</h1>
      <p class="fd-text-aux">
        只有会影响运行结果的项才有开关；尚未接入的能力会明确标注依赖的工作包，不做无效控件。
      </p>
    </header>

    <div class="settings__content">
      <!-- 常规 -->
      <template v-if="section === 'general'">
        <FdPanel title="外观" subtitle="深色电影工作台是唯一登记的设计方向。">
          <div class="settings__row">
            <div class="settings__row-text">
              <span>主题</span>
              <span class="fd-text-micro">深色（Dark Cinematic Workbench）</span>
            </div>
            <FdButton
              size="sm"
              variant="secondary"
              disabled
              disabled-reason="浅色主题没有对应设计令牌，开放会破坏统一视觉，需先补设计规范"
            >
              仅深色
            </FdButton>
          </div>

          <div class="settings__row">
            <div class="settings__row-text">
              <span>减少动效</span>
              <span class="fd-text-micro">关闭过渡与循环动画，仅保留必要状态反馈</span>
            </div>
            <FdSwitch
              :model-value="reducedMotion"
              aria-label="减少动效"
              @update:model-value="onReducedMotion"
            />
          </div>

          <div class="settings__row">
            <div class="settings__row-text">
              <span>导航栏默认折叠</span>
              <span class="fd-text-micro">折叠后仅显示图标，为画布留出横向空间</span>
            </div>
            <FdSwitch
              :model-value="app.sidebarCollapsed"
              aria-label="导航栏默认折叠"
              @update:model-value="app.toggleSidebar()"
            />
          </div>
        </FdPanel>

        <FdPanel title="启动行为" subtitle="首次启动的引导入口。">
          <div class="settings__row">
            <div class="settings__row-text">
              <span>初始化引导</span>
              <span class="fd-text-micro">重新运行环境检测与引擎安装引导，不会修改项目文件</span>
            </div>
            <FdButton size="sm" variant="secondary" @click="rerunSetup()">重新运行</FdButton>
          </div>
        </FdPanel>
      </template>

      <!-- 存储路径 -->
      <template v-else-if="section === 'storage'">
        <FdPanel title="目录" subtitle="路径来自后端真实解析结果；可写性由写入探针判定。">
          <ul class="settings__dirs">
            <li v-for="dir in directories" :key="dir.path" class="settings__dir">
              <div class="settings__row-text">
                <span>{{ dir.label }}</span>
                <span class="fd-mono settings__path" data-selectable>{{ dir.path }}</span>
              </div>
              <FdStatusBadge
                :tone="dir.writable ? 'success' : 'danger'"
                :label="dir.writable ? '可写' : '不可写'"
              />
            </li>
          </ul>

          <p v-if="directories.length === 0" class="fd-text-micro">正在读取目录信息…</p>

          <div class="settings__row">
            <div class="settings__row-text">
              <span>修改项目 / 模型 / 导出目录</span>
              <span class="fd-text-micro">目录迁移需要写入项目配置并校验磁盘空间</span>
            </div>
            <FdButton
              size="sm"
              variant="secondary"
              disabled
              disabled-reason="目录配置随项目服务（BE-WP03）落库，当前只能查看"
            >
              更改
            </FdButton>
          </div>
        </FdPanel>

        <FdPanel title="设置库" subtitle="引擎路径等结构化配置存放于此。">
          <div class="settings__row">
            <div class="settings__row-text">
              <span>数据库文件</span>
              <span class="fd-mono settings__path" data-selectable>
                {{ settings.databasePath || "读取中…" }}
              </span>
            </div>
            <FdStatusBadge tone="success" label="SQLite · WAL" />
          </div>
        </FdPanel>
      </template>

      <!-- 引擎与模型 -->
      <template v-else-if="section === 'engine'">
        <FdPanel title="Tela 引擎" subtitle="运行时检测，路径保存在设置库。">
          <template #actions>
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
              清除
            </FdButton>
          </template>

          <div class="settings__row">
            <div class="settings__row-text">
              <span>引擎路径</span>
              <span class="fd-mono settings__path" data-selectable>
                {{ settings.enginePath || "未指定（按候选顺序自动查找）" }}
              </span>
            </div>
          </div>

          <p v-if="settings.lastError" class="settings__error">{{ settings.lastError }}</p>
        </FdPanel>

        <FdPanel
          title="模型目录与来源"
          subtitle="模型按 Tela 官方目录结构落地；Token 只用于访问私有仓库与提高限流额度。"
        >
          <div class="settings__row">
            <div class="settings__row-text">
              <span>模型根目录</span>
              <span class="fd-mono settings__path" data-selectable>{{ modelDir }}</span>
              <span class="fd-text-micro">
                {{
                  models.settings?.model_dir_is_default
                    ? "默认位置：应用本地数据目录下的 models（与 TELA_MODELS 结构一致）"
                    : "自定义位置"
                }}
              </span>
            </div>
            <div class="settings__actions">
              <FdButton
                size="sm"
                variant="secondary"
                :loading="modelSaving"
                @click="chooseModelDir()"
              >
                更改
              </FdButton>
              <FdButton
                size="sm"
                variant="ghost"
                :disabled="models.settings?.model_dir_is_default !== false"
                disabled-reason="当前已是默认目录"
                @click="saveModelDir(null)"
              >
                恢复默认
              </FdButton>
            </div>
          </div>

          <div class="settings__row settings__row--stack">
            <div class="settings__row-text">
              <span>HuggingFace 端点</span>
              <span class="fd-mono settings__path" data-selectable>{{
                hfEndpoint || "读取中…"
              }}</span>
              <span class="fd-text-micro"
                >国内直连 huggingface.co 会超时，默认走 hf-mirror.com 镜像</span
              >
            </div>
            <div class="settings__field">
              <input
                v-model="endpointDraft"
                class="fd-input"
                type="url"
                placeholder="https://hf-mirror.com"
                spellcheck="false"
              />
              <div class="settings__actions">
                <FdButton
                  size="sm"
                  variant="secondary"
                  :loading="modelSaving"
                  :disabled="!endpointDraft.trim()"
                  disabled-reason="先填写端点地址"
                  @click="saveEndpoint()"
                >
                  保存
                </FdButton>
                <FdButton
                  size="sm"
                  variant="ghost"
                  :disabled="models.settings?.hf_endpoint_is_default !== false"
                  disabled-reason="当前已是默认端点"
                  @click="resetEndpoint()"
                >
                  恢复默认
                </FdButton>
              </div>
            </div>
          </div>

          <div class="settings__row settings__row--stack">
            <div class="settings__row-text">
              <span>HuggingFace Token</span>
              <span class="fd-text-micro">访问 gated / 私有仓库时需要；留空保存即清除</span>
            </div>
            <div class="settings__field">
              <div class="settings__token-line">
                <input
                  v-model="hfTokenDraft"
                  class="fd-input"
                  type="password"
                  placeholder="hf_xxx（已配置时留空保持不变）"
                  autocomplete="off"
                  spellcheck="false"
                />
                <FdStatusBadge
                  :tone="models.settings?.hf_token_set ? 'success' : 'neutral'"
                  :label="models.settings?.hf_token_set ? '已配置' : '未配置'"
                />
              </div>
              <div class="settings__actions">
                <FdButton
                  size="sm"
                  variant="secondary"
                  :loading="modelSaving"
                  @click="saveToken('huggingface')"
                >
                  保存
                </FdButton>
                <FdButton size="sm" variant="ghost" @click="clearToken('huggingface')"
                  >清除</FdButton
                >
              </div>
            </div>
          </div>

          <div class="settings__row settings__row--stack">
            <div class="settings__row-text">
              <span>魔搭 Token</span>
              <span class="fd-text-micro">ModelScope 的访问令牌，同样只在本机使用</span>
            </div>
            <div class="settings__field">
              <div class="settings__token-line">
                <input
                  v-model="msTokenDraft"
                  class="fd-input"
                  type="password"
                  placeholder="ms_xxx（已配置时留空保持不变）"
                  autocomplete="off"
                  spellcheck="false"
                />
                <FdStatusBadge
                  :tone="models.settings?.modelscope_token_set ? 'success' : 'neutral'"
                  :label="models.settings?.modelscope_token_set ? '已配置' : '未配置'"
                />
              </div>
              <div class="settings__actions">
                <FdButton
                  size="sm"
                  variant="secondary"
                  :loading="modelSaving"
                  @click="saveToken('modelscope')"
                >
                  保存
                </FdButton>
                <FdButton size="sm" variant="ghost" @click="clearToken('modelscope')"
                  >清除</FdButton
                >
              </div>
            </div>
          </div>

          <div class="settings__row settings__row--stack">
            <div class="settings__row-text">
              <span>下载代理</span>
              <span class="fd-mono settings__path" data-selectable>{{ proxyEffectiveText }}</span>
              <span class="fd-text-micro">
                国内直连模型站点多数会超时；「跟随系统代理」会自动读取 Windows 代理设置，无需重启
              </span>
            </div>
            <div class="settings__field">
              <FdSelect
                :model-value="proxyMode"
                :options="proxyOptions"
                aria-label="下载代理策略"
                @update:model-value="saveProxyMode($event as ModelProxyMode)"
              />
              <div v-if="proxyMode === 'manual'" class="settings__token-line">
                <input
                  v-model="proxyUrlDraft"
                  class="fd-input"
                  type="text"
                  :placeholder="models.settings?.proxy_url ?? '127.0.0.1:7890'"
                  autocomplete="off"
                  spellcheck="false"
                />
                <FdButton
                  size="sm"
                  variant="secondary"
                  :loading="modelSaving"
                  :disabled="!proxyUrlDraft.trim()"
                  disabled-reason="先填写代理地址"
                  @click="saveProxyUrl()"
                >
                  保存
                </FdButton>
              </div>
            </div>
          </div>

          <p class="fd-hint">
            Token 以明文存放在本机设置库（SQLite），仅由本机进程读取，不上报任何服务器；
            共享同一台电脑时请注意这一点。
          </p>
          <p v-if="modelMessage" class="settings__path fd-mono">{{ modelMessage }}</p>
        </FdPanel>
      </template>

      <!-- 快捷键 -->
      <template v-else-if="section === 'shortcuts'">
        <FdPanel title="快捷键" subtitle="当前只展示已登记的组合，自定义能力随 FE-WP10 提供。">
          <table class="fd-table">
            <thead>
              <tr>
                <th>按键</th>
                <th>动作</th>
                <th>状态</th>
              </tr>
            </thead>
            <tbody>
              <tr v-for="row in shortcutRows" :key="row.action">
                <td>
                  <span class="settings__keys">
                    <kbd v-for="key in row.keys" :key="key" class="fd-kbd">{{ key }}</kbd>
                  </span>
                </td>
                <td class="fd-table__primary">{{ row.action }}</td>
                <td class="fd-text-micro">{{ row.state }}</td>
              </tr>
            </tbody>
          </table>
        </FdPanel>
      </template>

      <!-- 关于与诊断 -->
      <template v-else>
        <FdPanel title="关于" subtitle="构建信息来自后端 get_app_info。">
          <dl class="settings__about">
            <div>
              <dt class="fd-text-micro">产品名称</dt>
              <dd>{{ appInfo?.display_name ?? "FrameDeck 帧导台" }}</dd>
            </div>
            <div>
              <dt class="fd-text-micro">版本</dt>
              <dd class="fd-mono">{{ appInfo?.version ?? "—" }}</dd>
            </div>
            <div>
              <dt class="fd-text-micro">应用标识</dt>
              <dd class="fd-mono">{{ appInfo?.identifier ?? "—" }}</dd>
            </div>
            <div>
              <dt class="fd-text-micro">目标平台</dt>
              <dd class="fd-mono">
                {{ appInfo ? `${appInfo.target_os} / ${appInfo.target_arch}` : "—" }}
              </dd>
            </div>
            <div>
              <dt class="fd-text-micro">构建类型</dt>
              <dd class="fd-mono">{{ appInfo?.build_profile ?? "—" }}</dd>
            </div>
            <div>
              <dt class="fd-text-micro">后端状态</dt>
              <dd>
                <FdStatusBadge
                  :tone="app.backendState === 'ready' ? 'success' : 'warning'"
                  :label="app.backendState === 'ready' ? '在线' : '异常'"
                />
              </dd>
            </div>
          </dl>
        </FdPanel>

        <FdPanel title="诊断" subtitle="排查问题时优先查看日志尾部与环境预检。">
          <div class="settings__row">
            <div class="settings__row-text">
              <span>运行日志</span>
              <span class="fd-text-micro">按天滚动写入应用日志目录，可筛选级别与关键字</span>
            </div>
            <FdButton size="sm" variant="secondary" @click="router.push('/logs')"
              >查看日志</FdButton
            >
          </div>

          <div class="settings__row">
            <div class="settings__row-text">
              <span>环境预检</span>
              <span class="fd-text-micro">系统、目录、WebView2、GPU 与媒体工具的实测结果</span>
            </div>
            <FdButton size="sm" variant="secondary" @click="router.push('/')">回到首页</FdButton>
          </div>

          <div class="settings__row">
            <div class="settings__row-text">
              <span>诊断包导出</span>
              <span class="fd-text-micro">汇聚日志、环境与配置快照，便于外部复盘</span>
            </div>
            <FdButton
              size="sm"
              variant="secondary"
              disabled
              disabled-reason="诊断包导出随 BE-WP12 完整实现"
            >
              导出
            </FdButton>
          </div>
        </FdPanel>

        <FdPanel title="第三方许可" subtitle="发布前必须复核的组件。">
          <ul class="settings__licenses">
            <li>
              <span>FFmpeg / FFprobe</span>
              <span class="fd-text-micro"
                >当前为 GPL 构建（6.1.1 essentials），闭源分发前需替换或独立进程隔离</span
              >
            </li>
            <li>
              <span>Tela 引擎</span>
              <span class="fd-text-micro"
                >不随应用分发，由用户自行安装；许可条款以官方发布说明为准</span
              >
            </li>
            <li>
              <span>WebView2 运行时</span>
              <span class="fd-text-micro">系统级组件，按微软分发条款使用</span>
            </li>
          </ul>
        </FdPanel>
      </template>
    </div>
  </div>
</template>

<style scoped>
.settings {
  display: flex;
  flex-direction: column;
  gap: var(--fd-space-4);
}

.settings__content {
  display: flex;
  flex-direction: column;
  gap: var(--fd-space-4);
  min-width: 0;
}

.settings__row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--fd-space-4);
  padding: var(--fd-space-3) 0;
  border-bottom: 1px solid var(--fd-border);
}

.settings__row:last-child {
  border-bottom: none;
  padding-bottom: 0;
}

.settings__row-text {
  display: flex;
  flex-direction: column;
  gap: 2px;
  min-width: 0;
  font-size: var(--fd-text-body);
  color: var(--fd-text-primary);
}

.settings__path {
  font-size: var(--fd-text-micro);
  color: var(--fd-text-secondary);
  word-break: break-all;
}

/* 需要输入框的行：文案在上、表单在下，避免长路径被挤成一列 */
.settings__row--stack {
  align-items: flex-start;
}

.settings__field {
  display: flex;
  flex-direction: column;
  gap: var(--fd-space-2);
  width: 360px;
  max-width: 100%;
}

.settings__actions {
  display: flex;
  align-items: center;
  gap: var(--fd-space-2);
  flex-wrap: wrap;
}

.settings__token-line {
  display: flex;
  align-items: center;
  gap: var(--fd-space-2);
}

.settings__dirs {
  display: flex;
  flex-direction: column;
}

.settings__dir {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--fd-space-3);
  padding: var(--fd-space-3) 0;
  border-bottom: 1px solid var(--fd-border);
}

.settings__dir:first-child {
  padding-top: 0;
}

.settings__error {
  font-size: var(--fd-text-aux);
  color: var(--fd-danger);
  padding: var(--fd-space-2) var(--fd-space-3);
  border-radius: var(--fd-radius-control);
  background-color: var(--fd-danger-soft);
}

.settings__keys {
  display: inline-flex;
  gap: var(--fd-space-1);
}

.settings__about {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(160px, 1fr));
  gap: var(--fd-space-3);
  margin: 0;
}

.settings__about dd {
  margin: 2px 0 0;
  font-size: var(--fd-text-aux);
  color: var(--fd-text-primary);
}

.settings__licenses {
  display: flex;
  flex-direction: column;
  gap: var(--fd-space-3);
}

.settings__licenses li {
  display: flex;
  flex-direction: column;
  gap: 2px;
  font-size: var(--fd-text-aux);
  color: var(--fd-text-primary);
}
</style>
