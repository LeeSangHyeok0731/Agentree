//! 앱을 켤 때 주는 인자. 터미널의 agentree와 같은 이름을 쓴다.

use std::path::PathBuf;

use agentree_core::i18n::{self, Lang};

#[derive(Debug, Default, PartialEq)]
pub struct Options {
    /// `--projects`: 켜져 있는 모든 폴더로 시작
    pub projects: bool,
    /// `--all`: 지난 세션까지 모두 보기로 시작
    pub all: bool,
    /// `--notify`: 입력 대기 알림을 켠 채로 시작
    pub notify: bool,
    /// `--lang`: 이번 실행에만 쓸 언어
    pub lang: Option<Lang>,
    pub folder: Option<PathBuf>,
}

/// `--lang`에 코드가 없거나 모르는 값이면 None.
pub fn parse(args: Vec<String>) -> Option<Options> {
    let (lang, rest) = i18n::take_lang(args)?;
    let has = |name: &str| rest.iter().any(|a| a == name);
    Some(Options {
        projects: has("--projects"),
        all: has("--all"),
        notify: has("--notify"),
        lang,
        folder: rest
            .iter()
            .find(|a| !a.starts_with("--"))
            .map(PathBuf::from),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parsed(args: &[&str]) -> Option<Options> {
        parse(args.iter().map(ToString::to_string).collect())
    }

    #[test]
    fn options_are_the_same_as_in_the_terminal() {
        assert_eq!(parsed(&[]), Some(Options::default()));
        let all = Options {
            projects: true,
            all: true,
            notify: true,
            lang: Some(Lang::En),
            folder: Some(PathBuf::from("work")),
        };
        let args = ["--projects", "--lang", "en", "--all", "work", "--notify"];
        assert_eq!(parsed(&args), Some(all));
    }

    #[test]
    fn the_language_code_is_not_a_folder() {
        let got = parsed(&["--lang", "en"]).unwrap();
        assert_eq!((got.lang, got.folder), (Some(Lang::En), None));
        assert_eq!(parsed(&["--lang", "xx"]), None);
    }
}
