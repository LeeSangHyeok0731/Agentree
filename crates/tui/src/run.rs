use std::io;
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

use agentree_core::Event;
use chrono::Utc;
use ratatui::DefaultTerminal;
use ratatui::crossterm::event::{
    self, Event as TermEvent, KeyCode, KeyEvent, KeyEventKind, KeyModifiers,
};

use crate::app::{App, Key};
use crate::ui;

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
        KeyCode::Char('c') if k.modifiers.contains(KeyModifiers::CONTROL) => Some(Key::Quit),
        KeyCode::Char('a') => Some(Key::ToggleActive),
        KeyCode::Char('v') => Some(Key::CycleView),
        KeyCode::Char('q') | KeyCode::Esc => Some(Key::Quit),
        _ => None,
    }
}

/// 터미널을 전체 화면 모드로 바꾸고 종료할 때까지 그린다. 끝나면 항상 원래대로 돌려놓는다.
pub fn run(app: &mut App, rx: &Receiver<Event>) -> io::Result<()> {
    let mut terminal = ratatui::try_init()?;
    let result = event_loop(&mut terminal, app, rx);
    ratatui::restore();
    result
}

fn event_loop(
    terminal: &mut DefaultTerminal,
    app: &mut App,
    rx: &Receiver<Event>,
) -> io::Result<()> {
    while !app.quit {
        terminal.draw(|f| ui::render(f, app, Utc::now(), Instant::now()))?;
        if event::poll(POLL)?
            && let TermEvent::Key(k) = event::read()?
            && let Some(key) = map_key(k)
        {
            app.handle_key(key);
        }
        // 감시 스레드가 보낸 변경을 모두 반영한다
        while let Ok(ev) = rx.try_recv() {
            app.apply(&ev, Instant::now());
        }
    }
    Ok(())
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
        assert_eq!(
            map_key(key(
                KeyCode::Char('c'),
                KeyModifiers::CONTROL,
                KeyEventKind::Press
            )),
            Some(Key::Quit)
        );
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
