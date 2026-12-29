// Where every binary mode fans out: the two processes, the HTTP door, and the one-shot queries.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use anyhow::Context;

use mypi::cli::Cli;
use mypi::ipc::endpoint::{self, Endpoint, Kind};
use mypi::ipc::server;
use mypi::platform::proc;
use mypi::platform::time;
use mypi::server::api::Api;
use mypi::server::config::{
    Config, KEY_CONFIG_SERVER_PLATFORM_HOME, KEY_CONFIG_SERVER_PLATFORM_IPC,
    KEY_CONFIG_SERVER_PLATFORM_TIMEZONE,
};
use mypi::server::storage;
use mypi::ui::bridge;
use mypi::ui::orchestra;
use mypi::ui::tui;

fn main() -> anyhow::Result<()> {
    let cli = Cli::parse(std::env::args().skip(1))?;
    if let Some(selected) = cli.bench {
        return mypi::bench::run(selected, cli.rate);
    }
    let db = match &cli.db {
        Some(p) => resolve_db_path(p)?,
        None => storage::default_path(),
    };

    if cli.server {
        return run_server(&db);
    }
    let cfg = Config::load()?;
    init_time(&cfg);
    init_home(&cfg);
    if let Some(path) = &cli.conduct {
        return run_orchestra(path, &cli);
    }
    if let Some(acp_target) = &cli.acp {
        return match acp_target {
            Some(acp_cmd) => run_acp_client(acp_cmd, cfg, &cli),
            None => run_acp_server(&Endpoint::file_path(&db), &db),
        };
    }
    let file = Endpoint::file_path(&db);
    if cli.bridge {
        return run_bridge(&cfg, &cli, &file, &db);
    }
    // A leftover endpoint file whose server is gone is no reason to refuse to start.
    if let Ok(running) = endpoint::read(&file)
        && let Ok(session) = mypi::ui::session::Session::open(running, None)
    {
        return run(session, &cli);
    }
    let endpoint = spawn_server(&file, &db)?;
    let session = mypi::ui::session::Session::open(endpoint, None)?;
    run(session, &cli)
}

fn resolve_db_path(path: &Path) -> anyhow::Result<PathBuf> {
    if path.is_absolute() {
        Ok(path.to_path_buf())
    } else {
        Ok(std::env::current_dir()?.join(path))
    }
}

// The server this endpoint file names, started when nobody answers there yet.
fn ensure_server(file: &Path, db: &Path) -> anyhow::Result<Endpoint> {
    if let Ok(running) = endpoint::read(file) {
        return Ok(running);
    }
    spawn_server(file, db)
}

// The server is a background child: it takes no terminal, prints nothing, and leaves with the last front end.
fn spawn_server(file: &Path, db: &Path) -> anyhow::Result<Endpoint> {
    if let Some(parent) = db.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent)
            .with_context(|| format!("cannot create db directory {}", parent.display()))?;
    }
    let mut cmd = std::process::Command::new(std::env::current_exe()?);
    cmd.arg("--server")
        .arg("--db")
        .arg(db)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    proc::Process::spawn_detached(proc::Origin::Frontend, &mut cmd)
        .context("cannot start the server")?;
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        if let Ok(endpoint) = endpoint::read(file) {
            return Ok(endpoint);
        }
        if Instant::now() >= deadline {
            anyhow::bail!("the server did not answer at {}", file.display());
        }
        std::thread::sleep(Duration::from_millis(25));
    }
}

// A server has no terminal to complain on: its last words land beside the launch directory.
fn log_panics(dir: PathBuf) {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        use std::io::Write;
        let backtrace = std::backtrace::Backtrace::force_capture();
        let stamp = time::now_stamp();
        if let Ok(mut file) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(dir.join("mypi-server.log"))
        {
            let _ = writeln!(file, "{stamp} {info}\n{backtrace}\n");
        }
        previous(info);
    }));
}

// `mypi --server`: the server alone.
fn run_server(db: &Path) -> anyhow::Result<()> {
    mypi::platform::mem::tune();
    if let Ok(cwd) = std::env::current_dir() {
        log_panics(cwd);
    }
    let cfg = Config::load()?;
    let Some(claim) = server::claim(db)? else {
        anyhow::bail!("another mypi owns {}", db.display());
    };
    init_time(&cfg);
    init_home(&cfg);
    let endpoint = Endpoint::for_db(db, ipc_kind(&cfg)?);
    let served = server::run(Api::open(db.to_path_buf(), cfg)?, db, endpoint, claim);
    #[cfg(feature = "browser")]
    mypi::browser::shutdown();
    served
}

// `mypi bridge [--lan]`: the HTTP door for every front end that is not this terminal. The list of
// adapters is the global one and nothing else: a bridge with no list serves nobody, so it refuses
// to start rather than guess.
fn run_bridge(cfg: &Config, cli: &Cli, file: &Path, db: &Path) -> anyhow::Result<()> {
    mypi::platform::mem::tune();
    let root = cfg
        .paths()
        .global_root()
        .context("no global config directory to read adapters.yml from")?
        .to_path_buf();
    let manifest =
        bridge::Manifest::load(&root.join(bridge::FILE)).context("the bridge cannot start")?;
    let webui = bridge::Webui::open(&root);
    let endpoint = ensure_server(file, db)?;
    bridge::run(bridge::Options {
        endpoint,
        manifest,
        webui,
        lan: cli.lan,
    })
}

// `mypi acp [--db <path>]`: serve MyPi as a standard ACP v1 stdio agent over the local IPC server.
fn run_acp_server(file: &Path, db: &Path) -> anyhow::Result<()> {
    mypi::platform::mem::tune();
    let endpoint = ensure_server(file, db)?;
    mypi::acp::server::run(endpoint)
}

// `mypi acp "<cmd>" [--bridge [--lan]]`: drive an external ACP agent through MyPi's TUI or WebUI.
fn run_acp_client(command: &str, cfg: Config, cli: &Cli) -> anyhow::Result<()> {
    mypi::platform::mem::tune();
    let cwd = std::env::current_dir().context("cannot read the current directory")?;
    let kind = ipc_kind(&cfg)?;
    let root = cfg
        .paths()
        .global_root()
        .map(Path::to_path_buf);
    let acp_server = mypi::acp::client::start(command, &cwd, cfg, kind)?;
    if cli.bridge {
        let root = root.context("no global config directory to read adapters.yml from")?;
        let manifest =
            bridge::Manifest::load(&root.join(bridge::FILE)).context("the bridge cannot start")?;
        let webui = bridge::Webui::open(&root);
        let res = bridge::run(bridge::Options {
            endpoint: acp_server.endpoint().clone(),
            manifest,
            webui,
            lan: cli.lan,
        });
        drop(acp_server);
        return res;
    }
    let session = mypi::ui::session::Session::open(acp_server.endpoint().clone(), None)?;
    let res = run(session, cli);
    drop(acp_server);
    res
}

// `mypi conduct <name>.orchestrator.yml [--web] [--resume [dir]] [--db <path>]`: conduct a multi-role experiment over IPC.
fn run_orchestra(path: &Path, cli: &Cli) -> anyhow::Result<()> {
    mypi::platform::mem::tune();
    let resuming = cli.resume || cli.resume_dir.is_some();
    let out_dir = orchestra::prepare(path, cli.resume_dir.clone(), resuming)?;
    let db = match &cli.db {
        Some(p) => resolve_db_path(p)?,
        None => out_dir.join("history.db"),
    };
    let file = Endpoint::file_path(&db);
    let endpoint = ensure_server(&file, &db)?;
    orchestra::conduct(
        endpoint,
        path,
        out_dir,
        orchestra::Options {
            web: cli.web,
            resuming,
        },
    )
}

// The endpoint kind this process asks for; a name this platform does not take stops the start.
fn ipc_kind(cfg: &Config) -> anyhow::Result<Kind> {
    let name = cfg.get(KEY_CONFIG_SERVER_PLATFORM_IPC);
    Kind::from_name(name.trim()).ok_or_else(|| {
        anyhow::anyhow!(
            "config.server.platform.ipc: `{name}` is not one of {}",
            Kind::NAMES.join(", ")
        )
    })
}

// The time zone by name; an unset key leaves the system's.
fn init_time(cfg: &Config) {
    let zone = cfg.get(KEY_CONFIG_SERVER_PLATFORM_TIMEZONE);
    time::init(zone.as_deref());
}

// What `~` stands for: the configured directory, else nothing and the platform's own home answers.
fn init_home(cfg: &Config) {
    let named = cfg.get(KEY_CONFIG_SERVER_PLATFORM_HOME);
    let named = named
        .as_deref()
        .map(str::trim)
        .filter(|path| !path.is_empty())
        .map(PathBuf::from);
    mypi::platform::env::anchor(named);
}

// The front end on an open connection: read the launch directory, pick the first zone, go.
fn run(session: mypi::ui::session::Session, cli: &Cli) -> anyhow::Result<()> {
    mypi::platform::mem::tune();
    let cwd = std::env::current_dir().context("cannot read the current directory")?;
    let model = cli.model.clone();
    let startup = if let Some(id) = cli.attach {
        tui::app::Startup::attach(cwd, id, model)
    } else if cli.resume {
        let mut startup = tui::app::Startup::resume(cwd);
        startup.model = model;
        startup
    } else {
        tui::app::Startup::main(cwd, model)
    };
    tui::run(std::sync::Arc::new(session), startup)
}
