//! `--rows`: 트리를 줄 목록으로 풀어 JSON 한 줄씩 내보낸다. 화면은 받는 쪽(가벼운 플러그인)이 그린다.
//!
//! 바뀔 때마다 `{"rows":[{"id","depth","state","symbol","model","name","time","active"}]}` 전체를 다시 쓴다.
//! 표준 입력이 닫히면 끝난다.

use std::io::{self, Read, Write};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, TryRecvError};
use std::thread;
use std::time::Duration;

use agentree_core::display::{elapsed, format_duration, plain, short_model, status_symbol};
use agentree_core::{Event, Node, Snapshot, Status};
use chrono::{DateTime, Utc};
use serde_json::{Value, json};

use crate::app::is_active;
use crate::dump::label;

/// 주고받는 형식의 버전. 형식을 바꾸면 올리고 플러그인도 함께 고친다.
pub const PROTOCOL: u32 = 1;

/// 경과 시간을 다시 계산하는 주기.
const TICK: Duration = Duration::from_secs(1);

/// 한 번에 보내는 가장 많은 줄. 세션은 최신 것부터 온다.
const MAX_ROWS: usize = 500;

pub fn run(
    mut snapshot: Snapshot,
    events: &Receiver<Event>,
    mut input: impl Read + Send + 'static,
    out: &mut impl Write,
) -> io::Result<()> {
    let (closed_tx, closed) = mpsc::channel::<()>();
    thread::spawn(move || {
        let _ = io::copy(&mut input, &mut io::sink());
        drop(closed_tx);
    });
    let mut sent = String::new();
    loop {
        let line = render(&snapshot, Utc::now()).to_string();
        if line != sent {
            writeln!(out, "{line}")?;
            out.flush()?;
            sent = line;
        }
        if closed.try_recv() == Err(TryRecvError::Disconnected) {
            return Ok(());
        }
        match events.recv_timeout(TICK) {
            Ok(ev) => {
                snapshot.apply(&ev);
                // 몰려온 변경은 한 번에 반영한다
                while let Ok(ev) = events.try_recv() {
                    snapshot.apply(&ev);
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return Ok(()),
        }
    }
}

fn render(snapshot: &Snapshot, now: DateTime<Utc>) -> Value {
    let mut rows = Vec::new();
    push(&snapshot.sessions, 0, now, &mut rows);
    json!({ "rows": rows })
}

fn push(nodes: &[Node], depth: usize, now: DateTime<Utc>, out: &mut Vec<Value>) {
    for n in nodes {
        if out.len() == MAX_ROWS {
            return;
        }
        let state = match n.status {
            _ if n.orphan => "unknown",
            _ if n.waiting => "waiting",
            Status::Running => "running",
            Status::Done => "done",
            Status::Ended => "ended",
            Status::Unknown => "unknown",
        };
        out.push(json!({
            "id": n.id,
            "depth": depth,
            "state": state,
            "symbol": status_symbol(n),
            "model": n.model.as_deref().map(|m| plain(short_model(m))),
            "name": plain(&label(n)),
            "time": elapsed(n, now).map(format_duration),
            "active": is_active(n),
        }));
        push(&n.children, depth + 1, now, out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use agentree_core::NodeKind;
    use chrono::TimeZone;

    fn running() -> Snapshot {
        let mut s = Node::new("s1", NodeKind::Session);
        s.model = Some("claude-opus-5-5".into());
        s.title = Some("설계\n회의".into());
        s.status = Status::Running;
        s.started_at = Some(Utc.with_ymd_and_hms(2026, 12, 3, 10, 0, 0).unwrap());
        let mut a = Node::new("a1", NodeKind::Subagent);
        a.agent_type = Some("Explore".into());
        a.status = Status::Done;
        s.children.push(a);
        Snapshot {
            sessions: vec![s],
            warnings: 0,
        }
    }

    #[test]
    fn flattens_the_tree_in_order() {
        let now = Utc.with_ymd_and_hms(2026, 12, 3, 10, 2, 5).unwrap();
        assert_eq!(
            render(&running(), now),
            json!({ "rows": [
                { "id": "s1", "depth": 0, "state": "running", "symbol": "●", "model": "opus",
                  "name": "설계 회의", "time": "2m 05s", "active": true },
                { "id": "a1", "depth": 1, "state": "done", "symbol": "✓", "model": null,
                  "name": "Explore", "time": null, "active": false },
            ] })
        );
    }

    #[test]
    fn applies_events_and_ends_when_the_watcher_ends() {
        let (tx, rx) = mpsc::channel();
        let mut node = running().sessions[0].shallow();
        node.title = Some("새 제목".into());
        tx.send(Event::NodeUpdated { node }).unwrap();
        drop(tx);
        let (_open, input) = io::pipe().map(|(r, w)| (w, r)).unwrap();
        let mut out = Vec::new();
        run(running(), &rx, input, &mut out).unwrap();
        let out = String::from_utf8(out).unwrap();
        assert!(out.lines().last().unwrap().contains("새 제목"), "{out}");
    }

    #[test]
    fn ends_when_the_reader_goes_away() {
        let (_tx, rx) = mpsc::channel();
        run(running(), &rx, io::empty(), &mut Vec::new()).unwrap();
    }
}
