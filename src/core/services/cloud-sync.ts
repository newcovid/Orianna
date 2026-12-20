// src/core/services/cloud-sync.ts
// Desktop opt-in cloud sync backed directly by Rust SQLite (`hub_synced_at`) and pooled `HttpClients::strict`.
// SECURITY INVARIANT: Never sends LCU/SGP/entitlements/session tokens to the server — only match/timeline JSON
// authenticated strictly via a user-provisioned Scoped PAT.

import { reactive } from 'vue';
import { invoke } from '@tauri-apps/api/core';
import { HubApiClient, dataProvider } from '../providers';

export interface CloudSyncConfig {
    enabled: boolean;
    hubUrl: string;
    pat: string;
    autoSyncMatches: boolean;
    autoSyncTimelines: boolean;
}

export interface HubSyncDbStatus {
    unsyncedMatches: number;
    unsyncedTimelines: number;
    totalMatches: number;
    totalTimelines: number;
}

export interface HubConnectionTestResult {
    username: string;
    hubVersion: string;
    totalMatches: number;
}

export interface HubSyncFlushResult {
    uploadedMatches: number;
    uploadedTimelines: number;
    squadEventsQueued: number;
    remainingMatches: number;
    remainingTimelines: number;
}

export interface CloudSyncFlushOptions {
    maxMatches?: number;
    syncMatches?: boolean;
    syncTimelines?: boolean;
    throwOnError?: boolean;
}

export interface CloudSyncStatus {
    pendingMatches: number;
    pendingTimelines: number;
    unsyncedMatches: number;
    unsyncedTimelines: number;
    totalMatches: number;
    totalTimelines: number;
    lastSyncAt: number | null;
    lastError: string | null;
    isFlushing: boolean;
}

const CONFIG_KEY = 'orianna_hub_sync_config_v1';
const LEGACY_MATCH_QUEUE_KEY = 'orianna_hub_sync_queue_matches_v1';
const REMOTE_SERVERS_URL_KEY = 'orianna_remote_sgp_servers_url';
export const DEFAULT_HUB_URL = 'https://orianna.mchaut.top';
const LEGACY_HUB_URL = 'https://mchaut.top/orianna';
export const DEFAULT_REMOTE_SERVERS_URL = `${DEFAULT_HUB_URL}/api/v1/meta/servers`;
const LEGACY_REMOTE_SERVERS_URL = `${LEGACY_HUB_URL}/api/v1/meta/servers`;

function extractErrorMessage(err: unknown, fallback: string): string {
    if (typeof err === 'string' && err.trim()) return err;
    if (err instanceof Error && err.message) return err.message;
    if (err && typeof err === 'object' && 'message' in err) {
        const msg = String((err as { message: unknown }).message || '').trim();
        if (msg) return msg;
    }
    return fallback;
}

function loadConfig(): CloudSyncConfig {
    try {
        const raw = localStorage.getItem(CONFIG_KEY);
        if (raw) {
            const parsed = JSON.parse(raw);
            let hubUrl = String(parsed.hubUrl || DEFAULT_HUB_URL).trim().replace(/\/+$/, '');
            let migrated = false;
            if (hubUrl.toLowerCase() === LEGACY_HUB_URL) {
                hubUrl = DEFAULT_HUB_URL;
                migrated = true;
            }
            const cfg: CloudSyncConfig = {
                enabled: Boolean(parsed.enabled),
                hubUrl,
                pat: String(parsed.pat || '').trim(),
                autoSyncMatches: parsed.autoSyncMatches !== false,
                autoSyncTimelines: parsed.autoSyncTimelines !== false,
            };
            if (migrated) {
                try {
                    localStorage.setItem(CONFIG_KEY, JSON.stringify(cfg));
                } catch {
                    // Best-effort persistence of migrated URL
                }
            }
            return cfg;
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
    private flushTimer: ReturnType<typeof setTimeout> | null = null;

    /** Reactive status state directly bindable in Vue components (e.g. Settings.vue). */
    public readonly status: CloudSyncStatus = reactive<CloudSyncStatus>({
        pendingMatches: 0,
        pendingTimelines: 0,
        unsyncedMatches: 0,
        unsyncedTimelines: 0,
        totalMatches: 0,
        totalTimelines: 0,
        lastSyncAt: null,
        lastError: null,
        isFlushing: false,
    });

    async init(): Promise<void> {
        if (dataProvider.mode !== 'desktop-local') return;
        this.config = loadConfig();
        // Reclaim legacy localStorage queue bytes now that Rust SQLite tracks `hub_synced_at`.
        try {
            localStorage.removeItem(LEGACY_MATCH_QUEUE_KEY);
        } catch {
            // Ignore
        }
        this.syncRemoteServersPointer();
        await this.refreshStatus();
        if (
            this.isActive() &&
            ((this.config.autoSyncMatches && this.status.unsyncedMatches > 0) ||
                (this.config.autoSyncTimelines && this.status.unsyncedTimelines > 0))
        ) {
            this.scheduleAutoFlush(2500);
        }
    }

    getConfig(): CloudSyncConfig {
        return { ...this.config };
    }

    getStatus(): CloudSyncStatus {
        return { ...this.status };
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
        if (this.isActive() && (this.config.autoSyncMatches || this.config.autoSyncTimelines)) {
            this.scheduleAutoFlush(1200);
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
        try {
            if (this.config.enabled) {
                const targetUrl = this.config.hubUrl.startsWith('https://')
                    ? `${this.config.hubUrl}/api/v1/meta/servers`
                    : DEFAULT_REMOTE_SERVERS_URL;
                localStorage.setItem(REMOTE_SERVERS_URL_KEY, targetUrl);
                return;
            }
            // Upgrade any stale pointer left by previous subpath installs.
            const existing = localStorage.getItem(REMOTE_SERVERS_URL_KEY);
            if (existing && existing.trim().replace(/\/+$/, '').toLowerCase() === LEGACY_REMOTE_SERVERS_URL) {
                localStorage.setItem(REMOTE_SERVERS_URL_KEY, DEFAULT_REMOTE_SERVERS_URL);
            }
        } catch {
            // Ignore storage errors
        }
    }

    private applyDbCounts(counts: Partial<HubSyncDbStatus>): void {
        if (typeof counts.unsyncedMatches === 'number') {
            this.status.unsyncedMatches = counts.unsyncedMatches;
            this.status.pendingMatches = counts.unsyncedMatches;
        }
        if (typeof counts.unsyncedTimelines === 'number') {
            this.status.unsyncedTimelines = counts.unsyncedTimelines;
            this.status.pendingTimelines = counts.unsyncedTimelines;
        }
        if (typeof counts.totalMatches === 'number') {
            this.status.totalMatches = counts.totalMatches;
        }
        if (typeof counts.totalTimelines === 'number') {
            this.status.totalTimelines = counts.totalTimelines;
        }
    }

    async refreshStatus(): Promise<CloudSyncStatus> {
        if (dataProvider.mode !== 'desktop-local') {
            return this.getStatus();
        }
        try {
            const dbStatus = await invoke<HubSyncDbStatus>('hub_sync_status');
            this.applyDbCounts(dbStatus);
        } catch (err) {
            if (import.meta.env.DEV) {
                console.warn('[Orianna CloudSync] 读取 SQLite 同步状态失败:', err);
            }
        }
        return this.getStatus();
    }

    scheduleAutoFlush(delayMs = 1500): void {
        if (dataProvider.mode !== 'desktop-local') return;
        void this.refreshStatus();

        if (!this.isActive()) return;
        if (!this.config.autoSyncMatches && !this.config.autoSyncTimelines) return;

        if (this.flushTimer) clearTimeout(this.flushTimer);
        this.flushTimer = setTimeout(() => {
            this.flushTimer = null;
            void this.flushQueue();
        }, delayMs);
    }

    async testConnection(): Promise<HubConnectionTestResult> {
        if (!this.config.hubUrl.startsWith('http') || !this.config.pat) {
            throw new Error('请先填写有效的 Hub 地址与 PAT 令牌');
        }
        if (dataProvider.mode === 'desktop-local') {
            return invoke<HubConnectionTestResult>('hub_test_connection', {
                hubUrl: this.config.hubUrl,
                pat: this.config.pat,
            });
        }
        const client = this.createClient();
        const health = await client.health();
        const me = await client.getMe();
        return {
            username: me.user.username,
            hubVersion: health.version,
            totalMatches: health.stats.totalMatches,
        };
    }

    async flushQueue(options?: CloudSyncFlushOptions): Promise<HubSyncFlushResult> {
        const emptyResult: HubSyncFlushResult = {
            uploadedMatches: 0,
            uploadedTimelines: 0,
            squadEventsQueued: 0,
            remainingMatches: this.status.unsyncedMatches,
            remainingTimelines: this.status.unsyncedTimelines,
        };

        if (!this.isActive()) {
            if (options?.throwOnError) {
                throw new Error('请先启用云端同步并填写有效的 Hub 地址与 PAT 令牌');
            }
            return emptyResult;
        }
        if (this.status.isFlushing) {
            return emptyResult;
        }

        const syncMatches = options?.syncMatches ?? this.config.autoSyncMatches;
        const syncTimelines = options?.syncTimelines ?? this.config.autoSyncTimelines;
        if (!syncMatches && !syncTimelines) {
            return emptyResult;
        }

        this.status.isFlushing = true;
        this.status.lastError = null;

        let result: HubSyncFlushResult = emptyResult;
        try {
            result = await invoke<HubSyncFlushResult>('hub_sync_flush', {
                hubUrl: this.config.hubUrl,
                pat: this.config.pat,
                maxMatches: options?.maxMatches ?? 100,
                syncMatches,
                syncTimelines,
            });

            this.applyDbCounts({
                unsyncedMatches: result.remainingMatches,
                unsyncedTimelines: result.remainingTimelines,
            });

            if (result.uploadedMatches > 0 || result.uploadedTimelines > 0) {
                this.status.lastSyncAt = Date.now();
            }

            // Drain remaining backlog gradually on auto-flush when progress was made.
            const madeProgress = result.uploadedMatches > 0 || result.uploadedTimelines > 0;
            const hasMoreWork =
                (syncMatches && result.remainingMatches > 0) ||
                (syncTimelines && result.remainingTimelines > 0);
            if (!options?.maxMatches && madeProgress && hasMoreWork) {
                this.scheduleAutoFlush(3000);
            }
        } catch (err) {
            const msg = extractErrorMessage(err, '云端同步失败，稍后将自动重试');
            this.status.lastError = msg;
            console.warn('[Orianna CloudSync] Rust SQLite 同步至 Hub 失败:', err);
            if (options?.throwOnError) {
                throw new Error(msg);
            }
        } finally {
            this.status.isFlushing = false;
            void this.refreshStatus();
        }

        return result;
    }

    /**
     * Pushes unsynced local matches & timelines directly from Rust SQLite (`hub_synced_at IS NULL`)
     * to `orianna-hub`, replacing legacy full-DB JSON export backfills.
     */
    async pushRecentLocalMatches(maxMatches = 100): Promise<{
        uploaded: number;
        uploadedTimelines: number;
        squadEvents: number;
        remainingMatches: number;
        remainingTimelines: number;
    }> {
        const res = await this.flushQueue({
            maxMatches,
            syncMatches: true,
            syncTimelines: true,
            throwOnError: true,
        });
        return {
            uploaded: res.uploadedMatches,
            uploadedTimelines: res.uploadedTimelines,
            squadEvents: res.squadEventsQueued,
            remainingMatches: res.remainingMatches,
            remainingTimelines: res.remainingTimelines,
        };
    }
}

export const cloudSyncService = new CloudSyncService();
