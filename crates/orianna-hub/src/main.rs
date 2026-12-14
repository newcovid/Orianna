use clap::{Parser, Subcommand};
use orianna_core::OriannaDb;
use orianna_hub::config::HubConfig;
use orianna_hub::hub_db::HubDb;
use orianna_hub::routes::{build_router, AppState};
use std::path::PathBuf;
use std::sync::Arc;
use tracing_subscriber::EnvFilter;

#[derive(Parser)]
#[command(name = "orianna-hub", version, about = "Orianna v2 Cloud Hub & CLI")]
struct Cli {
    #[command(subcommand)]
    command: Option<Commands>,
}

#[derive(Subcommand)]
enum Commands {
    /// Start the HTTP server (default if no subcommand is passed)
    Serve,
    /// Built-in HTTP healthcheck probe for minimal distroless/slim Docker containers
    Healthcheck {
        #[arg(long, default_value = "http://127.0.0.1:3850/api/v1/health")]
        url: String,
    },
    /// Administrative CLI (aligned with wayn admin workflow)
    Admin {
        #[arg(long, env = "ORIANNA_DATA_DIR", default_value = "/data")]
        data_dir: PathBuf,
        #[command(subcommand)]
        action: AdminCommands,
    },
}

#[derive(Subcommand)]
enum AdminCommands {
    /// Create a new invite code
    CreateInvite {
        #[arg(long, default_value = "")]
        note: String,
        #[arg(long, default_value_t = 5)]
        max_uses: i64,
        #[arg(long)]
        ttl_hours: Option<i64>,
    },
    /// Create a user directly
    CreateUser {
        #[arg(long)]
        username: String,
        #[arg(long)]
        password: String,
        #[arg(long, default_value = "user")]
        role: String,
    },
    /// List registered users
    ListUsers,
    /// Reset a user's password
    ResetPassword {
        #[arg(long)]
        username: String,
        #[arg(long)]
        password: String,
    },
    /// Issue a Scoped PAT for a user (useful for desktop client setup)
    CreatePat {
        #[arg(long)]
        username: String,
        #[arg(long, default_value = "desktop-cli")]
        name: String,
    },
    /// Issue a Bot API token for AstrBot (小乐)
    CreateBotToken {
        #[arg(long, default_value = "xiaole")]
        name: String,
        /// Comma-separated allowed QQ group IDs, or '*' for all
        #[arg(long, default_value = "*")]
        groups: String,
    },
}

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    let cli = Cli::parse();
    match cli.command.unwrap_or(Commands::Serve) {
        Commands::Serve => {
            if let Err(e) = run_server().await {
                eprintln!("orianna-hub fatal error: {}", e);
                std::process::exit(1);
            }
        }
        Commands::Healthcheck { url } => {
            let client = reqwest::Client::builder()
                .timeout(std::time::Duration::from_secs(4))
                .build()
                .unwrap();
            match client.get(&url).send().await {
                Ok(resp) if resp.status().is_success() => std::process::exit(0),
                Ok(resp) => {
                    eprintln!("healthcheck failed: HTTP {}", resp.status());
                    std::process::exit(1);
                }
                Err(err) => {
                    eprintln!("healthcheck error: {}", err);
                    std::process::exit(1);
                }
            }
        }
        Commands::Admin { data_dir, action } => {
            if let Err(e) = run_admin(data_dir, action) {
                eprintln!("admin command error: {}", e);
                std::process::exit(1);
            }
        }
    }
}

fn run_admin(data_dir: PathBuf, action: AdminCommands) -> Result<(), String> {
    let hub_db = HubDb::open(data_dir.join("hub.sqlite"))?;
    match action {
        AdminCommands::CreateInvite {
            note,
            max_uses,
            ttl_hours,
        } => {
            let code = hub_db.create_invite(&note, max_uses, ttl_hours)?;
            println!("Invite code created (max_uses={}):", max_uses);
            println!("{}", code);
        }
        AdminCommands::CreateUser {
            username,
            password,
            role,
        } => {
            let user = hub_db.create_user(&username, &password, &role)?;
            println!(
                "User created: id={} username={} role={}",
                user.id, user.username, user.role
            );
        }
        AdminCommands::ListUsers => {
            let users = hub_db.list_users()?;
            for u in users {
                println!("{}\t{}\t{}\t{}", u.id, u.username, u.role, u.created_at);
            }
        }
        AdminCommands::ResetPassword { username, password } => {
            hub_db.reset_password(&username, &password)?;
            println!("Password updated for {}", username);
        }
        AdminCommands::CreatePat { username, name } => {
            let users = hub_db.list_users()?;
            let user = users
                .into_iter()
                .find(|u| u.username == username)
                .ok_or_else(|| format!("未找到用户 '{}'", username))?;
            let (tok, summary) = hub_db.create_pat(&user.id, &name, &[])?;
            println!("PAT created (id={}, name={}):", summary.id, summary.name);
            println!("{}", tok);
        }
        AdminCommands::CreateBotToken { name, groups } => {
            let allowed: Vec<String> = groups
                .split(',')
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect();
            let tok = hub_db.create_bot_token(&name, &allowed)?;
            println!("Bot token created (name={}, groups={:?}):", name, allowed);
            println!("{}", tok);
        }
    }
    Ok(())
}

async fn run_server() -> Result<(), String> {
    let cfg = HubConfig::from_env();
    std::fs::create_dir_all(&cfg.data_dir).map_err(|e| e.to_string())?;

    let matches_db = OriannaDb::open(cfg.data_dir.join("matches.sqlite"))
        .map_err(|e| format!("failed to open matches.sqlite: {}", e))?;
    let hub_db = HubDb::open(cfg.data_dir.join("hub.sqlite"))
        .map_err(|e| format!("failed to open hub.sqlite: {}", e))?;

    let addr = format!("{}:{}", cfg.host, cfg.port);
    tracing::info!(
        "Starting orianna-hub v{} on {} (data_dir={:?}, web_dir={:?}, registration={:?})",
        env!("CARGO_PKG_VERSION"),
        addr,
        cfg.data_dir,
        cfg.web_dir,
        cfg.registration_mode
    );

    let state = AppState {
        config: Arc::new(cfg),
        matches_db: Arc::new(matches_db),
        hub_db: Arc::new(hub_db),
    };

    let app = build_router(state);
    let listener = tokio::net::TcpListener::bind(&addr)
        .await
        .map_err(|e| format!("failed to bind {}: {}", addr, e))?;

    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await
        .map_err(|e| format!("server error: {}", e))?;

    tracing::info!("orianna-hub shut down gracefully.");
    Ok(())
}

async fn shutdown_signal() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };
    #[cfg(unix)]
    let terminate = async {
        use tokio::signal::unix::{signal, SignalKind};
        if let Ok(mut sig) = signal(SignalKind::terminate()) {
            sig.recv().await;
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }
}
