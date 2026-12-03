//! Prism Reference Manager desktop shell.
//!
//! The window calls one command, `call(method, args)`, which dispatches to validated core
//! operations. The optional local API (loopback only, token scopes) uses the same dispatcher.

mod updates;
mod demo;
mod pdfimport;
mod api;
mod capture;
mod clipboard;
mod dispatch;
mod links;
mod quickcopy;
mod ocr;
mod settings;

use prm_core::library::Library;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tauri::{Emitter, Manager};

pub struct AppState {
    pub lib: Option<Library>,
    pub settings: settings::Settings,
    pub policy: settings::Policy,
    pub config_dir: PathBuf,
    pub device: String,
    pub host: String,
    pub pending_pairs: Vec<api::PairRequest>,
    pub api_log: Vec<serde_json::Value>,
    /// The port the local API is listening on, or why it could not open its port.
    pub api_listening: Option<u16>,
    pub api_error: String,
    pub jobs: Vec<serde_json::Value>,
    /// A prism-rm:// link the program was started with, handed to the window once it is ready.
    pub pending_link: Option<String>,
}

/// The first prism-rm:// link among command-line arguments.
pub fn link_arg(args: &[String]) -> Option<String> {
    args.iter().find(|a| a.to_lowercase().starts_with(links::SCHEME)).cloned()
}

pub type Shared = Arc<Mutex<AppState>>;

#[derive(serde::Serialize)]
pub struct CallError {
    pub message: String,
    pub detail: String,
}

/// The single command the interface uses.
#[tauri::command]
async fn call(app: tauri::AppHandle, state: tauri::State<'_, Shared>, method: String, args: serde_json::Value) -> Result<serde_json::Value, CallError> {
    let shared = state.inner().clone();
    let r = tauri::async_runtime::spawn_blocking(move || dispatch::dispatch(&app, &shared, &method, args, None)).await;
    match r {
        Ok(v) => v,
        Err(e) => Err(CallError { message: "The operation stopped unexpectedly.".into(), detail: e.to_string() }),
    }
}

/// Binary file contents for the reader (PDF bytes) without JSON encoding.
#[tauri::command]
async fn read_attachment(state: tauri::State<'_, Shared>, id: String) -> Result<tauri::ipc::Response, CallError> {
    let shared = state.inner().clone();
    let r = tauri::async_runtime::spawn_blocking(move || -> Result<Vec<u8>, CallError> {
        let st = shared.lock().unwrap_or_else(|e| e.into_inner());
        let lib = st.lib.as_ref().ok_or(CallError { message: "No library is open.".into(), detail: String::new() })?;
        let a = lib.store.must::<prm_core::model::Attachment>(&id).map_err(dispatch::err)?;
        let p = lib.attachment_path(&a);
        std::fs::read(&p).map_err(|e| CallError { message: "The file could not be opened. It may have moved; use Relink to find it.".into(), detail: format!("{}: {e}", p.display()) })
    })
    .await
    .map_err(|e| CallError { message: "The file could not be read.".into(), detail: e.to_string() })??;
    Ok(tauri::ipc::Response::new(r))
}

/// Binary contents of a file the person picked in a dialog (for a replacement version).
#[tauri::command]
async fn read_picked(path: String) -> Result<tauri::ipc::Response, CallError> {
    let p = PathBuf::from(&path);
    if !dispatch::picked_paths().lock().unwrap_or_else(|e| e.into_inner()).contains(&p) {
        return Err(CallError { message: "Only files chosen in a dialog can be read.".into(), detail: String::new() });
    }
    let bytes = std::fs::read(&p).map_err(|e| CallError { message: "The file could not be read.".into(), detail: e.to_string() })?;
    Ok(tauri::ipc::Response::new(bytes))
}

fn hostname() -> String {
    std::env::var("COMPUTERNAME").unwrap_or_else(|_| "this computer".into())
}

fn device_id(dir: &std::path::Path) -> String {
    let p = dir.join("device-id");
    if let Ok(s) = std::fs::read_to_string(&p) {
        if !s.trim().is_empty() {
            return s.trim().to_string();
        }
    }
    let id = prm_core::util::new_id();
    let _ = std::fs::create_dir_all(dir);
    let _ = std::fs::write(&p, &id);
    id
}

/// Demo mode only: open a stage. Closes the open library, puts the stage in the workspace, and starts the stage's settings;
/// the page then opens the stage's library (ui/js/demo.js).
#[tauri::command]
async fn demo_load(state: tauri::State<'_, Shared>, name: String) -> Result<serde_json::Value, CallError> {
    let d = demo::get().ok_or(CallError { message: "Not in demo mode.".into(), detail: String::new() })?;
    let shared = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut st = shared.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(lib) = st.lib.take() {
            lib.close();
        }
        let loaded = demo::load(d, &name).map_err(|e| CallError { message: e, detail: String::new() })?;
        let s: settings::Settings = serde_json::from_value(loaded.settings.clone()).unwrap_or_default();
        let _ = settings::save(&st.config_dir, &s);
        st.settings = s;
        st.jobs.clear();
        st.api_log.clear();
        Ok(serde_json::json!({"library": loaded.library, "view": loaded.view, "params": loaded.params}))
    })
    .await
    .map_err(|e| CallError { message: "The demo stage could not be opened.".into(), detail: e.to_string() })?
}

/// Demo mode only: what the program last copied (its own clipboard).
#[tauri::command]
fn demo_copied() -> String {
    if demo::active() { demo::copied() } else { String::new() }
}

pub fn run() {
    let demo_settings = demo::get().cloned();
    if let Some(d) = &demo_settings {
        if let Err(e) = demo::prepare(d) {
            eprintln!("Demo mode could not make its workspace: {e}");
        }
    }
    let mut builder = tauri::Builder::default();
    // One window: a second start (for example from a prism-rm:// link) hands its link to the
    // running program and brings it to the front. Never in demo mode, so a take never reaches a
    // window the person has open.
    if demo_settings.is_none() {
      builder = builder.plugin(tauri_plugin_single_instance::init(|app, argv, _cwd| {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.unminimize();
                let _ = w.set_focus();
            }
            if let Some(l) = link_arg(&argv) {
                let _ = app.emit("open-link", l);
            }
        }));
    }
    builder
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, _shortcut, event| {
                    if event.state == tauri_plugin_global_shortcut::ShortcutState::Pressed {
                        quickcopy::show(app);
                    }
                })
                .build(),
        )
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .invoke_handler(tauri::generate_handler![call, read_attachment, read_picked, demo_load, demo_copied])
        .setup(move |app| {
            let demo_on = demo_settings.is_some();
            let default_cfg = app.path().app_config_dir().unwrap_or_else(|_| PathBuf::from("."));
            let config_dir = match &demo_settings { Some(d) => demo::settings_dir(d), None => settings::config_dir(default_cfg) };
            std::fs::create_dir_all(&config_dir).ok();
            let mut s = settings::load(&config_dir);
            // Demo mode reads no administrator's policy: every take looks the same on any computer.
            let policy = if demo_on { settings::Policy::default() } else { settings::load_policy() };
            settings::apply_policy(&mut s, &policy);
            let device = device_id(&config_dir);
            let state: Shared = Arc::new(Mutex::new(AppState {
                lib: None,
                settings: s,
                policy,
                config_dir,
                device,
                host: hostname(),
                pending_pairs: vec![],
                api_log: vec![],
                api_listening: None,
                api_error: String::new(),
                jobs: vec![],
                pending_link: link_arg(&std::env::args().collect::<Vec<_>>()),
            }));
            app.manage(state.clone());

            // Nothing runs on its own in demo mode: a take shows only what its script does (Check now still scans).
            if !demo_on {
            // Watched folders: new PDFs are staged for review about once a minute.
            let wh = app.handle().clone();
            let ws = state.clone();
            std::thread::spawn(move || loop {
                std::thread::sleep(std::time::Duration::from_secs(60));
                let _ = pdfimport::scan_watched(&wh, &ws);
            });

            // Scheduled quick health check (no duplicate scan, so the window is never held up).
            let hh = app.handle().clone();
            let hs = state.clone();
            std::thread::spawn(move || loop {
                std::thread::sleep(std::time::Duration::from_secs(300));
                let report = {
                    let Ok(mut st) = hs.lock() else { continue };
                    let days = st.settings.health_days;
                    let due = days > 0
                        && chrono::DateTime::parse_from_rfc3339(&st.settings.health_last)
                            .map(|t| chrono::Utc::now().signed_duration_since(t) > chrono::Duration::days(days as i64))
                            .unwrap_or(true);
                    if !due || st.lib.is_none() {
                        continue;
                    }
                    let r = st.lib.as_ref().and_then(|l| prm_core::health::run_with(l, false).ok());
                    st.settings.health_last = chrono::Utc::now().to_rfc3339();
                    let _ = settings::save(&st.config_dir, &st.settings);
                    r
                };
                if let Some(r) = report {
                    if !r.items.is_empty() {
                        let _ = hh.emit("health", serde_json::json!({"items": r.items.len(), "checked": r.checked}));
                    }
                }
            });

            // Automatic update checks (off unless the person turns them on and updates are set up).
            let uh = app.handle().clone();
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_secs(60));
                loop {
                    updates::maybe_auto_check(&uh);
                    std::thread::sleep(std::time::Duration::from_secs(3600));
                }
            });
            }

            // Background: library heartbeat, mirror catch-up, trash retention, scheduled backup.
            let st2 = state.clone();
            let handle = app.handle().clone();
            std::thread::spawn(move || {
              let mut last_bib_seq: i64 = -1;
              loop {
                std::thread::sleep(std::time::Duration::from_secs(10));
                let mut msg = None;
                if let Ok(mut st) = st2.lock() {
                    let s = st.settings.clone();
                    if let Some(lib) = st.lib.as_mut() {
                        let _ = lib.heartbeat();
                        let _ = lib.store.advance_mirror();
                        // Keep automatically refreshed BibTeX files current.
                        let seq = lib.last_event_seq();
                        if seq != last_bib_seq {
                            for b in &s.bib_exports {
                                let _ = lib.write_kept_file(&b.project_id, std::path::Path::new(&b.path), if b.format.is_empty() { if b.biblatex { "biblatex" } else { "bibtex" } } else { &b.format }, &b.exclude_fields);
                            }
                            last_bib_seq = seq;
                        }
                        let due = !demo_on && s.auto_backup
                            && (s.last_backup.is_empty()
                                || chrono::DateTime::parse_from_rfc3339(&s.last_backup).map(|t| chrono::Utc::now().signed_duration_since(t).num_hours() >= s.backup_interval_hours as i64).unwrap_or(true));
                        if due {
                            msg = Some(match dispatch::scheduled_backup(lib, &s) {
                                Ok(p) => serde_json::json!({"kind": "backup", "ok": true, "message": format!("Backup saved: {p}")}),
                                Err(e) => serde_json::json!({"kind": "backup", "ok": false, "message": format!("Scheduled backup failed: {e}")}),
                            });
                        }
                    }
                    if let Some(m) = &msg {
                        if m["ok"].as_bool() == Some(true) {
                            st.settings.last_backup = prm_core::util::now();
                            let _ = settings::save(&st.config_dir, &st.settings);
                        }
                        st.jobs.push(m.clone());
                    }
                }
                if let Some(m) = msg {
                    let _ = handle.emit("job", m);
                }
              }
            });

            if !demo_on {
                // Optional local API.
                api::start(app.handle().clone(), state.clone());
                // Optional system-wide quick-copy shortcut.
                quickcopy::start(app.handle(), &state);
            }

            let icon = app.default_window_icon().cloned();
            #[allow(unused_mut)]
            let mut builder = tauri::WebviewWindowBuilder::new(app, "main", tauri::WebviewUrl::App("index.html".into()))
                .title("Prism Reference Manager")
                .inner_size(1440.0, 920.0)
                .min_inner_size(760.0, 560.0)
                .disable_drag_drop_handler();
            if let Some(d) = &demo_settings {
                builder = builder.initialization_script(&demo::init_script(d)).data_directory(demo::window_data());
            }
            // Debug builds only: an automated test run opens on a second screen when there is one,
            // and never takes focus, so it does not interrupt work on the main screen.
            #[cfg(debug_assertions)]
            if std::env::var("PRM_TEST_SCRIPT").is_ok() {
                builder = builder.focused(false);
                let primary = app.primary_monitor().ok().flatten().map(|m| *m.position());
                if let Some(m) = app.available_monitors().unwrap_or_default().into_iter().find(|m| Some(*m.position()) != primary) {
                    let (pos, scale) = (m.position(), m.scale_factor());
                    builder = builder.position(pos.x as f64 / scale + 40.0, pos.y as f64 / scale + 40.0);
                }
            }
            let win = builder.build()?;
            if let Some(i) = icon {
                let _ = win.set_icon(i);
            }
            if let Some(d) = &demo_settings {
                let _ = demo::arrange(&win, d);
            }
            // Debug builds only: run an end-to-end test script inside the window.
            #[cfg(debug_assertions)]
            if let Ok(p) = std::env::var("PRM_TEST_SCRIPT") {
                let w = win.clone();
                std::thread::spawn(move || {
                    std::thread::sleep(std::time::Duration::from_secs(3));
                    if let Ok(js) = std::fs::read_to_string(&p) {
                        let _ = w.eval(&js);
                    }
                });
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            // The quick-copy window hides instead of closing, so it opens instantly next time.
            if window.label() == quickcopy::LABEL {
                if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                    api.prevent_close();
                    let _ = window.hide();
                }
                return;
            }
            if let tauri::WindowEvent::Destroyed = event {
                // Closing the main window ends the program, including a hidden quick-copy window.
                if let Some(q) = window.app_handle().get_webview_window(quickcopy::LABEL) {
                    let _ = q.destroy();
                }
                if let Some(state) = window.try_state::<Shared>() {
                    if let Ok(st) = state.lock() {
                        if let Some(lib) = st.lib.as_ref() {
                            lib.close();
                        }
                        let _ = settings::save(&st.config_dir, &st.settings);
                    }
                }
            }
        })
        .run(tauri::generate_context!())
        .expect("error while running Prism Reference Manager");
}
