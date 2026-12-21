import { invoke } from '@tauri-apps/api/core';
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

export class TauriLocalProvider implements DataProvider {
    public readonly mode = 'desktop-local' as const;
    public isReady = false;
    private _resolveReady!: () => void;
    public readonly ready: Promise<void>;

    constructor() {
        this.ready = new Promise<void>((resolve) => {
            this._resolveReady = resolve;
        });
    }

    async init(): Promise<void> {
        if (this.isReady) return;
        // Verify Rust SQLite core is initialized & responsive
        await invoke<DbStats>('db_get_stats');
        this.isReady = true;
        this._resolveReady();
    }

    async runPluginQuery(
        query: PluginDataQuery,
        players: PlayerContext[],
        globalFilters?: GlobalFilters
    ): Promise<PlayerDataset[]> {
        return invoke<PlayerDataset[]>('db_run_plugin_query', {
            query,
            players,
            globalFilters: normalizeGlobalFilters(globalFilters),
        });
    }

    async validatePlugin(config: PluginConfig): Promise<ValidationReport> {
        return invoke<ValidationReport>('db_validate_plugin', { config });
    }

    async queryMatches(filter: MatchListFilter): Promise<MatchListPage> {
        return invoke<MatchListPage>('db_query_matches', { filter });
    }

    async getMatchDetail(platformId: string, gameId: number): Promise<MatchFullDetail | null> {
        return invoke<MatchFullDetail | null>('db_get_match_detail', {
            platformId,
            gameId,
        });
    }

    async getMatchTimelineAnalysis(
        platformId: string,
        gameId: number,
        targetPuuid?: string
    ): Promise<TimelineAnalysisBundle | null> {
        return invoke<TimelineAnalysisBundle | null>('db_get_match_timeline_analysis', {
            platformId,
            gameId,
            targetPuuid: targetPuuid || null,
        });
    }

    async countMatches(puuid: string, filters?: PluginDataQuery['filters']): Promise<number> {
        return invoke<number>('db_count_matches', {
            puuid,
            filters: filters ?? null,
        });
    }

    async getSquadSynergy(
        puuid: string,
        limitGames = 100,
        minTogether = 2
    ): Promise<SquadSynergyRow[]> {
        return invoke<SquadSynergyRow[]>('db_get_squad_synergy', {
            puuid,
            limitGames,
            minTogether,
        });
    }

    async ingestSgpGames(
        games: SgpGameSummaryLol[],
        platformHint: string
    ): Promise<IngestStats> {
        return invoke<IngestStats>('db_ingest_sgp_games', {
            games,
            platformHint,
        });
    }

    async ingestSgpTimeline(
        platformId: string,
        gameId: number,
        timeline: SgpGameDetailsLol
    ): Promise<void> {
        await invoke('db_ingest_sgp_timeline', {
            platformId,
            gameId,
            timeline,
        });
    }

    async hasTimeline(platformId: string, gameId: number): Promise<boolean> {
        return invoke<boolean>('db_has_timeline', {
            platformId,
            gameId,
        });
    }

    async getDbStats(): Promise<DbStats> {
        return invoke<DbStats>('db_get_stats');
    }

    async vacuum(): Promise<void> {
        await invoke('db_vacuum');
    }

    async clearAll(): Promise<void> {
        await invoke('db_clear_all');
    }

    async exportJson(): Promise<string> {
        return invoke<string>('db_export_json');
    }

    async importJson(raw: string): Promise<IngestStats> {
        return invoke<IngestStats>('db_import_json', { raw });
    }
}
