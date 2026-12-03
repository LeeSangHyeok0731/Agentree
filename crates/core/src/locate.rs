use std::fs::File;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};

use crate::record::parse_line;

/// cwd를 찾을 때 세션 파일 앞에서 읽어 볼 최대 줄 수.
const CWD_SCAN_LINES: usize = 200;

/// `~/.claude/projects`
pub fn default_projects_root() -> Option<PathBuf> {
    dirs::home_dir().map(|h| h.join(".claude").join("projects"))
}

/// 비교용 경로 문자열: 구분자를 `/`로, 끝의 `/` 제거, Windows에서는 소문자.
pub fn normalize_path(p: &str) -> String {
    let s = p.replace('\\', "/");
    let s = s.trim_end_matches('/');
    if cfg!(windows) {
        s.to_lowercase()
    } else {
        s.to_owned()
    }
}

/// 세션 기록에서 처음 나오는 cwd 값.
pub fn session_cwd(jsonl: &Path) -> Option<String> {
    let file = File::open(jsonl).ok()?;
    BufReader::new(file)
        .lines()
        .take(CWD_SCAN_LINES)
        .map_while(Result::ok)
        .find_map(|l| parse_line(&l).and_then(|f| f.cwd))
}

/// projects 루트 아래에서 cwd가 project_dir와 같은 기록 디렉터리를 찾는다.
/// 디렉터리마다 cwd가 확인되는 첫 세션 파일 하나로 판단한다.
pub fn find_log_dir(root: &Path, project_dir: &Path) -> Option<PathBuf> {
    let target = normalize_path(&project_dir.to_string_lossy());
    let entries = std::fs::read_dir(root).ok()?;
    for dir in entries.flatten().map(|e| e.path()).filter(|p| p.is_dir()) {
        let Ok(files) = std::fs::read_dir(&dir) else {
            continue;
        };
        for file in files.flatten().map(|e| e.path()) {
            if file.extension().is_some_and(|e| e == "jsonl") {
                if let Some(cwd) = session_cwd(&file) {
                    if normalize_path(&cwd) == target {
                        return Some(dir);
                    }
                    break;
                }
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write_session(dir: &Path, name: &str, cwd: &str) {
        std::fs::create_dir_all(dir).unwrap();
        let first = r#"{"type":"mode","mode":"normal"}"#;
        let second =
            serde_json::json!({"type":"user","cwd":cwd,"message":{"content":"hi"}}).to_string();
        std::fs::write(dir.join(name), format!("{first}\n{second}\n")).unwrap();
    }

    #[test]
    fn normalize_unifies_separators_and_trailing_slash() {
        assert_eq!(
            normalize_path("C:\\Users\\me\\proj\\"),
            normalize_path("C:/Users/me/proj")
        );
        if cfg!(windows) {
            assert_eq!(normalize_path("C:\\Users\\ME"), "c:/users/me");
        }
    }

    #[test]
    fn finds_log_dir_by_cwd_not_by_folder_name() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        write_session(&root.join("C--a-b"), "s1.jsonl", "C:\\a\\b");
        write_session(&root.join("C--a-b-c"), "s2.jsonl", "C:\\a-b\\c");
        assert_eq!(
            find_log_dir(root, Path::new("C:\\a-b\\c")),
            Some(root.join("C--a-b-c"))
        );
        assert_eq!(
            find_log_dir(root, Path::new("C:/a/b/")),
            Some(root.join("C--a-b"))
        );
        assert_eq!(find_log_dir(root, Path::new("C:\\zzz")), None);
    }

    #[test]
    fn session_cwd_skips_lines_without_cwd() {
        let tmp = tempfile::tempdir().unwrap();
        write_session(tmp.path(), "s.jsonl", "C:\\proj");
        assert_eq!(
            session_cwd(&tmp.path().join("s.jsonl")).as_deref(),
            Some("C:\\proj")
        );
    }
}
