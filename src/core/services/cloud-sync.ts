// src/core/services/cloud-sync.ts
// Desktop opt-in cloud sync to any self-hosted `orianna-hub` instance (default: https://orianna.mchaut.top).
// SECURITY INVARIANT: Never sends LCU/SGP/entitlements/session tokens to the server — only match/timeline JSON
// authenticated strictly via a user-provisioned Scoped PAT.

import { HubApiClient, dataProvider } from '../providers';
import type { SgpGameDetailsLol, SgpGameSummaryLol } from '../api/sgp/types';

export interface CloudSyncConfig {
    enabled: boolean;
    hubUrl: string;
    pat: string;
    autoSyncMatches: boolean;
    autoSyncTimelines: boolean;
}

export interface CloudSyncStatus {
    pendingMatches: number;
    pendingTimelines: number;
    lastSyncAt: number | null;
    lastError: string | null;
    isFlushing: boolean;
}

interface QueuedMatchBatch {
    platformHint: string;
    games: SgpGameSummaryLol[];
}

interface QueuedTimelineItem {
    platformId: string;
    gameId: number;
    timeline: SgpGameDetailsLol;
}

const CONFIG_KEY = 'orianna_hub_sync_config_v1';
const MATCH_QUEUE_KEY = 'orianna_hub_sync_queue_matches_v1';
const REMOTE_SERVERS_URL_KEY = 'orianna_remote_sgp_servers_url';
const DEFAULT_HUB_URL = 'https://mchaut.top/orianna';

function loadConfig(): CloudSyncConfig {
    try {
        const raw = localStorage.getItem(CONFIG_KEY);
        if (raw) {
            const parsed = JSON.parse(raw);
            return {
                enabled: Boolean(parsed.enabled),
                hubUrl: String(parsed.hubUrl || DEFAULT_HUB_URL).replace(/\/+$/, ''),
                pat: String(parsed.pat || '').trim(),
                autoSyncMatches: parsed.autoSyncMatches !== false,
                autoSyncTimelines: parsed.autoSyncTimelines !== false,
            };
        }
    } catch {
        // Use default
    }
    return {
        enabled: false,
        hubUrl: DEFAULT_HUB_URL,
        pat: '',
        autoSyncMatches: true,
        autoSyncTimelines: true,
    };
}

export class CloudSyncService {
    private config: CloudSyncConfig = loadConfig();
    private matchQueue: QueuedMatchBatch[] = [];
    private timelineQueue: QueuedTimelineItem[] = [];
    private flushTimer: ReturnType<typeof setTimeout> | null = null;
    private status: CloudSyncStatus = {
        pendingMatches: 0,
        pendingTimelines: 0,
        lastSyncAt: null,
        lastError: null,
        isFlushing: false,
    };

    init(): void {
        if (dataProvider.mode !== 'desktop-local') return;
        this.config = loadConfig();
        this.restoreQueue();
        this.syncRemoteServersPointer();
        if (this.isActive() && this.matchQueue.length > 0) {
            this.scheduleFlush(2500);
        }
    }

    getConfig(): CloudSyncConfig {
        return { ...this.config };
    }

    getStatus(): CloudSyncStatus {
        return {
            ...this.status,
            pendingMatches: this.matchQueue.reduce((sum, b) => sum + b.games.length, 0),
            pendingTimelines: this.timelineQueue.length,
        };
    }

    isActive(): boolean {
        return (
            dataProvider.mode === 'desktop-local' &&
            this.config.enabled &&
            this.config.hubUrl.startsWith('http') &&
            this.config.pat.length > 0
        );
    }

    saveConfig(next: Partial<CloudSyncConfig>): CloudSyncConfig {
        this.config = {
            ...this.config,
            ...next,
            hubUrl: String(next.hubUrl ?? this.config.hubUrl)
                .trim()
                .replace(/\/+$/, ''),
            pat: String(next.pat ?? this.config.pat).trim(),
        };
        localStorage.setItem(CONFIG_KEY, JSON.stringify(this.config));
        this.syncRemoteServersPointer();
        if (this.isActive() && (this.matchQueue.length > 0 || this.timelineQueue.length > 0)) {
            this.scheduleFlush(1000);
        }
        return this.getConfig();
    }

    createClient(): HubApiClient {
        return new HubApiClient({
            baseUrl: this.config.hubUrl,
            pat: this.config.pat,
            useCookies: false,
        });
    }

    private syncRemoteServersPointer(): void {
        if (this.config.hubUrl.startsWith('https://')) {
            localStorage.setItem(REMOTE_SERVERS_URL_KEY, `${this.config.hubUrl}/api/v1/meta/servers`);
        }
    }

    private persistQueue(): void {
        try {
            // Keep bounded persisted retry queue (max 30 games) to avoid blowing localStorage quota
            const trimmed: QueuedMatchBatch[] = [];
            let count = 0;
            for (const batch of this.matchQueue) {
                if (count >= 30) break;
                const slice = batch.games.slice(0, 30 - count);
                if (slice.length > 0) {
                    trimmed.push({ platformHint: batch.platformHint, games: slice });
                    count += slice.length;
                }
            }
            localStorage.setItem(MATCH_QUEUE_KEY, JSON.stringify(trimmed));
        } catch {
            // Best-effort offline persistence
        }
    }

    private restoreQueue(): void {
        try {
            const raw = localStorage.getItem(MATCH_QUEUE_KEY);
            if (!raw) return;
            const parsed = JSON.parse(raw);
            if (Array.isArray(parsed)) {
                this.matchQueue = parsed;
            }
        } catch {
            this.matchQueue = [];
        }
    }

    enqueueSgpGames(games: SgpGameSummaryLol[], platformHint: string): void {
        if (!this.isActive() || !this.config.autoSyncMatches || !games.length) return;
        this.matchQueue.push({ platformHint, games });
        this.persistQueue();
        this.scheduleFlush(1200);
    }

    enqueueTimeline(platformId: string, gameId: number, timeline: SgpGameDetailsLol): void {
        if (!this.isActive() || !this.config.autoSyncTimelines || gameId <= 0) return;
        this.timelineQueue.push({ platformId, gameId, timeline });
        this.scheduleFlush(1500);
    }

    private scheduleFlush(delayMs: number): void {
        if (this.flushTimer) clearTimeout(this.flushTimer);
        this.flushTimer = setTimeout(() => {
            this.flushTimer = null;
            this.flushQueue().catch(() => {});
        }, delayMs);
    }

    async testConnection(): Promise<{ username: string; hubVersion: string; totalMatches: number }> {
        const client = this.createClient();
        const health = await client.health();
        const me = await client.getMe();
        return {
            username: me.user.username,
            hubVersion: health.version,
            totalMatches: health.stats.totalMatches,
        };
    }

    async flushQueue(): Promise<{ uploadedMatches: number; uploadedTimelines: number }> {
        if (!this.isActive() || this.status.isFlushing) {
            return { uploadedMatches: 0, uploadedTimelines: 0 };
        }
        this.status.isFlushing = true;
        this.status.lastError = null;
        let uploadedMatches = 0;
        let uploadedTimelines = 0;

        try {
            const client = this.createClient();

            while (this.matchQueue.length > 0) {
                const batch = this.matchQueue[0];
                const res = await client.ingestSgpGames(batch.games, batch.platformHint);
                uploadedMatches += res.stats.matchesProcessed;
                this.matchQueue.shift();
                this.persistQueue();
            }

            while (this.timelineQueue.length > 0) {
                const item = this.timelineQueue[0];
                await client.ingestSgpTimeline(item.platformId, item.gameId, item.timeline);
                uploadedTimelines++;
                this.timelineQueue.shift();
            }

            if (uploadedMatches > 0 || uploadedTimelines > 0) {
                this.status.lastSyncAt = Date.now();
            }
        } catch (err: any) {
            this.status.lastError = err?.message || '云端同步失败，稍后将自动重试';
            console.warn('[Orianna CloudSync] 同步至 Hub 失败:', err);
        } finally {
            this.status.isFlushing = false;
        }

        return { uploadedMatches, uploadedTimelines };
    }

    /**
     * Pushes locally cached match bundles (export v2 JSON) for the specified recent match count
     * to `orianna-hub`. Useful for backfilling existing local history right after connecting a PAT.
     */
    async pushRecentLocalMatches(maxMatches = 30): Promise<{ uploaded: number; squadEvents: number }> {
        if (!this.isActive()) {
            throw new Error('请先启用云端同步并填写有效的 Hub 地址与 PAT 令牌');
        }
        const rawJson = await dataProvider.exportJson();
        const parsed = JSON.parse(rawJson);
        const bundles: any[] = Array.isArray(parsed?.matches) ? parsed.matches.slice(0, maxMatches) : [];
        if (bundles.length === 0) {
            return { uploaded: 0, squadEvents: 0 };
        }

        const client = this.createClient();
        let uploaded = 0;
        let squadEvents = 0;

        for (let i = 0; i < bundles.length; i += 10) {
            const chunk = bundles.slice(i, i + 10);
            const res = await client.request<{ stats: { matchesProcessed: number }; squadEventsQueued: number }>(
                'POST',
                '/api/v1/ingest/sgp',
                { platformHint: '', bundles: chunk }
            );
            uploaded += res.stats.matchesProcessed;
            squadEvents += res.squadEventsQueued;
        }

        this.status.lastSyncAt = Date.now();
        this.status.lastError = null;
        return { uploaded, squadEvents };
    }
}

export const cloudSyncService = new CloudSyncService();
