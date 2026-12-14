# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Commands

```bash
# Full desktop app (frontend + Tauri)
npm run tauri dev          # dev mode with hot reload
npm run tauri build        # build distributable .exe

# Frontend only
npm run dev                # Vite dev server (no Tauri, limited functionality)
npm run build              # vue-tsc type-check + Vite production build

# Rust Workspace (orianna-core + orianna-hub + src-tauri)
cargo test -p orianna-core -p orianna-hub   # run core + hub E2E tests
cargo check --workspace                     # check all Rust crates without full build

# Cloud Hub (local dev)
cargo run -p orianna-hub -- serve           # runs Axum + SQLite WAL on :3850
```

## Architecture (v2.0 M1 + M2)

Orianna uses a **Rust Workspace + shared Vue 3 frontend** architecture powering the offline desktop app (`src-tauri`), the self-hostable `orianna-hub` cloud server (`crates/orianna-hub`), and the AstrBot `小乐` plugin (`astrbot-plugin/orianna/`).

### Rust Workspace (`Cargo.toml`)

- **`crates/orianna-core`**: Shared pure-Rust core library:
  - `metrics.rs`: Single source of truth for all 215 gameplay metrics (`STAT_COLUMNS`), metadata columns, and per-entity whitelists (`match_games`, `match_items`, `match_augments`).
  - `models.rs`: Canonical 10-player match & team objective records (`MatchBundle`), compact timeline summary (`TimelineSummary`), and SGP JSON parsers (`parse_sgp_game_summary`, `parse_sgp_timeline`).
  - `schema.rs`: SQLite WAL (`PRAGMA user_version` migrations) storing normalized `matches`, `match_participants` (all 10 players + composite indexes), `match_timelines`, `players`, plus a `match_games` compatibility SQL VIEW and lossless migration of legacy v1.x `match_games` tables.
  - `plugin_compiler.rs`: Hardened AST-based expression parser & whitelisted plugin SQL compiler (`compile_plugin_sql`, `validate_plugin_config`) — eliminates all SQL injection vectors while safely supporting quoted Unicode aliases.
  - `storage.rs`: `OriannaDb` transactional repository (10-player upsert, timeline storage, paginated match queries, squad synergy analytics, plugin query execution, v1/v2 JSON backup import/export).
- **`crates/orianna-hub`**: Self-hostable Axum + SQLite WAL cloud hub, Web Portal static host, invite-based auth (Argon2id + HttpOnly cookies + Scoped PATs), public read-only `/s/:token` shares (`noindex` + `no-referrer`), squad match debounced event queue, and per-group privacy-enforced AstrBot API.
- **`src-tauri`**: Tauri v2 desktop shell depending on `orianna-core`:
  - `lcu.rs`: Pooled `HttpClients` in Tauri state, strict HTTPS host allowlist on `proxy_request`, lightweight `LeagueClientUx` process inspection with ACE `lockfile` fallback.
  - `db_commands.rs`: Async `spawn_blocking` Tauri commands exposing `OriannaDb` to the frontend.

### Frontend Layer (`src/`)

- **`src/core/providers/`**: `DataProvider` abstraction auto-selected at runtime via `isTauriRuntime()` (`TauriLocalProvider` on Desktop; `HubHttpProvider` on Web Portal & `/s/:token`).
- **`src/core/ingestors/`**: Pluggable `MatchIngestor` abstraction (`LcuSgpIngestor` with remote `league-servers.json` hot-reload and proper non-Tencent region handling, reserving clean extension points for `LiveClientIngestor`, `RiotApiIngestor`, and 2027 *New Dawn*).
- **`src/core/plugins/`**: `PluginEngine.renderPlugin()` executes queries via `dataProvider.runPluginQuery()` (compiled & validated in Rust `orianna-core`) and builds ECharts options / card data.
- **`src/core/services/`**:
  - `game-data.ts`: Unified Data Dragon (`26.x`) + CommunityDragon static asset & icon cache.
  - `sync.ts`: Coordinates `matchIngestor` + `dataProvider.ingestSgpGames()` (full 10-player batch) and on-demand timeline fetching (`syncMatchTimeline`).
  - `cloud-sync.ts`: Desktop opt-in Scoped PAT uploader with bounded offline retry queue (never uploads local LCU/SGP tokens).
  - `gameflow.ts`: Polls gameflow phase via `matchIngestor` and triggers `userStore.syncAfterGame()` on match end (incrementing `dataVersion` and prefetching the latest timeline).
- **`src/views/`**: Includes `HubAuth.vue` (`/login`, invite/open/closed mode aware), `ShareView.vue` (`/s/:token`, zero-login public 10-player + timeline + AI plugin preview), mobile-responsive `MainLayout.vue`, and dual-mode `Settings.vue` (Desktop Hub Sync vs. Web Portal PAT management).
- **`astrbot-plugin/orianna/`**: AstrBot v4.x plugin with 8 `@filter.llm_tool` handlers (including closed-loop `lol_craft_plugin`), `/lol` commands, `orianna_groups.json` per-group toggles, 2x PNG Bento card renderer, debounced squad broadcast poller, and weekly digest cron.
- **`deploy/`**: Multi-stage hardened non-root `Dockerfile.debian`, `compose.yaml` (`mchaut.top`), `compose.selfhost.yaml` (community), domestic-mirror `build.sh`, and `Caddyfile.snippet`.
- **`src/store/`**: `user.ts` and `plugins.ts` Pinia stores (plugin import validates configs via `dataProvider.validatePlugin()`).

### Key Conventions

- All Tauri `invoke` calls stay encapsulated inside `src/core/api/` and `src/core/providers/tauri-local.ts`.
- Never build SQL strings in TypeScript; all plugin SQL compilation & validation lives exclusively in `crates/orianna-core/src/plugin_compiler.rs`.
- `dataVersion` in `useUserStore` drives reactive UI refreshes whenever new match data is ingested or imported.
