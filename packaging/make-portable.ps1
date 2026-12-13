# Builds YOUlauncher in release mode and prepares dist\YOUlauncher-portable-<version>\ :
# YOUlauncher.exe, the official launcher's bridge, the logo, portable.txt (data stays beside the exe), README and LICENSE, then a zip.
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

# cargo reports progress on stderr, which Windows PowerShell would turn into errors under 'Stop'.
$ErrorActionPreference = 'Continue'
# The paths of this PC (the user's folder, the project's) never go into the programs.
$env:RUSTFLAGS = "--remap-path-prefix=$env:USERPROFILE=/home --remap-path-prefix=$(Split-Path -Parent $PSScriptRoot)=/youlauncher"
cargo build --release
if ($LASTEXITCODE -ne 0) { throw "La compilation a échoué" }
$ErrorActionPreference = 'Stop'

$version = (Select-String -Path "$root\Cargo.toml" -Pattern '^version = "(.+)"').Matches[0].Groups[1].Value
$final = Join-Path $root "dist\YOUlauncher-portable-$version"
# Built apart, then copied over $final: a portable copy played from $final keeps its data\
# (instances, worlds), only its programs and the bundled engine are replaced.
$out = Join-Path $root "dist\.portable-staging"
if (Test-Path $out) { Remove-Item -Recurse -Force $out }
New-Item -ItemType Directory -Force $out | Out-Null

Copy-Item "$root\target\release\YOUlauncher.exe" $out
# The official launcher's "Java" for the "YOUlauncher Rust 26.3" installation (Comptes page).
Copy-Item "$root\target\release\youlauncher-java-bridge.exe" $out
# The logo, for the installer's shortcuts.
Copy-Item "$root\assets\icons\youlauncher.ico" $out
# The Rust 26.3 engine (packaging\build-engine.ps1's output) in engine\ beside the exe: YOUlauncher
# installs it into its data folder at start (horizon::install_bundled) and moves the Rust 26.3
# instances of an older engine to it, then removes this copy.
$work = if ($env:YOULAUNCHER_ENGINE_WORK) { $env:YOULAUNCHER_ENGINE_WORK } else { 'D:\Projet\Minecraft\horizon-build' }
# The newest build: older ones (another commit) stay in dist\ and sort first by name.
$engine = Get-ChildItem (Join-Path $work 'dist') -Directory -Filter 'youlauncher-engine-*' -ErrorAction SilentlyContinue | Sort-Object LastWriteTime -Descending | Select-Object -First 1
if ($engine) {
    $bundled = Join-Path $out "engine\$($engine.Name)"
    New-Item -ItemType Directory -Force $bundled | Out-Null
    Copy-Item -Recurse "$($engine.FullName)\*" $bundled
} else { Write-Warning "Moteur 26.3 absent : lance packaging\build-engine.ps1" }
Copy-Item "$root\README.md", "$root\LICENSE", "$root\CHANGELOG.md" $out
Set-Content -Path (Join-Path $out 'portable.txt') -Value 'Ce fichier active le mode portable : les données de YOUlauncher sont rangées dans le dossier data\ à côté de YOUlauncher.exe.' -Encoding utf8

$zip = "$final.zip"
if (Test-Path $zip) { Remove-Item -Force $zip }
Compress-Archive -Path "$out\*" -DestinationPath $zip
New-Item -ItemType Directory -Force $final | Out-Null
Copy-Item -Recurse -Force "$out\*" $final
Remove-Item -Recurse -Force $out
Write-Host "Version portable prête : $zip (dossier $final mis à jour, son data\ gardé)"
