#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod bridge;
mod options;
mod settings;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use agentree_core::conversation::{self, Change, Entry, Reader};
use agentree_core::i18n::{self, Lang};
use agentree_core::{Snapshot, Watcher, browser, github};
use bridge::Message;
use options::Options;
use tauri::{AppHandle, Emitter, Manager, State};

/// 켜져 있는 모든 폴더를 볼 때 화면에 보내는 프로젝트 이름 (UI의 `ALL_PROJECTS`와 같다).
const ALL_PROJECTS: &str = "*";

/// 지금 감시 중인 폴더. 폴더를 바꾸면 gen이 올라가고, 이전 감시 스레드는 스스로 멈춘다.
struct Current {
    generation: u64,
    /// 화면에 마지막으로 보낸 메시지의 순번
    seq: u64,
    project: String,
    snapshot: Snapshot,
    /// 켠 뒤 처음 보여줄 폴더의 기록을 아직 읽는 중인지
    loading: bool,
    _watcher: Option<Watcher>,
}

impl Default for Current {
    fn default() -> Self {
        Current {
            generation: 0,
            seq: 0,
            project: String::new(),
            snapshot: Snapshot::default(),
            loading: true,
            _watcher: None,
        }
    }
}

impl Current {
    fn full(&self) -> Message {
        Message::Full {
            seq: self.seq,
            project: self.project.clone(),
            snapshot: self.snapshot.clone(),
            loading: self.loading,
        }
    }

    /// 새로 연 폴더로 바꾸고, 화면에 보낼 메시지를 돌려준다.
    /// 이전 Watcher는 여기서 drop되어 감시를 멈춘다.
    fn opened(&mut self, project: String, snapshot: Snapshot, watcher: Option<Watcher>) -> Message {
        self.generation += 1;
        self.seq += 1;
        self.project = project;
        self.snapshot = snapshot;
        self.loading = false;
        self._watcher = watcher;
        self.full()
    }

    /// 처음 열기가 끝났다. 열린 폴더가 없으면, 화면이 폴더를 고르게 할 메시지를 돌려준다.
    fn stop_loading(&mut self) -> Option<Message> {
        if !self.loading {
            return None;
        }
        self.loading = false;
        self.seq += 1;
        Some(self.full())
    }
}

type Shared = Mutex<Current>;

/// 폴더를 열어 달라는 요청의 번호. 읽는 동안 새 요청이 오면 먼저 온 요청은 버린다.
#[derive(Default)]
struct OpenRequests(AtomicU64);

/// 화면에 열려 있는 대화.
struct Opened {
    project: String,
    id: String,
    reader: Reader,
}

type Conversation = Mutex<Option<Opened>>;

fn lock<T>(state: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    state
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

#[tauri::command]
fn get_state(state: State<'_, Shared>) -> Message {
    lock(&state).full()
}

/// 화면에서 고른 폴더로 감시 대상을 바꾼다. 실패하면 이유를 문자열로 돌려준다.
/// 기록이 많으면 읽는 데 걸리므로 메인 스레드 밖에서 돈다.
#[tauri::command(async)]
fn open_project(app: AppHandle, path: String) -> Result<(), String> {
    open(&app, Some(Path::new(&path)))
}

/// 켜져 있는 모든 폴더 보기를 켜고 끈다. 끌 때 돌아갈 폴더가 없으면 false.
/// 여러 폴더의 기록을 읽느라 걸릴 수 있어 메인 스레드 밖에서 돈다.
#[tauri::command(async)]
fn show_all(app: AppHandle, on: bool) -> Result<bool, String> {
    if on {
        return open(&app, None).map(|()| true);
    }
    let last = app
        .path()
        .app_config_dir()
        .ok()
        .and_then(|d| settings::load_last(&d));
    match last {
        Some(path) => open(&app, Some(&path)).map(|()| true),
        None => Ok(false),
    }
}

/// 앱을 켤 때 준 인자 중 화면이 알아야 하는 것.
#[derive(Clone, serde::Serialize)]
struct StartOptions {
    all: bool,
    notify: bool,
    /// 인자를 잘못 준 이유. 콘솔이 없으므로 화면에 보여준다
    error: Option<String>,
}

#[tauri::command]
fn start_options(options: State<'_, StartOptions>) -> StartOptions {
    options.inner().clone()
}

/// `AGENTREE_NO_UPDATE`로 업데이트 확인을 껐는지.
#[tauri::command]
fn update_disabled() -> bool {
    std::env::var_os(agentree_core::NO_UPDATE_ENV).is_some()
}

/// 지금 화면에 쓰는 언어 코드.
#[tauri::command]
fn get_language() -> String {
    i18n::current().code().to_owned()
}

/// 화면 언어를 바꾸고 저장한다. 오류는 바뀐 언어로 돌려준다.
#[tauri::command]
fn set_language(code: String) -> Result<(), String> {
    change_language(&code, i18n::settings_dir().as_deref())
}

/// 모르는 코드면 아무것도 바꾸지 않는다. 저장하지 못해도 이번 실행에서는 바뀐 언어를 쓴다.
fn change_language(code: &str, dir: Option<&Path>) -> Result<(), String> {
    let Some(lang) = Lang::from_code(code) else {
        return Err(i18n::fill("error.unknown_language", &[("code", &code)]));
    };
    i18n::set_current(lang);
    let saved = match dir {
        Some(dir) => i18n::save(dir, lang),
        None => Err(std::io::ErrorKind::NotFound.into()),
    };
    saved.map_err(|e| i18n::fill("error.save_language", &[("reason", &e)]))
}

/// PR을 브라우저로 연다. 화면이 보낸 주소를 그대로 믿지 않고, 지금 트리에 있는 것만 연다.
#[tauri::command(async)]
fn open_pr(state: State<'_, Shared>, url: String) -> Result<(), String> {
    let known = lock(&state)
        .snapshot
        .sessions
        .iter()
        .any(|s| s.prs.contains(&url));
    if !known {
        return Err(i18n::text("error.unknown_url").to_owned());
    }
    browser::open(&url).map_err(|e| e.to_string())
}

/// PR 주소 → 제목. 지금 트리에 있는 PR만 GitHub에 묻는다. 읽지 못한 것은 빠진다.
#[tauri::command(async)]
fn pr_titles(state: State<'_, Shared>, urls: Vec<String>) -> HashMap<String, String> {
    let known: Vec<String> = {
        let cur = lock(&state);
        let has = |u: &String| cur.snapshot.sessions.iter().any(|s| s.prs.contains(u));
        urls.into_iter().filter(has).collect()
    };
    github::pr_titles(&known)
}

fn read_error(e: std::io::Error) -> String {
    i18n::fill("error.log_read", &[("reason", &e)])
}

/// 노드의 대화 내용. 파일을 통째로 읽으므로 메인 스레드 밖에서 돈다.
#[tauri::command(async)]
fn get_conversation(
    state: State<'_, Conversation>,
    project: String,
    id: String,
) -> Result<Vec<Entry>, String> {
    let path = conversation::find(Path::new(&project), &id)
        .ok_or_else(|| i18n::text("error.log_missing").to_owned())?;
    let reader = Reader::open(&path).map_err(read_error)?;
    let entries = reader.entries();
    *lock(&state) = Some(Opened {
        project,
        id,
        reader,
    });
    Ok(entries)
}

/// 열어 둔 대화에 새로 붙은 내용. 그 사이 다른 대화를 읽었으면 다시 연다.
#[tauri::command(async)]
fn poll_conversation(
    state: State<'_, Conversation>,
    project: String,
    id: String,
) -> Result<Change, String> {
    if let Some(o) = lock(&state).as_mut()
        && o.project == project
        && o.id == id
    {
        return o.reader.poll().map_err(read_error);
    }
    get_conversation(state, project, id).map(Change::Reset)
}

/// 대화를 닫았다. 읽은 내용을 메모리에서 비운다.
#[tauri::command]
fn close_conversation(state: State<'_, Conversation>) {
    *lock(&state) = None;
}

/// 폴더 하나를, None이면 켜져 있는 모든 폴더를 감시한다.
fn open(app: &AppHandle, path: Option<&Path>) -> Result<(), String> {
    let requests = app.state::<OpenRequests>();
    let request = requests.0.fetch_add(1, Ordering::SeqCst) + 1;
    let (watcher, snapshot, rx) = match path {
        Some(p) => agentree_core::start(p),
        None => agentree_core::start_all(),
    }
    .map_err(|e| e.to_string())?;
    let project = path.map_or_else(|| ALL_PROJECTS.to_owned(), |p| p.display().to_string());
    let generation = {
        let state = app.state::<Shared>();
        let mut cur = lock(&state);
        if requests.0.load(Ordering::SeqCst) != request {
            return Ok(());
        }
        let msg = cur.opened(project.clone(), snapshot, Some(watcher));
        let _ = app.emit("tree", msg);
        cur.generation
    };
    if let Ok(dir) = app.path().app_config_dir() {
        let _ = settings::save_all(&dir, path.is_none());
        if let Some(p) = path {
            let _ = settings::save_last(&dir, p);
        }
    }

    let handle = app.clone();
    // 트리 전체 대신 바뀐 이벤트만 보낸다. 화면은 같은 이벤트를 자기 사본에 반영한다.
    std::thread::spawn(move || {
        while let Some(events) = bridge::drain_batch(&rx, Duration::from_millis(50)) {
            let state = handle.state::<Shared>();
            let mut cur = lock(&state);
            // 그 사이 다른 폴더를 열었으면 이 스레드의 결과는 버린다
            if cur.generation != generation {
                break;
            }
            let added = bridge::apply_batch(&mut cur.snapshot, &events);
            cur.seq += 1;
            let msg = Message::Patch {
                seq: cur.seq,
                project: project.clone(),
                events,
                added,
            };
            let _ = handle.emit("tree", msg);
        }
    });
    Ok(())
}

/// 앱을 켰을 때 보여줄 폴더를 연다.
fn open_initial(app: &AppHandle, options: Options, env: Option<PathBuf>) {
    let dir = app.path().app_config_dir().ok();
    if options.projects
        && let (Some(dir), Some(folder)) = (&dir, &options.folder)
    {
        // 모든 폴더 보기를 끄면 이 폴더로 돌아간다
        let _ = settings::save_last(dir, folder);
    }
    // 폴더를 직접 지정하지 않았으면, 모든 폴더를 보던 중에 끝났을 때 그대로 이어 간다
    let resumed =
        options.folder.is_none() && env.is_none() && dir.as_deref().is_some_and(settings::load_all);
    if (options.projects || resumed) && open(app, None).is_ok() {
        return;
    }
    let last = dir.and_then(|d| settings::load_last(&d));
    // 시작 폴더를 열지 못하면(폴더가 사라짐 등) 빈 상태로 두고 화면에서 고르게 한다
    if let Some(path) = settings::pick_initial(options.folder, env, last) {
        let _ = open(app, Some(&path));
    }
}

#[expect(clippy::expect_used, reason = "창을 띄우지 못하면 더 할 일이 없다")]
fn main() {
    let parsed = options::parse(std::env::args().skip(1).collect());
    let wrong = parsed.is_none();
    let options = parsed.unwrap_or_default();
    // 창을 띄우기 전에 정해야 화면이 처음부터 그 언어로 묻고 받는다
    i18n::set_current(options.lang.unwrap_or_else(i18n::detect));
    let start = StartOptions {
        all: options.all,
        notify: options.notify,
        error: wrong.then(i18n::lang_error),
    };
    let env = std::env::var_os("AGENTREE_DIR").map(PathBuf::from);

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .manage::<Shared>(Mutex::default())
        .manage::<Conversation>(Mutex::new(None))
        .manage(OpenRequests::default())
        .manage(start)
        .invoke_handler(tauri::generate_handler![
            get_state,
            start_options,
            open_project,
            show_all,
            update_disabled,
            open_pr,
            pr_titles,
            get_conversation,
            poll_conversation,
            close_conversation,
            get_language,
            set_language
        ])
        .setup(move |app| {
            // 기록이 많으면 읽는 데 걸린다. 메인 스레드에서 읽으면 그동안 창이 빈 채로 멈춘다
            let app = app.handle().clone();
            std::thread::spawn(move || {
                open_initial(&app, options, env);
                let state = app.state::<Shared>();
                let mut cur = lock(&state);
                if let Some(msg) = cur.stop_loading() {
                    let _ = app.emit("tree", msg);
                }
            });
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("Tauri 앱을 시작하지 못했습니다");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn is_loading(msg: &Message) -> bool {
        serde_json::to_value(msg).unwrap()["loading"] == true
    }

    #[test]
    fn the_first_state_says_the_logs_are_still_being_read() {
        let msg = Current::default().full();
        assert!(is_loading(&msg));
    }

    #[test]
    fn opening_a_folder_ends_the_first_loading() {
        let mut cur = Current::default();
        let msg = cur.opened("p".into(), Snapshot::default(), None);
        assert!(!is_loading(&msg));
        assert_eq!((cur.generation, cur.seq), (1, 1));
        // 화면은 이미 알고 있으므로 다시 알리지 않는다
        assert!(cur.stop_loading().is_none());
        assert_eq!(cur.seq, 1);
    }

    #[test]
    fn the_screen_is_told_when_there_was_no_folder_to_open() {
        let mut cur = Current::default();
        let msg = cur.stop_loading().unwrap();
        assert!(!is_loading(&msg));
        // 순번이 오르지 않으면 화면이 옛 메시지로 보고 버린다
        assert_eq!(cur.seq, 1);
        assert!(cur.stop_loading().is_none());
    }

    #[test]
    fn windows_only_adds_a_background_color_to_the_window() {
        let window = |conf: &str| {
            let conf: serde_json::Value = serde_json::from_str(conf).unwrap();
            conf["app"]["windows"][0].clone()
        };
        // Tauri는 플랫폼 설정의 배열을 합치지 않고 통째로 바꾸므로 창 설정이 두 파일에 있다
        let mut expected = window(include_str!("../tauri.conf.json"));
        // 화면을 그리기 전까지 보이는 색. macOS에서는 제목 표시줄이 하얘져서 지정하지 않는다
        assert!(expected.get("backgroundColor").is_none());
        expected["backgroundColor"] = "#1b1d21".into();
        assert_eq!(window(include_str!("../tauri.windows.conf.json")), expected);
    }

    // 현재 언어는 프로세스 전체가 함께 쓰므로, 테스트는 한국어만 고른다

    #[test]
    fn unknown_language_code_changes_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let cfg = dir.path().join("Agentree");
        let error = change_language("xx", Some(&cfg)).unwrap_err();
        assert_eq!(error, "지원하지 않는 언어입니다: xx");
        assert_eq!(i18n::current(), Lang::Ko);
        assert!(!cfg.exists());
    }

    #[test]
    fn chosen_language_is_saved() {
        let dir = tempfile::tempdir().unwrap();
        let cfg = dir.path().join("Agentree");
        assert_eq!(change_language("ko", Some(&cfg)), Ok(()));
        assert_eq!(get_language(), "ko");
        let saved = std::fs::read_to_string(cfg.join("language")).unwrap();
        assert_eq!(saved.trim(), "ko");
    }

    #[test]
    fn a_language_that_cannot_be_saved_is_reported() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("file");
        std::fs::write(&file, "").unwrap();
        // 폴더를 만들 수 없는 자리, 그리고 설정 폴더를 모르는 컴퓨터
        for dir in [Some(file.as_path()), None] {
            let error = change_language("ko", dir).unwrap_err();
            assert!(error.starts_with("언어를 저장하지 못했습니다: "), "{error}");
            assert_eq!(i18n::current(), Lang::Ko);
        }
    }
}
