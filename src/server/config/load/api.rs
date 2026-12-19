// The config's read side: effective values, resolved paths, and the accessors the server asks for.

use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
#[cfg(feature = "browser")]
use std::sync::Arc;

use anyhow::anyhow;
use serde_yaml::Mapping;

use super::super::model::{self, ResolvedModel};
use super::super::notice::ConfigNotice;
use super::super::paths::{self, ConfigPaths};
use super::super::profile::{self, ResolvedProfile};
use super::super::registry::{self, Value};
#[cfg(feature = "browser")]
use super::super::rules::Rules;
use super::super::schema::{
    KEY_CONFIG_SERVER_AGENT_LOOP_AUTO_PREPARE, KEY_CONFIG_SERVER_AGENT_LOOP_MAX_TOOL_CALLS,
    KEY_CONFIG_SERVER_AGENT_LOOP_REQUEST_MAX_RETRIES,
    KEY_CONFIG_SERVER_AGENT_LOOP_REQUEST_RETRY_INTERVAL,
    KEY_CONFIG_SERVER_AGENT_LOOP_REQUEST_RETRY_TIMEOUT, KEY_CONFIG_SERVER_AGENT_LOOP_SCROOGE,
    KEY_CONFIG_SERVER_AGENT_LOOP_TOOLS_MEMO_FOLDER,
    KEY_CONFIG_SERVER_AGENT_LOOP_TOOLS_TASK_TIMEOUT_SECS,
    KEY_CONFIG_SERVER_AGENT_SKILL_AUTO_INJECTION, KEY_CONFIG_SERVER_AGENT_SUBAGENT_MAX_TOOL_CALLS,
    KEY_CONFIG_SERVER_AGENT_TOOLS_ALIASES, KEY_CONFIG_SERVER_AGENT_TOOLS_AUDIT_YOURSELF,
    KEY_CONFIG_SERVER_AGENT_TOOLS_FS_LANG_SUPPORT, KEY_CONFIG_SERVER_AGENT_TOOLS_GREP_DEEP_MAX,
    KEY_CONFIG_SERVER_AGENT_TOOLS_GREP_FOLD_MAX, KEY_CONFIG_SERVER_AGENT_TOOLS_OUTPUT_MAX_BYTES,
    KEY_CONFIG_SERVER_AGENT_TOOLS_OUTPUT_MAX_LINES,
    KEY_CONFIG_SERVER_AGENT_TOOLS_READ_PERSISTENT_DOCS, KEY_CONFIG_SERVER_AGENT_TOOLS_SHELL,
    KEY_CONFIG_SERVER_AGENT_TOOLS_SHELL_TIMEOUT, KEY_CONFIG_SERVER_API_DEFAULT_MODEL,
    KEY_CONFIG_SERVER_PLATFORM_HOME, KEY_CONFIG_SERVER_PRUNE_ON_REWIND,
    KEY_CONFIG_SERVER_REQUEST_COMPACT_INSTRUCTION_FILE,
    KEY_CONFIG_SERVER_REQUEST_COMPACT_RETAIN_TAIL, KEY_CONFIG_SERVER_REQUEST_STREAMING,
};
#[cfg(feature = "browser")]
use super::super::schema::{
    KEY_CONFIG_SERVER_AGENT_TOOLS_BROWSER_BIN, KEY_CONFIG_SERVER_AGENT_TOOLS_BROWSER_EXTRA_ARGS,
    KEY_CONFIG_SERVER_AGENT_TOOLS_BROWSER_IDLE_SECS,
    KEY_CONFIG_SERVER_AGENT_TOOLS_BROWSER_PROFILE_DIR,
};
use super::super::write;
use super::aliases;
use super::source::child;
use super::types::Config;

impl Config {
    pub fn paths(&self) -> &ConfigPaths {
        &self.inner.paths
    }

    // The inline budget one tool result gets: lines, bytes.
    pub fn limits(&self) -> (usize, usize) {
        let effective = self.effective(None);
        let int = |key: &'static str| {
            effective
                .values
                .get(key)
                .and_then(Value::as_int)
                .unwrap_or(0)
                .max(0) as usize
        };
        (
            int(KEY_CONFIG_SERVER_AGENT_TOOLS_OUTPUT_MAX_LINES),
            int(KEY_CONFIG_SERVER_AGENT_TOOLS_OUTPUT_MAX_BYTES),
        )
    }

    // What `grep` expands and what it folds. Every count is a threshold, never a target.
    pub fn grep_limits(&self) -> (usize, usize) {
        let effective = self.effective(None);
        let count = |key: &'static str, fallback: usize| {
            effective
                .values
                .get(key)
                .and_then(Value::as_int)
                .map(|n| n.max(0) as usize)
                .unwrap_or(fallback)
        };
        (
            count(KEY_CONFIG_SERVER_AGENT_TOOLS_GREP_DEEP_MAX, 6),
            count(KEY_CONFIG_SERVER_AGENT_TOOLS_GREP_FOLD_MAX, 25),
        )
    }

    // The shell backend this session runs its command lines on; the first unanswered start detects one and writes it here.
    pub fn shell(&self) -> anyhow::Result<crate::platform::shell::Shell> {
        let effective = self.effective(None);
        let name = effective
            .values
            .get(KEY_CONFIG_SERVER_AGENT_TOOLS_SHELL)
            .and_then(Value::as_text);
        let name = name.map(str::trim).unwrap_or_default();
        if !name.is_empty() && name != "auto" {
            return crate::platform::shell::Shell::resolve(name);
        }
        let shell = crate::platform::shell::Shell::detect()?;
        write::write_key(
            &self.shell_target(),
            &["config", "server", "agent", "tools", "shell"],
            shell.name(),
        )?;
        if let Ok(mut cache) = self.inner.cache.lock() {
            cache.clear();
        }
        if let Ok(mut cache) = self.inner.scoped.lock() {
            cache.clear();
        }
        Ok(shell)
    }

    // One shell command's wall-clock cap.
    pub fn shell_timeout(&self) -> std::time::Duration {
        let seconds = self
            .effective(None)
            .values
            .get(KEY_CONFIG_SERVER_AGENT_TOOLS_SHELL_TIMEOUT)
            .and_then(Value::as_int)
            .unwrap_or(600)
            .max(1);
        std::time::Duration::from_secs(seconds as u64)
    }

    // Whether warn-tier tool actions require single-shot user approval instead of running with a warning.
    pub fn audit_yourself(&self) -> bool {
        self.effective(None)
            .values
            .get(KEY_CONFIG_SERVER_AGENT_TOOLS_AUDIT_YOURSELF)
            .and_then(Value::as_bool)
            .unwrap_or(false)
    }

    // The user's aliases from config, fixed for every session.
    pub fn aliases(&self) -> BTreeMap<String, String> {
        self.effective(None)
            .values
            .get(KEY_CONFIG_SERVER_AGENT_TOOLS_ALIASES)
            .and_then(Value::as_list)
            .unwrap_or(&[])
            .iter()
            .filter_map(|entry| aliases::split(entry).ok())
            .collect()
    }

    // Documents the user keeps current: `.md` stems, upper-cased, blanks dropped.
    pub fn persistent_docs(&self) -> Vec<String> {
        self.effective(None)
            .values
            .get(KEY_CONFIG_SERVER_AGENT_TOOLS_READ_PERSISTENT_DOCS)
            .and_then(Value::as_list)
            .unwrap_or(&[])
            .iter()
            .map(|doc| doc.trim().to_ascii_uppercase())
            .filter(|doc| !doc.is_empty())
            .collect()
    }

    // Whether FS writes run external language tools: parse gates, static checks, targeted tests, and commit-time formatting.
    pub fn fs_lang_support(&self) -> bool {
        self.effective(None)
            .values
            .get(KEY_CONFIG_SERVER_AGENT_TOOLS_FS_LANG_SUPPORT)
            .and_then(Value::as_bool)
            .unwrap_or(true)
    }
    #[cfg(feature = "browser")]
    // What the web tool launches with.
    pub fn browser(&self) -> crate::server::config::BrowserOptions {
        let effective = self.effective(None);
        let value = |key: &'static str| effective.values.get(key);
        let path = |key: &'static str| value(key).and_then(Value::as_text).map(PathBuf::from);
        crate::server::config::BrowserOptions {
            bin: path(KEY_CONFIG_SERVER_AGENT_TOOLS_BROWSER_BIN),
            profile_dir: path(KEY_CONFIG_SERVER_AGENT_TOOLS_BROWSER_PROFILE_DIR),
            idle: std::time::Duration::from_secs(
                value(KEY_CONFIG_SERVER_AGENT_TOOLS_BROWSER_IDLE_SECS)
                    .and_then(Value::as_int)
                    .unwrap_or(600)
                    .max(1) as u64,
            ),
            extra_args: value(KEY_CONFIG_SERVER_AGENT_TOOLS_BROWSER_EXTRA_ARGS)
                .and_then(Value::as_list)
                .unwrap_or(&[])
                .to_vec(),
        }
    }

    // The tool-call budget a sub-session gets when its call names none.
    pub fn subagent_budget(&self) -> u32 {
        self.effective(None)
            .values
            .get(KEY_CONFIG_SERVER_AGENT_SUBAGENT_MAX_TOOL_CALLS)
            .and_then(Value::as_int)
            .unwrap_or(1000)
            .max(0)
            .min(u32::MAX as i64) as u32
    }

    // How long one sub-session may run before the loop stops it.
    pub fn task_timeout(&self) -> std::time::Duration {
        let seconds = self
            .effective(None)
            .values
            .get(KEY_CONFIG_SERVER_AGENT_LOOP_TOOLS_TASK_TIMEOUT_SECS)
            .and_then(Value::as_int)
            .unwrap_or(3600)
            .max(1);
        std::time::Duration::from_secs(seconds as u64)
    }

    // Where exported spill texts and artifact files land: `<temp>/mypi`.
    pub fn export_dir(&self) -> PathBuf {
        crate::platform::env::temp_dir().join("mypi")
    }

    pub fn models(&self) -> impl Iterator<Item = (&str, &model::ModelEntry)> {
        self.inner.models.models()
    }

    pub fn model_by_id(&self, address: &str) -> Option<ResolvedModel> {
        self.inner.models.model_by_id(address)
    }

    pub fn resolve_key(&self, provider: &model::Provider) -> String {
        self.inner.models.resolve_key(provider)
    }

    pub fn default_model(&self, profile: Option<&str>, cwd: &Path) -> Option<ResolvedModel> {
        let effective = self.effective_in(cwd, profile);
        let configured = effective
            .values
            .get(KEY_CONFIG_SERVER_API_DEFAULT_MODEL)
            .and_then(Value::as_text);
        self.inner.models.default_model(configured)
    }

    #[cfg(feature = "browser")]
    // The site rules the web tool narrows a page with: one read, at load.
    pub fn web_rules(&self) -> Arc<Rules> {
        Arc::clone(&self.inner.web_rules)
    }

    pub fn notices(&self, profile: Option<&str>) -> Vec<ConfigNotice> {
        let mut out = self.inner.load_notices.clone();
        out.extend(self.effective(profile).notices.iter().cloned());
        if let Ok(runtime) = self.inner.runtime.lock() {
            out.extend(runtime.iter().cloned());
        }
        let mut seen = HashSet::new();
        out.retain(|notice| {
            seen.insert((
                notice.key.clone(),
                notice.file.clone(),
                notice.problem.clone(),
            ))
        });
        out
    }

    // One profile, as the project at `cwd` has it: the folder is looked for in that project's `.mypi`, then in the global root.
    pub fn resolve_profile(
        &self,
        name: Option<&str>,
        cwd: &Path,
    ) -> anyhow::Result<ResolvedProfile> {
        let scope = self.scope(cwd);
        let name = name.unwrap_or(profile::DEFAULT_PROFILE);
        let compact = self
            .effective_in(cwd, Some(name))
            .values
            .get(KEY_CONFIG_SERVER_REQUEST_COMPACT_INSTRUCTION_FILE)
            .and_then(Value::as_text)
            .map(PathBuf::from);
        let mut notices = Vec::new();
        let resolved = profile::resolve(&scope.paths, name, compact.as_deref(), &mut notices);
        if let Ok(mut runtime) = self.inner.runtime.lock() {
            runtime.extend(notices);
        }
        resolved
    }

    pub fn set_default_model(&self, id: &str) -> anyhow::Result<PathBuf> {
        self.inner
            .models
            .model_by_id(id)
            .ok_or_else(|| anyhow!("unknown model: {id}"))?;
        let target = self.write_target();
        write::write_key(&target, &["config", "server", "api", "defaultModel"], id)?;
        if let Ok(mut cache) = self.inner.cache.lock() {
            cache.clear();
        }
        if let Ok(mut cache) = self.inner.scoped.lock() {
            cache.clear();
        }
        Ok(target)
    }
    // Every provider the request half can reach, credentials expanded.
    pub fn providers(&self) -> Vec<model::Provider> {
        self.inner
            .models
            .providers
            .iter()
            .map(|provider| model::Provider {
                name: provider.name.clone(),
                base_url: provider.base_url.clone(),
                protocol: provider.protocol,
                api_key: self.inner.models.resolve_key(provider),
                auth_header: provider.auth_header,
                custom_headers: provider.custom_headers.clone(),
                retry_statuses: provider.retry_statuses.clone(),
                models: provider.models.clone(),
            })
            .collect()
    }

    // The declared output cap of every configured model, keyed `provider:model`.
    pub fn output_caps(&self) -> std::collections::BTreeMap<String, u32> {
        let mut caps = std::collections::BTreeMap::new();
        for (provider, entry) in self.models() {
            let address = format!("{provider}:{}", entry.id);
            let Some(cap) = entry
                .max_output_tokens
                .and_then(|cap| u32::try_from(cap).ok())
            else {
                panic!("models.yml: {address} has no maxOutputTokens")
            };
            caps.insert(address, cap);
        }
        caps
    }

    // Where memo exports land; empty = the platform's download folder.
    pub fn memo_folder(&self) -> Option<PathBuf> {
        let effective = self.effective(None);
        let named = effective
            .values
            .get(KEY_CONFIG_SERVER_AGENT_LOOP_TOOLS_MEMO_FOLDER)
            .and_then(|value| value.as_text())
            .map(str::trim)
            .filter(|path| !path.is_empty())?;
        crate::platform::env::expand(named)
    }

    // What `~` stands for: the configured directory; empty = this platform's own home.
    pub fn home(&self) -> Option<PathBuf> {
        self.effective(None)
            .values
            .get(KEY_CONFIG_SERVER_PLATFORM_HOME)
            .and_then(|value| value.as_text())
            .map(str::trim)
            .filter(|path| !path.is_empty())
            .map(PathBuf::from)
    }

    // Tool-round fence; `None` turns it off.
    pub fn tool_rounds(&self) -> Option<usize> {
        match self
            .effective(None)
            .values
            .get(KEY_CONFIG_SERVER_AGENT_LOOP_MAX_TOOL_CALLS)
        {
            Some(Value::BoolOrInt(registry::BoolOrInt::Int(n))) => {
                Some(usize::try_from(*n).unwrap_or(0))
            }
            Some(Value::Int(n)) => Some(usize::try_from(*n).unwrap_or(0)),
            _ => None,
        }
    }

    // Whether a session's first message and its first after a compaction carry the workspace preparation.
    pub fn auto_prepare(&self) -> bool {
        self.effective(None)
            .values
            .get(KEY_CONFIG_SERVER_AGENT_LOOP_AUTO_PREPARE)
            .and_then(Value::as_bool)
            .unwrap_or(false)
    }

    // Forbid a model change mid-session.
    pub fn scrooge(&self) -> bool {
        self.effective(None)
            .values
            .get(KEY_CONFIG_SERVER_AGENT_LOOP_SCROOGE)
            .and_then(Value::as_bool)
            .unwrap_or(false)
    }

    // Whether a skill lists itself in a new session's first message.
    pub fn skill_auto_injection(&self) -> bool {
        self.effective(None)
            .values
            .get(KEY_CONFIG_SERVER_AGENT_SKILL_AUTO_INJECTION)
            .and_then(Value::as_bool)
            .unwrap_or(false)
    }

    // Retries after the first attempt.
    pub fn retry_attempts(&self) -> u32 {
        self.effective(None)
            .values
            .get(KEY_CONFIG_SERVER_AGENT_LOOP_REQUEST_MAX_RETRIES)
            .and_then(Value::as_int)
            .unwrap_or(10)
            .max(0) as u32
    }

    // How long to wait between attempts.
    pub fn retry_interval(&self) -> std::time::Duration {
        let seconds = self
            .effective(None)
            .values
            .get(KEY_CONFIG_SERVER_AGENT_LOOP_REQUEST_RETRY_INTERVAL)
            .and_then(Value::as_int)
            .unwrap_or(30)
            .max(0) as u64;
        std::time::Duration::from_secs(seconds)
    }

    // How long one attempt waits for the response head.
    pub fn retry_timeout(&self) -> std::time::Duration {
        let seconds = self
            .effective(None)
            .values
            .get(KEY_CONFIG_SERVER_AGENT_LOOP_REQUEST_RETRY_TIMEOUT)
            .and_then(Value::as_int)
            .unwrap_or(120)
            .max(1) as u64;
        std::time::Duration::from_secs(seconds)
    }

    // One piece per chunk rather than per block.
    pub fn streaming_immediate(&self) -> bool {
        self.effective(None)
            .values
            .get(KEY_CONFIG_SERVER_REQUEST_STREAMING)
            .and_then(Value::as_text)
            .map(|text| text == "immediate")
            .unwrap_or(true)
    }

    // Whether a rewind prunes in place (true) or forks a new branch (false).
    pub fn prune_on_rewind(&self) -> bool {
        self.effective(None)
            .values
            .get(KEY_CONFIG_SERVER_PRUNE_ON_REWIND)
            .and_then(Value::as_bool)
            .unwrap_or(false)
    }

    // Characters a compaction keeps when the caller names no budget.
    pub fn retain_tail(&self) -> usize {
        self.effective(None)
            .values
            .get(KEY_CONFIG_SERVER_REQUEST_COMPACT_RETAIN_TAIL)
            .and_then(Value::as_int)
            .unwrap_or(0)
            .max(0) as usize
    }

    // The profile names the project at `cwd` may open with.
    pub fn profiles(&self, cwd: &Path) -> Vec<String> {
        let scope = self.scope(cwd);
        profile::list(&scope.paths, &mut Vec::new())
    }

    fn write_target(&self) -> PathBuf {
        self.layer_target("server.api", "defaultModel")
    }

    // Where a detected shell lands: the layer that already holds the key, else the global file.
    fn shell_target(&self) -> PathBuf {
        self.layer_target("server.agent.tools", "shell")
    }

    // The file one key is written to: the layer that already holds it, else the global one.
    fn layer_target(&self, section: &str, leaf: &str) -> PathBuf {
        let has = |layer: &Option<(PathBuf, Mapping)>| {
            layer
                .as_ref()
                .and_then(|(_, m)| child(m, section))
                .and_then(|m| m.get(leaf))
                .is_some()
        };
        if has(&self.inner.layers.project)
            && let Some((path, _)) = &self.inner.layers.project
        {
            return path.clone();
        }
        if let Some((path, _)) = &self.inner.layers.global {
            return path.clone();
        }
        self.inner
            .paths
            .global_root()
            .map(|r| r.join(paths::CONFIG_FILE))
            .unwrap_or_else(|| PathBuf::from(paths::CONFIG_FILE))
    }
}
