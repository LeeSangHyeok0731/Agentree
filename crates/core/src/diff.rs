use std::collections::HashMap;

use crate::model::{Event, Node, Snapshot, child_order, session_order};

fn flatten<'a>(
    nodes: &'a [Node],
    parent: Option<&'a str>,
    out: &mut Vec<(Option<&'a str>, &'a Node)>,
) {
    for n in nodes {
        out.push((parent, n));
        flatten(&n.children, Some(&n.id), out);
    }
}

/// 두 스냅샷의 차이를 이벤트로 만든다. 전위 순회라 부모 이벤트가 자식보다 먼저 나온다.
pub fn diff(old: &Snapshot, new: &Snapshot) -> Vec<Event> {
    let mut old_flat = Vec::new();
    flatten(&old.sessions, None, &mut old_flat);
    let old_map: HashMap<&str, (Option<&str>, &Node)> = old_flat
        .into_iter()
        .map(|(p, n)| (n.id.as_str(), (p, n)))
        .collect();

    let mut new_flat = Vec::new();
    flatten(&new.sessions, None, &mut new_flat);

    let mut events = Vec::new();
    for (parent, node) in new_flat {
        match old_map.get(node.id.as_str()) {
            Some((old_parent, old_node)) if *old_parent == parent => {
                if old_node.shallow() != node.shallow() {
                    events.push(Event::NodeUpdated {
                        node: node.shallow(),
                    });
                }
            }
            // 새 노드이거나 부모가 바뀐 노드(이동)
            _ => events.push(Event::NodeAdded {
                parent: parent.map(str::to_owned),
                node: node.shallow(),
            }),
        }
    }
    if old.warnings != new.warnings {
        events.push(Event::ParseWarning {
            count: new.warnings,
        });
    }
    events
}

impl Snapshot {
    /// diff가 만든 이벤트를 반영한다. 화면 쪽은 이 함수로 자기 사본을 최신으로 유지한다.
    pub fn apply(&mut self, event: &Event) {
        match event {
            Event::NodeAdded { parent, node } => {
                let kept = remove(&mut self.sessions, &node.id)
                    .map(|n| n.children)
                    .unwrap_or_default();
                let mut node = node.clone();
                node.children = kept;
                match parent {
                    None => self.sessions.push(node),
                    Some(pid) => {
                        if let Some(p) = find_mut(&mut self.sessions, pid) {
                            p.children.push(node);
                        }
                    }
                }
            }
            Event::NodeUpdated { node } => {
                if let Some(n) = find_mut(&mut self.sessions, &node.id) {
                    let children = std::mem::take(&mut n.children);
                    *n = node.clone();
                    n.children = children;
                }
            }
            Event::ParseWarning { count } => self.warnings = *count,
        }
        self.sessions.sort_by(session_order);
        for s in &mut self.sessions {
            sort_children(s);
        }
    }
}

fn sort_children(n: &mut Node) {
    n.children.sort_by(child_order);
    for c in &mut n.children {
        sort_children(c);
    }
}

fn find_mut<'a>(nodes: &'a mut [Node], id: &str) -> Option<&'a mut Node> {
    for n in nodes {
        if n.id == id {
            return Some(n);
        }
        if let Some(found) = find_mut(&mut n.children, id) {
            return Some(found);
        }
    }
    None
}

fn remove(nodes: &mut Vec<Node>, id: &str) -> Option<Node> {
    if let Some(i) = nodes.iter().position(|n| n.id == id) {
        return Some(nodes.remove(i));
    }
    nodes.iter_mut().find_map(|n| remove(&mut n.children, id))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::*;
    use crate::tree::build;

    fn apply_all(mut snap: Snapshot, events: &[Event]) -> Snapshot {
        for e in events {
            snap.apply(e);
        }
        snap
    }

    #[test]
    fn no_change_no_events() {
        let fx = Fixture::new();
        let cwd = fx.cwd();
        fx.append_session("s", &[assistant(&cwd, 0, "claude-opus-5-5", "m1", None)]);
        let a = build(&fx.store(), at(1));
        assert!(diff(&a, &a).is_empty());
    }

    #[test]
    fn new_subagent_and_status_change_replay_to_same_snapshot() {
        let fx = Fixture::new();
        let cwd = fx.cwd();
        fx.append_session(
            "s",
            &[assistant(&cwd, 0, "claude-opus-5-5", "m1", Some("t1"))],
        );
        let mut store = fx.store();
        let old = build(&store, at(1));

        fx.append_subagent(
            "s",
            "a1",
            &[assistant(&cwd, 1, "claude-haiku-5-5", "m2", None)],
        );
        fx.write_meta("s", "a1", &meta("t1", None, false, false));
        fx.append_session("s", &[tool_result(&cwd, 2, "t1"), "{broken".to_string()]);
        store.touch(&fx.subagent_dir("s").join("agent-a1.jsonl"));
        store.touch(&fx.subagent_dir("s").join("agent-a1.meta.json"));
        store.touch(&fx.session_path("s"));
        let new = build(&store, at(3));

        let events = diff(&old, &new);
        assert!(events.iter().any(|e| matches!(e, Event::NodeAdded { parent: Some(p), node } if p == "s" && node.id == "a1")));
        assert!(
            events
                .iter()
                .any(|e| matches!(e, Event::NodeUpdated { node } if node.id == "s"))
        );
        assert!(
            events
                .iter()
                .any(|e| matches!(e, Event::ParseWarning { count: 1 }))
        );
        assert_eq!(apply_all(old, &events), new);
    }

    #[test]
    fn new_session_and_moved_orphan_replay_to_same_snapshot() {
        let fx = Fixture::new();
        let cwd = fx.cwd();
        fx.append_session("s1", &[assistant(&cwd, 0, "claude-opus-5-5", "m1", None)]);
        fx.append_subagent(
            "s1",
            "a1",
            &[assistant(&cwd, 1, "claude-haiku-5-5", "m2", None)],
        );
        fx.append_subagent(
            "s1",
            "a2",
            &[assistant(&cwd, 2, "claude-haiku-5-5", "m3", None)],
        );
        fx.write_meta("s1", "a2", &meta("t2", None, false, false)); // a1의 호출이 아직 안 보임 → 부모 불명
        let mut store = fx.store();
        let old = build(&store, at(3));
        assert!(
            old.sessions[0]
                .children
                .iter()
                .any(|n| n.id == "a2" && n.orphan)
        );

        fx.write_meta("s1", "a1", &meta("t-unknown", None, false, false));
        fx.append_subagent(
            "s1",
            "a1",
            &[assistant(&cwd, 3, "claude-haiku-5-5", "m4", Some("t2"))],
        );
        fx.append_session("s2", &[assistant(&cwd, 5, "claude-sonnet-5-5", "m5", None)]);
        store.touch(&fx.subagent_dir("s1").join("agent-a1.meta.json"));
        store.touch(&fx.subagent_dir("s1").join("agent-a1.jsonl"));
        store.touch(&fx.session_path("s2"));
        let new = build(&store, at(6));
        assert!(
            new.sessions[1].children[0]
                .children
                .iter()
                .any(|n| n.id == "a2" && !n.orphan)
        );

        let events = diff(&old, &new);
        assert_eq!(apply_all(old, &events), new);
        assert_eq!(new.sessions[0].id, "s2");
    }
}
