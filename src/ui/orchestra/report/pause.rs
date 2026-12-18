// The pause banner: name each branch that failed to finish and the exact `--resume` to continue it.

use std::io::Write;
use std::path::Path;

use super::super::flow::{PauseDetail, PauseReport};

pub(crate) fn print_resume_report(spec_path: &Path, out_dir: &Path, paused: &[PauseReport]) {
    let mut err = std::io::stderr().lock();
    let _ = writeln!(
        err,
        "\n==================== 实验已暂停 ===================="
    );
    for item in paused {
        let _ = writeln!(
            err,
            "分支 `{}` 第 {} 回合，调用 `{}` 失败：",
            item.branch_id, item.round, item.call
        );
        match &item.detail {
            PauseDetail::InferenceExhausted(roles) => {
                for r in roles {
                    let _ = writeln!(
                        err,
                        "  角色 `{}` 在 {} 次尝试后仍失败：",
                        r.role,
                        r.attempts.len()
                    );
                    for (i, msg) in r.attempts.iter().enumerate() {
                        let _ = writeln!(err, "    [尝试 {}] {msg}", i + 1);
                    }
                }
            }
            PauseDetail::JudgeError(msg) => {
                let _ = writeln!(err, "  judge 错误：{msg}");
            }
        }
    }
    let _ = writeln!(err, "\n已完成的历史上下文、回复与 judge 状态已保存至断点。");
    let _ = writeln!(err, "修好问题后，执行以下命令从断点原样续跑：");
    let _ = writeln!(
        err,
        "  mypi conduct {} --resume {}",
        spec_path.display(),
        out_dir.display()
    );
    let _ = writeln!(err, "====================================================");
}
