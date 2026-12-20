<!-- src/views/Plugins.vue -->
<template>
  <div class="h-full flex flex-col relative gap-5">
    <!-- Ligne Claire Crisp Ink Toast -->
    <transition name="toast-fade">
      <div
        v-if="toast.show"
        class="fixed top-6 left-1/2 z-50 px-5 py-2.5 rounded-lg border-2 border-lc-ink lc-shadow flex items-center gap-2 text-xs font-extrabold"
        style="transform: translateX(-50%);"
        :class="toast.type === 'success' ? 'bg-lc-sage text-lc-sage-ink' : 'bg-lc-vermilion text-lc-vermilion-ink'"
      >
        <CheckCircle2 v-if="toast.type === 'success'" class="w-4 h-4 shrink-0" />
        <AlertCircle v-else class="w-4 h-4 shrink-0" />
        <span>{{ toast.message }}</span>
      </div>
    </transition>

    <!-- Workshop Drafting-Table Header Plate -->
    <header class="shrink-0 ui-card overflow-hidden">
      <div class="lc-panel-header flex-wrap">
        <div class="flex items-center gap-2">
          <span class="w-2.5 h-2.5 rounded-xs bg-lc-plum border-[1.5px] border-lc-ink shrink-0"></span>
          <span class="lc-kicker text-lc-text">PL.04 // ATELIER WORKSHOP REGISTRY</span>
        </div>
        <div class="flex items-center gap-2">
          <span class="lc-badge lc-badge-sage lc-tabular">
            已启用 {{ pluginStore.activePluginIds.length }} / {{ pluginStore.allPlugins.length }}
          </span>
          <span class="lc-badge lc-badge-plum lc-tabular">
            自定义 {{ customPluginsCount }}
          </span>
        </div>
      </div>

      <div class="px-5 py-4 flex flex-col xl:flex-row xl:items-end justify-between gap-4">
        <div class="flex flex-col gap-3.5">
          <div>
            <h2 class="text-xl font-black tracking-tight text-lc-text flex items-center gap-2">
              <Blocks class="w-5 h-5 text-lc-plum shrink-0" />
              <span>创意工坊</span>
            </h2>
            <p class="text-xs text-lc-muted mt-1 leading-relaxed">
              管理你的数据面板模块，或进入可视化蓝图引擎打造专属统计图表。
            </p>
          </div>

          <!-- Editorial Tab Strip -->
          <div class="inline-flex items-center gap-2 self-start p-1 rounded-lg bg-lc-recessed border-2 border-lc-ink">
            <button
              @click="activeTab = 'custom'"
              class="px-3.5 py-1.5 rounded-md text-xs font-extrabold transition-all cursor-pointer border-2 flex items-center gap-2"
              :class="activeTab === 'custom'
                ? 'bg-lc-cobalt text-lc-cobalt-ink border-lc-ink lc-shadow-sm'
                : 'bg-transparent border-transparent text-lc-muted hover:text-lc-text'"
            >
              <span>自定义图表</span>
              <span
                class="px-1.5 py-0.5 rounded-xs text-[10px] lc-tabular border"
                :class="activeTab === 'custom'
                  ? 'bg-lc-surface text-lc-text border-lc-ink'
                  : 'bg-lc-surface-alt text-lc-muted border-lc-ink-subtle'"
              >
                {{ customPluginsCount }}
              </span>
            </button>
            <button
              @click="activeTab = 'builtin'"
              class="px-3.5 py-1.5 rounded-md text-xs font-extrabold transition-all cursor-pointer border-2 flex items-center gap-2"
              :class="activeTab === 'builtin'
                ? 'bg-lc-cobalt text-lc-cobalt-ink border-lc-ink lc-shadow-sm'
                : 'bg-transparent border-transparent text-lc-muted hover:text-lc-text'"
            >
              <span>官方内置图表</span>
              <span
                class="px-1.5 py-0.5 rounded-xs text-[10px] lc-tabular border"
                :class="activeTab === 'builtin'
                  ? 'bg-lc-surface text-lc-text border-lc-ink'
                  : 'bg-lc-surface-alt text-lc-muted border-lc-ink-subtle'"
              >
                {{ builtinPluginsCount }}
              </span>
            </button>
          </div>
        </div>

        <!-- Workshop Action Toolbar -->
        <div class="flex items-center gap-2.5 flex-wrap">
          <input type="file" ref="fileInput" accept=".json" multiple class="hidden" @change="handleFileUpload" />
          <button @click="triggerFileInput" class="ui-btn text-xs py-2 px-3.5">
            <FileJson class="w-4 h-4 text-lc-cobalt" />
            <span>导入 JSON</span>
          </button>
          <button @click="openPasteModal" class="ui-btn text-xs py-2 px-3.5">
            <ClipboardPaste class="w-4 h-4 text-lc-plum" />
            <span>粘贴导入</span>
          </button>
          <button
            @click="toggleSelectMode"
            class="ui-btn text-xs py-2 px-3.5"
            :class="isSelectMode ? 'ui-btn-ochre' : ''"
          >
            <CheckSquare class="w-4 h-4" />
            <span>{{ isSelectMode ? '退出选择' : '选择模式' }}</span>
          </button>
          <template v-if="isSelectMode">
            <button @click="toggleSelectAll" class="ui-btn text-xs py-2 px-3.5">
              <span>{{ isAllSelected ? '取消全选' : '全选' }}</span>
            </button>
            <button
              @click="exportSelected"
              :disabled="selectedPluginIds.size === 0"
              class="ui-btn ui-btn-sage text-xs py-2 px-3.5"
            >
              <Download class="w-4 h-4" />
              <span class="lc-tabular">导出选中 ({{ selectedPluginIds.size }})</span>
            </button>
          </template>
          <button @click="navigateToEditor(null)" class="ui-btn ui-btn-primary text-xs py-2 px-4">
            <Plus class="w-4 h-4" />
            <span>新建图表</span>
          </button>
        </div>
      </div>
    </header>

    <!-- Drafting Board Plugin Grid -->
    <div class="flex-1 overflow-y-auto ui-scrollbar pb-6 pr-1">
      <div
        v-if="displayedPlugins.length === 0"
        class="h-full min-h-72 ui-card-flat lc-paper-grid flex flex-col items-center justify-center p-10 text-center gap-3"
      >
        <div class="w-16 h-16 rounded-lg border-2 border-lc-ink bg-lc-surface lc-shadow-sm flex items-center justify-center">
          <Blocks class="w-8 h-8 text-lc-plum" />
        </div>
        <span class="lc-kicker">EMPTY DRAFTING SHEET</span>
        <p class="text-sm font-extrabold text-lc-text max-w-md">
          {{ activeTab === 'custom' ? '暂无自定义图表，点击右上角新建或导入 JSON 蓝图' : '暂无系统内置插件' }}
        </p>
        <div v-if="activeTab === 'custom'" class="flex items-center gap-2.5 mt-2">
          <button @click="navigateToEditor(null)" class="ui-btn ui-btn-primary text-xs">
            <Plus class="w-4 h-4" />
            <span>新建图表</span>
          </button>
          <button @click="openPasteModal" class="ui-btn text-xs">
            <ClipboardPaste class="w-4 h-4" />
            <span>粘贴导入</span>
          </button>
        </div>
      </div>

      <div v-else class="grid grid-cols-1 md:grid-cols-2 xl:grid-cols-3 2xl:grid-cols-4 gap-4">
        <div
          v-for="plugin in displayedPlugins"
          :key="plugin.manifest.id"
          class="ui-card flex flex-col overflow-hidden relative group"
          :class="isSelectMode && selectedPluginIds.has(plugin.manifest.id) ? 'ring-2 ring-lc-cobalt ring-offset-2 ring-offset-lc-canvas' : ''"
        >
          <!-- Top Status Ink Bar -->
          <div
            class="h-2 w-full border-b-2 border-lc-ink"
            :class="isPluginActive(plugin.manifest.id) ? 'bg-lc-sage' : 'bg-lc-recessed'"
          ></div>

          <!-- Card Header: Checkbox / Icon / Title / Toggle -->
          <div class="p-4 pb-2.5 flex items-start justify-between gap-2.5">
            <div class="flex items-start gap-2.5 min-w-0">
              <button
                v-if="isSelectMode && plugin.isCustom"
                type="button"
                @click.stop="toggleSelectPlugin(plugin.manifest.id)"
                class="mt-1.5 shrink-0 cursor-pointer text-lc-cobalt"
                :title="selectedPluginIds.has(plugin.manifest.id) ? '取消选中' : '选中导出'"
              >
                <CheckSquare v-if="selectedPluginIds.has(plugin.manifest.id)" class="w-5 h-5" />
                <Square v-else class="w-5 h-5 text-lc-muted" />
              </button>

              <div
                class="w-10 h-10 rounded-lg border-2 border-lc-ink lc-shadow-sm flex items-center justify-center shrink-0"
                :class="isPluginActive(plugin.manifest.id) ? 'bg-lc-sage-soft text-lc-sage' : 'bg-lc-surface-alt text-lc-muted'"
              >
                <component :is="getChartIcon(plugin.visualization?.type)" class="w-5 h-5" />
              </div>

              <div class="flex flex-col min-w-0">
                <h3 class="font-black text-sm text-lc-text truncate leading-snug" :title="plugin.manifest.name">
                  {{ plugin.manifest.name }}
                </h3>
                <span class="text-[10px] text-lc-muted lc-tabular mt-0.5 truncate" :title="plugin.manifest.id">
                  {{ plugin.manifest.id }}
                </span>
              </div>
            </div>

            <!-- Tactile Mechanical Ink Switch -->
            <button
              type="button"
              role="switch"
              :aria-checked="isPluginActive(plugin.manifest.id)"
              @click="pluginStore.togglePlugin(plugin.manifest.id)"
              class="relative inline-flex h-6 w-11 shrink-0 cursor-pointer items-center rounded-md border-2 border-lc-ink transition-colors duration-150 focus:outline-none p-0.5"
              :class="isPluginActive(plugin.manifest.id) ? 'bg-lc-sage' : 'bg-lc-recessed'"
              :title="isPluginActive(plugin.manifest.id) ? '点击停用此图表' : '点击启用此图表'"
            >
              <span
                class="pointer-events-none inline-block h-4 w-4 rounded-xs bg-lc-surface border-[1.5px] border-lc-ink transition-transform duration-150"
                :class="isPluginActive(plugin.manifest.id) ? 'translate-x-4.5' : 'translate-x-0'"
              ></span>
            </button>
          </div>

          <!-- Comic Ink Stamp Row -->
          <div class="px-4 flex flex-wrap items-center gap-1.5">
            <span
              class="lc-badge"
              :class="isPluginActive(plugin.manifest.id) ? 'lc-badge-sage' : ''"
            >
              {{ isPluginActive(plugin.manifest.id) ? 'ACTIVE · 已启用' : 'INACTIVE' }}
            </span>
            <span
              class="lc-badge"
              :class="plugin.isCustom ? 'lc-badge-plum' : 'lc-badge-cobalt'"
            >
              {{ plugin.isCustom ? 'CUSTOM' : 'OFFICIAL' }}
            </span>
            <span class="lc-badge lc-badge-ochre">
              {{ getChartTypeLabel(plugin.visualization?.type) }}
            </span>
          </div>

          <!-- Description -->
          <div class="px-4 py-3 flex-1">
            <p class="text-xs text-lc-text-secondary line-clamp-2 leading-relaxed">
              {{ plugin.manifest.description || '暂无描述信息。' }}
            </p>
          </div>

          <!-- Card Footer Strip with Crisp Action Controls -->
          <div class="mt-auto px-4 py-2.5 bg-lc-surface-alt border-t-2 border-lc-ink flex items-center justify-between gap-2">
            <div class="flex items-center gap-2 min-w-0 text-[11px] font-extrabold">
              <span
                class="truncate"
                :class="plugin.layout.mount.includes('compare') ? 'text-lc-cobalt' : 'text-lc-muted'"
              >
                {{ plugin.layout.mount.includes('compare') ? '支持多人对比' : '仅限单人看板' }}
              </span>
              <span class="text-lc-muted lc-tabular shrink-0">v{{ plugin.manifest.version }}</span>
            </div>

            <div class="flex items-center gap-1.5 shrink-0">
              <button
                type="button"
                @click="navigateToEditor(plugin.manifest.id)"
                class="ui-btn-icon w-7 h-7 text-lc-text hover:text-lc-cobalt"
                title="进入引擎编辑"
              >
                <Settings2 class="w-3.5 h-3.5" />
              </button>

              <button
                type="button"
                @click.stop="copyPluginJson(plugin.manifest.id)"
                class="ui-btn-icon w-7 h-7 text-lc-text hover:text-lc-sage"
                title="复制 JSON"
              >
                <ClipboardCopy class="w-3.5 h-3.5" />
              </button>

              <button
                v-if="plugin.isCustom"
                type="button"
                @click.stop="confirmDelete(plugin.manifest.id)"
                class="ui-btn-icon w-7 h-7 text-lc-vermilion hover:bg-lc-vermilion-soft"
                title="删除图表"
              >
                <Trash2 class="w-3.5 h-3.5" />
              </button>
            </div>
          </div>
        </div>
      </div>
    </div>

    <!-- Paste Import Dialog (Zero Blur, Hard Offset Ink Shadow) -->
    <Teleport to="body">
      <transition name="modal-fade">
        <div
          v-if="showPasteModal"
          class="fixed inset-0 z-50 flex items-center justify-center p-4"
          @click.self="showPasteModal = false"
        >
          <div class="absolute inset-0 bg-black/55" @click="showPasteModal = false"></div>
          <div class="relative ui-card lc-shadow-lg w-full max-w-2xl max-h-[82vh] flex flex-col overflow-hidden">
            <div class="lc-panel-header">
              <div>
                <div class="lc-kicker text-lc-plum">BLUEPRINT IMPORT // JSON</div>
                <h3 class="text-base font-black text-lc-text mt-0.5">粘贴导入 JSON 插件配置</h3>
              </div>
              <button
                type="button"
                @click="showPasteModal = false"
                class="ui-btn-icon w-8 h-8"
                title="关闭"
              >
                <X class="w-4 h-4" />
              </button>
            </div>

            <div class="flex-1 p-5 overflow-y-auto space-y-3 bg-lc-surface">
              <p class="text-xs text-lc-muted">
                支持粘贴单个图表 JSON 对象，或包含多个图表的 JSON 对象数组，导入时自动执行结构与安全校验。
              </p>
              <textarea
                v-model="pasteContent"
                class="ui-input h-64 lc-tabular text-xs resize-none p-3.5 bg-lc-surface-alt"
                placeholder='粘贴 JSON 内容，例如：&#10;{ "manifest": {...}, "layout": {...}, "dataQuery": {...}, "visualization": {...} }&#10;&#10;或数组：&#10;[{...}, {...}]'
                spellcheck="false"
              ></textarea>
              <div
                v-if="pasteErrors.length > 0"
                class="p-3 rounded-lg bg-lc-vermilion-soft border-2 border-lc-vermilion space-y-1"
              >
                <p
                  v-for="(err, i) in pasteErrors"
                  :key="i"
                  class="text-xs font-bold text-lc-vermilion flex items-center gap-1.5"
                >
                  <AlertCircle class="w-3.5 h-3.5 shrink-0" />
                  <span>{{ err }}</span>
                </p>
              </div>
            </div>

            <div class="px-5 py-3.5 bg-lc-surface-alt border-t-2 border-lc-ink flex justify-end gap-2.5">
              <button type="button" @click="showPasteModal = false" class="ui-btn text-xs">
                取消
              </button>
              <button type="button" @click="handlePasteImport" class="ui-btn ui-btn-primary text-xs px-5">
                校验并导入
              </button>
            </div>
          </div>
        </div>
      </transition>
    </Teleport>
  </div>
</template>

<script setup lang="ts">
import { ref, computed, onUnmounted } from 'vue';
import { useRouter } from 'vue-router';
import {
  LineChart, BarChart3, PieChart, Activity, Hexagon, LayoutTemplate, List, Box,
  Plus, CheckCircle2, AlertCircle, Trash2, Blocks, FileJson, Settings2,
  ClipboardPaste, ClipboardCopy, Download, CheckSquare, Square, X
} from 'lucide-vue-next';
import { usePluginStore } from '../store/plugins';

const pluginStore = usePluginStore();
const router = useRouter();
const fileInput = ref<HTMLInputElement | null>(null);

const toast = ref({ show: false, message: '', type: 'success' as 'success' | 'error' });
let toastTimer: ReturnType<typeof setTimeout> | null = null;

const showToast = (msg: string, type: 'success' | 'error' = 'success') => {
  toast.value = { show: true, message: msg, type };
  if (toastTimer) clearTimeout(toastTimer);
  toastTimer = setTimeout(() => { toast.value.show = false; }, 3000);
};

onUnmounted(() => {
  if (toastTimer) clearTimeout(toastTimer);
});

const activeTab = ref<'custom' | 'builtin'>('custom');
const customPluginsCount = computed(() => pluginStore.allPlugins.filter(p => p.isCustom).length);
const builtinPluginsCount = computed(() => pluginStore.allPlugins.filter(p => !p.isCustom).length);
const displayedPlugins = computed(() => {
  return pluginStore.allPlugins
    .filter(p => activeTab.value === 'custom' ? p.isCustom : !p.isCustom)
    .sort((a, b) => a.manifest.name.localeCompare(b.manifest.name));
});

const isPluginActive = (id: string) => pluginStore.activePluginIds.includes(id);

const getChartIcon = (type?: string) => {
  const iconMap: Record<string, any> = {
    'line': LineChart,
    'bar': BarChart3,
    'radar': Hexagon,
    'scatter': Activity,
    'pie': PieChart,
    'stat-card': LayoutTemplate,
    'list': List,
  };
  return type && iconMap[type] ? iconMap[type] : Box;
};

const getChartTypeLabel = (type?: string) => {
  const labelMap: Record<string, string> = {
    'line': '折线图',
    'bar': '柱状图',
    'radar': '雷达图',
    'scatter': '散点图',
    'pie': '饼图',
    'stat-card': '数值卡',
    'list': '排行榜',
  };
  return type && labelMap[type] ? labelMap[type] : '模块';
};

const triggerFileInput = () => fileInput.value?.click();

const handleFileUpload = async (event: Event) => {
  const target = event.target as HTMLInputElement;
  const files = target.files;
  if (!files || files.length === 0) return;

  const contents: string[] = [];
  const reads = Array.from(files).map(file =>
    new Promise<string>((resolve) => {
      const reader = new FileReader();
      reader.onload = (e) => resolve(e.target?.result as string);
      reader.readAsText(file);
    })
  );
  const results = await Promise.all(reads);
  contents.push(...results);

  const { success, fail } = await pluginStore.importMultiplePlugins(contents);
  if (success > 0) {
    showToast(`成功导入 ${success} 个图表${fail > 0 ? `，失败 ${fail} 个` : ''}`, 'success');
    activeTab.value = 'custom';
  } else {
    showToast('导入失败：所有文件 JSON 格式不合法', 'error');
  }
  if (fileInput.value) fileInput.value.value = '';
};

// 粘贴导入
const showPasteModal = ref(false);
const pasteContent = ref('');
const pasteErrors = ref<string[]>([]);

const openPasteModal = () => {
  pasteContent.value = '';
  pasteErrors.value = [];
  showPasteModal.value = true;
};

const handlePasteImport = async () => {
  pasteErrors.value = [];
  const raw = pasteContent.value.trim();
  if (!raw) {
    pasteErrors.value = ['请输入 JSON 内容'];
    return;
  }

  let items: string[] = [];
  try {
    const parsed = JSON.parse(raw);
    if (Array.isArray(parsed)) {
      items = parsed.map(item => JSON.stringify(item));
    } else if (typeof parsed === 'object' && parsed !== null) {
      items = [raw];
    } else {
      pasteErrors.value = ['JSON 格式不合法：应为对象或对象数组'];
      return;
    }
  } catch {
    pasteErrors.value = ['JSON 解析失败，请检查格式'];
    return;
  }

  const { success, fail } = await pluginStore.importMultiplePlugins(items);
  if (success > 0) {
    showToast(`成功导入 ${success} 个图表${fail > 0 ? `，失败 ${fail} 个` : ''}`, 'success');
    activeTab.value = 'custom';
    showPasteModal.value = false;
  } else {
    pasteErrors.value = ['所有图表 JSON 校验失败，请检查是否包含 manifest.id、dataQuery、visualization 节点'];
  }
};

// 选择模式 & 批量导出
const isSelectMode = ref(false);
const selectedPluginIds = ref<Set<string>>(new Set());

const toggleSelectMode = () => {
  isSelectMode.value = !isSelectMode.value;
  if (!isSelectMode.value) selectedPluginIds.value.clear();
};

const toggleSelectPlugin = (id: string) => {
  if (selectedPluginIds.value.has(id)) {
    selectedPluginIds.value.delete(id);
  } else {
    selectedPluginIds.value.add(id);
  }
};

const isAllSelected = computed(() => {
  const customIds = displayedPlugins.value.filter(p => p.isCustom).map(p => p.manifest.id);
  return customIds.length > 0 && customIds.every(id => selectedPluginIds.value.has(id));
});

const toggleSelectAll = () => {
  if (isAllSelected.value) {
    selectedPluginIds.value.clear();
  } else {
    displayedPlugins.value.filter(p => p.isCustom).forEach(p => selectedPluginIds.value.add(p.manifest.id));
  }
};

const exportSelected = async () => {
  const ids = Array.from(selectedPluginIds.value);
  if (ids.length === 0) return;

  for (const id of ids) {
    const json = pluginStore.exportPluginAsJson(id);
    if (!json) continue;
    const blob = new Blob([json], { type: 'application/json' });
    const url = URL.createObjectURL(blob);
    const a = document.createElement('a');
    a.href = url;
    a.download = `${id}.json`;
    document.body.appendChild(a);
    a.click();
    document.body.removeChild(a);
    URL.revokeObjectURL(url);
  }
  showToast(`已导出 ${ids.length} 个图表`, 'success');
  isSelectMode.value = false;
  selectedPluginIds.value.clear();
};

// 复制 JSON 到剪贴板
const copyPluginJson = async (id: string) => {
  const json = pluginStore.exportPluginAsJson(id);
  if (!json) return;
  await navigator.clipboard.writeText(json);
  showToast('JSON 已复制到剪贴板', 'success');
};

const confirmDelete = (id: string) => {
  pluginStore.deleteCustomPlugin(id);
  showToast('自定义图表已彻底删除', 'success');
};

const navigateToEditor = (id: string | null) => {
  if (id) {
    router.push({ name: 'PluginEditor', params: { id } });
  } else {
    router.push({ name: 'PluginEditor' });
  }
};
</script>

<style scoped>
.toast-fade-enter-active,
.toast-fade-leave-active {
  transition: opacity 0.25s ease, transform 0.25s cubic-bezier(0.16, 1, 0.3, 1);
}
.toast-fade-enter-from,
.toast-fade-leave-to {
  opacity: 0;
  transform: translateX(-50%) translateY(-16px) !important;
}
.toast-fade-enter-to,
.toast-fade-leave-from {
  opacity: 1;
  transform: translateX(-50%) translateY(0) !important;
}
.modal-fade-enter-active,
.modal-fade-leave-active {
  transition: opacity 0.18s ease;
}
.modal-fade-enter-from,
.modal-fade-leave-to {
  opacity: 0;
}
</style>
