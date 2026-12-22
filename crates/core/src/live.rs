//! 실행 중인 Claude Code 프로세스 찾기.
//!
//! Claude Code는 실행 중에 `~/.claude/sessions/<pid>.json`을 두고, 거기에 pid·세션 id·
//! 프로세스 생성 시각(`procStart`)을 적는다. 정상 종료하면 파일이 지워지지만 비정상
//! 종료하면 남으므로, 프로세스가 실제로 살아 있는지 함께 확인한다.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use serde::Deserialize;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Record {
    pid: u32,
    session_id: String,
    #[serde(default)]
    proc_start: Option<serde_json::Value>,
}

/// `~/.claude/sessions`
pub fn default_sessions_dir() -> Option<PathBuf> {
    dirs::home_dir().map(|h| h.join(".claude").join("sessions"))
}

/// 살아 있는 Claude Code 프로세스의 세션 id 모음.
/// 폴더가 없으면(이 기능이 없는 예전 Claude Code) 알 수 없으므로 `None`.
pub fn live_sessions() -> Option<HashSet<String>> {
    read_live(&default_sessions_dir()?, process_alive)
}

/// `dir`의 `*.json`을 읽어, `alive(pid, 생성 시각)`이 참인 세션 id를 모은다.
/// 읽거나 해석할 수 없는 파일은 건너뛴다.
pub fn read_live(dir: &Path, alive: impl Fn(u32, Option<u64>) -> bool) -> Option<HashSet<String>> {
    let entries = std::fs::read_dir(dir).ok()?;
    let mut out = HashSet::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        let Ok(rec) = serde_json::from_str::<Record>(&text) else {
            continue;
        };
        if rec.session_id.is_empty() {
            continue;
        }
        if alive(rec.pid, rec.proc_start.as_ref().and_then(as_u64)) {
            out.insert(rec.session_id);
        }
    }
    Some(out)
}

/// `procStart`는 큰 수라서 문자열로 적힌다. 숫자로 와도 받는다.
fn as_u64(v: &serde_json::Value) -> Option<u64> {
    match v {
        serde_json::Value::String(s) => s.parse().ok(),
        v => v.as_u64(),
    }
}

/// pid 프로세스가 살아 있는지. 생성 시각(Windows FILETIME)이 주어지면 그것도 맞아야 한다.
#[cfg(windows)]
pub fn process_alive(pid: u32, proc_start: Option<u64>) -> bool {
    use windows_sys::Win32::Foundation::{CloseHandle, FILETIME, STILL_ACTIVE};
    use windows_sys::Win32::System::Threading::{
        GetExitCodeProcess, GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
    };
    // SAFETY: 핸들은 null 검사 후에만 쓰고 반드시 닫는다. 출력 인자는 지역 변수를 가리킨다.
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h.is_null() {
            return false;
        }
        let mut code = 0u32;
        let running = GetExitCodeProcess(h, &raw mut code) != 0 && code == STILL_ACTIVE as u32;
        let zero = || FILETIME {
            dwLowDateTime: 0,
            dwHighDateTime: 0,
        };
        let (mut created, mut exited, mut kernel, mut user) = (zero(), zero(), zero(), zero());
        let times = GetProcessTimes(
            h,
            &raw mut created,
            &raw mut exited,
            &raw mut kernel,
            &raw mut user,
        ) != 0;
        CloseHandle(h);
        if !running {
            return false;
        }
        match proc_start {
            Some(want) if times => {
                let got =
                    (u64::from(created.dwHighDateTime) << 32) | u64::from(created.dwLowDateTime);
                got == want
            }
            _ => true,
        }
    }
}

/// pid 프로세스가 살아 있는지. unix의 procStart 형식은 확인하지 않는다.
#[cfg(unix)]
pub fn process_alive(pid: u32, _proc_start: Option<u64>) -> bool {
    let Ok(pid) = libc::pid_t::try_from(pid) else {
        return false;
    };
    // SAFETY: 신호 0은 아무것도 보내지 않고 존재 여부만 확인한다.
    let r = unsafe { libc::kill(pid, 0) };
    r == 0 || std::io::Error::last_os_error().raw_os_error() == Some(libc::EPERM)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(dir: &Path, name: &str, body: &str) {
        std::fs::write(dir.join(name), body).unwrap();
    }

    #[test]
    fn missing_dir_is_unknown() {
        let tmp = tempfile::tempdir().unwrap();
        assert_eq!(read_live(&tmp.path().join("nope"), |_, _| true), None);
    }

    #[test]
    fn keeps_only_alive_and_skips_bad_files() {
        let tmp = tempfile::tempdir().unwrap();
        let d = tmp.path();
        write(
            d,
            "1.json",
            r#"{"pid":1,"sessionId":"s-alive","procStart":"123"}"#,
        );
        write(
            d,
            "2.json",
            r#"{"pid":2,"sessionId":"s-dead","procStart":"456"}"#,
        );
        write(d, "3.json", "{ broken");
        write(d, "4.json", r#"{"pid":4,"sessionId":""}"#);
        write(d, "1.abc.key", "not json");
        let live = read_live(d, |pid, start| {
            if pid == 1 {
                assert_eq!(start, Some(123));
            }
            pid == 1 || pid == 4
        })
        .unwrap();
        assert_eq!(live, HashSet::from(["s-alive".to_owned()]));
    }

    #[test]
    fn this_process_is_alive() {
        assert!(process_alive(std::process::id(), None));
    }

    #[cfg(windows)]
    #[test]
    fn wrong_start_time_means_reused_pid() {
        assert!(!process_alive(std::process::id(), Some(1)));
    }

    #[test]
    fn exited_process_is_dead() {
        let mut child = std::process::Command::new(if cfg!(windows) { "cmd" } else { "true" })
            .args(if cfg!(windows) {
                &["/C", "exit"][..]
            } else {
                &[][..]
            })
            .spawn()
            .unwrap();
        let pid = child.id();
        child.wait().unwrap();
        assert!(!process_alive(pid, None));
    }
}
