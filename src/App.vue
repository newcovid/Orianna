<!-- src/App.vue -->
<template>
  <router-view />
</template>

<script setup lang="ts">
import { onMounted } from 'vue';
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

  // 1. 并行初始化数据提供者（桌面本地 SQLite 或 Web Portal Hub HTTP）与游戏静态字典
  await Promise.all([
    dataProvider.init(),
    gameDataService.init(),
  ]);

  if (dataProvider.mode === 'hub-http') {
    const hub = getHubProvider();
    if (hub?.lastAuthStatus?.authenticated) {
      await userStore.initHubPortal();
      await pluginStore.syncFromCloud(hub.client).catch(() => {});
    }
    return;
  }

  // 桌面本地模式：初始化可选云端同步、连接 LCU 并监听对局流
  cloudSyncService.init();
  await userStore.initConnection();
  gameflowService.startListening();
});
</script>
