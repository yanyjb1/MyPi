// Reading pictures off this machine and off the web, on a thread of its own, and keeping the decoded ones in hand.

use std::collections::HashMap;
use std::io::Read;
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::time::Duration;

use image::DynamicImage;

// What a browser says about itself, so a host serving a hotlink-protected picture answers rather than refusing.
const AGENT: &str = "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";

// How long one picture's dial and read may take before it is called unreachable.
const LIMIT: Duration = Duration::from_secs(30);

// Decoded pictures kept in hand; the oldest leaves first, so a long conversation costs a few screens of memory rather than a whole conversation of it.
const KEEP: usize = 6;

// What one address holds right now.
pub enum State {
    Ready,
    Loading,
    Failed(String),
}

// The cache, the requests already out, and the worker, which starts the first time a picture is wanted.
#[derive(Default)]
pub struct Fetcher {
    cache: HashMap<String, Result<DynamicImage, String>>,
    order: Vec<String>,
    asking: Vec<String>,
    worker: Option<Worker>,
}

// The one thread pictures are read on, and the two doors it answers on.
struct Worker {
    jobs: Sender<String>,
    done: Receiver<(String, Result<DynamicImage, String>)>,
}

impl Worker {
    // `None` = the thread could not start, and no picture will ever be read.
    fn start() -> Option<Worker> {
        let (jobs, work) = mpsc::channel::<String>();
        let (answer, done) = mpsc::channel();
        // One worker: a picture is read while the page keeps drawing, and the bell wakes the loop when it lands.
        std::thread::Builder::new()
            .name("tui-figures".to_string())
            .spawn(move || {
                for url in work.iter() {
                    if answer.send((url.clone(), read(&url))).is_err() {
                        return;
                    }
                }
            })
            .ok()?;
        Some(Worker { jobs, done })
    }
}

impl Fetcher {
    // What this address holds, asking for it the first time it is wanted.
    pub fn state(&mut self, url: &str) -> State {
        if let Some(held) = self.cache.get(url) {
            return match held {
                Ok(_) => State::Ready,
                Err(why) => State::Failed(why.clone()),
            };
        }
        self.ask(url);
        State::Loading
    }

    // The decoded picture itself, copied out so the page can own the one it paints.
    pub fn ready(&self, url: &str) -> Option<DynamicImage> {
        self.cache.get(url)?.as_ref().ok().cloned()
    }

    // Whether anything is still on its way.
    pub fn busy(&self) -> bool {
        !self.asking.is_empty()
    }

    // Take whatever landed since the last frame; `true` = something did, so the picture and the words are due again.
    pub fn drain(&mut self) -> bool {
        let mut landed = Vec::new();
        let mut gone = false;
        if let Some(worker) = &self.worker {
            loop {
                match worker.done.try_recv() {
                    Ok(pair) => landed.push(pair),
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => {
                        gone = true;
                        break;
                    }
                }
            }
        }
        let mut arrived = !landed.is_empty();
        for (url, held) in landed {
            self.land(url, held);
        }
        if gone {
            // The reader left with answers still owed: say so, or the page waits on a picture that never comes.
            self.worker = None;
            for url in std::mem::take(&mut self.asking) {
                self.land(url, Err("the picture reader stopped".to_string()));
                arrived = true;
            }
        }
        arrived
    }

    fn ask(&mut self, url: &str) {
        if self.asking.iter().any(|out| out == url) {
            return;
        }
        if self.worker.is_none() {
            self.worker = Worker::start();
        }
        let sent = self
            .worker
            .as_mut()
            .is_some_and(|worker| worker.jobs.send(url.to_string()).is_ok());
        if sent {
            self.asking.push(url.to_string());
            return;
        }
        // No reader to hand it to: record the failure, so the page says so instead of waiting forever.
        self.worker = None;
        self.land(url.to_string(), Err("no reader for pictures".to_string()));
    }

    fn land(&mut self, url: String, held: Result<DynamicImage, String>) {
        self.asking.retain(|out| *out != url);
        self.cache.insert(url.clone(), held);
        self.order.retain(|each| *each != url);
        self.order.push(url);
        while self.order.len() > KEEP {
            let gone = self.order.remove(0);
            self.cache.remove(&gone);
        }
    }
}

// One picture, read whole: a path on this machine, or a web address with a browser's own headers.
fn read(url: &str) -> Result<DynamicImage, String> {
    let bytes = match super::collect::origin(url) {
        super::collect::Origin::Local => {
            std::fs::read(expand(url)).map_err(|e| format!("{url}: {e}"))?
        }
        super::collect::Origin::Web => over_http(url)?,
    };
    image::load_from_memory(&bytes).map_err(|e| format!("cannot decode {url}: {e}"))
}

// A leading `~` means this process's home, as it does everywhere else in the front end.
fn expand(url: &str) -> std::path::PathBuf {
    crate::platform::env::expand(url).unwrap_or_else(|| std::path::PathBuf::from(url))
}

// One web picture: the agent a browser would send, and the picture's own address as the referrer, which is what a hotlink check reads.
fn over_http(url: &str) -> Result<Vec<u8>, String> {
    let mut request = crate::platform::http::Request::get(url);
    request
        .headers
        .push(("User-Agent".to_string(), AGENT.to_string()));
    request.headers.push((
        "Accept".to_string(),
        "image/avif,image/webp,image/png,image/*;q=0.8,*/*;q=0.5".to_string(),
    ));
    request
        .headers
        .push(("Referer".to_string(), url.to_string()));
    let mut response =
        crate::platform::http::fetch(request, Some(LIMIT)).map_err(|e| format!("{url}: {e}"))?;
    if !(200..300).contains(&response.status) {
        return Err(format!("{url}: HTTP {}", response.status));
    }
    response.body.set_read_timeout(LIMIT);
    let mut bytes = Vec::new();
    response
        .body
        .read_to_end(&mut bytes)
        .map_err(|e| format!("{url}: {e}"))?;
    Ok(bytes)
}
