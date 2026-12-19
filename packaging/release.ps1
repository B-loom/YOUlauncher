# Publishes a YOUlauncher release on GitHub (B-loom/YOUlauncher): the portable zip and the installer.
# The running copies of YOUlauncher see it at their next start and offer it (crates/core/src/updates.rs).
#   packaging\release.ps1            builds everything, then publishes the version of Cargo.toml
#   packaging\release.ps1 -NoPublish builds the two files and the notes only (dist\)
#   -SwitchVersion 1.0.0 also attaches dist\YOUlauncher-Horizon-1.0.0.nro (switch\build.ps1 -Version
#   1.0.0), which the Switch's launcher finds by its name (switch/.../update.rs).
#   -AndroidVersion 1.0.0 also attaches dist\YOUlauncher-Android-1.0.0.apk (android\build.ps1 and
#   package.ps1 -Version 1.0.0), which the app finds by its name (android/.../update.rs).
#   -Obligatoire windows,switch,android makes this release required there: the launchers on those
#   platforms play only once it is installed (a hidden mark in the notes, updates.rs `required_for`).
#   Without it the update is offered, never forced. Copies older than 1.0.4 do not know the mark.
# Needs: the engine already built (packaging\build-engine.ps1), Inno Setup 6, the GitHub CLI (gh).
param([switch]$NoPublish, [string]$SwitchVersion = '', [string]$AndroidVersion = '', [string[]]$Obligatoire = @())
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root
$version = (Select-String -Path "$root\Cargo.toml" -Pattern '^version = "(.+)"').Matches[0].Groups[1].Value
$repo = 'B-loom/YOUlauncher'

# 1. The portable zip.
& "$PSScriptRoot\make-portable.ps1"
$zip = "$root\dist\YOUlauncher-portable-$version.zip"
if (-not (Test-Path $zip)) { throw "Zip absent : $zip" }

# 2. The installer, from a clean copy of the zip (never from a portable folder someone plays in).
$clean = Join-Path $env:TEMP "youlauncher-release-$version"
if (Test-Path $clean) { Remove-Item -Recurse -Force $clean }
Expand-Archive $zip $clean
$iscc = @("$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe", "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe", "$env:ProgramFiles\Inno Setup 6\ISCC.exe") |
    Where-Object { Test-Path $_ } | Select-Object -First 1
if (-not $iscc) { throw "Inno Setup 6 introuvable (ISCC.exe)" }
& $iscc /Q "/DAppVersion=$version" "/DSourceDir=$clean" "/DOutputDir=$root\dist" "$PSScriptRoot\installer.iss"
if ($LASTEXITCODE -ne 0) { throw "L'installateur n'a pas pu être construit" }
Remove-Item -Recurse -Force $clean
$setup = "$root\dist\YOUlauncher-setup-$version.exe"
$files = @($setup, $zip)
$switchEn = ''
$switchFr = ''
if ($SwitchVersion) {
    $nro = "$root\dist\YOUlauncher-Horizon-$SwitchVersion.nro"
    if (-not (Test-Path $nro)) { throw "Homebrew Switch absent : $nro (switch\build.ps1 -Version $SwitchVersion)" }
    $files += $nro
    $switchEn = "`n**Nintendo Switch $SwitchVersion** — homebrew ``YOUlauncher-Horizon-$SwitchVersion.nro`` (Atmosphère): see the README to install it. Already on your Switch? Settings › Check for an update.`n"
    $switchFr = "`n**Nintendo Switch $SwitchVersion** — homebrew ``YOUlauncher-Horizon-$SwitchVersion.nro`` (Atmosphère) : voir le README pour l'installer. Déjà sur ta Switch ? Paramètres › Chercher une mise à jour.`n"
}
$androidEn = ''
$androidFr = ''
if ($AndroidVersion) {
    $apk = "$root\dist\YOUlauncher-Android-$AndroidVersion.apk"
    if (-not (Test-Path $apk)) { throw "Application Android absente : $apk (android\package.ps1 -Version $AndroidVersion)" }
    $files += $apk
    $androidEn = "`n**Android $AndroidVersion** — app ``YOUlauncher-Android-$AndroidVersion.apk`` (Android 8 or later, 64-bit): see the README to install it. The game's resources come from your PC (Accounts › Console and phone › Android).`n"
    $androidFr = "`n**Android $AndroidVersion** — application ``YOUlauncher-Android-$AndroidVersion.apk`` (Android 8 ou plus, 64 bits) : voir le README pour l'installer. Les ressources du jeu viennent de ton PC (Comptes › Console et téléphone › Android).`n"
}
Write-Host "Prêts : $($files -join ', ')"

# 3. The release notes, always English first, then French: this version's section of
#    CHANGELOG.en.md, then of CHANGELOG.md. Both are required: no release without them.
function Get-Section($file) {
    if (-not (Test-Path $file)) { throw "Fichier absent : $file" }
    $text = Get-Content $file -Raw -Encoding UTF8
    $found = [regex]::Match($text, "(?ms)^## \[$([regex]::Escape($version))\][^\n]*\n(.*?)(?=^## \[|\z)").Groups[1].Value.Trim()
    if (-not $found) { throw "Pas de section [$version] dans $file : écris-la avant de publier (anglais ET français)." }
    $found
}
$english = Get-Section "$root\CHANGELOG.en.md"
$french = Get-Section "$root\CHANGELOG.md"
$notes = "$root\dist\release-notes-$version.md"
@"
## 🇬🇧 English

**Windows** — installer ``YOUlauncher-setup-$version.exe`` or portable ``YOUlauncher-portable-$version.zip``.
$switchEn$androidEn
> [!IMPORTANT]
> **Every update is required.** YOUlauncher on Windows offers this version itself at its next start; the Switch finds it in Settings › Check for an update; the Android app tells you itself. Install it before you play: older versions are no longer fixed.
>
> **Found a bug?** Tell us on GitHub: [open an issue](https://github.com/$repo/issues/new) with what you did, what happened and your version. Never post your password, tokens or console keys.

$english

---

## 🇫🇷 Français

**Windows** — installateur ``YOUlauncher-setup-$version.exe`` ou version portable ``YOUlauncher-portable-$version.zip``.
$switchFr$androidFr
> [!IMPORTANT]
> **Toutes les mises à jour sont obligatoires.** YOUlauncher sur Windows propose lui-même cette version à son prochain démarrage ; la Switch la trouve dans Paramètres › Chercher une mise à jour ; l'application Android te prévient elle-même. Installe-la avant de jouer : les anciennes versions ne sont plus corrigées.
>
> **Un bug ?** Dis-le-nous sur GitHub : [ouvre une issue](https://github.com/$repo/issues/new) avec ce que tu as fait, ce qui s'est passé et ta version. Ne poste jamais ton mot de passe, tes jetons ni les clés de ta console.

$french
"@ | Set-Content $notes -Encoding utf8
$required = @($Obligatoire | ForEach-Object { $_ -split ',' } | ForEach-Object { $_.Trim().ToLower() } | Where-Object { $_ })
foreach ($p in $required) {
    if ($p -notin @('windows', 'switch', 'android')) { throw "-Obligatoire : $p inconnu (windows, switch ou android)" }
}
if ($required) {
    Add-Content $notes "`n<!-- youlauncher-required: $($required -join ' ') -->" -Encoding utf8
    Write-Host "Mise à jour OBLIGATOIRE pour : $($required -join ', ')"
}
Write-Host "Notes : $notes"
if ($NoPublish) { return }
$title = "YOUlauncher $version"
if ($SwitchVersion) { $title += " · Nintendo Switch $SwitchVersion" }
if ($AndroidVersion) { $title += " · Android $AndroidVersion" }
gh release create "v$version" @files --repo $repo --title $title --notes-file $notes
if ($LASTEXITCODE -ne 0) { throw "La release n'a pas pu être publiée" }
Write-Host "Publié : https://github.com/$repo/releases/tag/v$version"
