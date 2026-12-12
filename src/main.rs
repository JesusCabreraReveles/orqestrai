#![recursion_limit = "256"]

pub mod api;
pub mod db;
pub mod evaluator;
pub mod frontend;
pub mod git_broker;
pub mod mcp;
pub mod orchestrator;
pub mod refinement;
pub mod factory;
pub mod runner;
pub mod containment;
pub mod owner;
pub mod agent_cli;
pub mod users;
pub mod notify;
pub mod retro;

use clap::{Parser, Subcommand};
use std::net::SocketAddr;
use tracing::info;

#[derive(Parser)]
#[command(name = "orqestrai", version)]
#[command(about = "OrqestrAI: Self-Hosted Multi-Agent Engineering Hub", long_about = None)]
struct Cli {
    #[command(subcommand)]
    command: Commands,

    #[arg(long, env = "DATABASE_URL", default_value = "sqlite://orqestrai.db?mode=rwc", global = true)]
    db: String,
}

#[derive(Subcommand)]
enum Commands {
    /// Start the Axum web server and embedded UI
    Serve {
        #[arg(short, long, env = "PORT", default_value_t = 3000)]
        port: u16,

        /// Interfaz de escucha. Fuera de localhost exige ORQESTRAI_API_TOKEN.
        #[arg(long, env = "HOST", default_value = "127.0.0.1")]
        host: String,
    },
    /// Run the MCP server over stdio for agents (Claude Code, Cursor, Codex, Antigravity)
    Mcp {
        #[arg(long, default_value_t = true)]
        stdio: bool,
        #[arg(long)]
        db: Option<String>,
        #[arg(long)]
        role: Option<String>,
        #[arg(long)]
        agent_id: Option<String>,
        #[arg(long)]
        name: Option<String>,
        #[arg(long, env = "DEFAULT_PROJECT_ID", default_value = crate::owner::DEFAULT_PROJECT_ID)]
        project: Option<String>,
        #[arg(long)]
        provider: Option<String>,
        #[arg(long)]
        model: Option<String>,
    },
    /// Direct CLI runner for autonomous agents
    Agent {
        #[command(subcommand)]
        action: AgentAction,
    },
    /// Gestionar usuarios desde la terminal (crear, restablecer contraseña, listar)
    User {
        #[command(subcommand)]
        action: UserAction,
    },
    /// Run the Autonomous Runner Daemon in headless mode (zero browser, 100% hands-free)
    Daemon {
        #[arg(long, short, env = "PROJECT_ID")]
        project: Option<String>,

        #[arg(long, default_value_t = true)]
        continuous: bool,

        #[arg(long, default_value_t = 2)]
        max_parallel: i64,

        #[arg(long, default_value_t = false)]
        once: bool,
    },
    /// Skill de Claude Code para trabajar con OrqestrAI por MCP
    Skill {
        #[command(subcommand)]
        action: SkillAction,
    },
}

#[derive(Subcommand)]
enum SkillAction {
    /// Instala la skill en ~/.claude/skills/orqestrai (o en el proyecto indicado con --project-dir)
    Install {
        /// Carpeta de un proyecto: instala en <carpeta>/.claude/skills/orqestrai, solo para ese proyecto
        #[arg(long)]
        project_dir: Option<std::path::PathBuf>,
    },
    /// Muestra la skill por la salida estándar
    Print,
}

/// Skill de Claude Code incluida en el binario (skills/orqestrai/SKILL.md).
const ORQESTRAI_SKILL: &str = include_str!("../skills/orqestrai/SKILL.md");

fn install_skill(project_dir: Option<std::path::PathBuf>) -> Result<std::path::PathBuf, String> {
    let base = match project_dir {
        Some(dir) => dir.join(".claude"),
        None => std::env::var_os("HOME")
            .or_else(|| std::env::var_os("USERPROFILE"))
            .map(|h| std::path::PathBuf::from(h).join(".claude"))
            .ok_or("No se encontró la carpeta personal (HOME)")?,
    };
    let dir = base.join("skills").join("orqestrai");
    std::fs::create_dir_all(&dir).map_err(|e| format!("No se pudo crear {}: {}", dir.display(), e))?;
    let file = dir.join("SKILL.md");
    std::fs::write(&file, ORQESTRAI_SKILL).map_err(|e| format!("No se pudo escribir {}: {}", file.display(), e))?;
    Ok(file)
}

#[derive(Subcommand)]
enum UserAction {
    /// Crea un usuario. La contraseña se pide por la terminal (o se lee de la entrada estándar).
    Create {
        #[arg(long)]
        username: String,
        /// Nombre visible
        #[arg(long)]
        name: String,
        /// admin | product_owner | member | viewer
        #[arg(long, default_value = "member")]
        role: String,
        #[arg(long)]
        email: Option<String>,
        /// Vincula la cuenta al dueño actual (ORQESTRAI_OWNER_ID) para conservar su historial
        #[arg(long, default_value_t = false)]
        link_owner: bool,
    },
    /// Fija una contraseña nueva y cierra todas las sesiones del usuario
    ResetPassword {
        #[arg(long)]
        username: String,
    },
    /// Lista los usuarios
    List,
}

#[derive(Subcommand)]
enum AgentAction {
    /// Register an agent or ensure it is active
    Register {
        #[arg(long)]
        name: String,
        #[arg(long, default_value = "developer")]
        role: String,
        #[arg(long, env = "DEFAULT_LLM_PROVIDER", default_value = "local")]
        provider: String,
        #[arg(long, env = "DEFAULT_LLM_MODEL", default_value = "claude-3-5-sonnet")]
        model: String,
        #[arg(long, env = "DEFAULT_PROJECT_ID", default_value = crate::owner::DEFAULT_PROJECT_ID)]
        project: String,
        #[arg(long)]
        prompt: Option<String>,
    },
    /// Fetch and claim the next actionable story ready for implementation
    Next {
        #[arg(long, env = "DEFAULT_PROJECT_ID", default_value = crate::owner::DEFAULT_PROJECT_ID)]
        project: String,
        #[arg(long)]
        agent_id: String,
    },
    /// Submit completed story for review with technical summary and tokens used
    Submit {
        #[arg(long)]
        story_id: String,
        #[arg(long)]
        agent_id: String,
        #[arg(long)]
        summary: String,
        #[arg(long)]
        tokens: Option<i64>,
    },
    /// List pending technical sub-tasks for a story
    Tasks {
        #[arg(long)]
        story_id: String,
    },
    /// Run an automated EGM Goldfish blind audit on a story in review
    Audit {
        #[arg(long)]
        story_id: String,
        #[arg(long)]
        agent_id: Option<String>,
    },
    /// Execute a story autonomously with an agent, logging tokens and git branch
    Execute {
        #[arg(long)]
        story_id: String,
        #[arg(long, default_value = "agent-dev-1")]
        agent_id: String,
        #[arg(long, env = "DEFAULT_LLM_PROVIDER", default_value = "gemini")]
        provider: String,
        #[arg(long, env = "DEFAULT_LLM_MODEL", default_value = "gemini-2.0-flash")]
        model: String,
    },
}

fn resolve_db_url(cli_db: &str, mcp_db: Option<&str>) -> String {
    // 1. If explicit db passed to mcp subcommand
    if let Some(mdb) = mcp_db {
        if !mdb.trim().is_empty() {
            return if mdb.starts_with("sqlite://") {
                mdb.to_string()
            } else {
                format!("sqlite://{}?mode=rwc", mdb)
            };
        }
    }

    // 2. If ORQESTRAI_DB environment variable is set
    if let Ok(env_val) = std::env::var("ORQESTRAI_DB") {
        if !env_val.trim().is_empty() {
            return if env_val.starts_with("sqlite://") {
                env_val
            } else {
                format!("sqlite://{}?mode=rwc", env_val)
            };
        }
    }

    // 3. If explicit CLI --db was passed and differs from default
    if cli_db != "sqlite://orqestrai.db?mode=rwc" && cli_db != "orqestrai.db" {
        return if cli_db.starts_with("sqlite://") {
            cli_db.to_string()
        } else {
            format!("sqlite://{}?mode=rwc", cli_db)
        };
    }

    // 4. Default: check if orqestrai.db exists in current working directory
    let cwd_db = std::path::Path::new("orqestrai.db");
    if cwd_db.exists() {
        if let Ok(abs) = std::fs::canonicalize(cwd_db) {
            return format!("sqlite://{}?mode=rwc", abs.to_string_lossy());
        }
        return "sqlite://orqestrai.db?mode=rwc".to_string();
    }

    // 5. If running from another directory (e.g. from Claude Code in another repo):
    // Check if orqestrai.db exists next to the binary or in ancestor directories
    if let Ok(exe_path) = std::env::current_exe() {
        if let Some(mut dir) = exe_path.parent() {
            for _ in 0..5 {
                let candidate = dir.join("orqestrai.db");
                if candidate.exists() {
                    return format!("sqlite://{}?mode=rwc", candidate.to_string_lossy());
                }
                if let Some(parent) = dir.parent() {
                    dir = parent;
                } else {
                    break;
                }
            }
        }
    }

    // 6. Check canonical default location in user's workspace
    if let Ok(home) = std::env::var("HOME") {
        let canonical_candidate = std::path::Path::new(&home).join("code/orqestrai/orqestrai.db");
        if canonical_candidate.exists() {
            return format!("sqlite://{}?mode=rwc", canonical_candidate.to_string_lossy());
        }
    }

    // Fallback to default
    "sqlite://orqestrai.db?mode=rwc".to_string()
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Configuración: primero `.env` del directorio actual y después `~/.orqestrai/.env`
    // (útil para procesos `orqestrai mcp` que lanzan los clientes desde otros directorios).
    // dotenvy nunca sobrescribe variables ya definidas.
    // Un error de sintaxis detiene la lectura del archivo en esa línea: se avisa siempre.
    match dotenvy::dotenv() {
        Err(e) if !e.not_found() => eprintln!("⚠️  .env: {} (las líneas siguientes no se cargaron)", e),
        _ => {}
    }
    if let Some(home) = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")) {
        let path = std::path::PathBuf::from(home).join(".orqestrai").join(".env");
        match dotenvy::from_path(&path) {
            Err(e) if !e.not_found() => eprintln!("⚠️  {}: {} (las líneas siguientes no se cargaron)", path.display(), e),
            _ => {}
        }
    }

    let cli = Cli::parse();

    match cli.command {
        Commands::Serve { port, host } => {
            tracing_subscriber::fmt()
                .with_env_filter(
                    tracing_subscriber::EnvFilter::try_from_default_env()
                        .unwrap_or_else(|_| "orqestrai=info,tower_http=info".into()),
                )
                .init();

            if let Err(e) = git_broker::crypto::init_master_key() {
                eprintln!("❌ {}", e);
                std::process::exit(2);
            }

            let db_url = resolve_db_url(&cli.db, None);
            info!("Starting OrqestrAI Hub with DB: {}", db_url);
            owner::set_db_url(&db_url);
            let pool = db::init_db(&db_url).await?;
            let has_users = api::auth::has_users(&pool).await;
            if let Err(e) = api::auth::check_bind_security(&host, has_users) {
                eprintln!("❌ {}", e);
                std::process::exit(2);
            }
            if !has_users {
                info!(
                    "👤 Aún no hay usuarios. Abre la UI para crear el administrador. Desde otra máquina pide este código de primer arranque: {}",
                    api::auth::setup_code()
                );
            }
            let broadcaster = api::events::EventBroadcaster::new();

            // Initialize in-memory lease registry configurable via environment
            // and spawn watchdog task to protect against WAL contention
            let max_impl: usize = std::env::var("MAX_CONCURRENT_IMPL_SLOTS")
                .ok()
                .and_then(|s| s.parse().ok())
                .unwrap_or(2);
            let max_qa: usize = std::env::var("MAX_CONCURRENT_QA_SLOTS")
                .ok()
                .and_then(|s| s.parse().ok())
                .unwrap_or(1);
            let lease_registry = std::sync::Arc::new(orchestrator::LeaseRegistry::new(max_impl, max_qa));
            orchestrator::start_lease_reaper_task(lease_registry.clone(), pool.clone(), broadcaster.clone());
            // Cola de Sprint Planning (botón de la UI y MCP planning_request); funciona con la autonomía apagada
            api::planning::start_planning_worker(pool.clone(), broadcaster.clone());

            let supervisor = std::sync::Arc::new(runner::RunnerSupervisor::new(pool.clone(), Some(broadcaster.clone())));
            supervisor.clone().spawn();

            let app = api::create_router_with_supervisor(pool, broadcaster, Some(supervisor));
            let addr: SocketAddr = format!("{}:{}", host, port).parse()?;

            info!("🚀 OrqestrAI Dashboard listening on http://{}", addr);
            info!("🤖 Autonomous Runner Daemon active with background supervisor");
            info!("📡 API & Realtime SSE active at http://{}/api/events", addr);
            info!("🔌 MCP JSON-RPC 2.0 active at http://{}/api/mcp", addr);

            let listener = tokio::net::TcpListener::bind(addr).await?;
            axum::serve(listener, app.into_make_service_with_connect_info::<SocketAddr>()).await?;
        }
        Commands::Mcp {
            stdio: _,
            db,
            role,
            agent_id,
            name,
            project,
            provider,
            model,
        } => {
            // CRITICAL: MCP requires pure JSON-RPC on stdout. All logs MUST go to stderr!
            tracing_subscriber::fmt()
                .with_writer(std::io::stderr)
                .with_env_filter(
                    tracing_subscriber::EnvFilter::try_from_default_env()
                        .unwrap_or_else(|_| "orqestrai=warn".into()),
                )
                .init();

            let db_url = resolve_db_url(&cli.db, db.as_deref());
            eprintln!("[OrqestrAI MCP Server] Using DB URL: {}", db_url);
            let pool = db::init_db(&db_url).await?;
            let config = mcp::McpConfig {
                role,
                agent_id,
                name,
                project_id: project,
                provider,
                model,
            };
            mcp::run_stdio_mcp_server(pool, config).await?;
        }
        Commands::Skill { action } => match action {
            SkillAction::Print => print!("{}", ORQESTRAI_SKILL),
            SkillAction::Install { project_dir } => match install_skill(project_dir) {
                Ok(file) => println!("✅ Skill de OrqestrAI instalada en {}. Claude Code la carga en la próxima sesión.", file.display()),
                Err(e) => {
                    eprintln!("❌ {}", e);
                    std::process::exit(1);
                }
            },
        },
        Commands::User { action } => {
            let db_url = resolve_db_url(&cli.db, None);
            let pool = db::init_db(&db_url).await?;
            if let Err(e) = run_user_command(&pool, action).await {
                eprintln!("❌ {}", e);
                std::process::exit(1);
            }
        }
        Commands::Agent { action } => {
            let db_url = resolve_db_url(&cli.db, None);
            let pool = db::init_db(&db_url).await?;
            match action {
                AgentAction::Register {
                    name,
                    role,
                    provider,
                    model,
                    project,
                    prompt,
                } => {
                    let agent = db::repo::upsert_agent(
                        &pool,
                        None,
                        Some(&project),
                        &name,
                        &role,
                        &provider,
                        &model,
                        prompt.as_deref(),
                    )
                    .await?;
                    println!("{}", serde_json::to_string_pretty(&agent)?);
                }
                AgentAction::Next { project, agent_id } => {
                    let result = db::repo::get_next_actionable_story(&pool, &project, &agent_id).await?;
                    match result {
                        Some((story, tasks)) => {
                            let output = serde_json::json!({
                                "status": "assigned",
                                "story": story,
                                "subtasks": tasks
                            });
                            println!("{}", serde_json::to_string_pretty(&output)?);
                        }
                        None => {
                            println!("{}", serde_json::json!({
                                "status": "idle",
                                "message": "No ready stories available in active sprint"
                            }));
                        }
                    }
                }
                AgentAction::Submit {
                    story_id,
                    agent_id,
                    summary,
                    tokens,
                } => {
                    let updated = db::repo::submit_story_for_review(
                        &pool,
                        &story_id,
                        &agent_id,
                        &summary,
                        tokens,
                    )
                    .await?;
                    match updated {
                        Some(story) => {
                            println!(
                                "{}",
                                serde_json::json!({
                                    "status": "review",
                                    "message": format!("Story {} submitted for PO/EGM review", story.id),
                                    "story": story
                                })
                            );
                        }
                        None => {
                            eprintln!("Error: Story '{}' not found", story_id);
                        }
                    }
                }
                AgentAction::Tasks { story_id } => {
                    let tasks = db::repo::list_tasks_for_story(&pool, &story_id).await?;
                    println!("{}", serde_json::to_string_pretty(&tasks)?);
                }
                AgentAction::Audit { story_id, agent_id } => {
                    let result = db::repo::audit_story_egm(&pool, &story_id, agent_id.as_deref()).await?;
                    println!("{}", serde_json::to_string_pretty(&result)?);
                }
                AgentAction::Execute { story_id, agent_id, provider, model } => {
                    let result = db::repo::execute_story_with_agent(&pool, &story_id, &agent_id, &provider, &model, None).await?;
                    println!("{}", serde_json::to_string_pretty(&result)?);
                }
            }
        }
        Commands::Daemon { project, continuous: _, max_parallel: _, once: _ } => {
            let pool = db::init_db(&cli.db).await?;
            let broadcaster = api::events::EventBroadcaster::new();

            info!("🤖 [OrqestrAI] Iniciando Daemon Autónomo en modo HEADLESS");
            if let Some(ref p) = project {
                info!("🎯 Proyecto objetivo: {}", p);
            }

            // Ensure enabled in DB
            db::repo::set_daemon_enabled(&pool, true).await?;

            let supervisor = std::sync::Arc::new(runner::RunnerSupervisor::new(pool.clone(), Some(broadcaster)));
            supervisor.spawn();

            info!("🔄 Supervisor loop activo en background. Pulsa Ctrl+C para detener.");
            tokio::signal::ctrl_c().await?;
            info!("🛑 Detención solicitada. Cerrando daemon...");
            db::repo::set_daemon_enabled(&pool, false).await?;
            info!("👋 Daemon apagado limpiamente.");
        }
    }

    Ok(())
}

/// Lee una contraseña de la terminal sin mostrarla (o una línea de la entrada estándar si no es una terminal).
fn read_password(prompt: &str) -> Result<String, String> {
    use std::io::{BufRead, IsTerminal, Write};
    let tty = std::io::stdin().is_terminal();
    if tty {
        eprint!("{}", prompt);
        let _ = std::io::stderr().flush();
        let _ = std::process::Command::new("stty").arg("-echo").stdin(std::process::Stdio::inherit()).status();
    }
    let mut line = String::new();
    let r = std::io::stdin().lock().read_line(&mut line);
    if tty {
        let _ = std::process::Command::new("stty").arg("echo").stdin(std::process::Stdio::inherit()).status();
        eprintln!();
    }
    r.map_err(|e| e.to_string())?;
    Ok(line.trim_end_matches(['\n', '\r']).to_string())
}

fn read_new_password() -> Result<String, String> {
    let pw = read_password(&format!(
        "Contraseña (mín. {} caracteres, con mayúscula, número y carácter especial): ",
        users::MIN_PASSWORD_LEN
    ))?;
    users::validate_password(&pw)?;
    if std::io::IsTerminal::is_terminal(&std::io::stdin()) && read_password("Repite la contraseña: ")? != pw {
        return Err("Las contraseñas no coinciden".into());
    }
    Ok(pw)
}

async fn run_user_command(pool: &sqlx::SqlitePool, action: UserAction) -> Result<(), String> {
    match action {
        UserAction::Create { username, name, role, email, link_owner } => {
            let role = users::Role::parse(&role).ok_or("Rol inválido (admin, product_owner, member, viewer)")?;
            let pw = read_new_password()?;
            let u = users::create_user(
                pool,
                users::NewUser {
                    username: &username,
                    display_name: &name,
                    email: email.as_deref(),
                    password: &pw,
                    role,
                    link_agent_id: link_owner.then(owner::id),
                    must_change_password: false,
                },
            )
            .await?;
            println!("✅ Usuario '{}' creado ({}, rol {}).", u.username, u.id, u.role);
        }
        UserAction::ResetPassword { username } => {
            let id: String = sqlx::query_scalar("SELECT id FROM users WHERE username = ?")
                .bind(username.trim().to_lowercase())
                .fetch_optional(pool)
                .await
                .map_err(|e| e.to_string())?
                .ok_or_else(|| format!("No existe el usuario '{}'", username))?;
            let pw = read_new_password()?;
            users::set_password(pool, &id, &pw, false, None).await?;
            println!("✅ Contraseña de '{}' cambiada; sus sesiones abiertas se cerraron.", username);
        }
        UserAction::List => {
            for u in users::list_users(pool).await? {
                println!(
                    "{:<20} {:<28} {:<14} {}",
                    u.username,
                    u.display_name,
                    u.role,
                    if u.is_active { "activo" } else { "desactivado" }
                );
            }
        }
    }
    Ok(())
}
