//! Single source of truth for Orianna's match schema, metric whitelist, and SQL types.

use serde_json::{json, Value};
use std::collections::HashSet;
use std::sync::LazyLock;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SqlColumnType {
    Integer,
    Real,
    Boolean,
    Text,
}

impl SqlColumnType {
    pub fn ddl(self) -> &'static str {
        match self {
            SqlColumnType::Integer => "INTEGER DEFAULT 0",
            SqlColumnType::Real => "REAL DEFAULT 0",
            SqlColumnType::Boolean => "INTEGER DEFAULT 0",
            SqlColumnType::Text => "TEXT DEFAULT ''",
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            SqlColumnType::Integer => "integer",
            SqlColumnType::Real => "real",
            SqlColumnType::Boolean => "boolean",
            SqlColumnType::Text => "text",
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct StatColumnDef {
    pub name: &'static str,
    pub col_type: SqlColumnType,
    pub label_zh: &'static str,
}

/// Core non-stat metadata columns on `match_participants` (also exposed in the `match_games` view).
pub const META_COLUMNS: &[&str] = &[
    "platform_id",
    "game_id",
    "puuid",
    "participant_id",
    "team_id",
    "riot_id_game_name",
    "riot_id_tagline",
    "summoner_name",
    "summoner_level",
    "profile_icon",
    "champion_id",
    "champion_name",
    "game_mode",
    "queue_id",
    "game_creation",
    "game_duration",
    "win",
    "position",
    "individual_position",
    "placement",
    "subteam_id",
    "subteam_placement",
    "item0",
    "item1",
    "item2",
    "item3",
    "item4",
    "item5",
    "item6",
    "spell1_id",
    "spell2_id",
    "perk_primary_style",
    "perk_sub_style",
    "perk0",
    "perk1",
    "perk2",
    "perk3",
    "perk4",
    "perk5",
    "player_augment_1",
    "player_augment_2",
    "player_augment_3",
    "player_augment_4",
    "player_augment_5",
    "player_augment_6",
];

/// Columns available inside `match_items` unpivoted CTE.
pub const MATCH_ITEMS_COLUMNS: &[&str] = &[
    "puuid",
    "item_id",
    "win",
    "game_creation",
    "champion_id",
    "queue_id",
    "position",
];

/// Columns available inside `match_augments` unpivoted CTE.
pub const MATCH_AUGMENTS_COLUMNS: &[&str] = &[
    "puuid",
    "augment_id",
    "win",
    "game_creation",
    "champion_id",
    "queue_id",
    "position",
];

/// The exact 206 raw gameplay metrics + 9 pre-computed `calc_*` metrics (215 total).
pub const STAT_COLUMNS: &[StatColumnDef] = &[
    // === 206 raw metrics ===
    StatColumnDef { name: "kills", col_type: SqlColumnType::Integer, label_zh: "击杀" },
    StatColumnDef { name: "deaths", col_type: SqlColumnType::Integer, label_zh: "死亡" },
    StatColumnDef { name: "assists", col_type: SqlColumnType::Integer, label_zh: "助攻" },
    StatColumnDef { name: "double_kills", col_type: SqlColumnType::Integer, label_zh: "双杀" },
    StatColumnDef { name: "triple_kills", col_type: SqlColumnType::Integer, label_zh: "三杀" },
    StatColumnDef { name: "quadra_kills", col_type: SqlColumnType::Integer, label_zh: "四杀" },
    StatColumnDef { name: "penta_kills", col_type: SqlColumnType::Integer, label_zh: "五杀" },
    StatColumnDef { name: "unreal_kills", col_type: SqlColumnType::Integer, label_zh: "超神" },
    StatColumnDef { name: "killing_sprees", col_type: SqlColumnType::Integer, label_zh: "连杀" },
    StatColumnDef { name: "largest_killing_spree", col_type: SqlColumnType::Integer, label_zh: "最大连杀" },
    StatColumnDef { name: "largest_multi_kill", col_type: SqlColumnType::Integer, label_zh: "最大多杀" },
    StatColumnDef { name: "longest_time_spent_living", col_type: SqlColumnType::Integer, label_zh: "最长存活时间" },
    StatColumnDef { name: "largest_critical_strike", col_type: SqlColumnType::Integer, label_zh: "最大暴击伤害" },
    StatColumnDef { name: "damage_gold_efficiency", col_type: SqlColumnType::Real, label_zh: "伤转率" },
    StatColumnDef { name: "total_damage_dealt_to_champions", col_type: SqlColumnType::Integer, label_zh: "对英雄总伤害" },
    StatColumnDef { name: "physical_damage_dealt_to_champions", col_type: SqlColumnType::Integer, label_zh: "对英雄物理伤害" },
    StatColumnDef { name: "magic_damage_dealt_to_champions", col_type: SqlColumnType::Integer, label_zh: "对英雄魔法伤害" },
    StatColumnDef { name: "true_damage_dealt_to_champions", col_type: SqlColumnType::Integer, label_zh: "对英雄真实伤害" },
    StatColumnDef { name: "total_damage_dealt", col_type: SqlColumnType::Integer, label_zh: "总伤害输出" },
    StatColumnDef { name: "physical_damage_dealt", col_type: SqlColumnType::Integer, label_zh: "物理伤害输出" },
    StatColumnDef { name: "magic_damage_dealt", col_type: SqlColumnType::Integer, label_zh: "魔法伤害输出" },
    StatColumnDef { name: "true_damage_dealt", col_type: SqlColumnType::Integer, label_zh: "真实伤害输出" },
    StatColumnDef { name: "damage_dealt_to_objectives", col_type: SqlColumnType::Integer, label_zh: "对战略点伤害" },
    StatColumnDef { name: "damage_dealt_to_turrets", col_type: SqlColumnType::Integer, label_zh: "对防御塔伤害" },
    StatColumnDef { name: "damage_dealt_to_buildings", col_type: SqlColumnType::Integer, label_zh: "对建筑物伤害" },
    StatColumnDef { name: "damage_dealt_to_epic_monsters", col_type: SqlColumnType::Integer, label_zh: "对史诗野怪伤害" },
    StatColumnDef { name: "total_damage_taken", col_type: SqlColumnType::Integer, label_zh: "承受总伤害" },
    StatColumnDef { name: "physical_damage_taken", col_type: SqlColumnType::Integer, label_zh: "承受物理伤害" },
    StatColumnDef { name: "magic_damage_taken", col_type: SqlColumnType::Integer, label_zh: "承受魔法伤害" },
    StatColumnDef { name: "true_damage_taken", col_type: SqlColumnType::Integer, label_zh: "承受真实伤害" },
    StatColumnDef { name: "damage_self_mitigated", col_type: SqlColumnType::Integer, label_zh: "自我缓和的伤害" },
    StatColumnDef { name: "total_damage_shielded_on_teammates", col_type: SqlColumnType::Integer, label_zh: "为队友提供护盾量" },
    StatColumnDef { name: "time_ccing_others", col_type: SqlColumnType::Integer, label_zh: "控制他人时长" },
    StatColumnDef { name: "total_time_cc_dealt", col_type: SqlColumnType::Integer, label_zh: "总控制时长" },
    StatColumnDef { name: "enemy_champion_immobilizations", col_type: SqlColumnType::Integer, label_zh: "定身敌方英雄次数" },
    StatColumnDef { name: "immobilize_and_kill_with_ally", col_type: SqlColumnType::Integer, label_zh: "定身并与队友击杀" },
    StatColumnDef { name: "knock_enemy_into_team_and_kill", col_type: SqlColumnType::Integer, label_zh: "将敌方拉入己方并击杀" },
    StatColumnDef { name: "survived_three_immobilizes_in_fight", col_type: SqlColumnType::Integer, label_zh: "三次定身后仍存活" },
    StatColumnDef { name: "vision_score", col_type: SqlColumnType::Integer, label_zh: "视野得分" },
    StatColumnDef { name: "wards_placed", col_type: SqlColumnType::Integer, label_zh: "插眼数" },
    StatColumnDef { name: "wards_killed", col_type: SqlColumnType::Integer, label_zh: "排眼数" },
    StatColumnDef { name: "sight_wards_bought_in_game", col_type: SqlColumnType::Integer, label_zh: "购买假眼数" },
    StatColumnDef { name: "vision_wards_bought_in_game", col_type: SqlColumnType::Integer, label_zh: "购买真眼数" },
    StatColumnDef { name: "detector_wards_placed", col_type: SqlColumnType::Integer, label_zh: "放置侦查守卫" },
    StatColumnDef { name: "vision_score_per_minute", col_type: SqlColumnType::Real, label_zh: "每分钟视野得分" },
    StatColumnDef { name: "ward_takedowns", col_type: SqlColumnType::Integer, label_zh: "摧毁守卫数" },
    StatColumnDef { name: "ward_takedowns_before_20m", col_type: SqlColumnType::Integer, label_zh: "二十分钟前排眼数" },
    StatColumnDef { name: "wards_guarded", col_type: SqlColumnType::Integer, label_zh: "守卫保护数" },
    StatColumnDef { name: "two_wards_one_sweeper_count", col_type: SqlColumnType::Integer, label_zh: "一次扫描清除两个眼" },
    StatColumnDef { name: "control_wards_placed", col_type: SqlColumnType::Integer, label_zh: "放置控制守卫" },
    StatColumnDef { name: "stealth_wards_placed", col_type: SqlColumnType::Integer, label_zh: "放置隐形守卫" },
    StatColumnDef { name: "vision_score_advantage_lane_opponent", col_type: SqlColumnType::Real, label_zh: "对线对手视野得分优势" },
    StatColumnDef { name: "turret_kills", col_type: SqlColumnType::Integer, label_zh: "防御塔击杀" },
    StatColumnDef { name: "turret_takedowns", col_type: SqlColumnType::Integer, label_zh: "防御塔摧毁" },
    StatColumnDef { name: "solo_turrets_lategame", col_type: SqlColumnType::Integer, label_zh: "后期单带拆塔" },
    StatColumnDef { name: "turrets_lost", col_type: SqlColumnType::Integer, label_zh: "失去防御塔" },
    StatColumnDef { name: "first_turret_killed", col_type: SqlColumnType::Boolean, label_zh: "首个防御塔摧毁" },
    StatColumnDef { name: "first_tower_assist", col_type: SqlColumnType::Boolean, label_zh: "首个防御塔助攻" },
    StatColumnDef { name: "first_tower_kill", col_type: SqlColumnType::Boolean, label_zh: "首个防御塔" },
    StatColumnDef { name: "first_turret_killed_time", col_type: SqlColumnType::Integer, label_zh: "首个防御塔时间" },
    StatColumnDef { name: "turret_plates_taken", col_type: SqlColumnType::Integer, label_zh: "塔皮摧毁数" },
    StatColumnDef { name: "k_turrets_destroyed_before_plates_fall", col_type: SqlColumnType::Integer, label_zh: "塔皮掉落前摧毁防御塔" },
    StatColumnDef { name: "outer_turret_executes_before_10_minutes", col_type: SqlColumnType::Integer, label_zh: "十分钟前外塔击杀" },
    StatColumnDef { name: "quick_first_turret", col_type: SqlColumnType::Integer, label_zh: "快速首塔" },
    StatColumnDef { name: "takedown_on_first_turret", col_type: SqlColumnType::Integer, label_zh: "首塔击杀参与" },
    StatColumnDef { name: "turrets_taken_with_rift_herald", col_type: SqlColumnType::Integer, label_zh: "峡谷先锋摧毁防御塔" },
    StatColumnDef { name: "multi_turret_rift_herald_count", col_type: SqlColumnType::Integer, label_zh: "先锋多塔摧毁" },
    StatColumnDef { name: "inhibitor_kills", col_type: SqlColumnType::Integer, label_zh: "水晶击杀" },
    StatColumnDef { name: "inhibitor_takedowns", col_type: SqlColumnType::Integer, label_zh: "水晶摧毁" },
    StatColumnDef { name: "inhibitors_lost", col_type: SqlColumnType::Integer, label_zh: "失去水晶" },
    StatColumnDef { name: "lost_an_inhibitor", col_type: SqlColumnType::Integer, label_zh: "失去水晶 (挑战项)" },
    StatColumnDef { name: "nexus_kills", col_type: SqlColumnType::Integer, label_zh: "主水晶击杀" },
    StatColumnDef { name: "nexus_lost", col_type: SqlColumnType::Integer, label_zh: "失去主水晶" },
    StatColumnDef { name: "nexus_takedowns", col_type: SqlColumnType::Integer, label_zh: "主水晶摧毁" },
    StatColumnDef { name: "had_open_nexus", col_type: SqlColumnType::Integer, label_zh: "主水晶暴露" },
    StatColumnDef { name: "outnumbered_nexus_kill", col_type: SqlColumnType::Integer, label_zh: "人数劣势主水晶摧毁" },
    StatColumnDef { name: "objectives_stolen", col_type: SqlColumnType::Integer, label_zh: "战略点偷取" },
    StatColumnDef { name: "objectives_stolen_assists", col_type: SqlColumnType::Integer, label_zh: "战略点偷取助攻" },
    StatColumnDef { name: "gold_earned", col_type: SqlColumnType::Integer, label_zh: "获得金币" },
    StatColumnDef { name: "gold_spent", col_type: SqlColumnType::Integer, label_zh: "花费金币" },
    StatColumnDef { name: "total_minions_killed", col_type: SqlColumnType::Integer, label_zh: "补刀数" },
    StatColumnDef { name: "neutral_minions_killed", col_type: SqlColumnType::Integer, label_zh: "野怪击杀" },
    StatColumnDef { name: "total_ally_jungle_minions_killed", col_type: SqlColumnType::Integer, label_zh: "己方野区野怪总数" },
    StatColumnDef { name: "total_enemy_jungle_minions_killed", col_type: SqlColumnType::Integer, label_zh: "敌方野区野怪总数" },
    StatColumnDef { name: "consumables_purchased", col_type: SqlColumnType::Integer, label_zh: "购买消耗品" },
    StatColumnDef { name: "items_purchased", col_type: SqlColumnType::Integer, label_zh: "购买装备" },
    StatColumnDef { name: "early_laning_phase_gold_exp_advantage", col_type: SqlColumnType::Real, label_zh: "早期对线阶段金币经验优势" },
    StatColumnDef { name: "laning_phase_gold_exp_advantage", col_type: SqlColumnType::Real, label_zh: "对线阶段金币经验优势" },
    StatColumnDef { name: "max_cs_advantage_on_lane_opponent", col_type: SqlColumnType::Real, label_zh: "对线对手最大补刀优势" },
    StatColumnDef { name: "total_heal", col_type: SqlColumnType::Integer, label_zh: "总治疗量" },
    StatColumnDef { name: "total_units_healed", col_type: SqlColumnType::Integer, label_zh: "治疗单位数" },
    StatColumnDef { name: "total_heals_on_teammates", col_type: SqlColumnType::Integer, label_zh: "队友治疗量" },
    StatColumnDef { name: "all_in_pings", col_type: SqlColumnType::Integer, label_zh: "开团信号" },
    StatColumnDef { name: "assist_me_pings", col_type: SqlColumnType::Integer, label_zh: "请求协助信号" },
    StatColumnDef { name: "basic_pings", col_type: SqlColumnType::Integer, label_zh: "基础信号" },
    StatColumnDef { name: "command_pings", col_type: SqlColumnType::Integer, label_zh: "命令信号" },
    StatColumnDef { name: "danger_pings", col_type: SqlColumnType::Integer, label_zh: "危险信号" },
    StatColumnDef { name: "enemy_missing_pings", col_type: SqlColumnType::Integer, label_zh: "敌人消失信号" },
    StatColumnDef { name: "enemy_vision_pings", col_type: SqlColumnType::Integer, label_zh: "敌方视野信号" },
    StatColumnDef { name: "get_back_pings", col_type: SqlColumnType::Integer, label_zh: "后退信号" },
    StatColumnDef { name: "hold_pings", col_type: SqlColumnType::Integer, label_zh: "等待信号" },
    StatColumnDef { name: "need_vision_pings", col_type: SqlColumnType::Integer, label_zh: "需要视野信号" },
    StatColumnDef { name: "on_my_way_pings", col_type: SqlColumnType::Integer, label_zh: "正在路上信号" },
    StatColumnDef { name: "push_pings", col_type: SqlColumnType::Integer, label_zh: "推进信号" },
    StatColumnDef { name: "retreat_pings", col_type: SqlColumnType::Integer, label_zh: "撤退信号" },
    StatColumnDef { name: "vision_cleared_pings", col_type: SqlColumnType::Integer, label_zh: "视野清除信号" },
    StatColumnDef { name: "solo_kills", col_type: SqlColumnType::Integer, label_zh: "单杀" },
    StatColumnDef { name: "quick_solo_kills", col_type: SqlColumnType::Integer, label_zh: "快速单杀" },
    StatColumnDef { name: "kill_participation", col_type: SqlColumnType::Real, label_zh: "击杀参与" },
    StatColumnDef { name: "outnumbered_kills", col_type: SqlColumnType::Integer, label_zh: "以少打多击杀" },
    StatColumnDef { name: "multikills", col_type: SqlColumnType::Integer, label_zh: "多杀" },
    StatColumnDef { name: "multikills_after_aggressive_flash", col_type: SqlColumnType::Integer, label_zh: "进攻性闪现多杀" },
    StatColumnDef { name: "multi_kill_one_spell", col_type: SqlColumnType::Integer, label_zh: "单技能多杀" },
    StatColumnDef { name: "kill_after_hidden_with_ally", col_type: SqlColumnType::Integer, label_zh: "与队友藏身后击杀" },
    StatColumnDef { name: "pick_kill_with_ally", col_type: SqlColumnType::Integer, label_zh: "与队友抓人" },
    StatColumnDef { name: "kills_with_help_from_epic_monster", col_type: SqlColumnType::Integer, label_zh: "史诗野怪增益击杀" },
    StatColumnDef { name: "takedowns_before_jungle_minion_spawn", col_type: SqlColumnType::Integer, label_zh: "野怪刷新前击杀" },
    StatColumnDef { name: "takedowns_first_x_minutes", col_type: SqlColumnType::Integer, label_zh: "前X分钟击杀" },
    StatColumnDef { name: "takedowns_after_gaining_level_advantage", col_type: SqlColumnType::Integer, label_zh: "等级优势击杀" },
    StatColumnDef { name: "takedowns_in_alcove", col_type: SqlColumnType::Integer, label_zh: "凹室击杀" },
    StatColumnDef { name: "takedowns_in_enemy_fountain", col_type: SqlColumnType::Integer, label_zh: "敌方泉水击杀" },
    StatColumnDef { name: "kills_on_other_lanes_early_jungle_as_laner", col_type: SqlColumnType::Integer, label_zh: "线上英雄早期支援击杀" },
    StatColumnDef { name: "get_takedowns_in_all_lanes_early_jungle_as_laner", col_type: SqlColumnType::Integer, label_zh: "早期全线支援" },
    StatColumnDef { name: "kills_on_recently_healed_by_aram_pack", col_type: SqlColumnType::Integer, label_zh: "击杀刚拾取治疗包的敌人" },
    StatColumnDef { name: "team_baron_kills", col_type: SqlColumnType::Integer, label_zh: "参与大龙击杀" },
    StatColumnDef { name: "dragon_takedowns", col_type: SqlColumnType::Integer, label_zh: "参与小龙击杀" },
    StatColumnDef { name: "rift_herald_takedowns", col_type: SqlColumnType::Integer, label_zh: "参与峡谷先锋击杀" },
    StatColumnDef { name: "baron_takedowns", col_type: SqlColumnType::Integer, label_zh: "团队大龙击杀" },
    StatColumnDef { name: "team_elder_dragon_kills", col_type: SqlColumnType::Integer, label_zh: "团队远古龙击杀" },
    StatColumnDef { name: "team_rift_herald_kills", col_type: SqlColumnType::Integer, label_zh: "团队先锋击杀" },
    StatColumnDef { name: "solo_baron_kills", col_type: SqlColumnType::Integer, label_zh: "单杀大龙" },
    StatColumnDef { name: "elder_dragon_kills_with_opposing_soul", col_type: SqlColumnType::Integer, label_zh: "敌方有龙魂时的远古龙" },
    StatColumnDef { name: "elder_dragon_multikills", col_type: SqlColumnType::Integer, label_zh: "远古龙增益多杀" },
    StatColumnDef { name: "perfect_dragon_souls_taken", col_type: SqlColumnType::Integer, label_zh: "完美龙魂" },
    StatColumnDef { name: "epic_monster_steals", col_type: SqlColumnType::Integer, label_zh: "偷取史诗野怪" },
    StatColumnDef { name: "epic_monster_stolen_without_smite", col_type: SqlColumnType::Integer, label_zh: "无惩戒偷取史诗野怪" },
    StatColumnDef { name: "epic_monster_kills_near_enemy_jungler", col_type: SqlColumnType::Integer, label_zh: "敌方打野附近击杀史诗野怪" },
    StatColumnDef { name: "epic_monster_kills_within_30_seconds_of_spawn", col_type: SqlColumnType::Integer, label_zh: "刷新30秒内击杀史诗野怪" },
    StatColumnDef { name: "jungler_takedowns_near_damaged_epic_monster", col_type: SqlColumnType::Integer, label_zh: "打野在受伤史诗野怪附近击杀" },
    StatColumnDef { name: "void_monster_kill", col_type: SqlColumnType::Integer, label_zh: "虚空野怪击杀" },
    StatColumnDef { name: "allied_jungle_monster_kills", col_type: SqlColumnType::Integer, label_zh: "己方野怪击杀" },
    StatColumnDef { name: "enemy_jungle_monster_kills", col_type: SqlColumnType::Integer, label_zh: "敌方野怪击杀" },
    StatColumnDef { name: "scuttle_crab_kills", col_type: SqlColumnType::Integer, label_zh: "河蟹击杀" },
    StatColumnDef { name: "buffs_stolen", col_type: SqlColumnType::Integer, label_zh: "偷取BUFF" },
    StatColumnDef { name: "jungle_cs_before_10_minutes", col_type: SqlColumnType::Integer, label_zh: "十分钟前野区补刀" },
    StatColumnDef { name: "initial_buff_count", col_type: SqlColumnType::Integer, label_zh: "初始BUFF数量" },
    StatColumnDef { name: "initial_crab_count", col_type: SqlColumnType::Integer, label_zh: "初始河蟹数量" },
    StatColumnDef { name: "more_enemy_jungle_than_opponent", col_type: SqlColumnType::Integer, label_zh: "反野数量领先" },
    StatColumnDef { name: "kda", col_type: SqlColumnType::Real, label_zh: "KDA" },
    StatColumnDef { name: "kill_participation_rate", col_type: SqlColumnType::Real, label_zh: "击杀参与率" },
    StatColumnDef { name: "damage_per_minute", col_type: SqlColumnType::Real, label_zh: "每分钟伤害" },
    StatColumnDef { name: "gold_per_minute", col_type: SqlColumnType::Real, label_zh: "每分钟金币" },
    StatColumnDef { name: "damage_taken_on_team_percentage", col_type: SqlColumnType::Real, label_zh: "团队承伤占比" },
    StatColumnDef { name: "team_damage_percentage", col_type: SqlColumnType::Real, label_zh: "团队伤害占比" },
    StatColumnDef { name: "ability_uses", col_type: SqlColumnType::Integer, label_zh: "技能使用次数" },
    StatColumnDef { name: "spell1_casts", col_type: SqlColumnType::Integer, label_zh: "Q技能施放" },
    StatColumnDef { name: "spell2_casts", col_type: SqlColumnType::Integer, label_zh: "W技能施放" },
    StatColumnDef { name: "spell3_casts", col_type: SqlColumnType::Integer, label_zh: "E技能施放" },
    StatColumnDef { name: "spell4_casts", col_type: SqlColumnType::Integer, label_zh: "R技能施放" },
    StatColumnDef { name: "summoner1_casts", col_type: SqlColumnType::Integer, label_zh: "召唤师技能1施放" },
    StatColumnDef { name: "summoner2_casts", col_type: SqlColumnType::Integer, label_zh: "召唤师技能2施放" },
    StatColumnDef { name: "deaths_by_enemy_champs", col_type: SqlColumnType::Integer, label_zh: "被敌方英雄击杀" },
    StatColumnDef { name: "survived_single_digit_hp_count", col_type: SqlColumnType::Integer, label_zh: "个位数生命存活" },
    StatColumnDef { name: "took_large_damage_survived", col_type: SqlColumnType::Integer, label_zh: "承受大量伤害存活" },
    StatColumnDef { name: "killed_champ_took_full_team_damage_survived", col_type: SqlColumnType::Integer, label_zh: "击杀后承受全队伤害存活" },
    StatColumnDef { name: "save_ally_from_death", col_type: SqlColumnType::Integer, label_zh: "救队友于死亡" },
    StatColumnDef { name: "skillshots_dodged", col_type: SqlColumnType::Integer, label_zh: "躲避技巧技能" },
    StatColumnDef { name: "skillshots_hit", col_type: SqlColumnType::Integer, label_zh: "命中技巧技能" },
    StatColumnDef { name: "snowballs_hit", col_type: SqlColumnType::Integer, label_zh: "命中雪球" },
    StatColumnDef { name: "dodge_skill_shots_small_window", col_type: SqlColumnType::Integer, label_zh: "短时间内躲避技巧技能" },
    StatColumnDef { name: "land_skill_shots_early_game", col_type: SqlColumnType::Integer, label_zh: "早期命中技巧技能" },
    StatColumnDef { name: "blast_cone_opposite_opponent_count", col_type: SqlColumnType::Integer, label_zh: "爆炸果实击退敌人" },
    StatColumnDef { name: "quick_cleanse", col_type: SqlColumnType::Integer, label_zh: "快速净化" },
    StatColumnDef { name: "danced_with_rift_herald", col_type: SqlColumnType::Integer, label_zh: "与先锋共舞" },
    StatColumnDef { name: "fist_bump_participation", col_type: SqlColumnType::Integer, label_zh: "碰拳参与" },
    StatColumnDef { name: "flawless_aces", col_type: SqlColumnType::Integer, label_zh: "完美团灭" },
    StatColumnDef { name: "double_aces", col_type: SqlColumnType::Integer, label_zh: "双重团灭" },
    StatColumnDef { name: "aces_before_15_minutes", col_type: SqlColumnType::Integer, label_zh: "十分钟前团灭敌方" },
    StatColumnDef { name: "full_team_takedown", col_type: SqlColumnType::Integer, label_zh: "全队参与击杀" },
    StatColumnDef { name: "assist_12_streak_count", col_type: SqlColumnType::Integer, label_zh: "12连助攻" },
    StatColumnDef { name: "game_ended_in_early_surrender", col_type: SqlColumnType::Boolean, label_zh: "重开投降" },
    StatColumnDef { name: "game_ended_in_surrender", col_type: SqlColumnType::Boolean, label_zh: "游戏以投降结束" },
    StatColumnDef { name: "team_early_surrendered", col_type: SqlColumnType::Boolean, label_zh: "队伍提前投降" },
    StatColumnDef { name: "champ_level", col_type: SqlColumnType::Integer, label_zh: "英雄等级" },
    StatColumnDef { name: "champ_experience", col_type: SqlColumnType::Integer, label_zh: "英雄经验" },
    StatColumnDef { name: "time_played", col_type: SqlColumnType::Integer, label_zh: "游玩时长" },
    StatColumnDef { name: "total_time_spent_dead", col_type: SqlColumnType::Integer, label_zh: "死亡时长" },
    StatColumnDef { name: "first_blood_kill", col_type: SqlColumnType::Boolean, label_zh: "一血" },
    StatColumnDef { name: "first_blood_assist", col_type: SqlColumnType::Boolean, label_zh: "一血助攻" },
    StatColumnDef { name: "baron_kills", col_type: SqlColumnType::Integer, label_zh: "大龙击杀" },
    StatColumnDef { name: "dragon_kills", col_type: SqlColumnType::Integer, label_zh: "小龙击杀" },
    StatColumnDef { name: "kills_near_enemy_turret", col_type: SqlColumnType::Integer, label_zh: "敌方塔下击杀" },
    StatColumnDef { name: "kills_under_own_turret", col_type: SqlColumnType::Integer, label_zh: "己方塔下击杀" },
    StatColumnDef { name: "unseen_recalls", col_type: SqlColumnType::Integer, label_zh: "未被发现回城" },
    StatColumnDef { name: "effective_heal_and_shielding", col_type: SqlColumnType::Integer, label_zh: "有效治疗和护盾" },
    StatColumnDef { name: "bounty_gold", col_type: SqlColumnType::Integer, label_zh: "赏金金币" },
    StatColumnDef { name: "lane_minions_first_10_minutes", col_type: SqlColumnType::Integer, label_zh: "前十分钟线上补刀" },
    StatColumnDef { name: "twenty_minions_in_3_seconds_count", col_type: SqlColumnType::Integer, label_zh: "三秒内二十补刀" },
    StatColumnDef { name: "legendary_count", col_type: SqlColumnType::Integer, label_zh: "超神次数" },
    StatColumnDef { name: "perfect_game", col_type: SqlColumnType::Integer, label_zh: "完美游戏" },
    StatColumnDef { name: "max_kill_deficit", col_type: SqlColumnType::Integer, label_zh: "最大击杀劣势" },
    StatColumnDef { name: "max_level_lead_lane_opponent", col_type: SqlColumnType::Integer, label_zh: "对线对手最大等级领先" },
    StatColumnDef { name: "complete_support_quest_in_time", col_type: SqlColumnType::Integer, label_zh: "按时完成辅助任务" },
    StatColumnDef { name: "mejais_full_stack_in_time", col_type: SqlColumnType::Integer, label_zh: "按时满层杀人书" },
    StatColumnDef { name: "healing_from_level_objects", col_type: SqlColumnType::Integer, label_zh: "地图资源治疗" },
    StatColumnDef { name: "game_length", col_type: SqlColumnType::Integer, label_zh: "游戏总时长" },

    // === 9 pre-computed calc_* metrics ===
    StatColumnDef { name: "calc_cs_per_minute", col_type: SqlColumnType::Real, label_zh: "分均补刀 (进阶)" },
    StatColumnDef { name: "calc_wards_placed_per_minute", col_type: SqlColumnType::Real, label_zh: "分均插眼 (进阶)" },
    StatColumnDef { name: "calc_wards_killed_per_minute", col_type: SqlColumnType::Real, label_zh: "分均排眼 (进阶)" },
    StatColumnDef { name: "calc_damage_to_champs_per_minute", col_type: SqlColumnType::Real, label_zh: "分均对英雄伤害 (进阶)" },
    StatColumnDef { name: "calc_damage_taken_per_minute", col_type: SqlColumnType::Real, label_zh: "分均承伤 (进阶)" },
    StatColumnDef { name: "calc_heal_per_minute", col_type: SqlColumnType::Real, label_zh: "分均治疗 (进阶)" },
    StatColumnDef { name: "calc_cc_time_per_minute", col_type: SqlColumnType::Real, label_zh: "分均控制时长 (进阶)" },
    StatColumnDef { name: "calc_objective_damage_per_minute", col_type: SqlColumnType::Real, label_zh: "分均对战略点伤害 (进阶)" },
    StatColumnDef { name: "calc_kda", col_type: SqlColumnType::Real, label_zh: "精确KDA (进阶)" },
];

pub static MATCH_GAMES_WHITELIST: LazyLock<HashSet<&'static str>> = LazyLock::new(|| {
    let mut set = HashSet::with_capacity(META_COLUMNS.len() + STAT_COLUMNS.len());
    for col in META_COLUMNS {
        set.insert(*col);
    }
    for def in STAT_COLUMNS {
        set.insert(def.name);
    }
    set
});

pub static MATCH_ITEMS_WHITELIST: LazyLock<HashSet<&'static str>> = LazyLock::new(|| {
    MATCH_ITEMS_COLUMNS.iter().copied().collect()
});

pub static MATCH_AUGMENTS_WHITELIST: LazyLock<HashSet<&'static str>> = LazyLock::new(|| {
    MATCH_AUGMENTS_COLUMNS.iter().copied().collect()
});

pub fn is_valid_column_for_entity(entity: &str, column: &str) -> bool {
    match entity {
        "match_items" => MATCH_ITEMS_WHITELIST.contains(column),
        "match_augments" => MATCH_AUGMENTS_WHITELIST.contains(column),
        _ => MATCH_GAMES_WHITELIST.contains(column),
    }
}

pub fn stat_column_type(name: &str) -> Option<SqlColumnType> {
    STAT_COLUMNS.iter().find(|c| c.name == name).map(|c| c.col_type)
}

pub fn stat_category(name: &str) -> &'static str {
    if name.ends_with("_pings") {
        return "pings";
    }
    if name.contains("vision") || name.contains("ward") {
        return "vision";
    }
    if name.contains("spell")
        || name.contains("summoner")
        || name == "ability_uses"
        || name.contains("skillshot")
        || name.contains("skill_shot")
        || name == "snowballs_hit"
        || name == "blast_cone_opposite_opponent_count"
        || name == "quick_cleanse"
    {
        return "skills";
    }
    if name.contains("shield")
        || name.contains("heal")
        || name.contains("cc_")
        || name.contains("ccing")
        || name.contains("immobilize")
        || name == "knock_enemy_into_team_and_kill"
        || name == "complete_support_quest_in_time"
    {
        return "support_cc";
    }
    if name.contains("turret")
        || name.contains("tower")
        || name.contains("inhibitor")
        || name.contains("nexus")
        || name.contains("objective")
        || name.contains("baron")
        || name.contains("dragon")
        || name.contains("herald")
        || name.contains("epic_monster")
        || name.contains("void_monster")
        || name.contains("jungle_monster")
        || name.contains("scuttle_crab")
        || name.contains("buff")
        || name.contains("crab")
        || name.contains("jungle_cs")
        || name == "more_enemy_jungle_than_opponent"
    {
        return "objectives";
    }
    if name.contains("gold")
        || name.contains("minion")
        || name.contains("cs_")
        || name.contains("laning_phase")
        || name.contains("purchased")
    {
        return "economy";
    }
    if name.contains("damage") {
        return "damage";
    }
    if name == "kills"
        || name == "deaths"
        || name == "assists"
        || name.contains("kill")
        || name.contains("kda")
        || name.contains("takedown")
        || name.contains("ace")
        || name.contains("first_blood")
        || name.contains("survived")
        || name == "save_ally_from_death"
        || name == "longest_time_spent_living"
        || name == "largest_critical_strike"
        || name == "assist_12_streak_count"
        || name == "legendary_count"
        || name == "deaths_by_enemy_champs"
    {
        return "combat";
    }
    "misc"
}

const CORE_STAT_FIELDS: &[&str] = &[
    "kills",
    "deaths",
    "assists",
    "kda",
    "calc_kda",
    "kill_participation_rate",
    "solo_kills",
    "penta_kills",
    "first_blood_kill",
    "total_damage_dealt_to_champions",
    "damage_per_minute",
    "calc_damage_to_champs_per_minute",
    "team_damage_percentage",
    "damage_gold_efficiency",
    "total_damage_taken",
    "damage_taken_on_team_percentage",
    "damage_self_mitigated",
    "total_damage_shielded_on_teammates",
    "total_heal",
    "total_heals_on_teammates",
    "effective_heal_and_shielding",
    "time_ccing_others",
    "calc_cc_time_per_minute",
    "vision_score",
    "vision_score_per_minute",
    "wards_placed",
    "wards_killed",
    "control_wards_placed",
    "gold_earned",
    "gold_per_minute",
    "total_minions_killed",
    "calc_cs_per_minute",
    "turret_takedowns",
    "turret_plates_taken",
    "damage_dealt_to_objectives",
    "dragon_takedowns",
    "baron_takedowns",
    "spell1_casts",
    "spell2_casts",
    "spell3_casts",
    "spell4_casts",
    "enemy_missing_pings",
    "total_time_spent_dead",
];

struct MetaColDesc {
    field: &'static str,
    col_type: &'static str,
    label: &'static str,
    entities: &'static [&'static str],
}

const METADATA_DESCRIPTORS: &[MetaColDesc] = &[
    MetaColDesc {
        field: "game_creation",
        col_type: "integer",
        label: "对局时间戳(ms)",
        entities: &["match_games", "match_items", "match_augments"],
    },
    MetaColDesc {
        field: "game_duration",
        col_type: "integer",
        label: "对局时长(秒)",
        entities: &["match_games"],
    },
    MetaColDesc {
        field: "queue_id",
        col_type: "integer",
        label: "匹配队列ID (420单双排/440灵活/450大乱斗/2400海克斯乱斗/1700斗魂)",
        entities: &["match_games", "match_items", "match_augments"],
    },
    MetaColDesc {
        field: "champion_id",
        col_type: "integer",
        label: "英雄ID (如 157=亚索, 61=发条)",
        entities: &["match_games", "match_items", "match_augments"],
    },
    MetaColDesc {
        field: "position",
        col_type: "text",
        label: "分路 (TOP/JUNGLE/MIDDLE/BOTTOM/UTILITY)",
        entities: &["match_games", "match_items", "match_augments"],
    },
    MetaColDesc {
        field: "win",
        col_type: "boolean",
        label: "是否获胜 (1=胜, 0=负；AVG(win)*100 即胜率)",
        entities: &["match_games", "match_items", "match_augments"],
    },
    MetaColDesc {
        field: "team_id",
        col_type: "integer",
        label: "阵营ID (100蓝方/200红方)",
        entities: &["match_games"],
    },
    MetaColDesc {
        field: "platform_id",
        col_type: "text",
        label: "大区标识",
        entities: &["match_games"],
    },
    MetaColDesc {
        field: "game_id",
        col_type: "integer",
        label: "对局ID (可用 aggregate: count 统计场次)",
        entities: &["match_games"],
    },
    MetaColDesc {
        field: "item_id",
        col_type: "integer",
        label: "装备ID (仅 match_items 实体可用)",
        entities: &["match_items"],
    },
    MetaColDesc {
        field: "augment_id",
        col_type: "integer",
        label: "强化符文ID (仅 match_augments 实体可用)",
        entities: &["match_augments"],
    },
];

fn expand_search_terms(raw: &str) -> Vec<String> {
    let mut terms: Vec<String> = Vec::new();
    for part in raw.split(|c: char| c.is_whitespace() || c == ',' || c == '，' || c == '、') {
        let t = part.trim().to_ascii_lowercase();
        if t.is_empty() {
            continue;
        }
        terms.push(t.clone());
        let extras: &[&str] = match t.as_str() {
            "金钱" | "钱" | "经济" | "打钱" => &["金币", "gold", "补刀", "cs"],
            "胜率" | "输赢" | "胜利" => &["win", "获胜"],
            "眼" | "视野" | "插眼" | "排眼" | "真眼" | "假眼" => {
                &["眼", "守卫", "视野", "ward", "vision"]
            }
            "伤害" | "输出" | "打伤害" => &["伤害", "伤转", "damage"],
            "承伤" | "坦度" | "抗伤" => &["承受", "缓和", "taken", "mitigated"],
            "护盾" | "盾" => &["护盾", "shield"],
            "治疗" | "回血" | "奶量" => &["治疗", "heal"],
            "控制" | "控" => &["控制", "定身", "cc", "immobiliz"],
            "亚索" => &["spell3_casts", "e技能", "champion_id", "deaths", "kills"],
            "e技能" | "踏前斩" => &["spell3_casts", "e技能"],
            "q技能" => &["spell1_casts", "q技能"],
            "w技能" => &["spell2_casts", "w技能"],
            "r技能" | "大招" => &["spell4_casts", "r技能"],
            "补刀" | "发育" => &["补刀", "minions", "cs", "gold"],
            "推塔" | "拆塔" | "塔" => &["防御塔", "塔皮", "turret", "tower"],
            "大小龙" | "大龙" | "小龙" | "野怪" | "打野" => {
                &["大龙", "小龙", "先锋", "野怪", "baron", "dragon", "herald", "jungle"]
            }
            "信号" | "问号" => &["信号", "pings"],
            "参团" | "参团率" => &["击杀参与", "kill_participation"],
            "死亡" | "阵亡" | "送" => &["死亡", "deaths", "dead"],
            _ => &[],
        };
        for e in extras {
            terms.push((*e).to_string());
        }
    }
    terms
}

/// Export Orianna's metric schema, entities, AST expression rules, and canonical `PluginConfig`
/// examples so LLM tools (`lol_metrics_schema`) can inspect all 215 fields without guessing.
pub fn describe_schema(
    keyword: Option<&str>,
    entity: Option<&str>,
    include_all: bool,
) -> Value {
    let raw_kw = keyword.unwrap_or("").trim();
    let entity_norm = entity
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty());
    let entity_ref = entity_norm.as_deref();

    let want_all = include_all || raw_kw == "*";
    let search_terms = if raw_kw.is_empty() || raw_kw == "*" {
        Vec::new()
    } else {
        expand_search_terms(raw_kw)
    };

    let entities = json!([
        {
            "name": "match_games",
            "description": "单场对局玩家全量表现表（默认实体，支持基础元数据及全部 215 项 gameplay 指标）",
            "columns": [
                "platform_id", "game_id", "game_creation", "game_duration",
                "queue_id", "champion_id", "position", "win", "team_id",
                "...(+215 statColumns)"
            ]
        },
        {
            "name": "match_items",
            "description": "逆透视装备表（每局 item0~item6 展开为多行，仅支持列出的字段，不含 215 项对局统计指标）",
            "extraColumns": ["item_id"],
            "columns": MATCH_ITEMS_COLUMNS
        },
        {
            "name": "match_augments",
            "description": "逆透视强化符文表（斗魂竞技场 / 海克斯大乱斗，仅支持列出的字段，不含 215 项对局统计指标）",
            "extraColumns": ["augment_id"],
            "columns": MATCH_AUGMENTS_COLUMNS
        }
    ]);

    let metadata_columns: Vec<Value> = METADATA_DESCRIPTORS
        .iter()
        .filter(|m| match entity_ref {
            Some(ent) if ent == "match_items" || ent == "match_augments" || ent == "match_games" => {
                m.entities.contains(&ent)
            }
            _ => true,
        })
        .filter(|m| {
            if search_terms.is_empty() {
                return true;
            }
            let f_low = m.field.to_ascii_lowercase();
            let l_low = m.label.to_lowercase();
            search_terms
                .iter()
                .any(|t| f_low.contains(t) || l_low.contains(t))
        })
        .map(|m| {
            json!({
                "field": m.field,
                "type": m.col_type,
                "label": m.label,
            })
        })
        .collect();

    let entity_has_stats = !matches!(entity_ref, Some("match_items") | Some("match_augments"));

    let (stat_columns, truncated): (Vec<Value>, bool) = if !entity_has_stats {
        (Vec::new(), false)
    } else if !search_terms.is_empty() {
        let matched: Vec<Value> = STAT_COLUMNS
            .iter()
            .filter(|def| {
                let name_low = def.name.to_ascii_lowercase();
                let label_low = def.label_zh.to_lowercase();
                let cat_low = stat_category(def.name);
                search_terms
                    .iter()
                    .any(|t| name_low.contains(t) || label_low.contains(t) || cat_low == t)
            })
            .map(|def| {
                json!({
                    "field": def.name,
                    "label": def.label_zh,
                    "category": stat_category(def.name),
                    "type": def.col_type.as_str(),
                })
            })
            .collect();
        (matched, false)
    } else if want_all {
        let all_cols: Vec<Value> = STAT_COLUMNS
            .iter()
            .map(|def| {
                json!({
                    "field": def.name,
                    "label": def.label_zh,
                    "category": stat_category(def.name),
                    "type": def.col_type.as_str(),
                })
            })
            .collect();
        (all_cols, false)
    } else {
        let core_set: HashSet<&str> = CORE_STAT_FIELDS.iter().copied().collect();
        let core_cols: Vec<Value> = STAT_COLUMNS
            .iter()
            .filter(|def| core_set.contains(def.name))
            .map(|def| {
                json!({
                    "field": def.name,
                    "label": def.label_zh,
                    "category": stat_category(def.name),
                    "type": def.col_type.as_str(),
                })
            })
            .collect();
        (core_cols, true)
    };

    let hint = if !entity_has_stats {
        format!(
            "实体 '{}' 仅支持 columns 中列出的基础维度与展开字段（不可直接引用 match_games 的 215 项指标）。",
            entity_ref.unwrap_or("")
        )
    } else if truncated {
        format!(
            "当前返回 {} 项高频核心指标（总计 {} 项）。传入 q=<中英文关键词>（如 视野/伤害/E技能/金钱/护盾/spell3/calc_）可精确检索，或传 all=true / q=* 获取全部 215 项。",
            stat_columns.len(),
            STAT_COLUMNS.len()
        )
    } else if !search_terms.is_empty() && stat_columns.is_empty() && metadata_columns.is_empty() {
        "未匹配到对应字段，可换更简短的中英文词根重试，或传 all=true 浏览全部 215 项指标。".to_string()
    } else {
        format!(
            "已返回 {} 项统计指标（共 {} 项）与 {} 项元数据字段。",
            stat_columns.len(),
            STAT_COLUMNS.len(),
            metadata_columns.len()
        )
    };

    let examples = json!([
        {
            "manifest": {
                "id": "custom_recent_kda_dpm_trend",
                "name": "近期 KDA 与分均伤害趋势",
                "description": "按对局时间顺序追踪最近 20 场的 KDA 与分均对英雄伤害走势",
                "version": "1.0.0",
                "author": "XiaoLe AI"
            },
            "layout": { "grid": "col-span-2", "mount": ["dashboard"] },
            "dataQuery": {
                "entity": "match_games",
                "filters": { "limit": 20 },
                "metrics": [
                    { "field": "calc_kda", "alias": "kda" },
                    { "field": "calc_damage_to_champs_per_minute", "alias": "dpm" },
                    { "field": "game_creation", "alias": "time" }
                ],
                "sortBy": { "field": "time", "direction": "ASC" }
            },
            "visualization": {
                "type": "line",
                "xAxis": { "field": "time", "format": "index" },
                "series": [
                    { "field": "kda", "name": "精确 KDA", "color": "#2C5FA8" },
                    { "field": "dpm", "name": "分均伤害", "color": "#C84B31" }
                ]
            }
        },
        {
            "manifest": {
                "id": "custom_squad_damage_vision_compare",
                "name": "群友输出与视野横向对比",
                "description": "横向对比多位群友最近 20 场的场均对英雄伤害、视野得分与胜率",
                "version": "1.0.0",
                "author": "XiaoLe AI"
            },
            "layout": { "grid": "col-span-2", "mount": ["compare"] },
            "dataQuery": {
                "entity": "match_games",
                "filters": { "limit": 20 },
                "metrics": [
                    { "field": "total_damage_dealt_to_champions", "aggregate": "avg", "alias": "avg_dmg" },
                    { "field": "vision_score", "aggregate": "avg", "alias": "avg_vision" },
                    { "expression": "ROUND(win * 100.0, 1)", "aggregate": "avg", "alias": "win_rate" }
                ]
            },
            "visualization": {
                "type": "bar",
                "compareMode": "aggregate",
                "series": [
                    { "field": "avg_dmg", "name": "场均英雄伤害", "color": "#2C5FA8" },
                    { "field": "avg_vision", "name": "场均视野得分", "color": "#2A7E5A" }
                ]
            }
        }
    ]);

    json!({
        "entities": entities,
        "metadataColumns": metadata_columns,
        "statColumns": stat_columns,
        "totalStatColumns": STAT_COLUMNS.len(),
        "matchedStatColumns": stat_columns.len(),
        "truncated": truncated,
        "query": raw_kw,
        "entityFilter": entity_norm,
        "hint": hint,
        "aggregates": ["avg", "sum", "max", "min", "count"],
        "vizTypes": ["line", "bar", "radar", "pie", "scatter", "stat-card", "list"],
        "compareModes": ["overlay", "aggregate"],
        "expressionRules": {
            "operators": ["+", "-", "*", "/", "(", ")"],
            "functions": ["MAX(a,b,...)", "MIN(a,b,...)", "ABS(x)", "ROUND(x[,d])", "IFNULL(a,b)", "CAST(x AS REAL|INTEGER)"],
            "notes": [
                "使用自定义 expression 时必须提供 alias（以字母/汉字/下划线开头，1~64 字符，禁止空格和标点）",
                "禁止子查询、分号或白名单外函数/字段；胜率可用 expression: \"win * 100.0\" 配合 aggregate: \"avg\"",
                "filters.limit 最大 2000，outputLimit 最大 500；filters 支持 matchResult(win|loss|all)、queueId、championId、position、itemId、augmentId"
            ]
        },
        "examples": examples
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stat_columns_count_and_uniqueness() {
        assert_eq!(STAT_COLUMNS.len(), 215);
        let mut seen = HashSet::new();
        for def in STAT_COLUMNS {
            assert!(seen.insert(def.name), "Duplicate stat column: {}", def.name);
            assert!(
                !META_COLUMNS.contains(&def.name),
                "Stat column overlaps meta column: {}",
                def.name
            );
        }
    }

    #[test]
    fn describe_schema_supports_default_all_entity_and_bilingual_keywords() {
        // Default summary returns curated core metrics with totalStatColumns = 215
        let def = describe_schema(None, None, false);
        assert_eq!(def["totalStatColumns"], 215);
        assert_eq!(def["truncated"], true);
        let core_len = def["statColumns"].as_array().unwrap().len();
        assert!(core_len >= 30 && core_len < 100);
        assert_eq!(def["examples"].as_array().unwrap().len(), 2);

        // Full dump via all=true or q="*"
        let full = describe_schema(None, None, true);
        assert_eq!(full["statColumns"].as_array().unwrap().len(), 215);
        assert_eq!(full["truncated"], false);
        let star = describe_schema(Some("*"), None, false);
        assert_eq!(star["statColumns"].as_array().unwrap().len(), 215);

        // Chinese keywords & synonyms
        for (kw, expected_field) in [
            ("眼", "wards_placed"),
            ("视野", "vision_score"),
            ("伤害", "total_damage_dealt_to_champions"),
            ("亚索", "spell3_casts"),
            ("E技能", "spell3_casts"),
            ("金钱", "gold_earned"),
            ("护盾", "total_damage_shielded_on_teammates"),
            ("治疗", "total_heal"),
            ("控制", "time_ccing_others"),
        ] {
            let res = describe_schema(Some(kw), None, false);
            let fields: Vec<&str> = res["statColumns"]
                .as_array()
                .unwrap()
                .iter()
                .filter_map(|v| v["field"].as_str())
                .collect();
            assert!(
                fields.contains(&expected_field),
                "keyword '{}' should find '{}', got {:?}",
                kw,
                expected_field,
                fields
            );
        }

        // Win rate maps to metadataColumns `win`
        let wr = describe_schema(Some("胜率"), None, false);
        let meta_fields: Vec<&str> = wr["metadataColumns"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|v| v["field"].as_str())
            .collect();
        assert!(meta_fields.contains(&"win"));

        // English keywords
        for (kw, expected_field) in [
            ("spell3", "spell3_casts"),
            ("vision", "vision_score"),
            ("damage", "damage_per_minute"),
            ("calc_", "calc_kda"),
        ] {
            let res = describe_schema(Some(kw), None, false);
            let fields: Vec<&str> = res["statColumns"]
                .as_array()
                .unwrap()
                .iter()
                .filter_map(|v| v["field"].as_str())
                .collect();
            assert!(fields.contains(&expected_field), "English keyword '{}' missed '{}'", kw, expected_field);
        }

        // Entity filter for match_items hides match_games stat columns and keeps item_id
        let items = describe_schema(None, Some("match_items"), true);
        assert!(items["statColumns"].as_array().unwrap().is_empty());
        let item_meta: Vec<&str> = items["metadataColumns"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|v| v["field"].as_str())
            .collect();
        assert!(item_meta.contains(&"item_id"));
        assert!(!item_meta.contains(&"augment_id"));
    }
}
