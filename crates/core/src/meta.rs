use serde::Deserialize;

/// `subagents/agent-<id>.meta.json` 의 필요한 필드. 모르는 필드는 무시한다.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SubagentMeta {
    pub agent_type: Option<String>,
    pub description: Option<String>,
    pub model: Option<String>,
    pub tool_use_id: Option<String>,
    pub spawn_depth: Option<u32>,
    pub request_shape: Option<String>,
    pub finished: Option<bool>,
}

impl SubagentMeta {
    pub fn parse(text: &str) -> Option<Self> {
        serde_json::from_str(text).ok()
    }

    /// 백그라운드 실행은 부모에게 결과가 곧바로 돌아오므로 tool_result가 완료 신호가 아니다.
    pub fn is_background(&self) -> bool {
        self.request_shape.as_deref() == Some("background")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_known_fields_and_ignores_unknown() {
        let m = SubagentMeta::parse(
            r#"{"agentType":"web-fetch","isBuiltIn":true,"description":"Fetch docs","toolUseId":"toolu_1",
                "spawnDepth":1,"requestShape":"foreground","model":"claude-haiku-5-5","finished":true,"newField":{"x":1}}"#,
        )
        .unwrap();
        assert_eq!(m.agent_type.as_deref(), Some("web-fetch"));
        assert_eq!(m.description.as_deref(), Some("Fetch docs"));
        assert_eq!(m.tool_use_id.as_deref(), Some("toolu_1"));
        assert_eq!(m.model.as_deref(), Some("claude-haiku-5-5"));
        assert_eq!(m.spawn_depth, Some(1));
        assert_eq!(m.finished, Some(true));
        assert!(!m.is_background());
    }

    #[test]
    fn missing_fields_are_none() {
        let m =
            SubagentMeta::parse(r#"{"agentType":"reviewer","requestShape":"background"}"#).unwrap();
        assert_eq!(m.model, None);
        assert_eq!(m.finished, None);
        assert!(m.is_background());
    }

    #[test]
    fn broken_meta_is_none() {
        assert!(SubagentMeta::parse(r#"{"agentType":"#).is_none());
    }
}
