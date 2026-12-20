pub mod error;
pub mod metrics;
pub mod models;
pub mod plugin_compiler;
pub mod schema;
pub mod security;
pub mod storage;

pub use error::{CoreError, CoreResult};
pub use metrics::describe_schema;
pub use models::{
    parse_sgp_game_summary, parse_sgp_timeline, DbStats, IngestStats, MatchBundle, MatchFullDetail,
    MatchListFilter, MatchListPage, MatchRecord, ParticipantRecord, PlayerCacheRow,
    SquadSynergyRow, TeamRecord, TimelineSummary, WeeklyPlayerSummary,
};
pub use plugin_compiler::{
    compile_plugin_sql, compile_safe_expression, validate_plugin_config, GlobalFilters,
    PlayerDataset, PlayerQueryInput, PluginConfig, PluginDataQuery, PluginEntity, PluginFilters,
    ValidationReport,
};
pub use storage::OriannaDb;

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
                "frames": []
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
}
