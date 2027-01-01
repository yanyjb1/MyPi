// CLI argument parsing, hand-rolled: the shapes a command line can take are `USAGE` below.

use std::path::PathBuf;

// Parsed command line.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Cli {
    // Run the server alone (--server).
    pub server: bool,
    pub attach: Option<i64>,
    // Conduct an orchestrator experiment file (`mypi conduct <name>.orchestrator.yml` or `.orch.yml`).
    pub conduct: Option<PathBuf>,
    // Open the built-in web UI when conducting an experiment (`--web`).
    pub web: bool,
    // Resume directory for `conduct --resume <dir>`.
    pub resume_dir: Option<PathBuf>,
    // Open the resume picker immediately (--resume), or resume default run dir with `conduct`.
    pub resume: bool,
    // Model override for this session (`provider:id`).
    pub model: Option<String>,
    // Custom SQLite session database path (`--db <path>`).
    pub db: Option<PathBuf>,
    // Serve the HTTP door and the webui instead of the terminal (--bridge).
    pub bridge: bool,
    // Let that door be reached from the local network (--lan).
    pub lan: bool,
    // ACP mode: `Some(None)` serves ACP over stdio; `Some(Some(cmd))` drives an external ACP agent command.
    #[cfg(feature = "acp")]
    pub acp: Option<Option<String>>,
    // Run the benchmark suite: None = not requested, Some(None) = both halves, Some(Some(name)) = one half.
    pub bench: Option<Option<String>>,
    // Load multiplier for `--bench` (default 1); scales both TUI milestones and orchestra roles/concurrency.
    pub rate: usize,
}

const USAGE: &str = "\
mypi — coding agent (server + front end)

Usage:
  mypi [options]                            the whole product: a server if none is running,
                                            then a front end on this terminal
  mypi attach <id>                          attach the front end to a stored session
  mypi conduct <file> [--web] [--resume [dir]]
                                            conduct an experiment (<name>.orchestrator.yml / .orch.yml)
  mypi acp [cmd]                            (requires --features acp) with no cmd: serve MyPi as an
                                            ACP v1 stdio agent; with cmd: drive an external ACP agent
  mypi --server                             run the server alone (it exits when the last
                                            front end is gone)
  mypi --bridge [--lan]                     run the HTTP door for other front ends: the
                                            webui is there the moment one connects

Options:
  -h, --help          Print this help and exit
  -V, --version       Print version and exit
  --resume [dir]      Open the session-resume picker, or with `conduct`, resume a paused run
  --model <p:id>      Session model override (provider:id, not persisted)
  --db <path>         Use a separate SQLite database (default for `conduct`: runs/<name>/history.db)
  --web               With `conduct`: serve a local web UI for watching and human turns
  --lan               With `--bridge`: listen to the local network, not just this machine
  --bench [tui|orch]  Run the performance benchmark: both halves by default, or just one
  --rate <n>          With `--bench`: integer load multiplier (default 1 = the baseline run)
  --licenses          Print the bundled third-party licenses and exit

Configuration: ~/.config/mypi/{config.yaml, models.yml, adapters.yml}, seeded on
               the first start and yours afterwards
Sessions:      ~/.local/share/mypi/history.db
Bridge:        ~/.config/mypi/adapters.yml lists the front ends the door serves
Server socket: $XDG_RUNTIME_DIR/mypi-<hash>.sock (one per database)";

// License texts compiled into the binary: our own and the bundled third-party notice.
const LICENSE: &str = include_str!("../LICENSE");
const THIRD_PARTY: &str = include_str!("../docs/THIRD_PARTY_LICENSES.txt");

impl Cli {
    // Parse argv (excluding argv[0]); an unknown flag or a stray word is an error, so a typo like
    // `--resune` is said out loud instead of silently ignored.
    pub fn parse<I: IntoIterator<Item = String>>(args: I) -> anyhow::Result<Self> {
        let mut cli = Cli::default();
        let mut it = args.into_iter().peekable();
        while let Some(a) = it.next() {
            match a.as_str() {
                "-h" | "--help" => {
                    println!("{USAGE}");
                    std::process::exit(0);
                }
                "-V" | "--version" => {
                    match option_env!("MYPI_GIT_HASH") {
                        Some(hash) => println!("mypi {}+{hash}", env!("CARGO_PKG_VERSION")),
                        None => println!("mypi {}", env!("CARGO_PKG_VERSION")),
                    }
                    std::process::exit(0);
                }
                "--licenses" => {
                    println!("mypi is licensed under the Apache License 2.0.\n");
                    println!("{LICENSE}\n");
                    println!("{THIRD_PARTY}");
                    std::process::exit(0);
                }
                "--server" => cli.server = true,
                "--resume" => {
                    cli.resume = true;
                    if cli.conduct.is_some()
                        && it.peek().is_some_and(|next| !next.starts_with('-'))
                        && let Some(dir) = it.next()
                    {
                        cli.resume_dir = Some(PathBuf::from(dir));
                    }
                }
                "--lan" => cli.lan = true,
                #[cfg(feature = "acp")]
                "acp" => {
                    if it.peek().is_some_and(|next| !next.starts_with('-')) {
                        cli.acp = Some(Some(it.next().unwrap()));
                    } else {
                        cli.acp = Some(None);
                    }
                }
                "--bridge" => cli.bridge = true,
                "--web" => cli.web = true,
                "--bench" => {
                    cli.bench = Some(cli.bench.take().flatten());
                    if it.peek().is_some_and(|next| !next.starts_with('-')) {
                        cli.bench = Some(Some(it.next().unwrap()));
                    }
                }
                "--rate" => {
                    let v = it
                        .next()
                        .ok_or_else(|| anyhow::anyhow!("--rate needs a value: --rate <n>"))?;
                    let n = v.parse::<usize>().map_err(|_| {
                        anyhow::anyhow!("--rate expects a positive integer, got `{v}`")
                    })?;
                    if n == 0 {
                        anyhow::bail!("--rate must be at least 1, got `{v}`");
                    }
                    cli.rate = n;
                }
                "--model" => {
                    let v = it.next().ok_or_else(|| {
                        anyhow::anyhow!("--model needs a value: --model <provider:id>")
                    })?;
                    if !v.contains(':') {
                        anyhow::bail!("--model expects <provider>:<id>, got `{v}`");
                    }
                    cli.model = Some(v);
                }
                "--db" => {
                    let v = it
                        .next()
                        .ok_or_else(|| anyhow::anyhow!("--db needs a file path: --db <path>"))?;
                    cli.db = Some(PathBuf::from(v));
                }
                "attach" => {
                    let v = it.next().ok_or_else(|| {
                        anyhow::anyhow!("attach needs a session id: mypi attach <id>")
                    })?;
                    cli.attach = Some(v.parse().map_err(|_| {
                        anyhow::anyhow!("attach expects a numeric session id, got `{v}`")
                    })?);
                }
                "conduct" => {
                    let v = it.next().ok_or_else(|| {
                        anyhow::anyhow!(
                            "conduct needs an experiment file: mypi conduct <name>.orchestrator.yml"
                        )
                    })?;
                    cli.conduct = Some(PathBuf::from(v));
                }
                other => anyhow::bail!("unknown argument `{other}` — see `mypi --help`"),
            }
        }
        if cli.rate == 0 {
            cli.rate = 1;
        }
        Ok(cli)
    }
}
