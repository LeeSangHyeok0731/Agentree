#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod bridge;

use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Mutex;
use std::time::Duration;

use bridge::Update;
use tauri::{Emitter, Manager, State};

#[tauri::command]
fn get_state(state: State<'_, Mutex<Update>>) -> Update {
    state.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

fn pick_dir() -> Result<PathBuf, String> {
    if let Some(p) = std::env::args().skip(1).find(|a| !a.starts_with("--")) {
        return Ok(PathBuf::from(p));
    }
    if let Some(p) = std::env::var_os("AGENTREE_DIR") {
        return Ok(PathBuf::from(p));
    }
    std::env::current_dir().map_err(|e| format!("현재 폴더를 알 수 없습니다: {e}"))
}

fn main() -> ExitCode {
    let path = match pick_dir() {
        Ok(p) => p,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::from(1);
        }
    };
    let (watcher, snapshot, rx) = match agentree_core::start(&path) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::from(1);
        }
    };
    let project = path.display().to_string();
    let initial = Update {
        snapshot: snapshot.clone(),
        project: project.clone(),
        added: Vec::new(),
    };

    let result = tauri::Builder::default()
        .manage(Mutex::new(initial))
        // Watcher는 앱이 끝날 때까지 살려 둔다
        .manage(watcher)
        .invoke_handler(tauri::generate_handler![get_state])
        .setup(move |app| {
            let handle = app.handle().clone();
            std::thread::spawn(move || {
                let mut snapshot = snapshot;
                while let Some(added) =
                    bridge::drain_batch(&mut snapshot, &rx, Duration::from_millis(50))
                {
                    let update = Update {
                        snapshot: snapshot.clone(),
                        project: project.clone(),
                        added,
                    };
                    let state = handle.state::<Mutex<Update>>();
                    *state.lock().unwrap_or_else(|e| e.into_inner()) = update.clone();
                    let _ = handle.emit("tree", update);
                }
            });
            Ok(())
        })
        .run(tauri::generate_context!());
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::from(1)
        }
    }
}
