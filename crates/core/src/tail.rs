use std::fs::File;
use std::io::{self, BufRead, BufReader, Read, Seek, SeekFrom};
use std::path::PathBuf;

/// 파일이 바뀌치기됐는지 보려고 기억해 두는, 읽은 위치 바로 앞의 바이트 수.
const ANCHOR: usize = 256;

/// 한 번에 읽는 크기. 기본값(8KB)은 큰 기록을 처음 읽을 때 읽기 횟수가 너무 많다.
const BUFFER: usize = 256 * 1024;

/// 읽은 위치와 그 바로 앞의 내용(최대 `ANCHOR`바이트).
#[derive(Debug, Default)]
pub(crate) struct Position {
    offset: u64,
    anchor: Vec<u8>,
}

impl Position {
    /// 이어 읽을 자리로 파일을 옮긴다. 파일이 줄었거나, 읽은 부분의 끝이 그대로가 아니면
    /// (크기가 같거나 더 큰 다른 파일로 바뀜) 처음으로 되돌리고 true.
    pub(crate) fn resume(&mut self, file: &mut File) -> io::Result<bool> {
        let reset = !self.same_file(file)?;
        if reset {
            *self = Position::default();
        }
        file.seek(SeekFrom::Start(self.offset))?;
        Ok(reset)
    }

    fn same_file(&self, file: &mut File) -> io::Result<bool> {
        if file.metadata()?.len() < self.offset {
            return Ok(false);
        }
        let mut now = vec![0; self.anchor.len()];
        file.seek(SeekFrom::Start(self.offset - now.len() as u64))?;
        match file.read_exact(&mut now) {
            Ok(()) => Ok(now == self.anchor),
            // 크기를 잰 뒤에 줄었다
            Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => Ok(false),
            Err(e) => Err(e),
        }
    }

    /// `read`만큼 읽었다.
    pub(crate) fn advance(&mut self, read: &[u8]) {
        self.offset += read.len() as u64;
        self.anchor
            .extend_from_slice(&read[read.len().saturating_sub(ANCHOR)..]);
        self.anchor
            .drain(..self.anchor.len().saturating_sub(ANCHOR));
    }
}

/// 파일에서 이미 읽은 위치를 기억하고, 새로 추가된 완성 줄만 넘겨준다.
/// 한 줄씩 읽어 기록이 커도 메모리에 통째로 올리지 않는다.
#[derive(Debug)]
pub struct Tail {
    path: PathBuf,
    position: Position,
}

/// `Tail::read_new`가 차례로 넘겨주는 것.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Chunk<'a> {
    /// 파일이 줄거나 다른 내용으로 바뀌어 처음부터 다시 읽는다. 받는 쪽은 누적 상태를 초기화해야 한다.
    Reset,
    /// 줄바꿈을 뗀 한 줄. 빈 줄은 넘기지 않는다.
    Line(&'a str),
}

impl Tail {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Tail {
            path: path.into(),
            position: Position::default(),
        }
    }

    /// 새 줄을 끝까지 읽는다. 도중에 실패하면 이미 넘긴 줄 다음부터 이어 읽을 수 있다.
    pub fn read_new(&mut self, mut each: impl FnMut(Chunk)) -> io::Result<()> {
        let mut file = File::open(&self.path)?;
        if self.position.resume(&mut file)? {
            each(Chunk::Reset);
        }
        let mut reader = BufReader::with_capacity(BUFFER, file);
        let mut buf = Vec::new();
        // 줄바꿈으로 끝나지 않은 줄은 쓰는 중이므로, 위치를 옮기지 않고 다음에 처음부터 다시 읽는다
        while reader.read_until(b'\n', &mut buf)? > 0 && buf.last() == Some(&b'\n') {
            self.position.advance(&buf);
            let line = String::from_utf8_lossy(&buf);
            let line = line.trim_end_matches(['\r', '\n']);
            if !line.is_empty() {
                each(Chunk::Line(line));
            }
            buf.clear();
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn append(path: &std::path::Path, text: &str) {
        let mut f = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
            .unwrap();
        f.write_all(text.as_bytes()).unwrap();
    }

    #[derive(Default)]
    struct Read {
        reset: bool,
        lines: Vec<String>,
    }

    fn read(tail: &mut Tail) -> Read {
        let mut r = Read::default();
        tail.read_new(|chunk| match chunk {
            Chunk::Reset => {
                assert!(r.lines.is_empty(), "초기화는 줄보다 먼저 온다");
                r.reset = true;
            }
            Chunk::Line(line) => r.lines.push(line.to_owned()),
        })
        .unwrap();
        r
    }

    #[test]
    fn reads_only_new_complete_lines() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("s.jsonl");
        append(&path, "a\r\nb");
        let mut tail = Tail::new(&path);
        let r = read(&mut tail);
        assert_eq!(r.lines, vec!["a"]);
        assert!(!r.reset);

        append(&path, "c\n\nd\n");
        let r = read(&mut tail);
        assert_eq!(r.lines, vec!["bc", "d"]);

        let r = read(&mut tail);
        assert!(r.lines.is_empty());
    }

    #[test]
    fn shrunk_file_is_read_again_from_start() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("s.jsonl");
        append(&path, "first line\nsecond line\n");
        let mut tail = Tail::new(&path);
        read(&mut tail);

        std::fs::write(&path, "x\n").unwrap();
        let r = read(&mut tail);
        assert!(r.reset);
        assert_eq!(r.lines, vec!["x"]);
    }

    #[test]
    fn replaced_file_is_read_again_even_when_not_smaller() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("s.jsonl");
        append(&path, "aaaa\nbbbb\n");
        let mut tail = Tail::new(&path);
        read(&mut tail);

        // 같은 크기
        std::fs::write(&path, "cccc\ndddd\n").unwrap();
        let r = read(&mut tail);
        assert!(r.reset);
        assert_eq!(r.lines, vec!["cccc", "dddd"]);

        // 더 큰 크기
        std::fs::write(&path, "eeee\nffff\ngggg\n").unwrap();
        let r = read(&mut tail);
        assert!(r.reset);
        assert_eq!(r.lines, vec!["eeee", "ffff", "gggg"]);

        // 이어 쓴 것은 처음부터 읽지 않는다
        append(&path, "hhhh\n");
        let r = read(&mut tail);
        assert!(!r.reset);
        assert_eq!(r.lines, vec!["hhhh"]);
    }

    #[test]
    fn long_appended_file_is_not_mistaken_for_a_new_one() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("s.jsonl");
        let mut tail = Tail::new(&path);
        for i in 0..50 {
            append(&path, &format!("{i}:{}\n", "x".repeat(i * 20)));
            let r = read(&mut tail);
            assert!(!r.reset);
            assert_eq!(r.lines.len(), 1);
        }
    }

    #[test]
    fn large_file_is_split_in_linear_time() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("big.jsonl");
        let mut text = String::new();
        for i in 0..200_000 {
            text.push_str(&format!(
                "{{\"n\":{i},\"pad\":\"xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx\"}}\n"
            ));
        }
        std::fs::write(&path, &text).unwrap();
        assert!(text.len() > 10_000_000);

        let mut tail = Tail::new(&path);
        let start = std::time::Instant::now();
        let r = read(&mut tail);
        let elapsed = start.elapsed();
        assert_eq!(r.lines.len(), 200_000);
        assert!(
            elapsed < std::time::Duration::from_secs(2),
            "느림: {elapsed:?}"
        );
    }

    #[test]
    fn missing_file_is_error() {
        let mut tail = Tail::new("does/not/exist.jsonl");
        assert!(tail.read_new(|_| {}).is_err());
    }
}
