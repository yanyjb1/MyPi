// Skill discovery: scan project and global skill folders for SKILL.md frontmatter.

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
    pub path: PathBuf,
}

impl Skill {
    // The name every caller addresses this skill by: the scope tag, then the frontmatter's name.
    pub fn id(&self) -> String {
        format!("{}:{}", self.scope.tag(), self.name)
    }

    // The SKILL.md body with the frontmatter stripped, read on every call.
    pub fn body(&self) -> String {
        match std::fs::read_to_string(&self.path) {
            Ok(text) => body_of(&text).to_string(),
            Err(_) => String::new(),
        }
    }
}

// Skill roots, scope by scope: inside one scope the first name wins.
pub fn roots(cwd: &Path) -> Vec<(Scope, PathBuf)> {
    let mut out = vec![
        (Scope::Project, cwd.join(".mypi").join("skills")),
        (Scope::Project, cwd.join(".agents").join("skills")),
        (
            Scope::Global,
            crate::platform::env::config_dir().join("skills"),
        ),
    ];
    if let Some(home) = crate::platform::env::home() {
        out.push((Scope::Global, home.join(".agents").join("skills")));
    }
    out
}

// Every skill under the roots, first name wins within its own scope.
pub fn scan(cwd: &Path) -> Vec<Skill> {
    let mut seen: Vec<(Scope, String)> = Vec::new();
    let mut out: Vec<Skill> = Vec::new();
    for (scope, root) in roots(cwd) {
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
            out.push(Skill {
                scope,
                name,
                description,
                path,
            });
        }
    }
    out
}

// The body of one skill, addressed as `<scope>:<name>`.
pub fn read(cwd: &Path, id: &str) -> Option<String> {
    let (scope, name) = id_of(id)?;
    scan(cwd)
        .into_iter()
        .find(|skill| skill.scope == scope && skill.name == name)
        .map(|skill| skill.body())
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

// A scoped name split into its two halves; a bare name names no skill.
fn id_of(id: &str) -> Option<(Scope, &str)> {
    let (tag, name) = id.split_once(':')?;
    Some((Scope::parse(tag)?, name))
}

fn files(root: &Path) -> Vec<PathBuf> {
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
            } else if path.file_name().and_then(|name| name.to_str()) == Some("SKILL.md") {
                out.push(path);
            }
        }
    }
    out.sort();
    out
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
