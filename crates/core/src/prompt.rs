//! 사용자 메시지 글에서 사람이 쓴 부분 고르기.

/// Claude Code가 사용자 메시지 자리에 끼워 넣는 글의 첫 태그. 모르는 태그로 시작하는 글은
/// 사용자가 쓴 것(HTML 등)일 수 있어 숨기지 않는다.
const INTERNAL_TAGS: &[&str] = &[
    "system-reminder",
    "task-notification",
    "command-name",
    "command-message",
    "command-args",
    "local-command-caveat",
    "local-command-stdout",
    "local-command-stderr",
    "bash-input",
    "bash-stdout",
    "bash-stderr",
    "user-prompt-submit-hook",
    "ide_opened_file",
    "ide_selection",
    "artifact-content-authored-by-others",
];

const PASTE_OPEN: &str = "<pasted_content";
const PASTE_CLOSE: &str = "</pasted_content";

/// Claude Code가 끼워 넣은 내부 메시지인지.
fn is_internal(text: &str) -> bool {
    text.strip_prefix('<').is_some_and(|rest| {
        let end = rest
            .find(|c: char| !(c.is_ascii_alphanumeric() || c == '-' || c == '_'))
            .unwrap_or(rest.len());
        INTERNAL_TAGS.contains(&&rest[..end])
    })
}

/// 화면에 보여줄 글. 붙여넣은 내용은 감싼 태그만 뗀다. 보여줄 것이 없으면 None.
pub fn shown(text: &str) -> Option<String> {
    let text = text.trim();
    if is_internal(text) {
        return None;
    }
    let (all, _) = split_pastes(text);
    (!all.is_empty()).then_some(all)
}

/// 제목으로 쓸 글. 직접 쓴 말이 있으면 붙여넣은 내용보다 먼저 쓴다.
pub fn title_text(text: &str) -> Option<String> {
    let text = text.trim();
    if is_internal(text) {
        return None;
    }
    let (all, own) = split_pastes(text);
    [own, all].into_iter().find(|t| !t.is_empty())
}

/// (붙여넣기 태그만 뗀 글, 붙여넣은 내용까지 뺀 글)
fn split_pastes(text: &str) -> (String, String) {
    let (mut all, mut own) = (String::new(), String::new());
    let mut rest = text;
    while let Some((before, inner, after)) = next_paste(rest) {
        all.push_str(before);
        all.push_str(inner.trim_matches(['\r', '\n']));
        // 뗀 태그 자리에서 앞뒤 글이 붙지 않게 한다
        if !after.is_empty() && !after.starts_with(['\r', '\n']) {
            all.push('\n');
        }
        if !after.trim().is_empty() {
            all.push('\n');
        }
        own.push_str(before);
        rest = after;
    }
    all.push_str(rest);
    own.push_str(rest);
    (all.trim().to_owned(), own.trim().to_owned())
}

/// 처음 나오는 붙여넣기의 (앞, 내용, 뒤). 닫는 태그가 없으면 None.
fn next_paste(text: &str) -> Option<(&str, &str, &str)> {
    let (before, rest) = text.split_once(PASTE_OPEN)?;
    let (_, rest) = rest.split_once('>')?;
    let (inner, rest) = rest.split_once(PASTE_CLOSE)?;
    let (_, after) = rest.split_once('>')?;
    Some((before, inner, after))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hides_only_known_internal_tags() {
        assert_eq!(shown("<system-reminder>x</system-reminder>"), None);
        assert_eq!(shown(" <command-name>/clear</command-name>"), None);
        assert_eq!(shown("  "), None);
        assert_eq!(shown("<div>x</div>").as_deref(), Some("<div>x</div>"));
        assert_eq!(shown("< 3").as_deref(), Some("< 3"));
    }

    #[test]
    fn unwraps_every_paste() {
        let text = "앞 <pasted_content id=\"1\">\nA\n</pasted_content id=\"1\"> 중간\n<pasted_content id=\"2\">B</pasted_content>";
        assert_eq!(shown(text).as_deref(), Some("앞 A\n\n 중간\nB"));
        assert_eq!(title_text(text).as_deref(), Some("앞  중간"));
    }

    #[test]
    fn unclosed_paste_is_left_as_is() {
        let text = "<pasted_content id=\"1\">\nA";
        assert_eq!(shown(text).as_deref(), Some(text));
    }
}
