use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::PathBuf;

/// 파일에서 이미 읽은 위치를 기억하고, 새로 추가된 완성 줄만 돌려준다.
#[derive(Debug)]
pub struct Tail {
    path: PathBuf,
    offset: u64,
    partial: Vec<u8>,
}

#[derive(Debug, Default, PartialEq)]
pub struct ReadResult {
    /// 파일이 줄어들어 처음부터 다시 읽었다. 호출자는 누적 상태를 초기화해야 한다.
    pub reset: bool,
    pub lines: Vec<String>,
}

impl Tail {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Tail {
            path: path.into(),
            offset: 0,
            partial: Vec::new(),
        }
    }

    pub fn read_new_lines(&mut self) -> io::Result<ReadResult> {
        let mut file = File::open(&self.path)?;
        let len = file.metadata()?.len();
        let mut result = ReadResult::default();
        if len < self.offset {
            self.offset = 0;
            self.partial.clear();
            result.reset = true;
        }
        file.seek(SeekFrom::Start(self.offset))?;
        let mut buf = Vec::new();
        file.read_to_end(&mut buf)?;
        self.offset += buf.len() as u64;
        self.partial.extend_from_slice(&buf);

        // 줄바꿈으로 끝난 줄만 꺼내고, 나머지(쓰는 중인 줄)는 다음 읽기로 남긴다
        // 커서로 훑고 마지막에 한 번만 drain해서 선형 시간을 유지한다
        let mut start = 0;
        while let Some(rel) = self.partial[start..].iter().position(|&b| b == b'\n') {
            let end = start + rel;
            let line = String::from_utf8_lossy(&self.partial[start..end]);
            let line = line.trim_end_matches(['\r', '\n']);
            if !line.is_empty() {
                result.lines.push(line.to_owned());
            }
            start = end + 1;
        }
        self.partial.drain(..start);
        Ok(result)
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

    #[test]
    fn reads_only_new_complete_lines() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("s.jsonl");
        append(&path, "a\r\nb");
        let mut tail = Tail::new(&path);
        let r = tail.read_new_lines().unwrap();
        assert_eq!(r.lines, vec!["a"]);
        assert!(!r.reset);

        append(&path, "c\n\nd\n");
        let r = tail.read_new_lines().unwrap();
        assert_eq!(r.lines, vec!["bc", "d"]);

        let r = tail.read_new_lines().unwrap();
        assert!(r.lines.is_empty());
    }

    #[test]
    fn shrunk_file_is_read_again_from_start() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("s.jsonl");
        append(&path, "first line\nsecond line\n");
        let mut tail = Tail::new(&path);
        tail.read_new_lines().unwrap();

        std::fs::write(&path, "x\n").unwrap();
        let r = tail.read_new_lines().unwrap();
        assert!(r.reset);
        assert_eq!(r.lines, vec!["x"]);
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
        let r = tail.read_new_lines().unwrap();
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
        assert!(tail.read_new_lines().is_err());
    }
}
