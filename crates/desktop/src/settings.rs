use std::fs;
use std::path::{Path, PathBuf};

const LAST_FILE: &str = "last_project.txt";
/// 이 파일이 있으면 켜져 있는 모든 프로젝트를 보던 중에 끝났다.
const ALL_FILE: &str = "all_projects.txt";

/// 시작할 때 열 폴더: 인자 → 환경변수 `AGENTREE_DIR` → 마지막에 연 폴더.
/// 셋 다 없으면 None이고, 화면에서 폴더를 고르게 한다.
pub fn pick_initial(
    args: &[String],
    env: Option<PathBuf>,
    last: Option<PathBuf>,
) -> Option<PathBuf> {
    args.iter()
        .find(|a| !a.starts_with("--"))
        .map(PathBuf::from)
        .or(env)
        .or(last)
}

/// 마지막에 연 폴더. 파일이 없거나 비어 있으면 None.
pub fn load_last(config_dir: &Path) -> Option<PathBuf> {
    let text = fs::read_to_string(config_dir.join(LAST_FILE)).ok()?;
    let line = text.trim();
    (!line.is_empty()).then(|| PathBuf::from(line))
}

pub fn save_last(config_dir: &Path, project: &Path) -> std::io::Result<()> {
    fs::create_dir_all(config_dir)?;
    fs::write(
        config_dir.join(LAST_FILE),
        project.to_string_lossy().as_bytes(),
    )
}

pub fn load_all(config_dir: &Path) -> bool {
    config_dir.join(ALL_FILE).exists()
}

pub fn save_all(config_dir: &Path, all: bool) -> std::io::Result<()> {
    let file = config_dir.join(ALL_FILE);
    if all {
        fs::create_dir_all(config_dir)?;
        fs::write(file, "1")
    } else if file.exists() {
        fs::remove_file(file)
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(ToString::to_string).collect()
    }

    #[test]
    fn initial_folder_prefers_arg_then_env_then_last() {
        let env = Some(PathBuf::from("E"));
        let last = Some(PathBuf::from("L"));
        assert_eq!(
            pick_initial(&s(&["--x", "A"]), env.clone(), last.clone()),
            Some(PathBuf::from("A"))
        );
        assert_eq!(
            pick_initial(&s(&["--x"]), env, last.clone()),
            Some(PathBuf::from("E"))
        );
        assert_eq!(pick_initial(&[], None, last), Some(PathBuf::from("L")));
        assert_eq!(pick_initial(&[], None, None), None);
    }

    #[test]
    fn all_projects_flag_round_trips() {
        let dir = tempfile::tempdir().unwrap();
        let cfg = dir.path().join("cfg");
        assert!(!load_all(&cfg));
        save_all(&cfg, false).unwrap();
        save_all(&cfg, true).unwrap();
        assert!(load_all(&cfg));
        save_all(&cfg, false).unwrap();
        assert!(!load_all(&cfg));
    }

    #[test]
    fn last_folder_round_trips() {
        let dir = tempfile::tempdir().unwrap();
        let cfg = dir.path().join("cfg");
        assert_eq!(load_last(&cfg), None);
        save_last(&cfg, Path::new("C:\\work\\샘플")).unwrap();
        assert_eq!(load_last(&cfg), Some(PathBuf::from("C:\\work\\샘플")));
        fs::write(cfg.join(LAST_FILE), "  \n").unwrap();
        assert_eq!(load_last(&cfg), None);
    }
}
