//! SQLite WAL schema initialization and sequential `PRAGMA user_version` migrations.

use rusqlite::Connection;
use std::collections::HashSet;

use crate::error::CoreResult;
use crate::metrics::{META_COLUMNS, STAT_COLUMNS};

pub const LATEST_SCHEMA_VERSION: i32 = 2;

pub fn configure_connection(conn: &Connection) -> CoreResult<()> {
    conn.execute_batch(
        "PRAGMA journal_mode = WAL;
         PRAGMA synchronous = NORMAL;
         PRAGMA foreign_keys = ON;
         PRAGMA busy_timeout = 5000;
         PRAGMA temp_store = MEMORY;",
    )?;
    Ok(())
}

fn build_create_participants_sql() -> String {
    let mut cols = vec![
        "platform_id TEXT NOT NULL".to_string(),
        "game_id INTEGER NOT NULL".to_string(),
        "puuid TEXT NOT NULL".to_string(),
        "participant_id INTEGER NOT NULL DEFAULT 0".to_string(),
        "team_id INTEGER NOT NULL DEFAULT 0".to_string(),
        "riot_id_game_name TEXT NOT NULL DEFAULT ''".to_string(),
        "riot_id_tagline TEXT NOT NULL DEFAULT ''".to_string(),
        "summoner_name TEXT NOT NULL DEFAULT ''".to_string(),
        "summoner_level INTEGER NOT NULL DEFAULT 0".to_string(),
        "profile_icon INTEGER NOT NULL DEFAULT 0".to_string(),
        "champion_id INTEGER NOT NULL DEFAULT 0".to_string(),
        "champion_name TEXT NOT NULL DEFAULT ''".to_string(),
        "game_mode TEXT NOT NULL DEFAULT ''".to_string(),
        "queue_id INTEGER NOT NULL DEFAULT 0".to_string(),
        "game_creation INTEGER NOT NULL DEFAULT 0".to_string(),
        "game_duration INTEGER NOT NULL DEFAULT 0".to_string(),
        "win INTEGER NOT NULL DEFAULT 0".to_string(),
        "position TEXT NOT NULL DEFAULT ''".to_string(),
        "individual_position TEXT NOT NULL DEFAULT ''".to_string(),
        "placement INTEGER NOT NULL DEFAULT 0".to_string(),
        "subteam_id INTEGER NOT NULL DEFAULT 0".to_string(),
        "subteam_placement INTEGER NOT NULL DEFAULT 0".to_string(),
        "item0 INTEGER NOT NULL DEFAULT 0".to_string(),
        "item1 INTEGER NOT NULL DEFAULT 0".to_string(),
        "item2 INTEGER NOT NULL DEFAULT 0".to_string(),
        "item3 INTEGER NOT NULL DEFAULT 0".to_string(),
        "item4 INTEGER NOT NULL DEFAULT 0".to_string(),
        "item5 INTEGER NOT NULL DEFAULT 0".to_string(),
        "item6 INTEGER NOT NULL DEFAULT 0".to_string(),
        "spell1_id INTEGER NOT NULL DEFAULT 0".to_string(),
        "spell2_id INTEGER NOT NULL DEFAULT 0".to_string(),
        "perk_primary_style INTEGER NOT NULL DEFAULT 0".to_string(),
        "perk_sub_style INTEGER NOT NULL DEFAULT 0".to_string(),
        "perk0 INTEGER NOT NULL DEFAULT 0".to_string(),
        "perk1 INTEGER NOT NULL DEFAULT 0".to_string(),
        "perk2 INTEGER NOT NULL DEFAULT 0".to_string(),
        "perk3 INTEGER NOT NULL DEFAULT 0".to_string(),
        "perk4 INTEGER NOT NULL DEFAULT 0".to_string(),
        "perk5 INTEGER NOT NULL DEFAULT 0".to_string(),
        "player_augment_1 INTEGER NOT NULL DEFAULT 0".to_string(),
        "player_augment_2 INTEGER NOT NULL DEFAULT 0".to_string(),
        "player_augment_3 INTEGER NOT NULL DEFAULT 0".to_string(),
        "player_augment_4 INTEGER NOT NULL DEFAULT 0".to_string(),
        "player_augment_5 INTEGER NOT NULL DEFAULT 0".to_string(),
        "player_augment_6 INTEGER NOT NULL DEFAULT 0".to_string(),
    ];

    for def in STAT_COLUMNS {
        cols.push(format!("{} {}", def.name, def.col_type.ddl()));
    }

    cols.push("PRIMARY KEY (platform_id, game_id, puuid)".to_string());
    cols.push(
        "FOREIGN KEY (platform_id, game_id) REFERENCES matches(platform_id, game_id) ON DELETE CASCADE"
            .to_string(),
    );

    format!(
        "CREATE TABLE IF NOT EXISTS match_participants (\n  {}\n);",
        cols.join(",\n  ")
    )
}

fn build_compat_view_sql() -> String {
    let mut select_cols: Vec<&str> = Vec::with_capacity(META_COLUMNS.len() + STAT_COLUMNS.len());
    select_cols.extend_from_slice(META_COLUMNS);
    for def in STAT_COLUMNS {
        select_cols.push(def.name);
    }
    format!(
        "CREATE VIEW IF NOT EXISTS match_games AS SELECT {} FROM match_participants;",
        select_cols.join(", ")
    )
}

pub fn run_migrations(conn: &mut Connection) -> CoreResult<()> {
    configure_connection(conn)?;

    let current_version: i32 = conn.query_row("PRAGMA user_version;", [], |row| row.get(0))?;
    if current_version >= LATEST_SCHEMA_VERSION {
        return Ok(());
    }

    let tx = conn.transaction()?;

    if current_version < 1 {
        migrate_to_v1(&tx)?;
        tx.pragma_update(None, "user_version", 1i32)?;
    }

    if current_version < 2 {
        migrate_to_v2(&tx)?;
        tx.pragma_update(None, "user_version", 2i32)?;
    }

    tx.commit()?;
    Ok(())
}

fn table_has_column(conn: &Connection, table: &str, column: &str) -> CoreResult<bool> {
    let mut stmt = conn.prepare(&format!("PRAGMA table_info({});", table))?;
    let mut rows = stmt.query([])?;
    while let Some(row) = rows.next()? {
        let name: String = row.get(1)?;
        if name.eq_ignore_ascii_case(column) {
            return Ok(true);
        }
    }
    Ok(false)
}

fn migrate_to_v2(conn: &Connection) -> CoreResult<()> {
    if !table_has_column(conn, "matches", "hub_synced_at")? {
        conn.execute_batch("ALTER TABLE matches ADD COLUMN hub_synced_at INTEGER;")?;
    }
    if !table_has_column(conn, "match_timelines", "hub_synced_at")? {
        conn.execute_batch("ALTER TABLE match_timelines ADD COLUMN hub_synced_at INTEGER;")?;
    }
    conn.execute_batch(
        "CREATE INDEX IF NOT EXISTS idx_matches_hub_synced
            ON matches(hub_synced_at, game_creation DESC);
         CREATE INDEX IF NOT EXISTS idx_timelines_hub_synced
            ON match_timelines(hub_synced_at, fetched_at DESC);",
    )?;
    Ok(())
}

fn migrate_to_v1(conn: &Connection) -> CoreResult<()> {
    // 1. Detect legacy v1.x `match_games` physical table before creating the v2 compatibility view.
    let legacy_type: Option<String> = conn
        .query_row(
            "SELECT type FROM sqlite_master WHERE name = 'match_games'",
            [],
            |row| row.get(0),
        )
        .ok();

    let has_legacy_table = matches!(legacy_type.as_deref(), Some("table"));
    if has_legacy_table {
        conn.execute_batch("ALTER TABLE match_games RENAME TO legacy_match_games_v1;")?;
    }

    // 2. Create normalized v2 tables.
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS matches (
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

        CREATE TABLE IF NOT EXISTS match_timelines (
            platform_id TEXT NOT NULL,
            game_id INTEGER NOT NULL,
            frame_interval INTEGER NOT NULL DEFAULT 60000,
            summary_json TEXT NOT NULL,
            fetched_at INTEGER NOT NULL DEFAULT 0,
            PRIMARY KEY (platform_id, game_id),
            FOREIGN KEY (platform_id, game_id) REFERENCES matches(platform_id, game_id) ON DELETE CASCADE
        );

        CREATE TABLE IF NOT EXISTS players (
            puuid TEXT PRIMARY KEY,
            platform_id TEXT NOT NULL DEFAULT '',
            game_name TEXT NOT NULL DEFAULT '',
            tag_line TEXT NOT NULL DEFAULT '',
            profile_icon_id INTEGER NOT NULL DEFAULT 0,
            summoner_level INTEGER NOT NULL DEFAULT 0,
            last_seen_at INTEGER NOT NULL DEFAULT 0
        );",
    )?;

    conn.execute_batch(&build_create_participants_sql())?;

    // 3. Performance indexes for fast player history, filtered queries, and 10-player lookups.
    conn.execute_batch(
        "CREATE INDEX IF NOT EXISTS idx_mp_puuid_created
            ON match_participants(puuid, game_creation DESC);
         CREATE INDEX IF NOT EXISTS idx_mp_puuid_queue_created
            ON match_participants(puuid, queue_id, game_creation DESC);
         CREATE INDEX IF NOT EXISTS idx_mp_puuid_champ_created
            ON match_participants(puuid, champion_id, game_creation DESC);
         CREATE INDEX IF NOT EXISTS idx_mp_game
            ON match_participants(platform_id, game_id);
         CREATE INDEX IF NOT EXISTS idx_matches_created
            ON matches(game_creation DESC);
         CREATE INDEX IF NOT EXISTS idx_matches_game_id
            ON matches(game_id);",
    )?;

    // 4. Compatibility view so v1.x queries against `match_games` work transparently.
    conn.execute_batch(&build_compat_view_sql())?;

    // 5. Lossless migration of any legacy v1.x rows into `matches` + `match_participants`.
    if has_legacy_table {
        migrate_legacy_rows(conn)?;
    }

    Ok(())
}

fn migrate_legacy_rows(conn: &Connection) -> CoreResult<()> {
    let mut existing_cols = HashSet::new();
    {
        let mut stmt = conn.prepare("PRAGMA table_info(legacy_match_games_v1);")?;
        let mut rows = stmt.query([])?;
        while let Some(row) = rows.next()? {
            let name: String = row.get(1)?;
            existing_cols.insert(name);
        }
    }

    if !existing_cols.contains("game_id") || !existing_cols.contains("puuid") {
        conn.execute_batch("DROP TABLE IF EXISTS legacy_match_games_v1;")?;
        return Ok(());
    }

    // Insert distinct match headers under platform_id = 'LEGACY'
    conn.execute_batch(
        "INSERT OR IGNORE INTO matches (
            platform_id, game_id, game_creation, game_duration, game_mode,
            queue_id, ingest_source, teams_json, created_at
        )
        SELECT
            'LEGACY',
            game_id,
            MAX(COALESCE(game_creation, 0)),
            MAX(COALESCE(game_duration, 0)),
            MAX(COALESCE(game_mode, '')),
            MAX(COALESCE(queue_id, 0)),
            'legacy_v1',
            '[]',
            CAST(strftime('%s', 'now') AS INTEGER)
        FROM legacy_match_games_v1
        GROUP BY game_id;",
    )?;

    // Copy the intersection of valid columns into `match_participants`
    let mut allowed: Vec<&str> = Vec::new();
    for col in META_COLUMNS {
        if *col != "platform_id" && existing_cols.contains(*col) {
            allowed.push(*col);
        }
    }
    for def in STAT_COLUMNS {
        if existing_cols.contains(def.name) {
            allowed.push(def.name);
        }
    }

    if !allowed.is_empty() {
        let target_cols = format!("platform_id, {}", allowed.join(", "));
        let select_cols = format!(
            "'LEGACY', {}",
            allowed
                .iter()
                .map(|c| {
                    if *c == "position" || *c == "game_mode" {
                        format!("COALESCE({}, '')", c)
                    } else {
                        format!("COALESCE({}, 0)", c)
                    }
                })
                .collect::<Vec<_>>()
                .join(", ")
        );
        let copy_sql = format!(
            "INSERT OR IGNORE INTO match_participants ({}) SELECT {} FROM legacy_match_games_v1;",
            target_cols, select_cols
        );
        conn.execute_batch(&copy_sql)?;
    }

    conn.execute_batch("DROP TABLE legacy_match_games_v1;")?;
    Ok(())
}
