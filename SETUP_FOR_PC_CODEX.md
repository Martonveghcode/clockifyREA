# PC setup

Run `powershell -ExecutionPolicy Bypass -File .\setup.ps1 -EnableStartup`.

The app is named clockifyREA. Its executable and icon are installed inside `Desktop\Projects\clockifyREA`; the desktop item is a shortcut. Desktop, Start-menu and current-user Windows Startup shortcuts launch that same executable. Every launch uses the compact size and the lower-left corner of the portrait display. The top-right diagonal-arrow button animates between compact and expanded views; window-edge resizing is also supported.

Keep the database at `%LOCALAPPDATA%\ClockifyLocal\clockify-local.sqlite3`; preserve it across updates. Do not import Clockify history or add the saved API key. No auto-tracker is present.

Build with `build_windows.ps1 -Check` if `dist\clockifyREA.exe` is missing. Version 3 uses Rust and a WebAssembly interface, with Edge WebView2 for the desktop window. Rust/MSVC and C++ build tools are needed only for building. The interface has no update banner. Test with `--db work\test-data\clockify-local.sqlite3` to avoid touching live records.
