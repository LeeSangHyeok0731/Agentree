//! 노드 하나의 대화 내용. 화면에서 열 때만 기록 파일을 한 줄씩 읽는다.

use std::collections::HashMap;
use std::fs::File;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};

use chrono::{DateTime, Utc};
use serde::Serialize;
use serde_json::Value;

use crate::display::format_tokens;
use crate::i18n::{fill, text};
use crate::locate;
use crate::prompt;
use crate::tail::Position;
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
    /// 컨텍스트를 압축한 자리
    Compact,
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

/// 열어 둔 대화. 읽은 위치를 기억하고 새로 붙은 줄만 이어 읽는다.
/// 항목이 `MAX_ENTRIES`보다 많으면 최근 것만 남기고, 맨 앞에 생략 안내를 넣는다.
/// 파일은 한 줄씩 읽어 기록이 커도 메모리에 통째로 올리지 않는다.
#[derive(Debug)]
pub struct Reader {
    path: PathBuf,
    position: Position,
    tool_names: HashMap<String, String>,
    entries: Vec<Entry>,
    dropped: usize,
    max: usize,
    /// 마지막으로 돌려줬을 때의 (항목 수, 생략한 수). 전체를 다시 돌려줘야 하면 None.
    /// 읽다가 실패해도 남아 있어서, 그때까지 읽은 항목을 다음에 돌려준다.
    reported: Option<(usize, usize)>,
}

/// `Reader::poll`이 찾은 변화.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", content = "entries", rename_all = "snake_case")]
pub enum Change {
    Same,
    /// 뒤에 새로 붙은 항목
    Appended(Vec<Entry>),
    /// 파일이 바뀌었거나 앞을 잘라서, 전체를 다시 그려야 한다
    Reset(Vec<Entry>),
}

impl Reader {
    /// 기록 파일을 끝까지 읽는다. 해석할 수 없는 줄은 건너뛴다.
    pub fn open(path: &Path) -> std::io::Result<Reader> {
        Reader::with_max(path, MAX_ENTRIES)
    }

    fn with_max(path: &Path, max: usize) -> std::io::Result<Reader> {
        let mut r = Reader {
            path: path.to_owned(),
            position: Position::default(),
            tool_names: HashMap::new(),
            entries: Vec::new(),
            dropped: 0,
            max,
            reported: None,
        };
        r.read_more()?;
        r.trim(max);
        r.reported = Some((r.entries.len(), r.dropped));
        Ok(r)
    }

    /// 지금까지 읽은 항목.
    pub fn entries(&self) -> Vec<Entry> {
        let notice = (self.dropped > 0).then(|| Entry {
            at: None,
            kind: EntryKind::Omitted,
            label: String::new(),
            text: fill("conv.omitted", &[("n", &self.dropped)]),
            error: false,
            truncated: false,
        });
        notice
            .into_iter()
            .chain(self.entries.iter().cloned())
            .collect()
    }

    /// 마지막으로 읽은 뒤 바뀐 것을 읽는다.
    pub fn poll(&mut self) -> std::io::Result<Change> {
        self.read_more()?;
        let now = (self.entries.len(), self.dropped);
        Ok(match self.reported.replace(now) {
            Some((_, dropped)) if dropped != self.dropped => Change::Reset(self.entries()),
            Some((len, _)) if len == self.entries.len() => Change::Same,
            Some((len, _)) => Change::Appended(self.entries[len..].to_vec()),
            None => Change::Reset(self.entries()),
        })
    }

    /// 새 줄을 모두 읽는다. 다른 파일로 바뀌었으면 처음부터 읽는다.
    fn read_more(&mut self) -> std::io::Result<()> {
        let mut file = File::open(&self.path)?;
        if self.position.resume(&mut file)? {
            self.tool_names.clear();
            self.entries.clear();
            self.dropped = 0;
            self.reported = None;
        }
        self.read_lines(BufReader::new(file))
    }

    fn read_lines(&mut self, mut reader: impl BufRead) -> std::io::Result<()> {
        let mut buf = Vec::new();
        loop {
            buf.clear();
            if reader.read_until(b'\n', &mut buf)? == 0 {
                break;
            }
            // 깨진 UTF-8이 섞여도 그 줄만 건너뛰도록 줄 단위로 해석한다
            match serde_json::from_slice::<Value>(&buf) {
                Ok(v) => parse(&v, &mut self.tool_names, &mut self.entries),
                // 쓰는 중인 마지막 줄은 다음에 처음부터 다시 읽는다
                Err(_) if buf.last() != Some(&b'\n') => break,
                Err(_) => {}
            }
            self.position.advance(&buf);
            // 매 줄마다 앞을 지우면 느리므로 두 배가 됐을 때 한 번에 자른다
            if self.entries.len() > self.max * 2 {
                self.trim(self.max);
            }
        }
        Ok(())
    }

    fn trim(&mut self, max: usize) {
        let cut = self.entries.len().saturating_sub(max);
        self.entries.drain(..cut);
        self.dropped += cut;
    }
}

/// 기록 한 줄을 화면에 보일 항목으로 바꿔 붙인다.
fn parse(v: &Value, tool_names: &mut HashMap<String, String>, out: &mut Vec<Entry>) {
    let at = str_at(v, "timestamp")
        .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
        .map(|d| d.with_timezone(&Utc));
    let first = out.len();
    match str_at(v, "type") {
        Some("user") => parse_user(v, tool_names, out),
        Some("assistant") => parse_assistant(v, tool_names, out),
        Some("system") => out.extend(parse_compact(v)),
        Some("attachment") => out.extend(parse_hook(v)),
        _ => {}
    }
    for e in &mut out[first..] {
        e.at = at;
    }
}

fn str_at<'a>(v: &'a Value, key: &str) -> Option<&'a str> {
    v.get(key).and_then(Value::as_str)
}

fn is_true(v: &Value, key: &str) -> bool {
    v.get(key).and_then(Value::as_bool) == Some(true)
}

/// 시각은 `parse`가 채운다.
fn entry(kind: EntryKind, label: &str, text: &str, max: usize, error: bool) -> Entry {
    let (text, truncated) = clip(text.trim(), max);
    Entry {
        at: None,
        kind,
        label: label.to_owned(),
        text,
        error,
        truncated,
    }
}

/// 사용자가 친 글과 도구의 결과.
fn parse_user(v: &Value, tool_names: &HashMap<String, String>, out: &mut Vec<Entry>) {
    // isMeta는 Claude Code가 끼워 넣은 안내문, isCompactSummary는 압축하며 만든 요약문이다
    if is_true(v, "isMeta") || is_true(v, "isCompactSummary") {
        return;
    }
    match v.pointer("/message/content") {
        Some(Value::String(s)) => out.extend(user_text(s)),
        Some(Value::Array(blocks)) => {
            for b in blocks {
                match str_at(b, "type") {
                    Some("text") => out.extend(user_text(str_at(b, "text").unwrap_or(""))),
                    Some("tool_result") => {
                        let id = str_at(b, "tool_use_id").unwrap_or("");
                        let name = tool_names.get(id).map_or("", String::as_str);
                        let text = result_text(b.get("content"));
                        let error = is_true(b, "is_error");
                        out.push(entry(EntryKind::ToolResult, name, &text, MAX_RESULT, error));
                    }
                    _ => {}
                }
            }
        }
        _ => {}
    }
}

fn user_text(t: &str) -> Option<Entry> {
    let t = t.trim();
    if t.starts_with(INTERRUPT_PREFIX) {
        let notice = text("conv.interrupted");
        return Some(entry(EntryKind::Interrupt, "", notice, MAX_TEXT, false));
    }
    prompt::shown(t).map(|t| entry(EntryKind::User, "", &t, MAX_TEXT, false))
}

/// 답과 도구 호출. 결과에 이름을 붙일 수 있게 호출한 도구를 기억한다.
fn parse_assistant(v: &Value, tool_names: &mut HashMap<String, String>, out: &mut Vec<Entry>) {
    let Some(blocks) = v.pointer("/message/content").and_then(Value::as_array) else {
        return;
    };
    for b in blocks {
        match str_at(b, "type") {
            Some("text") => {
                let t = str_at(b, "text").unwrap_or("");
                if !t.trim().is_empty() {
                    out.push(entry(EntryKind::Assistant, "", t, MAX_TEXT, false));
                }
            }
            Some("tool_use") => {
                let name = str_at(b, "name").unwrap_or("?");
                if let Some(id) = str_at(b, "id") {
                    tool_names.insert(id.to_owned(), name.to_owned());
                }
                let input = input_summary(b.get("input"));
                out.push(entry(EntryKind::ToolCall, name, &input, MAX_INPUT, false));
            }
            _ => {}
        }
    }
}

/// 대화를 압축했다는 표시.
fn parse_compact(v: &Value) -> Option<Entry> {
    if str_at(v, "subtype") != Some("compact_boundary") {
        return None;
    }
    let size = |k: &str| {
        v.pointer(&format!("/compactMetadata/{k}"))
            .and_then(Value::as_u64)
            .map(format_tokens)
    };
    let notice = match (size("preTokens"), size("postTokens")) {
        (Some(pre), Some(post)) => fill("conv.compact_sizes", &[("pre", &pre), ("post", &post)]),
        _ => text("conv.compact").to_owned(),
    };
    Some(entry(EntryKind::Compact, "", &notice, MAX_TEXT, false))
}

/// 실패했거나 막은 훅. 잘 끝난 훅은 보여주지 않는다.
fn parse_hook(v: &Value) -> Option<Entry> {
    let a = v.get("attachment")?;
    let what = match str_at(a, "type")? {
        "hook_non_blocking_error" => text("conv.hook_failed"),
        "hook_cancelled" => text("conv.hook_timeout"),
        "hook_blocking_error" => text("conv.hook_blocked"),
        _ => return None,
    };
    let name = str_at(a, "hookName").unwrap_or_else(|| text("conv.hook"));
    let detail = ["stderr", "blockingError"]
        .iter()
        .find_map(|k| str_at(a, k).filter(|s| !s.trim().is_empty()));
    let notice = match detail {
        Some(detail) => fill("conv.hook_detail", &[("what", &what), ("detail", &detail)]),
        None => what.to_owned(),
    };
    Some(entry(EntryKind::Hook, name, &notice, MAX_RESULT, true))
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
                Some("image") => text("conv.image").to_owned(),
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
        let es = Reader::open(&p).unwrap().entries();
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
    fn shows_messages_that_start_with_a_paste_or_a_tag() {
        let tmp = tempfile::tempdir().unwrap();
        let p = tmp.path().join("s.jsonl");
        let log: String = [
            "<pasted_content id=\"1a\">\n오류 로그\n</pasted_content id=\"1a\">\n이거 고쳐줘",
            "<div>가 왜 안 보여?",
            "<task-notification>끝</task-notification>",
        ]
        .iter()
        .map(|t| serde_json::json!({"type":"user","message":{"content":t}}).to_string() + "\n")
        .collect();
        std::fs::write(&p, log).unwrap();
        let es = Reader::open(&p).unwrap().entries();
        let texts: Vec<&str> = es.iter().map(|e| e.text.as_str()).collect();
        assert_eq!(texts, ["오류 로그\n\n이거 고쳐줘", "<div>가 왜 안 보여?"]);
    }

    #[test]
    fn marks_compaction_and_hides_its_summary() {
        let tmp = tempfile::tempdir().unwrap();
        let p = tmp.path().join("s.jsonl");
        let log = r#"{"type":"system","subtype":"turn_duration","durationMs":5}
{"type":"system","subtype":"compact_boundary","content":"Conversation compacted","compactMetadata":{"preTokens":367150,"postTokens":70667}}
{"type":"user","isCompactSummary":true,"message":{"content":"This session is being continued"}}
{"type":"system","subtype":"compact_boundary"}
"#;
        std::fs::write(&p, log).unwrap();
        let es = Reader::open(&p).unwrap().entries();
        assert!(es.iter().all(|e| e.kind == EntryKind::Compact));
        let texts: Vec<&str> = es.iter().map(|e| e.text.as_str()).collect();
        assert_eq!(texts, ["컨텍스트 압축 367.2k → 70.7k", "컨텍스트 압축"]);
    }

    #[test]
    fn keeps_only_the_latest_entries_with_a_notice() {
        let log: String = (0..25)
            .map(|i| format!("{{\"type\":\"user\",\"message\":{{\"content\":\"m{i}\"}}}}\n"))
            .collect();
        let tmp = tempfile::tempdir().unwrap();
        let p = tmp.path().join("s.jsonl");
        std::fs::write(&p, log).unwrap();
        let es = Reader::with_max(&p, 10).unwrap().entries();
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
        let tmp = tempfile::tempdir().unwrap();
        let p = tmp.path().join("s.jsonl");
        std::fs::write(&p, log).unwrap();
        let es = Reader::open(&p).unwrap().entries();
        assert_eq!(es.len(), 1);
        assert_eq!(es[0].text, "ok");
    }

    #[test]
    fn poll_returns_only_what_was_added() {
        use std::io::Write;
        let tmp = tempfile::tempdir().unwrap();
        let p = tmp.path().join("s.jsonl");
        let line = |t: &str| format!("{{\"type\":\"user\",\"message\":{{\"content\":\"{t}\"}}}}\n");
        let append = |t: &str| {
            let mut f = std::fs::OpenOptions::new().append(true).open(&p).unwrap();
            f.write_all(t.as_bytes()).unwrap();
        };
        let texts = |c: &Change| -> (char, Vec<String>) {
            let (k, es) = match c {
                Change::Same => return ('s', vec![]),
                Change::Appended(es) => ('a', es),
                Change::Reset(es) => ('r', es),
            };
            (k, es.iter().map(|e| e.text.clone()).collect())
        };
        std::fs::write(&p, line("m0")).unwrap();
        let mut r = Reader::with_max(&p, 2).unwrap();
        assert_eq!(r.poll().unwrap(), Change::Same);

        // 쓰는 중인 줄은 끝난 뒤에 한 번만 나온다
        let m1 = line("m1");
        append(&m1[..20]);
        assert_eq!(r.poll().unwrap(), Change::Same);
        append(&m1[20..]);
        assert_eq!(texts(&r.poll().unwrap()), ('a', vec!["m1".to_owned()]));
        assert_eq!(r.poll().unwrap(), Change::Same);

        // 두 배를 넘으면 앞을 자르고 전체를 돌려준다
        for t in ["m2", "m3"] {
            append(&line(t));
        }
        assert_eq!(texts(&r.poll().unwrap()).0, 'a');
        append(&line("m4"));
        let (k, got) = texts(&r.poll().unwrap());
        assert_eq!(k, 'r');
        assert_eq!(got, ["앞의 항목 3개는 생략했습니다.", "m3", "m4"]);

        // 다른 파일로 바뀌면 처음부터
        std::fs::write(&p, line("new")).unwrap();
        assert_eq!(texts(&r.poll().unwrap()), ('r', vec!["new".to_owned()]));
    }

    #[test]
    fn poll_returns_what_was_read_before_a_failure() {
        use std::io::Read;
        struct Broken;
        impl Read for Broken {
            fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
                Err(std::io::ErrorKind::PermissionDenied.into())
            }
        }
        let tmp = tempfile::tempdir().unwrap();
        let p = tmp.path().join("s.jsonl");
        let line = |t: &str| format!("{{\"type\":\"user\",\"message\":{{\"content\":\"{t}\"}}}}\n");
        std::fs::write(&p, line("m0")).unwrap();
        let mut r = Reader::open(&p).unwrap();

        // m1까지 읽고 실패한 뒤 m2가 더 붙었다
        let m1 = line("m1");
        assert!(
            r.read_lines(BufReader::new(m1.as_bytes().chain(Broken)))
                .is_err()
        );
        std::fs::write(&p, [line("m0"), m1, line("m2")].concat()).unwrap();
        let Change::Appended(es) = r.poll().unwrap() else {
            panic!("뒤에 붙은 것만 와야 한다");
        };
        let texts: Vec<&str> = es.iter().map(|e| e.text.as_str()).collect();
        assert_eq!(texts, ["m1", "m2"]);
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
