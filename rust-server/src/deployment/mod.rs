//! Hosts each deployed game with its own current build and research database.

mod accounts;
pub mod credentials;
mod dashboard;
mod package;

use std::{
    collections::{BTreeMap, HashMap},
    fs::{self, File, OpenOptions},
    io::Write as _,
    net::SocketAddr,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    },
    time::Duration,
};

use anyhow::{bail, ensure, Context, Result};
use axum::{
    body::to_bytes,
    extract::{Path as RoutePath, Request, State},
    http::{header::CONTENT_TYPE, Method, StatusCode},
    response::{IntoResponse, Redirect, Response},
    routing::{delete, get, put},
    Json, Router,
};
use fs2::FileExt;
pub use package::{
    check_agent_package, check_archive, is_agent_package, load_agent_package, read_package_bytes,
    validate_agent_id, write_agent_archive, write_package_archive, Deployment,
    UPLOAD_LIMIT as PACKAGE_ZIP_LIMIT,
};
use package::{
    recover_build, validate_id, validate_revision, AgentManifest, Package, PackageManifest,
    UPLOAD_LIMIT,
};
use serde::Serialize;
use serde_json::json;
use tokio::sync::{Mutex, OwnedSemaphorePermit, RwLock, Semaphore};

use crate::{
    component::{LoadedGame, WasmMetering},
    storage::{migrate_databases, MigrationProgress},
    GameMetadata,
};

const PACKAGE_CONTENT_TYPE: &str = "application/zip";
const AGENT_PINS_FILE: &str = ".agent-pins.json";
/// File name of each game's research database inside its `games/<id>/` directory.
const GAME_DATABASE: &str = "game.sqlite";

/// Records the exact compatible policy revision registered for each agent ID.
type AgentPins = BTreeMap<String, String>;

/// One installed agent that a game build cannot load, with the reason.
#[derive(Clone, Debug, Serialize, serde::Deserialize)]
pub struct IncompatibleAgent {
    /// Agent ID within its game.
    pub id: String,
    /// Display name from the installed manifest, when it is still readable.
    pub name: Option<String>,
    /// Why the agent cannot run on the game build.
    pub error: String,
}

/// Reports every installed agent that cannot run on a candidate game build.
/// Uploads surface it as a `409 Conflict` listing the agents so that a client can offer to
/// delete them and retry with `delete_incompatible_agents=true`. The client functions in this
/// module return the same error, which callers can recover with `anyhow::Error::downcast_ref`.
#[derive(Debug)]
pub struct IncompatibleAgents(pub Vec<IncompatibleAgent>);

impl std::fmt::Display for IncompatibleAgents {
    /// Lists each agent and why it cannot run.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "installed agents are incompatible with this game: ")?;
        for (index, agent) in self.0.iter().enumerate() {
            if index > 0 {
                write!(f, "; ")?;
            }
            write!(f, "{} ({})", agent.id, agent.error)?;
        }
        Ok(())
    }
}

impl std::error::Error for IncompatibleAgents {}

/// Names the storage and authority configuration of one long-running deployment host.
pub struct HostOptions {
    /// Directory containing current packages and one research database per game.
    pub store: PathBuf,
    /// External HTTPS origin. Loopback origins can use HTTP for local installation tests.
    pub public_url: String,
}

/// Public package metadata for one policy pinned to the currently hosted game build.
#[derive(Serialize)]
struct HostedAgent {
    id: String,
    name: String,
    version: semver::Version,
    revision: String,
}

/// Describes a stored game that the host keeps offline because its build failed to restore.
/// The name and version come from the stored manifest when it is still readable.
#[derive(Serialize)]
struct DisabledGame {
    id: String,
    name: Option<String>,
    version: Option<semver::Version>,
    error: String,
}

/// Owns the current runtime for one deployed game.
struct HostedGame {
    deployment: Deployment,
    agents: Vec<HostedAgent>,
    build: PathBuf,
    runtime: crate::app::HostedRuntime,
    websocket_upgrades: Arc<AtomicUsize>,
}

/// Keeps asynchronous WebSocket upgrades visible to the host after HTTP dispatch returns.
pub(crate) struct UpgradeLease(Arc<AtomicUsize>);

impl UpgradeLease {
    /// Marks an upgrade as pending before it reaches the underlying game route.
    fn new(upgrades: &Arc<AtomicUsize>) -> Arc<Self> {
        upgrades.fetch_add(1, Ordering::Relaxed);
        Arc::new(Self(upgrades.clone()))
    }
}

impl Drop for UpgradeLease {
    /// Releases the upgrade when Axum drops the callback or the socket task finishes.
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::Release);
    }
}

/// Coordinates game operations while owning the exclusive deployment-store lease.
struct Host {
    wasm_metering: WasmMetering,
    store: PathBuf,
    public_url: String,
    dashboard: Option<dashboard::Dashboard>,
    games: RwLock<HashMap<String, Arc<RwLock<HostedGame>>>>,
    // Stored games whose committed build failed to restore at startup, with the reason.
    // They stay offline, keep their package and research data, and return to service when
    // an upload of the same game ID installs a build this host can load.
    disabled: RwLock<BTreeMap<String, DisabledGame>>,
    // Only upload operations insert into the game map. Requests synchronize
    // against the selected game's lock and do not need this publication lock.
    publication_lock: Mutex<()>,
    uploads: Arc<Semaphore>,
    _store_lock: File,
}

type HttpResult<T> = std::result::Result<T, (StatusCode, String)>;

/// Runs a deployment host and restores every deployed game before it accepts traffic.
pub async fn serve(address: SocketAddr, options: HostOptions) -> Result<()> {
    serve_configured(address, options, None, WasmMetering::Fuel).await
}

/// Runs a deployment host with named accounts on the configured dashboard origin.
///
/// Use the public origin for trusted games or a separate hostname to isolate game scripts.
/// Route the configured origins to this listener and preserve the original HTTP authority.
pub async fn serve_with_dashboard(
    address: SocketAddr,
    options: HostOptions,
    admin_url: String,
) -> Result<()> {
    serve_configured(address, options, Some(admin_url), WasmMetering::Fuel).await
}

/// Starts a deployment host with an operator-selected guest execution budget.
/// The policy covers upload validation, new game builds, and restored builds.
/// An optional administrator origin enables the browser dashboard.
pub async fn serve_configured(
    address: SocketAddr,
    options: HostOptions,
    admin_url: Option<String>,
    wasm_metering: WasmMetering,
) -> Result<()> {
    let listener = tokio::net::TcpListener::bind(address).await?;
    serve_on_listener(listener, options, admin_url, wasm_metering, || {}).await
}

/// Serves a deployment host on an already bound TCP listener. This allows callers to use
/// the assigned port in public URLs.
///
/// The host starts answering immediately. It first upgrades every game's research database to
/// the current schema and then restores the stored games; until both finish, `/` shows a
/// progress page, `/health` succeeds, and every other route answers `503`. The readiness
/// callback runs once the host serves its full routes.
pub async fn serve_on_listener(
    listener: tokio::net::TcpListener,
    options: HostOptions,
    admin_url: Option<String>,
    wasm_metering: WasmMetering,
    on_ready: impl FnOnce(),
) -> Result<()> {
    let public_url = checked_origin(&options.public_url)?;
    fs::create_dir_all(&options.store)?;
    let store = options.store.canonicalize()?;
    let lock = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(store.join(".host.lock"))?;
    FileExt::try_lock_exclusive(&lock).context("another deployment host is using this store")?;
    let address = listener.local_addr()?;
    let progress = Arc::new(MigrationProgress::default());
    let startup_progress = progress.clone();
    let startup = async move {
        let migration_failures = migrate_game_databases(&store, &startup_progress).await?;
        let dashboard = match admin_url {
            Some(origin) => Some(dashboard::Dashboard::open(&store, &public_url, &origin).await?),
            None => None,
        };
        let mut host = Host {
            wasm_metering,
            store,
            public_url,
            dashboard,
            games: RwLock::new(HashMap::new()),
            disabled: RwLock::new(BTreeMap::new()),
            publication_lock: Mutex::new(()),
            uploads: Arc::new(Semaphore::new(2)),
            _store_lock: lock,
        };
        host.load_games(migration_failures).await?;
        tracing::info!(%address, "started Parlando deployment host");
        Ok(Router::new()
            .route("/health", get(|| async { Json(json!({"status":"ok"})) }))
            .route("/api/hosting/packages", put(dashboard_upload))
            .route("/api/hosting/packages/:game", put(upload).delete(delete_game))
            .route(
                "/api/hosting/packages/:game/agents/:agent",
                delete(delete_agent),
            )
            .merge(dashboard::routes())
            .fallback(dispatch)
            .with_state(Arc::new(host)))
    };
    crate::startup_gate::serve_after_startup(listener, progress, startup, on_ready).await
}

/// Upgrades the research database of every stored game to the current schema.
///
/// Returns the reason for each game whose database could not be upgraded, keyed by game ID.
/// The host keeps such a game offline and serves every other game.
async fn migrate_game_databases(
    store: &Path,
    progress: &MigrationProgress,
) -> Result<BTreeMap<String, anyhow::Error>> {
    let games = store.join("games");
    let mut databases = Vec::new();
    if games.is_dir() {
        for entry in fs::read_dir(&games)? {
            let entry = entry?;
            let database = entry.path().join(GAME_DATABASE);
            if database.is_file() {
                let id = entry.file_name().to_string_lossy().into_owned();
                databases.push((id, database));
            }
        }
    }
    databases.sort();
    Ok(migrate_databases(databases, progress).await)
}

impl Host {
    /// Restores each game's committed build before serving requests.
    ///
    /// A store-level inconsistency (legacy layout, invalid directory names, a missing current
    /// build) stops startup. A game whose build loads but no longer runs on this host, such as
    /// a component compiled against an older game ABI, or whose research database could not
    /// be upgraded (listed in `migration_failures`), is disabled instead so that the host and
    /// every other game stay available.
    async fn load_games(
        &mut self,
        mut migration_failures: BTreeMap<String, anyhow::Error>,
    ) -> Result<()> {
        for path in [
            self.store.join("selections"),
            self.store.join("experiments"),
        ] {
            if path.exists() {
                ensure!(
                    fs::read_dir(path)?.next().is_none(),
                    "the deployment store contains legacy experiments and requires offline conversion"
                );
            }
        }
        let packages = self.store.join("packages");
        fs::create_dir_all(&packages)?;
        fs::create_dir_all(self.store.join("games"))?;
        File::open(&self.store)?.sync_all()?;
        for entry in fs::read_dir(packages)? {
            let entry = entry?;
            let id = entry.file_name();
            let id = id.to_str().context("invalid stored game ID")?;
            validate_hosted_game_id(id)?;
            let Some((revision, build)) = recover_build(&entry.path())? else {
                continue;
            };
            let restored = match migration_failures.remove(id) {
                Some(error) => Err(error.context("upgrading the research database")),
                None => self.restore_game(id, revision, build.clone()).await,
            };
            match restored {
                Ok(game) => {
                    self.games
                        .get_mut()
                        .insert(id.to_owned(), Arc::new(RwLock::new(game)));
                }
                Err(error) => {
                    // Store-relative paths keep the dashboard message readable.
                    let error =
                        format!("{error:#}").replace(&format!("{}/", self.store.display()), "");
                    tracing::error!(game = id, %error, "disabled hosted game that failed to restore");
                    let manifest = PackageManifest::read(&build).ok();
                    self.disabled.get_mut().insert(
                        id.to_owned(),
                        DisabledGame {
                            id: id.to_owned(),
                            name: manifest.as_ref().map(|m| m.name().to_owned()),
                            version: manifest.as_ref().map(|m| m.version().clone()),
                            error,
                        },
                    );
                }
            }
        }
        Ok(())
    }

    /// Opens one committed build and closes runs that the previous process left unfinished.
    async fn restore_game(&self, id: &str, revision: String, build: PathBuf) -> Result<HostedGame> {
        let game = self.build_game(id, revision, build, None).await?;
        game.runtime.recover_interrupted().await?;
        Ok(game)
    }

    /// Locates the durable game data independently of the installed build.
    fn game_directory(&self, id: &str) -> PathBuf {
        self.store.join("games").join(id)
    }

    /// Opens the prepared game build with its stable database and registered policies.
    /// An uploaded policy supplies its bytes directly until the replacement runtime validates.
    async fn build_game(
        &self,
        id: &str,
        revision: String,
        build: PathBuf,
        candidate: Option<(AgentPins, Option<Arc<Package>>)>,
    ) -> Result<HostedGame> {
        Ok(self
            .build_game_with(id, revision, build, candidate, false)
            .await?
            .0)
    }

    /// Like `build_game`, but with `drop_incompatible` an installed agent that cannot load is left
    /// out of the runtime and reported in the second result instead of failing the build.
    /// Without it, every such agent is reported together in an `IncompatibleAgents` error.
    /// The caller must remove dropped agents from the build's pins before publishing it.
    async fn build_game_with(
        &self,
        id: &str,
        revision: String,
        build: PathBuf,
        candidate: Option<(AgentPins, Option<Arc<Package>>)>,
        drop_incompatible: bool,
    ) -> Result<(HostedGame, Vec<IncompatibleAgent>)> {
        let metering = self.wasm_metering;
        let package_revision = revision.clone();
        let store = self.store.clone();
        let game_id = id.to_owned();
        let directory = build.clone();
        let (loaded_game, metadata, agents, policies, client_dist, incompatible) =
            tokio::task::spawn_blocking(move || {
                let manifest = PackageManifest::read(&directory).context("opening game package")?;
                let (loaded_game, metadata) =
                    manifest.load(&directory, &package_revision, metering)?;
                let (pins, candidate) = match candidate {
                    Some((pins, package)) => (pins, package),
                    None => (read_agent_pins(&directory)?, None),
                };
                let mut agents = Vec::with_capacity(pins.len());
                let mut policies = Vec::with_capacity(pins.len());
                let mut incompatible = Vec::new();
                for (id, revision) in pins {
                    validate_agent_id(&id)?;
                    validate_revision(&revision)?;
                    if let Some(package) = candidate
                        .as_ref()
                        .filter(|p| p.agent_id() == Some(id.as_str()))
                    {
                        // The uploaded policy must run; its failure is the caller's error.
                        let manifest = package
                            .agent_manifest()
                            .context("expected an agent package")?;
                        let factory = package.load_agent(&loaded_game, &game_id, metering)?;
                        policies.push(HostedAgent {
                            id,
                            revision,
                            name: manifest.name.clone(),
                            version: manifest.version.clone(),
                        });
                        agents.push(factory);
                        continue;
                    }
                    let path = store
                        .join("agents")
                        .join(&game_id)
                        .join(&id)
                        .join(&revision);
                    let installed = AgentManifest::read(&path);
                    let loaded = installed.as_ref().map_err(|e| anyhow::anyhow!("{e:#}")).and_then(
                        |manifest| {
                            manifest
                                .load(&path, &loaded_game, &game_id, &id, metering)
                                .map_err(|e| anyhow::anyhow!("{e:#}"))
                        },
                    );
                    match (installed, loaded) {
                        (Ok(manifest), Ok(factory)) => {
                            policies.push(HostedAgent {
                                id,
                                revision,
                                name: manifest.name.clone(),
                                version: manifest.version.clone(),
                            });
                            agents.push(factory);
                        }
                        (installed, Err(error)) => incompatible.push(IncompatibleAgent {
                            name: installed.ok().map(|manifest| manifest.name),
                            id,
                            error: format!("{error:#}").replace(&format!("{}/", store.display()), ""),
                        }),
                        (Err(_), Ok(_)) => unreachable!("a failed manifest read cannot load"),
                    }
                }
                if !drop_incompatible && !incompatible.is_empty() {
                    return Err(IncompatibleAgents(incompatible).into());
                }
                Ok::<_, anyhow::Error>((
                    loaded_game,
                    metadata,
                    agents,
                    policies,
                    manifest.client(&directory),
                    incompatible,
                ))
            })
            .await??;
        ensure!(metadata.id == id, "installed package has the wrong game ID");
        let deployment = Deployment {
            game: id.to_owned(),
            agent: None,
            name: metadata.name.clone(),
            version: metadata.version.clone(),
            revision,
            component_sha256: loaded_game.digest().to_owned(),
            removed_agents: Vec::new(),
        };
        let game_directory = self.game_directory(id);
        fs::create_dir_all(&game_directory)?;
        File::open(self.store.join("games"))?.sync_all()?;
        let database = game_directory.join(GAME_DATABASE);
        let database = database
            .to_str()
            .context("hosted database path is not UTF-8")?;
        ensure!(
            !database.contains(['?', '%']),
            "hosted database path cannot contain ? or %"
        );
        let runtime = crate::app::build_hosted_game(
            loaded_game,
            metadata,
            &format!("sqlite:///{database}"),
            &format!("{}/{id}", self.public_url),
            client_dist.as_deref().map(Path::new),
            agents,
        )
        .await?;
        File::open(&game_directory)?.sync_all()?;
        Ok((
            HostedGame {
                deployment,
                agents: policies,
                build,
                runtime,
                websocket_upgrades: Arc::new(AtomicUsize::new(0)),
            },
            incompatible,
        ))
    }

    /// Answers a request for a game without a running build. A disabled game reports that it is
    /// temporarily unavailable without exposing the restore error, which only signed-in
    /// dashboard users see.
    async fn missing_game(&self, id: &str) -> (StatusCode, String) {
        if self.disabled.read().await.contains_key(id) {
            (
                StatusCode::SERVICE_UNAVAILABLE,
                "this game is temporarily unavailable".to_owned(),
            )
        } else {
            not_found()
        }
    }

    /// Looks up the stable lock that owns dispatch and lifecycle changes for one game.
    async fn game(&self, id: &str) -> Option<Arc<RwLock<HostedGame>>> {
        self.games.read().await.get(id).cloned()
    }
}

/// Verifies the scope before reading a bounded upload or performing Wasm compilation.
async fn upload(
    State(host): State<Arc<Host>>,
    RoutePath(game): RoutePath<String>,
    request: Request,
) -> HttpResult<Json<Deployment>> {
    let (parts, body) = request.into_parts();
    let actor = dashboard::management_actor(&host, &parts).await?;
    validate_hosted_game_id(&game).map_err(bad_request)?;
    let delete_incompatible = query_flag(&parts.uri, "delete_incompatible_agents");
    let request = Request::from_parts(parts, body);
    dashboard::audited(&host, &actor, "upload", &game, async {
        let (package, permit) = read_upload(&host, request).await?;
        if package.game() != game {
            return Err(bad_request("package game ID does not match upload scope"));
        }
        install_upload(host.clone(), package, permit, delete_incompatible).await
    })
    .await
}

/// Authorizes a dashboard session and installs the archive in its declared game scope.
async fn dashboard_upload(
    State(host): State<Arc<Host>>,
    request: Request,
) -> HttpResult<Json<Deployment>> {
    let (parts, body) = request.into_parts();
    let actor = dashboard::management_actor(&host, &parts).await?;
    let delete_incompatible = query_flag(&parts.uri, "delete_incompatible_agents");
    match read_upload(&host, Request::from_parts(parts, body)).await {
        Ok((package, permit)) => {
            let game = package.game().to_owned();
            dashboard::audited(
                &host,
                &actor,
                "upload",
                &game,
                install_upload(host.clone(), package, permit, delete_incompatible),
            )
            .await
        }
        Err(error) => {
            dashboard::audited(&host, &actor, "upload", "packages", async { Err(error) }).await
        }
    }
}

/// Bounds upload time, wire size, and concurrent decoding before handing a package to installation.
async fn read_upload(host: &Host, request: Request) -> HttpResult<(Package, OwnedSemaphorePermit)> {
    if request
        .headers()
        .get(CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .is_none_or(|value| !value.eq_ignore_ascii_case(PACKAGE_CONTENT_TYPE))
    {
        return Err((
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            "upload must have content type application/zip".to_owned(),
        ));
    }
    let permit = host.uploads.clone().try_acquire_owned().map_err(|_| {
        (
            StatusCode::SERVICE_UNAVAILABLE,
            "retry upload later".to_owned(),
        )
    })?;
    let bytes = tokio::time::timeout(
        Duration::from_secs(60),
        to_bytes(request.into_body(), UPLOAD_LIMIT),
    )
    .await
    .map_err(|_| (StatusCode::REQUEST_TIMEOUT, "upload timed out".to_owned()))?
    .map_err(|_| {
        (
            StatusCode::PAYLOAD_TOO_LARGE,
            "upload exceeds body limit or is incomplete".to_owned(),
        )
    })?;
    tokio::task::spawn_blocking(move || -> Result<_> { Ok((Package::decode(&bytes)?, permit)) })
        .await
        .map_err(internal)?
        .map_err(bad_request)
}

/// Installs a candidate only when the current game has no experiment or session in progress.
async fn install_upload(
    host: Arc<Host>,
    package: Package,
    permit: OwnedSemaphorePermit,
    delete_incompatible: bool,
) -> HttpResult<Json<Deployment>> {
    let id = package.game().to_owned();
    validate_hosted_game_id(&id).map_err(bad_request)?;
    // Finish disk and memory publication together if the upload connection closes.
    tokio::spawn(async move {
        let _permit = permit;
        let _publication = host.publication_lock.lock().await;
        let game = host.game(&id).await;
        let mut existing = match &game {
            Some(game) => Some(game.write().await),
            None => None,
        };
        if let Some(agent) = package.agent_id().map(str::to_owned) {
            let Some(current) = existing.as_mut() else {
                return Err(bad_request(match host.disabled.read().await.get(&id) {
                    Some(disabled) => format!(
                        "game {id:?} is disabled ({}); deploy a compatible game package before its agents",
                        disabled.error
                    ),
                    None => format!("deploy game {id:?} before deploying its agents"),
                }));
            };
            return install_agent(&host, current, agent, package).await;
        }
        let revision = package.revision();
        if let Some(current) = &existing {
            require_idle(current).await?;
            if current.deployment.revision == revision {
                return Ok(Json(current.deployment.clone()));
            }
            current.runtime.end_unfinished_sessions("game_replaced").await.map_err(internal)?;
        }
        let package_dir = host.store.join("packages").join(&id);
        if existing.is_some() {
            File::open(&package_dir)
                .and_then(|directory| directory.sync_all())
                .map_err(internal)?;
        }
        let pins = existing
            .as_ref()
            .map(|current| read_agent_pins(&current.build))
            .transpose()
            .map_err(internal)?
            .unwrap_or_default();
        let staged = tokio::task::spawn_blocking({
            let package_dir = package_dir.clone();
            let revision = revision.clone();
            let pins = pins.clone();
            move || package.stage(&package_dir, &revision, &pins)
        })
        .await
        .map_err(internal)?
        .map_err(internal)?;
        let (replacement, dropped) = host
            .build_game_with(
                &id,
                revision.clone(),
                staged.directory.clone(),
                None,
                delete_incompatible,
            )
            .await
            .map_err(build_error)?;
        let mut receipt = replacement.deployment.clone();
        if !dropped.is_empty() {
            // The registry of the new build must lose the agents before the build is published.
            let mut kept = pins.clone();
            for agent in &dropped {
                kept.remove(&agent.id);
                receipt.removed_agents.push(agent.id.clone());
            }
            publish_agent_pins(&staged.directory, &kept).map_err(internal)?;
        }
        let durable = staged.publish(&revision).map_err(internal)?;
        for agent in &dropped {
            remove_agent_files(&host.store, &id, &agent.id);
        }
        match &mut existing {
            Some(current) => {
                **current = replacement;
                // If the pointer flush failed, restart may see either pointer. Keep both
                // candidates recoverable until the next successful flush.
                if durable {
                    if let Err(error) = recover_build(&package_dir) {
                        tracing::warn!(%error, game = id, "could not remove replaced game build");
                    }
                }
            }
            None => {
                // A disabled game's unloadable build stays on disk until the new pointer
                // is durable; afterwards the build is pruned like any replaced build.
                if host.disabled.write().await.remove(&id).is_some() && durable {
                    if let Err(error) = recover_build(&package_dir) {
                        tracing::warn!(%error, game = id, "could not remove disabled game build");
                    }
                }
                host.games
                    .write()
                    .await
                    .insert(id, Arc::new(RwLock::new(replacement)));
            }
        }
        Ok(Json(receipt))
    })
    .await
    .map_err(internal)?
}

/// Reports whether a URL query string contains `name=true`.
fn query_flag(uri: &axum::http::Uri, name: &str) -> bool {
    uri.query()
        .is_some_and(|query| query.split('&').any(|pair| pair.split_once('=') == Some((name, "true"))))
}

/// Converts a runtime build failure into an HTTP error. Incompatible installed agents become a
/// `409 Conflict` whose JSON body lists them, so clients can offer to delete them and retry.
fn build_error(error: anyhow::Error) -> (StatusCode, String) {
    match error.downcast_ref::<IncompatibleAgents>() {
        Some(incompatible) => (
            StatusCode::CONFLICT,
            json!({"error": incompatible.to_string(), "incompatible_agents": incompatible.0})
                .to_string(),
        ),
        None => bad_request(format!("{error:#}")),
    }
}

/// Deletes every stored revision of one agent. Failure only leaves unreferenced files behind.
fn remove_agent_files(store: &Path, game: &str, agent: &str) {
    let directory = store.join("agents").join(game).join(agent);
    match fs::remove_dir_all(&directory) {
        Ok(()) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => tracing::warn!(%error, game, agent, "could not remove deleted agent files"),
    }
}

/// Deletes a deployed game (or a game disabled at startup) and its agents. The research
/// database in `games/<id>` stays on disk unless the request carries `?data=true`, so that
/// redeploying the game ID restores its participants and results.
async fn delete_game(
    State(host): State<Arc<Host>>,
    RoutePath(game): RoutePath<String>,
    request: Request,
) -> HttpResult<Json<serde_json::Value>> {
    let (parts, _) = request.into_parts();
    let actor = dashboard::management_actor(&host, &parts).await?;
    validate_hosted_game_id(&game).map_err(bad_request)?;
    let purge = query_flag(&parts.uri, "data");
    dashboard::audited(&host, &actor, "delete-game", &game, async {
        let _publication = host.publication_lock.lock().await;
        let slot = host.game(&game).await;
        if let Some(slot) = slot {
            let current = slot.write().await;
            require_idle(&current).await?;
            current
                .runtime
                .end_unfinished_sessions("game_deleted")
                .await
                .map_err(internal)?;
            host.games.write().await.remove(&game);
        } else if host.disabled.write().await.remove(&game).is_none() {
            return Err(not_found());
        }
        let mut doomed = vec![
            host.store.join("packages").join(&game),
            host.store.join("agents").join(&game),
        ];
        if purge {
            doomed.push(host.game_directory(&game));
        }
        for directory in doomed {
            match fs::remove_dir_all(&directory) {
                Ok(()) => {}
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) => return Err(internal(error)),
            }
        }
        for directory in ["packages", "agents", "games"] {
            let _ = File::open(host.store.join(directory)).and_then(|d| d.sync_all());
        }
        Ok(Json(json!({"game": game, "deleted": true, "data_deleted": purge})))
    })
    .await
}

/// Deletes one agent from a deployed game and rebuilds the game's runtime without it.
async fn delete_agent(
    State(host): State<Arc<Host>>,
    RoutePath((game, agent)): RoutePath<(String, String)>,
    request: Request,
) -> HttpResult<Json<serde_json::Value>> {
    let (parts, _) = request.into_parts();
    let actor = dashboard::management_actor(&host, &parts).await?;
    validate_hosted_game_id(&game).map_err(bad_request)?;
    validate_agent_id(&agent).map_err(bad_request)?;
    dashboard::audited(&host, &actor, "delete-agent", &format!("{game}/{agent}"), async {
        let _publication = host.publication_lock.lock().await;
        let Some(slot) = host.game(&game).await else {
            return Err(host.missing_game(&game).await);
        };
        let mut current = slot.write().await;
        let mut pins = read_agent_pins(&current.build).map_err(internal)?;
        if pins.remove(&agent).is_none() {
            return Err(not_found());
        }
        require_idle(&current).await?;
        current
            .runtime
            .end_unfinished_sessions("game_replaced")
            .await
            .map_err(internal)?;
        let replacement = host
            .build_game(
                &game,
                current.deployment.revision.clone(),
                current.build.clone(),
                Some((pins.clone(), None)),
            )
            .await
            .map_err(build_error)?;
        publish_agent_pins(&current.build, &pins).map_err(internal)?;
        *current = replacement;
        remove_agent_files(&host.store, &game, &agent);
        Ok(Json(json!({"game": game, "agent": agent, "deleted": true})))
    })
    .await
}

/// Restores policy pins owned by the current build directory.
fn read_agent_pins(build: &Path) -> Result<AgentPins> {
    match fs::read(build.join(AGENT_PINS_FILE)) {
        Ok(bytes) => Ok(serde_json::from_slice(&bytes)?),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(AgentPins::new()),
        Err(error) => Err(error.into()),
    }
}

/// Installs an immutable policy revision and replaces the current runtime's policy registry.
async fn install_agent(
    host: &Host,
    current: &mut HostedGame,
    agent: String,
    package: Package,
) -> HttpResult<Json<Deployment>> {
    let mut pins = read_agent_pins(&current.build).map_err(internal)?;
    let receipt = package.receipt();
    if pins.get(&agent) == Some(&receipt.revision) {
        return Ok(Json(receipt));
    }
    require_idle(current).await?;
    current
        .runtime
        .end_unfinished_sessions("game_replaced")
        .await
        .map_err(internal)?;
    pins.insert(agent, receipt.revision.clone());
    let package = Arc::new(package);
    let replacement = host
        .build_game(
            &current.deployment.game,
            current.deployment.revision.clone(),
            current.build.clone(),
            Some((pins.clone(), Some(package.clone()))),
        )
        .await
        .map_err(bad_request)?;
    let store = host.store.clone();
    let revision = receipt.revision.clone();
    tokio::task::spawn_blocking(move || package.install_agent(&store, &revision))
        .await
        .map_err(internal)?
        .map_err(internal)?;
    publish_agent_pins(&current.build, &pins).map_err(internal)?;
    *current = replacement;
    Ok(Json(receipt))
}

/// Publishes the complete policy registry after its files and replacement runtime are prepared.
fn publish_agent_pins(build: &Path, pins: &AgentPins) -> Result<()> {
    let temporary = build.join(".agent-pins.tmp");
    let result = (|| -> Result<()> {
        let mut file = File::create(&temporary)?;
        serde_json::to_writer(&mut file, pins)?;
        file.flush()?;
        file.sync_all()?;
        fs::rename(&temporary, build.join(AGENT_PINS_FILE))?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    result?;
    // The new registry is visible after rename even if its durability flush fails.
    if let Err(error) = File::open(build).and_then(|directory| directory.sync_all()) {
        tracing::error!(%error, "could not flush agent registry");
    }
    Ok(())
}

/// Confirms that lifecycle state and draining sessions permit replacing or retiring a runtime.
async fn require_idle(game: &HostedGame) -> HttpResult<()> {
    if let Some(reason) = game.runtime.replacement_blocker().await.map_err(internal)? {
        return Err((StatusCode::CONFLICT, reason.to_owned()));
    }
    if game.websocket_upgrades.load(Ordering::Acquire) != 0 {
        return Err((
            StatusCode::CONFLICT,
            "Participant connections are still open for this game.".to_owned(),
        ));
    }
    Ok(())
}

/// Dispatches game-scoped requests while excluding runtime replacement.
async fn dispatch(State(host): State<Arc<Host>>, request: Request) -> HttpResult<Response> {
    let (parts, body) = request.into_parts();
    let path = parts.uri.path();
    let participant_game = if let Some(path) = path.strip_prefix("/e/") {
        path.split('/')
            .next()
            .and_then(|scope| scope.split_once('~'))
            .map(|(game_id, _)| game_id)
    } else {
        path.strip_prefix("/api/admin/replays/")
            .and_then(|path| path.split_once('/'))
            .map(|(game_id, _)| game_id)
    };
    if let Some(game_id) = participant_game.map(str::to_owned) {
        return dispatch_participant(&host, &game_id, parts, body).await;
    }
    let (id, tail) = path
        .strip_prefix('/')
        .map(|rest| rest.split_once('/').unwrap_or((rest, "")))
        .ok_or_else(not_found)?;
    let Some(game) = host.game(id).await else {
        return Err(host.missing_game(id).await);
    };
    if dashboard::administrator_origin_allowed(&host, &parts)
        && (tail.is_empty() || tail.starts_with("api/admin/") || tail.starts_with("admin/assets/"))
    {
        let (actor, csrf_token) = match dashboard::game_session(&host, &parts).await {
            Ok(session) => session,
            Err((StatusCode::UNAUTHORIZED, _))
                if tail.is_empty() && parts.method == Method::GET =>
            {
                return Ok(Redirect::temporary(&format!("/?next=/{id}")).into_response());
            }
            Err(error) => return Err(error),
        };
        let action = match (parts.method.as_str(), tail) {
            ("GET" | "HEAD", tail) if tail.ends_with("/export") => Some("export"),
            ("POST", tail) if tail.ends_with("/status") => Some("intake"),
            ("POST", tail) if tail.ends_with("/config") => Some("save-experiment-config"),
            ("POST", "api/admin/experiments") => Some("create-experiment"),
            ("POST", tail) if tail.ends_with("/deletion") => Some("delete-participant-data"),
            ("POST", tail) if tail.ends_with("/replay-link") => Some("issue-replay-link"),
            (_, _) => None,
        };
        let target = id.to_owned();
        let request = Request::from_parts(parts, body);
        let host_lease = host.clone();
        let response = async {
            // A disconnected operator must not release the deployment guard while a
            // lifecycle update is still being committed by the runtime.
            tokio::spawn(async move {
                let _host_lease = host_lease;
                let game = game.read().await;
                game.runtime.dispatch_admin(request, csrf_token).await
            })
            .await
            .map_err(internal)
        };
        return match action {
            Some(action) => {
                dashboard::audited_response(&host, &actor, action, &target, response).await
            }
            None => response.await,
        };
    }
    Err(not_found())
}

/// Checks the public origin before routing participant and capability-backed replay requests.
async fn dispatch_participant(
    host: &Host,
    game_id: &str,
    parts: axum::http::request::Parts,
    body: axum::body::Body,
) -> HttpResult<Response> {
    if !dashboard::participant_origin_allowed(host, &parts) {
        return Err(not_found());
    }
    let Some(game) = host.game(game_id).await else {
        return Err(host.missing_game(game_id).await);
    };
    let game = game.read().await;
    let mut request = Request::from_parts(parts, body);
    if request
        .uri()
        .path()
        .strip_prefix("/e/")
        .and_then(|path| path.split_once('/'))
        .is_some_and(|(_, tail)| tail.starts_with("ws/"))
    {
        request
            .extensions_mut()
            .insert(UpgradeLease::new(&game.websocket_upgrades));
    }
    Ok(game.runtime.dispatch_participant(request).await)
}

/// Reserves the host's own route names while accepting normal package game identifiers.
fn validate_hosted_game_id(id: &str) -> Result<()> {
    validate_id(id)?;
    ensure!(
        !matches!(id, "admin" | "api" | "health"),
        "game ID {id:?} is reserved by the deployment host"
    );
    Ok(())
}

/// Validates a built game ZIP and sends its original bytes with a server-wide upload token.
/// This installs the current build for the archive’s game on a deployment host.
///
/// When the host cannot run its installed agents on the new game it rejects the upload with an
/// `IncompatibleAgents` error. With `delete_incompatible_agents` the host instead deletes those
/// agents and installs the game, listing them in `Deployment::removed_agents`.
pub async fn deploy(
    host: &str,
    archive: &Path,
    token: &str,
    delete_incompatible_agents: bool,
) -> Result<Deployment> {
    let path = archive.to_owned();
    let (game, bytes) = tokio::task::spawn_blocking(move || -> Result<_> {
        let (package, bytes) = Package::read_archive(&path)?;
        Ok((package.game().to_owned(), bytes))
    })
    .await??;
    let query = if delete_incompatible_agents {
        "?delete_incompatible_agents=true"
    } else {
        ""
    };
    let request = management_request(host, "PUT", &format!("packages/{game}{query}"), token)?
        .header(CONTENT_TYPE, PACKAGE_CONTENT_TYPE)
        .body(bytes);
    management_response(request).await
}

/// Reads the account credential saved for this server and uploads the supplied game archive.
pub async fn deploy_with_saved_credentials(
    host: &str,
    archive: &Path,
    delete_incompatible_agents: bool,
) -> Result<Deployment> {
    deploy(
        host,
        archive,
        &credentials::upload_token(host)?,
        delete_incompatible_agents,
    )
    .await
}

/// Deletes a deployed game and its agents from a host. Research data stays on the host
/// unless `delete_data` is set.
pub async fn delete_game_with_saved_credentials(
    host: &str,
    game: &str,
    delete_data: bool,
) -> Result<serde_json::Value> {
    validate_hosted_game_id(game)?;
    let query = if delete_data { "?data=true" } else { "" };
    control_request::<(), _>(
        host,
        "DELETE",
        &format!("packages/{game}{query}"),
        &credentials::upload_token(host)?,
        None,
    )
    .await
}

/// Deletes one agent from a deployed game on a host.
pub async fn delete_agent_with_saved_credentials(
    host: &str,
    game: &str,
    agent: &str,
) -> Result<serde_json::Value> {
    validate_hosted_game_id(game)?;
    validate_agent_id(agent)?;
    control_request::<(), _>(
        host,
        "DELETE",
        &format!("packages/{game}/agents/{agent}"),
        &credentials::upload_token(host)?,
        None,
    )
    .await
}

/// Calls a host management route without forwarding credentials to redirect targets.
pub async fn control_request<T: Serialize + ?Sized, R: serde::de::DeserializeOwned>(
    host: &str,
    method: &str,
    path: &str,
    token: &str,
    body: Option<&T>,
) -> Result<R> {
    let mut request = management_request(host, method, path, token)?;
    if let Some(body) = body {
        request = request.json(body);
    }
    management_response(request).await
}

/// Applies the shared origin, credential, redirect, and timeout rules for management requests.
fn management_request(
    host: &str,
    method: &str,
    path: &str,
    token: &str,
) -> Result<reqwest::RequestBuilder> {
    validate_token(token)?;
    let host = checked_origin(host)?;
    let client = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(Duration::from_secs(5))
        .timeout(Duration::from_secs(180))
        .build()?;
    let url = format!("{host}/api/hosting/{path}");
    Ok(client.request(method.parse()?, url).bearer_auth(token))
}

/// Decodes a management receipt or reports a host rejection with its status and detail.
async fn management_response<R: serde::de::DeserializeOwned>(
    request: reqwest::RequestBuilder,
) -> Result<R> {
    let response = request.send().await?;
    let status = response.status();
    if !status.is_success() {
        let detail = response.text().await?;
        if status == StatusCode::CONFLICT {
            #[derive(serde::Deserialize)]
            struct Rejection {
                incompatible_agents: Vec<IncompatibleAgent>,
            }
            if let Ok(rejection) = serde_json::from_str::<Rejection>(&detail) {
                return Err(IncompatibleAgents(rejection.incompatible_agents).into());
            }
        }
        bail!("deployment host returned {status}: {detail}");
    }
    Ok(response.json().await?)
}

/// Validates a bare deployment origin and restricts unencrypted connections to loopback.
pub fn checked_origin(host: &str) -> Result<String> {
    credentials::origin(host)
}

/// Validates a built ZIP and returns its declared game ID for credential resolution.
pub fn package_game(archive: &Path) -> Result<String> {
    Ok(Package::read_archive(archive)?.0.game().to_owned())
}

/// Compiles the component from a built ZIP and validates its ABI and game schema with the selected
/// Wasm metering. The returned metadata identifies the canonical package revision and component.
pub fn load_package(archive: &Path, metering: WasmMetering) -> Result<(LoadedGame, GameMetadata)> {
    load_package_bytes(&read_package_bytes(archive)?, metering)
}

/// Compiles a game directly from the supplied ZIP bytes and validates its ABI and schema with the
/// selected Wasm metering. The metadata and executable both refer to the supplied archive.
pub fn load_package_bytes(
    archive: &[u8],
    metering: WasmMetering,
) -> Result<(LoadedGame, GameMetadata)> {
    Package::decode(archive)?.load(metering)
}

/// Validates a game identifier before using it in a package filename or management URL.
pub fn validate_game_id(id: &str) -> Result<()> {
    validate_id(id)
}

/// Validates the basic format of a bearer secret before storing it or sending a request.
pub fn validate_token(token: &str) -> Result<()> {
    ensure!(
        token.len() >= 32
            && token.len() <= 256
            && token.bytes().all(|byte| byte.is_ascii_graphic()),
        "deployment tokens require 32–256 printable, non-space ASCII characters"
    );
    Ok(())
}

/// Returns a generic unknown deployment route response.
fn not_found() -> (StatusCode, String) {
    (
        StatusCode::NOT_FOUND,
        "deployment route or game not found".to_owned(),
    )
}

/// Returns input validation details to the already authenticated caller.
fn bad_request(error: impl std::fmt::Display) -> (StatusCode, String) {
    (StatusCode::BAD_REQUEST, error.to_string())
}

/// Records internal I/O failures without exposing paths or state to HTTP clients.
fn internal(error: impl std::fmt::Display) -> (StatusCode, String) {
    tracing::error!(%error, "deployment host request failed");
    (
        StatusCode::INTERNAL_SERVER_ERROR,
        "deployment host request failed".to_owned(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Creates a game research database stamped with `version`.
    async fn game_database(store: &Path, id: &str, version: i64) {
        let directory = store.join("games").join(id);
        fs::create_dir_all(&directory).unwrap();
        let url = format!("sqlite:///{}", directory.join(GAME_DATABASE).display());
        drop(
            crate::storage::SqliteExperimentStore::connect(&url)
                .await
                .unwrap(),
        );
        let pool = sqlx::SqlitePool::connect(&url).await.unwrap();
        sqlx::query("update schema_migrations set version = ?")
            .bind(version)
            .execute(&pool)
            .await
            .unwrap();
        pool.close().await;
    }

    /// Every stored game's database is upgraded; a database that cannot be upgraded is
    /// reported under its game ID without preventing the others from being upgraded.
    #[tokio::test]
    async fn host_startup_migrates_every_game_database() {
        let store = tempfile::tempdir().unwrap();
        game_database(store.path(), "older", 17).await;
        game_database(store.path(), "current", 18).await;
        game_database(store.path(), "newer", 99).await;
        fs::create_dir_all(store.path().join("games").join("without-database")).unwrap();

        let progress = MigrationProgress::default();
        let failures = migrate_game_databases(store.path(), &progress)
            .await
            .unwrap();
        assert_eq!(failures.keys().collect::<Vec<_>>(), vec!["newer"]);
        let snapshot = progress.snapshot();
        assert_eq!((snapshot.databases_total, snapshot.databases_done), (1, 1));
        let url = format!(
            "sqlite:///{}",
            store
                .path()
                .join("games/older")
                .join(GAME_DATABASE)
                .display()
        );
        crate::storage::SqliteExperimentStore::connect(&url)
            .await
            .unwrap();
    }
}
