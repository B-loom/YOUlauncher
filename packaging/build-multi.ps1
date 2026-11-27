# Builds the Rust multiplayer client (engine-multi\, Leafish, MIT / Apache-2.0) and the Rust 1.19.2
# solo world server (engine-server\, on Valence, MIT), and puts them next to YOUlauncher.exe as
# target\release\youlauncher-multi.exe and youlauncher-world.exe, where the launcher and the client
# look for them.
$ErrorActionPreference = 'Continue'
$root = Split-Path -Parent $PSScriptRoot
$out = Join-Path $root 'target\release'
New-Item -ItemType Directory -Force $out | Out-Null

Set-Location (Join-Path $root 'engine-multi')
cargo build --release --locked
if ($LASTEXITCODE -ne 0) { Write-Host "BUILD FAILED (client)"; exit 1 }
Copy-Item 'target\release\leafish.exe' (Join-Path $out 'youlauncher-multi.exe') -Force -ErrorAction Stop

Set-Location (Join-Path $root 'engine-server')
cargo build --release
if ($LASTEXITCODE -ne 0) { Write-Host "BUILD FAILED (world)"; exit 1 }
Copy-Item 'target\release\youlauncher-world.exe' (Join-Path $out 'youlauncher-world.exe') -Force -ErrorAction Stop

Write-Host "BUILD OK $out\youlauncher-multi.exe $out\youlauncher-world.exe"
