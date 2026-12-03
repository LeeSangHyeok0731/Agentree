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
    match parts.as_slice() {
        [file] => file.strip_suffix(".jsonl").map(|sid| FileKind::Session {
            session_id: sid.to_owned(),
        }),
        [sid, "subagents", file] => {
            let name = file.strip_prefix("agent-")?;
            let session_id = (*sid).to_owned();
            if let Some(aid) = name.strip_suffix(".meta.json") {
                Some(FileKind::SubagentMeta {
                    session_id,
                    agent_id: aid.to_owned(),
                })
            } else {
                name.strip_suffix(".jsonl")
                    .map(|aid| FileKind::SubagentLog {
                        session_id,
                        agent_id: aid.to_owned(),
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
    pub transcript: Transcript,
}

impl LogState {
    fn new(path: &Path) -> Self {
        LogState {
            tail: Tail::new(path),
            transcript: Transcript::default(),
        }
    }

    /// 새 줄을 읽어 반영하고, 읽지 못한 줄 수를 돌려준다.
    /// 파일을 열 수 없으면(잠김, 삭제) 0을 돌려주고 다음 변경 때 다시 시도한다.
    fn refresh(&mut self) -> usize {
        let Ok(read) = self.tail.read_new_lines() else {
            return 0;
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
