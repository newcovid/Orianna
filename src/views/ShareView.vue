<!-- src/views/ShareView.vue -->
<template>
  <div class="min-h-screen w-full lc-paper-blueprint text-lc-text pb-14">
    <!-- Crisp 1px Sticky Top Header Bar -->
    <header class="sticky top-0 z-20 bg-lc-surface border-b border-lc-ink">
      <div class="max-w-5xl mx-auto px-4 h-14 flex items-center justify-between gap-3">
        <div class="flex items-center gap-3 min-w-0">
          <img src="../assets/logo.svg" alt="Orianna" class="w-8 h-8 shrink-0" />
          <div class="min-w-0">
            <div class="flex items-center gap-2 min-w-0">
              <span class="text-sm sm:text-base font-bold tracking-tight text-lc-text truncate">
                {{ share?.title || 'Orianna 战绩分享' }}
              </span>
              <span v-if="share?.kind" class="lc-badge lc-badge-cobalt shrink-0">{{ shareKindLabel }}</span>
            </div>
            <div class="text-[11px] text-lc-muted flex items-center gap-1.5 truncate">
              <span>公开只读分享</span>
              <span v-if="share?.expiresAt" class="lc-tabular">· 有效至 {{ formatTimestamp(share.expiresAt * 1000) }}</span>
            </div>
          </div>
        </div>

        <div class="flex items-center gap-2 shrink-0">
          <router-link
            to="/"
            class="ui-btn ui-btn-primary text-xs py-1.5 px-3"
          >
            <span>打开门户</span>
            <ArrowUpRight class="w-3.5 h-3.5" />
          </router-link>
          <button
            type="button"
            @click="toggleTheme"
            class="ui-btn-icon w-8 h-8"
            :title="isDark ? '切换为浅色纸面' : '切换为夜间墨板'"
          >
            <Sun v-if="isDark" class="w-4 h-4 text-lc-ochre" />
            <Moon v-else class="w-4 h-4 text-lc-cobalt" />
          </button>
        </div>
      </div>
    </header>

    <main class="max-w-5xl mx-auto px-4 pt-6 flex flex-col gap-5">
      <!-- Loading -->
      <div v-if="loading" class="ui-card p-12 flex flex-col items-center justify-center gap-3 text-lc-muted">
        <Loader2 class="w-6 h-6 animate-spin text-lc-cobalt" />
        <span class="text-sm font-semibold text-lc-text">正在加载公开分享数据...</span>
      </div>

      <!-- Error -->
      <div v-else-if="errorMsg" class="ui-card overflow-hidden">
        <div class="lc-panel-header bg-lc-vermilion-soft border-b border-lc-vermilion/25">
          <span class="text-xs font-semibold text-lc-vermilion">分享链接不可用</span>
        </div>
        <div class="p-10 flex flex-col items-center justify-center gap-3 text-center">
          <AlertCircle class="w-8 h-8 text-lc-vermilion" />
          <h2 class="text-base font-bold text-lc-text">无法访问该分享链接</h2>
          <p class="text-xs text-lc-muted max-w-md leading-relaxed">{{ errorMsg }}</p>
          <router-link to="/" class="mt-2 ui-btn text-xs">
            返回 Orianna 门户
          </router-link>
        </div>
      </div>

      <!-- KIND 1: 10-player Match Detail + Timeline -->
      <template v-else-if="share && share.kind === 'match' && matchDetail">
        <!-- Match Brief Header Card -->
        <section class="ui-card overflow-hidden">
          <div class="lc-panel-header flex-wrap">
            <div class="flex items-center gap-2 flex-wrap">
              <span class="lc-badge lc-badge-cobalt">
                {{ getQueueName(matchDetail.match_info.queue_id) }}
              </span>
              <span class="text-xs lc-tabular text-lc-text-secondary font-medium">
                #{{ matchDetail.match_info.game_id }} · {{ matchDetail.match_info.platform_id }}
              </span>
              <span v-if="matchDetail.match_info.game_version" class="lc-badge lc-tabular">
                Patch {{ matchDetail.match_info.game_version.split('.').slice(0, 2).join('.') }}
              </span>
            </div>
            <div class="text-xs lc-tabular text-lc-muted">
              {{ formatTimestamp(matchDetail.match_info.game_creation) }} · 时长 {{ formatDuration(matchDetail.match_info.game_duration) }}
            </div>
          </div>

          <div class="p-4 sm:p-5 flex flex-wrap sm:flex-nowrap items-center gap-3">
            <div class="flex-1 min-w-36 px-4 py-3 rounded-[4px] border border-lc-cobalt/35 bg-lc-cobalt-soft flex items-center justify-between gap-3">
              <div class="flex items-center gap-2">
                <span class="w-2.5 h-2.5 rounded-[2px] bg-lc-cobalt shrink-0"></span>
                <span class="text-xs font-bold text-lc-text">蓝色方</span>
              </div>
              <div class="flex items-center gap-2">
                <span class="text-2xl font-bold lc-tabular text-lc-cobalt">{{ blueKills }}</span>
                <span
                  class="lc-badge"
                  :class="blueWin ? 'lc-badge-sage' : 'lc-badge-vermilion'"
                >
                  {{ blueWin ? '胜利' : '落败' }}
                </span>
              </div>
            </div>

            <span class="text-xs font-bold text-lc-muted px-1 mx-auto shrink-0">VS</span>

            <div class="flex-1 min-w-36 px-4 py-3 rounded-[4px] border border-lc-vermilion/35 bg-lc-vermilion-soft flex items-center justify-between gap-3">
              <div class="flex items-center gap-2">
                <span class="w-2.5 h-2.5 rounded-[2px] bg-lc-vermilion shrink-0"></span>
                <span class="text-xs font-bold text-lc-text">红色方</span>
              </div>
              <div class="flex items-center gap-2">
                <span class="text-2xl font-bold lc-tabular text-lc-vermilion">{{ redKills }}</span>
                <span
                  class="lc-badge"
                  :class="!blueWin ? 'lc-badge-sage' : 'lc-badge-vermilion'"
                >
                  {{ !blueWin ? '胜利' : '落败' }}
                </span>
              </div>
            </div>
          </div>
        </section>

        <!-- Timeline Gold Diff Curve -->
        <section v-if="timelineOption" class="ui-card overflow-hidden">
          <div class="lc-panel-header flex-wrap">
            <div class="flex items-center gap-2">
              <TrendingUp class="w-4 h-4 text-lc-cobalt shrink-0" />
              <h3 class="text-sm font-bold text-lc-text">全队经济差走势（蓝方视角）</h3>
            </div>
            <div class="text-xs lc-tabular text-lc-muted">
              {{ matchDetail.timeline?.frames?.length || 0 }} 分钟节点 · {{ matchDetail.timeline?.key_events?.length || 0 }} 个关键事件
            </div>
          </div>
          <div class="p-4 bg-lc-surface">
            <div class="relative h-56 w-full">
              <BaseChart :option="timelineOption" />
            </div>
          </div>
        </section>

        <!-- Blue & Red 10-player Scoreboards -->
        <div class="grid grid-cols-1 gap-4">
          <section
            v-for="team in teamBoards"
            :key="team.teamId"
            class="ui-card overflow-hidden"
          >
            <div
              class="px-4 py-2.5 flex flex-wrap items-center justify-between gap-2 border-b border-lc-ink-subtle"
              :class="team.teamId === 100 ? 'bg-lc-cobalt-soft' : 'bg-lc-vermilion-soft'"
            >
              <div class="flex items-center gap-2">
                <span
                  class="w-2 h-2 rounded-[2px]"
                  :class="team.teamId === 100 ? 'bg-lc-cobalt' : 'bg-lc-vermilion'"
                ></span>
                <span
                  class="text-xs font-bold"
                  :class="team.teamId === 100 ? 'text-lc-cobalt' : 'text-lc-vermilion'"
                >
                  {{ team.teamId === 100 ? '蓝色方' : '红色方' }}
                </span>
                <span
                  class="lc-badge"
                  :class="team.win ? 'lc-badge-sage' : 'lc-badge-vermilion'"
                >
                  {{ team.win ? '胜利' : '落败' }}
                </span>
              </div>
              <div class="text-xs font-semibold lc-tabular text-lc-text-secondary flex items-center gap-2.5">
                <span>总击杀 {{ team.kills }}</span>
                <span class="text-lc-ink-subtle">|</span>
                <span>总伤害 {{ formatShort(team.damage) }}</span>
              </div>
            </div>

            <div class="divide-y divide-lc-ink-subtle">
              <div
                v-for="p in team.players"
                :key="p.puuid || p.participant_id"
                class="px-4 py-2.5 flex flex-wrap md:flex-nowrap items-center justify-between gap-3 hover:bg-lc-surface-alt transition-colors"
              >
                <!-- Champion + Player Name -->
                <div class="flex items-center gap-2.5 min-w-44 flex-1">
                  <img
                    :src="gameDataService.getChampionIcon(p.champion_id)"
                    class="w-9 h-9 rounded-[4px] object-cover border border-lc-ink-subtle bg-lc-recessed shrink-0"
                  />
                  <div class="min-w-0">
                    <div class="text-xs sm:text-sm font-bold text-lc-text truncate">
                      {{ p.riot_id_game_name || p.summoner_name || p.champion_name || '召唤师' }}
                      <span v-if="p.riot_id_tagline" class="text-lc-muted font-normal text-xs">#{{ p.riot_id_tagline }}</span>
                    </div>
                    <div class="text-[11px] text-lc-muted flex items-center gap-1.5 mt-0.5">
                      <span>{{ gameDataService.getChampionName(p.champion_id) || p.champion_name }}</span>
                      <span v-if="p.position">· {{ getPositionName(p.position) }}</span>
                    </div>
                  </div>
                </div>

                <!-- Metrics + Damage Bar + Gold + Items -->
                <div class="flex items-center gap-4 text-xs lc-tabular shrink-0">
                  <div class="w-20 text-center">
                    <div class="font-bold text-lc-text">
                      {{ p.kills }} / <span class="text-lc-vermilion">{{ p.deaths }}</span> / {{ p.assists }}
                    </div>
                    <div class="text-[10px] text-lc-muted mt-0.5">
                      KDA {{ Number(p.calc_kda || 0).toFixed(2) }}
                    </div>
                  </div>

                  <div class="w-26">
                    <div class="flex justify-between text-[10px] mb-1">
                      <span class="text-lc-muted">伤害</span>
                      <span class="font-semibold text-lc-text">{{ formatShort(p.total_damage_dealt_to_champions || 0) }}</span>
                    </div>
                    <div class="h-2 rounded-[2px] bg-lc-recessed border border-lc-ink-subtle overflow-hidden">
                      <div
                        class="h-full"
                        :class="team.teamId === 100 ? 'bg-lc-cobalt' : 'bg-lc-vermilion'"
                        :style="{ width: `${Math.min(100, Math.round(((p.total_damage_dealt_to_champions || 0) / maxDamage) * 100))}%` }"
                      ></div>
                    </div>
                  </div>

                  <div class="hidden sm:block w-18 text-right text-[11px]">
                    <div class="font-semibold text-lc-ochre">{{ formatShort(p.gold_earned || 0) }} G</div>
                    <div class="text-[10px] text-lc-muted mt-0.5">视野 {{ Math.round(p.vision_score || 0) }}</div>
                  </div>

                  <div class="hidden md:flex items-center gap-1">
                    <template v-for="slot in [0, 1, 2, 3, 4, 5]" :key="slot">
                      <img
                        v-if="p[`item${slot}`] > 0"
                        :src="gameDataService.getItemIcon(p[`item${slot}`])"
                        class="w-6.5 h-6.5 rounded-[4px] border border-lc-ink-subtle bg-lc-recessed object-cover"
                      />
                      <div
                        v-else
                        class="w-6.5 h-6.5 rounded-[4px] border border-lc-ink-subtle/60 bg-lc-surface-alt"
                      ></div>
                    </template>
                  </div>
                </div>
              </div>
            </div>
          </section>
        </div>
      </template>

      <!-- KIND 2: Shared Plugin Preview -->
      <template v-else-if="share && share.kind === 'plugin' && pluginPayload">
        <section class="ui-card overflow-hidden">
          <div class="lc-panel-header flex-wrap">
            <div class="flex items-center gap-2">
              <span class="lc-badge lc-badge-plum">图表插件分享</span>
              <span v-if="pluginPayload.plugin.manifest?.version" class="text-xs lc-tabular text-lc-muted">
                v{{ pluginPayload.plugin.manifest.version }}
              </span>
            </div>
            <button
              type="button"
              @click="copyPluginJson"
              class="ui-btn text-xs py-1.5"
              :class="copiedJson ? 'ui-btn-sage' : 'ui-btn-primary'"
            >
              <Check v-if="copiedJson" class="w-3.5 h-3.5" />
              <Copy v-else class="w-3.5 h-3.5" />
              <span>{{ copiedJson ? '已复制插件 JSON' : '一键复制插件 JSON' }}</span>
            </button>
          </div>

          <div class="p-5 flex flex-col gap-4">
            <div>
              <h2 class="text-lg font-bold text-lc-text tracking-tight">
                {{ pluginPayload.plugin.manifest?.name || share.title }}
              </h2>
              <p v-if="pluginPayload.plugin.manifest?.description" class="text-xs text-lc-muted mt-1 leading-relaxed">
                {{ pluginPayload.plugin.manifest.description }}
              </p>
            </div>

            <!-- Interactive Chart / Stat / List Preview Frame -->
            <div
              v-if="pluginRenderResult"
              class="relative h-80 w-full rounded-[4px] border border-lc-ink-subtle bg-lc-surface-alt p-3.5 overflow-hidden"
            >
              <BaseChart v-if="pluginRenderResult.isEcharts" :option="pluginRenderResult.option" />

              <div
                v-else-if="pluginRenderResult.type === 'stat-card'"
                class="grid grid-cols-2 md:grid-cols-4 gap-3 h-full content-start overflow-y-auto ui-scrollbar"
              >
                <template v-for="(pd, idx) in pluginRenderResult.data" :key="idx">
                  <div
                    v-for="(st, si) in pd.stats"
                    :key="`${idx}-${si}`"
                    class="rounded-[4px] bg-lc-surface border border-lc-ink-subtle overflow-hidden flex flex-col justify-between min-h-22"
                  >
                    <div
                      class="h-[2px] w-full"
                      :style="{ backgroundColor: harmonizeLigneClaireColor(st.color, isDark, Number(si)) }"
                    ></div>
                    <div class="p-3.5 flex flex-col justify-between flex-1">
                      <div class="text-xs text-lc-muted font-medium">{{ st.label }}</div>
                      <div
                        class="text-2xl font-bold lc-tabular mt-1.5"
                        :style="{ color: harmonizeLigneClaireColor(st.color, isDark, Number(si)) }"
                      >
                        {{ st.value }}
                      </div>
                    </div>
                  </div>
                </template>
              </div>

              <div
                v-else-if="pluginRenderResult.type === 'list'"
                class="h-full overflow-y-auto ui-scrollbar rounded-[4px] bg-lc-surface border border-lc-ink-subtle divide-y divide-lc-ink-subtle"
              >
                <template v-for="(pd, idx) in pluginRenderResult.data" :key="idx">
                  <div
                    v-for="(item, i) in pd.items"
                    :key="`${idx}-${i}`"
                    class="flex items-center justify-between px-3.5 py-2.5 text-xs"
                  >
                    <div class="flex items-center gap-2.5 min-w-0">
                      <span
                        class="w-5 h-5 rounded-[3px] flex items-center justify-center font-bold lc-tabular text-[11px] shrink-0"
                        :class="Number(i) === 0 ? 'bg-lc-ochre-soft text-lc-ochre' : Number(i) === 1 ? 'bg-lc-cobalt-soft text-lc-cobalt' : 'bg-lc-surface-alt text-lc-muted'"
                      >
                        {{ Number(i) + 1 }}
                      </span>
                      <span class="font-semibold text-lc-text truncate">{{ item.name }}</span>
                    </div>
                    <span class="lc-tabular font-bold text-lc-text shrink-0">
                      {{ item.value }}
                    </span>
                  </div>
                </template>
              </div>
            </div>

            <!-- Collapsible Blueprint JSON Manifest -->
            <details class="ui-card-recessed overflow-hidden">
              <summary class="cursor-pointer px-4 py-2.5 text-xs font-semibold text-lc-text flex items-center justify-between select-none hover:bg-lc-recessed/50 transition-colors">
                <span>查看完整插件 JSON 配置（可直接导入 Orianna 创意工坊）</span>
                <span class="text-[11px] lc-tabular text-lc-muted">JSON</span>
              </summary>
              <pre class="px-4 py-3 border-t border-lc-ink-subtle text-[11px] lc-tabular overflow-x-auto text-lc-text-secondary bg-lc-surface max-h-80 ui-scrollbar">{{ JSON.stringify(pluginPayload.plugin, null, 2) }}</pre>
            </details>
          </div>
        </section>
      </template>

      <!-- KIND 3: Multi-player Compare -->
      <template v-else-if="share && share.kind === 'compare' && compareDatasets.length > 0">
        <section class="ui-card overflow-hidden">
          <div class="lc-panel-header flex-wrap">
            <div class="flex items-center gap-2">
              <span class="lc-badge lc-badge-sage">多维数据对比</span>
              <span class="text-xs lc-tabular text-lc-muted">{{ compareDatasets.length }} 位玩家</span>
            </div>
            <span class="text-xs text-lc-muted">六维综合对比</span>
          </div>

          <div class="p-5 flex flex-col gap-5">
            <div>
              <h2 class="text-lg font-bold text-lc-text tracking-tight">{{ share.title }}</h2>
              <p class="text-xs text-lc-muted mt-0.5">基于 Orianna Hub 归档战绩生成的多维度对比简报</p>
            </div>

            <div
              v-if="compareRadarOption"
              class="relative h-80 w-full rounded-[4px] border border-lc-ink-subtle bg-lc-surface-alt p-3"
            >
              <BaseChart :option="compareRadarOption" />
            </div>

            <div class="grid grid-cols-1 md:grid-cols-2 gap-4">
              <div
                v-for="(ds, idx) in compareDatasets"
                :key="ds.player.puuid"
                class="ui-card-flat overflow-hidden"
              >
                <div class="px-4 py-2.5 bg-lc-surface-alt border-b border-lc-ink-subtle flex items-center justify-between gap-2">
                  <div class="flex items-center gap-2 min-w-0">
                    <span
                      class="w-2.5 h-2.5 rounded-[2px] shrink-0"
                      :style="{ backgroundColor: comparePalette[idx % comparePalette.length] }"
                    ></span>
                    <span class="font-bold text-sm text-lc-text truncate">{{ ds.player.gameName }}</span>
                  </div>
                  <span class="text-xs lc-tabular text-lc-muted">{{ ds.rows[0]?.games || 0 }} 场</span>
                </div>

                <div class="p-4 grid grid-cols-3 gap-x-4 gap-y-3 text-xs lc-tabular">
                  <div>
                    <span class="text-[11px] text-lc-muted block font-sans">胜率</span>
                    <span class="text-sm font-bold text-lc-sage mt-0.5 block">
                      {{ ((ds.rows[0]?.win_rate || 0) * 100).toFixed(1) }}%
                    </span>
                  </div>
                  <div>
                    <span class="text-[11px] text-lc-muted block font-sans">均 KDA</span>
                    <span class="text-sm font-bold text-lc-cobalt mt-0.5 block">
                      {{ Number(ds.rows[0]?.avg_kda || 0).toFixed(2) }}
                    </span>
                  </div>
                  <div>
                    <span class="text-[11px] text-lc-muted block font-sans">参团率</span>
                    <span class="text-sm font-bold text-lc-text mt-0.5 block">
                      {{ ((ds.rows[0]?.avg_kp || 0) * 100).toFixed(0) }}%
                    </span>
                  </div>
                  <div>
                    <span class="text-[11px] text-lc-muted block font-sans">分均伤害</span>
                    <span class="text-sm font-bold text-lc-vermilion mt-0.5 block">
                      {{ Math.round(ds.rows[0]?.avg_dpm || 0) }}
                    </span>
                  </div>
                  <div>
                    <span class="text-[11px] text-lc-muted block font-sans">分均经济</span>
                    <span class="text-sm font-bold text-lc-ochre mt-0.5 block">
                      {{ Math.round(ds.rows[0]?.avg_gpm || 0) }}
                    </span>
                  </div>
                  <div>
                    <span class="text-[11px] text-lc-muted block font-sans">样本场次</span>
                    <span class="text-sm font-bold text-lc-text mt-0.5 block">
                      {{ ds.rows[0]?.games || 0 }}
                    </span>
                  </div>
                </div>
              </div>
            </div>
          </div>
        </section>
      </template>

      <!-- Fallback for custom share payloads -->
      <section v-else-if="share" class="ui-card overflow-hidden">
        <div class="lc-panel-header">
          <h2 class="text-sm font-bold text-lc-text">{{ share.title }}</h2>
          <span class="lc-badge">JSON</span>
        </div>
        <div class="p-4">
          <pre class="text-xs lc-tabular overflow-x-auto bg-lc-surface-alt border border-lc-ink-subtle p-4 rounded-[4px] text-lc-text-secondary ui-scrollbar">{{ JSON.stringify(share.payload, null, 2) }}</pre>
        </div>
      </section>
    </main>
  </div>
</template>

<script setup lang="ts">
import { ref, computed, onMounted } from 'vue';
import { useRoute } from 'vue-router';
import { AlertCircle, ArrowUpRight, Check, Copy, Loader2, Moon, Sun, TrendingUp } from 'lucide-vue-next';
import { HubApiClient, type HubShareRecord, type MatchFullDetail, type PlayerDataset } from '../core/providers';
import { gameDataService } from '../core/services/game-data';
import { PluginEngine } from '../core/plugins/engine';
import type { PluginConfig, RenderResult } from '../core/plugins/types';
import { getPositionName, getQueueName } from '../constants/game-dict';
import {
  getLigneClaireChartPalette,
  getLigneClaireTokens,
  harmonizeLigneClaireColor,
} from '../assets/ligne-claire';
import BaseChart from '../components/ui/BaseChart.vue';

const route = useRoute();
const api = new HubApiClient({ useCookies: false });

const loading = ref(true);
const errorMsg = ref('');
const share = ref<HubShareRecord | null>(null);
const copiedJson = ref(false);
const isDark = ref(false);

const comparePalette = computed(() => getLigneClaireChartPalette(isDark.value));

const shareKindLabel = computed(() => {
  if (!share.value) return '';
  if (share.value.kind === 'match') return '对局简报';
  if (share.value.kind === 'plugin') return '插件配置';
  if (share.value.kind === 'compare') return '多人对比';
  return share.value.kind;
});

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
  const tokens = getLigneClaireTokens(isDark.value);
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
        smooth: 0.2,
        symbol: 'circle',
        symbolSize: 5,
        showSymbol: false,
        lineStyle: { width: 2, color: tokens.cobalt },
        itemStyle: { color: tokens.cobalt, borderColor: tokens.ink, borderWidth: 1 },
        areaStyle: { opacity: 0.14, color: tokens.cobalt },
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
  const palette = getLigneClaireChartPalette(isDark.value);
  return {
    color: palette,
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
        areaStyle: { opacity: 0.14 },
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
