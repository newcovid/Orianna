<!-- src/views/HubAuth.vue -->
<template>
  <div class="min-h-screen w-full lc-paper-blueprint text-lc-text p-4 sm:p-8 flex items-center justify-center relative overflow-hidden">
    <!-- Architectural Drafting Margin Frame (visible on sm+ viewports, zero blur) -->
    <div class="pointer-events-none hidden sm:block fixed inset-5 border-2 border-lc-ink-subtle rounded-lg z-0">
      <!-- Top-Left Corner Tick -->
      <svg class="absolute -top-0.5 -left-0.5 w-6 h-6 text-lc-ink" viewBox="0 0 24 24" fill="none">
        <path d="M1 23V1H23" stroke="currentColor" stroke-width="2.5" stroke-linecap="square" />
        <rect x="6" y="6" width="3" height="3" fill="currentColor" />
      </svg>
      <!-- Top-Right Corner Tick -->
      <svg class="absolute -top-0.5 -right-0.5 w-6 h-6 text-lc-ink" viewBox="0 0 24 24" fill="none">
        <path d="M23 23V1H1" stroke="currentColor" stroke-width="2.5" stroke-linecap="square" />
        <rect x="15" y="6" width="3" height="3" fill="currentColor" />
      </svg>
      <!-- Bottom-Left Corner Tick -->
      <svg class="absolute -bottom-0.5 -left-0.5 w-6 h-6 text-lc-ink" viewBox="0 0 24 24" fill="none">
        <path d="M1 1V23H23" stroke="currentColor" stroke-width="2.5" stroke-linecap="square" />
        <rect x="6" y="15" width="3" height="3" fill="currentColor" />
      </svg>
      <!-- Bottom-Right Corner Tick -->
      <svg class="absolute -bottom-0.5 -right-0.5 w-6 h-6 text-lc-ink" viewBox="0 0 24 24" fill="none">
        <path d="M23 1V23H1" stroke="currentColor" stroke-width="2.5" stroke-linecap="square" />
        <rect x="15" y="15" width="3" height="3" fill="currentColor" />
      </svg>

      <!-- Subtle Archival Corner Metadata -->
      <div class="absolute top-3 left-8 lc-kicker flex items-center gap-2">
        <span class="inline-block w-2 h-2 bg-lc-cobalt border border-lc-ink"></span>
        <span>ORIANNA ARCHIVE // PORTAL COVER</span>
      </div>
      <div class="absolute top-3 right-8 lc-kicker lc-tabular">
        PLATE 00 · GATEWAY
      </div>
      <div class="absolute bottom-3 left-8 lc-kicker">
        READ-ONLY ANALYTICS · ZERO LOCAL CREDENTIALS
      </div>
      <div class="absolute bottom-3 right-8 lc-kicker lc-tabular">
        {{ isDark ? 'NIGHT BLUEPRINT INK' : 'DAY ARCHIVAL PAPER' }}
      </div>
    </div>

    <!-- Main Cover-Page Auth Card -->
    <div class="w-full max-w-md ui-card lc-shadow-lg overflow-hidden relative z-10">
      <!-- Comic-Strip Plate Header -->
      <div class="lc-panel-header">
        <div class="flex items-center gap-2 min-w-0">
          <span class="w-2.5 h-2.5 rounded-xs bg-lc-cobalt border-[1.5px] border-lc-ink shrink-0"></span>
          <span class="lc-kicker text-lc-text truncate">PL.00 // HUB ACCESS</span>
        </div>
        <div class="flex items-center gap-2 shrink-0">
          <span
            class="lc-badge"
            :class="registrationMode === 'invite' ? 'lc-badge-ochre' : registrationMode === 'open' ? 'lc-badge-sage' : 'lc-badge-vermilion'"
          >
            {{ registrationMode === 'invite' ? '邀请制' : registrationMode === 'open' ? '开放注册' : '关闭注册' }}
          </span>
          <button
            type="button"
            @click="toggleTheme"
            class="ui-btn-icon w-7 h-7"
            :title="isDark ? '切换为浅色档案纸' : '切换为夜间制图墨板'"
          >
            <Sun v-if="isDark" class="w-3.5 h-3.5 text-lc-ochre" />
            <Moon v-else class="w-3.5 h-3.5 text-lc-cobalt" />
          </button>
        </div>
      </div>

      <!-- Card Body -->
      <div class="p-6 sm:p-8 flex flex-col">
        <!-- Cover Emblem & Editorial Masthead -->
        <div class="flex flex-col items-center text-center mb-6">
          <div class="w-full flex items-center justify-center gap-4 mb-4">
            <div class="h-0.5 flex-1 bg-lc-ink"></div>
            <div class="w-16 h-16 rounded-lg bg-lc-surface-alt border-2 border-lc-ink lc-shadow-sm flex items-center justify-center shrink-0">
              <img src="../assets/logo.svg" alt="Orianna" class="w-11 h-11" />
            </div>
            <div class="h-0.5 flex-1 bg-lc-ink"></div>
          </div>
          <span class="lc-kicker mb-1">CLOUD DOSSIER &amp; SQUAD HUB</span>
          <h1 class="text-2xl font-black tracking-tight text-lc-text">Orianna Hub</h1>
          <p class="text-xs text-lc-muted mt-1.5 leading-relaxed">
            英雄联盟全量对局分析 · 云端门户与车队数据中心
          </p>
        </div>

        <!-- Mode Switcher -->
        <div
          v-if="registrationMode !== 'closed'"
          class="grid grid-cols-2 gap-1.5 p-1.5 rounded-lg bg-lc-recessed border-2 border-lc-ink mb-6"
        >
          <button
            type="button"
            @click="mode = 'login'; errorMsg = ''"
            class="py-2 rounded-md text-xs font-extrabold transition-all cursor-pointer border-2"
            :class="mode === 'login'
              ? 'bg-lc-cobalt text-lc-cobalt-ink border-lc-ink lc-shadow-sm'
              : 'bg-transparent border-transparent text-lc-muted hover:text-lc-text'"
          >
            账号登录
          </button>
          <button
            type="button"
            @click="mode = 'register'; errorMsg = ''"
            class="py-2 rounded-md text-xs font-extrabold transition-all cursor-pointer border-2"
            :class="mode === 'register'
              ? 'bg-lc-cobalt text-lc-cobalt-ink border-lc-ink lc-shadow-sm'
              : 'bg-transparent border-transparent text-lc-muted hover:text-lc-text'"
          >
            {{ registrationMode === 'invite' ? '邀请码注册' : '新用户注册' }}
          </button>
        </div>

        <!-- Auth Form -->
        <form @submit.prevent="handleSubmit" class="flex flex-col gap-4">
          <div>
            <div class="flex items-center justify-between mb-1.5">
              <label class="text-xs font-extrabold text-lc-text">用户名</label>
              <span class="lc-kicker">USERNAME</span>
            </div>
            <input
              v-model.trim="username"
              type="text"
              required
              autocomplete="username"
              placeholder="请输入 3~32 位字母/数字/下划线"
              class="ui-input py-2.5"
            />
          </div>

          <div>
            <div class="flex items-center justify-between mb-1.5">
              <label class="text-xs font-extrabold text-lc-text">密码</label>
              <span class="lc-kicker">PASSWORD</span>
            </div>
            <input
              v-model="password"
              type="password"
              required
              :autocomplete="mode === 'login' ? 'current-password' : 'new-password'"
              placeholder="至少 8 位密码"
              class="ui-input py-2.5"
            />
          </div>

          <div v-if="mode === 'register' && registrationMode === 'invite'">
            <div class="flex items-center justify-between mb-1.5">
              <label class="text-xs font-extrabold text-lc-text">邀请码</label>
              <span class="lc-kicker text-lc-ochre">INVITE KEY</span>
            </div>
            <input
              v-model.trim="inviteCode"
              type="text"
              required
              placeholder="请输入实例管理员签发的邀请码"
              class="ui-input py-2.5 lc-tabular"
            />
          </div>

          <div
            v-if="errorMsg"
            class="flex items-start gap-2 text-xs font-bold text-lc-vermilion bg-lc-vermilion-soft border-2 border-lc-vermilion rounded-lg px-3.5 py-2.5"
          >
            <AlertCircle class="w-4 h-4 shrink-0 mt-0.5" />
            <span class="leading-relaxed">{{ errorMsg }}</span>
          </div>

          <button
            type="submit"
            :disabled="submitting"
            class="mt-1 w-full ui-btn ui-btn-primary py-2.5 text-sm font-black"
          >
            <Loader2 v-if="submitting" class="w-4 h-4 animate-spin" />
            <LogIn v-else-if="mode === 'login'" class="w-4 h-4" />
            <UserPlus v-else class="w-4 h-4" />
            <span>{{ mode === 'login' ? '登录门户' : '创建账号并进入' }}</span>
          </button>
        </form>
      </div>

      <!-- Archival Footer Bar -->
      <div class="px-6 py-3 bg-lc-surface-alt border-t-2 border-lc-ink flex items-center justify-between text-[11px] text-lc-muted">
        <span class="flex items-center gap-1.5 font-semibold">
          <ShieldCheck class="w-3.5 h-3.5 text-lc-sage shrink-0" />
          <span>注册策略：</span>
          <strong class="text-lc-text">
            {{ registrationMode === 'invite' ? '邀请制' : registrationMode === 'open' ? '开放注册' : '已关闭' }}
          </strong>
        </span>
        <button
          type="button"
          @click="toggleTheme"
          class="inline-flex items-center gap-1.5 font-bold text-lc-text hover:text-lc-cobalt transition-colors cursor-pointer"
        >
          <Sun v-if="isDark" class="w-3.5 h-3.5 text-lc-ochre" />
          <Moon v-else class="w-3.5 h-3.5 text-lc-cobalt" />
          <span>{{ isDark ? '浅色纸页' : '夜间墨板' }}</span>
        </button>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { ref, onMounted } from 'vue';
import { useRoute, useRouter } from 'vue-router';
import { AlertCircle, Loader2, LogIn, Moon, ShieldCheck, Sun, UserPlus } from 'lucide-vue-next';
import { getHubProvider } from '../core/providers';
import { useUserStore } from '../store/user';
import { usePluginStore } from '../store/plugins';

const route = useRoute();
const router = useRouter();
const userStore = useUserStore();
const pluginStore = usePluginStore();

const mode = ref<'login' | 'register'>('login');
const registrationMode = ref<'invite' | 'open' | 'closed'>('invite');
const username = ref('');
const password = ref('');
const inviteCode = ref('');
const submitting = ref(false);
const errorMsg = ref('');
const isDark = ref(document.documentElement.classList.contains('dark'));

const toggleTheme = () => {
  isDark.value = !isDark.value;
  document.documentElement.classList.toggle('dark', isDark.value);
  localStorage.setItem('orianna_theme', isDark.value ? 'dark' : 'light');
};

onMounted(async () => {
  const saved = localStorage.getItem('orianna_theme');
  if (saved === 'dark' || (!saved && window.matchMedia('(prefers-color-scheme: dark)').matches)) {
    isDark.value = true;
    document.documentElement.classList.add('dark');
  }

  const hub = getHubProvider();
  if (!hub) {
    router.replace('/');
    return;
  }
  try {
    const status = await hub.refreshAuthStatus();
    registrationMode.value = status.registrationMode;
    if (status.authenticated) {
      await userStore.initHubPortal();
      const target = typeof route.query.redirect === 'string' && route.query.redirect.startsWith('/')
        ? route.query.redirect
        : '/';
      router.replace(target);
    }
  } catch (err: any) {
    errorMsg.value = err?.message || '无法连接到 Orianna Hub 服务';
  }
});

const handleSubmit = async () => {
  const hub = getHubProvider();
  if (!hub) return;
  errorMsg.value = '';
  submitting.value = true;

  try {
    if (mode.value === 'login') {
      await hub.client.login(username.value, password.value);
    } else {
      await hub.client.register(username.value, password.value, inviteCode.value);
    }
    await hub.refreshAuthStatus();
    await userStore.initHubPortal();
    await pluginStore.syncFromCloud(hub.client).catch(() => {});

    const target = typeof route.query.redirect === 'string' && route.query.redirect.startsWith('/')
      ? route.query.redirect
      : '/';
    router.replace(target);
  } catch (err: any) {
    errorMsg.value = err?.message || '认证失败，请检查账号信息';
  } finally {
    submitting.value = false;
  }
};
</script>
