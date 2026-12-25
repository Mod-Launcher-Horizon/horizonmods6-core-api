# Core API, version 1

Three parts: a file that says a folder is a core, two calls the launcher makes, and a file the core reports to. All JSON is
UTF-8. Both sides ignore fields and events they do not know, so either can add some without a new version. What was added since
the first release is marked *(added)*: a launcher or a core from before it does not know it, and works on without it.

## 1. The core's file: `horizon-core.json`

In the top folder of the core's package. Reading it starts nothing.

```json
{
  "api": 1,
  "id": "example",
  "name": "Example core",
  "version": "1.4.0",
  "engine": "bin/example.exe",
  "features": ["plugins"],
  "family": "example",
  "start": { "program": "ExampleLauncher.exe", "args": ["--play"] }
}
```

| Field | | |
|---|---|---|
| `api` | required | `1` |
| `id` | required | Lower-case letters, digits and `-`. Two packages with the same `id` are the same core |
| `name` | required | Shown to the player |
| `version` | | Shown to the player |
| `engine` | required | The program whose process runs the game. The launcher also tells by it whether the game is running |
| `features` | | `plugins`: the core loads the plugins of the request |
| `plugin_types` | | *(added)* The endings of the files the core loads as plugins, lower case and without the dot. Default: `["dll", "asi"]`. A core for Linux mods says `["so"]` |
| `family` | | The core whose mods also fit this one. A fork names the original here. Default: `id` |
| `start` | | For a core with a launcher of its own: what to start in place of the engine, for example to apply the player's settings. On Windows a program (`.exe`) or a PowerShell script (`.ps1`) |

`engine` and `start.program` are paths inside the package, with `/`. A path that leaves the package is refused.

On Linux the engine is a native program or a script with a `#!` line. HorizonMods makes it executable when it unpacks a .zip. The
launcher tells by the engine's file name whether the game is running, so give it a name of its own.

## 2. The request

Before each call the launcher writes a request and puts its full path in the environment variable `HORIZON_CORE_REQUEST`.
Programs started in between pass the variable on, so it reaches the engine through a core's own launcher or scripts.

```json
{
  "api": 1,
  "game": { "dir": "D:\\Game", "exe": "D:\\Game\\game.exe" },
  "plugins": [
    { "mod": "author/mod", "file": "D:\\Game\\horizon\\plugins\\author\\mod\\plugin.dll" }
  ],
  "events": "C:\\...\\core-events.jsonl"
}
```

`plugins` is in the player's order and holds only files of the core's `plugin_types`; the launcher tells the player about mods
that have none. A core that cannot keep the order (its own mod system sorts them) loads them in the order it can. Without the variable the core was started without HorizonMods: it loads no plugins and
reports nothing.

## 3. The calls

### `<engine> horizon-core check`

Can this core run this game here? The engine answers with one JSON object on the last line of its standard output (what it
prints before that is ignored) and ends with exit code 0, within 20 seconds, without opening a window or changing anything.

```json
{ "api": 1, "ok": false, "problems": ["This core needs an NVIDIA graphics card."] }
```

With `"ok": false` the launcher does not start the game and shows the problems, so write them for the player. A game that is
running already is such a problem: the launcher changes the game's files after the check.

The answer may also hold `"saves"` *(added)*: the full path of the folder the core keeps the player's saves in, and nothing else
that is big. The launcher copies it before a launch with mods and can put a copy back in its place, unless the player chose
another folder.

### `<engine> horizon-core run`

Runs `game.exe` of the request and ends when the game does. With `start` in the core's file, the launcher starts that program
instead; the engine it leads to finds the request in the variable.

An engine the launcher started itself ends with exit code 0 when the player closed the game, and with another when the game
crashed: after `started`, the launcher takes it for the game's own. Safe launch finds the mod that crashes the game by it.

A core with the feature `plugins` loads them in the order given, for a Windows game once the game's code is in memory and patched and before any
of it runs. A plugin that does not load is reported and the next one is loaded.

## 4. Events

The engine appends one JSON object per line to the file `events` names.

| Event | When |
|---|---|
| `{"event":"status","message":"Preparing the shaders: 40%."}` | *(added)* What the player is waiting for, before `started`. Shown until the next one; send one when it changes, not many a second |
| `{"event":"loading","mod":"author/mod"}` | *(added)* This plugin is loaded next. Only right before the loading itself, and always followed by its `plugin` event: when that never comes, the launcher tells the player that this mod made the game crash |
| `{"event":"plugin","mod":"author/mod","ok":true}` | A plugin loaded |
| `{"event":"plugin","mod":"author/mod","ok":false,"error":"..."}` | A plugin did not load, and why |
| `{"event":"started","game":"D:\\Game\\game.exe"}` | The game is about to run, and which copy of it |
| `{"event":"error","message":"..."}` | The game cannot be run. Shown to the player |

The order of `plugin` and `started` does not matter: a core that learns only later which plugins loaded reports them then, at the
latest before it ends.

The launcher tells the player about plugins that did not load, and when `started` names another copy of the game than the one
the mods are in.

## What a plugin gets

Version 1 loads a plugin and nothing more. It does not say where the game's code is and offers no functions to change it.
