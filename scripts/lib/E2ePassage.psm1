<#
.SYNOPSIS
  One end-to-end passage: runs one `anyvox-cli` command (`run`, `two-way`, `listen`)
  once and samples its footprint (used by e2e-vm.ps1, e2e-vm-call.ps1 and
  e2e-vm-listen.ps1).

.DESCRIPTION
  Starts the console with the given arguments (its standard output and error go to
  files next to the metrics), samples the process every $IntervalMs while it runs (CPU
  time, working set, private bytes), then reads the metrics JSON the console wrote.
  Stops only the process it started (by its PID), if it outlives the timeout or if the
  run is interrupted; a console stopped that way restores nothing itself (the caller
  sets back what it may have left, see e2e-vm-listen.ps1). A missing or unreadable metrics file makes the passage fail.
#>

Import-Module (Join-Path $PSScriptRoot 'ProcessFootprint.psm1')

function Invoke-E2ePassage {
    param(
        [Parameter(Mandatory = $true)][string]$Exe,
        [Parameter(Mandatory = $true)][string[]]$Arguments,
        [Parameter(Mandatory = $true)][string]$MetricsPath,
        [Parameter(Mandatory = $true)][string]$LogStem,
        [int]$Index,
        [string]$Target,
        [int]$IntervalMs = 500,
        [int]$TimeoutSeconds = 180
    )
    if (Test-Path -LiteralPath $MetricsPath) { Remove-Item -LiteralPath $MetricsPath }
    $started = Get-Date
    # Start-Process joins the arguments with spaces: quote those that hold one.
    $quoted = $Arguments | ForEach-Object { if ($_ -match '\s') { '"' + $_ + '"' } else { $_ } }
    $proc = Start-Process -FilePath $Exe -ArgumentList $quoted -NoNewWindow -PassThru `
        -RedirectStandardOutput "$LogStem.out.txt" -RedirectStandardError "$LogStem.err.txt"
    # Keeps the handle open so the exit code stays readable after the process ends.
    $null = $proc.Handle
    $samples = New-Object System.Collections.Generic.List[object]
    $deadline = $started.AddSeconds($TimeoutSeconds)
    $timedOut = $false
    try {
        while (-not $proc.HasExited) {
            $s = Get-ProcessSample $proc
            if ($null -ne $s) { $samples.Add($s) }
            if ((Get-Date) -gt $deadline) {
                $timedOut = $true
                break
            }
            Start-Sleep -Milliseconds $IntervalMs
        }
    } finally {
        # Timeout, Ctrl+C or a sampling error: never leave the console running.
        if (-not $proc.HasExited) {
            Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue
        }
    }
    $proc.WaitForExit()
    $exit = if ($timedOut) { -1 } else { $proc.ExitCode }

    # CPU: average over the whole sampled span, peak over one sampling interval.
    $avg = $null; $peak = $null
    if ($samples.Count -ge 2) {
        $span = ($samples[$samples.Count - 1].At - $samples[0].At).TotalSeconds
        if ($span -gt 0) {
            $avg = 100.0 * ($samples[$samples.Count - 1].CpuSeconds - $samples[0].CpuSeconds) / $span
        }
        for ($i = 1; $i -lt $samples.Count; $i++) {
            $dt = ($samples[$i].At - $samples[$i - 1].At).TotalSeconds
            if ($dt -le 0) { continue }
            $p = 100.0 * ($samples[$i].CpuSeconds - $samples[$i - 1].CpuSeconds) / $dt
            if ($null -eq $peak -or $p -gt $peak) { $peak = $p }
        }
    }
    # A truncated or unreadable file counts as missing: the passage fails.
    $metrics = $null
    $metricsError = $null
    if (Test-Path -LiteralPath $MetricsPath) {
        try {
            $metrics = Get-Content -LiteralPath $MetricsPath -Raw | ConvertFrom-Json -ErrorAction Stop
        } catch {
            $metricsError = 'unreadable metrics file'
        }
    } else {
        $metricsError = 'no metrics file'
    }
    [pscustomobject]@{
        Target            = $Target
        Index             = $Index
        ExitCode          = $exit
        TimedOut          = $timedOut
        Seconds           = [math]::Round(((Get-Date) - $started).TotalSeconds, 1)
        Samples           = $samples.Count
        CpuAveragePercent = $avg
        CpuPeakPercent    = $peak
        PeakWorkingSetMB  = if ($samples.Count) { ($samples | Measure-Object WorkingSetMB -Maximum).Maximum } else { $null }
        PeakPrivateMB     = if ($samples.Count) { ($samples | Measure-Object PrivateMB -Maximum).Maximum } else { $null }
        Metrics           = $metrics
        MetricsError      = $metricsError
        StdErr            = if (Test-Path "$LogStem.err.txt") { (Get-Content "$LogStem.err.txt" -Raw) } else { '' }
    }
}

Export-ModuleMember -Function Invoke-E2ePassage
