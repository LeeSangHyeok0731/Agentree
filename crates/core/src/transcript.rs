use std::collections::HashSet;

use chrono::{DateTime, Utc};

use crate::model::{Activity, Cost, TokenUsage};
use crate::prompt;
use crate::record::{HookOutcome, LineFacts, split_mcp};

/// 제목 대체값(첫 질문)의 최대 글자 수.
pub const TITLE_MAX_CHARS: usize = 40;

/// 사용자가 Esc로 중단하면 Claude Code가 남기는 메시지의 앞부분.
pub const INTERRUPT_PREFIX: &str = "[Request interrupted by user";

/// 기록 파일 하나(세션 또는 서브에이전트)에서 누적한 상태.
#[derive(Debug, Default, Clone)]
pub struct Transcript {
    pub cwd: Option<String>,
    pub model_history: Vec<String>,
    pub ai_title: Option<String>,
    /// 사용자가 직접 지은 세션 이름
    pub custom_title: Option<String>,
    pub first_prompt: Option<String>,
    pub started_at: Option<DateTime<Utc>>,
    pub last_active_at: Option<DateTime<Utc>>,
    pub agent_calls: Vec<String>,
    pub tool_results: HashSet<String>,
    pub tokens: TokenUsage,
    /// 마지막 응답이나 압축 뒤의 컨텍스트 크기
    pub context: Option<u64>,
    pub cost: Option<Cost>,
    /// 세션에서 만든 PR의 주소(중복 없음). 최근 것이 마지막.
    /// Claude Code의 `pr-link`는 조회만 한 PR에도 남아서 쓰지 않는다.
    pub prs: Vec<String>,
    /// 결과를 기다리는 `gh pr create` 호출
    pr_creates: HashSet<String>,
    pub activity: Activity,
    /// 마지막 대화가 사용자 중단으로 끝났다. 이후 응답이나 새 질문이 오면 풀린다.
    pub interrupted: bool,
    /// 대화를 다른 세션으로 넘겼다(백그라운드로 보내기 등). 이후 응답이나 새 질문이 오면 풀린다.
    pub continued: bool,
    counted_messages: HashSet<String>,
}

impl Transcript {
    pub fn apply(&mut self, f: LineFacts) {
        if let Some(text) = &f.user_text {
            self.interrupted = text.trim_start().starts_with(INTERRUPT_PREFIX);
        } else if f.model.is_some() {
            self.interrupted = false;
        }
        if f.continued {
            self.continued = true;
        } else if f.model.is_some() || (f.user_text.is_some() && !self.interrupted) {
            self.continued = false;
        }
        if self.cwd.is_none() {
            self.cwd = f.cwd;
        }
        if let Some(ts) = f.timestamp {
            if self.started_at.is_none_or(|s| ts < s) {
                self.started_at = Some(ts);
            }
            if self.last_active_at.is_none_or(|l| ts > l) {
                self.last_active_at = Some(ts);
            }
        }
        if let Some(size) = f.compacted_to {
            self.context = Some(size);
        }
        // 세션을 이어서 열 때는 0이 적히기도 한다
        if let Some(cost) = f.cost.filter(|c| c.usd > 0.0) {
            self.cost = Some(cost);
        } else if f.model.is_some()
            && let Some(cost) = &mut self.cost
        {
            // 비용은 세션을 끝낼 때만 적히므로, 이어서 쓴 만큼은 아직 빠져 있다
            cost.partial = true;
        }
        self.pr_creates.extend(f.pr_creates);
        for (id, url) in f.result_prs {
            if self.pr_creates.remove(&id) {
                self.prs.retain(|u| *u != url);
                self.prs.push(url);
            }
        }
        // 오류 안내 같은 가짜 응답은 모델이 없고 사용량이 0이다
        if f.model.is_some()
            && let Some(u) = &f.usage
        {
            self.context = Some(u.context());
        }
        if let Some(m) = f.model
            && self.model_history.last() != Some(&m)
        {
            self.model_history.push(m);
        }
        if let Some(title) = f.ai_title
            && !title.trim().is_empty()
        {
            self.ai_title = Some(title);
        }
        if let Some(title) = f.custom_title {
            // 빈 이름은 지은 이름을 지운 것으로 본다
            self.custom_title = Some(title).filter(|t| !t.trim().is_empty());
        }
        if self.first_prompt.is_none()
            && let Some(text) = f.user_text
        {
            self.first_prompt = prompt::title_text(&text);
        }
        for name in &f.tool_uses {
            match split_mcp(name) {
                Some((server, tool)) => {
                    *self
                        .activity
                        .mcp
                        .entry(server.to_owned())
                        .or_default()
                        .entry(tool.to_owned())
                        .or_default() += 1;
                }
                None => *self.activity.tools.entry(name.clone()).or_default() += 1,
            }
        }
        for skill in &f.skills {
            *self.activity.skills.entry(skill.clone()).or_default() += 1;
        }
        if let Some((event, outcome)) = &f.hook {
            let c = self.activity.hooks.entry(event.clone()).or_default();
            match outcome {
                HookOutcome::Ok => c.ok += 1,
                HookOutcome::Failed => c.failed += 1,
                HookOutcome::Blocked => c.blocked += 1,
            }
        }
        self.agent_calls.extend(f.agent_calls);
        self.tool_results.extend(f.tool_results);
        if let Some(u) = f.usage {
            // 한 응답이 여러 줄(블록별)로 기록되므로 메시지 id당 한 번만 센다
            let fresh = match f.message_id {
                Some(id) => self.counted_messages.insert(id),
                None => true,
            };
            if fresh {
                self.tokens.add(&u);
            }
        }
    }

    pub fn model(&self) -> Option<&str> {
        self.model_history.last().map(String::as_str)
    }

    pub fn title(&self) -> Option<String> {
        self.custom_title
            .clone()
            .or_else(|| self.ai_title.clone())
            .or_else(|| {
                self.first_prompt
                    .as_deref()
                    .map(|p| truncate_first_line(p, TITLE_MAX_CHARS))
            })
    }
}

fn truncate_first_line(s: &str, max: usize) -> String {
    let line = s.lines().next().unwrap_or("");
    if line.chars().count() <= max {
        line.to_owned()
    } else {
        line.chars().take(max).collect::<String>() + "…"
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    #[expect(
        clippy::unnecessary_wraps,
        reason = "Option 필드에 바로 넣으려고 감싼다"
    )]
    fn at(min: u32) -> Option<DateTime<Utc>> {
        Some(Utc.with_ymd_and_hms(2026, 12, 3, 10, min, 0).unwrap())
    }

    fn assistant(min: u32, model: &str, msg: &str) -> LineFacts {
        LineFacts {
            timestamp: at(min),
            model: Some(model.into()),
            message_id: Some(msg.into()),
            usage: Some(TokenUsage {
                input: 10,
                output: 1,
                cache_read: 0,
                cache_creation: 0,
            }),
            ..LineFacts::default()
        }
    }

    #[test]
    fn tracks_time_range_and_model_history() {
        let mut t = Transcript::default();
        t.apply(assistant(3, "claude-opus-5-5", "m1"));
        t.apply(assistant(1, "claude-opus-5-5", "m2"));
        t.apply(assistant(7, "claude-sonnet-5-5", "m3"));
        t.apply(assistant(8, "claude-sonnet-5-5", "m4"));
        assert_eq!(t.started_at, at(1));
        assert_eq!(t.last_active_at, at(8));
        assert_eq!(
            t.model_history,
            vec!["claude-opus-5-5", "claude-sonnet-5-5"]
        );
        assert_eq!(t.model(), Some("claude-sonnet-5-5"));
    }

    #[test]
    fn interrupt_marks_until_next_reply() {
        let mut t = Transcript::default();
        t.apply(assistant(1, "claude-haiku-5-5", "m1"));
        assert!(!t.interrupted);
        t.apply(LineFacts {
            user_text: Some("[Request interrupted by user for tool use]".into()),
            ..Default::default()
        });
        assert!(t.interrupted);
        t.apply(LineFacts::default()); // 첨부 같은 다른 줄은 상태를 바꾸지 않는다
        assert!(t.interrupted);
        t.apply(assistant(2, "claude-haiku-5-5", "m2"));
        assert!(!t.interrupted);
    }

    #[test]
    fn activity_accumulates_tools_mcp_skills_hooks() {
        use crate::record::HookOutcome;
        let mut t = Transcript::default();
        t.apply(LineFacts {
            tool_uses: vec!["Bash".into(), "mcp__figma__get".into(), "Bash".into()],
            skills: vec!["superpowers:brainstorming".into()],
            ..Default::default()
        });
        t.apply(LineFacts {
            hook: Some(("PostToolUse".into(), HookOutcome::Failed)),
            ..Default::default()
        });
        t.apply(LineFacts {
            hook: Some(("PostToolUse".into(), HookOutcome::Ok)),
            ..Default::default()
        });
        assert_eq!(t.activity.tools["Bash"], 2);
        assert_eq!(t.activity.mcp["figma"]["get"], 1);
        assert_eq!(t.activity.skills["superpowers:brainstorming"], 1);
        let h = t.activity.hooks["PostToolUse"];
        assert_eq!((h.ok, h.failed, h.blocked), (1, 1, 0));
    }

    #[test]
    fn usage_counted_once_per_message_id() {
        let mut t = Transcript::default();
        t.apply(assistant(1, "claude-opus-5-5", "m1"));
        t.apply(assistant(1, "claude-opus-5-5", "m1")); // 같은 메시지의 다른 블록
        t.apply(assistant(2, "claude-opus-5-5", "m2"));
        assert_eq!(t.tokens.input, 20);
    }

    #[test]
    fn context_follows_last_reply_and_compaction() {
        let mut t = Transcript::default();
        assert_eq!(t.context, None);
        let reply = |read: u64| {
            let mut f = assistant(1, "claude-opus-5-5", "m");
            f.usage = Some(TokenUsage {
                input: 1,
                output: 100,
                cache_read: read,
                cache_creation: 20,
            });
            f
        };
        t.apply(reply(500));
        t.apply(reply(700));
        assert_eq!(t.context, Some(721));
        t.apply(LineFacts {
            usage: Some(TokenUsage::default()),
            ..LineFacts::default()
        });
        assert_eq!(t.context, Some(721));
        t.apply(LineFacts {
            compacted_to: Some(50),
            ..LineFacts::default()
        });
        assert_eq!(t.context, Some(50));
    }

    #[test]
    fn cost_is_partial_while_a_session_goes_on() {
        let mut t = Transcript::default();
        let cost = |usd| LineFacts {
            cost: Some(Cost {
                usd,
                partial: false,
            }),
            ..LineFacts::default()
        };
        let seen = |t: &Transcript| t.cost.map(|c| (c.usd, c.partial));
        t.apply(assistant(1, "claude-opus-5-5", "m1"));
        assert_eq!(seen(&t), None);
        t.apply(cost(6.5));
        assert_eq!(seen(&t), Some((6.5, false)));
        t.apply(cost(0.0));
        assert_eq!(seen(&t), Some((6.5, false)));
        t.apply(assistant(2, "claude-opus-5-5", "m2"));
        assert_eq!(seen(&t), Some((6.5, true)));
        t.apply(cost(15.4));
        assert_eq!(seen(&t), Some((15.4, false)));
    }

    #[test]
    fn only_prs_the_session_created_are_kept() {
        let mut t = Transcript::default();
        let mut run = |id: &str, creates: bool, url: &str| {
            t.apply(LineFacts {
                pr_creates: if creates { vec![id.into()] } else { Vec::new() },
                ..LineFacts::default()
            });
            t.apply(LineFacts {
                result_prs: vec![(id.into(), url.into())],
                ..LineFacts::default()
            });
        };
        run("t1", true, "a");
        run("t2", true, "b");
        run("t3", false, "other"); // 조회만 한 PR
        run("t4", true, "a");
        assert_eq!(t.prs, ["b", "a"]);
    }

    #[test]
    fn title_prefers_ai_title_then_first_real_prompt() {
        let mut t = Transcript::default();
        t.apply(LineFacts {
            user_text: Some("<system-reminder>x</system-reminder>".into()),
            ..Default::default()
        });
        t.apply(LineFacts {
            user_text: Some("가".repeat(50) + "\n둘째 줄"),
            ..Default::default()
        });
        assert_eq!(t.title(), Some("가".repeat(TITLE_MAX_CHARS) + "…"));
        t.apply(LineFacts {
            ai_title: Some("세션 제목".into()),
            ..Default::default()
        });
        assert_eq!(t.title().as_deref(), Some("세션 제목"));
    }

    #[test]
    fn title_uses_own_words_before_pasted_text() {
        let title = |text: &str| {
            let mut t = Transcript::default();
            t.apply(LineFacts {
                user_text: Some(text.into()),
                ..Default::default()
            });
            t.title()
        };
        let paste = "<pasted_content id=\"1\">\n로그\n</pasted_content id=\"1\">";
        assert_eq!(
            title(&format!("{paste}\n고쳐줘")).as_deref(),
            Some("고쳐줘")
        );
        assert_eq!(title(paste).as_deref(), Some("로그"));
        assert_eq!(title("<command-name>/clear</command-name>"), None);
    }

    #[test]
    fn custom_title_wins_until_cleared() {
        let custom = |s: &str| LineFacts {
            custom_title: Some(s.into()),
            ..Default::default()
        };
        let ai = |s: &str| LineFacts {
            ai_title: Some(s.into()),
            ..Default::default()
        };
        let mut t = Transcript::default();
        t.apply(custom("내 이름"));
        // 나중에 AI 제목이 다시 적혀도 직접 지은 이름을 쓴다
        t.apply(ai("AI 제목"));
        assert_eq!(t.title().as_deref(), Some("내 이름"));
        t.apply(custom(" "));
        assert_eq!(t.title().as_deref(), Some("AI 제목"));
    }

    #[test]
    fn blank_ai_title_does_not_override_fallback() {
        let mut t = Transcript::default();
        t.apply(LineFacts {
            user_text: Some("첫 질문".into()),
            ..Default::default()
        });
        t.apply(LineFacts {
            ai_title: Some("   ".into()),
            ..Default::default()
        });
        assert_eq!(t.title().as_deref(), Some("첫 질문"));
        t.apply(LineFacts {
            ai_title: Some("제목".into()),
            ..Default::default()
        });
        t.apply(LineFacts {
            ai_title: Some(String::new()),
            ..Default::default()
        });
        assert_eq!(t.title().as_deref(), Some("제목"));
    }

    #[test]
    fn collects_calls_results_and_first_cwd() {
        let mut t = Transcript::default();
        t.apply(LineFacts {
            cwd: Some("C:\\a".into()),
            agent_calls: vec!["t1".into()],
            ..Default::default()
        });
        t.apply(LineFacts {
            cwd: Some("C:\\b".into()),
            tool_results: vec!["t1".into()],
            ..Default::default()
        });
        assert_eq!(t.cwd.as_deref(), Some("C:\\a"));
        assert_eq!(t.agent_calls, vec!["t1"]);
        assert!(t.tool_results.contains("t1"));
    }
}
