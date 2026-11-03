param([switch]$Check)
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $MyInvocation.MyCommand.Path
$cargoBin = Join-Path $env:USERPROFILE '.cargo\bin'
if (Test-Path -LiteralPath $cargoBin) { $env:PATH = "$cargoBin;$env:PATH" }
if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
    throw 'Install Rust 1.90 or newer with the MSVC toolchain and Visual Studio C++ build tools, then rerun this script.'
}
Push-Location $root
try {
    & rustup target add wasm32-unknown-unknown
    if ($LASTEXITCODE -ne 0) { throw 'Could not install the Rust WebAssembly target.' }
    $bindgenVersion = '0.2.105' # Must match client/Cargo.toml and Cargo.lock.
    $tools = Join-Path $root 'work\tools'
    $bindgen = Join-Path $tools "wasm-bindgen-$bindgenVersion-x86_64-pc-windows-msvc\wasm-bindgen.exe"
    if (-not (Test-Path -LiteralPath $bindgen)) {
        New-Item -ItemType Directory -Force -Path $tools | Out-Null
        $archive = Join-Path $tools "wasm-bindgen-$bindgenVersion.tar.gz"
        Invoke-WebRequest -UseBasicParsing -Uri "https://github.com/wasm-bindgen/wasm-bindgen/releases/download/$bindgenVersion/wasm-bindgen-$bindgenVersion-x86_64-pc-windows-msvc.tar.gz" -OutFile $archive
        & tar -xzf $archive -C $tools
        if ($LASTEXITCODE -ne 0 -or -not (Test-Path -LiteralPath $bindgen)) { throw 'Could not extract wasm-bindgen.' }
    }
    & cargo build --locked -p clockify-client --target wasm32-unknown-unknown --release
    if ($LASTEXITCODE -ne 0) { throw 'Rust interface build failed.' }
    & $bindgen --target web --no-typescript --out-dir (Join-Path $root 'web\pkg') (Join-Path $root 'target\wasm32-unknown-unknown\release\clockify_client.wasm')
    if ($LASTEXITCODE -ne 0) { throw 'WebAssembly bindings generation failed.' }
    if ($Check) {
        & cargo fmt --all -- --check
        if ($LASTEXITCODE -ne 0) { throw 'Rust formatting check failed.' }
        & cargo test --locked -p clockifyREA -p clockify-model
        if ($LASTEXITCODE -ne 0) { throw 'Rust tests failed.' }
        & cargo clippy --locked -p clockifyREA -p clockify-model --all-targets -- -D warnings
        if ($LASTEXITCODE -ne 0) { throw 'Native Rust lint check failed.' }
        & cargo clippy --locked -p clockify-client --target wasm32-unknown-unknown -- -D warnings
        if ($LASTEXITCODE -ne 0) { throw 'WebAssembly Rust lint check failed.' }
    }
    & cargo build --locked -p clockifyREA --release
    if ($LASTEXITCODE -ne 0) { throw 'Windows executable build failed.' }
    New-Item -ItemType Directory -Force -Path (Join-Path $root 'dist') | Out-Null
    Copy-Item -LiteralPath (Join-Path $root 'target\release\clockifyREA.exe') -Destination (Join-Path $root 'dist\clockifyREA.exe') -Force
} finally { Pop-Location }
Write-Host "Built: $(Join-Path $root 'dist\clockifyREA.exe')"
