//! Control-plane SQLite WAL database (`hub.sqlite`) for Orianna Hub:
//! accounts, invite codes, HttpOnly sessions, Scoped PATs, bot tokens,
//! layered QQ/Riot bindings with per-group privacy, cloud plugins, read-only shares,
//! live presence, and debounced squad broadcast queue.

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashSet;
use std::path::Path;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};
use uuid::Uuid;

use crate::auth::{generate_token, hash_password, sha256_hex, verify_password};

pub fn now_unix() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HubUser {
    pub id: String,
    pub username: String,
    pub role: String,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PatSummary {
    pub id: String,
    pub name: String,
    pub token_prefix: String,
    pub scopes: Vec<String>,
    pub last_used_at: Option<i64>,
    pub created_at: i64,
    pub revoked_at: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerBinding {
    pub id: String,
    pub user_id: Option<String>,
    pub qq_openid: Option<String>,
    pub qq_group_id: Option<String>,
    pub puuid: String,
    pub platform_id: String,
    pub game_name: String,
    pub tag_line: String,
    pub profile_icon_id: i64,
    pub share_to_group: bool,
    pub claimed_via: String,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CloudPluginRecord {
    pub id: String,
    pub owner_user_id: String,
    pub plugin_id: String,
    pub name: String,
    pub description: String,
    pub config: Value,
    pub is_public: bool,
    pub share_token: Option<String>,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ShareRecord {
    pub token: String,
    pub kind: String,
    pub title: String,
    pub payload: Value,
    pub views: i64,
    pub expires_at: Option<i64>,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LivePresenceRecord {
    pub puuid: String,
    pub platform_id: String,
    pub game_name: String,
    pub champion_id: i64,
    pub champion_name: String,
    pub game_mode: String,
    pub queue_id: i64,
    pub kills: i64,
    pub deaths: i64,
    pub assists: i64,
    pub game_time_sec: i64,
    pub state: String,
    pub updated_at: i64,
    pub expires_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SquadBroadcastEvent {
    pub id: i64,
    pub group_id: String,
    pub platform_id: String,
    pub game_id: i64,
    pub member_openids: Vec<String>,
    pub first_seen_at: i64,
    pub ready_at: i64,
}

#[derive(Debug, Clone)]
pub struct AuthIdentity {
    pub user: HubUser,
    pub scopes: HashSet<String>,
}

#[derive(Debug, Clone)]
pub struct BotIdentity {
    pub id: String,
    pub name: String,
    pub allowed_groups: Vec<String>, // empty or ["*"] means all groups
}

impl BotIdentity {
    pub fn can_access_group(&self, group_id: &str) -> bool {
        if self.allowed_groups.is_empty() || self.allowed_groups.iter().any(|g| g == "*") {
            return true;
        }
        self.allowed_groups.iter().any(|g| g == group_id)
    }
}

pub struct HubDb {
    conn: Mutex<Connection>,
}

const HUB_SCHEMA_V1: &str = r#"
CREATE TABLE IF NOT EXISTS users (
    id TEXT PRIMARY KEY,
    username TEXT UNIQUE NOT NULL,
    password_hash TEXT NOT NULL,
    role TEXT NOT NULL DEFAULT 'user',
    created_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS invites (
    code_hash TEXT PRIMARY KEY,
    code_prefix TEXT NOT NULL,
    note TEXT NOT NULL DEFAULT '',
    max_uses INTEGER NOT NULL DEFAULT 1,
    used_count INTEGER NOT NULL DEFAULT 0,
    created_at INTEGER NOT NULL,
    expires_at INTEGER
);

CREATE TABLE IF NOT EXISTS sessions (
    token_hash TEXT PRIMARY KEY,
    user_id TEXT NOT NULL,
    expires_at INTEGER NOT NULL,
    created_at INTEGER NOT NULL,
    FOREIGN KEY (user_id) REFERENCES users(id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS pats (
    id TEXT PRIMARY KEY,
    token_hash TEXT UNIQUE NOT NULL,
    token_prefix TEXT NOT NULL,
    user_id TEXT NOT NULL,
    name TEXT NOT NULL,
    scopes_json TEXT NOT NULL,
    last_used_at INTEGER,
    created_at INTEGER NOT NULL,
    revoked_at INTEGER,
    FOREIGN KEY (user_id) REFERENCES users(id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS bot_tokens (
    id TEXT PRIMARY KEY,
    token_hash TEXT UNIQUE NOT NULL,
    name TEXT NOT NULL,
    allowed_groups_json TEXT NOT NULL DEFAULT '["*"]',
    created_at INTEGER NOT NULL,
    revoked_at INTEGER
);

CREATE TABLE IF NOT EXISTS player_bindings (
    id TEXT PRIMARY KEY,
    user_id TEXT,
    qq_openid TEXT,
    qq_group_id TEXT,
    puuid TEXT NOT NULL,
    platform_id TEXT NOT NULL DEFAULT '',
    game_name TEXT NOT NULL DEFAULT '',
    tag_line TEXT NOT NULL DEFAULT '',
    profile_icon_id INTEGER NOT NULL DEFAULT 0,
    share_to_group INTEGER NOT NULL DEFAULT 1,
    claimed_via TEXT NOT NULL DEFAULT 'web',
    updated_at INTEGER NOT NULL,
    created_at INTEGER NOT NULL,
    FOREIGN KEY (user_id) REFERENCES users(id) ON DELETE CASCADE
);
CREATE INDEX IF NOT EXISTS idx_pb_user ON player_bindings(user_id);
CREATE INDEX IF NOT EXISTS idx_pb_group_qq ON player_bindings(qq_group_id, qq_openid);
CREATE INDEX IF NOT EXISTS idx_pb_puuid ON player_bindings(puuid);

CREATE TABLE IF NOT EXISTS cloud_plugins (
    id TEXT PRIMARY KEY,
    owner_user_id TEXT NOT NULL,
    plugin_id TEXT NOT NULL,
    name TEXT NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    config_json TEXT NOT NULL,
    is_public INTEGER NOT NULL DEFAULT 0,
    share_token TEXT,
    updated_at INTEGER NOT NULL,
    created_at INTEGER NOT NULL,
    UNIQUE(owner_user_id, plugin_id),
    FOREIGN KEY (owner_user_id) REFERENCES users(id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS shares (
    token TEXT PRIMARY KEY,
    kind TEXT NOT NULL,
    title TEXT NOT NULL DEFAULT '',
    payload_json TEXT NOT NULL,
    created_by TEXT NOT NULL DEFAULT '',
    views INTEGER NOT NULL DEFAULT 0,
    expires_at INTEGER,
    created_at INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_shares_expires ON shares(expires_at);

CREATE TABLE IF NOT EXISTS live_presence (
    puuid TEXT PRIMARY KEY,
    platform_id TEXT NOT NULL DEFAULT '',
    game_name TEXT NOT NULL DEFAULT '',
    champion_id INTEGER NOT NULL DEFAULT 0,
    champion_name TEXT NOT NULL DEFAULT '',
    game_mode TEXT NOT NULL DEFAULT '',
    queue_id INTEGER NOT NULL DEFAULT 0,
    kills INTEGER NOT NULL DEFAULT 0,
    deaths INTEGER NOT NULL DEFAULT 0,
    assists INTEGER NOT NULL DEFAULT 0,
    game_time_sec INTEGER NOT NULL DEFAULT 0,
    state TEXT NOT NULL DEFAULT 'InProgress',
    updated_at INTEGER NOT NULL,
    expires_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS squad_broadcast_queue (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    group_id TEXT NOT NULL,
    platform_id TEXT NOT NULL,
    game_id INTEGER NOT NULL,
    member_openids_json TEXT NOT NULL,
    first_seen_at INTEGER NOT NULL,
    ready_at INTEGER NOT NULL,
    delivered_at INTEGER,
    UNIQUE(group_id, platform_id, game_id)
);
CREATE INDEX IF NOT EXISTS idx_sbq_pending ON squad_broadcast_queue(delivered_at, ready_at);
"#;

impl HubDb {
    pub fn open(path: impl AsRef<Path>) -> Result<Self, String> {
        let path_ref = path.as_ref();
        if let Some(parent) = path_ref.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
        }
        let conn = Connection::open(path_ref).map_err(|e| e.to_string())?;
        Self::init_conn(conn)
    }

    pub fn open_in_memory() -> Result<Self, String> {
        let conn = Connection::open_in_memory().map_err(|e| e.to_string())?;
        Self::init_conn(conn)
    }

    fn init_conn(conn: Connection) -> Result<Self, String> {
        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA synchronous = NORMAL;
             PRAGMA foreign_keys = ON;
             PRAGMA busy_timeout = 5000;",
        )
        .map_err(|e| e.to_string())?;

        let ver: i32 = conn
            .query_row("PRAGMA user_version;", [], |r| r.get(0))
            .map_err(|e| e.to_string())?;
        if ver < 1 {
            conn.execute_batch(HUB_SCHEMA_V1).map_err(|e| e.to_string())?;
            conn.pragma_update(None, "user_version", 1i32)
                .map_err(|e| e.to_string())?;
        }
        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    fn lock(&self) -> Result<std::sync::MutexGuard<'_, Connection>, String> {
        self.conn.lock().map_err(|e| e.to_string())
    }

    // =========================================================================
    // Accounts, Invites, Sessions, PATs, Bot Tokens
    // =========================================================================

    pub fn create_invite(
        &self,
        note: &str,
        max_uses: i64,
        ttl_hours: Option<i64>,
    ) -> Result<String, String> {
        let code = generate_token("ori_inv", 12);
        let code_hash = sha256_hex(&code);
        let prefix = code.chars().take(14).collect::<String>();
        let now = now_unix();
        let expires_at = ttl_hours.map(|h| now + h * 3600);

        let conn = self.lock()?;
        conn.execute(
            "INSERT INTO invites (code_hash, code_prefix, note, max_uses, used_count, created_at, expires_at)
             VALUES (?1, ?2, ?3, ?4, 0, ?5, ?6)",
            params![code_hash, prefix, note, max_uses.max(1), now, expires_at],
        )
        .map_err(|e| e.to_string())?;
        Ok(code)
    }

    pub fn count_users(&self) -> Result<u64, String> {
        let conn = self.lock()?;
        let c: i64 = conn
            .query_row("SELECT COUNT(*) FROM users", [], |r| r.get(0))
            .map_err(|e| e.to_string())?;
        Ok(c.max(0) as u64)
    }

    pub fn list_users(&self) -> Result<Vec<HubUser>, String> {
        let conn = self.lock()?;
        let mut stmt = conn
            .prepare("SELECT id, username, role, created_at FROM users ORDER BY created_at ASC")
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |r| {
                Ok(HubUser {
                    id: r.get(0)?,
                    username: r.get(1)?,
                    role: r.get(2)?,
                    created_at: r.get(3)?,
                })
            })
            .map_err(|e| e.to_string())?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(|e| e.to_string())?);
        }
        Ok(out)
    }

    pub fn create_user(&self, username: &str, password: &str, role: &str) -> Result<HubUser, String> {
        let clean = username.trim();
        if clean.len() < 2 || clean.len() > 32 || !clean.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '-') {
            return Err("用户名需为 2~32 位字母、数字、下划线或连字符".into());
        }
        let pw_hash = hash_password(password)?;
        let id = Uuid::new_v4().to_string();
        let now = now_unix();
        let conn = self.lock()?;
        conn.execute(
            "INSERT INTO users (id, username, password_hash, role, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![id, clean, pw_hash, role, now],
        )
        .map_err(|e| {
            if e.to_string().contains("UNIQUE") {
                "用户名已被占用".to_string()
            } else {
                e.to_string()
            }
        })?;
        Ok(HubUser {
            id,
            username: clean.to_string(),
            role: role.to_string(),
            created_at: now,
        })
    }

    pub fn register_with_optional_invite(
        &self,
        username: &str,
        password: &str,
        invite_code: Option<&str>,
        require_invite: bool,
        max_users: u64,
    ) -> Result<HubUser, String> {
        let current = self.count_users()?;
        if current >= max_users {
            return Err("当前实例用户数已达配额上限".into());
        }

        let clean = username.trim();
        if clean.len() < 2 || clean.len() > 32 || !clean.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '-') {
            return Err("用户名需为 2~32 位字母、数字、下划线或连字符".into());
        }
        let pw_hash = hash_password(password)?;
        let id = Uuid::new_v4().to_string();
        let now = now_unix();

        let mut conn = self.lock()?;
        let tx = conn.transaction().map_err(|e| e.to_string())?;

        if require_invite {
            let code = invite_code
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| "当前实例为邀请制，请提供有效邀请码".to_string())?;
            let code_hash = sha256_hex(code);
            let row: Option<(i64, i64, Option<i64>)> = tx
                .query_row(
                    "SELECT max_uses, used_count, expires_at FROM invites WHERE code_hash = ?1",
                    params![&code_hash],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
                )
                .optional()
                .map_err(|e| e.to_string())?;

            let Some((max_uses, used_count, expires_at)) = row else {
                return Err("邀请码无效".into());
            };
            if used_count >= max_uses {
                return Err("邀请码使用次数已耗尽".into());
            }
            if let Some(exp) = expires_at {
                if now > exp {
                    return Err("邀请码已过期".into());
                }
            }
            tx.execute(
                "UPDATE invites SET used_count = used_count + 1 WHERE code_hash = ?1",
                params![&code_hash],
            )
            .map_err(|e| e.to_string())?;
        }

        // First registered user becomes admin automatically if no admin exists.
        let role = if current == 0 { "admin" } else { "user" };
        tx.execute(
            "INSERT INTO users (id, username, password_hash, role, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![&id, clean, &pw_hash, role, now],
        )
        .map_err(|e| {
            if e.to_string().contains("UNIQUE") {
                "用户名已被占用".to_string()
            } else {
                e.to_string()
            }
        })?;

        tx.commit().map_err(|e| e.to_string())?;
        Ok(HubUser {
            id,
            username: clean.to_string(),
            role: role.to_string(),
            created_at: now,
        })
    }

    pub fn authenticate_password(&self, username: &str, password: &str) -> Result<HubUser, String> {
        let conn = self.lock()?;
        let row: Option<(String, String, String, String, i64)> = conn
            .query_row(
                "SELECT id, username, password_hash, role, created_at FROM users WHERE username = ?1",
                params![username.trim()],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
            )
            .optional()
            .map_err(|e| e.to_string())?;

        let Some((id, uname, stored_hash, role, created_at)) = row else {
            return Err("用户名或密码错误".into());
        };
        if !verify_password(password, &stored_hash) {
            return Err("用户名或密码错误".into());
        }
        Ok(HubUser {
            id,
            username: uname,
            role,
            created_at,
        })
    }

    pub fn reset_password(&self, username: &str, new_password: &str) -> Result<(), String> {
        let pw_hash = hash_password(new_password)?;
        let conn = self.lock()?;
        let affected = conn
            .execute(
                "UPDATE users SET password_hash = ?1 WHERE username = ?2",
                params![pw_hash, username.trim()],
            )
            .map_err(|e| e.to_string())?;
        if affected == 0 {
            return Err(format!("未找到用户 '{}'", username));
        }
        Ok(())
    }

    pub fn create_session(&self, user_id: &str, ttl_days: i64) -> Result<String, String> {
        let raw_token = generate_token("ori_sess", 32);
        let token_hash = sha256_hex(&raw_token);
        let now = now_unix();
        let expires_at = now + ttl_days.max(1) * 86400;
        let conn = self.lock()?;
        conn.execute(
            "INSERT INTO sessions (token_hash, user_id, expires_at, created_at) VALUES (?1, ?2, ?3, ?4)",
            params![token_hash, user_id, expires_at, now],
        )
        .map_err(|e| e.to_string())?;
        Ok(raw_token)
    }

    pub fn delete_session(&self, raw_token: &str) -> Result<(), String> {
        let conn = self.lock()?;
        conn.execute(
            "DELETE FROM sessions WHERE token_hash = ?1",
            params![sha256_hex(raw_token)],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn resolve_session(&self, raw_token: &str) -> Result<Option<AuthIdentity>, String> {
        let conn = self.lock()?;
        let now = now_unix();
        let row: Option<(String, String, String, i64, i64)> = conn
            .query_row(
                "SELECT u.id, u.username, u.role, u.created_at, s.expires_at
                 FROM sessions s JOIN users u ON u.id = s.user_id
                 WHERE s.token_hash = ?1",
                params![sha256_hex(raw_token)],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
            )
            .optional()
            .map_err(|e| e.to_string())?;

        let Some((id, username, role, created_at, expires_at)) = row else {
            return Ok(None);
        };
        if now > expires_at {
            return Ok(None);
        }
        let mut scopes = HashSet::new();
        for s in ["ingest:write", "plugins:sync", "stats:read", "account:manage"] {
            scopes.insert(s.to_string());
        }
        Ok(Some(AuthIdentity {
            user: HubUser {
                id,
                username,
                role,
                created_at,
            },
            scopes,
        }))
    }

    pub fn create_pat(
        &self,
        user_id: &str,
        name: &str,
        scopes: &[String],
    ) -> Result<(String, PatSummary), String> {
        let clean_name = name.trim();
        if clean_name.is_empty() {
            return Err("PAT 名称不能为空".into());
        }
        let allowed_scopes = ["ingest:write", "plugins:sync", "stats:read"];
        let valid_scopes: Vec<String> = scopes
            .iter()
            .filter(|s| allowed_scopes.contains(&s.as_str()))
            .cloned()
            .collect();
        let final_scopes = if valid_scopes.is_empty() {
            allowed_scopes.iter().map(|s| s.to_string()).collect()
        } else {
            valid_scopes
        };

        let raw_token = generate_token("ori_pat", 24);
        let token_hash = sha256_hex(&raw_token);
        let prefix = raw_token.chars().take(14).collect::<String>();
        let id = Uuid::new_v4().to_string();
        let now = now_unix();
        let scopes_json = serde_json::to_string(&final_scopes).map_err(|e| e.to_string())?;

        let conn = self.lock()?;
        conn.execute(
            "INSERT INTO pats (id, token_hash, token_prefix, user_id, name, scopes_json, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![id, token_hash, prefix, user_id, clean_name, scopes_json, now],
        )
        .map_err(|e| e.to_string())?;

        Ok((
            raw_token,
            PatSummary {
                id,
                name: clean_name.to_string(),
                token_prefix: prefix,
                scopes: final_scopes,
                last_used_at: None,
                created_at: now,
                revoked_at: None,
            },
        ))
    }

    pub fn list_pats(&self, user_id: &str) -> Result<Vec<PatSummary>, String> {
        let conn = self.lock()?;
        let mut stmt = conn
            .prepare(
                "SELECT id, name, token_prefix, scopes_json, last_used_at, created_at, revoked_at
                 FROM pats WHERE user_id = ?1 ORDER BY created_at DESC",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![user_id], |r| {
                let s_json: String = r.get(3)?;
                let scopes: Vec<String> = serde_json::from_str(&s_json).unwrap_or_default();
                Ok(PatSummary {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    token_prefix: r.get(2)?,
                    scopes,
                    last_used_at: r.get(4)?,
                    created_at: r.get(5)?,
                    revoked_at: r.get(6)?,
                })
            })
            .map_err(|e| e.to_string())?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| e.to_string())?);
        }
        Ok(out)
    }

    pub fn revoke_pat(&self, user_id: &str, pat_id: &str) -> Result<bool, String> {
        let conn = self.lock()?;
        let affected = conn
            .execute(
                "UPDATE pats SET revoked_at = ?1 WHERE id = ?2 AND user_id = ?3 AND revoked_at IS NULL",
                params![now_unix(), pat_id, user_id],
            )
            .map_err(|e| e.to_string())?;
        Ok(affected > 0)
    }

    pub fn resolve_pat(&self, raw_token: &str) -> Result<Option<AuthIdentity>, String> {
        let conn = self.lock()?;
        let token_hash = sha256_hex(raw_token);
        let row: Option<(String, String, String, String, i64, String)> = conn
            .query_row(
                "SELECT p.id, u.id, u.username, u.role, u.created_at, p.scopes_json
                 FROM pats p JOIN users u ON u.id = p.user_id
                 WHERE p.token_hash = ?1 AND p.revoked_at IS NULL",
                params![&token_hash],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)),
            )
            .optional()
            .map_err(|e| e.to_string())?;

        let Some((pat_id, uid, username, role, created_at, scopes_json)) = row else {
            return Ok(None);
        };
        let _ = conn.execute(
            "UPDATE pats SET last_used_at = ?1 WHERE id = ?2",
            params![now_unix(), pat_id],
        );
        let scopes: HashSet<String> = serde_json::from_str::<Vec<String>>(&scopes_json)
            .unwrap_or_default()
            .into_iter()
            .collect();
        Ok(Some(AuthIdentity {
            user: HubUser {
                id: uid,
                username,
                role,
                created_at,
            },
            scopes,
        }))
    }

    pub fn create_bot_token(
        &self,
        name: &str,
        allowed_groups: &[String],
    ) -> Result<String, String> {
        let raw_token = generate_token("ori_bot", 32);
        let id = Uuid::new_v4().to_string();
        let groups = if allowed_groups.is_empty() {
            vec!["*".to_string()]
        } else {
            allowed_groups.to_vec()
        };
        let groups_json = serde_json::to_string(&groups).map_err(|e| e.to_string())?;
        let conn = self.lock()?;
        conn.execute(
            "INSERT INTO bot_tokens (id, token_hash, name, allowed_groups_json, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![id, sha256_hex(&raw_token), name, groups_json, now_unix()],
        )
        .map_err(|e| e.to_string())?;
        Ok(raw_token)
    }

    pub fn resolve_bot_token(&self, raw_token: &str) -> Result<Option<BotIdentity>, String> {
        let conn = self.lock()?;
        let row: Option<(String, String, String)> = conn
            .query_row(
                "SELECT id, name, allowed_groups_json FROM bot_tokens
                 WHERE token_hash = ?1 AND revoked_at IS NULL",
                params![sha256_hex(raw_token)],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()
            .map_err(|e| e.to_string())?;

        let Some((id, name, groups_json)) = row else {
            return Ok(None);
        };
        let allowed_groups: Vec<String> = serde_json::from_str(&groups_json).unwrap_or_default();
        Ok(Some(BotIdentity {
            id,
            name,
            allowed_groups,
        }))
    }

    // =========================================================================
    // Layered QQ / Web Player Bindings & Per-Group Privacy
    // =========================================================================

    #[allow(clippy::too_many_arguments)]
    pub fn upsert_binding(
        &self,
        user_id: Option<&str>,
        qq_openid: Option<&str>,
        qq_group_id: Option<&str>,
        puuid: &str,
        platform_id: &str,
        game_name: &str,
        tag_line: &str,
        profile_icon_id: i64,
        share_to_group: bool,
        claimed_via: &str,
    ) -> Result<PlayerBinding, String> {
        let now = now_unix();
        let conn = self.lock()?;

        // Check existing binding by (qq_group_id, qq_openid) or (user_id, puuid)
        let existing_id: Option<String> = if let (Some(g), Some(q)) = (qq_group_id, qq_openid) {
            conn.query_row(
                "SELECT id FROM player_bindings WHERE qq_group_id = ?1 AND qq_openid = ?2",
                params![g, q],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| e.to_string())?
        } else if let Some(uid) = user_id {
            conn.query_row(
                "SELECT id FROM player_bindings WHERE user_id = ?1 AND puuid = ?2",
                params![uid, puuid],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| e.to_string())?
        } else {
            None
        };

        let id = existing_id.unwrap_or_else(|| Uuid::new_v4().to_string());
        conn.execute(
            "INSERT INTO player_bindings (
                id, user_id, qq_openid, qq_group_id, puuid, platform_id,
                game_name, tag_line, profile_icon_id, share_to_group, claimed_via,
                updated_at, created_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?12)
            ON CONFLICT(id) DO UPDATE SET
                user_id = COALESCE(excluded.user_id, player_bindings.user_id),
                qq_openid = COALESCE(excluded.qq_openid, player_bindings.qq_openid),
                qq_group_id = COALESCE(excluded.qq_group_id, player_bindings.qq_group_id),
                puuid = excluded.puuid,
                platform_id = CASE WHEN excluded.platform_id != '' THEN excluded.platform_id ELSE player_bindings.platform_id END,
                game_name = CASE WHEN excluded.game_name != '' THEN excluded.game_name ELSE player_bindings.game_name END,
                tag_line = CASE WHEN excluded.tag_line != '' THEN excluded.tag_line ELSE player_bindings.tag_line END,
                profile_icon_id = CASE WHEN excluded.profile_icon_id > 0 THEN excluded.profile_icon_id ELSE player_bindings.profile_icon_id END,
                share_to_group = excluded.share_to_group,
                claimed_via = excluded.claimed_via,
                updated_at = excluded.updated_at",
            params![
                &id,
                user_id,
                qq_openid,
                qq_group_id,
                puuid,
                platform_id,
                game_name,
                tag_line,
                profile_icon_id,
                if share_to_group { 1 } else { 0 },
                claimed_via,
                now,
            ],
        )
        .map_err(|e| e.to_string())?;

        Ok(PlayerBinding {
            id,
            user_id: user_id.map(String::from),
            qq_openid: qq_openid.map(String::from),
            qq_group_id: qq_group_id.map(String::from),
            puuid: puuid.to_string(),
            platform_id: platform_id.to_string(),
            game_name: game_name.to_string(),
            tag_line: tag_line.to_string(),
            profile_icon_id,
            share_to_group,
            claimed_via: claimed_via.to_string(),
            updated_at: now,
        })
    }

    pub fn set_qq_group_privacy(
        &self,
        group_id: &str,
        qq_openid: &str,
        share_to_group: bool,
        unbind: bool,
    ) -> Result<bool, String> {
        let conn = self.lock()?;
        let affected = if unbind {
            conn.execute(
                "DELETE FROM player_bindings WHERE qq_group_id = ?1 AND qq_openid = ?2",
                params![group_id, qq_openid],
            )
            .map_err(|e| e.to_string())?
        } else {
            conn.execute(
                "UPDATE player_bindings SET share_to_group = ?1, updated_at = ?2
                 WHERE qq_group_id = ?3 AND qq_openid = ?4",
                params![if share_to_group { 1 } else { 0 }, now_unix(), group_id, qq_openid],
            )
            .map_err(|e| e.to_string())?
        };
        Ok(affected > 0)
    }

    pub fn list_user_bindings(&self, user_id: &str) -> Result<Vec<PlayerBinding>, String> {
        let conn = self.lock()?;
        let mut stmt = conn
            .prepare(
                "SELECT id, user_id, qq_openid, qq_group_id, puuid, platform_id,
                        game_name, tag_line, profile_icon_id, share_to_group, claimed_via, updated_at
                 FROM player_bindings WHERE user_id = ?1 ORDER BY updated_at DESC",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![user_id], row_to_binding)
            .map_err(|e| e.to_string())?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| e.to_string())?);
        }
        Ok(out)
    }

    pub fn delete_user_binding(&self, user_id: &str, binding_id: &str) -> Result<bool, String> {
        let conn = self.lock()?;
        let affected = conn
            .execute(
                "DELETE FROM player_bindings WHERE id = ?1 AND user_id = ?2",
                params![binding_id, user_id],
            )
            .map_err(|e| e.to_string())?;
        Ok(affected > 0)
    }

    /// Return all bindings authorized to share data in `group_id`.
    pub fn list_group_authorized_bindings(&self, group_id: &str) -> Result<Vec<PlayerBinding>, String> {
        let conn = self.lock()?;
        let mut stmt = conn
            .prepare(
                "SELECT id, user_id, qq_openid, qq_group_id, puuid, platform_id,
                        game_name, tag_line, profile_icon_id, share_to_group, claimed_via, updated_at
                 FROM player_bindings
                 WHERE qq_group_id = ?1 AND share_to_group = 1
                 ORDER BY updated_at DESC",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![group_id], row_to_binding)
            .map_err(|e| e.to_string())?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| e.to_string())?);
        }
        Ok(out)
    }

    pub fn find_group_binding_by_qq(
        &self,
        group_id: &str,
        qq_openid: &str,
    ) -> Result<Option<PlayerBinding>, String> {
        let conn = self.lock()?;
        conn.query_row(
            "SELECT id, user_id, qq_openid, qq_group_id, puuid, platform_id,
                    game_name, tag_line, profile_icon_id, share_to_group, claimed_via, updated_at
             FROM player_bindings
             WHERE qq_group_id = ?1 AND qq_openid = ?2",
            params![group_id, qq_openid],
            row_to_binding,
        )
        .optional()
        .map_err(|e| e.to_string())
    }

    /// Detect if a freshly ingested 10-player match contains >= 2 bound & authorized members
    /// in any QQ group, and enqueue a debounced squad broadcast event.
    pub fn detect_and_enqueue_squad_events(
        &self,
        platform_id: &str,
        game_id: i64,
        participant_puuids: &[String],
        debounce_secs: i64,
    ) -> Result<usize, String> {
        if participant_puuids.len() < 2 {
            return Ok(0);
        }
        let conn = self.lock()?;
        let mut stmt = conn
            .prepare(
                "SELECT qq_group_id, qq_openid, puuid
                 FROM player_bindings
                 WHERE qq_group_id IS NOT NULL AND qq_openid IS NOT NULL AND share_to_group = 1",
            )
            .map_err(|e| e.to_string())?;

        let puuid_set: HashSet<&str> = participant_puuids.iter().map(String::as_str).collect();
        let mut by_group: std::collections::BTreeMap<String, Vec<String>> =
            std::collections::BTreeMap::new();

        let rows = stmt
            .query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                ))
            })
            .map_err(|e| e.to_string())?;

        for row in rows {
            let (gid, qid, puuid) = row.map_err(|e| e.to_string())?;
            if puuid_set.contains(puuid.as_str()) {
                let entry = by_group.entry(gid).or_default();
                if !entry.contains(&qid) {
                    entry.push(qid);
                }
            }
        }

        let now = now_unix();
        let ready_at = now + debounce_secs.max(0);
        let mut enqueued = 0usize;

        for (group_id, openids) in by_group {
            if openids.len() < 2 {
                continue;
            }
            let openids_json = serde_json::to_string(&openids).map_err(|e| e.to_string())?;
            conn.execute(
                "INSERT INTO squad_broadcast_queue (group_id, platform_id, game_id, member_openids_json, first_seen_at, ready_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                 ON CONFLICT(group_id, platform_id, game_id) DO UPDATE SET
                    member_openids_json = excluded.member_openids_json",
                params![group_id, platform_id, game_id, openids_json, now, ready_at],
            )
            .map_err(|e| e.to_string())?;
            enqueued += 1;
        }
        Ok(enqueued)
    }

    pub fn list_ready_squad_events(&self) -> Result<Vec<SquadBroadcastEvent>, String> {
        let conn = self.lock()?;
        let now = now_unix();
        let mut stmt = conn
            .prepare(
                "SELECT id, group_id, platform_id, game_id, member_openids_json, first_seen_at, ready_at
                 FROM squad_broadcast_queue
                 WHERE delivered_at IS NULL AND ready_at <= ?1
                 ORDER BY ready_at ASC LIMIT 20",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![now], |r| {
                let members_str: String = r.get(4)?;
                let member_openids: Vec<String> =
                    serde_json::from_str(&members_str).unwrap_or_default();
                Ok(SquadBroadcastEvent {
                    id: r.get(0)?,
                    group_id: r.get(1)?,
                    platform_id: r.get(2)?,
                    game_id: r.get(3)?,
                    member_openids,
                    first_seen_at: r.get(5)?,
                    ready_at: r.get(6)?,
                })
            })
            .map_err(|e| e.to_string())?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| e.to_string())?);
        }
        Ok(out)
    }

    pub fn ack_squad_event(&self, event_id: i64) -> Result<bool, String> {
        let conn = self.lock()?;
        let affected = conn
            .execute(
                "UPDATE squad_broadcast_queue SET delivered_at = ?1 WHERE id = ?2",
                params![now_unix(), event_id],
            )
            .map_err(|e| e.to_string())?;
        Ok(affected > 0)
    }

    // =========================================================================
    // Cloud Plugins & Read-Only Public Shares (`/s/*`)
    // =========================================================================

    pub fn upsert_cloud_plugin(
        &self,
        owner_user_id: &str,
        plugin_id: &str,
        name: &str,
        description: &str,
        config: &Value,
        is_public: bool,
    ) -> Result<CloudPluginRecord, String> {
        let now = now_unix();
        let id = Uuid::new_v4().to_string();
        let share_token = if is_public {
            Some(generate_token("plg", 12))
        } else {
            None
        };
        let cfg_str = serde_json::to_string(config).map_err(|e| e.to_string())?;

        let conn = self.lock()?;
        conn.execute(
            "INSERT INTO cloud_plugins (
                id, owner_user_id, plugin_id, name, description, config_json,
                is_public, share_token, updated_at, created_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?9)
            ON CONFLICT(owner_user_id, plugin_id) DO UPDATE SET
                name = excluded.name,
                description = excluded.description,
                config_json = excluded.config_json,
                is_public = excluded.is_public,
                share_token = COALESCE(cloud_plugins.share_token, excluded.share_token),
                updated_at = excluded.updated_at",
            params![
                id,
                owner_user_id,
                plugin_id,
                name,
                description,
                cfg_str,
                if is_public { 1 } else { 0 },
                share_token,
                now,
            ],
        )
        .map_err(|e| e.to_string())?;

        conn.query_row(
            "SELECT id, owner_user_id, plugin_id, name, description, config_json, is_public, share_token, updated_at
             FROM cloud_plugins WHERE owner_user_id = ?1 AND plugin_id = ?2",
            params![owner_user_id, plugin_id],
            row_to_cloud_plugin,
        )
        .map_err(|e| e.to_string())
    }

    pub fn list_cloud_plugins(&self, owner_user_id: &str) -> Result<Vec<CloudPluginRecord>, String> {
        let conn = self.lock()?;
        let mut stmt = conn
            .prepare(
                "SELECT id, owner_user_id, plugin_id, name, description, config_json, is_public, share_token, updated_at
                 FROM cloud_plugins WHERE owner_user_id = ?1 ORDER BY updated_at DESC",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![owner_user_id], row_to_cloud_plugin)
            .map_err(|e| e.to_string())?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| e.to_string())?);
        }
        Ok(out)
    }

    pub fn delete_cloud_plugin(&self, owner_user_id: &str, plugin_id: &str) -> Result<bool, String> {
        let conn = self.lock()?;
        let affected = conn
            .execute(
                "DELETE FROM cloud_plugins WHERE owner_user_id = ?1 AND plugin_id = ?2",
                params![owner_user_id, plugin_id],
            )
            .map_err(|e| e.to_string())?;
        Ok(affected > 0)
    }

    pub fn create_share(
        &self,
        kind: &str,
        title: &str,
        payload: &Value,
        created_by: &str,
        ttl_hours: Option<i64>,
    ) -> Result<ShareRecord, String> {
        let token = generate_token("", 16);
        let now = now_unix();
        let expires_at = ttl_hours.map(|h| now + h.max(1) * 3600);
        let payload_json = serde_json::to_string(payload).map_err(|e| e.to_string())?;

        let conn = self.lock()?;
        // Opportunistic expired share cleanup
        let _ = conn.execute(
            "DELETE FROM shares WHERE expires_at IS NOT NULL AND expires_at < ?1",
            params![now],
        );
        conn.execute(
            "INSERT INTO shares (token, kind, title, payload_json, created_by, views, expires_at, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, 0, ?6, ?7)",
            params![&token, kind, title, payload_json, created_by, expires_at, now],
        )
        .map_err(|e| e.to_string())?;

        Ok(ShareRecord {
            token,
            kind: kind.to_string(),
            title: title.to_string(),
            payload: payload.clone(),
            views: 0,
            expires_at,
            created_at: now,
        })
    }

    pub fn get_share(&self, token: &str) -> Result<Option<ShareRecord>, String> {
        let conn = self.lock()?;
        let now = now_unix();
        let row: Option<(String, String, String, String, i64, Option<i64>, i64)> = conn
            .query_row(
                "SELECT token, kind, title, payload_json, views, expires_at, created_at
                 FROM shares WHERE token = ?1",
                params![token],
                |r| {
                    Ok((
                        r.get(0)?,
                        r.get(1)?,
                        r.get(2)?,
                        r.get(3)?,
                        r.get(4)?,
                        r.get(5)?,
                        r.get(6)?,
                    ))
                },
            )
            .optional()
            .map_err(|e| e.to_string())?;

        let Some((tok, kind, title, payload_str, views, expires_at, created_at)) = row else {
            return Ok(None);
        };
        if let Some(exp) = expires_at {
            if now > exp {
                return Ok(None);
            }
        }
        let _ = conn.execute(
            "UPDATE shares SET views = views + 1 WHERE token = ?1",
            params![&tok],
        );
        let payload: Value = serde_json::from_str(&payload_str).unwrap_or(Value::Null);
        Ok(Some(ShareRecord {
            token: tok,
            kind,
            title,
            payload,
            views: views + 1,
            expires_at,
            created_at,
        }))
    }

    // =========================================================================
    // Live Game Presence (from Desktop Live Client API :2999 / Gameflow)
    // =========================================================================

    pub fn upsert_live_presence(&self, rec: &LivePresenceRecord) -> Result<(), String> {
        let conn = self.lock()?;
        conn.execute(
            "INSERT INTO live_presence (
                puuid, platform_id, game_name, champion_id, champion_name, game_mode,
                queue_id, kills, deaths, assists, game_time_sec, state, updated_at, expires_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)
            ON CONFLICT(puuid) DO UPDATE SET
                platform_id = excluded.platform_id,
                game_name = excluded.game_name,
                champion_id = excluded.champion_id,
                champion_name = excluded.champion_name,
                game_mode = excluded.game_mode,
                queue_id = excluded.queue_id,
                kills = excluded.kills,
                deaths = excluded.deaths,
                assists = excluded.assists,
                game_time_sec = excluded.game_time_sec,
                state = excluded.state,
                updated_at = excluded.updated_at,
                expires_at = excluded.expires_at",
            params![
                rec.puuid,
                rec.platform_id,
                rec.game_name,
                rec.champion_id,
                rec.champion_name,
                rec.game_mode,
                rec.queue_id,
                rec.kills,
                rec.deaths,
                rec.assists,
                rec.game_time_sec,
                rec.state,
                rec.updated_at,
                rec.expires_at,
            ],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn list_active_live_presence(&self, puuids: &[String]) -> Result<Vec<LivePresenceRecord>, String> {
        if puuids.is_empty() {
            return Ok(Vec::new());
        }
        let conn = self.lock()?;
        let now = now_unix();
        let puuid_set: HashSet<&str> = puuids.iter().map(String::as_str).collect();
        let mut stmt = conn
            .prepare(
                "SELECT puuid, platform_id, game_name, champion_id, champion_name, game_mode,
                        queue_id, kills, deaths, assists, game_time_sec, state, updated_at, expires_at
                 FROM live_presence WHERE expires_at > ?1 ORDER BY updated_at DESC",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![now], |r| {
                Ok(LivePresenceRecord {
                    puuid: r.get(0)?,
                    platform_id: r.get(1)?,
                    game_name: r.get(2)?,
                    champion_id: r.get(3)?,
                    champion_name: r.get(4)?,
                    game_mode: r.get(5)?,
                    queue_id: r.get(6)?,
                    kills: r.get(7)?,
                    deaths: r.get(8)?,
                    assists: r.get(9)?,
                    game_time_sec: r.get(10)?,
                    state: r.get(11)?,
                    updated_at: r.get(12)?,
                    expires_at: r.get(13)?,
                })
            })
            .map_err(|e| e.to_string())?;
        let mut out = Vec::new();
        for r in rows {
            let rec = r.map_err(|e| e.to_string())?;
            if puuid_set.contains(rec.puuid.as_str()) {
                out.push(rec);
            }
        }
        Ok(out)
    }
}

fn row_to_binding(r: &rusqlite::Row<'_>) -> rusqlite::Result<PlayerBinding> {
    Ok(PlayerBinding {
        id: r.get(0)?,
        user_id: r.get(1)?,
        qq_openid: r.get(2)?,
        qq_group_id: r.get(3)?,
        puuid: r.get(4)?,
        platform_id: r.get(5)?,
        game_name: r.get(6)?,
        tag_line: r.get(7)?,
        profile_icon_id: r.get(8)?,
        share_to_group: r.get::<_, i64>(9)? != 0,
        claimed_via: r.get(10)?,
        updated_at: r.get(11)?,
    })
}

fn row_to_cloud_plugin(r: &rusqlite::Row<'_>) -> rusqlite::Result<CloudPluginRecord> {
    let cfg_str: String = r.get(5)?;
    let config: Value = serde_json::from_str(&cfg_str).unwrap_or(Value::Null);
    Ok(CloudPluginRecord {
        id: r.get(0)?,
        owner_user_id: r.get(1)?,
        plugin_id: r.get(2)?,
        name: r.get(3)?,
        description: r.get(4)?,
        config,
        is_public: r.get::<_, i64>(6)? != 0,
        share_token: r.get(7)?,
        updated_at: r.get(8)?,
    })
}
