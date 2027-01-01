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

/// 심볼릭 링크를 푼 경로. Claude Code는 푼 경로를 cwd로 적고, macOS는 푼 경로로 변경을 알린다.
/// 풀 수 없으면(폴더가 없음 등) 그대로 돌려준다. Windows는 `\\?\` 경로가 되므로 풀지 않는다.
pub fn resolve(p: &Path) -> PathBuf {
    if cfg!(unix) {
        p.canonicalize().unwrap_or_else(|_| p.to_path_buf())
    } else {
        p.to_path_buf()
    }
}

/// 기록의 cwd와 비교할 프로젝트 폴더 문자열.
pub fn target_key(project_dir: &Path) -> String {
    normalize_path(&resolve(project_dir).to_string_lossy())
}

/// 비교용 경로 문자열: 구분자를 `/`로, 끝의 `/` 제거, Windows에서는 소문자, macOS에서는 NFC.
pub fn normalize_path(p: &str) -> String {
    let s = p.replace('\\', "/");
    // 한글 폴더 이름이 자모로 나뉘어(NFD) 올 수 있다
    #[cfg(target_os = "macos")]
    let s: String = unicode_normalization::UnicodeNormalization::nfc(s.as_str()).collect();
    let s = s.trim_end_matches('/');
    if cfg!(windows) {
        s.to_lowercase()
    } else {
        s.to_owned()
    }
}

/// Claude Code가 폴더 경로로 짓는 기록 폴더 이름. 영숫자가 아닌 글자는 모두 `-`가 되므로,
/// 다른 폴더끼리(`a_b`와 `a-b`, 글자 수가 같은 한글 이름) 이름이 겹칠 수 있다.
pub(crate) fn log_dir_name(path: &str) -> String {
    path.encode_utf16()
        .map(|u| match u8::try_from(u) {
            Ok(b) if b.is_ascii_alphanumeric() => char::from(b),
            _ => '-',
        })
        .collect()
}

/// `cwd`가 `target`(`target_key`의 값)과 다른 폴더인데 기록 폴더를 함께 쓰는지.
/// 하위 폴더로 옮겨 간 세션처럼 cwd만 다르고 기록 폴더 이름이 겹치지 않으면 false.
pub fn shares_log_dir(cwd: &str, target: &str) -> bool {
    let cwd = normalize_path(cwd);
    cwd != target && log_dir_name(&cwd) == log_dir_name(target)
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
/// 디렉터리마다 cwd가 확인되는 첫 세션 파일 하나로 판단하되, 그 파일이 기록 폴더를
/// 함께 쓰는 다른 폴더의 것이거나, 디렉터리 이름이 project_dir의 것이면(하위 폴더로 옮겨 간
/// 세션이 먼저 읽힘) 다음 파일을 본다. 옮겨 간 세션 때문에 상위 폴더의 기록을 고르지 않게,
/// 이름이 project_dir의 것인 디렉터리부터 본다.
pub fn find_log_dir(root: &Path, project_dir: &Path) -> Option<PathBuf> {
    let target = target_key(project_dir);
    let name = log_dir_name(&target);
    let entries = std::fs::read_dir(root).ok()?;
    // target은 Windows에서 소문자다
    let is_named = |dir: &Path| {
        dir.file_name()
            .is_some_and(|n| n.eq_ignore_ascii_case(&name))
    };
    let (own, others): (Vec<_>, Vec<_>) = entries
        .flatten()
        .map(|e| e.path())
        .partition(|dir| is_named(dir));
    for dir in own.into_iter().chain(others).filter(|p| p.is_dir()) {
        let named = is_named(&dir);
        let Ok(files) = std::fs::read_dir(&dir) else {
            continue;
        };
        for file in files.flatten().map(|e| e.path()) {
            if file.extension().is_some_and(|e| e == "jsonl")
                && let Some(cwd) = session_cwd(&file)
            {
                if normalize_path(&cwd) == target {
                    return Some(dir);
                }
                if !named && !shares_log_dir(&cwd, &target) {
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
    fn prefers_the_folder_s_own_log_dir_over_its_parent_s() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        // 상위 폴더의 기록에 하위 폴더로 옮겨 간 세션이 먼저 있다
        write_session(&root.join("C--a"), "s1.jsonl", "C:\\a\\b");
        write_session(&root.join("C--a"), "s2.jsonl", "C:\\a");
        write_session(&root.join("C--a-b"), "s3.jsonl", "C:\\a\\b");
        assert_eq!(
            find_log_dir(root, Path::new("C:\\a\\b")),
            Some(root.join("C--a-b"))
        );
    }

    #[test]
    fn finds_a_log_dir_shared_with_another_folder() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let dir = root.join("C-----");
        write_session(&dir, "s1.jsonl", "C:\\가나");
        write_session(&dir, "s2.jsonl", "C:\\다라");
        for project in ["C:\\가나", "C:\\다라"] {
            assert_eq!(find_log_dir(root, Path::new(project)), Some(dir.clone()));
        }
        assert_eq!(find_log_dir(root, Path::new("C:\\마바")), None);
    }

    #[test]
    fn only_folders_with_the_same_log_dir_name_share_it() {
        let target = normalize_path("C:\\work\\a-b");
        assert!(shares_log_dir("C:\\work\\a_b", &target));
        assert!(!shares_log_dir("C:\\work\\a-b\\", &target));
        assert!(!shares_log_dir("C:\\work\\a-b\\sub", &target));
        assert!(!shares_log_dir("C:\\work\\abc", &target));
    }

    #[cfg(unix)]
    #[test]
    fn finds_log_dir_through_a_symlink() {
        let tmp = tempfile::tempdir().unwrap();
        let base = tmp.path().canonicalize().unwrap();
        let real = base.join("real");
        std::fs::create_dir_all(&real).unwrap();
        std::os::unix::fs::symlink(&real, base.join("link")).unwrap();
        let root = base.join("projects");
        write_session(&root.join("enc"), "s.jsonl", &real.to_string_lossy());
        assert_eq!(
            find_log_dir(&root, &base.join("link")),
            Some(root.join("enc"))
        );
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn decomposed_hangul_is_the_same_path() {
        assert_eq!(
            normalize_path("/Users/me/\u{1112}\u{1161}\u{11ab}"),
            normalize_path("/Users/me/한")
        );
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
