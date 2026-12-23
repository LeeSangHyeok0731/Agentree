use std::io::{self, Write};
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

use std::path::Path;

use agentree_core::Event;
use agentree_core::conversation;
use chrono::Utc;
use ratatui::DefaultTerminal;
use ratatui::crossterm::event::{
    self, Event as TermEvent, KeyCode, KeyEvent, KeyEventKind, KeyModifiers,
};

use crate::app::{App, Key, UpdateState};
use crate::ui;
use crate::update::Updater;

/// 키 입력을 기다리는 최대 시간. 이 주기로 화면(경과 시간)을 다시 그린다.
pub const POLL: Duration = Duration::from_millis(250);

/// 터미널 키 입력 → App 키. 누를 때(Press)만 처리한다.
pub fn map_key(k: KeyEvent) -> Option<Key> {
    if k.kind != KeyEventKind::Press {
        return None;
    }
    match k.code {
        KeyCode::Up | KeyCode::Char('k') => Some(Key::Up),
        KeyCode::Down | KeyCode::Char('j') => Some(Key::Down),
        KeyCode::Left | KeyCode::Char('h') => Some(Key::Left),
        KeyCode::Right | KeyCode::Char('l') => Some(Key::Right),
        KeyCode::Char('c') if k.modifiers.contains(KeyModifiers::CONTROL) => Some(Key::ForceQuit),
        KeyCode::Enter => Some(Key::Open),
        KeyCode::PageUp => Some(Key::PageUp),
        KeyCode::PageDown => Some(Key::PageDown),
        KeyCode::Home => Some(Key::Home),
        KeyCode::End => Some(Key::End),
        KeyCode::Char(' ') => Some(Key::Fold),
        KeyCode::Char('a') => Some(Key::ToggleActive),
        KeyCode::Char('n') => Some(Key::ToggleNotify),
        KeyCode::Char('v') => Some(Key::CycleView),
        KeyCode::Char('u') => Some(Key::Update),
        KeyCode::Char('c') => Some(Key::CheckUpdate),
        KeyCode::Char('q') | KeyCode::Esc => Some(Key::Quit),
        _ => None,
    }
}

/// 터미널을 전체 화면 모드로 바꾸고 종료할 때까지 그린다. 끝나면 항상 원래대로 돌려놓는다.
pub fn run(app: &mut App, rx: &Receiver<Event>, updater: Option<&Updater>) -> io::Result<()> {
    let mut terminal = ratatui::try_init()?;
    let result = event_loop(&mut terminal, app, rx, updater);
    ratatui::restore();
    result
}

fn event_loop(
    terminal: &mut DefaultTerminal,
    app: &mut App,
    rx: &Receiver<Event>,
    updater: Option<&Updater>,
) -> io::Result<()> {
    while !app.quit {
        terminal.draw(|f| ui::render(f, app, Utc::now(), Instant::now()))?;
        if event::poll(POLL)?
            && let TermEvent::Key(k) = event::read()?
            && let Some(key) = map_key(k)
        {
            app.handle_key(key);
        }
        if let Some(id) = app.open_request.take() {
            open_conversation(app, &id);
        }
        // 감시 스레드가 보낸 변경을 모두 반영한다
        while let Ok(ev) = rx.try_recv() {
            app.apply(&ev, Instant::now());
        }
        if std::mem::take(&mut app.bell_request) {
            let mut out = io::stdout();
            out.write_all(b"\x07")?;
            out.flush()?;
        }
        match updater {
            Some(u) => {
                if std::mem::take(&mut app.check_request) {
                    u.check_now();
                }
                if let Some(rel) = app.install_request.take() {
                    u.install(rel);
                }
                while let Ok(msg) = u.rx.try_recv() {
                    app.apply_update(msg, u.kind);
                }
            }
            None => {
                if std::mem::take(&mut app.check_request) {
                    app.update = UpdateState::Disabled(Instant::now());
                }
            }
        }
    }
    Ok(())
}

/// 노드의 기록 파일을 찾아 읽고 대화 보기를 연다.
fn open_conversation(app: &mut App, id: &str) {
    let title = app
        .selected_node()
        .map(ui::node_title)
        .unwrap_or_else(|| id.to_owned());
    let entries = conversation::find(Path::new(&app.project), id)
        .ok_or_else(|| "기록 파일을 찾지 못했습니다.".to_owned())
        .and_then(|p| conversation::read(&p).map_err(|e| format!("기록을 읽지 못했습니다: {e}")));
    app.show_conversation(title, entries);
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::crossterm::event::KeyEventState;

    fn key(code: KeyCode, mods: KeyModifiers, kind: KeyEventKind) -> KeyEvent {
        KeyEvent {
            code,
            modifiers: mods,
            kind,
            state: KeyEventState::NONE,
        }
    }

    fn press(code: KeyCode) -> KeyEvent {
        key(code, KeyModifiers::NONE, KeyEventKind::Press)
    }

    #[test]
    fn maps_arrows_vim_keys_and_quit() {
        assert_eq!(map_key(press(KeyCode::Up)), Some(Key::Up));
        assert_eq!(map_key(press(KeyCode::Char('j'))), Some(Key::Down));
        assert_eq!(map_key(press(KeyCode::Left)), Some(Key::Left));
        assert_eq!(map_key(press(KeyCode::Char('l'))), Some(Key::Right));
        assert_eq!(map_key(press(KeyCode::Char('q'))), Some(Key::Quit));
        assert_eq!(map_key(press(KeyCode::Esc)), Some(Key::Quit));
        assert_eq!(map_key(press(KeyCode::Char('a'))), Some(Key::ToggleActive));
        assert_eq!(map_key(press(KeyCode::Char(' '))), Some(Key::Fold));
        assert_eq!(map_key(press(KeyCode::Char('u'))), Some(Key::Update));
        assert_eq!(map_key(press(KeyCode::Char('c'))), Some(Key::CheckUpdate));
        assert_eq!(
            map_key(key(
                KeyCode::Char('c'),
                KeyModifiers::CONTROL,
                KeyEventKind::Press
            )),
            Some(Key::ForceQuit)
        );
        assert_eq!(map_key(press(KeyCode::Enter)), Some(Key::Open));
        assert_eq!(map_key(press(KeyCode::PageDown)), Some(Key::PageDown));
        assert_eq!(map_key(press(KeyCode::Char('x'))), None);
    }

    #[test]
    fn ignores_release_events() {
        // Windows는 키를 뗄 때 Release 이벤트도 보낸다: 두 번 이동하면 안 된다
        assert_eq!(
            map_key(key(
                KeyCode::Down,
                KeyModifiers::NONE,
                KeyEventKind::Release
            )),
            None
        );
    }
}
