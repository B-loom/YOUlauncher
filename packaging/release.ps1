# Publishes a YOUlauncher release on GitHub (B-loom/YOUlauncher): the portable zip and the installer.
# The running copies of YOUlauncher see it at their next start and offer it (crates/core/src/updates.rs).
#   packaging\release.ps1            builds everything, then publishes the version of Cargo.toml
#   packaging\release.ps1 -NoPublish builds the two files only (dist\)
# Needs: the engine already built (packaging\build-engine.ps1), Inno Setup 6, the GitHub CLI (gh).
param([switch]$NoPublish)
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root
$version = (Select-String -Path "$root\Cargo.toml" -Pattern '^version = "(.+)"').Matches[0].Groups[1].Value
$repo = 'B-loom/YOUlauncher'

# 1. The portable zip, without RustCraft (its licence: see make-portable.ps1).
$env:YOULAUNCHER_NO_RUSTCRAFT = '1'
& "$PSScriptRoot\make-portable.ps1"
Remove-Item Env:YOULAUNCHER_NO_RUSTCRAFT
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
Write-Host "Prêts : $zip et $setup"
if ($NoPublish) { return }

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
$notes = Join-Path $env:TEMP "youlauncher-notes-$version.md"
@"
## 🇬🇧 English

**Windows** — installer ``YOUlauncher-setup-$version.exe`` or portable ``YOUlauncher-portable-$version.zip``.
YOUlauncher already installed? It offers this version itself at its next start.

$english

---

## 🇫🇷 Français

**Windows** — installateur ``YOUlauncher-setup-$version.exe`` ou version portable ``YOUlauncher-portable-$version.zip``.
YOUlauncher déjà installé ? Il propose lui-même cette version à son prochain démarrage.

$french
"@ | Set-Content $notes -Encoding utf8
gh release create "v$version" $setup $zip --repo $repo --title "YOUlauncher $version" --notes-file $notes
if ($LASTEXITCODE -ne 0) { throw "La release n'a pas pu être publiée" }
Remove-Item $notes
Write-Host "Publié : https://github.com/$repo/releases/tag/v$version"
