// src/core/services/sync-orchestrator.ts
// Decoupled match synchronization orchestrator breaking circular imports
// between `src/store/user.ts` and `src/store/plugins.ts`.

import type { PluginConfig } from '../plugins/types';
import { dataProvider } from '../providers';
import { syncService } from './sync';

export interface SyncPlayerRef {
    puuid: string;
    sgpServerId?: string;
}

export interface SyncUserHost {
    isHubMode: () => boolean;
    isLcuConnected: () => boolean;
    getLocalPlayer: () => SyncPlayerRef | null;
    getCurrentViewPlayer: () => SyncPlayerRef | null;
    getTargetSgpServerId: (puuid: string) => string | undefined;
    refreshHubPlayers: () => Promise<void>;
    incrementTask: () => void;
    decrementTask: () => void;
    bumpDataVersion: () => void;
}

export class SyncOrchestrator {
    private userHost: SyncUserHost | null = null;
    private activePluginsGetter: () => PluginConfig[] = () => [];
    private syncingPlayers = new Set<string>();
    private catchupCooldowns: Record<string, number> = {};

    registerUserHost(host: SyncUserHost): void {
        this.userHost = host;
    }

    registerActivePluginsGetter(getter: () => PluginConfig[]): void {
        this.activePluginsGetter = getter;
    }

    resetCooldowns(): void {
        this.catchupCooldowns = {};
    }

    async checkAllPluginsSatisfied(puuid: string, plugins: PluginConfig[]): Promise<boolean> {
        for (const p of plugins) {
            const limit = p.dataQuery?.filters?.limit;
            if (!limit) continue;
            const count = await dataProvider.countMatches(puuid, p.dataQuery.filters);
            if (count < limit) return false;
        }
        return true;
    }

    async smartSync(force = false, targetPuuid?: string): Promise<void> {
        const host = this.userHost;
        if (!host) return;

        if (host.isHubMode()) {
            if (force) await host.refreshHubPlayers();
            return;
        }

        const puuidToSync = targetPuuid || host.getCurrentViewPlayer()?.puuid;
        if (!puuidToSync || !dataProvider.isReady || !host.isLcuConnected()) return;
        if (this.syncingPlayers.has(puuidToSync)) return;

        this.syncingPlayers.add(puuidToSync);
        host.incrementTask();

        const targetSgpServerId = host.getTargetSgpServerId(puuidToSync);

        try {
            const lastSync = this.catchupCooldowns[puuidToSync] || 0;

            if (force || Date.now() - lastSync > 15_000) {
                let offset = 0;
                let keepFetching = true;
                let attempts = 0;
                const tlPrefs = syncService.getTimelineSyncPrefs();
                const backfillTargetCount = tlPrefs.autoBackfillTimelines
                    ? tlPrefs.autoBackfillCount
                    : 0;
                const recentBackfillGames: { platformId: string; gameId: number }[] = [];
                while (keepFetching && attempts < 10) {
                    attempts++;
                    const result = await syncService.syncPlayerGames(
                        puuidToSync,
                        targetSgpServerId,
                        offset,
                        20
                    );

                    if (
                        backfillTargetCount > 0 &&
                        recentBackfillGames.length < backfillTargetCount &&
                        result.gameIds.length > 0
                    ) {
                        recentBackfillGames.push(...result.gameIds);
                    }
                    if (result.inserted > 0) host.bumpDataVersion();

                    if (result.fetched > 0 && result.inserted === result.fetched) {
                        offset += result.fetched;
                    } else {
                        keepFetching = false;
                    }
                }
                this.catchupCooldowns[puuidToSync] = Date.now();

                // Background low-rate backfill of recent N timelines (429-safe, non-blocking).
                // When configured count exceeds page 1 (e.g. 30 > 20) and local DB already cached
                // matches, top up candidates from local SQLite so all recent N games get backfilled.
                if (backfillTargetCount > 0) {
                    if (recentBackfillGames.length < backfillTargetCount) {
                        try {
                            const localRecent = await dataProvider.queryMatches({
                                puuid: puuidToSync,
                                page: 1,
                                pageSize: backfillTargetCount,
                            });
                            const seen = new Set(
                                recentBackfillGames.map((g) => `${g.platformId}:${g.gameId}`)
                            );
                            for (const row of localRecent.items || []) {
                                const pid = String(row.platform_id || '');
                                const gid = Number(row.game_id || 0);
                                const key = `${pid}:${gid}`;
                                if (pid && gid > 0 && !seen.has(key)) {
                                    seen.add(key);
                                    recentBackfillGames.push({ platformId: pid, gameId: gid });
                                }
                            }
                        } catch {
                            // Best-effort top-up
                        }
                    }
                    if (recentBackfillGames.length > 0) {
                        syncService.enqueueTimelineBackfill(recentBackfillGames);
                    }
                }
            }

            const activePlugins = this.activePluginsGetter();
            let currentOffset = await dataProvider.countMatches(puuidToSync);

            let deepAttempts = 0;
            while (deepAttempts < 50) {
                const isSatisfied = await this.checkAllPluginsSatisfied(puuidToSync, activePlugins);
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
                    host.bumpDataVersion();
                }
            }
        } catch (err) {
            console.error(`[Orianna SmartSync] 同步玩家 ${puuidToSync} 失败:`, err);
        } finally {
            this.syncingPlayers.delete(puuidToSync);
            host.decrementTask();
        }
    }

    /**
     * Triggered by `gameflowService` right after a local match ends:
     * properly uses task ref-counting, bumps `dataVersion` so all charts/views refresh,
     * and opportunistically prefetches the timeline for the just-finished game.
     */
    async syncAfterGame(): Promise<void> {
        const host = this.userHost;
        if (!host) return;

        const local = host.getLocalPlayer();
        if (!local?.puuid || !dataProvider.isReady || !host.isLcuConnected()) return;
        if (this.syncingPlayers.has(local.puuid)) return;

        this.syncingPlayers.add(local.puuid);
        host.incrementTask();
        try {
            const result = await syncService.syncPlayerGames(
                local.puuid,
                local.sgpServerId,
                0,
                10
            );
            if (result.inserted > 0) {
                host.bumpDataVersion();
            }
            const latestGame = result.gameIds[0];
            if (latestGame) {
                syncService
                    .syncMatchTimeline(latestGame.platformId, latestGame.gameId)
                    .catch((e) => console.warn('[Orianna] 局后时间线预拉失败:', e));
            }
            if (result.gameIds.length > 1) {
                syncService.enqueueTimelineBackfill(result.gameIds.slice(1));
            }
        } finally {
            this.syncingPlayers.delete(local.puuid);
            host.decrementTask();
        }
    }

    async fetchDeepGames(requiredTotal: number, targetPuuid?: string): Promise<boolean> {
        const host = this.userHost;
        if (!host) return false;

        const puuidToSync = targetPuuid || host.getCurrentViewPlayer()?.puuid;
        if (!puuidToSync || !dataProvider.isReady || !host.isLcuConnected()) return false;
        if (this.syncingPlayers.has(puuidToSync)) return false;

        this.syncingPlayers.add(puuidToSync);
        host.incrementTask();

        const targetSgpServerId = host.getTargetSgpServerId(puuidToSync);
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
                if (result.inserted > 0) host.bumpDataVersion();
            }
        } catch (err) {
            console.error('[Orianna Sync] 分页深度同步失败', err);
        } finally {
            this.syncingPlayers.delete(puuidToSync);
            host.decrementTask();
        }

        return isExhausted;
    }
}

export const syncOrchestrator = new SyncOrchestrator();
