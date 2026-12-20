<!-- src/layout/MainLayout.vue -->
<template>
  <div class="h-screen w-full flex flex-col md:flex-row bg-lc-canvas text-lc-text overflow-hidden font-sans">

    <!-- 桌面端左侧细线导航栏 -->
    <aside class="hidden md:flex w-[72px] shrink-0 bg-lc-surface border-r border-lc-ink flex-col items-center py-5 z-20 relative">
      <!-- 顶部魔偶徽章 -->
      <button
        type="button"
        @click="backToLocalPlayer"
        class="w-11 h-11 flex items-center justify-center relative group cursor-pointer outline-none rounded-full focus-visible:ring-1 focus-visible:ring-lc-cobalt"
        title="Orianna — 回到我的大盘"
      >
        <img
          src="../assets/logo.svg"
          alt="Orianna Logo"
          class="w-10 h-10 transition-transform duration-300 ease-out group-hover:rotate-45"
        />
      </button>

      <div class="w-8 h-px bg-lc-ink-subtle my-4 shrink-0"></div>

      <!-- 主导航图标列 -->
      <nav class="flex-1 w-full flex flex-col items-center gap-2">
        <router-link
          v-for="item in navItems"
          :key="item.path"
          :to="item.path"
          class="w-10 h-10 rounded-[6px] flex items-center justify-center border transition-colors relative group outline-none focus-visible:ring-1 focus-visible:ring-lc-cobalt"
          :class="[
            isNavActive(item.path)
              ? 'bg-lc-cobalt text-lc-cobalt-ink border-lc-cobalt'
              : 'bg-transparent text-lc-muted border-transparent hover:bg-lc-recessed hover:text-lc-text'
          ]"
        >
          <component :is="item.icon" class="w-[19px] h-[19px]" :stroke-width="isNavActive(item.path) ? 2.2 : 1.85" />

          <!-- 轻量悬浮气泡 -->
          <div class="absolute left-13 bg-lc-surface text-lc-text border border-lc-ink lc-shadow-float px-2.5 py-1 rounded-[4px] opacity-0 group-hover:opacity-100 pointer-events-none transition-opacity whitespace-nowrap z-50 text-xs font-semibold">
            {{ item.name }}
          </div>
        </router-link>
      </nav>

      <!-- 底部玩家头像：点击回归自己 -->
      <div
        class="mt-auto relative group cursor-pointer outline-none focus-visible:ring-1 focus-visible:ring-lc-cobalt rounded-[6px]"
        tabindex="0"
        @click="backToLocalPlayer"
        @keyup.enter="backToLocalPlayer"
      >
        <div class="w-10 h-10 rounded-[6px] border border-lc-ink bg-lc-recessed overflow-hidden relative">
          <img
            v-if="userStore.localPlayer"
            :src="gameDataService.getProfileIcon(userStore.localPlayer.profileIconId)"
            class="w-full h-full object-cover"
            @error="(e) => ((e.target as HTMLImageElement).src = gameDataService.getProfileIcon(0))"
          />
          <div v-else class="w-full h-full bg-lc-surface-alt flex items-center justify-center">
            <Cloud v-if="userStore.isHubMode" class="w-4 h-4 text-lc-cobalt" />
            <UserX v-else class="w-4 h-4 text-lc-muted" />
          </div>
        </div>
        <!-- 轻量在线圆点 -->
        <span
          class="absolute -bottom-1 -right-1 w-3 h-3 rounded-full border-2 border-lc-surface"
          :class="isConnectedBadge ? 'bg-lc-sage' : 'bg-lc-muted'"
        ></span>

        <div class="absolute bottom-12 left-1/2 -translate-x-1/2 bg-lc-surface text-lc-text border border-lc-ink lc-shadow-float px-3 py-1.5 rounded-[4px] opacity-0 group-hover:opacity-100 pointer-events-none transition-opacity whitespace-nowrap z-50 flex flex-col items-center">
          <span class="text-xs font-semibold">{{ statusTooltipTitle }}</span>
          <span v-if="isConnectedBadge" class="text-[11px] text-lc-muted mt-0.5">点击回到我的大盘</span>
        </div>
      </div>
    </aside>

    <!-- 主工作区 -->
    <main class="flex-1 flex flex-col min-w-0 min-h-0 overflow-hidden relative">
      <!-- 顶部栏：1px 细线结构 + 纯净中文标题 + 轻量状态标签 -->
      <header class="h-14 shrink-0 border-b border-lc-ink bg-lc-surface flex items-center justify-between px-4 md:px-6 z-10">
        <div class="flex items-center gap-3 min-w-0">
          <img src="../assets/logo.svg" alt="Orianna" class="w-7 h-7 md:hidden shrink-0" />

          <h2 class="text-base font-bold tracking-tight text-lc-text truncate">
            {{ $route.meta.title }}
          </h2>

          <span
            v-if="userStore.isHubMode"
            class="hidden sm:inline-flex lc-badge lc-badge-sage shrink-0"
          >
            <Cloud class="w-3 h-3" /> 云端模式
          </span>
          <span
            v-else
            class="hidden md:inline-flex items-center gap-1.5 px-2 py-0.5 rounded-[4px] border text-[11px] font-medium shrink-0"
            :class="
              userStore.isLcuConnected
                ? 'bg-lc-sage-soft text-lc-sage border-lc-sage/35'
                : 'bg-lc-surface-alt text-lc-muted border-lc-ink-subtle'
            "
          >
            <span
              class="w-1.5 h-1.5 rounded-full shrink-0"
              :class="userStore.isLcuConnected ? 'bg-lc-sage' : 'bg-lc-muted'"
            ></span>
            {{ userStore.isLcuConnected ? '客户端已连接' : '等待客户端' }}
          </span>

          <span
            v-if="userStore.currentViewPlayer && !userStore.currentViewPlayer.isLocal"
            class="hidden sm:inline-flex lc-badge lc-badge-cobalt max-w-48 truncate"
          >
            观测 · {{ userStore.currentViewPlayer.gameName }}
          </span>
        </div>

        <div class="flex items-center gap-2 shrink-0">
          <button
            type="button"
            @click="handleGlobalSync"
            :disabled="(!userStore.isLcuConnected && !userStore.isHubMode) || userStore.isSyncing"
            class="ui-btn h-8 px-3 text-xs"
            :class="(userStore.isLcuConnected || userStore.isHubMode) ? 'ui-btn-primary' : ''"
          >
            <RefreshCw class="w-3.5 h-3.5" :class="{ 'animate-spin': userStore.isSyncing }" />
            <span class="hidden sm:inline">
              {{ userStore.isSyncing ? '同步中...' : (userStore.isHubMode ? '刷新云端' : '同步当前') }}
            </span>
          </button>

          <div class="hidden sm:block h-5 w-px bg-lc-ink-subtle mx-0.5"></div>

          <button
            type="button"
            @click="toggleTheme"
            class="ui-btn-icon w-8 h-8"
            :title="isDarkMode ? '切换至日间纸面模式' : '切换至夜间墨板模式'"
          >
            <Moon v-if="!isDarkMode" class="w-4 h-4" />
            <Sun v-else class="w-4 h-4 text-lc-ochre" />
          </button>

          <button
            v-if="userStore.isHubMode"
            type="button"
            @click="handleHubLogout"
            class="ui-btn-icon w-8 h-8 hover:bg-lc-vermilion-soft hover:text-lc-vermilion hover:border-lc-vermilion/40"
            title="退出登录"
          >
            <LogOut class="w-4 h-4" />
          </button>

          <button
            type="button"
            @click="isRightPanelOpen = !isRightPanelOpen"
            class="ui-btn-icon w-8 h-8 relative"
            :class="isRightPanelOpen ? 'bg-lc-cobalt-soft text-lc-cobalt border-lc-cobalt/40' : ''"
            title="多玩家调度器"
          >
            <Users class="w-4 h-4" />
            <span
              v-if="userStore.comparePool.length > 0"
              class="absolute -top-1.5 -right-1.5 min-w-4 h-4 px-1 bg-lc-vermilion text-lc-vermilion-ink rounded-[3px] text-[10px] font-bold lc-tabular flex items-center justify-center"
            >
              {{ userStore.comparePool.length }}
            </span>
          </button>
        </div>
      </header>

      <!-- 主画布：纯净温润纸面（无噪点点阵） -->
      <div class="flex-1 overflow-x-hidden overflow-y-auto p-4 md:px-7 md:py-6 custom-scrollbar bg-lc-canvas">
        <router-view v-slot="{ Component }">
          <transition name="fade" mode="out-in">
            <component :is="Component" />
          </transition>
        </router-view>
      </div>

      <!-- 移动端底部导航栏 -->
      <nav class="md:hidden h-14 shrink-0 bg-lc-surface border-t border-lc-ink flex items-center justify-around px-2 z-20">
        <router-link
          v-for="item in navItems"
          :key="item.path"
          :to="item.path"
          class="flex flex-col items-center justify-center gap-0.5 px-2.5 py-1 rounded-[4px] text-[10px] font-semibold transition-colors"
          :class="
            isNavActive(item.path)
              ? 'bg-lc-cobalt-soft text-lc-cobalt'
              : 'text-lc-muted'
          "
        >
          <component :is="item.icon" class="w-4 h-4" :stroke-width="isNavActive(item.path) ? 2.2 : 1.85" />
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

    <!-- 右侧：玩家调度器抽屉 -->
    <aside
      class="shrink-0 bg-lc-surface border-l border-lc-ink flex flex-col z-40 lg:z-20 transition-all duration-200 ease-out fixed lg:static right-0 top-0 bottom-0"
      :class="isRightPanelOpen ? 'w-72 translate-x-0' : 'w-0 translate-x-full lg:translate-x-0 border-l-0'"
    >
      <div class="w-72 h-full flex flex-col overflow-hidden">
        <!-- 对比池控制区 -->
        <div class="shrink-0 border-b border-lc-ink-subtle bg-lc-surface">
          <div class="px-4 py-3 border-b border-lc-ink-subtle bg-lc-surface-alt flex items-center justify-between">
            <h3 class="text-xs font-bold text-lc-text flex items-center gap-1.5">
              <Swords class="w-3.5 h-3.5 text-lc-cobalt" /> 多维对比池
            </h3>
            <div class="flex items-center gap-1.5">
              <span class="lc-badge lc-badge-cobalt lc-tabular py-0 px-1.5">
                {{ userStore.comparePool.length }}
              </span>
              <button
                type="button"
                @click="isRightPanelOpen = false"
                class="lg:hidden ui-btn-icon w-6 h-6"
              >
                <X class="w-3.5 h-3.5" />
              </button>
            </div>
          </div>

          <div class="p-2.5 flex flex-col gap-1 max-h-56 overflow-y-auto ui-scrollbar">
            <div
              v-for="p in userStore.comparePool"
              :key="p.puuid"
              @click="handleViewPlayer(p)"
              class="flex items-center gap-2.5 px-2.5 py-2 rounded-[4px] transition-colors group cursor-pointer relative shrink-0"
              :class="
                userStore.currentViewPlayer?.puuid === p.puuid
                  ? 'bg-lc-cobalt-soft border-l-2 border-l-lc-cobalt'
                  : 'hover:bg-lc-surface-alt'
              "
            >
              <img
                :src="gameDataService.getProfileIcon(p.profileIconId)"
                class="w-7 h-7 rounded-[4px] object-cover border border-lc-ink-subtle bg-lc-recessed shrink-0"
              />
              <div class="flex-1 min-w-0 flex flex-col justify-center">
                <div
                  class="text-xs font-semibold truncate"
                  :class="userStore.currentViewPlayer?.puuid === p.puuid ? 'text-lc-cobalt' : 'text-lc-text'"
                >
                  {{ p.gameName }}
                </div>
                <div class="text-[10px] text-lc-muted lc-tabular truncate">#{{ p.tagLine }}</div>
              </div>
              <button
                type="button"
                @click.stop="userStore.toggleComparePlayer(p)"
                class="w-6 h-6 flex items-center justify-center rounded-[4px] hover:bg-lc-vermilion-soft text-lc-muted hover:text-lc-vermilion opacity-100 md:opacity-0 md:group-hover:opacity-100 transition-all shrink-0 cursor-pointer"
                title="移出对比池"
              >
                <X class="w-3.5 h-3.5" />
              </button>
            </div>

            <div
              v-if="userStore.comparePool.length === 0"
              class="w-full py-4 px-3 text-center text-xs text-lc-muted border border-dashed border-lc-ink-subtle rounded-[4px] bg-lc-surface-alt/60 shrink-0"
            >
              尚未添加对比玩家，可从下方名单选取
            </div>
          </div>
        </div>

        <!-- 桌面端全服检索唤起按钮 -->
        <div v-if="!userStore.isHubMode" class="p-3 border-b border-lc-ink-subtle shrink-0 bg-lc-surface">
          <button
            type="button"
            @click="isSearchModalOpen = true"
            class="ui-btn w-full justify-between bg-lc-surface-alt hover:bg-lc-recessed border-lc-ink-subtle hover:border-lc-ink text-lc-text py-2 px-3"
          >
            <div class="flex items-center gap-2 text-xs font-semibold">
              <Search class="w-3.5 h-3.5 text-lc-cobalt" />
              <span>全服召唤师检索</span>
            </div>
            <kbd class="text-[10px] font-medium lc-tabular px-1.5 py-0.5 rounded-[3px] border border-lc-ink-subtle bg-lc-surface text-lc-muted">
              Ctrl+F
            </kbd>
          </button>
        </div>

        <!-- 好友 / 云端召唤师列表 -->
        <div class="flex-1 overflow-y-auto ui-scrollbar flex flex-col relative bg-lc-surface">
          <div class="sticky top-0 bg-lc-surface-alt z-10 px-4 pt-3 pb-3 border-b border-lc-ink-subtle">
            <div class="flex items-center justify-between mb-2">
              <span class="text-xs font-semibold text-lc-text-secondary">
                {{ userStore.isHubMode ? '云端已入库玩家' : '在线好友' }}
              </span>
              <span class="text-[11px] font-semibold lc-tabular text-lc-muted">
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

          <div class="divide-y divide-lc-ink-subtle/60 px-2 py-1.5">
            <div
              v-for="friend in filteredAndSortedFriends"
              :key="friend.puuid"
              class="flex items-center gap-2.5 px-2 py-2 rounded-[4px] hover:bg-lc-surface-alt transition-colors group relative cursor-pointer"
              @click="handleViewPlayer(friend)"
            >
              <div class="relative w-9 h-9 shrink-0">
                <img
                  :src="gameDataService.getProfileIcon(friend.profileIconId)"
                  class="w-full h-full rounded-[4px] object-cover border border-lc-ink-subtle bg-lc-recessed"
                />
                <div
                  class="absolute -bottom-0.5 -right-0.5 w-2.5 h-2.5 rounded-full border-[1.5px] border-lc-surface"
                  :class="{
                    'bg-lc-sage': friend.availability === 'chat',
                    'bg-lc-cobalt': friend.availability === 'dnd',
                    'bg-lc-vermilion': friend.availability === 'away',
                    'bg-lc-muted': friend.availability === 'offline' || friend.availability === 'mobile'
                  }"
                ></div>
              </div>

              <div class="flex-1 min-w-0">
                <div class="text-xs font-semibold text-lc-text truncate">{{ friend.gameName }}</div>
                <div class="text-[10px] text-lc-muted lc-tabular truncate">
                  #{{ friend.tagLine || friend.sgpServerId || 'HUB' }}
                </div>
              </div>

              <div class="absolute right-2 opacity-100 md:opacity-0 md:group-hover:opacity-100 transition-opacity flex items-center gap-1 bg-lc-surface p-0.5 rounded-[4px] border border-lc-ink lc-shadow-float z-10">
                <button
                  type="button"
                  @click.stop="handleViewPlayer(friend)"
                  class="w-6 h-6 flex items-center justify-center rounded-[3px] hover:bg-lc-cobalt-soft text-lc-text-secondary hover:text-lc-cobalt transition-colors cursor-pointer"
                  title="观测其单人面板"
                >
                  <Eye class="w-3.5 h-3.5" />
                </button>
                <button
                  type="button"
                  @click.stop="userStore.toggleComparePlayer(friend)"
                  class="w-6 h-6 flex items-center justify-center rounded-[3px] transition-colors cursor-pointer"
                  :class="
                    userStore.isInComparePool(friend.puuid)
                      ? 'bg-lc-vermilion-soft text-lc-vermilion hover:bg-lc-vermilion hover:text-lc-vermilion-ink'
                      : 'hover:bg-lc-cobalt-soft text-lc-text-secondary hover:text-lc-cobalt'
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
              class="text-center py-8 px-3 text-xs text-lc-muted"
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
import SearchSummonerModal from '../components/ui/SearchSummonerModal.vue';

const userStore = useUserStore();
const router = useRouter();
const route = useRoute();

const navItems = [
  { name: '数据总览', shortName: '总览', path: '/', icon: LayoutDashboard },
  { name: '生涯战绩', shortName: '战绩', path: '/history', icon: ScrollText },
  { name: '数据对比', shortName: '对比', path: '/compare', icon: GitCompare },
  { name: '创意工坊', shortName: '工坊', path: '/plugins', icon: Blocks },
  { name: '系统设置', shortName: '设置', path: '/settings', icon: Settings }
];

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
