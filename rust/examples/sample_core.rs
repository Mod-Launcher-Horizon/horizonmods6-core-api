//! A core that runs no game: it answers the launcher's calls, loads the plugins and stays open for a few seconds (or for the
//! milliseconds in `SAMPLE_CORE_MS`).
use horizon_core_api::{Call, answer, call, load_plugins, report_error};
use std::path::Path;

fn problems_with(exe: &Path) -> Vec<String> {
    if exe.is_file() { Vec::new() } else { vec![format!("There is no game at {}.", exe.display())] }
}

fn main() {
    match call() {
        Some(Call::Check(request)) => answer(&problems_with(&request.game.exe)),
        Some(Call::Run(request)) => {
            let exe = &request.game.exe;
            if let Some(problem) = problems_with(exe).first() {
                report_error(problem);
                std::process::exit(1);
            }
            // a real core maps and patches the game here
            println!("{} plugin(s) loaded", load_plugins(exe));
            // and runs it here
            let ms = std::env::var("SAMPLE_CORE_MS").ok().and_then(|v| v.parse().ok()).unwrap_or(5000);
            std::thread::sleep(std::time::Duration::from_millis(ms));
        }
        None => eprintln!("This is a sample core. HorizonMods starts it with: horizon-core run"),
    }
}
