<#
.SYNOPSIS
  Copies YOUlauncher Horizon and its resources to the Switch's SD card over Wi-Fi (FTP).

.DESCRIPTION
  Runs on the PC. The console runs an FTP server homebrew (ftpd, or sphaira's own): this script
  sends it dist\YOUlauncher-Horizon.nro and the resources YOUlauncher prepared on this PC
  (%APPDATA%\YOUlauncher\horizon\resources\<build>\, about 28,000 files), so the SD card stays in
  the console. A file already there with the same size is skipped: a second run only sends what
  changed. horizon-data.bin is never sent: it names the PC's folder, and the Switch rewrites its
  own at its first start (switch\README.md).

  Nothing else is changed on the card; nothing is deleted. Only the console on the local network
  is contacted.
.PARAMETER Ip
  The console's address (the FTP homebrew shows it).
.PARAMETER Port
  The FTP server's port (ftpd and sphaira: 5000).
.PARAMETER Resources
  The prepared resources (default: the newest folder in %APPDATA%\YOUlauncher\horizon\resources).
.PARAMETER Nro
  The homebrew to send (default dist\YOUlauncher-Horizon.nro); -SkipNro sends none.
.PARAMETER User
  The FTP user, for a server that asks for one (ftpd takes any).
.PARAMETER Password
  Its password, if the server asks for one.
#>
param(
    [Parameter(Mandatory = $true)][string]$Ip,
    [int]$Port = 5000,
    [string]$Resources,
    [string]$Nro,
    [switch]$SkipNro,
    [string]$User = 'anonymous',
    [string]$Password = ''
)

$ErrorActionPreference = 'Stop'
$repo = Split-Path $PSScriptRoot -Parent
if (-not $Nro) { $Nro = Join-Path $repo 'dist\YOUlauncher-Horizon.nro' }
if (-not $Resources) {
    $base = Join-Path $env:APPDATA 'YOUlauncher\horizon\resources'
    $newest = Get-ChildItem $base -Directory -ErrorAction SilentlyContinue | Sort-Object LastWriteTime | Select-Object -Last 1
    if (-not $newest) { throw "Aucune ressource dans $base : lancer une fois une instance Horizon dans YOUlauncher" }
    $Resources = $newest.FullName
}
if (-not (Test-Path (Join-Path $Resources 'horizon-resources.json'))) {
    throw "$Resources ne contient pas horizon-resources.json : ce n'est pas un dossier de ressources préparé"
}
if (-not $SkipNro -and -not (Test-Path $Nro)) { throw "$Nro introuvable : lancer d'abord switch\build.ps1" }

$credential = New-Object System.Net.NetworkCredential($User, $Password)
# Each segment escaped: a name with a space or a # stays one name.
function Get-FtpUri([string]$path) {
    $segments = $path.Trim('/').Split('/') | ForEach-Object { [Uri]::EscapeDataString($_) }
    # A trailing / asks for the folder itself (LIST in it), not a name in its parent.
    "ftp://${Ip}:$Port/" + ($segments -join '/') + $(if ($path.EndsWith('/')) { '/' } else { '' })
}
function New-FtpRequest([string]$path, [string]$method) {
    $request = [System.Net.FtpWebRequest]::Create((Get-FtpUri $path))
    $request.Method = $method
    $request.Credentials = $credential
    $request.UseBinary = $true
    $request.UsePassive = $true
    $request.KeepAlive = $true
    $request.Timeout = 30000
    $request.ReadWriteTimeout = 60000
    $request
}
# The files of a folder on the card with their sizes; $null when the folder does not exist.
function Get-RemoteSizes([string]$dir) {
    try {
        $response = (New-FtpRequest "$dir/" ([System.Net.WebRequestMethods+Ftp]::ListDirectoryDetails)).GetResponse()
    } catch [System.Net.WebException] {
        return $null
    }
    $reader = New-Object System.IO.StreamReader($response.GetResponseStream())
    $sizes = @{}
    while ($null -ne ($line = $reader.ReadLine())) {
        # Unix-style lines (ftpd, sphaira): type and rights, links, owner, group, size, date, name.
        if ($line -match '^-\S*\s+\d+\s+\S+\s+\S+\s+(\d+)\s+\S+\s+\S+\s+\S+\s+(.+)$') {
            $sizes[$Matches[2]] = [long]$Matches[1]
        }
    }
    $reader.Dispose()
    $response.Dispose()
    $sizes
}
function New-RemoteFolder([string]$dir) {
    try {
        (New-FtpRequest $dir ([System.Net.WebRequestMethods+Ftp]::MakeDirectory)).GetResponse().Dispose()
    } catch [System.Net.WebException] {
        # Already there (550), or refused: the upload into it says which.
    }
}
function Send-File([string]$local, [string]$remote) {
    $request = New-FtpRequest $remote ([System.Net.WebRequestMethods+Ftp]::UploadFile)
    $bytes = [System.IO.File]::ReadAllBytes($local)
    $request.ContentLength = $bytes.Length
    $stream = $request.GetRequestStream()
    $stream.Write($bytes, 0, $bytes.Length)
    $stream.Dispose()
    $request.GetResponse().Dispose()
    $bytes.Length
}

# What goes where: (local file, folder on the card, name).
$jobs = New-Object System.Collections.Generic.List[object]
$target = '/switch/YOUlauncher'
if (-not $SkipNro) { $jobs.Add([pscustomobject]@{ Local = (Resolve-Path $Nro).Path; Dir = $target; Name = 'YOUlauncher-Horizon.nro' }) }
$root = (Resolve-Path $Resources).Path.TrimEnd('\')
foreach ($file in Get-ChildItem $root -Recurse -File) {
    if ($file.Name -eq 'horizon-data.bin' -and $file.DirectoryName -eq $root) { continue }
    $relative = $file.DirectoryName.Substring($root.Length).Replace('\', '/')
    $jobs.Add([pscustomobject]@{ Local = $file.FullName; Dir = "$target/resources$relative"; Name = $file.Name })
}
Write-Host "Envoi vers ftp://${Ip}:$Port$target : $($jobs.Count) fichiers depuis $root"

$start = Get-Date
$sent = 0; $skipped = 0; $bytes = [long]0; $failed = New-Object System.Collections.Generic.List[string]
$known = @{}
$done = 0
foreach ($group in $jobs | Group-Object Dir) {
    $dir = $group.Name
    if (-not $known.ContainsKey($dir)) {
        # The folder and the ones above it, from the top down.
        $parts = $dir.Trim('/').Split('/')
        for ($i = 1; $i -le $parts.Count; $i++) {
            $sub = '/' + ($parts[0..($i - 1)] -join '/')
            if ($known.ContainsKey($sub)) { continue }
            $sizes = Get-RemoteSizes $sub
            if ($null -eq $sizes) {
                New-RemoteFolder $sub
                $sizes = @{}
            }
            $known[$sub] = $sizes
        }
    }
    $remote = $known[$dir]
    foreach ($job in $group.Group) {
        $done++
        $length = (Get-Item $job.Local).Length
        if ($remote.ContainsKey($job.Name) -and $remote[$job.Name] -eq $length) {
            $skipped++
        } else {
            try {
                $bytes += Send-File $job.Local "$dir/$($job.Name)"
                $sent++
            } catch {
                $failed.Add("$dir/$($job.Name) : $($_.Exception.Message)")
            }
        }
        if ($done % 500 -eq 0) {
            Write-Host ("  {0}/{1} : {2} envoyés, {3} déjà là, {4:0} Mo" -f $done, $jobs.Count, $sent, $skipped, ($bytes / 1MB))
        }
    }
}
$seconds = ((Get-Date) - $start).TotalSeconds
Write-Host ("Fini en {0:0} s : {1} envoyés ({2:0.0} Mo), {3} déjà sur la carte, {4} en échec" -f $seconds, $sent, ($bytes / 1MB), $skipped, $failed.Count)
foreach ($f in $failed | Select-Object -First 20) { Write-Host "  $f" }
if ($failed.Count) { exit 1 }
