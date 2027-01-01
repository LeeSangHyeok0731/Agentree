use std::io::{self, Write};
use std::path::Path;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant};

use agentree_core::conversation::{self, Reader};
use agentree_core::i18n;
use agentree_core::{Event, Snapshot, WatchError, Watcher, browser, github};
use chrono::Utc;
use ratatui::DefaultTerminal;
use ratatui::crossterm::event::{self, Event as TermEvent, KeyEvent};

use crate::app::{App, PrAnswer, UpdateState};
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
    /// 누른 링크의 주소
    Open(String),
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
    let mut conversation = OpenConversation::default();
    let mut hangul = HangulInput::default();
    let titles = Titles::default();
    while !app.quit {
        screen.draw(app)?;
        let pressed = match screen.read(POLL)? {
            Input::Key(k) => Some(k),
            Input::Open(url) => {
                app.error = browser::open(&url).err().map(|e| e.to_string());
                None
            }
            Input::Idle => None,
            Input::Closed => return Ok(()),
        };
        check_caps_lock(app, pressed);
        app.hangul = hangul.update(ask_hangul(), pressed);
        let map = if app.typing() { map_typing } else { map_key };
        if let Some(key) = pressed.and_then(map) {
            app.handle_key(key);
        }
        titles.sync(app);
        conversation.sync(app);
        if std::mem::take(&mut app.projects_request) {
            switch_projects(app, &mut source);
        }
        // 감시 스레드가 보낸 변경을 모두 반영한다
        while let Ok(ev) = source.1.try_recv() {
            app.apply(&ev, Instant::now());
        }
        if std::mem::take(&mut app.bell_request) {
            screen.bell()?;
        }
        sync_update(app, updater);
    }
    Ok(())
}

/// 보이는 PR의 제목을 다른 스레드에서 GitHub에 묻는다.
struct Titles {
    tx: Sender<(Vec<String>, PrAnswer)>,
    rx: Receiver<(Vec<String>, PrAnswer)>,
}

impl Default for Titles {
    fn default() -> Self {
        let (tx, rx) = mpsc::channel();
        Titles { tx, rx }
    }
}

impl Titles {
    /// 모르는 제목을 묻고, 그동안 온 답을 반영한다.
    fn sync(&self, app: &mut App) {
        let ask = app.titles_to_ask(Instant::now());
        if !ask.is_empty() {
            let tx = self.tx.clone();
            std::thread::spawn(move || {
                let answer = github::pr_titles(&ask);
                tx.send((ask, answer))
            });
        }
        while let Ok((asked, answer)) = self.rx.try_recv() {
            app.apply_titles(asked, answer);
        }
    }
}

/// 열어 둔 대화의 기록 파일과 마지막으로 읽은 시각.
#[derive(Default)]
struct OpenConversation(Option<(Reader, Instant)>);

impl OpenConversation {
    /// 열어 달라는 대화를 열고, 열려 있으면 새 내용을 주기마다 읽는다.
    fn sync(&mut self, app: &mut App) {
        if let Some(id) = app.open_request.take() {
            self.0 = open_conversation(app, &id).map(|r| (r, Instant::now()));
        }
        if app.conversation.is_none() {
            self.0 = None;
        }
        // 읽다가 실패하면(잠깐 잠김 등) 보던 내용을 그대로 두고 다음에 다시 읽는다
        if let Some((reader, last_read)) = &mut self.0
            && last_read.elapsed() >= CONVERSATION_POLL
        {
            if let Ok(change) = reader.poll() {
                app.update_conversation(change);
            }
            *last_read = Instant::now();
        }
    }
}

/// 이 폴더 보기와 켜져 있는 모든 폴더 보기를 오간다. 실패하면 보던 것을 그대로 둔다.
fn switch_projects(app: &mut App, source: &mut (Watcher, Receiver<Event>)) {
    let all = !app.all_projects;
    match start(all, Path::new(&app.project)) {
        Ok((watcher, snapshot, rx)) => {
            *source = (watcher, rx);
            app.switch(all, snapshot);
        }
        Err(e) => app.error = Some(e.to_string()),
    }
}

/// 확인과 설치 요청을 업데이트 스레드에 넘기고, 그 소식을 반영한다.
fn sync_update(app: &mut App, updater: Option<&Updater>) {
    let check = std::mem::take(&mut app.check_request);
    let Some(u) = updater else {
        if check {
            app.update = UpdateState::Disabled(Instant::now());
        }
        return;
    };
    if check {
        u.check_now();
    }
    if let Some(rel) = app.install_request.take() {
        u.install(rel);
    }
    while let Ok(msg) = u.rx.try_recv() {
        app.apply_update(msg, u.kind);
    }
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
