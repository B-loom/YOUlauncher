<#
.SYNOPSIS
  Tests YOUlauncher Horizon on a real Nintendo Switch from the PC, over the local network.

.DESCRIPTION
  Runs on the PC only: nothing is installed on the console. devkitPro's nxlink sends
  dist\YOUlauncher-Horizon.nro to hbmenu's netloader (hbmenu: press Y), which saves it as
  sdmc:/switch/YOUlauncher-Horizon.nro and starts it, like any homebrew. The homebrew then
  sends its log and the game's messages back to the PC (nxlink -s), and the game's launch options
  run the test by themselves, without a button:

    Monde      --world <name> --seed 1234 --world-frames <n> --smoke-report ...: creates the
               world (or opens it), draws n frames in it, quits; its report comes back.
    Benchmark  --benchmark standard: Horizon's benchmark (seed 1234, creative; average and 1 %
               low frames per second), its report from benchmarks/ comes back.
    Titre      no option: the title screen, until the time limit or the game is quit.

  Everything lands in switch\target\console-tests\<date>\: console.txt (each line with the PC's
  time since the start), summary.txt (what the run measured), the screenshots (-Captures).

  While it runs, the homebrew also serves its files, the game's screenshots and the game's
  control commands to this PC (remote.rs): -Captures and -Envoyer here, console.ps1 from another
  window (its address is in console.txt).

  Needs: the resources already on the SD card (switch\README.md), the Switch and the PC on the
  same network, hbmenu opened over a game (hold R: full memory) with its netloader waiting (Y).
  Windows' firewall must let nxlink.exe accept the connection on a private network.
.PARAMETER Ip
  The Switch's address (hbmenu's netloader shows it). Without it, nxlink looks for the console.
.PARAMETER Mode
  Monde (default), Benchmark or Titre.
.PARAMETER World
  With -Mode Monde: the world's folder under saves/ (default switch-test).
.PARAMETER WorldFrames
  With -Mode Monde and -Minutes: frames drawn in the world before the game quits (default 900).
.PARAMETER Minutes
  Time limit. 0 (default): none, the game runs until the player quits it, and the script waits
  for it (World mode: the world alone, without --world-frames, --timeout-seconds or a report).
  Otherwise the game's own limit (--timeout-seconds, World mode), then 3 minutes more before
  nxlink is stopped, so that the game ends on its own and its exit is in the log.
.PARAMETER Nro
  The homebrew to send (default dist\YOUlauncher-Horizon.nro).
.PARAMETER Captures
  Seconds after the world is ready (the title screen in mode Titre) at which to take a screenshot
  of the game, e.g. 5,30,60 (whole seconds; also "5;30;60" or "5 30 60"):
  capture-<n>-<s>s.png in the run's folder. The game must still run
  then: in mode Monde, -WorldFrames at 30 images/s lasts WorldFrames/30 s.
.PARAMETER Envoyer
  A PC folder whose files go to sdmc:/switch/YOUlauncher/ (same subfolders) before the game
  starts, e.g. a folder holding game\options.txt and name.txt. The homebrew waits for them.
#>
param(
    [string]$Ip,
    [ValidateSet('Monde', 'Benchmark', 'Titre')]
    [string]$Mode = 'Monde',
    [string]$World = 'switch-test',
    [int]$WorldFrames = 900,
    [int]$Minutes = 0,
    [string]$Nro,
    # Text, split below: through `powershell -File`, "3,30" would arrive as a single value.
    [string[]]$Captures = @(),
    [string]$Envoyer
)

$ErrorActionPreference = 'Stop'
$captureAt = @($Captures | ForEach-Object { $_ -split '[,; ]+' } | Where-Object { $_ } |
    ForEach-Object { [double]::Parse($_, [Globalization.CultureInfo]::InvariantCulture) })
$root = $PSScriptRoot
$repo = Split-Path $root -Parent
if (-not $Nro) { $Nro = Join-Path $repo 'dist\YOUlauncher-Horizon.nro' }
if (-not (Test-Path $Nro)) { throw "$Nro introuvable : lancer d'abord switch\build.ps1" }

$dkp = if ($env:DEVKITPRO_WIN) { $env:DEVKITPRO_WIN } else { 'C:\devkitPro' }
$nxlink = Join-Path $dkp 'tools\bin\nxlink.exe'
if (-not (Test-Path $nxlink)) { throw "nxlink introuvable ($nxlink) : installer switch-tools de devkitPro" }

$smoke = '/switch/YOUlauncher/home/smoke-report.json'
# --world-frames alone gives the run Horizon's default limit of 120 s (launch_options.rs
# time_limit), shorter than a world's first frames on the Switch: the run gets the script's own.
$gameArgs = @(switch ($Mode) {
    'Monde' {
        if ($Minutes -gt 0) { @('--world', $World, '--seed', '1234', '--world-frames', "$WorldFrames", '--timeout-seconds', "$($Minutes * 60)", '--smoke-report', $smoke) }
        else { @('--world', $World, '--seed', '1234') }
    }
    'Benchmark' { @('--benchmark', 'standard') }
    'Titre' { }
})
if ($Envoyer) {
    if (-not (Test-Path -LiteralPath $Envoyer -PathType Container)) { throw "-Envoyer $Envoyer : pas un dossier" }
    # The homebrew's own option (game.rs): it holds the game until the files are there.
    $gameArgs = @('--wait-for-pc') + $gameArgs
}
Import-Module (Join-Path $root 'ConsoleRemote.psm1') -Force

$out = Join-Path $root ("target\console-tests\" + (Get-Date -Format 'yyyyMMdd-HHmmss'))
New-Item -ItemType Directory -Force $out | Out-Null
$rawOut = Join-Path $out 'nxlink-stdout.txt'
$rawErr = Join-Path $out 'nxlink-stderr.txt'
$consolePath = Join-Path $out 'console.txt'

# Start-Process joins its arguments with spaces: quote the ones that hold one.
function Format-Argument([string]$a) { if ($a -match '[\s"]') { '"' + $a.Replace('"', '\"') + '"' } else { $a } }
$nxArgs = @()
if ($Ip) { $nxArgs += @('-a', $Ip) }
# -s: after the upload, wait for the homebrew's output. "--": what follows is the file and the
# arguments for it, not nxlink's own options.
$nxArgs += @('-s', '--', $Nro) + $gameArgs
$argLine = ($nxArgs | ForEach-Object { Format-Argument $_ }) -join ' '

Write-Host "Envoi de $Nro à la Switch (mode $Mode) ; journal dans $out"
Write-Host "Sur la Switch : hbmenu ouvert par-dessus un jeu (R maintenu), puis Y (netloader)."
$start = Get-Date
$process = Start-Process -FilePath $nxlink -ArgumentList $argLine -RedirectStandardOutput $rawOut `
    -RedirectStandardError $rawErr -NoNewWindow -PassThru

# Follows both of nxlink's outputs while it runs: each complete line, stamped with the PC's time.
$utf8 = New-Object System.Text.UTF8Encoding($false)
$console = New-Object System.IO.StreamWriter($consolePath, $false, $utf8)
$lines = New-Object System.Collections.Generic.List[object]
$readers = @{}
$pending = @{}
function Read-NewLines([string]$path) {
    if (-not $readers.ContainsKey($path)) {
        if (-not (Test-Path $path)) { return }
        $stream = [System.IO.File]::Open($path, 'Open', 'Read', 'ReadWrite')
        $readers[$path] = New-Object System.IO.StreamReader($stream, $utf8)
        $pending[$path] = ''
    }
    $chunk = $readers[$path].ReadToEnd()
    if (-not $chunk) { return }
    $text = $pending[$path] + $chunk
    $parts = @($text -split "`r?`n")
    $pending[$path] = $parts[-1]
    if ($parts.Count -lt 2) { return }
    $seconds = ((Get-Date) - $start).TotalSeconds
    foreach ($line in $parts[0..($parts.Count - 2)]) {
        $lines.Add([pscustomobject]@{ T = $seconds; Text = $line })
        $stamped = '[{0,8:0.0}] {1}' -f $seconds, $line
        $console.WriteLine($stamped)
        Write-Host $stamped
    }
    $console.Flush()
}
# --- the homebrew's network service (remote.rs): -Envoyer, -Captures ---------------------------
$remote = @{ Ip = $null; Port = 0; Sent = $false; Ready = $null; Done = @{}; Next = @{}; Tries = @{}
    Notes = New-Object System.Collections.Generic.List[string] }
function Write-Note([string]$text) {
    $stamped = '[{0,8:0.0}] [PC] {1}' -f ((Get-Date) - $start).TotalSeconds, $text
    $console.WriteLine($stamped)
    $console.Flush()
    Write-Host $stamped
    $remote.Notes.Add($text)
}
function Step-Remote {
    if (-not $remote.Ip) {
        $hit = $lines | Where-Object { $_.Text -match 'remote: files and screenshots on ' } | Select-Object -First 1
        if (-not $hit -or $hit.Text -notmatch 'on (\d+\.\d+\.\d+\.\d+):(\d+)') { return }
        $remote.Ip = $Matches[1]
        $remote.Port = [int]$Matches[2]
    }
    if ($Envoyer -and -not $remote.Sent) {
        $remote.Sent = $true
        try {
            $c = Connect-Switch $remote.Ip $remote.Port
            try {
                $n = Send-SwitchFolder $c $Envoyer
                Send-SwitchGo $c
                Write-Note "envoyé : $n fichiers de $Envoyer, puis go"
            } finally { Disconnect-Switch $c }
        } catch { Write-Note "envoi impossible : $_ (le jeu démarre seul après 120 s)" }
    }
    if ($captureAt.Count -eq 0) { return }
    if ($null -eq $remote.Ready) {
        $pattern = if ($Mode -eq 'Titre') { 'first frame after' } else { 'live features ready' }
        $hit = $lines | Where-Object { $_.Text -match $pattern } | Select-Object -First 1
        if (-not $hit) { return }
        $remote.Ready = $hit.T
    }
    $now = ((Get-Date) - $start).TotalSeconds
    for ($i = 0; $i -lt $captureAt.Count; $i++) {
        $at = $captureAt[$i]
        if ($remote.Done.ContainsKey($i) -or $now - $remote.Ready -lt $at -or $now -lt [double]$remote.Next[$i]) { continue }
        $file = Join-Path $out ('capture-{0}-{1}s.png' -f ($i + 1), $at)
        try {
            $c = Connect-Switch $remote.Ip $remote.Port
            try {
                $n = Save-SwitchScreenshot $c $file
                $remote.Done[$i] = $file
                Write-Note ('capture {0} ({1} s après le départ) : {2} ({3:N0} octets)' -f ($i + 1), $at, $file, $n)
            } finally { Disconnect-Switch $c }
        } catch {
            $remote.Tries[$i] = 1 + [int]$remote.Tries[$i]
            $remote.Next[$i] = $now + 5
            if ($remote.Tries[$i] -ge 5) {
                $remote.Done[$i] = $null
                Write-Note "capture $($i + 1) impossible : $_"
            }
        }
    }
}

# The game's limit counts from its own start, after the upload: 3 minutes more here, for the
# upload, the game's exit and its last lines. A PC that stops listening first no longer ends the
# game (nx-sys src/stdio.c), but its exit would not be seen.
$deadline = if ($Minutes -gt 0) { $start.AddMinutes($Minutes + 3) } else { [datetime]::MaxValue }
$timedOut = $false
while (-not $process.HasExited) {
    Read-NewLines $rawOut
    Read-NewLines $rawErr
    Step-Remote
    if ((Get-Date) -gt $deadline) {
        $timedOut = $true
        Stop-Process -Id $process.Id -Force -ErrorAction SilentlyContinue
        break
    }
    Start-Sleep -Milliseconds 500
}
Start-Sleep -Milliseconds 500
Read-NewLines $rawOut
Read-NewLines $rawErr
for ($i = 0; $i -lt $captureAt.Count; $i++) {
    if (-not $remote.Done.ContainsKey($i)) { $remote.Notes.Add("capture $($i + 1) ($($captureAt[$i]) s) pas prise : le jeu s'est arrêté avant, ou n'est pas arrivé jusque-là") }
}
foreach ($r in $readers.Values) { $r.Dispose() }
$console.Dispose()

# --- what the run measured ------------------------------------------------------------------
function Find-First([string]$pattern) { $lines | Where-Object { $_.Text -match $pattern } | Select-Object -First 1 }
$summary = New-Object System.Collections.Generic.List[string]
$summary.Add("Mode $Mode, $([int]((Get-Date) - $start).TotalSeconds) s" + $(if ($timedOut) { " (arrêté à la limite de $($Minutes + 3) min)" } else { '' }))
$applet = Find-First 'applet type'
if ($applet) {
    $summary.Add(($applet.Text -replace '^\[\s*[\d.]+\]\s*', ''))
    if ($applet.Text -notmatch 'full memory') { $summary.Add('ATTENTION : mémoire réduite ; ouvrir hbmenu en maintenant R sur un jeu') }
} else {
    $summary.Add("Aucune sortie du homebrew : netloader pas ouvert (Y), mauvaise adresse, ou pare-feu de Windows")
}
foreach ($p in @('std: args', 'game: launch options', 'speed \(ns per operation\)', 'UI bundle ready', 'core-ready after',
        'rest-ready after', 'world renderer ready', 'worldgen data loaded', 'live features ready', 'benchmark report',
        'benchmark failed', 'Quick play')) {
    $hit = Find-First $p
    if ($hit) { $summary.Add(('{0,7:0} s  {1}' -f $hit.T, ($hit.Text -replace '^\[\s*[\d.]+\]\s*', ''))) }
}
$peak = $lines | ForEach-Object { if ($_.Text -match 'peak (\d+) MiB') { [int]$Matches[1] } } | Measure-Object -Maximum
if ($peak.Count) { $summary.Add("Mémoire : pic $($peak.Maximum) Mio utilisés (tas de newlib)") }
# The homebrew counts the frames shown (frames.rs) and logs the rate every 30 s: in the world
# once it is ready, else after the first frame.
$from = Find-First 'live features ready'
$where = 'dans le monde'
if (-not $from) { $from = Find-First 'first frame after'; $where = 'depuis la première image' }
if ($from) {
    $rates = $lines | Where-Object { $_.T -gt $from.T } | ForEach-Object {
        if ($_.Text -match '([\d.]+) frames/s') { [double]::Parse($Matches[1], [Globalization.CultureInfo]::InvariantCulture) }
    } | Measure-Object -Average -Minimum -Maximum
    if ($rates.Count) {
        $summary.Add(('Images/s {0} (sur {1} mesures de 30 s) : moyenne {2:0.0}, min {3:0.0}, max {4:0.0}' -f $where, $rates.Count, $rates.Average, $rates.Minimum, $rates.Maximum))
    }
}
foreach ($l in $lines | Where-Object { $_.Text -match '"(frames|elapsed_seconds|meshed_sections|error)"|fps\.' }) {
    $summary.Add('  ' + $l.Text.Trim())
}
# Case-sensitive: the reports' "error": null is not one. The services key is the game asking
# Microsoft for its public key, which an offline console never gets.
$problems = $lines | Where-Object {
    $_.Text -cmatch 'PANIC|panicked|\bERROR\b|is not saved|could not save|[Ff]ailed|Connexion perdue' -and
    $_.Text -notmatch 'Minecraft Services public key'
}
if ($remote.Notes.Count) {
    $summary.Add('Réseau (envois, captures) :')
    foreach ($n in $remote.Notes) { $summary.Add('  ' + $n) }
} elseif (($captureAt.Count -or $Envoyer) -and -not $remote.Ip) {
    $summary.Add('Réseau : le service du homebrew (« remote: files and screenshots on ») n''est pas dans le journal')
}
if ($problems) {
    $summary.Add('Problèmes :')
    foreach ($l in $problems | Select-Object -First 30) { $summary.Add('  ' + $l.Text) }
}
$summaryPath = Join-Path $out 'summary.txt'
[System.IO.File]::WriteAllLines($summaryPath, $summary, $utf8)
Write-Host ''
Write-Host "--- $summaryPath"
$summary | ForEach-Object { Write-Host $_ }
