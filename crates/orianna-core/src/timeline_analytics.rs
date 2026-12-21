//! Structured, low-token semantic extraction engine for League of Legends timelines.
//!
//! Transforms raw per-minute `TimelineSummary` frames and event streams into compact,
//! precomputed slices (Overview, Laning 5/10/14m, Objective Fight Clusters, Gold Turning
//! Points Top 3, and Player Pacing/Death Diagnosis) shared by Orianna Desktop, Orianna Hub,
//! Web Portal/ShareView, and AstrBot LLM tools.

use serde::{Deserialize, Serialize};
use std::cmp::Reverse;
use std::collections::{BTreeMap, HashMap, HashSet};

use crate::models::{
    MatchFullDetail, ParticipantRecord, TimelineDamageSource, TimelineFrameSummary,
    TimelineKeyEvent, TimelineParticipantPoint, TimelineSummary,
};

const OBJECTIVE_WINDOW_MS: i64 = 45_000;
const PRE_FIGHT_VISION_WINDOW_MS: i64 = 60_000;
const PRE_FIGHT_ITEM_WINDOW_MS: i64 = 180_000;
const POST_FIGHT_STRUCTURE_WINDOW_MS: i64 = 60_000;
const OBJECTIVE_CLUSTER_MERGE_MS: i64 = 45_000;
const OBJECTIVE_PIT_RADIUS: f64 = 4500.0;
const FIGHT_CHAIN_RADIUS: f64 = 3200.0;
const UNSPENT_GOLD_FIGHT_THRESHOLD: i64 = 1300;
const UNSPENT_GOLD_PACE_THRESHOLD: i64 = 1600;
const LANING_END_MS: i64 = 14 * 60_000;

pub fn format_mm_ss(timestamp_ms: i64) -> String {
    let total_sec = (timestamp_ms.max(0)) / 1000;
    let mins = total_sec / 60;
    let secs = total_sec % 60;
    format!("{:02}:{:02}", mins, secs)
}

pub fn classify_map_zone(x: Option<i64>, y: Option<i64>, map_id: i64) -> String {
    let (Some(x), Some(y)) = (x, y) else {
        return String::new();
    };
    if map_id == 12 {
        let diag = x + y;
        if diag < 9000 {
            return "蓝方半场".to_string();
        } else if diag > 16500 {
            return "红方半场".to_string();
        }
        return "嚎哭深渊中段".to_string();
    }
    if map_id != 11 {
        return String::new();
    }

    let dist = |ax: i64, ay: i64| -> f64 {
        let dx = (x - ax) as f64;
        let dy = (y - ay) as f64;
        (dx * dx + dy * dy).sqrt()
    };

    if dist(5007, 10471) <= 2100.0 {
        return "大龙坑/上河道".to_string();
    }
    if dist(9866, 4414) <= 2100.0 {
        return "小龙坑/下河道".to_string();
    }
    if x < 3600 && y < 3600 {
        return "蓝方高地".to_string();
    }
    if x > 11200 && y > 11200 {
        return "红方高地".to_string();
    }
    if (x < 3300 && y > 4000) || (y > 11500 && x < 10800) {
        return "上路".to_string();
    }
    if (y < 3300 && x > 4000) || (x > 11500 && y < 10800) {
        return "下路".to_string();
    }
    if (x - y).abs() <= 1900 && (3800..=11000).contains(&x) && (3800..=11000).contains(&y) {
        return "中路".to_string();
    }

    let sum = x + y;
    if (13500..=16100).contains(&sum) {
        return if y > x {
            "上河道".to_string()
        } else {
            "下河道".to_string()
        };
    }
    if sum < 13500 {
        if y > x {
            "蓝方上半野区".to_string()
        } else {
            "蓝方下半野区".to_string()
        }
    } else if y > x {
        "红方上半野区".to_string()
    } else {
        "红方下半野区".to_string()
    }
}

pub fn monster_label_zh(monster_type: Option<&str>, sub_type: Option<&str>) -> String {
    let m = monster_type.unwrap_or("").to_uppercase();
    let s = sub_type.unwrap_or("").to_uppercase();
    match m.as_str() {
        "BARON_NASHOR" => "纳什男爵".to_string(),
        "RIFTHERALD" => "峡谷先锋".to_string(),
        "HORDE" => "虚空巢虫".to_string(),
        "ATAKHAN" => match s.as_str() {
            "VORACIOUS" | "ATAKHAN_VORACIOUS" => "渴血厄塔汗".to_string(),
            "RUINOUS" | "ATAKHAN_RUINOUS" => "灭世厄塔汗".to_string(),
            _ => "厄塔汗".to_string(),
        },
        "DRAGON" => match s.as_str() {
            "ELDER_DRAGON" => "远古巨龙".to_string(),
            "FIRE_DRAGON" => "炼狱亚龙".to_string(),
            "WATER_DRAGON" => "海洋亚龙".to_string(),
            "EARTH_DRAGON" => "山脉亚龙".to_string(),
            "AIR_DRAGON" => "云端亚龙".to_string(),
            "HEXTECH_DRAGON" => "海克斯亚龙".to_string(),
            "CHEMTECH_DRAGON" => "炼金亚龙".to_string(),
            _ => "元素亚龙".to_string(),
        },
        "" => "史诗野怪".to_string(),
        other => other.to_string(),
    }
}

fn lane_label_zh(lane_type: Option<&str>) -> &'static str {
    match lane_type.unwrap_or("").to_uppercase().as_str() {
        "TOP_LANE" | "TOP" => "上路",
        "MID_LANE" | "MIDDLE" | "MID" => "中路",
        "BOT_LANE" | "BOTTOM" | "BOT" => "下路",
        _ => "",
    }
}

fn lane_key_short(lane_type: Option<&str>) -> &'static str {
    match lane_type.unwrap_or("").to_uppercase().as_str() {
        "TOP_LANE" | "TOP" => "TOP",
        "MID_LANE" | "MIDDLE" | "MID" => "MID",
        "BOT_LANE" | "BOTTOM" | "BOT" => "BOT",
        _ => "OTHER",
    }
}

fn building_label_zh(
    event_type: &str,
    building_type: Option<&str>,
    tower_type: Option<&str>,
    lane_type: Option<&str>,
) -> String {
    let lane = lane_label_zh(lane_type);
    if event_type == "TURRET_PLATE_DESTROYED" {
        return if lane.is_empty() {
            "镀层".to_string()
        } else {
            format!("{}镀层", lane)
        };
    }
    let btype = building_type.unwrap_or("").to_uppercase();
    if btype == "INHIBITOR_BUILDING" {
        return format!("{}水晶", lane);
    }
    let tier = match tower_type.unwrap_or("").to_uppercase().as_str() {
        "OUTER_TURRET" => "一塔",
        "INNER_TURRET" => "二塔",
        "BASE_TURRET" => "高地塔",
        "NEXUS_TURRET" => "门牙塔",
        _ => "防御塔",
    };
    format!("{}{}", lane, tier)
}

fn normalize_position(pos: &str) -> &'static str {
    match pos.trim().to_uppercase().as_str() {
        "TOP" => "TOP",
        "JUNGLE" | "JG" => "JUNGLE",
        "MIDDLE" | "MID" => "MIDDLE",
        "BOTTOM" | "BOT" | "ADC" => "BOTTOM",
        "UTILITY" | "SUPPORT" | "SUP" => "UTILITY",
        _ => "",
    }
}

fn position_order(pos: &str) -> usize {
    match pos {
        "TOP" => 0,
        "JUNGLE" => 1,
        "MIDDLE" => 2,
        "BOTTOM" => 3,
        "UTILITY" => 4,
        _ => 9,
    }
}

fn position_label_zh(pos: &str) -> &'static str {
    match normalize_position(pos) {
        "TOP" => "上单",
        "JUNGLE" => "打野",
        "MIDDLE" => "中单",
        "BOTTOM" => "下路",
        "UTILITY" => "辅助",
        _ => "未知分路",
    }
}

// ---------------------------------------------------------------------------
// Public Output Schemas (camelCase JSON, minimal token footprint)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CompactPlayerRef {
    pub pid: i64,
    pub team: i64,
    pub name: String,
    pub champion_id: i64,
    pub champion_name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub position: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CompactDamageSource {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pid: Option<i64>,
    pub source_name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub champion_id: Option<i64>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub champion_name: String,
    pub source_type: String,
    pub total_damage: i64,
    pub physical: i64,
    pub magic: i64,
    #[serde(rename = "trueDamage")]
    pub true_dmg: i64,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub top_spell: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spell_slot: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FirstBloodSlice {
    pub timestamp_ms: i64,
    pub mm_ss: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub killer: Option<CompactPlayerRef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub victim: Option<CompactPlayerRef>,
    pub assists_count: usize,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub zone: String,
    pub solo: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bounty: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GoldExtreme {
    pub minute: i64,
    pub mm_ss: String,
    pub gold_diff_blue: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GoldCurveSample {
    pub minute: i64,
    pub mm_ss: String,
    pub gold_diff_blue: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TurningPointShutdown {
    pub mm_ss: String,
    pub killer_name: String,
    pub victim_name: String,
    pub shutdown_bounty: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TurningPoint {
    pub rank: usize,
    pub start_minute: i64,
    pub end_minute: i64,
    pub start_mm_ss: String,
    pub end_mm_ss: String,
    pub gold_diff_before: i64,
    pub gold_diff_after: i64,
    pub gold_swing_blue: i64,
    pub beneficiary_team: i64,
    pub kills_blue: usize,
    pub kills_red: usize,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub objectives: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub buildings: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub shutdowns: Vec<TurningPointShutdown>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first_death: Option<FirstDeathDetail>,
    pub summary: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TurningPointsSlice {
    pub schema_version: u8,
    pub has_rich_events: bool,
    pub duration_mm_ss: String,
    pub turning_points: Vec<TurningPoint>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LaningCheckpointDiff {
    pub minute: i64,
    pub blue_gold: i64,
    pub red_gold: i64,
    pub gold_diff: i64,
    pub blue_xp: i64,
    pub red_xp: i64,
    pub xp_diff: i64,
    pub blue_cs: i64,
    pub red_cs: i64,
    pub cs_diff: i64,
    pub blue_lane_cs: i64,
    pub blue_jungle_cs: i64,
    pub red_lane_cs: i64,
    pub red_jungle_cs: i64,
    pub blue_level: i64,
    pub red_level: i64,
    pub blue_damage: i64,
    pub red_damage: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LaneMatchupSlice {
    pub position: String,
    pub blue: CompactPlayerRef,
    pub red: CompactPlayerRef,
    pub snapshots: Vec<LaningCheckpointDiff>,
    pub blue_kills_early: usize,
    pub blue_deaths_early: usize,
    pub red_kills_early: usize,
    pub red_deaths_early: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blue_lv6_mm_ss: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub red_lv6_mm_ss: Option<String>,
    pub verdict: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SoloKillDetail {
    pub timestamp_ms: i64,
    pub mm_ss: String,
    pub killer: CompactPlayerRef,
    pub victim: CompactPlayerRef,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub zone: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bounty: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shutdown_bounty: Option<i64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub top_damage_sources: Vec<CompactDamageSource>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlateTakerRow {
    pub pid: i64,
    pub team: i64,
    pub name: String,
    pub champion_id: i64,
    pub champion_name: String,
    pub plates: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct TurretPlateSummary {
    pub blue_total: usize,
    pub red_total: usize,
    pub blue_by_lane: BTreeMap<String, usize>,
    pub red_by_lane: BTreeMap<String, usize>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub top_takers: Vec<PlateTakerRow>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NonSrPlayerCheckpoint {
    pub player: CompactPlayerRef,
    pub gold_at_latest: i64,
    pub xp_at_latest: i64,
    pub cs_at_latest: i64,
    pub damage_at_latest: i64,
    pub level_at_latest: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LaningPhaseSlice {
    pub schema_version: u8,
    pub has_rich_events: bool,
    pub is_summoners_rift: bool,
    pub checkpoints: Vec<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub team_gold_diff_at_14: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first_blood: Option<FirstBloodSlice>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub solo_kills_early: Vec<SoloKillDetail>,
    pub turret_plates: TurretPlateSummary,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lane_matchups: Vec<LaneMatchupSlice>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub early_standings: Vec<NonSrPlayerCheckpoint>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct PreFightVisionActor {
    pub pid: i64,
    pub team: i64,
    pub name: String,
    pub champion_id: i64,
    pub champion_name: String,
    pub placed: usize,
    pub control_wards: usize,
    pub killed: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct PreFightVisionSummary {
    pub blue_wards_placed: usize,
    pub blue_control_wards: usize,
    pub blue_wards_killed: usize,
    pub red_wards_placed: usize,
    pub red_control_wards: usize,
    pub red_wards_killed: usize,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub top_actors: Vec<PreFightVisionActor>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UnspentGoldAlert {
    pub pid: i64,
    pub team: i64,
    pub name: String,
    pub champion_id: i64,
    pub champion_name: String,
    pub current_gold: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PreFightItemSpike {
    pub mm_ss: String,
    pub pid: i64,
    pub team: i64,
    pub name: String,
    pub champion_id: i64,
    pub champion_name: String,
    pub item_id: i64,
    pub category: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FirstDeathDetail {
    pub timestamp_ms: i64,
    pub mm_ss: String,
    pub victim: CompactPlayerRef,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub killer: Option<CompactPlayerRef>,
    pub assists_count: usize,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub zone: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bounty: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shutdown_bounty: Option<i64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub top_damage_sources: Vec<CompactDamageSource>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FightKillBrief {
    pub mm_ss: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub killer_pid: Option<i64>,
    pub killer_name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub killer_champion_id: Option<i64>,
    pub victim_pid: i64,
    pub victim_name: String,
    pub victim_champion_id: i64,
    pub victim_team: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PostFightStructureGain {
    pub mm_ss: String,
    pub team: i64,
    pub label: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub lane_type: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ObjectiveFightCluster {
    pub fight_index: usize,
    pub timestamp_ms: i64,
    pub mm_ss: String,
    pub window_start_mm_ss: String,
    pub window_end_mm_ss: String,
    pub objective_type: String,
    pub objective_label: String,
    pub objective_count: usize,
    pub secured_by_team: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub secured_by_player: Option<CompactPlayerRef>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub split_note: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub zone: String,
    pub contested: bool,
    pub kills_blue: usize,
    pub kills_red: usize,
    pub gold_swing_blue: i64,
    pub blue_completed_items: usize,
    pub red_completed_items: usize,
    pub pre_fight_vision: PreFightVisionSummary,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pre_fight_unspent_gold: Vec<UnspentGoldAlert>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pre_fight_item_spikes: Vec<PreFightItemSpike>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first_death: Option<FirstDeathDetail>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub multi_kills: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub kill_sequence: Vec<FightKillBrief>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub post_fight_structures: Vec<PostFightStructureGain>,
    pub summary: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MajorTeamfightCluster {
    pub start_mm_ss: String,
    pub end_mm_ss: String,
    pub timestamp_ms: i64,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub zone: String,
    pub kills_blue: usize,
    pub kills_red: usize,
    pub gold_swing_blue: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first_death: Option<FirstDeathDetail>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub post_fight_structures: Vec<PostFightStructureGain>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ObjectiveFightsSlice {
    pub schema_version: u8,
    pub has_rich_events: bool,
    pub total_fights: usize,
    pub contested_fights: usize,
    pub fights: Vec<ObjectiveFightCluster>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub major_teamfights: Vec<MajorTeamfightCluster>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ObjectiveFightIndexItem {
    pub fight_index: usize,
    pub mm_ss: String,
    pub objective_type: String,
    pub objective_label: String,
    pub secured_by_team: i64,
    pub kills_blue: usize,
    pub kills_red: usize,
    pub gold_swing_blue: i64,
    pub contested: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TurningPointBrief {
    pub rank: usize,
    pub start_mm_ss: String,
    pub end_mm_ss: String,
    pub gold_swing_blue: i64,
    pub beneficiary_team: i64,
    pub summary: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TimelineOverviewSlice {
    pub schema_version: u8,
    pub has_rich_events: bool,
    pub duration_sec: i64,
    pub duration_mm_ss: String,
    pub total_frames: usize,
    pub gold_curve_compact: Vec<GoldCurveSample>,
    pub max_blue_lead: GoldExtreme,
    pub max_red_lead: GoldExtreme,
    pub final_gold_diff_blue: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first_blood: Option<FirstBloodSlice>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub laning_headline: String,
    pub turning_points_brief: Vec<TurningPointBrief>,
    pub objective_fight_index: Vec<ObjectiveFightIndexItem>,
    pub major_teamfights_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerItemTiming {
    pub timestamp_ms: i64,
    pub mm_ss: String,
    pub item_id: i64,
    pub category: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delta_from_prev_sec: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerLevelMilestone {
    pub level: i64,
    pub timestamp_ms: i64,
    pub mm_ss: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opponent_mm_ss: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub diff_vs_opponent_sec: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PhaseVisionStats {
    pub phase: String,
    pub wards_placed: usize,
    pub control_wards_placed: usize,
    pub wards_killed: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerCheckpoint {
    pub minute: i64,
    pub total_gold: i64,
    pub current_gold: i64,
    pub cs: i64,
    pub lane_cs: i64,
    pub jungle_cs: i64,
    pub cs_per_min: f64,
    pub level: i64,
    pub damage_to_champs: i64,
    pub damage_taken: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gold_diff_vs_opponent: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cs_diff_vs_opponent: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub xp_diff_vs_opponent: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerUnspentAlert {
    pub minute: i64,
    pub mm_ss: String,
    pub current_gold: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerDeathDiagnosis {
    pub index: usize,
    pub timestamp_ms: i64,
    pub mm_ss: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub zone: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub killer: Option<CompactPlayerRef>,
    pub assists_count: usize,
    pub solo_death: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bounty_given: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shutdown_given: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unspent_gold_at_death: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub near_objective: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub top_damage_sources: Vec<CompactDamageSource>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerKeyPlay {
    pub mm_ss: String,
    pub kind: String,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerPacingSlice {
    pub schema_version: u8,
    pub has_rich_events: bool,
    pub player: CompactPlayerRef,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opponent: Option<CompactPlayerRef>,
    pub item_timings: Vec<PlayerItemTiming>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first_core_item_mm_ss: Option<String>,
    pub control_wards_bought: usize,
    pub level_milestones: Vec<PlayerLevelMilestone>,
    pub vision_by_phase: Vec<PhaseVisionStats>,
    pub pre_objective_vision_actions: usize,
    pub total_vision_score: i64,
    pub economy_checkpoints: Vec<PlayerCheckpoint>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unspent_gold_alerts: Vec<PlayerUnspentAlert>,
    pub deaths_breakdown: Vec<PlayerDeathDiagnosis>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub key_plays: Vec<PlayerKeyPlay>,
}

/// Complete compact UI bundle combining all structured timeline slices for Desktop & ShareView.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TimelineAnalysisBundle {
    pub overview: TimelineOverviewSlice,
    pub laning: LaningPhaseSlice,
    pub objectives: ObjectiveFightsSlice,
    pub turning_points: TurningPointsSlice,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player_pacing: Option<PlayerPacingSlice>,
}

// ---------------------------------------------------------------------------
// Internal Context & Resolution Helpers
// ---------------------------------------------------------------------------

struct MatchCtx<'a> {
    detail: &'a MatchFullDetail,
    timeline: &'a TimelineSummary,
    by_pid: BTreeMap<i64, &'a ParticipantRecord>,
    by_puuid: HashMap<&'a str, i64>,
    pid_team: HashMap<i64, i64>,
    map_id: i64,
    has_rich_events: bool,
}

impl<'a> MatchCtx<'a> {
    fn new(detail: &'a MatchFullDetail) -> Option<Self> {
        let timeline = detail.timeline.as_ref()?;
        let mut by_pid = BTreeMap::new();
        let mut by_puuid = HashMap::new();
        let mut pid_team = HashMap::new();

        for (idx, p) in detail.participants.iter().enumerate() {
            let pid = if p.participant_id > 0 {
                p.participant_id
            } else {
                (idx as i64) + 1
            };
            let team = if p.team_id == 100 || p.team_id == 200 {
                p.team_id
            } else if pid <= 5 {
                100
            } else {
                200
            };
            by_pid.insert(pid, p);
            if !p.puuid.is_empty() {
                by_puuid.insert(p.puuid.as_str(), pid);
            }
            pid_team.insert(pid, team);
        }

        // Also map puuids from timeline frames if any participant record missed participant_id
        for frame in &timeline.frames {
            for pt in &frame.participants {
                if pt.participant_id > 0 && !pt.puuid.is_empty() {
                    by_puuid.entry(pt.puuid.as_str()).or_insert(pt.participant_id);
                }
                if pt.participant_id > 0 {
                    pid_team
                        .entry(pt.participant_id)
                        .or_insert_with(|| if pt.participant_id <= 5 { 100 } else { 200 });
                }
            }
        }

        let map_id = if detail.match_info.map_id > 0 {
            detail.match_info.map_id
        } else if matches!(detail.match_info.queue_id, 450 | 2400)
            || detail.match_info.game_mode.eq_ignore_ascii_case("ARAM")
            || detail.match_info.game_mode.eq_ignore_ascii_case("KIWI")
        {
            12
        } else {
            11
        };

        let has_rich_events = timeline.schema_version >= 2
            || !timeline.item_events.is_empty()
            || !timeline.ward_events.is_empty()
            || !timeline.level_events.is_empty()
            || timeline
                .frames
                .iter()
                .any(|f| f.participants.iter().any(|p| p.x.is_some() || p.current_gold > 0));

        Some(Self {
            detail,
            timeline,
            by_pid,
            by_puuid,
            pid_team,
            map_id,
            has_rich_events,
        })
    }

    fn team_of(&self, pid: i64) -> Option<i64> {
        if let Some(&t) = self.pid_team.get(&pid) {
            return Some(t);
        }
        if (1..=5).contains(&pid) {
            Some(100)
        } else if (6..=10).contains(&pid) {
            Some(200)
        } else {
            None
        }
    }

    fn player_ref(&self, pid: i64) -> Option<CompactPlayerRef> {
        if pid <= 0 {
            return None;
        }
        if let Some(p) = self.by_pid.get(&pid) {
            let name = if !p.riot_id_game_name.is_empty() {
                p.riot_id_game_name.clone()
            } else if !p.summoner_name.is_empty() {
                p.summoner_name.clone()
            } else if !p.champion_name.is_empty() {
                p.champion_name.clone()
            } else {
                format!("玩家#{}", pid)
            };
            let pos = normalize_position(&p.position);
            let pos_final = if !pos.is_empty() {
                pos
            } else {
                normalize_position(&p.individual_position)
            };
            return Some(CompactPlayerRef {
                pid,
                team: self.team_of(pid).unwrap_or(100),
                name,
                champion_id: p.champion_id,
                champion_name: p.champion_name.clone(),
                position: pos_final.to_string(),
            });
        }
        Some(CompactPlayerRef {
            pid,
            team: self.team_of(pid).unwrap_or(100),
            name: format!("玩家#{}", pid),
            champion_id: 0,
            champion_name: String::new(),
            position: String::new(),
        })
    }

    fn resolve_pid_for_puuid(&self, puuid: &str) -> Option<i64> {
        let trimmed = puuid.trim();
        if trimmed.is_empty() {
            return None;
        }
        self.by_puuid.get(trimmed).copied()
    }

    fn resolve_monster_killer_team(&self, ev: &TimelineKeyEvent) -> i64 {
        if let Some(kid) = ev.killer_id {
            if let Some(t) = self.team_of(kid) {
                return t;
            }
        }
        match ev.team_id {
            Some(100) => 100,
            Some(200) => 200,
            _ => 0,
        }
    }

    /// For `BUILDING_KILL` and `TURRET_PLATE_DESTROYED`, Riot's `teamId` is the tower OWNER
    /// (losing team), whereas `killerId` (when > 0) is the champion who destroyed it.
    fn resolve_structure_destroyer_team(&self, ev: &TimelineKeyEvent) -> Option<i64> {
        if let Some(kid) = ev.killer_id {
            if let Some(t) = self.team_of(kid) {
                return Some(t);
            }
        }
        match ev.team_id {
            Some(100) => Some(200),
            Some(200) => Some(100),
            _ => None,
        }
    }

    fn format_damage_sources(&self, sources: &[TimelineDamageSource]) -> Vec<CompactDamageSource> {
        sources
            .iter()
            .take(3)
            .map(|s| {
                if let Some(pid) = s.participant_id.filter(|&id| id > 0) {
                    if let Some(pr) = self.player_ref(pid) {
                        return CompactDamageSource {
                            pid: Some(pid),
                            source_name: pr.name,
                            champion_id: if pr.champion_id > 0 {
                                Some(pr.champion_id)
                            } else {
                                None
                            },
                            champion_name: pr.champion_name,
                            source_type: "CHAMPION".to_string(),
                            total_damage: s.total_damage,
                            physical: s.physical_damage,
                            magic: s.magic_damage,
                            true_dmg: s.true_damage,
                            top_spell: s.top_spell.clone(),
                            spell_slot: s.spell_slot,
                        };
                    }
                }
                let stype = if !s.source_type.is_empty() {
                    s.source_type.clone()
                } else {
                    "OTHER".to_string()
                };
                let label = match stype.as_str() {
                    "TOWER" => "防御塔".to_string(),
                    "MINION" => "小兵".to_string(),
                    "MONSTER" => "野怪".to_string(),
                    _ if !s.source_name.is_empty() => s.source_name.clone(),
                    _ => "环境伤害".to_string(),
                };
                CompactDamageSource {
                    pid: None,
                    source_name: label,
                    champion_id: None,
                    champion_name: String::new(),
                    source_type: stype,
                    total_damage: s.total_damage,
                    physical: s.physical_damage,
                    magic: s.magic_damage,
                    true_dmg: s.true_damage,
                    top_spell: s.top_spell.clone(),
                    spell_slot: s.spell_slot,
                }
            })
            .collect()
    }

    fn is_summoners_rift_with_roles(&self) -> bool {
        if self.map_id == 12 {
            return false;
        }
        let roles_count = self
            .by_pid
            .values()
            .filter(|p| {
                !normalize_position(&p.position).is_empty()
                    || !normalize_position(&p.individual_position).is_empty()
            })
            .count();
        roles_count >= 6
    }

    fn find_lane_opponent_pid(&self, pid: i64) -> Option<i64> {
        let me = self.player_ref(pid)?;
        if me.position.is_empty() {
            return None;
        }
        let enemy_team = if me.team == 100 { 200 } else { 100 };
        for &other_pid in self.by_pid.keys() {
            if other_pid == pid {
                continue;
            }
            if let Some(other) = self.player_ref(other_pid) {
                if other.team == enemy_team && other.position == me.position {
                    return Some(other_pid);
                }
            }
        }
        None
    }

    fn duration_ms(&self) -> i64 {
        let from_match = self.detail.match_info.game_duration * 1000;
        let from_frames = self
            .timeline
            .frames
            .last()
            .map(|f| f.timestamp_ms)
            .unwrap_or(0);
        from_match.max(from_frames)
    }

    fn find_frame_near_minute(&self, target_min: i64) -> Option<&'a TimelineFrameSummary> {
        let target_ms = target_min * 60_000;
        let best_by_ts = self
            .timeline
            .frames
            .iter()
            .min_by_key(|f| (f.timestamp_ms - target_ms).abs());
        if let Some(f) = best_by_ts {
            if (f.timestamp_ms - target_ms).abs() <= 45_000 {
                return Some(f);
            }
        }
        self.timeline.frames.iter().find(|f| f.minute == target_min)
    }

    fn find_frame_at_or_before(&self, ts_ms: i64) -> Option<&'a TimelineFrameSummary> {
        self.timeline
            .frames
            .iter()
            .rev()
            .find(|f| f.timestamp_ms <= ts_ms)
            .or_else(|| self.timeline.frames.first())
    }

    fn find_frame_at_or_after(&self, ts_ms: i64) -> Option<&'a TimelineFrameSummary> {
        self.timeline
            .frames
            .iter()
            .find(|f| f.timestamp_ms >= ts_ms)
            .or_else(|| self.timeline.frames.last())
    }

    fn participant_point(
        frame: &TimelineFrameSummary,
        pid: i64,
    ) -> Option<&TimelineParticipantPoint> {
        frame.participants.iter().find(|p| p.participant_id == pid)
    }

    fn find_level_time_ms(&self, pid: i64, level: i64) -> Option<i64> {
        if let Some(ev) = self
            .timeline
            .level_events
            .iter()
            .find(|e| e.participant_id == pid && e.level == level)
        {
            return Some(ev.timestamp_ms);
        }
        // Fallback for legacy v1 timelines: first frame where participant reached `level`
        self.timeline.frames.iter().find_map(|f| {
            Self::participant_point(f, pid)
                .filter(|pt| pt.level >= level)
                .map(|_| f.timestamp_ms)
        })
    }

    fn find_first_blood(&self) -> Option<FirstBloodSlice> {
        let fb_special = self.timeline.key_events.iter().find(|e| {
            e.event_type == "CHAMPION_SPECIAL_KILL"
                && e.kill_type.as_deref() == Some("KILL_FIRST_BLOOD")
        });

        let kill_ev = if let Some(fb) = fb_special {
            let ts = fb.timestamp_ms;
            let fb_killer = fb.killer_id.filter(|&id| id > 0);
            self.timeline
                .key_events
                .iter()
                .filter(|e| e.event_type == "CHAMPION_KILL" && e.killer_id.is_some_and(|id| id > 0))
                .min_by_key(|e| {
                    let killer_mismatch = i64::from(fb_killer.is_some() && e.killer_id != fb_killer);
                    (killer_mismatch, (e.timestamp_ms - ts).abs())
                })
        } else {
            // Executions (killerId == 0) do not grant First Blood in League of Legends.
            self.timeline
                .key_events
                .iter()
                .find(|e| e.event_type == "CHAMPION_KILL" && e.killer_id.is_some_and(|id| id > 0))
        }?;

        let killer = kill_ev.killer_id.and_then(|id| self.player_ref(id));
        let victim = kill_ev.victim_id.and_then(|id| self.player_ref(id));
        let solo = killer.is_some() && kill_ev.assisting_ids.is_empty();
        Some(FirstBloodSlice {
            timestamp_ms: kill_ev.timestamp_ms,
            mm_ss: format_mm_ss(kill_ev.timestamp_ms),
            killer,
            victim,
            assists_count: kill_ev.assisting_ids.len(),
            zone: classify_map_zone(kill_ev.x, kill_ev.y, self.map_id),
            solo,
            bounty: kill_ev.bounty,
        })
    }

    fn build_first_death_detail(&self, kill_ev: &TimelineKeyEvent) -> Option<FirstDeathDetail> {
        let victim = kill_ev.victim_id.and_then(|id| self.player_ref(id))?;
        let killer = kill_ev.killer_id.and_then(|id| self.player_ref(id));
        Some(FirstDeathDetail {
            timestamp_ms: kill_ev.timestamp_ms,
            mm_ss: format_mm_ss(kill_ev.timestamp_ms),
            victim,
            killer,
            assists_count: kill_ev.assisting_ids.len(),
            zone: classify_map_zone(kill_ev.x, kill_ev.y, self.map_id),
            bounty: kill_ev.bounty,
            shutdown_bounty: kill_ev.shutdown_bounty,
            top_damage_sources: self.format_damage_sources(&kill_ev.damage_sources),
        })
    }
}

fn coords_dist(ax: i64, ay: i64, bx: i64, by: i64) -> f64 {
    let dx = (ax - bx) as f64;
    let dy = (ay - by) as f64;
    (dx * dx + dy * dy).sqrt()
}

fn default_pit_coords(monster_type: Option<&str>) -> Option<(i64, i64)> {
    match monster_type.unwrap_or("").to_uppercase().as_str() {
        "DRAGON" => Some((9866, 4414)),
        "BARON_NASHOR" | "RIFTHERALD" | "HORDE" => Some((5007, 10471)),
        _ => None,
    }
}

fn compute_gold_swing(ctx: &MatchCtx<'_>, start_ms: i64, end_ms: i64) -> i64 {
    let before = ctx
        .find_frame_at_or_before(start_ms)
        .map(|f| f.gold_diff_blue)
        .unwrap_or(0);
    let after = ctx
        .find_frame_at_or_after(end_ms)
        .map(|f| f.gold_diff_blue)
        .unwrap_or(before);
    after - before
}

fn team_name_zh(team: i64) -> &'static str {
    match team {
        100 => "蓝方",
        200 => "红方",
        _ => "中立",
    }
}

// ---------------------------------------------------------------------------
// Slice 1: Turning Points Top 3
// ---------------------------------------------------------------------------

pub fn analyze_turning_points(detail: &MatchFullDetail) -> Option<TurningPointsSlice> {
    let ctx = MatchCtx::new(detail)?;
    let frames = &ctx.timeline.frames;
    let duration_mm_ss = format_mm_ss(ctx.duration_ms());

    if frames.len() < 2 {
        return Some(TurningPointsSlice {
            schema_version: ctx.timeline.schema_version,
            has_rich_events: ctx.has_rich_events,
            duration_mm_ss,
            turning_points: Vec::new(),
        });
    }

    struct Candidate {
        i: usize,
        j: usize,
        swing: i64,
        score: i64,
    }

    let mut cands = Vec::new();
    for i in 0..frames.len() {
        for span in 1..=3 {
            let j = i + span;
            if j >= frames.len() {
                break;
            }
            let swing = frames[j].gold_diff_blue - frames[i].gold_diff_blue;
            let abs_swing = swing.abs();
            if abs_swing < 400 {
                continue;
            }
            // Slight penalty for wider spans so tight 1-2m fights win over padded 3m spans
            let score = abs_swing - ((span as i64 - 1) * 180);
            cands.push(Candidate { i, j, swing, score });
        }
    }

    cands.sort_by(|a, b| b.score.cmp(&a.score).then_with(|| b.swing.abs().cmp(&a.swing.abs())));

    let mut chosen: Vec<Candidate> = Vec::new();
    for c in cands {
        if chosen.len() >= 3 {
            break;
        }
        let overlaps = chosen
            .iter()
            .any(|prev| !(c.j <= prev.i || prev.j <= c.i));
        if overlaps {
            continue;
        }
        if !chosen.is_empty() && c.swing.abs() < 800 {
            continue;
        }
        chosen.push(c);
    }

    chosen.sort_by_key(|a| Reverse(a.swing.abs()));

    let mut turning_points = Vec::with_capacity(chosen.len());
    for (idx, c) in chosen.into_iter().enumerate() {
        let f_start = &frames[c.i];
        let f_end = &frames[c.j];
        let start_ms = f_start.timestamp_ms;
        let end_ms = f_end.timestamp_ms;
        let beneficiary = if c.swing >= 0 { 100 } else { 200 };

        let mut kills_blue = 0usize;
        let mut kills_red = 0usize;
        let mut objectives: Vec<String> = Vec::new();
        let mut buildings: Vec<String> = Vec::new();
        let mut shutdowns: Vec<TurningPointShutdown> = Vec::new();
        let mut first_kill_in_window: Option<&TimelineKeyEvent> = None;

        for ev in &ctx.timeline.key_events {
            if ev.timestamp_ms < start_ms || ev.timestamp_ms > end_ms {
                continue;
            }
            match ev.event_type.as_str() {
                "CHAMPION_KILL" => {
                    if first_kill_in_window.is_none() {
                        first_kill_in_window = Some(ev);
                    }
                    if let Some(kid) = ev.killer_id {
                        match ctx.team_of(kid) {
                            Some(100) => kills_blue += 1,
                            Some(200) => kills_red += 1,
                            _ => {}
                        }
                    }
                    if let Some(sd) = ev.shutdown_bounty {
                        if sd >= 300 {
                            let kname = ev
                                .killer_id
                                .and_then(|id| ctx.player_ref(id))
                                .map(|p| p.name)
                                .unwrap_or_else(|| "未知".to_string());
                            let vname = ev
                                .victim_id
                                .and_then(|id| ctx.player_ref(id))
                                .map(|p| p.name)
                                .unwrap_or_else(|| "未知".to_string());
                            shutdowns.push(TurningPointShutdown {
                                mm_ss: format_mm_ss(ev.timestamp_ms),
                                killer_name: kname,
                                victim_name: vname,
                                shutdown_bounty: sd,
                            });
                        }
                    }
                }
                "ELITE_MONSTER_KILL" => {
                    let t = ctx.resolve_monster_killer_team(ev);
                    let lbl = monster_label_zh(
                        ev.monster_type.as_deref(),
                        ev.monster_sub_type.as_deref(),
                    );
                    objectives.push(format!(
                        "{} {}拿下{}",
                        format_mm_ss(ev.timestamp_ms),
                        team_name_zh(t),
                        lbl
                    ));
                }
                "BUILDING_KILL" => {
                    if let Some(t) = ctx.resolve_structure_destroyer_team(ev) {
                        let lbl = building_label_zh(
                            &ev.event_type,
                            ev.building_type.as_deref(),
                            ev.tower_type.as_deref(),
                            ev.lane_type.as_deref(),
                        );
                        buildings.push(format!(
                            "{} {}推掉{}",
                            format_mm_ss(ev.timestamp_ms),
                            team_name_zh(t),
                            lbl
                        ));
                    }
                }
                _ => {}
            }
        }

        let start_mm_ss = format_mm_ss(start_ms);
        let end_mm_ss = format_mm_ss(end_ms);
        let mut cause_parts = Vec::new();
        if kills_blue + kills_red > 0 {
            cause_parts.push(format!("击杀 {}-{}", kills_blue, kills_red));
        }
        if !objectives.is_empty() {
            cause_parts.push(objectives.join("、"));
        }
        if !buildings.is_empty() {
            let b_preview: Vec<&str> = buildings.iter().take(2).map(|s| s.as_str()).collect();
            cause_parts.push(b_preview.join("、"));
        }
        let cause_str = if cause_parts.is_empty() {
            "兵线与野区发育拉差".to_string()
        } else {
            cause_parts.join("，")
        };

        let before_side = if beneficiary == 100 {
            f_start.gold_diff_blue
        } else {
            -f_start.gold_diff_blue
        };
        let after_side = if beneficiary == 100 {
            f_end.gold_diff_blue
        } else {
            -f_end.gold_diff_blue
        };
        let swing_verb = if before_side < -300 && after_side > 300 {
            "经济反超"
        } else if before_side < -300 {
            "追回经济"
        } else if before_side >= 300 {
            "经济拉大"
        } else {
            "建立经济优势"
        };

        let summary = format!(
            "{}-{} {}{} +{}：{}",
            start_mm_ss,
            end_mm_ss,
            team_name_zh(beneficiary),
            swing_verb,
            c.swing.abs(),
            cause_str
        );

        turning_points.push(TurningPoint {
            rank: idx + 1,
            start_minute: f_start.minute,
            end_minute: f_end.minute,
            start_mm_ss,
            end_mm_ss,
            gold_diff_before: f_start.gold_diff_blue,
            gold_diff_after: f_end.gold_diff_blue,
            gold_swing_blue: c.swing,
            beneficiary_team: beneficiary,
            kills_blue,
            kills_red,
            objectives,
            buildings,
            shutdowns,
            first_death: first_kill_in_window.and_then(|k| ctx.build_first_death_detail(k)),
            summary,
        });
    }

    Some(TurningPointsSlice {
        schema_version: ctx.timeline.schema_version,
        has_rich_events: ctx.has_rich_events,
        duration_mm_ss,
        turning_points,
    })
}

// ---------------------------------------------------------------------------
// Slice 2: Laning Phase (5 / 10 / 14 min)
// ---------------------------------------------------------------------------

pub fn analyze_laning_phase(
    detail: &MatchFullDetail,
    target_puuid: Option<&str>,
    position_filter: Option<&str>,
) -> Option<LaningPhaseSlice> {
    let ctx = MatchCtx::new(detail)?;
    let is_sr = ctx.is_summoners_rift_with_roles();

    let mut checkpoints = Vec::new();
    for m in [5i64, 10, 14] {
        if ctx.find_frame_near_minute(m).is_some() {
            checkpoints.push(m);
        }
    }

    let team_gold_diff_at_14 = ctx
        .find_frame_near_minute(14)
        .or_else(|| checkpoints.last().and_then(|&m| ctx.find_frame_near_minute(m)))
        .map(|f| f.gold_diff_blue);

    let first_blood = ctx.find_first_blood();

    // Solo kills before 14:00
    let mut solo_kills_early = Vec::new();
    for ev in &ctx.timeline.key_events {
        if ev.event_type != "CHAMPION_KILL" || ev.timestamp_ms > LANING_END_MS {
            continue;
        }
        if !ev.assisting_ids.is_empty() {
            continue;
        }
        let (Some(killer), Some(victim)) = (
            ev.killer_id.and_then(|id| ctx.player_ref(id)),
            ev.victim_id.and_then(|id| ctx.player_ref(id)),
        ) else {
            continue;
        };
        if killer.team == victim.team {
            continue;
        }
        solo_kills_early.push(SoloKillDetail {
            timestamp_ms: ev.timestamp_ms,
            mm_ss: format_mm_ss(ev.timestamp_ms),
            killer,
            victim,
            zone: classify_map_zone(ev.x, ev.y, ctx.map_id),
            bounty: ev.bounty,
            shutdown_bounty: ev.shutdown_bounty,
            top_damage_sources: ctx.format_damage_sources(&ev.damage_sources),
        });
    }

    // Turret plates summary
    let mut plates = TurretPlateSummary::default();
    let mut plate_by_pid: HashMap<i64, usize> = HashMap::new();
    for ev in &ctx.timeline.key_events {
        if ev.event_type != "TURRET_PLATE_DESTROYED" {
            continue;
        }
        let Some(team) = ctx.resolve_structure_destroyer_team(ev) else {
            continue;
        };
        let lane = lane_key_short(ev.lane_type.as_deref()).to_string();
        if team == 100 {
            plates.blue_total += 1;
            *plates.blue_by_lane.entry(lane).or_insert(0) += 1;
        } else if team == 200 {
            plates.red_total += 1;
            *plates.red_by_lane.entry(lane).or_insert(0) += 1;
        }
        if let Some(kid) = ev.killer_id.filter(|&id| id > 0) {
            *plate_by_pid.entry(kid).or_insert(0) += 1;
        }
    }
    let mut takers: Vec<PlateTakerRow> = plate_by_pid
        .into_iter()
        .filter_map(|(pid, count)| {
            let pr = ctx.player_ref(pid)?;
            Some(PlateTakerRow {
                pid,
                team: pr.team,
                name: pr.name,
                champion_id: pr.champion_id,
                champion_name: pr.champion_name,
                plates: count,
            })
        })
        .collect();
    takers.sort_by_key(|a| Reverse(a.plates));
    takers.truncate(5);
    plates.top_takers = takers;

    // Early kills/deaths per pid before 14:00
    let mut early_k: HashMap<i64, usize> = HashMap::new();
    let mut early_d: HashMap<i64, usize> = HashMap::new();
    for ev in &ctx.timeline.key_events {
        if ev.event_type == "CHAMPION_KILL" && ev.timestamp_ms <= LANING_END_MS {
            if let Some(kid) = ev.killer_id.filter(|&id| id > 0) {
                *early_k.entry(kid).or_insert(0) += 1;
            }
            if let Some(vid) = ev.victim_id.filter(|&id| id > 0) {
                *early_d.entry(vid).or_insert(0) += 1;
            }
        }
    }

    let filter_pid = target_puuid.and_then(|p| ctx.resolve_pid_for_puuid(p));
    let filter_pos = position_filter
        .map(normalize_position)
        .filter(|s| !s.is_empty());

    let mut lane_matchups = Vec::new();
    let mut early_standings = Vec::new();

    if is_sr {
        let mut by_pos: BTreeMap<&'static str, (Option<i64>, Option<i64>)> = BTreeMap::new();
        for &pid in ctx.by_pid.keys() {
            let Some(pr) = ctx.player_ref(pid) else {
                continue;
            };
            let pos = normalize_position(&pr.position);
            if pos.is_empty() {
                continue;
            }
            let entry = by_pos.entry(pos).or_insert((None, None));
            if pr.team == 100 && entry.0.is_none() {
                entry.0 = Some(pid);
            } else if pr.team == 200 && entry.1.is_none() {
                entry.1 = Some(pid);
            }
        }

        let mut pairs: Vec<(&'static str, i64, i64)> = by_pos
            .into_iter()
            .filter_map(|(pos, (b, r))| Some((pos, b?, r?)))
            .collect();
        pairs.sort_by_key(|(pos, _, _)| position_order(pos));

        for (pos, b_pid, r_pid) in pairs {
            if let Some(fp) = filter_pos {
                if pos != fp {
                    continue;
                }
            }
            if let Some(tp) = filter_pid {
                if b_pid != tp && r_pid != tp {
                    continue;
                }
            }

            let (Some(blue), Some(red)) = (ctx.player_ref(b_pid), ctx.player_ref(r_pid)) else {
                continue;
            };

            let mut snapshots = Vec::new();
            for &m in &checkpoints {
                let Some(frame) = ctx.find_frame_near_minute(m) else {
                    continue;
                };
                let (Some(bp), Some(rp)) = (
                    MatchCtx::participant_point(frame, b_pid),
                    MatchCtx::participant_point(frame, r_pid),
                ) else {
                    continue;
                };
                snapshots.push(LaningCheckpointDiff {
                    minute: m,
                    blue_gold: bp.total_gold,
                    red_gold: rp.total_gold,
                    gold_diff: bp.total_gold - rp.total_gold,
                    blue_xp: bp.xp,
                    red_xp: rp.xp,
                    xp_diff: bp.xp - rp.xp,
                    blue_cs: bp.cs,
                    red_cs: rp.cs,
                    cs_diff: bp.cs - rp.cs,
                    blue_lane_cs: bp.lane_cs,
                    blue_jungle_cs: bp.jungle_cs,
                    red_lane_cs: rp.lane_cs,
                    red_jungle_cs: rp.jungle_cs,
                    blue_level: bp.level,
                    red_level: rp.level,
                    blue_damage: bp.damage_to_champs,
                    red_damage: rp.damage_to_champs,
                });
            }

            let verdict = if let Some(last) = snapshots.last() {
                let gd = last.gold_diff;
                if gd >= 1200 {
                    format!("蓝方对线大优(+{}g)", gd)
                } else if gd >= 500 {
                    format!("蓝方小优(+{}g)", gd)
                } else if gd <= -1200 {
                    format!("红方对线大优(+{}g)", -gd)
                } else if gd <= -500 {
                    format!("红方小优(+{}g)", -gd)
                } else {
                    format!("基本均势({:+}g)", gd)
                }
            } else {
                "样本不足".to_string()
            };

            lane_matchups.push(LaneMatchupSlice {
                position: pos.to_string(),
                blue,
                red,
                snapshots,
                blue_kills_early: early_k.get(&b_pid).copied().unwrap_or(0),
                blue_deaths_early: early_d.get(&b_pid).copied().unwrap_or(0),
                red_kills_early: early_k.get(&r_pid).copied().unwrap_or(0),
                red_deaths_early: early_d.get(&r_pid).copied().unwrap_or(0),
                blue_lv6_mm_ss: ctx.find_level_time_ms(b_pid, 6).map(format_mm_ss),
                red_lv6_mm_ss: ctx.find_level_time_ms(r_pid, 6).map(format_mm_ss),
                verdict,
            });
        }
    } else if let Some(frame) = checkpoints
        .last()
        .and_then(|&m| ctx.find_frame_near_minute(m))
        .or_else(|| ctx.timeline.frames.last())
    {
        for pt in &frame.participants {
            if let Some(tp) = filter_pid {
                if pt.participant_id != tp {
                    continue;
                }
            }
            if let Some(pr) = ctx.player_ref(pt.participant_id) {
                early_standings.push(NonSrPlayerCheckpoint {
                    player: pr,
                    gold_at_latest: pt.total_gold,
                    xp_at_latest: pt.xp,
                    cs_at_latest: pt.cs,
                    damage_at_latest: pt.damage_to_champs,
                    level_at_latest: pt.level,
                });
            }
        }
        early_standings.sort_by_key(|a| Reverse(a.gold_at_latest));
    }

    Some(LaningPhaseSlice {
        schema_version: ctx.timeline.schema_version,
        has_rich_events: ctx.has_rich_events,
        is_summoners_rift: is_sr,
        checkpoints,
        team_gold_diff_at_14,
        first_blood,
        solo_kills_early,
        turret_plates: plates,
        lane_matchups,
        early_standings,
    })
}

// ---------------------------------------------------------------------------
// Slice 3: Objective Fights Clustering (±45s + coords) & Major Teamfights
// ---------------------------------------------------------------------------

struct RawObjectiveGroup<'a> {
    start_ms: i64,
    end_ms: i64,
    monster_type: String,
    monster_sub_type: Option<String>,
    anchor_x: Option<i64>,
    anchor_y: Option<i64>,
    events: Vec<&'a TimelineKeyEvent>,
}

fn match_objective_filter(objective_type: &str, objective_label: &str, filter: &str) -> bool {
    let q = filter.trim().to_uppercase();
    if q.is_empty() || q == "ALL" || q == "全部" {
        return true;
    }
    if objective_type.to_uppercase().contains(&q) || objective_label.contains(filter.trim()) {
        return true;
    }
    match q.as_str() {
        "BARON" | "大龙" | "男爵" | "纳什" => objective_type == "BARON_NASHOR",
        "DRAGON" | "小龙" | "亚龙" | "元素龙" | "远古龙" => objective_type == "DRAGON",
        "HERALD" | "先锋" | "峡谷先锋" => objective_type == "RIFTHERALD",
        "HORDE" | "GRUBS" | "VOIDGRUBS" | "巢虫" | "虚空巢虫" => objective_type == "HORDE",
        "ATAKHAN" | "厄塔汗" => objective_type == "ATAKHAN",
        _ => false,
    }
}

pub fn analyze_objective_fights(
    detail: &MatchFullDetail,
    objective_filter: Option<&str>,
    fight_index_filter: Option<usize>,
) -> Option<ObjectiveFightsSlice> {
    let ctx = MatchCtx::new(detail)?;

    // 1. Collect & merge elite monster kills (e.g. 3 Voidgrubs killed within 45s -> 1 cluster)
    let mut monster_evs: Vec<&TimelineKeyEvent> = ctx
        .timeline
        .key_events
        .iter()
        .filter(|e| e.event_type == "ELITE_MONSTER_KILL")
        .collect();
    monster_evs.sort_by_key(|e| e.timestamp_ms);

    let mut groups: Vec<RawObjectiveGroup<'_>> = Vec::new();
    for ev in monster_evs {
        let mtype = ev.monster_type.clone().unwrap_or_default().to_uppercase();
        let coords = match (ev.x, ev.y) {
            (Some(x), Some(y)) => Some((x, y)),
            _ => default_pit_coords(ev.monster_type.as_deref()),
        };

        // Only merge consecutive spawns of the SAME monster type (e.g. 3 Voidgrubs `HORDE`),
        // never across distinct monster types (e.g. Rift Herald + Baron/Atakhan).
        let should_merge = groups.last().is_some_and(|g| {
            let within_time = ev.timestamp_ms - g.end_ms <= OBJECTIVE_CLUSTER_MERGE_MS;
            within_time && !mtype.is_empty() && g.monster_type == mtype
        });

        if should_merge {
            let g = groups.last_mut().unwrap();
            g.end_ms = g.end_ms.max(ev.timestamp_ms);
            g.events.push(ev);
        } else {
            groups.push(RawObjectiveGroup {
                start_ms: ev.timestamp_ms,
                end_ms: ev.timestamp_ms,
                monster_type: mtype,
                monster_sub_type: ev.monster_sub_type.clone(),
                anchor_x: coords.map(|c| c.0),
                anchor_y: coords.map(|c| c.1),
                events: vec![ev],
            });
        }
    }

    // 2. Collect all CHAMPION_KILL events indexed for single-owner assignment
    let all_kills: Vec<(usize, &TimelineKeyEvent)> = ctx
        .timeline
        .key_events
        .iter()
        .enumerate()
        .filter(|(_, e)| e.event_type == "CHAMPION_KILL")
        .collect();

    // Assign each kill to at most one objective cluster (closest valid cluster in space & time).
    let mut cluster_kills: Vec<Vec<(usize, &TimelineKeyEvent)>> = vec![Vec::new(); groups.len()];
    let mut assigned_kill_indices: HashSet<usize> = HashSet::new();

    // Pass 1: Direct pit-radius (or time-only on ARAM / missing coords) assignment to nearest cluster.
    for &(kidx, k) in &all_kills {
        let mut best: Option<(usize, i64)> = None;
        for (g_idx, g) in groups.iter().enumerate() {
            let win_start = g.start_ms - OBJECTIVE_WINDOW_MS;
            let win_end = g.end_ms + OBJECTIVE_WINDOW_MS;
            if k.timestamp_ms < win_start || k.timestamp_ms > win_end {
                continue;
            }
            let time_dist = if k.timestamp_ms < g.start_ms {
                g.start_ms - k.timestamp_ms
            } else if k.timestamp_ms > g.end_ms {
                k.timestamp_ms - g.end_ms
            } else {
                0
            };

            let score = if ctx.map_id != 12 {
                match ((g.anchor_x, g.anchor_y), (k.x, k.y)) {
                    ((Some(ax), Some(ay)), (Some(kx), Some(ky))) => {
                        let d = coords_dist(ax, ay, kx, ky);
                        if d > OBJECTIVE_PIT_RADIUS {
                            continue;
                        }
                        // Prioritize spatial proximity, tie-break with temporal proximity
                        (d as i64) * 1000 + time_dist / 100
                    }
                    _ => time_dist,
                }
            } else {
                time_dist
            };

            if best.is_none_or(|(_, best_score)| score < best_score) {
                best = Some((g_idx, score));
            }
        }
        if let Some((g_idx, _)) = best {
            assigned_kill_indices.insert(kidx);
            cluster_kills[g_idx].push((kidx, k));
        }
    }

    // Pass 2: Chain nearby chase-down kills within FIGHT_CHAIN_RADIUS of already-picked kills.
    if ctx.map_id != 12 && !groups.is_empty() {
        let mut changed = true;
        while changed {
            changed = false;
            for &(kidx, k) in &all_kills {
                if assigned_kill_indices.contains(&kidx) {
                    continue;
                }
                let (Some(kx), Some(ky)) = (k.x, k.y) else {
                    continue;
                };
                let mut best: Option<(usize, f64)> = None;
                for (g_idx, g) in groups.iter().enumerate() {
                    if cluster_kills[g_idx].is_empty() {
                        continue;
                    }
                    let win_start = g.start_ms - OBJECTIVE_WINDOW_MS;
                    let win_end = g.end_ms + OBJECTIVE_WINDOW_MS;
                    if k.timestamp_ms < win_start || k.timestamp_ms > win_end {
                        continue;
                    }
                    let min_d = cluster_kills[g_idx]
                        .iter()
                        .filter_map(|(_, p)| match (p.x, p.y) {
                            (Some(px), Some(py)) => Some(coords_dist(px, py, kx, ky)),
                            _ => None,
                        })
                        .fold(f64::INFINITY, f64::min);
                    if min_d <= FIGHT_CHAIN_RADIUS && best.is_none_or(|(_, bd)| min_d < bd) {
                        best = Some((g_idx, min_d));
                    }
                }
                if let Some((g_idx, _)) = best {
                    assigned_kill_indices.insert(kidx);
                    cluster_kills[g_idx].push((kidx, k));
                    changed = true;
                }
            }
        }
    }

    for list in &mut cluster_kills {
        list.sort_by_key(|(_, k)| k.timestamp_ms);
    }

    // 3. Build rich structured ObjectiveFightCluster for each group
    let mut all_clusters: Vec<ObjectiveFightCluster> = Vec::with_capacity(groups.len());

    for (g_idx, g) in groups.iter().enumerate() {
        let fight_index = g_idx + 1;
        let kills = &cluster_kills[g_idx];
        let win_start = (g.start_ms - OBJECTIVE_WINDOW_MS).max(0);
        let win_end = g.end_ms + OBJECTIVE_WINDOW_MS;

        // Objective ownership (handles split Voidgrubs cleanly, keeping securing player aligned with winning team)
        let mut blue_obj = 0usize;
        let mut red_obj = 0usize;
        let mut last_blue_pid: Option<i64> = None;
        let mut last_red_pid: Option<i64> = None;
        let mut last_any_pid: Option<i64> = None;
        for ev in &g.events {
            let t = ctx.resolve_monster_killer_team(ev);
            let kid = ev.killer_id.filter(|&id| id > 0);
            if t == 100 {
                blue_obj += 1;
                if kid.is_some() {
                    last_blue_pid = kid;
                }
            } else if t == 200 {
                red_obj += 1;
                if kid.is_some() {
                    last_red_pid = kid;
                }
            }
            if kid.is_some() {
                last_any_pid = kid;
            }
        }
        let secured_by_team = if blue_obj > red_obj {
            100
        } else if red_obj > blue_obj {
            200
        } else {
            ctx.resolve_monster_killer_team(g.events.last().unwrap())
        };
        let last_securing_pid = match secured_by_team {
            100 => last_blue_pid.or(last_any_pid),
            200 => last_red_pid.or(last_any_pid),
            _ => last_any_pid,
        };
        let split_note = if blue_obj > 0 && red_obj > 0 {
            format!("蓝方{}/红方{}", blue_obj, red_obj)
        } else {
            String::new()
        };

        let base_label = monster_label_zh(Some(&g.monster_type), g.monster_sub_type.as_deref());
        let objective_label = if g.events.len() > 1 {
            format!("{} ×{}", base_label, g.events.len())
        } else {
            base_label
        };

        // Kills & first death
        let mut kills_blue = 0usize;
        let mut kills_red = 0usize;
        let mut kill_sequence = Vec::new();
        for (_, k) in kills {
            let victim_team = k
                .victim_id
                .and_then(|id| ctx.team_of(id))
                .unwrap_or(0);
            if let Some(kid) = k.killer_id {
                match ctx.team_of(kid) {
                    Some(100) => kills_blue += 1,
                    Some(200) => kills_red += 1,
                    _ => {}
                }
            }
            if let Some(vp) = k.victim_id.and_then(|id| ctx.player_ref(id)) {
                let kp = k.killer_id.and_then(|id| ctx.player_ref(id));
                kill_sequence.push(FightKillBrief {
                    mm_ss: format_mm_ss(k.timestamp_ms),
                    killer_pid: kp.as_ref().map(|p| p.pid),
                    killer_name: kp
                        .as_ref()
                        .map(|p| p.name.clone())
                        .unwrap_or_else(|| "防御塔/野怪".to_string()),
                    killer_champion_id: kp.as_ref().map(|p| p.champion_id),
                    victim_pid: vp.pid,
                    victim_name: vp.name,
                    victim_champion_id: vp.champion_id,
                    victim_team,
                });
            }
        }
        kill_sequence.truncate(10);

        let first_death = kills
            .first()
            .and_then(|(_, k)| ctx.build_first_death_detail(k));

        // Multi-kills inside this fight cluster (spatially consistent with `kills`)
        let mut multi_kills = Vec::new();
        for ev in &ctx.timeline.key_events {
            if ev.event_type == "CHAMPION_SPECIAL_KILL"
                && ev.timestamp_ms >= win_start
                && ev.timestamp_ms <= win_end
                && ev.kill_type.as_deref() == Some("KILL_MULTI")
            {
                let belongs_to_fight = kills.iter().any(|(_, k)| {
                    k.killer_id == ev.killer_id
                        && (k.timestamp_ms - ev.timestamp_ms).abs() <= 2_500
                });
                if !belongs_to_fight {
                    continue;
                }
                let len = ev.multi_kill_length.unwrap_or(0);
                if len >= 2 {
                    let mk = match len {
                        2 => "双杀",
                        3 => "三杀",
                        4 => "四杀",
                        5 => "五杀",
                        _ => "多杀",
                    };
                    let kname = ev
                        .killer_id
                        .and_then(|id| ctx.player_ref(id))
                        .map(|p| p.name)
                        .unwrap_or_else(|| "未知".to_string());
                    multi_kills.push(format!("{} {} {}", format_mm_ss(ev.timestamp_ms), kname, mk));
                }
            }
        }

        // Pre-fight 60s vision prep
        let vision_start = (g.start_ms - PRE_FIGHT_VISION_WINDOW_MS).max(0);
        let mut vision = PreFightVisionSummary::default();
        let mut actor_map: HashMap<i64, (usize, usize, usize)> = HashMap::new();
        for w in &ctx.timeline.ward_events {
            if w.timestamp_ms < vision_start || w.timestamp_ms > g.start_ms {
                continue;
            }
            let Some(team) = ctx.team_of(w.participant_id) else {
                continue;
            };
            let entry = actor_map.entry(w.participant_id).or_insert((0, 0, 0));
            if w.event_type == "WARD_PLACED" {
                let is_ctrl = w.ward_type.eq_ignore_ascii_case("CONTROL_WARD");
                entry.0 += 1;
                if is_ctrl {
                    entry.1 += 1;
                }
                if team == 100 {
                    vision.blue_wards_placed += 1;
                    if is_ctrl {
                        vision.blue_control_wards += 1;
                    }
                } else {
                    vision.red_wards_placed += 1;
                    if is_ctrl {
                        vision.red_control_wards += 1;
                    }
                }
            } else if w.event_type == "WARD_KILL" {
                entry.2 += 1;
                if team == 100 {
                    vision.blue_wards_killed += 1;
                } else {
                    vision.red_wards_killed += 1;
                }
            }
        }
        let mut actors: Vec<PreFightVisionActor> = actor_map
            .into_iter()
            .filter_map(|(pid, (placed, ctrl, killed))| {
                let pr = ctx.player_ref(pid)?;
                Some(PreFightVisionActor {
                    pid,
                    team: pr.team,
                    name: pr.name,
                    champion_id: pr.champion_id,
                    champion_name: pr.champion_name,
                    placed,
                    control_wards: ctrl,
                    killed,
                })
            })
            .collect();
        actors.sort_by(|a, b| {
            (b.control_wards * 2 + b.placed + b.killed)
                .cmp(&(a.control_wards * 2 + a.placed + a.killed))
        });
        actors.truncate(4);
        vision.top_actors = actors;

        // Pre-fight unspent gold alerts & item spikes
        let mut pre_fight_unspent_gold = Vec::new();
        if let Some(frame) = ctx.find_frame_at_or_before(g.start_ms) {
            for pt in &frame.participants {
                if pt.current_gold >= UNSPENT_GOLD_FIGHT_THRESHOLD {
                    if let Some(pr) = ctx.player_ref(pt.participant_id) {
                        pre_fight_unspent_gold.push(UnspentGoldAlert {
                            pid: pr.pid,
                            team: pr.team,
                            name: pr.name,
                            champion_id: pr.champion_id,
                            champion_name: pr.champion_name,
                            current_gold: pt.current_gold,
                        });
                    }
                }
            }
            pre_fight_unspent_gold.sort_by_key(|a| Reverse(a.current_gold));
            pre_fight_unspent_gold.truncate(4);
        }

        let item_win_start = (g.start_ms - PRE_FIGHT_ITEM_WINDOW_MS).max(0);
        let mut pre_fight_item_spikes = Vec::new();
        let mut blue_completed_items = 0usize;
        let mut red_completed_items = 0usize;
        for ie in &ctx.timeline.item_events {
            if ie.timestamp_ms > g.start_ms {
                continue;
            }
            if ie.category == "completed" {
                match ctx.team_of(ie.participant_id) {
                    Some(100) => blue_completed_items += 1,
                    Some(200) => red_completed_items += 1,
                    _ => {}
                }
                if ie.timestamp_ms >= item_win_start {
                    if let Some(pr) = ctx.player_ref(ie.participant_id) {
                        pre_fight_item_spikes.push(PreFightItemSpike {
                            mm_ss: format_mm_ss(ie.timestamp_ms),
                            pid: pr.pid,
                            team: pr.team,
                            name: pr.name,
                            champion_id: pr.champion_id,
                            champion_name: pr.champion_name,
                            item_id: ie.item_id,
                            category: ie.category.clone(),
                        });
                    }
                }
            }
        }
        if pre_fight_item_spikes.len() > 6 {
            let keep_from = pre_fight_item_spikes.len() - 6;
            pre_fight_item_spikes.drain(0..keep_from);
        }

        // Post-fight 60s structure gains
        let post_end = g.end_ms + POST_FIGHT_STRUCTURE_WINDOW_MS;
        let mut post_fight_structures = Vec::new();
        for ev in &ctx.timeline.key_events {
            if ev.timestamp_ms < g.start_ms || ev.timestamp_ms > post_end {
                continue;
            }
            if ev.event_type == "BUILDING_KILL" || ev.event_type == "TURRET_PLATE_DESTROYED" {
                if let Some(team) = ctx.resolve_structure_destroyer_team(ev) {
                    post_fight_structures.push(PostFightStructureGain {
                        mm_ss: format_mm_ss(ev.timestamp_ms),
                        team,
                        label: building_label_zh(
                            &ev.event_type,
                            ev.building_type.as_deref(),
                            ev.tower_type.as_deref(),
                            ev.lane_type.as_deref(),
                        ),
                        lane_type: lane_key_short(ev.lane_type.as_deref()).to_string(),
                    });
                }
            }
        }
        post_fight_structures.truncate(6);

        let gold_swing_blue = compute_gold_swing(&ctx, win_start, post_end);
        let contested = (kills_blue + kills_red) > 0 || !split_note.is_empty();
        let mm_ss = format_mm_ss(g.start_ms);

        let mut sum_bits = vec![format!(
            "{} {}控下{}",
            mm_ss,
            team_name_zh(secured_by_team),
            objective_label
        )];
        if !split_note.is_empty() {
            sum_bits.push(format!("({})", split_note));
        }
        if kills_blue + kills_red > 0 {
            sum_bits.push(format!("团战击杀 {}-{}", kills_blue, kills_red));
        } else {
            sum_bits.push("无爆发击杀".to_string());
        }
        if gold_swing_blue.abs() >= 300 {
            sum_bits.push(format!(
                "经济变化 {:+}",
                gold_swing_blue
            ));
        }
        if !post_fight_structures.is_empty() {
            let names: Vec<String> = post_fight_structures
                .iter()
                .take(2)
                .map(|s| format!("{}推掉{}", team_name_zh(s.team), s.label))
                .collect();
            sum_bits.push(format!("团后{}", names.join("/")));
        }

        all_clusters.push(ObjectiveFightCluster {
            fight_index,
            timestamp_ms: g.start_ms,
            mm_ss,
            window_start_mm_ss: format_mm_ss(win_start),
            window_end_mm_ss: format_mm_ss(win_end),
            objective_type: g.monster_type.clone(),
            objective_label,
            objective_count: g.events.len(),
            secured_by_team,
            secured_by_player: last_securing_pid.and_then(|id| ctx.player_ref(id)),
            split_note,
            zone: classify_map_zone(g.anchor_x, g.anchor_y, ctx.map_id),
            contested,
            kills_blue,
            kills_red,
            gold_swing_blue,
            blue_completed_items,
            red_completed_items,
            pre_fight_vision: vision,
            pre_fight_unspent_gold,
            pre_fight_item_spikes,
            first_death,
            multi_kills,
            kill_sequence,
            post_fight_structures,
            summary: sum_bits.join("，"),
        });
    }

    // 4. Cluster remaining non-objective major teamfights (>= 3 kills within 25s & 3500 units)
    let mut remaining_kills: Vec<&TimelineKeyEvent> = all_kills
        .iter()
        .filter(|(kidx, _)| !assigned_kill_indices.contains(kidx))
        .map(|(_, k)| *k)
        .collect();
    remaining_kills.sort_by_key(|k| k.timestamp_ms);

    let mut raw_tfs: Vec<Vec<&TimelineKeyEvent>> = Vec::new();
    for k in remaining_kills {
        let mut merged_into: Option<usize> = None;
        for (idx, tf) in raw_tfs.iter().enumerate().rev() {
            let last_ts = tf.last().unwrap().timestamp_ms;
            if k.timestamp_ms - last_ts > 25_000 {
                continue;
            }
            let near = if ctx.map_id == 12 {
                true
            } else {
                match (k.x, k.y) {
                    (Some(kx), Some(ky)) => tf.iter().any(|prev| match (prev.x, prev.y) {
                        (Some(px), Some(py)) => coords_dist(px, py, kx, ky) <= 3500.0,
                        _ => true,
                    }),
                    _ => true,
                }
            };
            if near {
                merged_into = Some(idx);
                break;
            }
        }
        if let Some(idx) = merged_into {
            raw_tfs[idx].push(k);
        } else {
            raw_tfs.push(vec![k]);
        }
    }

    let mut major_teamfights = Vec::new();
    for tf in raw_tfs {
        if tf.len() < 3 {
            continue;
        }
        let start_ms = tf.first().unwrap().timestamp_ms;
        let end_ms = tf.last().unwrap().timestamp_ms;
        let mut kb = 0usize;
        let mut kr = 0usize;
        for k in &tf {
            if let Some(kid) = k.killer_id {
                match ctx.team_of(kid) {
                    Some(100) => kb += 1,
                    Some(200) => kr += 1,
                    _ => {}
                }
            }
        }
        let post_end = end_ms + POST_FIGHT_STRUCTURE_WINDOW_MS;
        let mut post_structures = Vec::new();
        for ev in &ctx.timeline.key_events {
            if ev.timestamp_ms >= start_ms
                && ev.timestamp_ms <= post_end
                && ev.event_type == "BUILDING_KILL"
            {
                if let Some(team) = ctx.resolve_structure_destroyer_team(ev) {
                    post_structures.push(PostFightStructureGain {
                        mm_ss: format_mm_ss(ev.timestamp_ms),
                        team,
                        label: building_label_zh(
                            &ev.event_type,
                            ev.building_type.as_deref(),
                            ev.tower_type.as_deref(),
                            ev.lane_type.as_deref(),
                        ),
                        lane_type: lane_key_short(ev.lane_type.as_deref()).to_string(),
                    });
                }
            }
        }
        post_structures.truncate(4);

        let first = tf[0];
        major_teamfights.push(MajorTeamfightCluster {
            start_mm_ss: format_mm_ss(start_ms),
            end_mm_ss: format_mm_ss(end_ms),
            timestamp_ms: start_ms,
            zone: classify_map_zone(first.x, first.y, ctx.map_id),
            kills_blue: kb,
            kills_red: kr,
            gold_swing_blue: compute_gold_swing(&ctx, (start_ms - 15_000).max(0), post_end),
            first_death: ctx.build_first_death_detail(first),
            post_fight_structures: post_structures,
        });
    }
    major_teamfights.sort_by_key(|a| Reverse(a.kills_blue + a.kills_red));
    major_teamfights.truncate(6);
    major_teamfights.sort_by_key(|tf| tf.timestamp_ms);

    let total_fights = all_clusters.len();
    let contested_fights = all_clusters.iter().filter(|f| f.contested).count();

    let filtered: Vec<ObjectiveFightCluster> = all_clusters
        .into_iter()
        .filter(|f| {
            if let Some(idx) = fight_index_filter {
                if f.fight_index != idx {
                    return false;
                }
            }
            if let Some(q) = objective_filter {
                if !match_objective_filter(&f.objective_type, &f.objective_label, q) {
                    return false;
                }
            }
            true
        })
        .collect();

    Some(ObjectiveFightsSlice {
        schema_version: ctx.timeline.schema_version,
        has_rich_events: ctx.has_rich_events,
        total_fights,
        contested_fights,
        fights: filtered,
        major_teamfights: if fight_index_filter.is_some()
            || objective_filter
                .map(|s| !s.trim().is_empty() && !s.eq_ignore_ascii_case("all") && s.trim() != "全部")
                .unwrap_or(false)
        {
            Vec::new()
        } else {
            major_teamfights
        },
    })
}

// ---------------------------------------------------------------------------
// Slice 4: Timeline Overview (ultra-compact first-hop slice)
// ---------------------------------------------------------------------------

fn build_overview_from_slices(
    ctx: &MatchCtx<'_>,
    tp: Option<&TurningPointsSlice>,
    obj: Option<&ObjectiveFightsSlice>,
    laning: Option<&LaningPhaseSlice>,
) -> TimelineOverviewSlice {
    let frames = &ctx.timeline.frames;
    let duration_ms = ctx.duration_ms();
    let duration_sec = duration_ms / 1000;

    let (max_blue, max_red, final_diff) = if frames.is_empty() {
        (
            GoldExtreme {
                minute: 0,
                mm_ss: "00:00".into(),
                gold_diff_blue: 0,
            },
            GoldExtreme {
                minute: 0,
                mm_ss: "00:00".into(),
                gold_diff_blue: 0,
            },
            0,
        )
    } else {
        let mb = frames.iter().max_by_key(|f| f.gold_diff_blue).unwrap();
        let mr = frames.iter().min_by_key(|f| f.gold_diff_blue).unwrap();
        (
            GoldExtreme {
                minute: mb.minute,
                mm_ss: format_mm_ss(mb.timestamp_ms),
                gold_diff_blue: mb.gold_diff_blue,
            },
            GoldExtreme {
                minute: mr.minute,
                mm_ss: format_mm_ss(mr.timestamp_ms),
                gold_diff_blue: mr.gold_diff_blue,
            },
            frames.last().unwrap().gold_diff_blue,
        )
    };

    // Compact gold curve: max ~10 key timestamps (adaptive 1/3/5m cadence + peaks + endpoints)
    let mut keep_indices: BTreeMap<usize, ()> = BTreeMap::new();
    if !frames.is_empty() {
        keep_indices.insert(0, ());
        keep_indices.insert(frames.len() - 1, ());
        let step = if frames.len() <= 10 {
            1
        } else if frames.len() <= 25 {
            3
        } else {
            5
        };
        for i in (0..frames.len()).step_by(step) {
            keep_indices.insert(i, ());
        }
        if let Some((i, _)) = frames
            .iter()
            .enumerate()
            .max_by_key(|(_, f)| f.gold_diff_blue)
        {
            keep_indices.insert(i, ());
        }
        if let Some((i, _)) = frames
            .iter()
            .enumerate()
            .min_by_key(|(_, f)| f.gold_diff_blue)
        {
            keep_indices.insert(i, ());
        }
    }
    let gold_curve_compact: Vec<GoldCurveSample> = keep_indices
        .keys()
        .map(|&i| GoldCurveSample {
            minute: frames[i].minute,
            mm_ss: format_mm_ss(frames[i].timestamp_ms),
            gold_diff_blue: frames[i].gold_diff_blue,
        })
        .collect();

    let turning_points_brief: Vec<TurningPointBrief> = tp
        .map(|s| {
            s.turning_points
                .iter()
                .map(|t| TurningPointBrief {
                    rank: t.rank,
                    start_mm_ss: t.start_mm_ss.clone(),
                    end_mm_ss: t.end_mm_ss.clone(),
                    gold_swing_blue: t.gold_swing_blue,
                    beneficiary_team: t.beneficiary_team,
                    summary: t.summary.clone(),
                })
                .collect()
        })
        .unwrap_or_default();

    let (objective_fight_index, major_teamfights_count) = match obj {
        Some(s) => (
            s.fights
                .iter()
                .map(|f| ObjectiveFightIndexItem {
                    fight_index: f.fight_index,
                    mm_ss: f.mm_ss.clone(),
                    objective_type: f.objective_type.clone(),
                    objective_label: f.objective_label.clone(),
                    secured_by_team: f.secured_by_team,
                    kills_blue: f.kills_blue,
                    kills_red: f.kills_red,
                    gold_swing_blue: f.gold_swing_blue,
                    contested: f.contested,
                })
                .collect(),
            s.major_teamfights.len(),
        ),
        None => (Vec::new(), 0),
    };

    let laning_headline = match laning {
        Some(l) => {
            let mut bits = Vec::new();
            if let Some(g14) = l.team_gold_diff_at_14 {
                let side = if g14 >= 0 { "蓝方" } else { "红方" };
                bits.push(format!("对线期结束{}领先 {} 金", side, g14.abs()));
            }
            if l.turret_plates.blue_total + l.turret_plates.red_total > 0 {
                bits.push(format!(
                    "镀层 蓝{}-{}红",
                    l.turret_plates.blue_total, l.turret_plates.red_total
                ));
            }
            if let Some(biggest) = l
                .lane_matchups
                .iter()
                .filter_map(|lm| lm.snapshots.last().map(|s| (lm, s.gold_diff)))
                .max_by_key(|(_, d)| d.abs())
            {
                if biggest.1.abs() >= 500 {
                    bits.push(format!(
                        "最大对位差 {} {}",
                        position_label_zh(&biggest.0.position),
                        biggest.0.verdict
                    ));
                }
            }
            bits.join(" · ")
        }
        None => String::new(),
    };

    TimelineOverviewSlice {
        schema_version: ctx.timeline.schema_version,
        has_rich_events: ctx.has_rich_events,
        duration_sec,
        duration_mm_ss: format_mm_ss(duration_ms),
        total_frames: frames.len(),
        gold_curve_compact,
        max_blue_lead: max_blue,
        max_red_lead: max_red,
        final_gold_diff_blue: final_diff,
        first_blood: ctx.find_first_blood(),
        laning_headline,
        turning_points_brief,
        objective_fight_index,
        major_teamfights_count,
    }
}

pub fn analyze_timeline_overview(detail: &MatchFullDetail) -> Option<TimelineOverviewSlice> {
    let ctx = MatchCtx::new(detail)?;
    let tp = analyze_turning_points(detail);
    let obj = analyze_objective_fights(detail, None, None);
    let laning = analyze_laning_phase(detail, None, None);
    Some(build_overview_from_slices(
        &ctx,
        tp.as_ref(),
        obj.as_ref(),
        laning.as_ref(),
    ))
}

// ---------------------------------------------------------------------------
// Slice 5: Player Pacing, Build, Vision & Death Diagnosis
// ---------------------------------------------------------------------------

pub fn analyze_player_pacing(
    detail: &MatchFullDetail,
    target_puuid: &str,
) -> Option<PlayerPacingSlice> {
    let ctx = MatchCtx::new(detail)?;
    let pid = ctx.resolve_pid_for_puuid(target_puuid)?;
    let player = ctx.player_ref(pid)?;
    let opp_pid = ctx.find_lane_opponent_pid(pid);
    let opponent = opp_pid.and_then(|id| ctx.player_ref(id));
    let part_rec = ctx.by_pid.get(&pid).copied();

    // 1. Item timings (completed / boots / trinket) & control ward purchase count
    let mut item_timings = Vec::new();
    let mut prev_core_ms: Option<i64> = None;
    let mut first_core_item_mm_ss: Option<String> = None;
    let mut control_wards_bought = 0usize;

    for ie in &ctx.timeline.item_events {
        if ie.participant_id != pid {
            continue;
        }
        if ie.category == "control_ward" {
            control_wards_bought += 1;
            continue;
        }
        let delta_sec = if ie.category == "completed" {
            let d = prev_core_ms.map(|prev| ((ie.timestamp_ms - prev).max(0)) / 1000);
            prev_core_ms = Some(ie.timestamp_ms);
            if first_core_item_mm_ss.is_none() {
                first_core_item_mm_ss = Some(format_mm_ss(ie.timestamp_ms));
            }
            d
        } else {
            None
        };
        item_timings.push(PlayerItemTiming {
            timestamp_ms: ie.timestamp_ms,
            mm_ss: format_mm_ss(ie.timestamp_ms),
            item_id: ie.item_id,
            category: ie.category.clone(),
            delta_from_prev_sec: delta_sec,
        });
    }
    if control_wards_bought == 0 {
        if let Some(p) = part_rec {
            control_wards_bought = p
                .stats
                .get("vision_wards_bought_in_game")
                .copied()
                .unwrap_or(0.0)
                .round()
                .max(0.0) as usize;
        }
    }

    // 2. Level milestones (6 / 11 / 16) + diff vs opponent
    let mut level_milestones = Vec::new();
    for lvl in [6i64, 11, 16] {
        if let Some(ts) = ctx.find_level_time_ms(pid, lvl) {
            let opp_ts = opp_pid.and_then(|oid| ctx.find_level_time_ms(oid, lvl));
            level_milestones.push(PlayerLevelMilestone {
                level: lvl,
                timestamp_ms: ts,
                mm_ss: format_mm_ss(ts),
                opponent_mm_ss: opp_ts.map(format_mm_ss),
                diff_vs_opponent_sec: opp_ts.map(|ots| (ts - ots) / 1000),
            });
        }
    }

    // 3. Vision rhythm by phase (0-14m, 14-25m, 25m+) & pre-objective 60s participation
    let mut p_early = (0usize, 0usize, 0usize);
    let mut p_mid = (0usize, 0usize, 0usize);
    let mut p_late = (0usize, 0usize, 0usize);
    let monster_timestamps: Vec<i64> = ctx
        .timeline
        .key_events
        .iter()
        .filter(|e| e.event_type == "ELITE_MONSTER_KILL")
        .map(|e| e.timestamp_ms)
        .collect();
    let mut pre_objective_vision_actions = 0usize;

    for w in &ctx.timeline.ward_events {
        if w.participant_id != pid {
            continue;
        }
        let bucket = if w.timestamp_ms <= 14 * 60_000 {
            &mut p_early
        } else if w.timestamp_ms <= 25 * 60_000 {
            &mut p_mid
        } else {
            &mut p_late
        };
        if w.event_type == "WARD_PLACED" {
            bucket.0 += 1;
            if w.ward_type.eq_ignore_ascii_case("CONTROL_WARD") {
                bucket.1 += 1;
            }
        } else if w.event_type == "WARD_KILL" {
            bucket.2 += 1;
        }
        if monster_timestamps
            .iter()
            .any(|&mt| w.timestamp_ms >= mt - PRE_FIGHT_VISION_WINDOW_MS && w.timestamp_ms <= mt)
        {
            pre_objective_vision_actions += 1;
        }
    }

    let mut vision_by_phase = Vec::new();
    if p_early.0 + p_early.2 + p_mid.0 + p_mid.2 + p_late.0 + p_late.2 > 0 {
        vision_by_phase.push(PhaseVisionStats {
            phase: "0-14m 对线期".to_string(),
            wards_placed: p_early.0,
            control_wards_placed: p_early.1,
            wards_killed: p_early.2,
        });
        if ctx.duration_ms() > 14 * 60_000 {
            vision_by_phase.push(PhaseVisionStats {
                phase: "14-25m 中期".to_string(),
                wards_placed: p_mid.0,
                control_wards_placed: p_mid.1,
                wards_killed: p_mid.2,
            });
        }
        if ctx.duration_ms() > 25 * 60_000 {
            vision_by_phase.push(PhaseVisionStats {
                phase: "25m+ 后期".to_string(),
                wards_placed: p_late.0,
                control_wards_placed: p_late.1,
                wards_killed: p_late.2,
            });
        }
    }
    let total_vision_score = part_rec
        .and_then(|p| p.stats.get("vision_score").copied())
        .unwrap_or(0.0)
        .round() as i64;

    // 4. Economy & farming checkpoints + unspent gold alerts
    let mut economy_checkpoints = Vec::new();
    let mut seen_minutes: HashSet<i64> = HashSet::new();
    let mut checkpoint_frames: Vec<&TimelineFrameSummary> = Vec::new();
    for m in [5i64, 10, 14, 20, 25] {
        if let Some(f) = ctx.find_frame_near_minute(m) {
            if seen_minutes.insert(f.minute) {
                checkpoint_frames.push(f);
            }
        }
    }
    if let Some(last) = ctx.timeline.frames.last() {
        if seen_minutes.insert(last.minute) {
            checkpoint_frames.push(last);
        }
    }

    for frame in checkpoint_frames {
        let Some(pt) = MatchCtx::participant_point(frame, pid) else {
            continue;
        };
        let opp_pt = opp_pid.and_then(|oid| MatchCtx::participant_point(frame, oid));
        let mins = (frame.timestamp_ms as f64 / 60_000.0).max(1.0);
        let cs_per_min = ((pt.cs as f64 / mins) * 10.0).round() / 10.0;
        economy_checkpoints.push(PlayerCheckpoint {
            minute: frame.minute,
            total_gold: pt.total_gold,
            current_gold: pt.current_gold,
            cs: pt.cs,
            lane_cs: pt.lane_cs,
            jungle_cs: pt.jungle_cs,
            cs_per_min,
            level: pt.level,
            damage_to_champs: pt.damage_to_champs,
            damage_taken: pt.damage_taken,
            gold_diff_vs_opponent: opp_pt.map(|o| pt.total_gold - o.total_gold),
            cs_diff_vs_opponent: opp_pt.map(|o| pt.cs - o.cs),
            xp_diff_vs_opponent: opp_pt.map(|o| pt.xp - o.xp),
        });
    }

    let mut unspent_gold_alerts = Vec::new();
    for frame in &ctx.timeline.frames {
        if frame.minute < 5 {
            continue;
        }
        if let Some(pt) = MatchCtx::participant_point(frame, pid) {
            if pt.current_gold >= UNSPENT_GOLD_PACE_THRESHOLD {
                unspent_gold_alerts.push(PlayerUnspentAlert {
                    minute: frame.minute,
                    mm_ss: format_mm_ss(frame.timestamp_ms),
                    current_gold: pt.current_gold,
                });
            }
        }
    }
    // Keep top 5 highest unspent-gold moments sorted chronologically
    if unspent_gold_alerts.len() > 5 {
        unspent_gold_alerts.sort_by_key(|a| Reverse(a.current_gold));
        unspent_gold_alerts.truncate(5);
        unspent_gold_alerts.sort_by_key(|a| a.minute);
    }

    // 5. Death diagnosis & key plays
    struct ObjectiveEventRef {
        timestamp_ms: i64,
        label: String,
        coords: Option<(i64, i64)>,
    }

    let obj_events: Vec<ObjectiveEventRef> = ctx
        .timeline
        .key_events
        .iter()
        .filter(|e| e.event_type == "ELITE_MONSTER_KILL")
        .map(|e| {
            let coords = match (e.x, e.y) {
                (Some(x), Some(y)) => Some((x, y)),
                _ => default_pit_coords(e.monster_type.as_deref()),
            };
            ObjectiveEventRef {
                timestamp_ms: e.timestamp_ms,
                label: monster_label_zh(e.monster_type.as_deref(), e.monster_sub_type.as_deref()),
                coords,
            }
        })
        .collect();

    let mut deaths_breakdown = Vec::new();
    // (timestamp_ms, priority, PlayerKeyPlay) so pruning preserves highest-impact plays (e.g. late-game Pentakills)
    let mut ranked_key_plays: Vec<(i64, u8, PlayerKeyPlay)> = Vec::new();

    for ev in &ctx.timeline.key_events {
        match ev.event_type.as_str() {
            "CHAMPION_KILL" => {
                if ev.victim_id == Some(pid) {
                    let killer = ev.killer_id.and_then(|id| ctx.player_ref(id));
                    let solo_death = killer.is_some() && ev.assisting_ids.is_empty();
                    let unspent = ctx
                        .find_frame_at_or_before(ev.timestamp_ms)
                        .and_then(|f| MatchCtx::participant_point(f, pid))
                        .map(|pt| pt.current_gold)
                        .filter(|&g| g > 0);
                    let near_objective = obj_events
                        .iter()
                        .filter(|oe| {
                            if (ev.timestamp_ms - oe.timestamp_ms).abs() > OBJECTIVE_WINDOW_MS {
                                return false;
                            }
                            if ctx.map_id == 12 {
                                return true;
                            }
                            match ((ev.x, ev.y), oe.coords) {
                                ((Some(dx), Some(dy)), Some((ox, oy))) => {
                                    coords_dist(dx, dy, ox, oy) <= 5500.0
                                }
                                _ => true,
                            }
                        })
                        .min_by_key(|oe| (ev.timestamp_ms - oe.timestamp_ms).abs())
                        .map(|oe| format!("{} ({})", oe.label, format_mm_ss(oe.timestamp_ms)));

                    deaths_breakdown.push(PlayerDeathDiagnosis {
                        index: deaths_breakdown.len() + 1,
                        timestamp_ms: ev.timestamp_ms,
                        mm_ss: format_mm_ss(ev.timestamp_ms),
                        zone: classify_map_zone(ev.x, ev.y, ctx.map_id),
                        killer,
                        assists_count: ev.assisting_ids.len(),
                        solo_death,
                        bounty_given: ev.bounty,
                        shutdown_given: ev.shutdown_bounty,
                        unspent_gold_at_death: unspent,
                        near_objective,
                        top_damage_sources: ctx.format_damage_sources(&ev.damage_sources),
                    });
                } else if ev.killer_id == Some(pid) {
                    let vname = ev
                        .victim_id
                        .and_then(|id| ctx.player_ref(id))
                        .map(|p| p.name)
                        .unwrap_or_else(|| "敌方英雄".to_string());
                    let high_sd = ev.shutdown_bounty.filter(|&b| b >= 400);
                    if ev.assisting_ids.is_empty() {
                        let detail = match high_sd {
                            Some(sd) => format!("单杀 {} (+{}赏金)", vname, sd),
                            None => format!("单杀 {}", vname),
                        };
                        ranked_key_plays.push((
                            ev.timestamp_ms,
                            if high_sd.is_some() { 65 } else { 55 },
                            PlayerKeyPlay {
                                mm_ss: format_mm_ss(ev.timestamp_ms),
                                kind: "单杀".to_string(),
                                detail,
                            },
                        ));
                    } else if let Some(sd) = high_sd {
                        ranked_key_plays.push((
                            ev.timestamp_ms,
                            60,
                            PlayerKeyPlay {
                                mm_ss: format_mm_ss(ev.timestamp_ms),
                                kind: "高额终结".to_string(),
                                detail: format!("终结 {} (+{}赏金)", vname, sd),
                            },
                        ));
                    }
                }
            }
            "CHAMPION_SPECIAL_KILL" if ev.killer_id == Some(pid) => {
                match ev.kill_type.as_deref() {
                    Some("KILL_FIRST_BLOOD") => {
                        ranked_key_plays.push((
                            ev.timestamp_ms,
                            80,
                            PlayerKeyPlay {
                                mm_ss: format_mm_ss(ev.timestamp_ms),
                                kind: "一血".to_string(),
                                detail: "拿下一血".to_string(),
                            },
                        ));
                    }
                    Some("KILL_MULTI") => {
                        let len = ev.multi_kill_length.unwrap_or(0);
                        if len >= 2 {
                            let (label, prio) = match len {
                                2 => ("双杀", 50),
                                3 => ("三杀", 85),
                                4 => ("四杀", 95),
                                5 => ("五杀", 100),
                                _ => ("多杀", 75),
                            };
                            ranked_key_plays.push((
                                ev.timestamp_ms,
                                prio,
                                PlayerKeyPlay {
                                    mm_ss: format_mm_ss(ev.timestamp_ms),
                                    kind: label.to_string(),
                                    detail: format!("斩获{}", label),
                                },
                            ));
                        }
                    }
                    _ => {}
                }
            }
            "ELITE_MONSTER_KILL" if ev.killer_id == Some(pid) => {
                let lbl = monster_label_zh(
                    ev.monster_type.as_deref(),
                    ev.monster_sub_type.as_deref(),
                );
                let m_up = ev.monster_type.as_deref().unwrap_or("").to_uppercase();
                let s_up = ev.monster_sub_type.as_deref().unwrap_or("").to_uppercase();
                let prio = if m_up == "BARON_NASHOR" || s_up == "ELDER_DRAGON" {
                    78
                } else if m_up == "ATAKHAN" {
                    72
                } else {
                    45
                };
                ranked_key_plays.push((
                    ev.timestamp_ms,
                    prio,
                    PlayerKeyPlay {
                        mm_ss: format_mm_ss(ev.timestamp_ms),
                        kind: "控图".to_string(),
                        detail: format!("击杀{}", lbl),
                    },
                ));
            }
            _ => {}
        }
    }

    deaths_breakdown.truncate(12);
    if ranked_key_plays.len() > 12 {
        ranked_key_plays.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        ranked_key_plays.truncate(12);
        ranked_key_plays.sort_by_key(|(ts, _, _)| *ts);
    }
    let key_plays: Vec<PlayerKeyPlay> = ranked_key_plays.into_iter().map(|(_, _, p)| p).collect();

    Some(PlayerPacingSlice {
        schema_version: ctx.timeline.schema_version,
        has_rich_events: ctx.has_rich_events,
        player,
        opponent,
        item_timings,
        first_core_item_mm_ss,
        control_wards_bought,
        level_milestones,
        vision_by_phase,
        pre_objective_vision_actions,
        total_vision_score,
        economy_checkpoints,
        unspent_gold_alerts,
        deaths_breakdown,
        key_plays,
    })
}

/// Build the full compact `TimelineAnalysisBundle` for UI views (MatchHistory / ShareView).
pub fn analyze_match_timeline_bundle(
    detail: &MatchFullDetail,
    target_puuid: Option<&str>,
) -> Option<TimelineAnalysisBundle> {
    let ctx = MatchCtx::new(detail)?;
    let laning = analyze_laning_phase(detail, None, None)?;
    let objectives = analyze_objective_fights(detail, None, None)?;
    let turning_points = analyze_turning_points(detail)?;
    let overview = build_overview_from_slices(
        &ctx,
        Some(&turning_points),
        Some(&objectives),
        Some(&laning),
    );
    let player_pacing = target_puuid.and_then(|p| analyze_player_pacing(detail, p));

    Some(TimelineAnalysisBundle {
        overview,
        laning,
        objectives,
        turning_points,
        player_pacing,
    })
}
