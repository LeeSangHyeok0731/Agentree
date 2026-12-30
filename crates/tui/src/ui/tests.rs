use std::time::Instant;

use agentree_core::conversation::{Entry, EntryKind};
use agentree_core::i18n::{self, Lang};
use agentree_core::stats::session_stats;
use agentree_core::{Cost, Node, NodeKind, Snapshot, Status};
use chrono::{DateTime, Duration, TimeZone, Utc};
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};

use super::boxes::blit;
use super::conversation::{RESULT_LINES, conversation_lines};
use super::detail::{LABELS, detail_lines, label_width, squeeze};
use super::help::SECTIONS;
use super::style::model_color;
use super::text::wrap_words;
use super::tree::summary_lines;
use super::*;
use crate::app::{Key, PrAnswer, PrTitles, View};

fn t0() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 12, 3, 10, 0, 0).unwrap()
}

fn sub(id: &str, model: &str, status: Status) -> Node {
    let mut n = Node::new(id, NodeKind::Subagent);
    n.model = Some(model.into());
    n.agent_type = Some("web-fetch".into());
    n.description = Some("문서 조회".into());
    n.status = status;
    n.started_at = Some(t0());
    n.last_active_at = Some(t0() + Duration::seconds(103));
    n
}

fn sample(warnings: usize) -> App {
    let mut s = Node::new("s1", NodeKind::Session);
    s.model = Some("claude-sonnet-5-5".into());
    s.model_history = vec!["claude-opus-5-5".into(), "claude-sonnet-5-5".into()];
    s.title = Some("설계 회의".into());
    s.status = Status::Running;
    s.started_at = Some(t0());
    let mut a1 = sub("a1", "claude-haiku-5-5", Status::Done);
    a1.children
        .push(sub("a2", "claude-haiku-5-5", Status::Running));
    s.children.push(a1);
    App::new(
        "C:\\proj",
        Snapshot {
            sessions: vec![s],
            warnings,
        },
        false,
    )
}

/// 화면을 줄 단위 문자열로. 한글은 폭 2칸이라 뒤 칸이 공백으로 채워지므로,
/// 한글 비교는 squash(공백 제거)로 한다.
fn draw(app: &App, w: u16, h: u16) -> Vec<String> {
    let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
    term.draw(|f| render(f, app, t0() + Duration::seconds(120), Instant::now()))
        .unwrap();
    let buf = term.backend().buffer().clone();
    (0..h)
        .map(|y| {
            (0..w)
                .map(|x| {
                    buf.cell((x, y))
                        .map(ratatui::buffer::Cell::symbol)
                        .unwrap_or("")
                })
                .collect()
        })
        .collect()
}

fn squash(lines: &[String]) -> String {
    lines.concat().replace(' ', "")
}

fn entry(kind: EntryKind, label: &str, text: &str, error: bool) -> Entry {
    Entry {
        at: None,
        kind,
        label: label.into(),
        text: text.into(),
        error,
        truncated: false,
    }
}

#[test]
fn tokens_show_own_and_subtree_totals() {
    let mut s = Node::new("s", NodeKind::Session);
    let texts = |n: &Node| -> Vec<String> {
        detail_lines(n, false, &PrTitles::new(), Utc::now(), 40)
            .0
            .iter()
            .map(ToString::to_string)
            .collect()
    };
    // 쓴 것이 없으면 줄이 없다
    assert!(!texts(&s).iter().any(|l| l.starts_with("토큰")));
    s.tokens.output = 1_500;
    let mut a = Node::new("a", NodeKind::Subagent);
    a.tokens.output = 500;
    s.children.push(a);
    let lines = texts(&s);
    let find = |label: &str| lines.iter().find(|l| l.starts_with(label)).unwrap();
    // 자신과 합계가 오른쪽에 맞춰 나란히 나온다
    assert!(find("토큰").ends_with("     자신     합계"));
    assert!(find("  출력").ends_with("     1.5k     2.0k"));
    assert!(!texts(&s.children[0]).concat().contains("합계"));
    assert!(!lines.concat().contains("컨텍스트"));
    s.context = Some(312_400);
    let with_context = texts(&s);
    let line = with_context.iter().find(|l| l.starts_with("  컨텍스트"));
    // 합계 칸은 비어 있다
    assert!(line.unwrap().ends_with("   312.4k         "));
    s.context = None;

    // 값이 아무리 길어도 줄 수는 그대로고 폭을 넘지 않는다
    let count = lines.len();
    s.title = Some("아주 긴 제목 ".repeat(20));
    s.project = Some(format!("C:\\{}\\api", "deep\\".repeat(30)));
    s.tokens.output = 123_456_789;
    s.activity.tools.insert("mcp_".repeat(30), 1_234_567);
    let long = detail_lines(&s, false, &PrTitles::new(), Utc::now(), 40).0;
    // 폴더 한 줄, 도구 묶음 세 줄(빈 줄 포함)
    assert_eq!(long.len(), count + 4);
    assert!(long.iter().all(|l| l.width() <= 40));
    assert!(long[1].to_string().ends_with("\\api"));
    assert_eq!(squeeze(long, 5).len(), count + 4 - 2);

    // 요약은 좁아도 잘리지 않게 줄을 나눈다
    let summary: Vec<String> = summary_lines(&session_stats(&s, Utc::now()), 20)
        .iter()
        .skip(3)
        .map(ToString::to_string)
        .collect();
    assert!(summary.len() > 1);
    assert!(summary.concat().contains("캐시 쓰기 0"));
}

#[test]
fn enter_opens_conversation_screen_and_esc_closes() {
    let mut app = sample(0);
    app.handle_key(Key::Open);
    assert_eq!(app.open_request.take().as_deref(), Some("s1"));
    let mut es = vec![
        entry(EntryKind::User, "", "파일 찾아줘", false),
        entry(EntryKind::Assistant, "", "찾아볼게요.", false),
        entry(EntryKind::ToolCall, "Bash", "ls -la", false),
        entry(EntryKind::ToolResult, "Bash", "권한 없음", true),
        entry(EntryKind::Hook, "PreToolUse:Bash", "실패: exit 127", true),
        entry(EntryKind::Interrupt, "", "사용자가 중단함", false),
    ];
    for i in 0..30 {
        es.push(entry(
            EntryKind::ToolResult,
            "Bash",
            &format!("줄{i}"),
            false,
        ));
    }
    app.show_conversation("설계 회의".into(), Ok(es));
    let screen = draw(&app, 60, 12);
    let all = squash(&screen);
    assert!(all.contains("대화·설계회의"), "{screen:#?}");
    assert!(all.contains("▶지시"));
    assert!(all.contains("⚙Bashls-la"));
    assert!(all.contains("⚠훅PreToolUse:Bash실패:exit127"));
    assert!(all.contains("?도움말"));
    assert!(!all.contains("상세"));

    // End는 마지막 화면으로, 범위를 넘지 않게 고쳐진다
    app.handle_key(Key::End);
    let screen = draw(&app, 60, 12);
    assert!(squash(&screen).contains("줄29"), "{screen:#?}");
    let top = app.conversation.as_ref().unwrap().scroll.get();
    app.handle_key(Key::Up);
    assert_eq!(app.conversation.as_ref().unwrap().scroll.get(), top - 1);

    app.handle_key(Key::Quit);
    assert!(app.conversation.is_none());
    assert!(!app.quit);
}

fn many(range: std::ops::Range<usize>) -> Vec<Entry> {
    range
        .map(|i| entry(EntryKind::User, "", &format!("내용 {i}"), false))
        .collect()
}

#[test]
fn all_projects_show_the_folder_of_each_session() {
    let mut app = sample(0);
    app.handle_key(Key::ToggleProjects);
    assert!(app.projects_request);
    assert_eq!(app.selected_project(), "C:\\proj");
    let mut snap = app.snapshot.clone();
    snap.sessions[0].project = Some("C:\\work\\api".into());
    app.switch(true, snap);
    assert_eq!(app.selected_project(), "C:\\work\\api");
    let s = squash(&draw(&app, 110, 14));
    assert!(s.contains("켜져있는모든프로젝트"), "{s}");
    assert!(s.contains("api·설계회의"), "{s}");
    assert!(s.contains("폴더C:\\work\\api"), "{s}");

    app.switch(true, Snapshot::default());
    assert!(squash(&draw(&app, 110, 14)).contains("켜져있는ClaudeCode가없습니다"));
}

#[test]
fn open_conversation_follows_new_entries_only_at_the_end() {
    use agentree_core::conversation::Change;
    let mut app = sample(0);
    app.show_conversation("x".into(), Ok(many(0..20)));
    draw(&app, 60, 12);
    app.update_conversation(Change::Appended(many(20..21)));
    draw(&app, 60, 12);
    assert_eq!(app.conversation.as_ref().unwrap().scroll.get(), 0);

    app.handle_key(Key::End);
    draw(&app, 60, 12);
    app.update_conversation(Change::Appended(many(21..22)));
    assert!(squash(&draw(&app, 60, 12)).contains("내용21"));

    app.update_conversation(Change::Reset(many(90..91)));
    let s = squash(&draw(&app, 60, 12));
    assert!(s.contains("내용90") && !s.contains("내용21"));
}

#[test]
fn search_jumps_between_matches_and_esc_clears_first() {
    let mut app = sample(0);
    app.show_conversation("x".into(), Ok(many(0..40)));
    draw(&app, 70, 12);
    app.handle_key(Key::Search);
    assert!(app.typing());
    for c in "용 3".chars() {
        app.handle_key(Key::Char(c));
    }
    // 3, 30~39
    let s = squash(&draw(&app, 70, 12));
    assert!(s.contains("찾기:용3▏1/11"), "{s}");
    app.handle_key(Key::Open);
    assert!(!app.typing());
    app.handle_key(Key::ToggleNotify);
    let s = squash(&draw(&app, 70, 12));
    assert!(s.contains("2/11") && s.contains("내용30"), "{s}");
    assert!(!app.notify);
    app.handle_key(Key::SearchPrev);
    app.handle_key(Key::SearchPrev);
    draw(&app, 70, 12);
    app.handle_key(Key::SearchPrev);
    let s = squash(&draw(&app, 70, 12));
    assert!(s.contains("11/11") && s.contains("내용39"), "{s}");

    app.handle_key(Key::Quit);
    assert!(app.conversation.as_ref().unwrap().search.query.is_empty());
    app.handle_key(Key::Quit);
    assert!(app.conversation.is_none());
}

#[test]
fn help_lists_keys_and_returns_to_the_same_screen() {
    let mut app = sample(0);
    let screen = draw(&app, 70, 40);
    assert_eq!(screen.last().unwrap().trim_end(), " ? 도 움 말");
    app.handle_key(Key::Help);
    let s = squash(&draw(&app, 70, 40));
    assert!(s.contains("c업데이트된버전이있는지확인합니다."), "{s}");
    assert!(
        s.contains("q/Esc닫기") && s.matches("q/Esc").count() == 3 && !s.contains("설계회의"),
        "{s}"
    );
    app.handle_key(Key::ToggleActive);
    assert!(!app.active_only);
    // q는 앱이 아니라 도움말을 닫는다
    app.handle_key(Key::Quit);
    assert!(!app.help && !app.quit);

    app.show_conversation("x".into(), Ok(many(0..3)));
    app.handle_key(Key::Help);
    // 창이 작으면 스크롤한다
    assert!(!squash(&draw(&app, 70, 12)).contains("Shift+n"));
    app.handle_key(Key::End);
    assert!(squash(&draw(&app, 70, 12)).contains("Shift+n"));
    // 좁으면 문장을 자르지 않고 줄을 바꾼다
    let narrow = draw(&app, 40, 40);
    assert!(squash(&narrow).contains("닫습니다."), "{narrow:#?}");
    app.handle_key(Key::Up);
    app.handle_key(Key::Help);
    assert!(app.conversation.is_some());
}

#[test]
fn caps_lock_is_shown_in_every_screen() {
    let mut app = sample(0);
    assert!(!squash(&draw(&app, 70, 12)).contains("CapsLock"));
    app.caps_lock = true;
    assert!(squash(&draw(&app, 70, 12)[..1]).contains("CapsLock켜짐"));
    app.show_conversation("x".into(), Ok(many(0..3)));
    assert!(squash(&draw(&app, 70, 12)[..1]).contains("CapsLock켜짐"));
}

#[test]
fn hangul_input_is_shown_except_while_searching() {
    let mut app = sample(0);
    assert!(!squash(&draw(&app, 70, 12)).contains("한글입력상태"));
    app.hangul = true;
    assert!(squash(&draw(&app, 70, 12)[..1]).contains("한글입력상태·한/영키로전환"));
    app.show_conversation("x".into(), Ok(many(0..3)));
    assert!(squash(&draw(&app, 70, 12)[..1]).contains("한글입력상태"));
    app.handle_key(Key::Search);
    assert!(!squash(&draw(&app, 70, 12)[..1]).contains("한글입력상태"));
}

#[test]
fn detail_goes_below_the_tree_in_narrow_tall_windows() {
    let app = sample(0);
    let heading = |w, h| {
        let screen = draw(&app, w, h);
        screen
            .iter()
            .position(|line| line.contains("상 세"))
            .unwrap()
    };
    // 첫 줄은 머리글이라 옆에 있으면 1이다
    for (w, h) in [(52, 32), (79, 24), (80, 32), (99, 40)] {
        assert_eq!(heading(w, h), 1 + (h as usize - 2) / 2, "{w}x{h}");
    }
    for (w, h) in [(60, 12), (80, 24), (96, 24), (100, 40), (180, 50)] {
        assert_eq!(heading(w, h), 1, "{w}x{h}");
    }
}

#[test]
fn tab_scrolls_the_detail_and_comes_back() {
    let mut app = sample(0);
    // 상세의 마지막 줄까지 한 번에 보이지 않는 높이
    let last = "SessionStart";
    let hooks = &mut app.snapshot.sessions[0].activity.hooks;
    hooks.insert(last.into(), agentree_core::model::HookCount::default());
    app.snapshot.sessions[0].tokens.output = 5_500;
    let text = |app: &App| draw(app, 70, 12).join("\n");
    assert!(text(&app).contains(" Tab 8/") && !text(&app).contains(last));

    app.handle_key(Key::SwitchPane);
    let node = app.selected_node().unwrap().id.clone();
    app.handle_key(Key::End);
    assert!(text(&app).contains(last) && text(&app).contains("↑ ↓"));
    app.handle_key(Key::Up);
    assert!(!text(&app).contains(last));
    assert_eq!(app.selected_node().unwrap().id, node);

    // q는 끝내지 않고 목록으로 돌아간다. 다른 노드를 고르면 맨 위부터 보인다.
    app.handle_key(Key::Quit);
    assert!(!app.quit);
    app.handle_key(Key::Down);
    assert_ne!(app.selected_node().unwrap().id, node);
    text(&app);
    assert_eq!(app.detail.scroll.get(), 0);
    app.handle_key(Key::Quit);
    assert!(app.quit);
}

#[test]
fn conversation_error_and_ctrl_c() {
    let mut app = sample(0);
    app.show_conversation("x".into(), Err("기록 파일을 찾지 못했습니다.".into()));
    assert!(squash(&draw(&app, 60, 8)).contains("기록파일을찾지못했습니다."));
    app.handle_key(Key::ForceQuit);
    assert!(app.quit);
}

#[test]
fn conversation_is_laid_out_again_when_the_width_changes() {
    let mut app = sample(0);
    let text = "가".repeat(30);
    app.show_conversation(
        "t".into(),
        Ok(vec![entry(EntryKind::User, "", &text, false)]),
    );
    let rows = |w| {
        let screen = draw(&app, w, 12);
        screen.iter().filter(|l| l.contains('가')).count()
    };
    assert_eq!((rows(100), rows(40), rows(100)), (1, 2, 1));
}

#[test]
fn long_results_are_cut_to_a_few_lines() {
    let text = (0..20).map(|i| format!("r{i}")).collect::<Vec<_>>().join(
        "
",
    );
    let lines = conversation_lines(&[entry(EntryKind::ToolResult, "Bash", &text, false)], 40);
    assert_eq!(lines.len(), RESULT_LINES + 1);
    assert!(lines.last().unwrap().line.to_string().contains("잘림"));
    assert_eq!(wrap_words("가나다", 4), ["가나", "다"]);
}

#[test]
fn shows_header_tree_and_session_details() {
    let app = sample(0);
    let screen = draw(&app, 80, 12);
    let all = squash(&screen);
    assert!(all.contains("Agentree"), "{screen:#?}");
    assert!(all.contains("C:\\proj"));
    assert!(all.contains("●[sonnet]설계회의"));
    assert!(all.contains("└─✓[haiku]web-fetch—문서조회"), "{screen:#?}");
    assert!(all.contains("└─●[haiku]"));
    // 세션이 선택되어 있으므로 세션 상세
    assert!(all.contains("제목설계회의"));
    assert!(all.contains("이력opus-5-5→sonnet-5-5"));
    assert!(all.contains("상태실행중"));
    assert!(all.contains("?도움말"));
    assert!(!all.contains("경고"));
}

#[test]
fn v_cycles_all_views_in_title() {
    let mut app = sample(0);
    assert!(squash(&draw(&app, 80, 12)).contains("세션·전체·트리"));
    app.handle_key(Key::CycleView);
    assert!(squash(&draw(&app, 80, 12)).contains("세션·전체·나무"));
    app.handle_key(Key::CycleView);
    assert!(squash(&draw(&app, 80, 12)).contains("세션·전체·타임라인"));
    app.handle_key(Key::CycleView);
    assert!(squash(&draw(&app, 80, 12)).contains("세션·전체·요약"));
    app.handle_key(Key::CycleView);
    assert_eq!(app.view, View::Tree);
}

#[test]
fn timeline_draws_bars_and_session_span() {
    let mut app = sample(0);
    app.view = View::Timeline;
    let screen = draw(&app, 100, 12);
    let all = squash(&screen);
    // 범위는 서브에이전트 시작(t0) ~ 실행 중인 a2의 지금(t0+2m)
    assert!(all.contains("·2m00s"), "{screen:#?}");
    // 서브에이전트는 설명 하나로 줄인 이름 + 막대
    assert!(all.contains("✓[haiku]문서조회"), "{screen:#?}");
    let bars = screen.iter().filter(|l| l.contains('█')).count();
    assert_eq!(bars, 2, "{screen:#?}");
}

#[test]
fn summary_shows_stats_of_selected_session_above_tree() {
    let mut app = sample(0);
    app.view = View::Summary;
    app.handle_key(Key::Down); // 서브에이전트를 골라도 그 세션의 통계
    let screen = draw(&app, 80, 14);
    let all = squash(&screen);
    assert!(all.contains("에이전트2·동시최대2·깊이2"), "{screen:#?}");
    assert!(all.contains("haiku██"), "{screen:#?}");
    assert!(all.contains("●1✓1"), "{screen:#?}");
    assert!(all.contains("└─●[haiku]"));
}

/// 세션 아래에 자식 셋, 가운데 자식 아래에 하나.
fn family() -> App {
    let mut app = sample(0);
    let s = &mut app.snapshot.sessions[0];
    s.children[0].children.clear();
    s.children.push(sub("b", "claude-opus-5-5", Status::Done));
    s.children.push(sub("c", "claude-opus-5-5", Status::Done));
    s.children[1]
        .children
        .push(sub("d", "claude-haiku-5-5", Status::Running));
    app.view = View::TopDown;
    app
}

#[test]
fn topdown_draws_boxes_joined_to_their_parent() {
    let screen = draw(&family(), 100, 20);
    // 왼쪽 테두리 뒤부터 나무 창의 글자만 본다
    let pane: Vec<String> = screen[2..16]
        .iter()
        .map(|l| l.chars().skip(1).take(45).collect::<String>())
        .map(|l| l.trim_end().to_owned())
        .collect();
    let want = [
        "               ┌───────────┐",
        "               │ ● sonnet  │",
        "               │ 설 계  회 의  │",
        "               └─────┬─────┘",
        "      ┌──────────────┼──────────────┐",
    ];
    assert_eq!(pane[..5], want, "{pane:#?}");
    assert_eq!(pane[5].matches('┴').count(), 3, "{pane:#?}");
    assert_eq!(pane[8].matches('┬').count(), 1, "{pane:#?}");
    assert_eq!(pane[9].trim(), "│", "{pane:#?}");
    assert!(
        squash(&pane[11..13]).contains("●haiku││문서조회"),
        "{pane:#?}"
    );
}

#[test]
fn topdown_scrolls_to_the_selected_box() {
    let mut app = family();
    app.handle_key(Key::Down);
    // 창이 상자 하나 남짓이라 옮길 때마다 스크롤해야 한다
    for id in ["a1", "b", "c"] {
        assert_eq!(app.selected_node().unwrap().id, id);
        assert_eq!(reversed_rows(&app, 40, 9).len(), 4, "{id}");
        let screen = draw(&app, 40, 9);
        assert!(squash(&screen).contains("문서조회"), "{screen:#?}");
        app.handle_key(Key::Right);
    }
    app.handle_key(Key::Up);
    assert_eq!(reversed_rows(&app, 40, 9), [2, 3, 4, 5]);
}

#[test]
fn topdown_folds_and_shortens() {
    let mut app = family();
    app.snapshot.sessions[0].title = Some("아주 긴 제목이라서\n상자에 다 들어가지 않는다".into());
    app.handle_key(Key::Fold);
    let all = squash(&draw(&app, 100, 12));
    assert!(all.contains("●sonnet▸4"), "{all}");
    assert!(all.contains("아주긴제목이라서…"), "{all}");
    assert!(!all.contains("✓opus"), "{all}");
}

#[test]
fn topdown_survives_any_window_size() {
    let mut app = family();
    for _ in 0..2 {
        app.handle_key(Key::Down);
        for w in 0..60 {
            for h in 0..14 {
                draw(&app, w, h);
            }
        }
    }
}

#[test]
fn wide_letters_cut_by_the_edge_become_blank() {
    let mut src = Buffer::empty(Rect::new(0, 0, 4, 1));
    src.set_string(0, 0, "가나", Style::new());
    let area = Rect::new(0, 0, 3, 1);
    let mut dst = Buffer::empty(area);
    blit(&src, &mut dst, area, 0, 0);
    assert_eq!(dst[(0, 0)].symbol(), "가");
    assert_eq!(dst[(2, 0)].symbol(), " ");
    blit(&src, &mut dst, area, -1, 0);
    assert_eq!(dst[(0, 0)].symbol(), " ");
    assert_eq!(dst[(1, 0)].symbol(), "나");
}

#[test]
fn selecting_subagent_shows_role_and_duration() {
    let mut app = sample(0);
    app.handle_key(Key::Down);
    let all = squash(&draw(&app, 80, 12));
    assert!(all.contains("모델claude-haiku-5-5"));
    assert!(all.contains("역할web-fetch"));
    assert!(all.contains("설명문서조회"));
    assert!(all.contains("상태완료"));
    assert!(all.contains("시간1m43s"));
}

/// 비용과 PR이 있는 세션 하나. PR 제목은 모두 읽지 못한 상태다.
fn with_prs(count: usize) -> App {
    let mut s = Node::new("s", NodeKind::Session);
    s.cost = Some(Cost {
        usd: 11.857,
        partial: true,
    });
    s.prs = (1..=count).map(|i| format!("https://x/pull/{i}")).collect();
    let failed: Vec<_> = s.prs.iter().map(|u| (u.clone(), None)).collect();
    let snapshot = Snapshot {
        sessions: vec![s],
        warnings: 0,
    };
    let mut app = App::new("p", snapshot, false);
    app.pr_titles.extend(failed);
    app
}

/// 상세 패널에서 비용 아래의 줄 (PR 묶음).
fn pr_lines(app: &App) -> Vec<String> {
    let n = app.selected_node().unwrap();
    detail_lines(n, app.prs_open(n), &app.pr_titles, Utc::now(), 40)
        .0
        .iter()
        .map(ToString::to_string)
        .skip_while(|l| l != "비용  API 기준 $11.86 이상")
        .skip(1)
        .collect()
}

#[test]
fn detail_lists_few_prs_from_the_latest() {
    let mut app = with_prs(3);
    let listed = [
        "PR    https://x/pull/3 ↗",
        "PR    https://x/pull/2 ↗",
        "PR    https://x/pull/1 ↗",
    ];
    assert_eq!(pr_lines(&app), listed);
    // 접을 것이 없으면 r을 눌러도 그대로다
    app.handle_key(Key::TogglePrs);
    assert_eq!(pr_lines(&app), listed);
}

#[test]
fn detail_folds_many_prs_until_toggled() {
    let mut app = with_prs(4);
    assert_eq!(pr_lines(&app), ["PR    4개 ▸ (r 펼치기)"]);
    app.handle_key(Key::TogglePrs);
    assert_eq!(
        pr_lines(&app),
        [
            "PR    4개 ▾ (r 접기)",
            "      https://x/pull/4 ↗",
            "      https://x/pull/3 ↗",
            "      https://x/pull/2 ↗",
            "      https://x/pull/1 ↗",
        ]
    );
    app.handle_key(Key::TogglePrs);
    assert_eq!(pr_lines(&app), ["PR    4개 ▸ (r 펼치기)"]);
}

#[test]
fn pr_shows_its_title_and_links_only_its_text() {
    let mut app = with_prs(2);
    let url = "https://github.com/o/r/pull/12".to_owned();
    app.snapshot.sessions[0].prs[1].clone_from(&url);
    app.pr_titles
        .insert(url.clone(), Some("로그인\u{1b}고치기".into()));
    assert_eq!(pr_lines(&app)[0], "PR    #12 로그인 고치기 ↗");
    app.pr_titles
        .insert(url.clone(), Some("긴 제목 ".repeat(20)));
    let long = &pr_lines(&app)[0];
    assert!(long.starts_with("PR    #12 긴 제목") && long.ends_with("… ↗"));

    app.pr_titles.insert(url.clone(), Some("고침".into()));
    let screen = draw(&app, 100, 20);
    let linked: Vec<&String> = screen.iter().filter(|l| l.contains("\x1b]8;")).collect();
    assert_eq!(linked.len(), 2);
    let (before, rest) = linked[0].split_once("\x1b]8;").unwrap();
    assert!(before.ends_with("PR    "), "{before:?}");
    // 글자마다 링크를 열고 닫으며, 뒤의 빈칸에는 걸지 않는다
    assert_eq!(rest.matches(&url).count(), "#12 고침 ↗".chars().count());
    let after = rest.rsplit_once("\x1b]8;;\x1b\\").unwrap().1;
    assert_eq!(after.trim_matches([' ', '│']), "");
    assert!(linked[1].contains(";https://x/pull/1\x1b\\"));
    // 다른 화면이 덮으면 링크도 없다
    app.handle_key(Key::Help);
    assert!(!draw(&app, 100, 20).concat().contains('\x1b'));
}

#[test]
fn pr_says_it_is_talking_to_github_until_answered() {
    let mut app = with_prs(1);
    let url = "https://github.com/o/r/pull/7".to_owned();
    app.snapshot.sessions[0].prs[0].clone_from(&url);
    assert_eq!(pr_lines(&app), ["PR    #7 GitHub 통신 중… ↗"]);
    // 답에 없는 PR은 읽지 못한 것이라 주소를 보여준다
    app.apply_titles(vec![url.clone()], PrAnswer::new());
    assert_eq!(pr_lines(&app), [format!("PR    {url} ↗")]);
    app.apply_titles(vec![url.clone()], PrAnswer::from([(url, "고침".into())]));
    assert_eq!(pr_lines(&app), ["PR    #7 고침 ↗"]);
}

#[test]
fn links_do_not_shift_the_screen() {
    let mut app = with_prs(1);
    let url = app.snapshot.sessions[0].prs[0].clone();
    app.pr_titles.insert(url, Some("한글 제목".into()));
    let mut term = Terminal::new(TestBackend::new(100, 20)).unwrap();
    // 두 번 그려 바뀐 칸만 다시 쓰는 경우도 본다
    for _ in 0..2 {
        term.draw(|f| render(f, &app, t0(), Instant::now()))
            .unwrap();
    }
    let buf = term.backend().buffer();
    let y = (0..20)
        .find(|y| (0..100).any(|x| buf[(x, *y)].symbol().contains("\x1b]8;")))
        .unwrap();
    assert_eq!(buf[(99, y)].symbol(), "│");
}

#[test]
fn unsafe_pr_urls_are_not_linked() {
    let mut app = with_prs(1);
    app.snapshot.sessions[0].prs[0] = "https://x/\u{7}pull/1".into();
    assert!(!draw(&app, 100, 20).concat().contains("\x1b]8;"));
}

#[test]
fn titles_are_asked_only_for_prs_on_screen() {
    let now = Instant::now();
    let mut app = with_prs(4);
    assert!(app.titles_to_ask(now).is_empty());
    app.handle_key(Key::TogglePrs);
    assert_eq!(app.titles_to_ask(now).len(), 4);
    assert!(app.titles_to_ask(now).is_empty());
    app.pr_titles
        .insert("https://x/pull/1".into(), Some("t".into()));
    // 읽지 못한 것만 나중에 다시 묻는다
    let later = now + std::time::Duration::from_secs(61);
    assert_eq!(app.titles_to_ask(later).len(), 3);
}

#[test]
fn detail_shows_activity_lines() {
    let mut app = sample(0);
    if let Some(a1) = app.snapshot.sessions[0].children.first_mut() {
        a1.activity.tools.insert("Bash".into(), 3);
        a1.activity
            .mcp
            .entry("figma".into())
            .or_default()
            .insert("get".into(), 1);
    }
    app.handle_key(Key::Down);
    let screen = draw(&app, 100, 18);
    let all = squash(&screen);
    assert!(all.contains("Bash3"), "{screen:#?}");
    assert!(all.contains("figma·get1"), "{screen:#?}");
    assert!(!all.contains("스킬"));
}

#[test]
fn collapsed_node_shows_hidden_count() {
    let mut app = sample(0);
    app.handle_key(Key::Down);
    app.handle_key(Key::Left);
    let all = squash(&draw(&app, 80, 12));
    assert!(all.contains("✓[haiku]▸1"));
    assert!(!all.contains("●[haiku]"));
}

#[test]
fn collapsed_marker_comes_before_session_title() {
    let mut app = sample(0);
    app.handle_key(Key::Left); // 세션 s1 접기 (하위 2개)
    let all = squash(&draw(&app, 80, 12));
    assert!(all.contains("[sonnet]▸2설계회의"), "{all}");
}

#[test]
fn footer_shows_update_notice_next_to_warnings() {
    use crate::update::Release;
    let mut app = sample(2);
    let rel = Release {
        version: "0.4.0".into(),
        url: String::new(),
        signature: String::new(),
    };
    app.update = UpdateState::Available(rel.clone());
    let screen = draw(&app, 120, 20);
    let last = squash(&screen[screen.len() - 1..]);
    assert!(last.contains("새버전v0.4.0·u업데이트"), "{last}");
    assert!(last.contains("경고2"), "{last}");

    app.update = UpdateState::Failed(rel, "가".repeat(60));
    let now = Instant::now();
    let notice = update_notice(&app.update, now, usize::MAX).unwrap();
    assert!(
        notice.contains(&format!("{}…", "가".repeat(40))),
        "{notice}"
    );
    assert_eq!(update_notice(&UpdateState::Idle, now, usize::MAX), None);
    let in_app = update_notice(&UpdateState::InApp("0.5.0".into()), now, usize::MAX).unwrap();
    assert!(in_app.contains("데스크톱 앱에서"));

    // 최신이라는 결과는 잠깐만 보여준다
    let up = UpdateState::UpToDate(now);
    assert!(
        update_notice(&up, now, usize::MAX)
            .unwrap()
            .contains("최신 버전입니다")
    );
    assert_eq!(
        update_notice(&up, now + UPDATE_RESULT_FOR, usize::MAX),
        None
    );
    let failed = update_notice(
        &UpdateState::CheckFailed("오프라인".into()),
        now,
        usize::MAX,
    )
    .unwrap();
    assert!(failed.contains("c 다시 확인"), "{failed}");
}

#[test]
fn warning_count_is_not_clipped_on_narrow_screen() {
    let app = sample(7);
    let all = squash(&draw(&app, 40, 12));
    assert!(all.contains("경고7"), "{all}");
}

#[test]
fn empty_and_warning_states() {
    let app = App::new(
        "C:\\proj",
        Snapshot {
            sessions: vec![],
            warnings: 3,
        },
        false,
    );
    let all = squash(&draw(&app, 80, 12));
    let head: String = i18n::text("empty.folder")
        .replace(' ', "")
        .chars()
        .take(6)
        .collect();
    assert!(all.contains(&head));
    assert!(all.contains("경고3"));
}

#[test]
fn selected_row_scrolls_into_view() {
    let mut s = Node::new("s1", NodeKind::Session);
    s.status = Status::Ended;
    for i in 0..30 {
        s.children
            .push(sub(&format!("a{i:02}"), "claude-opus-5-5", Status::Done));
    }
    let mut app = App::new(
        "p",
        Snapshot {
            sessions: vec![s],
            warnings: 0,
        },
        false,
    );
    for _ in 0..30 {
        app.handle_key(Key::Down);
    }
    // 마지막 자식(a29)이 선택됨 → 상세 패널과 함께 마지막 행이 화면에 보여야 한다
    let screen = draw(&app, 80, 10);
    assert!(
        screen.iter().any(|l| l.contains("└─ ✓ [opus]")),
        "{screen:#?}"
    );
}

/// 선택(REVERSED)된 셀이 있는 줄 번호들.
fn reversed_rows(app: &App, w: u16, h: u16) -> Vec<u16> {
    let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
    term.draw(|f| render(f, app, t0() + Duration::seconds(120), Instant::now()))
        .unwrap();
    let buf = term.backend().buffer().clone();
    (0..h)
        .filter(|&y| {
            (0..w).any(|x| {
                buf.cell((x, y))
                    .is_some_and(|c| c.modifier.contains(Modifier::REVERSED))
            })
        })
        .collect()
}

#[test]
fn moving_up_after_scrolling_moves_highlight_not_list() {
    let mut s = Node::new("s1", NodeKind::Session);
    s.status = Status::Ended;
    for i in 0..30 {
        s.children
            .push(sub(&format!("a{i:02}"), "claude-opus-5-5", Status::Done));
    }
    let mut app = App::new(
        "p",
        Snapshot {
            sessions: vec![s],
            warnings: 0,
        },
        false,
    );
    for _ in 0..30 {
        app.handle_key(Key::Down);
    }
    let (w, h) = (80, 10);
    let last_line = h - 3; // 헤더 1 + 테두리 1 위, 푸터 1 + 테두리 1 아래 → 트리 마지막 줄
    let before = reversed_rows(&app, w, h);
    assert_eq!(before, [last_line], "바닥에 선택");
    app.handle_key(Key::Up);
    let after = reversed_rows(&app, w, h);
    assert_eq!(after.len(), 1);
    assert_ne!(after, [last_line], "{after:?}");
}

#[test]
fn selected_and_flashing_node_shows_both_highlights() {
    let mut app = sample(0);
    app.apply(
        &agentree_core::Event::NodeAdded {
            parent: Some("s1".into()),
            node: sub("new", "claude-opus-5-5", Status::Running),
        },
        Instant::now(),
    );
    for _ in 0..3 {
        app.handle_key(Key::Down); // s1 -> a1 -> a2 -> new
    }
    assert_eq!(app.selected_node().unwrap().id, "new");
    let mut term = Terminal::new(TestBackend::new(80, 12)).unwrap();
    term.draw(|f| render(f, &app, t0(), Instant::now()))
        .unwrap();
    let buf = term.backend().buffer().clone();
    let cell = (0..80)
        .filter_map(|x| buf.cell((x, 5)))
        .find(|c| c.symbol() == "o")
        .expect("선택 줄의 [opus] 글자");
    assert!(cell.modifier.contains(Modifier::REVERSED), "{cell:?}");
    assert!(cell.modifier.contains(Modifier::BOLD), "{cell:?}");
}

#[test]
fn title_shows_mode() {
    let mut app = App::new("p", sample(0).snapshot, true);
    let all = squash(&draw(&app, 100, 12));
    assert!(all.contains("세션·활성만"), "{all}");
    app.handle_key(Key::ToggleActive);
    let all = squash(&draw(&app, 100, 12));
    assert!(all.contains("세션·전체"));
}

#[test]
fn active_mode_with_nothing_running_explains_how_to_see_all() {
    let mut s = Node::new("s1", NodeKind::Session);
    s.status = Status::Ended;
    let app = App::new(
        "p",
        Snapshot {
            sessions: vec![s],
            warnings: 0,
        },
        true,
    );
    let all = squash(&draw(&app, 100, 12));
    let head: String = i18n::text("empty.active")
        .replace(' ', "")
        .chars()
        .take(8)
        .collect();
    assert!(all.contains(&head), "{all}");
}

#[test]
fn model_colors_by_family() {
    assert_eq!(model_color("opus"), Color::Magenta);
    assert_eq!(model_color("sonnet"), Color::Cyan);
    assert_eq!(model_color("haiku"), Color::Green);
    assert_eq!(model_color("fable"), Color::Yellow);
    assert_eq!(model_color("?"), Color::Gray);
}

/// 표에 담아 둔 키는 i18n.rs의 `text("…")` 검사에 보이지 않으므로 여기서 확인한다.
#[test]
fn keys_kept_in_tables_have_text_in_every_language() {
    let help = SECTIONS
        .iter()
        .flat_map(|(title, keys)| std::iter::once(*title).chain(keys.iter().map(|k| k.1)));
    for key in help.chain(LABELS) {
        for lang in Lang::ALL {
            assert!(!i18n::text_in(lang, key).is_empty(), "{lang:?}: {key}");
        }
        // 없는 키에는 영어가 나오므로, 한국어가 따로 있는지도 본다
        assert_ne!(
            i18n::text_in(Lang::Ko, key),
            i18n::text_in(Lang::En, key),
            "{key}"
        );
    }
}

/// 제목 줄의 알림 표시와 아래 줄의 경고 수가 같은 낱말이면 헷갈린다.
#[test]
fn alerts_and_warnings_use_different_words() {
    for lang in Lang::ALL {
        let alerts = i18n::text_in(lang, "list.notify");
        assert!(
            !i18n::text_in(lang, "footer.warnings").starts_with(alerts),
            "{lang:?}: {alerts}"
        );
    }
}

#[test]
fn detail_label_column_fits_each_language() {
    assert_eq!(label_width(Lang::Ko), 4);
    for lang in Lang::ALL {
        // 80칸 화면의 상세 창(안쪽 30칸)에서 값이 20칸은 남아야 한다
        assert!((4..=8).contains(&label_width(lang)), "{lang:?}");
    }
}

#[test]
fn words_and_numbers_are_not_split() {
    assert_eq!(wrap_words("ab cde fg", 6), ["ab cde", "fg"]);
    assert_eq!(wrap_words("ab cdefg", 6), ["ab", "cdefg"]);
    assert_eq!(wrap_words("abcdefgh", 3), ["abc", "def", "gh"]);
    assert_eq!(wrap_words("입력 12.0k", 8), ["입력", "12.0k"]);
    // 한글과 한자는 글자 사이에서 줄을 바꾼다
    assert_eq!(wrap_words("가나 다라마", 7), ["가나 다", "라마"]);
    assert_eq!(wrap_words("", 3), Vec::<String>::new());
}

#[test]
fn long_update_error_keeps_the_key_visible() {
    use crate::update::Release;
    let mut app = sample(12);
    let rel = Release {
        version: "0.4.0".into(),
        url: String::new(),
        signature: String::new(),
    };
    app.update = UpdateState::Failed(rel, "가".repeat(60));
    app.error = Some("나".repeat(60));
    let last = squash(&draw(&app, 80, 12)[11..]);
    assert!(
        last.contains("·u다시시도") && last.contains("경고12"),
        "{last}"
    );
    assert!(last.contains("나나나"), "{last}");
}

/// 언어는 프로세스 전체에 하나라서, 언어마다 이 테스트 파일을 다시 실행해 한 테스트만 돌린다.
fn run_in_language(test: &str, lang: Lang) {
    let out = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", &format!("ui::tests::{test}"), "--ignored"])
        .env(LANG_ENV, lang.code())
        .output()
        .unwrap();
    let report = String::from_utf8_lossy(&out.stdout);
    // 이름이 틀려 아무것도 돌지 않은 것도 실패로 본다
    assert!(
        out.status.success() && report.contains("1 passed"),
        "{lang:?}: {report}"
    );
}

const LANG_ENV: &str = "AGENTREE_TEST_LANG";

/// `run_in_language`가 고른 언어. 따로 실행하지 않았으면 None.
fn test_language() -> Option<Lang> {
    Lang::from_code(&std::env::var(LANG_ENV).ok()?)
}

#[test]
fn every_language_fits_80_columns() {
    for lang in Lang::ALL {
        run_in_language("screens_in_one_language", lang);
    }
}

/// 숫자가 크고 표시가 모두 켜진, 자리가 가장 모자란 화면.
fn crowded() -> App {
    let mut app = with_prs(12);
    app.snapshot.warnings = 34;
    let s = &mut app.snapshot.sessions[0];
    s.status = Status::Running;
    s.waiting = true;
    s.title = Some("설계 회의".into());
    s.model_history = vec!["claude-opus-5-5".into(), "claude-sonnet-5-5".into()];
    s.cost = Some(Cost {
        usd: 1234.56,
        partial: true,
    });
    s.context = Some(312_400);
    s.tokens.input = 101_100;
    s.tokens.output = 202_200;
    s.tokens.cache_read = 303_300_000;
    s.tokens.cache_creation = 404_400;
    s.activity.hooks.insert(
        "PostToolUse".into(),
        agentree_core::model::HookCount {
            ok: 765,
            failed: 12,
            blocked: 3,
        },
    );
    let mut child = sub("c1", "claude-haiku-5-5", Status::Done);
    child.tokens.output = 5_500;
    s.children.push(child);
    app.notify = true;
    app.caps_lock = true;
    app.hangul = true;
    app
}

/// 이 언어의 문구가 화면에 온전히 있는지. 빈 문구는 항상 있는 것으로 보이므로 먼저 막는다.
#[track_caller]
fn assert_shown(screen: &[String], want: &[&str]) {
    let all = squash(screen);
    for w in want {
        let w = w.replace(' ', "");
        assert!(!w.is_empty() && all.contains(&w), "{w}: {screen:#?}");
    }
}

#[test]
#[ignore = "every_language_fits_80_columns가 언어마다 따로 실행한다"]
fn screens_in_one_language() {
    let Some(lang) = test_language() else { return };
    i18n::set_current(lang);
    let t = |key| i18n::text_in(lang, key);
    let mut app = crowded();

    let screen = draw(&app, 80, 40);
    assert_shown(
        &screen,
        &[
            t("list.title"),
            t("filter.all"),
            t("view.tree"),
            t("list.notify"),
            t("header.caps_lock"),
            t("header.hangul"),
            t("detail.heading"),
            t("detail.history"),
            t("status.waiting"),
            &i18n::fill("cost.partial", &[("usd", &"1234.56")]),
            &i18n::fill("detail.prs_closed", &[("n", &12)]),
            t("tokens.input"),
            t("tokens.output"),
            t("tokens.cache_read"),
            t("tokens.cache_write"),
            t("tokens.context"),
            t("tokens.own"),
            t("tokens.total"),
            "101.1k",
            "202.2k207.7k",
            "303.3M",
            "404.4k",
            "312.4k",
            "Po",
            &i18n::fill("section.failed", &[("n", &12)]),
            &i18n::fill("section.blocked", &[("n", &3)]),
            "780",
            t("help.hint"),
            &i18n::fill("footer.warnings", &[("n", &34)]),
        ],
    );
    app.handle_key(Key::TogglePrs);
    let open = i18n::fill("detail.prs_open", &[("n", &12)]);
    assert_shown(&draw(&app, 80, 40), &[&open]);

    // 새 버전 알림은 길어도 누를 키와 경고 수를 가리지 않는다
    let rel = crate::update::Release {
        version: "10.20.30".into(),
        url: String::new(),
        signature: String::new(),
    };
    let now = Instant::now();
    let warnings = i18n::fill("footer.warnings", &[("n", &34)]);
    let cases = [
        (UpdateState::Available(rel.clone()), "·u"),
        (
            UpdateState::Failed(rel.clone(), t("update.old_running").into()),
            "·u",
        ),
        (
            UpdateState::CheckFailed(t("update.old_running").into()),
            "·c",
        ),
        (UpdateState::Manual("10.20.30".into()), "10.20.30"),
        (UpdateState::InApp("10.20.30".into()), "10.20.30"),
        (UpdateState::Installing(rel), "10.20.30"),
        (UpdateState::Checking, "…"),
        (UpdateState::UpToDate(now), crate::update::CURRENT),
        (UpdateState::Disabled(now), t("update.unavailable")),
    ];
    let states = cases.clone().map(|(state, _)| state);
    for (state, key) in cases {
        app.update = state;
        let last = &draw(&app, 80, 40)[39..];
        assert_shown(last, &[key, &warnings, t("help.hint")]);
        // 문구의 끝까지 보인다
        let notice = update_notice(&app.update, now, usize::MAX).unwrap();
        let end = notice.rsplit(['·', '}']).next().unwrap();
        assert_shown(last, &[end]);
    }
    app.update = UpdateState::Idle;

    while app.view != View::Summary {
        app.handle_key(Key::CycleView);
        let label = app.view.label();
        assert_shown(&draw(&app, 80, 40), &[label, t("list.notify")]);
    }
    assert_shown(
        &draw(&app, 80, 40),
        &[
            &format!("{}1", t("summary.agents")),
            &format!("{}1", t("summary.max_concurrent")),
            &format!("{}1", t("summary.depth")),
            "101.1k",
            "207.7k",
            "303.3M",
            "404.4k",
        ],
    );

    // 목록의 언어 이름은 언제나 그 언어로 나온다
    app.handle_key(Key::Language);
    let menu = draw(&app, 80, 12);
    assert_shown(&menu, &[t("lang.title"), t("lang.keys"), "Enter", "Esc"]);
    assert_shown(&menu, &Lang::ALL.map(Lang::name));
    assert_shown(&menu, &[&format!("✓{}", lang.name())]);
    app.handle_key(Key::Language);
    // 저장하지 못한 이유가 길어도 무엇이 잘못됐는지와 경고 수는 보인다
    let error = |reason: &str| i18n::fill("error.save_language", &[("reason", &reason)]);
    app.language_error = Some(error(&"x".repeat(200)));
    let last = &draw(&app, 80, 12)[11..];
    assert_shown(last, &[&error(""), &warnings, t("help.hint")]);
    // 새 버전 알림이 함께 떠도 마찬가지다
    let start: String = error("").chars().take(5).collect();
    for state in states {
        app.update = state;
        let last = &draw(&app, 80, 12)[11..];
        assert_shown(last, &[&start, &warnings, t("help.hint")]);
    }
    app.update = UpdateState::Idle;
    app.language_error = None;

    app.handle_key(Key::Help);
    let help = draw(&app, 80, 60);
    assert_shown(&help, &[t("help.title"), t("help.close")]);
    // 줄을 바꾼 문장은 오른쪽 테두리를 빼고 이어 붙여 본다
    let joined: Vec<String> = help
        .iter()
        .map(|l| l.trim_matches(['│', ' ']).to_owned())
        .collect();
    for (title, keys) in SECTIONS {
        assert_shown(&joined, &[t(title)]);
        for (key, text) in *keys {
            assert_shown(&joined, &[key, t(text)]);
        }
    }
    // 보통 높이(24줄)에서는 스크롤하면 끝까지 보인다
    app.handle_key(Key::End);
    assert_shown(&draw(&app, 80, 24), &["Shift+n"]);
    app.handle_key(Key::Quit);

    app.show_conversation("t".into(), Ok(vec![]));
    assert_shown(
        &draw(&app, 80, 12),
        &[
            &i18n::fill("conv.title", &[("title", &"t")]),
            t("conv.empty"),
        ],
    );
    app.handle_key(Key::Search);
    app.handle_key(Key::Char('x'));
    assert_shown(
        &draw(&app, 80, 12),
        &["x", t("conv.no_match"), "Enter", "Esc", t("conv.find_keys")],
    );

    for (all_projects, key) in [(false, "empty.folder"), (true, "empty.all")] {
        let mut empty = App::new("p", Snapshot::default(), true);
        empty.all_projects = all_projects;
        // 줄을 바꾼 문장은 왼쪽 창의 안쪽만 이어 붙여 본다
        let left: Vec<String> = draw(&empty, 80, 12)
            .iter()
            .filter_map(|l| l.split('│').nth(1).map(str::to_owned))
            .collect();
        assert_shown(&left, &[t(key)]);
    }
    // 아주 좁은 창에서도 패닉하지 않는다
    let mut picking = crowded();
    picking.handle_key(Key::Language);
    for w in 1..80 {
        for app in [&app, &picking, &crowded()] {
            draw(app, w, 12);
        }
    }
}

#[test]
fn language_menu_keeps_the_choice_visible_in_a_short_window() {
    let mut app = sample(0);
    app.handle_key(Key::Language);
    for lang in Lang::ALL {
        let name = lang.name().replace(' ', "");
        // 위아래 줄과 테두리를 빼면 세 줄
        assert!(squash(&draw(&app, 40, 7)).contains(&name), "{lang:?}");
        app.handle_key(Key::Down);
    }
}

#[test]
fn choosing_a_language_changes_screen_and_conversation() {
    run_in_language("switch_language_and_reopen", Lang::Ja);
}

/// 한국어로 켜서 고른 언어로 바꾼다. 화면이 바로 바뀌고, 다시 연 대화의 안내 문구도 새 언어다.
#[test]
#[ignore = "choosing_a_language_changes_screen_and_conversation이 따로 실행한다"]
fn switch_language_and_reopen() {
    use agentree_core::conversation::Reader;
    let Some(lang) = test_language() else { return };
    let dir = tempfile::tempdir().unwrap();
    let log = dir.path().join("s.jsonl");
    let line = r#"{"type":"user","message":{"content":"[Request interrupted by user]"}}"#;
    std::fs::write(&log, format!("{line}\n")).unwrap();
    let mut app = sample(0);
    let open = |app: &mut App| {
        app.show_conversation("t".into(), Ok(Reader::open(&log).unwrap().entries()));
        let screen = squash(&draw(app, 80, 12));
        app.handle_key(Key::Quit);
        screen
    };
    assert!(open(&mut app).contains("사용자가중단함"));

    app.language_dir = Some(dir.path().into());
    app.handle_key(Key::Language);
    while app.language_menu.and_then(|i| Lang::ALL.get(i)) != Some(&lang) {
        app.handle_key(Key::Down);
    }
    // 고르기 전에는 바뀌지 않는다
    assert_eq!(i18n::current(), Lang::Ko);
    app.handle_key(Key::Open);
    assert_eq!(i18n::current(), lang);
    assert_eq!(i18n::load_saved(dir.path()), Some(lang));
    let title = i18n::text_in(lang, "detail.heading");
    assert!(squash(&draw(&app, 80, 12)).contains(title));
    let interrupted = i18n::text_in(lang, "conv.interrupted");
    assert!(open(&mut app).contains(interrupted));

    // 다시 열면 지금 언어에 서 있다. 저장하지 못해도 이번 실행의 언어는 바뀐다
    app.language_dir = None;
    app.handle_key(Key::Language);
    let at = Lang::ALL.iter().position(|l| *l == lang);
    assert_eq!(app.language_menu, at);
    app.handle_key(Key::Down);
    app.handle_key(Key::Open);
    assert_eq!(i18n::current(), Lang::ZhCn);
    assert!(app.language_error.unwrap().starts_with("无法保存语言设置"));
}
