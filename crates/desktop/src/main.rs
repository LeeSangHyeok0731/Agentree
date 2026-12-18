#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod bridge;
mod settings;

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

use agentree_core::conversation::{self, Entry};
use agentree_core::{Snapshot, Watcher};
use bridge::Update;
use tauri::{AppHandle, Emitter, Manager, State};

/// 지금 감시 중인 폴더. 폴더를 바꾸면 gen이 올라가고, 이전 감시 스레드는 스스로 멈춘다.
struct Current {
    generation: u64,
    update: Update,
    _watcher: Option<Watcher>,
}

type Shared = Mutex<Current>;

fn lock(state: &Shared) -> std::sync::MutexGuard<'_, Current> {
    state.lock().unwrap_or_else(|e| e.into_inner())
}

#[tauri::command]
fn get_state(state: State<'_, Shared>) -> Update {
    lock(&state).update.clone()
}

/// 화면에서 고른 폴더로 감시 대상을 바꾼다. 실패하면 이유를 문자열로 돌려준다.
#[tauri::command]
fn open_project(app: AppHandle, path: String) -> Result<(), String> {
    open(&app, Path::new(&path))
}

/// 노드의 대화 내용. 파일을 통째로 읽으므로 메인 스레드 밖에서 돈다.
#[tauri::command(async)]
fn get_conversation(project: String, id: String) -> Result<Vec<Entry>, String> {
    let path = conversation::find(Path::new(&project), &id)
        .ok_or_else(|| "기록 파일을 찾지 못했습니다.".to_owned())?;
    conversation::read(&path).map_err(|e| format!("기록을 읽지 못했습니다: {e}"))
}

fn open(app: &AppHandle, path: &Path) -> Result<(), String> {
    let (watcher, snapshot, rx) = agentree_core::start(path).map_err(|e| e.to_string())?;
    let project = path.display().to_string();
    let generation = {
        let state = app.state::<Shared>();
        let mut cur = lock(&state);
        cur.generation += 1;
        cur._watcher = Some(watcher); // 이전 Watcher는 여기서 drop되어 감시를 멈춘다
        cur.update = Update {
            snapshot: snapshot.clone(),
            project: project.clone(),
            added: Vec::new(),
        };
        let _ = app.emit("tree", cur.update.clone());
        cur.generation
    };
    if let Ok(dir) = app.path().app_config_dir() {
        let _ = settings::save_last(&dir, path);
    }

    let handle = app.clone();
    std::thread::spawn(move || {
        let mut snapshot = snapshot;
        while let Some(added) = bridge::drain_batch(&mut snapshot, &rx, Duration::from_millis(50)) {
            let state = handle.state::<Shared>();
            let mut cur = lock(&state);
            // 그 사이 다른 폴더를 열었으면 이 스레드의 결과는 버린다
            if cur.generation != generation {
                break;
            }
            cur.update = Update {
                snapshot: snapshot.clone(),
                project: project.clone(),
                added,
            };
            let _ = handle.emit("tree", cur.update.clone());
        }
    });
    Ok(())
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let env = std::env::var_os("AGENTREE_DIR").map(PathBuf::from);

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .manage::<Shared>(Mutex::new(Current {
            generation: 0,
            update: Update {
                snapshot: Snapshot::default(),
                project: String::new(),
                added: Vec::new(),
            },
            _watcher: None,
        }))
        .invoke_handler(tauri::generate_handler![
            get_state,
            open_project,
            get_conversation
        ])
        .setup(move |app| {
            let last = app
                .path()
                .app_config_dir()
                .ok()
                .and_then(|d| settings::load_last(&d));
            // 시작 폴더를 열지 못하면(폴더가 사라짐 등) 빈 상태로 두고 화면에서 고르게 한다
            if let Some(path) = settings::pick_initial(&args, env, last) {
                let _ = open(app.handle(), &path);
            }
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("Tauri 앱을 시작하지 못했습니다");
}
