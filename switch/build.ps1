<#
.SYNOPSIS
  Builds YOUlauncher Horizon for the Nintendo Switch: dist\YOUlauncher-Horizon.nro and .nsp.

.DESCRIPTION
  1. Prepares std's source for the Switch: a copy of the toolchain's rust-src in
     switch\target\std-src whose libc is switch\third_party\libc (the Switch port).
  2. Builds the app for targets\aarch64-nintendo-switch-libnx.json with -Zbuild-std, linked by
     devkitA64's gcc against libnx and switch-mesa.
  3. Packages with devkitPro's tools: NACP + icon -> .nro (hbmenu), and an ExeFS NSP
     (main + main.npdm, what atmosphere\contents\<title id>\exefs.nsp expects).

  Needs devkitPro (devkitA64, libnx, switch-mesa, switch-tools) and rustup.
.PARAMETER DebugBuild
  Unoptimised build (target\...\debug).
.PARAMETER Check
  cargo check --keep-going only (no link, no package): every crate that fails, at once.
.PARAMETER Version
  A public release (1.0.0): the launcher shows this version and switch\NOUVEAUTES.md, never the
  build number, and the homebrew is also written as dist\YOUlauncher-Horizon-<version>.nro, the
  name the Switch's updater looks for in the GitHub releases. Without it: a development build.
#>
param(
    [switch]$DebugBuild,
    [switch]$Check,
    # With -Check: the package to check (one crate of the graph, such as rustix).
    [string]$Package = 'youlauncher-switch',
    [string]$Version = ''
)

$ErrorActionPreference = 'Stop'
if ($Version -and $Version -notmatch '^\d+\.\d+\.\d+$') { throw "version invalide : $Version (attendu : 1.0.0)" }
# Read at compile time (option_env!): set for a release, absent for a development build.
if ($Version) { $env:YOULAUNCHER_SWITCH_VERSION = $Version } else { Remove-Item env:YOULAUNCHER_SWITCH_VERSION -ErrorAction SilentlyContinue }
$root = $PSScriptRoot
$repo = Split-Path $root -Parent
$target = Join-Path $root 'targets\aarch64-nintendo-switch-libnx.json'
$profileName = if ($DebugBuild) { 'debug' } else { 'release' }

# --- devkitPro ---------------------------------------------------------------------------------
# DEVKITPRO is usually the MSYS2 path /opt/devkitpro: native tools need the Windows folder.
$dkp = $env:DEVKITPRO_WIN
if (-not $dkp) {
    if ($env:DEVKITPRO -and (Test-Path (Join-Path $env:DEVKITPRO 'libnx'))) { $dkp = $env:DEVKITPRO } else { $dkp = 'C:\devkitPro' }
}
foreach ($need in @('devkitA64\bin\aarch64-none-elf-gcc.exe', 'libnx\lib\libnx.a', 'portlibs\switch\lib\libEGL.a', 'tools\bin\elf2nro.exe')) {
    if (-not (Test-Path (Join-Path $dkp $need))) {
        throw "devkitPro incomplet : $need introuvable dans $dkp (paquets switch-dev et switch-mesa, voir switch\README.md)"
    }
}
$tools = Join-Path $dkp 'tools\bin'
$env:DEVKITPRO_WIN = $dkp
$env:DEVKITPRO = $dkp.Replace('\', '/')   # switch.specs reads it for the linker script
$env:PATH = (Join-Path $dkp 'devkitA64\bin') + ';' + $env:PATH
# C code that build scripts compile for the Switch (cc crate): devkitA64 with libnx's headers.
$triple = 'aarch64_nintendo_switch_libnx'
$dkpSlash = $dkp.Replace('\', '/')
$cflags = "-march=armv8-a+crc+crypto -mtune=cortex-a57 -mtp=soft -fPIE -D__SWITCH__ -I$dkpSlash/libnx/include -I$dkpSlash/portlibs/switch/include"
Set-Item "env:CC_$triple" 'aarch64-none-elf-gcc'
Set-Item "env:CXX_$triple" 'aarch64-none-elf-g++'
Set-Item "env:AR_$triple" 'aarch64-none-elf-ar'
Set-Item "env:CFLAGS_$triple" $cflags
Set-Item "env:CXXFLAGS_$triple" $cflags

Push-Location $root
try {
    # --- std source with the Switch libc -----------------------------------------------------
    $rustc = (& rustc -vV | Out-String).Trim()
    if ($LASTEXITCODE -ne 0) { throw 'rustc introuvable (installer rustup)' }
    $sysroot = (& rustc --print sysroot).Trim()
    $rustSrc = Join-Path $sysroot 'lib\rustlib\src\rust\library'
    if (-not (Test-Path $rustSrc)) {
        & rustup component add rust-src
        if ($LASTEXITCODE -ne 0) { throw 'rustup component add rust-src a échoué' }
    }
    $stdSrc = Join-Path $root 'target\std-src'
    $stamp = Join-Path $stdSrc 'stamp.txt'
    # Bump when the changes below change: the copy is then made again.
    $stdPatches = 'switch-std-patches 2'
    $wanted = "$rustc`n$stdPatches"
    if (-not (Test-Path $stamp) -or ((Get-Content $stamp -Raw).Trim() -ne $wanted)) {
        Write-Host "Préparation de la source de std pour la Switch ($stdSrc)"
        if (Test-Path $stdSrc) { Remove-Item -Recurse -Force $stdSrc }
        New-Item -ItemType Directory -Force $stdSrc | Out-Null
        Copy-Item -Recurse $rustSrc (Join-Path $stdSrc 'library')
        $libc = (Join-Path $root 'third_party\libc').Replace('\', '/')
        $manifest = Join-Path $stdSrc 'library\Cargo.toml'
        $text = [IO.File]::ReadAllText($manifest)
        $anchor = "rustc-std-workspace-std = { path = 'rustc-std-workspace-std' }"
        if (-not $text.Contains($anchor)) { throw "library\Cargo.toml de rust-src a changé : $anchor absent" }
        $text = $text.Replace($anchor, "$anchor`n# YOUlauncher: libc with the Nintendo Switch port.`nlibc = { path = '$libc' }")
        [IO.File]::WriteAllText($manifest, $text)
        # std's lock pins libc from crates.io: point it at the path crate (same version).
        $libcVersion = ([regex]::Match([IO.File]::ReadAllText((Join-Path $root 'third_party\libc\Cargo.toml')), '(?m)^version = "([^"]+)"')).Groups[1].Value
        $lock = Join-Path $stdSrc 'library\Cargo.lock'
        $lockText = [IO.File]::ReadAllText($lock)
        $pattern = '\[\[package\]\]\r?\nname = "libc"\r?\nversion = "[^"]+"\r?\nsource = "[^"]+"\r?\n(checksum = "[^"]+"\r?\n)?'
        if (-not [regex]::IsMatch($lockText, $pattern)) { throw 'entrée libc introuvable dans library\Cargo.lock' }
        $lockText = [regex]::Replace($lockText, $pattern, "[[package]]`nname = `"libc`"`nversion = `"$libcVersion`"`n", 1)
        [IO.File]::WriteAllText($lock, $lockText)

        # What std says it cannot do on Horizon OS but the Switch can (both conditioned on
        # target_os = "horizon" and aarch64, so the 3DS keeps std's answers):
        # - file locks (File::lock and its siblings): the Switch runs one process, which holds
        #   every lock; the game locks its log, saves and pack cache;
        # - available_parallelism: an application runs on cores 0 to 2.
        $switchArm = 'all(target_os = "horizon", target_arch = "aarch64")'
        $patches = @(
            @{ File = 'std\src\sys\fs\unix.rs'; Count = 1
               Old = '            _ => Err(io::const_error!(io::ErrorKind::Unsupported, "lock() not supported")),' },
            @{ File = 'std\src\sys\fs\unix.rs'; Count = 1
               Old = '            _ => Err(io::const_error!(io::ErrorKind::Unsupported, "lock_shared() not supported")),' },
            @{ File = 'std\src\sys\fs\unix.rs'; Count = 1
               Old = '            _ => Err(io::const_error!(io::ErrorKind::Unsupported, "unlock() not supported")),' },
            @{ File = 'std\src\sys\fs\unix.rs'; Count = 2
               Old = '            _ => Err(TryLockError::Error(io::const_error!(' }
        )
        foreach ($p in $patches) {
            $path = Join-Path $stdSrc "library\$($p.File)"
            $code = [IO.File]::ReadAllText($path)
            $found = ([regex]::Matches($code, [regex]::Escape($p.Old))).Count
            if ($found -ne $p.Count) { throw "std a changé : $($p.Old) trouvé $found fois dans $($p.File)" }
            $code = $code.Replace($p.Old, "            // YOUlauncher: the Switch runs one process, which holds every lock.`n            $switchArm => Ok(()),`n$($p.Old)")
            [IO.File]::WriteAllText($path, $code)
        }
        $threads = Join-Path $stdSrc 'library\std\src\sys\thread\unix.rs'
        $code = [IO.File]::ReadAllText($threads)
        $anchor = "        _ => {`n            // FIXME: implement on l4re"
        if (-not $code.Contains($anchor)) { throw 'std a changé : available_parallelism' }
        $code = $code.Replace($anchor, "        // YOUlauncher: an application on the Nintendo Switch runs on cores 0 to 2.`n        $switchArm => {`n            Ok(unsafe { NonZero::new_unchecked(3) })`n        }`n$anchor")
        [IO.File]::WriteAllText($threads, $code)

        Set-Content -Path $stamp -Value $wanted -Encoding utf8
    }
    $env:__CARGO_TESTS_ONLY_SRC_ROOT = Join-Path $stdSrc 'library'

    # --- build -------------------------------------------------------------------------------
    $verb = if ($Check) { 'check' } else { 'build' }
    $cargoArgs = @($verb, '-Zjson-target-spec', '-Zbuild-std=std,panic_abort', '--target', $target, '-p', $Package)
    if (-not $DebugBuild) { $cargoArgs += '--release' }
    # The paths of this PC (the user's folder, the project's) never go into the homebrew: Rust keeps
    # the source paths of what it compiles for its error messages. Added to .cargo\config.toml's flags.
    $cargoArgs += @('--config', "target.aarch64-nintendo-switch-libnx.rustflags=['--remap-path-prefix=$env:USERPROFILE=/home', '--remap-path-prefix=$repo=/youlauncher']")
    if ($Check) { $cargoArgs += @('--keep-going', '--message-format', 'short') }
    & cargo @cargoArgs
    if ($LASTEXITCODE -ne 0) { throw 'la compilation a échoué' }
    if ($Check) { return }
    $elf = Join-Path $root "target\aarch64-nintendo-switch-libnx\$profileName\youlauncher-switch.elf"

    # --- package -----------------------------------------------------------------------------
    $version = if ($Version) { $Version } else { ([regex]::Match([IO.File]::ReadAllText((Join-Path $root 'Cargo.toml')), '(?m)^version = "([^"]+)"')).Groups[1].Value }
    $titleId = '0500594f554c0000'
    $dist = Join-Path $repo 'dist'
    $work = Join-Path $root "target\package-$profileName"
    if (Test-Path $work) { Remove-Item -Recurse -Force $work }
    New-Item -ItemType Directory -Force $dist, (Join-Path $work 'exefs') | Out-Null
    $nacp = Join-Path $work 'control.nacp'
    & (Join-Path $tools 'nacptool.exe') --create 'YOUlauncher Horizon' 'YOUlauncher' $version $nacp "--titleid=$titleId"
    if ($LASTEXITCODE -ne 0) { throw 'nacptool a échoué' }
    $nro = Join-Path $dist 'YOUlauncher-Horizon.nro'
    & (Join-Path $tools 'elf2nro.exe') $elf $nro "--icon=$(Join-Path $root 'packaging\icon.jpg')" "--nacp=$nacp"
    if ($LASTEXITCODE -ne 0) { throw 'elf2nro a échoué' }
    & (Join-Path $tools 'elf2nso.exe') $elf (Join-Path $work 'exefs\main')
    if ($LASTEXITCODE -ne 0) { throw 'elf2nso a échoué' }
    & (Join-Path $tools 'npdmtool.exe') (Join-Path $root 'packaging\youlauncher-horizon.npdm.json') (Join-Path $work 'exefs\main.npdm')
    if ($LASTEXITCODE -ne 0) { throw 'npdmtool a échoué' }
    $nsp = Join-Path $dist 'YOUlauncher-Horizon.nsp'
    & (Join-Path $tools 'build_pfs0.exe') (Join-Path $work 'exefs') $nsp
    if ($LASTEXITCODE -ne 0) { throw 'build_pfs0 a échoué' }
    # What an installable NSP (DBI, HOME menu) is made of: hacbrewpack signs and encrypts it with
    # the console owner's own keys, which never leave their PC and are never read here.
    $dbi = Join-Path $dist 'nsp-dbi'
    if (Test-Path $dbi) { Remove-Item -Recurse -Force $dbi }
    New-Item -ItemType Directory -Force (Join-Path $dbi 'exefs'), (Join-Path $dbi 'control') | Out-Null
    Copy-Item (Join-Path $work 'exefs\main'), (Join-Path $work 'exefs\main.npdm') (Join-Path $dbi 'exefs')
    Copy-Item $nacp (Join-Path $dbi 'control\control.nacp')
    Copy-Item (Join-Path $root 'packaging\icon.jpg') (Join-Path $dbi 'control\icon_AmericanEnglish.dat')
    Copy-Item (Join-Path $root 'packaging\nsp-dbi-LISEZMOI.txt') (Join-Path $dbi 'LISEZMOI.txt')
    $files = @($nro, $nsp)
    if ($Version) {
        $release = Join-Path $dist "YOUlauncher-Horizon-$Version.nro"
        Copy-Item $nro $release -Force
        $files += $release
    }
    Get-Item $files | ForEach-Object { '{0}  {1:N0} octets' -f $_.FullName, $_.Length }
}
finally {
    Pop-Location
}
