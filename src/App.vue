<!-- src/App.vue -->
<template>
  <router-view />
</template>

<script setup lang="ts">
import { onMounted, onUnmounted } from 'vue';
import { useUserStore } from './store/user';
import { usePluginStore } from './store/plugins';
import { dataProvider, getHubProvider } from './core/providers';
import { gameDataService } from './core/services/game-data';
import { gameflowService } from './core/services/gameflow';
import { cloudSyncService } from './core/services/cloud-sync';

const userStore = useUserStore();
const pluginStore = usePluginStore();

onMounted(async () => {
  // 0. 扫描并加载本地创意工坊 JSON 插件
  pluginStore.loadLocalPlugins();

  // 1. 先初始化本地 SQLite / Hub HTTP 数据提供者，不阻塞在海外静态 CDN 上
  await dataProvider.init();

  // 2. 非阻塞启动静态游戏字典（命中 IndexedDB 缓存时秒级就绪，后台静默校验新版本）
  void gameDataService.init();

  if (dataProvider.mode === 'hub-http') {
    const hub = getHubProvider();
    if (hub?.lastAuthStatus?.authenticated) {
      await userStore.initHubPortal();
      await pluginStore.syncFromCloud(hub.client).catch(() => {});
    }
    return;
  }

  // 3. 桌面本地模式：初始化 Rust SQLite 云同步、静默探测 LCU 并启动断线重连与对局流状态机
  void cloudSyncService.init();
  await userStore.initConnection({ silent: true });
  gameflowService.startListening();
});

onUnmounted(() => {
  gameflowService.stopListening();
});
</script>
