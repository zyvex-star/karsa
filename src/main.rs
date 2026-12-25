mod agent;
mod app;
mod bubble;
mod chat;
mod code;
mod commands;
mod config;
mod jobs;
mod logo;
mod mention;
mod notify;
mod sessions;
mod skills;
mod snapshots;
mod tools;
mod ui;
mod update;
mod web;

use anyhow::Result;
use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(name = "karsa", version, about = "Karsa — AI coding agent di terminal")]
struct Cli {
    #[arg(short = 's', long = "session")]
    session: Option<String>,
    #[arg(short = 'c', long = "continue")]
    cont: bool,
    #[arg(long = "new", conflicts_with_all = ["session", "cont"])]
    fresh: bool,
    #[command(subcommand)]
    cmd: Option<Sub>,
}

#[derive(Subcommand)]
enum Sub {
    Doctor,
    Update,
    /// Buka Karsa di browser (server lokal).
    Run {
        #[arg(long, default_value_t = 7717)]
        port: u16,
    },
    Session {
        #[command(subcommand)]
        action: SessionAction,
    },
}

#[derive(Subcommand)]
enum SessionAction {
    List,
    Delete { id: String },
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();
    let mut cfg = config::Config::load()?;
    if cli.cmd.is_some() {
        reset_sigpipe();
    }
    match cli.cmd {
        Some(Sub::Doctor) => doctor(&cfg),
        Some(Sub::Run { port }) => {
            let cwd = std::env::current_dir()?.display().to_string();
            let resume = if cli.fresh {
                None
            } else if let Some(id) = cli.session {
                Some(sessions::load(&id)?)
            } else {
                sessions::last_for(&cwd)
            };
            if let Some(s) = &resume {
                cfg.provider = s.provider.clone();
                cfg.model = s.model.clone();
            }
            if let Some(req) = web::run(cfg, resume, port).await? {
                update::run_after_exit(req)?;
            }
            Ok(())
        }
        Some(Sub::Update) => {
            update::validate(&cfg)?;
            let current = env!("CARGO_PKG_VERSION");
            if let Some(v) = update::latest_version(cfg.update_repo.as_deref()) {
                if !update::is_newer(&v, current) {
                    println!("Karsa {current} sudah versi terbaru.");
                    return Ok(());
                }
            }
            update::run_after_exit(update::UpdateRequest {
                repo: cfg.update_repo.clone(),
            })
        }
        Some(Sub::Session { action }) => match action {
            SessionAction::List => {
                for s in sessions::list() {
                    println!("{}\t{}\t{}", s.id, s.title, s.cwd);
                }
                Ok(())
            }
            SessionAction::Delete { id } => {
                sessions::delete(&id)?;
                println!("sesi dihapus: {id}");
                Ok(())
            }
        },
        None => {
            let cwd = std::env::current_dir()?.display().to_string();
            let resume = if cli.fresh {
                None
            } else if let Some(id) = cli.session {
                Some(sessions::load(&id)?)
            } else if cli.cont {
                Some(sessions::last_for(&cwd).ok_or_else(|| anyhow::anyhow!("belum ada sesi di folder ini"))?)
            } else {
                sessions::last_for(&cwd)
            };
            if let Some(s) = &resume {
                cfg.provider = s.provider.clone();
                cfg.model = s.model.clone();
            }
            if let Some(req) = app::run(cfg, resume).await? {
                update::run_after_exit(req)?;
            }
            Ok(())
        }
    }
}

fn doctor(cfg: &config::Config) -> Result<()> {
    println!(
        "karsa {} ({} / {})",
        env!("CARGO_PKG_VERSION"),
        std::env::consts::OS,
        std::env::consts::ARCH
    );
    for (name, cmd, arg) in [
        ("python3", "python3", "--version"),
        ("python", "python", "--version"),
        ("git", "git", "--version"),
    ] {
        match std::process::Command::new(cmd).arg(arg).output() {
            Ok(o) if o.status.success() => println!("[OK] {name}: {}", String::from_utf8_lossy(&o.stdout).trim()),
            _ => {}
        }
    }
    println!("provider aktif: {} ({})", cfg.provider, cfg.model);
    println!("config dir: {}", config::home().display());
    println!("skill: {}", skills::list(&std::env::current_dir()?).len());
    Ok(())
}

#[cfg(unix)]
fn reset_sigpipe() {
    unsafe {
        libc::signal(libc::SIGPIPE, libc::SIG_DFL);
    }
}
#[cfg(not(unix))]
fn reset_sigpipe() {}
