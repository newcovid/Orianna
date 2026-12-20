<!-- src/views/Compare.vue -->
<template>
  <div class="h-full flex flex-col gap-3.5 min-h-0">
    <!-- Top Control Bar: Framed Global Filters + Sync Action -->
    <section class="ui-card px-3.5 py-3 shrink-0 relative z-30 overflow-visible flex flex-wrap items-center justify-between gap-3">
      <div class="flex flex-wrap items-center gap-2.5 filter-dropdown-container">
        <!-- Global Filter Master Toggle -->
        <div class="flex items-center gap-2 pr-3 sm:border-r-2 sm:border-lc-ink-subtle">
          <Filter class="w-4 h-4 text-lc-cobalt shrink-0" />
          <span class="text-xs font-black tracking-wide text-lc-text whitespace-nowrap">全局筛选</span>
          <button
            type="button"
            role="switch"
            :aria-checked="isGlobalFilterEnabled"
            @click="isGlobalFilterEnabled = !isGlobalFilterEnabled"
            class="relative inline-flex h-5.5 w-10 items-center rounded-md border-2 border-lc-ink transition-colors cursor-pointer shrink-0"
            :class="isGlobalFilterEnabled ? 'bg-lc-cobalt' : 'bg-lc-recessed'"
            title="开启以覆盖图表原生筛选规则"
          >
            <span
              class="inline-block h-3.5 w-3.5 rounded-[3px] border-[1.5px] border-lc-ink bg-lc-surface transition-transform"
              :class="isGlobalFilterEnabled ? 'translate-x-4.5' : 'translate-x-0.5'"
            />
          </button>
        </div>

        <!-- Multi-Select: Queue Filter -->
        <div class="relative w-36">
          <button
            type="button"
            :disabled="!isGlobalFilterEnabled"
            @click="toggleDropdown('queue')"
            class="ui-select flex items-center justify-between text-xs py-1.5 px-2.5"
            :class="{
              'opacity-45 cursor-not-allowed': !isGlobalFilterEnabled,
              'border-lc-cobalt bg-lc-cobalt-soft text-lc-cobalt': isGlobalFilterEnabled && (activeDropdown === 'queue' || (globalFilters.queueId?.length || 0) > 0),
            }"
          >
            <span class="truncate pr-1.5">{{ getQueueText() }}</span>
            <ChevronDown
              class="w-3.5 h-3.5 text-lc-muted shrink-0 transition-transform"
              :class="{ 'rotate-180': activeDropdown === 'queue' }"
            />
          </button>

          <transition name="fade-down">
            <div
              v-show="activeDropdown === 'queue'"
              class="absolute top-full left-0 mt-1.5 w-52 bg-lc-surface border-2 border-lc-ink rounded-[10px] lc-shadow-lg z-50 max-h-68 overflow-hidden flex flex-col"
            >
              <div class="px-3 py-1.5 bg-lc-surface-alt border-b-2 border-lc-ink flex items-center justify-between shrink-0">
                <span class="lc-kicker">模式多选</span>
                <span class="text-[10px] font-black lc-tabular text-lc-cobalt">
                  {{ globalFilters.queueId?.length || 0 }}
                </span>
              </div>
              <div class="p-1.5 overflow-y-auto ui-scrollbar flex flex-col gap-0.5">
                <label class="flex items-center gap-2.5 px-2.5 py-1.5 text-xs text-lc-text hover:bg-lc-recessed rounded-md cursor-pointer transition-colors">
                  <input
                    type="checkbox"
                    class="sr-only"
                    :checked="(globalFilters.queueId?.length || 0) === 0"
                    @change="globalFilters.queueId = []"
                  />
                  <span
                    class="w-4 h-4 rounded-[3px] border-2 border-lc-ink flex items-center justify-center shrink-0 transition-colors"
                    :class="(globalFilters.queueId?.length || 0) === 0 ? 'bg-lc-cobalt text-lc-cobalt-ink' : 'bg-lc-surface'"
                  >
                    <Check v-if="(globalFilters.queueId?.length || 0) === 0" class="w-3 h-3" :stroke-width="3" />
                  </span>
                  <span class="font-black">全部模式</span>
                </label>
                <div class="h-[1.5px] bg-lc-ink-subtle my-1 mx-1.5"></div>
                <label
                  v-for="(name, id) in QUEUE_TYPES"
                  :key="id"
                  class="flex items-center gap-2.5 px-2.5 py-1.5 text-xs text-lc-text hover:bg-lc-recessed rounded-md cursor-pointer transition-colors"
                >
                  <input
                    type="checkbox"
                    class="sr-only"
                    :value="Number(id)"
                    v-model="globalFilters.queueId"
                  />
                  <span
                    class="w-4 h-4 rounded-[3px] border-2 border-lc-ink flex items-center justify-center shrink-0 transition-colors"
                    :class="globalFilters.queueId?.includes(Number(id)) ? 'bg-lc-cobalt text-lc-cobalt-ink' : 'bg-lc-surface'"
                  >
                    <Check v-if="globalFilters.queueId?.includes(Number(id))" class="w-3 h-3" :stroke-width="3" />
                  </span>
                  <span class="truncate font-semibold">{{ name }}</span>
                </label>
              </div>
            </div>
          </transition>
        </div>

        <!-- Multi-Select: Position Filter -->
        <div class="relative w-36">
          <button
            type="button"
            :disabled="!isGlobalFilterEnabled"
            @click="toggleDropdown('position')"
            class="ui-select flex items-center justify-between text-xs py-1.5 px-2.5"
            :class="{
              'opacity-45 cursor-not-allowed': !isGlobalFilterEnabled,
              'border-lc-cobalt bg-lc-cobalt-soft text-lc-cobalt': isGlobalFilterEnabled && (activeDropdown === 'position' || (globalFilters.position?.length || 0) > 0),
            }"
          >
            <span class="truncate pr-1.5">{{ getPositionText() }}</span>
            <ChevronDown
              class="w-3.5 h-3.5 text-lc-muted shrink-0 transition-transform"
              :class="{ 'rotate-180': activeDropdown === 'position' }"
            />
          </button>

          <transition name="fade-down">
            <div
              v-show="activeDropdown === 'position'"
              class="absolute top-full left-0 mt-1.5 w-48 bg-lc-surface border-2 border-lc-ink rounded-[10px] lc-shadow-lg z-50 max-h-68 overflow-hidden flex flex-col"
            >
              <div class="px-3 py-1.5 bg-lc-surface-alt border-b-2 border-lc-ink flex items-center justify-between shrink-0">
                <span class="lc-kicker">分路多选</span>
                <span class="text-[10px] font-black lc-tabular text-lc-cobalt">
                  {{ globalFilters.position?.length || 0 }}
                </span>
              </div>
              <div class="p-1.5 overflow-y-auto ui-scrollbar flex flex-col gap-0.5">
                <label class="flex items-center gap-2.5 px-2.5 py-1.5 text-xs text-lc-text hover:bg-lc-recessed rounded-md cursor-pointer transition-colors">
                  <input
                    type="checkbox"
                    class="sr-only"
                    :checked="(globalFilters.position?.length || 0) === 0"
                    @change="globalFilters.position = []"
                  />
                  <span
                    class="w-4 h-4 rounded-[3px] border-2 border-lc-ink flex items-center justify-center shrink-0 transition-colors"
                    :class="(globalFilters.position?.length || 0) === 0 ? 'bg-lc-cobalt text-lc-cobalt-ink' : 'bg-lc-surface'"
                  >
                    <Check v-if="(globalFilters.position?.length || 0) === 0" class="w-3 h-3" :stroke-width="3" />
                  </span>
                  <span class="font-black">全部分路</span>
                </label>
                <div class="h-[1.5px] bg-lc-ink-subtle my-1 mx-1.5"></div>
                <label
                  v-for="(name, key) in POSITION_TYPES"
                  :key="key"
                  class="flex items-center gap-2.5 px-2.5 py-1.5 text-xs text-lc-text hover:bg-lc-recessed rounded-md cursor-pointer transition-colors"
                >
                  <input
                    type="checkbox"
                    class="sr-only"
                    :value="key"
                    v-model="globalFilters.position"
                  />
                  <span
                    class="w-4 h-4 rounded-[3px] border-2 border-lc-ink flex items-center justify-center shrink-0 transition-colors"
                    :class="globalFilters.position?.includes(String(key)) ? 'bg-lc-cobalt text-lc-cobalt-ink' : 'bg-lc-surface'"
                  >
                    <Check v-if="globalFilters.position?.includes(String(key))" class="w-3 h-3" :stroke-width="3" />
                  </span>
                  <span class="truncate font-semibold">{{ name }}</span>
                </label>
              </div>
            </div>
          </transition>
        </div>

        <!-- Multi-Select: Champion Filter (with Search) -->
        <div class="relative w-44">
          <button
            type="button"
            :disabled="!isGlobalFilterEnabled"
            @click="toggleDropdown('champion')"
            class="ui-select flex items-center justify-between text-xs py-1.5 px-2.5"
            :class="{
              'opacity-45 cursor-not-allowed': !isGlobalFilterEnabled,
              'border-lc-cobalt bg-lc-cobalt-soft text-lc-cobalt': isGlobalFilterEnabled && (activeDropdown === 'champion' || (globalFilters.championId?.length || 0) > 0),
            }"
          >
            <span class="truncate pr-1.5">{{ getChampionText() }}</span>
            <ChevronDown
              class="w-3.5 h-3.5 text-lc-muted shrink-0 transition-transform"
              :class="{ 'rotate-180': activeDropdown === 'champion' }"
            />
          </button>

          <transition name="fade-down">
            <div
              v-show="activeDropdown === 'champion'"
              class="absolute top-full left-0 mt-1.5 w-60 bg-lc-surface border-2 border-lc-ink rounded-[10px] lc-shadow-lg z-50 max-h-80 flex flex-col overflow-hidden"
            >
              <div class="p-2 border-b-2 border-lc-ink shrink-0 bg-lc-surface-alt">
                <div class="relative">
                  <Search class="w-3.5 h-3.5 absolute left-2.5 top-1/2 -translate-y-1/2 text-lc-muted pointer-events-none" />
                  <input
                    type="text"
                    v-model="champSearch"
                    placeholder="搜寻英雄..."
                    class="ui-input pl-7 pr-2 py-1 text-xs"
                    @click.stop
                  />
                </div>
              </div>
              <div class="p-1.5 overflow-y-auto ui-scrollbar flex-1 flex flex-col gap-0.5">
                <label class="flex items-center gap-2.5 px-2.5 py-1.5 text-xs text-lc-text hover:bg-lc-recessed rounded-md cursor-pointer transition-colors">
                  <input
                    type="checkbox"
                    class="sr-only"
                    :checked="(globalFilters.championId?.length || 0) === 0"
                    @change="globalFilters.championId = []"
                  />
                  <span
                    class="w-4 h-4 rounded-[3px] border-2 border-lc-ink flex items-center justify-center shrink-0 transition-colors"
                    :class="(globalFilters.championId?.length || 0) === 0 ? 'bg-lc-cobalt text-lc-cobalt-ink' : 'bg-lc-surface'"
                  >
                    <Check v-if="(globalFilters.championId?.length || 0) === 0" class="w-3 h-3" :stroke-width="3" />
                  </span>
                  <span class="font-black">全部英雄</span>
                </label>
                <div class="h-[1.5px] bg-lc-ink-subtle my-1 mx-1.5"></div>
                <label
                  v-for="champ in filteredChampions"
                  :key="champ.id"
                  class="flex items-center gap-2 px-2.5 py-1.5 text-xs text-lc-text hover:bg-lc-recessed rounded-md cursor-pointer transition-colors"
                >
                  <input
                    type="checkbox"
                    class="sr-only"
                    :value="champ.id"
                    v-model="globalFilters.championId"
                  />
                  <span
                    class="w-4 h-4 rounded-[3px] border-2 border-lc-ink flex items-center justify-center shrink-0 transition-colors"
                    :class="globalFilters.championId?.includes(champ.id) ? 'bg-lc-cobalt text-lc-cobalt-ink' : 'bg-lc-surface'"
                  >
                    <Check v-if="globalFilters.championId?.includes(champ.id)" class="w-3 h-3" :stroke-width="3" />
                  </span>
                  <img
                    :src="gameDataService.getChampionIcon(champ.id)"
                    class="w-5 h-5 rounded border border-lc-ink object-cover shrink-0 bg-lc-recessed"
                    @error="(e) => ((e.target as HTMLImageElement).style.display = 'none')"
                  />
                  <span class="truncate font-semibold">{{ champ.name }}</span>
                </label>
                <div v-if="filteredChampions.length === 0" class="text-center py-4 text-xs text-lc-muted">
                  无匹配结果
                </div>
              </div>
            </div>
          </transition>
        </div>

        <!-- Quick Clear Active Filters -->
        <button
          v-if="isGlobalFilterEnabled && hasActiveGlobalFilters"
          type="button"
          @click="clearGlobalFilters"
          class="px-2.5 py-1.5 rounded-lg border-[1.5px] border-lc-ink bg-lc-surface-alt hover:bg-lc-vermilion-soft hover:text-lc-vermilion text-xs font-bold text-lc-muted transition-colors inline-flex items-center gap-1 cursor-pointer"
        >
          <X class="w-3.5 h-3.5" />
          <span>清空</span>
        </button>
      </div>

      <!-- Right: Sync Compare Pool Button -->
      <div class="flex items-center shrink-0">
        <button
          type="button"
          @click="syncComparePool"
          :disabled="isSyncingAll || userStore.comparePool.length === 0"
          class="ui-btn ui-btn-primary text-xs py-1.5 px-3.5"
        >
          <RefreshCw class="w-3.5 h-3.5" :class="{ 'animate-spin': isSyncingAll }" />
          <span>{{ isSyncingAll ? '池数据同步中...' : '同步对比池数据' }}</span>
        </button>
      </div>
    </section>

    <!-- Compared-Players Ribbon -->
    <section
      v-if="userStore.comparePool.length > 0"
      class="ui-card-flat px-3.5 py-2.5 bg-lc-surface-alt shrink-0 flex flex-wrap items-center justify-between gap-2.5"
    >
      <div class="flex flex-wrap items-center gap-2 min-w-0">
        <div class="flex items-center gap-1.5 pr-1">
          <Swords class="w-3.5 h-3.5 text-lc-cobalt shrink-0" />
          <span class="lc-kicker text-lc-text">对比序列</span>
          <span class="lc-badge lc-badge-solid-cobalt lc-tabular">{{ userStore.comparePool.length }}</span>
        </div>

        <div
          v-for="(player, idx) in userStore.comparePool"
          :key="player.puuid"
          class="inline-flex items-center gap-2 pl-2 pr-1.5 py-1 rounded-lg bg-lc-surface border-[1.5px] border-lc-ink lc-shadow-sm max-w-56"
        >
          <!-- Series Color Swatch matching ECharts Ligne Claire palette -->
          <span
            class="w-2.5 h-2.5 rounded-[2px] border border-lc-ink shrink-0"
            :class="SERIES_SWATCH_CLASSES[idx % SERIES_SWATCH_CLASSES.length]"
          ></span>
          <img
            :src="gameDataService.getProfileIcon(player.profileIconId)"
            :alt="player.gameName"
            class="w-5 h-5 rounded border border-lc-ink object-cover shrink-0"
            @error="(e) => (e.target as HTMLImageElement).src = gameDataService.getProfileIcon(0)"
          />
          <div class="flex items-baseline gap-1 min-w-0">
            <span class="text-xs font-extrabold text-lc-text truncate">{{ player.gameName }}</span>
            <span v-if="player.tagLine" class="text-[10px] font-bold text-lc-muted lc-tabular shrink-0">
              #{{ player.tagLine }}
            </span>
          </div>
          <button
            type="button"
            @click="userStore.toggleComparePlayer(player)"
            class="w-5 h-5 rounded flex items-center justify-center text-lc-muted hover:bg-lc-vermilion-soft hover:text-lc-vermilion transition-colors shrink-0 cursor-pointer"
            title="移出对比池"
          >
            <X class="w-3 h-3" />
          </button>
        </div>
      </div>

      <span
        v-if="isGlobalFilterEnabled && hasActiveGlobalFilters"
        class="lc-badge lc-badge-ochre shrink-0"
      >
        全局筛选覆盖中
      </span>
    </section>

    <!-- State 0: Database Not Ready -->
    <div
      v-if="!isDbReady"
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

    <!-- State 1: Empty Compare Pool -->
    <div
      v-else-if="userStore.comparePool.length === 0"
      class="flex-1 flex flex-col items-center justify-center rounded-[10px] border-2 border-dashed border-lc-ink lc-paper-grid p-8 text-center relative overflow-hidden"
    >
      <div class="absolute top-3 left-3 w-4 h-4 border-t-2 border-l-2 border-lc-ink pointer-events-none"></div>
      <div class="absolute top-3 right-3 w-4 h-4 border-t-2 border-r-2 border-lc-ink pointer-events-none"></div>
      <div class="absolute bottom-3 left-3 w-4 h-4 border-b-2 border-l-2 border-lc-ink pointer-events-none"></div>
      <div class="absolute bottom-3 right-3 w-4 h-4 border-b-2 border-r-2 border-lc-ink pointer-events-none"></div>

      <div class="w-14 h-14 rounded-lg border-2 border-lc-ink bg-lc-cobalt-soft text-lc-cobalt lc-shadow-sm flex items-center justify-center mb-3.5">
        <Users class="w-7 h-7" />
      </div>
      <span class="lc-kicker mb-1">COMPARE POOL EMPTY</span>
      <span class="font-black text-base text-lc-text mb-1">多维数据对比池为空</span>
      <span class="text-xs text-lc-muted max-w-md">
        请从右侧侧边栏的“{{ userStore.isHubMode ? '云端已入库玩家' : '好友列表 / 全服检索' }}”中将两位及以上召唤师加入对比池
      </span>
    </div>

    <!-- State 2: Active Comparison Plugin Grid -->
    <div v-else class="flex-1 flex flex-col min-h-0 relative">
      <div
        v-show="sortedComparePlugins.length > 0"
        ref="gridRef"
        class="flex-1 grid grid-cols-1 md:grid-cols-2 xl:grid-cols-3 2xl:grid-cols-4 gap-4 content-start overflow-y-auto ui-scrollbar pb-6 pr-1.5"
      >
        <div
          v-for="plugin in sortedComparePlugins"
          :key="plugin.manifest.id"
          :data-id="plugin.manifest.id"
          :class="getResponsiveGridClass(plugin.layout.grid)"
          class="h-80 2xl:h-85"
        >
          <DynamicPlugin
            :key="plugin.manifest.id"
            :config="plugin"
            :players="compareContext"
            :globalFilters="activeGlobalFilters"
          />
        </div>
      </div>

      <!-- State 3: No Compare Plugins Enabled -->
      <div
        v-show="sortedComparePlugins.length === 0"
        class="flex-1 flex flex-col items-center justify-center rounded-[10px] border-2 border-dashed border-lc-ink lc-paper-grid p-8 text-center relative overflow-hidden"
      >
        <div class="absolute top-3 left-3 w-4 h-4 border-t-2 border-l-2 border-lc-ink pointer-events-none"></div>
        <div class="absolute top-3 right-3 w-4 h-4 border-t-2 border-r-2 border-lc-ink pointer-events-none"></div>
        <div class="absolute bottom-3 left-3 w-4 h-4 border-b-2 border-l-2 border-lc-ink pointer-events-none"></div>
        <div class="absolute bottom-3 right-3 w-4 h-4 border-b-2 border-r-2 border-lc-ink pointer-events-none"></div>

        <div class="w-13 h-13 rounded-lg border-2 border-lc-ink bg-lc-plum-soft text-lc-plum lc-shadow-sm flex items-center justify-center mb-3">
          <Layers class="w-6 h-6" />
        </div>
        <span class="lc-kicker mb-1">NO COMPARE PLATES</span>
        <span class="font-black text-base text-lc-text mb-1">暂无支持对比的图表</span>
        <span class="text-xs text-lc-muted max-w-sm">请前往“创意工坊”启用允许挂载在“多人对比”页面的图表</span>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { ref, reactive, computed, onMounted, onBeforeUnmount, watch, nextTick } from 'vue';
import Sortable from 'sortablejs';
import {
  Filter,
  RefreshCw,
  Users,
  Layers,
  Loader2,
  ChevronDown,
  Check,
  Search,
  Swords,
  X,
} from 'lucide-vue-next';
import { useUserStore } from '../store/user';
import { usePluginStore } from '../store/plugins';
import { dataProvider } from '../core/providers';
import { gameDataService } from '../core/services/game-data';
import DynamicPlugin from '../components/ui/DynamicPlugin.vue';
import type { PlayerContext, GlobalFilters } from '../core/plugins/types';
import { QUEUE_TYPES, POSITION_TYPES } from '../constants/game-dict';

const SERIES_SWATCH_CLASSES = [
  'bg-lc-cobalt',
  'bg-lc-vermilion',
  'bg-lc-sage',
  'bg-lc-ochre',
  'bg-lc-plum',
  'bg-lc-teal',
] as const;

const userStore = useUserStore();
const pluginStore = usePluginStore();

const isDbReady = ref(false);
const isSyncingAll = ref(false);

const COMPARE_GLOBAL_FILTER_STATE_KEY = 'orianna_compare_global_filter_state';
const COMPARE_GLOBAL_FILTER_VALUES_KEY = 'orianna_compare_global_filter_values';

const isGlobalFilterEnabled = ref(localStorage.getItem(COMPARE_GLOBAL_FILTER_STATE_KEY) === 'true');

// [无缝迁移]：读取历史配置，如果有单数值格式，自动兼容升级为数组格式以匹配全新多选能力
const defaultFilters: GlobalFilters = { queueId: [], position: [], championId: [] };
const savedFiltersRaw = localStorage.getItem(COMPARE_GLOBAL_FILTER_VALUES_KEY);
if (savedFiltersRaw) {
  try {
    const parsed = JSON.parse(savedFiltersRaw);
    defaultFilters.queueId = Array.isArray(parsed.queueId) ? parsed.queueId : (parsed.queueId ? [parsed.queueId] : []);
    defaultFilters.position = Array.isArray(parsed.position) ? parsed.position : (parsed.position ? [parsed.position] : []);
    defaultFilters.championId = Array.isArray(parsed.championId) ? parsed.championId : (parsed.championId ? [parsed.championId] : []);
  } catch {
    // Ignore malformed saved filter values
  }
}

const globalFilters = reactive<GlobalFilters>(defaultFilters);

const hasActiveGlobalFilters = computed(() => {
  return (
    (globalFilters.queueId?.length || 0) > 0 ||
    (globalFilters.position?.length || 0) > 0 ||
    (globalFilters.championId?.length || 0) > 0
  );
});

const clearGlobalFilters = () => {
  globalFilters.queueId = [];
  globalFilters.position = [];
  globalFilters.championId = [];
};

// 下拉面板独立状态管理
const activeDropdown = ref<'queue' | 'position' | 'champion' | null>(null);
const champSearch = ref('');

const toggleDropdown = (type: 'queue' | 'position' | 'champion') => {
  if (!isGlobalFilterEnabled.value) return;
  activeDropdown.value = activeDropdown.value === type ? null : type;
  if (type === 'champion' && activeDropdown.value) champSearch.value = '';
};

const closeDropdownListener = (e: MouseEvent) => {
  const target = e.target as HTMLElement;
  if (!target.closest('.filter-dropdown-container')) {
    activeDropdown.value = null;
  }
};

watch(isGlobalFilterEnabled, (val) => {
  localStorage.setItem(COMPARE_GLOBAL_FILTER_STATE_KEY, String(val));
  if (!val) activeDropdown.value = null;
});

watch(globalFilters, (val) => {
  localStorage.setItem(COMPARE_GLOBAL_FILTER_VALUES_KEY, JSON.stringify(val));
}, { deep: true });

const activeGlobalFilters = computed(() => {
  return isGlobalFilterEnabled.value ? globalFilters : undefined;
});

const getQueueText = () => {
  const len = globalFilters.queueId?.length || 0;
  if (len === 0) return '全部模式';
  if (len === 1) return QUEUE_TYPES[globalFilters.queueId![0] as keyof typeof QUEUE_TYPES] || '未知模式';
  return `已选 ${len} 项`;
};

const getPositionText = () => {
  const len = globalFilters.position?.length || 0;
  if (len === 0) return '全部分路';
  if (len === 1) return POSITION_TYPES[globalFilters.position![0] as keyof typeof POSITION_TYPES] || '未知分路';
  return `已选 ${len} 项`;
};

const getChampionText = () => {
  const len = globalFilters.championId?.length || 0;
  if (len === 0) return '全部英雄';
  if (len === 1) {
    const id = globalFilters.championId![0];
    return championList.value.find(c => c.id === id)?.name || '未知英雄';
  }
  return `已选 ${len} 项`;
};

const championList = computed<{ id: number; name: string }[]>(() =>
  gameDataService.getChampionList().map((c) => ({ id: c.id, name: c.name }))
);

const filteredChampions = computed(() => {
  const q = champSearch.value.trim().toLowerCase();
  if (!q) return championList.value;
  return championList.value.filter(c => c.name.toLowerCase().includes(q));
});

const compareContext = computed<PlayerContext[]>(() => {
  return userStore.comparePool.map(p => ({
    puuid: p.puuid,
    gameName: p.gameName,
  }));
});

const loadSavedCompareOrder = (): string[] => {
  try {
    const parsed = JSON.parse(localStorage.getItem('orianna_compare_plugin_order') || '[]');
    return Array.isArray(parsed) ? parsed : [];
  } catch {
    return [];
  }
};

const pluginOrder = ref<string[]>(loadSavedCompareOrder());
const gridRef = ref<HTMLElement | null>(null);
let sortableInstance: Sortable | null = null;

const sortedComparePlugins = computed(() => {
  const plugins = [...pluginStore.activePlugins.filter(p => p.layout?.mount?.includes('compare'))];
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
      localStorage.setItem('orianna_compare_plugin_order', JSON.stringify(newOrder));
    },
  });
};

watch(() => gridRef.value, (el) => {
  if (el) {
    nextTick(() => initSortable());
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

const syncComparePool = async () => {
  if (isSyncingAll.value || userStore.comparePool.length === 0) return;
  isSyncingAll.value = true;

  try {
    await Promise.all(
      userStore.comparePool.map(player => userStore.smartSync(true, player.puuid))
    );
  } catch (e) {
    console.error('[Compare] 批量同步错误:', e);
  } finally {
    isSyncingAll.value = false;
  }
};

onMounted(async () => {
  document.addEventListener('click', closeDropdownListener);

  void gameDataService.init();
  await dataProvider.ready;
  isDbReady.value = true;

  if (gridRef.value) initSortable();
});

onBeforeUnmount(() => {
  document.removeEventListener('click', closeDropdownListener);
  destroySortable();
});
</script>

<style scoped>
.fade-down-enter-active, .fade-down-leave-active {
  transition: opacity 0.16s ease, transform 0.16s ease;
}
.fade-down-enter-from, .fade-down-leave-to {
  opacity: 0;
  transform: translateY(-6px);
}
</style>
