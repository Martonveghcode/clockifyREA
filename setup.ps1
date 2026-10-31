param([switch]$NoShortcut, [switch]$EnableStartup)
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $MyInvocation.MyCommand.Path
$built = Join-Path $root 'dist\clockifyREA.exe'
if (-not (Test-Path $built)) {
    & (Join-Path $root 'build_windows.ps1')
    if ($LASTEXITCODE -ne 0 -or -not (Test-Path $built)) { throw 'Executable build failed.' }
}
$installDir = Join-Path $env:LOCALAPPDATA 'Programs\clockifyREA'
New-Item -ItemType Directory -Force -Path $installDir | Out-Null
$installed = Join-Path $installDir 'clockifyREA.exe'
Copy-Item -Force $built $installed
@{source_dir=$root} | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $installDir 'install.json') -Encoding utf8
$shell = New-Object -ComObject WScript.Shell
function Add-AppShortcut([string]$folder) {
    New-Item -ItemType Directory -Force -Path $folder | Out-Null
    $shortcut = $shell.CreateShortcut((Join-Path $folder 'clockifyREA.lnk'))
    $shortcut.TargetPath = $installed
    $shortcut.WorkingDirectory = $installDir
    $shortcut.Description = 'clockifyREA time tracker'
    $shortcut.IconLocation = "$installed,0"
    $shortcut.Save()
}
if (-not $NoShortcut) {
    $desktop = [Environment]::GetFolderPath('Desktop')
    Add-AppShortcut $desktop
    Add-AppShortcut ([Environment]::GetFolderPath('Programs'))
    $oldShortcut = Join-Path $desktop 'Clockify Local.lnk'
    if (Test-Path -LiteralPath $oldShortcut) {
        $oldTarget = $shell.CreateShortcut($oldShortcut).TargetPath
        if ($oldTarget -eq (Join-Path $env:LOCALAPPDATA 'Programs\ClockifyLocal\ClockifyLocal.exe')) {
            Remove-Item -LiteralPath $oldShortcut
        }
    }
}
if ($EnableStartup) { Add-AppShortcut ([Environment]::GetFolderPath('Startup')) }
Write-Host "Installed: $installed"
Write-Host 'Launch from the desktop shortcut or run the executable.'
Write-Host 'For browser reports, open http://127.0.0.1:8765 while the app is running.'
Write-Host 'Data is stored at %LOCALAPPDATA%\ClockifyLocal\clockify-local.sqlite3.'
if ($EnableStartup) { Write-Host 'Automatic launch at Windows sign-in is enabled.' }
