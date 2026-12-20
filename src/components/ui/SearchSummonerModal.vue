<!-- src/components/ui/SearchSummonerModal.vue -->
<template>
  <Teleport to="body">
    <Transition name="fade">
      <div
        v-if="show"
        class="fixed inset-0 z-100 flex items-center justify-center p-4 bg-black/45"
        @click.self="close"
      >
        <!-- 相对定位不裁切，确保区服下拉菜单可溢出边界 -->
        <div class="bg-lc-surface text-lc-text w-full max-w-2xl rounded-[6px] border border-lc-ink lc-shadow-float flex flex-col max-h-[85vh] relative">

          <!-- 顶栏 -->
          <div class="lc-panel-header rounded-t-[5px] px-5 py-3 shrink-0">
            <h3 class="font-bold text-sm text-lc-text flex items-center gap-2">
              <Search class="w-4 h-4 text-lc-cobalt" />
              <span>全服召唤师检索</span>
            </h3>

            <button
              type="button"
              @click="close"
              class="ui-btn-icon w-7 h-7 shrink-0"
              title="关闭 (Esc)"
            >
              <X class="w-4 h-4" />
            </button>
          </div>

          <!-- 搜索操作区 -->
          <div class="px-5 pt-4 pb-3 flex flex-col gap-2.5 relative z-30 shrink-0 border-b border-lc-ink-subtle bg-lc-surface">
            <div class="flex items-stretch gap-2 relative">
              <!-- 区服下拉框 -->
              <div class="relative w-36 shrink-0" v-if="isTencentRegion">
                <button
                  type="button"
                  @click="isDropdownOpen = !isDropdownOpen"
                  :disabled="searchProgress.isProcessing"
                  class="ui-select h-9 flex items-center justify-between px-3 text-xs font-medium disabled:opacity-50"
                >
                  <span class="truncate">{{ getServerName(sgpServerId) }}</span>
                  <ChevronDown class="w-3.5 h-3.5 text-lc-muted shrink-0" />
                </button>

                <div v-if="isDropdownOpen" class="fixed inset-0 z-40" @click="isDropdownOpen = false"></div>
                <div
                  v-if="isDropdownOpen"
                  class="absolute top-full left-0 mt-1 w-48 max-h-56 overflow-y-auto ui-scrollbar bg-lc-surface border border-lc-ink rounded-[4px] lc-shadow-float z-50 py-1"
                >
                  <button
                    v-for="srv in tencentServers"
                    :key="srv.value"
                    type="button"
                    @click="sgpServerId = srv.value; isDropdownOpen = false"
                    class="w-full text-left px-3 py-1.5 text-xs font-medium transition-colors truncate cursor-pointer"
                    :class="
                      sgpServerId === srv.value
                        ? 'bg-lc-cobalt text-lc-cobalt-ink'
                        : 'text-lc-text hover:bg-lc-recessed'
                    "
                  >
                    {{ srv.label }}
                  </button>
                </div>
              </div>

              <!-- 输入框 -->
              <div class="relative flex-1">
                <input
                  ref="inputRef"
                  v-model="inputText"
                  :disabled="searchProgress.isProcessing"
                  :placeholder="placeholderText"
                  @keyup.enter="handleSearch"
                  class="ui-input h-9 pr-8 text-sm"
                />
                <button
                  v-if="inputText && !searchProgress.isProcessing"
                  type="button"
                  @click="handleClearInput"
                  class="absolute right-2.5 top-1/2 -translate-y-1/2 text-lc-muted hover:text-lc-text cursor-pointer"
                >
                  <X class="w-3.5 h-3.5" />
                </button>
              </div>

              <!-- 搜索 / 取消按钮 -->
              <button
                v-if="searchProgress.isProcessing && searchType === 'fuzzy'"
                type="button"
                @click="handleCancel"
                class="ui-btn ui-btn-danger h-9 px-3.5 shrink-0 text-xs"
              >
                <X class="w-3.5 h-3.5" /> 取消
              </button>
              <button
                v-else
                type="button"
                @click="handleSearch"
                :disabled="!inputText || searchType === 'invalid' || searchProgress.isProcessing"
                class="ui-btn ui-btn-primary h-9 px-3.5 shrink-0 text-xs"
              >
                <Loader2 v-if="searchProgress.isProcessing" class="w-3.5 h-3.5 animate-spin" />
                <Search v-else class="w-3.5 h-3.5" />
                {{ searchProgress.isProcessing ? '搜索中' : '检索' }}
              </button>
            </div>

            <!-- 状态与进度提示 -->
            <div class="flex flex-col gap-1 min-h-4">
              <Transition name="slide-fade">
                <div v-if="searchType === 'fuzzy' && !searchProgress.isProcessing" class="text-xs font-medium text-lc-sage">
                  模糊检索模式已就绪
                </div>
              </Transition>
              <Transition name="slide-fade">
                <div v-if="searchType === 'exact' && !searchProgress.isProcessing" class="text-xs font-medium text-lc-sage">
                  精确 Riot ID 检索已就绪
                </div>
              </Transition>
              <Transition name="slide-fade">
                <div v-if="searchType === 'puuid' && !searchProgress.isProcessing" class="text-xs font-medium text-lc-cobalt">
                  PUUID 直连检索已就绪
                </div>
              </Transition>
              <Transition name="slide-fade">
                <div v-if="hasInvisibleChar && !searchProgress.isProcessing" class="text-xs font-medium text-lc-ochre">
                  输入包含不可见字符，检索时将自动剔除。
                </div>
              </Transition>
              <Transition name="slide-fade">
                <div v-if="inputText.length !== 0 && searchType === 'invalid' && !searchProgress.isProcessing" class="text-xs font-medium text-lc-vermilion">
                  输入格式无效，请输入「游戏名#标签」或 PUUID。
                </div>
              </Transition>

              <Transition name="slide-fade">
                <div v-if="searchProgress.isProcessing && searchProgress.type === 'fuzzy'" class="flex flex-col gap-1.5">
                  <div class="text-[11px] text-lc-cobalt flex justify-between font-semibold lc-tabular">
                    <span>正在验证全服命中库 ({{ searchProgress.finish }} / {{ searchProgress.total }})</span>
                    <span>{{ searchProgress.total === 0 ? 0 : Math.floor((searchProgress.finish / searchProgress.total) * 100) }}%</span>
                  </div>
                  <div class="w-full h-1.5 bg-lc-recessed border border-lc-ink-subtle rounded-[2px] overflow-hidden">
                    <div
                      class="h-full bg-lc-cobalt transition-all duration-200"
                      :style="{ width: `${searchProgress.total === 0 ? 0 : Math.floor((searchProgress.finish / searchProgress.total) * 100)}%` }"
                    ></div>
                  </div>
                </div>
              </Transition>
            </div>
          </div>

          <!-- 搜索结果与最近历史区 -->
          <div class="px-5 py-4 flex-1 overflow-y-auto ui-scrollbar relative z-10 rounded-b-[5px] flex flex-col gap-4 min-h-0 bg-lc-canvas/50">
            <!-- 无结果 -->
            <div
              v-if="isEmpty"
              class="flex flex-col items-center justify-center py-10 px-4 text-lc-muted border border-dashed border-lc-ink-subtle rounded-[4px] bg-lc-surface"
            >
              <UserX class="w-8 h-8 mb-2 text-lc-muted" />
              <p class="text-xs text-center" v-if="searchProgress.type === 'fuzzy'">
                在验证的 <span class="font-bold lc-tabular text-lc-text">{{ searchProgress.finish }}</span> 位玩家中，均未查询到战绩记录：
                <span class="font-semibold text-lc-vermilion">{{ searchText }}</span>
              </p>
              <p class="text-xs text-center" v-else>
                未能找到匹配的召唤师记录：
                <span class="font-semibold text-lc-vermilion">{{ searchText }}</span>
              </p>
            </div>

            <!-- 命中结果 -->
            <div v-if="searchResult.length > 0" class="flex flex-col gap-2">
              <div class="flex items-center justify-between">
                <span class="text-xs font-semibold text-lc-text-secondary">搜索结果</span>
                <span class="text-xs font-semibold lc-tabular text-lc-muted">{{ searchResult.length }} 条</span>
              </div>
              <div class="grid grid-cols-1 md:grid-cols-2 gap-2">
                <div
                  v-for="res in searchResult"
                  :key="res.puuid"
                  class="flex items-center p-2.5 rounded-[4px] bg-lc-surface border border-lc-ink-subtle hover:border-lc-ink hover:bg-lc-cobalt-soft/50 transition-colors cursor-pointer group"
                  @click="handleResultClick(res)"
                >
                  <img
                    :src="gameDataService.getProfileIcon(res.profileIconId)"
                    class="w-9 h-9 rounded-[4px] border border-lc-ink-subtle object-cover bg-lc-recessed shrink-0"
                  />
                  <div class="ml-3 flex-1 min-w-0">
                    <div class="flex items-center gap-1.5">
                      <span class="text-sm font-semibold text-lc-text truncate">{{ res.gameName }}</span>
                      <span class="lc-badge lc-badge-ochre lc-tabular text-[10px] py-0 px-1 shrink-0">
                        Lv.{{ res.summonerLevel }}
                      </span>
                    </div>
                    <div class="text-xs text-lc-muted lc-tabular truncate">#{{ res.tagLine }}</div>
                  </div>

                  <div class="flex items-center gap-1 ml-2 shrink-0">
                    <button
                      type="button"
                      @click.stop="userStore.toggleComparePlayer(res)"
                      class="w-7 h-7 rounded-[4px] border flex items-center justify-center transition-colors shrink-0 cursor-pointer"
                      :class="
                        userStore.isInComparePool(res.puuid)
                          ? 'border-lc-vermilion/40 bg-lc-vermilion-soft text-lc-vermilion hover:bg-lc-vermilion hover:text-lc-vermilion-ink'
                          : 'border-lc-ink-subtle bg-lc-surface-alt text-lc-text-secondary hover:border-lc-ink hover:text-lc-cobalt'
                      "
                      :title="userStore.isInComparePool(res.puuid) ? '移出对比池' : '加入对比池'"
                    >
                      <UserMinus v-if="userStore.isInComparePool(res.puuid)" class="w-3.5 h-3.5" />
                      <UserPlus v-else class="w-3.5 h-3.5" />
                    </button>
                    <button
                      type="button"
                      @click.stop="handleResultClick(res)"
                      class="w-7 h-7 rounded-[4px] border border-lc-ink-subtle bg-lc-surface-alt text-lc-text-secondary hover:border-lc-ink hover:text-lc-cobalt flex items-center justify-center transition-colors shrink-0 cursor-pointer"
                      title="设为当前观测对象"
                    >
                      <Eye class="w-3.5 h-3.5" />
                    </button>
                  </div>
                </div>
              </div>
            </div>

            <!-- 最近检索历史 -->
            <div v-if="filteredHistory.length > 0 && searchResult.length === 0 && !isEmpty" class="flex flex-col gap-2">
              <div class="flex items-center justify-between">
                <span class="text-xs font-semibold text-lc-text-secondary">最近检索</span>
                <button
                  type="button"
                  @click="clearHistory"
                  class="text-[11px] font-medium text-lc-muted hover:text-lc-vermilion transition-colors cursor-pointer"
                >
                  清空非置顶记录
                </button>
              </div>
              <div class="flex flex-wrap gap-2">
                <div
                  v-for="h in filteredHistory"
                  :key="h.puuid"
                  class="flex items-center gap-1.5 px-2.5 py-1.5 rounded-[4px] border transition-colors cursor-pointer group"
                  :class="
                    h.isPinned
                      ? 'bg-lc-ochre-soft border-lc-ochre/45'
                      : 'bg-lc-surface border-lc-ink-subtle hover:border-lc-ink'
                  "
                  @click="handleHistoryClick(h)"
                >
                  <span
                    v-if="isCrossServer(h.sgpServerId)"
                    class="lc-badge lc-badge-sage text-[10px] py-0 px-1"
                  >
                    {{ getServerName(h.sgpServerId || '') }}
                  </span>
                  <span class="text-xs font-semibold text-lc-text">{{ h.gameName }}</span>
                  <span class="text-[11px] text-lc-muted lc-tabular">#{{ h.tagLine }}</span>

                  <div class="flex items-center gap-0.5 ml-1">
                    <button
                      type="button"
                      @click.stop="togglePin(h)"
                      class="p-0.5 rounded hover:bg-lc-recessed transition-colors cursor-pointer"
                      :class="h.isPinned ? 'text-lc-ochre' : 'text-lc-muted hover:text-lc-text'"
                      :title="h.isPinned ? '取消置顶' : '置顶记录'"
                    >
                      <Pin class="w-3 h-3" />
                    </button>
                    <button
                      type="button"
                      @click.stop="removeHistory(h)"
                      class="p-0.5 rounded hover:bg-lc-vermilion-soft text-lc-muted hover:text-lc-vermilion transition-colors cursor-pointer"
                      title="删除记录"
                    >
                      <X class="w-3 h-3" />
                    </button>
                  </div>
                </div>
              </div>
            </div>
          </div>
        </div>
      </div>
    </Transition>
  </Teleport>
</template>

<script setup lang="ts">
import { ref, computed, watch, onMounted, onUnmounted, reactive, nextTick } from 'vue';
import { Search, X, Pin, Eye, UserPlus, UserMinus, Loader2, ChevronDown, UserX } from 'lucide-vue-next';
import { matchIngestor } from '../../core/ingestors';
import { gameDataService } from '../../core/services/game-data';
import { useUserStore, type AppPlayer } from '../../store/user';

const serverData = computed(() => matchIngestor.getServersConfig());

const show = defineModel<boolean>('show', { default: false });
const userStore = useUserStore();

const inputRef = ref<HTMLInputElement | null>(null);
const inputText = ref('');
const searchText = ref('');
const sgpServerId = ref('');
const isDropdownOpen = ref(false);

const localSgpServerId = computed(() => userStore.localPlayer?.sgpServerId || '');
const isTencentRegion = computed(() => localSgpServerId.value.startsWith('TENCENT'));

const tencentServers = computed(() => {
  if (!isTencentRegion.value) return [];
  const cfg = serverData.value;
  return (cfg.tencentServerMatchHistoryInteroperability || []).map((id) => ({
    label: (cfg.serverNames as any)['zh-CN']?.[id] || id,
    value: id,
  }));
});

const getServerName = (id: string) => (serverData.value.serverNames as any)['zh-CN']?.[id] || id;
const isCrossServer = (id?: string) => id && id !== localSgpServerId.value;

const placeholderTexts = ['输入 PUUID 或 游戏名#标签', '例如：春秋蝉#23760', '或者仅游戏名模糊搜索'];
const placeholderText = ref(placeholderTexts[0]);
let round = 0;
let placeholderInterval: ReturnType<typeof setInterval> | null = null;

const handleEscKey = (e: KeyboardEvent) => {
  if (e.key === 'Escape' && show.value) {
    close();
  }
};

onMounted(() => {
  placeholderInterval = setInterval(() => {
    round++;
    placeholderText.value = placeholderTexts[round % placeholderTexts.length];
  }, 4000);
  loadHistory();
  window.addEventListener('keydown', handleEscKey);
});

onUnmounted(() => {
  if (placeholderInterval) clearInterval(placeholderInterval);
  window.removeEventListener('keydown', handleEscKey);
});

const checkNameInput = (nameStr: string) => /^(?!\s+$)[^#]+(?:#[^#]+)?$/.test(nameStr);
const invisibleCharRegex = /[\u0000-\u001F\u007F-\u009F\u200B-\u200D\uFEFF\u2060-\u2069\u202A-\u202E\uFFF9-\uFFFB]/g;
const replaceInvisibleChar = (str: string) => str.replace(invisibleCharRegex, '');
const isPuuid = (str: string) =>
  /^[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12}$/.test(str.trim());

const hasInvisibleChar = computed(() => invisibleCharRegex.test(inputText.value));
const searchType = computed(() => {
  if (isPuuid(inputText.value)) return 'puuid';
  if (checkNameInput(inputText.value)) return inputText.value.includes('#') ? 'exact' : 'fuzzy';
  return 'invalid';
});

interface SearchResult extends AppPlayer {
  privacy: string;
}
const searchResult = ref<SearchResult[]>([]);
const isEmpty = ref(false);

const searchProgress = reactive({
  isProcessing: false,
  type: 'fuzzy' as 'fuzzy' | 'exact' | 'puuid',
  total: 0,
  finish: 0,
});

watch(
  () => show.value,
  (val) => {
    if (val) {
      inputText.value = '';
      searchText.value = '';
      searchResult.value = [];
      isEmpty.value = false;
      searchProgress.isProcessing = false;
      isDropdownOpen.value = false;
      sgpServerId.value = localSgpServerId.value || 'TENCENT_HN1';
      loadHistory();
      nextTick(() => inputRef.value?.focus());
    } else {
      searchProgress.isProcessing = false;
      isDropdownOpen.value = false;
    }
  }
);

const handleClearInput = () => {
  inputText.value = '';
  isEmpty.value = false;
  searchResult.value = [];
};
const handleCancel = () => {
  searchProgress.isProcessing = false;
};

const formatLcuSummoner = (data: any, serverId: string): SearchResult => ({
  puuid: data.puuid,
  gameName: data.gameName || data.displayName || data.name || '未知玩家',
  tagLine: data.tagLine || '',
  profileIconId: data.profileIconId || data.iconId || 1,
  sgpServerId: serverId,
  privacy: data.privacy || 'PUBLIC',
  summonerLevel: data.summonerLevel || data.level || 1,
  isLocal: false,
});

const handleSearch = async () => {
  if (searchType.value === 'invalid' || searchProgress.isProcessing) return;

  searchProgress.isProcessing = true;
  searchProgress.total = 0;
  searchProgress.finish = 0;
  isEmpty.value = false;
  searchResult.value = [];
  searchText.value =
    searchType.value === 'puuid' ? inputText.value.trim() : replaceInvisibleChar(inputText.value);
  searchProgress.type = searchType.value as any;

  try {
    if (searchType.value === 'puuid') {
      if (!isCrossServer(sgpServerId.value)) {
        const summoner = await matchIngestor.getSummonerByPuuid(searchText.value);
        if (summoner && summoner.puuid) searchResult.value.push(formatLcuSummoner(summoner, sgpServerId.value));
        else isEmpty.value = true;
      } else {
        const sgpList = await matchIngestor.getCrossServerSummoner(sgpServerId.value, searchText.value);
        if (!sgpList || sgpList.length === 0) {
          isEmpty.value = true;
          return;
        }

        const summoner = sgpList[0];
        let gn = summoner.name || summoner.gameName;
        let tl = summoner.tagLine;

        try {
          const rcNameset = await matchIngestor.lookupAccountNameset([searchText.value]);
          if (rcNameset && rcNameset.namesets && rcNameset.namesets.length > 0) {
            gn = rcNameset.namesets[0].gnt.gameName;
            tl = rcNameset.namesets[0].gnt.tagLine;
          }
        } catch (e) {}

        const formatted = formatLcuSummoner(summoner, sgpServerId.value);
        formatted.gameName = gn || formatted.gameName;
        formatted.tagLine = tl || formatted.tagLine;
        searchResult.value.push(formatted);
      }
    } else if (searchType.value === 'fuzzy') {
      const aliases = await matchIngestor.lookupAccountAlias(searchText.value.trim());
      if (!aliases || aliases.length === 0) {
        isEmpty.value = true;
        return;
      }

      searchProgress.total = aliases.length;
      let added = 0;

      for (const alias of aliases) {
        if (!searchProgress.isProcessing) break;
        try {
          if (!isCrossServer(sgpServerId.value)) {
            const summoner = await matchIngestor.getSummonerByPuuid(alias.puuid);
            if (summoner && summoner.puuid) {
              searchResult.value.push(formatLcuSummoner(summoner, sgpServerId.value));
              added++;
            }
          } else {
            const sgpList = await matchIngestor.getCrossServerSummoner(sgpServerId.value, alias.puuid);
            if (sgpList && sgpList.length > 0) {
              const formatted = formatLcuSummoner(sgpList[0], sgpServerId.value);
              formatted.gameName = alias.alias?.game_name || formatted.gameName;
              formatted.tagLine = alias.alias?.tag_line || formatted.tagLine;
              searchResult.value.push(formatted);
              added++;
            }
          }
        } catch (e) {
        } finally {
          searchProgress.finish++;
        }
      }
      if (added === 0) isEmpty.value = true;
    } else if (searchType.value === 'exact') {
      const [gameName, tagLine] = searchText.value.split('#');
      const aliases = await matchIngestor.lookupAccountAlias(gameName.trim(), tagLine.trim());

      if (!aliases || aliases.length === 0) {
        isEmpty.value = true;
        return;
      }
      const alias = aliases[0];

      if (!isCrossServer(sgpServerId.value)) {
        const summoner = await matchIngestor.getSummonerByPuuid(alias.puuid);
        if (summoner && summoner.puuid) searchResult.value.push(formatLcuSummoner(summoner, sgpServerId.value));
        else isEmpty.value = true;
      } else {
        const sgpList = await matchIngestor.getCrossServerSummoner(sgpServerId.value, alias.puuid);
        if (sgpList && sgpList.length > 0) {
          const formatted = formatLcuSummoner(sgpList[0], sgpServerId.value);
          formatted.gameName = alias.alias?.game_name || formatted.gameName;
          formatted.tagLine = alias.alias?.tag_line || formatted.tagLine;
          searchResult.value.push(formatted);
        } else {
          isEmpty.value = true;
        }
      }
    }
  } catch (error) {
    console.error('跨端查询链路崩溃:', error);
    isEmpty.value = true;
  } finally {
    searchProgress.isProcessing = false;
  }
};

interface SearchHistoryItem extends AppPlayer {
  isPinned: boolean;
  timestamp: number;
}
const historyList = ref<SearchHistoryItem[]>([]);

const loadHistory = () => {
  try {
    const data = localStorage.getItem('orianna_search_history');
    if (data) historyList.value = JSON.parse(data);
  } catch (e) {}
};
const saveHistory = () => {
  localStorage.setItem('orianna_search_history', JSON.stringify(historyList.value));
};

const filteredHistory = computed(() => {
  if (!isTencentRegion.value) return historyList.value.filter((h) => h.sgpServerId === sgpServerId.value);
  return historyList.value.filter(
    (h) => h.sgpServerId && tencentServers.value.some((t) => t.value === h.sgpServerId)
  );
});

const saveToHistory = (res: SearchResult) => {
  const existing = historyList.value.find((h) => h.puuid === res.puuid);
  if (existing) {
    existing.timestamp = Date.now();
    existing.gameName = res.gameName;
    existing.tagLine = res.tagLine;
    existing.profileIconId = res.profileIconId;
  } else {
    historyList.value.push({ ...res, isPinned: false, timestamp: Date.now() });
  }
  historyList.value.sort((a, b) =>
    a.isPinned === b.isPinned ? b.timestamp - a.timestamp : a.isPinned ? -1 : 1
  );
  saveHistory();
};

const handleResultClick = (res: SearchResult) => {
  saveToHistory(res);
  userStore.setViewPlayer(res);
  close();
};
const handleHistoryClick = (h: SearchHistoryItem) => {
  inputText.value = `${h.gameName}#${h.tagLine}`;
  sgpServerId.value = h.sgpServerId || localSgpServerId.value;
  handleSearch();
};
const togglePin = (h: SearchHistoryItem) => {
  h.isPinned = !h.isPinned;
  historyList.value.sort((a, b) =>
    a.isPinned === b.isPinned ? b.timestamp - a.timestamp : a.isPinned ? -1 : 1
  );
  saveHistory();
};
const removeHistory = (h: SearchHistoryItem) => {
  historyList.value = historyList.value.filter((item) => item.puuid !== h.puuid);
  saveHistory();
};
const clearHistory = () => {
  historyList.value = historyList.value.filter((h) => h.isPinned);
  saveHistory();
};
const close = () => {
  show.value = false;
};
</script>

<style scoped>
.fade-enter-active,
.fade-leave-active {
  transition: opacity 0.16s ease;
}
.fade-enter-from,
.fade-leave-to {
  opacity: 0;
}
.slide-fade-enter-active,
.slide-fade-leave-active {
  transition: all 0.2s ease;
}
.slide-fade-enter-from,
.slide-fade-leave-to {
  opacity: 0;
  transform: translateY(-4px);
}
</style>
