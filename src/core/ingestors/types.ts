import type { LcuAuth } from '../api/lcu';
import type { SgpServersConfig } from '../api/sgp';
import type { SgpGameDetailsLol, SgpGameSummaryLol } from '../api/sgp/types';

export interface IngestorContext {
    localServerId: string;
    region: string;
    rsoPlatformId: string;
    auth: LcuAuth;
}

/**
 * Pluggable MatchIngestor contract.
 * Isolates current `LcuSgpIngestor` from storage, UI, and cloud sync so future adapters
 * (`LiveClientIngestor`, `RiotApiIngestor`, and 2027 `NewDawnIngestor`) slot in cleanly.
 */
export interface MatchIngestor {
    readonly id: string;
    connect(options?: { silent?: boolean }): Promise<IngestorContext>;
    disconnect(): void;
    isConnected(): boolean;
    getContext(): IngestorContext | null;
    refreshCredentials(): Promise<IngestorContext>;

    getCurrentSummoner(): Promise<any>;
    getSummonerByPuuid(puuid: string): Promise<any>;
    getFriends(): Promise<any[]>;
    getGameflowPhase(): Promise<string>;

    fetchMatchHistory(
        targetServerId: string | undefined,
        puuid: string,
        start: number,
        count: number
    ): Promise<{ serverId: string; games: SgpGameSummaryLol[] }>;

    fetchMatchTimeline(
        targetServerId: string | undefined,
        gameId: number,
        options?: { allowLcuFallback?: boolean }
    ): Promise<{ serverId: string; timeline: SgpGameDetailsLol; source?: 'sgp' | 'lcu' }>;

    lookupAccountAlias(gameName: string, tagLine?: string): Promise<any[]>;
    lookupAccountNameset(puuids: string[]): Promise<any>;
    getCrossServerSummoner(targetServerId: string, puuid: string): Promise<any[]>;
    getServersConfig(): SgpServersConfig;
    refreshRemoteServersConfig(url?: string): Promise<boolean>;
}
