# Core API, version 1

Three parts: a file that says a folder is a core, two calls the launcher makes, and a file the core reports to. All JSON is
UTF-8. Both sides ignore fields and events they do not know, so either can add some without a new version.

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
| `family` | | The core whose mods also fit this one. A fork names the original here. Default: `id` |
| `start` | | For a core with a launcher of its own: what to start in place of the engine, for example to apply the player's settings. On Windows a program (`.exe`) or a PowerShell script (`.ps1`) |

`engine` and `start.program` are paths inside the package, with `/`. A path that leaves the package is refused.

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

`plugins` is in the player's order. Without the variable the core was started without HorizonMods: it loads no plugins and
reports nothing.

## 3. The calls

### `<engine> horizon-core check`

Can this core run this game here? The engine answers with one JSON object on the last line of its standard output (what it
prints before that is ignored) and ends with exit code 0, within 20 seconds, without opening a window or changing anything.

```json
{ "api": 1, "ok": false, "problems": ["This core needs an NVIDIA graphics card."] }
```

With `"ok": false` the launcher does not start the game and shows the problems, so write them for the player.

### `<engine> horizon-core run`

Runs `game.exe` of the request and ends when the game does. With `start` in the core's file, the launcher starts that program
instead; the engine it leads to finds the request in the variable.

A core with the feature `plugins` loads them in the order given, once the game's code is in memory and patched and before any
of it runs. A plugin that does not load is reported and the next one is loaded.

## 4. Events

The engine appends one JSON object per line to the file `events` names.

| Event | When |
|---|---|
| `{"event":"plugin","mod":"author/mod","ok":true}` | A plugin loaded |
| `{"event":"plugin","mod":"author/mod","ok":false,"error":"..."}` | A plugin did not load, and why |
| `{"event":"started","game":"D:\\Game\\game.exe"}` | The game is about to run, and which copy of it |
| `{"event":"error","message":"..."}` | The game cannot be run. Shown to the player |

The launcher tells the player about plugins that did not load, and when `started` names another copy of the game than the one
the mods are in.

## What a plugin gets

Version 1 loads a plugin and nothing more. It does not say where the game's code is and offers no functions to change it.
