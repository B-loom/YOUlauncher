# Compile PommeMC (client Minecraft en Rust, projet tiers sous GPL-3.0, solo SteelMC sous
# AGPL-3.0) depuis son clone et l'installe là où YOUlauncher le cherche :
# target\release\pomme\ (à côté de YOUlauncher.exe) ou -Out.
#
#   packaging\build-pomme.ps1            compile le clone tel qu'il est
#   packaging\build-pomme.ps1 -Update    récupère d'abord les nouveautés de PommeMC
#                                        (git fetch + merge de origin/main dans la branche
#                                        courante, puis mise à jour du sous-module SteelMC)
#
# Chaîne : la toolchain nightly épinglée par rust-toolchain.toml (chaîne GNU), WinLibs
# gcc/cmake/ninja (<Work>\tools\mingw64, comme packaging\build-engine.ps1) et Python 3
# (shaderc et la récupération d'OpenAL Soft). Le dossier produit ne contient aucun fichier de
# Mojang : pomme-client.exe (OpenAL Soft de LWJGL embarqué), ses licences et version.txt.
param(
    [string]$Source = $(if ($env:YOULAUNCHER_POMME_SRC) { $env:YOULAUNCHER_POMME_SRC } else { 'D:\Projet\Minecraft\PommeMC' }),
    [string]$Work = $(if ($env:YOULAUNCHER_ENGINE_WORK) { $env:YOULAUNCHER_ENGINE_WORK } else { 'D:\Projet\Minecraft\horizon-build' }),
    [string]$Out = '',
    [switch]$Update
)
$ErrorActionPreference = 'Continue'
$root = Split-Path -Parent $PSScriptRoot
if (-not $Out) { $Out = Join-Path $root 'target\release\pomme' }
if (-not (Test-Path (Join-Path $Source 'Cargo.toml'))) {
    Write-Host "Clone PommeMC introuvable : $Source"
    Write-Host "git clone --recurse-submodules https://github.com/PommeMC/Client `"$Source`""
    exit 1
}
$mingw = Join-Path $Work 'tools\mingw64\bin'
if (-not (Test-Path (Join-Path $mingw 'gcc.exe'))) { Write-Host "gcc WinLibs introuvable dans $mingw (voir packaging\build-engine.ps1)"; exit 1 }
$python = (Get-Command python -ErrorAction SilentlyContinue).Source
if (-not $python) { Write-Host "Python 3 introuvable : winget install Python.Python.3.13"; exit 1 }

if ($Update) {
    Write-Host "== Mise à jour de PommeMC (origin/main -> $(git -C $Source branch --show-current))"
    git -C $Source fetch origin
    if ($LASTEXITCODE -ne 0) { Write-Host "git fetch a échoué"; exit 1 }
    git -C $Source merge --no-edit origin/main
    if ($LASTEXITCODE -ne 0) {
        git -C $Source merge --abort
        Write-Host "Conflit en fusionnant origin/main : fusion annulée, rien n'a changé. Résous-le à la main dans $Source."
        exit 1
    }
}
git -C $Source submodule update --init
if ($LASTEXITCODE -ne 0) { Write-Host "Sous-module SteelMC introuvable (git submodule update --init)"; exit 1 }

# OpenAL Soft (natives LWJGL de Mojang, sha256 épinglé par PommeMC), embarqué dans l'exe.
$openal = Join-Path $Source 'target\openal-embed'
New-Item -ItemType Directory -Force $openal | Out-Null
& $python (Join-Path $Source 'tools\fetch_openal.py') $openal
if ($LASTEXITCODE -ne 0) { Write-Host "Récupération d'OpenAL Soft impossible"; exit 1 }

$env:PATH = "$mingw;$env:USERPROFILE\.cargo\bin;$env:PATH"
$env:CC = 'gcc'; $env:CXX = 'g++'
# Runtime C/C++ lié statiquement, comme RustCraft (BUGS_RUSTCRAFT.md n°1).
$env:CXXSTDLIB = 'static=stdc++'
$env:RUSTFLAGS = "-C target-feature=+crt-static -L native=$(Join-Path $Work 'tools\mingw64\lib')"
$env:POMME_EMBED_OPENAL = $openal
Write-Host "== cargo build --release -p pomme-client"
Push-Location $Source
cargo build --release --locked -p pomme-client
$built = $LASTEXITCODE
Pop-Location
if ($built -ne 0) { Write-Host "ÉCHEC de la compilation de PommeMC"; exit 1 }
$exe = Join-Path $Source 'target\release\pomme-client.exe'
$mingwDlls = & (Join-Path $mingw 'objdump.exe') -p $exe | Select-String 'DLL Name: (lib(stdc\+\+|gcc_s|winpthread)\S*)' | ForEach-Object { $_.Matches[0].Groups[1].Value }
if ($mingwDlls) { Write-Host "ÉCHEC : pomme-client.exe dépend de DLL de MinGW ($($mingwDlls -join ', '))"; exit 1 }

Write-Host "== Installation dans $Out"
if (Test-Path $Out) { Remove-Item -Recurse -Force $Out }
New-Item -ItemType Directory -Force $Out | Out-Null
Copy-Item $exe $Out
foreach ($file in 'LICENSE', 'THIRD_PARTY_LICENSES.md', 'README.md') {
    if (Test-Path (Join-Path $Source $file)) { Copy-Item (Join-Path $Source $file) $Out }
}
$steelLicense = Join-Path $Source 'third_party\SteelMC\LICENSE'
if (Test-Path $steelLicense) { Copy-Item $steelLicense (Join-Path $Out 'LICENSE-SteelMC') }
$branch = git -C $Source branch --show-current
$commit = git -C $Source rev-parse --short HEAD
$date = git -C $Source log -1 --format=%cs
$dirty = if (git -C $Source status --porcelain --untracked-files=no) { ' (modifié)' } else { '' }
$version = "$branch@$commit$dirty du $date"
# UTF-8 without BOM: YOUlauncher shows this line as is.
[IO.File]::WriteAllText((Join-Path $Out 'version.txt'), "$version`n")
Write-Host "PommeMC $version installé : $Out\pomme-client.exe"
