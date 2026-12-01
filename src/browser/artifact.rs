// Files the model reads back instead of receiving inline: the DOM as HTML, and screenshots.

use std::path::PathBuf;

use anyhow::{Context, Result, anyhow};

// <temp>/mypi/web, one level, named for the site the file came from.
fn dir() -> PathBuf {
    std::env::temp_dir().join("mypi").join("web")
}

// Write one file and answer its path: a site's files are numbered, and the name is taken before it is written, so two calls at once cannot land on one.
pub(crate) fn save(site: &str, extension: &str, bytes: &[u8]) -> Result<PathBuf> {
    let dir = dir();
    std::fs::create_dir_all(&dir).with_context(|| format!("cannot create {}", dir.display()))?;
    for n in 1.. {
        let path = dir.join(format!("{site}-{n}.{extension}"));
        let mut file = match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
        {
            Ok(file) => file,
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e).with_context(|| format!("cannot create {}", path.display())),
        };
        return std::io::Write::write_all(&mut file, bytes)
            .with_context(|| format!("cannot write {}", path.display()))
            .map(|()| path);
    }
    Err(anyhow!("no free name left in {}", dir.display()))
}
