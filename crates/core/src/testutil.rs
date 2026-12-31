#![allow(dead_code, reason = "모듈마다 필요한 도구만 골라 쓴다")]
//! 테스트용 가짜 기록 생성 도구. 실제 사용자 기록은 쓰지 않는다.
use std::io::Write;
use std::path::{Path, PathBuf};

use chrono::{DateTime, Duration, SecondsFormat, TimeZone, Utc};
use serde_json::json;
use tempfile::TempDir;

use crate::store::Store;

pub fn base() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 12, 3, 10, 0, 0).unwrap()
}

/// 기준 시각 + min분
pub fn at(min: i64) -> DateTime<Utc> {
    base() + Duration::minutes(min)
}

fn ts(min: i64) -> String {
    at(min).to_rfc3339_opts(SecondsFormat::Secs, true)
}

pub fn user_text(cwd: &str, min: i64, text: &str) -> String {
    json!({"type":"user","cwd":cwd,"timestamp":ts(min),
           "message":{"role":"user","content":text}})
    .to_string()
}

/// agent_call이 있으면 Agent 도구 호출 블록을 넣는다.
pub fn assistant(
    cwd: &str,
    min: i64,
    model: &str,
    msg_id: &str,
    agent_call: Option<&str>,
) -> String {
    let mut content = vec![json!({"type":"text","text":"ok"})];
    if let Some(id) = agent_call {
        content.push(json!({"type":"tool_use","id":id,"name":"Agent","input":{}}));
    }
    json!({"type":"assistant","cwd":cwd,"timestamp":ts(min),
           "message":{"id":msg_id,"model":model,"role":"assistant","content":content,
                      "usage":{"input_tokens":10,"output_tokens":5,
                               "cache_read_input_tokens":0,"cache_creation_input_tokens":0}}})
    .to_string()
}

pub fn tool_result(cwd: &str, min: i64, tool_use_id: &str) -> String {
    json!({"type":"user","cwd":cwd,"timestamp":ts(min),
           "message":{"role":"user","content":[{"type":"tool_result","tool_use_id":tool_use_id,"content":"done"}]}})
    .to_string()
}

/// 세션을 백그라운드로 넘길 때 원래 기록에 남는 줄
pub fn continued_in(min: i64, next: &str) -> String {
    json!({"type":"continued-in","timestamp":ts(min),"continuedInSessionId":next}).to_string()
}

pub fn ai_title(title: &str) -> String {
    json!({"type":"ai-title","aiTitle":title}).to_string()
}

pub fn meta(tool_use_id: &str, model: Option<&str>, background: bool, finished: bool) -> String {
    let mut v = json!({"agentType":"web-fetch","description":"Fetch docs","toolUseId":tool_use_id,
                       "spawnDepth":1,"requestShape": if background {"background"} else {"foreground"},
                       "finished":finished});
    if let Some(m) = model {
        v["model"] = json!(m);
    }
    v.to_string()
}

/// 임시 폴더 안에 projects 루트, 기록 디렉터리 하나, 대상 프로젝트 폴더를 만든다.
pub struct Fixture {
    _tmp: TempDir,
    pub root: PathBuf,
    pub log_dir: PathBuf,
    pub project: PathBuf,
}

impl Fixture {
    pub fn new() -> Self {
        let tmp = tempfile::tempdir().unwrap();
        // Claude Code처럼 링크를 푼 경로를 쓴다(macOS의 임시 폴더는 링크 아래에 있다)
        let base = crate::locate::resolve(tmp.path());
        let root = base.join("projects");
        let log_dir = root.join("enc-proj");
        let project = base.join("proj");
        std::fs::create_dir_all(&log_dir).unwrap();
        std::fs::create_dir_all(&project).unwrap();
        Fixture {
            _tmp: tmp,
            root,
            log_dir,
            project,
        }
    }

    pub fn cwd(&self) -> String {
        self.project.to_string_lossy().into_owned()
    }

    pub fn session_path(&self, sid: &str) -> PathBuf {
        self.log_dir.join(format!("{sid}.jsonl"))
    }

    pub fn subagent_dir(&self, sid: &str) -> PathBuf {
        self.log_dir.join(sid).join("subagents")
    }

    pub fn append_session(&self, sid: &str, lines: &[String]) {
        append(&self.session_path(sid), lines);
    }

    pub fn append_subagent(&self, sid: &str, aid: &str, lines: &[String]) {
        append(
            &self.subagent_dir(sid).join(format!("agent-{aid}.jsonl")),
            lines,
        );
    }

    pub fn write_meta(&self, sid: &str, aid: &str, meta: &str) {
        let dir = self.subagent_dir(sid);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(format!("agent-{aid}.meta.json")), meta).unwrap();
    }

    pub fn store(&self) -> Store {
        let mut s = Store::new(self.log_dir.clone());
        s.scan();
        s
    }
}

fn append(path: &Path, lines: &[String]) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let mut f = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .unwrap();
    for l in lines {
        writeln!(f, "{l}").unwrap();
    }
}
