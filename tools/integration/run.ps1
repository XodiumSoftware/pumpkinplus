# Integration smoke harness (Windows): boots a pinned Pumpkin server with the
# release plugin and asserts it loads, writes its default config, and logs no errors.
#
# Mirrors run.sh for the Windows host. Run from the repository root: `just integration`.
# Requires a release WASM built with `just build`.

$ErrorActionPreference = "Stop"

$Root = Resolve-Path (Join-Path $PSScriptRoot "../..")
$Manifest = Join-Path $Root "tools/integration/server.toml"
$Work = Join-Path $Root "target/integration"
$Logs = Join-Path $Work "logs"
$PluginName = "pumpkinplus"

function Manifest-Value($Key) {
    $line = Select-String -Path $Manifest -Pattern "^$Key" | Select-Object -First 1
    return ($line.Line -replace '^[^=]*=\s*"?([^"]*)"?.*', '$1')
}

$Tag = Manifest-Value "tag"
$Timeout = [int](Manifest-Value "startup_timeout_secs")

# Windows x64 asset.
$Asset = "pumpkin-X64-Windows.exe"
$Wasm = Join-Path $Root "target/wasm32-wasip3/release/$PluginName.wasm"
if (-not (Test-Path $Wasm)) {
    throw "Release WASM not found at $Wasm. Run 'just build' first."
}

if (Test-Path $Work) { Remove-Item -Recurse -Force $Work }
New-Item -ItemType Directory -Force -Path (Join-Path $Work "server/plugins"), $Logs | Out-Null

$EncodedTag = $Tag -replace '\+', '%2B'
$BaseUrl = "https://github.com/Pumpkin-MC/Pumpkin/releases/download/$EncodedTag"
$Cache = Join-Path $Root "target/integration-cache/$Tag"
$CachedBin = Join-Path $Cache $Asset
$ServerBin = Join-Path $Work "server/pumpkin.exe"

if (Test-Path $CachedBin) {
    Write-Host "Using cached Pumpkin $Tag ($Asset)..."
} else {
    Write-Host "Downloading Pumpkin $Tag ($Asset)..."
    New-Item -ItemType Directory -Force -Path $Cache | Out-Null
    $ProgressPreference = "SilentlyContinue"
    Invoke-WebRequest -Uri "$BaseUrl/$Asset" -OutFile "$CachedBin.tmp"
    Move-Item "$CachedBin.tmp" $CachedBin
}
Copy-Item $CachedBin $ServerBin

Copy-Item $Wasm (Join-Path $Work "server/plugins/$PluginName.wasm")

# The headless server cannot confirm permissions interactively.
@"
[plugins.overrides."pumpkinplus"]
allowed_permissions = ["fs.read.data", "fs.write.data"]
"@ | Set-Content -Path (Join-Path $Work "server/pumpkin.toml")

$LogFile = Join-Path $Logs "server.log"
$PreviousProgressPreference = $ProgressPreference
$ProgressPreference = "SilentlyContinue"
Write-Host "Starting server (timeout ${Timeout}s)..."
$proc = Start-Process -FilePath $ServerBin -WorkingDirectory (Join-Path $Work "server") `
    -RedirectStandardOutput $LogFile -RedirectStandardError (Join-Path $Logs "server.err") `
    -PassThru -NoNewWindow
$ProgressPreference = $PreviousProgressPreference

$loaded = $false
for ($i = 0; $i -lt $Timeout; $i++) {
    if ((Test-Path $LogFile) -and (Select-String -Path $LogFile -Pattern "Pumpkin\+ loaded" -Quiet)) {
        $loaded = $true
        break
    }
    if ($proc.HasExited) { break }
    Start-Sleep -Seconds 1
}

if (-not $proc.HasExited) { $proc.Kill() }

function Fail($Msg) {
    Write-Host "FAIL: $Msg" -ForegroundColor Red
    Write-Host "Server log retained at $LogFile"
    if (Test-Path $LogFile) { Get-Content $LogFile -Tail 40 }
    exit 1
}

if (-not $loaded) { Fail "plugin did not report a successful load" }

$Config = Get-ChildItem -Path (Join-Path $Work "server") -Recurse -Filter config.toml |
    Where-Object { $_.FullName -like "*$PluginName*" } | Select-Object -First 1
if (-not $Config) { Fail "default config.toml was not generated" }
if (-not (Select-String -Path $Config.FullName -Pattern "\[condense\]" -Quiet)) {
    Fail "config is missing module sections"
}

if (Select-String -Path $LogFile -Pattern "panic|plugin error|failed to load plugin" -Quiet) {
    Fail "server log contains a panic or plugin load error"
}

Write-Host "PASS: plugin loaded, config generated, no load errors." -ForegroundColor Green
Write-Host "Logs: $LogFile"
