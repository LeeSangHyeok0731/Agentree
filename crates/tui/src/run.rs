use std::io::{self, Write};
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

use std::path::Path;

use agentree_core::conversation::{self, Reader};
use agentree_core::i18n;
use agentree_core::{Event, Snapshot, WatchError, Watcher, github};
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

/// 열어 둔 대화에 새 내용이 있는지 확인하는 주기.
const CONVERSATION_POLL: Duration = Duration::from_secs(1);

/// 검색어를 입력하는 중의 키. 글자는 단축키가 아니라 검색어로 받는다.
fn map_typing(k: KeyEvent) -> Option<Key> {
    if k.kind != KeyEventKind::Press {
        return None;
    }
    match k.code {
        KeyCode::Char('c' | 'C') if k.modifiers.contains(KeyModifiers::CONTROL) => {
            Some(Key::ForceQuit)
        }
        // AltGr로 넣는 글자는 Ctrl+Alt로 온다
        KeyCode::Char(_)
            if k.modifiers.contains(KeyModifiers::CONTROL)
                != k.modifiers.contains(KeyModifiers::ALT) =>
        {
            None
        }
        KeyCode::Char(c) => Some(Key::Char(c)),
        KeyCode::Backspace => Some(Key::Backspace),
        KeyCode::Enter => Some(Key::Open),
        KeyCode::Esc => Some(Key::Quit),
        _ => None,
    }
}

/// 한글 입력 상태에서 친 낱자를 같은 자리의 영문 글쇠로 바꾼다(두벌식). 다른 글자는 그대로 둔다.
fn latin_key(c: char) -> char {
    match c {
        'ㅂ' | 'ㅃ' => 'q',
        'ㅈ' | 'ㅉ' => 'w',
        'ㄷ' | 'ㄸ' => 'e',
        'ㄱ' | 'ㄲ' => 'r',
        'ㅅ' | 'ㅆ' => 't',
        'ㅛ' => 'y',
        'ㅕ' => 'u',
        'ㅑ' => 'i',
        'ㅐ' | 'ㅒ' => 'o',
        'ㅔ' | 'ㅖ' => 'p',
        'ㅁ' => 'a',
        'ㄴ' => 's',
        'ㅇ' => 'd',
        'ㄹ' => 'f',
        'ㅎ' => 'g',
        'ㅗ' => 'h',
        'ㅓ' => 'j',
        'ㅏ' => 'k',
        'ㅣ' => 'l',
        'ㅋ' => 'z',
        'ㅌ' => 'x',
        'ㅊ' => 'c',
        'ㅍ' => 'v',
        'ㅠ' => 'b',
        'ㅜ' => 'n',
        'ㅡ' => 'm',
        c => c,
    }
}

/// 터미널 키 입력 → App 키. 누를 때(Press)만 처리한다.
/// Caps Lock이 켜져 있거나 한글 입력 상태여도 되도록 대소문자와 한/영은 가리지 않는다.
pub fn map_key(k: KeyEvent) -> Option<Key> {
    if k.kind != KeyEventKind::Press {
        return None;
    }
    let code = match k.code {
        KeyCode::Char(c) => KeyCode::Char(latin_key(c).to_ascii_lowercase()),
        code => code,
    };
    match code {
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
        KeyCode::Char('n') if k.modifiers.contains(KeyModifiers::SHIFT) => Some(Key::SearchPrev),
        KeyCode::Char('n') => Some(Key::ToggleNotify),
        KeyCode::Char('v') => Some(Key::CycleView),
        KeyCode::Char('u') => Some(Key::Update),
        KeyCode::Char('c') => Some(Key::CheckUpdate),
        KeyCode::Char('p') => Some(Key::ToggleProjects),
        KeyCode::Char('r') => Some(Key::TogglePrs),
        KeyCode::Char('g') => Some(Key::Language),
        KeyCode::Char('/') => Some(Key::Search),
        KeyCode::Char('?') => Some(Key::Help),
        KeyCode::Char('q') | KeyCode::Esc => Some(Key::Quit),
        _ => None,
    }
}

/// Caps Lock이 켜져 있는지 확인해 화면에 알린다.
#[cfg(windows)]
fn check_caps_lock(app: &mut App, _: Option<KeyEvent>) {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VK_CAPITAL};
    // SAFETY: 키 번호만 받고 상태를 돌려주는 함수다
    let state = unsafe { GetKeyState(i32::from(VK_CAPITAL)) };
    // 맨 아래 비트가 켜짐, 맨 위 비트는 누르고 있는 중
    app.caps_lock = state & 1 == 1;
}

#[cfg(not(windows))]
fn check_caps_lock(app: &mut App, pressed: Option<KeyEvent>) {
    if let Some(on) = pressed.and_then(|k| caps_from_key(k, app.typing())) {
        app.caps_lock = on;
    }
}

/// Unix 터미널은 Caps Lock을 알려 주지 않으므로, 단축키가 대문자로 왔는지로 짐작한다.
/// Shift를 눌러 넣는 일이 흔한 검색어와 Shift+n으로는 알 수 없다.
#[cfg(any(not(windows), test))]
fn caps_from_key(k: KeyEvent, typing: bool) -> Option<bool> {
    match k.code {
        KeyCode::Char('N') => None,
        KeyCode::Char(c) if c.is_ascii_uppercase() => (!typing).then_some(true),
        KeyCode::Char(c) if c.is_ascii_lowercase() => {
            // Ctrl과 함께 누른 글자는 Caps Lock과 상관없이 소문자로 온다
            (!k.modifiers.contains(KeyModifiers::CONTROL)).then_some(false)
        }
        _ => None,
    }
}

/// 화면을 그리고 키를 받는 곳. 터미널이거나, 화면을 대신 그려 주는 다른 프로그램(`--embed`)이다.
pub trait Screen {
    fn draw(&mut self, app: &App) -> io::Result<()>;
    /// `wait`까지 키를 기다린다. 더 받을 곳이 없으면 `Input::Closed`.
    fn read(&mut self, wait: Duration) -> io::Result<Input>;
    /// 입력 대기 알림음
    fn bell(&mut self) -> io::Result<()>;
}

pub enum Input {
    Key(KeyEvent),
    /// 키 없이 다시 그릴 때가 됐다
    Idle,
    /// 상대가 끝나 더 받을 키가 없다
    Closed,
}

impl Screen for DefaultTerminal {
    fn draw(&mut self, app: &App) -> io::Result<()> {
        self.draw(|f| ui::render(f, app, Utc::now(), Instant::now()))?;
        Ok(())
    }

    fn read(&mut self, wait: Duration) -> io::Result<Input> {
        if event::poll(wait)?
            && let TermEvent::Key(k) = event::read()?
        {
            return Ok(Input::Key(k));
        }
        Ok(Input::Idle)
    }

    fn bell(&mut self) -> io::Result<()> {
        let mut out = io::stdout();
        out.write_all(b"\x07")?;
        out.flush()
    }
}

/// 터미널을 전체 화면 모드로 바꾸고 종료할 때까지 그린다. 끝나면 항상 원래대로 돌려놓는다.
pub fn run(
    app: &mut App,
    source: (Watcher, Receiver<Event>),
    updater: Option<&Updater>,
) -> io::Result<()> {
    let mut terminal = ratatui::try_init()?;
    let result = event_loop(&mut terminal, app, source, updater);
    ratatui::restore();
    result
}

/// 종료할 때까지 화면을 그리고 키와 기록 변경을 반영한다.
pub fn event_loop(
    screen: &mut impl Screen,
    app: &mut App,
    mut source: (Watcher, Receiver<Event>),
    updater: Option<&Updater>,
) -> io::Result<()> {
    let mut reader: Option<Reader> = None;
    let mut last_read = Instant::now();
    let (titles_tx, titles_rx) = mpsc::channel();
    while !app.quit {
        screen.draw(app)?;
        let pressed = match screen.read(POLL)? {
            Input::Key(k) => Some(k),
            Input::Idle => None,
            Input::Closed => return Ok(()),
        };
        check_caps_lock(app, pressed);
        if let Some(k) = pressed
            && let Some(key) = if app.typing() {
                map_typing(k)
            } else {
                map_key(k)
            }
        {
            app.handle_key(key);
        }
        let ask = app.titles_to_ask(Instant::now());
        if !ask.is_empty() {
            let tx = titles_tx.clone();
            std::thread::spawn(move || {
                let answer = github::pr_titles(&ask);
                tx.send((ask, answer))
            });
        }
        while let Ok((asked, answer)) = titles_rx.try_recv() {
            app.apply_titles(asked, answer);
        }
        if let Some(id) = app.open_request.take() {
            reader = open_conversation(app, &id);
            last_read = Instant::now();
        }
        if app.conversation.is_none() {
            reader = None;
        }
        // 읽다가 실패하면(잠깐 잠김 등) 보던 내용을 그대로 두고 다음에 다시 읽는다
        if let Some(r) = &mut reader
            && last_read.elapsed() >= CONVERSATION_POLL
        {
            if let Ok(change) = r.poll() {
                app.update_conversation(change);
            }
            last_read = Instant::now();
        }
        if std::mem::take(&mut app.projects_request) {
            let all = !app.all_projects;
            match start(all, Path::new(&app.project)) {
                Ok((watcher, snapshot, rx)) => {
                    source = (watcher, rx);
                    app.switch(all, snapshot);
                }
                Err(e) => app.error = Some(e.to_string()),
            }
        }
        // 감시 스레드가 보낸 변경을 모두 반영한다
        while let Ok(ev) = source.1.try_recv() {
            app.apply(&ev, Instant::now());
        }
        if std::mem::take(&mut app.bell_request) {
            screen.bell()?;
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

/// `all`이면 켜져 있는 모든 폴더를, 아니면 `folder` 하나를 감시한다.
pub fn start(all: bool, folder: &Path) -> Result<(Watcher, Snapshot, Receiver<Event>), WatchError> {
    if all {
        agentree_core::start_all()
    } else {
        agentree_core::start(folder)
    }
}

/// 노드의 기록 파일을 찾아 읽고 대화 보기를 연다.
fn open_conversation(app: &mut App, id: &str) -> Option<Reader> {
    let title = app
        .selected_node()
        .map(ui::node_title)
        .unwrap_or_else(|| id.to_owned());
    let reader = conversation::find(Path::new(app.selected_project()), id)
        .ok_or_else(|| i18n::text("error.log_missing").to_owned())
        .and_then(|p| {
            Reader::open(&p).map_err(|e| i18n::fill("error.log_read", &[("reason", &e)]))
        });
    app.show_conversation(
        title,
        reader.as_ref().map(Reader::entries).map_err(String::clone),
    );
    reader.ok()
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
        assert_eq!(map_key(press(KeyCode::Char('r'))), Some(Key::TogglePrs));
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
        assert_eq!(map_key(press(KeyCode::Char('g'))), Some(Key::Language));
        assert_eq!(map_key(press(KeyCode::Char('G'))), Some(Key::Language));
        assert_eq!(map_key(press(KeyCode::Char('x'))), None);
    }

    #[test]
    fn letters_go_to_the_query_while_typing() {
        assert_eq!(map_typing(press(KeyCode::Char('q'))), Some(Key::Char('q')));
        assert_eq!(map_typing(press(KeyCode::Esc)), Some(Key::Quit));
        assert_eq!(map_typing(press(KeyCode::Enter)), Some(Key::Open));
        let ctrl = |c| key(KeyCode::Char(c), KeyModifiers::CONTROL, KeyEventKind::Press);
        assert_eq!(map_typing(ctrl('c')), Some(Key::ForceQuit));
        assert_eq!(map_typing(ctrl('w')), None);
        assert_eq!(map_key(press(KeyCode::Char('/'))), Some(Key::Search));
        assert_eq!(map_key(press(KeyCode::Char('?'))), Some(Key::Help));
        assert_eq!(map_typing(press(KeyCode::Char('?'))), Some(Key::Char('?')));
    }

    #[test]
    fn caps_lock_does_not_change_shortcuts() {
        for c in "kjhlanvucpqrg".chars() {
            assert_eq!(
                map_key(press(KeyCode::Char(c.to_ascii_uppercase()))),
                map_key(press(KeyCode::Char(c))),
                "{c}"
            );
        }
        // Caps Lock과 Shift를 함께 누르면 소문자가 온다
        for c in ['n', 'N'] {
            let shift = key(KeyCode::Char(c), KeyModifiers::SHIFT, KeyEventKind::Press);
            assert_eq!(map_key(shift), Some(Key::SearchPrev));
        }
        let ctrl_c = key(
            KeyCode::Char('C'),
            KeyModifiers::CONTROL,
            KeyEventKind::Press,
        );
        assert_eq!(map_key(ctrl_c), Some(Key::ForceQuit));
        assert_eq!(map_typing(ctrl_c), Some(Key::ForceQuit));
        // 검색어는 친 그대로 받는다
        assert_eq!(map_typing(press(KeyCode::Char('Q'))), Some(Key::Char('Q')));
    }

    #[test]
    fn hangul_input_does_not_change_shortcuts() {
        for (hangul, latin) in "ㅏㅓㅗㅣㅁㅜㅍㅕㅊㅔㅂㄱㅎ"
            .chars()
            .zip("kjhlanvucpqrg".chars())
        {
            assert_eq!(
                map_key(press(KeyCode::Char(hangul))),
                map_key(press(KeyCode::Char(latin))),
                "{hangul}"
            );
        }
        assert_eq!(map_key(press(KeyCode::Char('ㅃ'))), Some(Key::Quit));
        assert_eq!(map_key(press(KeyCode::Char('가'))), None);
        // 검색어는 친 그대로 받는다
        assert_eq!(
            map_typing(press(KeyCode::Char('ㅂ'))),
            Some(Key::Char('ㅂ'))
        );
    }

    #[test]
    fn guesses_caps_lock_from_letters() {
        let guess = |c, typing| caps_from_key(press(KeyCode::Char(c)), typing);
        assert_eq!(guess('A', false), Some(true));
        assert_eq!(guess('a', false), Some(false));
        assert_eq!(guess('G', false), Some(true));
        assert_eq!(guess('g', false), Some(false));
        // Shift+n과 검색어의 대문자로는 모른다
        assert_eq!(guess('N', false), None);
        assert_eq!(guess('A', true), None);
        assert_eq!(guess('a', true), Some(false));
        assert_eq!(guess('/', false), None);
        let ctrl_c = key(
            KeyCode::Char('c'),
            KeyModifiers::CONTROL,
            KeyEventKind::Press,
        );
        assert_eq!(caps_from_key(ctrl_c, false), None);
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
