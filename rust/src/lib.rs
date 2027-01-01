//! The core's side of the HorizonMods core API, version 1 (`CORE-API.md`).
//!
//! [`call`] reads the launcher's call from the command line, [`answer`] replies to a check, and [`load_plugins`] loads the
//! plugins of the request and reports how it went. A core with a mod system of its own, such as one on Linux, uses
//! [`report_plugin`] and [`report_started`] instead of [`load_plugins`]. Without HorizonMods all of them do nothing.

use serde::{Deserialize, Serialize};
use std::ffi::OsString;
use std::io::Write;
use std::path::{Path, PathBuf};

/// The version of the API this crate speaks.
pub const API: u32 = 1;
/// The environment variable that holds the path of the request.
pub const REQUEST_VAR: &str = "HORIZON_CORE_REQUEST";
/// The first argument of the launcher's calls.
pub const COMMAND: &str = "horizon-core";

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Request {
    pub api: u32,
    pub game: Game,
    #[serde(default)]
    pub plugins: Vec<Plugin>,
    /// Where to report to.
    pub events: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Game {
    pub dir: PathBuf,
    pub exe: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Plugin {
    #[serde(rename = "mod")]
    pub mod_id: String,
    pub file: PathBuf,
}

/// What the launcher asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Call {
    /// Say whether the game can run: reply with [`answer`].
    Check(Request),
    /// Run the game of the request.
    Run(Request),
}

#[derive(Serialize)]
#[serde(tag = "event", rename_all = "lowercase")]
enum Event<'a> {
    Loading {
        #[serde(rename = "mod")]
        mod_id: &'a str,
    },
    Plugin {
        #[serde(rename = "mod")]
        mod_id: &'a str,
        ok: bool,
        #[serde(skip_serializing_if = "Option::is_none")]
        error: Option<String>,
    },
    Started {
        game: &'a Path,
    },
    Status {
        message: &'a str,
    },
    Error {
        message: &'a str,
    },
}

/// The launcher's call, when this process was started with one. A call that cannot be read (no request, or one of a newer
/// API) ends the process with exit code 2 and says why on the standard error.
pub fn call() -> Option<Call> {
    match read_call(std::env::args_os().skip(1), request_path().as_deref()) {
        Ok(call) => call,
        Err(why) => {
            eprintln!("{COMMAND}: {why}");
            std::process::exit(2);
        }
    }
}

fn read_call(mut args: impl Iterator<Item = OsString>, request: Option<&Path>) -> Result<Option<Call>, String> {
    if args.next().is_none_or(|a| a != COMMAND) {
        return Ok(None);
    }
    let what = args.next().unwrap_or_default();
    let read = || read_request(request.ok_or_else(|| format!("{REQUEST_VAR} is not set"))?);
    match what.to_str() {
        Some("check") => read().map(|r| Some(Call::Check(r))),
        Some("run") => read().map(|r| Some(Call::Run(r))),
        _ => Err(format!("the calls are check and run, not {}", what.display())),
    }
}

fn request_path() -> Option<PathBuf> {
    std::env::var_os(REQUEST_VAR).filter(|v| !v.is_empty()).map(PathBuf::from)
}

fn read_request(path: &Path) -> Result<Request, String> {
    let text = std::fs::read(path).map_err(|e| format!("the request {} cannot be read: {e}", path.display()))?;
    // the version first: a newer request may not have the fields this one needs
    #[derive(Deserialize)]
    struct Version {
        api: u32,
    }
    let bad = |e: serde_json::Error| format!("the request {} is not understood: {e}", path.display());
    let version: Version = serde_json::from_slice(&text).map_err(bad)?;
    if version.api != API {
        return Err(format!("the launcher speaks core API {}, this core speaks {API}", version.api));
    }
    serde_json::from_slice(&text).map_err(bad)
}

/// Replies to [`Call::Check`]. No problems means the game can run.
pub fn answer(problems: &[String]) {
    println!("{}", reply(problems, None));
}

/// The same, and names the folder the saves are in, so that the launcher can copy it before a launch with mods.
pub fn answer_with_saves(problems: &[String], saves: &Path) {
    println!("{}", reply(problems, Some(saves)));
}

fn reply(problems: &[String], saves: Option<&Path>) -> serde_json::Value {
    let mut out = serde_json::json!({ "api": API, "ok": problems.is_empty(), "problems": problems });
    // a path that is not text cannot be told in JSON
    if let Some(saves) = saves.and_then(Path::to_str) {
        out["saves"] = saves.into();
    }
    out
}

/// Loads the plugins HorizonMods asks for, reports each, and reports that the game starts. Returns how many loaded.
///
/// Call it once the game's image is mapped, bound and patched, right before its first thread starts: a plugin's `DllMain`
/// then sees the game's code, and none of it is running. `game` is the exe that is about to run.
pub fn load_plugins(game: &Path) -> usize {
    let Some(request) = asked() else { return 0 };
    let loaded = load_all(&request);
    report(&request.events, &Event::Started { game });
    loaded
}

/// Tells the player why the game cannot be started.
pub fn report_error(message: &str) {
    tell(&Event::Error { message });
}

/// Tells the player what they are waiting for, before the game starts. Call it when that changes, not many times a second.
pub fn report_status(message: &str) {
    tell(&Event::Status { message });
}

/// Reports that this plugin is loaded next, for a core that loads them itself. Call it right before, and [`report_plugin`] after:
/// when the process ends in between, the launcher tells the player that this mod made the game crash.
pub fn report_loading(plugin: &Plugin) {
    tell(&Event::Loading { mod_id: &plugin.mod_id });
}

/// Reports how a plugin of the request went, for a core that loads them itself.
pub fn report_plugin(plugin: &Plugin, result: Result<(), String>) {
    tell(&Event::Plugin { mod_id: &plugin.mod_id, ok: result.is_ok(), error: result.err() });
}

/// Reports that the game is about to run, for a core that does not use [`load_plugins`]. `game` is the exe.
pub fn report_started(game: &Path) {
    tell(&Event::Started { game });
}

fn tell(event: &Event) {
    if let Some(request) = asked() {
        report(&request.events, event);
    }
}

fn asked() -> Option<Request> {
    let path = request_path()?;
    read_request(&path).inspect_err(|why| eprintln!("{COMMAND}: {why}")).ok()
}

fn load_all(request: &Request) -> usize {
    let mut loaded = 0;
    for plugin in &request.plugins {
        // before the loading: a plugin that takes the process down is then the last one named
        report(&request.events, &Event::Loading { mod_id: &plugin.mod_id });
        let error = load(&plugin.file).err();
        loaded += usize::from(error.is_none());
        report(&request.events, &Event::Plugin { mod_id: &plugin.mod_id, ok: error.is_none(), error });
    }
    loaded
}

fn report(events: &Path, event: &Event) {
    let Ok(mut line) = serde_json::to_vec(event) else { return };
    line.push(b'\n');
    if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(events) {
        let _ = file.write_all(&line);
    }
}

#[cfg(windows)]
fn load(dll: &Path) -> Result<(), String> {
    use std::ffi::c_void;
    use std::os::windows::ffi::OsStrExt;
    unsafe extern "system" {
        fn LoadLibraryExW(name: *const u16, file: *mut c_void, flags: u32) -> *mut c_void;
        fn SetThreadErrorMode(mode: u32, old: *mut u32) -> i32;
    }
    const FAIL_CRITICAL_ERRORS: u32 = 1;
    const NO_OPEN_FILE_ERROR_BOX: u32 = 0x8000;
    const LOAD_WITH_ALTERED_SEARCH_PATH: u32 = 8;

    if !dll.is_absolute() {
        return Err("its path is not a full one".to_owned());
    }
    let name: Vec<u16> = dll.as_os_str().encode_wide().chain([0]).collect();
    // SAFETY: a NUL-terminated path, and this thread's error mode is put back. With it a file that is no DLL is an error
    // here and not a message box. The altered search path finds a plugin's own DLLs in its folder.
    unsafe {
        let mut mode = 0;
        SetThreadErrorMode(FAIL_CRITICAL_ERRORS | NO_OPEN_FILE_ERROR_BOX, &mut mode);
        let module = LoadLibraryExW(name.as_ptr(), std::ptr::null_mut(), LOAD_WITH_ALTERED_SEARCH_PATH);
        let error = std::io::Error::last_os_error();
        SetThreadErrorMode(mode, std::ptr::null_mut());
        if module.is_null() { Err(reason(&error)) } else { Ok(()) }
    }
}

/// Why Windows did not load a plugin, as the player reads it. Windows' own text for a file that is no library has a gap ("%1") where
/// the file's name belongs.
#[cfg(windows)]
fn reason(error: &std::io::Error) -> String {
    const ERROR_BAD_EXE_FORMAT: i32 = 193;
    if error.raw_os_error() == Some(ERROR_BAD_EXE_FORMAT) {
        return "it is damaged or not made for 64-bit Windows".to_owned();
    }
    error.to_string().replace("%1", "the file")
}

#[cfg(not(windows))]
fn load(_dll: &Path) -> Result<(), String> {
    Err("this core loads plugins on Windows only".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Temp(PathBuf);
    impl Temp {
        fn new(name: &str) -> Self {
            let dir = std::env::temp_dir().join(format!("horizon-core-api-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }
        fn write(&self, name: &str, text: &str) -> PathBuf {
            let path = self.0.join(name);
            std::fs::write(&path, text).unwrap();
            path
        }
    }
    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn call_of(args: &[&str], request: Option<&Path>) -> Result<Option<Call>, String> {
        read_call(args.iter().map(OsString::from), request)
    }

    const REQUEST: &str = r#"{"api":1,"game":{"dir":"/g","exe":"/g/game.exe"},"plugins":[{"mod":"a/b","file":"/g/p.dll"}],"events":"/e","new":true}"#;

    #[test]
    fn only_the_launchers_calls_are_taken_and_unknown_fields_are_ignored() {
        let t = Temp::new("call");
        let request = t.write("r.json", REQUEST);
        assert_eq!(call_of(&["run", "game.exe"], None), Ok(None));
        assert_eq!(call_of(&[], Some(&request)), Ok(None));
        let Ok(Some(Call::Run(r))) = call_of(&["horizon-core", "run"], Some(&request)) else { panic!("a run") };
        assert_eq!((r.game.exe.as_path(), r.plugins[0].mod_id.as_str()), (Path::new("/g/game.exe"), "a/b"));
        assert!(matches!(call_of(&["horizon-core", "check"], Some(&request)), Ok(Some(Call::Check(_)))));
        assert!(call_of(&["horizon-core", "dance"], Some(&request)).is_err());
        assert!(call_of(&["horizon-core", "run"], None).unwrap_err().contains(REQUEST_VAR));
    }

    #[test]
    fn a_newer_request_is_refused_by_its_version_even_when_its_fields_changed() {
        let t = Temp::new("newer");
        let request = t.write("r.json", r#"{"api":2,"title":{}}"#);
        assert!(call_of(&["horizon-core", "run"], Some(&request)).unwrap_err().contains("core API 2"));
    }

    #[test]
    fn events_and_answers_are_written_as_the_contract_shows_them() {
        let t = Temp::new("events");
        let events = t.0.join("e.jsonl");
        report(&events, &Event::Status { message: "40%" });
        report(&events, &Event::Loading { mod_id: "a/b" });
        report(&events, &Event::Plugin { mod_id: "a/b", ok: true, error: None });
        report(&events, &Event::Started { game: Path::new("/g") });
        assert_eq!(
            std::fs::read_to_string(&events).unwrap().lines().collect::<Vec<_>>(),
            [
                r#"{"event":"status","message":"40%"}"#,
                r#"{"event":"loading","mod":"a/b"}"#,
                r#"{"event":"plugin","mod":"a/b","ok":true}"#,
                r#"{"event":"started","game":"/g"}"#
            ]
        );
        assert_eq!(reply(&[], Some(Path::new("/s"))), serde_json::json!({ "api": 1, "ok": true, "problems": [], "saves": "/s" }));
        assert!(reply(&["no".to_owned()], None).get("saves").is_none());
    }

    #[cfg(windows)]
    #[test]
    fn plugins_load_in_order_and_one_that_fails_is_reported_and_does_not_stop_the_rest() {
        let t = Temp::new("plugins");
        let good = t.0.join("good.dll");
        std::fs::copy(Path::new(&std::env::var_os("SystemRoot").unwrap()).join("System32/winmm.dll"), &good).unwrap();
        let broken = t.write("broken.dll", "not a library");
        let plugin = |mod_id: &str, file: &Path| Plugin { mod_id: mod_id.into(), file: file.into() };
        let request = Request {
            api: API,
            game: Game { dir: t.0.clone(), exe: t.0.join("game.exe") },
            plugins: vec![plugin("a/broken", &broken), plugin("a/near", Path::new("near.dll")), plugin("a/good", &good)],
            events: t.0.join("events.jsonl"),
        };
        assert_eq!(load_all(&request), 1);
        let events: Vec<serde_json::Value> =
            std::fs::read_to_string(&request.events).unwrap().lines().map(|l| serde_json::from_str(l).unwrap()).collect();
        let (before, events): (Vec<_>, Vec<_>) = events.as_chunks::<2>().0.iter().map(|[b, e]| (b.clone(), e.clone())).unzip();
        assert!(before.iter().zip(&events).all(|(b, e)| b["event"] == "loading" && b["mod"] == e["mod"]), "{before:?}");
        let seen: Vec<_> =
            events.iter().map(|e| (e["mod"].as_str().unwrap(), e["ok"].as_bool().unwrap(), e["error"].is_string())).collect();
        assert_eq!(seen, [("a/broken", false, true), ("a/near", false, true), ("a/good", true, false)]);
        assert_eq!(events[0]["error"], "it is damaged or not made for 64-bit Windows");
    }

    #[cfg(windows)]
    #[test]
    fn a_reason_for_the_player_has_no_gap_where_a_file_name_belongs() {
        // 129 and 193 are texts of Windows with a "%1" in them, 126 is one without
        for code in [126, 129, 193] {
            let why = reason(&std::io::Error::from_raw_os_error(code));
            assert!(!why.is_empty() && !why.contains('%'), "{why}");
        }
    }
}
