//! CLI entry points for deploying game and agent packages and operating a deployment host.

use std::{
    env,
    io::{BufRead, IsTerminal, Write},
    net::SocketAddr,
    path::PathBuf,
};

use super::{project, Report};
use anyhow::{Context, Result};
use clap::Subcommand;
use parlando::deployment::{self, credentials, HostOptions, IncompatibleAgents};
use serde_json::json;

/// Deployment commands exposed at the main Parlando CLI level.
#[derive(Subcommand)]
pub(super) enum RemoteCommand {
    /// Sign in through your browser to deploy packages to a server.
    Login {
        /// Parlando server URL (e.g. http://127.0.0.1:8000) or alias from ~/.parlando/servers.yaml.
        #[arg(
            long,
            alias = "host",
            value_name = "URL_OR_ALIAS",
            default_value = "default"
        )]
        server: String,
        /// Print the browser sign-in link without opening it automatically.
        #[arg(long)]
        no_browser: bool,
    },
    /// Upload a game or agent ZIP to a deployment host.
    Deploy {
        /// Parlando server URL (e.g. http://127.0.0.1:8000) or alias from ~/.parlando/servers.yaml.
        #[arg(
            long,
            alias = "server",
            value_name = "URL_OR_ALIAS",
            default_value = "default"
        )]
        host: String,
        /// Game or agent ZIP produced by parlando build. Defaults to the game release in game.yaml.
        #[arg(value_name = "ZIP")]
        archive: Option<PathBuf>,
        /// Supply the ZIP as a named option.
        #[arg(long, value_name = "ZIP", conflicts_with = "archive")]
        package: Option<PathBuf>,
        /// If installed agents cannot run on the uploaded game, delete them and continue
        /// instead of asking. Without this flag an interactive terminal is asked for each upload,
        /// and a non-interactive run fails.
        #[arg(long)]
        delete_incompatible_agents: bool,
    },
    /// Delete a deployed game or one of its agents from a deployment host.
    Delete {
        #[command(subcommand)]
        target: DeleteTarget,
    },
    /// Start a deployment host for games and their dashboards.
    ///
    /// With the default loopback origins, open the dashboard link printed at startup.
    /// To set the dashboard origin explicitly, pass --admin-url or set PARLANDO_ADMIN_URL.
    Serve {
        /// Local TCP address, typically behind an HTTPS reverse proxy.
        #[arg(long, default_value = "127.0.0.1:8000")]
        bind: SocketAddr,
        /// Guest execution budget for every package on this host.
        #[arg(long, value_enum, default_value = "fuel")]
        wasm_metering: parlando::component::WasmMetering,
        /// Durable package, experiment, and database directory, relative to the working directory.
        #[arg(long, default_value = ".")]
        store: PathBuf,
        /// Externally visible origin used to construct participant URLs.
        #[arg(long)]
        public_url: Option<String>,
        /// Dashboard origin. Use the public origin for trusted games or a separate dashboard hostname.
        #[arg(long)]
        admin_url: Option<String>,
    },
}

/// What `parlando delete` removes from a deployment host.
#[derive(Subcommand)]
pub(super) enum DeleteTarget {
    /// Delete a game with all its agents. Research data is kept unless --data is given.
    Game {
        /// ID of the deployed game.
        game: String,
        /// Also delete the game's research database (participants, sessions, results).
        #[arg(long)]
        data: bool,
        /// Parlando server URL or alias from ~/.parlando/servers.yaml.
        #[arg(
            long,
            alias = "server",
            value_name = "URL_OR_ALIAS",
            default_value = "default"
        )]
        host: String,
        /// Delete without asking for confirmation.
        #[arg(long)]
        yes: bool,
    },
    /// Delete one agent from a deployed game.
    Agent {
        /// ID of the deployed game.
        game: String,
        /// ID of the agent to delete.
        agent: String,
        /// Parlando server URL or alias from ~/.parlando/servers.yaml.
        #[arg(
            long,
            alias = "server",
            value_name = "URL_OR_ALIAS",
            default_value = "default"
        )]
        host: String,
        /// Delete without asking for confirmation.
        #[arg(long)]
        yes: bool,
    },
}

/// Asks a yes/no question on the terminal. Fails when the session is not interactive so that
/// scripts must state their intent with a flag.
fn confirm(question: &str, flag: &str) -> Result<bool> {
    anyhow::ensure!(
        std::io::stdin().is_terminal() && std::io::stderr().is_terminal(),
        "{question} Re-run with {flag} to confirm."
    );
    eprint!("{question} [y/N] ");
    std::io::stderr().flush()?;
    let mut answer = String::new();
    std::io::stdin().lock().read_line(&mut answer)?;
    Ok(matches!(
        answer.trim().to_ascii_lowercase().as_str(),
        "y" | "yes"
    ))
}

impl RemoteCommand {
    /// Returns the stable JSON command identifier.
    pub(super) fn name(&self) -> &'static str {
        match self {
            Self::Login { .. } => "login",
            Self::Deploy { .. } => "deploy",
            Self::Delete { .. } => "delete",
            Self::Serve { .. } => "serve",
        }
    }
}

/// Runs a remote deployment operation and returns the result for CLI formatting.
pub(super) async fn execute(command: RemoteCommand) -> Result<Report> {
    match command {
        RemoteCommand::Login { server, no_browser } => {
            let origin = credentials::resolve_host(&server)?;
            credentials::login(&origin, !no_browser).await?;
            Ok(Report::new(
                format!("Signed in to {origin}."),
                json!({"server": origin}),
            ))
        }
        RemoteCommand::Deploy {
            host,
            archive,
            package,
            delete_incompatible_agents,
        } => {
            let package = project::resolve_archive(archive.or(package))?;
            let origin = credentials::resolve_host(&host)?;
            let mut delete = delete_incompatible_agents;
            let receipt = loop {
                match deployment::deploy_with_saved_credentials(&origin, &package, delete).await {
                    Ok(receipt) => break receipt,
                    Err(error) if !delete => {
                        let Some(IncompatibleAgents(agents)) = error.downcast_ref() else {
                            return Err(error);
                        };
                        let mut list = String::new();
                        for agent in agents {
                            list.push_str(&format!(
                                "\n  {} ({}): {}",
                                agent.id,
                                agent.name.as_deref().unwrap_or("unreadable manifest"),
                                agent.error
                            ));
                        }
                        let question = format!(
                            "These agents on {origin} cannot run on the new game:{list}\nDelete them and deploy the game?"
                        );
                        if !confirm(&question, "--delete-incompatible-agents")? {
                            anyhow::bail!("deployment cancelled; the installed agents are incompatible with this game");
                        }
                        delete = true;
                    }
                    Err(error) => return Err(error),
                }
            };
            let mut data = serde_json::to_value(&receipt)?;
            data["server"] = json!(origin);
            let package_name = match receipt.agent.as_deref() {
                Some(agent) => format!("{agent} for {}", receipt.game),
                None => receipt.game.clone(),
            };
            let removed = if receipt.removed_agents.is_empty() {
                String::new()
            } else {
                format!(
                    "\nDeleted incompatible agents: {}",
                    receipt.removed_agents.join(", ")
                )
            };
            Ok(Report::new(
                format!(
                    "Deployed {} {} to {origin}.\nRevision: {}\nComponent SHA-256: {}{removed}",
                    package_name, receipt.version, receipt.revision, receipt.component_sha256
                ),
                data,
            ))
        }
        RemoteCommand::Delete {
            target:
                DeleteTarget::Game {
                    game,
                    data,
                    host,
                    yes,
                },
        } => {
            let origin = credentials::resolve_host(&host)?;
            let scope = if data { " and its research data" } else { "" };
            let question = format!("Delete game {game}, its agents{scope} from {origin}?");
            if !yes && !confirm(&question, "--yes")? {
                anyhow::bail!("deletion cancelled");
            }
            let mut receipt =
                deployment::delete_game_with_saved_credentials(&origin, &game, data).await?;
            receipt["server"] = json!(origin);
            let kept = if data {
                ""
            } else {
                "\nResearch data was kept on the host."
            };
            Ok(Report::new(
                format!("Deleted game {game} from {origin}.{kept}"),
                receipt,
            ))
        }
        RemoteCommand::Delete {
            target:
                DeleteTarget::Agent {
                    game,
                    agent,
                    host,
                    yes,
                },
        } => {
            let origin = credentials::resolve_host(&host)?;
            let question = format!("Delete agent {agent} of game {game} from {origin}?");
            if !yes && !confirm(&question, "--yes")? {
                anyhow::bail!("deletion cancelled");
            }
            let mut receipt =
                deployment::delete_agent_with_saved_credentials(&origin, &game, &agent).await?;
            receipt["server"] = json!(origin);
            Ok(Report::new(
                format!("Deleted agent {agent} of game {game} from {origin}."),
                receipt,
            ))
        }
        RemoteCommand::Serve {
            wasm_metering,
            bind,
            store,
            public_url,
            admin_url,
        } => {
            let listener = tokio::net::TcpListener::bind(bind)
                .await
                .with_context(|| format!("binding deployment host to {bind}"))?;
            let bind = listener.local_addr()?;
            let use_local_dashboard = bind.ip().is_loopback() && public_url.is_none();
            let public_url = public_url.unwrap_or_else(|| format!("http://{bind}"));
            let admin_url = admin_url.or_else(|| env::var("PARLANDO_ADMIN_URL").ok());
            let admin_url = admin_url.or_else(|| {
                use_local_dashboard.then(|| format!("http://localhost:{}", bind.port()))
            });
            let store = std::path::absolute(store)?;
            let store_display = store.display().to_string();
            let options = HostOptions { store, public_url };
            let dashboard_url = admin_url
                .as_ref()
                .map(|origin| format!("{}/", origin.trim_end_matches('/')));
            let ready = || {
                eprintln!("Parlando deployment host listening on {bind}\nStore: {store_display}");
                if let Some(url) = &dashboard_url {
                    eprintln!("Administrator dashboard: {url}");
                } else {
                    eprintln!("Set --admin-url to enable dashboard sign-in and game uploads.");
                }
            };
            deployment::serve_on_listener(listener, options, admin_url, wasm_metering, ready)
                .await?;
            Ok(Report::new(
                format!("Deployment host on {bind} stopped."),
                json!({"status": "stopped", "bind": bind}),
            ))
        }
    }
}
