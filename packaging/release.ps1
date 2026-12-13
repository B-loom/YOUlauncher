# Publishes a YOUlauncher release on GitHub (B-loom/YOUlauncher): the portable zip and the installer.
# The running copies of YOUlauncher see it at their next start and offer it (crates/core/src/updates.rs).
#   packaging\release.ps1            builds everything, then publishes the version of Cargo.toml
#   packaging\release.ps1 -NoPublish builds the two files and the notes only (dist\)
#   -SwitchVersion 1.0.0 also attaches dist\YOUlauncher-Horizon-1.0.0.nro (switch\build.ps1 -Version
#   1.0.0), which the Switch's launcher finds by its name (switch/.../update.rs).
# Needs: the engine already built (packaging\build-engine.ps1), Inno Setup 6, the GitHub CLI (gh).
param([switch]$NoPublish, [string]$SwitchVersion = '')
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
$switchEn
> [!IMPORTANT]
> **Using an older version? Please update.** YOUlauncher on Windows offers this version itself at its next start; the Switch finds it in Settings › Check for an update. Older versions are no longer fixed.
>
> **Found a bug?** Tell us on GitHub: [open an issue](https://github.com/$repo/issues/new) with what you did, what happened and your version. Never post your password, tokens or console keys.

$english

---

## 🇫🇷 Français

**Windows** — installateur ``YOUlauncher-setup-$version.exe`` ou version portable ``YOUlauncher-portable-$version.zip``.
$switchFr
> [!IMPORTANT]
> **Tu as une ancienne version ? Mets-la à jour.** YOUlauncher sur Windows propose lui-même cette version à son prochain démarrage ; la Switch la trouve dans Paramètres › Chercher une mise à jour. Les anciennes versions ne sont plus corrigées.
>
> **Un bug ?** Dis-le-nous sur GitHub : [ouvre une issue](https://github.com/$repo/issues/new) avec ce que tu as fait, ce qui s'est passé et ta version. Ne poste jamais ton mot de passe, tes jetons ni les clés de ta console.

$french
"@ | Set-Content $notes -Encoding utf8
Write-Host "Notes : $notes"
if ($NoPublish) { return }
$title = if ($SwitchVersion) { "YOUlauncher $version · Nintendo Switch $SwitchVersion" } else { "YOUlauncher $version" }
gh release create "v$version" @files --repo $repo --title $title --notes-file $notes
if ($LASTEXITCODE -ne 0) { throw "La release n'a pas pu être publiée" }
Write-Host "Publié : https://github.com/$repo/releases/tag/v$version"
