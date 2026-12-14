<!-- src/views/ShareView.vue -->
<template>
  <div class="min-h-screen w-full bg-gray-50 dark:bg-[#111111] text-gray-900 dark:text-gray-100 transition-colors duration-300 pb-12">
    <!-- Top bar -->
    <header class="sticky top-0 z-20 border-b border-gray-200 dark:border-gray-800/80 bg-white/80 dark:bg-[#141414]/80 backdrop-blur-md">
      <div class="max-w-5xl mx-auto px-4 h-14 flex items-center justify-between">
        <div class="flex items-center gap-2.5 min-w-0">
          <img src="../assets/logo.svg" alt="Orianna" class="w-7 h-7 shrink-0" />
          <div class="min-w-0">
            <div class="text-sm font-black tracking-tight truncate">
              {{ share?.title || 'Orianna 战绩分享' }}
            </div>
            <div class="text-[10px] text-gray-400 flex items-center gap-2">
              <span>Orianna Hub 公开只读分享</span>
              <span v-if="share?.expiresAt">· 有效期至 {{ formatTimestamp(share.expiresAt * 1000) }}</span>
            </div>
          </div>
        </div>

        <div class="flex items-center gap-2 shrink-0">
          <router-link
            to="/"
            class="px-3 py-1.5 rounded-lg text-xs font-bold bg-indigo-50 text-indigo-600 hover:bg-indigo-100 dark:bg-indigo-500/10 dark:text-indigo-400 transition-colors"
          >
            打开门户
          </router-link>
          <button
            type="button"
            @click="toggleTheme"
            class="w-8 h-8 rounded-full flex items-center justify-center bg-gray-100 dark:bg-gray-800 text-gray-600 dark:text-gray-300"
            title="切换深浅主题"
          >
            <Sun v-if="isDark" class="w-4 h-4" />
            <Moon v-else class="w-4 h-4" />
          </button>
        </div>
      </div>
    </header>

    <main class="max-w-5xl mx-auto px-4 pt-6 flex flex-col gap-5">
      <!-- Loading -->
      <div v-if="loading" class="ui-card p-12 flex flex-col items-center justify-center gap-3 text-gray-400">
        <Loader2 class="w-7 h-7 animate-spin text-indigo-500" />
        <span class="text-sm font-medium">正在加载分享数据...</span>
      </div>

      <!-- Error -->
      <div v-else-if="errorMsg" class="ui-card p-10 flex flex-col items-center justify-center gap-3 text-center">
        <AlertCircle class="w-10 h-10 text-red-400" />
        <h2 class="text-base font-bold text-gray-800 dark:text-gray-200">无法访问该分享链接</h2>
        <p class="text-xs text-gray-500 max-w-md">{{ errorMsg }}</p>
      </div>

      <!-- KIND 1: 10-player Match Detail + Timeline -->
      <template v-else-if="share && share.kind === 'match' && matchDetail">
        <section class="ui-card p-4 md:p-5 flex flex-wrap items-center justify-between gap-4">
          <div>
            <div class="flex items-center gap-2 flex-wrap">
              <span class="px-2 py-0.5 rounded-md text-xs font-bold bg-indigo-50 text-indigo-600 dark:bg-indigo-500/15 dark:text-indigo-400">
                {{ getQueueName(matchDetail.match_info.queue_id) }}
              </span>
              <span class="text-xs font-mono text-gray-500">
                #{{ matchDetail.match_info.game_id }} · {{ matchDetail.match_info.platform_id }}
              </span>
              <span v-if="matchDetail.match_info.game_version" class="text-[11px] font-mono text-gray-400">
                Patch {{ matchDetail.match_info.game_version.split('.').slice(0, 2).join('.') }}
              </span>
            </div>
            <div class="text-xs text-gray-500 mt-1.5">
              {{ formatTimestamp(matchDetail.match_info.game_creation) }} ·
              时长 {{ formatDuration(matchDetail.match_info.game_duration) }}
            </div>
          </div>

          <div class="flex items-center gap-4 text-xs font-bold">
            <div class="flex items-center gap-1.5 text-sky-600 dark:text-sky-400">
              <span class="w-2.5 h-2.5 rounded-full bg-sky-500"></span>
              <span>蓝方 {{ blueKills }} 杀</span>
              <span v-if="blueWin" class="px-1.5 py-0.5 rounded bg-emerald-500/15 text-emerald-600 dark:text-emerald-400 text-[10px]">胜</span>
            </div>
            <span class="text-gray-400">VS</span>
            <div class="flex items-center gap-1.5 text-rose-600 dark:text-rose-400">
              <span class="w-2.5 h-2.5 rounded-full bg-rose-500"></span>
              <span>红方 {{ redKills }} 杀</span>
              <span v-if="!blueWin" class="px-1.5 py-0.5 rounded bg-emerald-500/15 text-emerald-600 dark:text-emerald-400 text-[10px]">胜</span>
            </div>
          </div>
        </section>

        <!-- Timeline Gold Diff Curve -->
        <section v-if="timelineOption" class="ui-card p-4 md:p-5">
          <div class="flex items-center justify-between mb-3">
            <h3 class="text-sm font-bold flex items-center gap-2">
              <TrendingUp class="w-4 h-4 text-indigo-500" />
              全队经济差走势（蓝方视角）
            </h3>
            <span class="text-[11px] text-gray-400">
              {{ matchDetail.timeline?.frames?.length || 0 }} 分钟节点 · {{ matchDetail.timeline?.key_events?.length || 0 }} 个关键事件
            </span>
          </div>
          <div class="relative h-56 w-full">
            <BaseChart :option="timelineOption" />
          </div>
        </section>

        <!-- Blue & Red 10-player scoreboards -->
        <div class="grid grid-cols-1 gap-4">
          <section
            v-for="team in teamBoards"
            :key="team.teamId"
            class="ui-card overflow-hidden"
          >
            <div
              class="px-4 py-2.5 flex items-center justify-between text-xs font-bold border-b border-gray-100 dark:border-gray-800"
              :class="team.teamId === 100 ? 'bg-sky-50/70 dark:bg-sky-900/15 text-sky-700 dark:text-sky-300' : 'bg-rose-50/70 dark:bg-rose-900/15 text-rose-700 dark:text-rose-300'"
            >
              <span>{{ team.teamId === 100 ? '蓝色方' : '红色方' }} · {{ team.win ? '胜利' : '落败' }}</span>
              <span class="font-mono">总击杀 {{ team.kills }} · 总伤害 {{ formatShort(team.damage) }}</span>
            </div>

            <div class="divide-y divide-gray-100 dark:divide-gray-800/70">
              <div
                v-for="p in team.players"
                :key="p.puuid || p.participant_id"
                class="px-3 md:px-4 py-2.5 flex flex-wrap md:flex-nowrap items-center justify-between gap-3 hover:bg-gray-50/70 dark:hover:bg-white/2 transition-colors"
              >
                <div class="flex items-center gap-2.5 min-w-44 flex-1">
                  <img
                    :src="gameDataService.getChampionIcon(p.champion_id)"
                    class="w-9 h-9 rounded-lg object-cover border border-gray-200 dark:border-gray-700 shrink-0"
                  />
                  <div class="min-w-0">
                    <div class="text-xs font-bold truncate">
                      {{ p.riot_id_game_name || p.summoner_name || p.champion_name || '召唤师' }}
                      <span v-if="p.riot_id_tagline" class="text-gray-400 font-normal">#{{ p.riot_id_tagline }}</span>
                    </div>
                    <div class="text-[10px] text-gray-400 flex items-center gap-1.5">
                      <span>{{ gameDataService.getChampionName(p.champion_id) || p.champion_name }}</span>
                      <span v-if="p.position">· {{ getPositionName(p.position) }}</span>
                    </div>
                  </div>
                </div>

                <div class="flex items-center gap-4 text-xs font-mono shrink-0">
                  <div class="w-20 text-center">
                    <div class="font-bold">{{ p.kills }} / <span class="text-rose-500">{{ p.deaths }}</span> / {{ p.assists }}</div>
                    <div class="text-[10px] text-gray-400">KDA {{ Number(p.calc_kda || 0).toFixed(2) }}</div>
                  </div>
                  <div class="w-24">
                    <div class="flex justify-between text-[10px] text-gray-500 mb-0.5">
                      <span>伤害</span>
                      <span class="font-bold text-gray-700 dark:text-gray-200">{{ formatShort(p.total_damage_dealt_to_champions || 0) }}</span>
                    </div>
                    <div class="h-1.5 rounded-full bg-gray-200 dark:bg-gray-800 overflow-hidden">
                      <div
                        class="h-full rounded-full"
                        :class="team.teamId === 100 ? 'bg-sky-500' : 'bg-rose-500'"
                        :style="{ width: `${Math.min(100, Math.round(((p.total_damage_dealt_to_champions || 0) / maxDamage) * 100))}%` }"
                      ></div>
                    </div>
                  </div>
                  <div class="hidden sm:block w-16 text-right text-[11px] text-gray-500">
                    <div>{{ formatShort(p.gold_earned || 0) }} G</div>
                    <div class="text-[10px]">视野 {{ Math.round(p.vision_score || 0) }}</div>
                  </div>
                  <div class="hidden md:flex items-center gap-1">
                    <template v-for="slot in [0, 1, 2, 3, 4, 5]" :key="slot">
                      <img
                        v-if="p[`item${slot}`] > 0"
                        :src="gameDataService.getItemIcon(p[`item${slot}`])"
                        class="w-6 h-6 rounded border border-gray-200 dark:border-gray-700 object-cover"
                      />
                      <div v-else class="w-6 h-6 rounded bg-gray-100 dark:bg-gray-800/70"></div>
                    </template>
                  </div>
                </div>
              </div>
            </div>
          </section>
        </div>
      </template>

      <!-- KIND 2: AI Crafted / Shared Plugin Preview -->
      <template v-else-if="share && share.kind === 'plugin' && pluginPayload">
        <section class="ui-card p-5 flex flex-col gap-4">
          <div class="flex flex-wrap items-start justify-between gap-3">
            <div>
              <span class="px-2 py-0.5 rounded-md text-[10px] font-bold bg-purple-50 text-purple-600 dark:bg-purple-500/15 dark:text-purple-400">
                Orianna 图表插件分享
              </span>
              <h2 class="text-lg font-black mt-1.5">{{ pluginPayload.plugin.manifest?.name || share.title }}</h2>
              <p class="text-xs text-gray-500 mt-0.5">{{ pluginPayload.plugin.manifest?.description }}</p>
            </div>
            <button
              type="button"
              @click="copyPluginJson"
              class="px-3.5 py-2 rounded-xl text-xs font-bold bg-indigo-600 hover:bg-indigo-700 text-white shadow-sm flex items-center gap-1.5 transition-colors"
            >
              <Check v-if="copiedJson" class="w-4 h-4" />
              <Copy v-else class="w-4 h-4" />
              <span>{{ copiedJson ? '已复制插件 JSON' : '一键复制插件 JSON' }}</span>
            </button>
          </div>

          <div v-if="pluginRenderResult" class="relative h-80 w-full rounded-xl border border-gray-100 dark:border-gray-800 bg-gray-50/50 dark:bg-black/20 p-3">
            <BaseChart v-if="pluginRenderResult.isEcharts" :option="pluginRenderResult.option" />
            <div v-else-if="pluginRenderResult.type === 'stat-card'" class="grid grid-cols-2 md:grid-cols-4 gap-3 h-full content-start overflow-y-auto">
              <template v-for="(pd, idx) in pluginRenderResult.data" :key="idx">
                <div
                  v-for="(st, si) in pd.stats"
                  :key="`${idx}-${si}`"
                  class="rounded-xl p-4 bg-white dark:bg-[#1a1a1a] border border-gray-100 dark:border-gray-800"
                >
                  <div class="text-xs text-gray-500">{{ st.label }}</div>
                  <div class="text-2xl font-black mt-1" :style="{ color: st.color || '#10b981' }">{{ st.value }}</div>
                </div>
              </template>
            </div>
            <div v-else-if="pluginRenderResult.type === 'list'" class="flex flex-col gap-2 h-full overflow-y-auto">
              <div v-for="(pd, idx) in pluginRenderResult.data" :key="idx" class="flex flex-col gap-1.5">
                <div
                  v-for="(item, i) in pd.items"
                  :key="i"
                  class="flex items-center justify-between px-3 py-2 rounded-lg bg-white dark:bg-[#1a1a1a] border border-gray-100 dark:border-gray-800 text-xs"
                >
                  <span class="font-semibold">{{ Number(i) + 1 }}. {{ item.name }}</span>
                  <span class="font-mono font-bold">{{ item.value }}</span>
                </div>
              </div>
            </div>
          </div>

          <details class="rounded-xl border border-gray-200 dark:border-gray-800 bg-gray-50 dark:bg-black/30 p-3">
            <summary class="cursor-pointer text-xs font-bold text-gray-600 dark:text-gray-300">
              查看完整插件 JSON 配置（可直接导入 Orianna 创意工坊）
            </summary>
            <pre class="mt-3 text-[11px] font-mono overflow-x-auto text-gray-700 dark:text-gray-300 max-h-80">{{ JSON.stringify(pluginPayload.plugin, null, 2) }}</pre>
          </details>
        </section>
      </template>

      <!-- KIND 3: Multi-player Compare -->
      <template v-else-if="share && share.kind === 'compare' && compareDatasets.length > 0">
        <section class="ui-card p-5 flex flex-col gap-4">
          <div>
            <span class="px-2 py-0.5 rounded-md text-[10px] font-bold bg-emerald-50 text-emerald-600 dark:bg-emerald-500/15 dark:text-emerald-400">
              群友多维数据对比
            </span>
            <h2 class="text-lg font-black mt-1">{{ share.title }}</h2>
          </div>

          <div v-if="compareRadarOption" class="relative h-80 w-full">
            <BaseChart :option="compareRadarOption" />
          </div>

          <div class="grid grid-cols-1 md:grid-cols-2 gap-3">
            <div
              v-for="ds in compareDatasets"
              :key="ds.player.puuid"
              class="rounded-xl p-4 bg-gray-50 dark:bg-black/20 border border-gray-100 dark:border-gray-800"
            >
              <div class="font-bold text-sm mb-2">{{ ds.player.gameName }}</div>
              <div class="grid grid-cols-3 gap-2 text-xs font-mono">
                <div><span class="text-gray-400 block text-[10px]">胜率</span>{{ ((ds.rows[0]?.win_rate || 0) * 100).toFixed(1) }}%</div>
                <div><span class="text-gray-400 block text-[10px]">均 KDA</span>{{ Number(ds.rows[0]?.avg_kda || 0).toFixed(2) }}</div>
                <div><span class="text-gray-400 block text-[10px]">场次</span>{{ ds.rows[0]?.games || 0 }}</div>
                <div><span class="text-gray-400 block text-[10px]">分均伤</span>{{ Math.round(ds.rows[0]?.avg_dpm || 0) }}</div>
                <div><span class="text-gray-400 block text-[10px]">分均经济</span>{{ Math.round(ds.rows[0]?.avg_gpm || 0) }}</div>
                <div><span class="text-gray-400 block text-[10px]">参团率</span>{{ ((ds.rows[0]?.avg_kp || 0) * 100).toFixed(0) }}%</div>
              </div>
            </div>
          </div>
        </section>
      </template>

      <!-- Fallback for custom share payloads -->
      <section v-else-if="share" class="ui-card p-5">
        <h2 class="text-base font-bold mb-3">{{ share.title }}</h2>
        <pre class="text-xs font-mono overflow-x-auto bg-gray-50 dark:bg-black/30 p-4 rounded-xl">{{ JSON.stringify(share.payload, null, 2) }}</pre>
      </section>
    </main>
  </div>
</template>

<script setup lang="ts">
import { ref, computed, onMounted } from 'vue';
import { useRoute } from 'vue-router';
import { AlertCircle, Check, Copy, Loader2, Moon, Sun, TrendingUp } from 'lucide-vue-next';
import { HubApiClient, type HubShareRecord, type MatchFullDetail, type PlayerDataset } from '../core/providers';
import { gameDataService } from '../core/services/game-data';
import { PluginEngine } from '../core/plugins/engine';
import type { PluginConfig, RenderResult } from '../core/plugins/types';
import { getPositionName, getQueueName } from '../constants/game-dict';
import BaseChart from '../components/ui/BaseChart.vue';

const route = useRoute();
const api = new HubApiClient({ useCookies: false });

const loading = ref(true);
const errorMsg = ref('');
const share = ref<HubShareRecord | null>(null);
const copiedJson = ref(false);
const isDark = ref(false);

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

  await gameDataService.init().catch(() => {});

  const token = String(route.params.token || '');
  if (!token) {
    errorMsg.value = '缺少有效的分享令牌';
    loading.value = false;
    return;
  }

  try {
    share.value = await api.getPublicShare(token);
  } catch (err: any) {
    errorMsg.value = err?.message || '分享内容不存在或已过期';
  } finally {
    loading.value = false;
  }
});

const matchDetail = computed<MatchFullDetail | null>(() => {
  if (share.value?.kind !== 'match') return null;
  const p = share.value.payload;
  return p && p.match_info && Array.isArray(p.participants) ? (p as MatchFullDetail) : null;
});

const maxDamage = computed(() => {
  if (!matchDetail.value) return 1;
  return Math.max(
    1,
    ...matchDetail.value.participants.map((p) => Number(p.total_damage_dealt_to_champions || 0))
  );
});

const teamBoards = computed(() => {
  if (!matchDetail.value) return [];
  const teams = [100, 200];
  return teams.map((tid) => {
    const players = matchDetail.value!.participants.filter((p) => Number(p.team_id) === tid);
    const kills = players.reduce((s, p) => s + Number(p.kills || 0), 0);
    const damage = players.reduce((s, p) => s + Number(p.total_damage_dealt_to_champions || 0), 0);
    const win = players.some((p) => Boolean(p.win));
    return { teamId: tid, players, kills, damage, win };
  });
});

const blueKills = computed(() => teamBoards.value.find((t) => t.teamId === 100)?.kills || 0);
const redKills = computed(() => teamBoards.value.find((t) => t.teamId === 200)?.kills || 0);
const blueWin = computed(() => Boolean(teamBoards.value.find((t) => t.teamId === 100)?.win));

const timelineOption = computed(() => {
  const frames = matchDetail.value?.timeline?.frames;
  if (!frames || frames.length < 2) return null;
  return {
    tooltip: {
      trigger: 'axis',
      formatter: (params: any) => {
        const pt = Array.isArray(params) ? params[0] : params;
        const val = Number(pt.value || 0);
        const side = val >= 0 ? '蓝方领先' : '红方领先';
        return `${pt.axisValue}<br/>${side}: <b>${Math.abs(val).toLocaleString()}</b> 金币`;
      },
    },
    xAxis: {
      type: 'category',
      data: frames.map((f) => `${f.minute}m`),
    },
    yAxis: {
      type: 'value',
      axisLabel: {
        formatter: (v: number) => `${(v / 1000).toFixed(1)}k`,
      },
    },
    series: [
      {
        name: '蓝红经济差',
        type: 'line',
        smooth: true,
        symbol: 'none',
        lineStyle: { width: 2.5, color: '#6366f1' },
        areaStyle: { opacity: 0.18, color: '#6366f1' },
        data: frames.map((f) => f.gold_diff_blue),
      },
    ],
  };
});

const pluginPayload = computed<{ plugin: PluginConfig; datasets: PlayerDataset[] } | null>(() => {
  if (share.value?.kind !== 'plugin') return null;
  const p = share.value.payload;
  return p && p.plugin ? p : null;
});

const pluginRenderResult = computed<RenderResult | null>(() => {
  if (!pluginPayload.value || !Array.isArray(pluginPayload.value.datasets) || pluginPayload.value.datasets.length === 0) {
    return null;
  }
  try {
    return PluginEngine.buildVisualizationFromDatasets(
      pluginPayload.value.plugin,
      pluginPayload.value.datasets
    );
  } catch {
    return null;
  }
});

const copyPluginJson = async () => {
  if (!pluginPayload.value) return;
  try {
    await navigator.clipboard.writeText(JSON.stringify(pluginPayload.value.plugin, null, 2));
    copiedJson.value = true;
    setTimeout(() => (copiedJson.value = false), 2000);
  } catch {
    // Ignore clipboard error
  }
};

const compareDatasets = computed<PlayerDataset[]>(() => {
  if (share.value?.kind !== 'compare') return [];
  const ds = share.value.payload?.datasets;
  return Array.isArray(ds) ? ds : [];
});

const compareRadarOption = computed(() => {
  if (compareDatasets.value.length === 0) return null;
  return {
    tooltip: { trigger: 'item' },
    legend: { bottom: 0 },
    radar: {
      indicator: [
        { name: '胜率(%)', max: 100 },
        { name: 'KDA', max: 8 },
        { name: '分均伤害', max: 1200 },
        { name: '分均经济', max: 550 },
        { name: '分均视野', max: 2.5 },
        { name: '参团(%)', max: 100 },
      ],
    },
    series: [
      {
        type: 'radar',
        areaStyle: { opacity: 0.16 },
        data: compareDatasets.value.map((ds) => {
          const r = ds.rows[0] || {};
          return {
            name: ds.player.gameName,
            value: [
              Number(((r.win_rate || 0) * 100).toFixed(1)),
              Number(Number(r.avg_kda || 0).toFixed(2)),
              Math.round(r.avg_dpm || 0),
              Math.round(r.avg_gpm || 0),
              Number(Number(r.avg_vspm || 0).toFixed(2)),
              Number(((r.avg_kp || 0) * 100).toFixed(1)),
            ],
          };
        }),
      },
    ],
  };
});

const formatTimestamp = (ms: number) => {
  if (!ms) return '';
  const d = new Date(ms);
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')} ${String(d.getHours()).padStart(2, '0')}:${String(d.getMinutes()).padStart(2, '0')}`;
};

const formatDuration = (sec: number) => {
  const m = Math.floor(sec / 60);
  const s = sec % 60;
  return `${m}分${String(s).padStart(2, '0')}秒`;
};

const formatShort = (n: number) => {
  if (n >= 10000) return `${(n / 1000).toFixed(1)}k`;
  return String(Math.round(n));
};
</script>
