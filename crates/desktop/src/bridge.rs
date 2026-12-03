use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

use agentree_core::{Event, Node, Snapshot};
use serde::Serialize;

#[derive(Clone, Serialize)]
pub struct Update {
    pub snapshot: Snapshot,
    pub project: String,
    pub added: Vec<String>,
}

/// 첫 이벤트를 받은 뒤 `window` 동안 더 모아서 스냅샷에 반영한다.
/// 새로 추가된 노드 id(이동은 제외)를 돌려준다. 채널이 닫혔으면 None.
pub fn drain_batch(
    snapshot: &mut Snapshot,
    rx: &Receiver<Event>,
    window: Duration,
) -> Option<Vec<String>> {
    let first = rx.recv().ok()?;
    let deadline = Instant::now() + window;
    let mut added = Vec::new();
    let mut apply = |snapshot: &mut Snapshot, ev: Event| {
        if let Event::NodeAdded { node, .. } = &ev
            && find(&snapshot.sessions, &node.id).is_none()
        {
            added.push(node.id.clone());
        }
        snapshot.apply(&ev);
    };
    apply(snapshot, first);
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        match rx.recv_timeout(left) {
            Ok(ev) => apply(snapshot, ev),
            Err(RecvTimeoutError::Timeout) | Err(RecvTimeoutError::Disconnected) => break,
        }
    }
    Some(added)
}

fn find<'a>(nodes: &'a [Node], id: &str) -> Option<&'a Node> {
    nodes.iter().find_map(|n| {
        if n.id == id {
            Some(n)
        } else {
            find(&n.children, id)
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use agentree_core::NodeKind;
    use std::sync::mpsc::channel;

    fn added(parent: Option<&str>, id: &str, kind: NodeKind) -> Event {
        Event::NodeAdded {
            parent: parent.map(String::from),
            node: Node::new(id, kind),
        }
    }

    const W: Duration = Duration::from_millis(50);

    #[test]
    fn batches_events_and_reports_new_ids() {
        let (tx, rx) = channel();
        let mut snap = Snapshot::default();
        tx.send(added(None, "s1", NodeKind::Session)).unwrap();
        tx.send(added(Some("s1"), "a1", NodeKind::Subagent))
            .unwrap();
        let mut upd = Node::new("s1", NodeKind::Session);
        upd.title = Some("hello".into());
        tx.send(Event::NodeUpdated { node: upd }).unwrap();
        let ids = drain_batch(&mut snap, &rx, W).unwrap();
        assert_eq!(ids, vec!["s1".to_string(), "a1".to_string()]);
        assert_eq!(snap.sessions.len(), 1);
        assert_eq!(snap.sessions[0].title.as_deref(), Some("hello"));
        assert_eq!(snap.sessions[0].children.len(), 1);
    }

    #[test]
    fn moved_node_is_not_reported_as_added() {
        let (tx, rx) = channel();
        let mut snap = Snapshot::default();
        tx.send(added(None, "s1", NodeKind::Session)).unwrap();
        tx.send(added(None, "s2", NodeKind::Session)).unwrap();
        tx.send(added(Some("s1"), "a1", NodeKind::Subagent))
            .unwrap();
        drain_batch(&mut snap, &rx, W).unwrap();
        tx.send(added(Some("s2"), "a1", NodeKind::Subagent))
            .unwrap();
        let ids = drain_batch(&mut snap, &rx, W).unwrap();
        assert!(ids.is_empty());
    }

    #[test]
    fn closed_channel_returns_none() {
        let (tx, rx) = channel::<Event>();
        drop(tx);
        let mut snap = Snapshot::default();
        assert!(drain_batch(&mut snap, &rx, W).is_none());
    }
}
