use std::fmt;

use chrono::{DateTime, Utc};
use serde::de::{DeserializeSeed, Deserializer, Error, IgnoredAny, MapAccess, SeqAccess, Visitor};
use serde_json::{Map, Value};

use crate::model::{Cost, TokenUsage};

/// Agent(서브에이전트 실행) 도구의 이름. 예전 버전은 "Task"였다.
pub const AGENT_TOOL_NAMES: &[&str] = &["Agent", "Task"];

/// 훅 한 번의 결과.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HookOutcome {
    Ok,
    Failed,
    Blocked,
}

/// jsonl 한 줄에서 Agentree가 필요한 사실만 뽑은 것.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct LineFacts {
    pub timestamp: Option<DateTime<Utc>>,
    pub cwd: Option<String>,
    pub model: Option<String>,
    pub message_id: Option<String>,
    pub ai_title: Option<String>,
    /// 사용자가 직접 지은 세션 이름. 빈 문자열일 수 있다.
    pub custom_title: Option<String>,
    pub user_text: Option<String>,
    pub agent_calls: Vec<String>,
    pub tool_results: Vec<String>,
    pub usage: Option<TokenUsage>,
    /// 컨텍스트를 압축한 뒤 남은 토큰
    pub compacted_to: Option<u64>,
    /// 세션이 끝날 때 적히는 누적 비용
    pub cost: Option<Cost>,
    /// `gh pr create`를 실행한 도구 호출
    pub pr_creates: Vec<String>,
    /// (도구 호출, 그 결과에 한 줄로 나온 PR 주소)
    pub result_prs: Vec<(String, String)>,
    /// 호출한 도구 이름 (Skill 제외)
    pub tool_uses: Vec<String>,
    /// Skill 도구로 부른 스킬 이름
    pub skills: Vec<String>,
    /// (훅 이벤트, 결과)
    pub hook: Option<(String, HookOutcome)>,
    /// 대화를 다른 세션으로 넘겼다는 표시
    pub continued: bool,
}

/// jsonl 한 줄에서 지금 읽는 자리. 기록의 대부분은 도구 결과와 파일 내용이라, 쓰는 값만
/// `Value`로 만들고 나머지는 메모리에 올리지 않고 건너뛴다.
#[derive(Clone, Copy)]
enum Part {
    Line,
    Message,
    Usage,
    /// `message.content`: 문자열이거나 블록의 배열
    Content,
    Input,
    /// 도구 결과. 길 수 있어서 PR 주소만 남긴다.
    Output,
    Attachment,
    Compact,
    /// 더 들어갈 것이 없는 값
    Leaf,
}

impl Part {
    /// 이 자리의 객체에서 `key`의 값을 쓰면 그 값의 자리.
    fn child(self, key: &str) -> Option<Part> {
        match (self, key) {
            (Part::Line, "message") => Some(Part::Message),
            (Part::Line, "attachment") => Some(Part::Attachment),
            (Part::Line, "compactMetadata") => Some(Part::Compact),
            (Part::Message, "usage") => Some(Part::Usage),
            (Part::Message, "content") => Some(Part::Content),
            (Part::Content, "input") => Some(Part::Input),
            (Part::Content, "content") | (Part::Output, "text") => Some(Part::Output),
            (
                Part::Line,
                "type"
                | "timestamp"
                | "cwd"
                | "aiTitle"
                | "customTitle"
                | "totalCostUSD"
                | "hasUnknownModelCost",
            )
            | (Part::Message, "model" | "id")
            | (
                Part::Usage,
                "input_tokens"
                | "output_tokens"
                | "cache_read_input_tokens"
                | "cache_creation_input_tokens",
            )
            | (Part::Content, "type" | "name" | "id" | "tool_use_id" | "text")
            | (Part::Input, "skill" | "command")
            | (Part::Compact, "postTokens")
            | (Part::Attachment, "type" | "hookEvent") => Some(Part::Leaf),
            _ => None,
        }
    }
}

impl<'de> DeserializeSeed<'de> for Part {
    type Value = Value;

    fn deserialize<D: Deserializer<'de>>(self, d: D) -> Result<Value, D::Error> {
        d.deserialize_any(self)
    }
}

impl<'de> Visitor<'de> for Part {
    type Value = Value;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("JSON 값")
    }

    fn visit_bool<E: Error>(self, v: bool) -> Result<Value, E> {
        Ok(v.into())
    }

    fn visit_i64<E: Error>(self, v: i64) -> Result<Value, E> {
        Ok(v.into())
    }

    fn visit_u64<E: Error>(self, v: u64) -> Result<Value, E> {
        Ok(v.into())
    }

    fn visit_f64<E: Error>(self, v: f64) -> Result<Value, E> {
        Ok(v.into())
    }

    fn visit_str<E: Error>(self, v: &str) -> Result<Value, E> {
        Ok(match self {
            Part::Output => pr_line(v).unwrap_or_default().into(),
            _ => v.into(),
        })
    }

    fn visit_string<E: Error>(self, v: String) -> Result<Value, E> {
        match self {
            Part::Output => self.visit_str(&v),
            _ => Ok(v.into()),
        }
    }

    fn visit_unit<E: Error>(self) -> Result<Value, E> {
        Ok(Value::Null)
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Value, A::Error> {
        // 배열을 쓰는 자리는 content와 도구 결과뿐이다
        if !matches!(self, Part::Content | Part::Output) {
            while seq.next_element::<IgnoredAny>()?.is_some() {}
            return Ok(Value::Array(Vec::new()));
        }
        let mut out = Vec::new();
        while let Some(v) = seq.next_element_seed(self)? {
            out.push(v);
        }
        Ok(Value::Array(out))
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Value, A::Error> {
        let mut out = Map::new();
        while let Some(key) = map.next_key::<String>()? {
            if let Some(part) = self.child(&key) {
                out.insert(key, map.next_value_seed(part)?);
            } else {
                map.next_value::<IgnoredAny>()?;
            }
        }
        Ok(Value::Object(out))
    }
}

/// 쓰는 값만 담은 `Value`. 올바른 JSON 하나가 아니면 None.
fn read_used(line: &str) -> Option<Value> {
    let mut d = serde_json::Deserializer::from_str(line);
    let v = Part::Line.deserialize(&mut d).ok()?;
    d.end().ok()?;
    Some(v)
}

pub fn parse_line(line: &str) -> Option<LineFacts> {
    facts(&read_used(line)?)
}

fn facts(v: &Value) -> Option<LineFacts> {
    if !v.is_object() {
        return None;
    }
    let mut f = LineFacts {
        timestamp: v
            .get("timestamp")
            .and_then(Value::as_str)
            .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
            .map(|d| d.with_timezone(&Utc)),
        cwd: str_field(v, "cwd"),
        ..LineFacts::default()
    };
    match v.get("type").and_then(Value::as_str) {
        Some("ai-title") => f.ai_title = str_field(v, "aiTitle"),
        Some("custom-title") => f.custom_title = str_field(v, "customTitle"),
        Some("assistant") => parse_assistant(v, &mut f),
        Some("user") => parse_user(v, &mut f),
        Some("attachment") => parse_hook(v, &mut f),
        Some("cost-state") => {
            f.cost = v
                .get("totalCostUSD")
                .and_then(Value::as_f64)
                .map(|usd| Cost {
                    usd,
                    partial: v.get("hasUnknownModelCost").and_then(Value::as_bool) == Some(true),
                });
        }
        Some("continued-in") => f.continued = true,
        Some("system") => {
            f.compacted_to = v
                .pointer("/compactMetadata/postTokens")
                .and_then(Value::as_u64);
        }
        _ => {}
    }
    Some(f)
}

/// 브라우저로 열어도 되는 주소인지. 기록에는 무엇이든 들어 있을 수 있다.
fn is_web_url(url: &str) -> bool {
    url.strip_prefix("https://").is_some_and(|rest| {
        !rest.is_empty()
            && rest
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "-._~/:?#=&%+".contains(c))
    })
}

/// 도구 결과에서 한 줄을 통째로 차지하는 첫 PR 주소. `gh pr create`는 만든 PR을 이렇게 알린다.
/// 안내문에 섞인 주소는 다른 PR일 수 있고, 이미 있던 PR은 만든 것이 아니다.
fn pr_line(text: &str) -> Option<&str> {
    let mut before = "";
    text.lines().map(str::trim).find(|line| {
        let existed = std::mem::replace(&mut before, line).ends_with("already exists:");
        !existed && is_pr_url(line)
    })
}

/// `https://<호스트>/<소유자>/<저장소>/pull/<번호>`인지. 회사용 GitHub도 있어 호스트는 가리지 않는다.
fn is_pr_url(url: &str) -> bool {
    is_web_url(url)
        && url.split_once("/pull/").is_some_and(|(repo, number)| {
            repo.split('/').count() == 5
                && !number.is_empty()
                && number.bytes().all(|b| b.is_ascii_digit())
        })
}

fn str_field(v: &Value, key: &str) -> Option<String> {
    v.get(key).and_then(Value::as_str).map(str::to_owned)
}

fn parse_assistant(v: &Value, f: &mut LineFacts) {
    let Some(msg) = v.get("message") else { return };
    if let Some(m) = msg.get("model").and_then(Value::as_str) {
        // "<synthetic>" 같은 내부 표시는 모델이 아니다
        if !m.starts_with('<') {
            f.model = Some(m.to_owned());
        }
    }
    f.message_id = str_field(msg, "id");
    if let Some(u) = msg.get("usage") {
        let n = |k: &str| u.get(k).and_then(Value::as_u64).unwrap_or(0);
        f.usage = Some(TokenUsage {
            input: n("input_tokens"),
            output: n("output_tokens"),
            cache_read: n("cache_read_input_tokens"),
            cache_creation: n("cache_creation_input_tokens"),
        });
    }
    if let Some(blocks) = msg.get("content").and_then(Value::as_array) {
        for b in blocks {
            let is_tool_use = b.get("type").and_then(Value::as_str) == Some("tool_use");
            let is_agent = b
                .get("name")
                .and_then(Value::as_str)
                .is_some_and(|n| AGENT_TOOL_NAMES.contains(&n));
            if is_tool_use
                && is_agent
                && let Some(id) = b.get("id").and_then(Value::as_str)
            {
                f.agent_calls.push(id.to_owned());
            }
            if is_tool_use
                && b.pointer("/input/command")
                    .and_then(Value::as_str)
                    .is_some_and(|c| c.contains("gh pr create"))
                && let Some(id) = b.get("id").and_then(Value::as_str)
            {
                f.pr_creates.push(id.to_owned());
            }
            if is_tool_use && let Some(name) = b.get("name").and_then(Value::as_str) {
                if name == "Skill" {
                    if let Some(skill) = b.pointer("/input/skill").and_then(Value::as_str) {
                        f.skills.push(skill.to_owned());
                    }
                } else {
                    f.tool_uses.push(name.to_owned());
                }
            }
        }
    }
}

fn parse_hook(v: &Value, f: &mut LineFacts) {
    let Some(a) = v.get("attachment") else { return };
    let outcome = match a.get("type").and_then(Value::as_str) {
        Some("hook_success") => HookOutcome::Ok,
        Some("hook_non_blocking_error" | "hook_cancelled") => HookOutcome::Failed,
        Some("hook_blocking_error") => HookOutcome::Blocked,
        // hook_additional_context 등은 실행 기록이 아니다
        _ => return,
    };
    if let Some(event) = a.get("hookEvent").and_then(Value::as_str) {
        f.hook = Some((event.to_owned(), outcome));
    }
}

/// "mcp__서버__도구" → (서버, 도구). MCP 도구가 아니면 None.
pub fn split_mcp(name: &str) -> Option<(&str, &str)> {
    let rest = name.strip_prefix("mcp__")?;
    rest.split_once("__")
}

/// 도구 결과 블록에 나온 PR 주소. 결과는 문자열이거나 글 블록의 배열이다.
fn result_pr(block: &Value) -> Option<&str> {
    match block.get("content")? {
        Value::String(s) => pr_line(s),
        Value::Array(parts) => parts
            .iter()
            .filter_map(|p| p.get("text").and_then(Value::as_str))
            .find_map(pr_line),
        _ => None,
    }
}

fn parse_user(v: &Value, f: &mut LineFacts) {
    match v.pointer("/message/content") {
        Some(Value::String(s)) => f.user_text = Some(s.clone()),
        Some(Value::Array(blocks)) => {
            for b in blocks {
                match b.get("type").and_then(Value::as_str) {
                    Some("tool_result") => {
                        if let Some(id) = b.get("tool_use_id").and_then(Value::as_str) {
                            f.tool_results.push(id.to_owned());
                            if let Some(url) = result_pr(b) {
                                f.result_prs.push((id.to_owned(), url.to_owned()));
                            }
                        }
                    }
                    Some("text") if f.user_text.is_none() => {
                        f.user_text = str_field(b, "text");
                    }
                    _ => {}
                }
            }
        }
        _ => {}
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skipping_unused_values_gives_the_same_facts() {
        let lines = [
            r#"{"type":"assistant","cwd":"/p","timestamp":"2026-12-03T03:08:43Z","extra":{"a":[1,{"b":null}]},"message":{"id":"m","model":"claude-x","content":[{"type":"text","text":"hi"},{"type":"tool_use","id":"t","name":"Agent","input":{"prompt":"p","text":"q"}},{"type":"tool_use","id":"s","name":"Skill","input":{"skill":"k","args":[1]}}],"usage":{"input_tokens":3,"output_tokens":4,"server_tool_use":{"x":1}}}}"#,
            r#"{"type":"user","message":{"content":"질문\n둘째 줄"}}"#,
            r#"{"type":"user","toolUseResult":{"content":"big"},"message":{"content":[{"type":"tool_result","tool_use_id":"t","content":[{"type":"text","text":"안 씀"}]},{"type":"text","text":"씀"}]}}"#,
            r#"{"type":"attachment","attachment":{"type":"hook_success","hookEvent":"Stop","stdout":"x"}}"#,
            r#"{"type":"ai-title","aiTitle":"제목"}"#,
            r#"{"type":"cost-state","totalCostUSD":1.5,"hasUnknownModelCost":true,"modelUsage":{"m":{"costUSD":1.5}}}"#,
            r#"{"type":"assistant","message":{"content":[{"type":"tool_use","id":"p","name":"Bash","input":{"command":"gh pr create","description":"d"}}]}}"#,
            r#"{"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"p","content":"안 씀\nhttps://github.com/o/r/pull/7"}]}}"#,
            r#"{"type":"system","subtype":"compact_boundary","compactMetadata":{"preTokens":9,"postTokens":5}}"#,
            // 자리마다 다른 형식이 와도 오류가 아니라 값이 없는 것으로 본다
            r#"{"type":1,"cwd":["x"],"timestamp":{},"message":[{"content":"x"}]}"#,
            r#"{"type":"assistant","message":{"id":-1,"model":1.5,"usage":[1],"content":{"type":"text"}}}"#,
            r#"{"type":"user","message":{"content":[1,"x",null,true,[{"type":"text","text":"x"}]]}}"#,
            "[]",
            "\"x\"",
            "{",
            "{} {}",
            "",
        ];
        for line in lines {
            let whole = serde_json::from_str::<Value>(line).ok();
            assert_eq!(parse_line(line), whole.as_ref().and_then(facts), "{line}");
        }
        // 비교가 헛돌지 않는지: 실제로 값을 뽑고, 쓰지 않는 값은 버린다
        let f = parse_line(lines[0]).unwrap();
        assert_eq!(
            (f.agent_calls, f.skills),
            (vec!["t".into()], vec!["k".into()])
        );
        assert_eq!(parse_line(lines[8]).unwrap().compacted_to, Some(5));
        for i in [2, 7] {
            assert!(!read_used(lines[i]).unwrap().to_string().contains("안 씀"));
        }
    }

    #[test]
    fn assistant_line_gives_model_usage_and_agent_calls() {
        let line = r#"{"type":"assistant","cwd":"C:\\proj","timestamp":"2026-12-03T03:08:43.608Z",
            "message":{"id":"msg_1","model":"claude-opus-5-5","content":[
                {"type":"text","text":"hi"},
                {"type":"tool_use","id":"toolu_A","name":"Agent","input":{}},
                {"type":"tool_use","id":"toolu_B","name":"Bash","input":{}}],
            "usage":{"input_tokens":3,"output_tokens":4,"cache_read_input_tokens":5,"cache_creation_input_tokens":6}}}"#
            .replace('\n', "");
        let f = parse_line(&line).unwrap();
        assert_eq!(f.model.as_deref(), Some("claude-opus-5-5"));
        assert_eq!(f.message_id.as_deref(), Some("msg_1"));
        assert_eq!(f.cwd.as_deref(), Some("C:\\proj"));
        assert_eq!(f.agent_calls, vec!["toolu_A".to_string()]);
        assert_eq!(
            f.usage,
            Some(TokenUsage {
                input: 3,
                output: 4,
                cache_read: 5,
                cache_creation: 6
            })
        );
        assert_eq!(
            f.timestamp.unwrap().to_rfc3339(),
            "2026-12-03T03:08:43.608+00:00"
        );
    }

    #[test]
    fn tool_uses_skills_and_hooks_are_collected() {
        let line = r#"{"type":"assistant","message":{"content":[
            {"type":"tool_use","id":"1","name":"Bash","input":{}},
            {"type":"tool_use","id":"2","name":"Skill","input":{"skill":"superpowers:brainstorming"}},
            {"type":"tool_use","id":"3","name":"mcp__claude-artifacts__publish_version","input":{}}]}}"#
            .replace('\n', "");
        let f = parse_line(&line).unwrap();
        assert_eq!(
            f.tool_uses,
            vec!["Bash", "mcp__claude-artifacts__publish_version"]
        );
        assert_eq!(f.skills, vec!["superpowers:brainstorming"]);
        assert_eq!(
            split_mcp("mcp__claude-artifacts__publish_version"),
            Some(("claude-artifacts", "publish_version"))
        );
        assert_eq!(split_mcp("Bash"), None);

        let hook = |t: &str| {
            parse_line(&format!(
                r#"{{"type":"attachment","attachment":{{"type":"{t}","hookEvent":"PostToolUse"}}}}"#
            ))
            .unwrap()
            .hook
        };
        assert_eq!(
            hook("hook_success"),
            Some(("PostToolUse".into(), HookOutcome::Ok))
        );
        assert_eq!(
            hook("hook_cancelled"),
            Some(("PostToolUse".into(), HookOutcome::Failed))
        );
        assert_eq!(
            hook("hook_blocking_error"),
            Some(("PostToolUse".into(), HookOutcome::Blocked))
        );
        assert_eq!(hook("hook_additional_context"), None);
    }

    #[test]
    fn cost_is_read() {
        let f = parse_line(r#"{"type":"cost-state","totalCostUSD":3}"#).unwrap();
        let cost = Cost {
            usd: 3.0,
            partial: false,
        };
        assert_eq!(f.cost, Some(cost));
    }

    #[test]
    fn pr_create_calls_are_collected() {
        let calls = |name: &str, command: &str| {
            let line = serde_json::json!({"type":"assistant","message":{"content":[
                {"type":"tool_use","id":"t","name":name,"input":{"command":command}}]}});
            parse_line(&line.to_string()).unwrap().pr_creates
        };
        assert_eq!(calls("Bash", "git push && gh pr create --fill"), ["t"]);
        assert_eq!(calls("PowerShell", "gh pr create --fill"), ["t"]);
        assert!(calls("Bash", "gh pr merge 47; gh pr view 46").is_empty());
    }

    #[test]
    fn result_pr_is_a_url_on_its_own_line() {
        let url = "https://github.com/o/r/pull/7";
        let pr = |content: Value| {
            let line = serde_json::json!({"type":"user","message":{"content":[
                {"type":"tool_result","tool_use_id":"t","content":content}]}});
            parse_line(&line.to_string()).unwrap().result_prs
        };
        let found = vec![("t".to_owned(), url.to_owned())];
        let hint = "gh event listen --resource https://github.com/o/r/pull/46 --event x";
        assert_eq!(pr(format!("pushed\r\n{url}\r\n{hint}").into()), found);
        assert_eq!(
            pr(serde_json::json!([{"type":"text","text":format!("ok\n{url}")}])),
            found
        );
        for other in [
            hint.to_owned(),
            format!("a pull request for branch \"x\" into branch \"main\" already exists:\n{url}"),
            format!("{url}/files"),
            "https://github.com/o/r/actions/runs/7".into(),
            "http://github.com/o/r/pull/7".into(),
            "https://a\"&x/o/r/pull/7".into(),
        ] {
            assert_eq!(pr(other.clone().into()), [], "{other}");
        }
    }

    #[test]
    fn synthetic_model_is_ignored() {
        let f =
            parse_line(r#"{"type":"assistant","message":{"model":"<synthetic>","content":[]}}"#)
                .unwrap();
        assert_eq!(f.model, None);
    }

    #[test]
    fn user_string_content_is_user_text() {
        let f = parse_line(
            r#"{"type":"user","message":{"role":"user","content":"로그인 기능 만들어줘"}}"#,
        )
        .unwrap();
        assert_eq!(f.user_text.as_deref(), Some("로그인 기능 만들어줘"));
    }

    #[test]
    fn user_tool_result_is_collected() {
        let f = parse_line(
            r#"{"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"toolu_A","content":"x"}]}}"#,
        )
        .unwrap();
        assert_eq!(f.tool_results, vec!["toolu_A".to_string()]);
        assert_eq!(f.user_text, None);
    }

    #[test]
    fn custom_title_line() {
        let f = parse_line(r#"{"type":"custom-title","customTitle":"내 이름","sessionId":"s"}"#)
            .unwrap();
        assert_eq!(f.custom_title.as_deref(), Some("내 이름"));
        assert_eq!(f.ai_title, None);
    }

    #[test]
    fn ai_title_line() {
        let f = parse_line(r#"{"type":"ai-title","aiTitle":"설계 브레인스토밍","sessionId":"s"}"#)
            .unwrap();
        assert_eq!(f.ai_title.as_deref(), Some("설계 브레인스토밍"));
    }

    #[test]
    fn unknown_type_and_fields_are_fine() {
        let f = parse_line(r#"{"type":"mode","mode":"normal","whatever":[1,2]}"#).unwrap();
        assert_eq!(f, LineFacts::default());
    }

    #[test]
    fn broken_line_is_none() {
        assert!(parse_line(r#"{"type":"assistant","mess"#).is_none());
        assert!(parse_line("[1,2,3]").is_none());
    }
}
