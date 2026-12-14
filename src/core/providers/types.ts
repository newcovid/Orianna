import type {
    GlobalFilters,
    PlayerContext,
    PluginConfig,
    PluginDataQuery,
} from '../plugins/types';
import type { SgpGameDetailsLol, SgpGameSummaryLol } from '../api/sgp/types';

export interface PlayerDataset {
    player: PlayerContext;
    rows: Record<string, any>[];
}

export interface ValidationReport {
    valid: boolean;
    errors: string[];
    compiledSqlPreview?: string | null;
}

export interface MatchListFilter {
    puuid: string;
    queueId?: number;
    position?: string;
    championId?: number;
    page: number;
    pageSize: number;
}

export interface MatchListPage {
    total: number;
    page: number;
    pageSize: number;
    items: Record<string, any>[];
}

export interface TeamObjective {
    first: boolean;
    kills: number;
}

export interface TeamBan {
    champion_id: number;
    pick_turn: number;
}

export interface TeamRecord {
    team_id: number;
    win: boolean;
    bans: TeamBan[];
    baron: TeamObjective;
    champion: TeamObjective;
    dragon: TeamObjective;
    horde: TeamObjective;
    inhibitor: TeamObjective;
    rift_herald: TeamObjective;
    tower: TeamObjective;
}

export interface MatchRecord {
    platform_id: string;
    game_id: number;
    game_creation: number;
    game_duration: number;
    game_mode: string;
    game_type: string;
    game_version: string;
    queue_id: number;
    map_id: number;
    season_id: number;
    end_of_game_result: string;
    ingest_source: string;
    teams: TeamRecord[];
}

export interface TimelineParticipantPoint {
    participant_id: number;
    puuid: string;
    total_gold: number;
    xp: number;
    level: number;
    cs: number;
    damage_to_champs: number;
}

export interface TimelineFrameSummary {
    minute: number;
    timestamp_ms: number;
    blue_gold: number;
    red_gold: number;
    gold_diff_blue: number;
    participants: TimelineParticipantPoint[];
}

export interface TimelineKeyEvent {
    timestamp_ms: number;
    event_type: string;
    killer_id?: number | null;
    victim_id?: number | null;
    assisting_ids: number[];
    team_id?: number | null;
    monster_type?: string | null;
    monster_sub_type?: string | null;
    building_type?: string | null;
    tower_type?: string | null;
    lane_type?: string | null;
    x?: number | null;
    y?: number | null;
}

export interface TimelineSummary {
    frame_interval: number;
    frames: TimelineFrameSummary[];
    key_events: TimelineKeyEvent[];
}

export interface MatchFullDetail {
    match_info: MatchRecord;
    participants: Record<string, any>[];
    timeline: TimelineSummary | null;
}

export interface IngestStats {
    matchesProcessed: number;
    matchesInserted: number;
    participantsUpserted: number;
}

export interface SquadSynergyRow {
    teammatePuuid: string;
    gameName: string;
    tagLine: string;
    profileIconId: number;
    gamesTogether: number;
    winsTogether: number;
    winRate: number;
    avgKdaSelf: number;
    avgKdaTeammate: number;
}

export interface DbStats {
    sizeBytes: number;
    totalMatches: number;
    totalParticipants: number;
    totalTimelines: number;
    totalPlayers: number;
}

/**
 * Unified data provider abstraction implemented by:
 * - `TauriLocalProvider` (M1: Desktop SQLite via Rust `orianna-core`)
 * - `HubHttpProvider` (M2: Remote `orianna-hub` HTTP API for Web Portal & `/s/*` shares)
 */
export interface DataProvider {
    readonly mode: 'desktop-local' | 'hub-http';
    readonly ready: Promise<void>;
    isReady: boolean;

    init(): Promise<void>;
    runPluginQuery(
        query: PluginDataQuery,
        players: PlayerContext[],
        globalFilters?: GlobalFilters
    ): Promise<PlayerDataset[]>;
    validatePlugin(config: PluginConfig): Promise<ValidationReport>;
    queryMatches(filter: MatchListFilter): Promise<MatchListPage>;
    getMatchDetail(platformId: string, gameId: number): Promise<MatchFullDetail | null>;
    countMatches(puuid: string, filters?: PluginDataQuery['filters']): Promise<number>;
    getSquadSynergy(puuid: string, limitGames?: number, minTogether?: number): Promise<SquadSynergyRow[]>;
    ingestSgpGames(games: SgpGameSummaryLol[], platformHint: string): Promise<IngestStats>;
    ingestSgpTimeline(platformId: string, gameId: number, timeline: SgpGameDetailsLol): Promise<void>;
    hasTimeline(platformId: string, gameId: number): Promise<boolean>;
    getDbStats(): Promise<DbStats>;
    vacuum(): Promise<void>;
    clearAll(): Promise<void>;
    exportJson(): Promise<string>;
    importJson(raw: string): Promise<IngestStats>;
}
