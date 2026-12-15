// Skill discovery: scan project and global skill folders for SKILL.md frontmatter, and expose each skill's sibling references and scripts.

use std::path::{Path, PathBuf};

// Which folder set a skill came from: the working directory's own, or this user's.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    Project,
    Global,
}

impl Scope {
    // The tag a skill's name carries, and the only spelling a caller may address it by.
    pub const fn tag(self) -> &'static str {
        match self {
            Self::Project => "project",
            Self::Global => "global",
        }
    }

    fn parse(tag: &str) -> Option<Self> {
        match tag {
            "project" => Some(Self::Project),
            "global" => Some(Self::Global),
            _ => None,
        }
    }
}

// One skill folder found on disk, named by its SKILL.md frontmatter.
#[derive(Clone)]
pub struct Skill {
    pub scope: Scope,
    pub name: String,
    pub description: String,
    // The folder holding SKILL.md; its sibling references and scripts live under here.
    dir: PathBuf,
    // The shell env var that names this skill's scan root, so a script path can be spelled out.
    root_var: &'static str,
    // This folder under its root, forward-slashed, so `$root_var/rel` resolves on every platform.
    rel: String,
}

impl Skill {
    // The name every caller addresses this skill by: the scope tag, then the frontmatter's name.
    pub fn id(&self) -> String {
        format!("{}:{}", self.scope.tag(), self.name)
    }

    // The SKILL.md body with the frontmatter stripped, plus the resources it points at, read on every call.
    pub fn body(&self) -> String {
        let raw = std::fs::read_to_string(self.dir.join("SKILL.md"))
            .map(|text| body_of(&text).to_string())
            .unwrap_or_default();
        let appendix = self.appendix();
        if appendix.is_empty() {
            raw
        } else {
            format!("{}\n\n{}", raw.trim_end(), appendix.trim_end())
        }
    }

    // One sibling reference, addressed as `<id>:<rel>`; refused when the path climbs out of the folder.
    pub fn doc(&self, rel: &str) -> Option<String> {
        if rel.split('/').any(|part| part == "..") {
            return None;
        }
        std::fs::read_to_string(self.dir.join(rel)).ok()
    }

    // The reading guide appended to every body: the reference documents the skill tool can read, then the scripts shell can run.
    fn appendix(&self) -> String {
        let docs = self.doc_paths();
        let scripts = self.script_paths();
        let mut out = String::new();
        if !docs.is_empty() {
            out.push_str("Reference documents (read with the skill tool, name set to one of):\n");
            for doc in &docs {
                out.push_str("- ");
                out.push_str(doc);
                out.push('\n');
            }
        }
        if !scripts.is_empty() {
            out.push_str(&format!(
                "Scripts (run with the shell tool; this skill's folder is ${}):\n",
                self.root_path()
            ));
            for script in &scripts {
                out.push_str("- ");
                out.push_str(script);
                out.push('\n');
            }
        }
        out
    }

    // This skill's folder spelled from its root env var, e.g. `MYPI_PROJECT/foo`; the var alone when the folder is the root.
    fn root_path(&self) -> String {
        match self.rel.is_empty() {
            true => self.root_var.to_string(),
            false => format!("{}/{}", self.root_var, self.rel),
        }
    }

    // Every markdown reference beside SKILL.md, as the skill tool addresses it; SKILL.md itself is the body, not a reference.
    fn doc_paths(&self) -> Vec<String> {
        let skill_md = self.dir.join("SKILL.md");
        all_files(&self.dir)
            .into_iter()
            .filter(|path| path != &skill_md && path.extension().is_some_and(|ext| ext == "md"))
            .filter_map(|path| {
                path.strip_prefix(&self.dir)
                    .ok()
                    .map(|rel| format!("{}:{}", self.id(), slash(rel)))
            })
            .collect()
    }

    // Every file under scripts/, as a shell command whose full path starts at the root env var.
    fn script_paths(&self) -> Vec<String> {
        all_files(&self.dir.join("scripts"))
            .into_iter()
            .filter_map(|path| {
                path.strip_prefix(&self.dir)
                    .ok()
                    .map(|under| format!("${}/{}", self.root_path(), slash(under)))
            })
            .collect()
    }
}

// Skill roots, scope by scope: inside one scope the first name wins.
pub fn roots(cwd: &Path) -> Vec<(Scope, &'static str, PathBuf)> {
    let mut out = vec![
        (
            Scope::Project,
            "MYPI_PROJECT",
            cwd.join(".mypi").join("skills"),
        ),
        (
            Scope::Project,
            "AGENTS_PROJECT",
            cwd.join(".agents").join("skills"),
        ),
        (
            Scope::Global,
            "MYPI_GLOBAL",
            crate::platform::env::config_dir().join("skills"),
        ),
    ];
    if let Some(home) = crate::platform::env::home() {
        out.push((
            Scope::Global,
            "AGENTS_GLOBAL",
            home.join(".agents").join("skills"),
        ));
    }
    out
}

// The four scan roots as shell env vars, so a command can reach a skill folder outside the workspace.
pub fn env_vars(cwd: &Path) -> Vec<(&'static str, PathBuf)> {
    roots(cwd)
        .into_iter()
        .map(|(_, var, path)| (var, path))
        .collect()
}

// Every skill under the roots, first name wins within its own scope.
pub fn scan(cwd: &Path) -> Vec<Skill> {
    let mut seen: Vec<(Scope, String)> = Vec::new();
    let mut out: Vec<Skill> = Vec::new();
    for (scope, root_var, root) in roots(cwd) {
        for path in files(&root) {
            let Ok(text) = std::fs::read_to_string(&path) else {
                continue;
            };
            let Some((name, description)) = parse(&text) else {
                continue;
            };
            if seen.iter().any(|(held, at)| *held == scope && at == &name) {
                continue;
            }
            seen.push((scope, name.clone()));
            let dir = path.parent().map(Path::to_path_buf).unwrap_or_default();
            let rel = dir
                .strip_prefix(&root)
                .map(slash)
                .unwrap_or_else(|_| String::new());
            out.push(Skill {
                scope,
                name,
                description,
                dir,
                root_var,
                rel,
            });
        }
    }
    out
}

// The body of one skill, addressed as `<scope>:<name>`, or one sibling reference as `<scope>:<name>:<rel>`.
pub fn read(cwd: &Path, id: &str) -> Option<String> {
    let (tag, rest) = id.split_once(':')?;
    let scope = Scope::parse(tag)?;
    let (name, rel) = match rest.split_once(':') {
        Some((name, rel)) => (name, Some(rel)),
        None => (rest, None),
    };
    let skill = scan(cwd)
        .into_iter()
        .find(|skill| skill.scope == scope && skill.name == name)?;
    match rel {
        None => Some(skill.body()),
        Some(rel) => skill.doc(rel),
    }
}

// The list of scoped name and description, injected into the system prompt.
pub fn index(cwd: &Path) -> String {
    let skills = scan(cwd);
    if skills.is_empty() {
        return String::new();
    }
    let mut out = String::from("Available skills:\n");
    for skill in skills {
        out.push_str(&format!("- {}: {}\n", skill.id(), skill.description));
    }
    out
}

// Every SKILL.md under a root.
fn files(root: &Path) -> Vec<PathBuf> {
    all_files(root)
        .into_iter()
        .filter(|path| path.file_name().and_then(|name| name.to_str()) == Some("SKILL.md"))
        .collect()
}

// Every file under a directory, sorted.
fn all_files(root: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(read) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in read.flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else {
                out.push(path);
            }
        }
    }
    out.sort();
    out
}

// A path's segments joined by `/`, so it spells the same in a shell on every platform.
fn slash(path: &Path) -> String {
    path.components()
        .map(|part| part.as_os_str().to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join("/")
}

fn parse(text: &str) -> Option<(String, String)> {
    let rest = text.trim_start().strip_prefix("---")?;
    let end = rest.find("\n---")?;
    let front: Front = serde_yaml::from_str(&rest[..end]).ok()?;
    Some((front.name, front.description))
}

fn body_of(text: &str) -> &str {
    let trimmed = text.trim_start();
    if let Some(rest) = trimmed.strip_prefix("---")
        && let Some(end) = rest.find("\n---")
    {
        return rest[end + 4..].trim_start_matches('\n');
    }
    text
}

#[derive(serde::Deserialize)]
struct Front {
    name: String,
    #[serde(default)]
    description: String,
}
