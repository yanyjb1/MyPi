// Launch argv for either kernel, and the wait until the debugging port answers.

use anyhow::{Context as _, anyhow};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use crate::platform::proc::{Origin, Process};

use super::super::driver::Seat;
use super::browser::Browser;
use super::port::{free_port, port_alive};
use crate::browser::BrowserOptions;

// How long a launched browser gets to open its port before it is called a failure.
const PORT_WAIT: Duration = Duration::from_secs(15);

pub(crate) fn launch(
    cfg: &BrowserOptions,
    profile: &Path,
    initial_url: Option<&str>,
) -> anyhow::Result<Browser> {
    let exe = executable(cfg)?;
    std::fs::create_dir_all(profile)
        .with_context(|| format!("creating browser profile dir {}", profile.display()))?;
    let start_url = initial_url.unwrap_or("about:blank");
    // Prefer the flag set matching the existing profile's own layout, falling back to the other kernel if needed.
    let (first_name, first_args, second_name, second_args) = if gecko_profile(profile) {
        (
            "gecko",
            gecko_args(profile),
            "chromium",
            chromium_args(profile),
        )
    } else {
        (
            "chromium",
            chromium_args(profile),
            "gecko",
            gecko_args(profile),
        )
    };
    match attempt(&exe, &first_args, start_url, cfg) {
        Ok(browser) => Ok(browser),
        Err(first) => match attempt(&exe, &second_args, start_url, cfg) {
            Ok(browser) => Ok(browser),
            Err(second) => anyhow::bail!(
                "{} answered neither kernel ({first_name} flags: {first}; {second_name} flags: {second})",
                exe.display()
            ),
        },
    }
}

fn gecko_profile(profile: &Path) -> bool {
    profile.join("prefs.js").exists() && !profile.join("Local State").exists()
}

// One launch and one probe: the port must open, and the browser must name a protocol it speaks.
fn attempt(
    exe: &Path,
    args: &[String],
    start_url: &str,
    cfg: &BrowserOptions,
) -> anyhow::Result<Browser> {
    let port = free_port()?;
    let mut argv: Vec<String> = args
        .iter()
        .map(|arg| arg.replace("%PORT%", &port.to_string()))
        .collect();
    argv.extend(cfg.extra_args.iter().cloned());
    let mut cmd = Command::new(exe);
    cmd.args(&argv)
        .arg(start_url)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    let process = Process::spawn(Origin::Browser, &mut cmd)
        .map_err(|e| anyhow!("spawning the browser: {e}"))?;
    wait_for_port(port, &process).inspect_err(|_| process.stop())?;
    match Seat::probe(port) {
        Ok(seat) => Ok(Browser::new(process, seat)),
        Err(e) => {
            process.stop();
            Err(e)
        }
    }
}

fn executable(cfg: &BrowserOptions) -> anyhow::Result<PathBuf> {
    cfg.bin
        .as_deref()
        .filter(|bin| !bin.as_os_str().is_empty())
        .map(PathBuf::from)
        .ok_or_else(|| anyhow!("browser.bin is empty; set config.server.agent.tools.browser.bin"))
}

// A headed Chromium-family browser on a profile of its own, with nothing a fingerprint reads as a crawler: no headless, no muted audio, no disabled GPU, and no flag that only claims to hide automation.
fn chromium_args(profile: &Path) -> Vec<String> {
    vec![
        format!("--user-data-dir={}", profile.display()),
        "--remote-debugging-port=%PORT%".to_string(),
        "--remote-debugging-address=127.0.0.1".to_string(),
        "--no-first-run".to_string(),
        "--no-default-browser-check".to_string(),
        // A window a reader covers keeps painting and keeps its timers at the same pace as one in front.
        "--disable-backgrounding-occluded-windows".to_string(),
        "--disable-renderer-backgrounding".to_string(),
        "--disable-background-timer-throttling".to_string(),
    ]
}

// Firefox 129 and later opens WebDriver BiDi on a port by itself, with no driver binary.
fn gecko_args(profile: &Path) -> Vec<String> {
    vec![
        "-profile".to_string(),
        profile.display().to_string(),
        "-no-remote".to_string(),
        "--remote-debugging-port".to_string(),
        "%PORT%".to_string(),
    ]
}

// The port is the launch's own; a process that exits first is a bad binary or a held profile.
fn wait_for_port(port: u16, process: &Process) -> anyhow::Result<()> {
    let deadline = Instant::now() + PORT_WAIT;
    loop {
        if port_alive(port) {
            return Ok(());
        }
        if process.try_wait()?.is_some() {
            anyhow::bail!("the browser exited before opening its debugging port");
        }
        if Instant::now() > deadline {
            anyhow::bail!("timeout waiting for the debugging port");
        }
        std::thread::sleep(Duration::from_millis(30));
    }
}
