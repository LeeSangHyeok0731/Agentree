use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::io;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use agentree_core::conversation::{Change, Entry};
use agentree_core::display::PR_ROWS;
use agentree_core::i18n::{self, Lang};
use agentree_core::{Event, Node, Snapshot, Status};

use crate::search::{Jump, Search, TextLine};
use crate::update::{self, Release};

/// PR 주소 → 제목.
/// 읽지 못한 PR은 None이고, 아직 답을 받지 못한 PR은 들어 있지 않다.
pub type PrTitles = HashMap<String, Option<String>>;
/// GitHub이 답한 PR 주소 → 제목. 읽지 못한 PR은 빠져 있다.
pub type PrAnswer = HashMap<String, String>;

/// 제목을 읽지 못한 PR을 다시 묻기까지의 시간.
const TITLE_RETRY: Duration = Duration::from_secs(60);

/// 새로 추가된 노드를 강조하는 시간.
pub const FLASH: Duration = Duration::from_millis(1500);

/// 터미널 라이브러리와 무관한 키 입력.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Up,
    Down,
    Left,
    Right,
    Quit,
    /// Ctrl+C: 어디서든 종료
    ForceQuit,
    ToggleActive,
    CycleView,
    /// Space: 나무 보기에서 접기/펼치기
    Fold,
    /// n: 입력 대기 알림 켜기/끄기
    ToggleNotify,
    /// Enter: 선택한 노드의 대화 열기
    Open,
    PageUp,
    PageDown,
    Home,
    End,
    /// u: 새 버전 설치
    Update,
    /// c: 지금 새 버전 확인
    CheckUpdate,
    /// /: 대화에서 찾기
    Search,
    /// p: 이 폴더 / 켜져 있는 모든 폴더
    ToggleProjects,
    /// r: 상세 패널의 PR 목록 펼치기/접기
    TogglePrs,
    /// Shift+n: 이전 일치. 대화 보기 밖에서는 n과 같다
    SearchPrev,
    /// ?: 단축키 도움말 열기/닫기
    Help,
    /// g: 화면 언어 고르기
    Language,
    /// Tab: 트리와 상세 사이를 오간다
    SwitchPane,
    /// 검색어 입력
    Char(char),
    Backspace,
}

/// 새 버전 알림과 설치 진행 상태.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum UpdateState {
    #[default]
    Idle,
    /// u 키로 설치할 수 있다
    Available(Release),
    /// 새 버전이 있지만 직접 바꿀 수 없는 설치(.deb)
    Manual(String),
    /// 새 버전이 있지만 데스크톱 앱이 바꿔야 하는 설치(macOS의 .app)
    InApp(String),
    Installing(Release),
    /// 실패. u 키로 다시 시도한다
    Failed(Release, String),
    /// c 키로 확인하는 중
    Checking,
    /// 확인했더니 최신. 잠깐 보여주고 감춘다
    UpToDate(Instant),
    /// 확인 실패. c 키로 다시 확인한다
    CheckFailed(String),
    /// 개발 빌드나 AGENTREE_NO_UPDATE처럼 확인하지 않는 경우. 잠깐 보여준다
    Disabled(Instant),
}

/// 열려 있는 대화 보기.
#[derive(Debug)]
pub struct Conversation {
    pub title: String,
    /// 읽지 못했으면 그 이유
    pub entries: Result<Vec<Entry>, String>,
    /// 맨 위에 보이는 줄. render가 범위에 맞게 고친다.
    pub scroll: Cell<usize>,
    /// 한 화면 높이. render가 채운다.
    pub page: Cell<usize>,
    /// 맨 아래를 보고 있는지. render가 채운다. 그러면 새 내용을 따라간다.
    pub at_end: Cell<bool>,
    pub search: Search,
    /// 화면 폭과 그 폭에 맞춰 편 줄. 항목이 바뀌면 비우고, render가 다시 채운다.
    pub lines: RefCell<Option<(usize, Vec<TextLine>)>>,
}

/// 트리 창의 보기 방식. v 키로 차례로 바꾼다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum View {
    #[default]
    Tree,
    /// 세션을 맨 위에 두고 아래로 갈라지는 나무
    TopDown,
    Timeline,
    Summary,
}

impl View {
    pub fn next(self) -> View {
        match self {
            View::Tree => View::TopDown,
            View::TopDown => View::Timeline,
            View::Timeline => View::Summary,
            View::Summary => View::Tree,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            View::Tree => i18n::text("view.tree"),
            View::TopDown => i18n::text("view.topdown"),
            View::Timeline => i18n::text("view.timeline"),
            View::Summary => i18n::text("view.summary"),
        }
    }
}

/// 화면에 보이는 트리 한 줄.
#[derive(Debug)]
pub struct Row<'a> {
    pub node: &'a Node,
    pub parent: Option<&'a str>,
    /// "├─ ", "│  └─ " 같은 가지 그림
    pub prefix: String,
    /// 자식이 있는데 접혀 있음
    pub collapsed: bool,
    /// 접혀서 숨은 하위 노드 수
    pub hidden: usize,
}

/// 상세 패널의 상태. 위치는 그릴 때 정해지므로(render가 &App만 받는다) Cell에 둔다.
#[derive(Debug, Default)]
pub struct DetailPane {
    /// 방향키가 트리 대신 상세를 스크롤한다
    pub focused: bool,
    /// 맨 위에 보이는 줄. 넘친 값은 그릴 때 맞춘다.
    pub scroll: Cell<usize>,
    /// 한 화면의 줄 수
    pub page: Cell<usize>,
    /// 이 위치가 가리키는 노드. 다른 노드를 고르면 맨 위부터 보여준다.
    pub node: RefCell<String>,
}

pub struct App {
    /// 시작한 폴더
    pub project: String,
    /// 켜져 있는 모든 폴더를 함께 보는 중
    pub all_projects: bool,
    /// p 키로 보는 범위를 바꿔 달라는 요청. 실행 루프가 감시를 바꾼다.
    pub projects_request: bool,
    /// 아래 줄에 띄우는 오류
    pub error: Option<String>,
    pub snapshot: Snapshot,
    pub quit: bool,
    /// Caps Lock이 켜져 있어 맨 위 줄에 알린다
    pub caps_lock: bool,
    /// 한글 입력 상태라 글자 단축키가 먹지 않는다
    pub hangul: bool,
    /// 실행 중인 노드와 그 조상만 보인다
    pub active_only: bool,
    pub view: View,
    /// 작업하던 세션이 입력을 기다리기 시작하면 터미널 벨을 울린다
    pub notify: bool,
    /// 벨을 울려 달라는 요청. 실행 루프가 울린다.
    pub bell_request: bool,
    selected: Option<String>,
    collapsed: HashSet<String>,
    /// PR 목록을 펼친 노드
    prs_open: HashSet<String>,
    /// GitHub에서 읽은 PR 제목
    pub pr_titles: PrTitles,
    /// 제목을 물어본 PR과 그 시각
    titles_asked: HashMap<String, Instant>,
    flash: HashMap<String, Instant>,
    /// 트리 창의 이전 스크롤 위치 (render가 &App만 받으므로 Cell)
    pub scroll: Cell<usize>,
    /// 나무 보기의 이전 스크롤 위치 (가로, 세로)
    pub topdown_scroll: Cell<(i32, i32)>,
    pub detail: DetailPane,
    pub conversation: Option<Conversation>,
    /// 도움말 화면이 열려 있다. 닫으면 보던 화면으로 돌아간다.
    pub help: bool,
    /// 도움말의 스크롤 위치. 넘친 값은 그릴 때 맞춘다.
    pub help_scroll: Cell<usize>,
    /// 언어 목록이 열려 있으면 그 안에서 고른 줄(`Lang::ALL`에서의 위치)
    pub language_menu: Option<usize>,
    /// 목록에서 언어를 골랐다. 다시 시작할 때 처음의 --lang을 빼는 데 쓴다.
    pub language_chosen: bool,
    /// 고른 언어를 저장하는 폴더
    pub language_dir: Option<PathBuf>,
    /// 고른 언어를 저장하지 못한 이유. 다음 키를 누를 때까지 아래 줄에 띄운다.
    pub language_error: Option<String>,
    /// Enter로 대화를 열어 달라는 노드 id. 실행 루프가 파일을 읽고 show_conversation을 부른다.
    pub open_request: Option<String>,
    pub update: UpdateState,
    /// u 키로 설치해 달라는 릴리스. 실행 루프가 설치 스레드를 띄운다.
    pub install_request: Option<Release>,
    /// c 키로 지금 확인해 달라는 요청
    pub check_request: bool,
    /// 새 exe로 바꿨으니 종료한 뒤 다시 실행한다
    pub restart: bool,
}

impl App {
    pub fn new(project: impl Into<String>, snapshot: Snapshot, active_only: bool) -> Self {
        let selected = snapshot.sessions.first().map(|n| n.id.clone());
        let mut app = App {
            project: project.into(),
            all_projects: false,
            projects_request: false,
            error: None,
            snapshot,
            quit: false,
            caps_lock: false,
            hangul: false,
            active_only,
            view: View::default(),
            notify: false,
            bell_request: false,
            selected,
            collapsed: HashSet::new(),
            prs_open: HashSet::new(),
            pr_titles: PrTitles::new(),
            titles_asked: HashMap::new(),
            flash: HashMap::new(),
            scroll: Cell::new(0),
            topdown_scroll: Cell::new((0, 0)),
            detail: DetailPane::default(),
            conversation: None,
            help: false,
            help_scroll: Cell::new(0),
            language_menu: None,
            language_chosen: false,
            language_dir: None,
            language_error: None,
            open_request: None,
            update: UpdateState::Idle,
            install_request: None,
            check_request: false,
            restart: false,
        };
        app.fix_selection();
        app
    }

    /// 보는 범위를 바꾸고 새 트리로 처음부터 시작한다. 보기 방식은 그대로 둔다.
    pub fn switch(&mut self, all_projects: bool, snapshot: Snapshot) {
        self.all_projects = all_projects;
        self.selected = snapshot.sessions.first().map(|n| n.id.clone());
        self.snapshot = snapshot;
        self.error = None;
        self.collapsed.clear();
        self.prs_open.clear();
        self.flash.clear();
        self.scroll.set(0);
        self.topdown_scroll.set((0, 0));
        self.fix_selection();
    }

    /// 선택한 노드의 기록이 있는 프로젝트 폴더.
    pub fn selected_project(&self) -> &str {
        self.selected_session()
            .and_then(|s| s.project.as_deref())
            .unwrap_or(&self.project)
    }

    pub fn rows(&self) -> Vec<Row<'_>> {
        let mut out = Vec::new();
        self.push_rows(&self.snapshot.sessions, None, "", &mut out);
        out
    }

    fn push_rows<'a>(
        &self,
        nodes: &'a [Node],
        parent: Option<&'a str>,
        indent: &str,
        out: &mut Vec<Row<'a>>,
    ) {
        let visible: Vec<&'a Node> = nodes.iter().filter(|n| self.shows(n)).collect();
        for (i, n) in visible.iter().copied().enumerate() {
            let last = i + 1 == visible.len();
            let (branch, next_indent) = match parent {
                None => ("", String::new()),
                Some(_) => (
                    if last { "└─ " } else { "├─ " },
                    format!("{indent}{}", if last { "   " } else { "│  " }),
                ),
            };
            let collapsed = !n.children.is_empty() && self.collapsed.contains(&n.id);
            out.push(Row {
                node: n,
                parent,
                prefix: format!("{indent}{branch}"),
                collapsed,
                hidden: if collapsed {
                    self.count_shown(&n.children)
                } else {
                    0
                },
            });
            if !collapsed {
                self.push_rows(&n.children, Some(&n.id), &next_indent, out);
            }
        }
    }

    fn shows(&self, n: &Node) -> bool {
        !self.active_only || is_active(n)
    }

    fn count_shown(&self, nodes: &[Node]) -> usize {
        nodes
            .iter()
            .filter(|n| self.shows(n))
            .map(|n| 1 + self.count_shown(&n.children))
            .sum()
    }

    /// 선택된 행의 위치. 선택이 없거나 보이지 않으면 0.
    pub fn selected_index(&self, rows: &[Row]) -> usize {
        self.selected
            .as_deref()
            .and_then(|id| rows.iter().position(|r| r.node.id == id))
            .unwrap_or(0)
    }

    /// 선택한 노드가 속한 세션.
    pub fn selected_session(&self) -> Option<&Node> {
        let id = self.selected.as_deref()?;
        self.snapshot
            .sessions
            .iter()
            .find(|s| s.id == id || find(&s.children, id).is_some())
    }

    pub fn selected_node(&self) -> Option<&Node> {
        let id = self.selected.as_deref()?;
        find(&self.snapshot.sessions, id)
    }

    /// 상세 패널에 이 노드의 PR 목록을 펼쳐 두었는지.
    pub fn prs_open(&self, n: &Node) -> bool {
        self.prs_open.contains(&n.id)
    }

    /// 상세 패널에 보이는데 아직 제목을 모르는 PR. 물어본 것은 잠시 다시 돌려주지 않는다.
    pub fn titles_to_ask(&mut self, now: Instant) -> Vec<String> {
        let Some(n) = self.selected_node() else {
            return Vec::new();
        };
        if n.prs.len() > PR_ROWS && !self.prs_open(n) {
            return Vec::new();
        }
        let waiting = |u: &String| {
            self.titles_asked
                .get(u)
                .is_some_and(|t| now.saturating_duration_since(*t) < TITLE_RETRY)
        };
        let ask: Vec<String> = n
            .prs
            .iter()
            .filter(|u| !matches!(self.pr_titles.get(*u), Some(Some(_))) && !waiting(u))
            .cloned()
            .collect();
        self.titles_asked
            .extend(ask.iter().map(|u| (u.clone(), now)));
        ask
    }

    /// 물어본 PR의 답을 반영한다. 답에 없는 PR은 읽지 못한 것으로 둔다.
    pub fn apply_titles(&mut self, asked: Vec<String>, mut answer: PrAnswer) {
        for url in asked {
            let title = answer.remove(&url);
            self.pr_titles.insert(url, title);
        }
    }

    /// 선택한 노드의 PR 목록을 펼치거나 접는다. 접을 만큼 많지 않으면 그대로 둔다.
    fn toggle_prs(&mut self) {
        let Some(n) = self.selected_node().filter(|n| n.prs.len() > PR_ROWS) else {
            return;
        };
        let id = n.id.clone();
        if !self.prs_open.remove(&id) {
            self.prs_open.insert(id);
        }
    }

    pub fn show_conversation(&mut self, title: String, entries: Result<Vec<Entry>, String>) {
        self.conversation = Some(Conversation {
            title,
            entries,
            scroll: Cell::new(0),
            page: Cell::new(10),
            at_end: Cell::new(false),
            search: Search::default(),
            lines: RefCell::new(None),
        });
    }

    /// 열어 둔 대화에 새로 읽은 내용을 반영한다.
    pub fn update_conversation(&mut self, change: Change) {
        let Some(c) = &mut self.conversation else {
            return;
        };
        match (change, &mut c.entries) {
            (Change::Same, _) => return,
            (Change::Appended(new), Ok(entries)) => entries.extend(new),
            (Change::Appended(es) | Change::Reset(es), entries) => *entries = Ok(es),
        }
        c.lines.take();
        if c.at_end.get() {
            c.scroll.set(usize::MAX);
        }
    }

    /// 글자 키를 검색어로 받아야 하는지.
    pub fn typing(&self) -> bool {
        self.conversation.as_ref().is_some_and(|c| c.search.typing)
    }

    fn conversation_key(&mut self, key: Key) {
        let Some(c) = &mut self.conversation else {
            return;
        };
        if c.search.typing {
            match key {
                Key::Char(ch) => c.search.query.push(ch),
                Key::Backspace => {
                    c.search.query.pop();
                }
                Key::Open => {
                    c.search.typing = false;
                    return;
                }
                Key::Quit => c.search = Search::default(),
                _ => return,
            }
            c.search.jump.set(Jump::First);
            return;
        }
        let searching = !c.search.query.is_empty();
        match key {
            Key::Search => {
                c.search = Search {
                    typing: true,
                    from: c.scroll.get(),
                    ..Search::default()
                };
                return;
            }
            // 대화 보기에서 n은 다음 일치다
            Key::ToggleNotify | Key::Open if searching => {
                c.search.jump.set(Jump::Next);
                return;
            }
            Key::SearchPrev if searching => {
                c.search.jump.set(Jump::Prev);
                return;
            }
            Key::Quit if searching => {
                c.search = Search::default();
                return;
            }
            _ => {}
        }
        let (s, page) = (c.scroll.get(), c.page.get().max(1));
        let next = match key {
            Key::Up => s.saturating_sub(1),
            Key::Down => s + 1,
            Key::PageUp => s.saturating_sub(page),
            Key::PageDown => s + page,
            Key::Home => 0,
            Key::End => usize::MAX,
            Key::Quit | Key::Open | Key::Left => {
                self.conversation = None;
                return;
            }
            _ => s,
        };
        c.scroll.set(next);
    }

    /// 상세로 옮겨 온 동안의 이동 키. 처리했으면 true, 나머지 단축키는 그대로 먹는다.
    fn detail_key(&mut self, key: Key) -> bool {
        let (s, page) = (self.detail.scroll.get(), self.detail.page.get().max(1));
        self.detail.scroll.set(match key {
            Key::Up => s.saturating_sub(1),
            Key::Down => s + 1,
            Key::PageUp => s.saturating_sub(page),
            Key::PageDown => s + page,
            Key::Home => 0,
            // 그릴 때 줄 수에 맞춘다
            Key::End => usize::MAX,
            Key::Quit => {
                self.detail.focused = false;
                return true;
            }
            // 보이지 않는 트리의 선택이 움직이지 않게 한다
            Key::Left | Key::Right | Key::Fold => s,
            _ => return false,
        });
        true
    }

    fn help_key(&mut self, key: Key) {
        let s = self.help_scroll.get();
        self.help_scroll.set(match key {
            Key::Up => s.saturating_sub(1),
            Key::Down => s + 1,
            Key::PageUp => s.saturating_sub(10),
            Key::PageDown => s + 10,
            Key::Home => 0,
            // 그릴 때 줄 수에 맞춘다
            Key::End => usize::MAX,
            Key::Help | Key::Quit | Key::Open => {
                self.help = false;
                return;
            }
            _ => s,
        });
    }

    fn language_key(&mut self, at: usize, key: Key) {
        self.language_menu = match key {
            Key::Up => Some(at.saturating_sub(1)),
            Key::Down => Some((at + 1).min(Lang::ALL.len() - 1)),
            Key::Open => {
                if let Some(lang) = Lang::ALL.get(at) {
                    self.choose_language(*lang);
                }
                None
            }
            Key::Language | Key::Quit => None,
            _ => Some(at),
        };
    }

    /// 화면 언어를 바로 바꾸고 저장한다. 저장하지 못해도 이번 실행에서는 바뀐 언어를 쓴다.
    fn choose_language(&mut self, lang: Lang) {
        i18n::set_current(lang);
        self.language_chosen = true;
        let saved = match &self.language_dir {
            Some(dir) => i18n::save(dir, lang),
            None => Err(io::ErrorKind::NotFound.into()),
        };
        self.language_error = saved
            .err()
            .map(|e| i18n::fill("error.save_language", &[("reason", &e)]));
    }

    pub fn handle_key(&mut self, key: Key) {
        // 저장 오류가 다른 오류를 계속 가리지 않게 한 번 보여주고 지운다
        self.language_error = None;
        if key == Key::ForceQuit {
            self.quit = true;
            return;
        }
        if self.help {
            self.help_key(key);
            return;
        }
        if let Some(at) = self.language_menu {
            self.language_key(at, key);
            return;
        }
        if key == Key::Help {
            self.help = true;
            self.help_scroll.set(0);
            return;
        }
        if self.conversation.is_some() {
            self.conversation_key(key);
            return;
        }
        if key == Key::Language {
            self.language_menu = Lang::ALL.iter().position(|l| *l == i18n::current());
            return;
        }
        if key == Key::Open {
            self.open_request = self.selected.clone();
            return;
        }
        if key == Key::SwitchPane {
            self.detail.focused = !self.detail.focused;
            return;
        }
        if self.detail.focused && self.detail_key(key) {
            return;
        }
        if key == Key::Quit {
            self.quit = true;
            return;
        }
        if key == Key::CheckUpdate {
            if !matches!(self.update, UpdateState::Installing(_)) {
                self.check_request = true;
                self.update = UpdateState::Checking;
            }
            return;
        }
        if key == Key::Update {
            if let UpdateState::Available(rel) | UpdateState::Failed(rel, _) = &self.update {
                let rel = rel.clone();
                self.install_request = Some(rel.clone());
                self.update = UpdateState::Installing(rel);
            }
            return;
        }
        if key == Key::CycleView {
            self.view = self.view.next();
            return;
        }
        if matches!(key, Key::ToggleNotify | Key::SearchPrev) {
            self.notify = !self.notify;
            return;
        }
        if key == Key::ToggleProjects {
            self.projects_request = true;
            return;
        }
        if key == Key::TogglePrs {
            self.toggle_prs();
            return;
        }
        if key == Key::ToggleActive {
            self.active_only = !self.active_only;
            self.fix_selection();
            return;
        }
        let rows = self.rows();
        if rows.is_empty() {
            return;
        }
        let idx = self.selected_index(&rows);
        let row = &rows[idx];
        // 필터를 통과해 화면에 보이는 첫 자식 (펼쳐져 있으면 바로 다음 행)
        let first_child = rows
            .get(idx + 1)
            .filter(|r| r.parent == Some(row.node.id.as_str()))
            .map(|r| r.node.id.clone());
        if self.view == View::TopDown {
            let next = match key {
                Key::Up => row.parent.map(str::to_owned),
                Key::Down => first_child,
                Key::Left | Key::Right => beside(&rows, idx, key == Key::Right),
                Key::Fold => {
                    let (id, open) = (row.node.id.clone(), first_child.is_some());
                    drop(rows);
                    if open {
                        self.collapsed.insert(id);
                    } else {
                        self.collapsed.remove(&id);
                    }
                    return;
                }
                _ => None,
            };
            if next.is_some() {
                self.selected = next;
            }
            return;
        }
        let next = match key {
            Key::Up => idx.checked_sub(1).map(|i| rows[i].node.id.clone()),
            Key::Down => rows.get(idx + 1).map(|r| r.node.id.clone()),
            Key::Left => {
                if first_child.is_some() {
                    let id = row.node.id.clone();
                    drop(rows);
                    self.collapsed.insert(id);
                    return;
                }
                row.parent.map(str::to_owned)
            }
            Key::Right => {
                if row.collapsed {
                    let id = row.node.id.clone();
                    drop(rows);
                    self.collapsed.remove(&id);
                    return;
                }
                first_child
            }
            _ => None,
        };
        if let Some(id) = next {
            self.selected = Some(id);
        }
    }

    /// 업데이트 스레드의 소식을 반영한다. 설치가 끝나면 다시 실행하도록 종료한다.
    pub fn apply_update(&mut self, msg: update::Msg, kind: update::InstallKind) {
        match msg {
            update::Msg::Available(rel) => {
                // 설치 중에는 상태를 덮어쓰지 않는다
                if matches!(self.update, UpdateState::Installing(_)) {
                    return;
                }
                self.update = match kind {
                    update::InstallKind::SelfReplace | update::InstallKind::AppInstaller => {
                        UpdateState::Available(rel)
                    }
                    update::InstallKind::Manual => UpdateState::Manual(rel.version),
                    update::InstallKind::AppBundle => UpdateState::InApp(rel.version),
                };
            }
            update::Msg::UpToDate => {
                if self.update == UpdateState::Checking {
                    self.update = UpdateState::UpToDate(Instant::now());
                }
            }
            update::Msg::CheckFailed(e) => {
                if self.update == UpdateState::Checking {
                    self.update = UpdateState::CheckFailed(e);
                }
            }
            update::Msg::Installed(_) => {
                self.restart = true;
                self.quit = true;
            }
            update::Msg::Failed(e) => {
                if let Some(rel) = self.last_release() {
                    self.update = UpdateState::Failed(rel, e);
                }
            }
        }
    }

    fn last_release(&self) -> Option<Release> {
        match &self.update {
            UpdateState::Available(r) | UpdateState::Installing(r) | UpdateState::Failed(r, _) => {
                Some(r.clone())
            }
            _ => None,
        }
    }

    /// core 이벤트를 반영한다. 새 노드는 강조하고, 선택은 유지한다.
    pub fn apply(&mut self, ev: &Event, now: Instant) {
        if let Event::NodeAdded { node, .. } = ev
            && find(&self.snapshot.sessions, &node.id).is_none()
        {
            self.flash.insert(node.id.clone(), now);
        }
        if self.notify
            && let Event::NodeUpdated { node } = ev
            && node.waiting
            && find(&self.snapshot.sessions, &node.id)
                .is_some_and(|old| old.status == Status::Running && !old.waiting)
        {
            self.bell_request = true;
        }
        self.snapshot.apply(ev);
        self.flash.retain(|_, t| now.duration_since(*t) < FLASH);
        if self.selected.is_none() {
            self.selected = self.snapshot.sessions.first().map(|n| n.id.clone());
        }
        self.fix_selection();
    }

    /// 선택 노드가 보이지 않으면 가장 가까운 보이는 조상으로, 없으면 첫 행으로 옮긴다.
    fn fix_selection(&mut self) {
        self.reveal_selected();
        let visible: Vec<String> = self.rows().iter().map(|r| r.node.id.clone()).collect();
        if let Some(id) = self.selected.as_deref()
            && visible.iter().any(|v| v == id)
        {
            return;
        }
        let fallback = self
            .selected
            .as_deref()
            .and_then(|id| ancestors(&self.snapshot.sessions, id))
            .and_then(|path| path.into_iter().rev().find(|a| visible.contains(a)))
            .or_else(|| visible.first().cloned());
        self.selected = fallback;
    }

    /// 선택된 노드가 접힌 조상 아래로 들어가 보이지 않게 되면 조상을 펼친다.
    fn reveal_selected(&mut self) {
        let Some(id) = self.selected.as_deref() else {
            return;
        };
        let Some(path) = ancestors(&self.snapshot.sessions, id) else {
            return;
        };
        for a in path {
            self.collapsed.remove(&a);
        }
    }

    pub fn is_flashing(&self, id: &str, now: Instant) -> bool {
        self.flash
            .get(id)
            .is_some_and(|t| now.saturating_duration_since(*t) < FLASH)
    }
}

/// 같은 깊이에서 바로 옆에 있는 노드. 전위 순회에서 같은 깊이끼리는 왼쪽부터 나온다.
fn beside(rows: &[Row], idx: usize, right: bool) -> Option<String> {
    let mut depth: Vec<usize> = Vec::with_capacity(rows.len());
    let mut index: HashMap<&str, usize> = HashMap::new();
    for (i, r) in rows.iter().enumerate() {
        let parent = r.parent.and_then(|p| index.get(p));
        depth.push(parent.map_or(0, |&p| depth[p] + 1));
        index.insert(&r.node.id, i);
    }
    let same = |i: &usize| depth[*i] == depth[idx];
    let found = if right {
        (idx + 1..rows.len()).find(same)
    } else {
        (0..idx).rev().find(same)
    };
    found.map(|i| rows[i].node.id.clone())
}

/// 실행 중이거나 실행 중인 자손이 있는 노드.
pub fn is_active(n: &Node) -> bool {
    n.status == Status::Running || n.children.iter().any(is_active)
}

/// 이전 스크롤 위치를 유지하면서 선택 행이 창 안에 들어오게 하는 새 위치.
pub fn scroll_offset(prev: usize, sel: usize, len: usize, h: usize) -> usize {
    if h == 0 {
        return 0;
    }
    let off = if sel < prev {
        sel
    } else if sel >= prev + h {
        sel + 1 - h
    } else {
        prev
    };
    off.min(len.saturating_sub(h))
}

/// `id` 노드의 조상 id 목록(루트부터). 노드가 없으면 None.
fn ancestors(nodes: &[Node], id: &str) -> Option<Vec<String>> {
    for n in nodes {
        if n.id == id {
            return Some(Vec::new());
        }
        if let Some(mut path) = ancestors(&n.children, id) {
            path.insert(0, n.id.clone());
            return Some(path);
        }
    }
    None
}

fn find<'a>(nodes: &'a [Node], id: &str) -> Option<&'a Node> {
    nodes.iter().find_map(|n| {
        if n.id == id {
            Some(n)
        } else {
            find(&n.children, id)
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use agentree_core::NodeKind;

    fn node(id: &str, kind: NodeKind, children: Vec<Node>) -> Node {
        let mut n = Node::new(id, kind);
        n.children = children;
        n
    }

    /// s1 ─┬ a1 ── a2
    ///     └ a3
    /// s2
    fn sample() -> App {
        let a1 = node(
            "a1",
            NodeKind::Subagent,
            vec![node("a2", NodeKind::Subagent, vec![])],
        );
        let a3 = node("a3", NodeKind::Subagent, vec![]);
        let s1 = node("s1", NodeKind::Session, vec![a1, a3]);
        let s2 = node("s2", NodeKind::Session, vec![]);
        App::new(
            "C:\\proj",
            Snapshot {
                sessions: vec![s1, s2],
                warnings: 0,
            },
            false,
        )
    }

    fn ids(app: &App) -> Vec<String> {
        app.rows().iter().map(|r| r.node.id.clone()).collect()
    }

    fn selected(app: &App) -> String {
        app.selected_node().unwrap().id.clone()
    }

    #[test]
    fn bell_rings_once_when_a_working_session_starts_waiting() {
        use agentree_core::NodeKind;
        let mut s = Node::new("s", NodeKind::Session);
        s.status = Status::Running;
        let snap = Snapshot {
            sessions: vec![s.clone()],
            warnings: 0,
        };
        let mut app = App::new("p", snap, false);
        let mut send = |app: &mut App, waiting: bool| {
            s.waiting = waiting;
            app.apply(&Event::NodeUpdated { node: s.clone() }, Instant::now());
            std::mem::take(&mut app.bell_request)
        };
        // 기본은 꺼짐
        assert!(!send(&mut app, true));
        assert!(!send(&mut app, false));
        app.handle_key(Key::ToggleNotify);
        assert!(send(&mut app, true));
        assert!(!send(&mut app, true));
        assert!(!send(&mut app, false));
        assert!(send(&mut app, true));
        // Unix 터미널은 Caps Lock을 켠 n을 Shift+n으로 알린다
        app.handle_key(Key::SearchPrev);
        assert!(!app.notify);
    }

    #[test]
    fn rows_have_tree_prefixes_like_dump() {
        let app = sample();
        let rows = app.rows();
        let got: Vec<(&str, &str)> = rows
            .iter()
            .map(|r| (r.node.id.as_str(), r.prefix.as_str()))
            .collect();
        assert_eq!(
            got,
            [
                ("s1", ""),
                ("a1", "├─ "),
                ("a2", "│  └─ "),
                ("a3", "└─ "),
                ("s2", "")
            ]
        );
        assert_eq!(rows[2].parent, Some("a1"));
        assert_eq!(rows[0].parent, None);
    }

    #[test]
    fn starts_on_first_session_and_moves_with_clamping() {
        let mut app = sample();
        assert_eq!(selected(&app), "s1");
        app.handle_key(Key::Up);
        assert_eq!(selected(&app), "s1");
        for _ in 0..10 {
            app.handle_key(Key::Down);
        }
        assert_eq!(selected(&app), "s2");
        app.handle_key(Key::Up);
        assert_eq!(selected(&app), "a3");
    }

    #[test]
    fn left_collapses_then_goes_to_parent_right_expands_then_enters() {
        let mut app = sample();
        app.handle_key(Key::Down); // a1
        app.handle_key(Key::Left); // a1 접기
        assert_eq!(ids(&app), ["s1", "a1", "a3", "s2"]);
        let rows = app.rows();
        assert!(rows[1].collapsed);
        assert_eq!(rows[1].hidden, 1);
        app.handle_key(Key::Left); // 부모 s1로
        assert_eq!(selected(&app), "s1");
        app.handle_key(Key::Down); // a1
        app.handle_key(Key::Right); // 펼치기
        assert_eq!(ids(&app), ["s1", "a1", "a2", "a3", "s2"]);
        app.handle_key(Key::Right); // 첫 자식으로
        assert_eq!(selected(&app), "a2");
        app.handle_key(Key::Right); // 자식 없음: 그대로
        assert_eq!(selected(&app), "a2");
    }

    #[test]
    fn scroll_offset_keeps_window_until_selection_leaves_it() {
        // 창 안에서 이동: 그대로
        assert_eq!(scroll_offset(5, 7, 100, 5), 5);
        assert_eq!(scroll_offset(5, 5, 100, 5), 5);
        assert_eq!(scroll_offset(5, 9, 100, 5), 5);
        // 아래로 벗어남: 선택이 마지막 줄
        assert_eq!(scroll_offset(5, 10, 100, 5), 6);
        // 위로 벗어남: 선택이 첫 줄
        assert_eq!(scroll_offset(5, 3, 100, 5), 3);
        // 목록이 줄어들면 클램프
        assert_eq!(scroll_offset(20, 8, 10, 5), 5);
        assert_eq!(scroll_offset(8, 9, 10, 5), 5);
        // 높이 0
        assert_eq!(scroll_offset(3, 3, 10, 0), 0);
    }

    fn release(v: &str) -> Release {
        Release {
            version: v.into(),
            url: "u".into(),
            signature: "s".into(),
        }
    }

    #[test]
    fn update_key_installs_and_retries_after_failure() {
        use crate::update::{InstallKind, Msg};
        let mut app = sample();
        // 알림 전에는 u가 아무것도 하지 않는다
        app.handle_key(Key::Update);
        assert_eq!(app.install_request, None);

        app.apply_update(Msg::Available(release("0.4.0")), InstallKind::SelfReplace);
        app.handle_key(Key::Update);
        assert_eq!(app.install_request.take(), Some(release("0.4.0")));
        assert_eq!(app.update, UpdateState::Installing(release("0.4.0")));
        // 설치 중에 다시 확인된 소식은 무시한다
        app.apply_update(Msg::Available(release("0.4.0")), InstallKind::SelfReplace);
        assert_eq!(app.update, UpdateState::Installing(release("0.4.0")));

        app.apply_update(Msg::Failed("받기 실패".into()), InstallKind::SelfReplace);
        assert_eq!(
            app.update,
            UpdateState::Failed(release("0.4.0"), "받기 실패".into())
        );
        app.handle_key(Key::Update);
        assert_eq!(app.install_request.take(), Some(release("0.4.0")));

        app.apply_update(Msg::Installed("0.4.0".into()), InstallKind::SelfReplace);
        assert!(app.quit && app.restart);
    }

    #[test]
    fn check_key_requests_check_and_shows_result() {
        use crate::update::{InstallKind, Msg};
        let mut app = sample();
        app.handle_key(Key::CheckUpdate);
        assert!(app.check_request);
        assert_eq!(app.update, UpdateState::Checking);
        app.apply_update(Msg::UpToDate, InstallKind::SelfReplace);
        assert!(matches!(app.update, UpdateState::UpToDate(_)));

        app.handle_key(Key::CheckUpdate);
        app.apply_update(
            Msg::CheckFailed("오프라인".into()),
            InstallKind::SelfReplace,
        );
        assert_eq!(app.update, UpdateState::CheckFailed("오프라인".into()));

        app.handle_key(Key::CheckUpdate);
        app.apply_update(Msg::Available(release("0.4.0")), InstallKind::SelfReplace);
        assert_eq!(app.update, UpdateState::Available(release("0.4.0")));

        // 설치 중에는 확인하지 않는다
        app.handle_key(Key::Update);
        app.check_request = false;
        app.handle_key(Key::CheckUpdate);
        assert!(!app.check_request);
        assert_eq!(app.update, UpdateState::Installing(release("0.4.0")));
    }

    #[test]
    fn package_install_only_notifies() {
        use crate::update::{InstallKind, Msg};
        let mut app = sample();
        app.apply_update(Msg::Available(release("0.4.0")), InstallKind::Manual);
        assert_eq!(app.update, UpdateState::Manual("0.4.0".into()));
        app.handle_key(Key::Update);
        assert_eq!(app.install_request, None);

        app.apply_update(Msg::Available(release("0.5.0")), InstallKind::AppBundle);
        assert_eq!(app.update, UpdateState::InApp("0.5.0".into()));
        app.handle_key(Key::Update);
        assert_eq!(app.install_request, None);
    }

    #[test]
    fn topdown_keys_follow_the_picture() {
        let mut app = mixed(false);
        app.handle_key(Key::Fold); // 다른 보기에서는 아무 일도 없다
        assert_eq!(ids(&app).len(), 7);
        app.handle_key(Key::CycleView);
        assert_eq!(app.view, View::TopDown);

        app.handle_key(Key::Up); // 부모 없음
        assert_eq!(selected(&app), "s1");
        app.handle_key(Key::Down);
        assert_eq!(selected(&app), "a1");
        app.handle_key(Key::Right); // 사이에 a2가 있어도 같은 깊이로
        assert_eq!(selected(&app), "a3");
        app.handle_key(Key::Right); // 다른 세션의 같은 깊이
        assert_eq!(selected(&app), "b1");
        app.handle_key(Key::Right);
        assert_eq!(selected(&app), "b1");
        app.handle_key(Key::Up);
        assert_eq!(selected(&app), "s3");
        app.handle_key(Key::Left);
        assert_eq!(selected(&app), "s2");
        app.handle_key(Key::Down); // 자식 없음
        assert_eq!(selected(&app), "s2");
        app.handle_key(Key::Left);
        assert_eq!(selected(&app), "s1");

        app.handle_key(Key::Fold);
        assert_eq!(ids(&app), ["s1", "s2", "s3", "b1"]);
        app.handle_key(Key::Down); // 접혀 있으면 내려가지 않는다
        assert_eq!(selected(&app), "s1");
        app.handle_key(Key::Fold);
        assert_eq!(ids(&app).len(), 7);
    }

    #[test]
    fn topdown_fold_ignores_children_hidden_by_filter() {
        use agentree_core::Status::*;
        let d = with_status(node("d", NodeKind::Subagent, vec![]), Done);
        let s = with_status(node("s", NodeKind::Session, vec![d]), Running);
        let mut app = App::new(
            "p",
            Snapshot {
                sessions: vec![s],
                warnings: 0,
            },
            true,
        );
        app.handle_key(Key::CycleView);
        app.handle_key(Key::Fold);
        assert!(app.rows().iter().all(|r| !r.collapsed));
    }

    #[test]
    fn quit_key_sets_flag() {
        let mut app = sample();
        app.handle_key(Key::Quit);
        assert!(app.quit);
    }

    #[test]
    fn added_node_flashes_and_selection_is_kept() {
        let mut app = sample();
        app.handle_key(Key::Down); // a1
        let t = Instant::now();
        let ev = Event::NodeAdded {
            parent: Some("s2".into()),
            node: Node::new("b1", NodeKind::Subagent),
        };
        app.apply(&ev, t);
        assert_eq!(selected(&app), "a1");
        assert!(app.is_flashing("b1", t + Duration::from_millis(100)));
        assert!(!app.is_flashing("b1", t + FLASH + Duration::from_millis(1)));
        assert!(!app.is_flashing("a1", t));

        // 이미 있는 노드의 이동(NodeAdded 재전송)은 강조하지 않는다
        let moved = Event::NodeAdded {
            parent: Some("s2".into()),
            node: Node::new("a3", NodeKind::Subagent),
        };
        app.apply(&moved, t);
        assert!(!app.is_flashing("a3", t));
    }

    #[test]
    fn selection_is_revealed_when_moved_under_collapsed_node() {
        let mut app = sample();
        app.handle_key(Key::Down); // a1
        app.handle_key(Key::Left); // a1 접기
        app.handle_key(Key::Down); // a3
        assert_eq!(selected(&app), "a3");
        // a3가 접힌 a1 아래로 이동
        let moved = Event::NodeAdded {
            parent: Some("a1".into()),
            node: Node::new("a3", NodeKind::Subagent),
        };
        app.apply(&moved, Instant::now());
        assert_eq!(selected(&app), "a3");
        assert!(ids(&app).contains(&"a3".to_string()), "{:?}", ids(&app));
    }

    #[test]
    fn empty_app_selects_first_session_when_it_arrives() {
        let mut app = App::new("C:\\proj", Snapshot::default(), false);
        assert!(app.selected_node().is_none());
        app.handle_key(Key::Down); // 빈 상태에서도 패닉 없음
        let ev = Event::NodeAdded {
            parent: None,
            node: Node::new("s1", NodeKind::Session),
        };
        app.apply(&ev, Instant::now());
        assert_eq!(selected(&app), "s1");
    }

    /// s(Running) ─┬ d(Done)
    ///             └ r(Running)
    #[test]
    fn keys_skip_children_hidden_by_active_filter() {
        use agentree_core::Status::*;
        let d = with_status(node("d", NodeKind::Subagent, vec![]), Done);
        let r = with_status(node("r", NodeKind::Subagent, vec![]), Running);
        let s = with_status(node("s", NodeKind::Session, vec![d, r]), Running);
        let mut app = App::new(
            "p",
            Snapshot {
                sessions: vec![s],
                warnings: 0,
            },
            true,
        );
        app.handle_key(Key::Right);
        assert_eq!(selected(&app), "r");

        // 보이는 자식이 없으면 접지 않고 부모로 이동한다
        let d = with_status(node("d", NodeKind::Subagent, vec![]), Done);
        let s2 = with_status(node("s2", NodeKind::Session, vec![]), Running);
        let s = with_status(node("s", NodeKind::Session, vec![d]), Running);
        let mut app = App::new(
            "p",
            Snapshot {
                sessions: vec![s, s2],
                warnings: 0,
            },
            true,
        );
        app.handle_key(Key::Left);
        assert_eq!(ids(&app), ["s", "s2"]);
        assert!(app.rows().iter().all(|r| !r.collapsed));
    }

    fn with_status(mut n: Node, s: Status) -> Node {
        n.status = s;
        n
    }

    /// s1(Ended) ─┬ a1(Done) ── a2(Running)
    ///            └ a3(Done)
    /// s2(Running)
    /// s3(Ended) ── b1(Done)
    fn mixed(active_only: bool) -> App {
        use agentree_core::Status::*;
        let a2 = with_status(node("a2", NodeKind::Subagent, vec![]), Running);
        let a1 = with_status(node("a1", NodeKind::Subagent, vec![a2]), Done);
        let a3 = with_status(node("a3", NodeKind::Subagent, vec![]), Done);
        let s1 = with_status(node("s1", NodeKind::Session, vec![a1, a3]), Ended);
        let s2 = with_status(node("s2", NodeKind::Session, vec![]), Running);
        let b1 = with_status(node("b1", NodeKind::Subagent, vec![]), Done);
        let s3 = with_status(node("s3", NodeKind::Session, vec![b1]), Ended);
        App::new(
            "p",
            Snapshot {
                sessions: vec![s1, s2, s3],
                warnings: 0,
            },
            active_only,
        )
    }

    #[test]
    fn active_only_keeps_running_nodes_and_their_ancestors() {
        let app = mixed(true);
        let rows = app.rows();
        let got: Vec<(&str, &str)> = rows
            .iter()
            .map(|r| (r.node.id.as_str(), r.prefix.as_str()))
            .collect();
        // a3, s3, b1은 숨고, a1은 실행 중인 a2를 잇기 위해 남는다. a1은 이제 마지막 형제다.
        assert_eq!(
            got,
            [("s1", ""), ("a1", "└─ "), ("a2", "   └─ "), ("s2", "")]
        );
        assert_eq!(selected(&app), "s1");
    }

    #[test]
    fn toggle_switches_between_active_and_all() {
        let mut app = mixed(true);
        app.handle_key(Key::ToggleActive);
        assert!(!app.active_only);
        assert_eq!(ids(&app), ["s1", "a1", "a2", "a3", "s2", "s3", "b1"]);
        app.handle_key(Key::ToggleActive);
        assert!(app.active_only);
        assert_eq!(ids(&app), ["s1", "a1", "a2", "s2"]);
    }

    #[test]
    fn hidden_selection_moves_to_nearest_visible_ancestor_or_first_row() {
        let mut app = mixed(false);
        // a3 선택 후 활성만: a3은 숨고 부모 s1이 보이므로 s1로
        for _ in 0..3 {
            app.handle_key(Key::Down);
        }
        assert_eq!(selected(&app), "a3");
        app.handle_key(Key::ToggleActive);
        assert_eq!(selected(&app), "s1");

        // b1 선택 후 활성만: 조상 s3도 숨으므로 첫 행으로
        app.handle_key(Key::ToggleActive);
        for _ in 0..10 {
            app.handle_key(Key::Down);
        }
        assert_eq!(selected(&app), "b1");
        app.handle_key(Key::ToggleActive);
        assert_eq!(selected(&app), "s1");
    }

    #[test]
    fn finished_selected_node_falls_back_after_update() {
        let mut app = mixed(true);
        app.handle_key(Key::Down);
        app.handle_key(Key::Down);
        assert_eq!(selected(&app), "a2");
        let mut done = Node::new("a2", NodeKind::Subagent);
        done.status = Status::Done;
        app.apply(&Event::NodeUpdated { node: done }, Instant::now());
        // s1 가지 전체가 비활성이 되므로 s2만 남는다
        assert_eq!(ids(&app), ["s2"]);
        assert_eq!(selected(&app), "s2");
    }

    #[test]
    fn new_app_in_active_mode_selects_first_visible_row() {
        let app = mixed(true);
        assert_eq!(selected(&app), "s1");
        let mut only_ended = Node::new("x", NodeKind::Session);
        only_ended.status = Status::Ended;
        let empty = App::new(
            "p",
            Snapshot {
                sessions: vec![only_ended],
                warnings: 0,
            },
            true,
        );
        assert!(empty.rows().is_empty());
        assert!(empty.selected_node().is_none());
    }

    // 언어는 프로세스 전체에 하나라서 여기서는 한국어만 고른다. 다른 언어로 바꾸는 것은
    // ui::tests가 별도 프로세스에서 확인한다.
    #[test]
    fn language_menu_moves_and_closes_without_choosing() {
        let mut app = sample();
        app.handle_key(Key::Language);
        assert_eq!(app.language_menu, Some(0));
        app.handle_key(Key::Up);
        assert_eq!(app.language_menu, Some(0));
        for _ in 0..10 {
            app.handle_key(Key::Down);
        }
        assert_eq!(app.language_menu, Some(6));
        app.handle_key(Key::Up);
        assert_eq!(app.language_menu, Some(5));

        // 목록을 연 채 새 소식이 와도 그대로다
        let node = node("new", NodeKind::Session, vec![]);
        app.apply(&Event::NodeAdded { parent: None, node }, Instant::now());
        app.switch(false, Snapshot::default());
        assert_eq!(app.language_menu, Some(5));
        // 뒤의 화면은 키를 받지 않는다
        app.handle_key(Key::ToggleNotify);
        app.handle_key(Key::Help);
        assert!(!app.notify && !app.help);

        for close in [Key::Quit, Key::Language] {
            app.language_menu = Some(5);
            app.handle_key(close);
            assert_eq!(app.language_menu, None);
        }
        assert!(!app.quit);
        assert_eq!(i18n::current(), Lang::Ko);
        assert_eq!(app.language_error, None);
        assert!(!app.language_chosen);
        app.handle_key(Key::Language);
        app.handle_key(Key::ForceQuit);
        assert!(app.quit);
    }

    #[test]
    fn choosing_a_language_saves_it() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = sample();
        app.language_dir = Some(dir.path().join("Agentree"));
        app.handle_key(Key::Language);
        app.handle_key(Key::Open);
        assert_eq!((app.language_menu, &app.language_error), (None, &None));
        assert!(app.language_chosen);
        assert!(app.open_request.is_none());
        let saved = i18n::load_saved(&dir.path().join("Agentree"));
        assert_eq!(saved, Some(Lang::Ko));
    }

    #[test]
    fn a_language_that_cannot_be_saved_is_reported_until_the_next_key() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("file");
        std::fs::write(&file, "").unwrap();
        let mut app = sample();
        // 폴더를 만들 수 없는 자리, 그리고 설정 폴더를 모르는 컴퓨터
        for dir in [Some(file), None] {
            app.language_dir = dir;
            app.handle_key(Key::Language);
            app.handle_key(Key::Open);
            let error = app.language_error.as_deref().unwrap();
            assert!(error.starts_with("언어를 저장하지 못했습니다: "), "{error}");
            app.handle_key(Key::Down);
            assert_eq!(app.language_error, None);
        }
    }

    #[test]
    fn language_menu_does_not_open_over_a_conversation_or_help() {
        let mut app = sample();
        app.show_conversation("t".into(), Ok(Vec::new()));
        app.handle_key(Key::Language);
        assert_eq!(app.language_menu, None);
        // 찾는 중이면 g는 글자로 온다
        app.handle_key(Key::Search);
        app.handle_key(Key::Language);
        app.handle_key(Key::Char('g'));
        assert_eq!(app.language_menu, None);
        assert_eq!(app.conversation.as_ref().unwrap().search.query, "g");
        app.conversation = None;
        app.handle_key(Key::Help);
        app.handle_key(Key::Language);
        assert!(app.help && app.language_menu.is_none());
    }
}
