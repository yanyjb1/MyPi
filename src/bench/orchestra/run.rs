// Parent driver for orchestra load tiers: owns the mock gateway and sampler, spawns real `mypi conduct` subprocesses.

use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};

use crate::bench::gateway::Gateway;
use crate::bench::metrics::{ClusterSampler, OrchTierReport, OrchestraReport, read_peak_rss_mb};
use crate::ipc::endpoint::{self, Endpoint};
use crate::server::storage::DB_FILE;

// Base tiers multiplied by `--rate`; both concurrency and role count scale together.
const TIERS: [usize; 3] = [16, 32, 64];
const BASE_ROLES: usize = 800;

// Drive every tier in fresh server and conduct subprocesses so neither RSS nor thread pools leak across tiers.
pub(crate) fn run(rate: usize) -> Result<OrchestraReport> {
    let root = std::env::temp_dir().join(format!("mypi-bench-orch-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root)?;
    let exe = std::env::current_exe().context("cannot locate current executable")?;
    let mut tiers = Vec::with_capacity(TIERS.len());
    for (index, &base) in TIERS.iter().enumerate() {
        let concurrency = base.saturating_mul(rate);
        let roles = BASE_ROLES.saturating_mul(rate);
        eprintln!(
            "[bench orch] tier {}/{} concurrency={concurrency} roles={roles}",
            index + 1,
            TIERS.len()
        );
        tiers.push(run_tier(
            &root.join(format!("tier{index}")),
            &exe,
            concurrency,
            roles,
        )?);
    }
    let _ = std::fs::remove_dir_all(&root);
    Ok(OrchestraReport { tiers })
}

fn run_tier(
    tier_dir: &Path,
    exe: &Path,
    concurrency: usize,
    roles: usize,
) -> Result<OrchTierReport> {
    let cfg_dir = tier_dir.join("config");
    let data_dir = tier_dir.join("data");
    let work_dir = tier_dir.join("workspace");
    for dir in [&cfg_dir, &data_dir, &work_dir] {
        std::fs::create_dir_all(dir)?;
    }

    let gateway = Gateway::start_plain_text()?;
    write_config(&cfg_dir, &gateway.url)?;

    // Match the subprocess `LOCALAPPDATA` so Windows `Endpoint::file_path` resolves to the same directory.
    unsafe {
        std::env::set_var("XDG_DATA_HOME", &data_dir);
        std::env::set_var("LOCALAPPDATA", &data_dir);
    }
    let db = data_dir.join("mypi").join(DB_FILE);
    std::fs::create_dir_all(db.parent().unwrap())?;
    let endpoint_file = Endpoint::file_path(&db);
    let server = spawn_server(exe, &cfg_dir, &data_dir, &db)?;
    let server_pid = server.id();
    let _server_guard = ServerGuard(server);
    let _endpoint = wait_for_endpoint(&endpoint_file)?;

    let spec_file = tier_dir.join("bench.orch.yml");
    std::fs::write(
        &spec_file,
        orch_yaml(&exe.to_string_lossy(), concurrency, roles),
    )?;

    let started = Instant::now();
    let mut orch_child = spawn_orch_worker(exe, &cfg_dir, &data_dir, &work_dir, &spec_file, &db)?;
    let orch_pid = orch_child.id();
    let sampler = ClusterSampler::start(server_pid, orch_pid);
    let status = orch_child
        .wait()
        .context("failed waiting for orchestra bench worker")?;
    let wall_secs = started.elapsed().as_secs_f64();
    let mut cluster = sampler.finish();
    if let Some(peak) = read_peak_rss_mb(server_pid) {
        cluster.server.rss_peak_mb = cluster.server.rss_peak_mb.max(peak);
    }
    gateway.stop();
    if !status.success() {
        bail!("orchestra bench worker exited with {status}");
    }

    let (turns, probes, fails) = tally(&work_dir.join("runs").join("bench").join("b0"))?;
    drop(_server_guard);
    let _ = std::fs::remove_dir_all(tier_dir);
    Ok(OrchTierReport {
        concurrency,
        roles,
        turns,
        probes,
        fails,
        wall_secs,
        turns_per_sec: ratio(turns, wall_secs),
        probes_per_sec: ratio(probes, wall_secs),
        server_proc: cluster.server,
        orch_proc: cluster.orch,
        server_threads_peak: cluster.server_threads_peak,
        server_fd_peak: cluster.server_fd_peak,
        orch_threads_peak: cluster.orch_threads_peak,
        orch_fd_peak: cluster.orch_fd_peak,
    })
}

// Kill the server subprocess when the tier ends, however it ends.
struct ServerGuard(Child);

impl Drop for ServerGuard {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

// Count reply turns, probe records, and fail events from one branch's JSONL logs.
fn tally(branch_dir: &Path) -> Result<(usize, usize, usize)> {
    let mut turns = 0usize;
    let mut fails = 0usize;
    let events = std::fs::read_to_string(branch_dir.join("events.jsonl")).unwrap_or_default();
    for line in events.lines() {
        let Ok(value) = serde_json::from_str::<serde_json::Value>(line) else {
            continue;
        };
        match value["type"].as_str() {
            Some("reply") => turns += 1,
            Some("fail") => fails += 1,
            _ => {}
        }
    }
    let probes = std::fs::read_to_string(branch_dir.join("probes.jsonl"))
        .map(|text| text.lines().filter(|l| !l.trim().is_empty()).count())
        .unwrap_or(0);
    Ok((turns, probes, fails))
}

fn ratio(count: usize, secs: f64) -> f64 {
    if secs > 0.0 { count as f64 / secs } else { 0.0 }
}

fn spawn_server(exe: &Path, cfg_dir: &Path, data_dir: &Path, db: &Path) -> Result<Child> {
    let mut cmd = Command::new(exe);
    cmd.arg("--server")
        .arg("--db")
        .arg(db)
        .env("MYPI_CONFIG_DIR", cfg_dir)
        .env("XDG_DATA_HOME", data_dir)
        .env("LOCALAPPDATA", data_dir)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::inherit());
    cmd.spawn().context("cannot spawn orchestra bench server")
}

fn spawn_orch_worker(
    exe: &Path,
    cfg_dir: &Path,
    data_dir: &Path,
    work_dir: &Path,
    spec_file: &Path,
    db: &Path,
) -> Result<Child> {
    let mut cmd = Command::new(exe);
    cmd.arg("conduct")
        .arg(spec_file)
        .arg("--db")
        .arg(db)
        .current_dir(work_dir)
        .env("MYPI_CONFIG_DIR", cfg_dir)
        .env("XDG_DATA_HOME", data_dir)
        .env("LOCALAPPDATA", data_dir)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::inherit());
    cmd.spawn().context("cannot spawn orchestra bench worker")
}

fn wait_for_endpoint(file: &Path) -> Result<Endpoint> {
    let deadline = Instant::now() + Duration::from_secs(15);
    while Instant::now() < deadline {
        if let Ok(ep) = endpoint::read(file) {
            return Ok(ep);
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    bail!(
        "orchestra bench server did not write endpoint at {}",
        file.display()
    )
}

// The generated experiment: one category of `roles` workers, `max_rounds: 3`, model `mock:bench-utf8`.
fn orch_yaml(judge_exe: &str, concurrency: usize, roles: usize) -> String {
    let judge_cmd = format!("\"{judge_exe}\" --bench judge");
    let judge =
        serde_json::to_string(&judge_cmd).unwrap_or_else(|_| "\"mypi --bench judge\"".to_string());
    format!(
        "judge: {judge}\nmax_rounds: 3\nconcurrency: {concurrency}\nretries: 0\nroles:\n  worker:\n    profile: bench-plain\n    model: mock:bench-utf8\n    label: \"worker-{{{{index}}}}\"\n    count: {roles}\n"
    )
}

// Seed a bench config root: mock provider, no-tool `bench-plain` profile, and a default model.
fn write_config(cfg_dir: &Path, base_url: &str) -> Result<()> {
    let profile_dir = cfg_dir.join("profiles").join("bench-plain");
    std::fs::create_dir_all(&profile_dir)?;
    let models = format!(
        "providers:\n  mock:\n    baseUrl: {base_url}\n    protocol: openai-deepseek\n    apiKey: bench-key\n    models:\n      - id: bench-utf8\n        maxOutputTokens: 4096\n        contextWindow: 1000000\n"
    );
    let config = "config:\n  server:\n    api:\n      defaultModel: mock:bench-utf8\n    agent:\n      skillAutoInjection: false\n";
    std::fs::write(cfg_dir.join("models.yml"), models)?;
    std::fs::write(cfg_dir.join("config.yaml"), config)?;
    std::fs::write(
        profile_dir.join("system.md"),
        "You are benchmark worker {{index}}.\n",
    )?;
    std::fs::write(profile_dir.join("tools.yaml"), "enabled: []\n")?;
    Ok(())
}
