<!-- src/App.vue -->
<template>
  <router-view />
</template>

<script setup lang="ts">
import { onMounted } from 'vue';
import { useUserStore } from './store/user';
import { usePluginStore } from './store/plugins';
import { dataProvider } from './core/providers';
import { gameDataService } from './core/services/game-data';
import { gameflowService } from './core/services/gameflow';

const userStore = useUserStore();
const pluginStore = usePluginStore();

onMounted(async () => {
  // 0. 扫描并加载本地创意工坊 JSON 插件
  pluginStore.loadLocalPlugins();

  // 1. 并行初始化 Rust SQLite 核心与 26.x 游戏静态字典
  await Promise.all([
    dataProvider.init(),
    gameDataService.init(),
  ]);

  // 2. 尝试连接游戏客户端
  await userStore.initConnection();

  // 3. 启动游戏状态监听，实现局后自动同步与刷新
  gameflowService.startListening();
});
</script>
