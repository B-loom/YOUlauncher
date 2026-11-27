# Compile RustCraft (client Minecraft 1.8.9 en Rust, projet tiers sous licence non commerciale)
# depuis son clone et l'installe là où YOUlauncher le cherche : target\release\rustcraft\
# (à côté de YOUlauncher.exe) ou -Out.
#
#   packaging\build-rustcraft.ps1            compile le clone tel qu'il est
#   packaging\build-rustcraft.ps1 -Update    récupère d'abord les nouveautés de RustCraft
#                                            (git fetch + merge de origin/main dans la branche courante)
#
# Chaîne de compilation : Rust GNU (rustup) et WinLibs gcc/cmake/ninja, les mêmes outils que
# packaging\build-engine.ps1 (<Work>\tools\mingw64). Python 3 doit être dans le PATH (shaderc).
# Le dossier produit ne contient aucun fichier de Mojang : seulement rustcraft.exe et les
# fichiers propres à RustCraft suivis par git (assets\fonts, assets\minecraft\lang, mods\).
param(
    [string]$Source = $(if ($env:YOULAUNCHER_RUSTCRAFT_SRC) { $env:YOULAUNCHER_RUSTCRAFT_SRC } else { 'D:\Projet\Minecraft\RustCraft' }),
    [string]$Work = $(if ($env:YOULAUNCHER_ENGINE_WORK) { $env:YOULAUNCHER_ENGINE_WORK } else { 'D:\Projet\Minecraft\horizon-build' }),
    [string]$Out = '',
    [switch]$Update
)
$ErrorActionPreference = 'Continue'
$root = Split-Path -Parent $PSScriptRoot
if (-not $Out) { $Out = Join-Path $root 'target\release\rustcraft' }
if (-not (Test-Path (Join-Path $Source 'Cargo.toml'))) {
    Write-Host "Clone RustCraft introuvable : $Source"
    Write-Host "git clone https://github.com/RustCraftMC/RustCraft-Public `"$Source`""
    exit 1
}
$mingw = Join-Path $Work 'tools\mingw64\bin'
if (-not (Test-Path (Join-Path $mingw 'gcc.exe'))) { Write-Host "gcc WinLibs introuvable dans $mingw (voir packaging\build-engine.ps1)"; exit 1 }
if (-not (Get-Command python -ErrorAction SilentlyContinue)) { Write-Host "Python 3 introuvable : winget install Python.Python.3.13"; exit 1 }

if ($Update) {
    Write-Host "== Mise à jour de RustCraft (origin/main -> $(git -C $Source branch --show-current))"
    git -C $Source fetch origin
    if ($LASTEXITCODE -ne 0) { Write-Host "git fetch a échoué"; exit 1 }
    git -C $Source merge --no-edit origin/main
    if ($LASTEXITCODE -ne 0) {
        git -C $Source merge --abort
        Write-Host "Conflit en fusionnant origin/main : fusion annulée, rien n'a changé. Résous-le à la main dans $Source."
        exit 1
    }
}

$env:PATH = "$mingw;$env:USERPROFILE\.cargo\bin;$env:PATH"
$env:CC = 'gcc'; $env:CXX = 'g++'
# Runtime C/C++ lié statiquement : rustcraft.exe ne dépend d'aucune DLL de MinGW. Sans
# CXXSTDLIB, link-cplusplus (dépendance de shaderc) lie libstdc++-6.dll en dynamique, et le jeu
# ne démarre pas (0xC0000139) quand une autre libstdc++-6.dll est dans le PATH.
# rustc empaquette libstdc++.a dans la rlib de link-cplusplus : il doit trouver son dossier (-L).
$env:RUSTFLAGS = "-C target-feature=+crt-static -L native=$(Join-Path $Work 'tools\mingw64\lib')"
$env:CXXSTDLIB = 'static=stdc++'
$env:CARGO_TARGET_DIR = Join-Path $Source 'target'
Write-Host "== cargo build --release (RustCraft)"
Push-Location $Source
cargo build --release --locked -p rustcraft-game
$built = $LASTEXITCODE
Pop-Location
if ($built -ne 0) { Write-Host "ÉCHEC de la compilation de RustCraft"; exit 1 }
$exe = Join-Path $Source 'target\release\rustcraft.exe'
$mingwDlls = & (Join-Path $mingw 'objdump.exe') -p $exe | Select-String 'DLL Name: (lib(stdc\+\+|gcc_s|winpthread)\S*)' | ForEach-Object { $_.Matches[0].Groups[1].Value }
if ($mingwDlls) { Write-Host "ÉCHEC : rustcraft.exe dépend de DLL de MinGW ($($mingwDlls -join ', '))"; exit 1 }

Write-Host "== Installation dans $Out"
if (Test-Path $Out) { Remove-Item -Recurse -Force $Out }
New-Item -ItemType Directory -Force $Out | Out-Null
Copy-Item $exe $Out
# Only RustCraft's own files, the ones git tracks: nothing a player put in the clone.
foreach ($file in (git -C $Source ls-files assets mods)) {
    $dest = Join-Path $Out $file
    New-Item -ItemType Directory -Force (Split-Path -Parent $dest) | Out-Null
    Copy-Item (Join-Path $Source $file) $dest
}
foreach ($file in 'LICENSE', 'README.md', 'README_ZH.md') {
    if (Test-Path (Join-Path $Source $file)) { Copy-Item (Join-Path $Source $file) $Out }
}
$branch = git -C $Source branch --show-current
$commit = git -C $Source rev-parse --short HEAD
$date = git -C $Source log -1 --format=%cs
$dirty = if (git -C $Source status --porcelain --untracked-files=no) { ' (modifié)' } else { '' }
$version = "$branch@$commit$dirty du $date"
# UTF-8 without BOM: YOUlauncher shows this line as is.
[IO.File]::WriteAllText((Join-Path $Out 'version.txt'), "$version`n")
Write-Host "RustCraft $version installé : $Out\rustcraft.exe"
