// src/core/services/sync.ts
import { matchIngestor } from '../ingestors';
import { dataProvider, type IngestStats } from '../providers';
import { cloudSyncService } from './cloud-sync';

export class SyncService {
    public syncingPlayers = new Set<string>();
    public isInitialized = false;

    async initializeEnvironment() {
        await matchIngestor.refreshRemoteServersConfig();
        const ctx = await matchIngestor.refreshCredentials();
        this.isInitialized = true;
        return ctx;
    }

    async syncPlayerGames(
        puuid: string,
        targetSgpServerId?: string,
        start = 0,
        count = 20
    ): Promise<{ fetched: number; inserted: number; stats: IngestStats; gameIds: { platformId: string; gameId: number }[] }> {
        if (this.syncingPlayers.has(puuid)) {
            return {
                fetched: 0,
                inserted: 0,
                stats: { matchesProcessed: 0, matchesInserted: 0, participantsUpserted: 0 },
                gameIds: [],
            };
        }
        this.syncingPlayers.add(puuid);

        try {
            if (!dataProvider.isReady) {
                throw new Error('数据库尚未初始化完成，无法同步');
            }
            if (!this.isInitialized || !matchIngestor.isConnected()) {
                await this.initializeEnvironment();
            }

            const { serverId, games } = await matchIngestor.fetchMatchHistory(
                targetSgpServerId,
                puuid,
                start,
                count
            );

            if (!games || games.length === 0) {
                return {
                    fetched: 0,
                    inserted: 0,
                    stats: { matchesProcessed: 0, matchesInserted: 0, participantsUpserted: 0 },
                    gameIds: [],
                };
            }

            // Full 10-player batch upsert in a single Rust SQLite WAL transaction.
            const stats = await dataProvider.ingestSgpGames(games, serverId);
            // Schedule debounced Rust SQLite -> Hub sync (never blocks local UX, never sends LCU/SGP tokens).
            if (stats.matchesInserted > 0 || stats.matchesProcessed > 0) {
                cloudSyncService.scheduleAutoFlush(1200);
            }
            const gameIds = games
                .map((g) => ({
                    platformId: serverId,
                    gameId: g?.json?.gameId || 0,
                }))
                .filter((g) => g.gameId > 0);

            return {
                fetched: games.length,
                inserted: stats.matchesInserted,
                stats,
                gameIds,
            };
        } finally {
            this.syncingPlayers.delete(puuid);
        }
    }

    async syncMatchTimeline(platformId: string, gameId: number): Promise<boolean> {
        if (!dataProvider.isReady || gameId <= 0) return false;
        const alreadyHas = await dataProvider.hasTimeline(platformId, gameId);
        if (alreadyHas) return true;

        if (!this.isInitialized || !matchIngestor.isConnected()) {
            await this.initializeEnvironment();
        }

        const { serverId, timeline } = await matchIngestor.fetchMatchTimeline(
            platformId === 'LEGACY' ? undefined : platformId,
            gameId
        );
        if (!timeline) return false;

        const resolvedPlatform = platformId === 'LEGACY' ? serverId : platformId;
        await dataProvider.ingestSgpTimeline(resolvedPlatform, gameId, timeline);
        cloudSyncService.scheduleAutoFlush(1500);
        return true;
    }
}

export const syncService = new SyncService();
