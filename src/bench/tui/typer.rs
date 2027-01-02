// Deterministic high-pressure chaotic editor input generator for live-stream typing and burst benchmarks.

use crate::ui::tui::action::{Action, Key, KeyCode, Mods};

const PLAIN: Mods = Mods {
    ctrl: false,
    alt: false,
    shift: false,
};
const CTRL: Mods = Mods {
    ctrl: true,
    alt: false,
    shift: false,
};
const ALT: Mods = Mods {
    ctrl: false,
    alt: true,
    shift: false,
};
const SHIFT: Mods = Mods {
    ctrl: false,
    alt: false,
    shift: true,
};
const CTRL_SHIFT: Mods = Mods {
    ctrl: true,
    alt: false,
    shift: true,
};

const CJK_CHARS: [char; 16] = [
    '测', '试', '折', '行', '补', '全', '撤', '销', '删', '除', '缓', '冲', '重', '排', '光', '标',
];
const DIRTY_CHARS: [char; 16] = [
    'a', 'Z', '0', '_', '/', '.', '\t', ' ', '🧪', '🔥', '中', '文', '，', '。', 'é', ']',
];
const PATH_TRIGGERS: [&str; 4] = [" src/", " ./src/bench/", " fixture_", " src/ui/tui/"];

// Below paste::MAX_LINES (10) and paste::MAX_CHARS (1000) so repeated pastes inflate Editor's live buffer to 500+ lines.
const INFLATE_STEPS: u32 = 60;
const EDIT_STEPS: u32 = 80;
const COLLAPSE_STEPS: u32 = 24;
const CYCLE_LEN: u32 = INFLATE_STEPS + EDIT_STEPS + COLLAPSE_STEPS + 1;

// Generates non-submitting boundary editor stress: 500+ line live drafts, 520-line folded pastes, dirty Unicode, completion, undo/redo, and full clears.
pub(super) struct Typer {
    rng: u64,
    step: u32,
    sub_chunks: [String; 4],
    giant_paste: String,
}

impl Typer {
    pub(super) fn new(seed: u64) -> Self {
        Self {
            rng: seed.wrapping_add(0xD1B5_4A32_D192_ED03),
            step: 0,
            sub_chunks: build_sub_threshold_chunks(),
            giant_paste: build_giant_paste(),
        }
    }

    fn next_u64(&mut self) -> u64 {
        let mut x = self.rng;
        if x == 0 {
            x = 0x9E37_79B9_7F4A_7C15;
        }
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.rng = x;
        x
    }

    // Never emit `/` at start of buffer, plain Enter, or Esc so typing never submits or leaves MainZone.
    pub(super) fn next_action(&mut self) -> Action {
        let phase = self.step % CYCLE_LEN;
        self.step = self.step.wrapping_add(1);

        if phase < INFLATE_STEPS {
            // Occasionally jump to doc start before pasting to stress middle/front insertions on a large buffer.
            if phase > 0 && phase % 15 == 0 {
                return key(KeyCode::Home, CTRL);
            }
            let idx = (self.next_u64() as usize) % self.sub_chunks.len();
            return Action::Paste(self.sub_chunks[idx].clone());
        }

        if phase < INFLATE_STEPS + EDIT_STEPS {
            return self.dirty_edit_action();
        }

        if phase < INFLATE_STEPS + EDIT_STEPS + COLLAPSE_STEPS {
            let sub = phase - (INFLATE_STEPS + EDIT_STEPS);
            if sub % 3 == 0 {
                return Action::Paste(self.giant_paste.clone());
            }
            return self.marker_thrash_action();
        }

        // Full clear (`Ctrl+C` -> Intent::ClearInput) of the 500+ line buffer and stacked folded pastes.
        key(KeyCode::Char('c'), CTRL)
    }

    fn dirty_edit_action(&mut self) -> Action {
        match self.next_u64() % 32 {
            0..=4 => {
                let ch = CJK_CHARS[(self.next_u64() as usize) % CJK_CHARS.len()];
                key(KeyCode::Char(ch), PLAIN)
            }
            5..=8 => {
                let ch = DIRTY_CHARS[(self.next_u64() as usize) % DIRTY_CHARS.len()];
                key(KeyCode::Char(ch), PLAIN)
            }
            9..=10 => {
                let trigger = PATH_TRIGGERS[(self.next_u64() as usize) % PATH_TRIGGERS.len()];
                Action::Paste(trigger.to_string())
            }
            11 => key(KeyCode::Tab, PLAIN),
            12 => key(KeyCode::Enter, SHIFT),
            13 => key(KeyCode::Char('j'), CTRL),
            14 => key(KeyCode::Left, PLAIN),
            15 => key(KeyCode::Right, PLAIN),
            16..=17 => key(KeyCode::Up, PLAIN),
            18..=19 => key(KeyCode::Down, PLAIN),
            20 => key(KeyCode::Left, CTRL),
            21 => key(KeyCode::Right, CTRL),
            22 => key(KeyCode::Home, PLAIN),
            23 => key(KeyCode::End, PLAIN),
            24 => key(KeyCode::Home, CTRL),
            25 => key(KeyCode::End, CTRL),
            26 => key(KeyCode::Backspace, PLAIN),
            27 => key(KeyCode::Delete, PLAIN),
            28..=29 => match self.next_u64() % 4 {
                0 => key(KeyCode::Char('w'), CTRL),
                1 => key(KeyCode::Char('d'), ALT),
                2 => key(KeyCode::Char('u'), CTRL),
                _ => key(KeyCode::Char('k'), CTRL),
            },
            30 => key(KeyCode::Char('z'), CTRL),
            _ => key(KeyCode::Char('z'), CTRL_SHIFT),
        }
    }

    fn marker_thrash_action(&mut self) -> Action {
        match self.next_u64() % 12 {
            0..=1 => key(KeyCode::Left, PLAIN),
            2..=3 => key(KeyCode::Right, PLAIN),
            4 => key(KeyCode::Backspace, PLAIN),
            5 => key(KeyCode::Delete, PLAIN),
            6 => key(KeyCode::Char('w'), CTRL),
            7 => key(KeyCode::Char('u'), CTRL),
            8 => key(KeyCode::Char('k'), CTRL),
            9 => key(KeyCode::Home, CTRL),
            10 => key(KeyCode::Char('z'), CTRL),
            _ => key(KeyCode::Char('z'), CTRL_SHIFT),
        }
    }
}

fn build_sub_threshold_chunks() -> [String; 4] {
    // Each chunk stays strictly under 10 lines and 1000 chars so Editor keeps it unfolded in `chars`.
    let long_unbroken = "x".repeat(260);
    let c0 = "测试中文折行与超宽字符混排 src/ui/tui/mod.rs alpha_beta_gamma\n\
              第二行带制表符\tcolumn_one\tcolumn_two\t检查光标垂直移动\n\
              third_line_with_path fixture_mod.rs and ./src/bench/tui/run.rs\n\
              第四行继续堆叠多字节文本：编辑器缓冲区与撤销快照边界压力测试\n\
              fifth line trailing spaces    tabs\t\tand punctuation !@#$%^&*()\n\
              第六行混杂全角符号（括号）、顿号、书名号《压测》与数字 1234567890\n\
              seventh_line_ident_chain_alpha_beta_gamma_delta_epsilon_zeta_eta\n\
              第八行收尾并留一个换行准备继续叠加\n"
        .to_string();
    let c1 = format!(
        "long_stack_{long_unbroken}\n\
         \t\tindented_frame_01 at src/server/agent/tools/fs/lang/grep.rs:142\n\
         \t\tindented_frame_02 at src/ui/tui/zone/main/input/editor/buf.rs:88\n\
         \t\tindented_frame_03 中文日志混合 ASCII_TOKEN_9876543210\n\
         \n\
         \t\tindented_frame_04 after blank line with path src/ipc/stream.rs\n\
         mid_line_中文_english_0123456789_wrap_boundary_check\n\
         tail_frame_end\n"
    );
    let c2 = "emoji_zwj 👨‍👩‍👧‍👦 🧪 🔥 combining e\u{0301} a\u{0308} n\u{0303} 宽字符折行\n\
              \n\
              \n\
              decoy_marker [paste #99 +10 lines] not_a_real_entry_in_store\n\
              中文标点——省略号……引号“测试”以及路径补全 src/ui/tui/\n\
              mixed_tabs\t🧪\t测试\t👨‍👩‍👧‍👦\tcombining_e\u{0301}_end\n\
              another_blank_below\n\
              \n"
    .to_string();
    let c3 = "anchor_text 防止首字符变成斜杠命令 fixture_alpha.rs\n\
              line_2_very_dense_tokens_a/b/c/d/e/f/g/h/i/j/k/l/m/n/o/p/q/r/s/t\n\
              line_3_中文折行边界_一二三四五六七八九十百千万亿兆京垓\n\
              line_4_decoy [paste #1234 567 chars] plus real words\n\
              line_5_tabs\t\t\tspaced   out   words   for   word_left_right\n\
              line_6_emoji 🚀✨⚡🎯🧩🛠️📦🔍 连续宽字符\n\
              line_7_path ./src/bench/tui/typer.rs\n\
              line_8_end_of_chunk\n"
        .to_string();
    [c0, c1, c2, c3]
}

fn build_giant_paste() -> String {
    // 520 lines (~28 KiB) to trigger PasteStore folding and heavy atomic marker scanning.
    let mut out = String::with_capacity(30 * 1024);
    for i in 0..520 {
        match i % 4 {
            0 => out.push_str(&format!(
                "line_{i:04}: 中文大粘贴测试载荷 src/ui/tui/mod.rs token_{i}\n"
            )),
            1 => out.push_str(&format!(
                "line_{i:04}: \tstack_frame_abcdefghijklmnopqrstuvwxyz_0123456789_{i}\n"
            )),
            2 => out.push_str(&format!(
                "line_{i:04}: emoji 👨‍👩‍👧‍👦 🧪 combining e\u{0301} decoy [paste #{i} +12 lines]\n"
            )),
            _ => out.push_str(&format!(
                "line_{i:04}: dense_payload_xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx_{i}\n"
            )),
        }
    }
    out
}

fn key(code: KeyCode, mods: Mods) -> Action {
    Action::Key(Key { code, mods })
}
