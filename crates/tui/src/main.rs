#[allow(dead_code)] // Task 3에서 연결
mod app;
mod dump;
#[allow(dead_code)] // Task 3에서 연결
mod ui;

use std::io::Write;
use std::path::PathBuf;
use std::process::ExitCode;

use chrono::Utc;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let events = args.iter().any(|a| a == "--events");
    let dump = args.iter().any(|a| a == "--dump");
    let path = match args.iter().find(|a| !a.starts_with("--")) {
        Some(p) => PathBuf::from(p),
        None => match std::env::current_dir() {
            Ok(p) => p,
            Err(e) => {
                eprintln!("현재 폴더를 알 수 없습니다: {e}");
                return ExitCode::from(1);
            }
        },
    };

    let (watcher, snapshot, rx) = match agentree_core::start(&path) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::from(1);
        }
    };

    // 출력 파이프가 닫히면(`| head` 등) 패닉 대신 조용히 정상 종료한다
    let mut stdout = std::io::stdout().lock();
    if write!(stdout, "{}", dump::render_dump(&snapshot, Utc::now())).is_err() {
        return ExitCode::SUCCESS;
    }
    if events {
        // 실시간 이벤트를 JSON 한 줄씩 출력한다 (Ctrl+C로 종료)
        for ev in rx {
            match serde_json::to_string(&ev) {
                Ok(line) => {
                    if writeln!(stdout, "{line}")
                        .and_then(|_| stdout.flush())
                        .is_err()
                    {
                        break;
                    }
                }
                Err(e) => eprintln!("이벤트 직렬화 실패: {e}"),
            }
        }
    } else if !dump {
        eprintln!("(TUI 화면은 다음 단계에서 구현됩니다. 지금은 --dump 결과를 보여줍니다.)");
    }
    drop(watcher);
    ExitCode::SUCCESS
}
