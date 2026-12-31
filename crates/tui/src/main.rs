mod app;
mod dump;
mod embed;
mod keyboard;
mod rows;
mod run;
mod search;
mod topdown;
mod ui;
mod update;

use std::io::Write;
use std::path::PathBuf;
use std::process::ExitCode;

use agentree_core::i18n::{self, Lang};
use chrono::Utc;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let embed = args.iter().any(|a| a == "--embed");
    let rows = args.iter().any(|a| a == "--rows");
    if args.iter().any(|a| a == "--version") {
        // `--embed`나 `--rows`를 모르는 이전 버전도 이렇게 물으면 터미널을 건드리지 않고 버전만 답한다
        if embed {
            println!("{} embed {}", update::version_line(), embed::PROTOCOL);
        } else if rows {
            println!("{} rows {}", update::version_line(), rows::PROTOCOL);
        } else {
            println!("{}", update::version_line());
        }
        return ExitCode::SUCCESS;
    }
    // 다시 시작할 때 원래 인자를 넘기므로 args는 두고 나머지만 해석한다
    let Some((lang, options)) = take_lang(args.clone()) else {
        i18n::set_current(i18n::system());
        let codes = Lang::ALL.map(Lang::code).join(", ");
        eprintln!("{}", i18n::fill("error.lang", &[("codes", &codes)]));
        return ExitCode::from(1);
    };
    i18n::set_current(lang.unwrap_or_else(i18n::detect));
    let events = options.iter().any(|a| a == "--events");
    let dump = options.iter().any(|a| a == "--dump");
    // 기본은 실행 중인 것만, --all이면 전체 보기로 시작
    let all = options.iter().any(|a| a == "--all");
    // 입력 대기 알림을 켠 채로 시작
    let notify = options.iter().any(|a| a == "--notify");
    // 이 폴더 대신 켜져 있는 모든 폴더
    let projects = options.iter().any(|a| a == "--projects");
    let path = match options.iter().find(|a| !a.starts_with("--")) {
        Some(p) => PathBuf::from(p),
        None => match std::env::current_dir() {
            Ok(p) => p,
            Err(e) => {
                eprintln!("{}", i18n::fill("error.current_dir", &[("reason", &e)]));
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

    if rows {
        let out = &mut std::io::stdout().lock();
        // 받는 쪽이 먼저 끝나 쓰지 못한 것은 오류가 아니다
        let _ = rows::run(snapshot, &rx, std::io::stdin(), out);
        drop(watcher);
        return ExitCode::SUCCESS;
    }

    if !dump && !events {
        let mut app = app::App::new(path.display().to_string(), snapshot, !all);
        app.notify = notify;
        app.all_projects = projects;
        app.language_dir = i18n::settings_dir();
        // Linux에서는 실행 중에 파일 이름이 바뀌면 current_exe()도 바뀐 이름(.old)을 주므로 미리 읽어 둔다
        let exe = std::env::current_exe();
        let updater = exe.as_ref().ok().cloned().and_then(update::Updater::start);
        if embed {
            let mut screen = embed::EmbedScreen::new(std::io::stdin(), std::io::stdout());
            let result = run::event_loop(&mut screen, &mut app, (watcher, rx), updater.as_ref())
                .and_then(|()| {
                    if app.restart {
                        screen.restart()
                    } else {
                        Ok(())
                    }
                });
            return match result {
                Ok(()) => ExitCode::SUCCESS,
                Err(e) => {
                    eprintln!("{}", i18n::fill("error.draw", &[("reason", &e)]));
                    ExitCode::from(1)
                }
            };
        }
        let result = run::run(&mut app, (watcher, rx), updater.as_ref());
        if let Err(e) = result {
            eprintln!("{}", i18n::fill("error.draw", &[("reason", &e)]));
            return ExitCode::from(1);
        }
        if app.restart {
            return restart(exe, &restart_args(&args, app.language_chosen));
        }
        return ExitCode::SUCCESS;
    }

    // 출력 파이프가 닫히면(`| head` 등) 패닉 대신 조용히 정상 종료한다
    let mut stdout = std::io::stdout().lock();
    let text = if projects && snapshot.sessions.is_empty() {
        format!("{}\n", i18n::text("empty.all"))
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
                Err(e) => eprintln!("{}", i18n::fill("error.event_json", &[("reason", &e)])),
            }
        }
    }
    drop(watcher);
    ExitCode::SUCCESS
}

/// `--lang <코드>`나 `--lang=<코드>`를 빼내고 나머지 인자를 돌려준다. 코드가 없거나 모르는 값이면 None.
fn take_lang(mut args: Vec<String>) -> Option<(Option<Lang>, Vec<String>)> {
    let mut lang = None;
    let is_lang = |a: &String| a == "--lang" || a.starts_with("--lang=");
    while let Some(at) = args.iter().position(is_lang) {
        let option = args.remove(at);
        let code = match option.strip_prefix("--lang=") {
            Some(code) => code.to_owned(),
            None if at < args.len() => args.remove(at),
            None => return None,
        };
        lang = Some(Lang::from_code(&code)?);
    }
    Some((lang, args))
}

/// 다시 시작할 때 넘길 인자. 목록에서 언어를 골랐으면 --lang을 빼서 저장한 선택을 따르게 한다.
fn restart_args(args: &[String], language_chosen: bool) -> Vec<String> {
    let args = args.to_vec();
    if !language_chosen {
        return args;
    }
    take_lang(args.clone()).map_or(args, |(_, rest)| rest)
}

/// 새 exe로 이 인자를 주고 다시 실행한다.
fn restart(exe: std::io::Result<PathBuf>, args: &[String]) -> ExitCode {
    let exe = match exe {
        Ok(p) => p,
        Err(e) => {
            eprintln!("{}", i18n::fill("update.restart", &[("reason", &e)]));
            return ExitCode::SUCCESS;
        }
    };
    let mut cmd = std::process::Command::new(exe);
    cmd.args(args);
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        let e = cmd.exec();
        eprintln!("{}", i18n::fill("update.restart", &[("reason", &e)]));
        ExitCode::SUCCESS
    }
    #[cfg(not(unix))]
    match cmd.status() {
        Ok(s) => ExitCode::from(s.code().unwrap_or(1).clamp(0, 255) as u8),
        Err(e) => {
            eprintln!("{}", i18n::fill("update.restart", &[("reason", &e)]));
            ExitCode::SUCCESS
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lang_is_taken_out_with_its_value() {
        let take = |args: &[&str]| take_lang(args.iter().map(|a| (*a).to_owned()).collect());
        let rest = |args: &[&str]| args.iter().map(|a| (*a).to_owned()).collect::<Vec<_>>();
        // en을 폴더로 읽지 않는다
        assert_eq!(
            take(&["--lang", "en", "C:\\work"]),
            Some((Some(Lang::En), rest(&["C:\\work"])))
        );
        assert_eq!(
            take(&["--all", "work", "--lang", "zh-CN"]),
            Some((Some(Lang::ZhCn), rest(&["--all", "work"])))
        );
        assert_eq!(
            take(&["--lang=ja", "work"]),
            Some((Some(Lang::Ja), rest(&["work"])))
        );
        assert_eq!(take(&["en"]), Some((None, rest(&["en"]))));
        for wrong in [
            &["--lang"][..],
            &["--lang", "xx"],
            &["--lang", "--dump", "en"],
            &["--lang="],
            &["--lang=xx", "en"],
        ] {
            assert_eq!(take(wrong), None, "{wrong:?}");
        }
    }

    #[test]
    fn restart_drops_lang_only_after_a_choice() {
        let to_vec = |args: &[&str]| args.iter().map(|a| (*a).to_owned()).collect::<Vec<_>>();
        for args in [
            &["--all", "--lang", "en", "work"][..],
            &["--lang=en", "--all", "work"],
        ] {
            let args = to_vec(args);
            assert_eq!(restart_args(&args, false), args);
            // 목록에서 고른 언어가 --lang에 다시 덮이지 않는다
            assert_eq!(restart_args(&args, true), to_vec(&["--all", "work"]));
        }
        let plain = to_vec(&["--all", "work"]);
        assert_eq!(restart_args(&plain, true), plain);
    }
}
