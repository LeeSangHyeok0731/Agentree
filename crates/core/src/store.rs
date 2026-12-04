use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::meta::SubagentMeta;
use crate::record::parse_line;
use crate::tail::Tail;
use crate::transcript::Transcript;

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
    /// 읽기에 실패하면(권한 오류 등) 실패가 이어지는 동안 한 번만 1을 돌려주고,
    /// 파일이 없어진 경우(NotFound)는 경고가 아니므로 0을 돌려준다. 다음 변경 때 다시 시도한다.
    fn refresh(&mut self) -> usize {
        let read = match self.tail.read_new_lines() {
            Ok(read) => {
                self.failing = false;
                read
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return 0,
            Err(_) => {
                let warn = !self.failing;
                self.failing = true;
                return usize::from(warn);
            }
        };
        if read.reset {
            self.transcript = Transcript::default();
        }
        let mut bad = 0;
        for line in read.lines {
            match parse_line(&line) {
                Some(f) => self.transcript.apply(f),
                None => bad += 1,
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
    pub sessions: BTreeMap<String, LogState>,
    pub subagents: BTreeMap<String, SubagentState>,
    pub warnings: usize,
}

impl Store {
    pub fn new(log_dir: PathBuf) -> Self {
        Store {
            log_dir,
            sessions: BTreeMap::new(),
            subagents: BTreeMap::new(),
            warnings: 0,
        }
    }

    pub fn log_dir(&self) -> &Path {
        &self.log_dir
    }

    /// 디렉터리 안의 모든 관련 파일을 읽는다.
    pub fn scan(&mut self) {
        for path in list_files(&self.log_dir) {
            self.touch(&path);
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
    pub fn touch(&mut self, path: &Path) -> bool {
        let Some(kind) = classify(&self.log_dir, path) else {
            return false;
        };
        match kind {
            FileKind::Session { session_id } => {
                let st = self
                    .sessions
                    .entry(session_id)
                    .or_insert_with(|| LogState::new(path));
                self.warnings += st.refresh();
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
                let st = sub.log.get_or_insert_with(|| LogState::new(path));
                self.warnings += st.refresh();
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
