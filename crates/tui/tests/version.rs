//! 켜져 있던 TUI가 새로 설치된 exe의 버전을 물어보는 방식을 실제 바이너리로 확인한다.
use std::process::Command;

#[test]
fn prints_version_and_exits() {
    for args in [&["--version"][..], &["--version", "--dump"]] {
        let out = Command::new(env!("CARGO_BIN_EXE_agentree"))
            .args(args)
            .output()
            .unwrap();
        assert!(out.status.success());
        assert_eq!(
            String::from_utf8(out.stdout).unwrap(),
            concat!("agentree ", env!("CARGO_PKG_VERSION"), "\n")
        );
    }
}
