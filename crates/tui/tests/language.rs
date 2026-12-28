//! `--lang`을 실제 실행 파일로 확인한다. `--lang`을 주면 저장한 선택을 읽지 않으므로
//! 이 컴퓨터의 설정과 상관없이 같은 결과가 나온다.
use std::io;
use std::process::{Command, Output};

use agentree_core::i18n::{Lang, text_in};

/// 빈 임시 폴더에서 실행한다.
fn run(args: &[&str]) -> io::Result<Output> {
    let dir = tempfile::tempdir()?;
    Command::new(env!("CARGO_BIN_EXE_agentree"))
        .args(args)
        .arg("--dump")
        .arg(dir.path())
        .output()
}

#[test]
fn lang_chooses_the_language_of_the_output() {
    for lang in Lang::ALL {
        let out = run(&["--lang", lang.code()]).unwrap();
        // Claude Code를 쓴 적 없는 컴퓨터(CI)에서는 기록 폴더가 없다는 오류가 나온다
        let (shown, key) = if out.status.success() {
            (out.stdout, "empty.folder")
        } else {
            (out.stderr, "error.no_projects_root")
        };
        let want = text_in(lang, key).split('{').next().unwrap();
        let shown = String::from_utf8(shown).unwrap();
        assert!(!want.is_empty() && shown.starts_with(want), "{shown}");
    }
}

#[test]
fn unknown_or_missing_language_lists_the_codes() {
    let last = Command::new(env!("CARGO_BIN_EXE_agentree"))
        .args(["--dump", "--lang"])
        .output();
    // 다음 인자가 다른 옵션이면 언어가 빠진 것이다
    for result in [
        run(&["--lang", "xx"]),
        run(&["--lang=xx"]),
        run(&["--lang"]),
        last,
    ] {
        let out = result.unwrap();
        assert_eq!(out.status.code(), Some(1));
        assert!(out.stdout.is_empty());
        let error = String::from_utf8(out.stderr).unwrap();
        assert!(error.contains("ko, en, ja, zh-CN, es, fr, de"), "{error}");
    }
}
