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
    current_gold?: number;
    xp: number;
    level: number;
    cs: number;
    lane_cs?: number;
    jungle_cs?: number;
    damage_to_champs: number;
    damage_taken?: number;
    x?: number | null;
    y?: number | null;
}

export interface TimelineFrameSummary {
    minute: number;
    timestamp_ms: number;
    blue_gold: number;
    red_gold: number;
    gold_diff_blue: number;
    participants: TimelineParticipantPoint[];
}

export interface TimelineDamageSource {
    participant_id?: number | null;
    source_name?: string;
    source_type?: string;
    total_damage: number;
    physical_damage: number;
    magic_damage: number;
    true_damage: number;
    top_spell?: string;
    spell_slot?: number | null;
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
    kill_type?: string | null;
    multi_kill_length?: number | null;
    bounty?: number | null;
    shutdown_bounty?: number | null;
    damage_sources?: TimelineDamageSource[];
}

export interface TimelineItemEvent {
    timestamp_ms: number;
    participant_id: number;
    item_id: number;
    category?: string;
}

export interface TimelineWardEvent {
    timestamp_ms: number;
    event_type: string;
    participant_id: number;
    ward_type?: string;
    x?: number | null;
    y?: number | null;
}

export interface TimelineLevelEvent {
    timestamp_ms: number;
    participant_id: number;
    level: number;
}

export interface TimelineSummary {
    schema_version?: number;
    frame_interval: number;
    frames: TimelineFrameSummary[];
    key_events: TimelineKeyEvent[];
    item_events?: TimelineItemEvent[];
    ward_events?: TimelineWardEvent[];
    level_events?: TimelineLevelEvent[];
}

export interface CompactPlayerRef {
    pid: number;
    team: number;
    name: string;
    championId: number;
    championName: string;
    position?: string;
}

export interface CompactDamageSource {
    pid?: number | null;
    sourceName: string;
    championId?: number | null;
    championName?: string;
    sourceType: string;
    totalDamage: number;
    physical: number;
    magic: number;
    trueDamage: number;
    topSpell?: string;
    spellSlot?: number | null;
}

export interface FirstBloodSlice {
    timestampMs: number;
    mmSs: string;
    killer?: CompactPlayerRef | null;
    victim?: CompactPlayerRef | null;
    assistsCount: number;
    zone?: string;
    solo: boolean;
    bounty?: number | null;
}

export interface FirstDeathDetail {
    timestampMs: number;
    mmSs: string;
    victim: CompactPlayerRef;
    killer?: CompactPlayerRef | null;
    assistsCount: number;
    zone?: string;
    bounty?: number | null;
    shutdownBounty?: number | null;
    topDamageSources?: CompactDamageSource[];
}

export interface TurningPoint {
    rank: number;
    startMinute: number;
    endMinute: number;
    startMmSs: string;
    endMmSs: string;
    goldDiffBefore: number;
    goldDiffAfter: number;
    goldSwingBlue: number;
    beneficiaryTeam: number;
    killsBlue: number;
    killsRed: number;
    objectives?: string[];
    buildings?: string[];
    shutdowns?: Array<{
        mmSs: string;
        killerName: string;
        victimName: string;
        shutdownBounty: number;
    }>;
    firstDeath?: FirstDeathDetail | null;
    summary: string;
}

export interface LaningCheckpointDiff {
    minute: number;
    blueGold: number;
    redGold: number;
    goldDiff: number;
    blueXp: number;
    redXp: number;
    xpDiff: number;
    blueCs: number;
    redCs: number;
    csDiff: number;
    blueLaneCs: number;
    blueJungleCs: number;
    redLaneCs: number;
    redJungleCs: number;
    blueLevel: number;
    redLevel: number;
    blueDamage: number;
    redDamage: number;
}

export interface LaneMatchupSlice {
    position: string;
    blue: CompactPlayerRef;
    red: CompactPlayerRef;
    snapshots: LaningCheckpointDiff[];
    blueKillsEarly: number;
    blueDeathsEarly: number;
    redKillsEarly: number;
    redDeathsEarly: number;
    blueLv6MmSs?: string | null;
    redLv6MmSs?: string | null;
    verdict: string;
}

export interface ObjectiveFightCluster {
    fightIndex: number;
    timestampMs: number;
    mmSs: string;
    windowStartMmSs: string;
    windowEndMmSs: string;
    objectiveType: string;
    objectiveLabel: string;
    objectiveCount: number;
    securedByTeam: number;
    securedByPlayer?: CompactPlayerRef | null;
    splitNote?: string;
    zone?: string;
    contested: boolean;
    killsBlue: number;
    killsRed: number;
    goldSwingBlue: number;
    blueCompletedItems: number;
    redCompletedItems: number;
    preFightVision: {
        blueWardsPlaced: number;
        blueControlWards: number;
        blueWardsKilled: number;
        redWardsPlaced: number;
        redControlWards: number;
        redWardsKilled: number;
    };
    preFightUnspentGold?: Array<{
        pid: number;
        team: number;
        name: string;
        championId: number;
        championName: string;
        currentGold: number;
    }>;
    preFightItemSpikes?: Array<{
        mmSs: string;
        pid: number;
        team: number;
        name: string;
        championId: number;
        championName: string;
        itemId: number;
        category: string;
    }>;
    firstDeath?: FirstDeathDetail | null;
    multiKills?: string[];
    killSequence?: Array<{
        mmSs: string;
        killerPid?: number | null;
        killerName: string;
        killerChampionId?: number | null;
        victimPid: number;
        victimName: string;
        victimChampionId: number;
        victimTeam: number;
    }>;
    postFightStructures?: Array<{
        mmSs: string;
        team: number;
        label: string;
        laneType?: string;
    }>;
    summary: string;
}

export interface TimelineAnalysisBundle {
    overview: {
        schemaVersion: number;
        hasRichEvents: boolean;
        durationSec: number;
        durationMmSs: string;
        totalFrames: number;
        maxBlueLead: { minute: number; mmSs: string; goldDiffBlue: number };
        maxRedLead: { minute: number; mmSs: string; goldDiffBlue: number };
        finalGoldDiffBlue: number;
        firstBlood?: FirstBloodSlice | null;
        laningHeadline?: string;
        turningPointsBrief: Array<{
            rank: number;
            startMmSs: string;
            endMmSs: string;
            goldSwingBlue: number;
            beneficiaryTeam: number;
            summary: string;
        }>;
        objectiveFightIndex: Array<{
            fightIndex: number;
            mmSs: string;
            objectiveType: string;
            objectiveLabel: string;
            securedByTeam: number;
            killsBlue: number;
            killsRed: number;
            goldSwingBlue: number;
            contested: boolean;
        }>;
        majorTeamfightsCount: number;
    };
    laning: {
        schemaVersion: number;
        hasRichEvents: boolean;
        isSummonersRift: boolean;
        checkpoints: number[];
        teamGoldDiffAt14?: number | null;
        firstBlood?: FirstBloodSlice | null;
        soloKillsEarly?: Array<{
            timestampMs: number;
            mmSs: string;
            killer: CompactPlayerRef;
            victim: CompactPlayerRef;
            zone?: string;
        }>;
        turretPlates: {
            blueTotal: number;
            redTotal: number;
            blueByLane: Record<string, number>;
            redByLane: Record<string, number>;
        };
        laneMatchups?: LaneMatchupSlice[];
    };
    objectives: {
        schemaVersion: number;
        hasRichEvents: boolean;
        totalFights: number;
        contestedFights: number;
        fights: ObjectiveFightCluster[];
        majorTeamfights?: Array<{
            startMmSs: string;
            endMmSs: string;
            timestampMs: number;
            zone?: string;
            killsBlue: number;
            killsRed: number;
            goldSwingBlue: number;
            firstDeath?: FirstDeathDetail | null;
            postFightStructures?: Array<{ mmSs: string; team: number; label: string }>;
        }>;
    };
    turningPoints: {
        schemaVersion: number;
        hasRichEvents: boolean;
        durationMmSs: string;
        turningPoints: TurningPoint[];
    };
    playerPacing?: {
        schemaVersion: number;
        hasRichEvents: boolean;
        player: CompactPlayerRef;
        opponent?: CompactPlayerRef | null;
        itemTimings: Array<{
            timestampMs: number;
            mmSs: string;
            itemId: number;
            category: string;
            deltaFromPrevSec?: number | null;
        }>;
        firstCoreItemMmSs?: string | null;
        controlWardsBought: number;
        levelMilestones: Array<{
            level: number;
            timestampMs: number;
            mmSs: string;
            opponentMmSs?: string | null;
            diffVsOpponentSec?: number | null;
        }>;
        visionByPhase: Array<{
            phase: string;
            wardsPlaced: number;
            controlWardsPlaced: number;
            wardsKilled: number;
        }>;
        preObjectiveVisionActions: number;
        totalVisionScore: number;
        economyCheckpoints: Array<{
            minute: number;
            totalGold: number;
            currentGold: number;
            cs: number;
            laneCs: number;
            jungleCs: number;
            csPerMin: number;
            level: number;
            damageToChamps: number;
            damageTaken: number;
            goldDiffVsOpponent?: number | null;
            csDiffVsOpponent?: number | null;
            xpDiffVsOpponent?: number | null;
        }>;
        unspentGoldAlerts?: Array<{ minute: number; mmSs: string; currentGold: number }>;
        deathsBreakdown: Array<{
            index: number;
            timestampMs: number;
            mmSs: string;
            zone?: string;
            killer?: CompactPlayerRef | null;
            assistsCount: number;
            soloDeath: boolean;
            unspentGoldAtDeath?: number | null;
            nearObjective?: string | null;
            topDamageSources?: CompactDamageSource[];
        }>;
        keyPlays?: Array<{ mmSs: string; kind: string; detail: string }>;
    } | null;
}

export interface MatchFullDetail {
    match_info: MatchRecord;
    participants: Record<string, any>[];
    timeline: TimelineSummary | null;
    timelineAnalysis?: TimelineAnalysisBundle | null;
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
    getMatchTimelineAnalysis(
        platformId: string,
        gameId: number,
        targetPuuid?: string
    ): Promise<TimelineAnalysisBundle | null>;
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
