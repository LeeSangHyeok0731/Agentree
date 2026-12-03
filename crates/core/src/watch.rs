use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread;
use std::time::{Duration, Instant};

use chrono::Utc;
use notify::{RecursiveMode, Watcher as _};

use crate::diff::diff;
use crate::locate;
use crate::model::{Event, Snapshot};
use crate::store::Store;
use crate::tree::build;

/// 이 시간 동안 새 파일 이벤트가 없으면 모은 변경을 처리한다.
pub const DEBOUNCE: Duration = Duration::from_millis(100);
/// 쓰기가 계속 이어져도 이 시간마다는 처리한다.
pub const MAX_BATCH_DELAY: Duration = Duration::from_millis(500);
/// 파일 변경이 없어도 시간 기반 상태(실행 중 → 종료)를 다시 계산하는 주기.
pub const TICK: Duration = Duration::from_secs(2);

#[derive(Debug, thiserror::Error)]
pub enum WatchError {
    #[error("홈 디렉터리를 찾을 수 없습니다")]
    NoHome,
    #[error("Claude Code 기록 폴더를 찾을 수 없습니다: {0}")]
    NoProjectsRoot(PathBuf),
    #[error("파일 감시를 시작할 수 없습니다: {0}")]
    Notify(#[from] notify::Error),
}

/// 살아 있는 동안 감시가 계속된다. drop하면 감시 스레드도 끝난다.
pub struct Watcher {
    _fs: notify::RecommendedWatcher,
}

/// `~/.claude/projects`를 기준으로 project_dir의 세션을 감시한다.
pub fn start(project_dir: &Path) -> Result<(Watcher, Snapshot, Receiver<Event>), WatchError> {
    let root = locate::default_projects_root().ok_or(WatchError::NoHome)?;
    start_with_root(&root, project_dir)
}

pub fn start_with_root(
    root: &Path,
    project_dir: &Path,
) -> Result<(Watcher, Snapshot, Receiver<Event>), WatchError> {
    if !root.is_dir() {
        return Err(WatchError::NoProjectsRoot(root.to_path_buf()));
    }
    let project_dir =
        std::path::absolute(project_dir).unwrap_or_else(|_| project_dir.to_path_buf());
    // 감시를 먼저 등록한 뒤 초기 스캔을 한다. 그 사이에 쓰인 파일도 이벤트로 다시 들어오고,
    // touch는 바이트 오프셋 덕분에 같은 내용을 두 번 읽어도 안전하다.
    let (fs_tx, fs_rx) = mpsc::channel::<notify::Result<notify::Event>>();
    let mut fs = notify::recommended_watcher(fs_tx)?;
    fs.watch(root, RecursiveMode::Recursive)?;

    let store = locate::find_log_dir(root, &project_dir).map(|dir| {
        let mut s = Store::new(dir);
        s.scan();
        s
    });
    let snapshot = store
        .as_ref()
        .map(|s| build(s, Utc::now()))
        .unwrap_or_default();

    let (tx, rx) = mpsc::channel();
    let target = locate::normalize_path(&project_dir.to_string_lossy());
    let initial = snapshot.clone();
    thread::spawn(move || worker(fs_rx, tx, store, initial, target));
    Ok((Watcher { _fs: fs }, snapshot, rx))
}

fn worker(
    fs_rx: Receiver<notify::Result<notify::Event>>,
    tx: Sender<Event>,
    mut store: Option<Store>,
    mut last: Snapshot,
    target: String,
) {
    let mut pending: Vec<PathBuf> = Vec::new();
    let mut batch_start = Instant::now();
    let mut last_tick = Instant::now();
    loop {
        match fs_rx.recv_timeout(DEBOUNCE) {
            Ok(Ok(ev)) => {
                if pending.is_empty() {
                    batch_start = Instant::now();
                }
                pending.extend(ev.paths);
                if batch_start.elapsed() < MAX_BATCH_DELAY {
                    continue;
                }
            }
            Ok(Err(_)) => continue,
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
        if pending.is_empty() && last_tick.elapsed() < TICK {
            continue;
        }
        last_tick = Instant::now();

        pending.sort();
        pending.dedup();
        for path in pending.drain(..) {
            if store.is_none()
                && is_matching_session(&path, &target)
                && let Some(dir) = path.parent()
            {
                let mut s = Store::new(dir.to_path_buf());
                s.scan();
                store = Some(s);
            }
            if let Some(s) = store.as_mut() {
                s.touch(&path);
            }
        }

        let Some(s) = store.as_ref() else { continue };
        let next = build(s, Utc::now());
        for e in diff(&last, &next) {
            if tx.send(e).is_err() {
                return; // 받는 쪽이 사라졌다
            }
        }
        last = next;
    }
}

/// 기록 디렉터리를 아직 못 찾았을 때: 새 세션 파일이 대상 폴더의 것인지 확인한다.
fn is_matching_session(path: &Path, target: &str) -> bool {
    let is_session_file = path.extension().is_some_and(|e| e == "jsonl")
        && !path
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.starts_with("agent-"));
    is_session_file
        && locate::session_cwd(path).is_some_and(|cwd| locate::normalize_path(&cwd) == target)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::NodeKind;
    use crate::testutil::*;

    const WAIT: Duration = Duration::from_secs(10);

    fn wait_for(rx: &Receiver<Event>, pred: impl Fn(&Event) -> bool) -> Event {
        let deadline = Instant::now() + WAIT;
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            match rx.recv_timeout(left) {
                Ok(e) if pred(&e) => return e,
                Ok(_) => continue,
                Err(e) => panic!("기다리던 이벤트가 오지 않음: {e:?}"),
            }
        }
    }

    #[test]
    fn missing_root_is_error() {
        let tmp = tempfile::tempdir().unwrap();
        let err = start_with_root(&tmp.path().join("nope"), tmp.path())
            .err()
            .unwrap();
        assert!(matches!(err, WatchError::NoProjectsRoot(_)));
    }

    #[test]
    fn initial_snapshot_then_new_subagent_event() {
        let fx = Fixture::new();
        let cwd = fx.cwd();
        fx.append_session(
            "s",
            &[assistant(&cwd, 0, "claude-opus-5-5", "m1", Some("t1"))],
        );

        let (_w, snap, rx) = start_with_root(&fx.root, &fx.project).unwrap();
        assert_eq!(snap.sessions.len(), 1);

        fx.append_subagent(
            "s",
            "a1",
            &[assistant(&cwd, 1, "claude-haiku-5-5", "m2", None)],
        );
        fx.write_meta("s", "a1", &meta("t1", None, false, false));

        wait_for(
            &rx,
            |e| matches!(e, Event::NodeAdded { node, .. } if node.id == "a1" && node.kind == NodeKind::Subagent),
        );
    }

    #[test]
    fn picks_up_first_session_when_log_dir_did_not_exist() {
        let fx = Fixture::new();
        std::fs::remove_dir_all(&fx.log_dir).unwrap();
        let (_w, snap, rx) = start_with_root(&fx.root, &fx.project).unwrap();
        assert!(snap.sessions.is_empty());

        let cwd = fx.cwd();
        fx.append_session("s", &[assistant(&cwd, 0, "claude-opus-5-5", "m1", None)]);
        wait_for(
            &rx,
            |e| matches!(e, Event::NodeAdded { parent: None, node } if node.id == "s"),
        );
    }
}
