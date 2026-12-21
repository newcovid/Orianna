use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

use crate::error::{CoreError, CoreResult};

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct TeamObjective {
    pub first: bool,
    pub kills: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct TeamBan {
    pub champion_id: i64,
    pub pick_turn: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct TeamRecord {
    pub team_id: i64,
    pub win: bool,
    pub bans: Vec<TeamBan>,
    pub baron: TeamObjective,
    pub champion: TeamObjective,
    pub dragon: TeamObjective,
    pub horde: TeamObjective,
    pub inhibitor: TeamObjective,
    pub rift_herald: TeamObjective,
    pub tower: TeamObjective,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MatchRecord {
    pub platform_id: String,
    pub game_id: i64,
    pub game_creation: i64,
    pub game_duration: i64,
    pub game_mode: String,
    pub game_type: String,
    pub game_version: String,
    pub queue_id: i64,
    pub map_id: i64,
    pub season_id: i64,
    pub end_of_game_result: String,
    pub ingest_source: String,
    pub teams: Vec<TeamRecord>,
}

/// Complete participant row. Uses `#[serde(flatten)]` on `stats` so serialized JSON
/// stays flat and 100% compatible with v1.1 Vue views and plugin consumers.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ParticipantRecord {
    pub platform_id: String,
    pub game_id: i64,
    pub puuid: String,
    pub participant_id: i64,
    pub team_id: i64,
    pub riot_id_game_name: String,
    pub riot_id_tagline: String,
    pub summoner_name: String,
    pub summoner_level: i64,
    pub profile_icon: i64,
    pub champion_id: i64,
    pub champion_name: String,
    pub game_mode: String,
    pub queue_id: i64,
    pub game_creation: i64,
    pub game_duration: i64,
    pub win: bool,
    pub position: String,
    pub individual_position: String,
    pub placement: i64,
    pub subteam_id: i64,
    pub subteam_placement: i64,

    // Items / spells / perks / augments
    pub item0: i64,
    pub item1: i64,
    pub item2: i64,
    pub item3: i64,
    pub item4: i64,
    pub item5: i64,
    pub item6: i64,
    pub spell1_id: i64,
    pub spell2_id: i64,
    pub perk_primary_style: i64,
    pub perk_sub_style: i64,
    pub perk0: i64,
    pub perk1: i64,
    pub perk2: i64,
    pub perk3: i64,
    pub perk4: i64,
    pub perk5: i64,
    pub player_augment_1: i64,
    pub player_augment_2: i64,
    pub player_augment_3: i64,
    pub player_augment_4: i64,
    pub player_augment_5: i64,
    pub player_augment_6: i64,

    #[serde(flatten)]
    pub stats: BTreeMap<String, f64>,
}

/// Canonical bundle for a single match (header + up to 10 participants).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MatchBundle {
    pub match_info: MatchRecord,
    pub participants: Vec<ParticipantRecord>,
}

pub const TIMELINE_SCHEMA_VERSION: u8 = 2;

fn default_timeline_schema_version() -> u8 {
    1
}

/// Compact per-minute snapshot for a participant in a timeline.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TimelineParticipantPoint {
    pub participant_id: i64,
    pub puuid: String,
    pub total_gold: i64,
    #[serde(default)]
    pub current_gold: i64,
    pub xp: i64,
    pub level: i64,
    pub cs: i64,
    #[serde(default)]
    pub lane_cs: i64,
    #[serde(default)]
    pub jungle_cs: i64,
    pub damage_to_champs: i64,
    #[serde(default)]
    pub damage_taken: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub x: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub y: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TimelineFrameSummary {
    pub minute: i64,
    pub timestamp_ms: i64,
    pub blue_gold: i64,
    pub red_gold: i64,
    pub gold_diff_blue: i64,
    pub participants: Vec<TimelineParticipantPoint>,
}

/// Aggregated Top-3 lethal damage contributor for a `CHAMPION_KILL` event.
#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
pub struct TimelineDamageSource {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub participant_id: Option<i64>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub source_name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub source_type: String,
    #[serde(default)]
    pub total_damage: i64,
    #[serde(default)]
    pub physical_damage: i64,
    #[serde(default)]
    pub magic_damage: i64,
    #[serde(default)]
    pub true_damage: i64,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub top_spell: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spell_slot: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TimelineKeyEvent {
    pub timestamp_ms: i64,
    pub event_type: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub killer_id: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub victim_id: Option<i64>,
    #[serde(default)]
    pub assisting_ids: Vec<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub team_id: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub monster_type: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub monster_sub_type: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub building_type: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tower_type: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lane_type: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub x: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub y: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kill_type: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub multi_kill_length: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bounty: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shutdown_bounty: Option<i64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub damage_sources: Vec<TimelineDamageSource>,
}

/// Notable item purchase event (completed items, Tier-2/3 boots, control wards, trinket switches).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TimelineItemEvent {
    pub timestamp_ms: i64,
    pub participant_id: i64,
    pub item_id: i64,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub category: String,
}

/// Ward placement / kill event for vision rhythm & pre-objective vision analytics.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TimelineWardEvent {
    pub timestamp_ms: i64,
    pub event_type: String,
    pub participant_id: i64,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub ward_type: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub x: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub y: Option<i64>,
}

/// Key champion level-up milestone (levels 6 / 11 / 16).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TimelineLevelEvent {
    pub timestamp_ms: i64,
    pub participant_id: i64,
    pub level: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TimelineSummary {
    #[serde(default = "default_timeline_schema_version")]
    pub schema_version: u8,
    pub frame_interval: i64,
    pub frames: Vec<TimelineFrameSummary>,
    pub key_events: Vec<TimelineKeyEvent>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub item_events: Vec<TimelineItemEvent>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ward_events: Vec<TimelineWardEvent>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub level_events: Vec<TimelineLevelEvent>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MatchFullDetail {
    pub match_info: MatchRecord,
    pub participants: Vec<ParticipantRecord>,
    pub timeline: Option<TimelineSummary>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct MatchListFilter {
    pub puuid: String,
    pub queue_id: Option<i64>,
    pub position: Option<String>,
    pub champion_id: Option<i64>,
    pub page: u32,
    pub page_size: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MatchListPage {
    pub total: u64,
    pub page: u32,
    pub page_size: u32,
    pub items: Vec<ParticipantRecord>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IngestStats {
    pub matches_processed: usize,
    pub matches_inserted: usize,
    pub participants_upserted: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SquadSynergyRow {
    pub teammate_puuid: String,
    pub game_name: String,
    pub tag_line: String,
    pub profile_icon_id: i64,
    pub games_together: u64,
    pub wins_together: u64,
    pub win_rate: f64,
    pub avg_kda_self: f64,
    pub avg_kda_teammate: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DbStats {
    pub size_bytes: u64,
    pub total_matches: u64,
    pub total_participants: u64,
    pub total_timelines: u64,
    pub total_players: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerCacheRow {
    pub puuid: String,
    pub platform_id: String,
    pub game_name: String,
    pub tag_line: String,
    pub profile_icon_id: i64,
    pub summoner_level: i64,
    pub last_seen_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WeeklyPlayerSummary {
    pub puuid: String,
    pub game_name: String,
    pub tag_line: String,
    pub games: u64,
    pub wins: u64,
    pub win_rate: f64,
    pub avg_kda: f64,
    pub avg_kills: f64,
    pub avg_deaths: f64,
    pub avg_assists: f64,
    pub avg_damage: f64,
    pub avg_vision: f64,
    pub total_deaths: i64,
    pub total_penta: i64,
}

fn as_i64(val: Option<&Value>) -> i64 {
    match val {
        Some(Value::Number(n)) => n.as_i64().or_else(|| n.as_f64().map(|f| f as i64)).unwrap_or(0),
        Some(Value::Bool(b)) => if *b { 1 } else { 0 },
        _ => 0,
    }
}

fn as_f64(val: Option<&Value>) -> f64 {
    match val {
        Some(Value::Number(n)) => n.as_f64().unwrap_or(0.0),
        Some(Value::Bool(b)) => if *b { 1.0 } else { 0.0 },
        _ => 0.0,
    }
}

fn as_bool(val: Option<&Value>) -> bool {
    match val {
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_i64().unwrap_or(0) != 0,
        _ => false,
    }
}

fn as_str(val: Option<&Value>) -> String {
    val.and_then(|v| v.as_str()).unwrap_or("").to_string()
}

fn parse_objective(obj: Option<&Value>) -> TeamObjective {
    TeamObjective {
        first: as_bool(obj.and_then(|v| v.get("first"))),
        kills: as_i64(obj.and_then(|v| v.get("kills"))),
    }
}

/// Parse an SGP `SgpGameSummaryLol` JSON object (or direct `json` inner payload) into a
/// full 10-player `MatchBundle` including team objectives and derived `calc_*` metrics.
pub fn parse_sgp_game_summary(raw: &Value, platform_hint: &str) -> CoreResult<MatchBundle> {
    let json = raw.get("json").unwrap_or(raw);
    let game_id = as_i64(json.get("gameId"));
    if game_id <= 0 {
        return Err(CoreError::InvalidInput("无效对局数据：缺少 gameId".into()));
    }

    let raw_platform = as_str(json.get("platformId"));
    let platform_id = if !platform_hint.trim().is_empty() {
        platform_hint.trim().to_uppercase()
    } else if !raw_platform.is_empty() {
        raw_platform.to_uppercase()
    } else {
        "UNKNOWN".to_string()
    };

    let game_creation = as_i64(json.get("gameCreation"));
    let game_duration = as_i64(json.get("gameDuration"));
    let game_mode = as_str(json.get("gameMode"));
    let queue_id = as_i64(json.get("queueId"));

    let teams = json
        .get("teams")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .map(|t| {
                    let obj = t.get("objectives");
                    let bans = t
                        .get("bans")
                        .and_then(|v| v.as_array())
                        .map(|b_arr| {
                            b_arr
                                .iter()
                                .map(|b| TeamBan {
                                    champion_id: as_i64(b.get("championId")),
                                    pick_turn: as_i64(b.get("pickTurn")),
                                })
                                .collect()
                        })
                        .unwrap_or_default();

                    TeamRecord {
                        team_id: as_i64(t.get("teamId")),
                        win: as_bool(t.get("win")),
                        bans,
                        baron: parse_objective(obj.and_then(|o| o.get("baron"))),
                        champion: parse_objective(obj.and_then(|o| o.get("champion"))),
                        dragon: parse_objective(obj.and_then(|o| o.get("dragon"))),
                        horde: parse_objective(obj.and_then(|o| o.get("horde"))),
                        inhibitor: parse_objective(obj.and_then(|o| o.get("inhibitor"))),
                        rift_herald: parse_objective(obj.and_then(|o| o.get("riftHerald"))),
                        tower: parse_objective(obj.and_then(|o| o.get("tower"))),
                    }
                })
                .collect()
        })
        .unwrap_or_default();

    let match_info = MatchRecord {
        platform_id: platform_id.clone(),
        game_id,
        game_creation,
        game_duration,
        game_mode: game_mode.clone(),
        game_type: as_str(json.get("gameType")),
        game_version: as_str(json.get("gameVersion")),
        queue_id,
        map_id: as_i64(json.get("mapId")),
        season_id: as_i64(json.get("seasonId")),
        end_of_game_result: as_str(json.get("endOfGameResult")),
        ingest_source: "sgp".to_string(),
        teams,
    };

    let duration_min = if game_duration > 0 {
        (game_duration as f64) / 60.0
    } else {
        1.0
    };

    let mut participants = Vec::new();
    if let Some(parts) = json.get("participants").and_then(|v| v.as_array()) {
        for p in parts {
            let puuid = as_str(p.get("puuid"));
            if puuid.is_empty() {
                continue;
            }
            let c = p.get("challenges");
            let m = p.get("missions");

            let perks_styles = p
                .get("perks")
                .and_then(|pk| pk.get("styles"))
                .and_then(|st| st.as_array());
            let primary_style = perks_styles.and_then(|arr| {
                arr.iter()
                    .find(|s| s.get("description").and_then(|d| d.as_str()) == Some("primaryStyle"))
            });
            let sub_style = perks_styles.and_then(|arr| {
                arr.iter()
                    .find(|s| s.get("description").and_then(|d| d.as_str()) == Some("subStyle"))
            });
            let p_sel = primary_style
                .and_then(|s| s.get("selections"))
                .and_then(|v| v.as_array());
            let s_sel = sub_style
                .and_then(|s| s.get("selections"))
                .and_then(|v| v.as_array());

            let get_perk = |arr: Option<&Vec<Value>>, idx: usize| -> i64 {
                arr.and_then(|a| a.get(idx))
                    .map(|item| as_i64(item.get("perk")))
                    .unwrap_or(0)
            };

            let kills = as_f64(p.get("kills"));
            let deaths = as_f64(p.get("deaths"));
            let assists = as_f64(p.get("assists"));
            let total_dmg_champs = as_f64(p.get("totalDamageDealtToChampions"));
            let gold_earned = as_f64(p.get("goldEarned"));
            let total_minions = as_f64(p.get("totalMinionsKilled"));
            let neutral_minions = as_f64(p.get("neutralMinionsKilled"));
            let wards_placed = as_f64(p.get("wardsPlaced"));
            let wards_killed = as_f64(p.get("wardsKilled"));
            let total_dmg_taken = as_f64(p.get("totalDamageTaken"));
            let total_heal = as_f64(p.get("totalHeal"));
            let total_time_cc_dealt = as_f64(p.get("totalTimeCCDealt"));
            let dmg_objectives = as_f64(p.get("damageDealtToObjectives"));

            let dmg_gold_eff = total_dmg_champs / if gold_earned > 0.0 { gold_earned } else { 1.0 };
            let calc_kda = (kills + assists) / deaths.max(1.0);

            let mut stats = BTreeMap::new();
            let mut set = |k: &str, v: f64| {
                stats.insert(k.to_string(), if v.is_finite() { v } else { 0.0 });
            };

            // 1..26 combat & damage
            set("kills", kills);
            set("deaths", deaths);
            set("assists", assists);
            set("double_kills", as_f64(p.get("doubleKills")));
            set("triple_kills", as_f64(p.get("tripleKills")));
            set("quadra_kills", as_f64(p.get("quadraKills")));
            set("penta_kills", as_f64(p.get("pentaKills")));
            set("unreal_kills", as_f64(p.get("unrealKills")));
            set("killing_sprees", as_f64(p.get("killingSprees")));
            set("largest_killing_spree", as_f64(p.get("largestKillingSpree")));
            set("largest_multi_kill", as_f64(p.get("largestMultiKill")));
            set("longest_time_spent_living", as_f64(p.get("longestTimeSpentLiving")));
            set("largest_critical_strike", as_f64(p.get("largestCriticalStrike")));
            set("damage_gold_efficiency", dmg_gold_eff);
            set("total_damage_dealt_to_champions", total_dmg_champs);
            set("physical_damage_dealt_to_champions", as_f64(p.get("physicalDamageDealtToChampions")));
            set("magic_damage_dealt_to_champions", as_f64(p.get("magicDamageDealtToChampions")));
            set("true_damage_dealt_to_champions", as_f64(p.get("trueDamageDealtToChampions")));
            set("total_damage_dealt", as_f64(p.get("totalDamageDealt")));
            set("physical_damage_dealt", as_f64(p.get("physicalDamageDealt")));
            set("magic_damage_dealt", as_f64(p.get("magicDamageDealt")));
            set("true_damage_dealt", as_f64(p.get("trueDamageDealt")));
            set("damage_dealt_to_objectives", dmg_objectives);
            set("damage_dealt_to_turrets", as_f64(p.get("damageDealtToTurrets")));
            set("damage_dealt_to_buildings", as_f64(p.get("damageDealtToBuildings")));
            set("damage_dealt_to_epic_monsters", as_f64(p.get("damageDealtToEpicMonsters")));

            // 27..38 tank & cc
            set("total_damage_taken", total_dmg_taken);
            set("physical_damage_taken", as_f64(p.get("physicalDamageTaken")));
            set("magic_damage_taken", as_f64(p.get("magicDamageTaken")));
            set("true_damage_taken", as_f64(p.get("trueDamageTaken")));
            set("damage_self_mitigated", as_f64(p.get("damageSelfMitigated")));
            set("total_damage_shielded_on_teammates", as_f64(p.get("totalDamageShieldedOnTeammates")));
            set("time_ccing_others", as_f64(p.get("timeCCingOthers")));
            set("total_time_cc_dealt", total_time_cc_dealt);
            set("enemy_champion_immobilizations", as_f64(c.and_then(|v| v.get("enemyChampionImmobilizations"))));
            set("immobilize_and_kill_with_ally", as_f64(c.and_then(|v| v.get("immobilizeAndKillWithAlly"))));
            set("knock_enemy_into_team_and_kill", as_f64(c.and_then(|v| v.get("knockEnemyIntoTeamAndKill"))));
            set("survived_three_immobilizes_in_fight", as_f64(c.and_then(|v| v.get("survivedThreeImmobilizesInFight"))));

            // 39..52 vision
            set("vision_score", as_f64(p.get("visionScore")));
            set("wards_placed", wards_placed);
            set("wards_killed", wards_killed);
            set("sight_wards_bought_in_game", as_f64(p.get("sightWardsBoughtInGame")));
            set("vision_wards_bought_in_game", as_f64(p.get("visionWardsBoughtInGame")));
            set("detector_wards_placed", as_f64(p.get("detectorWardsPlaced")));
            set("vision_score_per_minute", as_f64(c.and_then(|v| v.get("visionScorePerMinute"))));
            set("ward_takedowns", as_f64(c.and_then(|v| v.get("wardTakedowns"))).max(wards_killed));
            set("ward_takedowns_before_20m", as_f64(c.and_then(|v| v.get("wardTakedownsBefore20M"))));
            set("wards_guarded", as_f64(c.and_then(|v| v.get("wardsGuarded"))));
            set("two_wards_one_sweeper_count", as_f64(c.and_then(|v| v.get("twoWardsOneSweeperCount"))));
            set("control_wards_placed", as_f64(c.and_then(|v| v.get("controlWardsPlaced"))));
            set("stealth_wards_placed", as_f64(c.and_then(|v| v.get("stealthWardsPlaced"))));
            set("vision_score_advantage_lane_opponent", as_f64(c.and_then(|v| v.get("visionScoreAdvantageLaneOpponent"))));

            // 53..78 structures & steals
            set("turret_kills", as_f64(p.get("turretKills")));
            set("turret_takedowns", as_f64(p.get("turretTakedowns")));
            set("solo_turrets_lategame", as_f64(c.and_then(|v| v.get("soloTurretsLategame"))));
            set("turrets_lost", as_f64(p.get("turretsLost")));
            set("first_turret_killed", as_f64(c.and_then(|v| v.get("firstTurretKilled"))));
            set("first_tower_assist", as_f64(p.get("firstTowerAssist")));
            set("first_tower_kill", as_f64(p.get("firstTowerKill")));
            set("first_turret_killed_time", as_f64(c.and_then(|v| v.get("firstTurretKilledTime"))));
            set("turret_plates_taken", as_f64(c.and_then(|v| v.get("turretPlatesTaken"))));
            set("k_turrets_destroyed_before_plates_fall", as_f64(c.and_then(|v| v.get("kTurretsDestroyedBeforePlatesFall"))));
            set("outer_turret_executes_before_10_minutes", as_f64(c.and_then(|v| v.get("outerTurretExecutesBefore10Minutes"))));
            set("quick_first_turret", as_f64(c.and_then(|v| v.get("quickFirstTurret"))));
            set("takedown_on_first_turret", as_f64(c.and_then(|v| v.get("takedownOnFirstTurret"))));
            set("turrets_taken_with_rift_herald", as_f64(c.and_then(|v| v.get("turretsTakenWithRiftHerald"))));
            set("multi_turret_rift_herald_count", as_f64(c.and_then(|v| v.get("multiTurretRiftHeraldCount"))));
            set("inhibitor_kills", as_f64(p.get("inhibitorKills")));
            set("inhibitor_takedowns", as_f64(p.get("inhibitorTakedowns")));
            set("inhibitors_lost", as_f64(p.get("inhibitorsLost")));
            set("lost_an_inhibitor", as_f64(c.and_then(|v| v.get("lostAnInhibitor"))));
            set("nexus_kills", as_f64(p.get("nexusKills")));
            set("nexus_lost", as_f64(p.get("nexusLost")));
            set("nexus_takedowns", as_f64(p.get("nexusTakedowns")));
            set("had_open_nexus", as_f64(c.and_then(|v| v.get("hadOpenNexus"))));
            set("outnumbered_nexus_kill", as_f64(c.and_then(|v| v.get("outnumberedNexusKill"))));
            set("objectives_stolen", as_f64(p.get("objectivesStolen")));
            set("objectives_stolen_assists", as_f64(p.get("objectivesStolenAssists")));

            // 79..92 gold, cs, heal
            set("gold_earned", gold_earned);
            set("gold_spent", as_f64(p.get("goldSpent")));
            set("total_minions_killed", total_minions);
            set("neutral_minions_killed", neutral_minions);
            set("total_ally_jungle_minions_killed", as_f64(p.get("totalAllyJungleMinionsKilled")));
            set("total_enemy_jungle_minions_killed", as_f64(p.get("totalEnemyJungleMinionsKilled")));
            set("consumables_purchased", as_f64(p.get("consumablesPurchased")));
            set("items_purchased", as_f64(p.get("itemsPurchased")));
            set("early_laning_phase_gold_exp_advantage", as_f64(c.and_then(|v| v.get("earlyLaningPhaseGoldExpAdvantage"))));
            set("laning_phase_gold_exp_advantage", as_f64(c.and_then(|v| v.get("laningPhaseGoldExpAdvantage"))));
            set("max_cs_advantage_on_lane_opponent", as_f64(c.and_then(|v| v.get("maxCsAdvantageOnLaneOpponent"))));
            set("total_heal", total_heal);
            set("total_units_healed", as_f64(p.get("totalUnitsHealed")));
            set("total_heals_on_teammates", as_f64(p.get("totalHealsOnTeammates")));

            // 93..106 pings
            set("all_in_pings", as_f64(p.get("allInPings")));
            set("assist_me_pings", as_f64(p.get("assistMePings")));
            set("basic_pings", as_f64(p.get("basicPings")));
            set("command_pings", as_f64(p.get("commandPings")));
            set("danger_pings", as_f64(p.get("dangerPings")));
            set("enemy_missing_pings", as_f64(p.get("enemyMissingPings")));
            set("enemy_vision_pings", as_f64(p.get("enemyVisionPings")));
            set("get_back_pings", as_f64(p.get("getBackPings")));
            set("hold_pings", as_f64(p.get("holdPings")));
            set("need_vision_pings", as_f64(p.get("needVisionPings")));
            set("on_my_way_pings", as_f64(p.get("onMyWayPings")));
            set("push_pings", as_f64(p.get("pushPings")));
            set("retreat_pings", as_f64(p.get("retreatPings")));
            set("vision_cleared_pings", as_f64(p.get("visionClearedPings")));

            // 107..148 combat challenges & jungle
            set("solo_kills", as_f64(c.and_then(|v| v.get("soloKills"))));
            set("quick_solo_kills", as_f64(c.and_then(|v| v.get("quickSoloKills"))));
            set("kill_participation", as_f64(c.and_then(|v| v.get("killParticipation"))));
            set("outnumbered_kills", as_f64(c.and_then(|v| v.get("outnumberedKills"))));
            set("multikills", as_f64(c.and_then(|v| v.get("multikills"))));
            set("multikills_after_aggressive_flash", as_f64(c.and_then(|v| v.get("multikillsAfterAggressiveFlash"))));
            set("multi_kill_one_spell", as_f64(c.and_then(|v| v.get("multiKillOneSpell"))));
            set("kill_after_hidden_with_ally", as_f64(c.and_then(|v| v.get("killAfterHiddenWithAlly"))));
            set("pick_kill_with_ally", as_f64(c.and_then(|v| v.get("pickKillWithAlly"))));
            set("kills_with_help_from_epic_monster", as_f64(c.and_then(|v| v.get("killsWithHelpFromEpicMonster"))));
            set("takedowns_before_jungle_minion_spawn", as_f64(c.and_then(|v| v.get("takedownsBeforeJungleMinionSpawn"))));
            set("takedowns_first_x_minutes", as_f64(c.and_then(|v| v.get("takedownsFirstXMinutes"))));
            set("takedowns_after_gaining_level_advantage", as_f64(c.and_then(|v| v.get("takedownsAfterGainingLevelAdvantage"))));
            set("takedowns_in_alcove", as_f64(c.and_then(|v| v.get("takedownsInAlcove"))));
            set("takedowns_in_enemy_fountain", as_f64(c.and_then(|v| v.get("takedownsInEnemyFountain"))));
            set("kills_on_other_lanes_early_jungle_as_laner", as_f64(c.and_then(|v| v.get("killsOnOtherLanesEarlyJungleAsLaner"))));
            set("get_takedowns_in_all_lanes_early_jungle_as_laner", as_f64(c.and_then(|v| v.get("getTakedownsInAllLanesEarlyJungleAsLaner"))));
            set("kills_on_recently_healed_by_aram_pack", as_f64(c.and_then(|v| v.get("killsOnRecentlyHealedByAramPack"))));
            set("team_baron_kills", as_f64(c.and_then(|v| v.get("teamBaronKills"))));
            set("dragon_takedowns", as_f64(c.and_then(|v| v.get("dragonTakedowns"))));
            set("rift_herald_takedowns", as_f64(c.and_then(|v| v.get("riftHeraldTakedowns"))));
            set("baron_takedowns", as_f64(c.and_then(|v| v.get("baronTakedowns"))));
            set("team_elder_dragon_kills", as_f64(c.and_then(|v| v.get("teamElderDragonKills"))));
            set("team_rift_herald_kills", as_f64(c.and_then(|v| v.get("teamRiftHeraldKills"))));
            set("solo_baron_kills", as_f64(c.and_then(|v| v.get("soloBaronKills"))));
            set("elder_dragon_kills_with_opposing_soul", as_f64(c.and_then(|v| v.get("elderDragonKillsWithOpposingSoul"))));
            set("elder_dragon_multikills", as_f64(c.and_then(|v| v.get("elderDragonMultikills"))));
            set("perfect_dragon_souls_taken", as_f64(c.and_then(|v| v.get("perfectDragonSoulsTaken"))));
            set("epic_monster_steals", as_f64(c.and_then(|v| v.get("epicMonsterSteals"))));
            set("epic_monster_stolen_without_smite", as_f64(c.and_then(|v| v.get("epicMonsterStolenWithoutSmite"))));
            set("epic_monster_kills_near_enemy_jungler", as_f64(c.and_then(|v| v.get("epicMonsterKillsNearEnemyJungler"))));
            set("epic_monster_kills_within_30_seconds_of_spawn", as_f64(c.and_then(|v| v.get("epicMonsterKillsWithin30SecondsOfSpawn"))));
            set("jungler_takedowns_near_damaged_epic_monster", as_f64(c.and_then(|v| v.get("junglerTakedownsNearDamagedEpicMonster"))));
            set("void_monster_kill", as_f64(c.and_then(|v| v.get("voidMonsterKill"))));
            set("allied_jungle_monster_kills", as_f64(c.and_then(|v| v.get("alliedJungleMonsterKills"))));
            set("enemy_jungle_monster_kills", as_f64(c.and_then(|v| v.get("enemyJungleMonsterKills"))));
            set("scuttle_crab_kills", as_f64(c.and_then(|v| v.get("scuttleCrabKills"))));
            set("buffs_stolen", as_f64(c.and_then(|v| v.get("buffsStolen"))));
            set("jungle_cs_before_10_minutes", as_f64(c.and_then(|v| v.get("jungleCsBefore10Minutes"))));
            set("initial_buff_count", as_f64(c.and_then(|v| v.get("initialBuffCount"))));
            set("initial_crab_count", as_f64(c.and_then(|v| v.get("initialCrabCount"))));
            set("more_enemy_jungle_than_opponent", as_f64(c.and_then(|v| v.get("moreEnemyJungleThanOpponent"))));

            // 149..206 ratios, casts, skillshots, misc
            let raw_kda = as_f64(c.and_then(|v| v.get("kda")));
            set("kda", if raw_kda > 0.0 { raw_kda } else { calc_kda });
            set("kill_participation_rate", as_f64(c.and_then(|v| v.get("killParticipation"))));
            set("damage_per_minute", as_f64(c.and_then(|v| v.get("damagePerMinute"))));
            set("gold_per_minute", as_f64(c.and_then(|v| v.get("goldPerMinute"))));
            set("damage_taken_on_team_percentage", as_f64(c.and_then(|v| v.get("damageTakenOnTeamPercentage"))));
            set("team_damage_percentage", as_f64(c.and_then(|v| v.get("teamDamagePercentage"))));
            set("ability_uses", as_f64(c.and_then(|v| v.get("abilityUses"))));
            set("spell1_casts", as_f64(p.get("spell1Casts")));
            set("spell2_casts", as_f64(p.get("spell2Casts")));
            set("spell3_casts", as_f64(p.get("spell3Casts")));
            set("spell4_casts", as_f64(p.get("spell4Casts")));
            set("summoner1_casts", as_f64(p.get("summoner1Casts")));
            set("summoner2_casts", as_f64(p.get("summoner2Casts")));
            set("deaths_by_enemy_champs", as_f64(c.and_then(|v| v.get("deathsByEnemyChamps"))));
            set("survived_single_digit_hp_count", as_f64(c.and_then(|v| v.get("survivedSingleDigitHpCount"))));
            set("took_large_damage_survived", as_f64(c.and_then(|v| v.get("tookLargeDamageSurvived"))));
            set("killed_champ_took_full_team_damage_survived", as_f64(c.and_then(|v| v.get("killedChampTookFullTeamDamageSurvived"))));
            set("save_ally_from_death", as_f64(c.and_then(|v| v.get("saveAllyFromDeath"))));
            set("skillshots_dodged", as_f64(c.and_then(|v| v.get("skillshotsDodged"))));
            set("skillshots_hit", as_f64(c.and_then(|v| v.get("skillshotsHit"))));
            set("snowballs_hit", as_f64(c.and_then(|v| v.get("snowballsHit"))));
            set("dodge_skill_shots_small_window", as_f64(c.and_then(|v| v.get("dodgeSkillShotsSmallWindow"))));
            set("land_skill_shots_early_game", as_f64(c.and_then(|v| v.get("landSkillShotsEarlyGame"))));
            set("blast_cone_opposite_opponent_count", as_f64(c.and_then(|v| v.get("blastConeOppositeOpponentCount"))));
            set("quick_cleanse", as_f64(c.and_then(|v| v.get("quickCleanse"))));
            set("danced_with_rift_herald", as_f64(c.and_then(|v| v.get("dancedWithRiftHerald"))));
            set("fist_bump_participation", as_f64(c.and_then(|v| v.get("fistBumpParticipation"))));
            set("flawless_aces", as_f64(c.and_then(|v| v.get("flawlessAces"))));
            set("double_aces", as_f64(c.and_then(|v| v.get("doubleAces"))));
            set("aces_before_15_minutes", as_f64(c.and_then(|v| v.get("acesBefore15Minutes"))));
            set("full_team_takedown", as_f64(c.and_then(|v| v.get("fullTeamTakedown"))));
            set("assist_12_streak_count", as_f64(c.and_then(|v| v.get("12AssistStreakCount"))));
            set("game_ended_in_early_surrender", as_f64(p.get("gameEndedInEarlySurrender")));
            set("game_ended_in_surrender", as_f64(p.get("gameEndedInSurrender")));
            set("team_early_surrendered", as_f64(p.get("teamEarlySurrendered")));
            set("champ_level", as_f64(p.get("champLevel")));
            set("champ_experience", as_f64(p.get("champExperience")));
            set("time_played", as_f64(p.get("timePlayed")));
            set("total_time_spent_dead", as_f64(p.get("totalTimeSpentDead")));
            set("first_blood_kill", as_f64(p.get("firstBloodKill")));
            set("first_blood_assist", as_f64(p.get("firstBloodAssist")));
            set("baron_kills", as_f64(p.get("baronKills")));
            set("dragon_kills", as_f64(p.get("dragonKills")));
            set("kills_near_enemy_turret", as_f64(c.and_then(|v| v.get("killsNearEnemyTurret"))));
            set("kills_under_own_turret", as_f64(c.and_then(|v| v.get("killsUnderOwnTurret"))));
            set("unseen_recalls", as_f64(c.and_then(|v| v.get("unseenRecalls"))));
            set("effective_heal_and_shielding", as_f64(c.and_then(|v| v.get("effectiveHealAndShielding"))));
            set("bounty_gold", as_f64(c.and_then(|v| v.get("bountyGold"))));
            set("lane_minions_first_10_minutes", as_f64(c.and_then(|v| v.get("laneMinionsFirst10Minutes"))));
            set("twenty_minions_in_3_seconds_count", as_f64(c.and_then(|v| v.get("twentyMinionsIn3SecondsCount"))));
            set("legendary_count", as_f64(c.and_then(|v| v.get("legendaryCount"))));
            set("perfect_game", as_f64(c.and_then(|v| v.get("perfectGame"))));
            set("max_kill_deficit", as_f64(c.and_then(|v| v.get("maxKillDeficit"))));
            set("max_level_lead_lane_opponent", as_f64(c.and_then(|v| v.get("maxLevelLeadLaneOpponent"))));
            set("complete_support_quest_in_time", as_f64(c.and_then(|v| v.get("completeSupportQuestInTime"))));
            set("mejais_full_stack_in_time", as_f64(c.and_then(|v| v.get("mejaisFullStackInTime"))));
            set("healing_from_level_objects", as_f64(m.and_then(|v| v.get("Missions_HealingFromLevelObjects"))));
            set("game_length", as_f64(c.and_then(|v| v.get("gameLength"))));

            // 207..215 derived metrics
            set("calc_cs_per_minute", (total_minions + neutral_minions) / duration_min);
            set("calc_wards_placed_per_minute", wards_placed / duration_min);
            set("calc_wards_killed_per_minute", wards_killed / duration_min);
            set("calc_damage_to_champs_per_minute", total_dmg_champs / duration_min);
            set("calc_damage_taken_per_minute", total_dmg_taken / duration_min);
            set("calc_heal_per_minute", total_heal / duration_min);
            set("calc_cc_time_per_minute", total_time_cc_dealt / duration_min);
            set("calc_objective_damage_per_minute", dmg_objectives / duration_min);
            set("calc_kda", calc_kda);

            participants.push(ParticipantRecord {
                platform_id: platform_id.clone(),
                game_id,
                puuid,
                participant_id: as_i64(p.get("participantId")),
                team_id: as_i64(p.get("teamId")),
                riot_id_game_name: as_str(p.get("riotIdGameName")),
                riot_id_tagline: as_str(p.get("riotIdTagline")),
                summoner_name: as_str(p.get("summonerName")),
                summoner_level: as_i64(p.get("summonerLevel")),
                profile_icon: as_i64(p.get("profileIcon")),
                champion_id: as_i64(p.get("championId")),
                champion_name: as_str(p.get("championName")),
                game_mode: game_mode.clone(),
                queue_id,
                game_creation,
                game_duration,
                win: as_bool(p.get("win")),
                position: as_str(p.get("teamPosition")),
                individual_position: as_str(p.get("individualPosition")),
                placement: as_i64(p.get("placement")),
                subteam_id: as_i64(p.get("playerSubteamId")),
                subteam_placement: as_i64(p.get("subteamPlacement")),
                item0: as_i64(p.get("item0")),
                item1: as_i64(p.get("item1")),
                item2: as_i64(p.get("item2")),
                item3: as_i64(p.get("item3")),
                item4: as_i64(p.get("item4")),
                item5: as_i64(p.get("item5")),
                item6: as_i64(p.get("item6")),
                spell1_id: as_i64(p.get("spell1Id")),
                spell2_id: as_i64(p.get("spell2Id")),
                perk_primary_style: as_i64(primary_style.and_then(|s| s.get("style"))),
                perk_sub_style: as_i64(sub_style.and_then(|s| s.get("style"))),
                perk0: get_perk(p_sel, 0),
                perk1: get_perk(p_sel, 1),
                perk2: get_perk(p_sel, 2),
                perk3: get_perk(p_sel, 3),
                perk4: get_perk(s_sel, 0),
                perk5: get_perk(s_sel, 1),
                player_augment_1: as_i64(p.get("playerAugment1")),
                player_augment_2: as_i64(p.get("playerAugment2")),
                player_augment_3: as_i64(p.get("playerAugment3")),
                player_augment_4: as_i64(p.get("playerAugment4")),
                player_augment_5: as_i64(p.get("playerAugment5")),
                player_augment_6: as_i64(p.get("playerAugment6")),
                stats,
            });
        }
    }

    Ok(MatchBundle {
        match_info,
        participants,
    })
}

/// Classify notable item purchases worth keeping in compact timeline storage.
/// Keeps completed legendary/prismatic items, Tier-2/3 boots, Control Wards (2055),
/// and Trinket switches (3363/3364) while discarding potions, starter items, and sub-components.
pub fn classify_notable_item(item_id: i64) -> Option<&'static str> {
    if item_id <= 0 {
        return None;
    }
    if item_id == 2055 {
        return Some("control_ward");
    }
    if matches!(item_id, 3363 | 3364) {
        return Some("trinket");
    }
    if matches!(
        item_id,
        3006 | 3008 | 3009 | 3010 | 3013 | 3020 | 3047 | 3111 | 3117 | 3158 | 3170..=3176
    ) {
        return Some("boots");
    }
    // Basic stats, starters, potions, biscuits, ARAM starters, Arena stat anvils/vouchers, and low-tier components
    if item_id < 2065 || (220000..=220011).contains(&item_id) {
        return None;
    }
    // Elixirs, consumables, stopwatch/quest shards, yellow trinket, herald eye,
    // champion-specific free starters (Fiddle/Kalista), ARAM Guardian starters, and legacy support T1/T2
    if matches!(
        item_id,
        2138..=2163
            | 2403
            | 2420..=2422
            | 3112
            | 3177
            | 3184
            | 3330
            | 3340
            | 3348
            | 3349
            | 3398..=3400
            | 3430
            | 3513
            | 3520
            | 3599
            | 3600
            | 3850
            | 3851
            | 3854
            | 3855
            | 3858
            | 3859
            | 3862
            | 3863
            | 7050
    ) {
        return None;
    }
    // Epic mid-tier sub-components (verified against Riot patch 26.x item catalog)
    if matches!(
        item_id,
        2508 | 3012
            | 3023
            | 3024
            | 3035
            | 3044
            | 3051
            | 3057
            | 3066
            | 3067
            | 3070
            | 3076
            | 3077
            | 3082
            | 3086
            | 3105
            | 3108
            | 3113
            | 3114
            | 3123
            | 3133
            | 3134
            | 3140
            | 3144
            | 3145
            | 3147
            | 3155
            | 3191
            | 3211
            | 3801
            | 3802
            | 3803
            | 3865
            | 3866
            | 3867
            | 3916
            | 4630
            | 4632
            | 4635
            | 4638
            | 4641
            | 4642
            | 6029
            | 6660
            | 6670
            | 6677
            | 6690
    ) {
        return None;
    }
    Some("completed")
}

/// Aggregate raw `victimDamageReceived` hit list into compact Top-3 lethal damage contributors.
fn aggregate_top_damage_sources(ev: &Value) -> Vec<TimelineDamageSource> {
    let Some(hits) = ev.get("victimDamageReceived").and_then(|v| v.as_array()) else {
        return Vec::new();
    };
    if hits.is_empty() {
        return Vec::new();
    }

    // Key: (participant_id if > 0 else 0, source_type, source_name)
    #[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
    enum SpellBucketKey {
        BasicAttack,
        AbilitySlot(i64),
        Named(String, Option<i64>),
    }

    struct SpellBucket {
        total_damage: i64,
        spell_slot: Option<i64>,
        best_name: String,
        best_name_damage: i64,
    }

    struct Accum {
        participant_id: Option<i64>,
        source_name: String,
        source_type: String,
        physical: i64,
        magic: i64,
        true_dmg: i64,
        spell_buckets: BTreeMap<SpellBucketKey, SpellBucket>,
    }

    let mut groups: BTreeMap<(i64, String, String), Accum> = BTreeMap::new();

    for hit in hits {
        let phys = as_i64(hit.get("physicalDamage")).max(0);
        let mag = as_i64(hit.get("magicDamage")).max(0);
        let tru = as_i64(hit.get("trueDamage")).max(0);
        let total = phys + mag + tru;
        if total <= 0 {
            continue;
        }

        let pid = as_i64(hit.get("participantId"));
        let raw_type = as_str(hit.get("type")).to_uppercase();
        let raw_name = as_str(hit.get("name"));
        let raw_spell = as_str(hit.get("spellName"));
        let is_basic = as_bool(hit.get("basic"));
        let raw_slot = hit
            .get("spellSlot")
            .and_then(|v| v.as_i64())
            .filter(|&s| (0..=63).contains(&s));

        let key = if pid > 0 {
            (pid, String::new(), String::new())
        } else {
            (0, raw_type.clone(), raw_name.clone())
        };

        let entry = groups.entry(key).or_insert_with(|| Accum {
            participant_id: if pid > 0 { Some(pid) } else { None },
            source_name: raw_name.clone(),
            source_type: if !raw_type.is_empty() {
                raw_type.clone()
            } else if pid > 0 {
                "CHAMPION".to_string()
            } else {
                "OTHER".to_string()
            },
            physical: 0,
            magic: 0,
            true_dmg: 0,
            spell_buckets: BTreeMap::new(),
        });

        if entry.source_name.is_empty() && !raw_name.is_empty() {
            entry.source_name = raw_name;
        }
        entry.physical += phys;
        entry.magic += mag;
        entry.true_dmg += tru;

        let lower_spell = raw_spell.to_ascii_lowercase();
        let is_ability_slot = raw_slot.is_some_and(|s| (0..=3).contains(&s));
        let is_basic_hit = !is_ability_slot
            && (is_basic
                || lower_spell.ends_with("basicattack")
                || lower_spell.ends_with("basicattack2")
                || lower_spell.ends_with("basicattack3")
                || lower_spell.ends_with("critattack"));

        let bucket_key = if is_basic_hit {
            Some((
                SpellBucketKey::BasicAttack,
                "BASIC_ATTACK".to_string(),
                None,
            ))
        } else if let Some(slot) = raw_slot.filter(|&s| (0..=3).contains(&s)) {
            Some((SpellBucketKey::AbilitySlot(slot), raw_spell, Some(slot)))
        } else if !raw_spell.is_empty() || raw_slot.is_some() {
            Some((
                SpellBucketKey::Named(raw_spell.clone(), raw_slot),
                raw_spell,
                raw_slot,
            ))
        } else {
            None
        };

        if let Some((bkey, label, slot)) = bucket_key {
            let bucket = entry.spell_buckets.entry(bkey).or_insert_with(|| SpellBucket {
                total_damage: 0,
                spell_slot: slot,
                best_name: label.clone(),
                best_name_damage: 0,
            });
            bucket.total_damage += total;
            if !label.is_empty() && (bucket.best_name.is_empty() || total > bucket.best_name_damage)
            {
                bucket.best_name = label;
                bucket.best_name_damage = total;
            }
        }
    }

    let mut out: Vec<TimelineDamageSource> = groups
        .into_values()
        .map(|acc| {
            let total_damage = acc.physical + acc.magic + acc.true_dmg;
            let (top_spell, spell_slot) = acc
                .spell_buckets
                .into_values()
                .max_by_key(|b| b.total_damage)
                .map(|b| (b.best_name, b.spell_slot))
                .unwrap_or_default();
            TimelineDamageSource {
                participant_id: acc.participant_id,
                source_name: acc.source_name,
                source_type: acc.source_type,
                total_damage,
                physical_damage: acc.physical,
                magic_damage: acc.magic,
                true_damage: acc.true_dmg,
                top_spell,
                spell_slot,
            }
        })
        .collect();

    out.sort_by_key(|a| std::cmp::Reverse(a.total_damage));
    out.truncate(3);
    out
}

/// Parse an SGP `DETAILS` (or unwrapped LCU `/game-timelines/{gameId}`) timeline payload into
/// a compact, AI/UI-friendly v2 `TimelineSummary`.
pub fn parse_sgp_timeline(raw: &Value) -> CoreResult<TimelineSummary> {
    let json = raw.get("json").unwrap_or(raw);
    let frame_interval = as_i64(json.get("frameInterval")).max(60_000);

    let mut pid_to_puuid: BTreeMap<i64, String> = BTreeMap::new();
    if let Some(parts) = json.get("participants").and_then(|v| v.as_array()) {
        for p in parts {
            let pid = as_i64(p.get("participantId"));
            let puuid = as_str(p.get("puuid"));
            if pid > 0 && !puuid.is_empty() {
                pid_to_puuid.insert(pid, puuid);
            }
        }
    }

    let raw_frames = json
        .get("frames")
        .and_then(|v| v.as_array())
        .ok_or_else(|| CoreError::InvalidInput("无效时间线数据：缺少 frames 数组".into()))?;
    if raw_frames.is_empty() {
        return Err(CoreError::InvalidInput("无效时间线数据：frames 为空".into()));
    }

    let mut frames = Vec::with_capacity(raw_frames.len());
    let mut key_events = Vec::new();
    let mut item_events: Vec<TimelineItemEvent> = Vec::new();
    let mut ward_events: Vec<TimelineWardEvent> = Vec::new();
    let mut level_events: Vec<TimelineLevelEvent> = Vec::new();

    for (idx, frame) in raw_frames.iter().enumerate() {
            let timestamp_ms = as_i64(frame.get("timestamp"));
            let minute = idx as i64;
            let mut blue_gold = 0i64;
            let mut red_gold = 0i64;
            let mut p_points = Vec::new();

            if let Some(pf_map) = frame.get("participantFrames").and_then(|v| v.as_object()) {
                for (key_str, pf) in pf_map {
                    let mut pid = as_i64(pf.get("participantId"));
                    if pid <= 0 {
                        pid = key_str.parse::<i64>().unwrap_or(0);
                    }
                    let total_gold = as_i64(pf.get("totalGold"));
                    let current_gold = as_i64(pf.get("currentGold"));
                    let xp = as_i64(pf.get("xp"));
                    let level = as_i64(pf.get("level"));
                    let lane_cs = as_i64(pf.get("minionsKilled"));
                    let jungle_cs = as_i64(pf.get("jungleMinionsKilled"));
                    let cs = lane_cs + jungle_cs;
                    let dmg_stats = pf.get("damageStats");
                    let dmg = as_i64(
                        dmg_stats.and_then(|d| d.get("totalDamageDoneToChampions")),
                    );
                    let dmg_taken = as_i64(
                        dmg_stats.and_then(|d| d.get("totalDamageTaken")),
                    );
                    let pos = pf.get("position");
                    let x = pos.and_then(|p| p.get("x")).map(|v| as_i64(Some(v)));
                    let y = pos.and_then(|p| p.get("y")).map(|v| as_i64(Some(v)));

                    if (1..=5).contains(&pid) {
                        blue_gold += total_gold;
                    } else if (6..=10).contains(&pid) {
                        red_gold += total_gold;
                    }

                    p_points.push(TimelineParticipantPoint {
                        participant_id: pid,
                        puuid: pid_to_puuid.get(&pid).cloned().unwrap_or_default(),
                        total_gold,
                        current_gold,
                        xp,
                        level,
                        cs,
                        lane_cs,
                        jungle_cs,
                        damage_to_champs: dmg,
                        damage_taken: dmg_taken,
                        x,
                        y,
                    });
                }
                p_points.sort_by_key(|p| p.participant_id);
            }

            frames.push(TimelineFrameSummary {
                minute,
                timestamp_ms,
                blue_gold,
                red_gold,
                gold_diff_blue: blue_gold - red_gold,
                participants: p_points,
            });

            if let Some(events) = frame.get("events").and_then(|v| v.as_array()) {
                for ev in events {
                    let ev_type = as_str(ev.get("type"));
                    let ts = as_i64(ev.get("timestamp"));

                    match ev_type.as_str() {
                        "CHAMPION_KILL"
                        | "CHAMPION_SPECIAL_KILL"
                        | "ELITE_MONSTER_KILL"
                        | "BUILDING_KILL"
                        | "TURRET_PLATE_DESTROYED"
                        | "GAME_END" => {
                            let assisting_ids = ev
                                .get("assistingParticipantIds")
                                .and_then(|v| v.as_array())
                                .map(|a| a.iter().map(|x| as_i64(Some(x))).collect())
                                .unwrap_or_default();

                            let pos = ev.get("position");
                            let kill_type = ev
                                .get("killType")
                                .and_then(|v| v.as_str())
                                .filter(|s| !s.is_empty())
                                .map(String::from);
                            let multi_kill_length = ev
                                .get("multiKillLength")
                                .map(|v| as_i64(Some(v)))
                                .filter(|&n| n > 0);
                            let bounty = if ev_type == "CHAMPION_KILL" {
                                ev.get("bounty").map(|v| as_i64(Some(v))).filter(|&n| n > 0)
                            } else {
                                None
                            };
                            let shutdown_bounty = if ev_type == "CHAMPION_KILL" {
                                ev.get("shutdownBounty")
                                    .map(|v| as_i64(Some(v)))
                                    .filter(|&n| n > 0)
                            } else {
                                None
                            };
                            let damage_sources = if ev_type == "CHAMPION_KILL" {
                                aggregate_top_damage_sources(ev)
                            } else {
                                Vec::new()
                            };

                            key_events.push(TimelineKeyEvent {
                                timestamp_ms: ts,
                                event_type: ev_type,
                                killer_id: ev.get("killerId").map(|v| as_i64(Some(v))),
                                victim_id: ev.get("victimId").map(|v| as_i64(Some(v))),
                                assisting_ids,
                                team_id: ev
                                    .get("teamId")
                                    .or_else(|| ev.get("killerTeamId"))
                                    .map(|v| as_i64(Some(v))),
                                monster_type: ev
                                    .get("monsterType")
                                    .and_then(|v| v.as_str())
                                    .map(String::from),
                                monster_sub_type: ev
                                    .get("monsterSubType")
                                    .and_then(|v| v.as_str())
                                    .map(String::from),
                                building_type: ev
                                    .get("buildingType")
                                    .and_then(|v| v.as_str())
                                    .map(String::from),
                                tower_type: ev
                                    .get("towerType")
                                    .and_then(|v| v.as_str())
                                    .map(String::from),
                                lane_type: ev
                                    .get("laneType")
                                    .and_then(|v| v.as_str())
                                    .map(String::from),
                                x: pos.and_then(|p| p.get("x")).map(|v| as_i64(Some(v))),
                                y: pos.and_then(|p| p.get("y")).map(|v| as_i64(Some(v))),
                                kill_type,
                                multi_kill_length,
                                bounty,
                                shutdown_bounty,
                                damage_sources,
                            });
                        }
                        "ITEM_PURCHASED" => {
                            let pid = as_i64(ev.get("participantId"));
                            let item_id = as_i64(ev.get("itemId"));
                            if pid > 0 {
                                if let Some(category) = classify_notable_item(item_id) {
                                    item_events.push(TimelineItemEvent {
                                        timestamp_ms: ts,
                                        participant_id: pid,
                                        item_id,
                                        category: category.to_string(),
                                    });
                                }
                            }
                        }
                        "ITEM_UNDO" => {
                            let pid = as_i64(ev.get("participantId"));
                            let before_id = as_i64(ev.get("beforeId"));
                            let after_id = as_i64(ev.get("afterId"));
                            // Handles both plain buy-undo (afterId == 0) and trinket-swap / upgrade-undo (afterId != 0).
                            // Sell-undo has beforeId == 0 and is safely ignored.
                            if pid > 0 && before_id > 0 && before_id != after_id {
                                if let Some(pos_idx) = item_events
                                    .iter()
                                    .rposition(|ie| ie.participant_id == pid && ie.item_id == before_id)
                                {
                                    item_events.remove(pos_idx);
                                }
                            }
                        }
                        "WARD_PLACED" => {
                            let pid = as_i64(ev.get("creatorId"));
                            let ward_type = as_str(ev.get("wardType"));
                            if pid > 0
                                && !matches!(
                                    ward_type.as_str(),
                                    "UNDEFINED" | "TEEMO_MUSHROOM" | "BLUE_TRINKET_SHARD"
                                )
                            {
                                let pos = ev.get("position");
                                ward_events.push(TimelineWardEvent {
                                    timestamp_ms: ts,
                                    event_type: ev_type,
                                    participant_id: pid,
                                    ward_type,
                                    x: pos.and_then(|p| p.get("x")).map(|v| as_i64(Some(v))),
                                    y: pos.and_then(|p| p.get("y")).map(|v| as_i64(Some(v))),
                                });
                            }
                        }
                        "WARD_KILL" => {
                            let pid = as_i64(ev.get("killerId"));
                            let ward_type = as_str(ev.get("wardType"));
                            if pid > 0 && !matches!(ward_type.as_str(), "UNDEFINED" | "TEEMO_MUSHROOM")
                            {
                                let pos = ev.get("position");
                                ward_events.push(TimelineWardEvent {
                                    timestamp_ms: ts,
                                    event_type: ev_type,
                                    participant_id: pid,
                                    ward_type,
                                    x: pos.and_then(|p| p.get("x")).map(|v| as_i64(Some(v))),
                                    y: pos.and_then(|p| p.get("y")).map(|v| as_i64(Some(v))),
                                });
                            }
                        }
                        "LEVEL_UP" => {
                            let pid = as_i64(ev.get("participantId"));
                            let level = as_i64(ev.get("level"));
                            if pid > 0 && matches!(level, 6 | 11 | 16) {
                                level_events.push(TimelineLevelEvent {
                                    timestamp_ms: ts,
                                    participant_id: pid,
                                    level,
                                });
                            }
                        }
                        _ => {}
                    }
                }
            }
        }

    Ok(TimelineSummary {
        schema_version: TIMELINE_SCHEMA_VERSION,
        frame_interval,
        frames,
        key_events,
        item_events,
        ward_events,
        level_events,
    })
}
