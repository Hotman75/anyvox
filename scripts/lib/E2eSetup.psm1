<#
.SYNOPSIS
  Shared setup of the end-to-end scripts of the call and listen modes (used by
  e2e-vm-call.ps1 and e2e-vm-listen.ps1).

.DESCRIPTION
  Builds the console in release (unless asked not to), tells whether the virtual cable
  is installed and describes the commit under test. Throws on failure: the calling
  script turns it into exit code 2.
#>

# Path of the release console, built first unless $NoBuild.
function Initialize-E2eConsole {
    param(
        [Parameter(Mandatory = $true)][string]$Repo,
        [switch]$NoBuild
    )
    if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
        $cargoBin = Join-Path $env:USERPROFILE '.cargo/bin'
        if (Test-Path $cargoBin) { $env:PATH = "$cargoBin$([System.IO.Path]::PathSeparator)$env:PATH" }
    }
    $exe = Join-Path $Repo 'target/release/anyvox-cli.exe'
    if (-not $NoBuild) {
        Write-Host 'e2e: building the console in release...'
        Push-Location $Repo
        try {
            & cargo build --release --locked -p anyvox-cli
            if ($LASTEXITCODE -ne 0) { throw "release build failed (exit $LASTEXITCODE)" }
        } finally { Pop-Location }
    }
    if (-not (Test-Path -LiteralPath $exe)) { throw "console not found: $exe" }
    $exe
}

# Whether the console sees the virtual cable.
function Test-E2eVirtualCable([string]$Exe) {
    $devices = & $Exe devices 2>&1 | Out-String
    [bool]($devices -match '(?m)^Virtual cable: playback end')
}

# Whether the default playback device is a virtual endpoint (as on a VM whose only
# output is the VB-Cable): an application playing there feeds the cable itself.
function Test-E2eDefaultPlaybackVirtual([string]$Exe) {
    $devices = & $Exe devices 2>&1 | Out-String
    $playback = ($devices -split '(?m)^Playback endpoints:')[1]
    if (-not $playback) { return $false }
    $playback = ($playback -split '(?m)^\S')[0]
    [bool]($playback -match '(?m)^\s+\*\s.*\[virtual\]')
}

# Whether per-application capture works on this system.
function Test-E2eAppCapture([string]$Exe) {
    $apps = & $Exe apps 2>&1 | Out-String
    [bool]($apps -match '(?m)^Per-application capture: available')
}

# Short commit of the repository, marked when the tree has uncommitted changes.
function Get-E2eCommit([string]$Repo) {
    if (-not (Get-Command git -ErrorAction SilentlyContinue)) { return 'unknown' }
    $commit = (& git -C $Repo rev-parse --short HEAD 2>$null)
    if (-not $commit) { return 'unknown' }
    $dirty = (& git -C $Repo status --porcelain 2>$null)
    if ($dirty) { "$commit (with uncommitted changes)" } else { $commit }
}

# Writes a speech-like WAV with the console; throws on failure.
function New-E2eSpeech {
    param(
        [Parameter(Mandatory = $true)][string]$Exe,
        [Parameter(Mandatory = $true)][string]$Path,
        [Parameter(Mandatory = $true)][string]$Sentences,
        [int]$GapMs = 3000,
        [int]$Seed = 1,
        [int]$LeadMs = 1000
    )
    & $Exe speech --output $Path --sentences $Sentences --gap-ms $GapMs --seed $Seed --lead-ms $LeadMs | Out-Null
    if ($LASTEXITCODE -ne 0) { throw "could not write the speech file $Path" }
    $Path
}

# Length of a speech file written by New-E2eSpeech, in seconds.
function Get-E2eSpeechSeconds([double[]]$SentenceSeconds, [int]$GapMs, [int]$LeadMs) {
    $LeadMs / 1000 + ($SentenceSeconds | Measure-Object -Sum).Sum + $SentenceSeconds.Count * $GapMs / 1000
}

Export-ModuleMember -Function Initialize-E2eConsole, Test-E2eVirtualCable, Test-E2eDefaultPlaybackVirtual, Test-E2eAppCapture, Get-E2eCommit, New-E2eSpeech, Get-E2eSpeechSeconds
