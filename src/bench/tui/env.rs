// Isolated temporary benchmark environment: config generation, server lifecycle, worker spawning, probes, and idle checks.

use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use anyhow::{Context, Result};

use super::worker::{WorkerResult, WorkerSpec};
use crate::bench::metrics::process_precise_cpu_ms;
use crate::ipc::endpoint::{self, Endpoint};
use crate::server::storage::DB_FILE;

pub(super) struct BenchEnv {
    root: PathBuf,
    cfg_dir: PathBuf,
    data_dir: PathBuf,
    pub work_dir: PathBuf,
    run_dir: PathBuf,
    endpoint_file: PathBuf,
    server: Option<Child>,
}

impl Drop for BenchEnv {
    fn drop(&mut self) {
        self.stop_server();
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

impl BenchEnv {
    pub(super) fn setup() -> Result<Self> {
        let root = std::env::temp_dir().join(format!("mypi-bench-{}", std::process::id()));
        let cfg_dir = root.join("config");
        let data_dir = root.join("data");
        let work_dir = root.join("workspace");
        let run_dir = root.join("workers");
        for dir in [&cfg_dir, &data_dir, &work_dir, &run_dir] {
            std::fs::create_dir_all(dir)?;
        }

        // Isolate data paths so `Endpoint::file_path` matches on both Unix and Windows.
        unsafe {
            std::env::set_var("MYPI_CONFIG_DIR", &cfg_dir);
            std::env::set_var("XDG_DATA_HOME", &data_dir);
            std::env::set_var("LOCALAPPDATA", &data_dir);
        }

        let db_path = data_dir.join("mypi").join(DB_FILE);
        std::fs::create_dir_all(db_path.parent().unwrap())?;
        let endpoint_file = Endpoint::file_path(&db_path);

        Ok(Self {
            root,
            cfg_dir,
            data_dir,
            work_dir,
            run_dir,
            endpoint_file,
            server: None,
        })
    }

    pub(super) fn write_config(&self, base_url: &str, context_window: u64) -> Result<()> {
        let models_yml = format!(
            "\
providers:
  mock:
    baseUrl: {base_url}
    protocol: openai-deepseek
    apiKey: bench-key
    models:
      - id: bench-utf8
        maxOutputTokens: 4096
        contextWindow: {context_window}
      - id: bench-bytes
        maxOutputTokens: 4096
        contextWindow: {context_window}
"
        );
        let config_yaml = "\
config:
  server:
    api:
      defaultModel: mock:bench-utf8
    agent:
      skillAutoInjection: false
";
        std::fs::write(self.cfg_dir.join("models.yml"), models_yml)?;
        std::fs::write(self.cfg_dir.join("config.yaml"), config_yaml)?;
        Ok(())
    }

    pub(super) fn start_server(&mut self) -> Result<(u32, Endpoint)> {
        let exe = std::env::current_exe().context("cannot locate current executable")?;
        let mut cmd = Command::new(exe);
        cmd.arg("--server")
            .env("MYPI_CONFIG_DIR", &self.cfg_dir)
            .env("XDG_DATA_HOME", &self.data_dir)
            .env("LOCALAPPDATA", &self.data_dir)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        let child = cmd.spawn().context("cannot spawn isolated bench server")?;
        let pid = child.id();
        self.server = Some(child);
        let endpoint = wait_for_endpoint(&self.endpoint_file)?;
        Ok((pid, endpoint))
    }

    pub(super) fn stop_server(&mut self) {
        if let Some(mut child) = self.server.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }

    pub(super) fn spawn_worker(&self, tag: &str, mut spec: WorkerSpec) -> Result<(Child, PathBuf)> {
        let spec_path = self.run_dir.join(format!("spec_{tag}.json"));
        let out_path = self.run_dir.join(format!("out_{tag}.json"));
        spec.endpoint_file = self.endpoint_file.clone();
        spec.cwd = self.work_dir.clone();
        spec.out_path = out_path.clone();
        std::fs::write(&spec_path, serde_json::to_vec(&spec)?)?;

        let exe = std::env::current_exe().context("cannot locate current executable")?;
        let mut cmd = Command::new(exe);
        cmd.arg("--bench")
            .arg(format!("worker:{}", spec_path.display()))
            .env("MYPI_CONFIG_DIR", &self.cfg_dir)
            .env("XDG_DATA_HOME", &self.data_dir)
            .env("LOCALAPPDATA", &self.data_dir)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::inherit());
        let child = cmd.spawn().context("cannot spawn bench TUI worker")?;
        Ok((child, out_path))
    }

    pub(super) fn run_probe(&self, tag: &str) -> Result<WorkerResult> {
        let spec = WorkerSpec {
            probe_only: true,
            ..Default::default()
        };
        let (mut child, out_path) = self.spawn_worker(tag, spec)?;
        let status = child.wait().context("failed waiting for probe worker")?;
        if !status.success() {
            anyhow::bail!("bench probe `{tag}` exited with {status}");
        }
        let raw = std::fs::read_to_string(&out_path)?;
        Ok(serde_json::from_str(&raw)?)
    }

    pub(super) fn run_scroll(
        &self,
        tag: &str,
        slot: usize,
        resume_id: i64,
        frames: usize,
        typing_burst_ms: u64,
        resize_steps: usize,
        seed: u64,
    ) -> Result<WorkerResult> {
        let spec = WorkerSpec {
            resume_id: Some(resume_id),
            slot,
            scroll_frames: frames,
            seed,
            scroll_only: true,
            typing_burst_ms,
            resize_steps,
            ..Default::default()
        };
        let (mut child, out_path) = self.spawn_worker(tag, spec)?;
        let status = child.wait().context("failed waiting for scroll worker")?;
        if !status.success() {
            anyhow::bail!("bench scroll worker `{tag}` exited with {status}");
        }
        let raw = std::fs::read_to_string(&out_path)?;
        Ok(serde_json::from_str(&raw)?)
    }

    // 1-second idle check on the heaviest session to catch busy-loops without slowing down the main run.
    pub(super) fn measure_idle(&self, server_pid: u32, resume_id: Option<i64>) -> (f64, f64) {
        let spec = WorkerSpec {
            resume_id,
            probe_only: true,
            idle_ms: 1000,
            ..Default::default()
        };
        let Ok((mut child, out_path)) = self.spawn_worker("idle", spec) else {
            return (0.0, 0.0);
        };
        std::thread::sleep(Duration::from_millis(450));
        let s0 = process_precise_cpu_ms(server_pid);
        let t0 = Instant::now();
        std::thread::sleep(Duration::from_millis(800));
        let dt_ms = t0.elapsed().as_secs_f64() * 1000.0;
        let s1 = process_precise_cpu_ms(server_pid);
        let server_idle = match (s0, s1) {
            (Some(a), Some(b)) if dt_ms > 0.0 => ((b - a).max(0.0) / dt_ms) * 100.0,
            _ => 0.0,
        };
        let _ = child.wait();
        let tui_idle = std::fs::read_to_string(&out_path)
            .ok()
            .and_then(|raw| serde_json::from_str::<WorkerResult>(&raw).ok())
            .and_then(|res| res.idle_cpu_pct)
            .unwrap_or(0.0);
        (server_idle, tui_idle)
    }
}

fn wait_for_endpoint(file: &PathBuf) -> Result<Endpoint> {
    let deadline = Instant::now() + Duration::from_secs(15);
    while Instant::now() < deadline {
        if let Ok(ep) = endpoint::read(file) {
            return Ok(ep);
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    anyhow::bail!("bench server did not write endpoint at {}", file.display())
}
