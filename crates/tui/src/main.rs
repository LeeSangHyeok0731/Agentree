mod app;
mod dump;
mod run;
mod search;
mod topdown;
mod ui;
mod update;

use std::io::Write;
use std::path::PathBuf;
use std::process::ExitCode;

use chrono::Utc;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--version") {
        println!("{}", update::version_line());
        return ExitCode::SUCCESS;
    }
    let events = args.iter().any(|a| a == "--events");
    let dump = args.iter().any(|a| a == "--dump");
    // 기본은 실행 중인 것만, --all이면 전체 보기로 시작
    let all = args.iter().any(|a| a == "--all");
    // 입력 대기 알림을 켠 채로 시작
    let notify = args.iter().any(|a| a == "--notify");
    // 이 폴더 대신 켜져 있는 모든 폴더
    let projects = args.iter().any(|a| a == "--projects");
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

    let (watcher, snapshot, rx) = match run::start(projects, &path) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::from(1);
        }
    };

    if !dump && !events {
        // Linux에서는 실행 중에 파일 이름이 바뀌면 current_exe()도 바뀐 이름(.old)을 주므로 미리 읽어 둔다
        let exe = std::env::current_exe();
        let updater = exe.as_ref().ok().cloned().and_then(update::Updater::start);
        let mut app = app::App::new(path.display().to_string(), snapshot, !all);
        app.notify = notify;
        app.all_projects = projects;
        let result = run::run(&mut app, (watcher, rx), updater.as_ref());
        if let Err(e) = result {
            eprintln!("화면을 그리는 중 오류가 났습니다: {e}");
            return ExitCode::from(1);
        }
        if app.restart {
            return restart(exe, &args);
        }
        return ExitCode::SUCCESS;
    }

    // 출력 파이프가 닫히면(`| head` 등) 패닉 대신 조용히 정상 종료한다
    let mut stdout = std::io::stdout().lock();
    let text = if projects && snapshot.sessions.is_empty() {
        format!("{}\n", dump::ALL_EMPTY_MESSAGE)
    } else {
        dump::render_dump(&snapshot, Utc::now())
    };
    if write!(stdout, "{text}").is_err() {
        return ExitCode::SUCCESS;
    }
    if events {
        // 실시간 이벤트를 JSON 한 줄씩 출력한다 (Ctrl+C로 종료)
        for ev in rx {
            match dump::event_line(&ev) {
                Ok(line) => {
                    if writeln!(stdout, "{line}")
                        .and_then(|()| stdout.flush())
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

/// 새 exe로 같은 인자를 주고 다시 실행한다.
fn restart(exe: std::io::Result<PathBuf>, args: &[String]) -> ExitCode {
    let exe = match exe {
        Ok(p) => p,
        Err(e) => {
            eprintln!("업데이트했습니다. agentree를 다시 실행하세요. ({e})");
            return ExitCode::SUCCESS;
        }
    };
    let mut cmd = std::process::Command::new(exe);
    cmd.args(args);
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        let e = cmd.exec();
        eprintln!("업데이트했습니다. agentree를 다시 실행하세요. ({e})");
        ExitCode::SUCCESS
    }
    #[cfg(not(unix))]
    match cmd.status() {
        Ok(s) => ExitCode::from(s.code().unwrap_or(1).clamp(0, 255) as u8),
        Err(e) => {
            eprintln!("업데이트했습니다. agentree를 다시 실행하세요. ({e})");
            ExitCode::SUCCESS
        }
    }
}
