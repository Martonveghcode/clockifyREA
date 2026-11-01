param([string]$Python = 'C:\Users\marto\AppData\Local\Programs\Python\Python311\python.exe')
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $MyInvocation.MyCommand.Path
$buildRoot = Join-Path $root 'work\build'
$venv = Join-Path $root 'work\build-env'
$venvPython = Join-Path $venv 'Scripts\python.exe'
if (-not (Test-Path $venvPython)) {
    New-Item -ItemType Directory -Force -Path $buildRoot | Out-Null
    & $Python -m venv $venv
    if ($LASTEXITCODE -ne 0) { throw 'Could not create Python build environment.' }
}
& $venvPython -m pip install --disable-pip-version-check 'pyinstaller==6.21.0' 'pywebview==6.0'
if ($LASTEXITCODE -ne 0) { throw 'Dependency installation failed.' }
& $venvPython -m PyInstaller --noconfirm --clean --onefile --windowed `
    --name clockifyREA `
    --icon (Join-Path $root 'assets\clockifyREA.ico') `
    --distpath (Join-Path $root 'dist') `
    --workpath (Join-Path $buildRoot 'work') `
    --specpath $buildRoot `
    --add-data ("{0};web" -f (Join-Path $root 'web')) `
    --add-data ("{0};." -f (Join-Path $root 'projects.seed.json')) `
    --add-data ("{0};." -f (Join-Path $root 'version.json')) `
    --collect-all webview `
    (Join-Path $root 'app.py')
if ($LASTEXITCODE -ne 0) { throw 'Windows executable build failed.' }
Write-Host "Built: $(Join-Path $root 'dist\clockifyREA.exe')"
