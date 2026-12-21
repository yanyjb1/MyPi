// One orchestra bench tier: isolated config/server/conduct over a plain-text gateway, self-measured.

use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};

use super::sampler::ClusterSampler;
use super::spec::{orch_yaml, write_config};
use crate::bench::gateway::Gateway;
use crate::bench::metrics::OrchTierReport;
use crate::bench::worker::WORKER_ENV;
use crate::ipc::endpoint::{self, Endpoint};
use crate::server::storage::DB_FILE;
use crate::ui::orchestra;

// A tier's launch spec, written by the parent and read from the worker env by the child subprocess.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct TierSpec {
    pub dir: PathBuf,
    pub concurrency: usize,
    pub roles: usize,
    pub result_path: PathBuf,
}

// Kill the server subprocess when the tier ends, however it ends.
struct ServerGuard(Child);

impl Drop for ServerGuard {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

// Worker entry: isolate a config/server/run, hand conduct the judge spec via the env var, then report.
pub(crate) fn run_orch_tier(raw: &str) -> Result<()> {
    crate::platform::mem::tune();
    let spec: TierSpec = serde_json::from_str(raw)?;
    let cfg_dir = spec.dir.join("config");
    let data_dir = spec.dir.join("data");
    let work_dir = spec.dir.join("workspace");
    let out_dir = spec.dir.join("run");
    for dir in [&cfg_dir, &data_dir, &work_dir, &out_dir] {
        std::fs::create_dir_all(dir)?;
    }

    let gateway = Gateway::start_plain_text()?;
    write_config(&cfg_dir, &gateway.url)?;

    let db = data_dir.join("mypi").join(DB_FILE);
    std::fs::create_dir_all(db.parent().unwrap())?;
    let endpoint_file = Endpoint::file_path(&db);
    let server = spawn_server(&cfg_dir, &data_dir, &db)?;
    let server_pid = server.id();
    let _server_guard = ServerGuard(server);
    let endpoint = wait_for_endpoint(&endpoint_file)?;

    // Point WORKER_ENV at a judge spec so the judge the conductor spawns re-enters bench as a judge, not this tier again.
    let judge_spec = spec.dir.join("judge.json");
    std::fs::write(&judge_spec, br#"{"kind":"judge"}"#)?;
    unsafe {
        std::env::set_var(WORKER_ENV, &judge_spec);
    }
    let exe = std::env::current_exe().context("cannot locate current executable")?;
    let spec_file = spec.dir.join("bench.orch.yml");
    std::fs::write(&spec_file, orch_yaml(&exe.to_string_lossy(), spec.concurrency, spec.roles))?;

    let sampler = ClusterSampler::start(server_pid, std::process::id());
    let started = Instant::now();
    let outcome = orchestra::conduct(
        endpoint,
        &spec_file,
        out_dir.clone(),
        orchestra::Options {
            web: false,
            resuming: false,
        },
    );
    let wall_secs = started.elapsed().as_secs_f64();
    let cluster = sampler.finish();
    gateway.stop();
    outcome?;

    let (turns, probes, fails) = tally(&out_dir.join("b0"))?;
    let report = OrchTierReport {
        concurrency: spec.concurrency,
        roles: spec.roles,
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
    };
    std::fs::write(&spec.result_path, serde_json::to_vec(&report)?)?;
    Ok(())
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

fn spawn_server(cfg_dir: &Path, data_dir: &Path, db: &Path) -> Result<Child> {
    let exe = std::env::current_exe().context("cannot locate current executable")?;
    let mut cmd = Command::new(exe);
    cmd.arg("--server")
        .arg("--db")
        .arg(db)
        .env_remove(WORKER_ENV)
        .env("MYPI_CONFIG_DIR", cfg_dir)
        .env("XDG_CONFIG_HOME", cfg_dir)
        .env("XDG_DATA_HOME", data_dir)
        .env("APPDATA", cfg_dir)
        .env("LOCALAPPDATA", data_dir)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    cmd.spawn().context("cannot spawn orchestra bench server")
}

fn wait_for_endpoint(file: &Path) -> Result<Endpoint> {
    let deadline = Instant::now() + Duration::from_secs(15);
    while Instant::now() < deadline {
        if let Ok(ep) = endpoint::read(file) {
            return Ok(ep);
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    bail!("orchestra bench server did not write endpoint at {}", file.display())
}
