mod app;
mod dump;
mod run;
mod ui;

use std::io::Write;
use std::path::PathBuf;
use std::process::ExitCode;

use chrono::Utc;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let events = args.iter().any(|a| a == "--events");
    let dump = args.iter().any(|a| a == "--dump");
    // 기본은 실행 중인 것만, --all이면 전체 보기로 시작
    let all = args.iter().any(|a| a == "--all");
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

    if !dump && !events {
        let mut app = app::App::new(path.display().to_string(), snapshot, !all);
        let result = run::run(&mut app, &rx);
        drop(watcher);
        return match result {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("화면을 그리는 중 오류가 났습니다: {e}");
                ExitCode::from(1)
            }
        };
    }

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
    }
    drop(watcher);
    ExitCode::SUCCESS
}
