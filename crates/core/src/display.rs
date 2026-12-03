use chrono::{DateTime, Duration, Utc};

use crate::model::{Node, Status};

/// "claude-opus-5-5" → "opus". 알파벳이 들어간 첫 조각을 쓴다.
pub fn short_model(model: &str) -> &str {
    let m = model.strip_prefix("claude-").unwrap_or(model);
    m.split('-')
        .find(|s| s.chars().any(char::is_alphabetic))
        .unwrap_or(m)
}

/// ● 실행 중, ✓ 완료, ○ 종료, ? 알 수 없음 또는 부모 불명
pub fn status_symbol(node: &Node) -> char {
    if node.orphan {
        return '?';
    }
    match node.status {
        Status::Running => '●',
        Status::Done => '✓',
        Status::Ended => '○',
        Status::Unknown => '?',
    }
}

/// 상세 패널용 상태 이름.
pub fn status_label(node: &Node) -> &'static str {
    match node.status {
        Status::Running => "실행 중",
        Status::Done => "완료",
        Status::Ended => "종료",
        Status::Unknown => "알 수 없음",
    }
}

/// 실행 중이면 현재 시각까지, 아니면 마지막 활동 시각까지의 경과 시간.
pub fn elapsed(node: &Node, now: DateTime<Utc>) -> Option<Duration> {
    let start = node.started_at?;
    let end = if node.status == Status::Running {
        now
    } else {
        node.last_active_at.unwrap_or(start)
    };
    Some((end - start).max(Duration::zero()))
}

/// 1시간 미만은 "1m 43s", 이상은 "2h 05m".
pub fn format_duration(d: Duration) -> String {
    let secs = d.num_seconds().max(0);
    if secs >= 3600 {
        format!("{}h {:02}m", secs / 3600, (secs % 3600) / 60)
    } else {
        format!("{}m {:02}s", secs / 60, secs % 60)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::NodeKind;
    use chrono::TimeZone;

    #[test]
    fn status_labels() {
        let mut n = Node::new("x", NodeKind::Subagent);
        n.status = Status::Running;
        assert_eq!(status_label(&n), "실행 중");
        n.status = Status::Done;
        assert_eq!(status_label(&n), "완료");
        n.status = Status::Ended;
        assert_eq!(status_label(&n), "종료");
        n.status = Status::Unknown;
        assert_eq!(status_label(&n), "알 수 없음");
    }

    #[test]
    fn short_model_names() {
        assert_eq!(short_model("claude-opus-5-5"), "opus");
        assert_eq!(short_model("claude-haiku-5-5"), "haiku");
        assert_eq!(short_model("sonnet"), "sonnet");
        assert_eq!(short_model("claude-3-5-sonnet-20241022"), "sonnet");
    }

    #[test]
    fn symbols() {
        let mut n = Node::new("x", NodeKind::Subagent);
        n.status = Status::Running;
        assert_eq!(status_symbol(&n), '●');
        n.status = Status::Done;
        assert_eq!(status_symbol(&n), '✓');
        n.orphan = true;
        assert_eq!(status_symbol(&n), '?');
    }

    #[test]
    fn elapsed_running_uses_now_and_done_uses_last_activity() {
        let t0 = Utc.with_ymd_and_hms(2026, 12, 3, 10, 0, 0).unwrap();
        let mut n = Node::new("x", NodeKind::Subagent);
        n.started_at = Some(t0);
        n.last_active_at = Some(t0 + Duration::seconds(103));
        n.status = Status::Done;
        assert_eq!(
            elapsed(&n, t0 + Duration::hours(1)),
            Some(Duration::seconds(103))
        );
        n.status = Status::Running;
        assert_eq!(
            elapsed(&n, t0 + Duration::seconds(200)),
            Some(Duration::seconds(200))
        );
    }

    #[test]
    fn durations_format() {
        assert_eq!(format_duration(Duration::seconds(103)), "1m 43s");
        assert_eq!(format_duration(Duration::seconds(7500)), "2h 05m");
        assert_eq!(format_duration(Duration::seconds(-5)), "0m 00s");
    }
}
