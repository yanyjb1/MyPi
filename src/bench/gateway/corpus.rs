// Synthetic CJK/Markdown corpus and text generators used by the mock gateway.

use std::sync::OnceLock;

const MAX_CJK_LINE_CHARS: usize = 500;
const MAX_PARAGRAPH_LINES: usize = 200;
// 25 three-byte CJK scalars (75 UTF-8 bytes) so any char count slices cleanly at `n * 3`.
const CJK_UNIT: &str = "系统正在检查上下文结构并分析渲染路径与内存占用情况，";

pub(super) fn cjk_pool() -> &'static str {
    static POOL: OnceLock<String> = OnceLock::new();
    POOL.get_or_init(|| CJK_UNIT.repeat(84))
}

pub(super) fn next_rand(state: &mut u64) -> u64 {
    let mut x = *state;
    if x == 0 {
        x = 0x9e37_79b9_7f4a_7c15;
    }
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    *state = x;
    x
}

// Generate 0..=200 lines of CJK paragraphs, each line up to 500 CJK chars, capped at `max_chars` total.
pub(super) fn gen_cjk_paragraphs(seed: u64, max_chars: usize, non_empty: bool) -> String {
    if max_chars == 0 {
        return if non_empty {
            "完成。".to_string()
        } else {
            String::new()
        };
    }
    let mut rng = seed.wrapping_mul(0x9e37_79b9_7f4a_7c15).wrapping_add(1);
    let max_lines = (max_chars / 100).clamp(1, MAX_PARAGRAPH_LINES);
    let lines = (next_rand(&mut rng) % (max_lines as u64 + 1)) as usize;
    if lines == 0 {
        return if non_empty {
            "完成。".to_string()
        } else {
            String::new()
        };
    }
    let pool = cjk_pool();
    let mut out = String::with_capacity((lines * 768).min(max_chars * 3 + lines));
    let mut remaining = max_chars;
    for idx in 0..lines {
        if remaining == 0 {
            break;
        }
        if idx > 0 {
            out.push('\n');
        }
        let wanted = (next_rand(&mut rng) % MAX_CJK_LINE_CHARS as u64 + 1) as usize;
        let chars = wanted.min(remaining);
        let offset_chars = (next_rand(&mut rng) % 25) as usize;
        let start = offset_chars * 3;
        let end = start + chars * 3;
        out.push_str(&pool[start..end]);
        remaining -= chars;
    }
    out
}

// Build mixed Markdown prose, tables, inline styles, and fenced multi-language code blocks within `max_chars`.
pub(super) fn gen_markdown_body(seed: u64, max_chars: usize) -> String {
    if max_chars < 200 {
        return gen_cjk_paragraphs(seed, max_chars, true);
    }
    let mut rng = seed.wrapping_mul(0xD1B5_4A32_D192_ED03).wrapping_add(1);
    let mut out = String::with_capacity(max_chars.min(32_768));
    let mut remaining = max_chars;
    let pool = cjk_pool();
    let mut step = 0usize;
    while remaining > 0 {
        let pick = if step % 3 == 0 {
            let idx = (next_rand(&mut rng) % MD_BLOCKS.len() as u64) as usize;
            Some(MD_BLOCKS[idx])
        } else if step % 3 == 1 {
            let idx = (next_rand(&mut rng) % CODE_BLOCKS.len() as u64) as usize;
            Some(CODE_BLOCKS[idx])
        } else {
            None
        };
        if !out.is_empty() {
            if remaining <= 2 {
                break;
            }
            out.push_str("\n\n");
            remaining -= 2;
        }
        if let Some(block) = pick {
            let len = block.chars().count();
            if len <= remaining {
                out.push_str(block);
                remaining -= len;
                step += 1;
                continue;
            }
        }
        let wanted = (next_rand(&mut rng) % MAX_CJK_LINE_CHARS as u64 + 1) as usize;
        let chars = wanted.min(remaining);
        let offset_chars = (next_rand(&mut rng) % 25) as usize;
        let start = offset_chars * 3;
        let end = start + chars * 3;
        out.push_str(&pool[start..end]);
        remaining -= chars;
        step += 1;
    }
    if out.is_empty() {
        "完成。".to_string()
    } else {
        out
    }
}

const CODE_BLOCKS: [&str; 18] = [
    "```rust\n// Check frame budget before rebuilding history rows.\npub fn render_window(lines: &[&str], cap: usize) -> usize {\n    let mut total = 0usize;\n    for (idx, line) in lines.iter().enumerate() {\n        if total >= cap {\n            return idx;\n        }\n        total += line.len() + 1;\n    }\n    lines.len()\n}\n```",
    "```python\n# Aggregate latency buckets from sampled frames.\ndef summarize(samples: list[int], limit: int = 1000) -> dict[str, float]:\n    ordered = sorted(x for x in samples if x >= 0)\n    if not ordered:\n        return {\"p50\": 0.0, \"p99\": 0.0}\n    n = len(ordered)\n    return {\n        \"p50\": ordered[n // 2] / limit,\n        \"p99\": ordered[min(n - 1, int(n * 0.99))] / limit,\n    }\n```",
    "```javascript\n// Keep scroll offsets clamped to the active viewport.\nexport function clampOffset(next, total, view) {\n  const max = Math.max(0, total - view);\n  if (!Number.isFinite(next)) return max;\n  return Math.min(max, Math.max(0, Math.trunc(next)));\n}\n```",
    "```typescript\n// Typed percentile summary for frame timing windows.\nexport interface Stats {\n  p50: number;\n  p95: number;\n  p99: number;\n}\nexport function pick(sorted: readonly number[], q: number): number {\n  if (sorted.length === 0) return 0;\n  const idx = Math.min(sorted.length - 1, Math.floor(sorted.length * q));\n  return sorted[idx] ?? 0;\n}\n```",
    "```cpp\n// Lightweight ring buffer for recent frame timings.\n#include <cstdint>\n#include <vector>\nclass Ring {\npublic:\n    explicit Ring(std::size_t cap) : buf_(cap, 0) {}\n    void push(std::uint64_t v) { buf_[idx_++ % buf_.size()] = v; }\nprivate:\n    std::vector<std::uint64_t> buf_;\n    std::size_t idx_ = 0;\n};\n```",
    "```go\n// Merge engine hits while preserving first-seen URLs.\npackage search\n\nfunc Dedupe(urls []string) []string {\n\tseen := make(map[string]struct{}, len(urls))\n\tout := make([]string, 0, len(urls))\n\tfor _, u := range urls {\n\t\tif _, ok := seen[u]; !ok {\n\t\t\tseen[u] = struct{}{}\n\t\t\tout = append(out, u)\n\t\t}\n\t}\n\treturn out\n}\n```",
    "```sh\n# Inspect binary size and strip debug sections.\nset -eu\nBIN=\"target/dist/mypi\"\nif [ -f \"$BIN\" ]; then\n    ls -lh \"$BIN\" | awk '{print $5, $9}'\n    wc -c < \"$BIN\"\nfi\n```",
    "```powershell\n# Filter active bench workers by CPU threshold.\n$limit = 10.0\nGet-Process | Where-Object { $_.CPU -gt $limit } |\n    Select-Object -First 5 Name, Id, CPU\n```",
    "```lua\n-- Clamp an index into a 1-based Lua table.\nlocal function clamp(i, len)\n    if i < 1 then return 1 end\n    if i > len then return len end\n    return i\nend\n```",
    "```sql\n-- Count live turns per session ordered by latest activity.\nSELECT session_id, COUNT(*) AS turns, MAX(created_at) AS last_at\nFROM turns\nWHERE deleted = 0\nGROUP BY session_id\nORDER BY last_at DESC\nLIMIT 20;\n```",
    "```r\n# Compute summary quantiles for numeric frame durations.\nsummarize_ms <- function(x) {\n  clean <- x[!is.na(x) & x >= 0]\n  quantile(clean, probs = c(0.5, 0.95, 0.99))\n}\n```",
    "```html\n<!-- Minimal card header rendered by native WebUI -->\n<article class=\"card\" data-kind=\"tool\">\n  <header class=\"card-head\"><span>grep</span></header>\n  <pre class=\"card-body\"><code>ready</code></pre>\n</article>\n```",
    "```css\n/* Responsive reading column token overrides */\n.stream-body {\n  max-width: min(72ch, 100%);\n  line-height: 1.65;\n  color: var(--fg, #e6edf3);\n}\n```",
    "```json\n{\n  \"match\": \"^docs\\\\.example\\\\.com/\",\n  \"keep\": [\n    { \"selector\": \"article.main\", \"drop\": [\".toc\"], \"plaintify\": false }\n  ]\n}\n```",
    "```toml\n[profile.dist]\ninherits = \"release\"\nlto = \"fat\"\ncodegen-units = 1\nstrip = true\n```",
    "```yaml\nconfig:\n  server:\n    pruneOnRewind: false\n  ui:\n    tui:\n      theme:\n        syntax: tokyo-night\n```",
    "```xml\n<suite name=\"bench\">\n  <case id=\"scroll\" frames=\"600\" cols=\"120\" rows=\"40\" />\n  <case id=\"reflow\" enabled=\"true\" />\n</suite>\n```",
    "```typst\n// Sample report block for latency distribution.\n#set text(size: 10pt)\n= Frame Timing\nMedian latency stays under *0.5 ms* across `120x40` viewports.\n```",
];

// Markdown fragments mixing headings, emphasis, inline code, links, quotes, lists, and tables.
const MD_BLOCKS: [&str; 6] = [
    "## 渲染路径检查\n\n当前 **viewport** 内的 `HistoryZone` 采用 *lazy* 产品层缓存，避免反复重排 [BENCHMARK.md](https://example.com/bench)。",
    "> 注意：当单轮输出包含 **多语言代码块** 与宽字符表格时，应同时观察 `RSS` 与 `p99` 帧耗时。",
    "- **布局阶段**：按 `cols=120` 估算 CJK 双宽折行\n- *高亮阶段*：调用内置零依赖扫描器，跳过 `syntect` 状态机\n- 输出阶段：统计 `ANSI` 字节差量并冲刷到终端缓冲",
    "1. 读取 `fixture_0.txt` 中的锚点行号\n2. 通过 `splice` 执行局部替换并保留换行符\n3. 触发 `Ctrl+O` / `Ctrl+T` 检查折行与重排",
    "| 模块 | 语言 | 关键指标 | 备注 |\n| --- | --- | --- | --- |\n| `history` | Rust | `O(1)` 滚动 | 视口淘汰 |\n| `highlight` | 混合 | 零依赖 | 6 语言 |\n| `bridge` | HTTP/WS | 单端口 | 零框架 |",
    "### 结论与下一步\n\n若 `p95` 与 `p99` 仍保持稳定，可继续扩大 `TARGET` 规模并核对 `malloc_trim(0)` 回收效果。",
];
