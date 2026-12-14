<!-- src/layout/MainLayout.vue -->
<template>
  <div class="h-screen w-full flex flex-col md:flex-row bg-gray-50 dark:bg-[#111111] text-gray-900 dark:text-gray-100 overflow-hidden font-sans transition-colors duration-300">

    <!-- 桌面端左侧极窄导航栏 -->
    <aside class="hidden md:flex w-20 shrink-0 bg-white dark:bg-[#1a1a1a] border-r border-gray-200 dark:border-gray-800 flex-col items-center py-6 z-20 shadow-sm relative transition-colors duration-300">
      <div class="w-12 h-12 flex items-center justify-center mb-8 relative group">
        <div class="absolute inset-0 bg-indigo-500/20 rounded-full blur-md opacity-0 group-hover:opacity-100 transition-opacity duration-500"></div>
        <img src="../assets/logo.svg" alt="Orianna Logo" class="w-11 h-11 relative z-10 group-hover:scale-110 group-hover:rotate-90 transition-all duration-700 ease-in-out" />
      </div>

      <nav class="flex-1 w-full flex flex-col items-center gap-4">
        <router-link
          v-for="item in navItems"
          :key="item.path"
          :to="item.path"
          class="w-12 h-12 rounded-2xl flex items-center justify-center transition-all duration-300 relative group outline-none focus-visible:ring-2 focus-visible:ring-indigo-500"
          :class="[$route.path === item.path ? 'bg-indigo-50 dark:bg-indigo-500/10 text-indigo-600 dark:text-indigo-400' : 'text-gray-400 hover:bg-gray-100 dark:hover:bg-white/5']"
        >
          <component :is="item.icon" class="w-6 h-6" :stroke-width="$route.path === item.path ? 2.5 : 2" />
          <div class="absolute left-14 bg-gray-900 dark:bg-white text-white dark:text-gray-900 text-xs font-bold px-3 py-1.5 rounded-lg opacity-0 group-hover:opacity-100 pointer-events-none transition-opacity whitespace-nowrap z-50">
            {{ item.name }}
          </div>
        </router-link>
      </nav>

      <!-- 底部玩家头像：点击回归自己 -->
      <div
        class="mt-auto relative group cursor-pointer outline-none focus-visible:ring-2 focus-visible:ring-indigo-500 rounded-full"
        tabindex="0"
        @click="backToLocalPlayer"
      >
        <div
          class="w-11 h-11 rounded-full p-0.5 transition-transform group-hover:scale-105"
          :class="isConnectedBadge ? 'bg-linear-to-tr from-green-400 to-emerald-600' : 'bg-gray-300 dark:bg-gray-700'"
        >
          <img
            v-if="userStore.localPlayer"
            :src="gameDataService.getProfileIcon(userStore.localPlayer.profileIconId)"
            class="w-full h-full rounded-full object-cover border-2 border-white dark:border-[#1a1a1a]"
            @error="(e) => (e.target as HTMLImageElement).src = gameDataService.getProfileIcon(0)"
          />
          <div v-else class="w-full h-full rounded-full border-2 border-white dark:border-[#1a1a1a] bg-gray-200 dark:bg-gray-800 flex items-center justify-center">
            <Cloud v-if="userStore.isHubMode" class="w-5 h-5 text-indigo-500" />
            <UserX v-else class="w-5 h-5 text-gray-400" />
          </div>
        </div>
        <div class="absolute bottom-12 left-1/2 -translate-x-1/2 bg-gray-900 dark:bg-white text-white dark:text-gray-900 text-xs font-bold px-3 py-1.5 rounded-lg opacity-0 group-hover:opacity-100 pointer-events-none transition-opacity whitespace-nowrap z-50 flex flex-col items-center">
          <span>{{ statusTooltipTitle }}</span>
          <span v-if="isConnectedBadge" class="text-[10px] text-gray-300 dark:text-gray-600 font-normal mt-0.5">点击回到我的大盘</span>
        </div>
      </div>
    </aside>

    <!-- 主工作区 -->
    <main class="flex-1 flex flex-col min-w-0 min-h-0 overflow-hidden relative">
      <header class="h-14 md:h-16 shrink-0 border-b border-gray-200 dark:border-gray-800/60 bg-white/70 dark:bg-[#111111]/70 backdrop-blur-md flex items-center justify-between px-4 md:px-6 z-10 transition-colors duration-300">
        <div class="flex items-center gap-2 min-w-0">
          <img src="../assets/logo.svg" alt="Orianna" class="w-7 h-7 md:hidden shrink-0" />
          <h2 class="text-base md:text-lg font-bold tracking-tight text-gray-800 dark:text-gray-100 flex items-center gap-2 truncate">
            <span class="truncate">{{ $route.meta.title }}</span>
            <span
              v-if="userStore.isHubMode"
              class="hidden sm:inline-flex items-center gap-1 px-2 py-0.5 text-[10px] font-bold rounded-md bg-emerald-50 text-emerald-600 dark:bg-emerald-500/15 dark:text-emerald-400 border border-emerald-200/70 dark:border-emerald-500/30"
            >
              <Cloud class="w-3 h-3" /> Hub
            </span>
            <span
              v-if="userStore.currentViewPlayer && !userStore.currentViewPlayer.isLocal"
              class="hidden sm:inline-block px-2 py-0.5 text-xs bg-indigo-100 text-indigo-600 dark:bg-indigo-900/30 dark:text-indigo-400 rounded-md border border-indigo-200 dark:border-indigo-800 truncate max-w-44"
            >
              正在观测: {{ userStore.currentViewPlayer.gameName }}
            </span>
          </h2>
        </div>

        <div class="flex items-center gap-2 md:gap-3 shrink-0">
          <button
            @click="handleGlobalSync"
            :disabled="(!userStore.isLcuConnected && !userStore.isHubMode) || userStore.isSyncing"
            class="flex items-center justify-center gap-1.5 md:gap-2 px-3 md:px-4 py-1.5 rounded-full text-xs md:text-sm font-medium transition-all"
            :class="[(userStore.isLcuConnected || userStore.isHubMode) ? 'bg-indigo-50 text-indigo-600 hover:bg-indigo-100 dark:bg-indigo-500/10 dark:text-indigo-400' : 'bg-gray-100 text-gray-400 dark:bg-white/5 dark:text-gray-600']"
          >
            <RefreshCw class="w-3.5 h-3.5 md:w-4 md:h-4" :class="{'animate-spin': userStore.isSyncing}" />
            <span class="hidden sm:inline">{{ userStore.isSyncing ? '同步中...' : (userStore.isHubMode ? '刷新云端' : '同步当前') }}</span>
          </button>

          <div class="hidden sm:block h-6 w-px bg-gray-200 dark:bg-gray-700"></div>

          <button
            @click="toggleTheme"
            class="w-9 h-9 flex items-center justify-center rounded-full bg-gray-100 hover:bg-gray-200 dark:bg-gray-800 dark:hover:bg-gray-700 transition-colors"
            title="切换主题颜色"
          >
            <Moon v-if="!isDarkMode" class="w-4 h-4 text-gray-600" />
            <Sun v-else class="w-4 h-4 text-gray-300" />
          </button>

          <button
            v-if="userStore.isHubMode"
            @click="handleHubLogout"
            class="w-9 h-9 flex items-center justify-center rounded-full bg-gray-100 hover:bg-red-50 hover:text-red-600 dark:bg-gray-800 dark:hover:bg-red-500/20 text-gray-600 dark:text-gray-300 transition-colors"
            title="退出登录"
          >
            <LogOut class="w-4 h-4" />
          </button>

          <button
            @click="isRightPanelOpen = !isRightPanelOpen"
            class="w-9 h-9 flex items-center justify-center rounded-full bg-gray-100 hover:bg-gray-200 dark:bg-gray-800 dark:hover:bg-gray-700 transition-colors relative"
            title="多玩家调度器"
          >
            <Users class="w-5 h-5 text-gray-600 dark:text-gray-300" />
            <span v-if="userStore.comparePool.length > 0" class="absolute -top-1 -right-1 w-4 h-4 bg-red-500 rounded-full border-2 border-white dark:border-[#111] text-[9px] font-bold text-white flex items-center justify-center">
              {{ userStore.comparePool.length }}
            </span>
          </button>
        </div>
      </header>

      <div class="flex-1 overflow-x-hidden overflow-y-auto p-3 md:px-6 md:py-4 custom-scrollbar bg-gray-50 dark:bg-[#141414] transition-colors duration-300">
        <router-view v-slot="{ Component }">
          <transition name="fade" mode="out-in">
            <component :is="Component" />
          </transition>
        </router-view>
      </div>

      <!-- 移动端底部导航栏 -->
      <nav class="md:hidden h-14 shrink-0 bg-white dark:bg-[#1a1a1a] border-t border-gray-200 dark:border-gray-800 flex items-center justify-around px-2 z-20">
        <router-link
          v-for="item in navItems"
          :key="item.path"
          :to="item.path"
          class="flex flex-col items-center justify-center gap-0.5 px-2 py-1 rounded-xl text-[10px] font-bold transition-colors"
          :class="$route.path === item.path ? 'text-indigo-600 dark:text-indigo-400' : 'text-gray-400'"
        >
          <component :is="item.icon" class="w-5 h-5" :stroke-width="$route.path === item.path ? 2.4 : 1.9" />
          <span>{{ item.shortName }}</span>
        </router-link>
      </nav>
    </main>

    <!-- 移动端右侧抽屉遮罩 -->
    <div
      v-if="isRightPanelOpen"
      @click="isRightPanelOpen = false"
      class="fixed inset-0 bg-black/40 z-30 lg:hidden"
    ></div>

    <!-- 右侧：玩家调度器 (对比池、全服搜索 & 好友/云端玩家列表) -->
    <aside
      class="shrink-0 bg-white dark:bg-[#1a1a1a] border-l border-gray-200 dark:border-gray-800 flex flex-col z-40 lg:z-20 transition-all duration-300 ease-[cubic-bezier(0.23,1,0.32,1)] fixed lg:static right-0 top-0 bottom-0"
      :class="isRightPanelOpen ? 'w-72 translate-x-0' : 'w-0 translate-x-full lg:translate-x-0 border-l-0'"
    >
      <div class="w-72 h-full flex flex-col overflow-hidden">
        <!-- 对比池核心控制区 -->
        <div class="p-4 border-b border-gray-100 dark:border-gray-800 shrink-0 bg-gray-50/50 dark:bg-white/5 transition-colors duration-300">
          <div class="flex items-center justify-between mb-2">
            <h3 class="text-sm font-bold text-gray-900 dark:text-white flex items-center gap-2">
              <Swords class="w-4 h-4 text-indigo-500" /> 多维对比池
            </h3>
            <div class="flex items-center gap-1.5">
              <span class="text-[10px] font-bold text-indigo-600 dark:text-indigo-400 bg-indigo-50 dark:bg-indigo-500/20 px-1.5 py-0.5 rounded-md">{{ userStore.comparePool.length }}</span>
              <button
                @click="isRightPanelOpen = false"
                class="lg:hidden w-6 h-6 flex items-center justify-center rounded-md text-gray-400 hover:bg-gray-200 dark:hover:bg-gray-800"
              >
                <X class="w-4 h-4" />
              </button>
            </div>
          </div>

          <div class="flex flex-col gap-1.5 max-h-64 overflow-y-auto ui-scrollbar pr-1 -mr-1 mt-1">
            <div
              v-for="p in userStore.comparePool"
              :key="p.puuid"
              @click="handleViewPlayer(p)"
              class="flex items-center gap-2.5 p-2 rounded-xl bg-white dark:bg-[#222] border hover:border-indigo-300 dark:hover:border-indigo-500/50 transition-all group cursor-pointer shadow-sm relative overflow-hidden shrink-0"
              :class="userStore.currentViewPlayer?.puuid === p.puuid ? 'border-indigo-300 dark:border-indigo-500/50 bg-indigo-50/30 dark:bg-indigo-500/10' : 'border-gray-100 dark:border-gray-800'"
            >
              <div v-if="userStore.currentViewPlayer?.puuid === p.puuid" class="absolute left-0 top-0 bottom-0 w-1 bg-indigo-500"></div>
              <div class="relative w-8 h-8 shrink-0 ml-1">
                <img :src="gameDataService.getProfileIcon(p.profileIconId)" class="w-full h-full rounded-lg object-cover ring-1 ring-black/5 dark:ring-white/10" />
              </div>
              <div class="flex-1 min-w-0 flex flex-col justify-center">
                <div class="text-xs font-bold text-gray-900 dark:text-gray-100 truncate" :class="{'text-indigo-600 dark:text-indigo-400': userStore.currentViewPlayer?.puuid === p.puuid}">{{ p.gameName }}</div>
                <div class="text-[9px] text-gray-500 truncate">#{{ p.tagLine }}</div>
              </div>
              <button
                @click.stop="userStore.toggleComparePlayer(p)"
                class="w-6 h-6 flex items-center justify-center rounded-md text-gray-400 hover:bg-red-50 hover:text-red-600 dark:hover:bg-red-500/20 opacity-100 md:opacity-0 md:group-hover:opacity-100 transition-all shrink-0"
                title="移出对比池"
              >
                <X class="w-3.5 h-3.5" />
              </button>
            </div>

            <div v-if="userStore.comparePool.length === 0" class="w-full py-4 text-center text-xs text-gray-400 border border-dashed border-gray-300 dark:border-gray-700 rounded-xl bg-white/50 dark:bg-black/20 shrink-0">
              未选择玩家。请从下方添加。
            </div>
          </div>
        </div>

        <!-- 桌面端跨区全服搜索唤起按钮 -->
        <div v-if="!userStore.isHubMode" class="p-4 border-b border-gray-100 dark:border-gray-800 shrink-0">
          <button
            @click="isSearchModalOpen = true"
            class="w-full flex items-center justify-between bg-indigo-50 hover:bg-indigo-100 dark:bg-indigo-500/10 dark:hover:bg-indigo-500/20 text-indigo-600 dark:text-indigo-400 border border-indigo-200/50 dark:border-indigo-500/20 rounded-xl px-4 py-3 text-sm font-bold transition-all group"
          >
            <div class="flex items-center gap-2">
              <Search class="w-4 h-4" />
              <span>全服召唤师检索</span>
            </div>
            <div class="text-[10px] px-2 py-0.5 rounded-md bg-white dark:bg-black/20 group-hover:scale-105 transition-transform text-indigo-500 dark:text-indigo-400">
              Ctrl+F
            </div>
          </button>
        </div>

        <!-- 好友 / 云端召唤师列表 -->
        <div class="flex-1 overflow-y-auto ui-scrollbar flex flex-col relative transition-colors duration-300">
          <div class="sticky top-0 bg-white dark:bg-[#1a1a1a] z-10 px-4 pt-3 pb-2 border-b border-gray-100 dark:border-gray-800 transition-colors duration-300">
            <div class="flex items-center justify-between mb-2">
              <span class="text-xs font-bold text-gray-400">{{ userStore.isHubMode ? '云端已入库玩家' : '在线好友' }}</span>
              <span class="text-[10px] text-gray-400 bg-gray-100 dark:bg-gray-800 px-1.5 py-0.5 rounded transition-colors">{{ filteredAndSortedFriends.length }}</span>
            </div>
            <div class="relative">
              <Search class="absolute left-2.5 top-1/2 -translate-y-1/2 w-3.5 h-3.5 text-gray-400" />
              <input
                v-model="friendSearchQuery"
                :placeholder="userStore.isHubMode ? '搜索云端召唤师...' : '搜索好友...'"
                class="w-full bg-gray-50 dark:bg-white/5 border border-transparent focus:border-indigo-500/30 rounded-lg pl-8 pr-3 py-1.5 text-xs text-gray-900 dark:text-gray-100 outline-none transition-all"
              />
            </div>
          </div>

          <div class="flex flex-col gap-1 p-3">
            <div
              v-for="friend in filteredAndSortedFriends"
              :key="friend.puuid"
              class="flex items-center gap-3 p-2 rounded-xl hover:bg-gray-100 dark:hover:bg-white/5 transition-colors group relative cursor-pointer"
              @click="handleViewPlayer(friend)"
            >
              <div class="relative w-10 h-10 shrink-0">
                <img :src="gameDataService.getProfileIcon(friend.profileIconId)" class="w-full h-full rounded-xl object-cover" />
                <div
                  class="absolute -bottom-1 -right-1 w-3.5 h-3.5 rounded-full border-2 border-white dark:border-[#1a1a1a]"
                  :class="{
                    'bg-green-500': friend.availability === 'chat',
                    'bg-blue-500': friend.availability === 'dnd',
                    'bg-red-500': friend.availability === 'away',
                    'bg-gray-400': friend.availability === 'offline' || friend.availability === 'mobile'
                  }"
                ></div>
              </div>

              <div class="flex-1 min-w-0">
                <div class="text-sm font-bold text-gray-900 dark:text-gray-100 truncate">{{ friend.gameName }}</div>
                <div class="text-[10px] text-gray-500 truncate">#{{ friend.tagLine || friend.sgpServerId || 'HUB' }}</div>
              </div>

              <div class="absolute right-2 opacity-100 md:opacity-0 md:group-hover:opacity-100 transition-opacity flex items-center gap-1 bg-white dark:bg-[#222] p-1 rounded-lg shadow-md border border-gray-200 dark:border-gray-700 z-10">
                <button
                  @click.stop="handleViewPlayer(friend)"
                  class="w-7 h-7 flex items-center justify-center rounded-md hover:bg-indigo-50 text-gray-500 hover:text-indigo-600 dark:hover:bg-indigo-500/20 transition-colors"
                  title="观测其单人面板"
                >
                  <Eye class="w-4 h-4" />
                </button>
                <button
                  @click.stop="userStore.toggleComparePlayer(friend)"
                  class="w-7 h-7 flex items-center justify-center rounded-md transition-colors"
                  :class="userStore.isInComparePool(friend.puuid) ? 'bg-red-50 text-red-600 dark:bg-red-500/20 hover:bg-red-100' : 'hover:bg-indigo-50 text-gray-500 hover:text-indigo-600 dark:hover:bg-indigo-500/20'"
                  :title="userStore.isInComparePool(friend.puuid) ? '移出对比池' : '加入对比池'"
                >
                  <UserMinus v-if="userStore.isInComparePool(friend.puuid)" class="w-4 h-4" />
                  <UserPlus v-else class="w-4 h-4" />
                </button>
              </div>
            </div>

            <div v-if="filteredAndSortedFriends.length === 0" class="text-center py-8 text-sm text-gray-400">
              {{ friendSearchQuery ? '未搜索到匹配的玩家' : (userStore.isHubMode ? '云端暂无已入库战绩，请先在桌面端配置同步' : '暂无好友数据') }}
            </div>
          </div>
        </div>
      </div>
    </aside>

    <SearchSummonerModal v-if="!userStore.isHubMode" v-model:show="isSearchModalOpen" />
  </div>
</template>

<script setup lang="ts">
import { ref, computed, onMounted, onUnmounted } from 'vue';
import { useRouter } from 'vue-router';
import {
  LayoutDashboard, ScrollText, GitCompare, Blocks, Settings,
  RefreshCw, UserX, Users, Swords, UserPlus, UserMinus,
  Eye, X, Search, Sun, Moon, Cloud, LogOut
} from 'lucide-vue-next';
import { useUserStore, type AppPlayer } from '../store/user';
import { gameDataService } from '../core/services/game-data';
import SearchSummonerModal from '../components/ui/SearchSummonerModal.vue';

const userStore = useUserStore();
const router = useRouter();

const navItems = [
  { name: '数据总览', shortName: '总览', path: '/', icon: LayoutDashboard },
  { name: '生涯战绩', shortName: '战绩', path: '/history', icon: ScrollText },
  { name: '数据对比', shortName: '对比', path: '/compare', icon: GitCompare },
  { name: '创意工坊', shortName: '工坊', path: '/plugins', icon: Blocks },
  { name: '系统设置', shortName: '设置', path: '/settings', icon: Settings }
];

const isRightPanelOpen = ref(typeof window !== 'undefined' ? window.innerWidth >= 1024 : true);
const isSearchModalOpen = ref(false);
let friendsRefreshTimer: ReturnType<typeof setInterval> | null = null;

const friendSearchQuery = ref('');
const isDarkMode = ref(false);

const isConnectedBadge = computed(() =>
  userStore.isHubMode ? Boolean(userStore.hubUser) : userStore.isLcuConnected
);

const statusTooltipTitle = computed(() => {
  if (userStore.isHubMode) {
    return userStore.hubUser ? `Hub: ${userStore.hubUser.username}` : 'Hub 未登录';
  }
  return userStore.isLcuConnected ? (userStore.localPlayer?.gameName || '已连接客户端') : '未连接客户端';
});

const initTheme = () => {
  const saved = localStorage.getItem('orianna_theme');
  if (saved === 'dark' || (!saved && window.matchMedia('(prefers-color-scheme: dark)').matches)) {
    isDarkMode.value = true;
    document.documentElement.classList.add('dark');
  } else {
    isDarkMode.value = false;
    document.documentElement.classList.remove('dark');
  }
};

const toggleTheme = () => {
  isDarkMode.value = !isDarkMode.value;
  document.documentElement.classList.toggle('dark', isDarkMode.value);
  localStorage.setItem('orianna_theme', isDarkMode.value ? 'dark' : 'light');
};

const filteredAndSortedFriends = computed(() => {
  const list = userStore.friendsList;
  if (!friendSearchQuery.value) return list;
  const lowerQ = friendSearchQuery.value.toLowerCase();
  return list.filter(f =>
    f.gameName.toLowerCase().includes(lowerQ) ||
    f.tagLine.toLowerCase().includes(lowerQ)
  );
});

const handleKeyDown = (e: KeyboardEvent) => {
  if (!userStore.isHubMode && (e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'f') {
    e.preventDefault();
    isSearchModalOpen.value = true;
  }
};

onMounted(() => {
  initTheme();
  friendsRefreshTimer = setInterval(() => {
    if (!userStore.isHubMode && userStore.isLcuConnected) userStore.fetchFriends();
  }, 30000);
  window.addEventListener('keydown', handleKeyDown);
});

onUnmounted(() => {
  window.removeEventListener('keydown', handleKeyDown);
  if (friendsRefreshTimer) clearInterval(friendsRefreshTimer);
});

const handleGlobalSync = async () => {
  if (userStore.isHubMode) {
    await userStore.refreshHubPlayers();
    return;
  }
  if (!userStore.currentViewPlayer) return;
  await userStore.smartSync(true);
};

const handleViewPlayer = (friend: AppPlayer) => {
  userStore.setViewPlayer(friend);
  if (typeof window !== 'undefined' && window.innerWidth < 1024) {
    isRightPanelOpen.value = false;
  }
  if (router.currentRoute.value.path !== '/') router.push('/');
};

const backToLocalPlayer = () => {
  if (userStore.localPlayer) {
    userStore.setViewPlayer(userStore.localPlayer);
    if (router.currentRoute.value.path !== '/') router.push('/');
  }
};

const handleHubLogout = async () => {
  await userStore.logoutHub();
  router.replace('/login');
};
</script>

<style scoped>
.fade-enter-active, .fade-leave-active { transition: opacity 0.2s ease; }
.fade-enter-from, .fade-leave-to { opacity: 0; }
</style>
