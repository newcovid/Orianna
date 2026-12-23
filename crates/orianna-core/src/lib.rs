pub mod error;
pub mod metrics;
pub mod models;
pub mod plugin_compiler;
pub mod schema;
pub mod security;
pub mod storage;
pub mod timeline_analytics;

pub use error::{CoreError, CoreResult};
pub use metrics::{
    describe_schema, is_anti_heal_completed_item, is_anti_heal_item, is_anti_shield_item,
    ANTI_HEAL_COMPLETED_ITEM_IDS, ANTI_HEAL_COMPONENT_ITEM_IDS, ANTI_HEAL_ITEM_IDS,
    ANTI_SHIELD_ITEM_IDS,
};
pub use models::{
    classify_notable_item, parse_sgp_game_summary, parse_sgp_timeline, DbStats, IngestStats,
    MatchBundle, MatchFullDetail, MatchListFilter, MatchListPage, MatchRecord, ParticipantRecord,
    PlayerCacheRow, SquadSynergyRow, TeamRecord, TimelineDamageSource, TimelineItemEvent,
    TimelineLevelEvent, TimelineSummary, TimelineWardEvent, WeeklyPlayerSummary,
    TIMELINE_SCHEMA_VERSION,
};
pub use plugin_compiler::{
    compile_plugin_sql, compile_safe_expression, validate_plugin_config, FilterCondition,
    FilterOp, FilterScalar, FilterValue, GlobalFilters, PlayerDataset, PlayerQueryInput,
    PluginConfig, PluginDataQuery, PluginEntity, PluginFilters, ValidationReport,
};
pub use storage::{MatchContextScope, OriannaDb};
pub use timeline_analytics::{
    analyze_laning_phase, analyze_match_timeline_bundle, analyze_objective_fights,
    analyze_player_pacing, analyze_timeline_overview, analyze_turning_points, format_mm_ss,
    LaningPhaseSlice, ObjectiveFightsSlice, PlayerPacingSlice, TimelineAnalysisBundle,
    TimelineOverviewSlice, TurningPointsSlice,
};

#[cfg(test)]
mod integration_tests {
    use super::*;
    use rusqlite::Connection;
    use serde_json::json;

    fn sample_sgp_game(game_id: i64, queue_id: i64) -> serde_json::Value {
        let mut participants = Vec::new();
        for idx in 1..=10 {
            let team_id = if idx <= 5 { 100 } else { 200 };
            participants.push(json!({
                "participantId": idx,
                "teamId": team_id,
                "puuid": format!("puuid-{}", idx),
                "riotIdGameName": format!("Player{}", idx),
                "riotIdTagline": "CN1",
                "summonerName": format!("OldName{}", idx),
                "summonerLevel": 100 + idx,
                "profileIcon": 500 + idx,
                "championId": if idx == 1 { 157 } else { 60 + idx },
                "championName": if idx == 1 { "Yasuo" } else { "Orianna" },
                "teamPosition": match (idx - 1) % 5 {
                    0 => "TOP",
                    1 => "JUNGLE",
                    2 => "MIDDLE",
                    3 => "BOTTOM",
                    _ => "UTILITY",
                },
                "win": team_id == 100,
                "kills": 8 + (idx % 3),
                "deaths": 2,
                "assists": 6,
                "goldEarned": 12000,
                "totalDamageDealtToChampions": 24000,
                "totalMinionsKilled": 180,
                "neutralMinionsKilled": 20,
                "visionScore": 30,
                "wardsPlaced": 12,
                "wardsKilled": 4,
                "spell3Casts": 145,
                "item0": 3031,
                "item1": 3006,
                "playerAugment1": if queue_id == 2400 { 1004 } else { 0 },
                "challenges": {
                    "kda": 7.0,
                    "killParticipation": 0.65,
                    "damagePerMinute": 800.0,
                    "goldPerMinute": 400.0,
                    "visionScorePerMinute": 1.0,
                    "controlWardsPlaced": 3,
                    "stealthWardsPlaced": 9
                },
                "perks": {
                    "styles": [
                        { "description": "primaryStyle", "style": 8000, "selections": [{ "perk": 8008 }] },
                        { "description": "subStyle", "style": 8100, "selections": [{ "perk": 8139 }] }
                    ]
                }
            }));
        }

        json!({
            "json": {
                "gameId": game_id,
                "platformId": "HN1",
                "gameCreation": 1765000000000i64 + game_id,
                "gameDuration": 1800,
                "gameMode": if queue_id == 2400 { "KIWI" } else { "CLASSIC" },
                "gameVersion": "26.24.1",
                "queueId": queue_id,
                "teams": [
                    { "teamId": 100, "win": true, "bans": [{ "championId": 157, "pickTurn": 1 }], "objectives": { "baron": { "first": true, "kills": 1 }, "dragon": { "first": true, "kills": 3 } } },
                    { "teamId": 200, "win": false, "bans": [], "objectives": { "baron": { "first": false, "kills": 0 }, "dragon": { "first": false, "kills": 1 } } }
                ],
                "participants": participants
            }
        })
    }

    #[test]
    fn ingests_10_players_timeline_and_computes_squad_synergy() {
        let db = OriannaDb::open_in_memory().unwrap();
        let g1 = parse_sgp_game_summary(&sample_sgp_game(9001, 440), "TENCENT_HN1").unwrap();
        let g2 = parse_sgp_game_summary(&sample_sgp_game(9002, 2400), "TENCENT_HN1").unwrap();

        let stats = db.upsert_matches(&[g1, g2]).unwrap();
        assert_eq!(stats.matches_inserted, 2);
        assert_eq!(stats.participants_upserted, 20);

        // Timeline ingest
        let raw_tl = json!({
            "json": {
                "frameInterval": 60000,
                "participants": [
                    { "participantId": 1, "puuid": "puuid-1" },
                    { "participantId": 6, "puuid": "puuid-6" }
                ],
                "frames": [
                    {
                        "timestamp": 60000,
                        "participantFrames": {
                            "1": { "participantId": 1, "totalGold": 1500, "xp": 900, "level": 3, "minionsKilled": 12, "jungleMinionsKilled": 0, "damageStats": { "totalDamageDoneToChampions": 450 } },
                            "6": { "participantId": 6, "totalGold": 1200, "xp": 800, "level": 3, "minionsKilled": 10, "jungleMinionsKilled": 0, "damageStats": { "totalDamageDoneToChampions": 300 } }
                        },
                        "events": [
                            { "type": "CHAMPION_KILL", "timestamp": 55000, "killerId": 1, "victimId": 6, "assistingParticipantIds": [2], "position": { "x": 5000, "y": 6000 } }
                        ]
                    }
                ]
            }
        });
        let tl = parse_sgp_timeline(&raw_tl).unwrap();
        db.upsert_timeline("TENCENT_HN1", 9001, &tl).unwrap();
        assert!(db.has_timeline("TENCENT_HN1", 9001).unwrap());

        // Re-upserting match MUST NOT cascade-delete timeline
        let g1_again = parse_sgp_game_summary(&sample_sgp_game(9001, 440), "TENCENT_HN1").unwrap();
        db.upsert_matches(&[g1_again]).unwrap();
        assert!(db.has_timeline("TENCENT_HN1", 9001).unwrap());

        // Full 10-player detail
        let detail = db.get_match_detail("TENCENT_HN1", 9001).unwrap().unwrap();
        assert_eq!(detail.participants.len(), 10);
        assert_eq!(detail.match_info.game_version, "26.24.1");
        assert!(detail.timeline.is_some());
        assert_eq!(detail.timeline.unwrap().key_events.len(), 1);

        // Squad synergy (puuid-1 played 2 games with puuid-2..5 on team 100)
        let synergy = db.get_squad_synergy("puuid-1", 50, 2).unwrap();
        assert_eq!(synergy.len(), 4);
        assert_eq!(synergy[0].games_together, 2);
        assert_eq!(synergy[0].win_rate, 1.0);
    }

    #[test]
    fn runs_all_builtin_plugins_against_v2_schema() {
        let db = OriannaDb::open_in_memory().unwrap();
        let g1 = parse_sgp_game_summary(&sample_sgp_game(1001, 440), "TENCENT_HN1").unwrap();
        let g2 = parse_sgp_game_summary(&sample_sgp_game(1002, 2400), "TENCENT_HN1").unwrap();
        db.upsert_matches(&[g1, g2]).unwrap();

        let plugin_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../src/assets/plugins");
        let players = vec![PlayerQueryInput {
            puuid: "puuid-1".into(),
            game_name: "Player1".into(),
        }];

        let mut tested = 0;
        for entry in std::fs::read_dir(&plugin_dir).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().and_then(|s| s.to_str()) != Some("json") {
                continue;
            }
            let content = std::fs::read_to_string(&path).unwrap();
            let cfg: PluginConfig = serde_json::from_str(&content)
                .unwrap_or_else(|e| panic!("Failed to parse plugin {:?}: {}", path, e));
            let report = validate_plugin_config(&cfg);
            assert!(
                report.valid,
                "Builtin plugin {:?} failed validation: {:?}",
                path, report.errors
            );
            let ds = db.run_plugin_query(&cfg.data_query, &players, None).unwrap();
            assert_eq!(ds.len(), 1);
            assert!(
                !ds[0].rows.is_empty(),
                "Builtin plugin {:?} returned no rows",
                path
            );
            tested += 1;
        }
        assert!(tested >= 7, "Expected at least 7 builtin plugins, got {}", tested);
    }

    #[test]
    fn migrates_legacy_v1_match_games_table_losslessly() {
        let mut conn = Connection::open_in_memory().unwrap();
        // Simulate a v1.1 database with legacy physical `match_games` table
        conn.execute_batch(
            "CREATE TABLE match_games (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                game_id INTEGER NOT NULL,
                puuid TEXT NOT NULL,
                champion_id INTEGER NOT NULL,
                game_mode TEXT NOT NULL,
                queue_id INTEGER NOT NULL,
                game_creation INTEGER NOT NULL,
                game_duration INTEGER NOT NULL,
                win BOOLEAN NOT NULL,
                position TEXT,
                kills INTEGER DEFAULT 0,
                deaths INTEGER DEFAULT 0,
                assists INTEGER DEFAULT 0,
                calc_kda REAL DEFAULT 0,
                UNIQUE(game_id, puuid)
            );
            INSERT INTO match_games (game_id, puuid, champion_id, game_mode, queue_id, game_creation, game_duration, win, position, kills, deaths, assists, calc_kda)
            VALUES (77777, 'legacy-p1', 61, 'CLASSIC', 420, 1750000000000, 1900, 1, 'MIDDLE', 10, 2, 8, 9.0);",
        )
        .unwrap();

        schema::run_migrations(&mut conn).unwrap();

        // Check migrated into matches & match_participants
        let count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM match_participants WHERE game_id = 77777 AND puuid = 'legacy-p1' AND kills = 10",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(count, 1);

        // Compatibility view `match_games` works
        let view_kills: i64 = conn
            .query_row(
                "SELECT kills FROM match_games WHERE game_id = 77777",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(view_kills, 10);
    }

    #[test]
    fn exports_and_reimports_both_v2_and_legacy_v1_json() {
        let db = OriannaDb::open_in_memory().unwrap();
        let g1 = parse_sgp_game_summary(&sample_sgp_game(5555, 420), "TENCENT_HN1").unwrap();
        db.upsert_matches(&[g1]).unwrap();

        let exported = db.export_matches_json().unwrap();
        let db2 = OriannaDb::open_in_memory().unwrap();
        let stats = db2.import_matches_json(&exported).unwrap();
        assert_eq!(stats.matches_inserted, 1);
        assert_eq!(stats.participants_upserted, 10);

        // Legacy v1 flat array import
        let legacy_json = json!([{
            "id": 1,
            "game_id": 8888,
            "puuid": "old-p",
            "champion_id": 61,
            "game_mode": "ARAM",
            "queue_id": 450,
            "game_creation": 1750000000000i64,
            "game_duration": 1200,
            "win": 1,
            "position": "",
            "kills": 12,
            "deaths": 3,
            "assists": 15
        }])
        .to_string();
        let legacy_stats = db2.import_matches_json(&legacy_json).unwrap();
        assert_eq!(legacy_stats.matches_inserted, 1);
        assert_eq!(legacy_stats.participants_upserted, 1);
    }

    #[test]
    fn migrates_v1_schema_to_v2_idempotently() {
        let mut conn = Connection::open_in_memory().unwrap();
        // Simulate an existing v1 database (user_version = 1, without hub_synced_at columns)
        conn.execute_batch(
            "PRAGMA foreign_keys = ON;
             CREATE TABLE matches (
                platform_id TEXT NOT NULL,
                game_id INTEGER NOT NULL,
                game_creation INTEGER NOT NULL DEFAULT 0,
                game_duration INTEGER NOT NULL DEFAULT 0,
                game_mode TEXT NOT NULL DEFAULT '',
                game_type TEXT NOT NULL DEFAULT '',
                game_version TEXT NOT NULL DEFAULT '',
                queue_id INTEGER NOT NULL DEFAULT 0,
                map_id INTEGER NOT NULL DEFAULT 0,
                season_id INTEGER NOT NULL DEFAULT 0,
                end_of_game_result TEXT NOT NULL DEFAULT '',
                ingest_source TEXT NOT NULL DEFAULT 'sgp',
                teams_json TEXT NOT NULL DEFAULT '[]',
                created_at INTEGER NOT NULL DEFAULT 0,
                PRIMARY KEY (platform_id, game_id)
             );
             CREATE TABLE match_timelines (
                platform_id TEXT NOT NULL,
                game_id INTEGER NOT NULL,
                frame_interval INTEGER NOT NULL DEFAULT 60000,
                summary_json TEXT NOT NULL,
                fetched_at INTEGER NOT NULL DEFAULT 0,
                PRIMARY KEY (platform_id, game_id),
                FOREIGN KEY (platform_id, game_id) REFERENCES matches(platform_id, game_id) ON DELETE CASCADE
             );
             INSERT INTO matches (platform_id, game_id, game_creation) VALUES ('TENCENT_HN1', 10001, 1765000010001);
             INSERT INTO match_timelines (platform_id, game_id, summary_json) VALUES ('TENCENT_HN1', 10001, '{\"frame_interval\":60000,\"frames\":[],\"key_events\":[]}');
             PRAGMA user_version = 1;",
        )
        .unwrap();

        schema::run_migrations(&mut conn).unwrap();

        let version: i32 = conn
            .query_row("PRAGMA user_version;", [], |r| r.get(0))
            .unwrap();
        assert_eq!(version, 2);

        let unsynced_matches: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM matches WHERE hub_synced_at IS NULL",
                [],
                |r| r.get(0),
            )
            .unwrap();
        let unsynced_timelines: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM match_timelines WHERE hub_synced_at IS NULL",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(unsynced_matches, 1);
        assert_eq!(unsynced_timelines, 1);

        // Verify idempotency even if user_version is rolled back to 1 with columns already present
        conn.pragma_update(None, "user_version", 1i32).unwrap();
        schema::run_migrations(&mut conn).unwrap();
        let version_after: i32 = conn
            .query_row("PRAGMA user_version;", [], |r| r.get(0))
            .unwrap();
        assert_eq!(version_after, 2);
    }

    #[test]
    fn tracks_unsynced_hub_matches_and_timelines() {
        let db = OriannaDb::open_in_memory().unwrap();
        let g1 = parse_sgp_game_summary(&sample_sgp_game(3001, 420), "TENCENT_HN1").unwrap();
        let g2 = parse_sgp_game_summary(&sample_sgp_game(3002, 420), "TENCENT_HN1").unwrap();
        let g3 = parse_sgp_game_summary(&sample_sgp_game(3003, 440), "TENCENT_HN1").unwrap();
        db.upsert_matches(&[g1, g2, g3]).unwrap();

        let tl = parse_sgp_timeline(&json!({
            "json": {
                "frameInterval": 60000,
                "participants": [{ "participantId": 1, "puuid": "puuid-1" }],
                "frames": [
                    { "timestamp": 0, "participantFrames": {}, "events": [] }
                ]
            }
        }))
        .unwrap();
        db.upsert_timeline("TENCENT_HN1", 3001, &tl).unwrap();
        db.upsert_timeline("TENCENT_HN1", 3003, &tl).unwrap();

        assert_eq!(db.count_unsynced_hub().unwrap(), (3, 2));

        // Newest 2 unsynced matches (game_creation = base + game_id -> 3003, 3002)
        let batch = db.list_unsynced_matches(2).unwrap();
        assert_eq!(batch.len(), 2);
        assert_eq!(batch[0].match_info.game_id, 3003);
        assert_eq!(batch[0].participants.len(), 10);
        assert_eq!(batch[1].match_info.game_id, 3002);

        let keys: Vec<(String, i64)> = batch
            .iter()
            .map(|b| (b.match_info.platform_id.clone(), b.match_info.game_id))
            .collect();
        let marked = db.mark_matches_hub_synced(&keys).unwrap();
        assert_eq!(marked, 2);
        assert_eq!(db.count_unsynced_hub().unwrap(), (1, 2));

        // Re-upserting an already-synced match must preserve hub_synced_at
        let g3_again = parse_sgp_game_summary(&sample_sgp_game(3003, 440), "TENCENT_HN1").unwrap();
        db.upsert_matches(&[g3_again]).unwrap();
        assert_eq!(db.count_unsynced_hub().unwrap(), (1, 2));

        // Only 3003's timeline has a synced parent match so far
        let ready_tls = db.list_ready_unsynced_timelines(10).unwrap();
        assert_eq!(ready_tls.len(), 1);
        assert_eq!(ready_tls[0].1, 3003);

        // General list_unsynced_timelines returns both, prioritizing synced parent first
        let all_tls = db.list_unsynced_timelines(10).unwrap();
        assert_eq!(all_tls.len(), 2);
        assert_eq!(all_tls[0].1, 3003);
        assert_eq!(all_tls[1].1, 3001);

        db.mark_timeline_hub_synced("TENCENT_HN1", 3003).unwrap();
        assert_eq!(db.count_unsynced_hub().unwrap(), (1, 1));

        // Re-upserting identical timeline preserves hub_synced_at
        db.upsert_timeline("TENCENT_HN1", 3003, &tl).unwrap();
        assert_eq!(db.count_unsynced_hub().unwrap(), (1, 1));

        // Mark remaining match & timeline synced
        let rest = db.list_unsynced_matches(10).unwrap();
        assert_eq!(rest.len(), 1);
        assert_eq!(rest[0].match_info.game_id, 3001);
        db.mark_matches_hub_synced(&[("TENCENT_HN1".into(), 3001)])
            .unwrap();
        db.mark_timeline_hub_synced("TENCENT_HN1", 3001).unwrap();
        assert_eq!(db.count_unsynced_hub().unwrap(), (0, 0));
    }

    #[test]
    fn parses_rich_v2_timeline_and_computes_all_structured_slices() {
        let db = OriannaDb::open_in_memory().unwrap();
        let g = parse_sgp_game_summary(&sample_sgp_game(77001, 420), "TENCENT_HN1").unwrap();
        db.upsert_matches(&[g]).unwrap();

        // Build realistic 22-minute timeline with frames 0..=21, rich v2 events, undo, grubs, dragon fight, baron fight
        let mut raw_frames = Vec::new();
        for minute in 0..=21i64 {
            let ts = minute * 60_000;
            let mut pf = serde_json::Map::new();
            for pid in 1..=10i64 {
                let is_blue = pid <= 5;
                // Blue top (pid 1) pulls ahead in laning; blue wins big at 16m dragon & 20m baron
                let mut gold = 500 + minute * 360;
                if pid == 1 {
                    gold += minute * 95;
                }
                if is_blue && minute >= 16 {
                    gold += 450;
                }
                if is_blue && minute >= 20 {
                    gold += 700;
                }
                let current_gold = if pid == 6 && minute == 15 {
                    1850 // Red top sitting on unspent gold right before dragon fight!
                } else if pid == 1 && minute == 12 {
                    1750
                } else {
                    420
                };
                let lane_cs = if (pid - 1) % 5 == 1 { minute } else { minute * 7 + if pid == 1 { minute } else { 0 } };
                let jungle_cs = if (pid - 1) % 5 == 1 { minute * 6 } else { 0 };
                pf.insert(
                    pid.to_string(),
                    json!({
                        "participantId": pid,
                        "totalGold": gold,
                        "currentGold": current_gold,
                        "xp": minute * 460 + if pid == 1 { minute * 50 } else { 0 },
                        "level": (1 + (minute * 14 / 21)).min(18),
                        "minionsKilled": lane_cs,
                        "jungleMinionsKilled": jungle_cs,
                        "position": { "x": 2000 + pid * 400, "y": 3000 + minute * 200 },
                        "damageStats": {
                            "totalDamageDoneToChampions": minute * 850,
                            "totalDamageTaken": minute * 920
                        }
                    }),
                );
            }

            let mut events = Vec::new();
            if minute == 4 {
                // First blood + solo kill by pid 1 on pid 6 in Top lane
                events.push(json!({
                    "type": "CHAMPION_KILL",
                    "timestamp": 215_000,
                    "killerId": 1,
                    "victimId": 6,
                    "assistingParticipantIds": [],
                    "bounty": 300,
                    "shutdownBounty": 0,
                    "position": { "x": 1800, "y": 12200 },
                    "victimDamageReceived": [
                        { "basic": true, "physicalDamage": 310, "magicDamage": 0, "trueDamage": 0, "participantId": 1, "name": "Yasuo", "spellName": "", "type": "CHAMPION" },
                        { "basic": false, "physicalDamage": 280, "magicDamage": 0, "trueDamage": 0, "participantId": 1, "name": "Yasuo", "spellName": "YasuoQ1", "type": "CHAMPION" },
                        { "basic": false, "physicalDamage": 120, "magicDamage": 0, "trueDamage": 0, "participantId": 0, "name": "SRU_OrderMinionMelee", "spellName": "", "type": "MINION" }
                    ]
                }));
                events.push(json!({
                    "type": "CHAMPION_SPECIAL_KILL",
                    "timestamp": 215_000,
                    "killerId": 1,
                    "killType": "KILL_FIRST_BLOOD",
                    "position": { "x": 1800, "y": 12200 }
                }));
            }
            if minute == 6 {
                // Level 6 milestones + 3 Voidgrubs merged into 1 cluster + item purchase + undo test
                events.push(json!({ "type": "LEVEL_UP", "timestamp": 345_000, "participantId": 1, "level": 6 }));
                events.push(json!({ "type": "LEVEL_UP", "timestamp": 380_000, "participantId": 6, "level": 6 }));
                events.push(json!({ "type": "LEVEL_UP", "timestamp": 390_000, "participantId": 1, "level": 7 })); // ignored (not 6/11/16)
                // Potions/components must be filtered; completed item 3031 bought & undone then 3078 kept; control ward 2055 kept
                events.push(json!({ "type": "ITEM_PURCHASED", "timestamp": 340_000, "participantId": 1, "itemId": 2003 }));
                events.push(json!({ "type": "ITEM_PURCHASED", "timestamp": 341_000, "participantId": 1, "itemId": 3044 }));
                events.push(json!({ "type": "ITEM_PURCHASED", "timestamp": 342_000, "participantId": 1, "itemId": 3031 }));
                events.push(json!({ "type": "ITEM_UNDO", "timestamp": 343_000, "participantId": 1, "beforeId": 3031, "afterId": 0 }));
                events.push(json!({ "type": "ITEM_PURCHASED", "timestamp": 350_000, "participantId": 1, "itemId": 2055 }));
                // 3 Voidgrubs killed within 20s by Blue jungler (pid 2)
                events.push(json!({ "type": "ELITE_MONSTER_KILL", "timestamp": 365_000, "killerId": 2, "killerTeamId": 100, "monsterType": "HORDE", "position": { "x": 5000, "y": 10450 } }));
                events.push(json!({ "type": "ELITE_MONSTER_KILL", "timestamp": 374_000, "killerId": 2, "killerTeamId": 100, "monsterType": "HORDE", "position": { "x": 5010, "y": 10460 } }));
                events.push(json!({ "type": "ELITE_MONSTER_KILL", "timestamp": 382_000, "killerId": 2, "killerTeamId": 100, "monsterType": "HORDE", "position": { "x": 5020, "y": 10470 } }));
            }
            if minute == 11 {
                // Blue destroys a Red top turret plate: Riot sets teamId = 200 (tower owner), killerId = 1 (Blue)
                events.push(json!({
                    "type": "TURRET_PLATE_DESTROYED",
                    "timestamp": 635_000,
                    "killerId": 1,
                    "teamId": 200,
                    "laneType": "TOP_LANE"
                }));
                // Minion kills a Blue bot plate: killerId = 0, teamId = 100 -> Red team gets credit
                events.push(json!({
                    "type": "TURRET_PLATE_DESTROYED",
                    "timestamp": 645_000,
                    "killerId": 0,
                    "teamId": 100,
                    "laneType": "BOT_LANE"
                }));
                events.push(json!({ "type": "ITEM_PURCHASED", "timestamp": 650_000, "participantId": 1, "itemId": 3006 }));
                events.push(json!({ "type": "ITEM_PURCHASED", "timestamp": 655_000, "participantId": 1, "itemId": 3078 }));
            }
            if minute == 16 {
                // Pre-fight 60s vision around Dragon (940s = 15:40, dragon dies at 955s = 15:55)
                events.push(json!({ "type": "WARD_PLACED", "timestamp": 910_000, "creatorId": 5, "wardType": "CONTROL_WARD", "position": { "x": 9600, "y": 4600 } }));
                events.push(json!({ "type": "WARD_PLACED", "timestamp": 915_000, "creatorId": 5, "wardType": "SIGHT_WARD", "position": { "x": 9700, "y": 4700 } }));
                events.push(json!({ "type": "WARD_KILL", "timestamp": 920_000, "killerId": 2, "wardType": "SIGHT_WARD" }));
                events.push(json!({ "type": "WARD_PLACED", "timestamp": 925_000, "creatorId": 10, "wardType": "YELLOW_TRINKET" }));
                // Pre-fight completed item spike for pid 3
                events.push(json!({ "type": "ITEM_PURCHASED", "timestamp": 890_000, "participantId": 3, "itemId": 3157 }));
                // Dragon kill at 15:55 (955_000)
                events.push(json!({
                    "type": "ELITE_MONSTER_KILL",
                    "timestamp": 955_000,
                    "killerId": 2,
                    "killerTeamId": 100,
                    "monsterType": "DRAGON",
                    "monsterSubType": "FIRE_DRAGON",
                    "position": { "x": 9866, "y": 4414 }
                }));
                // Fight kills near Dragon pit (within 4500 units)
                events.push(json!({
                    "type": "CHAMPION_KILL",
                    "timestamp": 948_000,
                    "killerId": 3,
                    "victimId": 9,
                    "assistingParticipantIds": [2, 4, 5],
                    "bounty": 300,
                    "shutdownBounty": 450,
                    "position": { "x": 9400, "y": 4900 },
                    "victimDamageReceived": [
                        { "basic": false, "physicalDamage": 0, "magicDamage": 980, "trueDamage": 0, "participantId": 3, "name": "Orianna", "spellName": "OrianaDetonateCommand", "type": "CHAMPION" },
                        { "basic": true, "physicalDamage": 420, "magicDamage": 0, "trueDamage": 0, "participantId": 4, "name": "Jinx", "spellName": "", "type": "CHAMPION" }
                    ]
                }));
                // Unrelated far-away Top lane kill at the exact same time -> MUST be excluded from Dragon fight!
                events.push(json!({
                    "type": "CHAMPION_KILL",
                    "timestamp": 952_000,
                    "killerId": 6,
                    "victimId": 1,
                    "assistingParticipantIds": [],
                    "bounty": 300,
                    "position": { "x": 1500, "y": 13500 }
                }));
                // Post-fight 60s turret destroyed by Blue (Red bot outer tower -> teamId = 200)
                events.push(json!({
                    "type": "BUILDING_KILL",
                    "timestamp": 995_000,
                    "killerId": 4,
                    "teamId": 200,
                    "buildingType": "TOWER_BUILDING",
                    "towerType": "OUTER_TURRET",
                    "laneType": "BOT_LANE"
                }));
            }
            if minute == 20 {
                events.push(json!({ "type": "LEVEL_UP", "timestamp": 1_150_000, "participantId": 1, "level": 11 }));
                events.push(json!({
                    "type": "ELITE_MONSTER_KILL",
                    "timestamp": 1_190_000,
                    "killerId": 2,
                    "killerTeamId": 100,
                    "monsterType": "BARON_NASHOR",
                    "position": { "x": 5007, "y": 10471 }
                }));
            }

            raw_frames.push(json!({
                "timestamp": ts,
                "participantFrames": pf,
                "events": events
            }));
        }

        let raw_tl = json!({
            "json": {
                "frameInterval": 60000,
                "participants": (1..=10).map(|i| json!({ "participantId": i, "puuid": format!("puuid-{}", i) })).collect::<Vec<_>>(),
                "frames": raw_frames
            }
        });

        let tl = parse_sgp_timeline(&raw_tl).unwrap();
        assert_eq!(tl.schema_version, TIMELINE_SCHEMA_VERSION);
        // Item 3031 was undone, 2003/3044 filtered out -> pid 1 has 2055 (control_ward), 3006 (boots), 3078 (completed); pid 3 has 3157
        assert_eq!(tl.item_events.len(), 4);
        assert!(!tl.item_events.iter().any(|e| e.item_id == 3031));
        assert_eq!(tl.ward_events.len(), 4);
        // Only levels 6/11/16 kept (level 7 filtered out)
        assert_eq!(tl.level_events.len(), 3);
        assert!(tl.frames[5].participants[0].x.is_some());
        assert_eq!(tl.frames[5].participants[0].lane_cs, 40);
        assert_eq!(tl.frames[5].participants[1].jungle_cs, 30);

        db.upsert_timeline("TENCENT_HN1", 77001, &tl).unwrap();
        let detail = db.get_match_detail("TENCENT_HN1", 77001).unwrap().unwrap();

        // 1. Overview slice
        let ov = analyze_timeline_overview(&detail).unwrap();
        assert!(ov.has_rich_events);
        assert_eq!(ov.first_blood.as_ref().unwrap().mm_ss, "03:35");
        assert!(ov.first_blood.as_ref().unwrap().solo);
        assert_eq!(ov.objective_fight_index.len(), 3); // Grubs x3 (merged), Fire Dragon, Baron

        // 2. Laning slice
        let laning = analyze_laning_phase(&detail, None, None).unwrap();
        assert!(laning.is_summoners_rift);
        assert_eq!(laning.checkpoints, vec![5, 10, 14]);
        assert_eq!(laning.turret_plates.blue_total, 1); // killerId=1 on Red tower (teamId=200) -> Blue!
        assert_eq!(laning.turret_plates.red_total, 1);  // minion on Blue tower (teamId=100) -> Red!
        assert_eq!(laning.solo_kills_early.len(), 1);
        assert_eq!(laning.solo_kills_early[0].top_damage_sources[0].total_damage, 590);
        let top_lane = laning.lane_matchups.iter().find(|m| m.position == "TOP").unwrap();
        assert_eq!(top_lane.snapshots.len(), 3);
        assert!(top_lane.snapshots[2].gold_diff > 1000);
        assert_eq!(top_lane.blue_lv6_mm_ss.as_deref(), Some("05:45"));

        // 3. Objective fights slice
        let objs = analyze_objective_fights(&detail, None, None).unwrap();
        assert_eq!(objs.total_fights, 3);
        // Fight 1: 3 Voidgrubs merged into 1 cluster
        assert_eq!(objs.fights[0].objective_type, "HORDE");
        assert_eq!(objs.fights[0].objective_count, 3);
        // Fight 2: Fire Dragon at 15:55 — distant Top lane kill MUST be excluded!
        let dragon = &objs.fights[1];
        assert_eq!(dragon.objective_type, "DRAGON");
        assert_eq!(dragon.mm_ss, "15:55");
        assert_eq!(dragon.kills_blue, 1);
        assert_eq!(dragon.kills_red, 0); // Far top kill excluded by spatial radius!
        assert_eq!(dragon.pre_fight_vision.blue_control_wards, 1);
        assert_eq!(dragon.pre_fight_vision.blue_wards_placed, 2);
        assert_eq!(dragon.pre_fight_vision.blue_wards_killed, 1);
        assert_eq!(dragon.pre_fight_vision.red_wards_placed, 1);
        assert!(dragon.pre_fight_unspent_gold.iter().any(|u| u.pid == 6 && u.current_gold == 1850));
        assert!(dragon.pre_fight_item_spikes.iter().any(|s| s.pid == 3 && s.item_id == 3157));
        assert_eq!(dragon.first_death.as_ref().unwrap().victim.pid, 9);
        assert_eq!(dragon.first_death.as_ref().unwrap().top_damage_sources[0].total_damage, 980);
        assert_eq!(dragon.post_fight_structures.len(), 1);
        assert_eq!(dragon.post_fight_structures[0].team, 100);
        assert_eq!(dragon.post_fight_structures[0].label, "下路一塔");

        // Objective filter works (Chinese & English)
        let dragon_only = analyze_objective_fights(&detail, Some("小龙"), None).unwrap();
        assert_eq!(dragon_only.fights.len(), 1);
        assert_eq!(dragon_only.fights[0].objective_type, "DRAGON");

        // 4. Turning points Top 3
        let tps = analyze_turning_points(&detail).unwrap();
        assert!(!tps.turning_points.is_empty());
        assert!(tps.turning_points.len() <= 3);
        assert!(tps.turning_points[0].gold_swing_blue > 0);

        // 5. Player pacing slice (puuid-1)
        let pace = analyze_player_pacing(&detail, "puuid-1").unwrap();
        assert_eq!(pace.player.pid, 1);
        assert_eq!(pace.opponent.as_ref().unwrap().pid, 6);
        assert_eq!(pace.first_core_item_mm_ss.as_deref(), Some("10:55"));
        assert_eq!(pace.control_wards_bought, 1);
        assert_eq!(pace.level_milestones[0].level, 6);
        assert_eq!(pace.level_milestones[0].diff_vs_opponent_sec, Some(-35)); // 35s faster than opponent!
        assert!(pace.unspent_gold_alerts.iter().any(|a| a.minute == 12 && a.current_gold == 1750));
        assert_eq!(pace.deaths_breakdown.len(), 1);
        assert!(pace.deaths_breakdown[0].solo_death);
        // Top lane death at (1500, 13500) is far from Dragon pit (9866, 4414) -> MUST NOT tag near_objective
        assert!(pace.deaths_breakdown[0].near_objective.is_none());
        // Laning headline uses Chinese lane label rather than raw English "TOP"
        assert!(!ov.laning_headline.contains("TOP"));
    }

    #[test]
    fn degrades_gracefully_on_legacy_v1_timeline_and_unwrapped_lcu_payload() {
        // Legacy v1 TimelineSummary JSON without schema_version or new v2 fields
        let legacy_v1_json = r#"{
            "frame_interval": 60000,
            "frames": [
                { "minute": 0, "timestamp_ms": 0, "blue_gold": 2500, "red_gold": 2500, "gold_diff_blue": 0, "participants": [
                    { "participant_id": 1, "puuid": "puuid-1", "total_gold": 500, "xp": 0, "level": 1, "cs": 0, "damage_to_champs": 0 },
                    { "participant_id": 6, "puuid": "puuid-6", "total_gold": 500, "xp": 0, "level": 1, "cs": 0, "damage_to_champs": 0 }
                ] },
                { "minute": 5, "timestamp_ms": 300000, "blue_gold": 11000, "red_gold": 9500, "gold_diff_blue": 1500, "participants": [
                    { "participant_id": 1, "puuid": "puuid-1", "total_gold": 2400, "xp": 2100, "level": 5, "cs": 42, "damage_to_champs": 1500 },
                    { "participant_id": 6, "puuid": "puuid-6", "total_gold": 1900, "xp": 1800, "level": 4, "cs": 32, "damage_to_champs": 900 }
                ] }
            ],
            "key_events": [
                { "timestamp_ms": 210000, "event_type": "CHAMPION_KILL", "killer_id": 1, "victim_id": 6, "assisting_ids": [], "team_id": null, "monster_type": null, "monster_sub_type": null, "building_type": null, "tower_type": null, "lane_type": null, "x": 2000, "y": 12000 }
            ]
        }"#;
        let parsed_v1: TimelineSummary = serde_json::from_str(legacy_v1_json).unwrap();
        assert_eq!(parsed_v1.schema_version, 1);

        let db = OriannaDb::open_in_memory().unwrap();
        let g = parse_sgp_game_summary(&sample_sgp_game(77002, 420), "TENCENT_HN1").unwrap();
        db.upsert_matches(&[g]).unwrap();
        db.upsert_timeline("TENCENT_HN1", 77002, &parsed_v1).unwrap();
        let detail = db.get_match_detail("TENCENT_HN1", 77002).unwrap().unwrap();
        let bundle = analyze_match_timeline_bundle(&detail, Some("puuid-1")).unwrap();
        assert!(!bundle.overview.has_rich_events);
        assert_eq!(bundle.overview.first_blood.as_ref().unwrap().mm_ss, "03:30");
        assert_eq!(bundle.laning.checkpoints, vec![5]);
        assert!(bundle.player_pacing.is_some());

        // Unwrapped LCU `/lol-match-history/v1/game-timelines/{gameId}` payload (no "json" wrapper, no "participants" list)
        let lcu_raw = json!({
            "frameInterval": 60000,
            "frames": [
                {
                    "timestamp": 0,
                    "participantFrames": {
                        "1": { "participantId": 1, "totalGold": 500, "currentGold": 500, "xp": 0, "level": 1, "minionsKilled": 0, "jungleMinionsKilled": 0, "position": { "x": 500, "y": 500 } }
                    },
                    "events": []
                }
            ]
        });
        let parsed_lcu = parse_sgp_timeline(&lcu_raw).unwrap();
        assert_eq!(parsed_lcu.schema_version, TIMELINE_SCHEMA_VERSION);
        assert_eq!(parsed_lcu.frames.len(), 1);
        assert_eq!(parsed_lcu.frames[0].participants[0].current_gold, 500);
        assert_eq!(parsed_lcu.frames[0].participants[0].x, Some(500));
    }

    #[test]
    fn handles_aram_teamfights_split_grubs_executions_and_remakes() {
        let db = OriannaDb::open_in_memory().unwrap();
        // 1. ARAM match (queue 450, map 12) with 3-kill non-objective teamfight & turret execution (killerId=0)
        let mut aram_raw = sample_sgp_game(77003, 450);
        aram_raw["json"]["mapId"] = json!(12);
        aram_raw["json"]["gameMode"] = json!("ARAM");
        for p in aram_raw["json"]["participants"].as_array_mut().unwrap() {
            p["teamPosition"] = json!("");
        }
        let aram_game = parse_sgp_game_summary(&aram_raw, "TENCENT_HN1").unwrap();
        db.upsert_matches(&[aram_game]).unwrap();

        let aram_tl = parse_sgp_timeline(&json!({
            "json": {
                "frameInterval": 60000,
                "frames": [
                    { "timestamp": 0, "participantFrames": { "1": { "participantId": 1, "totalGold": 1400, "xp": 0, "level": 3, "minionsKilled": 0, "jungleMinionsKilled": 0 } }, "events": [] },
                    { "timestamp": 300000, "participantFrames": { "1": { "participantId": 1, "totalGold": 3500, "xp": 2800, "level": 7, "minionsKilled": 18, "jungleMinionsKilled": 0 } }, "events": [
                        { "type": "CHAMPION_KILL", "timestamp": 250000, "killerId": 0, "victimId": 1, "assistingParticipantIds": [], "position": { "x": 6000, "y": 6000 } },
                        { "type": "CHAMPION_KILL", "timestamp": 260000, "killerId": 2, "victimId": 6, "assistingParticipantIds": [3], "position": { "x": 6200, "y": 6200 } },
                        { "type": "CHAMPION_KILL", "timestamp": 268000, "killerId": 2, "victimId": 7, "assistingParticipantIds": [3], "position": { "x": 6300, "y": 6300 } }
                    ] }
                ]
            }
        }))
        .unwrap();
        db.upsert_timeline("TENCENT_HN1", 77003, &aram_tl).unwrap();
        let aram_detail = db.get_match_detail("TENCENT_HN1", 77003).unwrap().unwrap();
        let laning = analyze_laning_phase(&aram_detail, None, None).unwrap();
        assert!(!laning.is_summoners_rift);
        assert!(laning.lane_matchups.is_empty());
        assert!(!laning.early_standings.is_empty());
        // Turret execution at 04:10 (killerId=0) must NOT be chosen as First Blood;
        // actual champion kill at 04:20 (killerId=2 -> victimId=6) is First Blood.
        let aram_fb = laning.first_blood.as_ref().expect("first blood present");
        assert_eq!(aram_fb.mm_ss, "04:20");
        assert_eq!(aram_fb.killer.as_ref().map(|p| p.pid), Some(2));
        assert_eq!(aram_fb.victim.as_ref().map(|p| p.pid), Some(6));
        let objs = analyze_objective_fights(&aram_detail, None, None).unwrap();
        assert_eq!(objs.fights.len(), 0);
        assert_eq!(objs.major_teamfights.len(), 1);
        assert_eq!(objs.major_teamfights[0].kills_blue, 2);
        let pace = analyze_player_pacing(&aram_detail, "puuid-1").unwrap();
        assert_eq!(pace.deaths_breakdown.len(), 1);
        assert!(pace.deaths_breakdown[0].killer.is_none()); // Turret execution

        // 2. Empty `frames: []` payload is rejected by parser; empty TimelineSummary (e.g. legacy remake) must never panic
        assert!(parse_sgp_timeline(&json!({ "json": { "frameInterval": 60000, "frames": [] } })).is_err());
        let remake_game = parse_sgp_game_summary(&sample_sgp_game(77004, 420), "TENCENT_HN1").unwrap();
        db.upsert_matches(&[remake_game]).unwrap();
        let empty_tl = TimelineSummary {
            schema_version: TIMELINE_SCHEMA_VERSION,
            frame_interval: 60000,
            frames: Vec::new(),
            key_events: Vec::new(),
            item_events: Vec::new(),
            ward_events: Vec::new(),
            level_events: Vec::new(),
        };
        db.upsert_timeline("TENCENT_HN1", 77004, &empty_tl).unwrap();
        let remake_detail = db.get_match_detail("TENCENT_HN1", 77004).unwrap().unwrap();
        let bundle = analyze_match_timeline_bundle(&remake_detail, Some("puuid-1")).unwrap();
        assert!(bundle.turning_points.turning_points.is_empty());
        assert!(bundle.objectives.fights.is_empty());

        // 3. Split Voidgrubs (Blue takes 2, Red steals 1 -> split_note populated)
        let grub_game = parse_sgp_game_summary(&sample_sgp_game(77005, 420), "TENCENT_HN1").unwrap();
        db.upsert_matches(&[grub_game]).unwrap();
        let grub_tl = parse_sgp_timeline(&json!({
            "json": {
                "frameInterval": 60000,
                "frames": [
                    { "timestamp": 360000, "participantFrames": {}, "events": [
                        { "type": "ELITE_MONSTER_KILL", "timestamp": 365000, "killerId": 2, "killerTeamId": 100, "monsterType": "HORDE", "position": { "x": 5007, "y": 10471 } },
                        { "type": "ELITE_MONSTER_KILL", "timestamp": 372000, "killerId": 2, "killerTeamId": 100, "monsterType": "HORDE", "position": { "x": 5010, "y": 10470 } },
                        { "type": "ELITE_MONSTER_KILL", "timestamp": 380000, "killerId": 7, "killerTeamId": 200, "monsterType": "HORDE", "position": { "x": 5015, "y": 10475 } }
                    ] }
                ]
            }
        }))
        .unwrap();
        db.upsert_timeline("TENCENT_HN1", 77005, &grub_tl).unwrap();
        let grub_detail = db.get_match_detail("TENCENT_HN1", 77005).unwrap().unwrap();
        let grub_objs = analyze_objective_fights(&grub_detail, None, None).unwrap();
        assert_eq!(grub_objs.fights.len(), 1);
        assert_eq!(grub_objs.fights[0].secured_by_team, 100);
        // Securing player MUST belong to winning Blue team (pid 2), NOT Red stealer (pid 7)
        assert_eq!(
            grub_objs.fights[0].secured_by_player.as_ref().map(|p| p.pid),
            Some(2)
        );
        assert_eq!(grub_objs.fights[0].split_note, "蓝方2/红方1");
        assert!(grub_objs.fights[0].contested);
    }

    #[test]
    fn regression_fixes_undo_downgrade_spatial_multikill_distinct_monsters_and_key_plays() {
        // 1. classify_notable_item filters epic/starter/free items
        for non_completed in [3012, 3023, 3112, 3140, 3177, 3184, 3330, 3599, 3600, 4638, 4641] {
            assert!(
                classify_notable_item(non_completed).is_none(),
                "item {} should NOT be classified as notable completed item",
                non_completed
            );
        }

        // 2. parse_sgp_timeline rejects error/malformed JSON missing `frames`
        assert!(parse_sgp_timeline(&json!({ "httpStatus": 404, "message": "not found" })).is_err());

        // 3. ITEM_UNDO with afterId != 0 (trinket switch & boots upgrade undo) removes undone item
        let undo_tl = parse_sgp_timeline(&json!({
            "json": {
                "frameInterval": 60000,
                "frames": [
                    {
                        "timestamp": 600_000,
                        "participantFrames": { "1": { "participantId": 1, "totalGold": 3500, "xp": 3000, "level": 8, "minionsKilled": 70, "jungleMinionsKilled": 0 } },
                        "events": [
                            { "type": "ITEM_PURCHASED", "timestamp": 550_000, "participantId": 1, "itemId": 3364 },
                            { "type": "ITEM_UNDO", "timestamp": 552_000, "participantId": 1, "beforeId": 3364, "afterId": 3340 },
                            { "type": "ITEM_PURCHASED", "timestamp": 560_000, "participantId": 1, "itemId": 3006 },
                            { "type": "ITEM_PURCHASED", "timestamp": 565_000, "participantId": 1, "itemId": 3172 },
                            { "type": "ITEM_UNDO", "timestamp": 566_000, "participantId": 1, "beforeId": 3172, "afterId": 3006 },
                            { "type": "ITEM_PURCHASED", "timestamp": 570_000, "participantId": 1, "itemId": 3140 }
                        ]
                    }
                ]
            }
        }))
        .unwrap();
        assert_eq!(undo_tl.item_events.len(), 1);
        assert_eq!(undo_tl.item_events[0].item_id, 3006);

        // 4. upsert_timeline refuses v1 downgrade and empty-frame overwrite of existing v2 timeline
        let db = OriannaDb::open_in_memory().unwrap();
        let g = parse_sgp_game_summary(&sample_sgp_game(77006, 420), "TENCENT_HN1").unwrap();
        db.upsert_matches(&[g]).unwrap();
        db.upsert_timeline("TENCENT_HN1", 77006, &undo_tl).unwrap();

        let v1_downgrade = TimelineSummary {
            schema_version: 1,
            frame_interval: 60_000,
            frames: undo_tl.frames.clone(),
            key_events: Vec::new(),
            item_events: Vec::new(),
            ward_events: Vec::new(),
            level_events: Vec::new(),
        };
        db.upsert_timeline("TENCENT_HN1", 77006, &v1_downgrade).unwrap();
        let stored = db.get_match_detail("TENCENT_HN1", 77006).unwrap().unwrap().timeline.unwrap();
        assert_eq!(stored.schema_version, TIMELINE_SCHEMA_VERSION);
        assert_eq!(stored.item_events.len(), 1);

        // 5. Distinct monsters within 45s (Rift Herald + Baron) must NOT merge,
        //    distant multi-kill must NOT leak into Dragon cluster,
        //    cross-map Red turret must show "红方上路一塔" in summary,
        //    comeback turning point must say "追回经济" (not "经济拉大"),
        //    and late-game Pentakill must survive key_plays > 12 pruning.
        let mut events = Vec::new();
        // Uncontested Dragon at 10:00 (600s) + distant Top lane Double Kill at 10:10 + Red cross-map Top outer tower at 10:30
        events.push(json!({ "type": "ELITE_MONSTER_KILL", "timestamp": 600_000, "killerId": 2, "killerTeamId": 100, "monsterType": "DRAGON", "monsterSubType": "WATER_DRAGON", "position": { "x": 9866, "y": 4414 } }));
        events.push(json!({ "type": "CHAMPION_KILL", "timestamp": 608_000, "killerId": 6, "victimId": 1, "assistingParticipantIds": [], "position": { "x": 1400, "y": 13500 } }));
        events.push(json!({ "type": "CHAMPION_KILL", "timestamp": 610_000, "killerId": 6, "victimId": 2, "assistingParticipantIds": [], "position": { "x": 1500, "y": 13400 } }));
        events.push(json!({ "type": "CHAMPION_SPECIAL_KILL", "timestamp": 610_000, "killerId": 6, "killType": "KILL_MULTI", "multiKillLength": 2, "position": { "x": 1500, "y": 13400 } }));
        events.push(json!({ "type": "BUILDING_KILL", "timestamp": 630_000, "killerId": 6, "teamId": 100, "buildingType": "TOWER_BUILDING", "towerType": "OUTER_TURRET", "laneType": "TOP_LANE" }));
        // Rift Herald at 19:45 (1185s) and Baron at 20:20 (1220s) — 35s apart at top pit, DIFFERENT monster types!
        events.push(json!({ "type": "ELITE_MONSTER_KILL", "timestamp": 1_185_000, "killerId": 2, "killerTeamId": 100, "monsterType": "RIFTHERALD", "position": { "x": 5007, "y": 10471 } }));
        events.push(json!({ "type": "ELITE_MONSTER_KILL", "timestamp": 1_220_000, "killerId": 7, "killerTeamId": 200, "monsterType": "BARON_NASHOR", "position": { "x": 5007, "y": 10471 } }));
        // 13 early solo kills by pid 1 + 1 late Pentakill at 25:00
        for k in 0..13 {
            events.push(json!({ "type": "CHAMPION_KILL", "timestamp": 120_000 + k * 20_000, "killerId": 1, "victimId": 6, "assistingParticipantIds": [], "position": { "x": 1800, "y": 12200 } }));
        }
        events.push(json!({ "type": "CHAMPION_SPECIAL_KILL", "timestamp": 1_500_000, "killerId": 1, "killType": "KILL_MULTI", "multiKillLength": 5, "position": { "x": 7000, "y": 7000 } }));

        let complex_tl = parse_sgp_timeline(&json!({
            "json": {
                "frameInterval": 60000,
                "frames": [
                    { "timestamp": 0, "participantFrames": { "1": { "participantId": 1, "totalGold": 500, "xp": 0, "level": 1, "minionsKilled": 0, "jungleMinionsKilled": 0 }, "6": { "participantId": 6, "totalGold": 500, "xp": 0, "level": 1, "minionsKilled": 0, "jungleMinionsKilled": 0 } }, "events": [] },
                    { "timestamp": 600_000, "participantFrames": { "1": { "participantId": 1, "totalGold": 10000, "xp": 4000, "level": 8, "minionsKilled": 80, "jungleMinionsKilled": 0 }, "6": { "participantId": 6, "totalGold": 15000, "xp": 4500, "level": 9, "minionsKilled": 90, "jungleMinionsKilled": 0 } }, "events": events },
                    { "timestamp": 720_000, "participantFrames": { "1": { "participantId": 1, "totalGold": 13500, "xp": 5500, "level": 10, "minionsKilled": 100, "jungleMinionsKilled": 0 }, "6": { "participantId": 6, "totalGold": 15500, "xp": 5600, "level": 10, "minionsKilled": 102, "jungleMinionsKilled": 0 } }, "events": [] }
                ]
            }
        }))
        .unwrap();
        let g2 = parse_sgp_game_summary(&sample_sgp_game(77007, 420), "TENCENT_HN1").unwrap();
        db.upsert_matches(&[g2]).unwrap();
        db.upsert_timeline("TENCENT_HN1", 77007, &complex_tl).unwrap();
        let det2 = db.get_match_detail("TENCENT_HN1", 77007).unwrap().unwrap();

        let objs2 = analyze_objective_fights(&det2, None, None).unwrap();
        assert_eq!(objs2.fights.len(), 3, "Dragon, Herald, Baron must stay 3 separate clusters");
        assert_eq!(objs2.fights[0].objective_type, "DRAGON");
        assert!(objs2.fights[0].multi_kills.is_empty(), "Far top-lane double kill must not leak into Dragon");
        assert!(objs2.fights[0].summary.contains("红方推掉上路一塔"), "Cross-map turret must specify Red team: {}", objs2.fights[0].summary);
        assert_eq!(objs2.fights[1].objective_type, "RIFTHERALD");
        assert_eq!(objs2.fights[2].objective_type, "BARON_NASHOR");

        let tps2 = analyze_turning_points(&det2).unwrap();
        let comeback = tps2.turning_points.iter().find(|t| t.beneficiary_team == 100).unwrap();
        assert!(comeback.summary.contains("追回经济"), "Comeback while still behind should say 追回经济: {}", comeback.summary);

        let pace2 = analyze_player_pacing(&det2, "puuid-1").unwrap();
        assert!(pace2.key_plays.iter().any(|kp| kp.kind == "五杀"), "Late-game Pentakill must survive key_plays pruning");

        // 5. Lethal damage aggregation: basic attacks collapse into BASIC_ATTACK, and Q sub-casts collapse by spellSlot=0
        let dmg_tl = parse_sgp_timeline(&json!({
            "json": {
                "frameInterval": 60000,
                "frames": [
                    {
                        "timestamp": 0,
                        "participantFrames": {
                            "1": { "participantId": 1, "totalGold": 500, "xp": 0, "level": 1, "minionsKilled": 0, "jungleMinionsKilled": 0 },
                            "6": { "participantId": 6, "totalGold": 500, "xp": 0, "level": 1, "minionsKilled": 0, "jungleMinionsKilled": 0 }
                        },
                        "events": [
                            {
                                "type": "CHAMPION_KILL",
                                "timestamp": 180_000,
                                "killerId": 6,
                                "victimId": 1,
                                "assistingParticipantIds": [7],
                                "position": { "x": 2000, "y": 12000 },
                                "victimDamageReceived": [
                                    { "basic": true, "participantId": 6, "name": "Yasuo", "type": "CHAMPION", "spellName": "YasuoBasicAttack", "spellSlot": 64, "physicalDamage": 180, "magicDamage": 0, "trueDamage": 0 },
                                    { "basic": true, "participantId": 6, "name": "Yasuo", "type": "CHAMPION", "spellName": "YasuoCritAttack", "spellSlot": 64, "physicalDamage": 240, "magicDamage": 0, "trueDamage": 0 },
                                    { "basic": false, "participantId": 6, "name": "Yasuo", "type": "CHAMPION", "spellName": "YasuoQ1Wrapper", "spellSlot": 0, "physicalDamage": 220, "magicDamage": 0, "trueDamage": 0 },
                                    { "basic": false, "participantId": 6, "name": "Yasuo", "type": "CHAMPION", "spellName": "YasuoQ3Wrapper", "spellSlot": 0, "physicalDamage": 290, "magicDamage": 0, "trueDamage": 0 },
                                    { "basic": false, "participantId": 7, "name": "LeeSin", "type": "CHAMPION", "spellName": "SummonerDot", "spellSlot": 4, "physicalDamage": 0, "magicDamage": 0, "trueDamage": 210 }
                                ]
                            }
                        ]
                    }
                ]
            }
        }))
        .unwrap();
        let kill = &dmg_tl.key_events[0];
        assert_eq!(kill.damage_sources.len(), 2);
        // pid 6: Q1(220)+Q3(290)=510 > Basic(180+240)=420, so top_spell is YasuoQ3Wrapper with spell_slot Some(0)
        assert_eq!(kill.damage_sources[0].participant_id, Some(6));
        assert_eq!(kill.damage_sources[0].total_damage, 930);
        assert_eq!(kill.damage_sources[0].top_spell, "YasuoQ3Wrapper");
        assert_eq!(kill.damage_sources[0].spell_slot, Some(0));
        // pid 7: SummonerDot with spell_slot Some(4)
        assert_eq!(kill.damage_sources[1].participant_id, Some(7));
        assert_eq!(kill.damage_sources[1].top_spell, "SummonerDot");
        assert_eq!(kill.damage_sources[1].spell_slot, Some(4));

        // Basic-only dominance test
        let basic_tl = parse_sgp_timeline(&json!({
            "json": {
                "frameInterval": 60000,
                "frames": [
                    {
                        "timestamp": 0,
                        "participantFrames": {},
                        "events": [
                            {
                                "type": "CHAMPION_KILL",
                                "timestamp": 180_000,
                                "killerId": 6,
                                "victimId": 1,
                                "victimDamageReceived": [
                                    { "basic": true, "participantId": 6, "name": "Jinx", "type": "CHAMPION", "spellName": "JinxBasicAttack", "spellSlot": 64, "physicalDamage": 200, "magicDamage": 0, "trueDamage": 0 },
                                    { "basic": true, "participantId": 6, "name": "Jinx", "type": "CHAMPION", "spellName": "JinxCritAttack", "spellSlot": 64, "physicalDamage": 310, "magicDamage": 0, "trueDamage": 0 },
                                    { "basic": false, "participantId": 6, "name": "Jinx", "type": "CHAMPION", "spellName": "JinxW", "spellSlot": 1, "physicalDamage": 350, "magicDamage": 0, "trueDamage": 0 }
                                ]
                            }
                        ]
                    }
                ]
            }
        }))
        .unwrap();
        let bsrc = &basic_tl.key_events[0].damage_sources[0];
        assert_eq!(bsrc.top_spell, "BASIC_ATTACK");
        assert_eq!(bsrc.spell_slot, None);
    }

    #[test]
    fn regression_fixes_review_round_empowered_q_arena_and_interleaved_teamfight() {
        // 1. Arena stat anvils (220000..=220011) must NOT be counted as completed items
        for anvil_id in [220000, 220005, 220011] {
            assert!(
                classify_notable_item(anvil_id).is_none(),
                "Arena stat anvil {} must not be classified as completed item",
                anvil_id
            );
        }
        assert_eq!(classify_notable_item(223031), Some("completed"));

        // 2. Empowered Q attack (basic: true, spellSlot: 0) keeps Q slot instead of collapsing into BASIC_ATTACK
        let emp_tl = parse_sgp_timeline(&json!({
            "json": {
                "frameInterval": 60000,
                "frames": [
                    {
                        "timestamp": 0,
                        "participantFrames": {},
                        "events": [
                            {
                                "type": "CHAMPION_KILL",
                                "timestamp": 200_000,
                                "killerId": 6,
                                "victimId": 1,
                                "victimDamageReceived": [
                                    { "basic": true, "participantId": 6, "name": "Garen", "type": "CHAMPION", "spellName": "GarenQAttack", "spellSlot": 0, "physicalDamage": 420, "magicDamage": 0, "trueDamage": 0 },
                                    { "basic": true, "participantId": 6, "name": "Garen", "type": "CHAMPION", "spellName": "GarenBasicAttack", "spellSlot": 64, "physicalDamage": 180, "magicDamage": 0, "trueDamage": 0 }
                                ]
                            }
                        ]
                    }
                ]
            }
        }))
        .unwrap();
        let esrc = &emp_tl.key_events[0].damage_sources[0];
        assert_eq!(esrc.top_spell, "GarenQAttack");
        assert_eq!(esrc.spell_slot, Some(0));

        // 3. Arena map_id == 30 must return empty zone ("") rather than Summoner's Rift zone labels
        let db = OriannaDb::open_in_memory().unwrap();
        let mut arena_raw = sample_sgp_game(77008, 1700);
        arena_raw["json"]["mapId"] = json!(30);
        arena_raw["json"]["gameMode"] = json!("CHERRY");
        let arena_game = parse_sgp_game_summary(&arena_raw, "TENCENT_HN1").unwrap();
        db.upsert_matches(&[arena_game]).unwrap();
        let arena_tl = parse_sgp_timeline(&json!({
            "json": {
                "frameInterval": 60000,
                "frames": [
                    {
                        "timestamp": 120_000,
                        "participantFrames": { "1": { "participantId": 1, "totalGold": 3000, "xp": 1500, "level": 5, "minionsKilled": 0, "jungleMinionsKilled": 0 } },
                        "events": [
                            { "type": "CHAMPION_KILL", "timestamp": 125_000, "killerId": 6, "victimId": 1, "assistingParticipantIds": [], "position": { "x": 1800, "y": 12200 } }
                        ]
                    }
                ]
            }
        }))
        .unwrap();
        db.upsert_timeline("TENCENT_HN1", 77008, &arena_tl).unwrap();
        let arena_detail = db.get_match_detail("TENCENT_HN1", 77008).unwrap().unwrap();
        let arena_pace = analyze_player_pacing(&arena_detail, "puuid-1").unwrap();
        assert_eq!(arena_pace.deaths_breakdown.len(), 1);
        assert_eq!(arena_pace.deaths_breakdown[0].zone, "");

        // 4. Interleaved Top & Bot non-objective kills within 25s must still cluster the 3 Top kills together
        let sr_game = parse_sgp_game_summary(&sample_sgp_game(77009, 420), "TENCENT_HN1").unwrap();
        db.upsert_matches(&[sr_game]).unwrap();
        let interleaved_tl = parse_sgp_timeline(&json!({
            "json": {
                "frameInterval": 60000,
                "frames": [
                    {
                        "timestamp": 720_000,
                        "participantFrames": {},
                        "events": [
                            { "type": "CHAMPION_KILL", "timestamp": 720_000, "killerId": 1, "victimId": 6, "assistingParticipantIds": [2], "position": { "x": 2000, "y": 12500 } },
                            { "type": "CHAMPION_KILL", "timestamp": 725_000, "killerId": 9, "victimId": 4, "assistingParticipantIds": [], "position": { "x": 13000, "y": 2000 } },
                            { "type": "CHAMPION_KILL", "timestamp": 730_000, "killerId": 2, "victimId": 7, "assistingParticipantIds": [1], "position": { "x": 2200, "y": 12300 } },
                            { "type": "CHAMPION_KILL", "timestamp": 735_000, "killerId": 1, "victimId": 8, "assistingParticipantIds": [2], "position": { "x": 2400, "y": 12100 } }
                        ]
                    }
                ]
            }
        }))
        .unwrap();
        db.upsert_timeline("TENCENT_HN1", 77009, &interleaved_tl).unwrap();
        let sr_detail = db.get_match_detail("TENCENT_HN1", 77009).unwrap().unwrap();
        let sr_objs = analyze_objective_fights(&sr_detail, None, None).unwrap();
        assert_eq!(sr_objs.major_teamfights.len(), 1);
        assert_eq!(sr_objs.major_teamfights[0].kills_blue, 3);
        assert_eq!(sr_objs.major_teamfights[0].kills_red, 0);
    }

    #[test]
    fn computes_mayhem_100_game_anti_heal_and_anti_shield_leaderboard_against_high_heal_shield_enemies() {
        let db = OriannaDb::open_in_memory().unwrap();
        let mut bundles = Vec::with_capacity(105);

        // Seed 105 Mayhem (queue 2400) full 10-player matches so LIMIT 100 picks games 6..=105.
        // Pattern for game idx (1..=105):
        // - High enemy heal when idx % 2 == 0 (50 out of recent 100: enemy_total_heal = 80_000, else 25_000)
        // - High enemy shield when idx % 4 == 0 (25 out of recent 100: enemy_effective_heal_and_shielding = 15_000, else 2_000)
        // - Player1 ("CounterKing"): builds Mortal Reminder (3033, or Arena variant 223033) in ALL high-heal games
        //   AND Serpent's Fang (6695 or 226695) in ALL high-shield games; also puts Executioner (3123) in slot 6 (trinket)
        //   in low-heal games to verify slot 6 is ignored!
        // - Player2 ("NeverCounters"): never builds anti-heal or anti-shield.
        for idx in 1..=105i64 {
            let hi_heal = idx % 2 == 0;
            let hi_shield = idx % 4 == 0;
            let mut participants = Vec::with_capacity(10);
            for p_idx in 1..=10i64 {
                let team_id = if p_idx <= 5 { 100 } else { 200 };
                let (item0, item1, item6) = if p_idx == 1 {
                    let ah = if hi_heal {
                        if idx % 10 == 0 { 223033 } else { 3033 }
                    } else {
                        3031
                    };
                    let ash = if hi_shield {
                        if idx % 8 == 0 { 226695 } else { 6695 }
                    } else {
                        3006
                    };
                    let trinket = if !hi_heal { 3123 } else { 2052 }; // trinket slot 6 must NOT count!
                    (ah, ash, trinket)
                } else {
                    (3031, 3006, 2052)
                };

                let (heal, eff_hs, ally_shield) = if team_id == 200 {
                    (
                        if hi_heal { 16_000 } else { 5_000 }, // 5 enemies => 80_000 vs 25_000
                        if hi_shield { 3_000 } else { 400 },  // 5 enemies => 15_000 vs 2_000
                        if hi_shield { 1_200 } else { 100 },  // 5 enemies => 6_000 vs 500
                    )
                } else {
                    (4_000, 500, 100)
                };

                participants.push(json!({
                    "participantId": p_idx,
                    "teamId": team_id,
                    "puuid": format!("mayhem-p-{}", p_idx),
                    "riotIdGameName": if p_idx == 1 { "CounterKing" } else if p_idx == 2 { "NeverCounters" } else { "Other" },
                    "riotIdTagline": "CN1",
                    "championId": 100 + p_idx,
                    "championName": if p_idx == 6 { "Soraka" } else { "Orianna" },
                    "win": team_id == 100,
                    "kills": 8,
                    "deaths": 5,
                    "assists": 15,
                    "totalDamageDealtToChampions": 30000,
                    "totalHeal": heal,
                    "totalDamageShieldedOnTeammates": ally_shield,
                    "damageSelfMitigated": 20000,
                    "item0": item0,
                    "item1": item1,
                    "item6": item6,
                    "challenges": {
                        "effectiveHealAndShielding": eff_hs
                    }
                }));
            }

            let raw = json!({
                "json": {
                    "gameId": 500_000 + idx,
                    "platformId": "TJ101",
                    "gameCreation": 1790000000000i64 + idx * 60_000,
                    "gameDuration": 900,
                    "gameMode": "KIWI",
                    "queueId": 2400,
                    "teams": [],
                    "participants": participants
                }
            });
            bundles.push(parse_sgp_game_summary(&raw, "TENCENT_TJ101").unwrap());
        }
        db.upsert_matches(&bundles).unwrap();

        // 1. Single SQL query on match_games with enemy_* + has_anti_heal + has_anti_shield + CASE WHEN
        let query: PluginDataQuery = serde_json::from_value(json!({
            "entity": "match_games",
            "filters": { "limit": 100, "queueId": 2400 },
            "metrics": [
                { "field": "game_id", "aggregate": "count", "distinct": true, "alias": "games" },
                { "field": "has_anti_heal", "aggregate": "sum", "alias": "ah_games" },
                { "field": "has_anti_shield", "aggregate": "sum", "alias": "as_games" },
                { "expression": "CASE WHEN enemy_total_heal >= 60000 THEN 1 ELSE 0 END", "aggregate": "sum", "alias": "hi_heal_games" },
                { "expression": "CASE WHEN enemy_total_heal >= 60000 THEN has_anti_heal * 100.0 ELSE NULL END", "aggregate": "avg", "alias": "hi_heal_ah_rate" },
                { "expression": "CASE WHEN enemy_effective_heal_and_shielding >= 10000 THEN has_anti_shield * 100.0 ELSE NULL END", "aggregate": "avg", "alias": "hi_shield_as_rate" }
            ]
        }))
        .unwrap();

        let players = vec![
            PlayerQueryInput { puuid: "mayhem-p-1".into(), game_name: "CounterKing".into() },
            PlayerQueryInput { puuid: "mayhem-p-2".into(), game_name: "NeverCounters".into() },
        ];
        let datasets = db.run_plugin_query(&query, &players, None).unwrap();
        assert_eq!(datasets.len(), 2);

        let p1 = &datasets[0].rows[0];
        assert_eq!(p1["games"], 100);
        assert_eq!(p1["hi_heal_games"], 50);
        assert_eq!(p1["ah_games"], 50); // trinket slot 6 ignored, 223033 variant included!
        assert_eq!(p1["as_games"], 25); // 226695 variant included!
        assert_eq!(p1["hi_heal_ah_rate"], 100.0);
        assert_eq!(p1["hi_shield_as_rate"], 100.0);

        let p2 = &datasets[1].rows[0];
        assert_eq!(p2["games"], 100);
        assert_eq!(p2["hi_heal_games"], 50);
        assert_eq!(p2["ah_games"], 0);
        assert_eq!(p2["as_games"], 0);
        assert_eq!(p2["hi_heal_ah_rate"], 0.0);
        assert_eq!(p2["hi_shield_as_rate"], 0.0);

        // 2. match_items query filtering slot <= 5, item_is_anti_heal_or_shield = 1, enemy_total_heal >= 60000
        let item_q: PluginDataQuery = serde_json::from_value(json!({
            "entity": "match_items",
            "filters": {
                "limit": 100,
                "queueId": 2400,
                "conditions": [
                    { "field": "slot", "op": "<=", "value": 5 },
                    { "field": "item_is_anti_heal_or_shield", "op": "=", "value": 1 },
                    { "field": "enemy_total_heal", "op": ">=", "value": 60000 }
                ]
            },
            "metrics": [
                { "field": "game_id", "aggregate": "count", "distinct": true, "alias": "distinct_games" },
                { "field": "item_id", "aggregate": "count", "alias": "total_counter_items" }
            ]
        }))
        .unwrap();
        let item_ds = db.run_plugin_query(&item_q, &players[0..1], None).unwrap();
        assert_eq!(item_ds[0].rows[0]["distinct_games"], 50);
        // 50 anti-heal + 25 anti-shield in those 50 high-heal games = 75 counter items total
        assert_eq!(item_ds[0].rows[0]["total_counter_items"], 75);

        // 3. get_matches_context returns exact 100 recent matches with all 10 participants
        let ctx_matches = db
            .get_matches_context(
                &["mayhem-p-1".into(), "mayhem-p-2".into()],
                MatchContextScope::GroupRecent,
                &[2400],
                100,
            )
            .unwrap();
        assert_eq!(ctx_matches.len(), 100);
        assert_eq!(ctx_matches[0].match_info.game_id, 500_105);
        assert_eq!(ctx_matches[99].match_info.game_id, 500_006);
        assert!(ctx_matches.iter().all(|m| m.participants.len() == 10));
    }
}
