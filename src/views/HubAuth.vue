<!-- src/views/HubAuth.vue -->
<template>
  <div class="min-h-screen w-full lc-paper-blueprint text-lc-text p-4 sm:p-8 flex items-center justify-center relative overflow-hidden">
    <!-- Refined Architectural Paper Margin Frame (1px hairline + delicate corner registration marks) -->
    <div class="pointer-events-none hidden sm:block fixed inset-6 border border-lc-ink-subtle rounded-[6px] z-0">
      <svg class="absolute -top-px -left-px w-4 h-4 text-lc-ink" viewBox="0 0 16 16" fill="none">
        <path d="M1 15V1H15" stroke="currentColor" stroke-width="1.25" stroke-linecap="square" />
      </svg>
      <svg class="absolute -top-px -right-px w-4 h-4 text-lc-ink" viewBox="0 0 16 16" fill="none">
        <path d="M15 15V1H1" stroke="currentColor" stroke-width="1.25" stroke-linecap="square" />
      </svg>
      <svg class="absolute -bottom-px -left-px w-4 h-4 text-lc-ink" viewBox="0 0 16 16" fill="none">
        <path d="M1 1V15H15" stroke="currentColor" stroke-width="1.25" stroke-linecap="square" />
      </svg>
      <svg class="absolute -bottom-px -right-px w-4 h-4 text-lc-ink" viewBox="0 0 16 16" fill="none">
        <path d="M15 1V15H1" stroke="currentColor" stroke-width="1.25" stroke-linecap="square" />
      </svg>
    </div>

    <!-- Main Cover-Page Auth Card -->
    <div class="w-full max-w-[404px] ui-card overflow-hidden relative z-10">
      <!-- Top Calm Status Strip -->
      <div class="lc-panel-header">
        <div class="flex items-center gap-2 min-w-0">
          <span class="w-1.5 h-1.5 rounded-full bg-lc-cobalt shrink-0"></span>
          <span class="text-xs font-semibold text-lc-text-secondary truncate">云端门户登录</span>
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
            :title="isDark ? '切换为浅色纸面' : '切换为夜间墨板'"
          >
            <Sun v-if="isDark" class="w-3.5 h-3.5 text-lc-ochre" />
            <Moon v-else class="w-3.5 h-3.5 text-lc-cobalt" />
          </button>
        </div>
      </div>

      <!-- Card Body -->
      <div class="p-6 sm:p-7 flex flex-col">
        <!-- Editorial Masthead -->
        <div class="flex flex-col items-center text-center mb-6">
          <div class="w-full flex items-center justify-center gap-4 mb-3.5">
            <div class="h-px flex-1 bg-lc-ink-subtle"></div>
            <img src="../assets/logo.svg" alt="Orianna" class="w-12 h-12 shrink-0" />
            <div class="h-px flex-1 bg-lc-ink-subtle"></div>
          </div>
          <h1 class="text-xl font-bold tracking-tight text-lc-text">Orianna Hub</h1>
          <p class="text-xs text-lc-muted mt-1 leading-relaxed">
            英雄联盟全量对局分析 · 云端门户与车队数据中心
          </p>
        </div>

        <!-- Mode Switcher -->
        <div
          v-if="registrationMode !== 'closed'"
          class="grid grid-cols-2 gap-1 p-1 rounded-[4px] bg-lc-surface-alt border border-lc-ink-subtle mb-5"
        >
          <button
            type="button"
            @click="mode = 'login'; errorMsg = ''"
            class="py-1.5 rounded-[3px] text-xs font-semibold transition-colors cursor-pointer"
            :class="mode === 'login'
              ? 'bg-lc-cobalt text-lc-cobalt-ink'
              : 'bg-transparent text-lc-muted hover:text-lc-text'"
          >
            账号登录
          </button>
          <button
            type="button"
            @click="mode = 'register'; errorMsg = ''"
            class="py-1.5 rounded-[3px] text-xs font-semibold transition-colors cursor-pointer"
            :class="mode === 'register'
              ? 'bg-lc-cobalt text-lc-cobalt-ink'
              : 'bg-transparent text-lc-muted hover:text-lc-text'"
          >
            {{ registrationMode === 'invite' ? '邀请码注册' : '新用户注册' }}
          </button>
        </div>

        <!-- Auth Form -->
        <form @submit.prevent="handleSubmit" class="flex flex-col gap-4">
          <div>
            <label class="block text-xs font-semibold text-lc-text-secondary mb-1.5">用户名</label>
            <input
              v-model.trim="username"
              type="text"
              required
              autocomplete="username"
              placeholder="请输入 3~32 位字母/数字/下划线"
              class="ui-input py-2"
            />
          </div>

          <div>
            <label class="block text-xs font-semibold text-lc-text-secondary mb-1.5">密码</label>
            <input
              v-model="password"
              type="password"
              required
              :autocomplete="mode === 'login' ? 'current-password' : 'new-password'"
              placeholder="至少 8 位密码"
              class="ui-input py-2"
            />
          </div>

          <div v-if="mode === 'register' && registrationMode === 'invite'">
            <label class="block text-xs font-semibold text-lc-text-secondary mb-1.5">邀请码</label>
            <input
              v-model.trim="inviteCode"
              type="text"
              required
              placeholder="请输入实例管理员签发的邀请码"
              class="ui-input py-2 lc-tabular"
            />
          </div>

          <div
            v-if="errorMsg"
            class="flex items-start gap-2 text-xs font-medium text-lc-vermilion bg-lc-vermilion-soft border border-lc-vermilion/35 rounded-[4px] px-3 py-2"
          >
            <AlertCircle class="w-4 h-4 shrink-0 mt-0.5" />
            <span class="leading-relaxed">{{ errorMsg }}</span>
          </div>

          <button
            type="submit"
            :disabled="submitting"
            class="mt-1 w-full ui-btn ui-btn-primary py-2.5 text-sm font-semibold"
          >
            <Loader2 v-if="submitting" class="w-4 h-4 animate-spin" />
            <LogIn v-else-if="mode === 'login'" class="w-4 h-4" />
            <UserPlus v-else class="w-4 h-4" />
            <span>{{ mode === 'login' ? '登录门户' : '创建账号并进入' }}</span>
          </button>
        </form>
      </div>

      <!-- Quiet Footer Bar -->
      <div class="px-6 py-3 bg-lc-surface-alt border-t border-lc-ink-subtle flex items-center justify-between text-[11px] text-lc-muted">
        <span class="flex items-center gap-1.5">
          <ShieldCheck class="w-3.5 h-3.5 text-lc-sage shrink-0" />
          <span>注册策略：</span>
          <strong class="text-lc-text font-semibold">
            {{ registrationMode === 'invite' ? '邀请制' : registrationMode === 'open' ? '开放注册' : '已关闭' }}
          </strong>
        </span>
        <button
          type="button"
          @click="toggleTheme"
          class="inline-flex items-center gap-1.5 font-medium text-lc-text-secondary hover:text-lc-cobalt transition-colors cursor-pointer"
        >
          <Sun v-if="isDark" class="w-3.5 h-3.5 text-lc-ochre" />
          <Moon v-else class="w-3.5 h-3.5 text-lc-cobalt" />
          <span>{{ isDark ? '浅色纸面' : '夜间墨板' }}</span>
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
