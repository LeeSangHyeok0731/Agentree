use super::*;
use agentree_core::NodeKind;
use agentree_core::i18n::Lang;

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
