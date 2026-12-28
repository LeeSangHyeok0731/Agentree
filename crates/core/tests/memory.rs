//! 큰 기록을 읽을 때의 메모리 사용량. 할당을 프로세스 전체에서 세므로 테스트 하나만 둔다.

use std::alloc::{GlobalAlloc, Layout, System};
use std::io::Write;
use std::sync::atomic::{AtomicUsize, Ordering};

use agentree_core::store::Store;

static NOW: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

struct Counting;

// SAFETY: 받은 인자를 그대로 System에 넘기고, 크기만 따로 센다.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let now = NOW.fetch_add(layout.size(), Ordering::Relaxed) + layout.size();
        PEAK.fetch_max(now, Ordering::Relaxed);
        // SAFETY: 호출자가 지키는 조건이 System의 조건과 같다.
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        NOW.fetch_sub(layout.size(), Ordering::Relaxed);
        // SAFETY: 호출자가 지키는 조건이 System의 조건과 같다.
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static ALLOC: Counting = Counting;

#[test]
fn scanning_a_large_log_does_not_hold_it_in_memory() {
    const MB: usize = 1024 * 1024;
    let dir = tempfile::tempdir().unwrap();
    let mut file = std::fs::File::create(dir.path().join("s1.jsonl")).unwrap();
    let line = format!(
        "{{\"type\":\"user\",\"timestamp\":\"2026-01-01T00:00:00Z\",\"message\":{{\"content\":\"{}\"}}}}\n",
        "x".repeat(10_000)
    );
    for _ in 0..2_000 {
        file.write_all(line.as_bytes()).unwrap();
    }
    drop(file);

    let mut store = Store::new(dir.path().to_path_buf());
    let before = NOW.load(Ordering::Relaxed);
    PEAK.store(before, Ordering::Relaxed);
    store.scan();

    assert_eq!(store.sessions.len(), 1);
    assert_eq!(store.warnings, 0);
    let kept = NOW.load(Ordering::Relaxed).saturating_sub(before);
    let peak = PEAK.load(Ordering::Relaxed).saturating_sub(before);
    // 기록은 약 20MB다
    assert!(kept < MB, "읽은 뒤 남은 메모리: {kept}바이트");
    assert!(peak < 2 * MB, "읽는 동안의 최대 메모리: {peak}바이트");
}
