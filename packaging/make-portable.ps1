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
$final = Join-Path $root "dist\YOUlauncher-portable-$version"
# Built apart, then copied over $final: a portable copy played from $final keeps its data\
# (instances, worlds), only its programs and the bundled engine are replaced.
$out = Join-Path $root "dist\.portable-staging"
if (Test-Path $out) { Remove-Item -Recurse -Force $out }
New-Item -ItemType Directory -Force $out | Out-Null

Copy-Item "$root\target\release\YOUlauncher.exe" $out
# The Rust 1.8.9 engine is found next to YOUlauncher.exe.
Copy-Item "$root\target\release\youlauncher-189.exe" $out
# The official launcher's "Java" for the "YOUlauncher Rust 26.3" installation (Comptes page).
Copy-Item "$root\target\release\youlauncher-java-bridge.exe" $out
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
if ($env:YOULAUNCHER_NO_RUSTCRAFT) {
    # A public release (packaging\release.ps1): RustCraft's licence lets a modified build be shared
    # only with its source public; players build it themselves (packaging\build-rustcraft.ps1).
    Write-Host "RustCraft laissé hors de cette version (YOULAUNCHER_NO_RUSTCRAFT)."
} elseif (Test-Path "$root\target\release\rustcraft\rustcraft.exe") {
    Copy-Item -Recurse "$root\target\release\rustcraft" "$out\rustcraft"
    Write-Warning "RustCraft inclus : avant de partager ce zip, publie le code de la branche youlauncher-fixes (licence RustCraft)."
} else { Write-Warning "RustCraft absent : lance packaging\build-rustcraft.ps1" }
# The Rust 26.3 engine (packaging\build-engine.ps1's output), already installed in the portable data
# folder, so the Rust 26.3 engine is there on the first start.
$work = if ($env:YOULAUNCHER_ENGINE_WORK) { $env:YOULAUNCHER_ENGINE_WORK } else { 'D:\Projet\Minecraft\horizon-build' }
$engine = Get-ChildItem (Join-Path $work 'dist') -Directory -Filter 'youlauncher-engine-*' -ErrorAction SilentlyContinue | Select-Object -First 1
if ($engine) {
    $builds = Join-Path $out "data\horizon\builds\$($engine.Name)"
    New-Item -ItemType Directory -Force $builds | Out-Null
    Copy-Item -Recurse "$($engine.FullName)\*" $builds
    $commit = (Get-Content (Join-Path $engine.FullName 'horizon-build.json') -Raw | ConvertFrom-Json).commit
    $meta = [ordered]@{ minecraft = '26.3'; origin = [ordered]@{ kind = 'local'; commit = $commit }; java_major = 25; installed_at = [int][double]::Parse((Get-Date -UFormat %s)) }
    [IO.File]::WriteAllText((Join-Path $builds 'youlauncher-build.json'), ($meta | ConvertTo-Json))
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
