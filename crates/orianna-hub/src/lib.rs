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
}
