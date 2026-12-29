// Leaf-module unit tests for ANSI stripping and git porcelain parsing.

use mypi::ansi::strip_ansi;
use mypi::git::count_porcelain;

#[test]
fn strips_csi_and_keeps_the_text() {
    let raw = "\u{1b}[0m\u{1b}[01;34mdir\u{1b}[0m";
    assert_eq!(strip_ansi(raw), "dir");
    let raw = "\u{1b}[01;31m\u{1b}[Khello\u{1b}[m\u{1b}[K";
    assert_eq!(strip_ansi(raw), "hello");
}

#[test]
fn strips_osc_and_two_byte_escapes() {
    assert_eq!(strip_ansi("\u{1b}]0;title\u{7}after"), "after");
    assert_eq!(strip_ansi("\u{1b}]8;;http://x\u{1b}\\link"), "link");
    assert_eq!(strip_ansi("a\u{1b}(Bb"), "ab");
}

#[test]
fn plain_text_is_untouched() {
    assert_eq!(strip_ansi("普通文本 ok"), "普通文本 ok");
    assert_eq!(strip_ansi("x\u{1b}"), "x");
}

#[test]
fn counts_untracked_and_modified() {
    let (staged, unstaged) = count_porcelain("?? a.txt\n?? b.txt\n M c.rs\nM  d.rs\n");
    assert_eq!(unstaged, 3);
    assert_eq!(staged, 1);
}

#[test]
fn modified_and_staged_counts_both() {
    let (staged, unstaged) = count_porcelain("MM e.rs\n");
    assert_eq!(staged, 1);
    assert_eq!(unstaged, 1);
}

#[test]
fn clean_tree_is_zero() {
    let (staged, unstaged) = count_porcelain("");
    assert_eq!((staged, unstaged), (0, 0));
}

#[test]
fn added_and_deleted_are_staged() {
    let (staged, unstaged) = count_porcelain("A  new.rs\n D gone.rs\nD  del.rs\n");
    assert_eq!(staged, 2);
    assert_eq!(unstaged, 1);
}
