# ToDo-App

A standalone Rust desktop todo widget — zero Electron, zero Tauri, zero WebView. Painted by hand with `eframe`/`egui` and SVG icons rasterized via `resvg`/`tiny-skia`.

## Features

- Standalone Windows binary (NSIS installer parity)
- System tray with show/hide, autostart ("Start with Windows"), always-on-top, reset position, quit
- Global hotkey: `Alt+Shift+T` to toggle visibility
- Categories with icons, tasks with priority/status/due date/time/tags/subtasks/notes
- Quick-add parsing (`!high`, `at 6pm`, etc.)
- Daily footer scenes with switch animation on click
- Undo toasts for delete/move/clear actions
- All user-facing strings externalized to JSON language files

## Language files

All translations live in `assets/langs/`:

| File | Name |
|------|------|
| `en-US.json` | English (United States) |
| `de-DE.json` | Deutsch (Deutschland) |
| `fr-FR.json` | Français (France) |
| `ru-RU.json` | Русский (Россия) |

`assets/langs.json` maps each locale to its human-readable display name (used in the in-app language picker). Every `langs/*.json` is embedded into the exe at compile time via `Build.rs`, so switching languages requires no external files.

## Date/time formatting

Dates and times follow the **system locale** on Windows (via Win32 `GetLocaleInfoEx`): month names, weekday names, AM/PM designators, time separator, and date order (month-first vs day-first) all adapt to the user's regional settings. Translation text (UI labels) stays in English by default.

## License

`license = "EUSL"` — Ethical Use Software License v1: https://raw.githubusercontent.com/PixelCattt/Ethical-Use-Software-License/refs/heads/V1/EUSL-V1.txt

## Build

Requires Rust (stable) on Windows.

```bash
cargo build              # debug
cargo build --release    # release (LTO, stripped, opt-level=s)
cargo test               # run unit tests
cargo check --all-targets --no-default-features  # lib-only check (no GUI deps)
```

### Feature flags

- `gui` (default): `eframe`, `tray-icon`, `global-hotkey`, `auto-launch`, `single-instance`, `chrono`, `image`, `resvg`, `windows-sys`
- No-default-features: builds the core library only (no GUI, no tray, no hotkeys) — useful for CI/tests on non-Windows

## Project structure

```
assets/
├── app.svg                 # window / tray icon (root, no icons/ prefix)
├── icons.json              # icon name → file path mapping (build.rs input)
├── langs.json              # locale → display name mapping (build.rs input)
├── icons/                  # 42 SVG category / UI icons
│   ├── bag.svg, books.svg, ... , clock.svg
│   └── ...
└── langs/                  # translation JSON files
    ├── en-US.json
    ├── de-DE.json
    ├── fr-FR.json
    └── ru-RU.json

src/
├── app.rs                  # egui UI, painting, animations, popups, language picker
├── art.rs                  # hand-drawn SVG scene layers, logo, pin art
├── build.rs                # compile-time code generation from assets JSON
├── civil.rs                # civil calendar date math (no chrono dependency)
├── format.rs               # time/date/tag/greeting formatting (system locale aware)
├── fx.rs                   # easing / texture helpers
├── geometry.rs             # layout constants
├── js.rs                   # whitespace regex (quick-add parsing)
├── lang.rs                 # translation lookup (t/tr), LANGS static from build.rs
├── lib.rs                  # crate root
├── main.rs                 # entry point, system locale, App bootstrap
├── model.rs                # State, Task, Category, Status, Priority
├── ops.rs                  # state operations (undo-capable), ICONS, seed
├── platform.rs             # Win32 calls (DPI, monitors, locale info)
├── quick_add.rs            # natural-language task parsing
├── scenes.rs               # daily footer scene data
├── shell.rs                # shared state, debounced saver, tray/hotkey routing
├── sort.rs                 # task/category sorting
└── storage.rs              # JSON load/save with atomic writes and backups
```

## Runtime data

- `%APPDATA%\ToDo-App\todo.json` — live task data
- `%APPDATA%\ToDo-App\todo.bak.json` — automatic backup before each save
- `%APPDATA%\ToDo-App\backups\todo-{day}.json` — daily dated backups
- `%APPDATA%\ToDo-App\app.log` — startup/shutdown log

Data compatibility is preserved: unknown fields, null vs missing, and array order are never discarded. A file that exists but is unreadable is never overwritten.

## Notes

- `Build.rs` generates `icons_generated.rs` and `langs_generated.rs` into `OUT_DIR` (inside `target/`), so nothing is left in `src/` after building.
- `cargo clean` removes all generated artifacts.
- Do not reuse `target/` across different profiles/features — stale artifacts can cause link failures (`cargo clean` between switches).
- Stop `ToDo-App.exe` before rebuilding on Windows to avoid file-lock errors.
