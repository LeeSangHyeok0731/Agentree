//! GitHub CLI(`gh`)로 PR 제목 읽기. 사용자의 로그인을 그대로 써서 비공개 저장소도 읽는다.

use std::collections::HashMap;
use std::io::Read;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use serde_json::Value;

/// `gh`가 답할 때까지 기다리는 최대 시간.
const TIMEOUT: Duration = Duration::from_secs(10);
/// 한 번에 묻는 PR 수.
const BATCH: usize = 50;

/// PR 주소 → 제목. `gh`가 없거나 로그인하지 않았거나 읽을 수 없는 PR은 빠진다.
/// 네트워크를 기다리므로 화면을 그리는 스레드에서 부르지 않는다.
pub fn pr_titles(urls: &[String]) -> HashMap<String, String> {
    let urls: Vec<&str> = urls
        .iter()
        .map(String::as_str)
        .filter(|u| pr_number(u).is_some())
        .collect();
    urls.chunks(BATCH)
        .filter_map(|batch| Some(parse(&run_gh(&query(batch))?, batch)))
        .flatten()
        .collect()
}

/// `https://github.com/<소유자>/<저장소>/pull/<번호>`의 번호. 다른 모양이면 None.
/// 질의에 그대로 넣으므로 따옴표 같은 글자가 섞이지 않게 엄격히 본다.
pub fn pr_number(url: &str) -> Option<&str> {
    let name = |s: &str| {
        !s.is_empty()
            && s.chars()
                .all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))
    };
    let mut parts = url.strip_prefix("https://github.com/")?.split('/');
    let (owner, repo, kind, number) = (parts.next()?, parts.next()?, parts.next()?, parts.next()?);
    let ok = parts.next().is_none()
        && name(owner)
        && name(repo)
        && kind == "pull"
        && !number.is_empty()
        && number.bytes().all(|b| b.is_ascii_digit());
    ok.then_some(number)
}

fn query(urls: &[&str]) -> String {
    let fields: String = urls
        .iter()
        .enumerate()
        .map(|(i, u)| format!("p{i}:resource(url:\"{u}\"){{...on PullRequest{{title}}}} "))
        .collect();
    format!("query{{{fields}}}")
}

fn parse(json: &str, urls: &[&str]) -> HashMap<String, String> {
    let v: Value = serde_json::from_str(json).unwrap_or_default();
    urls.iter()
        .enumerate()
        .filter_map(|(i, url)| {
            let title = v["data"][format!("p{i}")]["title"].as_str()?;
            Some(((*url).to_owned(), title.to_owned()))
        })
        .collect()
}

/// 일부 PR을 읽지 못하면 실패로 끝나도 나머지 답은 주므로, 종료 코드는 보지 않는다.
fn run_gh(query: &str) -> Option<String> {
    let mut command = Command::new("gh");
    command
        .args(["api", "graphql", "-f"])
        .arg(format!("query={query}"))
        .env("GH_PROMPT_DISABLED", "1")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // CREATE_NO_WINDOW: 데스크톱 앱에서 콘솔 창이 깜빡이지 않게 한다
        command.creation_flags(0x0800_0000);
    }
    let mut child = command.spawn().ok()?;
    let mut stdout = child.stdout.take()?;
    // 파이프가 가득 차 멈추지 않도록 기다리는 동안 따로 읽는다
    let reader = std::thread::spawn(move || {
        let mut out = String::new();
        stdout.read_to_string(&mut out).map(|_| out)
    });
    let deadline = Instant::now() + TIMEOUT;
    while matches!(child.try_wait(), Ok(None)) {
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            return None;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    reader.join().ok()?.ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_plain_pr_urls_have_a_number() {
        assert_eq!(pr_number("https://github.com/o/r.x/pull/17"), Some("17"));
        for bad in [
            "https://github.com/o/r/issues/1",
            "https://github.com/o/r/pull/",
            "https://github.com/o/r/pull/1/files",
            "https://github.com/o/r/pull/1\"){x}",
            "https://github.com/o/r\"/pull/1",
            "https://github.com//r/pull/1",
            "https://evil.com/o/r/pull/1",
            "http://github.com/o/r/pull/1",
        ] {
            assert_eq!(pr_number(bad), None, "{bad}");
        }
    }

    #[test]
    fn titles_are_matched_to_their_urls() {
        let urls = [
            "https://github.com/o/r/pull/1",
            "https://github.com/o/r/pull/2",
        ];
        let q = query(&urls);
        assert!(q.contains("p1:resource(url:\"https://github.com/o/r/pull/2\")"));
        // 읽지 못한 PR은 null로 온다
        let got = parse(r#"{"data":{"p0":null,"p1":{"title":"제목"}}}"#, &urls);
        assert_eq!(
            got,
            HashMap::from([(urls[1].to_owned(), "제목".to_owned())])
        );
        assert!(parse("로그인하세요", &urls).is_empty());
    }
}
