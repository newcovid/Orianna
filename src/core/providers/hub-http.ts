// src/core/providers/hub-http.ts
// Unified HTTP client & DataProvider backed by `orianna-hub` (`/api/v1/*`).
// Used both in Web Portal mode (cookie sessions, same-origin) and by Desktop Cloud Sync (Bearer PAT).

import type {
    GlobalFilters,
    PlayerContext,
    PluginConfig,
    PluginDataQuery,
} from '../plugins/types';
import type { SgpGameDetailsLol, SgpGameSummaryLol } from '../api/sgp/types';
import type {
    DataProvider,
    DbStats,
    IngestStats,
    MatchFullDetail,
    MatchListFilter,
    MatchListPage,
    PlayerDataset,
    SquadSynergyRow,
    TimelineAnalysisBundle,
    ValidationReport,
} from './types';

export interface HubUserSummary {
    id: string;
    username: string;
    role: string;
    createdAt: number;
}

export interface HubAuthStatus {
    registrationMode: 'invite' | 'open' | 'closed';
    authenticated: boolean;
    user: HubUserSummary | null;
    publicBaseUrl: string;
}

export interface HubPatSummary {
    id: string;
    name: string;
    prefix: string;
    scopes: string[];
    createdAt: number;
    lastUsedAt: number | null;
    revokedAt: number | null;
}

export interface HubPlayerBinding {
    id: string;
    userId: string | null;
    qqOpenid: string | null;
    qqGroupId: string | null;
    puuid: string;
    platformId: string;
    gameName: string;
    tagLine: string;
    profileIconId: number;
    shareToGroup: boolean;
    verifyMethod: string;
    updatedAt: number;
}

export interface HubMeResponse {
    user: HubUserSummary;
    pats: HubPatSummary[];
    bindings: HubPlayerBinding[];
}

export interface HubPlayerRow {
    puuid: string;
    platformId: string;
    gameName: string;
    tagLine: string;
    profileIconId: number;
    summonerLevel: number;
    lastSeenAt: number;
}

export interface HubCloudPlugin {
    id: string;
    ownerUserId: string;
    pluginId: string;
    name: string;
    description: string;
    config: PluginConfig;
    isPublic: boolean;
    updatedAt: number;
}

export interface HubShareRecord {
    token: string;
    kind: string;
    title: string;
    payload: any;
    createdBy: string;
    createdAt: number;
    expiresAt: number | null;
}

export interface HubClientOptions {
    baseUrl?: string;
    pat?: string;
    useCookies?: boolean;
}

function normalizeGlobalFilters(gf?: GlobalFilters): GlobalFilters | null {
    if (!gf) return null;
    const hasQueue = Array.isArray(gf.queueId) && gf.queueId.length > 0;
    const hasPos = Array.isArray(gf.position) && gf.position.length > 0;
    const hasChamp = Array.isArray(gf.championId) && gf.championId.length > 0;
    if (!hasQueue && !hasPos && !hasChamp) return null;
    return {
        queueId: hasQueue ? gf.queueId : undefined,
        position: hasPos ? gf.position : undefined,
        championId: hasChamp ? gf.championId : undefined,
    };
}

export class HubApiError extends Error {
    public readonly status: number;
    constructor(status: number, message: string) {
        super(message);
        this.name = 'HubApiError';
        this.status = status;
    }
}

export class HubApiClient {
    private baseUrl: string;
    private pat: string;
    private useCookies: boolean;

    constructor(opts: HubClientOptions = {}) {
        const defaultBase =
            opts.baseUrl !== undefined
                ? opts.baseUrl
                : (import.meta.env.BASE_URL || '/').replace(/\/+$/, '');
        this.baseUrl = defaultBase.replace(/\/+$/, '');
        this.pat = opts.pat || '';
        this.useCookies = opts.useCookies ?? !this.pat;
    }

    setConfig(opts: HubClientOptions): void {
        if (opts.baseUrl !== undefined) this.baseUrl = opts.baseUrl.replace(/\/+$/, '');
        if (opts.pat !== undefined) this.pat = opts.pat;
        if (opts.useCookies !== undefined) this.useCookies = opts.useCookies;
    }

    private buildUrl(path: string): string {
        const cleanPath = path.startsWith('/') ? path : `/${path}`;
        return `${this.baseUrl}${cleanPath}`;
    }

    async request<T>(method: string, path: string, body?: unknown, skipAuth = false): Promise<T> {
        const headers: Record<string, string> = {};
        if (body !== undefined) {
            headers['Content-Type'] = 'application/json';
        }
        if (!skipAuth && this.pat) {
            headers['Authorization'] = `Bearer ${this.pat}`;
        }

        const res = await fetch(this.buildUrl(path), {
            method,
            headers,
            credentials: this.useCookies ? 'include' : 'omit',
            body: body !== undefined ? JSON.stringify(body) : undefined,
        });

        const text = await res.text();
        let parsed: any = null;
        if (text) {
            try {
                parsed = JSON.parse(text);
            } catch {
                parsed = text;
            }
        }

        if (!res.ok) {
            const msg =
                (parsed && typeof parsed === 'object' && (parsed.error || parsed.message)) ||
                `HTTP ${res.status}`;
            throw new HubApiError(res.status, String(msg));
        }

        return parsed as T;
    }

    health() {
        return this.request<{ ok: boolean; version: string; stats: DbStats }>(
            'GET',
            '/api/v1/health',
            undefined,
            true
        );
    }

    getAuthStatus() {
        return this.request<HubAuthStatus>('GET', '/api/v1/auth/status');
    }

    register(username: string, password: string, inviteCode?: string) {
        return this.request<{ user: HubUserSummary }>('POST', '/api/v1/auth/register', {
            username,
            password,
            inviteCode: inviteCode?.trim() || null,
        });
    }

    login(username: string, password: string) {
        return this.request<{ user: HubUserSummary }>('POST', '/api/v1/auth/login', {
            username,
            password,
        });
    }

    logout() {
        return this.request<{ ok: boolean }>('POST', '/api/v1/auth/logout');
    }

    getMe() {
        return this.request<HubMeResponse>('GET', '/api/v1/me');
    }

    createPat(name: string, scopes: string[]) {
        return this.request<{ token: string; pat: HubPatSummary }>('POST', '/api/v1/me/pats', {
            name,
            scopes,
        });
    }

    revokePat(id: string) {
        return this.request<{ revoked: boolean }>(
            'DELETE',
            `/api/v1/me/pats/${encodeURIComponent(id)}`
        );
    }

    upsertBinding(payload: {
        puuid: string;
        platformId?: string;
        gameName?: string;
        tagLine?: string;
        profileIconId?: number;
        qqOpenid?: string | null;
        qqGroupId?: string | null;
        shareToGroup?: boolean;
    }) {
        return this.request<{ binding: HubPlayerBinding }>('POST', '/api/v1/me/bindings', payload);
    }

    deleteBinding(id: string) {
        return this.request<{ deleted: boolean }>(
            'DELETE',
            `/api/v1/me/bindings/${encodeURIComponent(id)}`
        );
    }

    listPlayers() {
        return this.request<HubPlayerRow[]>('GET', '/api/v1/players');
    }

    listCloudPlugins() {
        return this.request<HubCloudPlugin[]>('GET', '/api/v1/plugins');
    }

    saveCloudPlugin(config: PluginConfig, isPublic = false) {
        return this.request<{ plugin: HubCloudPlugin }>('POST', '/api/v1/plugins', {
            config,
            isPublic,
        });
    }

    deleteCloudPlugin(pluginId: string) {
        return this.request<{ deleted: boolean }>(
            'DELETE',
            `/api/v1/plugins/${encodeURIComponent(pluginId)}`
        );
    }

    createShare(kind: string, title: string, payload: unknown, ttlHours?: number) {
        return this.request<{ share: HubShareRecord; url: string }>('POST', '/api/v1/shares', {
            kind,
            title,
            payload,
            ttlHours: ttlHours ?? 72,
        });
    }

    getPublicShare(token: string) {
        return this.request<HubShareRecord>(
            'GET',
            `/api/v1/shares/${encodeURIComponent(token)}`,
            undefined,
            true
        );
    }

    ingestSgpGames(games: SgpGameSummaryLol[], platformHint: string) {
        return this.request<{ stats: IngestStats; squadEventsQueued: number }>(
            'POST',
            '/api/v1/ingest/sgp',
            { platformHint, games }
        );
    }

    ingestSgpTimeline(platformId: string, gameId: number, timeline: SgpGameDetailsLol) {
        return this.request<{ ok: boolean }>('POST', '/api/v1/ingest/timeline', {
            platformId,
            gameId,
            timeline,
        });
    }

    ingestLivePresence(payload: {
        puuid: string;
        platformId?: string;
        gameName?: string;
        championId?: number;
        championName?: string;
        gameMode?: string;
        queueId?: number;
        kills?: number;
        deaths?: number;
        assists?: number;
        gameTimeSec?: number;
        state?: string;
        ttlSeconds?: number;
    }) {
        return this.request<{ ok: boolean }>('POST', '/api/v1/ingest/live', payload);
    }
}

export class HubHttpProvider implements DataProvider {
    public readonly mode = 'hub-http' as const;
    public readonly client: HubApiClient;
    public isReady = false;
    public lastAuthStatus: HubAuthStatus | null = null;
    private _resolveReady!: () => void;
    public readonly ready: Promise<void>;

    constructor(opts: HubClientOptions = {}) {
        this.client = new HubApiClient({ ...opts, useCookies: opts.useCookies ?? true });
        this.ready = new Promise<void>((resolve) => {
            this._resolveReady = resolve;
        });
    }

    async init(): Promise<void> {
        if (this.isReady) return;
        try {
            this.lastAuthStatus = await this.client.getAuthStatus();
        } catch (err) {
            console.warn('[Orianna Hub] 初始状态探测失败:', err);
        } finally {
            this.isReady = true;
            this._resolveReady();
        }
    }

    async refreshAuthStatus(): Promise<HubAuthStatus> {
        const status = await this.client.getAuthStatus();
        this.lastAuthStatus = status;
        return status;
    }

    async runPluginQuery(
        query: PluginDataQuery,
        players: PlayerContext[],
        globalFilters?: GlobalFilters
    ): Promise<PlayerDataset[]> {
        return this.client.request<PlayerDataset[]>('POST', '/api/v1/query/plugin', {
            query,
            players,
            globalFilters: normalizeGlobalFilters(globalFilters),
        });
    }

    async validatePlugin(config: PluginConfig): Promise<ValidationReport> {
        return this.client.request<ValidationReport>('POST', '/api/v1/plugins/validate', config);
    }

    async queryMatches(filter: MatchListFilter): Promise<MatchListPage> {
        const params = new URLSearchParams();
        params.set('puuid', filter.puuid);
        params.set('page', String(filter.page || 1));
        params.set('pageSize', String(filter.pageSize || 20));
        if (filter.queueId) params.set('queueId', String(filter.queueId));
        if (filter.position) params.set('position', filter.position);
        if (filter.championId) params.set('championId', String(filter.championId));
        return this.client.request<MatchListPage>('GET', `/api/v1/matches?${params.toString()}`);
    }

    async getMatchDetail(platformId: string, gameId: number): Promise<MatchFullDetail | null> {
        return this.client.request<MatchFullDetail | null>(
            'GET',
            `/api/v1/matches/${encodeURIComponent(platformId)}/${gameId}`
        );
    }

    async getMatchTimelineAnalysis(
        platformId: string,
        gameId: number,
        targetPuuid?: string
    ): Promise<TimelineAnalysisBundle | null> {
        const qs = targetPuuid ? `?puuid=${encodeURIComponent(targetPuuid)}` : '';
        return this.client.request<TimelineAnalysisBundle | null>(
            'GET',
            `/api/v1/matches/${encodeURIComponent(platformId)}/${gameId}/timeline/analysis${qs}`
        );
    }

    async countMatches(puuid: string, filters?: PluginDataQuery['filters']): Promise<number> {
        const res = await this.client.request<{ count: number }>('POST', '/api/v1/matches/count', {
            puuid,
            filters: filters ?? null,
        });
        return res.count ?? 0;
    }

    async getSquadSynergy(
        puuid: string,
        limitGames = 100,
        minTogether = 2
    ): Promise<SquadSynergyRow[]> {
        return this.client.request<SquadSynergyRow[]>(
            'GET',
            `/api/v1/synergy/${encodeURIComponent(puuid)}?limitGames=${limitGames}&minTogether=${minTogether}`
        );
    }

    async ingestSgpGames(
        games: SgpGameSummaryLol[],
        platformHint: string
    ): Promise<IngestStats> {
        const res = await this.client.ingestSgpGames(games, platformHint);
        return res.stats;
    }

    async ingestSgpTimeline(
        platformId: string,
        gameId: number,
        timeline: SgpGameDetailsLol
    ): Promise<void> {
        await this.client.ingestSgpTimeline(platformId, gameId, timeline);
    }

    async hasTimeline(platformId: string, gameId: number): Promise<boolean> {
        const res = await this.client.request<{ exists: boolean }>(
            'GET',
            `/api/v1/matches/${encodeURIComponent(platformId)}/${gameId}/timeline`
        );
        return Boolean(res.exists);
    }

    async getDbStats(): Promise<DbStats> {
        return this.client.request<DbStats>('GET', '/api/v1/stats');
    }

    async vacuum(): Promise<void> {
        // Server-side SQLite WAL is managed automatically by `orianna-hub`.
    }

    async clearAll(): Promise<void> {
        throw new Error('Web Portal 模式下不支持清空云端数据库');
    }

    async exportJson(): Promise<string> {
        throw new Error('云端备份请使用桌面客户端或服务器命令行导出');
    }

    async importJson(_raw: string): Promise<IngestStats> {
        throw new Error('Web Portal 模式请使用桌面客户端同步上传战绩');
    }
}
