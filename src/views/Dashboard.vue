<!-- src/views/Dashboard.vue -->
<template>
  <div class="h-full flex flex-col gap-4 min-h-0">
    <!-- 召唤师档案顶栏 -->
    <section class="ui-card shrink-0 overflow-hidden flex flex-row">
      <!-- 左侧细色带 -->
      <div
        class="w-[3px] shrink-0 transition-colors"
        :class="isObservingFriend ? 'bg-lc-ochre' : 'bg-lc-cobalt'"
      ></div>

      <div class="flex-1 px-4 md:px-5 py-3.5 flex flex-wrap items-center justify-between gap-4 min-w-0">
        <!-- 左侧：头像、身份与精简指标 -->
        <div class="flex items-center gap-4 min-w-0">
          <!-- 细线框头像 + 赭黄等级标 -->
          <div class="relative shrink-0 pb-1.5">
            <div class="w-12 h-12 md:w-13 md:h-13 rounded-[5px] border border-lc-ink bg-lc-recessed overflow-hidden">
              <img
                v-if="userStore.currentViewPlayer"
                :src="gameDataService.getProfileIcon(userStore.currentViewPlayer.profileIconId)"
                :alt="userStore.currentViewPlayer.gameName"
                class="w-full h-full object-cover"
                @error="(e) => (e.target as HTMLImageElement).src = gameDataService.getProfileIcon(0)"
              />
              <div v-else class="w-full h-full flex items-center justify-center text-lc-muted">
                <User class="w-5 h-5" />
              </div>
            </div>
            <span
              class="absolute bottom-0 left-1/2 -translate-x-1/2 px-1.5 py-px rounded-[3px] border border-lc-ink bg-lc-ochre text-lc-ochre-ink text-[9px] leading-tight font-bold lc-tabular whitespace-nowrap"
            >
              {{ userStore.currentViewPlayer?.summonerLevel ? `Lv.${userStore.currentViewPlayer.summonerLevel}` : 'Lv.--' }}
            </span>
          </div>

          <!-- 名称与状态说明 -->
          <div class="flex flex-col gap-1 min-w-0">
            <div class="flex items-center flex-wrap gap-2">
              <h1 class="text-lg font-bold tracking-tight text-lc-text flex items-baseline gap-1 min-w-0">
                <span class="truncate">{{ userStore.currentViewPlayer?.gameName || '等待召唤师接入' }}</span>
                <span
                  v-if="userStore.currentViewPlayer?.tagLine"
                  class="text-xs font-medium text-lc-muted lc-tabular shrink-0"
                >
                  #{{ userStore.currentViewPlayer.tagLine }}
                </span>
              </h1>

              <!-- 连接状态徽标 -->
              <span
                v-if="userStore.isHubMode"
                class="lc-badge"
                :class="userStore.hubUser ? 'lc-badge-sage' : 'lc-badge-vermilion'"
              >
                <Cloud class="w-3 h-3" />
                {{ userStore.hubUser ? '云端档案' : '未登录' }}
              </span>
              <span
                v-else
                class="lc-badge"
                :class="userStore.isLcuConnected ? 'lc-badge-sage' : 'lc-badge-vermilion'"
              >
                <span
                  class="w-1.5 h-1.5 rounded-full"
                  :class="userStore.isLcuConnected ? 'bg-lc-sage' : 'bg-lc-vermilion'"
                ></span>
                {{ userStore.isLcuConnected ? '客户端已连接' : '客户端未连接' }}
              </span>

              <span v-if="isObservingFriend" class="lc-badge lc-badge-ochre">
                好友观测
              </span>

              <span
                v-if="userStore.currentViewPlayer?.sgpServerId"
                class="text-[11px] font-medium text-lc-muted lc-tabular"
              >
                {{ userStore.currentViewPlayer.sgpServerId }}
              </span>
            </div>

            <!-- 克制排版式元数据行（零嵌套黑框） -->
            <div class="flex items-center flex-wrap gap-x-3 gap-y-1 text-xs text-lc-text-secondary">
              <span class="inline-flex items-center gap-1.5">
                <Database class="w-3.5 h-3.5 text-lc-cobalt shrink-0" />
                <span>{{ userStore.isHubMode ? '云端入库' : '本地档案' }}</span>
                <strong class="font-bold text-lc-text lc-tabular">
                  {{ userStore.isSyncing ? '同步中...' : `${totalMatches} 场` }}
                </strong>
              </span>

              <span class="hidden sm:inline text-lc-ink-subtle">·</span>

              <span class="hidden sm:inline-flex items-center gap-1.5">
                <LayoutGrid class="w-3.5 h-3.5 text-lc-plum shrink-0" />
                <span>启用图板</span>
                <strong class="font-bold text-lc-text lc-tabular">{{ sortedDashboardPlugins.length }}</strong>
              </span>
            </div>
          </div>
        </div>

        <!-- 右侧：对比池切换 -->
        <div class="flex items-center gap-2 shrink-0">
          <button
            v-if="userStore.currentViewPlayer"
            type="button"
            @click="userStore.toggleComparePlayer(userStore.currentViewPlayer)"
            class="ui-btn text-xs py-1.5 px-3"
            :class="userStore.isInComparePool(userStore.currentViewPlayer.puuid) ? 'ui-btn-danger' : 'ui-btn-primary'"
          >
            <UserMinus v-if="userStore.isInComparePool(userStore.currentViewPlayer.puuid)" class="w-3.5 h-3.5" />
            <UserPlus v-else class="w-3.5 h-3.5" />
            <span>{{ userStore.isInComparePool(userStore.currentViewPlayer.puuid) ? '移出对比池' : '加入对比池' }}</span>
          </button>
        </div>
      </div>
    </section>

    <!-- 状态 1：数据库引擎初始化 -->
    <div
      v-if="userStore.currentViewPlayer && !isDbReady"
      class="flex-1 flex flex-col items-center justify-center rounded-[6px] border border-dashed border-lc-ink-subtle bg-lc-surface p-8 text-center"
    >
      <div class="w-11 h-11 rounded-[6px] border border-lc-ink-subtle bg-lc-surface-alt flex items-center justify-center mb-3">
        <Loader2 class="w-5 h-5 animate-spin text-lc-cobalt" />
      </div>
      <span class="text-sm font-semibold text-lc-text">正在唤醒本地数据库分析引擎...</span>
    </div>

    <!-- 状态 2：可拖拽图表网格 -->
    <div v-else-if="userStore.currentViewPlayer && isDbReady" class="flex-1 flex flex-col min-h-0 relative">
      <div
        v-show="sortedDashboardPlugins.length > 0"
        ref="gridRef"
        class="flex-1 grid grid-cols-1 md:grid-cols-2 xl:grid-cols-3 2xl:grid-cols-4 gap-4 content-start overflow-y-auto ui-scrollbar pb-6 pr-1"
      >
        <div
          v-for="plugin in sortedDashboardPlugins"
          :key="plugin.manifest.id"
          :data-id="plugin.manifest.id"
          :class="getResponsiveGridClass(plugin.layout.grid)"
          class="h-80 2xl:h-85"
        >
          <DynamicPlugin
            :key="plugin.manifest.id"
            :config="plugin"
            :players="currentUserContext"
          />
        </div>
      </div>

      <!-- 未启用图表占位 -->
      <div
        v-show="sortedDashboardPlugins.length === 0"
        class="flex-1 flex flex-col items-center justify-center rounded-[6px] border border-dashed border-lc-ink-subtle bg-lc-surface p-8 text-center"
      >
        <div class="w-11 h-11 rounded-[6px] border border-lc-ink-subtle bg-lc-plum-soft text-lc-plum flex items-center justify-center mb-3">
          <LayoutGrid class="w-5 h-5" />
        </div>
        <span class="font-bold text-sm text-lc-text mb-1">暂无展示图表</span>
        <span class="text-xs text-lc-muted max-w-sm">请前往“创意工坊”启用挂载于数据总览页的分析图板</span>
      </div>
    </div>

    <!-- 状态 3：等待选择召唤师 -->
    <div
      v-else
      class="flex-1 flex flex-col items-center justify-center rounded-[6px] border border-dashed border-lc-ink-subtle bg-lc-surface p-8 text-center"
    >
      <div class="w-11 h-11 rounded-[6px] border border-lc-ink-subtle bg-lc-cobalt-soft text-lc-cobalt flex items-center justify-center mb-3">
        <Compass class="w-5 h-5" />
      </div>
      <span class="font-bold text-sm text-lc-text mb-1">等待召唤师档案载入</span>
      <span class="text-xs text-lc-muted max-w-md leading-relaxed">
        {{ userStore.isHubMode ? '请在右侧玩家调度器中选择一位云端已入库召唤师，或先通过桌面端同步战绩。' : '请启动英雄联盟客户端以自动接管当前账号，或通过右侧调度器检索引擎中的召唤师。' }}
      </span>
    </div>
  </div>
</template>

<script setup lang="ts">
import { ref, onMounted, onBeforeUnmount, watch, computed, nextTick } from 'vue';
import Sortable from 'sortablejs';
import { useUserStore } from '../store/user';
import { usePluginStore } from '../store/plugins';
import { dataProvider } from '../core/providers';
import { gameDataService } from '../core/services/game-data';
import DynamicPlugin from '../components/ui/DynamicPlugin.vue';
import type { PlayerContext } from '../core/plugins/types';
import {
  User,
  UserPlus,
  UserMinus,
  Loader2,
  Database,
  LayoutGrid,
  Cloud,
  Compass,
} from 'lucide-vue-next';

const userStore = useUserStore();
const pluginStore = usePluginStore();
const totalMatches = ref(0);
const isDbReady = ref(false);

const isObservingFriend = computed(() => {
  return Boolean(userStore.currentViewPlayer && !userStore.currentViewPlayer.isLocal);
});

const currentUserContext = computed<PlayerContext[]>(() => {
  if (!userStore.currentViewPlayer) return [];
  return [{
    puuid: userStore.currentViewPlayer.puuid,
    gameName: userStore.currentViewPlayer.gameName,
  }];
});

const loadSavedOrder = (): string[] => {
  try {
    const parsed = JSON.parse(localStorage.getItem('orianna_plugin_order') || '[]');
    return Array.isArray(parsed) ? parsed : [];
  } catch {
    return [];
  }
};

const pluginOrder = ref<string[]>(loadSavedOrder());
const gridRef = ref<HTMLElement | null>(null);
let sortableInstance: Sortable | null = null;

const sortedDashboardPlugins = computed(() => {
  const plugins = [...pluginStore.activePlugins.filter(p => p.layout?.mount?.includes('dashboard'))];
  return plugins.sort((a, b) => {
    const idxA = pluginOrder.value.indexOf(a.manifest.id);
    const idxB = pluginOrder.value.indexOf(b.manifest.id);
    if (idxA === -1 && idxB === -1) return 0;
    if (idxA === -1) return 1;
    if (idxB === -1) return -1;
    return idxA - idxB;
  });
});

const destroySortable = () => {
  if (sortableInstance) {
    sortableInstance.destroy();
    sortableInstance = null;
  }
};

const initSortable = () => {
  if (!gridRef.value || sortableInstance) return;

  sortableInstance = new Sortable(gridRef.value, {
    animation: 200,
    handle: '.drag-handle',
    ghostClass: 'opacity-45',
    dragClass: 'lc-shadow-float',
    forceFallback: true,
    fallbackClass: 'scale-[1.01]',
    onEnd: () => {
      if (!gridRef.value) return;
      const newOrder = Array.from(gridRef.value.children)
        .map((el) => (el as HTMLElement).dataset.id)
        .filter(Boolean) as string[];

      pluginOrder.value = newOrder;
      localStorage.setItem('orianna_plugin_order', JSON.stringify(newOrder));
    },
  });
};

watch(() => gridRef.value, (el) => {
  if (el) {
    nextTick(() => {
      initSortable();
    });
  } else {
    destroySortable();
  }
});

const getResponsiveGridClass = (grid: string) => {
  if (grid === 'col-span-1') return 'col-span-1';
  if (grid === 'col-span-2') return 'col-span-1 md:col-span-2';
  if (grid === 'col-span-3') return 'col-span-1 md:col-span-2 xl:col-span-3';
  if (grid === 'col-span-4') return 'col-span-1 md:col-span-2 xl:col-span-3 2xl:col-span-4';
  return grid;
};

const updateBasicInfo = async () => {
  if (!userStore.currentViewPlayer || !dataProvider.isReady) {
    totalMatches.value = 0;
    return;
  }
  totalMatches.value = await dataProvider.countMatches(userStore.currentViewPlayer.puuid);
};

onMounted(async () => {
  await dataProvider.ready;
  isDbReady.value = true;
  await updateBasicInfo();
  if (userStore.currentViewPlayer) {
    userStore.smartSync(false, userStore.currentViewPlayer.puuid);
  }
  if (gridRef.value) initSortable();
});

watch(() => userStore.currentViewPlayer?.puuid, updateBasicInfo);
watch(() => userStore.dataVersion, updateBasicInfo);

watch(() => userStore.isSyncing, (syncing) => {
  if (!syncing && isDbReady.value) updateBasicInfo();
});

onBeforeUnmount(() => {
  destroySortable();
});
</script>
