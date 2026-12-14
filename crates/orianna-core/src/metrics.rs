//! Single source of truth for Orianna's match schema, metric whitelist, and SQL types.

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
}
