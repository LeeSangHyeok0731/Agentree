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

/// 플러그인은 화면을 띄우기 전에 이 답으로 `--embed`를 쓸 수 있는지 확인한다.
#[test]
fn tells_the_embed_protocol_with_the_version() {
    let out = Command::new(env!("CARGO_BIN_EXE_agentree"))
        .args(["--embed", "--version"])
        .output()
        .unwrap();
    assert!(out.status.success());
    assert_eq!(
        String::from_utf8(out.stdout).unwrap(),
        concat!("agentree ", env!("CARGO_PKG_VERSION"), " embed 1\n")
    );
}
