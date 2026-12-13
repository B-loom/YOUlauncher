# Client for the homebrew's network service (crates\youlauncher-switch\src\switch\remote.rs): the
# console's files under sdmc:/switch/YOUlauncher/, the game's screenshots and its control commands,
# from the PC. Used by console.ps1 and test-console.ps1.
#
# Each request is one line; each answer "ok <length>" and that many bytes, or "err <why>".

$script:Utf8 = New-Object System.Text.UTF8Encoding($false)
$script:DefaultPort = 28772

# The console's address from the newest test run's log (test-console.ps1 writes it there): the
# homebrew logs "remote: files and screenshots on <ip>:<port>".
function Find-SwitchAddress {
    param([string]$TestsDir = (Join-Path $PSScriptRoot 'target\console-tests'))
    $logs = Get-ChildItem -Path $TestsDir -Filter console.txt -Recurse -ErrorAction SilentlyContinue |
        Sort-Object LastWriteTime -Descending
    foreach ($log in $logs) {
        $hit = Select-String -LiteralPath $log.FullName -Pattern 'remote: files and screenshots on (\d+\.\d+\.\d+\.\d+):(\d+)' |
            Select-Object -Last 1
        if ($hit) { return $hit.Matches[0].Groups[1].Value }
    }
    $null
}

function Connect-Switch {
    param([Parameter(Mandatory = $true)][string]$Ip, [int]$Port = $script:DefaultPort, [int]$TimeoutMs = 5000)
    $client = New-Object System.Net.Sockets.TcpClient
    try {
        if (-not $client.ConnectAsync($Ip, $Port).Wait($TimeoutMs)) { throw "pas de réponse" }
    } catch {
        $client.Close()
        throw "Switch injoignable sur ${Ip}:$Port (le homebrew tourne-t-il, lancé par test-console.ps1 ?) : $($_.Exception.InnerException.Message)$($_.Exception.Message)"
    }
    $client.NoDelay = $true
    $client.ReceiveTimeout = 60000
    $client.SendTimeout = 60000
    [pscustomobject]@{ Client = $client; Stream = $client.GetStream(); Address = "${Ip}:$Port" }
}

function Disconnect-Switch {
    param([Parameter(Mandatory = $true)]$Connection)
    $Connection.Client.Close()
}

function Read-AnswerLine($stream) {
    $bytes = New-Object System.Collections.Generic.List[byte]
    while ($true) {
        $b = $stream.ReadByte()
        if ($b -lt 0) { throw "la Switch a fermé la connexion" }
        if ($b -eq 10) { break }
        $bytes.Add([byte]$b)
    }
    $script:Utf8.GetString($bytes.ToArray())
}

function Read-Exactly($stream, [long]$count) {
    $buffer = New-Object byte[] $count
    $done = 0
    while ($done -lt $count) {
        $n = $stream.Read($buffer, $done, [int][math]::Min($count - $done, 1MB))
        if ($n -le 0) { throw "la Switch a fermé la connexion ($done octets sur $count)" }
        $done += $n
    }
    , $buffer
}

# One request; its answer's bytes (an empty array for "ok 0").
function Invoke-SwitchRequest {
    param([Parameter(Mandatory = $true)]$Connection, [Parameter(Mandatory = $true)][string]$Line, [byte[]]$Payload)
    $head = $script:Utf8.GetBytes($Line + "`n")
    $Connection.Stream.Write($head, 0, $head.Length)
    if ($null -ne $Payload -and $Payload.Length -gt 0) { $Connection.Stream.Write($Payload, 0, $Payload.Length) }
    $Connection.Stream.Flush()
    $answer = Read-AnswerLine $Connection.Stream
    if ($answer -match '^ok (\d+)$') { return , (Read-Exactly $Connection.Stream ([long]$Matches[1])) }
    if ($answer -match '^err (.*)$') { throw "Switch : $($Matches[1])" }
    throw "réponse inattendue de la Switch : $answer"
}

# A Switch path from the PC's way of writing it: relative to sdmc:/switch/YOUlauncher/, with /.
function ConvertTo-SwitchPath([string]$Path) {
    $p = $Path.Replace('\', '/')
    $p = $p -replace '^(sdmc:)?/?switch/YOUlauncher/?', ''
    $p.TrimStart('/')
}

function Get-SwitchList {
    param([Parameter(Mandatory = $true)]$Connection, [string]$Path = '')
    $text = $script:Utf8.GetString((Invoke-SwitchRequest $Connection "ls $(ConvertTo-SwitchPath $Path)"))
    foreach ($line in $text -split "`n" | Where-Object { $_ }) {
        if ($line -match '^d (.*)$') { [pscustomobject]@{ Type = 'dossier'; Size = $null; Name = $Matches[1] } }
        elseif ($line -match '^f (\d+) (.*)$') { [pscustomobject]@{ Type = 'fichier'; Size = [long]$Matches[1]; Name = $Matches[2] } }
        else { [pscustomobject]@{ Type = '?'; Size = $null; Name = $line.Substring(2) } }
    }
}

function Get-SwitchFile {
    param([Parameter(Mandatory = $true)]$Connection, [Parameter(Mandatory = $true)][string]$Path,
        [Parameter(Mandatory = $true)][string]$Destination)
    $bytes = Invoke-SwitchRequest $Connection "get $(ConvertTo-SwitchPath $Path)"
    $dir = Split-Path -Parent $Destination
    if ($dir) { New-Item -ItemType Directory -Force $dir | Out-Null }
    [System.IO.File]::WriteAllBytes($Destination, $bytes)
    $bytes.Length
}

function Send-SwitchFile {
    param([Parameter(Mandatory = $true)]$Connection, [Parameter(Mandatory = $true)][string]$Source,
        [Parameter(Mandatory = $true)][string]$Path)
    $bytes = [System.IO.File]::ReadAllBytes((Resolve-Path -LiteralPath $Source).Path)
    $null = Invoke-SwitchRequest $Connection "put $($bytes.Length) $(ConvertTo-SwitchPath $Path)" $bytes
    $bytes.Length
}

# Every file of a PC folder to the same place under the Switch folder $Path; the count sent.
function Send-SwitchFolder {
    param([Parameter(Mandatory = $true)]$Connection, [Parameter(Mandatory = $true)][string]$Source, [string]$Path = '')
    $root = (Resolve-Path -LiteralPath $Source).Path.TrimEnd('\')
    $base = (ConvertTo-SwitchPath $Path).TrimEnd('/')
    $count = 0
    foreach ($file in Get-ChildItem -LiteralPath $root -Recurse -File) {
        $rel = $file.FullName.Substring($root.Length + 1).Replace('\', '/')
        $null = Send-SwitchFile $Connection $file.FullName $(if ($base) { "$base/$rel" } else { $rel })
        $count++
    }
    $count
}

function Remove-SwitchItem {
    param([Parameter(Mandatory = $true)]$Connection, [Parameter(Mandatory = $true)][string]$Path)
    $null = Invoke-SwitchRequest $Connection "rm $(ConvertTo-SwitchPath $Path)"
}

# One horizon-ctl command for the running game (status, memory, key tap F3, chat /time set day,
# options video...); its JSON answer.
function Invoke-SwitchControl {
    param([Parameter(Mandatory = $true)]$Connection, [Parameter(Mandatory = $true)][string]$Command)
    $script:Utf8.GetString((Invoke-SwitchRequest $Connection "ctl $Command"))
}

# The game's next frame, as a PNG file on the PC; its size.
function Save-SwitchScreenshot {
    param([Parameter(Mandatory = $true)]$Connection, [Parameter(Mandatory = $true)][string]$Destination)
    $bytes = Invoke-SwitchRequest $Connection 'shot'
    $dir = Split-Path -Parent $Destination
    if ($dir) { New-Item -ItemType Directory -Force $dir | Out-Null }
    [System.IO.File]::WriteAllBytes($Destination, $bytes)
    $bytes.Length
}

# Where the game's threads were, Rate times a second for Seconds (nx-sys `sample`): the samples,
# written to Destination (tools\samples.py reads them); their size. The answer comes once the
# sampling ends: the socket waits that long.
function Save-SwitchSamples {
    param([Parameter(Mandatory = $true)]$Connection, [double]$Seconds = 20, [int]$Rate = 100,
        [Parameter(Mandatory = $true)][string]$Destination)
    $wait = $Connection.Client.ReceiveTimeout
    $Connection.Client.ReceiveTimeout = [int](($Seconds + 60) * 1000)
    try {
        $bytes = Invoke-SwitchRequest $Connection ('sample {0} {1}' -f $Seconds.ToString([Globalization.CultureInfo]::InvariantCulture), $Rate)
    } finally {
        $Connection.Client.ReceiveTimeout = $wait
    }
    $dir = Split-Path -Parent $Destination
    if ($dir) { New-Item -ItemType Directory -Force $dir | Out-Null }
    [System.IO.File]::WriteAllBytes($Destination, $bytes)
    $bytes.Length
}

# Lets the game start when the homebrew waits for the PC (--wait-for-pc).
function Send-SwitchGo {
    param([Parameter(Mandatory = $true)]$Connection)
    $null = Invoke-SwitchRequest $Connection 'go'
}

Export-ModuleMember -Function Find-SwitchAddress, Connect-Switch, Disconnect-Switch, Invoke-SwitchRequest,
    ConvertTo-SwitchPath, Get-SwitchList, Get-SwitchFile, Send-SwitchFile, Send-SwitchFolder, Remove-SwitchItem,
    Invoke-SwitchControl, Save-SwitchScreenshot, Save-SwitchSamples, Send-SwitchGo
