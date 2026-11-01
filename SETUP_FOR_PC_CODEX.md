# PC setup

Run `powershell -ExecutionPolicy Bypass -File .\setup.ps1 -EnableStartup`.

The app is named clockifyREA. Its executable and icon are installed inside `Desktop\Projects\clockifyREA`; the desktop item is a shortcut. Desktop, Start-menu and current-user Windows Startup shortcuts launch that same executable. Every launch uses the compact size and the lower-left corner of the portrait display. The top-right diagonal-arrow button animates between compact and expanded views; window-edge resizing is also supported.

Keep the database at `%LOCALAPPDATA%\ClockifyLocal\clockify-local.sqlite3`; preserve it across updates. Do not import Clockify history or add the saved API key. No auto-tracker is present.

Build with `build_windows.ps1` if `dist\clockifyREA.exe` is missing. The interface has no update banner.
