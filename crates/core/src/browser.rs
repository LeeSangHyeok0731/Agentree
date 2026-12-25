//! 주소를 기본 브라우저로 열기.

use std::process::{Command, Stdio};

/// 기본 브라우저로 연다. 셸을 거치지 않으므로 주소가 명령으로 해석되지 않는다.
pub fn open(url: &str) -> std::io::Result<()> {
    let mut command = if cfg!(windows) {
        let mut c = Command::new("rundll32.exe");
        c.arg("url.dll,FileProtocolHandler");
        c
    } else if cfg!(target_os = "macos") {
        Command::new("open")
    } else {
        Command::new("xdg-open")
    };
    // 브라우저가 내는 말이 TUI 화면을 어지럽히지 않게 버린다
    let mut child = command
        .arg(url)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    // 브라우저가 닫힐 때까지 끝나지 않을 수도 있어 따로 기다린다
    std::thread::spawn(move || child.wait());
    Ok(())
}
