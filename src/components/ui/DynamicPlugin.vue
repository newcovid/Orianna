<!-- src/components/ui/DynamicPlugin.vue -->
<template>
  <div class="ui-card flex flex-col min-h-0 relative w-full h-full overflow-hidden group/card">
    <!-- 静谧编辑顶栏 -->
    <div class="lc-panel-header px-4 py-2.5 shrink-0">
      <div class="flex items-start gap-2 flex-1 min-w-0">
        <div
          class="drag-handle cursor-move mt-0.5 p-1 -ml-1 rounded-[4px] hover:bg-lc-recessed transition-colors text-lc-muted hover:text-lc-text shrink-0"
          title="按住拖动以排序"
        >
          <svg class="w-3.5 h-3.5 pointer-events-none" viewBox="0 0 24 24" fill="currentColor">
            <circle cx="8" cy="6" r="1.8"></circle>
            <circle cx="8" cy="12" r="1.8"></circle>
            <circle cx="8" cy="18" r="1.8"></circle>
            <circle cx="16" cy="6" r="1.8"></circle>
            <circle cx="16" cy="12" r="1.8"></circle>
            <circle cx="16" cy="18" r="1.8"></circle>
          </svg>
        </div>

        <div class="flex flex-col flex-1 min-w-0">
          <h3 class="font-bold text-sm text-lc-text tracking-tight truncate select-none">
            {{ config.manifest.name }}
          </h3>
          <span
            v-if="config.manifest.description"
            class="text-[11px] text-lc-muted truncate mt-0.5"
          >
            {{ config.manifest.description }}
          </span>
        </div>
      </div>

      <button
        type="button"
        @click="() => loadData()"
        class="w-7 h-7 rounded-[4px] flex items-center justify-center text-lc-muted hover:text-lc-text hover:bg-lc-recessed transition-colors shrink-0 cursor-pointer"
        title="刷新此图表"
      >
        <svg
          :class="{ 'animate-spin': isLoading }"
          width="14"
          height="14"
          viewBox="0 0 24 24"
          fill="none"
          stroke="currentColor"
          stroke-width="2"
        >
          <path d="M21 12a9 9 0 1 1-9-9c2.52 0 4.93 1 6.74 2.74L21 8"></path>
          <path d="M21 3v5h-5"></path>
        </svg>
      </button>
    </div>

    <!-- 面板主体画布 -->
    <div class="flex-1 relative w-full min-h-0 p-4 bg-lc-surface">
      <!-- 骨架加载态 -->
      <div
        v-if="isLoading"
        class="absolute inset-4 z-10 flex flex-col gap-3 bg-lc-surface"
      >
        <div class="flex items-end gap-2 flex-1 px-2 pb-2 border-b border-lc-ink-subtle">
          <div
            v-for="i in 8"
            :key="i"
            class="flex-1 rounded-t-[2px] animate-pulse bg-lc-recessed"
            :style="{ height: `${30 + Math.sin(i * 1.2) * 24 + 24}%` }"
          ></div>
        </div>
        <div class="flex justify-center gap-3 shrink-0">
          <div class="h-2 w-16 rounded-[2px] bg-lc-recessed animate-pulse"></div>
          <div
            class="h-2 w-12 rounded-[2px] bg-lc-recessed animate-pulse"
            style="animation-delay: 0.15s"
          ></div>
        </div>
      </div>

      <template v-else-if="renderResult">
        <!-- ECharts 图表渲染 -->
        <div v-if="renderResult.isEcharts" class="relative w-full h-full">
          <BaseChart :option="renderResult.option" />
        </div>

        <!-- 数值看板：静谧内嵌纸面瓦片 + 2px 顶部矿物色线，无外框黑砖阴影 -->
        <div
          v-else-if="renderResult.type === 'stat-card' && renderResult.data"
          class="absolute inset-0 p-4 overflow-y-auto ui-scrollbar flex flex-col gap-4"
        >
          <div v-for="(playerData, idx) in renderResult.data" :key="idx" class="flex flex-col gap-2.5">
            <div
              v-if="renderResult.data.length > 1 && playerData.player"
              class="flex items-center gap-2 pb-1 border-b border-lc-ink-subtle"
            >
              <span class="w-2 h-2 rounded-full bg-lc-cobalt shrink-0"></span>
              <span class="text-xs font-semibold text-lc-text truncate">
                {{ playerData.player.gameName }}
              </span>
            </div>

            <div class="grid grid-cols-2 gap-3">
              <div
                v-for="(stat, sIdx) in playerData.stats"
                :key="sIdx"
                class="bg-lc-surface-alt border border-lc-ink-subtle rounded-[4px] overflow-hidden flex flex-col justify-between min-h-[86px]"
              >
                <div
                  class="h-[2px] w-full shrink-0"
                  :style="{ backgroundColor: resolveStatColor(stat.color, Number(sIdx)) }"
                ></div>

                <div class="px-3.5 py-3 flex flex-col justify-between flex-1 gap-2">
                  <span class="text-xs font-medium text-lc-text-secondary truncate">
                    {{ stat.label }}
                  </span>

                  <div
                    class="text-2xl sm:text-[28px] font-bold lc-tabular tracking-tight leading-none"
                    :style="{ color: resolveStatColor(stat.color, Number(sIdx)) }"
                  >
                    {{ formatNumber(stat.value) }}
                  </div>
                </div>
              </div>
            </div>
          </div>
        </div>

        <!-- 排行榜列表：细线分隔平铺行，无嵌套黑框 -->
        <div
          v-else-if="renderResult.type === 'list' && renderResult.data"
          class="absolute inset-0 px-4 py-3 overflow-y-auto ui-scrollbar flex flex-col gap-4"
        >
          <div v-for="(playerData, idx) in renderResult.data" :key="idx" class="flex flex-col gap-1.5">
            <div
              v-if="renderResult.data.length > 1 && playerData.player"
              class="flex items-center gap-2 pb-1.5 border-b border-lc-ink-subtle"
            >
              <span class="w-2 h-2 rounded-full bg-lc-sage shrink-0"></span>
              <span class="text-xs font-semibold text-lc-text truncate">
                {{ playerData.player.gameName }}
              </span>
            </div>

            <div class="divide-y divide-lc-ink-subtle">
              <div
                v-for="(item, i) in playerData.items"
                :key="i"
                class="flex items-center justify-between gap-2.5 px-2.5 py-2 transition-colors group"
                :class="getListRowClass(item.tier)"
              >
                <div class="flex items-center gap-2.5 min-w-0 flex-1">
                  <span
                    class="w-5 text-center shrink-0 text-xs font-bold lc-tabular"
                    :class="getRankTextClass(Number(i))"
                  >
                    {{ Number(i) + 1 }}
                  </span>

                  <div v-if="item.icon" class="relative shrink-0 flex items-center justify-center">
                    <img
                      :src="item.icon"
                      class="w-7 h-7 rounded-[4px] object-cover bg-lc-recessed border"
                      :class="getIconFrameClass(item.tier)"
                      @error="(e) => ((e.target as HTMLElement).style.display = 'none')"
                    />
                  </div>

                  <div class="flex items-center gap-1.5 min-w-0 flex-1">
                    <span
                      class="text-sm font-medium truncate"
                      :class="getItemTitleClass(item.tier)"
                    >
                      {{ formatItemName(item.name) }}
                    </span>
                    <span
                      v-if="item.tier === 3"
                      class="text-[10px] font-semibold text-lc-plum shrink-0"
                    >
                      棱彩
                    </span>
                    <span
                      v-else-if="item.tier === 2"
                      class="text-[10px] font-semibold text-lc-ochre shrink-0"
                    >
                      黄金
                    </span>
                  </div>
                </div>

                <span class="shrink-0 text-sm font-bold lc-tabular text-lc-text">
                  {{ item.value }}
                </span>
              </div>
            </div>
          </div>
        </div>
      </template>

      <!-- 错误状态 -->
      <div
        v-else-if="loadError"
        class="absolute inset-4 flex flex-col items-center justify-center gap-1.5 px-4 rounded-[4px] border border-lc-vermilion/40 bg-lc-vermilion-soft"
      >
        <svg class="w-6 h-6 text-lc-vermilion" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="1.8">
          <path
            stroke-linecap="round"
            stroke-linejoin="round"
            d="M12 9v3.75m-9.303 3.376c-.866 1.5.217 3.374 1.948 3.374h14.71c1.73 0 2.813-1.874 1.948-3.374L13.949 3.378c-.866-1.5-3.032-1.5-3.898 0L2.697 16.126zM12 15.75h.007v.008H12v-.008z"
          />
        </svg>
        <span class="text-xs font-semibold text-lc-vermilion">图表配置错误</span>
        <span class="text-[11px] text-lc-text-secondary text-center break-all max-w-full px-2 lc-tabular">
          {{ loadError }}
        </span>
      </div>

      <!-- 空数据状态 -->
      <div
        v-else
        class="absolute inset-4 flex flex-col items-center justify-center gap-1 rounded-[4px] border border-dashed border-lc-ink-subtle bg-lc-surface-alt/70 text-lc-muted"
      >
        <span class="text-xs font-medium">暂无符合条件的数据</span>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { ref, shallowRef, onMounted, onBeforeUnmount, watch } from 'vue';
import { PluginEngine, type PluginRenderOutcome } from '../../core/plugins/engine';
import type { PluginConfig, PlayerContext, GlobalFilters, RenderResult } from '../../core/plugins/types';
import { harmonizeLigneClaireColor } from '../../assets/ligne-claire';
import { useUserStore } from '../../store/user';
import BaseChart from './BaseChart.vue';

const props = defineProps<{
  config: PluginConfig;
  players: PlayerContext[];
  globalFilters?: GlobalFilters;
}>();

const userStore = useUserStore();
const renderResult = shallowRef<RenderResult | null>(null);
const isLoading = ref(false);
const loadError = ref<string | null>(null);
const hasLoadedOnce = ref(false);
const isDark = ref(false);
let themeObserver: MutationObserver | null = null;

const resolveStatColor = (rawColor: string | undefined, idx: number) =>
  harmonizeLigneClaireColor(rawColor, isDark.value, idx);

const getListRowClass = (tier?: number) => {
  if (tier === 3) return 'bg-lc-plum-soft/65 border-l-2 border-l-lc-plum';
  if (tier === 2) return 'bg-lc-ochre-soft/55 border-l-2 border-l-lc-ochre';
  return 'hover:bg-lc-surface-alt';
};

const getRankTextClass = (index: number) => {
  if (index === 0) return 'text-lc-ochre';
  if (index === 1) return 'text-lc-text';
  if (index === 2) return 'text-lc-vermilion';
  return 'text-lc-muted';
};

const getIconFrameClass = (tier?: number) => {
  if (tier === 3) return 'border-lc-plum';
  if (tier === 2) return 'border-lc-ochre';
  return 'border-lc-ink-subtle';
};

const getItemTitleClass = (tier?: number) => {
  if (tier === 3) return 'text-lc-plum font-semibold';
  if (tier === 2) return 'text-lc-ochre font-semibold';
  return 'text-lc-text group-hover:text-lc-cobalt transition-colors';
};

const loadData = async (showSkeleton = true) => {
  if (!props.players || props.players.length === 0) return;
  if (showSkeleton) isLoading.value = true;
  loadError.value = null;
  if (showSkeleton) renderResult.value = null;

  const outcome: PluginRenderOutcome = await PluginEngine.renderPlugin(
    props.config,
    props.players,
    props.globalFilters
  );

  if (outcome.status === 'ok') {
    renderResult.value = outcome.result;
  } else if (outcome.status === 'error') {
    loadError.value = outcome.message;
  }

  isLoading.value = false;
  hasLoadedOnce.value = true;
};

onMounted(() => {
  isDark.value = document.documentElement.classList.contains('dark');
  themeObserver = new MutationObserver(() => {
    isDark.value = document.documentElement.classList.contains('dark');
  });
  themeObserver.observe(document.documentElement, {
    attributes: true,
    attributeFilter: ['class'],
  });
  loadData();
});

onBeforeUnmount(() => {
  themeObserver?.disconnect();
});

watch(() => [props.players, props.globalFilters], () => loadData(), { deep: true });

watch(() => userStore.dataVersion, () => {
  if (hasLoadedOnce.value) loadData(false);
});

const formatNumber = (val: any) => {
  if (typeof val !== 'number') return val || 0;
  return val % 1 === 0 ? val : Number(val.toFixed(2));
};

const formatItemName = (name: string) => {
  return name === 'null' || !name ? '未知' : name;
};
</script>
