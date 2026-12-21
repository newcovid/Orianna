// src/core/services/sync.ts
import { reactive } from 'vue';
import { matchIngestor } from '../ingestors';
import { dataProvider, type IngestStats } from '../providers';
import { cloudSyncService } from './cloud-sync';

export interface TimelineSyncPrefs {
    autoBackfillTimelines: boolean;
    autoBackfillCount: number;
    enableLcuFallback: boolean;
}

export interface TimelineBackfillStatus {
    queued: number;
    running: boolean;
    pausedUntil: number;
    fetchedInSession: number;
}

const TIMELINE_PREFS_KEY = 'orianna_timeline_sync_prefs_v1';
const BASE_BACKFILL_DELAY_MS = 1600;
const JITTER_BACKFILL_DELAY_MS = 500;
const MAX_BACKFILL_QUEUE_SIZE = 30;
const RATE_LIMIT_BACKOFF_MS = [15_000, 60_000] as const;

function loadTimelineSyncPrefs(): TimelineSyncPrefs {
    try {
        const raw = localStorage.getItem(TIMELINE_PREFS_KEY);
        if (raw) {
            const parsed = JSON.parse(raw);
            const rawCount = Number(parsed.autoBackfillCount);
            const autoBackfillCount = Number.isFinite(rawCount)
                ? Math.max(0, Math.min(MAX_BACKFILL_QUEUE_SIZE, Math.round(rawCount)))
                : 10;
            return {
                autoBackfillTimelines: parsed.autoBackfillTimelines !== false,
                autoBackfillCount,
                enableLcuFallback: parsed.enableLcuFallback !== false,
            };
        }
    } catch {
        // Use defaults
    }
    return {
        autoBackfillTimelines: true,
        autoBackfillCount: 10,
        enableLcuFallback: true,
    };
}

function isRateLimitError(err: unknown): boolean {
    if (err && typeof err === 'object') {
        const obj = err as Record<string, any>;
        if (obj.statusCode === 429 || obj.status?.status_code === 429 || obj.response?.status === 429) {
            return true;
        }
    }
    const msg = err instanceof Error ? err.message : String(err ?? '');
    return /\b429\b|rate.?limit/i.test(msg);
}

function sleep(ms: number): Promise<void> {
    return new Promise((resolve) => setTimeout(resolve, ms));
}

export class SyncService {
    public syncingPlayers = new Set<string>();
    public isInitialized = false;

    private timelinePrefs: TimelineSyncPrefs = loadTimelineSyncPrefs();
    private timelineBackfillQueue: Array<{ platformId: string; gameId: number }> = [];
    private timelineBackfillQueuedKeys = new Set<string>();
    private isBackfillingTimelines = false;
    private consecutiveRateLimits = 0;

    public readonly timelineBackfillStatus: TimelineBackfillStatus = reactive({
        queued: 0,
        running: false,
        pausedUntil: 0,
        fetchedInSession: 0,
    });

    getTimelineSyncPrefs(): TimelineSyncPrefs {
        return { ...this.timelinePrefs };
    }

    saveTimelineSyncPrefs(next: Partial<TimelineSyncPrefs>): TimelineSyncPrefs {
        const rawCount =
            next.autoBackfillCount !== undefined
                ? Number(next.autoBackfillCount)
                : this.timelinePrefs.autoBackfillCount;
        this.timelinePrefs = {
            autoBackfillTimelines:
                next.autoBackfillTimelines ?? this.timelinePrefs.autoBackfillTimelines,
            autoBackfillCount: Number.isFinite(rawCount)
                ? Math.max(0, Math.min(MAX_BACKFILL_QUEUE_SIZE, Math.round(rawCount)))
                : 10,
            enableLcuFallback: next.enableLcuFallback ?? this.timelinePrefs.enableLcuFallback,
        };
        if (!this.timelinePrefs.autoBackfillTimelines) {
            this.timelineBackfillQueue.length = 0;
            this.timelineBackfillQueuedKeys.clear();
            this.timelineBackfillStatus.queued = 0;
        }
        try {
            localStorage.setItem(TIMELINE_PREFS_KEY, JSON.stringify(this.timelinePrefs));
        } catch {
            // Best-effort persistence
        }
        return this.getTimelineSyncPrefs();
    }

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

    async syncMatchTimeline(
        platformId: string,
        gameId: number,
        options?: { force?: boolean }
    ): Promise<boolean> {
        if (!dataProvider.isReady || gameId <= 0) return false;
        if (!options?.force) {
            const alreadyHas = await dataProvider.hasTimeline(platformId, gameId);
            if (alreadyHas) return true;
        }

        if (!this.isInitialized || !matchIngestor.isConnected()) {
            await this.initializeEnvironment();
        }

        const { serverId, timeline } = await matchIngestor.fetchMatchTimeline(
            platformId === 'LEGACY' ? undefined : platformId,
            gameId,
            { allowLcuFallback: this.timelinePrefs.enableLcuFallback }
        );
        if (!timeline) return false;

        const resolvedPlatform = platformId === 'LEGACY' ? serverId : platformId;
        await dataProvider.ingestSgpTimeline(resolvedPlatform, gameId, timeline);
        cloudSyncService.scheduleAutoFlush(1500);
        return true;
    }

    /**
     * Queue recent matches for low-rate, 429-safe background timeline backfill.
     * Never blocks foreground match sync or UI interactions.
     */
    enqueueTimelineBackfill(
        games: Array<{ platformId: string; gameId: number }>,
        explicitLimit?: number
    ): void {
        if (dataProvider.mode !== 'desktop-local' || !dataProvider.isReady) return;
        if (!this.timelinePrefs.autoBackfillTimelines) return;

        const limit =
            explicitLimit !== undefined
                ? Math.max(0, Math.min(MAX_BACKFILL_QUEUE_SIZE, explicitLimit))
                : this.timelinePrefs.autoBackfillCount;
        if (limit <= 0 || games.length === 0) return;

        for (const item of games.slice(0, limit)) {
            if (!item.platformId || item.platformId === 'LEGACY' || item.gameId <= 0) {
                continue;
            }
            if (this.timelineBackfillQueue.length >= MAX_BACKFILL_QUEUE_SIZE) {
                break;
            }
            const key = `${item.platformId}:${item.gameId}`;
            if (this.timelineBackfillQueuedKeys.has(key)) continue;
            this.timelineBackfillQueuedKeys.add(key);
            this.timelineBackfillQueue.push({
                platformId: item.platformId,
                gameId: item.gameId,
            });
        }

        this.timelineBackfillStatus.queued = this.timelineBackfillQueue.length;
        // Resume draining whenever the queue is non-empty, preventing deadlock
        // after LCU disconnect or 429 cooldown expiry.
        if (this.timelineBackfillQueue.length > 0 && !this.isBackfillingTimelines) {
            void this.drainTimelineBackfillQueue();
        }
    }

    private async drainTimelineBackfillQueue(): Promise<void> {
        if (this.isBackfillingTimelines) return;
        this.isBackfillingTimelines = true;
        this.timelineBackfillStatus.running = true;

        try {
            while (this.timelineBackfillQueue.length > 0) {
                if (!this.timelinePrefs.autoBackfillTimelines) {
                    this.timelineBackfillQueue.length = 0;
                    this.timelineBackfillQueuedKeys.clear();
                    this.timelineBackfillStatus.queued = 0;
                    break;
                }
                if (!dataProvider.isReady || !matchIngestor.isConnected()) {
                    break;
                }

                const now = Date.now();
                if (this.timelineBackfillStatus.pausedUntil > now) {
                    const waitMs = Math.min(this.timelineBackfillStatus.pausedUntil - now, 20_000);
                    await sleep(waitMs);
                    if (
                        !this.timelinePrefs.autoBackfillTimelines ||
                        !dataProvider.isReady ||
                        !matchIngestor.isConnected()
                    ) {
                        break;
                    }
                    if (this.timelineBackfillStatus.pausedUntil - Date.now() > 50) {
                        // Still in extended 429 cooldown -> yield background worker
                        break;
                    }
                }

                const next = this.timelineBackfillQueue.shift();
                this.timelineBackfillStatus.queued = this.timelineBackfillQueue.length;
                if (!next) continue;

                const key = `${next.platformId}:${next.gameId}`;
                this.timelineBackfillQueuedKeys.delete(key);

                try {
                    const alreadyHas = await dataProvider.hasTimeline(next.platformId, next.gameId);
                    if (alreadyHas) {
                        continue;
                    }

                    const fetched = await this.syncMatchTimeline(next.platformId, next.gameId);
                    if (fetched) {
                        this.consecutiveRateLimits = 0;
                        this.timelineBackfillStatus.fetchedInSession++;
                        cloudSyncService.scheduleAutoFlush(2500);
                    }

                    // Rate-limit pacing between actual network timeline fetches
                    if (this.timelineBackfillQueue.length > 0) {
                        const delay =
                            BASE_BACKFILL_DELAY_MS +
                            Math.floor(Math.random() * JITTER_BACKFILL_DELAY_MS);
                        await sleep(delay);
                    }
                } catch (err) {
                    if (isRateLimitError(err)) {
                        this.consecutiveRateLimits++;
                        const idx = Math.min(
                            this.consecutiveRateLimits - 1,
                            RATE_LIMIT_BACKOFF_MS.length - 1
                        );
                        const cooldown = RATE_LIMIT_BACKOFF_MS[idx];
                        this.timelineBackfillStatus.pausedUntil = Date.now() + cooldown;
                        console.warn(
                            `[Orianna TimelineBackfill] 触发限流 429，暂停后台时间线补拉 ${Math.round(cooldown / 1000)}s`
                        );
                        if (this.consecutiveRateLimits === 1) {
                            // Requeue once at front after initial 15s cooldown
                            this.timelineBackfillQueue.unshift(next);
                            this.timelineBackfillQueuedKeys.add(key);
                            this.timelineBackfillStatus.queued = this.timelineBackfillQueue.length;
                        } else {
                            // Repeated 429s: stop current backfill pass completely
                            this.timelineBackfillQueue.length = 0;
                            this.timelineBackfillQueuedKeys.clear();
                            this.timelineBackfillStatus.queued = 0;
                            break;
                        }
                    } else if (import.meta.env.DEV) {
                        console.warn(
                            `[Orianna TimelineBackfill] 补拉时间线 ${next.platformId}#${next.gameId} 失败，已跳过:`,
                            err
                        );
                    }
                }
            }
        } finally {
            this.isBackfillingTimelines = false;
            this.timelineBackfillStatus.running = false;
            this.timelineBackfillStatus.queued = this.timelineBackfillQueue.length;
        }
    }
}

export const syncService = new SyncService();
