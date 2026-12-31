use std::io::{self, Write};
use std::path::Path;
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

use agentree_core::conversation::{self, Reader};
use agentree_core::i18n;
use agentree_core::{Event, Snapshot, WatchError, Watcher, github};
use chrono::Utc;
use ratatui::DefaultTerminal;
use ratatui::crossterm::event::{self, Event as TermEvent, KeyEvent};

use crate::app::{App, UpdateState};
use crate::keyboard::{HangulInput, ask_hangul, check_caps_lock, map_key, map_typing};
use crate::ui;
use crate::update::Updater;

/// 키 입력을 기다리는 최대 시간. 이 주기로 화면(경과 시간)을 다시 그린다.
pub const POLL: Duration = Duration::from_millis(250);

/// 열어 둔 대화에 새 내용이 있는지 확인하는 주기.
const CONVERSATION_POLL: Duration = Duration::from_secs(1);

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
    let mut hangul = HangulInput::default();
    let (titles_tx, titles_rx) = mpsc::channel();
    while !app.quit {
        screen.draw(app)?;
        let pressed = match screen.read(POLL)? {
            Input::Key(k) => Some(k),
            Input::Idle => None,
            Input::Closed => return Ok(()),
        };
        check_caps_lock(app, pressed);
        app.hangul = hangul.update(ask_hangul(), pressed);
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
