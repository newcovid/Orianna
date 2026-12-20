<!-- src/views/Settings.vue -->
<template>
    <div class="h-full flex flex-col max-w-4xl mx-auto w-full gap-6 pb-12 pt-4 relative">

        <!-- 全局轻量级 Toast 通知 -->
        <transition name="toast">
            <div v-if="toast.show"
                 class="fixed top-8 left-1/2 -translate-x-1/2 z-50 flex items-center gap-2 px-5 py-3 rounded-2xl shadow-xl border backdrop-blur-md transition-all"
                 :class="toast.type === 'success' ? 'bg-emerald-50/90 border-emerald-200 text-emerald-700 dark:bg-emerald-900/80 dark:border-emerald-800 dark:text-emerald-300' : 'bg-red-50/90 border-red-200 text-red-700 dark:bg-red-900/80 dark:border-red-800 dark:text-red-300'">
                <CheckCircle2 v-if="toast.type === 'success'" class="w-5 h-5" />
                <XCircle v-else class="w-5 h-5" />
                <span class="font-bold text-sm tracking-wide">{{ toast.message }}</span>
            </div>
        </transition>

        <header class="flex items-center gap-3 pb-2 border-b border-slate-200 dark:border-gray-800">
            <SettingsIcon class="w-7 h-7 text-slate-900 dark:text-white" />
            <div>
                <h2 class="text-2xl font-bold text-slate-900 dark:text-white">系统设置</h2>
                <p class="text-sm text-slate-500 mt-1">
                    {{ userStore.isHubMode ? 'Orianna Hub 账号、访问令牌与云端数据中心管理' : '本地数据存储、Orianna Hub 云同步与引擎维护' }}
                </p>
            </div>
        </header>

        <!-- 卡片 A（Web Portal 模式）：Hub 账号、PAT 令牌与 Riot ID 绑定 -->
        <template v-if="userStore.isHubMode">
            <div class="ui-card p-6 flex flex-col gap-5">
                <div class="flex items-center justify-between">
                    <h3 class="font-bold flex items-center gap-2 text-lg text-slate-800 dark:text-gray-200">
                        <KeyRound class="w-5 h-5 text-indigo-500" /> 桌面客户端访问令牌 (Scoped PAT)
                    </h3>
                    <span v-if="userStore.hubUser" class="text-xs font-mono px-2.5 py-1 rounded-full bg-indigo-50 dark:bg-indigo-500/15 text-indigo-600 dark:text-indigo-400">
                        {{ userStore.hubUser.username }} · {{ userStore.hubUser.role }}
                    </span>
                </div>

                <p class="text-xs text-slate-500 dark:text-gray-400 leading-relaxed">
                    为桌面端 Orianna 签发最小权限 PAT 令牌，即可将本机采集的 10 人完整对局与时间线自动同步至本 Hub 实例，供手机端随时查看及小乐机器人复盘。令牌明文仅在创建时展示一次。
                </p>

                <!-- 新建 PAT 表单 -->
                <div class="flex flex-col gap-3 p-4 rounded-xl bg-slate-50 dark:bg-black/20 border border-slate-100 dark:border-gray-800">
                    <div class="flex flex-col sm:flex-row gap-2">
                        <input
                            v-model.trim="newPatName"
                            placeholder="令牌备注（如：家里台式机桌面端）"
                            class="flex-1 px-3 py-2 rounded-lg bg-white dark:bg-[#1a1a1a] border border-slate-200 dark:border-gray-700 text-sm outline-none focus:border-indigo-500"
                        />
                        <button
                            @click="handleCreatePat"
                            :disabled="isProcessing || !newPatName"
                            class="ui-btn ui-btn-primary px-5 py-2 text-xs font-bold disabled:opacity-50"
                        >
                            生成新 PAT
                        </button>
                    </div>
                    <div class="flex flex-wrap gap-3 text-xs text-slate-600 dark:text-gray-300">
                        <label v-for="scope in availableScopes" :key="scope.id" class="inline-flex items-center gap-1.5 cursor-pointer">
                            <input type="checkbox" :value="scope.id" v-model="newPatScopes" class="rounded accent-indigo-600" />
                            <span>{{ scope.label }}</span>
                        </label>
                    </div>
                </div>

                <!-- 一次性明文 PAT 展示框 -->
                <div v-if="createdPatToken" class="p-4 rounded-xl bg-emerald-50 dark:bg-emerald-900/20 border border-emerald-200 dark:border-emerald-800 flex flex-col gap-2">
                    <div class="text-xs font-bold text-emerald-700 dark:text-emerald-300">
                        已生成令牌（请立即复制保存到桌面端，刷新页面后将无法再次查看）：
                    </div>
                    <div class="flex items-center gap-2">
                        <code class="flex-1 text-xs font-mono bg-white/80 dark:bg-black/40 px-3 py-2 rounded-lg break-all select-all">{{ createdPatToken }}</code>
                        <button
                            @click="copyText(createdPatToken)"
                            class="px-3 py-2 rounded-lg text-xs font-bold bg-emerald-600 hover:bg-emerald-700 text-white shrink-0"
                        >
                            复制
                        </button>
                    </div>
                </div>

                <!-- 已有 PAT 列表 -->
                <div class="flex flex-col gap-2">
                    <div
                        v-for="pat in hubPats"
                        :key="pat.id"
                        class="flex items-center justify-between p-3 rounded-xl bg-white dark:bg-[#181818] border border-slate-100 dark:border-gray-800 text-xs"
                    >
                        <div class="min-w-0">
                            <div class="font-bold text-slate-800 dark:text-gray-200 flex items-center gap-2">
                                <span>{{ pat.name }}</span>
                                <code class="text-[11px] text-slate-400 font-mono">{{ pat.prefix }}...</code>
                                <span v-if="pat.revokedAt" class="px-1.5 py-0.5 rounded bg-red-100 text-red-600 dark:bg-red-900/30 dark:text-red-400 text-[10px]">已吊销</span>
                            </div>
                            <div class="text-[11px] text-slate-400 mt-0.5">
                                权限: {{ pat.scopes.join(', ') }}
                            </div>
                        </div>
                        <button
                            v-if="!pat.revokedAt"
                            @click="handleRevokePat(pat.id)"
                            class="px-3 py-1.5 rounded-lg text-xs font-bold text-red-600 bg-red-50 hover:bg-red-100 dark:bg-red-500/10 dark:text-red-400 transition-colors"
                        >
                            吊销
                        </button>
                    </div>
                    <div v-if="hubPats.length === 0" class="text-center py-4 text-xs text-slate-400">
                        暂无已签发的 PAT 令牌
                    </div>
                </div>
            </div>
        </template>

        <!-- 卡片 B（桌面端模式）：启动与系统托盘 + Orianna Hub 云端同步配置 -->
        <template v-else>
            <div class="ui-card p-6 flex flex-col gap-4">
                <h3 class="font-bold flex items-center gap-2 text-lg text-slate-800 dark:text-gray-200">
                    <Power class="w-5 h-5 text-emerald-500" /> 启动与系统托盘
                </h3>

                <div class="flex flex-col divide-y divide-slate-100 dark:divide-gray-800/70 rounded-xl bg-slate-50 dark:bg-black/20 border border-slate-100 dark:border-gray-800/60 px-4">
                    <label class="py-3.5 flex items-center justify-between gap-4 cursor-pointer">
                        <div>
                            <div class="text-sm font-bold text-slate-800 dark:text-gray-200">开机自动启动</div>
                            <div class="text-xs text-slate-400 mt-0.5">写入 Windows 原生用户启动项（可在任务管理器「启动应用」管理）</div>
                        </div>
                        <input
                            type="checkbox"
                            v-model="desktopPrefs.autoStart"
                            @change="handleSaveDesktopPrefs"
                            :disabled="isPrefsSaving"
                            class="w-4 h-4 rounded accent-indigo-600 shrink-0"
                        />
                    </label>

                    <label class="py-3.5 flex items-center justify-between gap-4 cursor-pointer">
                        <div>
                            <div class="text-sm font-bold text-slate-800 dark:text-gray-200">开机静默启动（隐藏至系统托盘）</div>
                            <div class="text-xs text-slate-400 mt-0.5">开机自启时附加 <code>--autostart</code>，不弹出主窗口，后台静默监听对局与云同步</div>
                        </div>
                        <input
                            type="checkbox"
                            v-model="desktopPrefs.silentStart"
                            @change="handleSaveDesktopPrefs"
                            :disabled="isPrefsSaving"
                            class="w-4 h-4 rounded accent-indigo-600 shrink-0"
                        />
                    </label>

                    <label class="py-3.5 flex items-center justify-between gap-4 cursor-pointer">
                        <div>
                            <div class="text-sm font-bold text-slate-800 dark:text-gray-200">关闭主窗口时最小化到系统托盘</div>
                            <div class="text-xs text-slate-400 mt-0.5">点击右上角关闭按钮后转入右下角托盘继续运行，右键托盘图标可彻底退出</div>
                        </div>
                        <input
                            type="checkbox"
                            v-model="desktopPrefs.minimizeToTray"
                            @change="handleSaveDesktopPrefs"
                            :disabled="isPrefsSaving"
                            class="w-4 h-4 rounded accent-indigo-600 shrink-0"
                        />
                    </label>
                </div>
            </div>

            <div class="ui-card p-6 flex flex-col gap-4">
            <div class="flex items-center justify-between flex-wrap gap-2">
                <h3 class="font-bold flex items-center gap-2 text-lg text-slate-800 dark:text-gray-200">
                    <Cloud class="w-5 h-5 text-indigo-500" /> Orianna Hub 云端同步（可选）
                </h3>
                <label class="inline-flex items-center gap-2 text-xs font-bold cursor-pointer select-none">
                    <input type="checkbox" v-model="hubCfg.enabled" @change="saveHubCfg" class="w-4 h-4 rounded accent-indigo-600" />
                    <span :class="hubCfg.enabled ? 'text-emerald-600 dark:text-emerald-400' : 'text-slate-400'">
                        {{ hubCfg.enabled ? '已启用自动云同步' : '纯本地模式（未启用）' }}
                    </span>
                </label>
            </div>

            <div class="grid grid-cols-1 md:grid-cols-2 gap-3">
                <div>
                    <label class="block text-xs font-bold text-slate-500 mb-1">Hub 服务地址</label>
                    <input
                        v-model.trim="hubCfg.hubUrl"
                        @blur="saveHubCfg"
                        placeholder="https://mchaut.top/orianna"
                        class="w-full px-3 py-2 rounded-xl bg-slate-50 dark:bg-black/25 border border-slate-200 dark:border-gray-700 text-sm font-mono outline-none focus:border-indigo-500"
                    />
                </div>
                <div>
                    <label class="block text-xs font-bold text-slate-500 mb-1">Scoped PAT 访问令牌</label>
                    <input
                        v-model.trim="hubCfg.pat"
                        @blur="saveHubCfg"
                        type="password"
                        placeholder="ori_pat_..."
                        class="w-full px-3 py-2 rounded-xl bg-slate-50 dark:bg-black/25 border border-slate-200 dark:border-gray-700 text-sm font-mono outline-none focus:border-indigo-500"
                    />
                </div>
            </div>

            <div class="flex flex-wrap items-center gap-4 text-xs text-slate-600 dark:text-gray-300">
                <label class="inline-flex items-center gap-1.5 cursor-pointer">
                    <input type="checkbox" v-model="hubCfg.autoSyncMatches" @change="saveHubCfg" class="accent-indigo-600" />
                    <span>自动上传新同步的 10 人完整对局</span>
                </label>
                <label class="inline-flex items-center gap-1.5 cursor-pointer">
                    <input type="checkbox" v-model="hubCfg.autoSyncTimelines" @change="saveHubCfg" class="accent-indigo-600" />
                    <span>自动上传已拉取的时间线</span>
                </label>
            </div>

            <div class="flex flex-wrap items-center gap-2 pt-1">
                <button
                    @click="handleTestHub"
                    :disabled="isHubBusy || !hubCfg.hubUrl || !hubCfg.pat"
                    class="ui-btn px-4 py-2 text-xs font-bold border border-slate-200 dark:border-gray-700 disabled:opacity-50"
                >
                    测试连接
                </button>
                <button
                    @click="handlePushRecentToHub"
                    :disabled="isHubBusy || !hubCfg.enabled || !hubCfg.pat"
                    class="ui-btn ui-btn-primary px-4 py-2 text-xs font-bold disabled:opacity-50"
                >
                    补推最近 30 场本地对局
                </button>
                <button
                    @click="handleSyncPluginsCloud('pull')"
                    :disabled="isHubBusy || !hubCfg.pat"
                    class="ui-btn px-4 py-2 text-xs font-bold border border-slate-200 dark:border-gray-700 disabled:opacity-50"
                >
                    拉取云端插件
                </button>
                <button
                    @click="handleSyncPluginsCloud('push')"
                    :disabled="isHubBusy || !hubCfg.pat"
                    class="ui-btn px-4 py-2 text-xs font-bold border border-slate-200 dark:border-gray-700 disabled:opacity-50"
                >
                    推送自定义插件
                </button>
            </div>

            <p class="text-xs text-slate-400 leading-relaxed">
                安全承诺：开启云同步后，桌面端仅在本地向您指定的 Hub 地址推送标准对局与时间线数据，<strong>绝对不会上传任何本地 LCU 密码、SGP Entitlements 或 Riot Session 令牌</strong>。
            </p>
            </div>
        </template>

        <!-- 卡片 1：存储引擎状态 -->
        <div class="ui-card p-6 flex flex-col gap-4">
            <h3 class="font-bold flex items-center gap-2 text-lg text-slate-800 dark:text-gray-200">
                <Database class="w-5 h-5 text-indigo-500" /> {{ userStore.isHubMode ? '云端战绩库概览' : '存储引擎健康度' }}
            </h3>

            <div class="flex flex-wrap items-center justify-between gap-4 bg-slate-50 dark:bg-black/20 p-5 rounded-xl border border-slate-100 dark:border-gray-800/60">
                <div>
                    <div class="text-sm text-slate-500 mb-1">
                        {{ userStore.isHubMode ? 'Hub SQLite WAL 数据库占用' : '当前本地 SQLite WAL 数据库占用' }}
                    </div>
                    <div class="flex items-end gap-2">
                        <span class="text-3xl font-black text-indigo-600 dark:text-indigo-400 font-mono">{{ formattedSize }}</span>
                    </div>
                </div>
                <button
                    v-if="!userStore.isHubMode"
                    class="ui-btn ui-btn-primary h-11 px-6 shadow-sm disabled:opacity-50 disabled:cursor-not-allowed"
                    @click="handleCompress"
                    :disabled="userStore.isSyncing || isProcessing"
                >
                    <Minimize2 class="w-4 h-4" />
                    <span>{{ isProcessing ? '整理中...' : '压缩与碎片整理' }}</span>
                </button>
            </div>

            <div class="grid grid-cols-2 sm:grid-cols-4 gap-2 text-xs">
                <div class="p-3 rounded-xl bg-slate-50/70 dark:bg-black/15 border border-slate-100 dark:border-gray-800/60">
                    <div class="text-slate-400">完整对局数</div>
                    <div class="text-lg font-black font-mono text-slate-800 dark:text-gray-100 mt-0.5">{{ dbStats.totalMatches }}</div>
                </div>
                <div class="p-3 rounded-xl bg-slate-50/70 dark:bg-black/15 border border-slate-100 dark:border-gray-800/60">
                    <div class="text-slate-400">10人战绩明细</div>
                    <div class="text-lg font-black font-mono text-slate-800 dark:text-gray-100 mt-0.5">{{ dbStats.totalParticipants }}</div>
                </div>
                <div class="p-3 rounded-xl bg-slate-50/70 dark:bg-black/15 border border-slate-100 dark:border-gray-800/60">
                    <div class="text-slate-400">已存时间线</div>
                    <div class="text-lg font-black font-mono text-slate-800 dark:text-gray-100 mt-0.5">{{ dbStats.totalTimelines }}</div>
                </div>
                <div class="p-3 rounded-xl bg-slate-50/70 dark:bg-black/15 border border-slate-100 dark:border-gray-800/60">
                    <div class="text-slate-400">已收录玩家</div>
                    <div class="text-lg font-black font-mono text-slate-800 dark:text-gray-100 mt-0.5">{{ dbStats.totalPlayers }}</div>
                </div>
            </div>
        </div>

        <!-- 卡片 2 & 3：仅桌面端显示的本地备份与清空操作 -->
        <template v-if="!userStore.isHubMode">
            <div class="ui-card p-6 flex flex-col gap-4">
                <h3 class="font-bold flex items-center gap-2 text-lg text-slate-800 dark:text-gray-200">
                    <HardDrive class="w-5 h-5 text-emerald-500" /> 数据备份与迁移
                </h3>

                <div class="flex flex-col sm:flex-row items-stretch sm:items-center gap-4 mt-2">
                    <button
                        class="ui-btn flex-1 py-3.5 border border-slate-200 dark:border-gray-700 bg-white dark:bg-black/20 disabled:opacity-50 disabled:cursor-not-allowed hover:border-emerald-500/50 hover:text-emerald-600 dark:hover:text-emerald-400 group"
                        @click="handleExport"
                        :disabled="userStore.isSyncing || isProcessing"
                    >
                        <Download class="w-5 h-5 text-slate-400 group-hover:text-emerald-500 transition-colors" />
                        <span>安全导出为 JSON 备份</span>
                    </button>
                    <button
                        class="ui-btn flex-1 py-3.5 border border-slate-200 dark:border-gray-700 bg-white dark:bg-black/20 disabled:opacity-50 disabled:cursor-not-allowed hover:border-blue-500/50 hover:text-blue-600 dark:hover:text-blue-400 group"
                        @click="triggerImport"
                        :disabled="userStore.isSyncing || isProcessing"
                    >
                        <Upload class="w-5 h-5 text-slate-400 group-hover:text-blue-500 transition-colors" />
                        <span>从本机载入 JSON 档案</span>
                    </button>
                    <input type="file" accept=".json" class="hidden" ref="fileInput" @change="handleImport" />
                </div>
                <p class="text-xs text-slate-400 mt-1 leading-relaxed">
                    导出功能支持 v2.0 全量 10 人对局与时间线格式，并向下兼容 v1.x 备份档案导入，载入时自动幂等去重。
                </p>
            </div>

            <div class="ui-card p-6 flex flex-col gap-4 border-red-100 dark:border-red-900/30 bg-red-50/10 dark:bg-red-500/5 mt-2">
                <h3 class="font-bold flex items-center gap-2 text-lg text-red-600 dark:text-red-500">
                    <AlertCircle class="w-5 h-5" /> 危险操作区
                </h3>

                <div class="flex flex-wrap items-center justify-between gap-4 p-5 rounded-xl border border-red-200 dark:border-red-900/40 bg-white/50 dark:bg-black/20">
                    <div>
                        <div class="font-bold text-red-700 dark:text-red-400">一键清空所有本地战绩记录</div>
                        <div class="text-xs text-red-500/80 dark:text-red-400/60 mt-1.5 leading-relaxed max-w-lg">
                            此操作将立刻擦除当前设备已保存的所有对局、参与者明细与时间线缓存（不会影响已同步至云端 Hub 的数据）。
                        </div>
                    </div>
                    <button
                        class="ui-btn h-11 px-6 shadow-sm transition-all"
                        :class="[
                            isConfirmingClear
                            ? 'bg-red-600 hover:bg-red-700 text-white shadow-red-500/30'
                            : 'bg-red-50 text-red-600 hover:bg-red-100 dark:bg-red-500/10 dark:text-red-400 dark:hover:bg-red-500/20 border border-red-200 dark:border-red-900/50'
                        ]"
                        @click="handleClear"
                        :disabled="userStore.isSyncing || isProcessing"
                    >
                        <Trash2 class="w-4 h-4" :class="{'animate-pulse': isConfirmingClear}" />
                        <span>{{ isConfirmingClear ? '再次点击以确认销毁' : '彻底清空本地表' }}</span>
                    </button>
                </div>
            </div>
        </template>

        <!-- 卡片 4：法律声明与安全预警 -->
        <div class="ui-card p-6 flex flex-col gap-4 border-amber-100 dark:border-amber-900/30 bg-amber-50/20 dark:bg-amber-500/5 mt-2">
            <h3 class="font-bold flex items-center gap-2 text-lg text-amber-600 dark:text-amber-500">
                <ShieldAlert class="w-5 h-5" /> 法律声明与安全风险须知
            </h3>

            <div class="flex flex-col gap-3 text-xs leading-relaxed text-slate-500 dark:text-gray-400 p-4 rounded-xl bg-white/60 dark:bg-black/20 border border-amber-100/50 dark:border-amber-900/20">
                <p>
                    <strong class="text-slate-700 dark:text-gray-300">1. 第三方免责声明：</strong>
                    Orianna 是一款开源社区数据分析工具，<strong>并非由 Riot Games (拳头游戏) 或腾讯官方开发、认可、赞助或提供支持</strong>。
                </p>
                <p>
                    <strong class="text-slate-700 dark:text-gray-300">2. 账号安全与只读边界：</strong>
                    本程序严格遵循只读原则，仅通过本地 LCU / SGP / Live Client Data 接口进行只读采集，<strong>绝不读取或修改游戏进程内存，绝不注入代码</strong>。使用任何第三方工具均存在潜在政策风险，请知悉并自行评估。
                </p>
                <p>
                    <strong class="text-slate-700 dark:text-gray-300">3. 本地优先与零令牌出境：</strong>
                    默认纯本地运行且无任何遥测；即使您主动配置了自托管或受邀的 Orianna Hub 云同步，客户端亦<strong>绝不会上传任何本地 LCU/SGP 鉴权凭据</strong>，QQ 群分享严格遵循成员自主授权与陌生人脱敏原则。
                </p>
            </div>
        </div>

        <!-- 卡片 5：关于 Orianna -->
        <div class="ui-card p-6 flex flex-col gap-4 mt-2">
            <h3 class="font-bold flex items-center gap-2 text-lg text-slate-800 dark:text-gray-200">
                <Info class="w-5 h-5 text-blue-500" /> 关于 Orianna
            </h3>

            <div class="flex flex-col gap-3">
                <div class="flex items-center justify-between p-4 rounded-xl bg-slate-50 dark:bg-black/20 border border-slate-100 dark:border-gray-800/60">
                    <div class="flex items-center gap-3">
                        <div class="w-10 h-10 rounded-lg bg-gradient-to-br from-indigo-500 to-purple-600 flex items-center justify-center text-white font-bold text-sm shadow-md">O</div>
                        <div>
                            <div class="font-bold text-slate-800 dark:text-gray-200">Orianna</div>
                            <div class="text-xs text-slate-500">英雄联盟 10 人全量对局分析 · Rust Core + Cloud Hub</div>
                        </div>
                    </div>
                    <span class="text-xs font-mono px-3 py-1.5 rounded-full bg-indigo-50 dark:bg-indigo-500/10 text-indigo-600 dark:text-indigo-400 border border-indigo-100 dark:border-indigo-500/20">v{{ appVersion }}</span>
                </div>

                <div class="grid grid-cols-1 sm:grid-cols-2 gap-2 text-sm">
                    <div class="flex items-center justify-between p-3 rounded-lg bg-slate-50/60 dark:bg-black/10">
                        <span class="text-slate-500">开源仓库</span>
                        <a href="https://github.com/newcovid/Orianna" target="_blank" class="text-indigo-600 dark:text-indigo-400 hover:underline font-medium">GitHub</a>
                    </div>
                    <div class="flex items-center justify-between p-3 rounded-lg bg-slate-50/60 dark:bg-black/10">
                        <span class="text-slate-500">开源协议</span>
                        <span class="text-slate-700 dark:text-gray-300 font-medium">MIT License</span>
                    </div>
                    <div class="flex items-center justify-between p-3 rounded-lg bg-slate-50/60 dark:bg-black/10">
                        <span class="text-slate-500">运行模式</span>
                        <span class="text-slate-700 dark:text-gray-300 font-medium">{{ userStore.isHubMode ? 'Web Portal (orianna-hub)' : 'Desktop Local (Tauri + SQLite WAL)' }}</span>
                    </div>
                    <div class="flex items-center justify-between p-3 rounded-lg bg-slate-50/60 dark:bg-black/10">
                        <span class="text-slate-500">应用标识</span>
                        <span class="text-slate-700 dark:text-gray-300 font-mono text-xs">com.newcovid.orianna</span>
                    </div>
                </div>
            </div>
        </div>
    </div>
</template>

<script setup lang="ts">
import { ref, reactive, onMounted, onUnmounted } from 'vue';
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

const isConfirmingClear = ref(false);
let clearTimer: any = null;

// Desktop Startup & Tray Prefs
const desktopPrefs = reactive({
    autoStart: false,
    silentStart: true,
    minimizeToTray: true,
});
const isPrefsSaving = ref(false);

// Desktop Hub Sync Config
const hubCfg = reactive<CloudSyncConfig>(cloudSyncService.getConfig());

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
    type: 'success' as 'success' | 'error'
});
let toastTimer: any = null;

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

const refreshDbStats = async () => {
    try {
        const stats = await userStore.getDbStats();
        Object.assign(dbStats, stats);
        formattedSize.value = formatBytes(stats.sizeBytes);
    } catch {
        formattedSize.value = '0 B';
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

onMounted(() => {
    refreshDbStats();
    if (userStore.isHubMode) {
        loadHubAccount();
    } else {
        loadDesktopPrefs();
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

const handlePushRecentToHub = async () => {
    saveHubCfg();
    isHubBusy.value = true;
    try {
        const res = await cloudSyncService.pushRecentLocalMatches(30);
        showToast(`已成功同步 ${res.uploaded} 场完整对局至 Orianna Hub`);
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
  transition: opacity 0.3s ease;
}

.toast-enter-from,
.toast-leave-to {
  opacity: 0;
}
</style>
