// Process stop signals: unified blocking wait and callback watch across Unix and Windows without polling.

use std::io;

// Spawn a thread that invokes `on_signal(sig)` for each stop signal until it returns `false`.
pub fn watch(mut on_signal: impl FnMut(i32) -> bool + Send + 'static) -> io::Result<()> {
    #[cfg(unix)]
    {
        use signal_hook::consts::{SIGHUP, SIGINT, SIGQUIT, SIGTERM};
        use signal_hook::iterator::Signals;
        let mut signals = Signals::new([SIGINT, SIGTERM, SIGQUIT, SIGHUP])?;
        std::thread::Builder::new()
            .name("platform-signal".to_string())
            .spawn(move || {
                for sig in signals.forever() {
                    if !on_signal(sig) {
                        return;
                    }
                }
            })?;
        Ok(())
    }

    #[cfg(windows)]
    {
        let rx = windows::subscribe()?;
        std::thread::Builder::new()
            .name("platform-signal".to_string())
            .spawn(move || {
                while let Ok(sig) = rx.recv() {
                    if !on_signal(sig) {
                        return;
                    }
                }
            })?;
        Ok(())
    }
}

// Block the calling thread until one stop signal arrives.
pub fn wait() -> io::Result<i32> {
    #[cfg(unix)]
    {
        use signal_hook::consts::{SIGHUP, SIGINT, SIGQUIT, SIGTERM};
        use signal_hook::iterator::Signals;
        let mut signals = Signals::new([SIGINT, SIGTERM, SIGQUIT, SIGHUP])?;
        signals
            .forever()
            .next()
            .ok_or_else(|| io::Error::new(io::ErrorKind::UnexpectedEof, "signal stream closed"))
    }

    #[cfg(windows)]
    {
        let rx = windows::subscribe()?;
        rx.recv()
            .map_err(|_| io::Error::new(io::ErrorKind::UnexpectedEof, "signal stream closed"))
    }
}

#[cfg(windows)]
mod windows {
    use std::io;
    use std::sync::mpsc::{self, Receiver, Sender};
    use std::sync::{Mutex, OnceLock};

    const TRUE: i32 = 1;
    const FALSE: i32 = 0;
    const CTRL_C_EVENT: u32 = 0;
    const CTRL_BREAK_EVENT: u32 = 1;
    const CTRL_CLOSE_EVENT: u32 = 2;
    const CTRL_LOGOFF_EVENT: u32 = 5;
    const CTRL_SHUTDOWN_EVENT: u32 = 6;

    type Handler = unsafe extern "system" fn(u32) -> i32;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn SetConsoleCtrlHandler(handler: Option<Handler>, add: i32) -> i32;
    }

    static SUBSCRIBERS: Mutex<Vec<Sender<i32>>> = Mutex::new(Vec::new());
    static REGISTERED: OnceLock<io::Result<()>> = OnceLock::new();

    unsafe extern "system" fn ctrl_handler(ctrl_type: u32) -> i32 {
        let handled = matches!(
            ctrl_type,
            CTRL_C_EVENT
                | CTRL_BREAK_EVENT
                | CTRL_CLOSE_EVENT
                | CTRL_LOGOFF_EVENT
                | CTRL_SHUTDOWN_EVENT
        );
        if !handled {
            return FALSE;
        }
        let mut subs = SUBSCRIBERS.lock().unwrap_or_else(|e| e.into_inner());
        let sig = ctrl_type as i32;
        subs.retain(|tx| tx.send(sig).is_ok());
        TRUE
    }

    pub(super) fn subscribe() -> io::Result<Receiver<i32>> {
        let result = REGISTERED.get_or_init(|| {
            // SAFETY: `ctrl_handler` is a valid `extern "system"` callback matching `PHANDLER_ROUTINE`,
            // and Windows invokes it on a dedicated OS thread so locking and channel sends are safe.
            let ok = unsafe { SetConsoleCtrlHandler(Some(ctrl_handler), TRUE) };
            if ok == 0 {
                Err(io::Error::last_os_error())
            } else {
                Ok(())
            }
        });
        if let Err(err) = result {
            return Err(io::Error::new(err.kind(), err.to_string()));
        }
        let (tx, rx) = mpsc::channel();
        SUBSCRIBERS
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(tx);
        Ok(rx)
    }
}
