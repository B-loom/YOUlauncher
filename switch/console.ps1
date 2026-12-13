<#
.SYNOPSIS
  The running homebrew's files, screenshots and game commands, from the PC, over the local network.

.DESCRIPTION
  Talks to the network service of YOUlauncher Horizon on the Switch
  (crates\youlauncher-switch\src\switch\remote.rs). The service runs while the homebrew runs, when
  the PC started it through nxlink (test-console.ps1), or when sdmc:/switch/YOUlauncher/remote.txt
  holds this PC's address. Only that PC may connect, and only to files under
  sdmc:/switch/YOUlauncher/ (paths here are relative to it, with / or \).

    liste [chemin]                  the folder's files and folders
    recuperer <chemin> [fichier]    the file to the PC (default switch\target\console-files\)
    envoyer <chemin> <fichier>      the PC's file (or folder) to the Switch, replacing it
    supprimer <chemin>              a file, or a folder with everything in it
    capture [fichier.png]           a screenshot of the game (default switch\target\captures\)
    commande "<ligne>"              a horizon-ctl command for the game (status, memory,
                                    key tap F3, chat /time set day, help...): its JSON answer
    go                              lets the game start (test-console.ps1 -Envoyer waits for it)
    echantillons [secondes] [fichier]  where the game's threads are, 100 times a second (20 s
                                    by default, 50 at most): the samples (default
                                    switch\target\console-files\samples-*.bin), then the
                                    functions they fall in (tools\samples.py, Python and the
                                    build's ELF)

  The game reads options.txt, name.txt and args.txt when it starts: send them before (with
  test-console.ps1 -Envoyer, or here while the game waits), or start the game again.
.PARAMETER Ip
  The Switch's address. Default: the one in the newest test run's log (test-console.ps1).
.EXAMPLE
  .\console.ps1 envoyer game/options.txt C:\temp\options.txt
.EXAMPLE
  .\console.ps1 capture
#>
param(
    [Parameter(Mandatory = $true, Position = 0)]
    [ValidateSet('liste', 'recuperer', 'envoyer', 'supprimer', 'capture', 'commande', 'go', 'echantillons')]
    [string]$Action,
    [Parameter(Position = 1)][string]$Chemin = '',
    [Parameter(Position = 2)][string]$Fichier,
    [string]$Ip,
    [int]$Port = 28772
)

$ErrorActionPreference = 'Stop'
Import-Module (Join-Path $PSScriptRoot 'ConsoleRemote.psm1') -Force
if (-not $Ip) { $Ip = Find-SwitchAddress }
if (-not $Ip) { throw "adresse de la Switch inconnue : -Ip <adresse>, ou lancer d'abord test-console.ps1" }

$c = Connect-Switch -Ip $Ip -Port $Port
try {
    switch ($Action) {
        'liste' {
            Get-SwitchList $c $Chemin | ForEach-Object {
                if ($_.Type -eq 'dossier') { "  $($_.Name)/" }
                elseif ($null -eq $_.Size) { "  $($_.Name)  (taille illisible)" }
                else { '  {0}  ({1:N0} octets)' -f $_.Name, $_.Size }
            }
        }
        'recuperer' {
            if (-not $Chemin) { throw 'recuperer <chemin sur la Switch> [fichier sur le PC]' }
            if (-not $Fichier) { $Fichier = Join-Path $PSScriptRoot ('target\console-files\' + (Split-Path -Leaf $Chemin.Replace('/', '\'))) }
            $n = Get-SwitchFile $c $Chemin $Fichier
            "$Chemin -> $Fichier ($n octets)"
        }
        'envoyer' {
            if (-not $Chemin -or -not $Fichier) { throw 'envoyer <chemin sur la Switch> <fichier ou dossier du PC>' }
            if (Test-Path -LiteralPath $Fichier -PathType Container) {
                $n = Send-SwitchFolder $c $Fichier $Chemin
                "$Fichier -> $Chemin ($n fichiers)"
            } else {
                $n = Send-SwitchFile $c $Fichier $Chemin
                "$Fichier -> $Chemin ($n octets)"
            }
        }
        'supprimer' {
            if (-not $Chemin) { throw 'supprimer <chemin sur la Switch>' }
            Remove-SwitchItem $c $Chemin
            "supprimé : $Chemin"
        }
        'capture' {
            $file = if ($Chemin) { $Chemin } else { Join-Path $PSScriptRoot ("target\captures\capture-" + (Get-Date -Format 'yyyyMMdd-HHmmss') + '.png') }
            $n = Save-SwitchScreenshot $c $file
            "$file ($n octets)"
        }
        'commande' {
            if (-not $Chemin) { throw 'commande "<ligne horizon-ctl>"' }
            Invoke-SwitchControl $c $Chemin
        }
        'go' {
            Send-SwitchGo $c
            'go envoyé : le jeu démarre'
        }
        'echantillons' {
            $seconds = if ($Chemin) { [double]::Parse($Chemin, [Globalization.CultureInfo]::InvariantCulture) } else { 20 }
            $file = if ($Fichier) { $Fichier } else { Join-Path $PSScriptRoot ("target\console-files\samples-" + (Get-Date -Format 'yyyyMMdd-HHmmss') + '.bin') }
            $n = Save-SwitchSamples $c -Seconds $seconds -Destination $file
            "$file ($n octets)"
            $report = [IO.Path]::ChangeExtension($file, '.txt')
            & python (Join-Path $PSScriptRoot 'tools\samples.py') $file --out $report
            if ($LASTEXITCODE -ne 0) { throw "tools\samples.py a échoué" }
            "rapport : $report"
        }
    }
} finally {
    Disconnect-Switch $c
}
