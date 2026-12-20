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
}
