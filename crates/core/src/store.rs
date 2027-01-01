use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

use crate::locate;
use crate::meta::SubagentMeta;
use crate::record::parse_line;
use crate::tail::{Chunk, Tail};
use crate::transcript::Transcript;

/// 처음 읽을 때 함께 쓰는 스레드의 최대 수. 여러 폴더를 한꺼번에 열 때도 PC가 버겁지 않게 묶어 둔다.
const MAX_READERS: usize = 4;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileKind {
    Session {
        session_id: String,
    },
    SubagentLog {
        session_id: String,
        agent_id: String,
    },
    SubagentMeta {
        session_id: String,
        agent_id: String,
    },
}

/// 기록 디렉터리 안의 경로가 무엇인지 판별한다. 관계없는 파일은 None.
pub fn classify(log_dir: &Path, path: &Path) -> Option<FileKind> {
    let rel = path.strip_prefix(log_dir).ok()?;
    let parts: Vec<&str> = rel
        .components()
        .map(|c| c.as_os_str().to_str())
        .collect::<Option<_>>()?;
    // 빈 id(".jsonl", "agent-.jsonl" 등)는 관련 파일이 아니다
    let nonempty = |s: &str| (!s.is_empty()).then(|| s.to_owned());
    match parts.as_slice() {
        [file] => file
            .strip_suffix(".jsonl")
            .and_then(nonempty)
            .map(|sid| FileKind::Session { session_id: sid }),
        [sid, "subagents", file] => {
            let session_id = nonempty(sid)?;
            let name = file.strip_prefix("agent-")?;
            if let Some(aid) = name.strip_suffix(".meta.json") {
                Some(FileKind::SubagentMeta {
                    session_id,
                    agent_id: nonempty(aid)?,
                })
            } else {
                name.strip_suffix(".jsonl")
                    .and_then(nonempty)
                    .map(|aid| FileKind::SubagentLog {
                        session_id,
                        agent_id: aid,
                    })
            }
        }
        _ => None,
    }
}

/// 기록 파일 하나의 읽기 위치와 누적 상태.
#[derive(Debug)]
pub struct LogState {
    tail: Tail,
    /// 직전 읽기가 실패했는지. 실패 구간의 경고를 한 번만 세기 위해 쓴다.
    failing: bool,
    pub transcript: Transcript,
}

impl LogState {
    fn new(path: &Path) -> Self {
        LogState {
            tail: Tail::new(path),
            failing: false,
            transcript: Transcript::default(),
        }
    }

    /// 새 줄을 읽어 반영하고, 읽지 못한 줄 수를 돌려준다.
    /// 읽기에 실패하면(권한 오류 등) 실패가 이어지는 동안 한 번만 1을 더하고,
    /// 파일이 없어진 경우(NotFound)는 경고가 아니므로 더하지 않는다. 다음 변경 때 다시 시도한다.
    fn refresh(&mut self) -> usize {
        let mut bad = 0;
        let transcript = &mut self.transcript;
        let read = self.tail.read_new(|chunk| match chunk {
            Chunk::Reset => *transcript = Transcript::default(),
            Chunk::Line(line) => match parse_line(line) {
                Some(f) => transcript.apply(f),
                None => bad += 1,
            },
        });
        match read {
            Ok(()) => self.failing = false,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(_) => {
                bad += usize::from(!self.failing);
                self.failing = true;
            }
        }
        bad
    }
}

#[derive(Debug, Default)]
pub struct SubagentState {
    pub session_id: String,
    pub log: Option<LogState>,
    pub meta: Option<SubagentMeta>,
}

/// 기록 디렉터리 하나(= 작업 폴더 하나)의 모든 세션과 서브에이전트 상태.
#[derive(Debug)]
pub struct Store {
    log_dir: PathBuf,
    /// 보여줄 폴더(`locate::target_key`의 값). None이면 기록 디렉터리의 세션을 모두 보여준다.
    target: Option<String>,
    pub sessions: BTreeMap<String, LogState>,
    pub subagents: BTreeMap<String, SubagentState>,
    pub warnings: usize,
}

impl Store {
    pub fn new(log_dir: PathBuf) -> Self {
        Store {
            log_dir,
            target: None,
            sessions: BTreeMap::new(),
            subagents: BTreeMap::new(),
            warnings: 0,
        }
    }

    /// `target` 폴더의 세션만 보여주는 저장소.
    pub fn for_project(log_dir: PathBuf, target: &str) -> Self {
        Store {
            target: Some(target.to_owned()),
            ..Store::new(log_dir)
        }
    }

    /// 보여줄 세션. 기록 디렉터리를 함께 쓰는 다른 폴더의 세션은 뺀다.
    /// 그런 폴더가 있으면, 어느 폴더의 것인지 아직 모르는 세션도 알 때까지 뺀다.
    pub fn shown_sessions(&self) -> impl Iterator<Item = (&String, &LogState)> {
        let foreign = |log: &LogState| match (&self.target, &log.transcript.cwd) {
            (Some(target), Some(cwd)) => locate::shares_log_dir(cwd, target),
            _ => false,
        };
        let shared = self.sessions.values().any(foreign);
        self.sessions
            .iter()
            .filter(move |(_, log)| !shared || (log.transcript.cwd.is_some() && !foreign(log)))
    }

    pub fn log_dir(&self) -> &Path {
        &self.log_dir
    }

    /// 디렉터리 안의 모든 관련 파일을 읽는다.
    pub fn scan(&mut self) {
        let files = list_files(&self.log_dir);
        let new: Vec<&Path> = files
            .iter()
            .map(PathBuf::as_path)
            .filter(|p| self.is_new_log(p))
            .collect();
        // 오래 걸리는 읽기만 나눠서 하고, 반영은 한 파일씩 읽을 때와 같은 순서로 한다
        let mut read = read_logs(new);
        for path in &files {
            self.apply(path, read.remove(path.as_path()));
        }
    }

    /// 아직 읽은 적 없는 기록 파일인지.
    fn is_new_log(&self, path: &Path) -> bool {
        match classify(&self.log_dir, path) {
            Some(FileKind::Session { session_id }) => !self.sessions.contains_key(&session_id),
            Some(FileKind::SubagentLog { agent_id, .. }) => self
                .subagents
                .get(&agent_id)
                .is_none_or(|s| s.log.is_none()),
            _ => false,
        }
    }

    /// 새로 생긴 디렉터리(`<세션>` 또는 `<세션>/subagents`) 안의 파일을 모두 읽는다.
    /// Linux(inotify)는 새 디렉터리에 감시를 나중에 붙이므로, 그 사이에 쓰인 파일은
    /// 이벤트가 오지 않는다. 관련 파일이 하나라도 있으면 true.
    pub fn scan_dir(&mut self, dir: &Path) -> bool {
        if !dir.starts_with(&self.log_dir) {
            return false;
        }
        let mut changed = false;
        let mut stack = vec![(dir.to_path_buf(), 0)];
        while let Some((d, depth)) = stack.pop() {
            let Ok(entries) = std::fs::read_dir(&d) else {
                continue;
            };
            for p in entries.flatten().map(|e| e.path()) {
                if p.is_dir() {
                    if depth < 2 {
                        stack.push((p, depth + 1));
                    }
                } else {
                    changed |= self.touch(&p);
                }
            }
        }
        changed
    }

    /// 파일 하나가 바뀌었을 때 호출한다. 관련 파일이면 true.
    /// 지워진 파일은 읽을 것이 없다. 읽은 적 없는 파일이면 빈 세션이 생기지 않게 건너뛴다.
    pub fn touch(&mut self, path: &Path) -> bool {
        !matches!(path.try_exists(), Ok(false)) && self.apply(path, None)
    }

    /// `read`는 미리 읽어 둔 결과. 이미 있는 기록이면 쓰지 않고 이어서 읽는다.
    fn apply(&mut self, path: &Path, read: Option<ReadLog>) -> bool {
        let Some(kind) = classify(&self.log_dir, path) else {
            return false;
        };
        match kind {
            FileKind::Session { session_id } => {
                self.warnings += match (self.sessions.entry(session_id), read) {
                    (Entry::Vacant(e), Some((log, bad))) => {
                        e.insert(log);
                        bad
                    }
                    (e, _) => e.or_insert_with(|| LogState::new(path)).refresh(),
                };
            }
            FileKind::SubagentLog {
                session_id,
                agent_id,
            } => {
                let sub = self
                    .subagents
                    .entry(agent_id)
                    .or_insert_with(|| SubagentState {
                        session_id,
                        ..SubagentState::default()
                    });
                self.warnings += match (&mut sub.log, read) {
                    (log @ None, Some((state, bad))) => {
                        *log = Some(state);
                        bad
                    }
                    (log, _) => log.get_or_insert_with(|| LogState::new(path)).refresh(),
                };
            }
            FileKind::SubagentMeta {
                session_id,
                agent_id,
            } => {
                let sub = self
                    .subagents
                    .entry(agent_id)
                    .or_insert_with(|| SubagentState {
                        session_id,
                        ..SubagentState::default()
                    });
                // 쓰는 도중이라 깨진 meta는 무시하고 이전 값을 유지한다(다음 변경 때 다시 읽음)
                if let Some(m) = std::fs::read_to_string(path)
                    .ok()
                    .and_then(|t| SubagentMeta::parse(&t))
                {
                    sub.meta = Some(m);
                }
            }
        }
        true
    }
}

/// 처음부터 읽은 기록과 읽지 못한 줄 수.
type ReadLog = (LogState, usize);

/// 기록 파일들을 여러 스레드로 읽는다.
fn read_logs(mut paths: Vec<&Path>) -> HashMap<&Path, ReadLog> {
    // 큰 파일이 마지막에 혼자 남지 않게 먼저 읽는다
    paths.sort_by_cached_key(|p| std::cmp::Reverse(p.metadata().map_or(0, |m| m.len())));
    let next = AtomicUsize::new(0);
    let work = || {
        let mut out = Vec::new();
        while let Some(&path) = paths.get(next.fetch_add(1, Ordering::Relaxed)) {
            let mut log = LogState::new(path);
            let bad = log.refresh();
            out.push((path, (log, bad)));
        }
        out
    };
    let readers = thread::available_parallelism()
        .map_or(1, usize::from)
        .min(MAX_READERS)
        .min(paths.len());
    thread::scope(|scope| {
        let jobs: Vec<_> = (0..readers).map(|_| scope.spawn(work)).collect();
        // 스레드가 실패해 빠진 파일은 apply가 다시 읽는다
        jobs.into_iter()
            .filter_map(|j| j.join().ok())
            .flatten()
            .collect()
    })
}

/// 최상위 *.jsonl 과 <세션>/subagents/* 파일 목록.
fn list_files(log_dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let Ok(entries) = std::fs::read_dir(log_dir) else {
        return out;
    };
    for p in entries.flatten().map(|e| e.path()) {
        if p.is_dir() {
            if let Ok(subs) = std::fs::read_dir(p.join("subagents")) {
                out.extend(subs.flatten().map(|e| e.path()));
            }
        } else {
            out.push(p);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::*;

    #[test]
    fn a_removed_file_never_read_adds_nothing() {
        let fx = Fixture::new();
        let mut s = fx.store();
        let subagents = fx.log_dir.join("s").join("subagents");
        for gone in [
            fx.log_dir.join("gone.jsonl"),
            subagents.join("agent-gone.jsonl"),
            subagents.join("agent-gone.meta.json"),
        ] {
            assert!(!s.touch(&gone));
        }
        assert!(s.sessions.is_empty() && s.subagents.is_empty());
    }

    #[test]
    fn classify_paths() {
        let d = Path::new("/logs");
        assert_eq!(
            classify(d, &d.join("s1.jsonl")),
            Some(FileKind::Session {
                session_id: "s1".into()
            })
        );
        assert_eq!(
            classify(d, &d.join("s1").join("subagents").join("agent-a1.jsonl")),
            Some(FileKind::SubagentLog {
                session_id: "s1".into(),
                agent_id: "a1".into()
            })
        );
        assert_eq!(
            classify(
                d,
                &d.join("s1").join("subagents").join("agent-a1.meta.json")
            ),
            Some(FileKind::SubagentMeta {
                session_id: "s1".into(),
                agent_id: "a1".into()
            })
        );
        assert_eq!(classify(d, &d.join("memory").join("x.md")), None);
        assert_eq!(classify(Path::new("/other"), &d.join("s1.jsonl")), None);
    }

    #[test]
    fn scan_reads_sessions_subagents_and_meta() {
        let fx = Fixture::new();
        let cwd = fx.cwd();
        fx.append_session(
            "s1",
            &[assistant(&cwd, 0, "claude-opus-5-5", "m1", Some("t1"))],
        );
        fx.append_subagent(
            "s1",
            "a1",
            &[assistant(&cwd, 1, "claude-haiku-5-5", "m2", None)],
        );
        fx.write_meta(
            "s1",
            "a1",
            &meta("t1", Some("claude-haiku-5-5"), false, false),
        );

        let store = fx.store();
        assert_eq!(store.sessions.len(), 1);
        assert_eq!(store.sessions["s1"].transcript.agent_calls, vec!["t1"]);
        let sub = &store.subagents["a1"];
        assert_eq!(sub.session_id, "s1");
        assert!(sub.log.is_some());
        assert_eq!(
            sub.meta.as_ref().unwrap().tool_use_id.as_deref(),
            Some("t1")
        );
        assert_eq!(store.warnings, 0);
    }

    #[test]
    fn scan_gives_the_same_result_as_reading_one_by_one() {
        let fx = Fixture::new();
        let cwd = fx.cwd();
        for i in 0..12 {
            let (sid, aid, call) = (format!("s{i}"), format!("a{i}"), format!("t{i}"));
            let mut lines = vec![assistant(&cwd, 0, "claude-opus-5-5", "m1", Some(&call))];
            lines.extend((0..i * 5).map(|n| user_text(&cwd, 1, &format!("{n}"))));
            fx.append_session(&sid, &lines);
            fx.append_subagent(
                &sid,
                &aid,
                &[assistant(&cwd, 1, "claude-haiku-5-5", "m2", None)],
            );
            fx.write_meta(&sid, &aid, &meta(&call, None, false, false));
        }
        std::fs::write(fx.log_dir.join("bad.jsonl"), "깨진 줄\n{}\n").unwrap();

        let mut one_by_one = Store::new(fx.log_dir.clone());
        for path in list_files(&fx.log_dir) {
            one_by_one.touch(&path);
        }
        let mut scanned = Store::new(fx.log_dir.clone());
        scanned.scan();
        let tree = |s: &Store| crate::tree::build(s, at(2));
        assert_eq!(scanned.sessions.len(), 13);
        assert_eq!(scanned.warnings, 1);
        assert_eq!(tree(&scanned), tree(&one_by_one));

        // 다시 훑으면 새로 붙은 줄만 더한다
        fx.append_session("s0", &[assistant(&cwd, 3, "claude-opus-5-5", "m9", None)]);
        scanned.scan();
        one_by_one.touch(&fx.log_dir.join("s0.jsonl"));
        assert_eq!(scanned.warnings, 1);
        assert_eq!(tree(&scanned), tree(&one_by_one));
    }

    #[test]
    fn scan_dir_reads_files_in_a_new_directory() {
        let fx = Fixture::new();
        let cwd = fx.cwd();
        fx.append_session(
            "s1",
            &[assistant(&cwd, 0, "claude-opus-5-5", "m1", Some("t1"))],
        );
        let mut store = fx.store();
        // 이벤트 없이 새 폴더와 파일이 생긴 상황 (inotify가 놓치는 경우)
        fx.append_subagent(
            "s1",
            "a1",
            &[assistant(&cwd, 1, "claude-haiku-5-5", "m2", None)],
        );
        fx.write_meta("s1", "a1", &meta("t1", None, false, false));
        assert!(store.subagents.is_empty());

        assert!(store.scan_dir(&fx.log_dir.join("s1")));
        assert!(store.subagents["a1"].log.is_some());
        assert!(store.subagents["a1"].meta.is_some());
        assert!(!store.scan_dir(fx.root.parent().unwrap()));
    }

    #[test]
    fn touch_reads_appended_lines_and_counts_broken_ones() {
        let fx = Fixture::new();
        let cwd = fx.cwd();
        fx.append_session("s1", &[assistant(&cwd, 0, "claude-opus-5-5", "m1", None)]);
        let mut store = fx.store();

        fx.append_session(
            "s1",
            &[
                "{not json".to_string(),
                assistant(&cwd, 2, "claude-sonnet-5-5", "m2", None),
            ],
        );
        assert!(store.touch(&fx.session_path("s1")));
        let t = &store.sessions["s1"].transcript;
        assert_eq!(t.model(), Some("claude-sonnet-5-5"));
        assert_eq!(store.warnings, 1);
    }

    #[test]
    fn classify_rejects_empty_ids() {
        let d = Path::new("/logs");
        assert_eq!(classify(d, &d.join(".jsonl")), None);
        assert_eq!(
            classify(d, &d.join("s1").join("subagents").join("agent-.jsonl")),
            None
        );
        assert_eq!(
            classify(d, &d.join("s1").join("subagents").join("agent-.meta.json")),
            None
        );
    }

    #[test]
    fn unreadable_file_warns_once() {
        // 디렉터리는 파일로 읽을 수 없다(Windows: 접근 거부, Linux: EISDIR). NotFound가 아니므로 경고 대상.
        let dir = tempfile::tempdir().unwrap();
        let mut st = LogState::new(dir.path());
        assert_eq!(st.refresh(), 1);
        assert_eq!(st.refresh(), 0);

        // 없어진 파일은 경고가 아니다
        let mut missing = LogState::new(&dir.path().join("missing.jsonl"));
        assert_eq!(missing.refresh(), 0);
    }

    #[test]
    fn half_written_meta_keeps_previous_value() {
        let fx = Fixture::new();
        fx.write_meta("s1", "a1", &meta("t1", None, false, false));
        let mut store = fx.store();
        let path = fx.subagent_dir("s1").join("agent-a1.meta.json");
        std::fs::write(&path, "{\"agentTy").unwrap();
        store.touch(&path);
        assert_eq!(
            store.subagents["a1"]
                .meta
                .as_ref()
                .unwrap()
                .tool_use_id
                .as_deref(),
            Some("t1")
        );
        assert_eq!(store.warnings, 0);
    }
}
