# clockifyREA

A local Windows time tracker with timer, manual entries, project management, reports and CSV export. Version 3 ports the server, database operations, desktop window and interface logic to Rust. The interface compiles to WebAssembly and retains the existing HTML/CSS design. A small JavaScript loader and generated `wasm-bindgen` browser bindings are required to run WebAssembly; there is no handwritten JavaScript application or Python runtime.

## Install or update

Run `powershell -ExecutionPolicy Bypass -File .\setup.ps1 -EnableStartup` to install the packaged app, create desktop and Start-menu shortcuts, and launch it automatically when signing in to Windows. Omit `-EnableStartup` on later updates to leave the current startup preference unchanged.

The executable installs to `Projects\clockifyREA\clockifyREA.exe` under the Windows Desktop folder. Desktop, Start-menu, and Startup entries are shortcuts pointing to that executable; the full executable stays inside Projects. Pass `-InstallDirectory` to choose another installation folder. Existing Startup shortcuts are repointed during updates. Remove the Startup shortcut to disable automatic launch.

The supplied transparent red R logo is embedded in the executable for Windows and the taskbar. Shortcuts use `clockifyREA-<version>.ico` alongside the executable so Windows refreshes the icon when it changes. The original PNG and the Windows icon are kept in `assets/`.

## Voice descriptions

**Add time manually** and **Save time** start recording from the Windows default microphone as soon as the form opens. Click **Save** to stop recording and queue the transcript. Use the microphone button to stop early, or clear **Record automatically** in either form to control recording manually in both forms. Manually started clips stop after 10 seconds. The transcript fills in the description when ready and appends to any text you typed.

Recordings are queued locally as soon as they stop. Closing the window to the system tray stops the microphone and allows transcription to continue. If a form already has a recorded draft, opening it again keeps that draft until you save, remove, or replace it. Choosing **Cancel** on a manual entry discards its draft. A full quit leaves unfinished recordings in the local queue for the next launch. Use **Retry** next to a failed transcription to try again.

Expand the window and open **Settings** below **Auto tracking** to configure the transcription provider. Choose the full path to an FFmpeg executable with the Whisper filter and a local multilingual GGML model file. Leave the paths blank to use the FFmpeg executable on PATH and detect the school recording assistant's `ggml-medium.bin` under `Desktop\misc\audio transcription\models`, including on the redirected desktop. Choose **Detect automatically** for English and Spanish dictation, or select one language explicitly. Settings apply to the next transcription. Audio is removed from the queue after successful transcription.

The packaged app uses your local FFmpeg and Whisper model files. Automatic settings also honor `CLOCKIFY_FFMPEG`, `CLOCKIFY_WHISPER_MODEL`, and `CLOCKIFY_WHISPER_CPU` if set.

## Compact and expanded views

Every manual or startup launch opens a 400 by 620 pixel window near the lower-left corner of the rightmost portrait display, with a 6 pixel left margin and 16 pixel bottom margin above the taskbar. If there is no portrait display, it uses the primary display. Dimensions are clamped to the available work area, and coordinates handle mixed display scaling and negative monitor origins.

Drag the empty space in the app header to move the window. Drag an edge to resize down to 320 by 380, or use the diagonal-arrow button to switch between compact and expanded sizes. The minus button minimizes to the taskbar. The X closes the interface to the Windows system tray and releases its WebView while manual timers and auto tracking continue. Click the red R in the tray to reopen the window, or right-click it and choose **Quit clockifyREA** to exit. The icon may be under the taskbar's hidden icons arrow.

The accent color is `#344b5c`. The timer box has an opaque white background and no glass effect or shadow. There is no activity capture, workspace card, Clockify logo, header clock, breadcrumb, or storage-status footer.

There is no update banner, billable option or recent-entry counter in the interface. Billing flags in existing stored records are preserved.

## Auto tracking

In expanded view, open **Auto tracking** below **Projects** and add a group. Choose a project and enter executable names, Opera GX website prefixes, or both, one per line. A group matches when any rule matches. The group name becomes the time entry description.

Enter a domain such as `example.com` to track that host or a prefix such as `example.com/projects/` to track URLs beginning with that path. ClockifyREA checks every 10 seconds, including in the tray. Executable rules include background processes in the same Windows session. Website rules check the selected tab while Opera GX is in the foreground.

When several groups match, the current automatic timer continues. If no group is tracking, the first matching group starts. Manual timers take priority. Stopping an automatic timer pauses its group until the listed apps close and Opera GX leaves the matching page, as applicable to the group's rules.

## Data

Existing data remains at `%LOCALAPPDATA%\ClockifyLocal\clockify-local.sqlite3`. Renaming or updating the app does not reset it. The 18 original project names seed only an empty database. Project colors and all existing entries are preserved. The source and seed files in Hermes Sync are separate from the live database. Quit the app from the tray before copying the database for backup.

While the app is running, including in the tray, the same interface is available at `http://127.0.0.1:8765`. No cloud sync or Clockify time-history import is performed.

## Development

Install Rust 1.90 or newer (MSVC toolchain), Visual Studio C++ build tools with a Windows SDK, and Microsoft Edge WebView2 Runtime. WebView2 is normally already available on Windows 10/11. The packaged executable requires WebView2 but does not require Rust, Python, Node.js or an internet connection to run.

Run `powershell -ExecutionPolicy Bypass -File .\build_windows.ps1 -Check` to compile the WebAssembly interface, embed it with the HTML/CSS, run formatting/tests/Clippy, and build `dist\clockifyREA.exe`. The script adds the Rust WebAssembly target and downloads the pinned official `wasm-bindgen` CLI into `work\tools`. The first build needs internet access. Dependencies are pinned in `Cargo.lock`; generated browser bindings and build artifacts are ignored by Git. `setup.ps1` continues to install the executable and shortcuts.

After building, run `cargo test --locked -p clockifyREA -p clockify-model` for database, HTTP and desktop geometry tests. Run `smoke_windows.ps1` for an isolated packaged-executable check. GitHub Actions runs these checks on Windows and uploads the executable as an artifact.

For an isolated development server, use `dist\clockifyREA.exe --no-browser --port 8766 --db work\test-data\clockify-local.sqlite3`. `--web-only` opens the interface in the default browser. The default mode opens the frameless desktop window. Use Ctrl+C to stop a console development server. On non-Windows systems the browser server can be compiled, while native desktop integration is Windows-specific.

The Rust database code opens existing SQLite data and applies schema updates automatically. Running timers, IDs, colors, clients, archived status and hidden billing flags survive the update. Only an empty projects table receives the original 18 seeds. Reports and CSV exports use all stored entries, including history beyond the old 500-entry limit. Tests use temporary databases and never access the live database.

Source layout: `src/` contains the native server, SQLite and Windows shell; `client/` contains the Rust WebAssembly interface; `shared/` contains typed records and formatting/export helpers; `web/` contains the retained HTML/CSS and generated `pkg/` assets. Build the client before using `cargo run` or native Cargo checks, because its generated assets are embedded at compile time.
