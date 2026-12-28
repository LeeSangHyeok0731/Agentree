//! 현재 언어를 바꾸는 테스트. 언어는 프로세스 전체에 하나라서, 다른 테스트와 섞이지 않게
//! 별도 프로세스(통합 테스트)에 두고 테스트 함수는 하나만 쓴다.

use std::path::PathBuf;

use agentree_core::conversation::{Entry, Reader};
use agentree_core::display::{activity_sections, format_cost, status_label, token_line};
use agentree_core::i18n::{Lang, set_current};
use agentree_core::model::{Activity, HookCount};
use agentree_core::{Cost, Node, NodeKind, TokenUsage, WatchError};

/// 화면에 나가는 core 문구를 현재 언어로 모두 모은다.
fn shown(entries: Vec<Entry>) -> Vec<String> {
    let mut n = Node::new("s", NodeKind::Session);
    n.waiting = true;
    let mut out = vec![status_label(&n).to_owned()];
    n.waiting = false;
    for status in [
        agentree_core::Status::Running,
        agentree_core::Status::Done,
        agentree_core::Status::Ended,
        agentree_core::Status::Unknown,
    ] {
        n.status = status;
        out.push(status_label(&n).to_owned());
    }
    for partial in [true, false] {
        out.push(format_cost(&Cost {
            usd: 15.38,
            partial,
        }));
    }
    let tokens = TokenUsage {
        input: 1,
        output: 2,
        cache_read: 3,
        cache_creation: 4,
    };
    out.extend(token_line(&tokens));

    let mut a = Activity::default();
    for name in ["a", "b", "c", "d", "e", "f"] {
        a.tools.insert(name.into(), 1);
    }
    a.mcp.entry("s".into()).or_default().insert("t".into(), 1);
    a.skills.insert("k".into(), 1);
    a.hooks.insert(
        "PostToolUse".into(),
        HookCount {
            ok: 0,
            failed: 1,
            blocked: 2,
        },
    );
    for s in activity_sections(&a) {
        out.push(s.label.to_owned());
        out.extend(
            s.rows
                .iter()
                .flat_map(|r| [r.name.clone(), r.bad.clone()])
                .filter(|t| !t.is_empty()),
        );
    }

    out.extend(entries.into_iter().flat_map(|e| [e.label, e.text]));
    out.retain(|t| !t.is_empty());

    out.push(WatchError::NoHome.to_string());
    out.push(WatchError::NoProjectsRoot(PathBuf::from("x{reason}")).to_string());
    out.push(WatchError::Notify(notify::Error::generic("boom")).to_string());
    out
}

/// 생략 안내가 나오도록 `MAX_ENTRIES`를 넘기고, 끝에 화면 문구가 생기는 줄들을 둔다.
fn log_text() -> String {
    let mut log = "{\"type\":\"user\",\"message\":{\"content\":\"m\"}}\n"
        .repeat(agentree_core::conversation::MAX_ENTRIES);
    log.push_str(
        r#"{"type":"user","message":{"content":"[Request interrupted by user]"}}
{"type":"system","subtype":"compact_boundary","compactMetadata":{"preTokens":2000,"postTokens":1000}}
{"type":"system","subtype":"compact_boundary"}
{"type":"attachment","attachment":{"type":"hook_non_blocking_error","stderr":"exit 1"}}
{"type":"attachment","attachment":{"type":"hook_cancelled","hookName":"Stop"}}
{"type":"attachment","attachment":{"type":"hook_blocking_error","hookName":"Stop"}}
{"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"t","content":[{"type":"image"}]}]}}
"#,
    );
    log
}

#[test]
fn display_follows_current_language() {
    let dir = tempfile::tempdir().unwrap();
    let log = dir.path().join("s.jsonl");
    std::fs::write(&log, log_text()).unwrap();
    // 앞에 채운 지시 m은 비교에서 뺀다
    let phrases = |lang| {
        set_current(lang);
        let mut all = shown(Reader::open(&log).unwrap().entries());
        all.retain(|t| t != "m");
        all
    };

    assert_eq!(
        phrases(Lang::En),
        [
            "Waiting for input",
            "Running",
            "Done",
            "Ended",
            "Unknown",
            "API rate: $15.38+",
            "API rate: $15.38",
            "Input 1 · Output 2 · Cache read 3 · Cache write 4",
            "Tools",
            "a",
            "b",
            "c",
            "d",
            "Others: 2",
            "MCP",
            "s · t",
            "Skills",
            "k",
            "Hooks",
            "PostToolUse",
            "failed 1, blocked 2",
            "Earlier entries omitted: 7",
            "Interrupted by user",
            "Context compacted 2.0k → 1.0k",
            "Context compacted",
            "hook",
            "Failed: exit 1",
            "Stop",
            "Timed out",
            "Stop",
            "Blocked",
            "[image]",
            "Home directory not found",
            "Claude Code log folder not found: x{reason}",
            "Cannot start file watching: boom",
        ]
    );
    assert_eq!(
        phrases(Lang::Ko),
        [
            "입력 대기",
            "실행 중",
            "완료",
            "종료",
            "알 수 없음",
            "API 기준 $15.38 이상",
            "API 기준 $15.38",
            "입력 1 · 출력 2 · 캐시 읽기 3 · 캐시 쓰기 4",
            "도구",
            "a",
            "b",
            "c",
            "d",
            "그 밖 2종",
            "MCP",
            "s · t",
            "스킬",
            "k",
            "훅",
            "PostToolUse",
            "실패 1, 차단 2",
            "앞의 항목 7개는 생략했습니다.",
            "사용자가 중단함",
            "컨텍스트 압축 2.0k → 1.0k",
            "컨텍스트 압축",
            "훅",
            "실패: exit 1",
            "Stop",
            "시간 초과",
            "Stop",
            "차단",
            "[이미지]",
            "홈 디렉터리를 찾을 수 없습니다",
            "Claude Code 기록 폴더를 찾을 수 없습니다: x{reason}",
            "파일 감시를 시작할 수 없습니다: boom",
        ]
    );

    // 문장부호는 언어마다 다르다
    for (lang, want) in [
        (Lang::Fr, ["Échec : exit 1", "Contexte compacté"]),
        (Lang::ZhCn, ["失败：exit 1", "上下文已压缩 2.0k → 1.0k"]),
    ] {
        let got = phrases(lang);
        for text in want {
            assert!(got.iter().any(|t| t == text), "{text}: {got:?}");
        }
    }
}
