use chrono::{DateTime, Utc};
use serde_json::Value;

use crate::model::TokenUsage;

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
    pub user_text: Option<String>,
    pub agent_calls: Vec<String>,
    pub tool_results: Vec<String>,
    pub usage: Option<TokenUsage>,
    /// 호출한 도구 이름 (Skill 제외)
    pub tool_uses: Vec<String>,
    /// Skill 도구로 부른 스킬 이름
    pub skills: Vec<String>,
    /// (훅 이벤트, 결과)
    pub hook: Option<(String, HookOutcome)>,
}

pub fn parse_line(line: &str) -> Option<LineFacts> {
    let v: Value = serde_json::from_str(line).ok()?;
    if !v.is_object() {
        return None;
    }
    let mut f = LineFacts {
        timestamp: v
            .get("timestamp")
            .and_then(Value::as_str)
            .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
            .map(|d| d.with_timezone(&Utc)),
        cwd: str_field(&v, "cwd"),
        ..LineFacts::default()
    };
    match v.get("type").and_then(Value::as_str) {
        Some("ai-title") => f.ai_title = str_field(&v, "aiTitle"),
        Some("assistant") => parse_assistant(&v, &mut f),
        Some("user") => parse_user(&v, &mut f),
        Some("attachment") => parse_hook(&v, &mut f),
        _ => {}
    }
    Some(f)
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

fn parse_user(v: &Value, f: &mut LineFacts) {
    match v.pointer("/message/content") {
        Some(Value::String(s)) => f.user_text = Some(s.clone()),
        Some(Value::Array(blocks)) => {
            for b in blocks {
                match b.get("type").and_then(Value::as_str) {
                    Some("tool_result") => {
                        if let Some(id) = b.get("tool_use_id").and_then(Value::as_str) {
                            f.tool_results.push(id.to_owned());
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
