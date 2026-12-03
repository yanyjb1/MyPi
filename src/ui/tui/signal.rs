// Process stop signals: the one wake the loop cannot read from the terminal.

use std::sync::mpsc::Sender;

use crate::ui::tui::wake::Woke;

#[cfg(unix)]
use signal_hook::consts::{SIGHUP, SIGINT, SIGQUIT, SIGTERM};
#[cfg(unix)]
use signal_hook::iterator::Signals;

// Watch the stop signals on a thread of their own; each one that arrives rings the doorbell.
#[cfg(unix)]
pub fn watch(sink: Sender<Woke>) -> std::io::Result<()> {
    let mut signals = Signals::new([SIGINT, SIGTERM, SIGQUIT, SIGHUP])?;
    std::thread::Builder::new()
        .name("tui-signal".to_string())
        .spawn(move || {
            for signal in signals.forever() {
                if sink.send(Woke::Stop(signal)).is_err() {
                    return;
                }
            }
        })?;
    Ok(())
}

#[cfg(windows)]
use std::sync::Arc;
#[cfg(windows)]
use std::sync::atomic::{AtomicUsize, Ordering};
#[cfg(windows)]
use std::time::Duration;

#[cfg(windows)]
use signal_hook::consts::{SIGBREAK, SIGINT, SIGTERM};

// Windows has no signal iterator: a flag is polled, and a signal that arrives rings the doorbell.
#[cfg(windows)]
pub fn watch(sink: Sender<Woke>) -> std::io::Result<()> {
    let seen = Arc::new(AtomicUsize::new(0));
    for signal in [SIGINT, SIGTERM, SIGBREAK] {
        signal_hook::flag::register_usize(signal, Arc::clone(&seen), signal as usize)?;
    }
    std::thread::Builder::new()
        .name("tui-signal".to_string())
        .spawn(move || {
            loop {
                std::thread::sleep(Duration::from_millis(200));
                let signal = seen.swap(0, Ordering::Acquire);
                if signal != 0 && sink.send(Woke::Stop(signal as i32)).is_err() {
                    return;
                }
            }
        })?;
    Ok(())
}
