<!-- src/views/Settings.vue -->
<template>
  <div class="flex flex-col max-w-4xl mx-auto w-full gap-6 pb-12 pt-2 relative">
    <!-- Ligne Claire Crisp Ink Toast (Zero Blur) -->
    <transition name="toast">
      <div
        v-if="toast.show"
        class="fixed top-6 left-1/2 -translate-x-1/2 z-50 flex items-center gap-2 px-5 py-2.5 rounded-lg border-2 border-lc-ink lc-shadow text-xs font-extrabold"
        :class="toast.type === 'success' ? 'bg-lc-sage text-lc-sage-ink' : 'bg-lc-vermilion text-lc-vermilion-ink'"
      >
        <CheckCircle2 v-if="toast.type === 'success'" class="w-4 h-4 shrink-0" />
        <XCircle v-else class="w-4 h-4 shrink-0" />
        <span>{{ toast.message }}</span>
      </div>
    </transition>

    <!-- Editorial Page Header -->
    <header class="ui-card overflow-hidden shrink-0">
      <div class="lc-panel-header flex-wrap">
        <div class="flex items-center gap-2">
          <span class="w-2.5 h-2.5 rounded-xs bg-lc-cobalt border-[1.5px] border-lc-ink shrink-0"></span>
          <span class="lc-kicker text-lc-text">PL.05 // CONTROL CALIBRATION</span>
        </div>
        <span class="lc-badge" :class="userStore.isHubMode ? 'lc-badge-cobalt' : 'lc-badge-sage'">
          {{ userStore.isHubMode ? 'WEB PORTAL MODE' : 'DESKTOP LOCAL MODE' }}
        </span>
      </div>
      <div class="px-5 py-4 flex items-center gap-3.5">
        <div class="w-11 h-11 rounded-lg border-2 border-lc-ink bg-lc-surface-alt lc-shadow-sm flex items-center justify-center shrink-0">
          <SettingsIcon class="w-5 h-5 text-lc-cobalt" />
        </div>
        <div class="min-w-0">
          <h2 class="text-xl font-black tracking-tight text-lc-text">系统设置</h2>
          <p class="text-xs text-lc-muted mt-0.5 leading-relaxed">
            {{ userStore.isHubMode ? 'Orianna Hub 账号、访问令牌与云端数据中心管理' : '启动托盘行为、Rust SQLite 云端同步与本地存储引擎维护' }}
          </p>
        </div>
      </div>
    </header>

    <!-- 卡片 A（Web Portal 模式）：Hub 账号、PAT 令牌管理 -->
    <template v-if="userStore.isHubMode">
      <section class="ui-card overflow-hidden shrink-0">
        <div class="lc-panel-header flex-wrap">
          <div class="flex items-center gap-2">
            <KeyRound class="w-4 h-4 text-lc-cobalt shrink-0" />
            <h3 class="font-black text-sm text-lc-text">桌面客户端访问令牌 (Scoped PAT)</h3>
          </div>
          <span v-if="userStore.hubUser" class="lc-badge lc-badge-cobalt lc-tabular">
            {{ userStore.hubUser.username }} · {{ userStore.hubUser.role }}
          </span>
        </div>

        <div class="p-5 flex flex-col gap-5">
          <p class="text-xs text-lc-muted leading-relaxed">
            为桌面端 Orianna 签发最小权限 PAT 令牌，即可将本机采集的 10 人完整对局与时间线自动同步至本 Hub 实例，供手机端随时查看及群聊机器人复盘。令牌明文仅在创建时展示一次。
          </p>

          <!-- 新建 PAT 表单 -->
          <div class="ui-card-recessed p-4 flex flex-col gap-3.5">
            <div class="flex flex-col sm:flex-row gap-2.5">
              <input
                v-model.trim="newPatName"
                placeholder="令牌备注（如：家里台式机桌面端）"
                class="ui-input flex-1 text-xs py-2"
              />
              <button
                @click="handleCreatePat"
                :disabled="isProcessing || !newPatName"
                class="ui-btn ui-btn-primary px-5 py-2 text-xs shrink-0"
              >
                <KeyRound class="w-3.5 h-3.5" />
                <span>生成新 PAT</span>
              </button>
            </div>
            <div class="flex flex-wrap gap-3 text-xs text-lc-text-secondary">
              <label
                v-for="scope in availableScopes"
                :key="scope.id"
                class="inline-flex items-center gap-2 cursor-pointer px-2.5 py-1.5 rounded-md border-[1.5px] transition-colors"
                :class="newPatScopes.includes(scope.id)
                  ? 'bg-lc-cobalt-soft border-lc-ink text-lc-text font-bold'
                  : 'bg-lc-surface border-lc-ink-subtle text-lc-muted'"
              >
                <input
                  type="checkbox"
                  :value="scope.id"
                  v-model="newPatScopes"
                  class="accent-lc-cobalt w-3.5 h-3.5 cursor-pointer"
                />
                <span>{{ scope.label }}</span>
              </label>
            </div>
          </div>

          <!-- 一次性明文 PAT 展示框 -->
          <div
            v-if="createdPatToken"
            class="p-4 rounded-lg bg-lc-sage-soft border-2 border-lc-sage flex flex-col gap-2.5"
          >
            <div class="text-xs font-black text-lc-sage flex items-center gap-1.5">
              <CheckCircle2 class="w-4 h-4 shrink-0" />
              <span>已生成令牌（请立即复制保存到桌面端，刷新页面后将无法再次查看）：</span>
            </div>
            <div class="flex flex-col sm:flex-row items-stretch sm:items-center gap-2">
              <code class="flex-1 text-xs lc-tabular bg-lc-surface border-2 border-lc-ink px-3 py-2 rounded-md break-all select-all text-lc-text">
                {{ createdPatToken }}
              </code>
              <button
                @click="copyText(createdPatToken)"
                class="ui-btn ui-btn-sage text-xs py-2 px-4 shrink-0"
              >
                复制令牌
              </button>
            </div>
          </div>

          <!-- 已有 PAT 列表 -->
          <div class="flex flex-col gap-2.5">
            <div
              v-for="pat in hubPats"
              :key="pat.id"
              class="ui-card-flat px-4 py-3 flex flex-wrap sm:flex-nowrap items-center justify-between gap-3 text-xs"
            >
              <div class="min-w-0">
                <div class="font-black text-lc-text flex items-center gap-2 flex-wrap">
                  <span>{{ pat.name }}</span>
                  <code class="text-[11px] lc-tabular px-1.5 py-0.5 rounded bg-lc-recessed border border-lc-ink-subtle text-lc-muted">
                    {{ pat.prefix }}...
                  </code>
                  <span v-if="pat.revokedAt" class="lc-badge lc-badge-vermilion">已吊销</span>
                  <span v-else class="lc-badge lc-badge-sage">ACTIVE</span>
                </div>
                <div class="text-[11px] lc-tabular text-lc-muted mt-1">
                  权限: {{ pat.scopes.join(', ') }}
                </div>
              </div>
              <button
                v-if="!pat.revokedAt"
                @click="handleRevokePat(pat.id)"
                :disabled="isProcessing"
                class="ui-btn ui-btn-danger text-xs py-1.5 px-3 shrink-0"
              >
                吊销
              </button>
            </div>
            <div
              v-if="hubPats.length === 0"
              class="ui-card-recessed text-center py-6 text-xs font-bold text-lc-muted"
            >
              暂无已签发的 PAT 令牌
            </div>
          </div>
        </div>
      </section>
    </template>

    <!-- 卡片 B（桌面端模式）：启动与系统托盘 + Rust SQLite Orianna Hub 云端同步 -->
    <template v-else>
      <!-- 启动与系统托盘 -->
      <section class="ui-card overflow-hidden shrink-0">
        <div class="lc-panel-header flex-wrap">
          <div class="flex items-center gap-2">
            <Power class="w-4 h-4 text-lc-sage shrink-0" />
            <h3 class="font-black text-sm text-lc-text">启动与系统托盘</h3>
          </div>
          <span class="lc-badge lc-badge-sage">WINDOWS NATIVE HOST</span>
        </div>

        <div class="p-5">
          <div class="ui-card-flat overflow-hidden divide-y-[1.5px] divide-lc-ink-subtle">
            <label class="px-4 py-3.5 flex items-center justify-between gap-4 cursor-pointer hover:bg-lc-surface-alt transition-colors">
              <div class="min-w-0">
                <div class="text-sm font-black text-lc-text">开机自动启动</div>
                <div class="text-xs text-lc-muted mt-0.5 leading-relaxed">
                  写入 Windows 原生用户启动项（可在任务管理器「启动应用」管理）
                </div>
              </div>
              <div class="relative inline-flex items-center shrink-0">
                <input
                  type="checkbox"
                  v-model="desktopPrefs.autoStart"
                  @change="handleSaveDesktopPrefs"
                  :disabled="isPrefsSaving"
                  class="peer sr-only"
                />
                <div
                  class="w-11 h-6 rounded-md border-2 border-lc-ink p-0.5 transition-colors flex items-center"
                  :class="desktopPrefs.autoStart ? 'bg-lc-sage' : 'bg-lc-recessed'"
                >
                  <span
                    class="w-4 h-4 rounded-xs bg-lc-surface border-[1.5px] border-lc-ink transition-transform duration-150"
                    :class="desktopPrefs.autoStart ? 'translate-x-4.5' : 'translate-x-0'"
                  ></span>
                </div>
              </div>
            </label>

            <label class="px-4 py-3.5 flex items-center justify-between gap-4 cursor-pointer hover:bg-lc-surface-alt transition-colors">
              <div class="min-w-0">
                <div class="text-sm font-black text-lc-text">开机静默启动（隐藏至系统托盘）</div>
                <div class="text-xs text-lc-muted mt-0.5 leading-relaxed">
                  开机自启时附加 <code class="lc-tabular px-1 py-0.5 rounded bg-lc-recessed border border-lc-ink-subtle text-lc-text">--autostart</code>，不弹出主窗口，后台静默监听对局与云同步
                </div>
              </div>
              <div class="relative inline-flex items-center shrink-0">
                <input
                  type="checkbox"
                  v-model="desktopPrefs.silentStart"
                  @change="handleSaveDesktopPrefs"
                  :disabled="isPrefsSaving"
                  class="peer sr-only"
                />
                <div
                  class="w-11 h-6 rounded-md border-2 border-lc-ink p-0.5 transition-colors flex items-center"
                  :class="desktopPrefs.silentStart ? 'bg-lc-sage' : 'bg-lc-recessed'"
                >
                  <span
                    class="w-4 h-4 rounded-xs bg-lc-surface border-[1.5px] border-lc-ink transition-transform duration-150"
                    :class="desktopPrefs.silentStart ? 'translate-x-4.5' : 'translate-x-0'"
                  ></span>
                </div>
              </div>
            </label>

            <label class="px-4 py-3.5 flex items-center justify-between gap-4 cursor-pointer hover:bg-lc-surface-alt transition-colors">
              <div class="min-w-0">
                <div class="text-sm font-black text-lc-text">关闭主窗口时最小化到系统托盘</div>
                <div class="text-xs text-lc-muted mt-0.5 leading-relaxed">
                  点击右上角关闭按钮后转入右下角托盘继续运行，右键托盘图标可彻底退出
                </div>
              </div>
              <div class="relative inline-flex items-center shrink-0">
                <input
                  type="checkbox"
                  v-model="desktopPrefs.minimizeToTray"
                  @change="handleSaveDesktopPrefs"
                  :disabled="isPrefsSaving"
                  class="peer sr-only"
                />
                <div
                  class="w-11 h-6 rounded-md border-2 border-lc-ink p-0.5 transition-colors flex items-center"
                  :class="desktopPrefs.minimizeToTray ? 'bg-lc-sage' : 'bg-lc-recessed'"
                >
                  <span
                    class="w-4 h-4 rounded-xs bg-lc-surface border-[1.5px] border-lc-ink transition-transform duration-150"
                    :class="desktopPrefs.minimizeToTray ? 'translate-x-4.5' : 'translate-x-0'"
                  ></span>
                </div>
              </div>
            </label>
          </div>
        </div>
      </section>

      <!-- Orianna Hub 云端同步（Rust SQLite 队列升级版） -->
      <section class="ui-card overflow-hidden shrink-0">
        <div class="lc-panel-header flex-wrap">
          <div class="flex items-center gap-2">
            <Cloud class="w-4 h-4 text-lc-cobalt shrink-0" />
            <h3 class="font-black text-sm text-lc-text">Orianna Hub 云端同步（可选）</h3>
          </div>

          <label class="inline-flex items-center gap-2.5 cursor-pointer select-none">
            <span
              class="lc-badge"
              :class="hubCfg.enabled ? 'lc-badge-solid-sage' : ''"
            >
              {{ hubCfg.enabled ? '已启用自动云同步' : '纯本地模式（未启用）' }}
            </span>
            <input type="checkbox" v-model="hubCfg.enabled" @change="saveHubCfg" class="peer sr-only" />
            <div
              class="w-10 h-5.5 rounded-md border-2 border-lc-ink p-0.5 transition-colors flex items-center"
              :class="hubCfg.enabled ? 'bg-lc-sage' : 'bg-lc-recessed'"
            >
              <span
                class="w-3.5 h-3.5 rounded-xs bg-lc-surface border-[1.5px] border-lc-ink transition-transform duration-150"
                :class="hubCfg.enabled ? 'translate-x-4' : 'translate-x-0'"
              ></span>
            </div>
          </label>
        </div>

        <div class="p-5 flex flex-col gap-5">
          <!-- Rust SQLite 实时同步队列面板 -->
          <div class="ui-card-flat bg-lc-surface-alt overflow-hidden">
            <div class="px-4 py-2.5 border-b-[1.5px] border-lc-ink flex flex-wrap items-center justify-between gap-2 bg-lc-recessed">
              <div class="flex items-center gap-2">
                <span class="lc-kicker text-lc-text">SQLITE SYNC QUEUE // HUB_SYNCED_AT</span>
                <span
                  v-if="cloudSyncStatus.isFlushing"
                  class="lc-badge lc-badge-solid-cobalt"
                >
                  推送中...
                </span>
                <span
                  v-else-if="totalUnsyncedCount === 0"
                  class="lc-badge lc-badge-sage"
                >
                  已全部同步
                </span>
                <span
                  v-else
                  class="lc-badge lc-badge-ochre lc-tabular"
                >
                  待推送 {{ totalUnsyncedCount }} 项
                </span>
              </div>

              <div class="flex items-center gap-2">
                <span v-if="cloudSyncStatus.lastSyncAt" class="text-[11px] lc-tabular text-lc-muted">
                  最近同步 {{ formatSyncTime(cloudSyncStatus.lastSyncAt) }}
                </span>
                <button
                  type="button"
                  @click="handleRefreshSyncStatus"
                  :disabled="isRefreshingSyncStatus"
                  class="ui-btn-icon w-7 h-7"
                  title="刷新 SQLite 待同步计数"
                >
                  <RefreshCw class="w-3.5 h-3.5" :class="{ 'animate-spin': isRefreshingSyncStatus }" />
                </button>
              </div>
            </div>

            <div class="p-4 grid grid-cols-1 sm:grid-cols-2 gap-3">
              <div class="p-3.5 rounded-lg bg-lc-surface border-[1.5px] border-lc-ink flex items-center justify-between gap-3">
                <div>
                  <div class="lc-kicker">UNSYNCED MATCHES</div>
                  <div class="text-xs font-extrabold text-lc-text mt-0.5">待同步对局</div>
                </div>
                <div class="text-right">
                  <span
                    class="text-2xl font-black lc-tabular"
                    :class="cloudSyncStatus.unsyncedMatches > 0 ? 'text-lc-ochre' : 'text-lc-sage'"
                  >
                    {{ cloudSyncStatus.unsyncedMatches }}
                  </span>
                  <span class="text-xs lc-tabular text-lc-muted ml-1">/ {{ cloudSyncStatus.totalMatches }}</span>
                </div>
              </div>

              <div class="p-3.5 rounded-lg bg-lc-surface border-[1.5px] border-lc-ink flex items-center justify-between gap-3">
                <div>
                  <div class="lc-kicker">UNSYNCED TIMELINES</div>
                  <div class="text-xs font-extrabold text-lc-text mt-0.5">待同步时间线</div>
                </div>
                <div class="text-right">
                  <span
                    class="text-2xl font-black lc-tabular"
                    :class="cloudSyncStatus.unsyncedTimelines > 0 ? 'text-lc-ochre' : 'text-lc-sage'"
                  >
                    {{ cloudSyncStatus.unsyncedTimelines }}
                  </span>
                  <span class="text-xs lc-tabular text-lc-muted ml-1">/ {{ cloudSyncStatus.totalTimelines }}</span>
                </div>
              </div>
            </div>

            <div
              v-if="cloudSyncStatus.lastError"
              class="mx-4 mb-4 px-3.5 py-2.5 rounded-lg bg-lc-vermilion-soft border-2 border-lc-vermilion text-xs font-bold text-lc-vermilion flex items-start gap-2"
            >
              <AlertCircle class="w-4 h-4 shrink-0 mt-0.5" />
              <span class="leading-relaxed">上次同步失败：{{ cloudSyncStatus.lastError }}</span>
            </div>
          </div>

          <!-- Hub Endpoint & Scoped PAT -->
          <div class="grid grid-cols-1 md:grid-cols-2 gap-4">
            <div>
              <label class="block lc-kicker mb-1.5 text-lc-text">HUB 服务地址 // ENDPOINT</label>
              <input
                v-model.trim="hubCfg.hubUrl"
                @blur="saveHubCfg"
                placeholder="https://mchaut.top/orianna"
                class="ui-input lc-tabular text-xs py-2.5"
              />
            </div>
            <div>
              <label class="block lc-kicker mb-1.5 text-lc-text">SCOPED PAT 访问令牌</label>
              <input
                v-model.trim="hubCfg.pat"
                @blur="saveHubCfg"
                type="password"
                placeholder="ori_pat_..."
                class="ui-input lc-tabular text-xs py-2.5"
              />
            </div>
          </div>

          <!-- Auto-sync Options -->
          <div class="flex flex-wrap items-center gap-3 text-xs">
            <label
              class="inline-flex items-center gap-2 cursor-pointer px-3 py-1.5 rounded-md border-[1.5px]"
              :class="hubCfg.autoSyncMatches ? 'bg-lc-cobalt-soft border-lc-ink text-lc-text font-bold' : 'bg-lc-surface-alt border-lc-ink-subtle text-lc-muted'"
            >
              <input type="checkbox" v-model="hubCfg.autoSyncMatches" @change="saveHubCfg" class="accent-lc-cobalt w-3.5 h-3.5" />
              <span>自动上传新同步的 10 人完整对局</span>
            </label>
            <label
              class="inline-flex items-center gap-2 cursor-pointer px-3 py-1.5 rounded-md border-[1.5px]"
              :class="hubCfg.autoSyncTimelines ? 'bg-lc-cobalt-soft border-lc-ink text-lc-text font-bold' : 'bg-lc-surface-alt border-lc-ink-subtle text-lc-muted'"
            >
              <input type="checkbox" v-model="hubCfg.autoSyncTimelines" @change="saveHubCfg" class="accent-lc-cobalt w-3.5 h-3.5" />
              <span>自动上传已拉取的时间线</span>
            </label>
          </div>

          <!-- Action Buttons -->
          <div class="flex flex-wrap items-center gap-2.5 pt-1">
            <button
              @click="handleFlushHubQueue"
              :disabled="isHubBusy || cloudSyncStatus.isFlushing || !hubCfg.enabled || !hubCfg.pat"
              class="ui-btn ui-btn-primary px-4 py-2 text-xs"
            >
              <RefreshCw class="w-3.5 h-3.5" :class="{ 'animate-spin': cloudSyncStatus.isFlushing || isHubBusy }" />
              <span>
                {{ cloudSyncStatus.isFlushing ? '正在推送队列...' : (totalUnsyncedCount > 0 ? `一键推送待同步队列 (${totalUnsyncedCount})` : '立即检查并同步队列') }}
              </span>
            </button>
            <button
              @click="handleTestHub"
              :disabled="isHubBusy || !hubCfg.hubUrl || !hubCfg.pat"
              class="ui-btn px-4 py-2 text-xs"
            >
              测试连接
            </button>
            <button
              @click="handleSyncPluginsCloud('pull')"
              :disabled="isHubBusy || !hubCfg.pat"
              class="ui-btn px-4 py-2 text-xs"
            >
              拉取云端插件
            </button>
            <button
              @click="handleSyncPluginsCloud('push')"
              :disabled="isHubBusy || !hubCfg.pat"
              class="ui-btn px-4 py-2 text-xs"
            >
              推送自定义插件
            </button>
          </div>

          <div class="ui-card-recessed px-3.5 py-2.5 text-xs text-lc-muted leading-relaxed">
            <strong class="text-lc-text">安全承诺：</strong>
            开启云同步后，Rust 引擎直接基于 SQLite <code class="lc-tabular text-lc-text">hub_synced_at</code> 增量推送标准对局与时间线数据，
            <strong class="text-lc-text">绝对不会上传任何本地 LCU 密码、SGP Entitlements 或 Riot Session 令牌</strong>。
          </div>
        </div>
      </section>
    </template>

    <!-- 卡片 1：存储引擎状态 -->
    <section class="ui-card overflow-hidden shrink-0">
      <div class="lc-panel-header flex-wrap">
        <div class="flex items-center gap-2">
          <Database class="w-4 h-4 text-lc-cobalt shrink-0" />
          <h3 class="font-black text-sm text-lc-text">
            {{ userStore.isHubMode ? '云端战绩库概览' : '存储引擎健康度' }}
          </h3>
        </div>
        <span class="lc-badge lc-badge-cobalt">SQLITE WAL</span>
      </div>

      <div class="p-5 flex flex-col gap-4">
        <div class="ui-card-recessed p-4 sm:p-5 flex flex-wrap items-center justify-between gap-4">
          <div>
            <div class="lc-kicker">
              {{ userStore.isHubMode ? 'HUB DATABASE FOOTPRINT' : 'LOCAL DATABASE FOOTPRINT' }}
            </div>
            <div class="text-xs font-bold text-lc-muted mt-0.5 mb-1.5">
              {{ userStore.isHubMode ? 'Hub SQLite WAL 数据库占用' : '当前本地 SQLite WAL 数据库占用' }}
            </div>
            <div class="text-3xl font-black text-lc-cobalt lc-tabular tracking-tight">
              {{ formattedSize }}
            </div>
          </div>

          <button
            v-if="!userStore.isHubMode"
            class="ui-btn ui-btn-primary h-10 px-5 text-xs"
            @click="handleCompress"
            :disabled="userStore.isSyncing || isProcessing"
          >
            <Minimize2 class="w-4 h-4" />
            <span>{{ isProcessing ? '整理中...' : '压缩与碎片整理 (VACUUM)' }}</span>
          </button>
        </div>

        <div class="grid grid-cols-2 sm:grid-cols-4 gap-3 text-xs">
          <div class="ui-card-flat overflow-hidden">
            <div class="h-1.5 bg-lc-cobalt border-b-[1.5px] border-lc-ink"></div>
            <div class="p-3.5">
              <div class="lc-kicker">MATCHES</div>
              <div class="text-lc-muted font-bold mt-0.5">完整对局数</div>
              <div class="text-xl font-black lc-tabular text-lc-text mt-1">{{ dbStats.totalMatches }}</div>
            </div>
          </div>

          <div class="ui-card-flat overflow-hidden">
            <div class="h-1.5 bg-lc-sage border-b-[1.5px] border-lc-ink"></div>
            <div class="p-3.5">
              <div class="lc-kicker">PARTICIPANTS</div>
              <div class="text-lc-muted font-bold mt-0.5">10人战绩明细</div>
              <div class="text-xl font-black lc-tabular text-lc-text mt-1">{{ dbStats.totalParticipants }}</div>
            </div>
          </div>

          <div class="ui-card-flat overflow-hidden">
            <div class="h-1.5 bg-lc-ochre border-b-[1.5px] border-lc-ink"></div>
            <div class="p-3.5">
              <div class="lc-kicker">TIMELINES</div>
              <div class="text-lc-muted font-bold mt-0.5">已存时间线</div>
              <div class="text-xl font-black lc-tabular text-lc-text mt-1">{{ dbStats.totalTimelines }}</div>
            </div>
          </div>

          <div class="ui-card-flat overflow-hidden">
            <div class="h-1.5 bg-lc-plum border-b-[1.5px] border-lc-ink"></div>
            <div class="p-3.5">
              <div class="lc-kicker">PLAYERS</div>
              <div class="text-lc-muted font-bold mt-0.5">已收录玩家</div>
              <div class="text-xl font-black lc-tabular text-lc-text mt-1">{{ dbStats.totalPlayers }}</div>
            </div>
          </div>
        </div>
      </div>
    </section>

    <!-- 卡片 2 & 3：仅桌面端显示的本地备份与危险操作区 -->
    <template v-if="!userStore.isHubMode">
      <section class="ui-card overflow-hidden shrink-0">
        <div class="lc-panel-header flex-wrap">
          <div class="flex items-center gap-2">
            <HardDrive class="w-4 h-4 text-lc-sage shrink-0" />
            <h3 class="font-black text-sm text-lc-text">数据备份与迁移</h3>
          </div>
          <span class="lc-badge lc-badge-sage">JSON V2.0 ARCHIVE</span>
        </div>

        <div class="p-5 flex flex-col gap-4">
          <div class="flex flex-col sm:flex-row items-stretch sm:items-center gap-3">
            <button
              class="ui-btn ui-btn-sage flex-1 py-3 text-xs"
              @click="handleExport"
              :disabled="userStore.isSyncing || isProcessing"
            >
              <Download class="w-4 h-4" />
              <span>安全导出为 JSON 备份</span>
            </button>
            <button
              class="ui-btn ui-btn-primary flex-1 py-3 text-xs"
              @click="triggerImport"
              :disabled="userStore.isSyncing || isProcessing"
            >
              <Upload class="w-4 h-4" />
              <span>从本机载入 JSON 档案</span>
            </button>
            <input type="file" accept=".json" class="hidden" ref="fileInput" @change="handleImport" />
          </div>
          <p class="text-xs text-lc-muted leading-relaxed">
            导出功能支持 v2.0 全量 10 人对局与时间线格式，并向下兼容 v1.x 备份档案导入，载入时自动幂等去重。
          </p>
        </div>
      </section>

      <!-- Danger Zone (Crisp Vermilion Ink Frame) -->
      <section class="ui-card overflow-hidden shrink-0 border-lc-vermilion">
        <div class="lc-panel-header bg-lc-vermilion-soft border-b-2 border-lc-vermilion flex-wrap">
          <div class="flex items-center gap-2">
            <AlertCircle class="w-4 h-4 text-lc-vermilion shrink-0" />
            <h3 class="font-black text-sm text-lc-vermilion">危险操作区</h3>
          </div>
          <span class="lc-badge lc-badge-solid-vermilion">DANGER ZONE</span>
        </div>

        <div class="p-5 bg-lc-surface">
          <div class="p-4 rounded-lg border-2 border-lc-vermilion bg-lc-vermilion-soft flex flex-wrap items-center justify-between gap-4">
            <div class="min-w-0">
              <div class="font-black text-sm text-lc-vermilion">一键清空所有本地战绩记录</div>
              <div class="text-xs text-lc-text-secondary mt-1 leading-relaxed max-w-lg">
                此操作将立刻擦除当前设备已保存的所有对局、参与者明细与时间线缓存（不会影响已同步至云端 Hub 的数据）。
              </div>
            </div>
            <button
              class="ui-btn h-10 px-5 text-xs shrink-0"
              :class="isConfirmingClear ? 'ui-btn-danger' : 'border-lc-vermilion text-lc-vermilion hover:bg-lc-vermilion hover:text-lc-vermilion-ink'"
              @click="handleClear"
              :disabled="userStore.isSyncing || isProcessing"
            >
              <Trash2 class="w-4 h-4" :class="{ 'animate-pulse': isConfirmingClear }" />
              <span>{{ isConfirmingClear ? '再次点击以确认销毁' : '彻底清空本地表' }}</span>
            </button>
          </div>
        </div>
      </section>
    </template>

    <!-- 卡片 4：法律声明与安全预警 -->
    <section class="ui-card overflow-hidden shrink-0">
      <div class="lc-panel-header bg-lc-ochre-soft flex-wrap">
        <div class="flex items-center gap-2">
          <ShieldAlert class="w-4 h-4 text-lc-ochre shrink-0" />
          <h3 class="font-black text-sm text-lc-text">法律声明与安全风险须知</h3>
        </div>
        <span class="lc-badge lc-badge-solid-ochre">READ-ONLY POLICY</span>
      </div>

      <div class="p-5">
        <div class="ui-card-recessed p-4 flex flex-col gap-3 text-xs leading-relaxed text-lc-text-secondary">
          <p>
            <strong class="text-lc-text">1. 第三方免责声明：</strong>
            Orianna 是一款开源社区数据分析工具，<strong class="text-lc-text">并非由 Riot Games (拳头游戏) 或腾讯官方开发、认可、赞助或提供支持</strong>。
          </p>
          <p>
            <strong class="text-lc-text">2. 账号安全与只读边界：</strong>
            本程序严格遵循只读原则，仅通过本地 LCU / SGP / Live Client Data 接口进行只读采集，<strong class="text-lc-text">绝不读取或修改游戏进程内存，绝不注入代码</strong>。使用任何第三方工具均存在潜在政策风险，请知悉并自行评估。
          </p>
          <p>
            <strong class="text-lc-text">3. 本地优先与零令牌出境：</strong>
            默认纯本地运行且无任何遥测；即使您主动配置了自托管或受邀的 Orianna Hub 云同步，客户端亦<strong class="text-lc-text">绝不会上传任何本地 LCU/SGP 鉴权凭据</strong>，QQ 群分享严格遵循成员自主授权与陌生人脱敏原则。
          </p>
        </div>
      </div>
    </section>

    <!-- 卡片 5：关于 Orianna -->
    <section class="ui-card overflow-hidden shrink-0">
      <div class="lc-panel-header flex-wrap">
        <div class="flex items-center gap-2">
          <Info class="w-4 h-4 text-lc-cobalt shrink-0" />
          <h3 class="font-black text-sm text-lc-text">关于 Orianna</h3>
        </div>
        <span class="lc-badge lc-badge-solid-ochre lc-tabular">v{{ appVersion }}</span>
      </div>

      <div class="p-5 flex flex-col gap-4">
        <div class="ui-card-flat bg-lc-surface-alt p-4 flex flex-wrap items-center justify-between gap-3">
          <div class="flex items-center gap-3.5">
            <div class="w-12 h-12 rounded-lg border-2 border-lc-ink bg-lc-surface lc-shadow-sm flex items-center justify-center shrink-0">
              <img src="../assets/logo.svg" alt="Orianna" class="w-8 h-8" />
            </div>
            <div>
              <div class="font-black text-base text-lc-text tracking-tight">Orianna</div>
              <div class="text-xs text-lc-muted mt-0.5">
                英雄联盟 10 人全量对局分析 · Rust Core + Cloud Hub
              </div>
            </div>
          </div>
          <span class="lc-badge lc-badge-cobalt lc-tabular">EDITION {{ appVersion }}</span>
        </div>

        <div class="grid grid-cols-1 sm:grid-cols-2 gap-2.5 text-xs">
          <div class="ui-card-recessed flex items-center justify-between px-3.5 py-2.5">
            <span class="text-lc-muted font-bold">开源仓库</span>
            <a
              href="https://github.com/newcovid/Orianna"
              target="_blank"
              class="text-lc-cobalt hover:underline font-extrabold"
            >
              GitHub
            </a>
          </div>
          <div class="ui-card-recessed flex items-center justify-between px-3.5 py-2.5">
            <span class="text-lc-muted font-bold">开源协议</span>
            <span class="text-lc-text font-extrabold">MIT License</span>
          </div>
          <div class="ui-card-recessed flex items-center justify-between px-3.5 py-2.5">
            <span class="text-lc-muted font-bold">运行模式</span>
            <span class="text-lc-text font-extrabold">
              {{ userStore.isHubMode ? 'Web Portal (orianna-hub)' : 'Desktop Local (Tauri + SQLite WAL)' }}
            </span>
          </div>
          <div class="ui-card-recessed flex items-center justify-between px-3.5 py-2.5">
            <span class="text-lc-muted font-bold">应用标识</span>
            <span class="text-lc-text lc-tabular font-bold">com.newcovid.orianna</span>
          </div>
        </div>
      </div>
    </section>
  </div>
</template>

<script setup lang="ts">
import { ref, reactive, computed, watch, onMounted, onUnmounted } from 'vue';
import { invoke } from '@tauri-apps/api/core';
import { useUserStore } from '../store/user';
import { usePluginStore } from '../store/plugins';
import { getHubProvider, type DbStats, type HubPatSummary } from '../core/providers';
import { cloudSyncService, type CloudSyncConfig } from '../core/services/cloud-sync';
import {
  Settings as SettingsIcon,
  Database,
  HardDrive,
  Minimize2,
  Download,
  Upload,
  AlertCircle,
  Trash2,
  CheckCircle2,
  XCircle,
  ShieldAlert,
  Info,
  Cloud,
  KeyRound,
  Power,
  RefreshCw,
} from 'lucide-vue-next';

// @ts-ignore — Vite JSON import
import pkg from '../../package.json';
const appVersion: string = pkg.version;

const userStore = useUserStore();
const pluginStore = usePluginStore();
const fileInput = ref<HTMLInputElement | null>(null);

const dbStats = reactive<DbStats>({
  sizeBytes: 0,
  totalMatches: 0,
  totalParticipants: 0,
  totalTimelines: 0,
  totalPlayers: 0,
});
const formattedSize = ref('计算中...');
const isProcessing = ref(false);
const isHubBusy = ref(false);
const isRefreshingSyncStatus = ref(false);

const isConfirmingClear = ref(false);
let clearTimer: ReturnType<typeof setTimeout> | null = null;

// Desktop Startup & Tray Prefs
const desktopPrefs = reactive({
  autoStart: false,
  silentStart: true,
  minimizeToTray: true,
});
const isPrefsSaving = ref(false);

// Desktop Hub Sync Config & Reactive Rust SQLite Status
const hubCfg = reactive<CloudSyncConfig>(cloudSyncService.getConfig());
const cloudSyncStatus = cloudSyncService.status;
const totalUnsyncedCount = computed(
  () => cloudSyncStatus.unsyncedMatches + cloudSyncStatus.unsyncedTimelines
);

// Web Portal PAT Management
const hubPats = ref<HubPatSummary[]>([]);
const newPatName = ref('');
const newPatScopes = ref<string[]>(['ingest:write', 'stats:read', 'plugins:sync']);
const createdPatToken = ref('');
const availableScopes = [
  { id: 'ingest:write', label: '战绩/时间线上传 (ingest:write)' },
  { id: 'stats:read', label: '统计查询 (stats:read)' },
  { id: 'plugins:sync', label: '插件云同步 (plugins:sync)' },
  { id: 'account:manage', label: '令牌管理 (account:manage)' },
];

const toast = reactive({
  show: false,
  message: '',
  type: 'success' as 'success' | 'error',
});
let toastTimer: ReturnType<typeof setTimeout> | null = null;

const showToast = (message: string, type: 'success' | 'error' = 'success') => {
  toast.message = message;
  toast.type = type;
  toast.show = true;
  if (toastTimer) clearTimeout(toastTimer);
  toastTimer = setTimeout(() => { toast.show = false; }, 3200);
};

const formatBytes = (bytes: number) => {
  if (bytes === 0) return '0 B';
  const k = 1024;
  const sizes = ['B', 'KB', 'MB', 'GB'];
  const i = Math.floor(Math.log(bytes) / Math.log(k));
  return parseFloat((bytes / Math.pow(k, i)).toFixed(2)) + ' ' + sizes[i];
};

const formatSyncTime = (ms: number | null) => {
  if (!ms) return '';
  const d = new Date(ms);
  return `${String(d.getHours()).padStart(2, '0')}:${String(d.getMinutes()).padStart(2, '0')}:${String(d.getSeconds()).padStart(2, '0')}`;
};

const refreshDbStats = async () => {
  try {
    const stats = await userStore.getDbStats();
    Object.assign(dbStats, stats);
    formattedSize.value = formatBytes(stats.sizeBytes);
  } catch {
    formattedSize.value = '0 B';
  }
};

const handleRefreshSyncStatus = async () => {
  if (userStore.isHubMode) return;
  isRefreshingSyncStatus.value = true;
  try {
    await cloudSyncService.refreshStatus();
  } finally {
    isRefreshingSyncStatus.value = false;
  }
};

const loadHubAccount = async () => {
  const hub = getHubProvider();
  if (!hub) return;
  try {
    const me = await hub.client.getMe();
    hubPats.value = me.pats;
  } catch {
    // Ignore
  }
};

const loadDesktopPrefs = async () => {
  if (userStore.isHubMode) return;
  try {
    const prefs = await invoke<{ autoStart: boolean; silentStart: boolean; minimizeToTray: boolean }>('get_desktop_prefs');
    Object.assign(desktopPrefs, prefs);
  } catch (err) {
    console.warn('[Orianna] 读取桌面启动设置失败:', err);
  }
};

const handleSaveDesktopPrefs = async () => {
  if (userStore.isHubMode) return;
  isPrefsSaving.value = true;
  try {
    const saved = await invoke<{ autoStart: boolean; silentStart: boolean; minimizeToTray: boolean }>('set_desktop_prefs', {
      prefs: {
        autoStart: desktopPrefs.autoStart,
        silentStart: desktopPrefs.silentStart,
        minimizeToTray: desktopPrefs.minimizeToTray,
      },
    });
    Object.assign(desktopPrefs, saved);
    showToast(
      saved.autoStart
        ? (saved.silentStart ? '已开启开机静默自启（托盘模式）' : '已开启开机自启')
        : '桌面启动与托盘设置已保存'
    );
  } catch (err: any) {
    showToast(`保存启动设置失败: ${err?.message || err}`, 'error');
    await loadDesktopPrefs();
  } finally {
    isPrefsSaving.value = false;
  }
};

watch(() => userStore.dataVersion, () => {
  refreshDbStats();
  if (!userStore.isHubMode) {
    void cloudSyncService.refreshStatus();
  }
});

onMounted(() => {
  refreshDbStats();
  if (userStore.isHubMode) {
    loadHubAccount();
  } else {
    loadDesktopPrefs();
    void cloudSyncService.refreshStatus();
  }
});

onUnmounted(() => {
  if (clearTimer) clearTimeout(clearTimer);
  if (toastTimer) clearTimeout(toastTimer);
});

const saveHubCfg = () => {
  cloudSyncService.saveConfig({ ...hubCfg });
};

const handleTestHub = async () => {
  saveHubCfg();
  isHubBusy.value = true;
  try {
    const res = await cloudSyncService.testConnection();
    showToast(`连接成功！账号 ${res.username} · Hub v${res.hubVersion}（云端 ${res.totalMatches} 场）`);
  } catch (err: any) {
    showToast(`连接失败: ${err?.message || '请检查地址或 PAT 令牌'}`, 'error');
  } finally {
    isHubBusy.value = false;
  }
};

const handleFlushHubQueue = async () => {
  saveHubCfg();
  isHubBusy.value = true;
  try {
    const res = await cloudSyncService.flushQueue({
      maxMatches: 100,
      syncMatches: true,
      syncTimelines: true,
      throwOnError: true,
    });
    const remaining = res.remainingMatches + res.remainingTimelines;
    if (res.uploadedMatches === 0 && res.uploadedTimelines === 0 && remaining === 0) {
      showToast('本地所有对局与时间线均已同步至 Orianna Hub');
    } else {
      const remNote = remaining > 0 ? `（仍有 ${remaining} 项待续传）` : '';
      showToast(`已同步 ${res.uploadedMatches} 场对局、${res.uploadedTimelines} 条时间线${remNote}`);
    }
  } catch (err: any) {
    showToast(`同步失败: ${err?.message || '请检查网络与权限'}`, 'error');
  } finally {
    isHubBusy.value = false;
  }
};

const handleSyncPluginsCloud = async (dir: 'pull' | 'push') => {
  saveHubCfg();
  isHubBusy.value = true;
  try {
    const client = cloudSyncService.createClient();
    if (dir === 'pull') {
      const count = await pluginStore.syncFromCloud(client);
      showToast(`已从云端拉取合并 ${count} 个图表插件`);
    } else {
      const count = await pluginStore.pushCustomPluginsToCloud(client, false);
      showToast(`已上传 ${count} 个本地自定义插件至云端`);
    }
  } catch (err: any) {
    showToast(`插件云同步失败: ${err?.message || '请检查 plugins:sync 权限'}`, 'error');
  } finally {
    isHubBusy.value = false;
  }
};

const handleCreatePat = async () => {
  const hub = getHubProvider();
  if (!hub || !newPatName.value) return;
  isProcessing.value = true;
  try {
    const res = await hub.client.createPat(newPatName.value, newPatScopes.value);
    createdPatToken.value = res.token;
    newPatName.value = '';
    await loadHubAccount();
    showToast('PAT 令牌创建成功，请立即复制保存');
  } catch (err: any) {
    showToast(err?.message || '创建令牌失败', 'error');
  } finally {
    isProcessing.value = false;
  }
};

const handleRevokePat = async (id: string) => {
  const hub = getHubProvider();
  if (!hub) return;
  isProcessing.value = true;
  try {
    await hub.client.revokePat(id);
    await loadHubAccount();
    showToast('令牌已吊销');
  } catch (err: any) {
    showToast(err?.message || '吊销失败', 'error');
  } finally {
    isProcessing.value = false;
  }
};

const copyText = async (text: string) => {
  try {
    await navigator.clipboard.writeText(text);
    showToast('已复制到剪贴板');
  } catch {
    showToast('复制失败，请手动选中复制', 'error');
  }
};

const handleCompress = async () => {
  isProcessing.value = true;
  await userStore.compressDatabase();
  await refreshDbStats();
  isProcessing.value = false;
  showToast('碎片整理完成，存储已优化');
};

const handleClear = async () => {
  if (!isConfirmingClear.value) {
    isConfirmingClear.value = true;
    clearTimer = setTimeout(() => { isConfirmingClear.value = false; }, 4000);
    return;
  }
  if (clearTimer) clearTimeout(clearTimer);
  isConfirmingClear.value = false;
  isProcessing.value = true;
  await userStore.clearDatabase();
  await refreshDbStats();
  await cloudSyncService.refreshStatus();
  isProcessing.value = false;
  showToast('本地数据库已彻底清空');
};

const handleExport = async () => {
  if (isProcessing.value) return;
  try {
    const date = new Date();
    const dateString = `${date.getFullYear()}${(date.getMonth() + 1).toString().padStart(2, '0')}${date.getDate().toString().padStart(2, '0')}_${date.getHours()}${date.getMinutes()}`;
    const defaultFilename = `orianna_backup_${dateString}.json`;

    if ('showSaveFilePicker' in window) {
      try {
        const fileHandle = await (window as any).showSaveFilePicker({
          suggestedName: defaultFilename,
          types: [{
            description: 'Orianna JSON 数据备份',
            accept: { 'application/json': ['.json'] },
          }],
        });
        isProcessing.value = true;
        showToast('正在打包并写入数据，请稍等...', 'success');
        const jsonString = await userStore.exportDatabase();
        const writable = await fileHandle.createWritable();
        await writable.write(jsonString);
        await writable.close();
        showToast('已成功保存至目标路径');
      } catch (err: any) {
        if (err.name !== 'AbortError') throw err;
      }
    } else {
      isProcessing.value = true;
      const jsonString = await userStore.exportDatabase();
      const blob = new Blob([jsonString], { type: 'application/json' });
      const url = URL.createObjectURL(blob);
      const a = document.createElement('a');
      a.href = url;
      a.download = defaultFilename;
      a.click();
      URL.revokeObjectURL(url);
      showToast('已成功导出');
    }
  } catch (err) {
    console.error('[Orianna DB] 导出过程发生异常:', err);
    showToast('导出失败，请检查文件权限', 'error');
  } finally {
    isProcessing.value = false;
  }
};

const triggerImport = () => {
  if (fileInput.value) fileInput.value.click();
};

const handleImport = (event: Event) => {
  const target = event.target as HTMLInputElement;
  if (!target.files || target.files.length === 0) return;

  const file = target.files[0];
  const reader = new FileReader();

  isProcessing.value = true;
  showToast('正在合并载入记录，这可能需要一点时间...');

  reader.onload = async (e) => {
    try {
      const content = e.target?.result as string;
      const importedCount = await userStore.importDatabase(content);
      await refreshDbStats();
      await cloudSyncService.refreshStatus();
      showToast(`成功恢复并合入 ${importedCount} 条参与者战绩记录`);
    } catch (err) {
      console.error('[Orianna] JSON 文件解析或导入失败:', err);
      showToast('档案格式损坏或不匹配，导入被拒绝', 'error');
    } finally {
      if (fileInput.value) fileInput.value.value = '';
      isProcessing.value = false;
    }
  };
  reader.readAsText(file);
};
</script>

<style scoped>
.toast-enter-active,
.toast-leave-active {
  transition: opacity 0.25s ease;
}

.toast-enter-from,
.toast-leave-to {
  opacity: 0;
}
</style>
