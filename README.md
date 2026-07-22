# GBFRER Transmarvel Wrightstone Picker

Source code for the small Windows GUI app bundled with the **GBFRER Transmarvel Wrightstone Picker**
mod for *Granblue Fantasy: Relink* (Endless Ragnarok). It is published here so you can read exactly
what the `.exe` does before you run it.

The app is a helper for the [Reloaded-II](https://github.com/Reloaded-Project/Reloaded-II) data mod.
It lets you choose exactly which wrightstone(s) the Transmarvel forge produces. You pick a type and
two bonus traits, and the app re-weights the game's own tables so Transmarvel only forges the stone(s)
you set, split evenly between them. It can also make Transmarvel always give a wrightstone instead of a
sigil.

Every stone it can build is a genuine roll from the vanilla Transmarvel tables. It cannot produce
anything the game could not drop on its own.

## What it does

There are four Transmarvel wrightstone types, each with a fixed name and main trait:

| Wrightstone | Main trait |
|---|---|
| Dread | Stun Power |
| Vitality | Critical Hit Rate |
| Fortification | Health |
| Sequestration | Weak Point DMG |

Each stone is the max grade: the main trait at Lv20 plus two bonus traits at Lv15 and Lv10, chosen
from that type's real 70 trait bonus pool. The two bonus traits can be different or the same trait at
two levels (both are real rolls); the only trait they can never be is the stone's own main. You can add
up to three variants of each type. When more than one stone is set, Transmarvel splits evenly between
them.

## Is it safe?

- **Fully offline.** There is no networking anywhere in this code. No HTTP client, no sockets, no
  telemetry, no auto-update. The only dependencies are `eframe`/`egui` (the GUI), `rfd` (the native
  file dialog), `serde_json` (reads a local settings file) and `winresource` (embeds the icon at build
  time). Search the source for `reqwest`, `http`, `TcpStream` or `std::net`. There are no hits.
- **What it actually touches.** It reads and writes files only inside its own mod folder (the four
  `.tbl` tables it ships, plus a small `picker_settings.json`). Only when you press **Apply & Run
  Game** does it start `Reloaded-II.exe` to launch the game. That is the whole of it. No memory
  editing, no code injection, no background processes.
- **Nothing to install.** The Visual C++ runtime is statically linked (see `.cargo/config.toml`, which
  sets `+crt-static`), so the `.exe` runs on a clean Windows 10 or 11 with no VC++ Redistributable, no
  .NET and no other dependencies. It is a single 64 bit file, and every DLL it imports (`kernel32`,
  `user32`, `gdi32`, `opengl32`, `shell32` and similar) ships with Windows.
- **Unsigned binary.** The released `.exe` is not code-signed, so Windows SmartScreen may warn on first
  run. If you would rather not trust a prebuilt binary, build it yourself below. You get the same app.

## Build it yourself

Install a [Rust toolchain](https://rustup.rs/) (built and tested with 1.96, MSVC target on Windows),
then:

```sh
cargo build --release
```

The result is `target/release/egui_wrightstone_picker.exe`. The table byte-patching is covered by
tests:

```sh
cargo test --release
```

## How the tables are patched

The `base/` folder holds the vanilla tables the app edits. Every change is a byte-level weight or field
edit to an existing row. No rows are added or removed.

- `item_pendulum.tbl`: pins the main trait, both sub traits and their levels for each picked stone.
  Each stone is placed in a table row of its own family, so the item name always matches its main.
- `gacha_lot.tbl` and `gacha_rate_group.tbl`: route the Transmarvel wrightstone roll so only the picked
  stones can drop, at equal weight.
- `gacha.tbl`: when the "Only forge wrightstones" option is on, sets the Transmarvel tier to 0% sigil
  and 100% wrightstone. Lower Transmutation tiers are never touched.

The trait ids and slot keys in `src/data.rs` were read straight out of those vanilla `.tbl` files.

## License

See [LICENSE](LICENSE).
