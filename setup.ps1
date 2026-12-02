param(
    [switch]$NoShortcut,
    [switch]$EnableStartup,
    [string]$InstallDirectory = (Join-Path ([Environment]::GetFolderPath('Desktop')) 'Projects\ClockR')
)
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $MyInvocation.MyCommand.Path
$built = Join-Path $root 'dist\ClockR.exe'
if (-not (Test-Path $built)) {
    & (Join-Path $root 'build_windows.ps1')
    if ($LASTEXITCODE -ne 0 -or -not (Test-Path $built)) { throw 'Executable build failed.' }
}
$sourceIcon = Join-Path $root 'assets\ClockR.ico'
if (-not (Test-Path -LiteralPath $sourceIcon)) { throw 'The app icon is missing.' }
$installDir = [IO.Path]::GetFullPath($InstallDirectory)
New-Item -ItemType Directory -Force -Path $installDir | Out-Null
$installed = Join-Path $installDir 'ClockR.exe'
$appVersion = (Get-Content -LiteralPath (Join-Path $root 'version.json') -Raw | ConvertFrom-Json).version
$installedIcon = Join-Path $installDir "ClockR-$appVersion.ico"
Copy-Item -Force $built $installed
Copy-Item -Force $sourceIcon $installedIcon
@{source_dir=$root} | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $installDir 'install.json') -Encoding utf8
$shell = New-Object -ComObject WScript.Shell
function Add-AppShortcut([string]$folder) {
    New-Item -ItemType Directory -Force -Path $folder | Out-Null
    $shortcut = $shell.CreateShortcut((Join-Path $folder 'ClockR.lnk'))
    $shortcut.TargetPath = $installed
    $shortcut.WorkingDirectory = $installDir
    $shortcut.Description = 'ClockR time tracker'
    $shortcut.IconLocation = "$installedIcon,0"
    $shortcut.Save()
}
function Get-LegacyShortcut([string]$folder) {
    $path = Join-Path $folder 'clockifyREA.lnk'
    if (Test-Path -LiteralPath $path) {
        $target = $shell.CreateShortcut($path).TargetPath
        if ([IO.Path]::GetFileName($target) -ieq 'clockifyREA.exe') { return $path }
    }
}
if (-not $NoShortcut) {
    $desktop = [Environment]::GetFolderPath('Desktop')
    foreach ($folder in @($desktop, [Environment]::GetFolderPath('Programs'))) {
        Add-AppShortcut $folder
        $legacy = Get-LegacyShortcut $folder
        if ($legacy) { Remove-Item -LiteralPath $legacy }
    }
    $oldShortcut = Join-Path $desktop 'Clockify Local.lnk'
    if (Test-Path -LiteralPath $oldShortcut) {
        $oldTarget = $shell.CreateShortcut($oldShortcut).TargetPath
        if ($oldTarget -eq (Join-Path $env:LOCALAPPDATA 'Programs\ClockifyLocal\ClockifyLocal.exe')) {
            Remove-Item -LiteralPath $oldShortcut
        }
    }
}
$startupFolder = [Environment]::GetFolderPath('Startup')
$legacyStartup = Get-LegacyShortcut $startupFolder
if ($EnableStartup -or $legacyStartup -or (Test-Path -LiteralPath (Join-Path $startupFolder 'ClockR.lnk'))) {
    Add-AppShortcut $startupFolder
    if ($legacyStartup) { Remove-Item -LiteralPath $legacyStartup }
}
Write-Host "Installed: $installed"
Write-Host 'Launch from the desktop shortcut or run the executable.'
Write-Host 'For browser reports, open http://127.0.0.1:8765 while the app is running.'
Write-Host 'Data is stored at %LOCALAPPDATA%\ClockifyLocal\clockify-local.sqlite3.'
if ($EnableStartup) { Write-Host 'Automatic launch at Windows sign-in is enabled.' }
