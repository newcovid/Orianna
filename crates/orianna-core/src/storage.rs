//! High-level SQLite repository backed by `rusqlite` WAL.

use rusqlite::types::{ToSql, Value as SqlValue, ValueRef};
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{Map, Number, Value};
use std::collections::{BTreeMap, HashSet};
use std::path::Path;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::error::{CoreError, CoreResult};
use crate::metrics::{SqlColumnType, META_COLUMNS, STAT_COLUMNS};
use crate::models::{
    DbStats, IngestStats, MatchBundle, MatchFullDetail, MatchListFilter, MatchListPage,
    MatchRecord, ParticipantRecord, PlayerCacheRow, SquadSynergyRow, TeamRecord, TimelineSummary,
    WeeklyPlayerSummary,
};
use crate::plugin_compiler::{
    compile_plugin_sql, GlobalFilters, MatchResultFilter, PlayerDataset, PlayerQueryInput,
    PluginDataQuery, PluginFilters, SqlParam,
};
use crate::schema::run_migrations;

fn now_unix_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MatchContextScope {
    /// Recent N distinct matches where ANY of `target_puuids` participated.
    GroupRecent,
    /// Union of each target player's recent N matches (deduplicated, newest first).
    PerPlayerRecent,
}

pub struct OriannaDb {
    conn: Mutex<Connection>,
}

impl OriannaDb {
    pub fn open(path: impl AsRef<Path>) -> CoreResult<Self> {
        let path_ref = path.as_ref();
        if let Some(parent) = path_ref.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)?;
            }
        }
        let mut conn = Connection::open(path_ref)?;
        run_migrations(&mut conn)?;
        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    pub fn open_in_memory() -> CoreResult<Self> {
        let mut conn = Connection::open_in_memory()?;
        run_migrations(&mut conn)?;
        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    fn lock(&self) -> CoreResult<std::sync::MutexGuard<'_, Connection>> {
        self.conn
            .lock()
            .map_err(|e| CoreError::LockPoisoned(e.to_string()))
    }

    /// Upsert full 10-player match bundles inside a single SQLite transaction.
    /// Automatically upgrades any `'LEGACY'` single-player rows sharing the same `game_id`.
    pub fn upsert_matches(&self, bundles: &[MatchBundle]) -> CoreResult<IngestStats> {
        if bundles.is_empty() {
            return Ok(IngestStats {
                matches_processed: 0,
                matches_inserted: 0,
                participants_upserted: 0,
            });
        }

        let mut conn = self.lock()?;
        let tx = conn.transaction()?;
        let now = now_unix_secs();

        let mut matches_inserted = 0usize;
        let mut participants_upserted = 0usize;

        // Prebuild participant UPSERT statement once for the whole batch.
        let mut all_cols: Vec<&str> = Vec::with_capacity(META_COLUMNS.len() + STAT_COLUMNS.len());
        all_cols.extend_from_slice(META_COLUMNS);
        for def in STAT_COLUMNS {
            all_cols.push(def.name);
        }
        let placeholders: Vec<String> = (1..=all_cols.len()).map(|i| format!("?{}", i)).collect();
        let update_assignments: Vec<String> = all_cols
            .iter()
            .filter(|&&c| c != "platform_id" && c != "game_id" && c != "puuid")
            .map(|c| format!("{} = excluded.{}", c, c))
            .collect();
        let participant_upsert_sql = format!(
            "INSERT INTO match_participants ({}) VALUES ({}) \
             ON CONFLICT(platform_id, game_id, puuid) DO UPDATE SET {}",
            all_cols.join(", "),
            placeholders.join(", "),
            update_assignments.join(", ")
        );

        {
            let mut check_match_stmt = tx.prepare_cached(
                "SELECT 1 FROM matches WHERE platform_id = ?1 AND game_id = ?2",
            )?;
            let mut delete_legacy_stmt = tx.prepare_cached(
                "DELETE FROM matches WHERE platform_id = 'LEGACY' AND game_id = ?1",
            )?;
            let mut match_upsert_stmt = tx.prepare_cached(
                "INSERT INTO matches (
                    platform_id, game_id, game_creation, game_duration, game_mode,
                    game_type, game_version, queue_id, map_id, season_id,
                    end_of_game_result, ingest_source, teams_json, created_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)
                ON CONFLICT(platform_id, game_id) DO UPDATE SET
                    game_creation = excluded.game_creation,
                    game_duration = excluded.game_duration,
                    game_mode = excluded.game_mode,
                    game_type = excluded.game_type,
                    game_version = CASE WHEN excluded.game_version != '' THEN excluded.game_version ELSE matches.game_version END,
                    queue_id = excluded.queue_id,
                    map_id = excluded.map_id,
                    season_id = excluded.season_id,
                    end_of_game_result = excluded.end_of_game_result,
                    teams_json = CASE WHEN excluded.teams_json != '[]' THEN excluded.teams_json ELSE matches.teams_json END",
            )?;
            let mut participant_stmt = tx.prepare_cached(&participant_upsert_sql)?;
            let mut player_upsert_stmt = tx.prepare_cached(
                "INSERT INTO players (puuid, platform_id, game_name, tag_line, profile_icon_id, summoner_level, last_seen_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
                 ON CONFLICT(puuid) DO UPDATE SET
                    platform_id = CASE WHEN excluded.platform_id != '' AND excluded.platform_id != 'LEGACY' THEN excluded.platform_id ELSE players.platform_id END,
                    game_name = CASE WHEN excluded.game_name != '' THEN excluded.game_name ELSE players.game_name END,
                    tag_line = CASE WHEN excluded.tag_line != '' THEN excluded.tag_line ELSE players.tag_line END,
                    profile_icon_id = CASE WHEN excluded.profile_icon_id > 0 THEN excluded.profile_icon_id ELSE players.profile_icon_id END,
                    summoner_level = CASE WHEN excluded.summoner_level > 0 THEN excluded.summoner_level ELSE players.summoner_level END,
                    last_seen_at = MAX(players.last_seen_at, excluded.last_seen_at)",
            )?;

            for bundle in bundles {
                let m = &bundle.match_info;
                if m.platform_id != "LEGACY" {
                    delete_legacy_stmt.execute(params![m.game_id])?;
                }

                let existed: Option<i64> = check_match_stmt
                    .query_row(params![&m.platform_id, m.game_id], |r| r.get(0))
                    .optional()?;
                if existed.is_none() {
                    matches_inserted += 1;
                }

                let teams_json = serde_json::to_string(&m.teams)?;
                match_upsert_stmt.execute(params![
                    &m.platform_id,
                    m.game_id,
                    m.game_creation,
                    m.game_duration,
                    &m.game_mode,
                    &m.game_type,
                    &m.game_version,
                    m.queue_id,
                    m.map_id,
                    m.season_id,
                    &m.end_of_game_result,
                    &m.ingest_source,
                    &teams_json,
                    now,
                ])?;

                for p in &bundle.participants {
                    let values = participant_to_sql_values(p);
                    let refs: Vec<&dyn ToSql> = values.iter().map(|v| v as &dyn ToSql).collect();
                    participant_stmt.execute(refs.as_slice())?;
                    participants_upserted += 1;

                    let display_name = if !p.riot_id_game_name.is_empty() {
                        &p.riot_id_game_name
                    } else {
                        &p.summoner_name
                    };
                    player_upsert_stmt.execute(params![
                        &p.puuid,
                        &p.platform_id,
                        display_name,
                        &p.riot_id_tagline,
                        p.profile_icon,
                        p.summoner_level,
                        p.game_creation,
                    ])?;
                }
            }
        }

        tx.commit()?;

        Ok(IngestStats {
            matches_processed: bundles.len(),
            matches_inserted,
            participants_upserted,
        })
    }

    pub fn upsert_timeline(
        &self,
        platform_id: &str,
        game_id: i64,
        timeline: &TimelineSummary,
    ) -> CoreResult<()> {
        let conn = self.lock()?;

        // Prevent older v1 clients or empty payloads from downgrading an existing richer v2 timeline.
        if let Some(existing_json) = conn
            .query_row(
                "SELECT summary_json FROM match_timelines WHERE platform_id = ?1 AND game_id = ?2",
                params![platform_id, game_id],
                |r| r.get::<_, String>(0),
            )
            .optional()?
        {
            if let Ok(existing) = serde_json::from_str::<TimelineSummary>(&existing_json) {
                let existing_non_empty = !existing.frames.is_empty();
                let incoming_empty = timeline.frames.is_empty();
                if existing_non_empty && (incoming_empty || existing.schema_version > timeline.schema_version) {
                    return Ok(());
                }
            }
        }

        let summary_json = serde_json::to_string(timeline)?;
        let now = now_unix_secs();
        conn.execute(
            "INSERT INTO match_timelines (platform_id, game_id, frame_interval, summary_json, fetched_at)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(platform_id, game_id) DO UPDATE SET
                frame_interval = excluded.frame_interval,
                summary_json = excluded.summary_json,
                fetched_at = excluded.fetched_at,
                hub_synced_at = CASE
                    WHEN match_timelines.summary_json != excluded.summary_json THEN NULL
                    ELSE match_timelines.hub_synced_at
                END",
            params![platform_id, game_id, timeline.frame_interval, summary_json, now],
        )?;
        Ok(())
    }

    pub fn has_timeline(&self, platform_id: &str, game_id: i64) -> CoreResult<bool> {
        let conn = self.lock()?;
        let found: Option<i64> = conn
            .query_row(
                "SELECT 1 FROM match_timelines WHERE platform_id = ?1 AND game_id = ?2",
                params![platform_id, game_id],
                |r| r.get(0),
            )
            .optional()?;
        Ok(found.is_some())
    }

    pub fn has_timelines_batch(
        &self,
        keys: &[(String, i64)],
    ) -> CoreResult<HashSet<(String, i64)>> {
        if keys.is_empty() {
            return Ok(HashSet::new());
        }
        let conn = self.lock()?;
        let mut found = HashSet::new();
        let mut stmt = conn.prepare_cached(
            "SELECT 1 FROM match_timelines WHERE platform_id = ?1 AND game_id = ?2",
        )?;
        for (pid, gid) in keys {
            let exists: Option<i64> = stmt.query_row(params![pid, gid], |r| r.get(0)).optional()?;
            if exists.is_some() {
                found.insert((pid.clone(), *gid));
            }
        }
        Ok(found)
    }

    pub fn query_matches(&self, filter: &MatchListFilter) -> CoreResult<MatchListPage> {
        let conn = self.lock()?;
        let page = filter.page.max(1);
        let page_size = filter.page_size.clamp(1, 200);
        let offset = (page - 1) as i64 * page_size as i64;

        let mut where_clauses = vec!["puuid = ?1".to_string()];
        let mut bind_vals: Vec<SqlValue> = vec![SqlValue::Text(filter.puuid.clone())];

        if let Some(qid) = filter.queue_id {
            if qid > 0 {
                bind_vals.push(SqlValue::Integer(qid));
                where_clauses.push(format!("queue_id = ?{}", bind_vals.len()));
            }
        }
        if let Some(pos) = &filter.position {
            let trimmed = pos.trim();
            if !trimmed.is_empty() {
                bind_vals.push(SqlValue::Text(trimmed.to_string()));
                where_clauses.push(format!("position = ?{}", bind_vals.len()));
            }
        }
        if let Some(cid) = filter.champion_id {
            if cid > 0 {
                bind_vals.push(SqlValue::Integer(cid));
                where_clauses.push(format!("champion_id = ?{}", bind_vals.len()));
            }
        }

        let where_sql = where_clauses.join(" AND ");
        let count_sql = format!("SELECT COUNT(*) FROM match_participants WHERE {}", where_sql);
        let count_refs: Vec<&dyn ToSql> = bind_vals.iter().map(|v| v as &dyn ToSql).collect();
        let total: i64 = conn.query_row(&count_sql, count_refs.as_slice(), |r| r.get(0))?;

        let select_cols = all_participant_column_list();
        let mut page_vals = bind_vals;
        page_vals.push(SqlValue::Integer(page_size as i64));
        let limit_idx = page_vals.len();
        page_vals.push(SqlValue::Integer(offset));
        let offset_idx = page_vals.len();

        let query_sql = format!(
            "SELECT {} FROM match_participants WHERE {} ORDER BY game_creation DESC LIMIT ?{} OFFSET ?{}",
            select_cols, where_sql, limit_idx, offset_idx
        );
        let page_refs: Vec<&dyn ToSql> = page_vals.iter().map(|v| v as &dyn ToSql).collect();
        let mut stmt = conn.prepare(&query_sql)?;
        let rows = stmt.query_map(page_refs.as_slice(), row_to_participant)?;

        let mut items = Vec::new();
        for row in rows {
            items.push(row?);
        }

        Ok(MatchListPage {
            total: total.max(0) as u64,
            page,
            page_size,
            items,
        })
    }

    pub fn get_match_detail(
        &self,
        platform_id: &str,
        game_id: i64,
    ) -> CoreResult<Option<MatchFullDetail>> {
        let conn = self.lock()?;

        let match_info: Option<MatchRecord> = conn
            .query_row(
                "SELECT platform_id, game_id, game_creation, game_duration, game_mode,
                        game_type, game_version, queue_id, map_id, season_id,
                        end_of_game_result, ingest_source, teams_json
                 FROM matches WHERE platform_id = ?1 AND game_id = ?2",
                params![platform_id, game_id],
                row_to_match_record,
            )
            .optional()?;

        let Some(match_info) = match_info else {
            return Ok(None);
        };

        let select_cols = all_participant_column_list();
        let mut stmt = conn.prepare(&format!(
            "SELECT {} FROM match_participants WHERE platform_id = ?1 AND game_id = ?2 \
             ORDER BY team_id ASC, participant_id ASC",
            select_cols
        ))?;
        let part_rows = stmt.query_map(params![platform_id, game_id], row_to_participant)?;
        let mut participants = Vec::new();
        for p in part_rows {
            participants.push(p?);
        }

        let timeline: Option<TimelineSummary> = conn
            .query_row(
                "SELECT summary_json FROM match_timelines WHERE platform_id = ?1 AND game_id = ?2",
                params![platform_id, game_id],
                |row| {
                    let s: String = row.get(0)?;
                    Ok(serde_json::from_str::<TimelineSummary>(&s).ok())
                },
            )
            .optional()?
            .flatten();

        Ok(Some(MatchFullDetail {
            match_info,
            participants,
            timeline,
        }))
    }

    pub fn count_matches_matching(
        &self,
        puuid: &str,
        filters: Option<&PluginFilters>,
    ) -> CoreResult<u64> {
        let conn = self.lock()?;
        let mut clauses = vec!["puuid = ?1".to_string()];
        let mut vals: Vec<SqlValue> = vec![SqlValue::Text(puuid.to_string())];

        if let Some(f) = filters {
            match f.match_result {
                Some(MatchResultFilter::Win) => clauses.push("win = 1".into()),
                Some(MatchResultFilter::Loss) => clauses.push("win = 0".into()),
                _ => {}
            }
            if let Some(qids) = &f.queue_id {
                let valid: Vec<i64> = qids.clone().into_vec().into_iter().filter(|&v| v > 0).collect();
                if !valid.is_empty() {
                    let mut ph = Vec::with_capacity(valid.len());
                    for v in valid {
                        vals.push(SqlValue::Integer(v));
                        ph.push(format!("?{}", vals.len()));
                    }
                    clauses.push(format!("queue_id IN ({})", ph.join(", ")));
                }
            }
            if let Some(positions) = &f.position {
                let valid: Vec<String> = positions
                    .clone()
                    .into_vec()
                    .into_iter()
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
                    .collect();
                if !valid.is_empty() {
                    let mut ph = Vec::with_capacity(valid.len());
                    for v in valid {
                        vals.push(SqlValue::Text(v));
                        ph.push(format!("?{}", vals.len()));
                    }
                    clauses.push(format!("position IN ({})", ph.join(", ")));
                }
            }
            if let Some(cids) = &f.champion_id {
                let valid: Vec<i64> = cids.clone().into_vec().into_iter().filter(|&v| v > 0).collect();
                if !valid.is_empty() {
                    let mut ph = Vec::with_capacity(valid.len());
                    for v in valid {
                        vals.push(SqlValue::Integer(v));
                        ph.push(format!("?{}", vals.len()));
                    }
                    clauses.push(format!("champion_id IN ({})", ph.join(", ")));
                }
            }
        }

        let sql = format!(
            "SELECT COUNT(*) FROM match_participants WHERE {}",
            clauses.join(" AND ")
        );
        let refs: Vec<&dyn ToSql> = vals.iter().map(|v| v as &dyn ToSql).collect();
        let count: i64 = conn.query_row(&sql, refs.as_slice(), |r| r.get(0))?;
        Ok(count.max(0) as u64)
    }

    pub fn run_plugin_query(
        &self,
        query: &PluginDataQuery,
        players: &[PlayerQueryInput],
        global_filters: Option<&GlobalFilters>,
    ) -> CoreResult<Vec<PlayerDataset>> {
        let conn = self.lock()?;
        let effective_gf = global_filters.filter(|gf| !gf.is_empty());
        let mut datasets = Vec::with_capacity(players.len());

        for player in players {
            let compiled = compile_plugin_sql(query, &[player.puuid.clone()], effective_gf)?;
            let sql_vals: Vec<SqlValue> = compiled
                .params
                .into_iter()
                .map(|p| match p {
                    SqlParam::Int(i) => SqlValue::Integer(i),
                    SqlParam::Float(f) => SqlValue::Real(f),
                    SqlParam::Text(s) => SqlValue::Text(s),
                })
                .collect();
            let refs: Vec<&dyn ToSql> = sql_vals.iter().map(|v| v as &dyn ToSql).collect();

            let mut stmt = conn.prepare(&compiled.sql)?;
            let col_names: Vec<String> =
                stmt.column_names().iter().map(|s| s.to_string()).collect();

            let mut rows_out = Vec::new();
            let mut rows = stmt.query(refs.as_slice())?;
            while let Some(row) = rows.next()? {
                let mut obj = Map::new();
                for (idx, col_name) in col_names.iter().enumerate() {
                    let json_val = match row.get_ref(idx)? {
                        ValueRef::Null => Value::Null,
                        ValueRef::Integer(i) => Value::Number(Number::from(i)),
                        ValueRef::Real(f) => Number::from_f64(f)
                            .map(Value::Number)
                            .unwrap_or(Value::Null),
                        ValueRef::Text(bytes) => {
                            Value::String(String::from_utf8_lossy(bytes).into_owned())
                        }
                        ValueRef::Blob(bytes) => Value::String(format!("blob({})", bytes.len())),
                    };
                    obj.insert(col_name.clone(), json_val);
                }
                rows_out.push(obj);
            }

            datasets.push(PlayerDataset {
                player: player.clone(),
                rows: rows_out,
            });
        }

        Ok(datasets)
    }

    /// Fetch recent full-roster matches (without timelines) for a group or set of players,
    /// supporting both "group's recent N distinct matches" and "union of each player's recent N matches".
    pub fn get_matches_context(
        &self,
        target_puuids: &[String],
        scope: MatchContextScope,
        queue_ids: &[i64],
        limit: u32,
    ) -> CoreResult<Vec<MatchFullDetail>> {
        if target_puuids.is_empty() {
            return Ok(Vec::new());
        }
        let conn = self.lock()?;
        let eff_limit = limit.clamp(1, 300) as i64;
        let valid_queues: Vec<i64> = queue_ids.iter().copied().filter(|&q| q > 0).collect();

        let matches: Vec<MatchRecord> = match scope {
            MatchContextScope::GroupRecent => {
                let mut vals: Vec<SqlValue> = Vec::new();
                let mut puuid_ph = Vec::with_capacity(target_puuids.len());
                for p in target_puuids {
                    vals.push(SqlValue::Text(p.clone()));
                    puuid_ph.push(format!("?{}", vals.len()));
                }
                let mut where_parts = vec![format!(
                    "EXISTS (SELECT 1 FROM match_participants mp \
                     WHERE mp.platform_id = m.platform_id AND mp.game_id = m.game_id \
                     AND mp.puuid IN ({}))",
                    puuid_ph.join(", ")
                )];
                if !valid_queues.is_empty() {
                    let mut q_ph = Vec::with_capacity(valid_queues.len());
                    for q in &valid_queues {
                        vals.push(SqlValue::Integer(*q));
                        q_ph.push(format!("?{}", vals.len()));
                    }
                    where_parts.push(format!("m.queue_id IN ({})", q_ph.join(", ")));
                }
                vals.push(SqlValue::Integer(eff_limit));
                let limit_ph = format!("?{}", vals.len());

                let sql = format!(
                    "SELECT m.platform_id, m.game_id, m.game_creation, m.game_duration, m.game_mode,
                            m.game_type, m.game_version, m.queue_id, m.map_id, m.season_id,
                            m.end_of_game_result, m.ingest_source, m.teams_json
                     FROM matches m
                     WHERE {}
                     ORDER BY m.game_creation DESC
                     LIMIT {}",
                    where_parts.join(" AND "),
                    limit_ph
                );
                let refs: Vec<&dyn ToSql> = vals.iter().map(|v| v as &dyn ToSql).collect();
                let mut stmt = conn.prepare(&sql)?;
                let rows = stmt
                    .query_map(refs.as_slice(), row_to_match_record)?
                    .collect::<Result<Vec<_>, _>>()?;
                rows
            }
            MatchContextScope::PerPlayerRecent => {
                let mut key_set: HashSet<(String, i64)> = HashSet::new();
                let mut queue_clause = String::new();
                let mut q_vals: Vec<SqlValue> = Vec::new();
                if !valid_queues.is_empty() {
                    let mut q_ph = Vec::with_capacity(valid_queues.len());
                    for (idx, q) in valid_queues.iter().enumerate() {
                        q_vals.push(SqlValue::Integer(*q));
                        q_ph.push(format!("?{}", idx + 2));
                    }
                    queue_clause = format!(" AND queue_id IN ({})", q_ph.join(", "));
                }
                let lim_idx = q_vals.len() + 2;
                let key_sql = format!(
                    "SELECT platform_id, game_id FROM match_participants \
                     WHERE puuid = ?1{} ORDER BY game_creation DESC LIMIT ?{}",
                    queue_clause, lim_idx
                );
                let mut key_stmt = conn.prepare(&key_sql)?;
                for puuid in target_puuids {
                    let mut vals = Vec::with_capacity(q_vals.len() + 2);
                    vals.push(SqlValue::Text(puuid.clone()));
                    vals.extend(q_vals.iter().cloned());
                    vals.push(SqlValue::Integer(eff_limit));
                    let refs: Vec<&dyn ToSql> = vals.iter().map(|v| v as &dyn ToSql).collect();
                    let rows = key_stmt.query_map(refs.as_slice(), |r| {
                        Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?))
                    })?;
                    for k in rows {
                        key_set.insert(k?);
                    }
                }

                let mut match_stmt = conn.prepare_cached(
                    "SELECT platform_id, game_id, game_creation, game_duration, game_mode,
                            game_type, game_version, queue_id, map_id, season_id,
                            end_of_game_result, ingest_source, teams_json
                     FROM matches WHERE platform_id = ?1 AND game_id = ?2",
                )?;
                let mut collected = Vec::with_capacity(key_set.len());
                for (pid, gid) in key_set {
                    if let Some(m) = match_stmt
                        .query_row(params![pid, gid], row_to_match_record)
                        .optional()?
                    {
                        collected.push(m);
                    }
                }
                collected.sort_by(|a, b| {
                    b.game_creation
                        .cmp(&a.game_creation)
                        .then_with(|| b.game_id.cmp(&a.game_id))
                });
                collected.truncate(600);
                collected
            }
        };

        let select_cols = all_participant_column_list();
        let mut part_stmt = conn.prepare(&format!(
            "SELECT {} FROM match_participants WHERE platform_id = ?1 AND game_id = ?2 \
             ORDER BY team_id ASC, participant_id ASC",
            select_cols
        ))?;

        let mut out = Vec::with_capacity(matches.len());
        for m in matches {
            let participants = part_stmt
                .query_map(params![&m.platform_id, m.game_id], row_to_participant)?
                .collect::<Result<Vec<_>, _>>()?;
            out.push(MatchFullDetail {
                match_info: m,
                participants,
                timeline: None,
            });
        }

        Ok(out)
    }

    /// Analyze teammate synergy from full 10-player match records.
    pub fn get_squad_synergy(
        &self,
        puuid: &str,
        limit_games: u32,
        min_together: u32,
    ) -> CoreResult<Vec<SquadSynergyRow>> {
        let conn = self.lock()?;
        let limit = limit_games.clamp(1, 1000) as i64;
        let min_t = min_together.clamp(1, 500) as i64;

        let mut stmt = conn.prepare(
            "WITH RecentSelf AS (
                SELECT platform_id, game_id, team_id, win, calc_kda
                FROM match_participants
                WHERE puuid = ?1 AND team_id > 0
                ORDER BY game_creation DESC
                LIMIT ?2
            )
            SELECT
                b.puuid AS teammate_puuid,
                COALESCE(NULLIF(pl.game_name, ''), NULLIF(b.riot_id_game_name, ''), b.summoner_name) AS game_name,
                COALESCE(NULLIF(pl.tag_line, ''), b.riot_id_tagline) AS tag_line,
                COALESCE(NULLIF(pl.profile_icon_id, 0), b.profile_icon) AS profile_icon_id,
                COUNT(*) AS games_together,
                SUM(CASE WHEN a.win = 1 THEN 1 ELSE 0 END) AS wins_together,
                AVG(a.calc_kda) AS avg_kda_self,
                AVG(b.calc_kda) AS avg_kda_teammate
            FROM RecentSelf a
            JOIN match_participants b
                ON a.platform_id = b.platform_id
                AND a.game_id = b.game_id
                AND a.team_id = b.team_id
                AND b.puuid != ?1
            LEFT JOIN players pl ON pl.puuid = b.puuid
            GROUP BY b.puuid
            HAVING COUNT(*) >= ?3
            ORDER BY games_together DESC, wins_together DESC
            LIMIT 50",
        )?;

        let rows = stmt.query_map(params![puuid, limit, min_t], |row| {
            let games: i64 = row.get(4)?;
            let wins: i64 = row.get(5)?;
            let win_rate = if games > 0 {
                (wins as f64) / (games as f64)
            } else {
                0.0
            };
            Ok(SquadSynergyRow {
                teammate_puuid: row.get(0)?,
                game_name: row.get::<_, Option<String>>(1)?.unwrap_or_default(),
                tag_line: row.get::<_, Option<String>>(2)?.unwrap_or_default(),
                profile_icon_id: row.get::<_, Option<i64>>(3)?.unwrap_or(0),
                games_together: games.max(0) as u64,
                wins_together: wins.max(0) as u64,
                win_rate,
                avg_kda_self: row.get::<_, Option<f64>>(6)?.unwrap_or(0.0),
                avg_kda_teammate: row.get::<_, Option<f64>>(7)?.unwrap_or(0.0),
            })
        })?;

        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn get_db_stats(&self) -> CoreResult<DbStats> {
        let conn = self.lock()?;
        let size_bytes: i64 = conn.query_row(
            "SELECT page_count * page_size FROM pragma_page_count(), pragma_page_size()",
            [],
            |r| r.get(0),
        )?;
        let total_matches: i64 = conn.query_row("SELECT COUNT(*) FROM matches", [], |r| r.get(0))?;
        let total_participants: i64 =
            conn.query_row("SELECT COUNT(*) FROM match_participants", [], |r| r.get(0))?;
        let total_timelines: i64 =
            conn.query_row("SELECT COUNT(*) FROM match_timelines", [], |r| r.get(0))?;
        let total_players: i64 = conn.query_row("SELECT COUNT(*) FROM players", [], |r| r.get(0))?;

        Ok(DbStats {
            size_bytes: size_bytes.max(0) as u64,
            total_matches: total_matches.max(0) as u64,
            total_participants: total_participants.max(0) as u64,
            total_timelines: total_timelines.max(0) as u64,
            total_players: total_players.max(0) as u64,
        })
    }

    pub fn find_player_by_riot_id(
        &self,
        game_name: &str,
        tag_line: Option<&str>,
    ) -> CoreResult<Option<PlayerCacheRow>> {
        let conn = self.lock()?;
        let name = game_name.trim();
        let tag = tag_line.map(|t| t.trim().trim_start_matches('#')).filter(|t| !t.is_empty());

        let row = if let Some(tl) = tag {
            conn.query_row(
                "SELECT puuid, platform_id, game_name, tag_line, profile_icon_id, summoner_level, last_seen_at
                 FROM players
                 WHERE LOWER(game_name) = LOWER(?1) AND LOWER(tag_line) = LOWER(?2)
                 ORDER BY last_seen_at DESC LIMIT 1",
                params![name, tl],
                |r| {
                    Ok(PlayerCacheRow {
                        puuid: r.get(0)?,
                        platform_id: r.get(1)?,
                        game_name: r.get(2)?,
                        tag_line: r.get(3)?,
                        profile_icon_id: r.get(4)?,
                        summoner_level: r.get(5)?,
                        last_seen_at: r.get(6)?,
                    })
                },
            )
            .optional()?
        } else {
            conn.query_row(
                "SELECT puuid, platform_id, game_name, tag_line, profile_icon_id, summoner_level, last_seen_at
                 FROM players
                 WHERE LOWER(game_name) = LOWER(?1)
                 ORDER BY last_seen_at DESC LIMIT 1",
                params![name],
                |r| {
                    Ok(PlayerCacheRow {
                        puuid: r.get(0)?,
                        platform_id: r.get(1)?,
                        game_name: r.get(2)?,
                        tag_line: r.get(3)?,
                        profile_icon_id: r.get(4)?,
                        summoner_level: r.get(5)?,
                        last_seen_at: r.get(6)?,
                    })
                },
            )
            .optional()?
        };
        Ok(row)
    }

    pub fn list_players(&self, limit: u32) -> CoreResult<Vec<PlayerCacheRow>> {
        let conn = self.lock()?;
        let mut stmt = conn.prepare(
            "SELECT puuid, platform_id, game_name, tag_line, profile_icon_id, summoner_level, last_seen_at
             FROM players
             WHERE game_name != ''
             ORDER BY last_seen_at DESC LIMIT ?1",
        )?;
        let rows = stmt.query_map(params![limit.clamp(1, 500) as i64], |r| {
            Ok(PlayerCacheRow {
                puuid: r.get(0)?,
                platform_id: r.get(1)?,
                game_name: r.get(2)?,
                tag_line: r.get(3)?,
                profile_icon_id: r.get(4)?,
                summoner_level: r.get(5)?,
                last_seen_at: r.get(6)?,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn get_group_weekly_stats(
        &self,
        puuids: &[String],
        since_ms: i64,
    ) -> CoreResult<Vec<WeeklyPlayerSummary>> {
        if puuids.is_empty() {
            return Ok(Vec::new());
        }
        let conn = self.lock()?;
        let mut bind_vals: Vec<SqlValue> = vec![SqlValue::Integer(since_ms)];
        let mut ph = Vec::with_capacity(puuids.len());
        for p in puuids {
            bind_vals.push(SqlValue::Text(p.clone()));
            ph.push(format!("?{}", bind_vals.len()));
        }
        let sql = format!(
            "SELECT
                mp.puuid,
                COALESCE(NULLIF(pl.game_name, ''), NULLIF(mp.riot_id_game_name, ''), mp.summoner_name) AS game_name,
                COALESCE(NULLIF(pl.tag_line, ''), mp.riot_id_tagline) AS tag_line,
                COUNT(*) AS games,
                SUM(CASE WHEN mp.win = 1 THEN 1 ELSE 0 END) AS wins,
                AVG(mp.calc_kda) AS avg_kda,
                AVG(mp.kills) AS avg_kills,
                AVG(mp.deaths) AS avg_deaths,
                AVG(mp.assists) AS avg_assists,
                AVG(mp.total_damage_dealt_to_champions) AS avg_damage,
                AVG(mp.vision_score) AS avg_vision,
                SUM(mp.deaths) AS total_deaths,
                SUM(mp.penta_kills) AS total_penta
             FROM match_participants mp
             LEFT JOIN players pl ON pl.puuid = mp.puuid
             WHERE mp.game_creation >= ?1 AND mp.puuid IN ({})
             GROUP BY mp.puuid
             ORDER BY games DESC, avg_kda DESC",
            ph.join(", ")
        );
        let refs: Vec<&dyn ToSql> = bind_vals.iter().map(|v| v as &dyn ToSql).collect();
        let mut stmt = conn.prepare(&sql)?;
        let rows = stmt.query_map(refs.as_slice(), |r| {
            let games: i64 = r.get(3)?;
            let wins: i64 = r.get(4)?;
            Ok(WeeklyPlayerSummary {
                puuid: r.get(0)?,
                game_name: r.get::<_, Option<String>>(1)?.unwrap_or_default(),
                tag_line: r.get::<_, Option<String>>(2)?.unwrap_or_default(),
                games: games.max(0) as u64,
                wins: wins.max(0) as u64,
                win_rate: if games > 0 { wins as f64 / games as f64 } else { 0.0 },
                avg_kda: r.get::<_, Option<f64>>(5)?.unwrap_or(0.0),
                avg_kills: r.get::<_, Option<f64>>(6)?.unwrap_or(0.0),
                avg_deaths: r.get::<_, Option<f64>>(7)?.unwrap_or(0.0),
                avg_assists: r.get::<_, Option<f64>>(8)?.unwrap_or(0.0),
                avg_damage: r.get::<_, Option<f64>>(9)?.unwrap_or(0.0),
                avg_vision: r.get::<_, Option<f64>>(10)?.unwrap_or(0.0),
                total_deaths: r.get::<_, Option<i64>>(11)?.unwrap_or(0),
                total_penta: r.get::<_, Option<i64>>(12)?.unwrap_or(0),
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn vacuum(&self) -> CoreResult<()> {
        let conn = self.lock()?;
        conn.execute_batch("VACUUM;")?;
        Ok(())
    }

    pub fn clear_all_matches(&self) -> CoreResult<()> {
        let conn = self.lock()?;
        conn.execute_batch(
            "DELETE FROM match_timelines;
             DELETE FROM match_participants;
             DELETE FROM matches;
             DELETE FROM players;",
        )?;
        let _ = conn.execute_batch("VACUUM;");
        Ok(())
    }

    /// Export all matches (with all 10 participants) as a v2 JSON bundle.
    pub fn export_matches_json(&self) -> CoreResult<String> {
        let conn = self.lock()?;
        let mut match_stmt = conn.prepare(
            "SELECT platform_id, game_id, game_creation, game_duration, game_mode,
                    game_type, game_version, queue_id, map_id, season_id,
                    end_of_game_result, ingest_source, teams_json
             FROM matches ORDER BY game_creation DESC",
        )?;

        let matches: Vec<MatchRecord> = match_stmt
            .query_map([], row_to_match_record)?
            .collect::<Result<Vec<_>, _>>()?;

        let select_cols = all_participant_column_list();
        let mut part_stmt = conn.prepare(&format!(
            "SELECT {} FROM match_participants WHERE platform_id = ?1 AND game_id = ?2 \
             ORDER BY team_id ASC, participant_id ASC",
            select_cols
        ))?;

        let mut bundles = Vec::with_capacity(matches.len());
        for m in matches {
            let participants = part_stmt
                .query_map(params![&m.platform_id, m.game_id], row_to_participant)?
                .collect::<Result<Vec<_>, _>>()?;
            bundles.push(MatchBundle {
                match_info: m,
                participants,
            });
        }

        let wrapper = serde_json::json!({
            "schemaVersion": 2,
            "exportedAt": now_unix_secs(),
            "matches": bundles,
        });
        Ok(serde_json::to_string(&wrapper)?)
    }

    /// Import either a v2 JSON bundle (`{ schemaVersion: 2, matches: [...] }`)
    /// OR a legacy v1 flat `match_games[]` array inside a single fast transaction.
    pub fn import_matches_json(&self, raw: &str) -> CoreResult<IngestStats> {
        let parsed: Value = serde_json::from_str(raw)?;
        if let Some(matches_val) = parsed.get("matches") {
            let bundles: Vec<MatchBundle> = serde_json::from_value(matches_val.clone())?;
            return self.upsert_matches(&bundles);
        }

        if let Some(arr) = parsed.as_array() {
            let mut by_game: BTreeMap<(String, i64), MatchBundle> = BTreeMap::new();
            for item in arr {
                let game_id = item.get("game_id").and_then(|v| v.as_i64()).unwrap_or(0);
                let puuid = item
                    .get("puuid")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                if game_id <= 0 || puuid.is_empty() {
                    continue;
                }
                let platform_id = item
                    .get("platform_id")
                    .and_then(|v| v.as_str())
                    .filter(|s| !s.is_empty())
                    .unwrap_or("LEGACY")
                    .to_string();
                let game_creation = item.get("game_creation").and_then(|v| v.as_i64()).unwrap_or(0);
                let game_duration = item.get("game_duration").and_then(|v| v.as_i64()).unwrap_or(0);
                let game_mode = item
                    .get("game_mode")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                let queue_id = item.get("queue_id").and_then(|v| v.as_i64()).unwrap_or(0);

                let get_i64 = |k: &str| item.get(k).and_then(|v| v.as_i64()).unwrap_or(0);
                let get_str = |k: &str| {
                    item.get(k)
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string()
                };
                let win = match item.get("win") {
                    Some(Value::Bool(b)) => *b,
                    Some(Value::Number(n)) => n.as_i64().unwrap_or(0) != 0,
                    _ => false,
                };

                let mut stats = BTreeMap::new();
                for def in STAT_COLUMNS {
                    let val = match item.get(def.name) {
                        Some(Value::Number(n)) => n.as_f64().unwrap_or(0.0),
                        Some(Value::Bool(b)) => if *b { 1.0 } else { 0.0 },
                        _ => 0.0,
                    };
                    stats.insert(def.name.to_string(), val);
                }

                let p = ParticipantRecord {
                    platform_id: platform_id.clone(),
                    game_id,
                    puuid,
                    participant_id: get_i64("participant_id"),
                    team_id: get_i64("team_id"),
                    riot_id_game_name: get_str("riot_id_game_name"),
                    riot_id_tagline: get_str("riot_id_tagline"),
                    summoner_name: get_str("summoner_name"),
                    summoner_level: get_i64("summoner_level"),
                    profile_icon: get_i64("profile_icon"),
                    champion_id: get_i64("champion_id"),
                    champion_name: get_str("champion_name"),
                    game_mode: game_mode.clone(),
                    queue_id,
                    game_creation,
                    game_duration,
                    win,
                    position: get_str("position"),
                    individual_position: get_str("individual_position"),
                    placement: get_i64("placement"),
                    subteam_id: get_i64("subteam_id"),
                    subteam_placement: get_i64("subteam_placement"),
                    item0: get_i64("item0"),
                    item1: get_i64("item1"),
                    item2: get_i64("item2"),
                    item3: get_i64("item3"),
                    item4: get_i64("item4"),
                    item5: get_i64("item5"),
                    item6: get_i64("item6"),
                    spell1_id: get_i64("spell1_id"),
                    spell2_id: get_i64("spell2_id"),
                    perk_primary_style: get_i64("perk_primary_style"),
                    perk_sub_style: get_i64("perk_sub_style"),
                    perk0: get_i64("perk0"),
                    perk1: get_i64("perk1"),
                    perk2: get_i64("perk2"),
                    perk3: get_i64("perk3"),
                    perk4: get_i64("perk4"),
                    perk5: get_i64("perk5"),
                    player_augment_1: get_i64("player_augment_1"),
                    player_augment_2: get_i64("player_augment_2"),
                    player_augment_3: get_i64("player_augment_3"),
                    player_augment_4: get_i64("player_augment_4"),
                    player_augment_5: get_i64("player_augment_5"),
                    player_augment_6: get_i64("player_augment_6"),
                    stats,
                };

                let entry = by_game
                    .entry((platform_id.clone(), game_id))
                    .or_insert_with(|| MatchBundle {
                        match_info: MatchRecord {
                            platform_id: platform_id.clone(),
                            game_id,
                            game_creation,
                            game_duration,
                            game_mode: game_mode.clone(),
                            game_type: String::new(),
                            game_version: String::new(),
                            queue_id,
                            map_id: 0,
                            season_id: 0,
                            end_of_game_result: String::new(),
                            ingest_source: "legacy_import".to_string(),
                            teams: Vec::new(),
                        },
                        participants: Vec::new(),
                    });
                entry.participants.push(p);
            }

            let bundles: Vec<MatchBundle> = by_game.into_values().collect();
            return self.upsert_matches(&bundles);
        }

        Err(CoreError::InvalidInput(
            "不支持的备份 JSON 格式（既非 v2 bundle 也非 v1 数组）".into(),
        ))
    }

    /// List up to `limit` newest matches whose `hub_synced_at IS NULL`, hydrated with all
    /// participant rows into canonical `MatchBundle`s ready for Hub ingestion.
    pub fn list_unsynced_matches(&self, limit: usize) -> CoreResult<Vec<MatchBundle>> {
        if limit == 0 {
            return Ok(Vec::new());
        }
        let conn = self.lock()?;
        let limit_i64 = limit.min(i64::MAX as usize) as i64;
        let mut match_stmt = conn.prepare(
            "SELECT platform_id, game_id, game_creation, game_duration, game_mode,
                    game_type, game_version, queue_id, map_id, season_id,
                    end_of_game_result, ingest_source, teams_json
             FROM matches
             WHERE hub_synced_at IS NULL
             ORDER BY game_creation DESC
             LIMIT ?1",
        )?;

        let matches: Vec<MatchRecord> = match_stmt
            .query_map(params![limit_i64], row_to_match_record)?
            .collect::<Result<Vec<_>, _>>()?;

        let select_cols = all_participant_column_list();
        let mut part_stmt = conn.prepare(&format!(
            "SELECT {} FROM match_participants WHERE platform_id = ?1 AND game_id = ?2 \
             ORDER BY team_id ASC, participant_id ASC",
            select_cols
        ))?;

        let mut bundles = Vec::with_capacity(matches.len());
        for m in matches {
            let participants = part_stmt
                .query_map(params![&m.platform_id, m.game_id], row_to_participant)?
                .collect::<Result<Vec<_>, _>>()?;
            bundles.push(MatchBundle {
                match_info: m,
                participants,
            });
        }

        Ok(bundles)
    }

    /// Mark a batch of `(platform_id, game_id)` matches as synced to Orianna Hub.
    pub fn mark_matches_hub_synced(&self, keys: &[(String, i64)]) -> CoreResult<usize> {
        if keys.is_empty() {
            return Ok(0);
        }
        let mut conn = self.lock()?;
        let tx = conn.transaction()?;
        let now = now_unix_secs();
        let mut updated = 0usize;
        {
            let mut stmt = tx.prepare_cached(
                "UPDATE matches SET hub_synced_at = ?1 WHERE platform_id = ?2 AND game_id = ?3",
            )?;
            for (platform_id, game_id) in keys {
                updated += stmt.execute(params![now, platform_id, game_id])?;
            }
        }
        tx.commit()?;
        Ok(updated)
    }

    /// List up to `limit` unsynced timelines (`hub_synced_at IS NULL`), prioritizing those whose
    /// parent match has already been synced to Hub and newest matches first.
    pub fn list_unsynced_timelines(
        &self,
        limit: usize,
    ) -> CoreResult<Vec<(String, i64, TimelineSummary)>> {
        if limit == 0 {
            return Ok(Vec::new());
        }
        let conn = self.lock()?;
        let limit_i64 = limit.min(i64::MAX as usize) as i64;
        let mut stmt = conn.prepare(
            "SELECT mt.platform_id, mt.game_id, mt.summary_json
             FROM match_timelines mt
             LEFT JOIN matches m
               ON m.platform_id = mt.platform_id AND m.game_id = mt.game_id
             WHERE mt.hub_synced_at IS NULL
             ORDER BY (m.hub_synced_at IS NOT NULL) DESC,
                      COALESCE(m.game_creation, 0) DESC,
                      mt.fetched_at DESC
             LIMIT ?1",
        )?;
        let rows = stmt.query_map(params![limit_i64], |row| {
            let platform_id: String = row.get(0)?;
            let game_id: i64 = row.get(1)?;
            let summary_json: String = row.get(2)?;
            Ok((platform_id, game_id, summary_json))
        })?;

        let mut out = Vec::new();
        for item in rows {
            let (platform_id, game_id, raw) = item?;
            let summary: TimelineSummary = serde_json::from_str(&raw)?;
            out.push((platform_id, game_id, summary));
        }
        Ok(out)
    }

    /// List up to `limit` unsynced timelines whose parent match has already been marked
    /// `hub_synced_at IS NOT NULL`, avoiding foreign-key failures during incremental Hub flush.
    pub fn list_ready_unsynced_timelines(
        &self,
        limit: usize,
    ) -> CoreResult<Vec<(String, i64, TimelineSummary)>> {
        if limit == 0 {
            return Ok(Vec::new());
        }
        let conn = self.lock()?;
        let limit_i64 = limit.min(i64::MAX as usize) as i64;
        let mut stmt = conn.prepare(
            "SELECT mt.platform_id, mt.game_id, mt.summary_json
             FROM match_timelines mt
             INNER JOIN matches m
               ON m.platform_id = mt.platform_id AND m.game_id = mt.game_id
             WHERE mt.hub_synced_at IS NULL
               AND m.hub_synced_at IS NOT NULL
             ORDER BY m.game_creation DESC, mt.fetched_at DESC
             LIMIT ?1",
        )?;
        let rows = stmt.query_map(params![limit_i64], |row| {
            let platform_id: String = row.get(0)?;
            let game_id: i64 = row.get(1)?;
            let summary_json: String = row.get(2)?;
            Ok((platform_id, game_id, summary_json))
        })?;

        let mut out = Vec::new();
        for item in rows {
            let (platform_id, game_id, raw) = item?;
            let summary: TimelineSummary = serde_json::from_str(&raw)?;
            out.push((platform_id, game_id, summary));
        }
        Ok(out)
    }

    /// Mark a single timeline `(platform_id, game_id)` as synced to Orianna Hub.
    pub fn mark_timeline_hub_synced(&self, platform_id: &str, game_id: i64) -> CoreResult<()> {
        let conn = self.lock()?;
        let now = now_unix_secs();
        conn.execute(
            "UPDATE match_timelines SET hub_synced_at = ?1 WHERE platform_id = ?2 AND game_id = ?3",
            params![now, platform_id, game_id],
        )?;
        Ok(())
    }

    /// Return `(unsynced_matches, unsynced_timelines)` counts pending Orianna Hub upload.
    pub fn count_unsynced_hub(&self) -> CoreResult<(u64, u64)> {
        let conn = self.lock()?;
        let unsynced_matches: i64 = conn.query_row(
            "SELECT COUNT(*) FROM matches WHERE hub_synced_at IS NULL",
            [],
            |r| r.get(0),
        )?;
        let unsynced_timelines: i64 = conn.query_row(
            "SELECT COUNT(*) FROM match_timelines WHERE hub_synced_at IS NULL",
            [],
            |r| r.get(0),
        )?;
        Ok((unsynced_matches.max(0) as u64, unsynced_timelines.max(0) as u64))
    }
}

fn row_to_match_record(row: &rusqlite::Row<'_>) -> rusqlite::Result<MatchRecord> {
    let teams_str: String = row.get(12)?;
    let teams: Vec<TeamRecord> = serde_json::from_str(&teams_str).unwrap_or_default();
    Ok(MatchRecord {
        platform_id: row.get(0)?,
        game_id: row.get(1)?,
        game_creation: row.get(2)?,
        game_duration: row.get(3)?,
        game_mode: row.get(4)?,
        game_type: row.get(5)?,
        game_version: row.get(6)?,
        queue_id: row.get(7)?,
        map_id: row.get(8)?,
        season_id: row.get(9)?,
        end_of_game_result: row.get(10)?,
        ingest_source: row.get(11)?,
        teams,
    })
}

fn all_participant_column_list() -> String {
    let mut cols: Vec<&str> = Vec::with_capacity(META_COLUMNS.len() + STAT_COLUMNS.len());
    cols.extend_from_slice(META_COLUMNS);
    for def in STAT_COLUMNS {
        cols.push(def.name);
    }
    cols.join(", ")
}

fn participant_to_sql_values(p: &ParticipantRecord) -> Vec<SqlValue> {
    let mut vals = Vec::with_capacity(META_COLUMNS.len() + STAT_COLUMNS.len());
    vals.push(SqlValue::Text(p.platform_id.clone()));
    vals.push(SqlValue::Integer(p.game_id));
    vals.push(SqlValue::Text(p.puuid.clone()));
    vals.push(SqlValue::Integer(p.participant_id));
    vals.push(SqlValue::Integer(p.team_id));
    vals.push(SqlValue::Text(p.riot_id_game_name.clone()));
    vals.push(SqlValue::Text(p.riot_id_tagline.clone()));
    vals.push(SqlValue::Text(p.summoner_name.clone()));
    vals.push(SqlValue::Integer(p.summoner_level));
    vals.push(SqlValue::Integer(p.profile_icon));
    vals.push(SqlValue::Integer(p.champion_id));
    vals.push(SqlValue::Text(p.champion_name.clone()));
    vals.push(SqlValue::Text(p.game_mode.clone()));
    vals.push(SqlValue::Integer(p.queue_id));
    vals.push(SqlValue::Integer(p.game_creation));
    vals.push(SqlValue::Integer(p.game_duration));
    vals.push(SqlValue::Integer(if p.win { 1 } else { 0 }));
    vals.push(SqlValue::Text(p.position.clone()));
    vals.push(SqlValue::Text(p.individual_position.clone()));
    vals.push(SqlValue::Integer(p.placement));
    vals.push(SqlValue::Integer(p.subteam_id));
    vals.push(SqlValue::Integer(p.subteam_placement));
    vals.push(SqlValue::Integer(p.item0));
    vals.push(SqlValue::Integer(p.item1));
    vals.push(SqlValue::Integer(p.item2));
    vals.push(SqlValue::Integer(p.item3));
    vals.push(SqlValue::Integer(p.item4));
    vals.push(SqlValue::Integer(p.item5));
    vals.push(SqlValue::Integer(p.item6));
    vals.push(SqlValue::Integer(p.spell1_id));
    vals.push(SqlValue::Integer(p.spell2_id));
    vals.push(SqlValue::Integer(p.perk_primary_style));
    vals.push(SqlValue::Integer(p.perk_sub_style));
    vals.push(SqlValue::Integer(p.perk0));
    vals.push(SqlValue::Integer(p.perk1));
    vals.push(SqlValue::Integer(p.perk2));
    vals.push(SqlValue::Integer(p.perk3));
    vals.push(SqlValue::Integer(p.perk4));
    vals.push(SqlValue::Integer(p.perk5));
    vals.push(SqlValue::Integer(p.player_augment_1));
    vals.push(SqlValue::Integer(p.player_augment_2));
    vals.push(SqlValue::Integer(p.player_augment_3));
    vals.push(SqlValue::Integer(p.player_augment_4));
    vals.push(SqlValue::Integer(p.player_augment_5));
    vals.push(SqlValue::Integer(p.player_augment_6));

    for def in STAT_COLUMNS {
        let raw = p.stats.get(def.name).copied().unwrap_or(0.0);
        let v = if raw.is_finite() { raw } else { 0.0 };
        match def.col_type {
            SqlColumnType::Integer | SqlColumnType::Boolean => {
                vals.push(SqlValue::Integer(v.round() as i64));
            }
            SqlColumnType::Real => {
                vals.push(SqlValue::Real(v));
            }
            SqlColumnType::Text => {
                vals.push(SqlValue::Text(v.to_string()));
            }
        }
    }

    vals
}

fn row_to_participant(row: &rusqlite::Row<'_>) -> rusqlite::Result<ParticipantRecord> {
    let mut stats = BTreeMap::new();
    let base_offset = META_COLUMNS.len();
    for (idx, def) in STAT_COLUMNS.iter().enumerate() {
        let col_idx = base_offset + idx;
        let val = match row.get_ref(col_idx)? {
            ValueRef::Integer(i) => i as f64,
            ValueRef::Real(f) => f,
            _ => 0.0,
        };
        stats.insert(def.name.to_string(), val);
    }

    Ok(ParticipantRecord {
        platform_id: row.get(0)?,
        game_id: row.get(1)?,
        puuid: row.get(2)?,
        participant_id: row.get(3)?,
        team_id: row.get(4)?,
        riot_id_game_name: row.get(5)?,
        riot_id_tagline: row.get(6)?,
        summoner_name: row.get(7)?,
        summoner_level: row.get(8)?,
        profile_icon: row.get(9)?,
        champion_id: row.get(10)?,
        champion_name: row.get(11)?,
        game_mode: row.get(12)?,
        queue_id: row.get(13)?,
        game_creation: row.get(14)?,
        game_duration: row.get(15)?,
        win: row.get::<_, i64>(16)? != 0,
        position: row.get(17)?,
        individual_position: row.get(18)?,
        placement: row.get(19)?,
        subteam_id: row.get(20)?,
        subteam_placement: row.get(21)?,
        item0: row.get(22)?,
        item1: row.get(23)?,
        item2: row.get(24)?,
        item3: row.get(25)?,
        item4: row.get(26)?,
        item5: row.get(27)?,
        item6: row.get(28)?,
        spell1_id: row.get(29)?,
        spell2_id: row.get(30)?,
        perk_primary_style: row.get(31)?,
        perk_sub_style: row.get(32)?,
        perk0: row.get(33)?,
        perk1: row.get(34)?,
        perk2: row.get(35)?,
        perk3: row.get(36)?,
        perk4: row.get(37)?,
        perk5: row.get(38)?,
        player_augment_1: row.get(39)?,
        player_augment_2: row.get(40)?,
        player_augment_3: row.get(41)?,
        player_augment_4: row.get(42)?,
        player_augment_5: row.get(43)?,
        player_augment_6: row.get(44)?,
        stats,
    })
}
