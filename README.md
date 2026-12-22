# HorizonMods core API

How the [HorizonMods](https://github.com/Mod-Launcher-Horizon/horizonmods6-app) launcher and a game core talk to each other.

A core is a program that runs the game. The launcher starts it as a separate program and the two exchange small JSON files, so
neither contains, links or loads the other's code. A core can be written in any language and keep any licence.

- [CORE-API.md](CORE-API.md): the contract, version 1.
- [`rust/`](rust): an optional helper crate for cores written in Rust. A core in another language needs only the document.
- [`rust/examples/sample_core.rs`](rust/examples/sample_core.rs): a complete core that runs no game, to try things with.

This repository holds no core and no game files. Everything in it is under the [MIT licence](LICENSE), which a GPL core may
include.
