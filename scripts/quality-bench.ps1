#Requires -Version 7
<#
.SYNOPSIS
  Free bench of the translation quality: words lost at the beginning, middle and end.

.DESCRIPTION
  For each <name>.wav of the corpus folder (with its reference text <name>.ref.txt, the
  expected translation), each pass and each run:
    1. translates the file (reference: the reference executable, with 1 s of
       silence before and 4 s after; product: `anyvox-cli run --free-key`, which waits
       after the input until the engine is at rest and its playback buffer empty, at most
       -MaxTailSec; fake: `anyvox-cli run` against the fake Gemini server with
       jitter, no cost, only the playback counters are meaningful);
    2. transcribes the translated audio with faster-whisper (scripts/transcribe.py);
    3. counts the lost words with `anyvox-cli word-loss`.
  Then writes results.csv and report.md (mean and worst case per file, pass and burst
  factor).

  The reference and product passes use the free Gemini key of the Windows Credential
  Manager (target anyvox-dev/gemini-free-key): no cost, but the free key is rate
  limited, so sessions run one at a time unless -Parallel says otherwise (2 at most).
  Nothing here prints a key; the reference and transcribed texts stay in the output
  folder. The corpus is kept outside the public repository.

.PARAMETER Corpus
  Folder with x.wav and x.ref.txt pairs (16-bit PCM WAV, any rate).

.PARAMETER Runs
  Runs per file and pass (default 10).

.PARAMETER Target
  Language of the translation (default fr).

.PARAMETER Source
  Language spoken in the files (default en).

.PARAMETER WhisperPython
  python.exe that has numpy and faster-whisper installed.

.PARAMETER WhisperModel
  faster-whisper model (default small).

.PARAMETER Out
  Output folder (default quality-bench-<date> in the current folder).

.PARAMETER Pass
  reference, product, fake (one or several, comma separated; default product).

.PARAMETER ReferenceExe
  Reference executable for the reference pass; it takes
  `wav --input --output --target --free-key`.

.PARAMETER BurstFactor
  Burst factors to compare (for example 4,2,1), for the product and fake passes: each is
  passed as `--burst-factor` and adds a dimension to the report. Default: the engine's own.

.PARAMETER MaxTailSec
  Longest wait after the input ends, for the product and fake passes (default 30).

.PARAMETER CliExe
  anyvox-cli.exe (default: the most recent of target\release and target\debug of the repository).

.PARAMETER JitterMs
  Jitter of the fake server for the fake pass (default 150).

.PARAMETER Parallel
  Sessions at the same time, 1 or 2 (default 1).

.PARAMETER TimeoutSec
  Longest wait for one translation (default 300).
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Corpus,
    [int]$Runs = 10,
    [string]$Target = 'fr',
    [string]$Source = 'en',
    [string]$WhisperPython,
    [string]$WhisperModel = 'small',
    [string]$Out,
    [ValidateSet('reference', 'product', 'fake')][string[]]$Pass = @('product'),
    [string]$ReferenceExe,
    [int[]]$BurstFactor = @(),
    [int]$MaxTailSec = 30,
    [string]$CliExe,
    [int]$JitterMs = 150,
    [ValidateRange(1, 2)][int]$Parallel = 1,
    [int]$TimeoutSec = 300
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

$repo = Split-Path -Parent $PSScriptRoot
if (-not $Out) { $Out = Join-Path (Get-Location) ("quality-bench-{0:yyyyMMdd-HHmmss}" -f (Get-Date)) }
if (-not $CliExe) {
    # The most recently built of the two.
    $CliExe = @('release', 'debug') | ForEach-Object { Join-Path $repo "target\$_\anyvox-cli.exe" } |
        Where-Object { Test-Path $_ } | Sort-Object { (Get-Item $_).LastWriteTime } -Descending |
        Select-Object -First 1
}
if (-not $CliExe -or -not (Test-Path $CliExe)) { throw 'anyvox-cli.exe not found: build it or pass -CliExe.' }
if (-not $WhisperPython -or -not (Test-Path $WhisperPython)) {
    throw '-WhisperPython (python.exe with numpy and faster-whisper) is required.'
}
if ($Pass -contains 'reference' -and (-not $ReferenceExe -or -not (Test-Path $ReferenceExe))) {
    throw '-ReferenceExe (reference executable) is required for the reference pass.'
}

$files = Get-ChildItem -Path $Corpus -Filter '*.wav' -File |
    Where-Object { Test-Path (Join-Path $Corpus ($_.BaseName + '.ref.txt')) }
if (-not $files) { throw "No x.wav with x.ref.txt in $Corpus." }
New-Item -ItemType Directory -Force -Path $Out | Out-Null
$wavTool = Join-Path $PSScriptRoot 'quality_wav.py'
$transcribeTool = Join-Path $PSScriptRoot 'transcribe.py'
# numpy and faster-whisper live in the whisper environment.
$python = $WhisperPython

function Invoke-Python([string[]]$Arguments) {
    & $python -I @Arguments
    if ($LASTEXITCODE -ne 0) { throw "python failed ($($Arguments[0]))" }
}

# Quote for the Windows command line: escape quotes, double trailing backslashes.
function Format-Arg([string]$Value) { '"' + ($Value.Replace('"', '\"') -replace '(\\+)$', '$1$1') + '"' }

# --- jobs ---------------------------------------------------------------------------
$jobs = [System.Collections.Generic.List[object]]::new()
foreach ($passName in $Pass) {
    $dir = Join-Path $Out $passName
    New-Item -ItemType Directory -Force -Path $dir | Out-Null
    foreach ($file in $files) {
        $name = $file.BaseName
        $inputWav = Join-Path $dir "$name.in.wav"
        $lead = if ($passName -eq 'reference') { 1 } else { 0 }
        $tail = if ($passName -eq 'reference') { 4 } else { 0 }
        Invoke-Python @($wavTool, '--input', $file.FullName, '--output', $inputWav,
            '--rate', '48000', '--lead', $lead, '--tail', $tail)
        # Burst factors apply to the engine passes only; one unnamed variant (0) otherwise.
        # (An if expression yielding @($null) unrolls to $null, which foreach skips.)
        [int[]]$bursts = @(0)
        if ($passName -ne 'reference' -and $BurstFactor.Count -gt 0) { $bursts = $BurstFactor }
        foreach ($burstValue in $bursts) {
            $burst = if ($burstValue -gt 0) { $burstValue } else { $null }
            $burstArgs = if ($null -ne $burst) { @('--burst-factor', "$burst") } else { @() }
            $label = if ($null -ne $burst) { "$name-b$burst" } else { $name }
            foreach ($run in 1..$Runs) {
                $stem = Join-Path $dir ("{0}-{1:00}" -f $label, $run)
                $metrics = "$stem.metrics.json"
                $arguments = switch ($passName) {
                    'reference' { @('wav', '--input', $inputWav, '--output', "$stem.wav", '--target', $Target,
                            '--free-key', '--tail-secs', '5') }
                    'product' { @('run', '--input', $inputWav, '--output', "$stem.wav",
                            '--languages', "${Source}:$Target", '--free-key', '--max-tail-secs', $MaxTailSec,
                            '--metrics-json', $metrics) + $burstArgs }
                    'fake' { @('run', '--input', $inputWav, '--output', "$stem.wav",
                            '--languages', "${Source}:$Target", '--jitter-ms', $JitterMs,
                            '--max-tail-secs', $MaxTailSec, '--metrics-json', $metrics) + $burstArgs }
                }
                $jobs.Add([pscustomobject]@{
                        Pass = $passName; Name = $name; Burst = $burst; Run = $run; Stem = $stem; Metrics = $metrics
                        Exe = if ($passName -eq 'reference') { $ReferenceExe } else { $CliExe }
                        Arguments = $arguments; Reference = Join-Path $Corpus "$name.ref.txt"
                        Ok = $false
                    })
            }
        }
    }
}

# --- translation, at most -Parallel at a time -----------------------------------------
function Wait-Slot([System.Collections.Generic.List[object]]$Running, [int]$Max) {
    while ($Running.Count -ge $Max -and $Running.Count -gt 0) {
        foreach ($item in @($Running)) {
            $process = $item.Process
            if ($process.HasExited) {
                $item.Job.Ok = ($process.ExitCode -eq 0) -and (Test-Path "$($item.Job.Stem).wav")
                $Running.Remove($item) | Out-Null
            } elseif (((Get-Date) - $item.Started).TotalSeconds -gt $TimeoutSec) {
                Stop-Process -Id $process.Id -Force
                $Running.Remove($item) | Out-Null
            }
        }
        if ($Running.Count -ge $Max -and $Running.Count -gt 0) { Start-Sleep -Milliseconds 300 }
    }
}

$running = [System.Collections.Generic.List[object]]::new()
$done = 0
foreach ($job in $jobs) {
    Wait-Slot $running $Parallel
    $done++
    $burstText = if ($null -ne $job.Burst) { " burst $($job.Burst)" } else { '' }
    Write-Host ("[{0}/{1}] {2} {3}{4} run {5}" -f $done, $jobs.Count, $job.Pass, $job.Name, $burstText, $job.Run)
    $process = Start-Process -FilePath $job.Exe -ArgumentList (($job.Arguments | ForEach-Object { Format-Arg "$_" }) -join ' ') `
        -NoNewWindow -PassThru -RedirectStandardOutput "$($job.Stem).out.log" -RedirectStandardError "$($job.Stem).err.log"
    $running.Add([pscustomobject]@{ Process = $process; Job = $job; Started = Get-Date })
}
Wait-Slot $running 0   # drain

# --- transcription (one model load per bench) -----------------------------------------
$toTranscribe = $jobs | Where-Object { $_.Ok -and $_.Pass -ne 'fake' }
if ($toTranscribe) {
    $pairs = foreach ($job in $toTranscribe) { '--pair'; "$($job.Stem).wav"; "$($job.Stem).txt" }
    Invoke-Python (@($transcribeTool, '--language', $Target, '--model', $WhisperModel) + $pairs)
}

# --- word loss and rows ---------------------------------------------------------------
$rows = foreach ($job in $jobs) {
    $row = [ordered]@{
        pass = $job.Pass; burst = $job.Burst; file = $job.Name; run = $job.Run; ok = [int]$job.Ok
        reference_words = $null; lost = $null; inserted = $null; substituted = $null
        begin_lost = $null; middle_lost = $null; end_lost = $null
        first_sentence_lost = $null; last_sentence_lost = $null
        gaps = $null; gap_ms = $null; stream_ends = $null; early_stream_ends = $null
    }
    if ($job.Ok -and $job.Pass -ne 'fake') {
        $json = & $CliExe word-loss --reference $job.Reference --heard "$($job.Stem).txt" | ConvertFrom-Json
        $row.reference_words = $json.reference_words; $row.lost = $json.lost
        $row.inserted = $json.inserted; $row.substituted = $json.substituted
        $row.begin_lost = $json.begin_lost; $row.middle_lost = $json.middle_lost; $row.end_lost = $json.end_lost
        $row.first_sentence_lost = $json.first_sentence_lost; $row.last_sentence_lost = $json.last_sentence_lost
    }
    if ($job.Ok -and (Test-Path $job.Metrics)) {
        $playback = (Get-Content -Raw $job.Metrics | ConvertFrom-Json).playback
        $row.gaps = $playback.gaps; $row.gap_ms = $playback.gap_ms
        $row.stream_ends = $playback.stream_ends; $row.early_stream_ends = $playback.early_stream_ends
    }
    [pscustomobject]$row
}
$rows | Export-Csv -Path (Join-Path $Out 'results.csv') -Encoding utf8

# --- report ---------------------------------------------------------------------------
function Format-Stat($Values) {
    $numbers = @($Values | Where-Object { $null -ne $_ })
    if ($numbers.Count -eq 0) { return '-' }
    $stats = $numbers | Measure-Object -Average -Maximum
    '{0:N1} / {1:N0}' -f $stats.Average, $stats.Maximum
}

$report = [System.Text.StringBuilder]::new()
[void]$report.AppendLine("# Quality bench ($(Get-Date -Format 'yyyy-MM-dd HH:mm'))")
[void]$report.AppendLine()
[void]$report.AppendLine("Runs per file and pass: $Runs. Target: $Target. Whisper model: $WhisperModel. Cells: mean / worst case.")
[void]$report.AppendLine()
[void]$report.AppendLine('| Pass | Burst | File | Runs ok | Ref. words | Lost | Inserted | Subst. | Begin | Middle | End | 1st sent. | Last sent. | Gaps | Gap ms | Early ends |')
[void]$report.AppendLine('|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|')
foreach ($group in ($rows | Group-Object pass, burst, file)) {
    $g = $group.Group
    $ref = ($g | Where-Object { $null -ne $_.reference_words } | Select-Object -First 1).reference_words
    $cells = @(
        $g[0].pass, $(if ($null -ne $g[0].burst) { $g[0].burst } else { '-' }), $g[0].file, ('{0}/{1}' -f @($g | Where-Object ok).Count, $g.Count), $(if ($ref) { $ref } else { '-' }),
        (Format-Stat $g.lost), (Format-Stat $g.inserted), (Format-Stat $g.substituted),
        (Format-Stat $g.begin_lost), (Format-Stat $g.middle_lost), (Format-Stat $g.end_lost),
        (Format-Stat $g.first_sentence_lost), (Format-Stat $g.last_sentence_lost),
        (Format-Stat $g.gaps), (Format-Stat $g.gap_ms), (Format-Stat $g.early_stream_ends)
    )
    [void]$report.AppendLine('| ' + ($cells -join ' | ') + ' |')
}
$reportPath = Join-Path $Out 'report.md'
$report.ToString() | Set-Content -Path $reportPath -Encoding utf8
Write-Host ''
Get-Content $reportPath
Write-Host ''
Write-Host "Report: $reportPath"
Write-Host "CSV:    $(Join-Path $Out 'results.csv')"
if (@($rows | Where-Object { -not $_.ok }).Count -gt 0) { exit 1 }
