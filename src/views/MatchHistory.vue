<!-- src/views/MatchHistory.vue -->
<template>
  <div class="min-h-full md:h-full flex flex-col md:flex-row gap-4 relative md:min-h-0">
    <!-- 左侧：筛选边栏 -->
    <aside class="w-full md:w-52 xl:w-56 shrink-0 flex flex-col gap-3.5">
      <div class="ui-card overflow-visible flex flex-col">
        <div class="lc-panel-header rounded-t-[5px]">
          <div class="flex items-center gap-2">
            <Filter class="w-3.5 h-3.5 text-lc-cobalt" />
            <h3 class="text-sm font-bold tracking-tight text-lc-text">战绩筛选</h3>
          </div>
          <span
            v-if="activeFilterCount > 0"
            class="lc-badge lc-badge-cobalt lc-tabular"
          >
            {{ activeFilterCount }} 项
          </span>
        </div>

        <div class="p-3.5 flex flex-col gap-3.5">
          <!-- 游戏模式 -->
          <div>
            <label class="block text-xs font-medium text-lc-text-secondary mb-1.5">游戏模式</label>
            <div class="relative">
              <select
                v-model="filters.queueId"
                @change="handleFilterChange"
                class="ui-select appearance-none pr-8 text-xs"
              >
                <option :value="0">所有模式</option>
                <option v-for="(name, id) in QUEUE_TYPES" :key="id" :value="Number(id)">{{ name }}</option>
              </select>
              <ChevronDown class="w-3.5 h-3.5 absolute right-2.5 top-1/2 -translate-y-1/2 text-lc-muted pointer-events-none" />
            </div>
          </div>

          <!-- 分路位置 -->
          <div>
            <label class="block text-xs font-medium text-lc-text-secondary mb-1.5">分路位置</label>
            <div class="grid grid-cols-3 gap-1 bg-lc-surface-alt p-1 rounded-[4px] border border-lc-ink-subtle">
              <button
                v-for="role in roles"
                :key="role.id"
                type="button"
                @click="filters.position = role.id; handleFilterChange()"
                class="flex items-center justify-center py-1.5 rounded-[3px] text-xs transition-colors cursor-pointer"
                :class="
                  filters.position === role.id
                    ? 'bg-lc-cobalt text-lc-cobalt-ink font-semibold'
                    : 'text-lc-text-secondary font-medium hover:bg-lc-recessed hover:text-lc-text'
                "
              >
                {{ role.name }}
              </button>
            </div>
          </div>

          <!-- 使用英雄 -->
          <div class="relative">
            <label class="block text-xs font-medium text-lc-text-secondary mb-1.5">使用英雄</label>

            <button
              type="button"
              @click="showChampSelect = !showChampSelect"
              class="ui-select flex items-center justify-between gap-2 text-xs text-left"
            >
              <span class="flex items-center gap-2 min-w-0">
                <img
                  v-if="filters.championId > 0"
                  :src="gameDataService.getChampionIcon(filters.championId)"
                  class="w-4.5 h-4.5 rounded-[3px] border border-lc-ink-subtle bg-lc-recessed object-cover shrink-0"
                  @error="(e) => ((e.target as HTMLImageElement).style.display = 'none')"
                />
                <span class="truncate">{{ getSelectedChampName() }}</span>
              </span>
              <ChevronDown
                class="w-3.5 h-3.5 text-lc-muted shrink-0 transition-transform"
                :class="{ 'rotate-180': showChampSelect }"
              />
            </button>

            <div v-if="showChampSelect" @click="showChampSelect = false" class="fixed inset-0 z-40"></div>

            <div
              v-if="showChampSelect"
              class="absolute left-0 right-0 z-50 mt-1.5 bg-lc-surface border border-lc-ink rounded-[6px] lc-shadow-float overflow-hidden"
            >
              <div class="p-2 border-b border-lc-ink-subtle bg-lc-surface-alt">
                <div class="relative">
                  <Search class="w-3.5 h-3.5 absolute left-2.5 top-1/2 -translate-y-1/2 text-lc-muted pointer-events-none" />
                  <input
                    v-model="champSearchQuery"
                    placeholder="搜索英雄名称..."
                    class="ui-input pl-7 pr-2 py-1 text-xs"
                  />
                </div>
              </div>
              <div class="max-h-52 overflow-y-auto ui-scrollbar p-1 flex flex-col gap-0.5">
                <button
                  type="button"
                  @click="selectChamp(0)"
                  class="w-full px-2.5 py-1.5 rounded-[4px] text-xs font-medium cursor-pointer flex items-center gap-2 text-left transition-colors"
                  :class="
                    filters.championId === 0
                      ? 'bg-lc-cobalt-soft text-lc-cobalt font-semibold'
                      : 'text-lc-text hover:bg-lc-surface-alt'
                  "
                >
                  <span class="w-6 h-6 rounded-[4px] border border-lc-ink-subtle bg-lc-recessed flex items-center justify-center text-[10px] font-semibold text-lc-muted shrink-0">
                    全
                  </span>
                  <span>所有英雄</span>
                </button>
                <button
                  v-for="champ in filteredChamps"
                  :key="champ.id"
                  type="button"
                  @click="selectChamp(champ.id)"
                  class="w-full px-2.5 py-1.5 rounded-[4px] text-xs font-medium cursor-pointer flex items-center gap-2 text-left transition-colors"
                  :class="
                    filters.championId === champ.id
                      ? 'bg-lc-cobalt-soft text-lc-cobalt font-semibold'
                      : 'text-lc-text hover:bg-lc-surface-alt'
                  "
                >
                  <img
                    :src="gameDataService.getChampionIcon(champ.id)"
                    class="w-6 h-6 rounded-[4px] border border-lc-ink-subtle bg-lc-recessed object-cover shrink-0"
                    @error="(e) => ((e.target as HTMLImageElement).style.display = 'none')"
                  />
                  <span class="truncate">{{ champ.name }}</span>
                </button>
                <div v-if="filteredChamps.length === 0" class="px-3 py-4 text-center text-xs text-lc-muted">
                  没有匹配的英雄
                </div>
              </div>
            </div>
          </div>

          <button type="button" @click="resetFilters" class="ui-btn w-full text-xs py-1.5">
            <RotateCcw class="w-3.5 h-3.5" />
            <span>重置条件</span>
          </button>
        </div>
      </div>

      <!-- 本页胜率摘要（桌面端边栏） -->
      <div v-if="matches.length > 0" class="hidden md:flex ui-card-flat p-3.5 flex-col gap-2 bg-lc-surface">
        <div class="flex items-center justify-between text-xs">
          <span class="font-medium text-lc-text-secondary">本页概览</span>
          <span class="font-bold lc-tabular" :class="pageSummary.winRate >= 50 ? 'text-lc-sage' : 'text-lc-vermilion'">
            {{ pageSummary.winRate }}% 胜率
          </span>
        </div>
        <div class="h-1.5 w-full rounded-[2px] bg-lc-vermilion/85 overflow-hidden flex">
          <div
            class="h-full bg-lc-sage transition-all duration-300"
            :style="{ width: `${pageSummary.winRate}%` }"
          ></div>
        </div>
        <div class="flex items-center justify-between text-[11px] font-medium lc-tabular">
          <span class="text-lc-sage">{{ pageSummary.wins }} 胜</span>
          <span class="text-lc-muted">共 {{ matches.length }} 场</span>
          <span class="text-lc-vermilion">{{ pageSummary.losses }} 负</span>
        </div>
      </div>
    </aside>

    <!-- 右侧：战绩列表主画布 -->
    <main class="flex-1 flex flex-col min-w-0 min-h-112 md:min-h-0 ui-card overflow-hidden">
      <!-- 顶部翻页控制栏 -->
      <div class="lc-panel-header flex-wrap shrink-0">
        <div class="flex items-center flex-wrap gap-2.5 text-xs">
          <span class="text-lc-text-secondary">
            库中命中
            <strong class="font-bold text-lc-text lc-tabular mx-0.5">{{ totalLocalMatches }}</strong>
            场
          </span>

          <div class="h-3.5 w-px bg-lc-ink-subtle"></div>

          <div class="relative">
            <select
              v-model="pageSize"
              @change="handleFilterChange"
              class="ui-select py-1 pl-2.5 pr-7 w-auto text-xs appearance-none"
            >
              <option :value="10">每页 10 场</option>
              <option :value="20">每页 20 场</option>
              <option :value="50">每页 50 场</option>
              <option :value="100">每页 100 场</option>
              <option :value="200">每页 200 场</option>
            </select>
            <ChevronDown class="w-3.5 h-3.5 absolute right-2 top-1/2 -translate-y-1/2 text-lc-muted pointer-events-none" />
          </div>
        </div>

        <!-- 翻页按钮 -->
        <div class="flex items-center gap-2">
          <button
            type="button"
            @click="handlePrevPage"
            :disabled="currentPage === 1 || isPageLoading"
            class="ui-btn-icon w-7 h-7"
            title="上一页"
          >
            <ChevronLeft class="w-4 h-4" />
          </button>

          <span class="text-xs font-semibold text-lc-text lc-tabular min-w-14 text-center">
            {{ currentPage }} <span class="text-lc-muted font-normal">/ {{ totalPages || 1 }}</span>
          </span>

          <button
            type="button"
            @click="handleNextPage"
            :disabled="(currentPage >= totalPages && serverExhausted) || isPageLoading"
            class="ui-btn-icon w-7 h-7"
            title="下一页"
          >
            <Loader2 v-if="isPageLoading && isCloudSyncing" class="w-3.5 h-3.5 animate-spin text-lc-cobalt" />
            <ChevronRight v-else class="w-4 h-4" />
          </button>
        </div>
      </div>

      <!-- 战绩卡片滚动区（平静纸面，无噪点网点） -->
      <div class="flex-1 relative overflow-hidden flex flex-col bg-lc-canvas">
        <div class="flex-1 overflow-y-auto p-3 ui-scrollbar">
          <!-- 翻页加载遮罩（无模糊） -->
          <div
            v-if="isPageLoading && !isCloudSyncing"
            class="absolute inset-0 bg-lc-canvas/80 z-10 flex items-center justify-center"
          >
            <div class="ui-card lc-shadow-float px-4 py-2 flex items-center gap-2">
              <Loader2 class="w-4 h-4 text-lc-cobalt animate-spin" />
              <span class="text-xs font-semibold text-lc-text">正在检索战绩档案...</span>
            </div>
          </div>

          <!-- 空列表状态 -->
          <div
            v-if="matches.length === 0 && !isPageLoading"
            class="h-full min-h-64 flex flex-col items-center justify-center text-center p-6"
          >
            <div class="w-11 h-11 rounded-[6px] border border-lc-ink-subtle bg-lc-surface flex items-center justify-center mb-3 text-lc-muted">
              <ScrollText class="w-5 h-5" />
            </div>
            <p class="text-sm font-bold text-lc-text">目前没有符合条件的战绩</p>
            <p class="text-xs text-lc-muted mt-1 max-w-md leading-relaxed">
              {{ userStore.isHubMode ? '请放宽左侧筛选条件，或在桌面端同步更多历史战绩至云端。' : '您可以放宽筛选条件，或点击右上角向后翻页让引擎向服务器深度检索。' }}
            </p>
          </div>

          <!-- 战绩条目列表 -->
          <div class="flex flex-col gap-2">
            <article
              v-for="(match, index) in matches"
              :key="`${match.platform_id}_${match.game_id}`"
              class="rounded-[6px] border border-lc-ink bg-lc-surface overflow-hidden transition-colors"
            >
              <!-- 折叠态战绩行 -->
              <div
                class="relative flex items-center flex-wrap 2xl:flex-nowrap py-2.5 pl-4 pr-2.5 xl:pr-3 2xl:pr-4 gap-2 xl:gap-2.5 2xl:gap-4 cursor-pointer transition-colors"
                :class="expandedIndex === index ? 'bg-lc-surface-alt' : 'hover:bg-lc-surface-alt'"
                @click="toggleExpand(index, match)"
              >
                <!-- 左侧胜负细色条 -->
                <div
                  class="absolute left-0 top-0 bottom-0 w-[3px]"
                  :class="match.win ? 'bg-lc-sage' : 'bg-lc-vermilion'"
                ></div>

                <!-- 列 1：胜负与模式时长 -->
                <div class="flex flex-col w-20 shrink-0">
                  <span
                    class="font-bold text-sm tracking-tight"
                    :class="match.win ? 'text-lc-sage' : 'text-lc-vermilion'"
                  >
                    {{ match.win ? '胜利' : '失败' }}
                  </span>
                  <span class="text-lc-text-secondary text-[11px] font-medium truncate mt-0.5">
                    {{ getQueueName(match.queue_id, match.game_mode) }}
                  </span>
                  <div class="w-6 h-px bg-lc-ink-subtle my-1"></div>
                  <span class="text-lc-muted text-[10px] lc-tabular">{{ formatTimeAgo(match.game_creation) }}</span>
                  <span class="text-lc-text-secondary text-[10px] font-medium lc-tabular">
                    {{ formatDuration(match.game_duration) }}
                  </span>
                </div>

                <!-- 列 2：英雄头像 + 召唤师技能 + 符文 -->
                <div class="flex items-center gap-1 shrink-0">
                  <div class="relative shrink-0">
                    <div class="w-10 h-10 rounded-[5px] border border-lc-ink bg-lc-recessed overflow-hidden">
                      <img
                        :src="gameDataService.getChampionIcon(match.champion_id)"
                        class="w-full h-full object-cover"
                        @error="(e) => ((e.target as HTMLImageElement).style.display = 'none')"
                      />
                    </div>
                    <span
                      class="absolute -bottom-1 -right-1 bg-lc-ochre text-lc-ochre-ink text-[9px] font-bold lc-tabular px-1 py-px rounded-[3px] border border-lc-ink leading-none"
                    >
                      {{ match.champ_level }}
                    </span>
                  </div>

                  <div v-if="match.spell1_id" class="flex flex-col gap-0.5 shrink-0">
                    <div class="w-4.5 h-4.5 rounded-[3px] border border-lc-ink-subtle bg-lc-recessed overflow-hidden flex items-center justify-center">
                      <img
                        v-if="gameDataService.getSpellIcon(match.spell1_id)"
                        :src="gameDataService.getSpellIcon(match.spell1_id)"
                        class="w-full h-full object-cover"
                        @error="(e) => ((e.target as HTMLImageElement).style.display = 'none')"
                      />
                    </div>
                    <div class="w-4.5 h-4.5 rounded-[3px] border border-lc-ink-subtle bg-lc-recessed overflow-hidden flex items-center justify-center">
                      <img
                        v-if="gameDataService.getSpellIcon(match.spell2_id)"
                        :src="gameDataService.getSpellIcon(match.spell2_id)"
                        class="w-full h-full object-cover"
                        @error="(e) => ((e.target as HTMLImageElement).style.display = 'none')"
                      />
                    </div>
                  </div>

                  <div v-if="match.perk0" class="flex flex-col gap-0.5 shrink-0">
                    <div class="w-4.5 h-4.5 rounded-full border border-lc-ink-subtle bg-lc-recessed overflow-hidden flex items-center justify-center">
                      <img
                        v-if="gameDataService.getPerkIcon(match.perk0)"
                        :src="gameDataService.getPerkIcon(match.perk0)"
                        class="w-3.5 h-3.5 object-contain"
                        @error="(e) => ((e.target as HTMLImageElement).style.display = 'none')"
                      />
                    </div>
                    <div class="w-4.5 h-4.5 rounded-full border border-lc-ink-subtle bg-lc-recessed overflow-hidden flex items-center justify-center">
                      <img
                        v-if="gameDataService.getPerkIcon(match.perk_sub_style)"
                        :src="gameDataService.getPerkIcon(match.perk_sub_style)"
                        class="w-3 h-3 object-contain opacity-80"
                        @error="(e) => ((e.target as HTMLImageElement).style.display = 'none')"
                      />
                    </div>
                  </div>
                </div>

                <!-- 列 3：KDA -->
                <div class="flex flex-col w-21 2xl:w-24 items-center text-center shrink-0">
                  <div class="text-sm 2xl:text-[15px] font-bold text-lc-text lc-tabular tracking-tight">
                    <span>{{ match.kills }}</span>
                    <span class="text-lc-muted font-normal mx-0.5">/</span>
                    <span class="text-lc-vermilion">{{ match.deaths }}</span>
                    <span class="text-lc-muted font-normal mx-0.5">/</span>
                    <span>{{ match.assists }}</span>
                  </div>
                  <span
                    class="mt-0.5 text-[11px] font-semibold lc-tabular"
                    :class="
                      Number(match.kda || 0) >= 4
                        ? 'text-lc-sage'
                        : Number(match.kda || 0) >= 3
                          ? 'text-lc-cobalt'
                          : 'text-lc-muted'
                    "
                  >
                    {{ Number(match.kda || 0).toFixed(2) }} KDA
                  </span>
                </div>

                <!-- 列 4：战斗微指标（宽屏展示） -->
                <div class="hidden 2xl:flex flex-col w-28 text-[11px] gap-1 border-l border-lc-ink-subtle pl-3 shrink-0">
                  <div class="flex justify-between items-center">
                    <span class="text-lc-muted">参团率</span>
                    <span class="font-semibold text-lc-vermilion lc-tabular">
                      {{ Math.round((match.kill_participation_rate || 0) * 100) }}%
                    </span>
                  </div>
                  <div class="flex justify-between items-center">
                    <span class="text-lc-muted">视野分</span>
                    <span class="font-semibold text-lc-text lc-tabular">{{ match.vision_score || 0 }}</span>
                  </div>
                  <div class="flex justify-between items-center">
                    <span class="text-lc-muted">总补刀</span>
                    <span class="font-semibold text-lc-text lc-tabular">
                      {{ (match.total_minions_killed || 0) + (match.neutral_minions_killed || 0) }}
                    </span>
                  </div>
                </div>

                <!-- 列 5：6+1 装备格 -->
                <div class="flex items-center gap-0.5 ml-auto shrink-0">
                  <div class="grid grid-cols-3 sm:grid-cols-6 gap-0.5">
                    <div
                      v-for="i in 6"
                      :key="i"
                      class="w-6 h-6 2xl:w-6.5 2xl:h-6.5 rounded-[4px] border border-lc-ink-subtle bg-lc-recessed overflow-hidden shrink-0"
                    >
                      <img
                        v-if="match[`item${i - 1}`]"
                        :src="gameDataService.getItemIcon(match[`item${i - 1}`])"
                        class="w-full h-full object-cover"
                        @error="(e) => ((e.target as HTMLImageElement).style.display = 'none')"
                      />
                    </div>
                  </div>
                  <div
                    class="w-6 h-6 2xl:w-6.5 2xl:h-6.5 rounded-full border overflow-hidden shrink-0 ml-0.5 bg-lc-recessed"
                    :class="match.item6 ? 'border-lc-ochre/70' : 'border-lc-ink-subtle'"
                  >
                    <img
                      v-if="match.item6"
                      :src="gameDataService.getItemIcon(match.item6)"
                      class="w-full h-full object-cover"
                      @error="(e) => ((e.target as HTMLImageElement).style.display = 'none')"
                    />
                  </div>
                </div>

                <!-- 列 6：展开指示 -->
                <ChevronDown
                  class="w-4 h-4 text-lc-muted shrink-0 transition-transform duration-200"
                  :class="{ 'rotate-180 text-lc-cobalt': expandedIndex === index }"
                />
              </div>

              <!-- 展开态对局详情 -->
              <transition name="match-expand">
                <div
                  v-if="expandedIndex === index"
                  class="border-t border-lc-ink-subtle bg-lc-surface-alt p-3 md:p-3.5 flex flex-col gap-3"
                >
                  <!-- 详情切换栏与时间线控制 -->
                  <div class="flex items-center justify-between flex-wrap gap-2 pb-2.5 border-b border-lc-ink-subtle">
                    <div class="flex items-center flex-wrap gap-1.5">
                      <button
                        type="button"
                        @click="detailTab = 'scoreboard'"
                        class="px-2.5 py-1 rounded-[4px] text-xs font-semibold border transition-colors cursor-pointer"
                        :class="
                          detailTab === 'scoreboard'
                            ? 'bg-lc-cobalt text-lc-cobalt-ink border-lc-cobalt'
                            : 'bg-lc-surface text-lc-text-secondary border-lc-ink-subtle hover:border-lc-ink hover:text-lc-text'
                        "
                      >
                        全员对局面板 ({{ expandedDetail?.participants.length || 1 }}人)
                      </button>
                      <button
                        type="button"
                        @click="detailTab = 'metrics'"
                        class="px-2.5 py-1 rounded-[4px] text-xs font-semibold border transition-colors cursor-pointer"
                        :class="
                          detailTab === 'metrics'
                            ? 'bg-lc-cobalt text-lc-cobalt-ink border-lc-cobalt'
                            : 'bg-lc-surface text-lc-text-secondary border-lc-ink-subtle hover:border-lc-ink hover:text-lc-text'
                        "
                      >
                        个人全部指标
                      </button>
                      <button
                        v-if="expandedDetail?.timeline && expandedDetail.timeline.frames.length >= 2"
                        type="button"
                        @click="detailTab = 'timeline'"
                        class="px-2.5 py-1 rounded-[4px] text-xs font-semibold border transition-colors cursor-pointer inline-flex items-center gap-1"
                        :class="
                          detailTab === 'timeline'
                            ? 'bg-lc-cobalt text-lc-cobalt-ink border-lc-cobalt'
                            : 'bg-lc-surface text-lc-text-secondary border-lc-ink-subtle hover:border-lc-ink hover:text-lc-text'
                        "
                      >
                        <TrendingUp class="w-3.5 h-3.5" />
                        <span>时间线走势</span>
                      </button>
                    </div>

                    <div class="flex items-center flex-wrap gap-2 text-[11px]">
                      <span
                        v-if="expandedDetail?.match_info.game_version"
                        class="text-lc-muted lc-tabular"
                      >
                        v{{ expandedDetail.match_info.game_version }}
                      </span>

                      <template v-if="expandedDetail?.timeline">
                        <span class="lc-badge lc-badge-sage lc-tabular">
                          已存时间线 · {{ expandedDetail.timeline.frames.length }}帧 / {{ expandedDetail.timeline.key_events.length }}事件
                        </span>
                        <button
                          v-if="(expandedDetail.timeline.schema_version || 1) < 2 && !userStore.isHubMode && userStore.isLcuConnected && match.platform_id !== 'LEGACY'"
                          type="button"
                          @click="handleFetchTimeline(match, true)"
                          :disabled="isTimelineLoading"
                          class="ui-btn py-1 px-2 text-[11px]"
                          title="重新拉取新版时间线以补齐眼位、出装、坐标与致死伤害来源"
                        >
                          <Loader2 v-if="isTimelineLoading" class="w-3 h-3 animate-spin" />
                          <span>{{ isTimelineLoading ? '升级中...' : '升级新版时间线' }}</span>
                        </button>
                      </template>

                      <button
                        v-else-if="!userStore.isHubMode && userStore.isLcuConnected && match.platform_id !== 'LEGACY'"
                        type="button"
                        @click="handleFetchTimeline(match, false)"
                        :disabled="isTimelineLoading"
                        class="ui-btn ui-btn-ochre py-1 px-2.5 text-xs"
                      >
                        <Loader2 v-if="isTimelineLoading" class="w-3.5 h-3.5 animate-spin" />
                        <Activity v-else class="w-3.5 h-3.5" />
                        <span>{{ isTimelineLoading ? '拉取中...' : '拉取时间线' }}</span>
                      </button>
                    </div>
                  </div>

                  <!-- 详情加载中 -->
                  <div
                    v-if="isDetailLoading"
                    class="py-8 flex items-center justify-center gap-2 text-xs font-medium text-lc-muted"
                  >
                    <Loader2 class="w-4 h-4 animate-spin text-lc-cobalt" />
                    <span>正在加载完整对局数据...</span>
                  </div>

                  <!-- Tab 1：10人蓝红双方战绩面板 -->
                  <div
                    v-else-if="detailTab === 'scoreboard' && expandedDetail"
                    class="grid grid-cols-1 gap-3"
                  >
                    <section
                      v-for="teamGroup in groupedParticipants"
                      :key="teamGroup.teamId"
                      class="rounded-[6px] border border-lc-ink-subtle overflow-hidden bg-lc-surface"
                    >
                      <!-- 阵营顶条 -->
                      <div
                        class="px-3 py-2 border-b border-lc-ink-subtle flex flex-wrap items-center justify-between gap-2"
                        :class="teamGroup.teamId === 100 ? 'bg-lc-cobalt-soft' : 'bg-lc-vermilion-soft'"
                      >
                        <div class="flex items-center gap-2 text-xs">
                          <span
                            class="w-2 h-2 rounded-[2px] shrink-0"
                            :class="teamGroup.teamId === 100 ? 'bg-lc-cobalt' : 'bg-lc-vermilion'"
                          ></span>
                          <span
                            class="font-bold"
                            :class="teamGroup.teamId === 100 ? 'text-lc-cobalt' : 'text-lc-vermilion'"
                          >
                            {{ teamGroup.teamId === 100 ? '蓝色方' : teamGroup.teamId === 200 ? '红色方' : `队伍 ${teamGroup.teamId}` }}
                          </span>
                          <span
                            class="lc-badge"
                            :class="teamGroup.win ? 'lc-badge-sage' : 'lc-badge-vermilion'"
                          >
                            {{ teamGroup.win ? '胜利' : '失败' }}
                          </span>
                        </div>

                        <div class="flex items-center flex-wrap gap-3 text-[11px] text-lc-text-secondary lc-tabular">
                          <span>击杀 <strong class="text-lc-text">{{ teamGroup.totalKills }}</strong></span>
                          <span>经济 <strong class="text-lc-text">{{ formatCompact(teamGroup.totalGold) }}</strong></span>
                          <span>总伤 <strong class="text-lc-text">{{ formatCompact(teamGroup.totalDamage) }}</strong></span>
                          <template v-if="teamGroup.teamObj">
                            <span class="hidden sm:inline text-lc-muted">
                              塔 {{ teamGroup.teamObj.tower?.kills || 0 }} · 龙 {{ teamGroup.teamObj.dragon?.kills || 0 }} · 男爵 {{ teamGroup.teamObj.baron?.kills || 0 }}
                            </span>
                          </template>
                        </div>
                      </div>

                      <!-- 队员列表（细线分隔） -->
                      <div class="divide-y divide-lc-ink-subtle">
                        <div
                          v-for="p in teamGroup.players"
                          :key="p.puuid || p.participant_id"
                          class="px-2.5 py-2 flex flex-wrap xl:flex-nowrap items-center gap-1.5 2xl:gap-2.5 text-xs transition-colors"
                          :class="
                            p.puuid === userStore.currentViewPlayer?.puuid
                              ? 'bg-lc-ochre-soft/75 border-l-[3px] border-l-lc-ochre'
                              : 'hover:bg-lc-surface-alt'
                          "
                        >
                          <!-- 英雄与玩家名 -->
                          <div class="flex items-center gap-1.5 min-w-28 flex-1">
                            <div class="relative shrink-0">
                              <div class="w-7 h-7 rounded-[4px] border border-lc-ink-subtle bg-lc-recessed overflow-hidden">
                                <img
                                  :src="gameDataService.getChampionIcon(p.champion_id)"
                                  class="w-full h-full object-cover"
                                  @error="(e) => ((e.target as HTMLImageElement).style.display = 'none')"
                                />
                              </div>
                              <span
                                v-if="p.champ_level"
                                class="absolute -bottom-1 -right-1 px-1 rounded-[2px] border border-lc-ink-subtle bg-lc-surface text-lc-text text-[8px] font-bold lc-tabular leading-tight"
                              >
                                {{ p.champ_level }}
                              </span>
                            </div>

                            <div class="min-w-0 flex-1">
                              <div class="flex items-center gap-1.5 min-w-0">
                                <span class="truncate font-semibold text-lc-text text-[11px] 2xl:text-xs">
                                  {{ p.riot_id_game_name || p.summoner_name || '未知玩家' }}
                                </span>
                                <span
                                  v-if="p.puuid === userStore.currentViewPlayer?.puuid"
                                  class="text-[10px] font-semibold text-lc-ochre shrink-0"
                                >
                                  当前
                                </span>
                              </div>
                              <div class="text-[10px] text-lc-muted truncate lc-tabular">
                                <span v-if="p.riot_id_tagline">#{{ p.riot_id_tagline }}</span>
                                <span v-if="p.position && p.position !== 'NONE' && p.position !== 'INVALID'">
                                  {{ p.riot_id_tagline ? ' · ' : '' }}{{ getPositionName(p.position) }}
                                </span>
                              </div>
                            </div>
                          </div>

                          <!-- KDA -->
                          <div class="w-15 2xl:w-18 text-center shrink-0 lc-tabular">
                            <div class="font-semibold text-lc-text text-[11px]">
                              {{ p.kills }}/<span class="text-lc-vermilion">{{ p.deaths }}</span>/{{ p.assists }}
                            </div>
                            <div class="text-[9px] text-lc-muted">
                              {{ computePlayerKda(p) }} KDA
                            </div>
                          </div>

                          <!-- 扁平伤害条 -->
                          <div class="w-19 2xl:w-26 shrink-0">
                            <div class="flex items-center justify-between text-[10px] lc-tabular mb-0.5">
                              <span class="text-lc-muted">伤</span>
                              <span class="font-semibold text-lc-text">
                                {{ formatCompact(p.total_damage_dealt_to_champions || 0) }}
                              </span>
                            </div>
                            <div class="h-1.5 w-full rounded-[2px] border border-lc-ink-subtle bg-lc-recessed overflow-hidden">
                              <div
                                class="h-full transition-all duration-300"
                                :class="teamGroup.teamId === 100 ? 'bg-lc-cobalt' : 'bg-lc-vermilion'"
                                :style="{
                                  width: `${Math.min(100, Math.round(((p.total_damage_dealt_to_champions || 0) / maxMatchDamage) * 100))}%`,
                                }"
                              ></div>
                            </div>
                          </div>

                          <!-- 经济与补刀 -->
                          <div class="w-13 2xl:w-16 text-right shrink-0 lc-tabular">
                            <div class="inline-flex items-center justify-end gap-1 text-[10px] 2xl:text-[11px] font-semibold text-lc-text">
                              <span class="w-1.5 h-1.5 rounded-full bg-lc-ochre shrink-0"></span>
                              <span>{{ formatCompact(p.gold_earned || 0) }}</span>
                            </div>
                            <div class="text-[9px] 2xl:text-[10px] text-lc-muted">
                              {{ (p.total_minions_killed || 0) + (p.neutral_minions_killed || 0) }} CS
                            </div>
                          </div>

                          <!-- 6+1 装备格 -->
                          <div class="flex items-center gap-px 2xl:gap-0.5 shrink-0">
                            <div
                              v-for="slot in [0, 1, 2, 3, 4, 5]"
                              :key="slot"
                              class="w-5 h-5 2xl:w-5.5 2xl:h-5.5 rounded-[3px] border border-lc-ink-subtle bg-lc-recessed overflow-hidden shrink-0"
                            >
                              <img
                                v-if="p[`item${slot}`] > 0"
                                :src="gameDataService.getItemIcon(p[`item${slot}`])"
                                class="w-full h-full object-cover"
                                @error="(e) => ((e.target as HTMLImageElement).style.display = 'none')"
                              />
                            </div>
                            <div
                              class="w-5 h-5 2xl:w-5.5 2xl:h-5.5 rounded-full border bg-lc-recessed overflow-hidden shrink-0 ml-0.5"
                              :class="p.item6 > 0 ? 'border-lc-ochre/70' : 'border-lc-ink-subtle'"
                            >
                              <img
                                v-if="p.item6 > 0"
                                :src="gameDataService.getItemIcon(p.item6)"
                                class="w-full h-full object-cover"
                                @error="(e) => ((e.target as HTMLImageElement).style.display = 'none')"
                              />
                            </div>
                          </div>
                        </div>
                      </div>
                    </section>
                  </div>

                  <!-- Tab 2：个人全部 215 项指标 -->
                  <div
                    v-else-if="detailTab === 'metrics'"
                    class="grid grid-cols-1 md:grid-cols-2 xl:grid-cols-3 gap-3"
                  >
                    <div
                      v-for="(metrics, categoryName) in getCategorizedMetrics(match)"
                      :key="categoryName"
                      class="ui-card-flat p-3 bg-lc-surface flex flex-col gap-2"
                    >
                      <div class="flex items-center justify-between border-b border-lc-ink-subtle pb-1.5">
                        <h4 class="text-xs font-semibold text-lc-text">{{ categoryName }}</h4>
                        <span class="text-[10px] text-lc-muted lc-tabular">{{ metrics.length }}</span>
                      </div>
                      <div class="grid grid-cols-2 gap-x-3 gap-y-1.5">
                        <div
                          v-for="item in metrics"
                          :key="item.label"
                          class="flex justify-between items-center gap-1 text-[11px]"
                        >
                          <span class="text-lc-muted truncate" :title="item.label">{{ item.label }}</span>
                          <span class="font-semibold text-lc-text lc-tabular shrink-0">{{ formatValue(item.val) }}</span>
                        </div>
                      </div>
                    </div>
                  </div>

                  <!-- Tab 3：时间线经济差、资源团与关键节点 -->
                  <div
                    v-else-if="detailTab === 'timeline' && expandedDetail?.timeline"
                    class="flex flex-col gap-3"
                  >
                    <!-- 节奏快览条 -->
                    <div
                      v-if="expandedTimelineAnalysis?.overview"
                      class="grid grid-cols-1 sm:grid-cols-3 gap-2 text-xs"
                    >
                      <div class="ui-card-flat p-2.5 bg-lc-surface flex flex-col gap-0.5">
                        <span class="text-[10px] text-lc-muted">经济极值</span>
                        <div class="font-semibold lc-tabular text-lc-text flex items-center gap-2 flex-wrap">
                          <span class="text-lc-cobalt">
                            <template v-if="expandedTimelineAnalysis.overview.maxBlueLead.goldDiffBlue > 0">
                              蓝 +{{ expandedTimelineAnalysis.overview.maxBlueLead.goldDiffBlue.toLocaleString() }} ({{ expandedTimelineAnalysis.overview.maxBlueLead.mmSs }})
                            </template>
                            <template v-else>蓝 未领先</template>
                          </span>
                          <span class="text-lc-ink-subtle">/</span>
                          <span class="text-lc-vermilion">
                            <template v-if="expandedTimelineAnalysis.overview.maxRedLead.goldDiffBlue < 0">
                              红 +{{ Math.abs(expandedTimelineAnalysis.overview.maxRedLead.goldDiffBlue).toLocaleString() }} ({{ expandedTimelineAnalysis.overview.maxRedLead.mmSs }})
                            </template>
                            <template v-else>红 未领先</template>
                          </span>
                        </div>
                      </div>

                      <div class="ui-card-flat p-2.5 bg-lc-surface flex flex-col gap-0.5">
                        <span class="text-[10px] text-lc-muted">一血节点</span>
                        <div v-if="expandedTimelineAnalysis.overview.firstBlood" class="font-semibold text-lc-text truncate">
                          <span class="lc-tabular text-lc-ochre mr-1">{{ expandedTimelineAnalysis.overview.firstBlood.mmSs }}</span>
                          <span>{{ expandedTimelineAnalysis.overview.firstBlood.killer?.name || '未知' }}</span>
                          <span class="text-lc-muted mx-1">击杀</span>
                          <span>{{ expandedTimelineAnalysis.overview.firstBlood.victim?.name || '未知' }}</span>
                          <span v-if="expandedTimelineAnalysis.overview.firstBlood.solo" class="lc-badge lc-badge-ochre ml-1">单杀</span>
                        </div>
                        <div v-else class="text-lc-muted">无击杀记录</div>
                      </div>

                      <div class="ui-card-flat p-2.5 bg-lc-surface flex flex-col gap-0.5">
                        <span class="text-[10px] text-lc-muted">对线期概览</span>
                        <div class="font-semibold text-lc-text truncate" :title="expandedTimelineAnalysis.overview.laningHeadline">
                          {{ expandedTimelineAnalysis.overview.laningHeadline || `资源团 ${expandedTimelineAnalysis.objectives.totalFights} 场` }}
                        </div>
                      </div>
                    </div>

                    <!-- 经济差曲线 -->
                    <div v-if="timelineOption" class="ui-card-flat p-3.5 bg-lc-surface">
                      <div class="flex items-center justify-between flex-wrap gap-2 mb-2">
                        <div class="flex items-center gap-2">
                          <TrendingUp class="w-4 h-4 text-lc-cobalt" />
                          <span class="text-xs font-bold text-lc-text">全队经济差走势（蓝方视角）</span>
                        </div>
                        <div class="flex items-center gap-2 text-[11px] font-medium">
                          <span class="text-lc-cobalt">蓝方领先</span>
                          <span class="text-lc-ink-subtle">/</span>
                          <span class="text-lc-vermilion">红方领先</span>
                        </div>
                      </div>
                      <div class="relative h-52 w-full">
                        <BaseChart :option="timelineOption" />
                      </div>
                    </div>

                    <!-- 经济拐点 Top 3 -->
                    <div
                      v-if="expandedTimelineAnalysis?.turningPoints?.turningPoints?.length"
                      class="ui-card-flat p-3.5 bg-lc-surface flex flex-col gap-2"
                    >
                      <div class="flex items-center justify-between">
                        <span class="text-xs font-bold text-lc-text">经济拐点 Top 3</span>
                        <span class="text-[11px] text-lc-muted">最大单段经济差波动归因</span>
                      </div>
                      <div class="grid grid-cols-1 lg:grid-cols-3 gap-2">
                        <div
                          v-for="tp in expandedTimelineAnalysis.turningPoints.turningPoints"
                          :key="tp.rank"
                          class="rounded-[4px] border border-lc-ink-subtle bg-lc-surface-alt p-2.5 flex flex-col gap-1 text-xs"
                        >
                          <div class="flex items-center justify-between gap-2">
                            <span class="lc-tabular font-bold text-lc-text">
                              #{{ tp.rank }} · {{ tp.startMmSs }}-{{ tp.endMmSs }}
                            </span>
                            <span
                              class="lc-badge lc-tabular"
                              :class="tp.beneficiaryTeam === 100 ? 'lc-badge-cobalt' : 'lc-badge-vermilion'"
                            >
                              {{ tp.beneficiaryTeam === 100 ? '蓝' : '红' }} +{{ Math.abs(tp.goldSwingBlue).toLocaleString() }}G
                            </span>
                          </div>
                          <div class="text-[11px] text-lc-text-secondary leading-relaxed">
                            {{ tp.summary }}
                          </div>
                        </div>
                      </div>
                    </div>

                    <!-- 资源团聚类卡片 -->
                    <div
                      v-if="expandedTimelineAnalysis?.objectives?.fights?.length"
                      class="ui-card-flat p-3.5 bg-lc-surface flex flex-col gap-2.5"
                    >
                      <div class="flex items-center justify-between flex-wrap gap-2">
                        <span class="text-xs font-bold text-lc-text">资源团复盘节点（±45s 空间聚类）</span>
                        <span class="text-[11px] text-lc-muted lc-tabular">
                          共 {{ expandedTimelineAnalysis.objectives.totalFights }} 场 · 爆发团战 {{ expandedTimelineAnalysis.objectives.contestedFights }} 场
                        </span>
                      </div>

                      <div class="grid grid-cols-1 xl:grid-cols-2 gap-2.5">
                        <div
                          v-for="fight in expandedTimelineAnalysis.objectives.fights"
                          :key="fight.fightIndex"
                          class="rounded-[5px] border border-lc-ink-subtle bg-lc-surface-alt p-2.5 flex flex-col gap-1.5 text-xs"
                        >
                          <div class="flex items-center justify-between flex-wrap gap-1.5">
                            <div class="flex items-center gap-1.5 flex-wrap">
                              <span class="lc-badge lc-tabular font-bold bg-lc-surface border border-lc-ink-subtle text-lc-text">
                                {{ fight.mmSs }}
                              </span>
                              <span
                                class="lc-badge"
                                :class="fight.securedByTeam === 100 ? 'lc-badge-cobalt' : 'lc-badge-vermilion'"
                              >
                                {{ fight.securedByTeam === 100 ? '蓝方' : '红方' }} · {{ fight.objectiveLabel }}
                                <template v-if="fight.splitNote"> ({{ fight.splitNote }})</template>
                              </span>
                              <span
                                class="lc-badge"
                                :class="fight.contested ? 'lc-badge-ochre' : ''"
                              >
                                {{ fight.contested ? `击杀 蓝${fight.killsBlue}-红${fight.killsRed}` : '无伤控图' }}
                              </span>
                            </div>
                            <span
                              v-if="Math.abs(fight.goldSwingBlue) >= 200"
                              class="text-[11px] font-bold lc-tabular"
                              :class="fight.goldSwingBlue >= 0 ? 'text-lc-cobalt' : 'text-lc-vermilion'"
                            >
                              {{ fight.goldSwingBlue >= 0 ? `蓝 +${fight.goldSwingBlue}` : `红 +${Math.abs(fight.goldSwingBlue)}` }}G
                            </span>
                          </div>

                          <div class="text-[11px] text-lc-text-secondary flex flex-wrap gap-x-3 gap-y-1 lc-tabular">
                            <span v-if="fight.preFightVision.blueWardsPlaced + fight.preFightVision.redWardsPlaced + fight.preFightVision.blueWardsKilled + fight.preFightVision.redWardsKilled > 0">
                              团前60s视野：蓝插{{ fight.preFightVision.blueWardsPlaced }}(真{{ fight.preFightVision.blueControlWards }})/排{{ fight.preFightVision.blueWardsKilled }} vs 红插{{ fight.preFightVision.redWardsPlaced }}(真{{ fight.preFightVision.redControlWards }})/排{{ fight.preFightVision.redWardsKilled }}
                            </span>
                            <span v-if="fight.blueCompletedItems + fight.redCompletedItems > 0">
                              成装数 蓝{{ fight.blueCompletedItems }}-红{{ fight.redCompletedItems }}
                            </span>
                          </div>

                          <div v-if="fight.firstDeath" class="text-[11px] text-lc-text flex flex-wrap items-center gap-1">
                            <span class="text-lc-vermilion font-semibold">先手阵亡</span>
                            <span class="lc-tabular text-lc-muted">{{ fight.firstDeath.mmSs }}</span>
                            <span class="font-semibold">{{ fight.firstDeath.victim.name }}({{ gameDataService.getChampionName(fight.firstDeath.victim.championId) }})</span>
                            <template v-if="fight.firstDeath.topDamageSources?.length">
                              <span class="text-lc-muted">←</span>
                              <span class="text-lc-text-secondary lc-tabular">
                                {{ fight.firstDeath.topDamageSources.slice(0, 2).map((s) => `${s.championId ? gameDataService.getChampionName(s.championId) : s.sourceName} ${s.totalDamage}`).join(' + ') }}
                              </span>
                            </template>
                          </div>

                          <div v-if="fight.preFightUnspentGold?.length" class="text-[11px] text-lc-ochre lc-tabular">
                            未花金币提醒：{{ fight.preFightUnspentGold.slice(0, 2).map((u) => `${u.name}(${u.currentGold}G)`).join('、') }}
                          </div>

                          <div v-if="fight.postFightStructures?.length" class="text-[11px] text-lc-sage lc-tabular">
                            团后60s推进：{{ fight.postFightStructures.map((s) => `${s.mmSs} ${s.team === 100 ? '蓝' : '红'}${s.label}`).join(' · ') }}
                          </div>
                        </div>
                      </div>
                    </div>

                    <!-- 对线期 5/10/14 分钟对位对比 -->
                    <div
                      v-if="expandedTimelineAnalysis?.laning?.isSummonersRift && expandedTimelineAnalysis.laning.laneMatchups?.length"
                      class="ui-card-flat p-3.5 bg-lc-surface flex flex-col gap-2"
                    >
                      <div class="flex items-center justify-between flex-wrap gap-2">
                        <span class="text-xs font-bold text-lc-text">对线期对位切片（5 / 10 / 14 分钟）</span>
                        <span class="text-[11px] text-lc-muted lc-tabular">
                          镀层 蓝 {{ expandedTimelineAnalysis.laning.turretPlates.blueTotal }} - {{ expandedTimelineAnalysis.laning.turretPlates.redTotal }} 红
                        </span>
                      </div>
                      <div class="divide-y divide-lc-ink-subtle border border-lc-ink-subtle rounded-[4px] overflow-hidden">
                        <div
                          v-for="lm in expandedTimelineAnalysis.laning.laneMatchups"
                          :key="lm.position"
                          class="px-2.5 py-2 bg-lc-surface-alt flex flex-wrap items-center justify-between gap-2 text-[11px]"
                        >
                          <div class="flex items-center gap-2 min-w-44">
                            <span class="lc-badge w-10 justify-center shrink-0">{{ getPositionName(lm.position) }}</span>
                            <img :src="gameDataService.getChampionIcon(lm.blue.championId)" class="w-5 h-5 rounded-[3px] border border-lc-cobalt/50" />
                            <span class="font-semibold text-lc-cobalt truncate max-w-20">{{ lm.blue.name }}</span>
                            <span class="text-lc-muted">vs</span>
                            <img :src="gameDataService.getChampionIcon(lm.red.championId)" class="w-5 h-5 rounded-[3px] border border-lc-vermilion/50" />
                            <span class="font-semibold text-lc-vermilion truncate max-w-20">{{ lm.red.name }}</span>
                          </div>
                          <div class="flex items-center flex-wrap gap-2 lc-tabular">
                            <span
                              v-for="sn in lm.snapshots"
                              :key="sn.minute"
                              class="px-1.5 py-0.5 rounded-[3px] bg-lc-surface border border-lc-ink-subtle"
                            >
                              {{ sn.minute }}m:
                              <strong :class="sn.goldDiff >= 0 ? 'text-lc-cobalt' : 'text-lc-vermilion'">
                                {{ sn.goldDiff >= 0 ? `+${sn.goldDiff}` : sn.goldDiff }}G
                              </strong>
                              <span class="text-lc-muted ml-1">({{ sn.csDiff >= 0 ? `+${sn.csDiff}` : sn.csDiff }}刀)</span>
                            </span>
                            <span v-if="lm.blueLv6MmSs || lm.redLv6MmSs" class="text-lc-muted">
                              6级 {{ lm.blueLv6MmSs || '-' }}/{{ lm.redLv6MmSs || '-' }}
                            </span>
                          </div>
                        </div>
                      </div>
                    </div>

                    <!-- 当前视角玩家出装与等级节点 -->
                    <div
                      v-if="expandedTimelineAnalysis?.playerPacing && (expandedTimelineAnalysis.playerPacing.itemTimings.length > 0 || expandedTimelineAnalysis.playerPacing.levelMilestones.length > 0)"
                      class="ui-card-flat p-3.5 bg-lc-surface flex flex-col gap-2"
                    >
                      <div class="flex items-center justify-between flex-wrap gap-2">
                        <span class="text-xs font-bold text-lc-text">
                          个人成装与等级节奏 · {{ expandedTimelineAnalysis.playerPacing.player.name }}
                        </span>
                        <span class="text-[11px] text-lc-muted lc-tabular">
                          真眼 {{ expandedTimelineAnalysis.playerPacing.controlWardsBought }} 个
                          <template v-if="expandedTimelineAnalysis.playerPacing.firstCoreItemMmSs">
                            · 首件成装 {{ expandedTimelineAnalysis.playerPacing.firstCoreItemMmSs }}
                          </template>
                        </span>
                      </div>
                      <div v-if="expandedTimelineAnalysis.playerPacing.itemTimings.length > 0" class="flex flex-wrap items-center gap-2">
                        <div
                          v-for="(it, idx) in expandedTimelineAnalysis.playerPacing.itemTimings"
                          :key="`${it.timestampMs}-${it.itemId}-${idx}`"
                          class="inline-flex items-center gap-1.5 px-2 py-1 rounded-[4px] border border-lc-ink-subtle bg-lc-surface-alt text-[11px]"
                        >
                          <img
                            :src="gameDataService.getItemIcon(it.itemId)"
                            class="w-4.5 h-4.5 rounded-[3px] border border-lc-ink-subtle object-cover"
                            @error="(e) => ((e.target as HTMLImageElement).style.display = 'none')"
                          />
                          <span class="font-medium text-lc-text">{{ gameDataService.getItemName(it.itemId) }}</span>
                          <span class="lc-tabular font-bold text-lc-cobalt">{{ it.mmSs }}</span>
                        </div>
                      </div>
                      <div v-if="expandedTimelineAnalysis.playerPacing.levelMilestones.length > 0" class="flex flex-wrap items-center gap-1.5 text-[11px] lc-tabular">
                        <span
                          v-for="lv in expandedTimelineAnalysis.playerPacing.levelMilestones"
                          :key="lv.level"
                          class="lc-badge"
                        >
                          Lv{{ lv.level }} @ {{ lv.mmSs }}
                          <template v-if="lv.diffVsOpponentSec != null">
                            ({{ lv.diffVsOpponentSec < 0 ? `快${Math.abs(lv.diffVsOpponentSec)}s` : lv.diffVsOpponentSec > 0 ? `慢${lv.diffVsOpponentSec}s` : '同步' }})
                          </template>
                        </span>
                      </div>
                    </div>

                    <!-- 精确 mm:ss 关键事件流 -->
                    <div v-if="timelineHighlights.length > 0" class="ui-card-flat p-3.5 bg-lc-surface">
                      <div class="flex items-center justify-between mb-2">
                        <span class="text-xs font-semibold text-lc-text">关键节奏事件（精确 mm:ss）</span>
                        <span class="text-[11px] text-lc-muted lc-tabular">
                          共 {{ expandedDetail.timeline.key_events.length }} 项
                        </span>
                      </div>
                      <div class="flex flex-wrap gap-1.5">
                        <span
                          v-for="(ev, evIdx) in timelineHighlights"
                          :key="evIdx"
                          class="lc-badge"
                          :class="ev.toneClass"
                        >
                          <span class="lc-tabular font-bold">{{ ev.mmSs }}</span>
                          <span>{{ ev.label }}</span>
                        </span>
                      </div>
                    </div>
                  </div>
                </div>
              </transition>
            </article>
          </div>

          <div
            v-if="serverExhausted && matches.length > 0 && currentPage === totalPages"
            class="py-5 text-center text-xs text-lc-muted"
          >
            — 服务器中已无更多符合当前条件的记录 —
          </div>
        </div>

        <!-- 浮动云端同步提示（柔和浮影，零模糊） -->
        <div
          v-if="isCloudSyncing"
          class="absolute bottom-5 left-1/2 -translate-x-1/2 bg-lc-surface text-lc-text border border-lc-ink text-xs font-semibold px-4 py-2 rounded-[6px] lc-shadow-float flex items-center gap-2 z-20 pointer-events-none"
        >
          <Loader2 class="w-3.5 h-3.5 animate-spin text-lc-cobalt" />
          <span>引擎正在向云端搜索更早的战绩...</span>
        </div>
      </div>
    </main>
  </div>
</template>

<script setup lang="ts">
import { ref, computed, onMounted, watch } from 'vue';
import {
  Filter,
  Search,
  ChevronDown,
  ChevronLeft,
  ChevronRight,
  ScrollText,
  Loader2,
  RotateCcw,
  Activity,
  TrendingUp,
} from 'lucide-vue-next';
import {
  dataProvider,
  type MatchFullDetail,
  type TeamRecord,
  type TimelineAnalysisBundle,
} from '../core/providers';
import { gameDataService } from '../core/services/game-data';
import { syncService } from '../core/services/sync';
import { useUserStore } from '../store/user';
import { QUEUE_TYPES, getQueueName, getPositionName } from '../constants/game-dict';
import { METRICS_MAP } from '../constants/metrics';
import BaseChart from '../components/ui/BaseChart.vue';

const userStore = useUserStore();

const isPageLoading = ref(false);
const isDetailLoading = ref(false);
const isCloudSyncing = computed(() => userStore.isSyncing);
const serverExhausted = ref(false);
const expandedIndex = ref<number | null>(null);
const expandedDetail = ref<MatchFullDetail | null>(null);
const expandedTimelineAnalysis = ref<TimelineAnalysisBundle | null>(null);
const detailTab = ref<'scoreboard' | 'metrics' | 'timeline'>('scoreboard');
const isTimelineLoading = ref(false);

const currentPage = ref(1);
const pageSize = ref(20);
const totalLocalMatches = ref(0);
const totalPages = computed(() => Math.ceil(totalLocalMatches.value / pageSize.value) || 1);

const showChampSelect = ref(false);
const champSearchQuery = ref('');
const matches = ref<any[]>([]);
const championList = computed<{ id: number; name: string }[]>(() =>
  gameDataService.getChampionList().map((c) => ({ id: c.id, name: c.name }))
);

const filters = ref({ queueId: 0, position: '', championId: 0 });
const roles = [
  { id: '', name: '全部' },
  { id: 'TOP', name: '上单' },
  { id: 'JUNGLE', name: '打野' },
  { id: 'MIDDLE', name: '中单' },
  { id: 'BOTTOM', name: '下路' },
  { id: 'UTILITY', name: '辅助' },
];

const activeFilterCount = computed(() => {
  let count = 0;
  if (filters.value.queueId > 0) count++;
  if (filters.value.position) count++;
  if (filters.value.championId > 0) count++;
  return count;
});

const pageSummary = computed(() => {
  const wins = matches.value.filter((m) => Boolean(m.win)).length;
  const losses = matches.value.length - wins;
  const winRate = matches.value.length > 0 ? Math.round((wins / matches.value.length) * 100) : 0;
  return { wins, losses, winRate };
});

const filteredChamps = computed(() => {
  const q = champSearchQuery.value.trim().toLowerCase();
  if (!q) return championList.value;
  return championList.value.filter((c) => c.name.toLowerCase().includes(q));
});

const maxMatchDamage = computed(() => {
  if (!expandedDetail.value || expandedDetail.value.participants.length === 0) return 1;
  return Math.max(
    1,
    ...expandedDetail.value.participants.map((p) => Number(p.total_damage_dealt_to_champions || 0))
  );
});

const groupedParticipants = computed(() => {
  if (!expandedDetail.value) return [];
  const teamMetaMap = new Map<number, TeamRecord>();
  for (const t of expandedDetail.value.match_info?.teams || []) {
    teamMetaMap.set(Number(t.team_id), t);
  }

  const byTeam = new Map<
    number,
    {
      teamId: number;
      win: boolean;
      totalDamage: number;
      totalKills: number;
      totalGold: number;
      teamObj?: TeamRecord;
      players: any[];
    }
  >();

  for (const p of expandedDetail.value.participants) {
    const tid = Number(p.team_id || (p.win ? 100 : 200));
    if (!byTeam.has(tid)) {
      byTeam.set(tid, {
        teamId: tid,
        win: Boolean(p.win),
        totalDamage: 0,
        totalKills: 0,
        totalGold: 0,
        teamObj: teamMetaMap.get(tid),
        players: [],
      });
    }
    const group = byTeam.get(tid)!;
    group.players.push(p);
    group.totalDamage += Number(p.total_damage_dealt_to_champions || 0);
    group.totalKills += Number(p.kills || 0);
    group.totalGold += Number(p.gold_earned || 0);
  }
  return Array.from(byTeam.values()).sort((a, b) => a.teamId - b.teamId);
});

const timelineOption = computed(() => {
  const frames = expandedDetail.value?.timeline?.frames;
  if (!frames || frames.length < 2) return null;
  return {
    tooltip: {
      trigger: 'axis',
      formatter: (params: any) => {
        const pt = Array.isArray(params) ? params[0] : params;
        const val = Number(pt?.value || 0);
        const side = val >= 0 ? '蓝方领先' : '红方领先';
        return `${pt?.axisValue || ''}<br/>${side}: <b>${Math.abs(val).toLocaleString()}</b> 金币`;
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
        smooth: false,
        symbol: 'circle',
        symbolSize: 6,
        lineStyle: { width: 2, color: '#2C5FA8' },
        areaStyle: { opacity: 0.14, color: '#2C5FA8' },
        data: frames.map((f) => f.gold_diff_blue),
      },
    ],
  };
});

const formatMmSs = (ms: number) => {
  const totalSec = Math.max(0, Math.floor((ms || 0) / 1000));
  const m = Math.floor(totalSec / 60);
  const s = totalSec % 60;
  return `${String(m).padStart(2, '0')}:${String(s).padStart(2, '0')}`;
};

const timelineHighlights = computed(() => {
  const events = expandedDetail.value?.timeline?.key_events || [];
  if (events.length === 0) return [];

  const monsterMap: Record<string, string> = {
    BARON_NASHOR: '纳什男爵',
    DRAGON: '元素亚龙',
    RIFTHERALD: '峡谷先锋',
    HORDE: '虚空巢虫',
    ATAKHAN: '厄塔汗',
  };
  const dragonSubMap: Record<string, string> = {
    ELDER_DRAGON: '远古巨龙',
    FIRE_DRAGON: '炼狱亚龙',
    WATER_DRAGON: '海洋亚龙',
    EARTH_DRAGON: '山脉亚龙',
    AIR_DRAGON: '云端亚龙',
    HEXTECH_DRAGON: '海克斯亚龙',
    CHEMTECH_DRAGON: '炼金亚龙',
  };

  return events
    .filter(
      (e) =>
        e.event_type === 'ELITE_MONSTER_KILL' ||
        e.event_type === 'BUILDING_KILL' ||
        (e.event_type === 'CHAMPION_SPECIAL_KILL' &&
          (e.kill_type === 'KILL_FIRST_BLOOD' || (e.multi_kill_length || 0) >= 3))
    )
    .slice(0, 24)
    .map((e) => {
      const mmSs = formatMmSs(e.timestamp_ms || 0);
      let actingTeam: number | null = null;
      if (e.event_type === 'BUILDING_KILL') {
        if (e.killer_id && e.killer_id >= 1 && e.killer_id <= 5) actingTeam = 100;
        else if (e.killer_id && e.killer_id >= 6 && e.killer_id <= 10) actingTeam = 200;
        else if (e.team_id === 100) actingTeam = 200;
        else if (e.team_id === 200) actingTeam = 100;
      } else if (e.killer_id && e.killer_id >= 1 && e.killer_id <= 5) {
        actingTeam = 100;
      } else if (e.killer_id && e.killer_id >= 6 && e.killer_id <= 10) {
        actingTeam = 200;
      } else {
        actingTeam = e.team_id ?? null;
      }

      let label = e.event_type;
      if (e.event_type === 'ELITE_MONSTER_KILL') {
        label =
          (e.monster_type === 'DRAGON' && dragonSubMap[e.monster_sub_type || '']) ||
          monsterMap[e.monster_type || ''] ||
          e.monster_type ||
          '史诗野怪';
      } else if (e.event_type === 'BUILDING_KILL') {
        label = e.building_type === 'INHIBITOR_BUILDING' ? '摧毁水晶' : '摧毁防御塔';
      } else if (e.event_type === 'CHAMPION_SPECIAL_KILL') {
        if (e.kill_type === 'KILL_FIRST_BLOOD') label = '一血';
        else if (e.multi_kill_length === 3) label = '三杀';
        else if (e.multi_kill_length === 4) label = '四杀';
        else if (e.multi_kill_length === 5) label = '五杀';
      }
      const toneClass =
        actingTeam === 100
          ? 'lc-badge-cobalt'
          : actingTeam === 200
            ? 'lc-badge-vermilion'
            : 'lc-badge-ochre';
      return { mmSs, label, toneClass };
    });
});

const getSelectedChampName = () => {
  if (filters.value.championId === 0) return '所有英雄';
  const champ = championList.value.find((c) => c.id === filters.value.championId);
  return champ ? champ.name : '未知';
};

const selectChamp = (id: number) => {
  filters.value.championId = id;
  showChampSelect.value = false;
  champSearchQuery.value = '';
  handleFilterChange();
};

onMounted(async () => {
  void gameDataService.init();
  await dataProvider.ready;
  if (userStore.currentViewPlayer) {
    await fetchLocalPage();
  }
});

watch(
  () => userStore.currentViewPlayer?.puuid,
  async (newVal) => {
    if (newVal) {
      serverExhausted.value = false;
      await resetFilters();
    } else {
      matches.value = [];
      totalLocalMatches.value = 0;
    }
  }
);

watch(
  () => userStore.dataVersion,
  async () => {
    if (userStore.currentViewPlayer && dataProvider.isReady) {
      await fetchLocalPage();
    }
  }
);

const handleFilterChange = async () => {
  currentPage.value = 1;
  expandedIndex.value = null;
  expandedDetail.value = null;
  expandedTimelineAnalysis.value = null;
  await fetchLocalPage();
};

const resetFilters = async () => {
  filters.value = { queueId: 0, position: '', championId: 0 };
  await handleFilterChange();
};

const handlePrevPage = async () => {
  if (currentPage.value > 1 && !isPageLoading.value) {
    currentPage.value--;
    expandedIndex.value = null;
    expandedDetail.value = null;
    expandedTimelineAnalysis.value = null;
    await fetchLocalPage();
  }
};

const handleNextPage = async () => {
  if (isPageLoading.value || isCloudSyncing.value) return;
  if (currentPage.value >= totalPages.value && serverExhausted.value) return;

  currentPage.value++;
  expandedIndex.value = null;
  expandedDetail.value = null;
  expandedTimelineAnalysis.value = null;

  const requiredMatches = currentPage.value * pageSize.value;

  if (totalLocalMatches.value < requiredMatches && !serverExhausted.value) {
    if (userStore.isHubMode) {
      serverExhausted.value = true;
    } else {
      isPageLoading.value = true;
      const isExhausted = await userStore.fetchDeepGames(requiredMatches);
      if (isExhausted) serverExhausted.value = true;
      isPageLoading.value = false;
    }
  }

  await fetchLocalPage();
  if (currentPage.value > totalPages.value && totalPages.value > 0) {
    currentPage.value = totalPages.value;
    await fetchLocalPage();
  }
};

const fetchLocalPage = async () => {
  if (!userStore.currentViewPlayer || !dataProvider.isReady) return;
  isPageLoading.value = true;
  try {
    const res = await dataProvider.queryMatches({
      puuid: userStore.currentViewPlayer.puuid,
      queueId: filters.value.queueId || undefined,
      position: filters.value.position || undefined,
      championId: filters.value.championId || undefined,
      page: currentPage.value,
      pageSize: pageSize.value,
    });
    totalLocalMatches.value = res.total;
    matches.value = res.items;
  } finally {
    isPageLoading.value = false;
  }
};

const loadTimelineAnalysis = async (platformId: string, gameId: number) => {
  try {
    const result = await dataProvider.getMatchTimelineAnalysis(
      platformId,
      gameId,
      userStore.currentViewPlayer?.puuid
    );
    if (
      expandedDetail.value?.match_info.platform_id === platformId &&
      expandedDetail.value?.match_info.game_id === gameId
    ) {
      expandedTimelineAnalysis.value = result;
    }
  } catch {
    if (
      expandedDetail.value?.match_info.platform_id === platformId &&
      expandedDetail.value?.match_info.game_id === gameId
    ) {
      expandedTimelineAnalysis.value = null;
    }
  }
};

const toggleExpand = async (index: number, match: any) => {
  if (expandedIndex.value === index) {
    expandedIndex.value = null;
    expandedDetail.value = null;
    expandedTimelineAnalysis.value = null;
    return;
  }
  expandedIndex.value = index;
  detailTab.value = 'scoreboard';
  expandedDetail.value = null;
  expandedTimelineAnalysis.value = null;
  isDetailLoading.value = true;
  try {
    const detail = await dataProvider.getMatchDetail(match.platform_id, match.game_id);
    if (expandedIndex.value === index) {
      expandedDetail.value = detail;
      if (detail?.timeline) {
        void loadTimelineAnalysis(match.platform_id, match.game_id);
      }
    }
  } finally {
    if (expandedIndex.value === index) {
      isDetailLoading.value = false;
    }
  }
};

const handleFetchTimeline = async (match: any, force = false) => {
  if (isTimelineLoading.value || userStore.isHubMode) return;
  isTimelineLoading.value = true;
  const isSameExpandedMatch = () =>
    expandedDetail.value?.match_info.platform_id === match.platform_id &&
    expandedDetail.value?.match_info.game_id === match.game_id;
  try {
    const ok = await syncService.syncMatchTimeline(match.platform_id, match.game_id, { force });
    if (ok && isSameExpandedMatch()) {
      const updated = await dataProvider.getMatchDetail(match.platform_id, match.game_id);
      if (isSameExpandedMatch()) {
        expandedDetail.value = updated;
        if (updated?.timeline) {
          await loadTimelineAnalysis(match.platform_id, match.game_id);
        }
      }
    }
  } catch (err) {
    console.warn('[Orianna] 拉取对局时间线失败:', err);
  } finally {
    isTimelineLoading.value = false;
  }
};

const getCategorizedMetrics = (match: any) => {
  const categories: Record<string, { label: string; val: any }[]> = {
    伤害与治疗: [],
    战斗表现: [],
    视野控制: [],
    地图资源: [],
    经济发育: [],
    其他统计: [],
  };
  for (const [key, val] of Object.entries(match)) {
    if (!METRICS_MAP[key] || val === 0 || val === null || typeof val === 'boolean' || val === '') continue;
    const label = METRICS_MAP[key];
    if (key.includes('damage') || key.includes('heal') || key.includes('shield')) categories['伤害与治疗'].push({ label, val });
    else if (key.includes('kill') || key.includes('death') || key.includes('assist') || key.includes('cc') || key.includes('champ')) categories['战斗表现'].push({ label, val });
    else if (key.includes('vision') || key.includes('ward')) categories['视野控制'].push({ label, val });
    else if (key.includes('turret') || key.includes('dragon') || key.includes('baron') || key.includes('objective') || key.includes('monster') || key.includes('nexus')) categories['地图资源'].push({ label, val });
    else if (key.includes('gold') || key.includes('minion') || key.includes('cs') || key.includes('item') || key.includes('purchased')) categories['经济发育'].push({ label, val });
    else categories['其他统计'].push({ label, val });
  }
  return Object.fromEntries(Object.entries(categories).filter(([_, arr]) => arr.length > 0));
};

const computePlayerKda = (p: any) => {
  const k = Number(p.kills || 0);
  const d = Number(p.deaths || 0);
  const a = Number(p.assists || 0);
  if (d === 0) return (k + a).toFixed(2);
  return ((k + a) / d).toFixed(2);
};

const formatValue = (val: any) => (typeof val === 'number' && val % 1 !== 0 ? val.toFixed(2) : val);
const formatCompact = (val: number) => (val >= 1000 ? `${(val / 1000).toFixed(1)}k` : String(Math.round(val)));

const formatDuration = (sec: number) => {
  const total = Math.max(0, Math.floor(sec || 0));
  const m = Math.floor(total / 60);
  const s = total % 60;
  return `${m}分${String(s).padStart(2, '0')}秒`;
};

const formatTimeAgo = (timestamp: number) => {
  const diffMins = Math.max(0, Math.floor((Date.now() - timestamp) / 60000));
  if (diffMins < 60) return `${diffMins}分钟前`;
  if (diffMins < 1440) return `${Math.floor(diffMins / 60)}小时前`;
  return `${Math.floor(diffMins / 1440)}天前`;
};
</script>
