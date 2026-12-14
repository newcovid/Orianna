// src/store/user.ts
import { defineStore } from 'pinia';
import { ref, computed, watch } from 'vue';
import { matchIngestor } from '../core/ingestors';
import { syncService } from '../core/services/sync';
import {
    dataProvider,
    getHubProvider,
    type DbStats,
    type HubPlayerBinding,
    type HubUserSummary,
    type SquadSynergyRow,
} from '../core/providers';

export interface AppPlayer {
    puuid: string;
    gameName: string;
    tagLine: string;
    profileIconId: number;
    summonerLevel?: number;
    isLocal: boolean;
    availability?: string;
    sgpServerId?: string;
}

const VIEW_PLAYER_STORAGE_KEY = 'orianna_current_view_player';
const COMPARE_POOL_STORAGE_KEY = 'orianna_compare_pool';

export const useUserStore = defineStore('user', () => {
    const isHubMode = computed(() => dataProvider.mode === 'hub-http');
    const isLcuConnected = ref(false);
    const hubUser = ref<HubUserSummary | null>(null);
    const hubBindings = ref<HubPlayerBinding[]>([]);

    const activeTasks = ref(0);
    const isSyncing = ref(false);
    const syncingPlayers = new Set<string>();

    const incrementTask = () => {
        activeTasks.value++;
        isSyncing.value = true;
    };

    const decrementTask = () => {
        activeTasks.value--;
        if (activeTasks.value <= 0) {
            activeTasks.value = 0;
            isSyncing.value = false;
        }
    };

    const dataVersion = ref(0);

    const localPlayer = ref<AppPlayer | null>(null);
    const currentViewPlayer = ref<AppPlayer | null>(null);
    const comparePool = ref<AppPlayer[]>([]);
    const friendsList = ref<AppPlayer[]>([]);
    const catchupCooldowns = ref<Record<string, number>>({});

    const cachedPlayer = localStorage.getItem(VIEW_PLAYER_STORAGE_KEY);
    if (cachedPlayer) {
        try {
            currentViewPlayer.value = JSON.parse(cachedPlayer);
        } catch (e) {
            console.warn('[Orianna] 读取本地缓存玩家失败', e);
        }
    }

    const cachedComparePool = localStorage.getItem(COMPARE_POOL_STORAGE_KEY);
    if (cachedComparePool) {
        try {
            comparePool.value = JSON.parse(cachedComparePool);
        } catch (e) {
            console.warn('[Orianna] 读取本地对比池失败', e);
        }
    }

    watch(
        currentViewPlayer,
        (newVal) => {
            if (newVal) {
                localStorage.setItem(VIEW_PLAYER_STORAGE_KEY, JSON.stringify(newVal));
            } else {
                localStorage.removeItem(VIEW_PLAYER_STORAGE_KEY);
            }
        },
        { deep: true }
    );

    watch(
        comparePool,
        (newVal) => {
            localStorage.setItem(COMPARE_POOL_STORAGE_KEY, JSON.stringify(newVal));
        },
        { deep: true }
    );

    const initConnection = async () => {
        if (isHubMode.value) {
            await initHubPortal();
            return;
        }
        try {
            const ctx = await matchIngestor.connect();
            isLcuConnected.value = true;

            const rawSummoner = await matchIngestor.getCurrentSummoner();
            const me: AppPlayer = {
                puuid: rawSummoner.puuid,
                gameName: rawSummoner.gameName || rawSummoner.displayName,
                tagLine: rawSummoner.tagLine || '',
                profileIconId: rawSummoner.profileIconId,
                summonerLevel: rawSummoner.summonerLevel,
                isLocal: true,
                availability: 'chat',
                sgpServerId: ctx.localServerId,
            };

            localPlayer.value = me;

            if (!currentViewPlayer.value || currentViewPlayer.value.puuid === me.puuid) {
                currentViewPlayer.value = me;
            }

            fetchFriends();
            smartSync(false, currentViewPlayer.value.puuid);
        } catch (error) {
            console.error('LCU 连接失败，请确保英雄联盟客户端已启动', error);
            isLcuConnected.value = false;
            localPlayer.value = null;
        }
    };

    const initHubPortal = async () => {
        const hub = getHubProvider();
        if (!hub) return;
        try {
            const status = await hub.refreshAuthStatus();
            hubUser.value = status.user;
            if (!status.authenticated) return;

            const me = await hub.client.getMe();
            hubUser.value = me.user;
            hubBindings.value = me.bindings;
            await refreshHubPlayers();
        } catch (err) {
            console.warn('[Orianna Hub] 初始化云端门户会话失败:', err);
        }
    };

    const refreshHubPlayers = async () => {
        const hub = getHubProvider();
        if (!hub) return;
        incrementTask();
        try {
            const rows = await hub.client.listPlayers();
            const boundPuuids = new Set(hubBindings.value.map((b) => b.puuid));
            const mapped: AppPlayer[] = rows.map((r) => ({
                puuid: r.puuid,
                gameName: r.gameName || r.puuid.slice(0, 8),
                tagLine: r.tagLine || '',
                profileIconId: r.profileIconId || 0,
                summonerLevel: r.summonerLevel || undefined,
                isLocal: boundPuuids.has(r.puuid),
                availability: boundPuuids.has(r.puuid) ? 'chat' : 'offline',
                sgpServerId: r.platformId || undefined,
            }));

            friendsList.value = mapped;
            const preferred = mapped.find((p) => p.isLocal) || mapped[0] || null;
            localPlayer.value = preferred;

            if (!currentViewPlayer.value || !mapped.some((p) => p.puuid === currentViewPlayer.value?.puuid)) {
                currentViewPlayer.value = preferred;
            }
            dataVersion.value++;
        } catch (err) {
            console.error('[Orianna Hub] 加载云端玩家列表失败:', err);
        } finally {
            decrementTask();
        }
    };

    const logoutHub = async () => {
        const hub = getHubProvider();
        if (!hub) return;
        try {
            await hub.client.logout();
        } catch {
            // Ignore
        }
        hub.lastAuthStatus = {
            registrationMode: hub.lastAuthStatus?.registrationMode ?? 'invite',
            authenticated: false,
            user: null,
            publicBaseUrl: hub.lastAuthStatus?.publicBaseUrl ?? '',
        };
        hubUser.value = null;
        hubBindings.value = [];
        localPlayer.value = null;
        friendsList.value = [];
    };

    const fetchFriends = async () => {
        if (isHubMode.value) {
            await refreshHubPlayers();
            return;
        }
        if (!isLcuConnected.value) return;
        try {
            const rawFriends = await matchIngestor.getFriends();
            friendsList.value = rawFriends
                .map((f: any) => ({
                    puuid: f.puuid,
                    gameName: f.gameName || f.name,
                    tagLine: f.gameTag || '',
                    profileIconId: f.icon,
                    isLocal: false,
                    availability: f.availability,
                }))
                .sort((a, b) => {
                    const weights: Record<string, number> = {
                        chat: 1,
                        dnd: 2,
                        away: 3,
                        offline: 4,
                        mobile: 5,
                    };
                    const weightA = weights[a.availability || 'offline'] || 6;
                    const weightB = weights[b.availability || 'offline'] || 6;
                    return weightA - weightB;
                });
        } catch (err) {
            console.error('[Orianna LCU] 获取好友列表失败:', err);
        }
    };

    const searchAndAddManualPlayer = async (
        server: string,
        rawGameName: string,
        rawTagLine: string
    ) => {
        incrementTask();

        try {
            if (!isLcuConnected.value) throw new Error('客户端未连接。');

            const cleanGameName = rawGameName.trim();
            const cleanTagLine = rawTagLine.trim().replace(/^#/, '');

            const aliases = await matchIngestor.lookupAccountAlias(cleanGameName, cleanTagLine);
            if (!aliases || aliases.length === 0) {
                throw new Error('全服名称解析库中未找到该玩家。');
            }

            const alias = aliases[0];
            const resolvedPuuid = alias.puuid;
            let finalGameName = alias.alias?.game_name || cleanGameName;
            const finalTagLine = alias.alias?.tag_line || cleanTagLine;
            let profileIconId = 1;
            let summonerLevel = 1;

            if (server === localPlayer.value?.sgpServerId) {
                const lcuRes = await matchIngestor.getSummonerByPuuid(resolvedPuuid);
                if (!lcuRes || !lcuRes.puuid) throw new Error('同区数据获取失败');
                profileIconId = lcuRes.profileIconId || 1;
                summonerLevel = lcuRes.summonerLevel || 1;
                finalGameName = lcuRes.gameName || finalGameName;
            } else {
                const sgpRes = await matchIngestor.getCrossServerSummoner(server, resolvedPuuid);
                if (!sgpRes || sgpRes.length === 0) {
                    throw new Error('未能在目标大区找到该玩家的建号记录');
                }
                const info = sgpRes[0];
                profileIconId = info.profileIconId || info.iconId || 1;
                summonerLevel = info.summonerLevel || info.level || 1;
                finalGameName = info.gameName || info.name || finalGameName;
            }

            const newPlayer: AppPlayer = {
                puuid: resolvedPuuid,
                gameName: finalGameName,
                tagLine: finalTagLine,
                profileIconId,
                summonerLevel,
                isLocal: false,
                availability: 'offline',
                sgpServerId: server,
            };

            if (!comparePool.value.some((p) => p.puuid === newPlayer.puuid)) {
                comparePool.value.push(newPlayer);
                smartSync(false, newPlayer.puuid);
            }
        } catch (err: any) {
            console.error('[Orianna] 手动添加玩家失败:', err);
            throw new Error(err.message || '未知的网络/解析错误');
        } finally {
            decrementTask();
        }
    };

    const setViewPlayer = async (player: AppPlayer) => {
        currentViewPlayer.value = player;
        smartSync(false, player.puuid);

        if (!player.isLocal && isLcuConnected.value) {
            try {
                const detail = await matchIngestor.getSummonerByPuuid(player.puuid);
                if (detail && detail.summonerLevel) {
                    currentViewPlayer.value = {
                        ...currentViewPlayer.value!,
                        summonerLevel: detail.summonerLevel,
                        profileIconId: detail.profileIconId || player.profileIconId,
                    };
                }
            } catch {
                if (player.sgpServerId) {
                    try {
                        const sgpRes = await matchIngestor.getCrossServerSummoner(
                            player.sgpServerId,
                            player.puuid
                        );
                        if (sgpRes && sgpRes.length > 0) {
                            currentViewPlayer.value = {
                                ...currentViewPlayer.value!,
                                summonerLevel:
                                    sgpRes[0].summonerLevel || sgpRes[0].level || player.summonerLevel,
                                profileIconId:
                                    sgpRes[0].profileIconId ||
                                    sgpRes[0].iconId ||
                                    player.profileIconId,
                            };
                        }
                    } catch {
                        // Ignore cross-server lookup error
                    }
                }
            }
        }
    };

    const toggleComparePlayer = (player: AppPlayer) => {
        const idx = comparePool.value.findIndex((p) => p.puuid === player.puuid);
        if (idx > -1) {
            comparePool.value.splice(idx, 1);
        } else {
            comparePool.value.push(player);
            smartSync(false, player.puuid);
        }
    };

    const isInComparePool = computed(() => (puuid: string) => {
        return comparePool.value.some((p) => p.puuid === puuid);
    });

    const checkAllPluginsSatisfied = async (puuid: string, plugins: any[]) => {
        for (const p of plugins) {
            const limit = p.dataQuery?.filters?.limit;
            if (!limit) continue;
            const count = await dataProvider.countMatches(puuid, p.dataQuery.filters);
            if (count < limit) return false;
        }
        return true;
    };

    const getTargetSgpServerId = (puuid: string): string | undefined => {
        if (currentViewPlayer.value?.puuid === puuid) return currentViewPlayer.value.sgpServerId;
        const p = comparePool.value.find((item) => item.puuid === puuid);
        if (p) return p.sgpServerId;
        const f = friendsList.value.find((item) => item.puuid === puuid);
        if (f) return f.sgpServerId;
        return undefined;
    };

    const smartSync = async (force = false, targetPuuid?: string) => {
        if (isHubMode.value) {
            if (force) await refreshHubPlayers();
            return;
        }
        const puuidToSync = targetPuuid || currentViewPlayer.value?.puuid;
        if (!puuidToSync || !dataProvider.isReady || !isLcuConnected.value) return;
        if (syncingPlayers.has(puuidToSync)) return;

        syncingPlayers.add(puuidToSync);
        incrementTask();

        const targetSgpServerId = getTargetSgpServerId(puuidToSync);

        try {
            const lastSync = catchupCooldowns.value[puuidToSync] || 0;

            if (force || Date.now() - lastSync > 15_000) {
                let offset = 0;
                let keepFetching = true;
                let attempts = 0;
                while (keepFetching && attempts < 10) {
                    attempts++;
                    const result = await syncService.syncPlayerGames(
                        puuidToSync,
                        targetSgpServerId,
                        offset,
                        20
                    );

                    if (result.inserted > 0) dataVersion.value++;

                    if (result.fetched > 0 && result.inserted === result.fetched) {
                        offset += result.fetched;
                    } else {
                        keepFetching = false;
                    }
                }
                catchupCooldowns.value[puuidToSync] = Date.now();
            }

            const { usePluginStore } = await import('./plugins');
            const pluginStore = usePluginStore();
            const activePlugins = pluginStore.activePlugins;

            let currentOffset = await dataProvider.countMatches(puuidToSync);

            let deepAttempts = 0;
            while (deepAttempts < 50) {
                const isSatisfied = await checkAllPluginsSatisfied(puuidToSync, activePlugins);
                if (isSatisfied) break;

                deepAttempts++;
                const result = await syncService.syncPlayerGames(
                    puuidToSync,
                    targetSgpServerId,
                    currentOffset,
                    20
                );
                if (result.fetched === 0) break;

                currentOffset += result.fetched;
                if (result.inserted > 0) {
                    dataVersion.value++;
                }
            }
        } catch (err) {
            console.error(`[Orianna SmartSync] 同步玩家 ${puuidToSync} 失败:`, err);
        } finally {
            syncingPlayers.delete(puuidToSync);
            decrementTask();
        }
    };

    /**
     * Triggered by `gameflowService` right after a local match ends:
     * properly uses task ref-counting, increments `dataVersion` so all charts/views refresh,
     * and opportunistically prefetches the timeline for the just-finished game.
     */
    const syncAfterGame = async () => {
        const local = localPlayer.value;
        if (!local?.puuid || !dataProvider.isReady || !isLcuConnected.value) return;
        if (syncingPlayers.has(local.puuid)) return;

        syncingPlayers.add(local.puuid);
        incrementTask();
        try {
            const result = await syncService.syncPlayerGames(
                local.puuid,
                local.sgpServerId,
                0,
                10
            );
            if (result.inserted > 0) {
                dataVersion.value++;
            }
            const latestGame = result.gameIds[0];
            if (latestGame) {
                syncService
                    .syncMatchTimeline(latestGame.platformId, latestGame.gameId)
                    .catch((e) => console.warn('[Orianna] 局后时间线预拉失败:', e));
            }
        } finally {
            syncingPlayers.delete(local.puuid);
            decrementTask();
        }
    };

    const fetchDeepGames = async (requiredTotal: number, targetPuuid?: string): Promise<boolean> => {
        const puuidToSync = targetPuuid || currentViewPlayer.value?.puuid;
        if (!puuidToSync || !dataProvider.isReady || !isLcuConnected.value) return false;
        if (syncingPlayers.has(puuidToSync)) return false;

        syncingPlayers.add(puuidToSync);
        incrementTask();

        const targetSgpServerId = getTargetSgpServerId(puuidToSync);
        let isExhausted = false;

        try {
            let localCount = await dataProvider.countMatches(puuidToSync);
            let currentOffset = localCount;

            let deepAttempts = 0;
            while (localCount < requiredTotal && deepAttempts < 20) {
                deepAttempts++;
                const result = await syncService.syncPlayerGames(
                    puuidToSync,
                    targetSgpServerId,
                    currentOffset,
                    20
                );
                if (result.fetched === 0) {
                    isExhausted = true;
                    break;
                }
                localCount += result.inserted;
                currentOffset += result.fetched;
                if (result.inserted > 0) dataVersion.value++;
            }
        } catch (err) {
            console.error('[Orianna Sync] 分页深度同步失败', err);
        } finally {
            syncingPlayers.delete(puuidToSync);
            decrementTask();
        }

        return isExhausted;
    };

    const clearDatabase = async () => {
        if (!dataProvider.isReady || isSyncing.value) return;
        incrementTask();
        try {
            await dataProvider.clearAll();
            catchupCooldowns.value = {};
            dataVersion.value++;
        } catch (err) {
            console.error('[Orianna] 清空数据库发生错误', err);
        } finally {
            decrementTask();
        }
    };

    const getDbStats = async (): Promise<DbStats> => {
        if (!dataProvider.isReady) {
            return {
                sizeBytes: 0,
                totalMatches: 0,
                totalParticipants: 0,
                totalTimelines: 0,
                totalPlayers: 0,
            };
        }
        return dataProvider.getDbStats();
    };

    const getDatabaseSize = async (): Promise<number> => {
        const stats = await getDbStats();
        return stats.sizeBytes;
    };

    const compressDatabase = async () => {
        if (!dataProvider.isReady || isSyncing.value) return;
        incrementTask();
        try {
            await dataProvider.vacuum();
        } catch (e) {
            console.error('[Orianna DB] 压缩与碎片整理失败:', e);
        } finally {
            decrementTask();
        }
    };

    const exportDatabase = async (): Promise<string> => {
        if (!dataProvider.isReady) return '[]';
        incrementTask();
        try {
            return await dataProvider.exportJson();
        } catch (err) {
            console.error('[Orianna DB] 导出失败:', err);
            return '[]';
        } finally {
            decrementTask();
        }
    };

    const importDatabase = async (rawJson: string): Promise<number> => {
        if (!dataProvider.isReady || !rawJson) return 0;
        incrementTask();
        try {
            const stats = await dataProvider.importJson(rawJson);
            dataVersion.value++;
            return stats.participantsUpserted;
        } catch (err) {
            console.error('[Orianna DB] 导入装载失败:', err);
            throw err;
        } finally {
            decrementTask();
        }
    };

    const getSquadSynergy = async (
        puuid?: string,
        limitGames = 100,
        minTogether = 2
    ): Promise<SquadSynergyRow[]> => {
        const target = puuid || currentViewPlayer.value?.puuid;
        if (!target || !dataProvider.isReady) return [];
        return dataProvider.getSquadSynergy(target, limitGames, minTogether);
    };

    return {
        isHubMode,
        hubUser,
        hubBindings,
        isLcuConnected,
        isSyncing,
        dataVersion,
        localPlayer,
        currentViewPlayer,
        comparePool,
        friendsList,
        isInComparePool,
        initConnection,
        initHubPortal,
        refreshHubPlayers,
        logoutHub,
        fetchFriends,
        setViewPlayer,
        toggleComparePlayer,
        smartSync,
        syncAfterGame,
        fetchDeepGames,
        clearDatabase,
        searchAndAddManualPlayer,
        getDbStats,
        getDatabaseSize,
        compressDatabase,
        exportDatabase,
        importDatabase,
        getSquadSynergy,
    };
});
