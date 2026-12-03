//! Demo mode, for OpenStage Studio's tutorial videos. The shape follows PrismQDA's and Prism Transcribe's (their
//! `app/src-tauri/src/demo.rs` on the `studio-demo-hook` branches, the same owner, Apache-2.0).
//!
//! Off unless the window is started with `--demo-hook <endpoint> --demo-token <token>`, and refused unless the endpoint is on
//! this computer and the token is plain. Then:
//! - the page is told where Studio's player listens before its own scripts run, and Studio's hook starts (ui/js/demo.js);
//! - everything the program keeps is in `--demo-workspace <folder>`: its settings (`Settings`), the libraries (`Libraries`),
//!   the files a box for choosing files offers (`Files`) and every file it saves (`Exports`), never the person's own. The
//!   window's browser data is a fresh folder of this start's (window_data);
//! - a stage, `--demo-stages <folder>`/<name>, is a library and its settings: loading one empties the workspace and copies it in;
//! - no Windows box opens: a box for choosing a file answers with the next file of `Files/<kind>`, a box for saving one with a
//!   place in `Exports`, and a folder box with a folder of the workspace;
//! - the clipboard is the program's own: a copy is kept here and never reaches the person's clipboard;
//! - the clock stands still (DEMO_CLOCK), in the core and on the page;
//! - nothing is sent anywhere and nothing runs on its own: no update check, no local connection, no quick-copy key, no
//!   scheduled backup or health check, no administrator's policy, and the program does not hand itself to one already open;
//! - the window fills one display (`--monitor <n>`, 1 the main one) at a fixed layout width (`--layout-width`, 1440).

use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

#[derive(Clone, Debug)]
pub struct DemoSettings {
    endpoint: String,
    token: String,
    pub workspace: PathBuf,
    pub stages: Option<PathBuf>,
    monitor: usize,
    layout_width: f64,
}

/// The time the clock stands still at in demo mode, so a note, a copy or a backup shows the same time in every take.
pub const DEMO_CLOCK: &str = "2026-03-18T14:30:00.000Z";

static SETTINGS: OnceLock<Option<DemoSettings>> = OnceLock::new();

/// The demo settings, if the window was started in demo mode with safe values. Read once.
pub fn get() -> Option<&'static DemoSettings> {
    SETTINGS.get_or_init(|| parse(&std::env::args().collect::<Vec<_>>())).as_ref()
}

pub fn active() -> bool {
    get().is_some()
}

fn value_after(args: &[String], name: &str) -> Option<String> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned()
}

/// Whether an endpoint is a plain address on this computer, with nothing that could break out of the script it is written into.
fn local_endpoint(endpoint: &str) -> bool {
    let local = ["http://127.0.0.1:", "http://localhost:", "http://[::1]:"].iter().any(|p| endpoint.starts_with(p));
    let plain = endpoint.chars().all(|c| c.is_ascii_alphanumeric() || ":/.[]-".contains(c));
    local && plain && endpoint.len() <= 64
}

fn plain_token(token: &str) -> bool {
    (16..=128).contains(&token.len()) && token.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

fn parse(args: &[String]) -> Option<DemoSettings> {
    let endpoint = value_after(args, "--demo-hook")?;
    let token = value_after(args, "--demo-token")?;
    if !(local_endpoint(&endpoint) && plain_token(&token)) {
        eprintln!("The demo-mode settings were refused: the hook only talks to this computer, with a plain token.");
        return None;
    }
    let workspace = value_after(args, "--demo-workspace")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| std::env::temp_dir().join("Prism Reference Manager demo"));
    Some(DemoSettings {
        endpoint: endpoint.trim_end_matches('/').to_string(),
        token,
        workspace,
        stages: value_after(args, "--demo-stages").map(PathBuf::from).filter(|p| p.is_absolute() && p.is_dir()),
        monitor: value_after(args, "--monitor").and_then(|v| v.parse().ok()).unwrap_or(1).max(1),
        layout_width: value_after(args, "--layout-width").and_then(|v| v.parse().ok()).filter(|w: &f64| (800.0..=3840.0).contains(w)).unwrap_or(1440.0),
    })
}

pub fn settings_dir(s: &DemoSettings) -> PathBuf {
    s.workspace.join("Settings")
}
pub fn libraries(s: &DemoSettings) -> PathBuf {
    s.workspace.join("Libraries")
}
pub fn files(s: &DemoSettings) -> PathBuf {
    s.workspace.join("Files")
}
pub fn exports(s: &DemoSettings) -> PathBuf {
    s.workspace.join("Exports")
}

/// The window's browser data for this start only, outside the workspace: the browser's helper processes hold it for a while
/// after the window closes, and Studio empties the workspace before the next start. Folders of earlier starts are removed.
pub fn window_data() -> PathBuf {
    static FOLDER: OnceLock<PathBuf> = OnceLock::new();
    FOLDER
        .get_or_init(|| {
            let temp = std::env::temp_dir();
            if let Ok(entries) = std::fs::read_dir(&temp) {
                for e in entries.flatten() {
                    if e.file_name().to_string_lossy().starts_with("prm-demo-window-") {
                        let _ = std::fs::remove_dir_all(e.path());
                    }
                }
            }
            let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
            temp.join(format!("prm-demo-window-{}-{stamp}", std::process::id()))
        })
        .clone()
}

/// Make the workspace and stop the clock, before anything reads it. Runs first, before any thread starts.
pub fn prepare(s: &DemoSettings) -> std::io::Result<()> {
    for d in [settings_dir(s), libraries(s), files(s), exports(s), window_data()] {
        std::fs::create_dir_all(d)?;
    }
    std::env::set_var(prm_core::util::FIXED_CLOCK_VAR, DEMO_CLOCK);
    // The settings every take starts from: lookups asked about and left off, nothing scheduled.
    let start = settings_dir(s).join("settings.json");
    if !start.exists() {
        std::fs::write(&start, serde_json::to_string_pretty(&base_settings()).unwrap_or_default())?;
    }
    Ok(())
}

/// What every stage's settings start from, before its own: the first-start question answered (lookups off), and nothing that
/// runs by itself while a take records.
fn base_settings() -> Value {
    json!({ "network_asked": true, "network_enabled": false, "auto_backup": false, "health_days": 0, "update_check": false, "api_enabled": false, "quick_copy_shortcut": "" })
}

/// A plain demo name: letters, digits and hyphens, so it can never reach outside the stages.
fn plain_name(name: &str) -> bool {
    !name.is_empty() && name.len() <= 64 && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

fn copy_dir(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(from)? {
        let e = e?;
        let target = to.join(e.file_name());
        if e.file_type()?.is_dir() {
            copy_dir(&e.path(), &target)?;
        } else {
            std::fs::copy(e.path(), target)?;
        }
    }
    Ok(())
}

/// Empty a folder of the workspace and make it again (only folders inside the workspace).
fn renew(s: &DemoSettings, dir: &Path) -> Result<(), String> {
    if !dir.starts_with(&s.workspace) {
        return Err("Only folders of the demo workspace are emptied.".into());
    }
    for _ in 0..20 {
        let _ = std::fs::remove_dir_all(dir);
        if !dir.exists() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())
}

/// What a stage asks for when it is loaded: the library to open (a folder name in Libraries, none for the welcome page), the
/// view to show and its settings beyond the base ones.
#[derive(serde::Serialize, Default)]
pub struct Loaded {
    pub library: Option<String>,
    pub view: String,
    pub params: Value,
    pub settings: Value,
}

/// Put a fresh copy of stage `name` in the workspace. A stage is a folder of the stages: `Libraries/` (each library folder, by
/// the name it has on screen), `Files/` (what the boxes offer), and `stage.json`: `{"library": "Teaching Library", "view":
/// "library", "params": {}, "settings": {...}}`. The stage `none` is the welcome page with nothing in the workspace.
pub fn load(s: &DemoSettings, name: &str) -> Result<Loaded, String> {
    if !plain_name(name) {
        return Err("A demo stage's name is letters, digits and hyphens.".into());
    }
    for d in [libraries(s), files(s), exports(s)] {
        renew(s, &d)?;
    }
    answered().lock().unwrap_or_else(|e| e.into_inner()).clear();
    *clipboard().lock().unwrap_or_else(|e| e.into_inner()) = String::new();
    if name == "none" {
        return Ok(Loaded { view: "welcome".into(), settings: base_settings(), params: json!({}), library: None });
    }
    let root = s.stages.as_ref().ok_or("No stages were given (--demo-stages).")?;
    let from = root.join(name);
    if !from.is_dir() {
        return Err(format!("There is no demo stage called {name}."));
    }
    let plan: Value = std::fs::read_to_string(from.join("stage.json")).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(json!({}));
    for (sub, to) in [("Libraries", libraries(s)), ("Files", files(s))] {
        if from.join(sub).is_dir() {
            copy_dir(&from.join(sub), &to).map_err(|e| e.to_string())?;
        }
    }
    let mut settings = base_settings();
    if let (Some(base), Some(extra)) = (settings.as_object_mut(), plan.get("settings").and_then(|v| v.as_object())) {
        for (k, v) in extra {
            base.insert(k.clone(), v.clone());
        }
    }
    let library = plan.get("library").and_then(|v| v.as_str()).filter(|n| !n.is_empty() && !n.contains(['/', '\\', ':']) && !n.starts_with('.')).map(|n| libraries(s).join(n).display().to_string());
    Ok(Loaded {
        library,
        view: plan.get("view").and_then(|v| v.as_str()).unwrap_or("projects").to_string(),
        params: plan.get("params").cloned().unwrap_or(json!({})),
        settings,
    })
}

fn answered() -> &'static Mutex<std::collections::HashMap<String, usize>> {
    static A: OnceLock<Mutex<std::collections::HashMap<String, usize>>> = OnceLock::new();
    A.get_or_init(Default::default)
}

/// The files and folders directly in `Files/<kind>`, in name order.
fn offered(s: &DemoSettings, kind: &str) -> Vec<PathBuf> {
    if !plain_name(kind) {
        return Vec::new();
    }
    let mut v: Vec<PathBuf> = std::fs::read_dir(files(s).join(kind)).map(|r| r.flatten().map(|e| e.path()).filter(|p| p.file_name().is_some_and(|n| n != ".gitkeep")).collect()).unwrap_or_default();
    v.sort();
    v
}

/// The next answer of the boxes for `kind`, and after the last the first again; None when nothing is offered (as if the box
/// were cancelled).
fn next(s: &DemoSettings, kind: &str) -> Option<PathBuf> {
    let all = offered(s, kind);
    if all.is_empty() {
        return None;
    }
    let mut a = answered().lock().unwrap_or_else(|e| e.into_inner());
    let n = a.entry(kind.to_string()).or_insert(0);
    let p = all[*n % all.len()].clone();
    *n += 1;
    Some(p)
}

/// The kind of file a box asks for, from the dispatcher's kind and the box's title: the folder of `Files` its answers come from.
fn kind_of(kind: &str, title: &str) -> String {
    let t = title.to_lowercase();
    if t.contains("backup") || t.contains("export package") {
        return "backup".into();
    }
    if t.contains("annotations made in another reader") {
        return "annotated".into();
    }
    if t.contains("new version") {
        return "version".into();
    }
    match kind {
        "" => "any".into(),
        k => k.to_string(),
    }
}

/// A box for choosing one file.
pub fn pick_file(s: &DemoSettings, kind: &str, title: &str) -> Option<PathBuf> {
    let p = next(s, &kind_of(kind, title))?;
    if p.is_dir() {
        return std::fs::read_dir(&p).ok()?.flatten().map(|e| e.path()).find(|p| p.is_file());
    }
    Some(p)
}

/// A box for choosing several files: the next answer, and a folder there stands for all the files in it, chosen together.
pub fn pick_files(s: &DemoSettings, kind: &str, title: &str) -> Vec<PathBuf> {
    let Some(p) = next(s, &kind_of(kind, title)) else { return Vec::new() };
    if p.is_dir() {
        let mut v: Vec<PathBuf> = std::fs::read_dir(&p).map(|r| r.flatten().map(|e| e.path()).filter(|p| p.is_file()).collect()).unwrap_or_default();
        v.sort();
        return v;
    }
    vec![p]
}

/// A box for choosing a folder: a folder of PDFs or a folder to watch comes from `Files/pdf-folder` or `Files/watch`; a folder
/// for a library (a new one, one to copy into, a restored one) is the workspace's Libraries or a new folder in it; any other
/// folder is a new folder in Exports.
pub fn pick_folder(s: &DemoSettings, title: &str) -> Option<PathBuf> {
    let t = title.to_lowercase();
    if t.contains("folder of pdf") {
        return next(s, "pdf-folder");
    }
    if t.contains("watch") {
        return next(s, "watch");
    }
    if t.contains("restored library") {
        let p = libraries(s).join("Restored library");
        let _ = std::fs::create_dir_all(&p);
        return Some(p);
    }
    if t.contains("library") {
        return Some(libraries(s));
    }
    let p = exports(s).join("Chosen folder");
    let _ = std::fs::create_dir_all(&p);
    Some(p)
}

/// A box for saving a file: the name it offers, in Exports.
pub fn save_file(s: &DemoSettings, name: &str) -> Option<PathBuf> {
    let name = Path::new(name).file_name()?.to_owned();
    Some(exports(s).join(name))
}

/// The program's own clipboard in demo mode.
fn clipboard() -> &'static Mutex<String> {
    static C: OnceLock<Mutex<String>> = OnceLock::new();
    C.get_or_init(|| Mutex::new(String::new()))
}

pub fn copy(text: &str) {
    *clipboard().lock().unwrap_or_else(|e| e.into_inner()) = text.to_string();
}

pub fn copied() -> String {
    clipboard().lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// The script that hands the settings to the page before its own scripts run. The endpoint and token were checked to hold only
/// plain characters, so they are safe inside quotes. The page's clock stands still too: Date with no arguments, and Date.now().
pub fn init_script(s: &DemoSettings) -> String {
    let clock = format!(
        r#"(() => {{ const D = Date; const T = D.parse("{DEMO_CLOCK}"); class Fixed extends D {{ constructor(...a) {{ if (a.length) super(...a); else super(T); }} static now() {{ return T; }} }} window.Date = Fixed; }})();"#
    );
    format!(r#"window.__OPENSTAGE_DEMO_HOOK__ = {{ "endpoint": "{}", "token": "{}" }};{clock}"#, s.endpoint, s.token)
}

/// Fill the chosen display with the window, at the layout width.
pub fn arrange<R: tauri::Runtime>(window: &tauri::WebviewWindow<R>, s: &DemoSettings) -> tauri::Result<()> {
    let monitors = window.available_monitors()?;
    let primary = window.primary_monitor()?;
    let monitor = if s.monitor == 1 {
        primary.or_else(|| monitors.first().cloned())
    } else {
        let others: Vec<_> = monitors.iter().filter(|m| primary.as_ref().map(|p| p.name() != m.name()).unwrap_or(true)).cloned().collect();
        others.get(s.monitor - 2).cloned().or(primary)
    };
    if let Some(m) = monitor {
        window.set_position(*m.position())?;
        window.set_size(*m.size())?;
        window.set_zoom(m.size().width as f64 / (m.scale_factor() * s.layout_width))?;
    }
    window.set_title("Prism Reference Manager (demo mode)")?;
    window.set_fullscreen(true)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(a: &[&str]) -> Vec<String> {
        std::iter::once("prism-reference-manager.exe").chain(a.iter().copied()).map(String::from).collect()
    }

    fn at(dir: &Path) -> DemoSettings {
        DemoSettings { endpoint: String::new(), token: String::new(), workspace: dir.join("work"), stages: Some(dir.join("stages")), monitor: 1, layout_width: 1440.0 }
    }

    #[test]
    fn demo_mode_talks_only_to_this_computer_with_a_plain_token() {
        assert!(local_endpoint("http://127.0.0.1:51234"));
        assert!(!local_endpoint("http://192.168.1.4:51234"));
        assert!(!local_endpoint("http://127.0.0.1:1\";alert(1);//"));
        assert!(plain_token("abcdefghijklmnop1234"));
        assert!(!plain_token("short"));
        assert!(parse(&args(&[])).is_none());
        assert!(parse(&args(&["--demo-hook", "http://127.0.0.1:5000"])).is_none());
        let s = parse(&args(&["--demo-hook", "http://127.0.0.1:5000/", "--demo-token", "abcdefghijklmnop", "--monitor", "2"])).unwrap();
        assert_eq!(s.endpoint, "http://127.0.0.1:5000");
        assert_eq!(s.monitor, 2);
    }

    #[test]
    fn a_stage_is_copied_whole_and_its_files_are_offered_in_turn() {
        let dir = std::env::temp_dir().join(format!("prm-demo-test-{}", prm_core::util::new_id()));
        let s = at(&dir);
        let stage = dir.join("stages").join("two");
        std::fs::create_dir_all(stage.join("Libraries").join("Teaching Library")).unwrap();
        std::fs::write(stage.join("Libraries").join("Teaching Library").join("x.txt"), "x").unwrap();
        std::fs::create_dir_all(stage.join("Files").join("bib")).unwrap();
        for f in ["b.bib", "a.ris"] {
            std::fs::write(stage.join("Files").join("bib").join(f), "x").unwrap();
        }
        std::fs::write(stage.join("stage.json"), r#"{"library": "Teaching Library", "view": "library", "settings": {"theme": "dark"}}"#).unwrap();
        std::fs::create_dir_all(&s.workspace).unwrap();
        let l = load(&s, "two").unwrap();
        assert!(l.library.unwrap().ends_with("Teaching Library"));
        assert_eq!(l.view, "library");
        assert_eq!(l.settings["theme"], "dark");
        assert_eq!(l.settings["network_enabled"], false);
        let name = |p: Option<PathBuf>| p.unwrap().file_name().unwrap().to_string_lossy().to_string();
        assert_eq!(name(pick_file(&s, "bib", "Choose a bibliographic file")), "a.ris");
        assert_eq!(name(pick_file(&s, "bib", "Choose a bibliographic file")), "b.bib");
        assert_eq!(name(pick_file(&s, "bib", "Choose a bibliographic file")), "a.ris");
        assert!(pick_file(&s, "pdf", "Choose PDF files").is_none());
        assert!(load(&s, "../two").is_err());
        assert!(load(&s, "nothing-here").is_err());
        assert_eq!(save_file(&s, "..\\..\\x.zip").unwrap(), exports(&s).join("x.zip"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
