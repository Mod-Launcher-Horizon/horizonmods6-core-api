# horizon-core-api for Rust

The core's side of [the core API](../CORE-API.md). To add it to a core:

1. Copy this folder into the project, or depend on it with git:

   ```toml
   horizon-core-api = { git = "https://github.com/Mod-Launcher-Horizon/horizonmods6-core-api" }
   ```

2. First thing in `main`, before the command line is read:

   ```rust
   match horizon_core_api::call() {
       Some(Call::Check(request)) => return Ok(horizon_core_api::answer(&problems_with(&request.game.exe))),
       Some(Call::Run(request)) => return run_the_game(&request.game.exe),
       None => {}
   }
   ```

3. Where the game is mapped, bound and patched, right before its first thread starts:

   ```rust
   horizon_core_api::load_plugins(&game_exe);
   ```

   This also covers a game started through the core's own launcher. Started without HorizonMods, it does nothing.

   A core with a mod system of its own (`"plugin_types": ["so"]` on Linux, for example) loads `request.plugins` itself and calls
   `report_loading`, `report_plugin` and `report_started` instead.

4. If the game cannot be started, tell the launcher why: `horizon_core_api::report_error("...")`.
   While the player waits, `report_status("...")` says for what. `answer_with_saves` lets the launcher back the saves up.
5. Put a `horizon-core.json` in the top folder of the package.
