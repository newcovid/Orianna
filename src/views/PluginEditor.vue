<!-- src/views/PluginEditor.vue -->
<template>
  <div
    class="h-full flex flex-col relative ui-card overflow-hidden"
    @click="activeDropdown = null"
  >
    <!-- Ligne Claire Crisp Ink Toast -->
    <transition name="toast-fade">
      <div
        v-if="toast.show"
        class="fixed top-6 left-1/2 z-100 px-5 py-2.5 rounded-lg border-2 border-lc-ink lc-shadow flex items-center gap-2 text-xs font-extrabold"
        style="transform: translateX(-50%);"
        :class="toast.type === 'success' ? 'bg-lc-sage text-lc-sage-ink' : 'bg-lc-vermilion text-lc-vermilion-ink'"
      >
        <CheckCircle2 v-if="toast.type === 'success'" class="w-4 h-4 shrink-0" />
        <AlertCircle v-else class="w-4 h-4 shrink-0" />
        <span>{{ toast.message }}</span>
      </div>
    </transition>

    <!-- Studio Top Header Bar (Zero Backdrop Blur) -->
    <header class="shrink-0 min-h-16 py-2.5 flex flex-wrap items-center justify-between gap-3 px-4 sm:px-5 border-b-2 border-lc-ink bg-lc-surface-alt z-10">
      <div class="flex items-center gap-3 min-w-0">
        <button
          type="button"
          @click="goBack"
          class="ui-btn-icon w-9 h-9 shrink-0"
          title="返回创意工坊"
        >
          <ArrowLeft class="w-4 h-4" />
        </button>

        <div class="h-7 w-0.5 bg-lc-ink-subtle shrink-0"></div>

        <div class="min-w-0">
          <div class="flex items-center gap-2">
            <span class="lc-kicker text-lc-plum">PL.04B // BLUEPRINT ENGINE</span>
            <span v-if="cloneWarning" class="lc-badge lc-badge-ochre flex items-center gap-1">
              <AlertCircle class="w-3 h-3" />
              <span>已自动创建可编辑副本</span>
            </span>
          </div>
          <h2 class="text-base sm:text-lg font-black text-lc-text flex items-center gap-2 truncate mt-0.5">
            <PencilRuler class="w-4 h-4 text-lc-cobalt shrink-0" />
            <span class="truncate">{{ isEditing ? '编辑图表参数' : '创建新图表' }}</span>
          </h2>
        </div>
      </div>

      <div class="flex items-center gap-2 sm:gap-2.5 flex-wrap shrink-0">
        <button
          type="button"
          @click="showPreviewPane = !showPreviewPane"
          class="ui-btn text-xs py-2 px-3"
          :class="showPreviewPane ? 'ui-btn-ochre' : ''"
        >
          <Eye class="w-4 h-4" />
          <span>{{ showPreviewPane ? '隐藏预览栏' : '实时预览 / JSON' }}</span>
        </button>
        <button
          type="button"
          @click="exportJson"
          class="ui-btn text-xs py-2 px-3.5"
        >
          <Download class="w-4 h-4 text-lc-cobalt" />
          <span class="hidden sm:inline">导出为 JSON 文件</span>
          <span class="sm:hidden">导出</span>
        </button>
        <button
          type="button"
          @click="savePlugin"
          class="ui-btn ui-btn-primary text-xs py-2 px-4"
        >
          <Save class="w-4 h-4" />
          <span>保存到我的工坊</span>
        </button>
      </div>
    </header>

    <!-- 2-Pane Workshop Drafting Body -->
    <div class="flex-1 flex flex-col lg:flex-row overflow-hidden bg-lc-canvas min-h-0">
      <!-- PANE 1: Step Ribbon + Visual Form Editor -->
      <div class="flex-1 flex flex-col min-w-0 min-h-0 overflow-hidden">
        <!-- Compact Wrapped Step Anchor Ribbon (all 5 steps visible without clipping) -->
        <nav class="shrink-0 px-3.5 py-2 bg-lc-surface border-b-2 border-lc-ink flex flex-wrap items-center gap-1.5">
          <button
            v-for="(section, idx) in sections"
            :key="idx"
            type="button"
            @click="scrollToSection(idx)"
            class="shrink-0 px-2.5 py-1 rounded-md border-[1.5px] text-left transition-all cursor-pointer flex items-center gap-1.5"
            :class="currentSection === idx
              ? 'bg-lc-cobalt text-lc-cobalt-ink border-lc-ink lc-shadow-sm'
              : 'bg-lc-surface-alt text-lc-muted border-lc-ink-subtle hover:border-lc-ink hover:text-lc-text'"
          >
            <span
              class="text-[10px] font-black lc-tabular px-1 py-0.5 rounded-xs border leading-none"
              :class="currentSection === idx
                ? 'bg-lc-surface text-lc-text border-lc-ink'
                : 'bg-lc-recessed text-lc-muted border-lc-ink-subtle'"
            >
              0{{ idx + 1 }}
            </span>
            <span class="text-[11px] font-extrabold whitespace-nowrap">{{ section.title }}</span>
          </button>
        </nav>

        <!-- Scrollable Drafting Form Cards (container-query responsive) -->
        <main
          ref="scrollContainer"
          class="@container flex-1 overflow-y-auto ui-scrollbar lc-paper-grid p-4 sm:p-5 scroll-smooth relative"
          @scroll="handleScroll"
        >
          <div class="max-w-4xl mx-auto space-y-6 pb-28" v-if="form">
            <!-- 步骤一：基础身份信息 -->
            <section :ref="(el) => sectionRefs[0] = el as any" class="ui-card overflow-hidden">
              <div class="lc-panel-header">
                <div class="flex items-center gap-2.5">
                  <div class="w-8 h-8 rounded-md bg-lc-cobalt-soft text-lc-cobalt border-2 border-lc-ink flex items-center justify-center shrink-0">
                    <FileBadge class="w-4 h-4" />
                  </div>
                  <div>
                    <div class="lc-kicker text-lc-cobalt">STEP 01 // MANIFEST IDENTITY</div>
                    <h3 class="text-base font-black text-lc-text">步骤一：基础身份信息</h3>
                  </div>
                </div>
                <span class="lc-badge lc-badge-cobalt">MANIFEST</span>
              </div>

              <div class="p-5 sm:p-6 space-y-6">
                <div class="grid grid-cols-1 @xl:grid-cols-2 gap-5">
                  <div class="flex flex-col justify-end">
                    <label class="block text-xs font-extrabold text-lc-text">
                      唯一标识符 <span class="text-lc-vermilion">*</span>
                    </label>
                    <div class="text-[11px] text-lc-muted mt-1 mb-2.5 leading-relaxed">
                      作为引擎识别图表和存储配置文件的唯一键名；建议使用全小写字母与下划线。
                    </div>
                    <input
                      v-model="form.manifest.id"
                      type="text"
                      class="ui-input lc-tabular"
                      placeholder="例如: kda_radar_chart"
                    />
                  </div>

                  <div class="flex flex-col justify-end">
                    <label class="block text-xs font-extrabold text-lc-text">
                      图表展示标题 <span class="text-lc-vermilion">*</span>
                    </label>
                    <div class="text-[11px] text-lc-muted mt-1 mb-2.5 leading-relaxed">
                      实际渲染在看板顶部的图表标题，简明扼要说明统计维度。
                    </div>
                    <input
                      v-model="form.manifest.name"
                      type="text"
                      class="ui-input"
                      placeholder="例如: 灵活排位综合能力"
                    />
                  </div>
                </div>

                <div class="space-y-1.5">
                  <label class="block text-xs font-extrabold text-lc-text">详情描述</label>
                  <div class="text-[11px] text-lc-muted mb-2 leading-relaxed">
                    描述该图表具体作用和统计维度的文字说明，将在创意工坊中向其他用户展示。
                  </div>
                  <textarea
                    v-model="form.manifest.description"
                    rows="2"
                    class="ui-input resize-none"
                    placeholder="描述该图表的统计维度和作用..."
                  ></textarea>
                </div>

                <div class="grid grid-cols-1 @xl:grid-cols-2 gap-5">
                  <div class="flex flex-col justify-end min-w-0">
                    <label class="block text-xs font-extrabold text-lc-text">版本号与创作者</label>
                    <div class="text-[11px] text-lc-muted mt-1 mb-2.5">声明图表版本与创作者归属。</div>
                    <div class="flex gap-2 min-w-0">
                      <input
                        v-model="form.manifest.version"
                        type="text"
                        class="ui-input w-20 shrink-0 lc-tabular"
                        placeholder="1.0.0"
                      />
                      <input
                        v-model="form.manifest.author"
                        type="text"
                        class="ui-input min-w-0 flex-1"
                        placeholder="填写创作者昵称 (选填)"
                      />
                    </div>
                  </div>

                  <div class="flex flex-col justify-end min-w-0">
                    <label class="block text-xs font-extrabold text-lc-text">图表标签</label>
                    <div class="text-[11px] text-lc-muted mt-1 mb-2.5">
                      用于分类和检索。输入文本后按 <strong class="text-lc-cobalt">回车键</strong> 添加。
                    </div>
                    <div class="w-full min-h-10.5 bg-lc-surface border-2 border-lc-ink rounded-lg px-2 py-1.5 flex flex-wrap gap-1.5 lc-shadow-sm focus-within:border-lc-cobalt">
                      <span
                        v-for="(tag, tIdx) in form.manifest.tags"
                        :key="tIdx"
                        class="lc-badge lc-badge-plum flex items-center gap-1"
                      >
                        <span>{{ tag }}</span>
                        <X
                          class="w-3 h-3 hover:text-lc-vermilion cursor-pointer"
                          @click="form.manifest.tags.splice(tIdx, 1)"
                        />
                      </span>
                      <input
                        v-model="tagInput"
                        @keydown.enter.prevent="addTag"
                        type="text"
                        class="flex-1 min-w-28 bg-transparent outline-none px-1.5 py-0.5 text-xs font-medium text-lc-text placeholder-lc-muted"
                        placeholder="输入并回车..."
                      />
                    </div>
                  </div>
                </div>
              </div>
            </section>

            <!-- 步骤二：前端界面布局 -->
            <section :ref="(el) => sectionRefs[1] = el as any" class="ui-card overflow-hidden">
              <div class="lc-panel-header">
                <div class="flex items-center gap-2.5">
                  <div class="w-8 h-8 rounded-md bg-lc-ochre-soft text-lc-ochre border-2 border-lc-ink flex items-center justify-center shrink-0">
                    <LayoutTemplate class="w-4 h-4" />
                  </div>
                  <div>
                    <div class="lc-kicker text-lc-ochre">STEP 02 // GRID &amp; MOUNT TARGETS</div>
                    <h3 class="text-base font-black text-lc-text">步骤二：前端界面布局</h3>
                  </div>
                </div>
                <span class="lc-badge lc-badge-ochre lc-tabular">{{ form.layout.grid }}</span>
              </div>

              <div class="p-5 sm:p-6 grid grid-cols-1 @xl:grid-cols-2 gap-5">
                <div class="flex flex-col justify-end">
                  <label class="block text-xs font-extrabold text-lc-text">
                    网格跨度控制宽度 <span class="text-lc-vermilion">*</span>
                  </label>
                  <div class="text-[11px] text-lc-muted mt-1 mb-2.5 leading-relaxed">
                    1 列适合雷达/饼图/数值卡；2 列适合折线/散点图；4 列适合长趋势全宽面板。
                  </div>
                  <select v-model="form.layout.grid" class="ui-select">
                    <option value="col-span-1">占据 1 列 (紧凑型)</option>
                    <option value="col-span-2">占据 2 列 (中型尺寸)</option>
                    <option value="col-span-3">占据 3 列 (宽屏尺寸)</option>
                    <option value="col-span-4">占据 4 列 (占满整行)</option>
                  </select>
                </div>

                <div class="flex flex-col justify-end">
                  <label class="block text-xs font-extrabold text-lc-text">
                    允许挂载的页面场景 <span class="text-lc-vermilion">*</span>
                  </label>
                  <div class="text-[11px] text-lc-muted mt-1 mb-3 leading-relaxed">
                    决定图表展示在个人总览（单人数据）还是多人对比中心中。
                  </div>
                  <div class="flex flex-wrap gap-3">
                    <label
                      class="flex items-center gap-2.5 px-3.5 py-2 rounded-lg border-2 cursor-pointer transition-all"
                      :class="form.layout.mount.includes('dashboard')
                        ? 'border-lc-ink bg-lc-cobalt-soft text-lc-text lc-shadow-sm'
                        : 'border-lc-ink-subtle bg-lc-surface-alt text-lc-muted'"
                    >
                      <input type="checkbox" v-model="form.layout.mount" value="dashboard" class="peer sr-only" />
                      <span
                        class="w-4 h-4 rounded-xs border-2 border-lc-ink flex items-center justify-center shrink-0"
                        :class="form.layout.mount.includes('dashboard') ? 'bg-lc-cobalt text-lc-cobalt-ink' : 'bg-lc-surface'"
                      >
                        <Check v-if="form.layout.mount.includes('dashboard')" class="w-3 h-3" />
                      </span>
                      <span class="text-xs font-extrabold">单人战绩看板</span>
                    </label>

                    <label
                      class="flex items-center gap-2.5 px-3.5 py-2 rounded-lg border-2 cursor-pointer transition-all"
                      :class="form.layout.mount.includes('compare')
                        ? 'border-lc-ink bg-lc-cobalt-soft text-lc-text lc-shadow-sm'
                        : 'border-lc-ink-subtle bg-lc-surface-alt text-lc-muted'"
                    >
                      <input type="checkbox" v-model="form.layout.mount" value="compare" class="peer sr-only" />
                      <span
                        class="w-4 h-4 rounded-xs border-2 border-lc-ink flex items-center justify-center shrink-0"
                        :class="form.layout.mount.includes('compare') ? 'bg-lc-cobalt text-lc-cobalt-ink' : 'bg-lc-surface'"
                      >
                        <Check v-if="form.layout.mount.includes('compare')" class="w-3 h-3" />
                      </span>
                      <span class="text-xs font-extrabold">多玩家对比中心</span>
                    </label>
                  </div>
                </div>
              </div>
            </section>

            <!-- 步骤三：数据提取范围 -->
            <section :ref="(el) => sectionRefs[2] = el as any" class="ui-card overflow-hidden">
              <div class="lc-panel-header">
                <div class="flex items-center gap-2.5">
                  <div class="w-8 h-8 rounded-md bg-lc-sage-soft text-lc-sage border-2 border-lc-ink flex items-center justify-center shrink-0">
                    <Filter class="w-4 h-4" />
                  </div>
                  <div>
                    <div class="lc-kicker text-lc-sage">STEP 03 // ENTITY &amp; FILTERS</div>
                    <h3 class="text-base font-black text-lc-text">步骤三：数据提取范围</h3>
                  </div>
                </div>
                <span class="lc-badge lc-badge-sage lc-tabular">{{ form.dataQuery.entity }}</span>
              </div>

              <div class="p-5 sm:p-6 space-y-6">
                <div class="space-y-2.5">
                  <label class="block text-xs font-extrabold text-lc-text">
                    底层数据实体基准 <span class="text-lc-vermilion">*</span>
                  </label>
                  <div class="text-[11px] text-lc-muted leading-relaxed">
                    决定数据统计的维度是“整局对局”、“独立装备”还是“强化符文”。
                    <strong class="text-lc-ochre">切换实体基准会自动清除不兼容的专属过滤器。</strong>
                  </div>

                  <div class="grid grid-cols-1 @2xl:grid-cols-3 gap-3">
                    <div
                      @click="form.dataQuery.entity = 'match_games'"
                      class="cursor-pointer p-4 rounded-lg border-2 transition-all"
                      :class="form.dataQuery.entity === 'match_games'
                        ? 'border-lc-ink bg-lc-cobalt-soft lc-shadow-sm'
                        : 'border-lc-ink-subtle bg-lc-surface-alt hover:border-lc-ink'"
                    >
                      <div class="font-black text-sm text-lc-text flex items-center gap-2">
                        <span
                          class="w-4 h-4 rounded-xs border-2 border-lc-ink flex items-center justify-center shrink-0"
                          :class="form.dataQuery.entity === 'match_games' ? 'bg-lc-cobalt text-lc-cobalt-ink' : 'bg-lc-surface'"
                        >
                          <Check class="w-3 h-3" v-if="form.dataQuery.entity === 'match_games'" />
                        </span>
                        <span>整局游戏维度</span>
                      </div>
                      <div class="text-[11px] text-lc-muted mt-2 leading-relaxed">
                        绝大多数图表选此项。可获取击杀、伤害、视野等全局对局指标。
                      </div>
                    </div>

                    <div
                      @click="form.dataQuery.entity = 'match_items'"
                      class="cursor-pointer p-4 rounded-lg border-2 transition-all"
                      :class="form.dataQuery.entity === 'match_items'
                        ? 'border-lc-ink bg-lc-cobalt-soft lc-shadow-sm'
                        : 'border-lc-ink-subtle bg-lc-surface-alt hover:border-lc-ink'"
                    >
                      <div class="font-black text-sm text-lc-text flex items-center gap-2">
                        <span
                          class="w-4 h-4 rounded-xs border-2 border-lc-ink flex items-center justify-center shrink-0"
                          :class="form.dataQuery.entity === 'match_items' ? 'bg-lc-cobalt text-lc-cobalt-ink' : 'bg-lc-surface'"
                        >
                          <Check class="w-3 h-3" v-if="form.dataQuery.entity === 'match_items'" />
                        </span>
                        <span>独立装备维度</span>
                      </div>
                      <div class="text-[11px] text-lc-muted mt-2 leading-relaxed">
                        自动将每局购买的 7 件装备拆分为独立记录，专用于装备胜率/频次统计。
                      </div>
                    </div>

                    <div
                      @click="form.dataQuery.entity = 'match_augments'"
                      class="cursor-pointer p-4 rounded-lg border-2 transition-all"
                      :class="form.dataQuery.entity === 'match_augments'
                        ? 'border-lc-ink bg-lc-cobalt-soft lc-shadow-sm'
                        : 'border-lc-ink-subtle bg-lc-surface-alt hover:border-lc-ink'"
                    >
                      <div class="font-black text-sm text-lc-text flex items-center gap-2">
                        <span
                          class="w-4 h-4 rounded-xs border-2 border-lc-ink flex items-center justify-center shrink-0"
                          :class="form.dataQuery.entity === 'match_augments' ? 'bg-lc-cobalt text-lc-cobalt-ink' : 'bg-lc-surface'"
                        >
                          <Check class="w-3 h-3" v-if="form.dataQuery.entity === 'match_augments'" />
                        </span>
                        <span>独立强化符文维度</span>
                      </div>
                      <div class="text-[11px] text-lc-muted mt-2 leading-relaxed">
                        自动解包最多 6 个强化符文，专用于斗魂竞技场 / 大乱斗符文分析。
                      </div>
                    </div>
                  </div>
                </div>

                <div class="grid grid-cols-1 @xl:grid-cols-2 gap-5 pt-2">
                  <div class="flex flex-col justify-end">
                    <label class="block text-xs font-extrabold text-lc-text">追溯历史场次最大限制</label>
                    <div class="text-[11px] text-lc-muted mt-1 mb-2.5 leading-relaxed">
                      留空代表统计所有历史，建议填入 20 或 50 以保证查询性能。
                    </div>
                    <input
                      v-model.number="form.dataQuery.filters.limit"
                      type="number"
                      class="ui-input lc-tabular [appearance:textfield] [&::-webkit-outer-spin-button]:appearance-none [&::-webkit-inner-spin-button]:appearance-none"
                      placeholder="例如: 20"
                    />
                  </div>

                  <div class="flex flex-col justify-end">
                    <label class="block text-xs font-extrabold text-lc-text">结果强制约束</label>
                    <div class="text-[11px] text-lc-muted mt-1 mb-2.5 leading-relaxed">
                      比赛胜负过滤，可仅分析获胜局或失败局数据。
                    </div>
                    <select v-model="form.dataQuery.filters.matchResult" class="ui-select">
                      <option value="all">不限制（分析所有对局）</option>
                      <option value="win">仅分析胜利的对局</option>
                      <option value="loss">仅分析失败的对局</option>
                    </select>
                  </div>
                </div>

                <!-- 多选过滤组 -->
                <div class="space-y-4 pt-5 border-t-2 border-lc-ink-subtle">
                  <div>
                    <label class="block text-xs font-extrabold text-lc-text">多维度数据源过滤条件组</label>
                    <div class="text-[11px] text-lc-muted mt-1 leading-relaxed">
                      若某项未添加任何标签，引擎默认不限制该条件（全包）。
                    </div>
                  </div>

                  <!-- 游戏模式筛选 -->
                  <div class="relative" @click.stop>
                    <label class="block lc-kicker mb-1.5 text-lc-text">约束游戏模式 // QUEUE</label>
                    <div
                      @click="toggleDropdown('queue')"
                      class="w-full min-h-10.5 bg-lc-surface border-2 border-lc-ink rounded-lg px-3 py-1.5 text-xs text-lc-text cursor-pointer flex flex-wrap gap-1.5 items-center lc-shadow-sm"
                    >
                      <span
                        v-for="q in getArrayVal(form.dataQuery.filters.queueId)"
                        :key="q"
                        class="lc-badge lc-badge-cobalt flex items-center gap-1"
                      >
                        <span>{{ dictionaries.queues[q] || '未知模式' }}</span>
                        <X class="w-3 h-3 hover:text-lc-vermilion cursor-pointer" @click.stop="toggleArrayItem('queueId', q)" />
                      </span>
                      <span v-if="!getArrayVal(form.dataQuery.filters.queueId).length" class="text-lc-muted">
                        未添加限制条件，代表通吃所有模式...
                      </span>
                    </div>
                    <div
                      v-if="activeDropdown === 'queue'"
                      class="absolute z-50 w-full mt-2 bg-lc-surface border-2 border-lc-ink rounded-lg lc-shadow-lg max-h-64 overflow-y-auto p-2 ui-scrollbar"
                    >
                      <div
                        v-for="(name, id) in dictionaries.queues"
                        :key="id"
                        @click="toggleArrayItem('queueId', Number(id))"
                        class="px-3 py-2 hover:bg-lc-surface-alt rounded-md cursor-pointer flex items-center gap-2.5 text-xs transition-colors"
                      >
                        <div
                          class="w-4 h-4 rounded-xs border-2 border-lc-ink flex items-center justify-center shrink-0"
                          :class="getArrayVal(form.dataQuery.filters.queueId).includes(Number(id)) ? 'bg-lc-cobalt text-lc-cobalt-ink' : 'bg-lc-surface'"
                        >
                          <Check class="w-3 h-3" v-if="getArrayVal(form.dataQuery.filters.queueId).includes(Number(id))" />
                        </div>
                        <span class="text-lc-text font-bold">{{ name }}</span>
                      </div>
                    </div>
                  </div>

                  <!-- 分路位置筛选 -->
                  <div class="relative" @click.stop>
                    <label class="block lc-kicker mb-1.5 text-lc-text">约束游玩分路 // POSITION</label>
                    <div
                      @click="toggleDropdown('pos')"
                      class="w-full min-h-10.5 bg-lc-surface border-2 border-lc-ink rounded-lg px-3 py-1.5 text-xs text-lc-text cursor-pointer flex flex-wrap gap-1.5 items-center lc-shadow-sm"
                    >
                      <span
                        v-for="p in getArrayVal(form.dataQuery.filters.position)"
                        :key="p"
                        class="lc-badge lc-badge-cobalt flex items-center gap-1"
                      >
                        <span>{{ dictionaries.positions[p] || p }}</span>
                        <X class="w-3 h-3 hover:text-lc-vermilion cursor-pointer" @click.stop="toggleArrayItem('position', p)" />
                      </span>
                      <span v-if="!getArrayVal(form.dataQuery.filters.position).length" class="text-lc-muted">
                        未添加分路限制条件...
                      </span>
                    </div>
                    <div
                      v-if="activeDropdown === 'pos'"
                      class="absolute z-50 w-full mt-2 bg-lc-surface border-2 border-lc-ink rounded-lg lc-shadow-lg p-2 grid grid-cols-2 gap-1.5"
                    >
                      <div
                        v-for="(name, key) in dictionaries.positions"
                        :key="key"
                        @click="toggleArrayItem('position', String(key))"
                        class="px-3 py-2 hover:bg-lc-surface-alt rounded-md cursor-pointer flex items-center gap-2.5 text-xs transition-colors"
                      >
                        <div
                          class="w-4 h-4 rounded-xs border-2 border-lc-ink flex items-center justify-center shrink-0"
                          :class="getArrayVal(form.dataQuery.filters.position).includes(String(key)) ? 'bg-lc-cobalt text-lc-cobalt-ink' : 'bg-lc-surface'"
                        >
                          <Check class="w-3 h-3" v-if="getArrayVal(form.dataQuery.filters.position).includes(String(key))" />
                        </div>
                        <span class="text-lc-text font-bold">{{ name }}</span>
                      </div>
                    </div>
                  </div>

                  <!-- 英雄筛选 -->
                  <div class="relative" @click.stop>
                    <label class="block lc-kicker mb-1.5 text-lc-text">约束使用英雄 // CHAMPION</label>
                    <div
                      @click="toggleDropdown('champ')"
                      class="w-full min-h-10.5 bg-lc-surface border-2 border-lc-ink rounded-lg px-3 py-1.5 text-xs text-lc-text cursor-pointer flex flex-wrap gap-1.5 items-center lc-shadow-sm"
                    >
                      <span
                        v-for="cid in getArrayVal(form.dataQuery.filters.championId)"
                        :key="cid"
                        class="inline-flex items-center gap-1.5 bg-lc-surface-alt border-[1.5px] border-lc-ink rounded-md pr-2 pl-1 py-0.5 text-xs font-bold text-lc-text"
                      >
                        <img :src="getChampionData(cid)?.icon" class="w-5 h-5 rounded-xs border border-lc-ink object-cover" />
                        <span>{{ getChampionData(cid)?.name }}</span>
                        <X class="w-3 h-3 hover:text-lc-vermilion cursor-pointer" @click.stop="toggleArrayItem('championId', cid)" />
                      </span>
                      <span v-if="!getArrayVal(form.dataQuery.filters.championId).length" class="text-lc-muted">
                        未限制具体英雄，点击搜索英雄...
                      </span>
                    </div>
                    <div
                      v-if="activeDropdown === 'champ'"
                      class="absolute bottom-full mb-2 z-50 w-full bg-lc-surface border-2 border-lc-ink rounded-lg lc-shadow-lg overflow-hidden flex flex-col"
                    >
                      <div class="p-2.5 border-b-2 border-lc-ink bg-lc-surface-alt">
                        <input
                          v-model="searchQueries.champ"
                          type="text"
                          class="ui-input text-xs py-1.5"
                          placeholder="输入搜索英雄..."
                          autofocus
                        />
                      </div>
                      <div class="max-h-60 overflow-y-auto p-2 ui-scrollbar grid grid-cols-1 sm:grid-cols-2 gap-1">
                        <div
                          v-for="champ in filteredChampions"
                          :key="champ.id"
                          @click="toggleArrayItem('championId', champ.id)"
                          class="px-2.5 py-1.5 hover:bg-lc-surface-alt rounded-md cursor-pointer flex items-center gap-2.5 text-xs transition-colors"
                        >
                          <div
                            class="w-4 h-4 rounded-xs border-2 border-lc-ink flex items-center justify-center shrink-0"
                            :class="getArrayVal(form.dataQuery.filters.championId).includes(champ.id) ? 'bg-lc-cobalt text-lc-cobalt-ink' : 'bg-lc-surface'"
                          >
                            <Check class="w-3 h-3" v-if="getArrayVal(form.dataQuery.filters.championId).includes(champ.id)" />
                          </div>
                          <img :src="champ.icon" class="w-6 h-6 rounded-sm border-[1.5px] border-lc-ink object-cover shrink-0" />
                          <span class="text-lc-text font-bold truncate">{{ champ.name }}</span>
                        </div>
                      </div>
                    </div>
                  </div>

                  <!-- 独立装备筛选 (match_items) -->
                  <div class="relative" v-if="form.dataQuery.entity === 'match_items'" @click.stop>
                    <label class="block lc-kicker mb-1.5 text-lc-ochre">约束包含装备 // ITEM ENTITY</label>
                    <div
                      @click="toggleDropdown('item')"
                      class="w-full min-h-10.5 bg-lc-surface border-2 border-lc-ink rounded-lg px-3 py-1.5 text-xs text-lc-text cursor-pointer flex flex-wrap gap-1.5 items-center lc-shadow-sm"
                    >
                      <span
                        v-for="iid in getArrayVal(form.dataQuery.filters.itemId)"
                        :key="iid"
                        class="inline-flex items-center gap-1.5 bg-lc-ochre-soft border-[1.5px] border-lc-ink rounded-md pr-2 pl-1 py-0.5 text-xs font-bold text-lc-text"
                      >
                        <img :src="getItemData(iid)?.icon" class="w-5 h-5 rounded-xs border border-lc-ink object-cover" />
                        <span>{{ getItemData(iid)?.name }}</span>
                        <X class="w-3 h-3 hover:text-lc-vermilion cursor-pointer" @click.stop="toggleArrayItem('itemId', iid)" />
                      </span>
                      <span v-if="!getArrayVal(form.dataQuery.filters.itemId).length" class="text-lc-muted">
                        未限制具体装备，点击搜索装备...
                      </span>
                    </div>
                    <div
                      v-if="activeDropdown === 'item'"
                      class="absolute bottom-full mb-2 z-50 w-full bg-lc-surface border-2 border-lc-ink rounded-lg lc-shadow-lg overflow-hidden flex flex-col"
                    >
                      <div class="p-2.5 border-b-2 border-lc-ink bg-lc-surface-alt">
                        <input
                          v-model="searchQueries.item"
                          type="text"
                          class="ui-input text-xs py-1.5"
                          placeholder="输入搜索装备..."
                          autofocus
                        />
                      </div>
                      <div class="max-h-60 overflow-y-auto p-2 ui-scrollbar grid grid-cols-1 sm:grid-cols-2 gap-1">
                        <div
                          v-for="item in filteredItems"
                          :key="item.id"
                          @click="toggleArrayItem('itemId', item.id)"
                          class="px-2.5 py-1.5 hover:bg-lc-surface-alt rounded-md cursor-pointer flex items-center gap-2.5 text-xs transition-colors"
                        >
                          <div
                            class="w-4 h-4 rounded-xs border-2 border-lc-ink flex items-center justify-center shrink-0"
                            :class="getArrayVal(form.dataQuery.filters.itemId).includes(item.id) ? 'bg-lc-cobalt text-lc-cobalt-ink' : 'bg-lc-surface'"
                          >
                            <Check class="w-3 h-3" v-if="getArrayVal(form.dataQuery.filters.itemId).includes(item.id)" />
                          </div>
                          <img :src="item.icon" class="w-6 h-6 rounded-sm border-[1.5px] border-lc-ink object-cover shrink-0" />
                          <span class="text-lc-text font-bold truncate">{{ item.name }}</span>
                        </div>
                      </div>
                    </div>
                  </div>

                  <!-- 独立强化符文筛选 (match_augments) -->
                  <div class="relative" v-if="form.dataQuery.entity === 'match_augments'" @click.stop>
                    <label class="block lc-kicker mb-1.5 text-lc-plum">约束强化符文 // AUGMENT ENTITY</label>
                    <div
                      @click="toggleDropdown('augment')"
                      class="w-full min-h-10.5 bg-lc-surface border-2 border-lc-ink rounded-lg px-3 py-1.5 text-xs text-lc-text cursor-pointer flex flex-wrap gap-1.5 items-center lc-shadow-sm"
                    >
                      <span
                        v-for="aid in getArrayVal(form.dataQuery.filters.augmentId)"
                        :key="aid"
                        class="inline-flex items-center gap-1.5 bg-lc-plum-soft border-[1.5px] border-lc-ink rounded-md pr-2 pl-1 py-0.5 text-xs font-bold text-lc-text"
                      >
                        <img :src="getAugmentData(aid)?.icon" class="w-5 h-5 rounded-xs border border-lc-ink object-cover bg-lc-recessed" />
                        <span :class="getAugmentData(aid)?.tier === 3 ? 'text-lc-plum font-black' : getAugmentData(aid)?.tier === 2 ? 'text-lc-ochre font-bold' : 'text-lc-text'">
                          {{ getAugmentData(aid)?.name }}
                        </span>
                        <X class="w-3 h-3 hover:text-lc-vermilion cursor-pointer" @click.stop="toggleArrayItem('augmentId', aid)" />
                      </span>
                      <span v-if="!getArrayVal(form.dataQuery.filters.augmentId).length" class="text-lc-muted">
                        未限制具体强化符文，点击搜索符文...
                      </span>
                    </div>
                    <div
                      v-if="activeDropdown === 'augment'"
                      class="absolute bottom-full mb-2 z-50 w-full bg-lc-surface border-2 border-lc-ink rounded-lg lc-shadow-lg overflow-hidden flex flex-col"
                    >
                      <div class="p-2.5 border-b-2 border-lc-ink bg-lc-surface-alt">
                        <input
                          v-model="searchQueries.augment"
                          type="text"
                          class="ui-input text-xs py-1.5"
                          placeholder="输入搜索强化符文..."
                          autofocus
                        />
                      </div>
                      <div class="max-h-60 overflow-y-auto p-2 ui-scrollbar grid grid-cols-1 sm:grid-cols-2 gap-1">
                        <div
                          v-for="aug in filteredAugments"
                          :key="aug.id"
                          @click="toggleArrayItem('augmentId', aug.id)"
                          class="px-2.5 py-1.5 hover:bg-lc-surface-alt rounded-md cursor-pointer flex items-center gap-2.5 text-xs transition-colors"
                        >
                          <div
                            class="w-4 h-4 rounded-xs border-2 border-lc-ink flex items-center justify-center shrink-0"
                            :class="getArrayVal(form.dataQuery.filters.augmentId).includes(aug.id) ? 'bg-lc-cobalt text-lc-cobalt-ink' : 'bg-lc-surface'"
                          >
                            <Check class="w-3 h-3" v-if="getArrayVal(form.dataQuery.filters.augmentId).includes(aug.id)" />
                          </div>
                          <img :src="aug.icon" class="w-6 h-6 rounded-sm border-[1.5px] border-lc-ink object-cover bg-lc-recessed shrink-0" />
                          <span
                            class="font-bold truncate flex-1"
                            :class="aug.tier === 3 ? 'text-lc-plum font-black' : aug.tier === 2 ? 'text-lc-ochre' : 'text-lc-text'"
                          >
                            {{ aug.name }}
                          </span>
                        </div>
                      </div>
                    </div>
                  </div>
                </div>
              </div>
            </section>

            <!-- 步骤四：核心指标与沙盒计算 -->
            <section :ref="(el) => sectionRefs[3] = el as any" class="ui-card overflow-hidden">
              <div class="lc-panel-header">
                <div class="flex items-center gap-2.5">
                  <div class="w-8 h-8 rounded-md bg-lc-plum-soft text-lc-plum border-2 border-lc-ink flex items-center justify-center shrink-0">
                    <Database class="w-4 h-4" />
                  </div>
                  <div>
                    <div class="lc-kicker text-lc-plum">STEP 04 // AGGREGATION &amp; METRICS</div>
                    <h3 class="text-base font-black text-lc-text">步骤四：核心指标与沙盒计算</h3>
                  </div>
                </div>
                <span class="lc-badge lc-badge-plum lc-tabular">{{ form.dataQuery.metrics.length }} METRICS</span>
              </div>

              <div class="p-5 sm:p-6 space-y-6">
                <!-- GroupBy -->
                <div class="relative" @click.stop>
                  <label class="block text-xs font-extrabold text-lc-text">数据分类归档维度 (GROUP BY)</label>
                  <div class="text-[11px] text-lc-muted mt-1 mb-2.5 leading-relaxed">
                    将同一类数据压缩为一条记录（多用于饼图、排行榜）。
                    <strong class="text-lc-ochre">绘制单局趋势折线图时请留空。</strong>
                  </div>
                  <div
                    @click="toggleDropdown('group')"
                    class="w-full min-h-10.5 bg-lc-surface border-2 border-lc-ink rounded-lg px-3 py-1.5 text-xs text-lc-text cursor-pointer flex flex-wrap gap-1.5 items-center lc-shadow-sm"
                  >
                    <span
                      v-for="g in getArrayVal(form.dataQuery.groupBy, true)"
                      :key="g"
                      class="lc-badge lc-badge-plum flex items-center gap-1"
                    >
                      <span>
                        按 {{ g === 'position' ? '分路位置' : g === 'champion_id' ? '所用英雄' : g === 'item_id' ? '购买装备' : g === 'augment_id' ? '强化符文' : g === 'queue_id' ? '游戏模式' : '其他' }} 归档
                      </span>
                      <X class="w-3 h-3 hover:text-lc-vermilion cursor-pointer" @click.stop="toggleArrayItem('groupBy', g, true)" />
                    </span>
                    <span v-if="!getArrayVal(form.dataQuery.groupBy, true).length" class="text-lc-muted">
                      不进行归档融合处理...
                    </span>
                  </div>
                  <div
                    v-if="activeDropdown === 'group'"
                    class="absolute z-50 w-full top-full mt-2 bg-lc-surface border-2 border-lc-ink rounded-lg lc-shadow-lg p-2 grid grid-cols-2 gap-1.5"
                  >
                    <div
                      v-for="opt in [{val:'position', label:'分路位置'}, {val:'champion_id', label:'所用英雄'}, {val:'item_id', label:'购买装备'}, {val:'augment_id', label:'强化符文'}, {val:'queue_id', label:'游戏模式'}]"
                      :key="opt.val"
                      @click="toggleArrayItem('groupBy', opt.val, true)"
                      class="px-3 py-2 hover:bg-lc-surface-alt rounded-md cursor-pointer flex items-center gap-2.5 text-xs transition-colors"
                    >
                      <div
                        class="w-4 h-4 rounded-xs border-2 border-lc-ink flex items-center justify-center shrink-0"
                        :class="getArrayVal(form.dataQuery.groupBy, true).includes(opt.val) ? 'bg-lc-cobalt text-lc-cobalt-ink' : 'bg-lc-surface'"
                      >
                        <Check class="w-3 h-3" v-if="getArrayVal(form.dataQuery.groupBy, true).includes(opt.val)" />
                      </div>
                      <span class="text-lc-text font-bold">按 {{ opt.label }}</span>
                    </div>
                  </div>
                </div>

                <!-- Metrics List -->
                <div class="space-y-4 pt-5 border-t-2 border-lc-ink-subtle">
                  <div class="flex flex-wrap items-center justify-between gap-3">
                    <div>
                      <label class="block text-xs font-extrabold text-lc-text">
                        指标提取与计算沙盒 <span class="text-lc-vermilion">*</span>
                      </label>
                      <div class="text-[11px] text-lc-muted mt-0.5 leading-relaxed">
                        选择单个字典字段映射，或编写 SQLite 数学公式进行高阶运算。
                      </div>
                    </div>
                    <button
                      type="button"
                      @click="addMetric"
                      class="ui-btn ui-btn-primary text-xs py-1.5 px-3"
                    >
                      <Plus class="w-3.5 h-3.5" />
                      <span>添加提取规则</span>
                    </button>
                  </div>

                  <div
                    v-if="form.dataQuery.metrics.length === 0"
                    class="ui-card-recessed p-5 text-center text-xs text-lc-muted"
                  >
                    尚未添加任何指标，点击右上角「添加提取规则」开始配置。
                  </div>

                  <div
                    v-for="(metric, idx) in form.dataQuery.metrics"
                    :key="idx"
                    class="ui-card-flat bg-lc-surface-alt p-4 flex flex-col gap-3.5 relative"
                  >
                    <div class="flex flex-wrap items-center justify-between gap-2 pb-3 border-b-[1.5px] border-lc-ink-subtle">
                      <div class="flex items-center gap-2 flex-wrap">
                        <span class="lc-badge lc-tabular">#{{ Number(idx) + 1 }}</span>
                        <button
                          type="button"
                          @click="metric._isFormula = false"
                          class="px-2.5 py-1 rounded-md text-xs font-extrabold border-[1.5px] cursor-pointer transition-colors"
                          :class="!metric._isFormula
                            ? 'bg-lc-cobalt text-lc-cobalt-ink border-lc-ink'
                            : 'bg-lc-surface text-lc-muted border-lc-ink-subtle hover:text-lc-text'"
                        >
                          单一字段映射
                        </button>
                        <button
                          type="button"
                          @click="metric._isFormula = true"
                          class="px-2.5 py-1 rounded-md text-xs font-extrabold border-[1.5px] cursor-pointer transition-colors flex items-center gap-1"
                          :class="metric._isFormula
                            ? 'bg-lc-plum text-lc-plum-ink border-lc-ink'
                            : 'bg-lc-surface text-lc-muted border-lc-ink-subtle hover:text-lc-text'"
                        >
                          <span>高级公式计算</span>
                          <span class="px-1 rounded-xs text-[9px] bg-lc-ochre text-lc-ochre-ink border border-lc-ink">PRO</span>
                        </button>
                      </div>

                      <button
                        type="button"
                        @click="form.dataQuery.metrics.splice(idx, 1)"
                        class="ui-btn-icon w-7 h-7 text-lc-vermilion hover:bg-lc-vermilion-soft"
                        title="删除此规则"
                      >
                        <Trash2 class="w-3.5 h-3.5" />
                      </button>
                    </div>

                    <div class="grid grid-cols-1 @xl:grid-cols-12 gap-4">
                      <!-- 模式 A: 单一字段 -->
                      <div v-if="!metric._isFormula" class="@xl:col-span-5 flex flex-col justify-end relative" @click.stop>
                        <label class="block text-xs font-extrabold text-lc-text mb-1">1. 选择数据库字段</label>
                        <div class="text-[10px] text-lc-muted mb-1.5">从底层字典直接映射</div>
                        <div
                          @click="toggleDropdown(`metric_${idx}`)"
                          class="ui-input py-2 text-xs cursor-pointer flex justify-between items-center"
                        >
                          <span class="truncate font-bold" :class="!metric.field && 'text-lc-muted font-normal'">
                            {{ metric.field ? (dictionaries.metrics[metric.field] ? `${dictionaries.metrics[metric.field]}` : metric.field) : '点击搜索字典字段...' }}
                          </span>
                          <ChevronDown class="w-4 h-4 text-lc-muted shrink-0" />
                        </div>

                        <div
                          v-if="activeDropdown === `metric_${idx}`"
                          class="absolute z-50 w-full top-full mt-2 bg-lc-surface border-2 border-lc-ink rounded-lg lc-shadow-lg overflow-hidden flex flex-col"
                        >
                          <div class="p-2.5 border-b-2 border-lc-ink bg-lc-surface-alt">
                            <input
                              v-model="searchQueries.metric"
                              type="text"
                              class="ui-input text-xs py-1.5"
                              placeholder="搜索字段名，如：伤害..."
                              autofocus
                            />
                          </div>
                          <div class="max-h-56 overflow-y-auto p-1.5 ui-scrollbar">
                            <div
                              @click="metric.field = 'game_creation'; activeDropdown = null"
                              class="px-3 py-2 hover:bg-lc-surface-alt rounded-md cursor-pointer flex justify-between items-center text-xs border-b border-dashed border-lc-ink-subtle"
                            >
                              <span class="text-lc-text font-bold">对局创建时间戳</span>
                              <span class="text-[10px] lc-tabular text-lc-muted">game_creation</span>
                            </div>
                            <div
                              v-for="mOpt in filteredMetrics"
                              :key="mOpt.key"
                              @click="metric.field = mOpt.key; activeDropdown = null"
                              class="px-3 py-2 hover:bg-lc-surface-alt rounded-md cursor-pointer flex justify-between items-center text-xs gap-2"
                            >
                              <span class="text-lc-text font-bold truncate">{{ mOpt.name }}</span>
                              <span class="text-[10px] lc-tabular text-lc-muted shrink-0">{{ mOpt.key }}</span>
                            </div>
                          </div>
                        </div>
                      </div>

                      <!-- 模式 B: 高级公式 -->
                      <div v-if="metric._isFormula" class="@xl:col-span-12 flex flex-col gap-2 relative ui-card-recessed p-3">
                        <div class="flex flex-wrap items-center justify-between gap-2">
                          <label class="block text-xs font-extrabold text-lc-text">1. 编写原生 SQLite 运算沙盒公式</label>
                          <div class="flex gap-2">
                            <button
                              type="button"
                              @click.stop="metric.expression = (metric.expression||'') + ' MAX(game_duration / 60.0, 1) '"
                              class="px-2 py-1 rounded-md text-[10px] font-extrabold bg-lc-surface border-[1.5px] border-lc-ink text-lc-text hover:bg-lc-ochre-soft cursor-pointer"
                            >
                              + 插入分均分母
                            </button>
                            <button
                              type="button"
                              @click.stop="activeDropdown = activeDropdown === `dict_${idx}` ? null : `dict_${idx}`"
                              class="px-2 py-1 rounded-md text-[10px] font-extrabold bg-lc-cobalt-soft border-[1.5px] border-lc-cobalt text-lc-cobalt cursor-pointer flex items-center gap-1"
                            >
                              <Search class="w-3 h-3" />
                              <span>查阅可用变量</span>
                            </button>
                          </div>
                        </div>
                        <textarea
                          v-model="metric.expression"
                          rows="2"
                          class="ui-input lc-tabular text-xs text-lc-cobalt resize-none"
                          placeholder="例如: physical_damage_dealt / MAX(game_duration / 60.0, 1)"
                        ></textarea>

                        <!-- 悬浮字典查阅器 -->
                        <div
                          v-if="activeDropdown === `dict_${idx}`"
                          @click.stop
                          class="absolute z-50 w-72 right-0 top-full mt-2 bg-lc-surface border-2 border-lc-ink rounded-lg lc-shadow-lg overflow-hidden flex flex-col"
                        >
                          <div class="p-2 border-b-2 border-lc-ink bg-lc-surface-alt">
                            <input
                              v-model="searchQueries.metric"
                              type="text"
                              class="ui-input text-xs py-1"
                              placeholder="搜索变量名以插入..."
                            />
                          </div>
                          <div class="max-h-60 overflow-y-auto p-1.5 ui-scrollbar">
                            <div
                              v-for="mOpt in filteredMetrics"
                              :key="mOpt.key"
                              @click="metric.expression = (metric.expression||'') + ' ' + mOpt.key + ' '; activeDropdown = null"
                              class="px-2.5 py-2 hover:bg-lc-cobalt-soft rounded-md cursor-pointer flex flex-col gap-0.5 transition-colors"
                            >
                              <span class="text-lc-text font-bold text-xs">{{ mOpt.name }}</span>
                              <span class="text-[10px] lc-tabular text-lc-cobalt">{{ mOpt.key }}</span>
                            </div>
                          </div>
                        </div>
                      </div>

                      <!-- 聚合算法 -->
                      <div :class="metric._isFormula ? '@xl:col-span-6' : '@xl:col-span-4'">
                        <label class="block text-xs font-extrabold text-lc-text mb-1">2. 结果处理算法</label>
                        <div class="text-[10px] text-lc-muted mb-1.5">折线/散点选不聚合，雷达选平均</div>
                        <select v-model="metric.aggregate" class="ui-select text-xs py-2">
                          <option value="">原始计算值不聚合</option>
                          <option value="avg">求多场平均值 (AVG)</option>
                          <option value="sum">数值累加求和 (SUM)</option>
                          <option value="max">寻找最高极大值 (MAX)</option>
                          <option value="min">寻找最低极小值 (MIN)</option>
                          <option value="count">出现次数统计 (COUNT)</option>
                        </select>
                      </div>

                      <!-- 变量别名 -->
                      <div :class="metric._isFormula ? '@xl:col-span-6' : '@xl:col-span-3'">
                        <label class="block text-xs font-extrabold text-lc-text mb-1">
                          3. 变量别名 <span class="text-lc-vermilion">*</span>
                        </label>
                        <div class="text-[10px] text-lc-muted mb-1.5">纯英文标识名（必填）</div>
                        <input
                          v-model="metric.alias"
                          type="text"
                          class="ui-input text-xs py-2 lc-tabular"
                          placeholder="如: calc_dpm"
                        />
                      </div>
                    </div>
                  </div>
                </div>

                <!-- 排序与输出限制 -->
                <div class="grid grid-cols-1 @xl:grid-cols-12 gap-5 pt-5 border-t-2 border-lc-ink-subtle">
                  <div class="@xl:col-span-7 flex flex-col justify-end">
                    <label class="block text-xs font-extrabold text-lc-text">结果输出排序依据</label>
                    <div class="text-[11px] text-lc-muted mt-1 mb-2.5 leading-relaxed">
                      绘制时间折线图建议按时间戳别名「从小到大」正向排序。
                    </div>
                    <div class="flex gap-2">
                      <select v-model="form.dataQuery.sortBy.field" class="ui-select flex-1 text-xs">
                        <option value="">默认顺序</option>
                        <option v-for="alias in availableAliases" :key="alias" :value="alias">依变量：{{ alias }}</option>
                      </select>
                      <select
                        v-if="form.dataQuery.sortBy.field"
                        v-model="form.dataQuery.sortBy.direction"
                        class="ui-select w-36 shrink-0 text-xs"
                      >
                        <option value="DESC">从大到小</option>
                        <option value="ASC">从小到大</option>
                      </select>
                    </div>
                  </div>

                  <div class="@xl:col-span-5 flex flex-col justify-end">
                    <label class="block text-xs font-extrabold text-lc-text">结果输出数量上限</label>
                    <div class="text-[11px] text-lc-muted mt-1 mb-2.5 leading-relaxed">
                      截断输出条数（例如 Top 10 排行榜）。
                    </div>
                    <input
                      v-model.number="form.dataQuery.outputLimit"
                      type="number"
                      class="ui-input lc-tabular [appearance:textfield] [&::-webkit-outer-spin-button]:appearance-none [&::-webkit-inner-spin-button]:appearance-none"
                      placeholder="留空代表不截断"
                    />
                  </div>
                </div>
              </div>
            </section>

            <!-- 步骤五：视觉渲染映射 -->
            <section :ref="(el) => sectionRefs[4] = el as any" class="ui-card overflow-hidden">
              <div class="lc-panel-header">
                <div class="flex items-center gap-2.5">
                  <div class="w-8 h-8 rounded-md bg-lc-vermilion-soft text-lc-vermilion border-2 border-lc-ink flex items-center justify-center shrink-0">
                    <PieChart class="w-4 h-4" />
                  </div>
                  <div>
                    <div class="lc-kicker text-lc-vermilion">STEP 05 // VISUALIZATION MAPPING</div>
                    <h3 class="text-base font-black text-lc-text">步骤五：视觉渲染映射</h3>
                  </div>
                </div>
                <span class="lc-badge lc-badge-vermilion">{{ form.visualization.type.toUpperCase() }}</span>
              </div>

              <div class="p-5 sm:p-6 space-y-6">
                <div class="grid grid-cols-1 @xl:grid-cols-2 gap-5">
                  <div class="flex flex-col justify-end">
                    <label class="block text-xs font-extrabold text-lc-text">
                      底层呈现图表类型 <span class="text-lc-vermilion">*</span>
                    </label>
                    <div class="text-[11px] text-lc-muted mt-1 mb-2.5">决定最后选用哪种图表组件渲染。</div>
                    <select v-model="form.visualization.type" @change="handleChartTypeChange" class="ui-select">
                      <option value="stat-card">数值看板卡片 (展示醒目的独立数据值)</option>
                      <option value="line">折线趋势图 (多用于单局表现轨迹)</option>
                      <option value="bar">多维柱状图 (多用于直观对比高低)</option>
                      <option value="radar">能力雷达图 (多用于六边形综合评估)</option>
                      <option value="scatter">分布散点图 (寻找双重数据属性关联)</option>
                      <option value="pie">环状饼图 (展示分类数据的占比)</option>
                      <option value="list">排行榜单 (列表化自顶向下罗列)</option>
                    </select>
                  </div>

                  <div class="flex flex-col justify-end">
                    <label class="block text-xs font-extrabold text-lc-text">
                      多人对比渲染模式 <span class="text-lc-vermilion">*</span>
                    </label>
                    <div class="text-[11px] text-lc-muted mt-1 mb-2.5">
                      折线/雷达/散点推荐「独立叠加」，柱状/饼图/榜单推荐「横向聚合」。
                    </div>
                    <select v-model="form.visualization.compareMode" class="ui-select">
                      <option value="overlay">独立叠加模式 (不同玩家各自独立曲线/雷达)</option>
                      <option value="aggregate">横向聚合模式 (不同玩家汇集对比长短大小)</option>
                    </select>
                  </div>
                </div>

                <!-- Category Field (pie / list) -->
                <div class="grid grid-cols-1 @xl:grid-cols-2 gap-5" v-if="['pie','list'].includes(form.visualization.type)">
                  <div class="flex flex-col justify-end">
                    <label class="block text-xs font-extrabold text-lc-text">类目标签映射</label>
                    <div class="text-[11px] text-lc-muted mt-1 mb-2.5">
                      指定哪个变量作为饼图切片或列表项名称，通常与步骤四的归档维度一致。
                    </div>
                    <select v-model="form.visualization.categoryField" class="ui-select">
                      <option value="">留空 (根据归档维度自动推断)</option>
                      <option v-for="f in availableVizFields" :key="f" :value="f">强制指定为：{{ f }}</option>
                    </select>
                  </div>
                </div>

                <!-- XY Axis (line / bar / scatter) -->
                <div class="grid grid-cols-1 @xl:grid-cols-2 gap-5" v-if="['line','bar','scatter'].includes(form.visualization.type)">
                  <div class="flex flex-col justify-end">
                    <label class="block text-xs font-extrabold text-lc-text">横轴映射 (X-AXIS)</label>
                    <div class="text-[11px] text-lc-muted mt-1 mb-2.5">折线图与柱状图底部的横坐标变量来源。</div>
                    <div class="flex gap-2">
                      <select v-model="form.visualization.xAxis.field" class="ui-select flex-1 text-xs">
                        <option value="">默认递增序列</option>
                        <option v-for="f in availableVizFields" :key="f" :value="f">选用变量：{{ f }}</option>
                      </select>
                      <select
                        v-if="form.visualization.xAxis.field === '' || form.visualization.xAxis.field"
                        v-model="form.visualization.xAxis.format"
                        class="ui-select w-30 shrink-0 text-xs"
                      >
                        <option value="index">排序索引</option>
                        <option value="time">时间戳</option>
                        <option value="value">纯数值</option>
                      </select>
                    </div>
                  </div>

                  <div class="flex flex-col justify-end" v-if="form.visualization.type === 'scatter'">
                    <label class="block text-xs font-extrabold text-lc-text">纵轴映射 (Y-AXIS)</label>
                    <div class="text-[11px] text-lc-muted mt-1 mb-2.5">散点图专属纵坐标变量绑定。</div>
                    <select v-model="form.visualization.yAxis.field" class="ui-select text-xs">
                      <option value="">默认配置</option>
                      <option v-for="f in availableVizFields" :key="f" :value="f">选用变量：{{ f }}</option>
                    </select>
                  </div>
                </div>

                <!-- Series List -->
                <div class="space-y-4 pt-5 border-t-2 border-lc-ink-subtle">
                  <div class="flex flex-wrap items-center justify-between gap-3">
                    <div>
                      <label class="block text-xs font-extrabold text-lc-text">
                        数据展示序列挂载 <span class="text-lc-vermilion">*</span>
                      </label>
                      <div class="text-[11px] text-lc-muted mt-0.5">
                        配置要绘制的曲线、柱子或雷达角，并绑定步骤四的变量别名。
                      </div>
                    </div>
                    <button
                      type="button"
                      @click="addSeries"
                      class="ui-btn ui-btn-primary text-xs py-1.5 px-3"
                    >
                      <Plus class="w-3.5 h-3.5" />
                      <span>添加一个展示系列</span>
                    </button>
                  </div>

                  <div
                    v-if="form.visualization.series.length === 0"
                    class="ui-card-recessed p-5 text-center text-xs text-lc-muted"
                  >
                    尚未挂载展示系列，点击右上角「添加一个展示系列」绑定输出变量。
                  </div>

                  <div
                    v-for="(serie, idx) in form.visualization.series"
                    :key="idx"
                    class="ui-card-flat bg-lc-surface-alt p-4 grid grid-cols-1 @xl:grid-cols-12 gap-3 items-end"
                  >
                    <div class="@xl:col-span-4">
                      <label class="block lc-kicker mb-1.5">变量结果</label>
                      <select v-model="serie.field" class="ui-select text-xs py-2">
                        <option value="">选择变量别名...</option>
                        <option v-for="alias in availableAliases" :key="alias" :value="alias">{{ alias }}</option>
                      </select>
                    </div>

                    <div class="@xl:col-span-4">
                      <label class="block lc-kicker mb-1.5">图例展示文本</label>
                      <input
                        v-model="serie.name"
                        type="text"
                        class="ui-input text-xs py-2"
                        placeholder="界面显示名称"
                      />
                    </div>

                    <div class="@xl:col-span-2">
                      <label class="block lc-kicker mb-1.5">雷达上限</label>
                      <input
                        v-model.number="serie.max"
                        type="number"
                        class="ui-input text-xs py-2 lc-tabular [appearance:textfield] [&::-webkit-outer-spin-button]:appearance-none [&::-webkit-inner-spin-button]:appearance-none"
                        placeholder="选填"
                      />
                    </div>

                    <div class="@xl:col-span-2 flex items-center justify-between @xl:justify-end gap-2">
                      <div class="flex flex-col items-center">
                        <label class="block lc-kicker mb-1">色相</label>
                        <div class="relative w-8 h-8 rounded-md overflow-hidden border-2 border-lc-ink lc-shadow-sm cursor-pointer">
                          <input v-model="serie.color" type="color" class="absolute -top-2 -left-2 w-12 h-12 cursor-pointer" />
                        </div>
                      </div>
                      <button
                        type="button"
                        @click="form.visualization.series.splice(idx, 1)"
                        class="ui-btn-icon w-8 h-8 text-lc-vermilion hover:bg-lc-vermilion-soft mt-4"
                        title="删除系列"
                      >
                        <Trash2 class="w-4 h-4" />
                      </button>
                    </div>
                  </div>
                </div>
              </div>
            </section>
          </div>
        </main>
      </div>

      <!-- PANE 2: Live Preview & Blueprint JSON Pane -->
      <aside
        v-if="showPreviewPane && form"
        class="lg:w-[340px] xl:w-[360px] 2xl:w-[410px] shrink-0 border-t-2 lg:border-t-0 lg:border-l-2 border-lc-ink bg-lc-surface flex flex-col overflow-hidden max-h-[46vh] lg:max-h-none"
      >
        <div class="lc-panel-header">
          <div class="inline-flex items-center p-0.5 rounded-md bg-lc-recessed border-2 border-lc-ink gap-1">
            <button
              type="button"
              @click="previewTab = 'preview'"
              class="px-2.5 py-1 rounded-xs text-[11px] font-extrabold cursor-pointer transition-colors"
              :class="previewTab === 'preview' ? 'bg-lc-cobalt text-lc-cobalt-ink' : 'text-lc-muted hover:text-lc-text'"
            >
              实时预览
            </button>
            <button
              type="button"
              @click="previewTab = 'json'"
              class="px-2.5 py-1 rounded-xs text-[11px] font-extrabold cursor-pointer transition-colors"
              :class="previewTab === 'json' ? 'bg-lc-cobalt text-lc-cobalt-ink' : 'text-lc-muted hover:text-lc-text'"
            >
              JSON 蓝图
            </button>
          </div>

          <div class="flex items-center gap-1.5">
            <button
              v-if="previewTab === 'preview'"
              type="button"
              @click="refreshPreview"
              class="ui-btn-icon w-7 h-7"
              title="重新渲染预览"
            >
              <RefreshCw class="w-3.5 h-3.5" :class="{ 'animate-spin': previewLoading }" />
            </button>
            <button
              v-else
              type="button"
              @click="copyLiveJson"
              class="ui-btn text-[11px] py-1 px-2.5"
            >
              <ClipboardCopy class="w-3.5 h-3.5" />
              <span>复制 JSON</span>
            </button>
          </div>
        </div>

        <!-- TAB A: Live Chart Preview -->
        <div v-if="previewTab === 'preview'" class="flex-1 overflow-y-auto ui-scrollbar p-4 flex flex-col gap-4">
          <!-- Data Source Mode Toggle -->
          <div class="flex items-center justify-between gap-2">
            <span class="lc-kicker">PREVIEW SOURCE</span>
            <div class="inline-flex items-center p-0.5 rounded-md bg-lc-recessed border-[1.5px] border-lc-ink gap-1">
              <button
                type="button"
                @click="previewSource = 'mock'"
                class="px-2 py-0.5 rounded-xs text-[10px] font-extrabold cursor-pointer"
                :class="previewSource === 'mock' ? 'bg-lc-ochre text-lc-ochre-ink' : 'text-lc-muted hover:text-lc-text'"
              >
                模拟样本
              </button>
              <button
                type="button"
                @click="previewSource = 'live'"
                :disabled="!canUseLiveData"
                class="px-2 py-0.5 rounded-xs text-[10px] font-extrabold cursor-pointer disabled:opacity-40 disabled:cursor-not-allowed"
                :class="previewSource === 'live' ? 'bg-lc-sage text-lc-sage-ink' : 'text-lc-muted hover:text-lc-text'"
                :title="canUseLiveData ? '使用当前玩家真实战绩库运行查询' : '请先选择/连接玩家后使用真实数据'"
              >
                真实数据
              </button>
            </div>
          </div>

          <!-- Readiness Checklist -->
          <div class="grid grid-cols-4 gap-1.5">
            <div
              class="px-2 py-1.5 rounded-md border-[1.5px] text-center text-[10px] font-extrabold"
              :class="readiness.id ? 'bg-lc-sage-soft border-lc-sage text-lc-sage' : 'bg-lc-recessed border-lc-ink-subtle text-lc-muted'"
            >
              标识 {{ readiness.id ? '✓' : '·' }}
            </div>
            <div
              class="px-2 py-1.5 rounded-md border-[1.5px] text-center text-[10px] font-extrabold"
              :class="readiness.name ? 'bg-lc-sage-soft border-lc-sage text-lc-sage' : 'bg-lc-recessed border-lc-ink-subtle text-lc-muted'"
            >
              标题 {{ readiness.name ? '✓' : '·' }}
            </div>
            <div
              class="px-2 py-1.5 rounded-md border-[1.5px] text-center text-[10px] font-extrabold"
              :class="readiness.metrics ? 'bg-lc-sage-soft border-lc-sage text-lc-sage' : 'bg-lc-recessed border-lc-ink-subtle text-lc-muted'"
            >
              指标 {{ readiness.metrics ? '✓' : '·' }}
            </div>
            <div
              class="px-2 py-1.5 rounded-md border-[1.5px] text-center text-[10px] font-extrabold"
              :class="readiness.series ? 'bg-lc-sage-soft border-lc-sage text-lc-sage' : 'bg-lc-recessed border-lc-ink-subtle text-lc-muted'"
            >
              系列 {{ readiness.series ? '✓' : '·' }}
            </div>
          </div>

          <!-- Live Framed Preview Panel -->
          <div class="ui-card-flat overflow-hidden flex flex-col">
            <div class="px-3.5 py-2.5 bg-lc-surface-alt border-b-[1.5px] border-lc-ink flex items-center justify-between gap-2">
              <div class="min-w-0">
                <div class="text-xs font-black text-lc-text truncate">
                  {{ form.manifest.name || '未命名图表预览' }}
                </div>
                <div class="text-[10px] text-lc-muted truncate">
                  {{ form.manifest.description || '实时草稿渲染画布' }}
                </div>
              </div>
              <span class="lc-badge lc-badge-cobalt shrink-0">{{ form.visualization.type }}</span>
            </div>

            <div class="relative h-64 w-full bg-lc-surface p-3 overflow-hidden">
              <div
                v-if="previewLoading"
                class="absolute inset-0 flex flex-col items-center justify-center gap-2 text-lc-muted bg-lc-surface"
              >
                <RefreshCw class="w-5 h-5 animate-spin text-lc-cobalt" />
                <span class="text-xs font-bold">正在编译渲染预览...</span>
              </div>

              <div
                v-else-if="previewError"
                class="absolute inset-0 p-4 flex flex-col items-center justify-center text-center gap-2"
              >
                <AlertCircle class="w-7 h-7 text-lc-vermilion" />
                <span class="text-xs font-black text-lc-vermilion">预览渲染异常</span>
                <span class="text-[11px] text-lc-muted break-all leading-relaxed">{{ previewError }}</span>
              </div>

              <template v-else-if="previewResult">
                <BaseChart v-if="previewResult.isEcharts" :option="previewResult.option" />

                <div
                  v-else-if="previewResult.type === 'stat-card' && previewResult.data"
                  class="grid grid-cols-2 gap-2.5 h-full content-start overflow-y-auto ui-scrollbar"
                >
                  <template v-for="(pd, pIdx) in previewResult.data" :key="pIdx">
                    <div
                      v-for="(st, sIdx) in pd.stats"
                      :key="`${pIdx}-${sIdx}`"
                      class="ui-card-flat overflow-hidden flex flex-col justify-between min-h-20"
                    >
                      <div
                        class="h-1.5 w-full border-b-[1.5px] border-lc-ink"
                        :style="{ backgroundColor: harmonizeLigneClaireColor(st.color, undefined, Number(sIdx)) }"
                      ></div>
                      <div class="p-2.5">
                        <div class="text-[10px] font-bold text-lc-muted truncate">{{ st.label || '指标' }}</div>
                        <div
                          class="text-xl font-black lc-tabular mt-1"
                          :style="{ color: harmonizeLigneClaireColor(st.color, undefined, Number(sIdx)) }"
                        >
                          {{ st.value }}
                        </div>
                      </div>
                    </div>
                  </template>
                </div>

                <div
                  v-else-if="previewResult.type === 'list' && previewResult.data"
                  class="flex flex-col gap-1.5 h-full overflow-y-auto ui-scrollbar"
                >
                  <template v-for="(pd, pIdx) in previewResult.data" :key="pIdx">
                    <div
                      v-for="(item, i) in pd.items"
                      :key="`${pIdx}-${i}`"
                      class="flex items-center justify-between px-3 py-2 rounded-md bg-lc-surface-alt border-[1.5px] border-lc-ink text-xs"
                    >
                      <div class="flex items-center gap-2 min-w-0">
                        <span class="w-5 h-5 rounded-xs bg-lc-ochre text-lc-ochre-ink border border-lc-ink flex items-center justify-center text-[10px] font-black lc-tabular shrink-0">
                          {{ Number(i) + 1 }}
                        </span>
                        <span class="font-bold text-lc-text truncate">{{ item.name }}</span>
                      </div>
                      <span class="lc-tabular font-black text-lc-cobalt shrink-0">{{ item.value }}</span>
                    </div>
                  </template>
                </div>
              </template>

              <div
                v-else
                class="absolute inset-0 p-5 flex flex-col items-center justify-center text-center gap-2 text-lc-muted"
              >
                <Code2 class="w-7 h-7 text-lc-ink-subtle" />
                <span class="text-xs font-extrabold text-lc-text">等待绑定指标与展示系列</span>
                <span class="text-[11px] leading-relaxed">
                  在步骤四添加提取指标，并在步骤五挂载至少一个展示系列后，此处将自动呈现图表预览。
                </span>
              </div>
            </div>
          </div>

          <!-- Blueprint Spec Readout -->
          <div class="grid grid-cols-2 gap-2.5 text-xs">
            <div class="ui-card-recessed p-2.5">
              <div class="lc-kicker">ENTITY</div>
              <div class="font-extrabold lc-tabular text-lc-text mt-1 truncate">{{ form.dataQuery.entity }}</div>
            </div>
            <div class="ui-card-recessed p-2.5">
              <div class="lc-kicker">GRID SPAN</div>
              <div class="font-extrabold lc-tabular text-lc-text mt-1">{{ form.layout.grid }}</div>
            </div>
            <div class="ui-card-recessed p-2.5">
              <div class="lc-kicker">COMPARE MODE</div>
              <div class="font-extrabold lc-tabular text-lc-text mt-1">{{ form.visualization.compareMode }}</div>
            </div>
            <div class="ui-card-recessed p-2.5">
              <div class="lc-kicker">METRICS / SERIES</div>
              <div class="font-extrabold lc-tabular text-lc-cobalt mt-1">
                {{ form.dataQuery.metrics.length }} / {{ form.visualization.series.length }}
              </div>
            </div>
          </div>
        </div>

        <!-- TAB B: Live Blueprint JSON -->
        <div v-else class="flex-1 overflow-hidden p-4 flex flex-col gap-2.5">
          <div class="flex items-center justify-between text-[11px] text-lc-muted">
            <span class="lc-kicker">COMPILED MANIFEST OUTPUT</span>
            <span class="lc-tabular font-bold">{{ liveJsonText.length }} chars</span>
          </div>
          <pre class="flex-1 overflow-auto ui-scrollbar rounded-lg border-2 border-lc-ink bg-lc-recessed p-3.5 text-[11px] lc-tabular text-lc-text leading-relaxed select-text">{{ liveJsonText }}</pre>
        </div>
      </aside>
    </div>
  </div>
</template>

<script setup lang="ts">
import { ref, shallowRef, computed, onMounted, onUnmounted, watch } from 'vue';
import { useRoute, useRouter } from 'vue-router';
import {
  ArrowLeft, Save, PencilRuler, FileBadge, LayoutTemplate, Filter, Database, PieChart,
  Check, X, ChevronDown, Trash2, Plus, Download, AlertCircle, CheckCircle2, Search,
  Eye, RefreshCw, ClipboardCopy, Code2
} from 'lucide-vue-next';
import { usePluginStore } from '../store/plugins';
import { useUserStore } from '../store/user';
import { QUEUE_TYPES, POSITION_TYPES } from '../constants/game-dict';
import { METRICS_MAP } from '../constants/metrics';
import { gameDataService } from '../core/services/game-data';
import { dataProvider, type PlayerDataset } from '../core/providers';
import { PluginEngine } from '../core/plugins/engine';
import type { PluginConfig, RenderResult } from '../core/plugins/types';
import { getLigneClaireChartPalette, harmonizeLigneClaireColor } from '../assets/ligne-claire';
import BaseChart from '../components/ui/BaseChart.vue';

const route = useRoute();
const router = useRouter();
const pluginStore = usePluginStore();
const userStore = useUserStore();

const isEditing = computed(() => !!route.params.id);

const toast = ref({ show: false, message: '', type: 'success' as 'success' | 'error' });
let toastTimer: ReturnType<typeof setTimeout> | null = null;
let previewDebounce: ReturnType<typeof setTimeout> | null = null;

const showToast = (msg: string, type: 'success' | 'error' = 'success') => {
  toast.value = { show: true, message: msg, type };
  if (toastTimer) clearTimeout(toastTimer);
  toastTimer = setTimeout(() => { toast.value.show = false; }, 3000);
};

onUnmounted(() => {
  if (toastTimer) clearTimeout(toastTimer);
  if (previewDebounce) clearTimeout(previewDebounce);
});

const sections = [
  { title: '基础身份信息', subtitle: '定义标识与命名描述' },
  { title: '前端界面布局', subtitle: '图表尺寸与挂载场景' },
  { title: '数据提取范围', subtitle: '框定对局过滤条件' },
  { title: '核心指标算法', subtitle: '沙盒运算与提取变量' },
  { title: '视觉渲染映射', subtitle: '连接数据与图表呈现' }
];
const currentSection = ref(0);
const sectionRefs = ref<HTMLElement[]>([]);
const scrollContainer = ref<HTMLElement | null>(null);

const showPreviewPane = ref(true);
const previewTab = ref<'preview' | 'json'>('preview');
const previewSource = ref<'mock' | 'live'>('mock');
const previewLoading = ref(false);
const previewError = ref<string | null>(null);
const previewResult = shallowRef<RenderResult | null>(null);

const canUseLiveData = computed(() => Boolean(dataProvider.isReady && userStore.currentViewPlayer?.puuid));

const scrollToSection = (idx: number) => {
  currentSection.value = idx;
  if (sectionRefs.value[idx] && scrollContainer.value) {
    scrollContainer.value.scrollTo({
      top: sectionRefs.value[idx].offsetTop - 20,
      behavior: 'smooth'
    });
  }
};

const handleScroll = () => {
  if (!scrollContainer.value) return;
  const scrollTop = scrollContainer.value.scrollTop;
  let activeIdx = 0;
  for (let i = 0; i < sectionRefs.value.length; i++) {
    if (sectionRefs.value[i] && scrollTop >= sectionRefs.value[i].offsetTop - 100) {
      activeIdx = i;
    }
  }
  currentSection.value = activeIdx;
};

const form = ref<any>(null);
const cloneWarning = ref(false);
const tagInput = ref('');

const initForm = () => {
  const targetId = route.params.id as string;
  if (targetId) {
    const existing = pluginStore.allPlugins.find(p => p.manifest.id === targetId);
    if (existing) {
      const clone = JSON.parse(JSON.stringify(existing));
      if (clone.isCustom === false) {
        clone.manifest.id = `${clone.manifest.id}_custom`;
        clone.manifest.name = `${clone.manifest.name} (自定义副本)`;
        cloneWarning.value = true;
      }

      if (!clone.manifest.version) clone.manifest.version = '1.0.0';
      if (!clone.manifest.author) clone.manifest.author = '';
      if (!clone.manifest.tags) clone.manifest.tags = [];
      if (!clone.dataQuery.filters) clone.dataQuery.filters = {};
      if (!clone.dataQuery.groupBy) clone.dataQuery.groupBy = [];
      if (!clone.dataQuery.metrics) clone.dataQuery.metrics = [];
      if (!clone.dataQuery.sortBy) clone.dataQuery.sortBy = { field: '', direction: 'DESC' };
      if (!clone.visualization.xAxis) clone.visualization.xAxis = { field: '', format: 'index' };
      if (!clone.visualization.yAxis) clone.visualization.yAxis = { field: '' };
      if (!clone.visualization.compareMode) {
        clone.visualization.compareMode = ['bar', 'pie', 'list'].includes(clone.visualization.type) ? 'aggregate' : 'overlay';
      }
      if (!clone.visualization.series) clone.visualization.series = [];

      clone.dataQuery.metrics.forEach((m: any) => {
        m._isFormula = !!m.expression;
      });

      form.value = clone;
      return;
    }
  }

  form.value = {
    manifest: { id: '', name: '', description: '', version: '1.0.0', author: '', tags: [] },
    layout: { grid: 'col-span-1', mount: ['dashboard', 'compare'] },
    dataQuery: {
      entity: 'match_games',
      filters: { limit: 20, matchResult: 'all' },
      groupBy: [],
      metrics: [],
      sortBy: { field: '', direction: 'DESC' }
    },
    visualization: { type: 'line', compareMode: 'overlay', categoryField: '', xAxis: { field: '', format: 'index' }, yAxis: { field: '' }, series: [] }
  };
};

const handleChartTypeChange = () => {
  const type = form.value.visualization.type;
  if (['bar', 'pie', 'list'].includes(type)) {
    form.value.visualization.compareMode = 'aggregate';
  } else {
    form.value.visualization.compareMode = 'overlay';
  }
};

const championList = ref<any[]>([]);
const itemList = ref<any[]>([]);
const augmentList = ref<any[]>([]);

const dictionaries = {
  queues: QUEUE_TYPES,
  positions: POSITION_TYPES,
  metrics: METRICS_MAP
};

const searchQueries = ref({ champ: '', metric: '', item: '', augment: '' });
const activeDropdown = ref<string | null>(null);

const toggleDropdown = (id: string) => {
  activeDropdown.value = activeDropdown.value === id ? null : id;
};

watch(() => form.value?.dataQuery?.entity, (newEntity) => {
  if (!form.value) return;
  if (newEntity !== 'match_items') delete form.value.dataQuery.filters.itemId;
  if (newEntity !== 'match_augments') delete form.value.dataQuery.filters.augmentId;
});

onMounted(async () => {
  initForm();
  try {
    await gameDataService.init();
    championList.value = gameDataService.getChampionList();
    itemList.value = gameDataService.getItemList();
    augmentList.value = gameDataService.getAugmentList();
  } catch (e) {
    console.error('获取底层字典列表失败', e);
  }
  refreshPreview();
});

const getChampionData = (id: number) => championList.value.find(c => c.id === id);
const getItemData = (id: number) => itemList.value.find(i => i.id === id);
const getAugmentData = (id: number) => augmentList.value.find(a => a.id === id);

const filteredChampions = computed(() => {
  if (!searchQueries.value.champ) return championList.value;
  return championList.value.filter(c => c.name.includes(searchQueries.value.champ));
});

const filteredItems = computed(() => {
  if (!searchQueries.value.item) return itemList.value;
  return itemList.value.filter(i => i.name.includes(searchQueries.value.item));
});

const filteredAugments = computed(() => {
  if (!searchQueries.value.augment) return augmentList.value;
  return augmentList.value.filter(a => a.name.includes(searchQueries.value.augment));
});

const filteredMetrics = computed(() => {
  const entries = Object.entries(METRICS_MAP).map(([key, name]) => ({ key, name }));
  if (!searchQueries.value.metric) return entries;
  return entries.filter(e => e.name.includes(searchQueries.value.metric) || e.key.includes(searchQueries.value.metric));
});

const availableAliases = computed(() => {
  if (!form.value) return [];
  return form.value.dataQuery.metrics.map((m: any) => m.alias).filter(Boolean);
});
const availableVizFields = computed(() => {
  if (!form.value) return [];
  const groups = form.value.dataQuery.groupBy || [];
  return [...groups, ...availableAliases.value];
});

const readiness = computed(() => {
  if (!form.value) return { id: false, name: false, metrics: false, series: false };
  const hasMetrics =
    form.value.dataQuery.metrics.length > 0 &&
    form.value.dataQuery.metrics.every((m: any) => ((m._isFormula && !!m.expression) || (!m._isFormula && !!m.field)) && !!m.alias);
  const hasSeries =
    form.value.visualization.series.length > 0 &&
    form.value.visualization.series.some((s: any) => !!s.field);
  return {
    id: Boolean(form.value.manifest.id?.trim()),
    name: Boolean(form.value.manifest.name?.trim()),
    metrics: hasMetrics,
    series: hasSeries,
  };
});

const addTag = () => {
  const val = tagInput.value.trim();
  if (val && !form.value.manifest.tags.includes(val)) {
    form.value.manifest.tags.push(val);
  }
  tagInput.value = '';
};

const getArrayVal = (target: any, isStringArr = false) => {
  if (!target) return [];
  if (Array.isArray(target)) return target;
  if (isStringArr) return target ? [String(target)] : [];
  return target ? [Number(target)] : [];
};

const toggleArrayItem = (path: 'queueId' | 'position' | 'championId' | 'itemId' | 'augmentId' | 'groupBy', val: any, isGroup = false) => {
  const targetObj = isGroup ? form.value.dataQuery : form.value.dataQuery.filters;
  let arr = getArrayVal(targetObj[path], typeof val === 'string');

  const idx = arr.indexOf(val);
  if (idx > -1) arr.splice(idx, 1);
  else arr.push(val);

  if (arr.length === 0) delete targetObj[path];
  else if (arr.length === 1 && !isGroup) targetObj[path] = arr[0];
  else targetObj[path] = arr;
};

const addMetric = () => form.value.dataQuery.metrics.push({ field: '', expression: '', aggregate: '', alias: '', _isFormula: false });

const addSeries = () => {
  const palette = getLigneClaireChartPalette();
  const nextColor = palette[form.value.visualization.series.length % palette.length] || '#2558A8';
  form.value.visualization.series.push({ field: '', name: '', color: nextColor, max: null });
};

const getCleanedForm = () => {
  const final = JSON.parse(JSON.stringify(form.value));

  if (!final.manifest.author) delete final.manifest.author;
  if (!final.manifest.description) delete final.manifest.description;
  if (!final.manifest.tags || final.manifest.tags.length === 0) delete final.manifest.tags;

  if (!final.dataQuery.filters.limit) delete final.dataQuery.filters.limit;
  if (final.dataQuery.filters.matchResult === 'all') delete final.dataQuery.filters.matchResult;
  if (!final.dataQuery.groupBy || final.dataQuery.groupBy.length === 0) delete final.dataQuery.groupBy;
  if (!final.dataQuery.sortBy || !final.dataQuery.sortBy.field) delete final.dataQuery.sortBy;
  if (!final.dataQuery.outputLimit) delete final.dataQuery.outputLimit;

  final.dataQuery.metrics.forEach((m: any) => {
    const isFormula = m._isFormula;
    delete m._isFormula;

    if (isFormula) {
      delete m.field;
    } else {
      delete m.expression;
    }

    if (!m.aggregate || m.aggregate === '') {
      delete m.aggregate;
    }
  });

  if (!final.visualization.categoryField) delete final.visualization.categoryField;

  if (['line', 'bar', 'scatter'].includes(final.visualization.type)) {
    if (!final.visualization.xAxis || !final.visualization.xAxis.field) delete final.visualization.xAxis;
    if (final.visualization.type !== 'scatter' && (!final.visualization.yAxis || !final.visualization.yAxis.field)) {
      delete final.visualization.yAxis;
    }
  } else {
    delete final.visualization.xAxis;
    delete final.visualization.yAxis;
  }

  final.visualization.series.forEach((s: any) => {
    if (s.max === null || s.max === '') delete s.max;
  });

  return final;
};

const liveJsonText = computed(() => {
  if (!form.value) return '{}';
  try {
    return JSON.stringify(getCleanedForm(), null, 2);
  } catch {
    return '{}';
  }
});

const copyLiveJson = async () => {
  try {
    await navigator.clipboard.writeText(liveJsonText.value);
    showToast('当前配置 JSON 已复制到剪贴板', 'success');
  } catch {
    showToast('复制失败，请手动选中复制', 'error');
  }
};

const buildSyntheticDataset = (cfg: PluginConfig): PlayerDataset[] => {
  const viz = cfg.visualization;
  const validSeries = viz.series.filter((s) => Boolean(s.field));
  const catField = viz.categoryField || cfg.dataQuery.groupBy?.[0] || '';
  const now = Date.now();
  const rows: Record<string, any>[] = [];

  if (viz.type === 'stat-card' || viz.type === 'radar') {
    const row: Record<string, any> = {};
    validSeries.forEach((s, i) => {
      const cap = s.max && s.max > 0 ? s.max : 100;
      row[s.field] = Number((cap * (0.58 + ((i * 13) % 32) / 100)).toFixed(2));
    });
    rows.push(row);
  } else if (viz.type === 'pie' || viz.type === 'list') {
    const sampleCats =
      catField === 'position'
        ? ['TOP', 'JUNGLE', 'MIDDLE', 'BOTTOM', 'UTILITY']
        : catField === 'queue_id'
          ? [420, 440, 450, 400, 1700]
          : ['样本 A', '样本 B', '样本 C', '样本 D', '样本 E'];
    const sampleVals = [86, 68, 54, 41, 29];
    sampleCats.forEach((cat, idx) => {
      const row: Record<string, any> = {};
      if (catField) row[catField] = cat;
      validSeries.forEach((s, si) => {
        row[s.field] = Math.max(5, sampleVals[idx] - si * 7);
      });
      rows.push(row);
    });
  } else {
    const count = 8;
    const xField = viz.xAxis?.field;
    const yField = viz.yAxis?.field;
    for (let i = 0; i < count; i++) {
      const row: Record<string, any> = {};
      if (xField) {
        row[xField] = viz.xAxis?.format === 'time' ? now - (count - i) * 3600_000 * 6 : 20 + i * 11;
      }
      if (yField) {
        row[yField] = 35 + ((i * 19 + 13) % 55);
      }
      if (catField && !row[catField]) {
        row[catField] = `样本 #${i + 1}`;
      }
      validSeries.forEach((s, si) => {
        const wave = Math.round(52 + Math.sin(i * 0.9 + si * 1.4) * 24 + si * 12);
        row[s.field] = wave;
      });
      rows.push(row);
    }
  }

  return [
    {
      player: {
        puuid: 'preview',
        gameName: userStore.currentViewPlayer?.gameName || '示例召唤师',
      },
      rows,
    },
  ];
};

const refreshPreview = async () => {
  if (!form.value || !showPreviewPane.value) return;
  previewError.value = null;

  const cleaned = getCleanedForm() as PluginConfig;
  const hasValidSeries =
    cleaned.visualization.series.length > 0 &&
    cleaned.visualization.series.every((s) => Boolean(s.field));

  if (cleaned.visualization.type === 'scatter') {
    if (!cleaned.visualization.xAxis?.field || !cleaned.visualization.yAxis?.field) {
      previewResult.value = null;
      return;
    }
  } else if (!hasValidSeries) {
    previewResult.value = null;
    return;
  }

  if (previewSource.value === 'live' && canUseLiveData.value && userStore.currentViewPlayer) {
    if (!readiness.value.metrics) {
      previewResult.value = null;
      return;
    }
    previewLoading.value = true;
    try {
      const outcome = await PluginEngine.renderPlugin(cleaned, [
        {
          puuid: userStore.currentViewPlayer.puuid,
          gameName: userStore.currentViewPlayer.gameName,
        },
      ]);
      if (outcome.status === 'ok') {
        previewResult.value = outcome.result;
      } else if (outcome.status === 'error') {
        previewResult.value = null;
        previewError.value = outcome.message;
      } else {
        previewResult.value = null;
        previewError.value = '当前玩家战绩库中暂无符合筛选条件的真实记录，可切换「模拟样本」查看版式效果';
      }
    } catch (err: any) {
      previewResult.value = null;
      previewError.value = err?.message || '真实数据查询失败';
    } finally {
      previewLoading.value = false;
    }
    return;
  }

  // Synthetic mock preview
  try {
    const mockDatasets = buildSyntheticDataset(cleaned);
    previewResult.value = PluginEngine.buildVisualizationFromDatasets(cleaned, mockDatasets);
  } catch (err: any) {
    previewResult.value = null;
    previewError.value = err?.message || '草稿结构暂无法生成预览';
  }
};

watch(
  [form, previewSource, showPreviewPane],
  () => {
    if (previewDebounce) clearTimeout(previewDebounce);
    previewDebounce = setTimeout(() => {
      refreshPreview();
    }, 320);
  },
  { deep: true }
);

const goBack = () => router.push('/plugins');

const exportJson = async () => {
  if (!form.value.manifest.id) {
    showToast('请至少先填写图表唯一标识！', 'error');
    return;
  }
  const cleanData = getCleanedForm();
  const jsonString = JSON.stringify(cleanData, null, 4);

  try {
    if ('showSaveFilePicker' in window) {
      const handle = await (window as any).showSaveFilePicker({
        suggestedName: `${cleanData.manifest.id}.json`,
        types: [{
          description: 'Orianna 插件配置文件',
          accept: { 'application/json': ['.json'] },
        }],
      });
      const writable = await handle.createWritable();
      await writable.write(jsonString);
      await writable.close();
      showToast('图表 JSON 文件已成功保存！', 'success');
    } else {
      const blob = new Blob([jsonString], { type: 'application/json' });
      const url = URL.createObjectURL(blob);
      const a = document.createElement('a');
      a.href = url;
      a.download = `${cleanData.manifest.id}.json`;
      document.body.appendChild(a);
      a.click();
      document.body.removeChild(a);
      URL.revokeObjectURL(url);
      showToast('文件下载请求已发出！', 'success');
    }
  } catch (err: any) {
    if (err.name !== 'AbortError') {
      showToast('保存失败，请检查文件权限或重试', 'error');
      console.error('File saving failed:', err);
    }
  }
};

const savePlugin = async () => {
  if (!form.value.manifest.id || !form.value.manifest.name) {
    showToast('唯一标识符和图表展示标题为必填项！', 'error');
    return;
  }

  const invalidMetrics = form.value.dataQuery.metrics.some((m: any) => {
    const hasSource = (m._isFormula && !!m.expression) || (!m._isFormula && !!m.field);
    return !hasSource || !m.alias;
  });

  if (invalidMetrics) {
    showToast('存在未填写的核心指标映射公式，请检查步骤四！', 'error');
    return;
  }

  const final = getCleanedForm();
  await pluginStore.saveEditedPlugin(final, true);
  router.push('/plugins');
};
</script>

<style scoped>
.toast-fade-enter-active,
.toast-fade-leave-active {
  transition: opacity 0.25s ease, transform 0.25s cubic-bezier(0.16, 1, 0.3, 1);
}
.toast-fade-enter-from,
.toast-fade-leave-to {
  opacity: 0;
  transform: translateX(-50%) translateY(-16px) !important;
}
.toast-fade-enter-to,
.toast-fade-leave-from {
  opacity: 1;
  transform: translateX(-50%) translateY(0) !important;
}
</style>
