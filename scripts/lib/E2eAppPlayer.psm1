<#
.SYNOPSIS
  A small application playing a WAV file, standing in for a call application or a video
  in the end-to-end scripts (used by e2e-vm-call.ps1 and e2e-vm-listen.ps1).

.DESCRIPTION
  Starts Windows PowerShell (powershell.exe, part of Windows) playing the file through
  System.Media.SoundPlayer on the default playback endpoint, once or in a loop. The
  console finds it by its stable identifier, the executable path in lower case, as
  `anyvox-cli apps` shows it. That identifier groups every Windows PowerShell process:
  Test-E2ePlayerFree checks none already has an audio session before a player starts,
  so the console captures and lowers the player only. Only the started process is ever
  stopped, by its PID.
#>

# The identifier `anyvox-cli apps` gives the player.
function Get-E2ePlayerId {
    $source = (Get-Command powershell.exe -CommandType Application | Select-Object -First 1).Source
    $source.ToLowerInvariant()
}

# Starts playing $Wav (in a loop with -Loop) and keeps the process alive for
# $HoldSeconds; returns the process.
function Start-E2ePlayer {
    param(
        [Parameter(Mandatory = $true)][string]$Wav,
        [switch]$Loop,
        [int]$HoldSeconds = 120
    )
    $full = [System.IO.Path]::GetFullPath($Wav) -replace "'", "''"
    $play = if ($Loop) { '$p.PlayLooping()' } else { '$p.PlaySync()' }
    $command = "`$p = New-Object System.Media.SoundPlayer '$full'; `$p.Load(); $play; Start-Sleep -Seconds $HoldSeconds"
    $proc = Start-Process -FilePath 'powershell.exe' -ArgumentList @('-NoProfile', '-NonInteractive', '-Command', "`"$command`"") `
        -WindowStyle Hidden -PassThru
    $null = $proc.Handle
    $proc
}

# Whether no Windows PowerShell process has an audio session now (as `anyvox-cli apps`
# lists them), waiting up to $WaitSeconds for one that just ended to go away.
function Test-E2ePlayerFree {
    param(
        [Parameter(Mandatory = $true)][string]$Exe,
        [int]$WaitSeconds = 5
    )
    $pattern = '(?m)\(' + [regex]::Escape((Get-E2ePlayerId)) + '\)\s*$'
    $deadline = (Get-Date).AddSeconds($WaitSeconds)
    while ($true) {
        $apps = & $Exe apps 2>&1 | Out-String
        if ($apps -notmatch $pattern) { return $true }
        if ((Get-Date) -gt $deadline) { return $false }
        Start-Sleep -Milliseconds 500
    }
}

# Stops the player started by Start-E2ePlayer (by its PID only).
function Stop-E2ePlayer($Process) {
    if ($null -eq $Process) { return }
    if (-not $Process.HasExited) {
        Stop-Process -Id $Process.Id -Force -ErrorAction SilentlyContinue
    }
    $Process.WaitForExit(5000) | Out-Null
}

Export-ModuleMember -Function Get-E2ePlayerId, Test-E2ePlayerFree, Start-E2ePlayer, Stop-E2ePlayer
