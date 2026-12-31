//! 키 하나를 App 상태에 반영한다.

use std::collections::HashMap;
use std::io;

use agentree_core::display::PR_ROWS;
use agentree_core::i18n::{self, Lang};

use super::{App, Row, UpdateState, View};
use crate::search::{Jump, Search};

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

/// 도움말에서 PageUp, PageDown으로 움직이는 줄 수.
const HELP_PAGE: usize = 10;

/// 트리에서 키 하나가 하는 일. 값은 노드 id다.
enum Step {
    Select(String),
    Collapse(String),
    Expand(String),
}

/// 스크롤 키를 누른 뒤의 위치. 넘친 값은 그릴 때 줄 수에 맞춘다. 스크롤 키가 아니면 None.
fn scrolled(key: Key, at: usize, page: usize) -> Option<usize> {
    let page = page.max(1);
    Some(match key {
        Key::Up => at.saturating_sub(1),
        Key::Down => at + 1,
        Key::PageUp => at.saturating_sub(page),
        Key::PageDown => at + page,
        Key::Home => 0,
        Key::End => usize::MAX,
        _ => return None,
    })
}

impl App {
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
        if matches!(key, Key::Quit | Key::Open | Key::Left) {
            self.conversation = None;
        } else if let Some(to) = scrolled(key, c.scroll.get(), c.page.get()) {
            c.scroll.set(to);
        }
    }

    /// 상세로 옮겨 온 동안의 이동 키. 처리했으면 true, 나머지 단축키는 그대로 먹는다.
    fn detail_key(&mut self, key: Key) -> bool {
        match key {
            Key::Quit => self.detail.focused = false,
            // 보이지 않는 트리의 선택이 움직이지 않게 한다
            Key::Left | Key::Right | Key::Fold => {}
            _ => {
                let pane = &self.detail;
                let Some(to) = scrolled(key, pane.scroll.get(), pane.page.get()) else {
                    return false;
                };
                pane.scroll.set(to);
            }
        }
        true
    }

    fn help_key(&mut self, key: Key) {
        if matches!(key, Key::Help | Key::Quit | Key::Open) {
            self.help = false;
        } else if let Some(to) = scrolled(key, self.help_scroll.get(), HELP_PAGE) {
            self.help_scroll.set(to);
        }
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
        self.main_key(key);
    }

    /// 위에 덮은 화면이 없을 때의 키.
    fn main_key(&mut self, key: Key) {
        if self.detail.focused && self.detail_key(key) {
            return;
        }
        match key {
            Key::Quit => self.quit = true,
            Key::Open => self.open_request = self.selected.clone(),
            Key::SwitchPane => self.detail.focused = !self.detail.focused,
            Key::Language => {
                self.language_menu = Lang::ALL.iter().position(|l| *l == i18n::current());
            }
            Key::CheckUpdate => self.check_update(),
            Key::Update => self.install_update(),
            Key::CycleView => self.view = self.view.next(),
            // Unix 터미널은 Caps Lock을 켠 n을 Shift+n으로 알린다
            Key::ToggleNotify | Key::SearchPrev => self.notify = !self.notify,
            Key::ToggleProjects => self.projects_request = true,
            Key::TogglePrs => self.toggle_prs(),
            Key::ToggleActive => {
                self.active_only = !self.active_only;
                self.fix_selection();
            }
            _ => match self.tree_step(key) {
                Some(Step::Select(id)) => self.selected = Some(id),
                Some(Step::Collapse(id)) => {
                    self.collapsed.insert(id);
                }
                Some(Step::Expand(id)) => {
                    self.collapsed.remove(&id);
                }
                None => {}
            },
        }
    }

    fn check_update(&mut self) {
        if !matches!(self.update, UpdateState::Installing(_)) {
            self.check_request = true;
            self.update = UpdateState::Checking;
        }
    }

    fn install_update(&mut self) {
        if let UpdateState::Available(rel) | UpdateState::Failed(rel, _) = &self.update {
            let rel = rel.clone();
            self.install_request = Some(rel.clone());
            self.update = UpdateState::Installing(rel);
        }
    }

    /// 트리에서 이 키가 하는 일. 옮길 곳이 없으면 None.
    fn tree_step(&self, key: Key) -> Option<Step> {
        let rows = self.rows();
        let idx = self.selected_index(&rows);
        let row = rows.get(idx)?;
        let id = |r: &Row| r.node.id.clone();
        let parent = || row.parent.map(str::to_owned);
        // 필터를 통과해 화면에 보이는 첫 자식 (펼쳐져 있으면 바로 다음 행)
        let first_child = rows
            .get(idx + 1)
            .filter(|r| r.parent == Some(row.node.id.as_str()))
            .map(id);
        let next = if self.view == View::TopDown {
            match key {
                Key::Up => parent(),
                Key::Down => first_child,
                Key::Left | Key::Right => beside(&rows, idx, key == Key::Right),
                Key::Fold if first_child.is_some() => return Some(Step::Collapse(id(row))),
                Key::Fold => return Some(Step::Expand(id(row))),
                _ => None,
            }
        } else {
            match key {
                Key::Up => idx.checked_sub(1).map(|i| id(&rows[i])),
                Key::Down => rows.get(idx + 1).map(id),
                Key::Left if first_child.is_some() => return Some(Step::Collapse(id(row))),
                Key::Left => parent(),
                Key::Right if row.collapsed => return Some(Step::Expand(id(row))),
                Key::Right => first_child,
                _ => None,
            }
        };
        next.map(Step::Select)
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
