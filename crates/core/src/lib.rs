pub mod browser;
pub mod conversation;
pub mod diff;
pub mod display;
pub mod github;
pub mod i18n;
pub mod live;
pub mod locate;
pub mod meta;
pub mod model;
pub mod multi;
pub mod process;
mod prompt;
pub mod record;
pub mod stats;
pub mod store;
pub mod tail;
pub mod transcript;
pub mod tree;
pub mod watch;

#[cfg(test)]
mod parity;
#[cfg(test)]
mod testutil;

/// 이 환경 변수가 있으면 TUI와 데스크톱 앱 모두 새 버전을 확인하지 않는다.
pub const NO_UPDATE_ENV: &str = "AGENTREE_NO_UPDATE";

pub use model::{Cost, Event, Node, NodeKind, Snapshot, Status, TokenUsage};
pub use multi::start_all;
pub use watch::{WatchError, Watcher, start, start_with_root};
