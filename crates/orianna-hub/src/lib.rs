pub mod auth;
pub mod config;
pub mod hub_db;
pub mod routes;

#[cfg(test)]
mod tests {
    use super::config::{HubConfig, RegistrationMode};
    use super::hub_db::HubDb;
    use super::routes::{build_router, AppState};
    use axum::body::Body;
    use axum::http::{header, Request, StatusCode};
    use http_body_util::BodyExt;
    use orianna_core::OriannaDb;
    use serde_json::{json, Value};
    use std::path::PathBuf;
    use std::sync::Arc;
    use tower::ServiceExt;

    fn test_state() -> AppState {
        let cfg = HubConfig {
            host: "127.0.0.1".into(),
            port: 3850,
            data_dir: PathBuf::from("./nonexistent-test-dir"),
            web_dir: PathBuf::from("./nonexistent-web-dir"),
            registration_mode: RegistrationMode::Invite,
            public_base_url: "https://orianna.mchaut.top".into(),
            cookie_secure: true,
            trust_proxy: true,
            max_users: 100,
            squad_debounce_secs: 0,
        };
        AppState {
            config: Arc::new(cfg),
            matches_db: Arc::new(OriannaDb::open_in_memory().unwrap()),
            hub_db: Arc::new(HubDb::open_in_memory().unwrap()),
        }
    }

    async fn json_body(resp: axum::response::Response) -> Value {
        let bytes = resp.into_body().collect().await.unwrap().to_bytes();
        serde_json::from_slice(&bytes).unwrap()
    }

    #[tokio::test]
    async fn full_e2e_invite_pat_ingest_squad_broadcast_and_bot_privacy() {
        let state = test_state();
        let invite_code = state.hub_db.create_invite("test", 2, None).unwrap();
        let bot_token = state
            .hub_db
            .create_bot_token("xiaole", &["605841091".into()])
            .unwrap();
        let app = build_router(state.clone());

        // 1. Register without invite must fail
        let resp = app
            .clone()
            .oneshot(
                Request::post("/api/v1/auth/register")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(
                        json!({"username": "alice", "password": "password123"}).to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::BAD_REQUEST);

        // 2. Register with invite succeeds and returns session cookie
        let resp = app
            .clone()
            .oneshot(
                Request::post("/api/v1/auth/register")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(
                        json!({"username": "alice", "password": "password123", "inviteCode": invite_code}).to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::CREATED);
        let set_cookie = resp
            .headers()
            .get(header::SET_COOKIE)
            .unwrap()
            .to_str()
            .unwrap()
            .to_string();
        let cookie_pair = set_cookie.split(';').next().unwrap().to_string();

        // 3. Create Scoped PAT using session cookie
        let resp = app
            .clone()
            .oneshot(
                Request::post("/api/v1/me/pats")
                    .header(header::COOKIE, &cookie_pair)
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(
                        json!({"name": "desktop", "scopes": ["ingest:write", "stats:read"]})
                            .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        let pat_body = json_body(resp).await;
        let pat = pat_body["token"].as_str().unwrap().to_string();

        // 4. Bind two QQ members in group 605841091
        let now_ms = crate::hub_db::now_unix() * 1000;
        for (qq, name, puuid) in [
            ("QQ_ALICE", "Alice", "puuid-alice"),
            ("QQ_BOB", "Bob", "puuid-bob"),
        ] {
            let resp = app
                .clone()
                .oneshot(
                    Request::post("/api/v1/bot/bind")
                        .header("x-bot-token", &bot_token)
                        .header(header::CONTENT_TYPE, "application/json")
                        .body(Body::from(
                            json!({
                                "groupId": "605841091",
                                "qqOpenid": qq,
                                "gameName": name,
                                "tagLine": "CN1",
                                "puuid": puuid,
                                "platformId": "TENCENT_HN1"
                            })
                            .to_string(),
                        ))
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(resp.status(), StatusCode::OK);
        }

        // 5. Desktop ingests a 10-player match with Alice, Bob, and Stranger via PAT
        let sgp_game = json!({
            "json": {
                "gameId": 888001,
                "platformId": "HN1",
                "gameCreation": now_ms - 60_000,
                "gameDuration": 1800,
                "gameMode": "CLASSIC",
                "gameVersion": "26.24.1",
                "queueId": 440,
                "teams": [],
                "participants": [
                    { "participantId": 1, "teamId": 100, "puuid": "puuid-alice", "riotIdGameName": "Alice", "riotIdTagline": "CN1", "championId": 61, "championName": "Orianna", "win": true, "kills": 10, "deaths": 2, "assists": 12, "goldEarned": 14000, "totalDamageDealtToChampions": 32000 },
                    { "participantId": 2, "teamId": 100, "puuid": "puuid-bob", "riotIdGameName": "Bob", "riotIdTagline": "CN1", "championId": 157, "championName": "Yasuo", "win": true, "kills": 4, "deaths": 9, "assists": 8, "goldEarned": 11000, "totalDamageDealtToChampions": 18000 },
                    { "participantId": 6, "teamId": 200, "puuid": "puuid-stranger", "riotIdGameName": "SecretStranger", "riotIdTagline": "999", "championId": 238, "championName": "Zed", "win": false, "kills": 5, "deaths": 7, "assists": 2, "goldEarned": 10500, "totalDamageDealtToChampions": 16000 }
                ]
            }
        });

        let resp = app
            .clone()
            .oneshot(
                Request::post("/api/v1/ingest/sgp")
                    .header(header::AUTHORIZATION, format!("Bearer {}", pat))
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(
                        json!({"platformHint": "TENCENT_HN1", "games": [sgp_game]}).to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        let ing = json_body(resp).await;
        assert_eq!(ing["stats"]["matchesInserted"], 1);
        assert_eq!(ing["squadEventsQueued"], 1);

        // 6. Bot polls pending squad events -> sees the 2-member squad game
        let resp = app
            .clone()
            .oneshot(
                Request::get("/api/v1/bot/events/pending")
                    .header("x-bot-token", &bot_token)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        let evs = json_body(resp).await;
        assert_eq!(evs["events"].as_array().unwrap().len(), 1);

        // 7. Bot queries match detail -> verifies stranger name is masked & share link created
        let resp = app
            .clone()
            .oneshot(
                Request::get("/api/v1/bot/group/605841091/match/TENCENT_HN1/888001")
                    .header("x-bot-token", &bot_token)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        let det = json_body(resp).await;
        let parts = det["detail"]["participants"].as_array().unwrap();
        let stranger = parts.iter().find(|p| p["puuid"] == "puuid-stranger").unwrap();
        assert_ne!(stranger["riot_id_game_name"], "SecretStranger");
        let share_url = det["shareUrl"].as_str().unwrap();
        let share_tok = share_url.rsplit('/').next().unwrap();

        // 8. Public share endpoint returns noindex header & data without auth
        let resp = app
            .clone()
            .oneshot(
                Request::get(format!("/api/v1/shares/{}", share_tok))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        assert_eq!(
            resp.headers().get("x-robots-tag").unwrap().to_str().unwrap(),
            "noindex, nofollow"
        );

        // 9. Bot craft-plugin validates + dry-runs an AI plugin safely and blocks SQLi
        let bad_plugin = json!({
            "qqOpenid": "QQ_ALICE",
            "config": {
                "manifest": { "id": "evil", "name": "Evil" },
                "layout": { "grid": "col-span-1", "mount": ["dashboard"] },
                "dataQuery": {
                    "metrics": [{ "field": "kills; DROP TABLE matches", "alias": "x" }]
                },
                "visualization": { "type": "stat-card", "series": [] }
            }
        });
        let resp = app
            .clone()
            .oneshot(
                Request::post("/api/v1/bot/group/605841091/craft-plugin")
                    .header("x-bot-token", &bot_token)
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(bad_plugin.to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        let craft_res = json_body(resp).await;
        assert_eq!(craft_res["valid"], false);
    }

    #[tokio::test]
    async fn bot_schema_multiplayer_craft_plugin_and_group_query_e2e() {
        let state = test_state();
        let bot_token = state
            .hub_db
            .create_bot_token("xiaole", &["group-A".into()])
            .unwrap();
        let app = build_router(state.clone());

        // 1. Bind 3 members in group-A: Alice (shared), Bob (shared), Charlie (share_to_group = false)
        let now_ms = crate::hub_db::now_unix() * 1000;
        for (qq, name, puuid, shared) in [
            ("QQ_A", "Alice", "puuid-a", true),
            ("QQ_B", "Bob", "puuid-b", true),
            ("QQ_C", "Charlie", "puuid-c", false),
        ] {
            let resp = app
                .clone()
                .oneshot(
                    Request::post("/api/v1/bot/bind")
                        .header("x-bot-token", &bot_token)
                        .header(header::CONTENT_TYPE, "application/json")
                        .body(Body::from(
                            json!({
                                "groupId": "group-A",
                                "qqOpenid": qq,
                                "gameName": name,
                                "tagLine": "CN1",
                                "puuid": puuid,
                                "platformId": "TENCENT_HN1",
                                "shareToGroup": shared
                            })
                            .to_string(),
                        ))
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(resp.status(), StatusCode::OK);
        }

        // Seed 3 matches (2 in queue 440, 1 in queue 450) directly in matches_db
        let make_game = |game_id: i64, queue_id: i64, offset_ms: i64, a_kills: i64, b_kills: i64| {
            orianna_core::parse_sgp_game_summary(
                &json!({
                    "json": {
                        "gameId": game_id,
                        "platformId": "HN1",
                        "gameCreation": now_ms - offset_ms,
                        "gameDuration": 1800,
                        "gameMode": if queue_id == 450 { "ARAM" } else { "CLASSIC" },
                        "queueId": queue_id,
                        "teams": [],
                        "participants": [
                            {
                                "participantId": 1, "teamId": 100, "puuid": "puuid-a",
                                "riotIdGameName": "Alice", "riotIdTagline": "CN1",
                                "championId": 157, "championName": "Yasuo", "teamPosition": "MIDDLE",
                                "win": true, "kills": a_kills, "deaths": 2, "assists": 6,
                                "totalDamageDealtToChampions": 26000, "visionScore": 28, "spell3Casts": 140
                            },
                            {
                                "participantId": 2, "teamId": 100, "puuid": "puuid-b",
                                "riotIdGameName": "Bob", "riotIdTagline": "CN1",
                                "championId": 61, "championName": "Orianna", "teamPosition": "UTILITY",
                                "win": true, "kills": b_kills, "deaths": 3, "assists": 15,
                                "totalDamageDealtToChampions": 18000, "visionScore": 55, "spell3Casts": 60
                            },
                            {
                                "participantId": 3, "teamId": 100, "puuid": "puuid-c",
                                "riotIdGameName": "Charlie", "riotIdTagline": "CN1",
                                "championId": 238, "championName": "Zed", "teamPosition": "TOP",
                                "win": true, "kills": 20, "deaths": 1, "assists": 5,
                                "totalDamageDealtToChampions": 45000, "visionScore": 12, "spell3Casts": 90
                            }
                        ]
                    }
                }),
                "TENCENT_HN1",
            )
            .unwrap()
        };
        state
            .matches_db
            .upsert_matches(&[
                make_game(91001, 440, 180_000, 10, 4),
                make_game(91002, 440, 120_000, 14, 6),
                make_game(91003, 450, 60_000, 2, 1),
            ])
            .unwrap();

        // 2. GET /api/v1/bot/schema requires bot auth
        let unauth = app
            .clone()
            .oneshot(Request::get("/api/v1/bot/schema").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(unauth.status(), StatusCode::UNAUTHORIZED);

        // Default summary + Chinese & English search + all=true
        let resp = app
            .clone()
            .oneshot(
                Request::get("/api/v1/bot/schema?q=%E7%9C%BC")
                    .header("x-bot-token", &bot_token)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        let schema_eye = json_body(resp).await;
        assert_eq!(schema_eye["totalStatColumns"], 215);
        assert!(schema_eye["statColumns"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v["field"] == "wards_placed"));

        let resp = app
            .clone()
            .oneshot(
                Request::get("/api/v1/bot/schema?all=true")
                    .header("x-bot-token", &bot_token)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        assert_eq!(json_body(resp).await["statColumns"].as_array().unwrap().len(), 215);

        // 3. Upgraded POST /api/v1/bot/group/group-A/craft-plugin:
        //    multi-player + globalFilters + privacy isolation (QQ_C unshared, QQ_UNKNOWN unbound -> skippedCount == 2)
        let craft_req = json!({
            "qqOpenids": ["QQ_A", "QQ_B", "QQ_C", "QQ_UNKNOWN"],
            "globalFilters": { "queueId": [440] },
            "config": {
                "manifest": { "id": "squad_kills_bar", "name": "灵活排位场均击杀对比", "version": "1.0.0" },
                "layout": { "grid": "col-span-2", "mount": ["compare"] },
                "dataQuery": {
                    "entity": "match_games",
                    "filters": { "limit": 20 },
                    "metrics": [
                        { "field": "kills", "aggregate": "avg", "alias": "avg_kills" },
                        { "field": "game_id", "aggregate": "count", "alias": "games" }
                    ]
                },
                "visualization": {
                    "type": "bar",
                    "compareMode": "aggregate",
                    "series": [{ "field": "avg_kills", "name": "场均击杀" }]
                }
            }
        });
        let resp = app
            .clone()
            .oneshot(
                Request::post("/api/v1/bot/group/group-A/craft-plugin")
                    .header("x-bot-token", &bot_token)
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(craft_req.to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        let craft = json_body(resp).await;
        assert_eq!(craft["valid"], true);
        assert_eq!(craft["skippedCount"], 2);
        assert_eq!(craft["resolvedPlayers"].as_array().unwrap().len(), 2);
        let ds = craft["previewDatasets"].as_array().unwrap();
        assert_eq!(ds.len(), 2);
        // Only the 2 queue=440 games should be averaged: Alice = (10+14)/2 = 12, Bob = (4+6)/2 = 5
        assert_eq!(ds[0]["rows"][0]["games"], 2);
        assert_eq!(ds[0]["rows"][0]["avg_kills"], 12.0);
        assert_eq!(ds[1]["rows"][0]["games"], 2);
        assert_eq!(ds[1]["rows"][0]["avg_kills"], 5.0);
        // Verify share payload includes globalFilters & datasets
        let tok = craft["shareUrl"].as_str().unwrap().rsplit('/').next().unwrap();
        let share_resp = app
            .clone()
            .oneshot(Request::get(format!("/api/v1/shares/{}", tok)).body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(share_resp.status(), StatusCode::OK);
        let share_json = json_body(share_resp).await;
        assert_eq!(share_json["payload"]["globalFilters"]["queueId"][0], 440);
        assert_eq!(share_json["payload"]["datasets"].as_array().unwrap().len(), 2);

        // 4. POST /api/v1/bot/group/group-A/query with allMembers=true & maxRowsPerPlayer=1
        let query_req = json!({
            "allMembers": true,
            "maxRowsPerPlayer": 1,
            "globalFilters": { "queueId": [440] },
            "query": {
                "entity": "match_games",
                "filters": { "limit": 20 },
                "metrics": [
                    { "field": "game_id", "alias": "game_id" },
                    { "field": "kills", "alias": "kills" },
                    { "field": "vision_score", "alias": "vision" }
                ],
                "sortBy": { "field": "game_creation", "direction": "DESC" }
            }
        });
        let resp = app
            .clone()
            .oneshot(
                Request::post("/api/v1/bot/group/group-A/query")
                    .header("x-bot-token", &bot_token)
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(query_req.to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        let qres = json_body(resp).await;
        assert_eq!(qres["status"], "available");
        // Only Alice and Bob are authorized (Charlie has share_to_group = false)
        assert_eq!(qres["resolvedPlayers"].as_array().unwrap().len(), 2);
        for item in qres["datasets"].as_array().unwrap() {
            assert_eq!(item["rows"].as_array().unwrap().len(), 1);
            assert_ne!(item["player"]["puuid"], "puuid-c");
        }

        // 5. Empty authorized targets returns status="empty" (never leaks Charlie's data)
        let empty_req = json!({
            "qqOpenids": ["QQ_C"],
            "query": {
                "entity": "match_games",
                "metrics": [{ "field": "kills", "alias": "kills" }]
            }
        });
        let resp = app
            .clone()
            .oneshot(
                Request::post("/api/v1/bot/group/group-A/query")
                    .header("x-bot-token", &bot_token)
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(empty_req.to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        let eres = json_body(resp).await;
        assert_eq!(eres["status"], "empty");
        assert_eq!(eres["skippedCount"], 1);
        assert!(eres["datasets"].as_array().unwrap().is_empty());

        // 6. SQLi attempt on /bot/group/{id}/query is rejected with 400 Bad Request
        let sqli_req = json!({
            "allMembers": true,
            "query": {
                "entity": "match_games",
                "metrics": [{ "expression": "(SELECT sql FROM sqlite_master)", "alias": "leak" }]
            }
        });
        let resp = app
            .clone()
            .oneshot(
                Request::post("/api/v1/bot/group/group-A/query")
                    .header("x-bot-token", &bot_token)
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(sqli_req.to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::BAD_REQUEST);

        // 7. Cross-group token scope enforcement returns 403 Forbidden
        let resp = app
            .clone()
            .oneshot(
                Request::post("/api/v1/bot/group/group-OTHER/query")
                    .header("x-bot-token", &bot_token)
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(query_req.to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::FORBIDDEN);
    }

    #[tokio::test]
    async fn bot_timeline_slices_portal_analysis_and_privacy_masking_e2e() {
        let state = test_state();
        let invite_code = state.hub_db.create_invite("tl-test", 2, None).unwrap();
        let bot_token = state
            .hub_db
            .create_bot_token("xiaole", &["group-TL".into()])
            .unwrap();
        let app = build_router(state.clone());

        // Register user & create PAT for portal/ingest tests
        let reg = app
            .clone()
            .oneshot(
                Request::post("/api/v1/auth/register")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(
                        json!({"username": "tluser", "password": "password123", "inviteCode": invite_code}).to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(reg.status(), StatusCode::CREATED);
        let cookie_pair = reg
            .headers()
            .get(header::SET_COOKIE)
            .unwrap()
            .to_str()
            .unwrap()
            .split(';')
            .next()
            .unwrap()
            .to_string();
        let pat_resp = app
            .clone()
            .oneshot(
                Request::post("/api/v1/me/pats")
                    .header(header::COOKIE, &cookie_pair)
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(
                        json!({"name": "tl-pat", "scopes": ["ingest:write", "stats:read"]}).to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        let pat = json_body(pat_resp).await["token"].as_str().unwrap().to_string();

        // Bind Alice (shared) & Charlie (unshared) in group-TL
        for (qq, name, puuid, shared) in [
            ("QQ_ALICE", "Alice", "puuid-alice", true),
            ("QQ_CHARLIE", "Charlie", "puuid-charlie", false),
        ] {
            let r = app
                .clone()
                .oneshot(
                    Request::post("/api/v1/bot/bind")
                        .header("x-bot-token", &bot_token)
                        .header(header::CONTENT_TYPE, "application/json")
                        .body(Body::from(
                            json!({
                                "groupId": "group-TL",
                                "qqOpenid": qq,
                                "gameName": name,
                                "tagLine": "CN1",
                                "puuid": puuid,
                                "platformId": "TENCENT_HN1",
                                "shareToGroup": shared
                            })
                            .to_string(),
                        ))
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(r.status(), StatusCode::OK);
        }

        // Seed 2 matches: 95001 (will have timeline) and 95002 (no timeline)
        let now_ms = crate::hub_db::now_unix() * 1000;
        for (gid, offset) in [(95001i64, 120_000i64), (95002i64, 60_000i64)] {
            let game = orianna_core::parse_sgp_game_summary(
                &json!({
                    "json": {
                        "gameId": gid,
                        "platformId": "HN1",
                        "gameCreation": now_ms - offset,
                        "gameDuration": 1200,
                        "gameMode": "CLASSIC",
                        "queueId": 420,
                        "mapId": 11,
                        "teams": [],
                        "participants": [
                            { "participantId": 1, "teamId": 100, "puuid": "puuid-alice", "riotIdGameName": "Alice", "riotIdTagline": "CN1", "championId": 157, "championName": "Yasuo", "teamPosition": "TOP", "win": true, "kills": 8, "deaths": 1, "assists": 5, "goldEarned": 12000, "totalDamageDealtToChampions": 24000, "visionScore": 24 },
                            { "participantId": 2, "teamId": 100, "puuid": "puuid-charlie", "riotIdGameName": "Charlie", "riotIdTagline": "CN1", "championId": 64, "championName": "LeeSin", "teamPosition": "JUNGLE", "win": true, "kills": 5, "deaths": 2, "assists": 9, "goldEarned": 10500, "totalDamageDealtToChampions": 16000, "visionScore": 30 },
                            { "participantId": 3, "teamId": 100, "puuid": "puuid-s3", "riotIdGameName": "SecretMid", "riotIdTagline": "99", "championId": 61, "championName": "Orianna", "teamPosition": "MIDDLE", "win": true, "kills": 4, "deaths": 2, "assists": 8 },
                            { "participantId": 4, "teamId": 100, "puuid": "puuid-s4", "riotIdGameName": "SecretBot", "riotIdTagline": "99", "championId": 222, "championName": "Jinx", "teamPosition": "BOTTOM", "win": true, "kills": 6, "deaths": 2, "assists": 6 },
                            { "participantId": 5, "teamId": 100, "puuid": "puuid-s5", "riotIdGameName": "SecretSup", "riotIdTagline": "99", "championId": 412, "championName": "Thresh", "teamPosition": "UTILITY", "win": true, "kills": 1, "deaths": 3, "assists": 16 },
                            { "participantId": 6, "teamId": 200, "puuid": "puuid-stranger", "riotIdGameName": "SecretEnemyTop", "riotIdTagline": "999", "championId": 238, "championName": "Zed", "teamPosition": "TOP", "win": false, "kills": 2, "deaths": 7, "assists": 1, "goldEarned": 8200, "totalDamageDealtToChampions": 12000, "visionScore": 14 }
                        ]
                    }
                }),
                "TENCENT_HN1",
            )
            .unwrap();
            state.matches_db.upsert_matches(&[game]).unwrap();
        }

        // Ingest rich v2 timeline for 95001 via HTTP PAT endpoint
        let raw_tl = json!({
            "json": {
                "frameInterval": 60000,
                "participants": [
                    { "participantId": 1, "puuid": "puuid-alice" },
                    { "participantId": 2, "puuid": "puuid-charlie" },
                    { "participantId": 6, "puuid": "puuid-stranger" }
                ],
                "frames": [
                    { "timestamp": 0, "participantFrames": { "1": { "participantId": 1, "totalGold": 500, "currentGold": 500, "xp": 0, "level": 1, "minionsKilled": 0, "jungleMinionsKilled": 0 }, "6": { "participantId": 6, "totalGold": 500, "currentGold": 500, "xp": 0, "level": 1, "minionsKilled": 0, "jungleMinionsKilled": 0 } }, "events": [] },
                    { "timestamp": 300000, "participantFrames": { "1": { "participantId": 1, "totalGold": 2300, "currentGold": 600, "xp": 2100, "level": 5, "minionsKilled": 38, "jungleMinionsKilled": 0 }, "6": { "participantId": 6, "totalGold": 1700, "currentGold": 1450, "xp": 1700, "level": 4, "minionsKilled": 28, "jungleMinionsKilled": 0 } }, "events": [
                        { "type": "CHAMPION_KILL", "timestamp": 240000, "killerId": 1, "victimId": 6, "assistingParticipantIds": [], "bounty": 300, "position": { "x": 1800, "y": 12200 }, "victimDamageReceived": [{ "basic": false, "physicalDamage": 620, "magicDamage": 0, "trueDamage": 0, "participantId": 1, "name": "Yasuo", "spellName": "YasuoQ3", "type": "CHAMPION" }] },
                        { "type": "CHAMPION_SPECIAL_KILL", "timestamp": 240000, "killerId": 1, "killType": "KILL_FIRST_BLOOD" }
                    ] },
                    { "timestamp": 600000, "participantFrames": { "1": { "participantId": 1, "totalGold": 5100, "currentGold": 1700, "xp": 5400, "level": 9, "minionsKilled": 86, "jungleMinionsKilled": 0 }, "6": { "participantId": 6, "totalGold": 3500, "currentGold": 1500, "xp": 4300, "level": 7, "minionsKilled": 62, "jungleMinionsKilled": 0 } }, "events": [
                        { "type": "LEVEL_UP", "timestamp": 350000, "participantId": 1, "level": 6 },
                        { "type": "ITEM_PURCHASED", "timestamp": 580000, "participantId": 1, "itemId": 3078 },
                        { "type": "WARD_PLACED", "timestamp": 570000, "creatorId": 1, "wardType": "CONTROL_WARD" },
                        { "type": "ELITE_MONSTER_KILL", "timestamp": 595000, "killerId": 2, "killerTeamId": 100, "monsterType": "DRAGON", "monsterSubType": "WATER_DRAGON", "position": { "x": 9866, "y": 4414 } },
                        { "type": "CHAMPION_KILL", "timestamp": 590000, "killerId": 1, "victimId": 6, "assistingParticipantIds": [2], "bounty": 300, "position": { "x": 9600, "y": 4500 } }
                    ] }
                ]
            }
        });
        let ing_tl = app
            .clone()
            .oneshot(
                Request::post("/api/v1/ingest/timeline")
                    .header(header::AUTHORIZATION, format!("Bearer {}", pat))
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(
                        json!({"platformId": "TENCENT_HN1", "gameId": 95001, "timeline": raw_tl}).to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(ing_tl.status(), StatusCode::OK);

        // 1. Recent endpoint reports hasTimeline accurately
        let rec_resp = app
            .clone()
            .oneshot(
                Request::get("/api/v1/bot/group/group-TL/recent?qqOpenid=QQ_ALICE&count=5&createShare=false")
                    .header("x-bot-token", &bot_token)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(rec_resp.status(), StatusCode::OK);
        let rec_body = json_body(rec_resp).await;
        let matches = rec_body["matches"].as_array().unwrap();
        assert_eq!(matches.len(), 2);
        let m95001 = matches.iter().find(|m| m["game_id"] == 95001).unwrap();
        let m95002 = matches.iter().find(|m| m["game_id"] == 95002).unwrap();
        assert_eq!(m95001["hasTimeline"], true);
        assert_eq!(m95002["hasTimeline"], false);

        // 2. Match without timeline returns status = "no_timeline" cleanly
        let no_tl = app
            .clone()
            .oneshot(
                Request::get("/api/v1/bot/group/group-TL/match/TENCENT_HN1/95002/timeline/overview")
                    .header("x-bot-token", &bot_token)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(no_tl.status(), StatusCode::OK);
        assert_eq!(json_body(no_tl).await["status"], "no_timeline");

        // 3. All 5 slices succeed AND never leak "SecretEnemyTop" or "Charlie"
        for (slice, qs) in [
            ("overview", ""),
            ("laning", "?position=TOP"),
            ("objectives", "?objective=DRAGON"),
            ("turning-points", ""),
            ("player", "?qqOpenid=QQ_ALICE"),
        ] {
            let resp = app
                .clone()
                .oneshot(
                    Request::get(format!(
                        "/api/v1/bot/group/group-TL/match/TENCENT_HN1/95001/timeline/{}{}",
                        slice, qs
                    ))
                    .header("x-bot-token", &bot_token)
                    .body(Body::empty())
                    .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(resp.status(), StatusCode::OK, "slice {} failed", slice);
            let body = json_body(resp).await;
            assert_eq!(body["status"], "available", "slice {} not available", slice);
            let serialized = body.to_string();
            assert!(
                !serialized.contains("SecretEnemyTop"),
                "slice {} leaked stranger name: {}",
                slice,
                serialized
            );
            assert!(
                !serialized.contains("\"Charlie\""),
                "slice {} leaked unshared member name: {}",
                slice,
                serialized
            );
        }

        // 4. Querying unshared member QQ_CHARLIE on player slice is blocked with status="not_shared"
        let blocked = app
            .clone()
            .oneshot(
                Request::get("/api/v1/bot/group/group-TL/match/TENCENT_HN1/95001/timeline/player?qqOpenid=QQ_CHARLIE")
                    .header("x-bot-token", &bot_token)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(blocked.status(), StatusCode::OK);
        assert_eq!(json_body(blocked).await["status"], "not_shared");

        // 5. Invalid slice returns 400
        let invalid = app
            .clone()
            .oneshot(
                Request::get("/api/v1/bot/group/group-TL/match/TENCENT_HN1/95001/timeline/raw_dump")
                    .header("x-bot-token", &bot_token)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(invalid.status(), StatusCode::BAD_REQUEST);

        // 6. Portal endpoint returns TimelineAnalysisBundle with PAT auth
        let portal_resp = app
            .clone()
            .oneshot(
                Request::get("/api/v1/matches/TENCENT_HN1/95001/timeline/analysis?puuid=puuid-alice")
                    .header(header::AUTHORIZATION, format!("Bearer {}", pat))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(portal_resp.status(), StatusCode::OK);
        let portal_body = json_body(portal_resp).await;
        assert_eq!(portal_body["overview"]["firstBlood"]["mmSs"], "04:00");
        assert_eq!(portal_body["playerPacing"]["firstCoreItemMmSs"], "09:40");

        // 7. Bot match detail returns timelineOverview and embeds masked timelineAnalysis in share
        let det_resp = app
            .clone()
            .oneshot(
                Request::get("/api/v1/bot/group/group-TL/match/TENCENT_HN1/95001")
                    .header("x-bot-token", &bot_token)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(det_resp.status(), StatusCode::OK);
        let det = json_body(det_resp).await;
        assert_eq!(det["timelineOverview"]["firstBlood"]["mmSs"], "04:00");
        let share_tok = det["shareUrl"].as_str().unwrap().rsplit('/').next().unwrap();
        let share_resp = app
            .clone()
            .oneshot(Request::get(format!("/api/v1/shares/{}", share_tok)).body(Body::empty()).unwrap())
            .await
            .unwrap();
        let share_body = json_body(share_resp).await;
        assert!(share_body["payload"]["timelineAnalysis"]["objectives"]["fights"].is_array());
        assert!(share_body["payload"]["timelineAnalysis"]["playerPacing"].is_object());
        assert!(!share_body.to_string().contains("SecretEnemyTop"));

        // 8. Soft `preferQqOpenid` fallback: unbound or unshared sender querying explicit game_id
        //    falls back cleanly to authorized match member (Alice) without leaking Charlie's identity
        let pref_unbound = app
            .clone()
            .oneshot(
                Request::get("/api/v1/bot/group/group-TL/match/TENCENT_HN1/95001/timeline/player?preferQqOpenid=QQ_UNBOUND_VIEWER")
                    .header("x-bot-token", &bot_token)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(pref_unbound.status(), StatusCode::OK);
        let pref_body = json_body(pref_unbound).await;
        assert_eq!(pref_body["status"], "available");
        assert_eq!(pref_body["data"]["player"]["name"], "Alice");

        let pref_unshared = app
            .clone()
            .oneshot(
                Request::get("/api/v1/bot/group/group-TL/match/TENCENT_HN1/95001/timeline/player?preferQqOpenid=QQ_CHARLIE")
                    .header("x-bot-token", &bot_token)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(pref_unshared.status(), StatusCode::OK);
        let pref_unshared_body = json_body(pref_unshared).await;
        assert_eq!(pref_unshared_body["status"], "available");
        assert_eq!(pref_unshared_body["data"]["player"]["name"], "Alice");
        assert!(!pref_unshared_body.to_string().contains("\"Charlie\""));

        // 9. snake_case `fight_index` alias works alongside camelCase `fightIndex`
        let snake_resp = app
            .clone()
            .oneshot(
                Request::get("/api/v1/bot/group/group-TL/match/TENCENT_HN1/95001/timeline/objectives?fight_index=1")
                    .header("x-bot-token", &bot_token)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(snake_resp.status(), StatusCode::OK);
        assert_eq!(json_body(snake_resp).await["data"]["fights"].as_array().unwrap().len(), 1);

        // 10. Uploading a legacy v1 summary via PAT must NOT downgrade the existing rich v2 timeline
        let downgrade_resp = app
            .clone()
            .oneshot(
                Request::post("/api/v1/ingest/timeline")
                    .header(header::AUTHORIZATION, format!("Bearer {}", pat))
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(
                        json!({
                            "platformId": "TENCENT_HN1",
                            "gameId": 95001,
                            "summary": {
                                "schema_version": 1,
                                "frame_interval": 60000,
                                "frames": [
                                    { "minute": 0, "timestamp_ms": 0, "blue_gold": 2500, "red_gold": 2500, "gold_diff_blue": 0, "participants": [] }
                                ],
                                "key_events": []
                            }
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(downgrade_resp.status(), StatusCode::OK);
        let still_v2 = app
            .clone()
            .oneshot(
                Request::get("/api/v1/matches/TENCENT_HN1/95001/timeline/analysis?puuid=puuid-alice")
                    .header(header::AUTHORIZATION, format!("Bearer {}", pat))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        let still_v2_body = json_body(still_v2).await;
        assert_eq!(still_v2_body["overview"]["hasRichEvents"], true);
        assert_eq!(still_v2_body["playerPacing"]["firstCoreItemMmSs"], "09:40");
    }

    #[tokio::test]
    async fn bot_mayhem_matches_context_dry_run_and_enemy_heal_shield_e2e() {
        let state = test_state();
        let bot_token = state
            .hub_db
            .create_bot_token("xiaole", &["group-M".into()])
            .unwrap();
        let app = build_router(state.clone());

        // Bind Alice (shared), Bob (shared), Charlie (unshared)
        for (qq, name, puuid, shared) in [
            ("QQ_A", "Alice", "puuid-a", true),
            ("QQ_B", "Bob", "puuid-b", true),
            ("QQ_C", "Charlie", "puuid-c", false),
        ] {
            let r = app
                .clone()
                .oneshot(
                    Request::post("/api/v1/bot/bind")
                        .header("x-bot-token", &bot_token)
                        .header(header::CONTENT_TYPE, "application/json")
                        .body(Body::from(
                            json!({
                                "groupId": "group-M",
                                "qqOpenid": qq,
                                "gameName": name,
                                "tagLine": "CN1",
                                "puuid": puuid,
                                "platformId": "TENCENT_TJ101",
                                "shareToGroup": shared
                            })
                            .to_string(),
                        ))
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(r.status(), StatusCode::OK);
        }

        // Seed 6 Mayhem (queue 2400) matches:
        // - 3 high-heal/high-shield enemy games (game_id 8001..=8003): Alice builds 3033 + 6695, Bob builds nothing
        // - 3 low-heal/low-shield enemy games (game_id 8004..=8006): neither builds anti-heal/anti-shield
        let now_ms = crate::hub_db::now_unix() * 1000;
        let mut bundles = Vec::new();
        for i in 1..=6i64 {
            let hi = i <= 3;
            let raw = json!({
                "json": {
                    "gameId": 8000 + i,
                    "platformId": "TJ101",
                    "gameCreation": now_ms - (7 - i) * 600_000,
                    "gameDuration": 900,
                    "gameMode": "KIWI",
                    "queueId": 2400,
                    "teams": [],
                    "participants": [
                        { "participantId": 1, "teamId": 100, "puuid": "puuid-a", "riotIdGameName": "Alice", "riotIdTagline": "CN1", "championId": 157, "championName": "Yasuo", "win": true, "kills": 10, "deaths": 4, "assists": 12, "totalDamageDealtToChampions": 32000, "totalHeal": 5000, "item0": if hi { 3033 } else { 3031 }, "item1": if hi { 6695 } else { 3006 } },
                        { "participantId": 2, "teamId": 100, "puuid": "puuid-b", "riotIdGameName": "Bob", "riotIdTagline": "CN1", "championId": 61, "championName": "Orianna", "win": true, "kills": 5, "deaths": 6, "assists": 20, "totalDamageDealtToChampions": 25000, "totalHeal": 3000, "item0": 6655, "item1": 3020 },
                        { "participantId": 3, "teamId": 100, "puuid": "puuid-c", "riotIdGameName": "Charlie", "riotIdTagline": "CN1", "championId": 238, "championName": "Zed", "win": true, "kills": 8, "deaths": 5, "assists": 8, "totalDamageDealtToChampions": 22000, "totalHeal": 2000, "item0": 6695 },
                        { "participantId": 6, "teamId": 200, "puuid": "puuid-e1", "riotIdGameName": "SecretEnemySoraka", "riotIdTagline": "999", "championId": 16, "championName": "Soraka", "win": false, "kills": 2, "deaths": 8, "assists": 25, "totalHeal": if hi { 45000 } else { 8000 }, "totalHealsOnTeammates": if hi { 30000 } else { 3000 }, "totalDamageShieldedOnTeammates": if hi { 8000 } else { 500 }, "challenges": { "effectiveHealAndShielding": if hi { 22000 } else { 1000 } } },
                        { "participantId": 7, "teamId": 200, "puuid": "puuid-e2", "riotIdGameName": "SecretEnemyMundo", "riotIdTagline": "888", "championId": 36, "championName": "DrMundo", "win": false, "kills": 6, "deaths": 7, "assists": 10, "totalHeal": if hi { 35000 } else { 6000 }, "challenges": { "effectiveHealAndShielding": 0 } }
                    ]
                }
            });
            bundles.push(orianna_core::parse_sgp_game_summary(&raw, "TENCENT_TJ101").unwrap());
        }
        state.matches_db.upsert_matches(&bundles).unwrap();

        // 1. POST /api/v1/bot/group/group-M/matches-context
        let ctx_resp = app
            .clone()
            .oneshot(
                Request::post("/api/v1/bot/group/group-M/matches-context")
                    .header("x-bot-token", &bot_token)
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(
                        json!({
                            "allMembers": true,
                            "scope": "group_recent",
                            "queueIds": [2400],
                            "limit": 100,
                            "includeParticipants": true
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(ctx_resp.status(), StatusCode::OK);
        let ctx = json_body(ctx_resp).await;
        assert_eq!(ctx["status"], "available");
        assert_eq!(ctx["matchCount"], 6);
        assert_eq!(ctx["fullRosterMatchCount"], 6);
        assert_eq!(ctx["resolvedPlayers"].as_array().unwrap().len(), 2); // Alice & Bob only

        // Strict privacy check: never leak stranger Riot IDs or unshared member Charlie
        let serialized = ctx.to_string();
        assert!(!serialized.contains("SecretEnemySoraka"));
        assert!(!serialized.contains("SecretEnemyMundo"));
        assert!(!serialized.contains("\"Charlie\""));
        assert!(!serialized.contains("puuid-e1"));
        assert!(!serialized.contains("puuid-c"));

        // Verify enemyTeamStats & counter item flags on a high-heal match (gameId 8003)
        let m8003 = ctx["matches"]
            .as_array()
            .unwrap()
            .iter()
            .find(|m| m["gameId"] == 8003)
            .unwrap();
        let alice = m8003["groupMembers"]
            .as_array()
            .unwrap()
            .iter()
            .find(|g| g["gameName"] == "Alice")
            .unwrap();
        assert_eq!(alice["hasAntiHeal"], true);
        assert_eq!(alice["hasAntiShield"], true);
        assert_eq!(alice["enemyTeamStats"]["totalHeal"], 80000);
        assert_eq!(alice["enemyTeamStats"]["effectiveHealAndShielding"], 22000);
        assert_eq!(alice["enemyTeamStats"]["maxHealChampionName"], "Soraka");

        // 2. craft-plugin dry-run (`createShare: false`) with enemy_total_heal + CASE WHEN
        let craft_resp = app
            .clone()
            .oneshot(
                Request::post("/api/v1/bot/group/group-M/craft-plugin")
                    .header("x-bot-token", &bot_token)
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(
                        json!({
                            "allMembers": true,
                            "createShare": false,
                            "globalFilters": { "queueId": [2400] },
                            "config": {
                                "manifest": { "id": "mayhem_ah", "name": "海克斯大乱斗重伤率" },
                                "layout": { "grid": "col-span-2", "mount": ["compare"] },
                                "dataQuery": {
                                    "entity": "match_games",
                                    "filters": { "limit": 100 },
                                    "metrics": [
                                        { "expression": "CASE WHEN enemy_total_heal >= 60000 THEN has_anti_heal * 100.0 ELSE NULL END", "aggregate": "avg", "alias": "hi_heal_ah_rate" }
                                    ]
                                },
                                "visualization": { "type": "bar", "compareMode": "aggregate", "series": [{ "field": "hi_heal_ah_rate", "name": "高治疗局重伤率%" }] }
                            }
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(craft_resp.status(), StatusCode::OK);
        let craft_body = json_body(craft_resp).await;
        assert_eq!(craft_body["valid"], true);
        assert!(craft_body["shareUrl"].is_null());
        let pds = craft_body["previewDatasets"].as_array().unwrap();
        let alice_ds = pds.iter().find(|d| d["player"]["gameName"] == "Alice").unwrap();
        let bob_ds = pds.iter().find(|d| d["player"]["gameName"] == "Bob").unwrap();
        assert_eq!(alice_ds["rows"][0]["hi_heal_ah_rate"], 100.0);
        assert_eq!(bob_ds["rows"][0]["hi_heal_ah_rate"], 0.0);

        // 3. query endpoint supports maxRowsPerPlayer > 200 and reports truncation metadata
        let q_resp = app
            .clone()
            .oneshot(
                Request::post("/api/v1/bot/group/group-M/query")
                    .header("x-bot-token", &bot_token)
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(
                        json!({
                            "allMembers": true,
                            "maxRowsPerPlayer": 2,
                            "query": {
                                "entity": "match_games",
                                "filters": { "limit": 100, "queueId": 2400 },
                                "metrics": [
                                    { "field": "game_id", "alias": "game_id" },
                                    { "field": "enemy_total_heal", "alias": "enemy_heal" }
                                ]
                            }
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(q_resp.status(), StatusCode::OK);
        let q_body = json_body(q_resp).await;
        assert_eq!(q_body["anyTruncated"], true);
        assert_eq!(q_body["datasets"][0]["totalRowsBeforeCap"], 6);
        assert_eq!(q_body["datasets"][0]["truncated"], true);

        // 4. Cross-group token scope rejected with 403
        let forbidden = app
            .clone()
            .oneshot(
                Request::post("/api/v1/bot/group/group-OTHER/matches-context")
                    .header("x-bot-token", &bot_token)
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(json!({"allMembers": true}).to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(forbidden.status(), StatusCode::FORBIDDEN);
    }
}
