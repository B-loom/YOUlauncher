# Builds YOUlauncher's game engine (engine\, a modified Horizon, LGPL-3.0) for Windows x64 with
# the GNU toolchain, and assembles the folder YOUlauncher imports:
#   <work>\dist\youlauncher-engine-<commit>\ youlauncher-game.exe, youlauncher-prepare.exe,
#   research-lock.json, exporters\, the exporters' Java sources, LICENSE and notices.
# <work> (default D:\Projet\Minecraft\horizon-build) holds the tools and the build output,
# outside the project:
#   tools\mingw64        WinLibs gcc 16.2 (SHA-256 62af32ea…, the archive Horizon's launcher pins)
#   tools\jdk-25*        Eclipse Temurin JDK 25 (SHA-256 from api.adoptium.net)
# Plain build, as engine\docs\forking.md describes for a fork: no Horizon extras.
param([string]$Work = $(if ($env:YOULAUNCHER_ENGINE_WORK) { $env:YOULAUNCHER_ENGINE_WORK } else { 'D:\Projet\Minecraft\horizon-build' }))
$ErrorActionPreference = 'Continue'
$root = Split-Path -Parent $PSScriptRoot
$src = Join-Path $root 'engine'
$jdk = (Get-ChildItem (Join-Path $Work 'tools') -Directory -Filter 'jdk-25*' | Select-Object -First 1).FullName
if (-not $jdk -or -not (Test-Path "$Work\tools\mingw64\bin\gcc.exe")) { Write-Host "Outils manquants dans $Work\tools (gcc WinLibs, JDK 25)"; exit 1 }
$env:PATH = "$Work\tools\mingw64\bin;$jdk\bin;$env:USERPROFILE\.cargo\bin;$env:PATH"
$env:JAVA_HOME = $jdk
$env:CC = 'gcc'; $env:CXX = 'g++'
# The paths of this PC (the user's folder, the project's) never go into the programs: Rust keeps
# the source paths of what it compiles for its error messages.
$env:RUSTFLAGS = "-C target-feature=+crt-static --remap-path-prefix=$env:USERPROFILE=/home --remap-path-prefix=$root=/youlauncher"
$env:CARGO_BUILD_JOBS = '2'
$env:CARGO_TARGET_DIR = Join-Path $Work 'target'
$commit = '5a6fe87d42f87d1792da15f8996004d6e46e6bfe'
# The source has no .git: horizon-mod-host takes the build identity from here.
$env:HORIZON_GAME_BUILD_ID = $commit
Set-Location $src

Write-Host "== cargo build: the game (plain) and the preparer"
cargo build --profile fast --locked -p horizon-game --bin horizon-client --no-default-features --features audio,controllers
if ($LASTEXITCODE -ne 0) { Write-Host "BUILD FAILED (game)"; exit 1 }
cargo build --profile fast --locked -p horizon-prepare --bin horizon-prepare
if ($LASTEXITCODE -ne 0) { Write-Host "BUILD FAILED (prepare)"; exit 1 }
$bin = Join-Path $env:CARGO_TARGET_DIR 'fast'

# The exporters bundle: horizon-prepare compiles it against the pinned jars (engine\.local\minecraft,
# git-ignored, here linked to the ones $Work\horizon\.local holds, imported from a Minecraft folder),
# and reuses its own copy while the exporters' sources and research-lock.json are unchanged. A
# bundle compiled for other sources is refused by the preparer: it is never reused from an older build.
$local = Join-Path $src '.local'
if (-not (Test-Path "$local\minecraft")) {
    if (-not (Test-Path "$Work\horizon\.local\minecraft")) { Write-Host "EXPORTERS FAILED: no pinned jars in $Work\horizon\.local\minecraft"; exit 1 }
    New-Item -ItemType Directory -Force $local | Out-Null
    New-Item -ItemType Junction -Path "$local\minecraft" -Target "$Work\horizon\.local\minecraft" | Out-Null
}
Write-Host "== exporters (javac 25)"
$bundle = (& "$bin\horizon-prepare.exe" compile-exporters --root $src | Select-Object -Last 1)
if ($LASTEXITCODE -ne 0 -or -not (Test-Path (Join-Path $bundle 'manifest.json'))) { Write-Host "EXPORTERS FAILED"; exit 1 }

$out = Join-Path $Work "dist\youlauncher-engine-$($commit.Substring(0, 7))"
if (Test-Path $out) { Remove-Item -Recurse -Force $out }
New-Item -ItemType Directory -Force "$out\exporters" | Out-Null
Copy-Item "$bin\horizon-client.exe" "$out\youlauncher-game.exe"
Copy-Item "$bin\horizon-prepare.exe" "$out\youlauncher-prepare.exe"
Copy-Item (Join-Path $src 'research-lock.json') $out
foreach ($f in 'LICENSE', 'THIRD_PARTY_NOTICES.md', 'NOTICE-YOULAUNCHER.md') { Copy-Item (Join-Path $src $f) $out }
Copy-Item -Recurse (Join-Path $src 'LICENSES') $out
foreach ($part in 'server', 'client', 'manifest.json') { Copy-Item -Recurse (Join-Path $bundle $part) "$out\exporters\" }
$parity = 'mods\horizon\src\test\java\dev\horizonlab\parity'
New-Item -ItemType Directory -Force (Join-Path $out $parity) | Out-Null
Copy-Item (Join-Path $src "$parity\*.java") (Join-Path $out $parity)
[IO.File]::WriteAllText("$out\horizon-build.json", (@{ source = 'YOUlauncher engine'; commit = $commit.Substring(0, 7); built = (Get-Date -Format o); profile = 'fast' } | ConvertTo-Json))
Write-Host "BUILD OK $out"
