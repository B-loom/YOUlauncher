# Builds YOUlauncher Horizon for Android with the tools of F:\Claude-app-android (activer.ps1).
#   .\build.ps1 -Check     cargo check only (fast: no machine code)
#   .\build.ps1            the native library (target/aarch64-linux-android/release/libyoulauncher.so)
# This PC has 4 cores and 7 GB: -Jobs 3 keeps rustc's memory in bounds.
param([switch]$Check, [int]$Jobs = 3, [string]$Tools = 'F:\Claude-app-android')
$ErrorActionPreference = 'Stop'
. (Join-Path $Tools 'activer.ps1')
$api = 26
$bin = "$env:ANDROID_NDK_HOME\toolchains\llvm\prebuilt\windows-x86_64\bin"
$env:CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER = "$bin\aarch64-linux-android$api-clang.cmd"
$env:CC_aarch64_linux_android = "$bin\aarch64-linux-android$api-clang.cmd"
$env:CXX_aarch64_linux_android = "$bin\aarch64-linux-android$api-clang++.cmd"
$env:AR_aarch64_linux_android = "$bin\llvm-ar.exe"
# The paths of this PC never go into the program (as packaging/build-engine.ps1).
$root = Split-Path -Parent $PSScriptRoot
$env:CARGO_TARGET_AARCH64_LINUX_ANDROID_RUSTFLAGS = "--remap-path-prefix=$env:USERPROFILE=/home --remap-path-prefix=$root=/youlauncher --remap-path-prefix=$Tools=/tools"
# cargo writes its progress on stderr: PowerShell 5.1 must not take it for an error.
# Rust's own aarch64-linux-android target gives every thread_local! a pthread key of its own, and
# Android allows an app about 128: with the launcher (eframe) and the game in one process the
# world's tick threads ran out ("out of TLS keys"). aarch64-linux-android.json is the same target
# with has-thread-local on (LLVM's emulated TLS: one key for all), and std is built with it.
$target = Join-Path $PSScriptRoot 'aarch64-linux-android.json'
$std = '-Zbuild-std=std,panic_abort -Zjson-target-spec'
$ErrorActionPreference = 'Continue'
Push-Location $PSScriptRoot
try {
    if ($Check) { cmd /c "cargo check --target $target $std -j $Jobs 2>&1" }
    else { cmd /c "cargo build --release --target $target $std -j $Jobs 2>&1" }
    exit $LASTEXITCODE
} finally { Pop-Location }
