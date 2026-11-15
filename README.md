# clockifyREA

A local Windows time tracker with timer, manual entries, project management, reports and CSV export. Version 3 ports the server, database operations, desktop window and interface logic to Rust. The interface compiles to WebAssembly and retains the existing HTML/CSS design. A small JavaScript loader and generated `wasm-bindgen` browser bindings are required to run WebAssembly; there is no handwritten JavaScript application or Python runtime.

## Install or update

Run `powershell -ExecutionPolicy Bypass -File .\setup.ps1 -EnableStartup` to install the packaged app, create desktop and Start-menu shortcuts, and launch it automatically when signing in to Windows. Omit `-EnableStartup` on later updates to leave the current startup preference unchanged.

The executable installs to `Projects\clockifyREA\clockifyREA.exe` under the Windows Desktop folder. Desktop, Start-menu, and Startup entries are shortcuts pointing to that executable; the full executable stays inside Projects. Pass `-InstallDirectory` to choose another installation folder. Existing Startup shortcuts are repointed during updates. Remove the Startup shortcut to disable automatic launch.

The supplied transparent red R logo is embedded in the executable for Windows and the taskbar. Shortcuts use `clockifyREA-<version>.ico` alongside the executable so Windows refreshes the icon when it changes. The original PNG and the Windows icon are kept in `assets/`.

## Compact and expanded views

Every manual or startup launch opens a 400 by 620 pixel window near the lower-left corner of the rightmost portrait display, with a 6 pixel left margin and 16 pixel bottom margin above the taskbar. If there is no portrait display, it uses the primary display. Dimensions are clamped to the available work area, and coordinates handle mixed display scaling and negative monitor origins.

The separate Windows title bar is removed. Drag the empty space in the app header to move the window; use the small minus and close buttons in that same header. Drag an edge to resize down to 320 by 380. Use the diagonal-arrow button in the top-right to smoothly switch between compact and expanded sizes. The interface switches layouts at a 600 pixel content width. Launching the shortcut again brings the existing window back to its compact launch position instead of starting another instance.

The accent color is `#344b5c`. The timer box has an opaque white background and no glass effect or shadow. There is no activity capture, workspace card, Clockify logo, header clock, breadcrumb, or storage-status footer.

There is no update banner, billable option or recent-entry counter in the interface. Billing flags in existing stored records are preserved.

## Auto tracking

In expanded view, open **Auto tracking** below **Projects** and add a group. Choose a project and enter the executable names, one per line. The group name appears as the time entry description.

On Windows, clockifyREA checks every 10 seconds while it is open, including when minimized. Any listed app running in the same Windows session keeps its group active, including background processes. When several groups match, the current timer continues. If no group is already tracking, the first matching group in the list starts. Manual timers take priority. Stopping an automatic timer pauses its group until all of its listed apps close.

## Data

Existing data remains at `%LOCALAPPDATA%\ClockifyLocal\clockify-local.sqlite3`. Renaming or updating the app does not reset it. The 18 original project names seed only an empty database. Project colors and all existing entries are preserved. The source and seed files in Hermes Sync are separate from the live database. Close the app before copying the database for backup.

While the app is open, the same interface is available at `http://127.0.0.1:8765`. Closing the desktop window stops the server. No cloud sync or Clockify time-history import is performed.

## Development

Install Rust 1.90 or newer (MSVC toolchain), Visual Studio C++ build tools with a Windows SDK, and Microsoft Edge WebView2 Runtime. WebView2 is normally already available on Windows 10/11. The packaged executable requires WebView2 but does not require Rust, Python, Node.js or an internet connection to run.

Run `powershell -ExecutionPolicy Bypass -File .\build_windows.ps1 -Check` to compile the WebAssembly interface, embed it with the HTML/CSS, run formatting/tests/Clippy, and build `dist\clockifyREA.exe`. The script adds the Rust WebAssembly target and downloads the pinned official `wasm-bindgen` CLI into `work\tools`. The first build needs internet access. Dependencies are pinned in `Cargo.lock`; generated browser bindings and build artifacts are ignored by Git. `setup.ps1` continues to install the executable and shortcuts.

After building, run `cargo test --locked -p clockifyREA -p clockify-model` for database, HTTP and desktop geometry tests. Run `smoke_windows.ps1` for an isolated packaged-executable check. GitHub Actions runs these checks on Windows and uploads the executable as an artifact.

For an isolated development server, use `dist\clockifyREA.exe --no-browser --port 8766 --db work\test-data\clockify-local.sqlite3`. `--web-only` opens the interface in the default browser; the default mode opens the frameless desktop window. Closing the desktop window stops its server. Use Ctrl+C to stop a console development server. On non-Windows systems the browser server can be compiled, while native desktop integration is Windows-specific.

The Rust database code opens the original SQLite schema directly. No migration, time-history import or live-data reset is required. Running timers, IDs, colors, clients, archived status and hidden billing flags survive the update. Only an empty projects table receives the original 18 seeds. Reports and CSV exports use all stored entries, including history beyond the old 500-entry limit. Tests use temporary databases and never access the live database.

Source layout: `src/` contains the native server, SQLite and Windows shell; `client/` contains the Rust WebAssembly interface; `shared/` contains typed records and formatting/export helpers; `web/` contains the retained HTML/CSS and generated `pkg/` assets. Build the client before using `cargo run` or native Cargo checks, because its generated assets are embedded at compile time.
