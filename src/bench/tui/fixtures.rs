// Workspace fixture generator for TUI benchmarks (text files, real Rust hubs, and standalone fallback modules).

use std::path::Path;

use anyhow::Result;

use crate::bench::gateway::BenchFixtures;

pub(super) fn generate_fixtures(work_dir: &Path) -> Result<BenchFixtures> {
    let mut txt = Vec::new();
    for idx in 0..4 {
        let name = format!("fixture_{idx}.txt");
        let mut content = String::new();
        for line in 1..=200 {
            let parity = if line % 2 == 0 { "even" } else { "odd" };
            content.push_str(&format!(
                "L{line:04} {parity}_line_payload_digit_{}\n",
                line % 10
            ));
        }
        std::fs::write(work_dir.join(&name), content)?;
        txt.push(name);
    }
    // Copy this repo's own `src/ui` tree when available so `grep` and `read` benchmark real Rust code and hub views; fall back to generated modules otherwise.
    std::fs::write(
        work_dir.join("Cargo.toml"),
        "[package]\nname = \"bench_workspace\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
    )?;
    let src_dir = work_dir.join("src");
    std::fs::create_dir_all(&src_dir)?;
    let mut rs_hubs = Vec::new();
    let mut rs_files = Vec::new();
    let self_ui = std::env::current_dir()
        .ok()
        .map(|d| d.join("src").join("ui"))
        .filter(|p| p.is_dir());
    if let Some(ui_src) = self_ui {
        copy_rs_tree(
            &ui_src,
            &src_dir.join("ui"),
            work_dir,
            &mut rs_hubs,
            &mut rs_files,
        )?;
        rs_hubs.sort();
        rs_files.sort();
        rs_hubs.truncate(8);
        rs_files.truncate(8);
    } else {
        let mod_dir = src_dir.join("bench_mod");
        std::fs::create_dir_all(&mod_dir)?;
        std::fs::write(
            src_dir.join("lib.rs"),
            "pub mod bench_mod;\npub use bench_mod::BenchState;\n",
        )?;
        std::fs::write(
            mod_dir.join("mod.rs"),
            "pub mod part_0;\npub mod part_1;\npub mod part_2;\npub mod part_3;\npub use part_0::BenchState;\n",
        )?;
        rs_hubs.push("src/lib.rs".to_string());
        rs_hubs.push("src/bench_mod/mod.rs".to_string());
        for idx in 0..4 {
            let mut rs = if idx == 0 {
                "pub struct BenchState {\n    pub count: usize,\n}\n\nimpl BenchState {\n    pub fn step(&mut self, delta: usize) -> usize {\n        self.count += delta;\n        self.count\n    }\n}\n\n".to_string()
            } else {
                "use super::part_0::BenchState;\n\n".to_string()
            };
            for fn_idx in 0..10 {
                let extra = if idx > 0 && fn_idx == 0 {
                    "    let mut st = BenchState { count: x };\n    let _ = st.step(1);\n"
                } else {
                    ""
                };
                rs.push_str(&format!(
                    "// TODO_BENCH module {idx} fn {fn_idx}\npub fn bench_fn_{idx}_{fn_idx}(x: usize) -> usize {{\n{extra}    let parity_line = x % 2;\n    let payload_digit = (x + {fn_idx}) % 10;\n    parity_line + payload_digit\n}}\n\n"
                ));
            }
            let name = format!("part_{idx}.rs");
            std::fs::write(mod_dir.join(&name), rs)?;
            rs_files.push(format!("src/bench_mod/{name}"));
        }
    }
    Ok(BenchFixtures {
        txt,
        rs_hubs,
        rs_files,
    })
}

fn copy_rs_tree(
    src: &Path,
    dst: &Path,
    work_dir: &Path,
    rs_hubs: &mut Vec<String>,
    rs_files: &mut Vec<String>,
) -> Result<()> {
    std::fs::create_dir_all(dst)?;
    for entry in std::fs::read_dir(src)? {
        let entry = entry?;
        let ty = entry.file_type()?;
        let from = entry.path();
        let to = dst.join(entry.file_name());
        if ty.is_dir() {
            copy_rs_tree(&from, &to, work_dir, rs_hubs, rs_files)?;
        } else if ty.is_file() && from.extension().and_then(|e| e.to_str()) == Some("rs") {
            std::fs::copy(&from, &to)?;
            if let Ok(rel) = to.strip_prefix(work_dir) {
                let rel_str = rel.to_string_lossy().replace('\\', "/");
                if from.file_name().and_then(|n| n.to_str()) == Some("mod.rs") {
                    rs_hubs.push(rel_str);
                } else {
                    rs_files.push(rel_str);
                }
            }
        }
    }
    Ok(())
}
