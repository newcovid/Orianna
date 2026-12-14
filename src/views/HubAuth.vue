<!-- src/views/HubAuth.vue -->
<template>
  <div class="min-h-screen w-full flex items-center justify-center bg-gray-50 dark:bg-[#111111] text-gray-900 dark:text-gray-100 p-4 transition-colors duration-300 relative overflow-hidden">
    <!-- Decorative backdrop glow -->
    <div class="pointer-events-none absolute -top-32 -left-32 w-96 h-96 rounded-full bg-indigo-500/15 blur-3xl"></div>
    <div class="pointer-events-none absolute -bottom-32 -right-32 w-96 h-96 rounded-full bg-emerald-500/15 blur-3xl"></div>

    <div class="w-full max-w-md ui-card p-7 md:p-8 shadow-xl border border-gray-200/80 dark:border-gray-800/80 relative z-10">
      <div class="flex flex-col items-center text-center mb-6">
        <div class="w-14 h-14 rounded-2xl bg-indigo-500/10 border border-indigo-500/20 flex items-center justify-center mb-3">
          <img src="../assets/logo.svg" alt="Orianna" class="w-10 h-10" />
        </div>
        <h1 class="text-2xl font-black tracking-tight text-gray-900 dark:text-white">Orianna Hub</h1>
        <p class="text-xs text-gray-500 dark:text-gray-400 mt-1">
          英雄联盟全量对局分析 · 云端门户与车队数据中心
        </p>
      </div>

      <!-- Mode Switcher -->
      <div
        v-if="registrationMode !== 'closed'"
        class="grid grid-cols-2 gap-1 p-1 rounded-xl bg-gray-100 dark:bg-black/30 border border-gray-200/60 dark:border-gray-800 mb-6"
      >
        <button
          type="button"
          @click="mode = 'login'; errorMsg = ''"
          class="py-2 rounded-lg text-xs font-bold transition-all"
          :class="mode === 'login' ? 'bg-white dark:bg-[#222] text-indigo-600 dark:text-indigo-400 shadow-sm' : 'text-gray-500 hover:text-gray-800 dark:hover:text-gray-200'"
        >
          账号登录
        </button>
        <button
          type="button"
          @click="mode = 'register'; errorMsg = ''"
          class="py-2 rounded-lg text-xs font-bold transition-all"
          :class="mode === 'register' ? 'bg-white dark:bg-[#222] text-indigo-600 dark:text-indigo-400 shadow-sm' : 'text-gray-500 hover:text-gray-800 dark:hover:text-gray-200'"
        >
          {{ registrationMode === 'invite' ? '邀请码注册' : '新用户注册' }}
        </button>
      </div>

      <form @submit.prevent="handleSubmit" class="flex flex-col gap-4">
        <div>
          <label class="block text-xs font-bold text-gray-600 dark:text-gray-400 mb-1.5">用户名</label>
          <input
            v-model.trim="username"
            type="text"
            required
            autocomplete="username"
            placeholder="请输入 3~32 位字母/数字/下划线"
            class="w-full px-3.5 py-2.5 rounded-xl bg-gray-50 dark:bg-black/30 border border-gray-200 dark:border-gray-700 text-sm outline-none focus:border-indigo-500 focus:ring-2 focus:ring-indigo-500/20 transition-all"
          />
        </div>

        <div>
          <label class="block text-xs font-bold text-gray-600 dark:text-gray-400 mb-1.5">密码</label>
          <input
            v-model="password"
            type="password"
            required
            :autocomplete="mode === 'login' ? 'current-password' : 'new-password'"
            placeholder="至少 8 位密码"
            class="w-full px-3.5 py-2.5 rounded-xl bg-gray-50 dark:bg-black/30 border border-gray-200 dark:border-gray-700 text-sm outline-none focus:border-indigo-500 focus:ring-2 focus:ring-indigo-500/20 transition-all"
          />
        </div>

        <div v-if="mode === 'register' && registrationMode === 'invite'">
          <label class="block text-xs font-bold text-gray-600 dark:text-gray-400 mb-1.5">邀请码</label>
          <input
            v-model.trim="inviteCode"
            type="text"
            required
            placeholder="请输入实例管理员签发的邀请码"
            class="w-full px-3.5 py-2.5 rounded-xl bg-gray-50 dark:bg-black/30 border border-gray-200 dark:border-gray-700 text-sm font-mono outline-none focus:border-indigo-500 focus:ring-2 focus:ring-indigo-500/20 transition-all"
          />
        </div>

        <div
          v-if="errorMsg"
          class="text-xs font-medium text-red-600 dark:text-red-400 bg-red-50 dark:bg-red-900/20 border border-red-200 dark:border-red-900/40 rounded-xl px-3.5 py-2.5"
        >
          {{ errorMsg }}
        </div>

        <button
          type="submit"
          :disabled="submitting"
          class="mt-1 w-full py-2.5 rounded-xl font-bold text-sm text-white bg-indigo-600 hover:bg-indigo-700 disabled:opacity-50 shadow-md shadow-indigo-500/20 transition-all flex items-center justify-center gap-2"
        >
          <Loader2 v-if="submitting" class="w-4 h-4 animate-spin" />
          <span>{{ mode === 'login' ? '登录门户' : '创建账号并进入' }}</span>
        </button>
      </form>

      <div class="mt-6 pt-4 border-t border-gray-100 dark:border-gray-800/80 flex items-center justify-between text-[11px] text-gray-400">
        <span>
          注册策略:
          <strong class="text-gray-600 dark:text-gray-300">
            {{ registrationMode === 'invite' ? '邀请制' : registrationMode === 'open' ? '开放注册' : '已关闭' }}
          </strong>
        </span>
        <button
          type="button"
          @click="toggleTheme"
          class="inline-flex items-center gap-1 hover:text-indigo-500 transition-colors"
        >
          <Sun v-if="isDark" class="w-3.5 h-3.5" />
          <Moon v-else class="w-3.5 h-3.5" />
          <span>{{ isDark ? '浅色' : '深色' }}</span>
        </button>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { ref, onMounted } from 'vue';
import { useRoute, useRouter } from 'vue-router';
import { Loader2, Moon, Sun } from 'lucide-vue-next';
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
