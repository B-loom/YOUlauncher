# Builds YOUlauncher in release mode and prepares dist\YOUlauncher-portable-<version>\ :
# YOUlauncher.exe, youlauncher-189.exe, portable.txt (data stays beside the exe), README and LICENSE, then a zip.
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

# cargo reports progress on stderr, which Windows PowerShell would turn into errors under 'Stop'.
$ErrorActionPreference = 'Continue'
cargo build --release
if ($LASTEXITCODE -ne 0) { throw "La compilation a échoué" }
$ErrorActionPreference = 'Stop'

$version = (Select-String -Path "$root\Cargo.toml" -Pattern '^version = "(.+)"').Matches[0].Groups[1].Value
$out = Join-Path $root "dist\YOUlauncher-portable-$version"
if (Test-Path $out) { Remove-Item -Recurse -Force $out }
New-Item -ItemType Directory -Force $out | Out-Null

Copy-Item "$root\target\release\YOUlauncher.exe" $out
# The Rust 1.8.9 engine is found next to YOUlauncher.exe.
Copy-Item "$root\target\release\youlauncher-189.exe" $out
# The Rust multiplayer client (engine-multi, packaging\build-multi.ps1) and its licenses.
if (Test-Path "$root\target\release\youlauncher-multi.exe") {
    Copy-Item "$root\target\release\youlauncher-multi.exe" $out
    New-Item -ItemType Directory -Force "$out\licences\leafish" | Out-Null
    Copy-Item "$root\engine-multi\LICENSE-MIT", "$root\engine-multi\LICENSE-APACHE", "$root\engine-multi\NOTICE-YOULAUNCHER.md" "$out\licences\leafish"
    # The Rust 1.19.2 solo world server (engine-server, on Valence) and its license.
    if (Test-Path "$root\target\release\youlauncher-world.exe") {
        Copy-Item "$root\target\release\youlauncher-world.exe" $out
        New-Item -ItemType Directory -Force "$out\licences\valence" | Out-Null
        Copy-Item "$root\engine-server\valence\LICENSE.txt", "$root\engine-server\NOTICE-YOULAUNCHER.md" "$out\licences\valence"
    }
} else { Write-Warning "youlauncher-multi.exe absent : lance packaging\build-multi.ps1" }
# RustCraft (packaging\build-rustcraft.ps1): its folder, which holds its LICENSE. Its license
# allows sharing a modified build only with its source public (the youlauncher-fixes branch).
if (Test-Path "$root\target\release\rustcraft\rustcraft.exe") {
    Copy-Item -Recurse "$root\target\release\rustcraft" "$out\rustcraft"
    Write-Warning "RustCraft inclus : avant de partager ce zip, publie le code de la branche youlauncher-fixes (licence RustCraft)."
} else { Write-Warning "RustCraft absent : lance packaging\build-rustcraft.ps1" }
Copy-Item "$root\README.md", "$root\LICENSE", "$root\CHANGELOG.md" $out
Set-Content -Path (Join-Path $out 'portable.txt') -Value 'Ce fichier active le mode portable : les données de YOUlauncher sont rangées dans le dossier data\ à côté de YOUlauncher.exe.' -Encoding utf8

$zip = "$out.zip"
if (Test-Path $zip) { Remove-Item -Force $zip }
Compress-Archive -Path "$out\*" -DestinationPath $zip
Write-Host "Version portable prête : $zip"
