//! 화면에 쓰는 언어. 번역은 저장소의 locales/<코드>.json을 데스크톱 화면과 함께 쓴다.

use std::collections::HashMap;
use std::fmt::Display;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::sync::atomic::{AtomicU8, Ordering};

/// 저장한 선택을 담는 파일 이름. 설치 프로그램도 같은 파일을 쓴다.
const FILE: &str = "language";

/// 지원하는 언어. 선언 순서가 목록 순서이고 `ALL`, `TABLES`의 순서와 같다.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    Ko,
    En,
    Ja,
    ZhCn,
    Es,
    Fr,
    De,
}

impl Lang {
    pub const ALL: [Lang; 7] = [
        Lang::Ko,
        Lang::En,
        Lang::Ja,
        Lang::ZhCn,
        Lang::Es,
        Lang::Fr,
        Lang::De,
    ];

    pub fn code(self) -> &'static str {
        match self {
            Lang::Ko => "ko",
            Lang::En => "en",
            Lang::Ja => "ja",
            Lang::ZhCn => "zh-CN",
            Lang::Es => "es",
            Lang::Fr => "fr",
            Lang::De => "de",
        }
    }

    /// 목록에 보여줄 이름. 각 언어로 적는다.
    pub fn name(self) -> &'static str {
        match self {
            Lang::Ko => "한국어",
            Lang::En => "English",
            Lang::Ja => "日本語",
            Lang::ZhCn => "简体中文",
            Lang::Es => "Español",
            Lang::Fr => "Français",
            Lang::De => "Deutsch",
        }
    }

    /// 정확한 코드만 받는다.
    pub fn from_code(code: &str) -> Option<Lang> {
        Lang::ALL.into_iter().find(|l| l.code() == code)
    }

    /// "ja-JP", "ko_KR.UTF-8" 같은 컴퓨터의 언어 표시. 중국어는 간체만 있어 번체도 간체로 본다.
    pub fn from_tag(tag: &str) -> Option<Lang> {
        let primary = tag.split(['-', '_', '.', '@']).next()?.to_ascii_lowercase();
        Lang::ALL
            .into_iter()
            .find(|l| l.code().split('-').next() == Some(primary.as_str()))
    }
}

/// 저장한 선택, 컴퓨터의 표시 언어, 영어 순으로 고른다.
pub fn resolve(saved: Option<Lang>, system: Option<&str>) -> Lang {
    saved
        .or_else(|| system.and_then(Lang::from_tag))
        .unwrap_or(Lang::En)
}

/// 앱과 TUI가 함께 쓰는 설정 폴더.
pub fn settings_dir() -> Option<PathBuf> {
    dirs::config_dir().map(|d| d.join("Agentree"))
}

/// 저장한 선택. 파일이 없거나 읽을 수 없거나 모르는 값이면 None.
pub fn load_saved(dir: &Path) -> Option<Lang> {
    let raw = std::fs::read_to_string(dir.join(FILE)).ok()?;
    Lang::from_code(raw.trim_start_matches('\u{feff}').trim())
}

pub fn save(dir: &Path, lang: Lang) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    std::fs::write(dir.join(FILE), format!("{}\n", lang.code()))
}

/// 저장한 선택과 컴퓨터의 표시 언어로 정한 언어.
pub fn detect() -> Lang {
    let saved = settings_dir().and_then(|d| load_saved(&d));
    resolve(saved, sys_locale::get_locale().as_deref())
}

/// 저장한 선택을 보지 않고 컴퓨터의 표시 언어로만 정한 언어.
pub fn system() -> Lang {
    resolve(None, sys_locale::get_locale().as_deref())
}

/// `--lang <코드>`나 `--lang=<코드>`를 빼내고 나머지 인자를 돌려준다. 코드가 없거나 모르는 값이면 None.
pub fn take_lang(mut args: Vec<String>) -> Option<(Option<Lang>, Vec<String>)> {
    let mut lang = None;
    let is_lang = |a: &String| a == "--lang" || a.starts_with("--lang=");
    while let Some(at) = args.iter().position(is_lang) {
        let option = args.remove(at);
        let code = match option.strip_prefix("--lang=") {
            Some(code) => code.to_owned(),
            None if at < args.len() => args.remove(at),
            None => return None,
        };
        lang = Some(Lang::from_code(&code)?);
    }
    Some((lang, args))
}

/// `--lang`에 코드가 없거나 모르는 값일 때의 안내.
pub fn lang_error() -> String {
    let codes = Lang::ALL.map(Lang::code).join(", ");
    fill("error.lang", &[("codes", &codes)])
}

/// `Lang::ALL`에서의 위치. 처음 값 0은 한국어다.
static CURRENT: AtomicU8 = AtomicU8::new(0);

pub fn current() -> Lang {
    let at = usize::from(CURRENT.load(Ordering::Relaxed));
    Lang::ALL.get(at).copied().unwrap_or(Lang::Ko)
}

pub fn set_current(lang: Lang) {
    CURRENT.store(lang as u8, Ordering::Relaxed);
}

/// `Lang::ALL` 순서의 번역 표. 파일이 깨졌는지는 테스트가 확인한다.
static TABLES: LazyLock<[HashMap<String, String>; 7]> = LazyLock::new(|| {
    [
        include_str!("../../../locales/ko.json"),
        include_str!("../../../locales/en.json"),
        include_str!("../../../locales/ja.json"),
        include_str!("../../../locales/zh-CN.json"),
        include_str!("../../../locales/es.json"),
        include_str!("../../../locales/fr.json"),
        include_str!("../../../locales/de.json"),
    ]
    .map(|json| serde_json::from_str(json).unwrap_or_default())
});

/// 없는 키는 영어, 그것도 없으면 빈 문자열.
pub fn text_in(lang: Lang, key: &str) -> &'static str {
    let tables: &'static [HashMap<String, String>; 7] = &TABLES;
    tables[lang as usize]
        .get(key)
        .or_else(|| tables[Lang::En as usize].get(key))
        .map_or("", String::as_str)
}

/// 현재 언어의 문구.
pub fn text(key: &str) -> &'static str {
    text_in(current(), key)
}

/// 현재 언어의 문구에서 `{name}` 자리를 값으로 바꾼다.
pub fn fill(key: &str, args: &[(&str, &dyn Display)]) -> String {
    fill_template(text(key), args)
}

/// 앞에서부터 한 번만 훑어서, 값에 든 `{…}`는 다시 바꾸지 않는다. 모르는 자리는 그대로 둔다.
fn fill_template(template: &str, args: &[(&str, &dyn Display)]) -> String {
    let mut out = String::new();
    let mut rest = template;
    while let Some((head, tail)) = rest.split_once('{') {
        out.push_str(head);
        let found = tail.split_once('}').and_then(|(name, after)| {
            let (_, value) = args.iter().find(|(n, _)| *n == name)?;
            Some((value, after))
        });
        if let Some((value, after)) = found {
            out.push_str(&value.to_string());
            rest = after;
        } else {
            out.push('{');
            rest = tail;
        }
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::path::{Path, PathBuf};

    use super::*;

    const LOCALES: [(Lang, &str); 7] = [
        (Lang::Ko, include_str!("../../../locales/ko.json")),
        (Lang::En, include_str!("../../../locales/en.json")),
        (Lang::Ja, include_str!("../../../locales/ja.json")),
        (Lang::ZhCn, include_str!("../../../locales/zh-CN.json")),
        (Lang::Es, include_str!("../../../locales/es.json")),
        (Lang::Fr, include_str!("../../../locales/fr.json")),
        (Lang::De, include_str!("../../../locales/de.json")),
    ];

    #[test]
    fn codes_and_names_are_listed_in_order() {
        let got: Vec<_> = Lang::ALL.map(|l| (l.code(), l.name())).into();
        assert_eq!(
            got,
            [
                ("ko", "한국어"),
                ("en", "English"),
                ("ja", "日本語"),
                ("zh-CN", "简体中文"),
                ("es", "Español"),
                ("fr", "Français"),
                ("de", "Deutsch"),
            ]
        );
        for lang in Lang::ALL {
            assert_eq!(Lang::from_code(lang.code()), Some(lang));
        }
        for code in ["KO", "zh", "zh-cn", "ja-JP", ""] {
            assert_eq!(Lang::from_code(code), None, "{code}");
        }
    }

    #[test]
    fn tags_map_to_supported_languages() {
        for (tag, want) in [
            ("ko-KR", Some(Lang::Ko)),
            ("ko_KR.UTF-8", Some(Lang::Ko)),
            ("JA-jp", Some(Lang::Ja)),
            ("zh-TW", Some(Lang::ZhCn)),
            ("zh-Hans-CN", Some(Lang::ZhCn)),
            ("es-MX", Some(Lang::Es)),
            ("de_DE@euro", Some(Lang::De)),
            ("fr", Some(Lang::Fr)),
            ("en-US", Some(Lang::En)),
            ("pt-BR", None),
            ("C", None),
            ("", None),
        ] {
            assert_eq!(Lang::from_tag(tag), want, "{tag}");
        }
    }

    #[test]
    fn saved_choice_beats_system_and_english_is_the_fallback() {
        assert_eq!(resolve(Some(Lang::Fr), Some("ko-KR")), Lang::Fr);
        assert_eq!(resolve(None, Some("de-AT")), Lang::De);
        assert_eq!(resolve(None, Some("pt-BR")), Lang::En);
        assert_eq!(resolve(None, None), Lang::En);
    }

    #[test]
    fn saved_language_round_trips_and_ignores_broken_files() {
        let dir = tempfile::tempdir().unwrap();
        let cfg = dir.path().join("Agentree");
        assert_eq!(load_saved(&cfg), None);
        for lang in Lang::ALL {
            save(&cfg, lang).unwrap();
            assert_eq!(load_saved(&cfg), Some(lang));
        }
        for (raw, want) in [("\u{feff}ja\r\n", Some(Lang::Ja)), ("", None), ("xx", None)] {
            std::fs::write(cfg.join("language"), raw).unwrap();
            assert_eq!(load_saved(&cfg), want, "{raw:?}");
        }
        std::fs::write(cfg.join("language"), [0xff, 0xfe, 0x00]).unwrap();
        assert_eq!(load_saved(&cfg), None);
    }

    #[test]
    fn save_reports_a_folder_it_cannot_write() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("file");
        std::fs::write(&file, "").unwrap();
        assert!(save(&file, Lang::En).is_err());
    }

    #[test]
    fn text_is_looked_up_by_language() {
        assert_eq!(text_in(Lang::En, "status.waiting"), "Waiting for input");
        assert_eq!(text_in(Lang::Ko, "status.waiting"), "입력 대기");
        let missing = "no.such";
        assert_eq!(text_in(Lang::Ja, missing), "");
        // 처음 언어는 한국어
        assert_eq!(current(), Lang::Ko);
        assert_eq!(text("status.done"), "완료");
        assert_eq!(
            fill("cost.partial", &[("usd", &"15.38")]),
            "API 기준 $15.38 이상"
        );
        assert_eq!(text_in(Lang::En, "cost.partial"), "API rate: ${usd}+");
    }

    /// `TABLES`의 파일 순서가 `Lang`과 어긋나면 잡는다.
    #[test]
    fn each_language_reads_its_own_table() {
        let got = Lang::ALL.map(|l| text_in(l, "lang.title"));
        assert_eq!(
            got,
            [
                "언어", "Language", "言語", "语言", "Idioma", "Langue", "Sprache"
            ]
        );
    }

    #[test]
    fn fill_does_not_expand_argument_values() {
        let args: [(&str, &dyn Display); 2] = [("a", &"{b}"), ("b", &7)];
        assert_eq!(
            fill_template("{a} {b} {c} {x{b} {", &args),
            "{b} 7 {c} {x7 {"
        );
    }

    /// `{name}` 자리 표시의 이름들(정렬).
    fn placeholders(value: &str) -> Vec<&str> {
        let mut names: Vec<_> = value
            .split('{')
            .skip(1)
            .filter_map(|part| part.split_once('}').map(|(name, _)| name))
            .collect();
        names.sort_unstable();
        names
    }

    #[test]
    fn every_language_has_the_same_keys_and_placeholders() {
        let tables = LOCALES.map(|(lang, json)| {
            let table: BTreeMap<String, String> =
                serde_json::from_str(json).unwrap_or_else(|e| panic!("{}: {e}", lang.code()));
            (lang, table)
        });
        let shape = |table: &BTreeMap<String, String>| -> Vec<(String, Vec<String>)> {
            table
                .iter()
                .map(|(key, value)| {
                    let names = placeholders(value).into_iter().map(str::to_owned);
                    (key.clone(), names.collect())
                })
                .collect()
        };
        let ko = shape(&tables[0].1);
        assert!(!ko.is_empty());
        for (lang, table) in &tables {
            assert_eq!(shape(table), ko, "{}", lang.code());
            for (key, value) in table {
                assert!(!value.trim().is_empty(), "{}: {key}", lang.code());
            }
        }
    }

    /// 소스에서 `text("…")`, `text_in(…, "…")`, `fill("…"`에 쓴 키를 찾는다.
    fn used_keys(source: &str) -> Vec<&str> {
        let mut keys = Vec::new();
        for (call, skip_first) in [("text(", false), ("text_in(", true), ("fill(", false)] {
            for (at, _) in source.match_indices(call) {
                // set_text( 같은 다른 이름과 .text( 같은 메서드는 뺀다
                let before = source[..at].chars().next_back();
                let line = source[..at].rsplit('\n').next().unwrap_or_default();
                if before.is_some_and(|c| c.is_alphanumeric() || matches!(c, '_' | '.' | '"'))
                    || line.trim_start().starts_with("//")
                {
                    continue;
                }
                let mut rest = &source[at + call.len()..];
                if skip_first {
                    let Some((_, after)) = rest.split_once(',') else {
                        continue;
                    };
                    rest = after;
                }
                if let Some(quoted) = rest.trim_start().strip_prefix('"')
                    && let Some((key, _)) = quoted.split_once('"')
                {
                    keys.push(key);
                }
            }
        }
        keys
    }

    fn rust_files(dir: &Path, found: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                rust_files(&path, found);
            } else if path.extension().is_some_and(|e| e == "rs") {
                found.push(path);
            }
        }
    }

    #[test]
    fn key_scanner_finds_each_call() {
        let source = "text(\"a.b\") i18n::text_in(lang, \"c.d\") fill(\n    \"e.f\",\n\
                      set_text(\"no\") .text(\"no\") text(key)\n// text(\"no\")";
        assert_eq!(used_keys(source), ["a.b", "c.d", "e.f"]);
    }

    #[test]
    fn every_key_used_in_rust_exists() {
        let ko: BTreeMap<String, String> = serde_json::from_str(LOCALES[0].1).unwrap();
        let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let mut files = Vec::new();
        for entry in std::fs::read_dir(crates).unwrap() {
            let src = entry.unwrap().path().join("src");
            if src.is_dir() {
                rust_files(&src, &mut files);
            }
        }
        let mut seen = 0;
        for file in files {
            let source = std::fs::read_to_string(&file).unwrap();
            for key in used_keys(&source) {
                assert!(ko.contains_key(key), "{}: {key}", file.display());
                seen += 1;
            }
        }
        assert!(seen > 0);
    }

    #[test]
    fn lang_is_taken_out_with_its_value() {
        let take = |args: &[&str]| take_lang(args.iter().map(|a| (*a).to_owned()).collect());
        let rest = |args: &[&str]| args.iter().map(|a| (*a).to_owned()).collect::<Vec<_>>();
        // en을 폴더로 읽지 않는다
        assert_eq!(
            take(&["--lang", "en", "C:\\work"]),
            Some((Some(Lang::En), rest(&["C:\\work"])))
        );
        assert_eq!(
            take(&["--all", "work", "--lang", "zh-CN"]),
            Some((Some(Lang::ZhCn), rest(&["--all", "work"])))
        );
        assert_eq!(
            take(&["--lang=ja", "work"]),
            Some((Some(Lang::Ja), rest(&["work"])))
        );
        assert_eq!(take(&["en"]), Some((None, rest(&["en"]))));
        for wrong in [
            &["--lang"][..],
            &["--lang", "xx"],
            &["--lang", "--dump", "en"],
            &["--lang="],
            &["--lang=xx", "en"],
        ] {
            assert_eq!(take(wrong), None, "{wrong:?}");
        }
    }
}
