// Real terminal write sinks (Unix PTY or Windows kernel pipe) and byte-counting writer for headless TUI frames.

use std::io::{self, Write};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

// Counts bytes flushed by CrosstermBackend into a real pty (unix) or a kernel pipe (windows).
pub(super) struct CountingWriter {
    out: Box<dyn Write + Send>,
    bytes: Arc<AtomicU64>,
}

impl CountingWriter {
    pub(super) fn new(out: Box<dyn Write + Send>, bytes: Arc<AtomicU64>) -> Self {
        Self { out, bytes }
    }
}

impl Write for CountingWriter {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let n = self.out.write(buf)?;
        self.bytes.fetch_add(n as u64, Ordering::Relaxed);
        Ok(n)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.out.flush()
    }
}

pub(super) fn terminal_sink(cols: u16, rows: u16) -> Box<dyn Write + Send> {
    #[cfg(unix)]
    {
        Box::new(unix::PtyWriter::open(cols, rows))
    }
    #[cfg(target_os = "windows")]
    {
        let _ = (cols, rows);
        windows::PipeWriter::open()
            .map(|w| Box::new(w) as Box<dyn Write + Send>)
            .unwrap_or_else(|| Box::new(io::sink()))
    }
    #[cfg(not(any(unix, target_os = "windows")))]
    {
        let _ = (cols, rows);
        Box::new(io::sink())
    }
}

// Kernel pipe plus a sleeping drain thread on Windows so frame writes exercise real kernel I/O instead of io::sink().
#[cfg(target_os = "windows")]
mod windows {
    use std::ffi::c_void;
    use std::fs::File;
    use std::io::{self, Read, Write};
    use std::os::windows::io::FromRawHandle;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn CreatePipe(
            read_pipe: *mut isize,
            write_pipe: *mut isize,
            lp_pipe_attributes: *const c_void,
            n_size: u32,
        ) -> i32;
    }

    pub(super) struct PipeWriter {
        write: File,
        _drain: Option<std::thread::JoinHandle<()>>,
    }

    impl PipeWriter {
        pub(super) fn open() -> Option<Self> {
            let mut read_raw: isize = 0;
            let mut write_raw: isize = 0;
            let ok = unsafe { CreatePipe(&mut read_raw, &mut write_raw, std::ptr::null(), 65_536) };
            if ok == 0 {
                return None;
            }
            let mut read = unsafe { File::from_raw_handle(read_raw as *mut c_void) };
            let write = unsafe { File::from_raw_handle(write_raw as *mut c_void) };
            let drain = std::thread::Builder::new()
                .name("bench-pipe-drain".to_string())
                .spawn(move || {
                    let mut buf = [0u8; 8192];
                    loop {
                        match read.read(&mut buf) {
                            Ok(0) => break,
                            Ok(_) => {}
                            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                            Err(_) => break,
                        }
                    }
                })
                .ok()?;
            Some(Self {
                write,
                _drain: Some(drain),
            })
        }
    }

    impl Write for PipeWriter {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            self.write.write(buf)
        }

        fn flush(&mut self) -> io::Result<()> {
            self.write.flush()
        }
    }
}

// The writing end of a pseudo terminal: a drain thread reads the master so a write never blocks, and every byte travels the kernel line discipline a real terminal applies.
#[cfg(unix)]
mod unix {
    use std::fs::File;
    use std::io::{self, Read, Write};
    #[cfg(not(target_os = "android"))]
    use std::os::unix::io::FromRawFd;

    #[cfg(not(target_os = "android"))]
    #[repr(C)]
    struct Winsize {
        ws_row: u16,
        ws_col: u16,
        ws_xpixel: u16,
        ws_ypixel: u16,
    }

    // openpty lives in libutil on Linux/FreeBSD and in libSystem on Apple; Android API 21 lacks both libutil and openpty, so it falls back to /dev/null.
    #[cfg(any(target_os = "linux", target_os = "freebsd"))]
    #[link(name = "util")]
    unsafe extern "C" {
        fn openpty(
            amaster: *mut i32,
            aslave: *mut i32,
            name: *mut i8,
            termp: *const core::ffi::c_void,
            winp: *const Winsize,
        ) -> i32;
    }
    #[cfg(all(
        unix,
        not(any(target_os = "linux", target_os = "freebsd", target_os = "android"))
    ))]
    unsafe extern "C" {
        fn openpty(
            amaster: *mut i32,
            aslave: *mut i32,
            name: *mut i8,
            termp: *const core::ffi::c_void,
            winp: *const Winsize,
        ) -> i32;
    }

    pub(super) struct PtyWriter {
        slave: File,
        // The master stays open for the writer's lifetime so the peer never sees a hangup.
        _master: Option<File>,
        _drain: Option<std::thread::JoinHandle<()>>,
    }

    impl PtyWriter {
        pub(super) fn open(cols: u16, rows: u16) -> Self {
            match open_pty(cols, rows) {
                Some((master, slave)) => {
                    let drain = spawn_drain(&master);
                    Self {
                        slave,
                        _master: Some(master),
                        _drain: drain,
                    }
                }
                None => Self::null(),
            }
        }

        fn null() -> Self {
            let devnull = File::options()
                .write(true)
                .open("/dev/null")
                .expect("/dev/null is always writable");
            Self {
                slave: devnull,
                _master: None,
                _drain: None,
            }
        }
    }

    impl Write for PtyWriter {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            self.slave.write(buf)
        }

        fn flush(&mut self) -> io::Result<()> {
            self.slave.flush()
        }
    }

    #[cfg(target_os = "android")]
    fn open_pty(_cols: u16, _rows: u16) -> Option<(File, File)> {
        None
    }

    #[cfg(not(target_os = "android"))]
    fn open_pty(cols: u16, rows: u16) -> Option<(File, File)> {
        let ws = Winsize {
            ws_row: rows,
            ws_col: cols,
            ws_xpixel: 0,
            ws_ypixel: 0,
        };
        let mut master: i32 = -1;
        let mut slave: i32 = -1;
        let rc = unsafe {
            openpty(
                &mut master,
                &mut slave,
                std::ptr::null_mut(),
                std::ptr::null(),
                &ws,
            )
        };
        if rc != 0 {
            return None;
        }
        let master = unsafe { File::from_raw_fd(master) };
        let slave = unsafe { File::from_raw_fd(slave) };
        Some((master, slave))
    }

    // The drain blocks on read: it sleeps until the slave writes and burns no CPU, so the worker's own CPU figure stays clean.
    fn spawn_drain(master: &File) -> Option<std::thread::JoinHandle<()>> {
        let mut read_end = master.try_clone().ok()?;
        std::thread::Builder::new()
            .name("bench-pty-drain".to_string())
            .spawn(move || {
                let mut buf = [0u8; 8192];
                loop {
                    match read_end.read(&mut buf) {
                        Ok(0) => break,
                        Ok(_) => {}
                        Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                        Err(_) => break,
                    }
                }
            })
            .ok()
    }
}
