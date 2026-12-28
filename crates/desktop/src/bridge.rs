use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

use agentree_core::{Event, Node, Snapshot};
use serde::Serialize;

/// 화면으로 보내는 갱신. `seq`는 보낼 때마다 1씩 오른다.
/// 화면은 `seq`가 이어지는 `Patch`만 반영하고, 끊기면 `get_state`로 `Full`을 다시 받는다.
#[derive(Clone, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Message {
    /// 전체 트리. 폴더를 열 때와 `get_state`에서 보낸다.
    Full {
        seq: u64,
        project: String,
        snapshot: Snapshot,
        /// 앱을 켠 뒤 처음 보여줄 폴더를 아직 읽는 중
        loading: bool,
    },
    /// 직전 상태에서 바뀐 것만. `added`는 새로 생긴 노드 id(이동은 제외).
    Patch {
        seq: u64,
        project: String,
        events: Vec<Event>,
        added: Vec<String>,
    },
}

/// 첫 이벤트를 받은 뒤 `window` 동안 더 모은다. 채널이 닫혔으면 None.
pub fn drain_batch(rx: &Receiver<Event>, window: Duration) -> Option<Vec<Event>> {
    let first = rx.recv().ok()?;
    let deadline = Instant::now() + window;
    let mut events = vec![first];
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        match rx.recv_timeout(left) {
            Ok(ev) => events.push(ev),
            Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) => break,
        }
    }
    Some(events)
}

/// 이벤트를 스냅샷에 반영하고, 새로 추가된 노드 id(이동은 제외)를 돌려준다.
pub fn apply_batch(snapshot: &mut Snapshot, events: &[Event]) -> Vec<String> {
    let mut added = Vec::new();
    for ev in events {
        if let Event::NodeAdded { node, .. } = ev
            && find(&snapshot.sessions, &node.id).is_none()
        {
            added.push(node.id.clone());
        }
        snapshot.apply(ev);
    }
    added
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
        let events = drain_batch(&rx, W).unwrap();
        assert_eq!(events.len(), 3);
        let ids = apply_batch(&mut snap, &events);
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
        apply_batch(&mut snap, &drain_batch(&rx, W).unwrap());
        tx.send(added(Some("s2"), "a1", NodeKind::Subagent))
            .unwrap();
        let ids = apply_batch(&mut snap, &drain_batch(&rx, W).unwrap());
        assert!(ids.is_empty());
    }

    #[test]
    fn messages_are_tagged_by_kind() {
        let full = Message::Full {
            seq: 1,
            project: "p".into(),
            snapshot: Snapshot::default(),
            loading: false,
        };
        let v = serde_json::to_value(&full).unwrap();
        assert_eq!(v["kind"], "full");
        assert_eq!(v["seq"], 1);
        let patch = Message::Patch {
            seq: 2,
            project: "p".into(),
            events: vec![added(None, "s1", NodeKind::Session)],
            added: vec!["s1".into()],
        };
        let v = serde_json::to_value(&patch).unwrap();
        assert_eq!(v["kind"], "patch");
        assert_eq!(v["events"][0]["type"], "NodeAdded");
        assert_eq!(v["events"][0]["node"]["id"], "s1");
    }

    #[test]
    fn closed_channel_returns_none() {
        let (tx, rx) = channel::<Event>();
        drop(tx);
        assert!(drain_batch(&rx, W).is_none());
    }
}
