//! 노드 하나의 대화 내용. 화면에서 열 때만 기록 파일을 한 줄씩 읽는다.

use std::collections::HashMap;
use std::fs::File;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};

use chrono::{DateTime, Utc};
use serde::Serialize;
use serde_json::Value;

use crate::locate;
use crate::transcript::INTERRUPT_PREFIX;

/// 지시·답 텍스트를 자르는 길이(글자).
pub const MAX_TEXT: usize = 4000;
/// 도구 결과를 자르는 길이(글자).
pub const MAX_RESULT: usize = 1200;
/// 도구 입력 요약을 자르는 길이(글자).
pub const MAX_INPUT: usize = 300;
/// 한 번에 돌려주는 대화 항목 수. 넘으면 최근 것만 남긴다.
pub const MAX_ENTRIES: usize = 2000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum EntryKind {
    /// 사용자(또는 부모 에이전트)가 보낸 지시
    User,
    /// Claude의 답
    Assistant,
    ToolCall,
    ToolResult,
    /// 실패하거나 막은 훅 (성공한 훅은 너무 많아 뺀다)
    Hook,
    /// Esc 중단
    Interrupt,
    /// 너무 길어 앞부분을 생략했다는 안내
    Omitted,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Entry {
    pub at: Option<DateTime<Utc>>,
    pub kind: EntryKind,
    /// 도구 이름, 훅 이름 등. 없으면 빈 문자열.
    pub label: String,
    pub text: String,
    /// 도구 결과가 오류이거나 훅이 실패·차단됨
    pub error: bool,
    /// 길어서 잘림
    pub truncated: bool,
}

/// 노드 id의 기록 파일: 세션은 `<id>.jsonl`, 서브에이전트는 `<세션>/subagents/agent-<id>.jsonl`.
/// id에 경로 구분자나 `..`가 들어 있으면 기록 폴더 밖을 가리킬 수 있으므로 찾지 않는다.
pub fn transcript_path(log_dir: &Path, id: &str) -> Option<PathBuf> {
    if !is_safe_id(id) {
        return None;
    }
    let session = log_dir.join(format!("{id}.jsonl"));
    if session.is_file() {
        return Some(session);
    }
    let name = format!("agent-{id}.jsonl");
    std::fs::read_dir(log_dir)
        .ok()?
        .flatten()
        .map(|e| e.path().join("subagents").join(&name))
        .find(|p| p.is_file())
}

/// 세션·에이전트 id로 쓸 수 있는 글자(영숫자, `-`, `_`)만으로 이뤄졌는지.
fn is_safe_id(id: &str) -> bool {
    !id.is_empty()
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// project_dir(Claude Code를 실행한 폴더)에서 노드 id의 기록 파일을 찾는다.
pub fn find(project_dir: &Path, id: &str) -> Option<PathBuf> {
    let root = locate::default_projects_root()?;
    let project = std::path::absolute(project_dir).unwrap_or_else(|_| project_dir.to_path_buf());
    transcript_path(&locate::find_log_dir(&root, &project)?, id)
}

/// 기록 파일 전체를 대화 항목으로 읽는다. 해석할 수 없는 줄은 건너뛴다.
/// 항목이 `MAX_ENTRIES`보다 많으면 최근 것만 남기고, 맨 앞에 생략 안내를 넣는다.
/// 파일은 한 줄씩 읽어 기록이 커도 메모리에 통째로 올리지 않는다.
pub fn read(path: &Path) -> std::io::Result<Vec<Entry>> {
    read_from(BufReader::new(File::open(path)?), MAX_ENTRIES)
}

fn read_from(mut reader: impl BufRead, max_entries: usize) -> std::io::Result<Vec<Entry>> {
    let mut tool_names: HashMap<String, String> = HashMap::new();
    let mut out = Vec::new();
    let mut dropped = 0usize;
    let mut buf = Vec::new();
    loop {
        buf.clear();
        if reader.read_until(b'\n', &mut buf)? == 0 {
            break;
        }
        // 깨진 UTF-8이 섞여도 그 줄만 건너뛰도록 줄 단위로 해석한다
        if let Ok(v) = serde_json::from_slice::<Value>(&buf) {
            parse(&v, &mut tool_names, &mut out);
        }
        // 매 줄마다 앞을 지우면 느리므로 두 배가 됐을 때 한 번에 자른다
        if out.len() > max_entries * 2 {
            let cut = out.len() - max_entries;
            out.drain(..cut);
            dropped += cut;
        }
    }
    if out.len() > max_entries {
        let cut = out.len() - max_entries;
        out.drain(..cut);
        dropped += cut;
    }
    if dropped > 0 {
        out.insert(
            0,
            Entry {
                at: None,
                kind: EntryKind::Omitted,
                label: String::new(),
                text: format!("앞의 항목 {dropped}개는 생략했습니다."),
                error: false,
                truncated: false,
            },
        );
    }
    Ok(out)
}

fn parse(v: &Value, tool_names: &mut HashMap<String, String>, out: &mut Vec<Entry>) {
    let at = v
        .get("timestamp")
        .and_then(Value::as_str)
        .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
        .map(|d| d.with_timezone(&Utc));
    let entry = |kind, label: &str, text: &str, max: usize, error| {
        let (text, truncated) = clip(text.trim(), max);
        Entry {
            at,
            kind,
            label: label.to_owned(),
            text,
            error,
            truncated,
        }
    };
    match v.get("type").and_then(Value::as_str) {
        Some("user") => {
            // isMeta는 Claude Code가 끼워 넣은 안내문이다
            if v.get("isMeta").and_then(Value::as_bool) == Some(true) {
                return;
            }
            let user_text = |t: &str, out: &mut Vec<Entry>| {
                let t = t.trim();
                if t.starts_with(INTERRUPT_PREFIX) {
                    out.push(entry(
                        EntryKind::Interrupt,
                        "",
                        "사용자가 중단함",
                        MAX_TEXT,
                        false,
                    ));
                } else if !t.is_empty() && !t.starts_with('<') {
                    // <system-reminder>, <command-name> 같은 내부 메시지는 뺀다
                    out.push(entry(EntryKind::User, "", t, MAX_TEXT, false));
                }
            };
            match v.pointer("/message/content") {
                Some(Value::String(s)) => user_text(s, out),
                Some(Value::Array(blocks)) => {
                    for b in blocks {
                        match b.get("type").and_then(Value::as_str) {
                            Some("text") => {
                                user_text(b.get("text").and_then(Value::as_str).unwrap_or(""), out);
                            }
                            Some("tool_result") => {
                                let id = b.get("tool_use_id").and_then(Value::as_str).unwrap_or("");
                                let name = tool_names.get(id).map_or("", String::as_str);
                                let error =
                                    b.get("is_error").and_then(Value::as_bool) == Some(true);
                                let text = result_text(b.get("content"));
                                out.push(entry(
                                    EntryKind::ToolResult,
                                    name,
                                    &text,
                                    MAX_RESULT,
                                    error,
                                ));
                            }
                            _ => {}
                        }
                    }
                }
                _ => {}
            }
        }
        Some("assistant") => {
            let Some(blocks) = v.pointer("/message/content").and_then(Value::as_array) else {
                return;
            };
            for b in blocks {
                match b.get("type").and_then(Value::as_str) {
                    Some("text") => {
                        let t = b.get("text").and_then(Value::as_str).unwrap_or("");
                        if !t.trim().is_empty() {
                            out.push(entry(EntryKind::Assistant, "", t, MAX_TEXT, false));
                        }
                    }
                    Some("tool_use") => {
                        let name = b.get("name").and_then(Value::as_str).unwrap_or("?");
                        if let Some(id) = b.get("id").and_then(Value::as_str) {
                            tool_names.insert(id.to_owned(), name.to_owned());
                        }
                        let input = input_summary(b.get("input"));
                        out.push(entry(EntryKind::ToolCall, name, &input, MAX_INPUT, false));
                    }
                    _ => {}
                }
            }
        }
        Some("attachment") => {
            let Some(a) = v.get("attachment") else { return };
            let kind = a.get("type").and_then(Value::as_str).unwrap_or("");
            let what = match kind {
                "hook_non_blocking_error" => "실패",
                "hook_cancelled" => "시간 초과",
                "hook_blocking_error" => "차단",
                _ => return,
            };
            let name = a.get("hookName").and_then(Value::as_str).unwrap_or("훅");
            let detail = ["stderr", "blockingError"]
                .iter()
                .find_map(|k| {
                    a.get(*k)
                        .and_then(Value::as_str)
                        .filter(|s| !s.trim().is_empty())
                })
                .unwrap_or("");
            let text = if detail.is_empty() {
                what.to_owned()
            } else {
                format!("{what}: {detail}")
            };
            out.push(entry(EntryKind::Hook, name, &text, MAX_RESULT, true));
        }
        _ => {}
    }
}

/// 도구 입력에서 사람이 알아보기 쉬운 값 하나를 고른다. 없으면 JSON 그대로.
fn input_summary(input: Option<&Value>) -> String {
    const KEYS: &[&str] = &[
        "command",
        "file_path",
        "pattern",
        "url",
        "query",
        "skill",
        "description",
        "prompt",
        "path",
    ];
    let Some(input) = input else {
        return String::new();
    };
    KEYS.iter()
        .find_map(|k| input.get(*k).and_then(Value::as_str))
        .map(str::to_owned)
        .unwrap_or_else(|| input.to_string())
}

/// tool_result의 content: 문자열이거나 블록 배열.
fn result_text(content: Option<&Value>) -> String {
    match content {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Array(blocks)) => blocks
            .iter()
            .map(|b| match b.get("type").and_then(Value::as_str) {
                Some("text") => b
                    .get("text")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_owned(),
                Some("image") => "[이미지]".to_owned(),
                _ => String::new(),
            })
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join("\n"),
        _ => String::new(),
    }
}

fn clip(s: &str, max: usize) -> (String, bool) {
    match s.char_indices().nth(max) {
        Some((i, _)) => (s[..i].to_owned(), true),
        None => (s.to_owned(), false),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOG: &str = r#"{"type":"user","timestamp":"2026-12-09T01:00:00Z","message":{"content":"파일 찾아줘"}}
{"type":"user","isMeta":true,"message":{"content":"Caveat: ..."}}
{"type":"user","message":{"content":"<system-reminder>x</system-reminder>"}}
{"type":"assistant","timestamp":"2026-12-09T01:00:01Z","message":{"content":[{"type":"thinking","thinking":"..."},{"type":"text","text":"찾아볼게요."},{"type":"tool_use","id":"t1","name":"Bash","input":{"command":"ls -la","description":"목록"}}]}}
{"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"t1","content":[{"type":"text","text":"a.txt"}]}]}}
{"type":"assistant","message":{"content":[{"type":"tool_use","id":"t2","name":"mcp__figma__get","input":{"node":1}}]}}
{"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"t2","is_error":true,"content":"권한 없음"}]}}
{"type":"attachment","attachment":{"type":"hook_success","hookName":"PostToolUse:Bash","hookEvent":"PostToolUse"}}
{"type":"attachment","attachment":{"type":"hook_non_blocking_error","hookName":"PreToolUse:Bash","hookEvent":"PreToolUse","stderr":"exit 127"}}
not json
{"type":"user","message":{"content":[{"type":"text","text":"[Request interrupted by user for tool use]"}]}}
"#;

    #[test]
    fn reads_turns_tools_results_failed_hooks_and_interrupts() {
        let tmp = tempfile::tempdir().unwrap();
        let p = tmp.path().join("s.jsonl");
        std::fs::write(&p, LOG).unwrap();
        let es = read(&p).unwrap();
        let brief: Vec<(EntryKind, &str, &str, bool)> = es
            .iter()
            .map(|e| (e.kind, e.label.as_str(), e.text.as_str(), e.error))
            .collect();
        assert_eq!(
            brief,
            vec![
                (EntryKind::User, "", "파일 찾아줘", false),
                (EntryKind::Assistant, "", "찾아볼게요.", false),
                (EntryKind::ToolCall, "Bash", "ls -la", false),
                (EntryKind::ToolResult, "Bash", "a.txt", false),
                (
                    EntryKind::ToolCall,
                    "mcp__figma__get",
                    r#"{"node":1}"#,
                    false
                ),
                (EntryKind::ToolResult, "mcp__figma__get", "권한 없음", true),
                (EntryKind::Hook, "PreToolUse:Bash", "실패: exit 127", true),
                (EntryKind::Interrupt, "", "사용자가 중단함", false),
            ]
        );
        assert_eq!(es[0].at.unwrap().to_rfc3339(), "2026-12-09T01:00:00+00:00");
    }

    #[test]
    fn keeps_only_the_latest_entries_with_a_notice() {
        let log: String = (0..25)
            .map(|i| format!("{{\"type\":\"user\",\"message\":{{\"content\":\"m{i}\"}}}}\n"))
            .collect();
        let es = read_from(log.as_bytes(), 10).unwrap();
        assert_eq!(es.len(), 11);
        assert_eq!(es[0].kind, EntryKind::Omitted);
        assert_eq!(es[0].text, "앞의 항목 15개는 생략했습니다.");
        assert_eq!(es[1].text, "m15");
        assert_eq!(es[10].text, "m24");
    }

    #[test]
    fn skips_only_the_line_with_broken_utf8() {
        let mut log = b"{\"type\":\"user\",\"message\":{\"content\":\"\xff\"}}\n".to_vec();
        log.extend_from_slice(b"{\"type\":\"user\",\"message\":{\"content\":\"ok\"}}");
        let es = read_from(&log[..], 10).unwrap();
        assert_eq!(es.len(), 1);
        assert_eq!(es[0].text, "ok");
    }

    #[test]
    fn long_text_is_clipped_by_chars() {
        assert_eq!(clip("가나다라", 2), ("가나".to_owned(), true));
        assert_eq!(clip("가나", 2), ("가나".to_owned(), false));
    }

    #[test]
    fn finds_session_and_subagent_files() {
        let tmp = tempfile::tempdir().unwrap();
        let d = tmp.path();
        std::fs::write(d.join("s1.jsonl"), "").unwrap();
        std::fs::create_dir_all(d.join("s1").join("subagents")).unwrap();
        std::fs::write(d.join("s1").join("subagents").join("agent-a1.jsonl"), "").unwrap();
        assert_eq!(transcript_path(d, "s1"), Some(d.join("s1.jsonl")));
        assert_eq!(
            transcript_path(d, "a1"),
            Some(d.join("s1").join("subagents").join("agent-a1.jsonl"))
        );
        assert_eq!(transcript_path(d, "zz"), None);
    }

    #[test]
    fn rejects_ids_that_escape_the_log_dir() {
        let tmp = tempfile::tempdir().unwrap();
        let d = tmp.path().join("logs");
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(tmp.path().join("outside.jsonl"), "").unwrap();
        assert_eq!(transcript_path(&d, "../outside"), None);
        assert_eq!(transcript_path(&d, "a/b"), None);
        assert_eq!(transcript_path(&d, "a\\b"), None);
        assert_eq!(transcript_path(&d, ""), None);
    }
}
