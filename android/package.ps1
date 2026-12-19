# Packs target/…/libyoulauncher.so into a signed APK, with the SDK's own tools (no Gradle):
# aapt2 (manifest, icon), the library under lib/arm64-v8a/, zipalign, apksigner.
#   .\package.ps1            → target\YOUlauncher-android.apk
#   .\package.ps1 -Version 1.0.0 → also dist\YOUlauncher-Android-1.0.0.apk (the name update.rs looks for),
#   with that versionName (build.ps1 -Version 1.0.0 first)
# The signing key is a local test key in the tools folder (debug.keystore), never in Git.
param([string]$Tools = 'F:\Claude-app-android', [string]$Version = '')
$ErrorActionPreference = 'Stop'
. (Join-Path $Tools 'activer.ps1') | Out-Null
$bt = Get-ChildItem "$env:ANDROID_HOME\build-tools" -Directory | Sort-Object Name | Select-Object -Last 1
$platform = Get-ChildItem "$env:ANDROID_HOME\platforms" -Directory | Where-Object Name -match '^android-36' | Select-Object -First 1
$jar = Join-Path $platform.FullName 'android.jar'
$here = $PSScriptRoot
$out = Join-Path $here 'target\apk'
$so = Join-Path $here 'target\aarch64-linux-android\release\libyoulauncher.so'
if (-not (Test-Path $so)) { throw "Pas de $so : lance d'abord .\build.ps1" }
if (Test-Path $out) { Remove-Item -Recurse -Force $out }
New-Item -ItemType Directory -Force "$out\res", "$out\lib\arm64-v8a" | Out-Null

# 1. Resources and manifest.
& "$($bt.FullName)\aapt2.exe" compile --dir (Join-Path $here 'apk\res') -o "$out\res.zip"
if ($LASTEXITCODE) { throw 'aapt2 compile' }
# A public version: its versionName, and a versionCode above every test build's (1): 1.0.0 is 10000.
$versionArgs = @()
if ($Version) {
    if ($Version -notmatch '^(\d+)\.(\d+)\.(\d+)$') { throw "version invalide : $Version" }
    $code = [int]$Matches[1] * 10000 + [int]$Matches[2] * 100 + [int]$Matches[3]
    $versionArgs = @('--version-name', $Version, '--version-code', "$code", '--replace-version')
}
& "$($bt.FullName)\aapt2.exe" link -o "$out\base.apk" -I $jar --manifest (Join-Path $here 'apk\AndroidManifest.xml') @versionArgs "$out\res.zip"
if ($LASTEXITCODE) { throw 'aapt2 link' }

# 1b. YouActivity (apk/java): the NativeActivity in full screen, compiled against android.jar,
#     then dexed for the APK.
$classes = Join-Path $out 'classes'
New-Item -ItemType Directory -Force $classes, "$out\dex" | Out-Null
$java = @(Get-ChildItem (Join-Path $here 'apk\java') -Recurse -Filter *.java | ForEach-Object FullName)
& "$Tools\jdk-25\bin\javac.exe" --release 8 -nowarn -classpath $jar -d $classes $java 2>&1 | Where-Object { $_ -notmatch 'warning|^\d+ warning' }
if ($LASTEXITCODE) { throw 'javac' }
$classFiles = (Get-ChildItem $classes -Recurse -Filter *.class | ForEach-Object { '"' + $_.FullName + '"' }) -join ' '
& "$env:SystemRoot\System32\cmd.exe" /c "`"$($bt.FullName)\d8.bat`" --release --min-api 26 --lib `"$jar`" --output `"$out\dex`" $classFiles 2>&1"
if ($LASTEXITCODE) { throw 'd8' }

# 2. The native library, its debug lines stripped (the APK stays small; the full one stays in target/).
$strip = "$env:ANDROID_NDK_HOME\toolchains\llvm\prebuilt\windows-x86_64\bin\llvm-strip.exe"
& $strip --strip-debug -o "$out\lib\arm64-v8a\libyoulauncher.so" $so
Add-Type -AssemblyName System.IO.Compression, System.IO.Compression.FileSystem
$zip = [IO.Compression.ZipFile]::Open("$out\base.apk", 'Update')
try {
    [IO.Compression.ZipFileExtensions]::CreateEntryFromFile($zip, "$out\lib\arm64-v8a\libyoulauncher.so", 'lib/arm64-v8a/libyoulauncher.so', 'Optimal') | Out-Null
    [IO.Compression.ZipFileExtensions]::CreateEntryFromFile($zip, "$out\dex\classes.dex", 'classes.dex', 'Optimal') | Out-Null
} finally { $zip.Dispose() }

# 3. Aligned, then signed.
& "$($bt.FullName)\zipalign.exe" -f -P 16 4 "$out\base.apk" "$out\aligned.apk"
if ($LASTEXITCODE) { throw 'zipalign' }
$ks = Join-Path $Tools 'debug.keystore'
if (-not (Test-Path $ks)) {
    # Through cmd: under PowerShell 5.1 keytool's progress line on stderr would stop the script.
    & "$env:SystemRoot\System32\cmd.exe" /c "keytool -genkeypair -keystore `"$ks`" -storepass android -keypass android -alias youlauncher-test -keyalg RSA -keysize 2048 -validity 10000 -dname `"CN=YOUlauncher test`" 2>&1" | Out-Null
    if ($LASTEXITCODE) { throw 'keytool' }
}
$final = Join-Path $here 'target\YOUlauncher-android.apk'
& "$env:SystemRoot\System32\cmd.exe" /c "`"$($bt.FullName)\apksigner.bat`" sign --ks `"$ks`" --ks-pass pass:android --ks-key-alias youlauncher-test --out `"$final`" `"$out\aligned.apk`" 2>&1"
if ($LASTEXITCODE) { throw 'apksigner' }
if ($Version) {
    $dist = Join-Path (Split-Path -Parent $here) 'dist'
    New-Item -ItemType Directory -Force $dist | Out-Null
    Copy-Item $final (Join-Path $dist "YOUlauncher-Android-$Version.apk") -Force
    $final = Join-Path $dist "YOUlauncher-Android-$Version.apk"
}
Get-Item $final | Select-Object Name, @{ n = 'Mo'; e = { [math]::Round($_.Length / 1MB, 1) } }
