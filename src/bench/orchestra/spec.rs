// Writes a self-contained test config tree and the generated `.orch.yml` for one bench tier.

use std::path::Path;

use anyhow::Result;

// The generated experiment: one category of `roles` workers, `max_rounds: 3`, model `mock:bench-utf8`.
pub(crate) fn orch_yaml(judge_exe: &str, concurrency: usize, roles: usize) -> String {
    let judge_cmd = format!("\"{judge_exe}\" --bench judge");
    let judge =
        serde_json::to_string(&judge_cmd).unwrap_or_else(|_| "\"mypi --bench judge\"".to_string());
    format!(
        "judge: {judge}\nmax_rounds: 3\nconcurrency: {concurrency}\nretries: 0\nroles:\n  worker:\n    profile: bench-plain\n    model: mock:bench-utf8\n    label: \"worker-{{{{index}}}}\"\n    count: {roles}\n"
    )
}

// Seed a bench config root: mock provider, no-tool `bench-plain` profile, and a default model.
pub(crate) fn write_config(cfg_dir: &Path, base_url: &str) -> Result<()> {
    let profile_dir = cfg_dir.join("profiles").join("bench-plain");
    std::fs::create_dir_all(&profile_dir)?;
    let models = format!(
        "providers:\n  mock:\n    baseUrl: {base_url}\n    protocol: openai-deepseek\n    apiKey: bench-key\n    models:\n      - id: bench-utf8\n        maxOutputTokens: 4096\n        contextWindow: 1000000\n"
    );
    let config = "config:\n  server:\n    api:\n      defaultModel: mock:bench-utf8\n    agent:\n      skillAutoInjection: false\n";
    std::fs::write(cfg_dir.join("models.yml"), models)?;
    std::fs::write(cfg_dir.join("config.yaml"), config)?;
    std::fs::write(
        profile_dir.join("system.md"),
        "You are benchmark worker {{index}}.\n",
    )?;
    std::fs::write(profile_dir.join("tools.yaml"), "enabled: []\n")?;
    Ok(())
}
