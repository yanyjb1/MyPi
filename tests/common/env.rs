// Isolated MyPi server/bridge test environment and framed IPC RPC client.

use std::collections::VecDeque;
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use mypi::ipc::client::Client;
use mypi::ipc::contract::Frame;
use mypi::ipc::endpoint::{self, Endpoint};
use mypi::server::storage::DB_FILE;
use mypi::ui::session::Session;
use serde_json::{Value, json};

use super::gateway::MockGateway;
use super::tui::TestTui;

static SEQ: AtomicU64 = AtomicU64::new(0);

pub struct TestEnv {
    pub root: PathBuf,
    pub cfg_dir: PathBuf,
    pub data_dir: PathBuf,
    pub work_dir: PathBuf,
    pub endpoint: Endpoint,
    pub gateway: MockGateway,
    keepalive: Option<Session>,
    server: Option<Child>,
    bridge: Option<Child>,
}

impl TestEnv {
    pub fn start(name: &str) -> Result<Self> {
        Self::start_with_prune(name, false)
    }

    pub fn start_with_prune(name: &str, prune_on_rewind: bool) -> Result<Self> {
        let n = SEQ.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!("mypi-it-{name}-{}-{n}", std::process::id()));
        let cfg_dir = root.join("config");
        let data_dir = root.join("data");
        let work_dir = root.join("workspace");
        std::fs::create_dir_all(&cfg_dir)?;
        std::fs::create_dir_all(&data_dir)?;
        std::fs::create_dir_all(&work_dir)?;

        let gateway = MockGateway::start()?;
        write_config(&cfg_dir, &gateway.url, prune_on_rewind)?;

        let db_path = data_dir.join("mypi").join(DB_FILE);
        std::fs::create_dir_all(db_path.parent().unwrap())?;
        #[cfg(windows)]
        let endpoint_file = data_dir
            .join("mypi")
            .join(format!("mypi-{}.endpoint", endpoint::fingerprint(&db_path)));
        #[cfg(not(windows))]
        let endpoint_file = Endpoint::file_path(&db_path);

        let bin = env!("CARGO_BIN_EXE_mypi");
        let server = Command::new(bin)
            .arg("--server")
            .env("MYPI_CONFIG_DIR", &cfg_dir)
            .env("XDG_CONFIG_HOME", &cfg_dir)
            .env("XDG_DATA_HOME", &data_dir)
            .env("APPDATA", &cfg_dir)
            .env("LOCALAPPDATA", &data_dir)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .context("failed to spawn isolated mypi --server")?;

        let endpoint = wait_for_endpoint(&endpoint_file)?;
        let keepalive = Session::open(endpoint.clone(), None)?;
        Ok(Self {
            root,
            cfg_dir,
            data_dir,
            work_dir,
            endpoint,
            gateway,
            keepalive: Some(keepalive),
            server: Some(server),
            bridge: None,
        })
    }

    pub fn start_bridge(&mut self) -> Result<u16> {
        let probe = TcpListener::bind("127.0.0.1:0")?;
        let port = probe.local_addr()?.port();
        drop(probe);
        let adapters_yml = format!(
            "port: {port}\nadapters:\n  web:\n    local-only: true\n    thinking: true\n    tools: true\n"
        );
        std::fs::write(self.cfg_dir.join("adapters.yml"), adapters_yml)?;
        let bin = env!("CARGO_BIN_EXE_mypi");
        let child = Command::new(bin)
            .arg("--bridge")
            .env("MYPI_CONFIG_DIR", &self.cfg_dir)
            .env("XDG_CONFIG_HOME", &self.cfg_dir)
            .env("XDG_DATA_HOME", &self.data_dir)
            .env("APPDATA", &self.cfg_dir)
            .env("LOCALAPPDATA", &self.data_dir)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .context("failed to spawn isolated mypi --bridge")?;
        self.bridge = Some(child);
        let deadline = Instant::now() + Duration::from_secs(10);
        while Instant::now() < deadline {
            if TcpStream::connect(("127.0.0.1", port)).is_ok() {
                return Ok(port);
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        anyhow::bail!("bridge did not listen on 127.0.0.1:{port}")
    }

    pub fn rpc(&self) -> Result<RpcClient> {
        RpcClient::connect(&self.endpoint)
    }

    pub fn open_tui(&self, resume_id: Option<i64>) -> Result<TestTui> {
        TestTui::open(self.endpoint.clone(), self.work_dir.clone(), resume_id)
    }
}

impl Drop for TestEnv {
    fn drop(&mut self) {
        if let Some(k) = self.keepalive.take() {
            k.hang_up();
        }
        if let Some(mut b) = self.bridge.take() {
            let _ = b.kill();
            let _ = b.wait();
        }
        if let Some(mut s) = self.server.take() {
            let _ = s.kill();
            let _ = s.wait();
        }
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn write_config(cfg_dir: &Path, base_url: &str, prune_on_rewind: bool) -> Result<()> {
    let models_yml = format!(
        "\
providers:
  mock:
    baseUrl: {base_url}
    protocol: openai-deepseek
    apiKey: it-key
    models:
      - id: m1
        maxOutputTokens: 4096
        contextWindow: 128000
        currency: USD
        cost:
          input: 1.0
          output: 2.0
          cacheRead: 0.1
          cacheWrite: 0.0
      - id: m2
        maxOutputTokens: 4096
        contextWindow: 128000
        currency: USD
        cost:
          input: 2.0
          output: 4.0
          cacheRead: 0.2
          cacheWrite: 0.0
"
    );
    let config_yaml = format!(
        "\
config:
  server:
    pruneOnRewind: {prune_on_rewind}
    api:
      defaultModel: mock:m1
    agent:
      skillAutoInjection: false
"
    );
    std::fs::write(cfg_dir.join("models.yml"), models_yml)?;
    std::fs::write(cfg_dir.join("config.yaml"), config_yaml)?;
    Ok(())
}

fn wait_for_endpoint(file: &Path) -> Result<Endpoint> {
    let deadline = Instant::now() + Duration::from_secs(15);
    while Instant::now() < deadline {
        if let Ok(ep) = endpoint::read(file) {
            return Ok(ep);
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    anyhow::bail!("server did not write endpoint at {}", file.display())
}

pub struct RpcClient {
    client: Client,
    buffered: Mutex<VecDeque<Frame>>,
}

impl RpcClient {
    pub fn connect(endpoint: &Endpoint) -> Result<Self> {
        let n = SEQ.fetch_add(1, Ordering::Relaxed);
        let viewer = Value::String(format!("it-rpc-{}-{n}", std::process::id()));
        let client = Client::connect(endpoint, &viewer)?;
        let rpc = Self {
            client,
            buffered: Mutex::new(VecDeque::new()),
        };
        let _ = rpc.wait_for(
            |f| f.kind == "local" && f.name == "opened",
            Duration::from_secs(5),
        )?;
        Ok(rpc)
    }

    pub fn send(&self, frame: Frame) -> Result<()> {
        self.client.send(frame)
    }

    pub fn call(&self, name: &str, payload: Value) -> Result<Value> {
        self.client.send(Frame::new("call", name, payload))?;
        let f = self.wait_for(
            |f| f.kind == "call" && f.name == name,
            Duration::from_secs(10),
        )?;
        Ok(f.payload)
    }

    pub fn post(&self, name: &str, payload: Value) -> Result<Value> {
        self.client.send(Frame::new("post", name, payload))?;
        let f = self.wait_for(
            |f| f.kind == "post" && f.name == name,
            Duration::from_secs(10),
        )?;
        Ok(f.payload)
    }

    pub fn post_meta(&self, name: &str, content: Value) -> Result<Value> {
        self.post("meta", json!({ "name": name, "content": content }))
    }

    pub fn watch(&self, session: Option<i64>) -> Result<()> {
        self.client.send(Frame::new(
            "subscribe",
            "watch",
            json!({ "session": session }),
        ))?;
        // Watch does not send a reply frame; give the server a moment to attach the stream.
        std::thread::sleep(Duration::from_millis(25));
        Ok(())
    }

    pub fn submit_and_wait(
        &self,
        session: i64,
        text: &str,
        timeout: Duration,
    ) -> Result<Vec<Frame>> {
        self.client.send(Frame::new(
            "subscribe",
            "submit",
            json!({ "session": session, "text": text }),
        ))?;
        let mut frames = Vec::new();
        let deadline = Instant::now() + timeout;
        while Instant::now() < deadline {
            if let Some(frame) = self.try_next_timeout(Duration::from_millis(20)) {
                let closed = frame.kind == "stream"
                    && frame.payload.get("ranges").is_some()
                    && frame.payload.get("closed").and_then(|v| v.as_bool()) != Some(false);
                frames.push(frame);
                if closed {
                    return Ok(frames);
                }
            }
        }
        anyhow::bail!("submit_and_wait timed out; frames={frames:?}")
    }

    pub fn wait_for<F>(&self, mut pred: F, timeout: Duration) -> Result<Frame>
    where
        F: FnMut(&Frame) -> bool,
    {
        let deadline = Instant::now() + timeout;
        while Instant::now() < deadline {
            if let Some(f) = self.try_next_timeout(Duration::from_millis(20))
                && pred(&f)
            {
                return Ok(f);
            }
        }
        anyhow::bail!("timed out waiting for expected frame")
    }

    pub fn try_next_timeout(&self, wait: Duration) -> Option<Frame> {
        if let Some(f) = self.buffered.lock().unwrap().pop_front() {
            return Some(f);
        }
        let deadline = Instant::now() + wait;
        while Instant::now() < deadline {
            let drained = self.client.drain();
            if !drained.is_empty() {
                let mut buf = self.buffered.lock().unwrap();
                buf.extend(drained);
                return buf.pop_front();
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        None
    }

    pub fn drain(&self) -> Vec<Frame> {
        let mut out: Vec<Frame> = self.buffered.lock().unwrap().drain(..).collect();
        out.extend(self.client.drain());
        out
    }
}

impl Drop for RpcClient {
    fn drop(&mut self) {
        self.client.close();
    }
}
