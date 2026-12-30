use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, Weak};
use std::thread;
use std::time::{Duration, Instant};

use chrono::Utc;
use notify::{RecursiveMode, Watcher as _};

use crate::diff::diff;
use crate::i18n::{fill, text};
use crate::model::{Event, Snapshot};
use crate::store::Store;
use crate::tree::build_with_live;
use crate::{live, locate};

/// 이 시간 동안 새 파일 이벤트가 없으면 모은 변경을 처리한다.
pub const DEBOUNCE: Duration = Duration::from_millis(100);
/// 쓰기가 계속 이어져도 이 시간마다는 처리한다.
pub const MAX_BATCH_DELAY: Duration = Duration::from_millis(500);
/// 파일 변경이 없어도 시간 기반 상태(실행 중 → 종료)를 다시 계산하는 주기.
pub const TICK: Duration = Duration::from_secs(2);

#[derive(Debug, thiserror::Error)]
pub enum WatchError {
    #[error("{}", text("error.no_home"))]
    NoHome,
    #[error("{}", fill("error.no_projects_root", &[("path", &.0.display())]))]
    NoProjectsRoot(PathBuf),
    #[error("{}", fill("error.watch", &[("reason", &.0)]))]
    Notify(#[from] notify::Error),
}

/// 살아 있는 동안 감시가 계속된다. drop하면 감시 스레드도 끝난다.
/// 감시 스레드는 약한 참조만 들고 있어서, 이것이 drop되면 파일 감시도 닫힌다.
pub struct Watcher {
    _alive: Alive,
}

#[expect(dead_code, reason = "drop될 때 감시를 끝내려고 들고만 있는다")]
enum Alive {
    Folder(Arc<Mutex<notify::RecommendedWatcher>>),
    /// 여러 폴더를 묶은 감시(`multi`). 닫히면 묶음이 끝난다.
    Group(Sender<()>),
}

impl Watcher {
    pub(crate) fn group(stop: Sender<()>) -> Watcher {
        Watcher {
            _alive: Alive::Group(stop),
        }
    }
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
    // macOS는 링크를 푼 경로로 변경을 알리므로, 저장소의 경로도 푼 것이어야 한다
    let root = &locate::resolve(root);
    let project_dir =
        std::path::absolute(project_dir).unwrap_or_else(|_| project_dir.to_path_buf());

    // 감시를 먼저 등록한 뒤 초기 스캔을 한다. 그 사이에 쓰인 파일도 이벤트로 다시 들어오고,
    // touch는 바이트 오프셋 덕분에 같은 내용을 두 번 읽어도 안전하다.
    // 기록 폴더를 이미 알면 그 폴더만 감시해서, 다른 프로젝트의 쓰기에 깨지 않게 한다.
    // 모르면 루트 전체를 감시하다가, 찾는 순간 그 폴더로 좁힌다.
    let (fs_tx, fs_rx) = mpsc::channel::<notify::Result<notify::Event>>();
    let mut fs = notify::recommended_watcher(fs_tx)?;
    let log_dir = locate::find_log_dir(root, &project_dir);
    fs.watch(log_dir.as_deref().unwrap_or(root), RecursiveMode::Recursive)?;
    let fs = Arc::new(Mutex::new(fs));

    let target = locate::target_key(&project_dir);
    let store = log_dir.map(|dir| {
        let mut s = Store::for_project(dir, &target);
        s.scan();
        s
    });
    let snapshot = store
        .as_ref()
        .map(|s| build_with_live(s, Utc::now(), live::live_sessions().as_ref()))
        .unwrap_or_default();

    let (tx, rx) = mpsc::channel();
    let ctx = Context {
        root: root.clone(),
        project_dir: project_dir.clone(),
        target,
    };
    let initial = snapshot.clone();
    let weak = Arc::downgrade(&fs);
    thread::spawn(move || worker(fs_rx, tx, store, initial, ctx, weak));
    let watcher = Watcher {
        _alive: Alive::Folder(fs),
    };
    Ok((watcher, snapshot, rx))
}

/// 감시 스레드가 필요로 하는 고정 정보.
struct Context {
    root: PathBuf,
    project_dir: PathBuf,
    target: String,
}

fn worker(
    fs_rx: Receiver<notify::Result<notify::Event>>,
    tx: Sender<Event>,
    mut store: Option<Store>,
    mut last: Snapshot,
    ctx: Context,
    fs: Weak<Mutex<notify::RecommendedWatcher>>,
) {
    let mut pending: Vec<PathBuf> = Vec::new();
    let mut rescan = false;
    let mut batch_start = Instant::now();
    let mut last_tick = Instant::now();
    loop {
        match fs_rx.recv_timeout(DEBOUNCE) {
            Ok(res) => {
                if pending.is_empty() && !rescan {
                    batch_start = Instant::now();
                }
                match res {
                    Ok(ev) => {
                        if ev.need_rescan() {
                            rescan = true;
                        }
                        pending.extend(ev.paths);
                    }
                    // 이벤트를 놓쳤을 수 있으니 전체를 다시 읽는다
                    Err(_) => rescan = true,
                }
                if batch_start.elapsed() < MAX_BATCH_DELAY {
                    continue;
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
        let tick_due = last_tick.elapsed() >= TICK;
        if pending.is_empty() && !rescan && !tick_due {
            continue;
        }
        if tick_due {
            last_tick = Instant::now();
        }

        let paths = std::mem::take(&mut pending);
        let had_store = store.is_some();
        let changed = process_batch(&mut store, paths, rescan, &ctx);
        rescan = false;
        if !had_store && let Some(s) = store.as_ref() {
            narrow_watch(&fs, &ctx.root, s.log_dir());
        }

        // 관련 파일이 바뀌었거나 시간 기반 상태 갱신 시점일 때만 다시 계산한다
        if !changed && !tick_due {
            continue;
        }
        let Some(s) = store.as_ref() else { continue };
        // 프로세스가 끝난 것은 파일 이벤트가 없으니 매 계산마다 다시 확인한다
        let next = build_with_live(s, Utc::now(), live::live_sessions().as_ref());
        for e in diff(&last, &next) {
            if tx.send(e).is_err() {
                return; // 받는 쪽이 사라졌다
            }
        }
        last = next;
    }
}

/// 루트 전체 감시를 기록 폴더 감시로 바꾼다. 빈틈이 없도록 새 감시를 먼저 건다.
/// 실패하면 루트 감시를 그대로 둔다(느릴 뿐 틀리지는 않는다).
fn narrow_watch(fs: &Weak<Mutex<notify::RecommendedWatcher>>, root: &Path, log_dir: &Path) {
    let Some(fs) = fs.upgrade() else { return };
    let mut fs = fs.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if fs.watch(log_dir, RecursiveMode::Recursive).is_ok() {
        let _ = fs.unwatch(root);
    }
}

/// 모인 경로를 저장소에 반영한다. 하나라도 상태가 바뀌었으면 true.
/// `rescan`이면 경로와 상관없이 전체를 다시 읽는다.
fn process_batch(
    store: &mut Option<Store>,
    mut paths: Vec<PathBuf>,
    rescan: bool,
    ctx: &Context,
) -> bool {
    let mut changed = false;
    if rescan {
        if store.is_none()
            && let Some(dir) = locate::find_log_dir(&ctx.root, &ctx.project_dir)
        {
            *store = Some(Store::for_project(dir, &ctx.target));
        }
        if let Some(s) = store.as_mut() {
            s.scan();
            changed = true;
        }
    }
    paths.sort();
    paths.dedup();
    for path in paths {
        // 기록 디렉터리가 새로 생기면(inotify는 그 안의 첫 파일 이벤트를 놓칠 수 있다) 직접 들여다본다
        if store.is_none() && path.is_dir() && dir_has_matching_session(&path, &ctx.target) {
            let mut s = Store::for_project(path.clone(), &ctx.target);
            s.scan();
            *store = Some(s);
            changed = true;
            continue;
        }
        if store.is_none()
            && is_matching_session(&path, &ctx.target)
            && let Some(dir) = path.parent()
        {
            let mut s = Store::for_project(dir.to_path_buf(), &ctx.target);
            s.scan();
            *store = Some(s);
            changed = true;
        }
        if let Some(s) = store.as_mut() {
            changed |= if path.is_dir() {
                s.scan_dir(&path)
            } else {
                s.touch(&path)
            };
        }
    }
    changed
}

/// 디렉터리 바로 아래에 대상 폴더의 세션 파일이 있는지.
fn dir_has_matching_session(dir: &Path, target: &str) -> bool {
    std::fs::read_dir(dir).is_ok_and(|entries| {
        entries
            .flatten()
            .any(|e| is_matching_session(&e.path(), target))
    })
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
    use crate::tree::build;

    const WAIT: Duration = Duration::from_secs(10);

    fn wait_for(rx: &Receiver<Event>, pred: impl Fn(&Event) -> bool) -> Event {
        let deadline = Instant::now() + WAIT;
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            match rx.recv_timeout(left) {
                Ok(e) if pred(&e) => return e,
                Ok(_) => {}
                Err(e) => panic!("기다리던 이벤트가 오지 않음: {e:?}"),
            }
        }
    }

    fn ctx_for(fx: &Fixture) -> Context {
        Context {
            root: fx.root.clone(),
            project_dir: fx.project.clone(),
            target: locate::target_key(&fx.project),
        }
    }

    #[test]
    fn rescan_picks_up_files_written_without_events() {
        let fx = Fixture::new();
        let cwd = fx.cwd();
        fx.append_session(
            "s",
            &[assistant(&cwd, 0, "claude-opus-5-5", "m1", Some("t1"))],
        );
        let mut store = Some(fx.store());
        let ctx = ctx_for(&fx);

        // 이벤트 없이 디스크에만 쓴다
        fx.append_subagent(
            "s",
            "a1",
            &[assistant(&cwd, 1, "claude-haiku-5-5", "m2", None)],
        );
        fx.write_meta("s", "a1", &meta("t1", None, false, false));

        assert!(!process_batch(&mut store, Vec::new(), false, &ctx));
        let before = build(store.as_ref().unwrap(), Utc::now());
        assert!(before.sessions[0].children.is_empty());

        assert!(process_batch(&mut store, Vec::new(), true, &ctx));
        let after = build(store.as_ref().unwrap(), Utc::now());
        assert_eq!(after.sessions[0].children.len(), 1);
    }

    #[test]
    fn folders_sharing_a_log_dir_show_only_their_own_sessions() {
        let fx = Fixture::new();
        let (one, two) = (fx.root.join("a_b"), fx.root.join("a-b"));
        for (sid, dir) in [("s1", &one), ("s2", &two)] {
            let cwd = dir.to_string_lossy();
            let call = format!("t-{sid}");
            let agent = format!("a-{sid}");
            fx.append_session(
                sid,
                &[assistant(&cwd, 0, "claude-opus-5-5", "m", Some(&call))],
            );
            fx.append_subagent(
                sid,
                &agent,
                &[assistant(&cwd, 1, "claude-haiku-5-5", "m", None)],
            );
            fx.write_meta(sid, &agent, &meta(&call, None, false, false));
        }
        fx.append_session("unknown", &[ai_title("아직 폴더를 모름")]);
        for (sid, dir) in [("s1", &one), ("s2", &two)] {
            let (_watcher, snap, _rx) = start_with_root(&fx.root, dir).unwrap();
            let ids: Vec<&str> = snap.sessions.iter().map(|s| s.id.as_str()).collect();
            assert_eq!(ids, [sid]);
            assert_eq!(snap.sessions[0].children.len(), 1);
        }
    }

    #[test]
    fn a_session_that_moved_to_a_subfolder_is_still_shown() {
        let mut fx = Fixture::new();
        fx.log_dir = fx.root.join(locate::log_dir_name(&fx.cwd()));
        fx.append_session("s1", &[user_text(&fx.cwd(), 0, "hi")]);
        // 옮겨 간 세션이 먼저 읽혀도(s0), 나중에 읽혀도(s2) 폴더를 찾아야 한다
        let sub = fx.project.join("sub");
        for sid in ["s0", "s2"] {
            fx.append_session(sid, &[user_text(&sub.to_string_lossy(), 1, "hi")]);
        }
        let (_watcher, snap, _rx) = start_with_root(&fx.root, &fx.project).unwrap();
        assert_eq!(snap.sessions.len(), 3);
    }

    #[test]
    fn rescan_finds_log_dir_when_store_is_missing() {
        let fx = Fixture::new();
        let cwd = fx.cwd();
        fx.append_session("s", &[assistant(&cwd, 0, "claude-opus-5-5", "m1", None)]);
        let mut store = None;
        let ctx = ctx_for(&fx);
        assert!(process_batch(&mut store, Vec::new(), true, &ctx));
        assert_eq!(build(store.as_ref().unwrap(), Utc::now()).sessions.len(), 1);
    }

    #[test]
    fn unrelated_paths_are_not_a_change() {
        let fx = Fixture::new();
        let cwd = fx.cwd();
        fx.append_session("s", &[assistant(&cwd, 0, "claude-opus-5-5", "m1", None)]);
        let mut store = Some(fx.store());
        let other = fx.root.join("other-proj").join("x.jsonl");
        assert!(!process_batch(
            &mut store,
            vec![other],
            false,
            &ctx_for(&fx)
        ));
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

    #[cfg(unix)]
    #[test]
    fn follows_a_symlinked_root() {
        let fx = Fixture::new();
        let cwd = fx.cwd();
        fx.append_session(
            "s",
            &[assistant(&cwd, 0, "claude-opus-5-5", "m1", Some("t1"))],
        );
        let link = fx.root.with_file_name("link");
        std::os::unix::fs::symlink(&fx.root, &link).unwrap();
        let (_w, snap, rx) = start_with_root(&link, &fx.project).unwrap();
        assert_eq!(snap.sessions.len(), 1);
        fx.append_subagent(
            "s",
            "a1",
            &[assistant(&cwd, 1, "claude-haiku-5-5", "m2", None)],
        );
        fx.write_meta("s", "a1", &meta("t1", None, false, false));
        wait_for(
            &rx,
            |e| matches!(e, Event::NodeAdded { node, .. } if node.id == "a1"),
        );
    }

    #[test]
    fn picks_up_first_session_when_log_dir_did_not_exist() {
        let fx = Fixture::new();
        std::fs::remove_dir_all(&fx.log_dir).unwrap();
        let (_w, snap, rx) = start_with_root(&fx.root, &fx.project).unwrap();
        assert!(snap.sessions.is_empty());

        let cwd = fx.cwd();
        fx.append_session(
            "s",
            &[assistant(&cwd, 0, "claude-opus-5-5", "m1", Some("t1"))],
        );
        wait_for(
            &rx,
            |e| matches!(e, Event::NodeAdded { parent: None, node } if node.id == "s"),
        );

        // 감시를 기록 폴더로 좁힌 뒤에도 그 안의 변경은 계속 들어온다
        fx.append_subagent(
            "s",
            "a1",
            &[assistant(&cwd, 1, "claude-haiku-5-5", "m2", None)],
        );
        fx.write_meta("s", "a1", &meta("t1", None, false, false));
        wait_for(
            &rx,
            |e| matches!(e, Event::NodeAdded { node, .. } if node.id == "a1"),
        );
    }
}
