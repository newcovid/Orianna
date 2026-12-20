<!-- src/views/Dashboard.vue -->
<template>
  <div class="h-full flex flex-col gap-4 min-h-0">
    <!-- Editorial Summoner Dossier Hero Banner -->
    <section class="ui-card shrink-0 overflow-hidden flex flex-row">
      <!-- Left Dossier Accent Bar -->
      <div
        class="w-2 shrink-0 border-r-2 border-lc-ink transition-colors"
        :class="isObservingFriend ? 'bg-lc-ochre' : 'bg-lc-cobalt'"
      ></div>

      <div class="flex-1 px-4 py-3 flex flex-wrap items-center justify-between gap-3.5 min-w-0">
        <!-- Left: Framed Portrait + Identity + Flat Metadata Pills -->
        <div class="flex items-center gap-4 min-w-0">
          <!-- Crisp Ink-Framed Avatar + Ochre Level Plate -->
          <div class="relative shrink-0 pb-1.5">
            <div class="w-13 h-13 md:w-14 md:h-14 rounded-lg border-2 border-lc-ink bg-lc-recessed overflow-hidden lc-shadow-sm">
              <img
                v-if="userStore.currentViewPlayer"
                :src="gameDataService.getProfileIcon(userStore.currentViewPlayer.profileIconId)"
                :alt="userStore.currentViewPlayer.gameName"
                class="w-full h-full object-cover"
                @error="(e) => (e.target as HTMLImageElement).src = gameDataService.getProfileIcon(0)"
              />
              <div v-else class="w-full h-full flex items-center justify-center text-lc-muted">
                <User class="w-6 h-6" />
              </div>
            </div>
            <!-- Ochre Brass Level Plate -->
            <div
              class="absolute bottom-0 left-1/2 -translate-x-1/2 px-1.5 py-0.5 rounded border-[1.5px] border-lc-ink bg-lc-ochre text-lc-ochre-ink text-[9px] leading-none font-black lc-tabular lc-shadow-sm whitespace-nowrap"
            >
              {{ userStore.currentViewPlayer?.summonerLevel ? `LV.${userStore.currentViewPlayer.summonerLevel}` : 'LV.--' }}
            </div>
          </div>

          <!-- Summoner Identity & Status Ribbon -->
          <div class="flex flex-col gap-1.5 min-w-0">
            <div class="flex items-center flex-wrap gap-2">
              <h1 class="text-lg md:text-xl font-black tracking-tight text-lc-text flex items-baseline gap-1 min-w-0">
                <span class="truncate">{{ userStore.currentViewPlayer?.gameName || '等待召唤师接入...' }}</span>
                <span
                  v-if="userStore.currentViewPlayer?.tagLine"
                  class="text-xs font-bold text-lc-muted lc-tabular shrink-0"
                >
                  #{{ userStore.currentViewPlayer.tagLine }}
                </span>
              </h1>

              <!-- Mode / Connection Badge -->
              <span
                v-if="userStore.isHubMode"
                class="lc-badge"
                :class="userStore.hubUser ? 'lc-badge-sage' : 'lc-badge-vermilion'"
              >
                <Cloud class="w-3 h-3" />
                {{ userStore.hubUser ? 'HUB 云端档案' : 'HUB 未登录' }}
              </span>
              <span
                v-else
                class="lc-badge"
                :class="userStore.isLcuConnected ? 'lc-badge-sage' : 'lc-badge-vermilion'"
              >
                <span
                  class="w-1.5 h-1.5 rounded-[2px] border border-lc-ink"
                  :class="userStore.isLcuConnected ? 'bg-lc-sage' : 'bg-lc-vermilion'"
                ></span>
                {{ userStore.isLcuConnected ? 'LCU 已连接' : 'LCU 未连接' }}
              </span>

              <!-- Friend Tracking Stamp -->
              <span v-if="isObservingFriend" class="lc-badge lc-badge-solid-ochre">
                好友观测
              </span>

              <!-- Server ID Tag -->
              <span
                v-if="userStore.currentViewPlayer?.sgpServerId"
                class="lc-badge lc-tabular"
              >
                {{ userStore.currentViewPlayer.sgpServerId }}
              </span>
            </div>

            <!-- Flat Archival Metric Pills -->
            <div class="flex items-center flex-wrap gap-2 text-xs">
              <div class="inline-flex items-center gap-1.5 px-2.5 py-0.5 rounded-md bg-lc-surface-alt border-[1.5px] border-lc-ink">
                <Database class="w-3.5 h-3.5 text-lc-cobalt shrink-0" />
                <span class="text-lc-muted font-bold">{{ userStore.isHubMode ? '云端入库' : '本地档案' }}</span>
                <span class="h-3 w-[1.5px] bg-lc-ink-subtle"></span>
                <span class="font-black text-lc-text lc-tabular">
                  {{ userStore.isSyncing ? '同步中...' : `${totalMatches} 场` }}
                </span>
              </div>

              <div class="hidden sm:inline-flex items-center gap-1.5 px-2.5 py-0.5 rounded-md bg-lc-surface-alt border-[1.5px] border-lc-ink">
                <LayoutGrid class="w-3.5 h-3.5 text-lc-plum shrink-0" />
                <span class="text-lc-muted font-bold">启用图板</span>
                <span class="h-3 w-[1.5px] bg-lc-ink-subtle"></span>
                <span class="font-black text-lc-text lc-tabular">{{ sortedDashboardPlugins.length }}</span>
              </div>
            </div>
          </div>
        </div>

        <!-- Right: Compare Pool Toggle Action -->
        <div class="flex items-center gap-2 shrink-0">
          <button
            v-if="userStore.currentViewPlayer"
            type="button"
            @click="userStore.toggleComparePlayer(userStore.currentViewPlayer)"
            class="ui-btn text-xs py-1.5 px-3.5"
            :class="userStore.isInComparePool(userStore.currentViewPlayer.puuid) ? 'ui-btn-danger' : 'ui-btn-primary'"
          >
            <UserMinus v-if="userStore.isInComparePool(userStore.currentViewPlayer.puuid)" class="w-3.5 h-3.5" />
            <UserPlus v-else class="w-3.5 h-3.5" />
            <span>{{ userStore.isInComparePool(userStore.currentViewPlayer.puuid) ? '移出对比池' : '加入对比池' }}</span>
          </button>
        </div>
      </div>
    </section>

    <!-- State 1: Waiting for Database Engine -->
    <div
      v-if="userStore.currentViewPlayer && !isDbReady"
      class="flex-1 flex flex-col items-center justify-center rounded-[10px] border-2 border-dashed border-lc-ink lc-paper-grid p-8 text-center relative overflow-hidden"
    >
      <div class="absolute top-3 left-3 w-4 h-4 border-t-2 border-l-2 border-lc-ink pointer-events-none"></div>
      <div class="absolute top-3 right-3 w-4 h-4 border-t-2 border-r-2 border-lc-ink pointer-events-none"></div>
      <div class="absolute bottom-3 left-3 w-4 h-4 border-b-2 border-l-2 border-lc-ink pointer-events-none"></div>
      <div class="absolute bottom-3 right-3 w-4 h-4 border-b-2 border-r-2 border-lc-ink pointer-events-none"></div>

      <div class="w-12 h-12 rounded-lg border-2 border-lc-ink bg-lc-surface lc-shadow-sm flex items-center justify-center mb-3">
        <Loader2 class="w-6 h-6 animate-spin text-lc-cobalt" />
      </div>
      <span class="lc-kicker mb-1">ENGINE INITIALIZATION</span>
      <span class="text-sm font-black text-lc-text">正在唤醒本地数据库分析引擎...</span>
    </div>

    <!-- State 2: Active Sortable Plugin Panel Grid -->
    <div v-else-if="userStore.currentViewPlayer && isDbReady" class="flex-1 flex flex-col min-h-0 relative">
      <div
        v-show="sortedDashboardPlugins.length > 0"
        ref="gridRef"
        class="flex-1 grid grid-cols-1 md:grid-cols-2 xl:grid-cols-3 2xl:grid-cols-4 gap-4 content-start overflow-y-auto ui-scrollbar pb-6 pr-1.5"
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

      <!-- Empty Plugins Drafting Placeholder -->
      <div
        v-show="sortedDashboardPlugins.length === 0"
        class="flex-1 flex flex-col items-center justify-center rounded-[10px] border-2 border-dashed border-lc-ink lc-paper-grid p-8 text-center relative overflow-hidden"
      >
        <div class="absolute top-3 left-3 w-4 h-4 border-t-2 border-l-2 border-lc-ink pointer-events-none"></div>
        <div class="absolute top-3 right-3 w-4 h-4 border-t-2 border-r-2 border-lc-ink pointer-events-none"></div>
        <div class="absolute bottom-3 left-3 w-4 h-4 border-b-2 border-l-2 border-lc-ink pointer-events-none"></div>
        <div class="absolute bottom-3 right-3 w-4 h-4 border-b-2 border-r-2 border-lc-ink pointer-events-none"></div>

        <div class="w-13 h-13 rounded-lg border-2 border-lc-ink bg-lc-plum-soft text-lc-plum lc-shadow-sm flex items-center justify-center mb-3">
          <LayoutGrid class="w-6 h-6" />
        </div>
        <span class="lc-kicker mb-1">NO ACTIVE PLATES</span>
        <span class="font-black text-base text-lc-text mb-1">暂无展示图表</span>
        <span class="text-xs text-lc-muted max-w-sm">请前往“创意工坊”启用挂载于数据总览页的分析图板</span>
      </div>
    </div>

    <!-- State 3: No Summoner Selected Yet (Standby Drafting Board) -->
    <div
      v-else
      class="flex-1 flex flex-col items-center justify-center rounded-[10px] border-2 border-dashed border-lc-ink lc-paper-grid p-8 text-center relative overflow-hidden"
    >
      <div class="absolute top-3 left-3 w-4 h-4 border-t-2 border-l-2 border-lc-ink pointer-events-none"></div>
      <div class="absolute top-3 right-3 w-4 h-4 border-t-2 border-r-2 border-lc-ink pointer-events-none"></div>
      <div class="absolute bottom-3 left-3 w-4 h-4 border-b-2 border-l-2 border-lc-ink pointer-events-none"></div>
      <div class="absolute bottom-3 right-3 w-4 h-4 border-b-2 border-r-2 border-lc-ink pointer-events-none"></div>

      <div class="w-13 h-13 rounded-lg border-2 border-lc-ink bg-lc-cobalt-soft text-lc-cobalt lc-shadow-sm flex items-center justify-center mb-3">
        <Compass class="w-6 h-6" />
      </div>
      <span class="lc-kicker mb-1">DOSSIER STANDBY</span>
      <span class="font-black text-base text-lc-text mb-1">等待召唤师档案载入</span>
      <span class="text-xs text-lc-muted max-w-md">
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
    animation: 220,
    handle: '.drag-handle',
    ghostClass: 'opacity-45',
    dragClass: 'lc-shadow-lg',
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
