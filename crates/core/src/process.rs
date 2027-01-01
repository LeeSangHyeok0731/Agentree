//! 다른 프로그램을 실행해 답 받기.

use std::io::Read;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// 명령이 끝날 때까지 기다려 표준 출력을 돌려준다. `timeout`을 넘기면 끝내고 None.
/// 실패로 끝나도 출력은 돌려주므로, 종료 코드가 필요한 곳에서는 쓰지 않는다.
pub fn output_within(command: &mut Command, timeout: Duration) -> Option<String> {
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // CREATE_NO_WINDOW: 데스크톱 앱에서 콘솔 창이 깜빡이지 않게 한다
        command.creation_flags(0x0800_0000);
    }
    let mut child = command.spawn().ok()?;
    let mut stdout = child.stdout.take()?;
    // 파이프가 가득 차 멈추지 않도록 기다리는 동안 따로 읽는다
    let reader = std::thread::spawn(move || {
        let mut out = String::new();
        stdout.read_to_string(&mut out).map(|_| out)
    });
    let deadline = Instant::now() + timeout;
    while !matches!(child.try_wait(), Ok(Some(_))) {
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            return None;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    reader.join().ok()?.ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shell(script: &str) -> Command {
        let (program, flag) = if cfg!(windows) {
            ("cmd", "/C")
        } else {
            ("sh", "-c")
        };
        let mut c = Command::new(program);
        c.args([flag, script]);
        c
    }

    #[test]
    fn returns_the_output_even_if_the_command_fails() {
        let out = output_within(&mut shell("echo hi&& exit 3"), Duration::from_secs(10));
        assert_eq!(out.as_deref().map(str::trim), Some("hi"));
        let missing = &mut Command::new("agentree-no-such-program");
        assert_eq!(output_within(missing, Duration::from_secs(10)), None);
    }

    #[test]
    fn gives_up_after_the_timeout() {
        let mut slow = if cfg!(windows) {
            let mut c = Command::new("ping");
            c.args(["-n", "30", "127.0.0.1"]);
            c
        } else {
            let mut c = Command::new("sleep");
            c.arg("30");
            c
        };
        let start = Instant::now();
        assert_eq!(output_within(&mut slow, Duration::from_millis(100)), None);
        assert!(start.elapsed() < Duration::from_secs(10));
    }
}
