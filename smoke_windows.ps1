$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $MyInvocation.MyCommand.Path
$exe = Join-Path $root 'dist\clockifyREA.exe'
if (-not (Test-Path $exe)) { throw 'Build the executable first.' }
$originalLocalAppData = $env:LOCALAPPDATA
try {
    $env:LOCALAPPDATA = Join-Path $root 'work\smoke-data'
    $process = Start-Process -FilePath $exe -ArgumentList @('--no-browser','--port','8768') -WindowStyle Hidden -PassThru
} finally { $env:LOCALAPPDATA = $originalLocalAppData }
try {
    $ok = $false
    for ($i = 0; $i -lt 30; $i++) {
        Start-Sleep -Seconds 1
        try {
            $state = Invoke-RestMethod 'http://127.0.0.1:8768/api/state' -TimeoutSec 2
            if ($state.projects.Count -ne 18 -or $state.entries.Count -ne 0) {
                throw "Unexpected initial data: $($state.projects.Count) projects, $($state.entries.Count) entries."
            }
            $ok = $true
            Write-Host "EXE smoke test passed: $($state.projects.Count) projects, $($state.entries.Count) entries."
            break
        } catch {
            if ($i -eq 29) { throw }
        }
    }
    if (-not $ok) { throw 'Executable did not start its localhost server.' }
} finally {
    if ($process -and -not $process.HasExited) { taskkill /T /F /PID $process.Id | Out-Null }
}
