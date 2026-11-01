# clockifyREA

A local Windows time tracker with timer, manual entries, project management, reports and CSV export.

## Install or update

Run `powershell -ExecutionPolicy Bypass -File .\setup.ps1 -EnableStartup` to install the packaged app, create desktop and Start-menu shortcuts, and launch it automatically when signing in to Windows. Omit `-EnableStartup` on later updates to leave the current startup preference unchanged.

The executable installs to `Projects\clockifyREA\clockifyREA.exe` under the Windows Desktop folder. Desktop, Start-menu, and Startup entries are shortcuts pointing to that executable; the full executable stays inside Projects. Pass `-InstallDirectory` to choose another installation folder. Existing Startup shortcuts are repointed during updates. Remove the Startup shortcut to disable automatic launch.

The supplied transparent red R logo is embedded in the executable for Windows and the taskbar. Shortcuts use `clockifyREA-<version>.ico` alongside the executable so Windows refreshes the icon when it changes. The original PNG and the Windows icon are kept in `assets/`.

## Compact and expanded views

Every manual or startup launch opens a 400 by 620 pixel window near the lower-left corner of the rightmost portrait display, with a 6 pixel left margin and 16 pixel bottom margin above the taskbar. If there is no portrait display, it uses the primary display. Dimensions are clamped to the available work area, and coordinates handle mixed display scaling and negative monitor origins.

The separate Windows title bar is removed. Drag the empty space in the app header to move the window; use the small minus and close buttons in that same header. Drag an edge to resize down to 320 by 380. Use the diagonal-arrow button in the top-right to smoothly switch between compact and expanded sizes. The interface switches layouts at a 600 pixel content width. Launching the shortcut again brings the existing window back to its compact launch position instead of starting another instance.

The accent color is `#344b5c`. The timer box has an opaque white background and no glass effect or shadow. There is no auto-tracker, activity capture, workspace card, Clockify logo, header clock, breadcrumb, or storage-status footer.

There is no update banner, billable option or recent-entry counter in the interface. Billing flags in existing stored records are preserved.

## Data

Existing data remains at `%LOCALAPPDATA%\ClockifyLocal\clockify-local.sqlite3`. Renaming or updating the app does not reset it. The 18 original project names seed only an empty database. Project colors and all existing entries are preserved. The source and seed files in Hermes Sync are separate from the live database. Close the app before copying the database for backup.

While the app is open, the same interface is available at `http://127.0.0.1:8765`. Closing the desktop window stops the server. No cloud sync or Clockify time-history import is performed.

## Development

`build_windows.ps1` builds `dist\clockifyREA.exe` with Python 3.11, PyInstaller 6.21.0 and pywebview 6.0. Build dependencies and temporary files are in `work`. Run `python -m unittest discover -s tests -v` for backend and launch-position checks. `python app.py --no-browser --port 8766` starts a test backend; set `LOCALAPPDATA` to an isolated test folder before testing writes.

The pre-update executable, source and a consistent SQLite backup are in `work\backup-before-clockifyREA`.
