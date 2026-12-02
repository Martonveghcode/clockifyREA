$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $MyInvocation.MyCommand.Path
$exe = Join-Path $root 'dist\ClockR.exe'
if (-not (Test-Path $exe)) { throw 'Build the executable first.' }
if ((Get-Item -LiteralPath $exe).VersionInfo.ProductName -cne 'ClockR') {
    throw 'The packaged executable must be named ClockR in Windows.'
}
$smokeDir = Join-Path $root ('work\smoke-' + [Guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Force -Path $smokeDir | Out-Null
$smokeDb = Join-Path $smokeDir 'clockify-local.sqlite3'
$process = Start-Process -FilePath $exe -ArgumentList @('--no-browser','--port','8768','--db',('"' + $smokeDb + '"')) -WindowStyle Hidden -PassThru
try {
    $ok = $false
    for ($i = 0; $i -lt 30; $i++) {
        Start-Sleep -Seconds 1
        try {
            $state = Invoke-RestMethod 'http://127.0.0.1:8768/api/state' -TimeoutSec 2
            if ($state.projects.Count -ne 1 -or $state.projects[0].name -ne 'General' -or $state.entries.Count -ne 0) {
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
    if ((Invoke-RestMethod 'http://127.0.0.1:8768/api/health' -TimeoutSec 2).app -cne 'ClockR') {
        throw 'The running app did not identify itself as ClockR.'
    }
    $headers = @{'X-Clockify-Local'='1'}
    $timer = Invoke-RestMethod 'http://127.0.0.1:8768/api/timer/start' -Method Post -Headers $headers -ContentType 'application/json' -Body '{"description":"Packaged Rust smoke test"}'
    $state = Invoke-RestMethod 'http://127.0.0.1:8768/api/state'
    if ($state.entries.Count -ne 1 -or $null -ne $state.entries[0].end_utc) { throw 'Packaged timer did not start.' }
    Invoke-RestMethod "http://127.0.0.1:8768/api/entries/$($timer.id)" -Method Put -Headers $headers -ContentType 'application/json' -Body '{"description":"Updated packaged timer"}' | Out-Null
    $projectId = $state.projects[0].id
    $prepare = @{id=$timer.id} | ConvertTo-Json -Compress
    Invoke-RestMethod 'http://127.0.0.1:8768/api/timer/prepare-stop' -Method Post -Headers $headers -ContentType 'application/json' -Body $prepare | Out-Null
    $pending = (Invoke-RestMethod 'http://127.0.0.1:8768/api/state').entries[0]
    if (-not $pending.pending_stop_utc -or $pending.end_utc) { throw 'Packaged timer did not wait for a project.' }
    $finish = @{id=$timer.id; project_id=$projectId} | ConvertTo-Json -Compress
    Invoke-RestMethod 'http://127.0.0.1:8768/api/timer/stop' -Method Post -Headers $headers -ContentType 'application/json' -Body $finish | Out-Null
    $state = Invoke-RestMethod 'http://127.0.0.1:8768/api/state'
    if ($state.entries[0].description -ne 'Updated packaged timer' -or $state.entries[0].end_utc -ne $pending.pending_stop_utc -or $state.entries[0].project_id -ne $projectId) { throw 'Packaged timer did not save the selected project and original stop time.' }
    $wasm = Invoke-WebRequest -UseBasicParsing 'http://127.0.0.1:8768/pkg/clockify_client_bg.wasm'
    if ($wasm.Headers['Content-Type'] -notmatch 'application/wasm' -or $wasm.RawContentLength -lt 1000) { throw 'Embedded WebAssembly interface is missing.' }
    Write-Host 'Packaged timer lifecycle and embedded WebAssembly smoke tests passed.'
} finally {
    if ($process -and -not $process.HasExited) { Stop-Process -Id $process.Id -Force }
}
