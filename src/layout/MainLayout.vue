<!-- src/layout/MainLayout.vue -->
<template>
  <div class="h-screen w-full flex flex-col md:flex-row bg-lc-canvas text-lc-text overflow-hidden font-sans">

    <!-- 桌面端左侧欧漫分镜导航栏 -->
    <aside class="hidden md:flex w-20 shrink-0 bg-lc-surface border-r-2 border-lc-ink flex-col items-center py-5 z-20 relative">
      <!-- 顶部魔偶徽章 -->
      <button
        type="button"
        @click="backToLocalPlayer"
        class="w-12 h-12 flex items-center justify-center mb-4 relative group cursor-pointer outline-none rounded-full focus-visible:ring-2 focus-visible:ring-lc-cobalt"
        title="Orianna — 回到我的大盘"
      >
        <img
          src="../assets/logo.svg"
          alt="Orianna Logo"
          class="w-11 h-11 transition-transform duration-300 ease-out group-hover:rotate-45"
        />
      </button>

      <div class="w-10 h-[2px] bg-lc-ink-subtle mb-5 shrink-0"></div>

      <!-- 主导航板块 -->
      <nav class="flex-1 w-full flex flex-col items-center gap-3">
        <router-link
          v-for="item in navItems"
          :key="item.path"
          :to="item.path"
          class="w-12 h-12 rounded-lg flex items-center justify-center border-2 transition-all duration-150 relative group outline-none focus-visible:ring-2 focus-visible:ring-lc-cobalt"
          :class="[
            isNavActive(item.path)
              ? 'bg-lc-cobalt text-lc-cobalt-ink border-lc-ink lc-shadow-sm'
              : 'bg-transparent text-lc-muted border-transparent hover:bg-lc-recessed hover:text-lc-text hover:border-lc-ink'
          ]"
        >
          <component :is="item.icon" class="w-5 h-5" :stroke-width="isNavActive(item.path) ? 2.5 : 2.1" />

          <!-- 漫画标签悬浮提示 -->
          <div class="absolute left-15 bg-lc-surface text-lc-text border-2 border-lc-ink lc-shadow-sm px-2.5 py-1 rounded-md opacity-0 group-hover:opacity-100 pointer-events-none transition-opacity whitespace-nowrap z-50 flex items-center gap-2">
            <span class="text-[10px] font-black lc-tabular text-lc-cobalt">{{ item.plate }}</span>
            <span class="text-xs font-extrabold">{{ item.name }}</span>
          </div>
        </router-link>
      </nav>

      <!-- 底部玩家印章：点击回归自己 -->
      <div
        class="mt-auto relative group cursor-pointer outline-none focus-visible:ring-2 focus-visible:ring-lc-cobalt rounded-lg"
        tabindex="0"
        @click="backToLocalPlayer"
        @keyup.enter="backToLocalPlayer"
      >
        <div class="w-11 h-11 rounded-lg border-2 border-lc-ink bg-lc-recessed p-0.5 lc-shadow-sm transition-transform duration-150 group-hover:translate-x-[1px] group-hover:translate-y-[1px] relative">
          <img
            v-if="userStore.localPlayer"
            :src="gameDataService.getProfileIcon(userStore.localPlayer.profileIconId)"
            class="w-full h-full rounded-[5px] object-cover"
            @error="(e) => ((e.target as HTMLImageElement).src = gameDataService.getProfileIcon(0))"
          />
          <div v-else class="w-full h-full rounded-[5px] bg-lc-surface-alt flex items-center justify-center">
            <Cloud v-if="userStore.isHubMode" class="w-5 h-5 text-lc-cobalt" />
            <UserX v-else class="w-5 h-5 text-lc-muted" />
          </div>

          <!-- 右下角实色在线方点 -->
          <span
            class="absolute -bottom-1.5 -right-1.5 w-3.5 h-3.5 rounded-xs border-2 border-lc-ink"
            :class="isConnectedBadge ? 'bg-lc-sage' : 'bg-lc-muted'"
          ></span>
        </div>

        <div class="absolute bottom-13 left-1/2 -translate-x-1/2 bg-lc-surface text-lc-text border-2 border-lc-ink lc-shadow-sm px-3 py-1.5 rounded-md opacity-0 group-hover:opacity-100 pointer-events-none transition-opacity whitespace-nowrap z-50 flex flex-col items-center">
          <span class="text-xs font-extrabold">{{ statusTooltipTitle }}</span>
          <span v-if="isConnectedBadge" class="text-[10px] text-lc-muted font-semibold mt-0.5">点击回到我的大盘</span>
        </div>
      </div>
    </aside>

    <!-- 主工作区 -->
    <main class="flex-1 flex flex-col min-w-0 min-h-0 overflow-hidden relative">
      <!-- 顶栏：建筑图框式标题带（零毛玻璃、实线墨边） -->
      <header class="h-14 md:h-16 shrink-0 border-b-2 border-lc-ink bg-lc-surface flex items-center justify-between px-4 md:px-6 z-10">
        <div class="flex items-center gap-2.5 min-w-0">
          <img src="../assets/logo.svg" alt="Orianna" class="w-7 h-7 md:hidden shrink-0" />

          <!-- 图版编号印章 -->
          <span class="hidden sm:inline-flex items-center px-2 py-0.5 rounded-md border-[1.5px] border-lc-ink bg-lc-ochre text-lc-ochre-ink text-[10px] font-black lc-tabular tracking-wider shrink-0">
            {{ currentPlate.code }}
          </span>

          <div class="flex items-baseline gap-2.5 min-w-0">
            <h2 class="text-base md:text-lg font-black tracking-tight text-lc-text truncate">
              {{ $route.meta.title }}
            </h2>
            <span class="hidden xl:inline lc-kicker truncate">
              {{ currentPlate.subtitle }}
            </span>
          </div>

          <!-- 连接与模式印章 -->
          <span
            v-if="userStore.isHubMode"
            class="hidden sm:inline-flex lc-badge lc-badge-sage shrink-0"
          >
            <Cloud class="w-3 h-3" /> HUB
          </span>
          <span
            v-else
            class="hidden md:inline-flex lc-badge shrink-0"
            :class="userStore.isLcuConnected ? 'lc-badge-sage' : 'bg-lc-recessed text-lc-muted border-lc-ink-subtle'"
          >
            <span
              class="w-2 h-2 rounded-full border border-lc-ink shrink-0"
              :class="userStore.isLcuConnected ? 'bg-lc-sage' : 'bg-lc-muted'"
            ></span>
            {{ userStore.isLcuConnected ? 'LCU ONLINE' : 'LCU OFFLINE' }}
          </span>

          <!-- 当前观测非本地玩家标识 -->
          <span
            v-if="userStore.currentViewPlayer && !userStore.currentViewPlayer.isLocal"
            class="hidden sm:inline-flex lc-badge lc-badge-cobalt max-w-48 truncate"
          >
            观测: {{ userStore.currentViewPlayer.gameName }}
          </span>
        </div>

        <div class="flex items-center gap-2 md:gap-2.5 shrink-0">
          <button
            @click="handleGlobalSync"
            :disabled="(!userStore.isLcuConnected && !userStore.isHubMode) || userStore.isSyncing"
            class="ui-btn h-9 px-3 md:px-4 text-xs md:text-sm"
            :class="(userStore.isLcuConnected || userStore.isHubMode) ? 'ui-btn-primary' : ''"
          >
            <RefreshCw class="w-3.5 h-3.5 md:w-4 md:h-4" :class="{ 'animate-spin': userStore.isSyncing }" />
            <span class="hidden sm:inline">
              {{ userStore.isSyncing ? '同步中...' : (userStore.isHubMode ? '刷新云端' : '同步当前') }}
            </span>
          </button>

          <div class="hidden sm:block h-6 w-[2px] bg-lc-ink-subtle"></div>

          <button
            @click="toggleTheme"
            class="ui-btn-icon w-9 h-9"
            :title="isDarkMode ? '切换至浅色档案纸模式' : '切换至夜间蓝图墨板模式'"
          >
            <Moon v-if="!isDarkMode" class="w-4 h-4" />
            <Sun v-else class="w-4 h-4 text-lc-ochre" />
          </button>

          <button
            v-if="userStore.isHubMode"
            @click="handleHubLogout"
            class="ui-btn-icon w-9 h-9 hover:bg-lc-vermilion-soft hover:text-lc-vermilion hover:border-lc-vermilion"
            title="退出登录"
          >
            <LogOut class="w-4 h-4" />
          </button>

          <button
            @click="isRightPanelOpen = !isRightPanelOpen"
            class="ui-btn-icon w-9 h-9 relative"
            :class="isRightPanelOpen ? 'bg-lc-cobalt-soft text-lc-cobalt' : ''"
            title="多玩家调度器"
          >
            <Users class="w-4 h-4" />
            <span
              v-if="userStore.comparePool.length > 0"
              class="absolute -top-1.5 -right-1.5 min-w-4.5 h-4.5 px-1 bg-lc-vermilion text-lc-vermilion-ink border-[1.5px] border-lc-ink rounded-sm text-[10px] font-black lc-tabular flex items-center justify-center"
            >
              {{ userStore.comparePool.length }}
            </span>
          </button>
        </div>
      </header>

      <!-- 主画布容器：建筑制图点阵背景纸 -->
      <div class="flex-1 overflow-x-hidden overflow-y-auto p-3 md:px-6 md:py-5 custom-scrollbar lc-paper-grid">
        <router-view v-slot="{ Component }">
          <transition name="fade" mode="out-in">
            <component :is="Component" />
          </transition>
        </router-view>
      </div>

      <!-- 移动端底部实线导航栏 -->
      <nav class="md:hidden h-15 shrink-0 bg-lc-surface border-t-2 border-lc-ink flex items-center justify-around px-2 z-20">
        <router-link
          v-for="item in navItems"
          :key="item.path"
          :to="item.path"
          class="flex flex-col items-center justify-center gap-0.5 px-2.5 py-1 rounded-lg text-[10px] font-extrabold border-[1.5px] transition-colors"
          :class="
            isNavActive(item.path)
              ? 'bg-lc-cobalt text-lc-cobalt-ink border-lc-ink lc-shadow-sm'
              : 'text-lc-muted border-transparent'
          "
        >
          <component :is="item.icon" class="w-4 h-4" :stroke-width="isNavActive(item.path) ? 2.5 : 2" />
          <span>{{ item.shortName }}</span>
        </router-link>
      </nav>
    </main>

    <!-- 移动端右侧抽屉遮罩（纯色低透明度，无模糊） -->
    <div
      v-if="isRightPanelOpen"
      @click="isRightPanelOpen = false"
      class="fixed inset-0 bg-black/50 z-30 lg:hidden"
    ></div>

    <!-- 右侧：玩家调度器抽屉 (对比池、全服搜索 & 好友/云端玩家列表) -->
    <aside
      class="shrink-0 bg-lc-surface border-l-2 border-lc-ink flex flex-col z-40 lg:z-20 transition-all duration-200 ease-out fixed lg:static right-0 top-0 bottom-0"
      :class="isRightPanelOpen ? 'w-72 translate-x-0' : 'w-0 translate-x-full lg:translate-x-0 border-l-0'"
    >
      <div class="w-72 h-full flex flex-col overflow-hidden">
        <!-- 对比池核心控制区 -->
        <div class="shrink-0 border-b-2 border-lc-ink bg-lc-surface-alt">
          <div class="px-4 py-3 border-b-[1.5px] border-lc-ink-subtle flex items-center justify-between">
            <h3 class="text-xs font-black tracking-wider uppercase text-lc-text flex items-center gap-2">
              <Swords class="w-4 h-4 text-lc-cobalt" /> 多维对比池
            </h3>
            <div class="flex items-center gap-1.5">
              <span class="lc-badge lc-badge-solid-cobalt lc-tabular px-1.5 py-0">
                {{ userStore.comparePool.length }}
              </span>
              <button
                @click="isRightPanelOpen = false"
                class="lg:hidden ui-btn-icon w-6 h-6"
              >
                <X class="w-3.5 h-3.5" />
              </button>
            </div>
          </div>

          <div class="p-3 flex flex-col gap-2 max-h-60 overflow-y-auto ui-scrollbar">
            <div
              v-for="p in userStore.comparePool"
              :key="p.puuid"
              @click="handleViewPlayer(p)"
              class="flex items-center gap-2.5 p-2 rounded-lg border-2 transition-all group cursor-pointer relative overflow-hidden shrink-0"
              :class="
                userStore.currentViewPlayer?.puuid === p.puuid
                  ? 'border-lc-cobalt bg-lc-cobalt-soft lc-shadow-sm'
                  : 'border-lc-ink-subtle bg-lc-surface hover:border-lc-ink'
              "
            >
              <div
                v-if="userStore.currentViewPlayer?.puuid === p.puuid"
                class="absolute left-0 top-0 bottom-0 w-1.5 bg-lc-cobalt"
              ></div>
              <div class="relative w-8 h-8 shrink-0 ml-1">
                <img
                  :src="gameDataService.getProfileIcon(p.profileIconId)"
                  class="w-full h-full rounded-md object-cover border-[1.5px] border-lc-ink bg-lc-recessed"
                />
              </div>
              <div class="flex-1 min-w-0 flex flex-col justify-center">
                <div
                  class="text-xs font-extrabold truncate"
                  :class="userStore.currentViewPlayer?.puuid === p.puuid ? 'text-lc-cobalt' : 'text-lc-text'"
                >
                  {{ p.gameName }}
                </div>
                <div class="text-[10px] text-lc-muted lc-tabular truncate">#{{ p.tagLine }}</div>
              </div>
              <button
                @click.stop="userStore.toggleComparePlayer(p)"
                class="w-6 h-6 flex items-center justify-center rounded-md border-[1.5px] border-transparent hover:border-lc-vermilion hover:bg-lc-vermilion-soft text-lc-muted hover:text-lc-vermilion opacity-100 md:opacity-0 md:group-hover:opacity-100 transition-all shrink-0"
                title="移出对比池"
              >
                <X class="w-3.5 h-3.5" />
              </button>
            </div>

            <div
              v-if="userStore.comparePool.length === 0"
              class="w-full py-4 px-3 text-center text-xs font-semibold text-lc-muted border-2 border-dashed border-lc-ink-subtle rounded-lg bg-lc-recessed/60 shrink-0"
            >
              未选择对比玩家，请从下方名单添加。
            </div>
          </div>
        </div>

        <!-- 桌面端跨区全服搜索唤起按钮 -->
        <div v-if="!userStore.isHubMode" class="p-3.5 border-b-2 border-lc-ink shrink-0 bg-lc-surface">
          <button
            @click="isSearchModalOpen = true"
            class="ui-btn w-full justify-between bg-lc-cobalt-soft text-lc-cobalt hover:bg-lc-cobalt hover:text-lc-cobalt-ink py-2.5 px-3.5 group"
          >
            <div class="flex items-center gap-2 text-xs font-extrabold">
              <Search class="w-4 h-4" />
              <span>全服召唤师检索</span>
            </div>
            <kbd class="text-[10px] font-black lc-tabular px-1.5 py-0.5 rounded-sm border-[1.5px] border-lc-ink bg-lc-surface text-lc-text">
              CTRL+F
            </kbd>
          </button>
        </div>

        <!-- 好友 / 云端召唤师列表 -->
        <div class="flex-1 overflow-y-auto ui-scrollbar flex flex-col relative bg-lc-surface">
          <div class="sticky top-0 bg-lc-surface-alt z-10 px-4 pt-3 pb-3 border-b-2 border-lc-ink">
            <div class="flex items-center justify-between mb-2">
              <span class="lc-kicker">
                {{ userStore.isHubMode ? '云端已入库玩家' : '在线好友名单' }}
              </span>
              <span class="lc-badge lc-tabular py-0 px-1.5">
                {{ filteredAndSortedFriends.length }}
              </span>
            </div>
            <div class="relative">
              <Search class="absolute left-2.5 top-1/2 -translate-y-1/2 w-3.5 h-3.5 text-lc-muted pointer-events-none" />
              <input
                v-model="friendSearchQuery"
                :placeholder="userStore.isHubMode ? '搜索云端召唤师...' : '筛选好友...'"
                class="ui-input pl-8 pr-3 py-1.5 text-xs"
              />
            </div>
          </div>

          <div class="flex flex-col gap-1.5 p-3">
            <div
              v-for="friend in filteredAndSortedFriends"
              :key="friend.puuid"
              class="flex items-center gap-2.5 p-2 rounded-lg border-[1.5px] border-transparent hover:border-lc-ink hover:bg-lc-surface-alt transition-colors group relative cursor-pointer"
              @click="handleViewPlayer(friend)"
            >
              <div class="relative w-10 h-10 shrink-0">
                <img
                  :src="gameDataService.getProfileIcon(friend.profileIconId)"
                  class="w-full h-full rounded-lg object-cover border-[1.5px] border-lc-ink bg-lc-recessed"
                />
                <div
                  class="absolute -bottom-1 -right-1 w-3.5 h-3.5 rounded-xs border-2 border-lc-ink"
                  :class="{
                    'bg-lc-sage': friend.availability === 'chat',
                    'bg-lc-cobalt': friend.availability === 'dnd',
                    'bg-lc-vermilion': friend.availability === 'away',
                    'bg-lc-muted': friend.availability === 'offline' || friend.availability === 'mobile'
                  }"
                ></div>
              </div>

              <div class="flex-1 min-w-0">
                <div class="text-sm font-extrabold text-lc-text truncate">{{ friend.gameName }}</div>
                <div class="text-[10px] text-lc-muted lc-tabular truncate">
                  #{{ friend.tagLine || friend.sgpServerId || 'HUB' }}
                </div>
              </div>

              <div class="absolute right-2 opacity-100 md:opacity-0 md:group-hover:opacity-100 transition-opacity flex items-center gap-1 bg-lc-surface p-1 rounded-md border-2 border-lc-ink lc-shadow-sm z-10">
                <button
                  @click.stop="handleViewPlayer(friend)"
                  class="w-7 h-7 flex items-center justify-center rounded-sm hover:bg-lc-cobalt-soft text-lc-text hover:text-lc-cobalt transition-colors"
                  title="观测其单人面板"
                >
                  <Eye class="w-3.5 h-3.5" />
                </button>
                <button
                  @click.stop="userStore.toggleComparePlayer(friend)"
                  class="w-7 h-7 flex items-center justify-center rounded-sm transition-colors"
                  :class="
                    userStore.isInComparePool(friend.puuid)
                      ? 'bg-lc-vermilion-soft text-lc-vermilion hover:bg-lc-vermilion hover:text-lc-vermilion-ink'
                      : 'hover:bg-lc-cobalt-soft text-lc-text hover:text-lc-cobalt'
                  "
                  :title="userStore.isInComparePool(friend.puuid) ? '移出对比池' : '加入对比池'"
                >
                  <UserMinus v-if="userStore.isInComparePool(friend.puuid)" class="w-3.5 h-3.5" />
                  <UserPlus v-else class="w-3.5 h-3.5" />
                </button>
              </div>
            </div>

            <div
              v-if="filteredAndSortedFriends.length === 0"
              class="text-center py-8 px-3 text-xs font-semibold text-lc-muted border-2 border-dashed border-lc-ink-subtle rounded-lg bg-lc-recessed/50"
            >
              {{
                friendSearchQuery
                  ? '未搜索到匹配的玩家'
                  : userStore.isHubMode
                    ? '云端暂无已入库战绩，请先在桌面端配置同步'
                    : '暂无好友数据'
              }}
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
import { useRoute, useRouter } from 'vue-router';
import {
  LayoutDashboard, ScrollText, GitCompare, Blocks, Settings,
  RefreshCw, UserX, Users, Swords, UserPlus, UserMinus,
  Eye, X, Search, Sun, Moon, Cloud, LogOut
} from 'lucide-vue-next';
import { useUserStore, type AppPlayer } from '../store/user';
import { gameDataService } from '../core/services/game-data';
import { getRoutePlate } from '../assets/ligne-claire';
import SearchSummonerModal from '../components/ui/SearchSummonerModal.vue';

const userStore = useUserStore();
const router = useRouter();
const route = useRoute();

const navItems = [
  { name: '数据总览', shortName: '总览', plate: 'PL.01', path: '/', icon: LayoutDashboard },
  { name: '生涯战绩', shortName: '战绩', plate: 'PL.02', path: '/history', icon: ScrollText },
  { name: '数据对比', shortName: '对比', plate: 'PL.03', path: '/compare', icon: GitCompare },
  { name: '创意工坊', shortName: '工坊', plate: 'PL.04', path: '/plugins', icon: Blocks },
  { name: '系统设置', shortName: '设置', plate: 'PL.05', path: '/settings', icon: Settings }
];

const currentPlate = computed(() => getRoutePlate(route.path));

const isNavActive = (itemPath: string) => {
  if (itemPath === '/') return route.path === '/';
  return route.path === itemPath || route.path.startsWith(`${itemPath}/`);
};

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
  return list.filter(
    (f) =>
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
.fade-enter-active,
.fade-leave-active {
  transition: opacity 0.16s ease;
}
.fade-enter-from,
.fade-leave-to {
  opacity: 0;
}
</style>
