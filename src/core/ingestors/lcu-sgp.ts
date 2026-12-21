import { lcuApi } from '../api/lcu';
import { rcApi } from '../api/rc';
import { sgpApi, type SgpServersConfig } from '../api/sgp';
import type { SgpGameDetailsLol, SgpGameSummaryLol } from '../api/sgp/types';
import builtinServersConfig from '../../assets/league-servers.json';
import type { IngestorContext, MatchIngestor } from './types';

const REMOTE_SERVERS_CACHE_KEY = 'orianna_remote_sgp_servers_v1';
const REMOTE_SERVERS_URL_KEY = 'orianna_remote_sgp_servers_url';
const LEGACY_REMOTE_SERVERS_URL = 'https://mchaut.top/orianna/api/v1/meta/servers';
const DEFAULT_REMOTE_SERVERS_URL = 'https://orianna.mchaut.top/api/v1/meta/servers';

export function resolveLocalSgpServerId(region: string, rsoPlatformId: string): string {
    const cleanRegion = (region || '').trim().toUpperCase();
    const cleanPlatform = (rsoPlatformId || '').trim().toUpperCase();
    if (cleanRegion === 'TENCENT' && cleanPlatform) {
        return `TENCENT_${cleanPlatform}`;
    }
    return cleanPlatform || cleanRegion;
}

export class LcuSgpIngestor implements MatchIngestor {
    public readonly id = 'lcu-sgp';
    private context: IngestorContext | null = null;
    private credentialsReady = false;
    private serversConfig: SgpServersConfig = builtinServersConfig as unknown as SgpServersConfig;

    constructor() {
        this.loadCachedServersConfig();
        sgpApi.setSgpServerConfig(this.serversConfig);
    }

    private loadCachedServersConfig() {
        try {
            const cached = localStorage.getItem(REMOTE_SERVERS_CACHE_KEY);
            if (!cached) return;
            const parsed = JSON.parse(cached) as SgpServersConfig;
            if (parsed && parsed.servers && Object.keys(parsed.servers).length > 0) {
                if ((parsed.lastUpdate || 0) >= (this.serversConfig.lastUpdate || 0)) {
                    this.serversConfig = parsed;
                }
            }
        } catch {
            // Fall back silently to bundled config
        }
    }

    getServersConfig(): SgpServersConfig {
        return this.serversConfig;
    }

    async refreshRemoteServersConfig(explicitUrl?: string): Promise<boolean> {
        let url = (explicitUrl || localStorage.getItem(REMOTE_SERVERS_URL_KEY) || '').trim();
        if (url.replace(/\/+$/, '').toLowerCase() === LEGACY_REMOTE_SERVERS_URL) {
            url = DEFAULT_REMOTE_SERVERS_URL;
            try {
                localStorage.setItem(REMOTE_SERVERS_URL_KEY, url);
            } catch {
                // Ignore storage errors
            }
        }
        if (!url.startsWith('https://')) return false;
        try {
            const res = await fetch(url);
            if (!res.ok) return false;
            const parsed = (await res.json()) as SgpServersConfig;
            if (!parsed || !parsed.servers || Object.keys(parsed.servers).length === 0) {
                return false;
            }
            this.serversConfig = parsed;
            sgpApi.setSgpServerConfig(parsed);
            localStorage.setItem(REMOTE_SERVERS_CACHE_KEY, JSON.stringify(parsed));
            return true;
        } catch (err) {
            console.warn('[Orianna Ingestor] 远程 SGP 路由表热更失败，继续使用本地配置:', err);
            return false;
        }
    }

    async connect(options?: { silent?: boolean }): Promise<IngestorContext> {
        const auth = await lcuApi.connect(options);
        const localServerId = resolveLocalSgpServerId(auth.region, auth.rso_platform_id);
        sgpApi.setLocalSgpServerId(localServerId);
        this.context = {
            localServerId,
            region: auth.region,
            rsoPlatformId: auth.rso_platform_id,
            auth,
        };
        return this.context;
    }

    disconnect(): void {
        this.context = null;
        this.credentialsReady = false;
        lcuApi.disconnect();
        sgpApi.setLocalSgpServerId(null);
        sgpApi.setEntitlementsToken(null);
        sgpApi.setLeagueSessionToken(null);
    }

    isConnected(): boolean {
        return this.context !== null && lcuApi.isConnected;
    }

    getContext(): IngestorContext | null {
        return this.context;
    }

    async refreshCredentials(): Promise<IngestorContext> {
        const ctx = await this.connect();
        const entitlementsToken = await lcuApi.getEntitlementsToken();
        if (!entitlementsToken) throw new Error('获取 Entitlements Token 失败');
        sgpApi.setEntitlementsToken(entitlementsToken);

        const sessionToken = await lcuApi.getLeagueSessionToken();
        if (!sessionToken) throw new Error('获取 League Session Token 失败');
        sgpApi.setLeagueSessionToken(sessionToken);

        this.credentialsReady = true;
        return ctx;
    }

    private async ensureReady(): Promise<IngestorContext> {
        if (!this.isConnected() || !this.credentialsReady || !this.context) {
            return this.refreshCredentials();
        }
        return this.context;
    }

    private isUnauthorizedError(error: any): boolean {
        const errStr = error instanceof Error
            ? error.message
            : typeof error === 'object'
                ? JSON.stringify(error)
                : String(error);
        return (
            error?.statusCode === 401 ||
            error?.status?.status_code === 401 ||
            error?.response?.status === 401 ||
            errStr.includes('401') ||
            errStr.includes('Unauthorized')
        );
    }

    async getCurrentSummoner() {
        return lcuApi.getCurrentSummoner();
    }

    async getSummonerByPuuid(puuid: string) {
        return lcuApi.getSummonerByPuuid(puuid);
    }

    async getFriends() {
        return lcuApi.getFriends();
    }

    async getGameflowPhase(): Promise<string> {
        return lcuApi.request<string>('GET', '/lol-gameflow/v1/gameflow-phase', undefined, {
            silent: true,
        });
    }

    async fetchMatchHistory(
        targetServerId: string | undefined,
        puuid: string,
        start: number,
        count: number
    ): Promise<{ serverId: string; games: SgpGameSummaryLol[] }> {
        const ctx = await this.ensureReady();
        const serverId = targetServerId || ctx.localServerId;

        try {
            const response = await sgpApi.getMatchHistory(serverId, puuid, start, count);
            const games = response.data?.games || (response as any).games || [];
            return { serverId, games };
        } catch (err) {
            if (this.isUnauthorizedError(err)) {
                const fresh = await this.refreshCredentials();
                const retryServerId = targetServerId || fresh.localServerId;
                const response = await sgpApi.getMatchHistory(retryServerId, puuid, start, count);
                const games = response.data?.games || (response as any).games || [];
                return { serverId: retryServerId, games };
            }
            throw err;
        }
    }

    async fetchMatchTimeline(
        targetServerId: string | undefined,
        gameId: number,
        options?: { allowLcuFallback?: boolean }
    ): Promise<{ serverId: string; timeline: SgpGameDetailsLol; source?: 'sgp' | 'lcu' }> {
        const ctx = await this.ensureReady();
        const serverId = targetServerId || ctx.localServerId;
        const allowLcuFallback = options?.allowLcuFallback !== false;
        const targetUpper = (targetServerId || '').trim().toUpperCase();
        const isLocalServer =
            !targetUpper ||
            targetUpper === ctx.localServerId.toUpperCase() ||
            (!!ctx.rsoPlatformId && targetUpper === ctx.rsoPlatformId.trim().toUpperCase());

        const hasTimelineFrames = (raw: any): boolean => {
            if (!raw || typeof raw !== 'object' || raw.errorCode) return false;
            const inner = raw.json && typeof raw.json === 'object' ? raw.json : raw;
            return Array.isArray(inner.frames) && inner.frames.length > 0;
        };

        let resolvedServerId = serverId;

        const tryLcuFallback = async (): Promise<{
            serverId: string;
            timeline: SgpGameDetailsLol;
            source: 'lcu';
        } | null> => {
            if (!allowLcuFallback || !isLocalServer || !lcuApi.isConnected) {
                return null;
            }
            try {
                const lcuRaw = await lcuApi.getGameTimeline(gameId);
                if (hasTimelineFrames(lcuRaw)) {
                    return {
                        serverId: resolvedServerId,
                        timeline: lcuRaw as unknown as SgpGameDetailsLol,
                        source: 'lcu',
                    };
                }
            } catch {
                // Best-effort LCU fallback; caller will receive the primary SGP error
            }
            return null;
        };

        let responseData: SgpGameDetailsLol | null = null;
        try {
            const response = await sgpApi.getGameDetails(serverId, gameId);
            responseData = response.data;
        } catch (err) {
            if (this.isUnauthorizedError(err)) {
                try {
                    const fresh = await this.refreshCredentials();
                    resolvedServerId = targetServerId || fresh.localServerId;
                    const response = await sgpApi.getGameDetails(resolvedServerId, gameId);
                    responseData = response.data;
                } catch (retryErr) {
                    const fallback = await tryLcuFallback();
                    if (fallback) return fallback;
                    throw retryErr;
                }
            } else {
                const fallback = await tryLcuFallback();
                if (fallback) return fallback;
                throw err;
            }
        }

        if (hasTimelineFrames(responseData)) {
            return { serverId: resolvedServerId, timeline: responseData!, source: 'sgp' };
        }
        const fallback = await tryLcuFallback();
        if (fallback) return fallback;
        throw new Error('时间线数据为空或暂未生成');
    }

    async lookupAccountAlias(gameName: string, tagLine?: string): Promise<any[]> {
        await this.ensureReady();
        return rcApi.getPlayerAccountAlias(gameName, tagLine);
    }

    async lookupAccountNameset(puuids: string[]): Promise<any> {
        await this.ensureReady();
        return rcApi.getPlayerAccountNameset(puuids);
    }

    async getCrossServerSummoner(targetServerId: string, puuid: string): Promise<any[]> {
        await this.ensureReady();
        try {
            const res = await sgpApi.getSummonerByPuuid(targetServerId, puuid);
            return res.data || [];
        } catch (err) {
            if (this.isUnauthorizedError(err)) {
                await this.refreshCredentials();
                const res = await sgpApi.getSummonerByPuuid(targetServerId, puuid);
                return res.data || [];
            }
            throw err;
        }
    }
}
