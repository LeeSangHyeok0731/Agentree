//! 지금 Claude Code가 켜져 있는 모든 폴더를 함께 감시한다.
//!
//! 폴더마다 [`crate::watch`]의 감시를 하나씩 띄우고, 이벤트를 한 채널로 합친다.
//! 한 번 더한 폴더는 세션이 끝나도 남긴다.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use crate::diff::diff;
use crate::model::{Event, NodeKind, Snapshot, session_order};
use crate::watch::{TICK, WatchError, Watcher, start_with_root};
use crate::{live, locate};

/// 켜져 있는 모든 폴더의 세션을 감시한다. 세션 노드의 `project`에 폴더 경로가 들어간다.
pub fn start_all() -> Result<(Watcher, Snapshot, Receiver<Event>), WatchError> {
    let root = locate::default_projects_root().ok_or(WatchError::NoHome)?;
    start_all_with(&root, live::live_projects, TICK)
}

/// `list`가 돌려주는 폴더들을 감시한다. `every`마다 다시 물어 새 폴더를 더한다.
fn start_all_with(
    root: &Path,
    list: impl Fn() -> Vec<String> + Send + 'static,
    every: Duration,
) -> Result<(Watcher, Snapshot, Receiver<Event>), WatchError> {
    if !root.is_dir() {
        return Err(WatchError::NoProjectsRoot(root.to_path_buf()));
    }
    let (tx, rx) = mpsc::channel();
    let mut all = All {
        root: root.to_path_buf(),
        tx,
        watchers: HashMap::new(),
        warnings: Arc::default(),
    };
    let mut snapshot = Snapshot::default();
    for (project, snap, events) in all.add_new(&list()) {
        snapshot.warnings += snap.warnings;
        snapshot.sessions.extend(snap.sessions);
        all.forward(project, events);
    }
    snapshot.sessions.sort_by(session_order);

    // 돌려준 Watcher가 drop되면 이 채널이 닫히고, 스레드가 끝나면서 폴더별 감시도 모두 닫힌다
    let (stop, stopped) = mpsc::channel::<()>();
    thread::spawn(move || {
        while stopped.recv_timeout(every) == Err(RecvTimeoutError::Timeout) {
            for (project, snap, events) in all.add_new(&list()) {
                for e in diff(&Snapshot::default(), &snap) {
                    if !matches!(e, Event::ParseWarning { .. }) && all.tx.send(e).is_err() {
                        return;
                    }
                }
                if snap.warnings > 0 {
                    let _ = all.tx.send(total(&all.warnings, &project, snap.warnings));
                }
                all.forward(project, events);
            }
        }
    });
    Ok((Watcher::group(stop), snapshot, rx))
}

/// 폴더별 경고 수.
type Warnings = Arc<Mutex<HashMap<String, usize>>>;

struct All {
    root: PathBuf,
    tx: Sender<Event>,
    /// 비교용 경로 → 감시
    watchers: HashMap<String, Watcher>,
    warnings: Warnings,
}

impl All {
    /// 아직 보지 않는 폴더의 감시를 시작한다. 실패한 폴더는 다음에 다시 시도한다.
    fn add_new(&mut self, projects: &[String]) -> Vec<(String, Snapshot, Receiver<Event>)> {
        let new: Vec<&String> = projects
            .iter()
            .filter(|p| !self.watchers.contains_key(&locate::normalize_path(p)))
            .collect();
        // 기록이 많으면 읽는 데 오래 걸리므로 폴더마다 동시에 읽는다
        let root = &self.root;
        let started: Vec<_> = thread::scope(|scope| {
            let jobs: Vec<_> = new
                .iter()
                .map(|p| scope.spawn(move || start_with_root(root, Path::new(p))))
                .collect();
            jobs.into_iter().map(|j| j.join().ok()).collect()
        });
        let mut out = Vec::new();
        for (project, result) in new.into_iter().zip(started) {
            let Some(Ok((watcher, mut snap, events))) = result else {
                continue;
            };
            let key = locate::normalize_path(project);
            // 표기만 다른 같은 폴더
            if self.watchers.contains_key(&key) {
                continue;
            }
            self.watchers.insert(key, watcher);
            for s in &mut snap.sessions {
                s.project = Some(project.clone());
            }
            let _ = total(&self.warnings, project, snap.warnings);
            out.push((project.clone(), snap, events));
        }
        out
    }

    /// 폴더 하나의 이벤트에 폴더 이름을 붙여 합친 채널로 보낸다.
    fn forward(&self, project: String, events: Receiver<Event>) {
        let (tx, warnings) = (self.tx.clone(), Arc::clone(&self.warnings));
        thread::spawn(move || {
            for mut e in events {
                match &mut e {
                    Event::NodeAdded { node, .. } | Event::NodeUpdated { node } => {
                        if node.kind == NodeKind::Session {
                            node.project = Some(project.clone());
                        }
                    }
                    Event::ParseWarning { count } => e = total(&warnings, &project, *count),
                }
                if tx.send(e).is_err() {
                    return;
                }
            }
        });
    }
}

/// 폴더 하나의 경고 수를 고치고, 모두 더한 수를 이벤트로 만든다.
fn total(warnings: &Warnings, project: &str, count: usize) -> Event {
    let mut w = warnings
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    w.insert(project.to_owned(), count);
    Event::ParseWarning {
        count: w.values().sum(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::*;
    use std::time::Instant;

    fn write(root: &Path, dir: &str, cwd: &str, sid: &str) {
        let dir = root.join(dir);
        std::fs::create_dir_all(&dir).unwrap();
        let line = assistant(cwd, 0, "claude-opus-5-5", sid, None);
        std::fs::write(dir.join(format!("{sid}.jsonl")), format!("{line}\n")).unwrap();
    }

    #[test]
    fn merges_live_folders_and_adds_new_ones() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("projects");
        let cwd = |n: &str| tmp.path().join(n).to_string_lossy().into_owned();
        let (a, b, c) = (cwd("a"), cwd("b"), cwd("c"));
        write(&root, "enc-a", &a, "sa");
        write(&root, "enc-b", &b, "sb");
        write(&root, "enc-c", &c, "sc");

        let open = Arc::new(Mutex::new(vec![a.clone(), b.clone()]));
        let list = {
            let open = Arc::clone(&open);
            move || open.lock().unwrap().clone()
        };
        let (watcher, mut snap, rx) =
            start_all_with(&root, list, Duration::from_millis(50)).unwrap();
        let projects = |s: &Snapshot| -> Vec<(String, Option<String>)> {
            let mut v: Vec<_> = s
                .sessions
                .iter()
                .map(|n| (n.id.clone(), n.project.clone()))
                .collect();
            v.sort();
            v
        };
        // 켜져 있지 않은 폴더(c)는 나오지 않는다
        let both = [("sa".into(), Some(a.clone())), ("sb".into(), Some(b))];
        assert_eq!(projects(&snap), both);

        // 새로 켜진 폴더와, 이미 보던 폴더의 새 세션
        open.lock().unwrap().push(c.clone());
        write(&root, "enc-a", &a, "sa2");
        let deadline = Instant::now() + Duration::from_secs(10);
        while snap.sessions.len() < 4 {
            let left = deadline.saturating_duration_since(Instant::now());
            snap.apply(&rx.recv_timeout(left).unwrap());
        }
        let got = projects(&snap);
        assert!(got.contains(&("sc".into(), Some(c))));
        assert!(got.contains(&("sa2".into(), Some(a))));

        // 감시를 놓으면 채널도 닫힌다
        drop(watcher);
        while !matches!(rx.recv_timeout(Duration::from_secs(10)), Err(e) if {
            assert_eq!(e, RecvTimeoutError::Disconnected);
            true
        }) {}
    }

    #[test]
    fn warnings_are_summed() {
        let w = Warnings::default();
        total(&w, "a", 2);
        assert_eq!(total(&w, "b", 3), Event::ParseWarning { count: 5 });
        assert_eq!(total(&w, "a", 1), Event::ParseWarning { count: 4 });
    }
}
