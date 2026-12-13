<#
.SYNOPSIS
  Budgets of the two-way call run and their verdicts (used by e2e-vm-call.ps1).

.DESCRIPTION
  Turns the measurements of all passages of one scenario (`two-way --metrics-json`)
  into checks, per direction (outbound: microphone to the call; inbound: call to the
  user) and for the whole call (sessions, errors, echo, footprint).
  Limits keys: InjectedLatencyMs, ExpectedSentences, MinCompleteness, MaxSessions,
  OutboundLeakJudged, MaxCpuAveragePercent, MaxCpuPeakPercent, MaxWorkingSetMB.
#>

Import-Module (Join-Path $PSScriptRoot 'E2eStats.psm1')
Import-Module (Join-Path $PSScriptRoot 'E2eBudgets.psm1')

$script:Plan = @{
    Criterion2 = 'PLAN, end-to-end criterion 2: translated voice < 3 s after the sentence starts (median; p95 recorded)'
    Truncation = 'PLAN, pitfalls, truncated sentences; H33 (adaptive tail)'
    Errors     = 'PLAN, J0-3 / J1-15: no protocol or engine error'
    Holes      = 'PLAN, J1-6 / J1-8: no hole in the output'
    Sessions   = 'PLAN, J2-2: two directions, at most 3 simultaneous sessions (quota shared)'
    Echo       = 'PLAN, J2-3: the call''s echo of our translation is not sent back to translation'
    Footprint  = 'Provisional: PLAN (lightness, J0-7) fixes no CPU or memory figure for the engine'
}

# Checks of one direction ('outbound' or 'inbound') over the passages' metrics.
function Get-DirectionChecks {
    param(
        [object[]]$Metrics,
        [string]$Direction,
        [hashtable]$Limits,
        [bool]$LeakJudged = $true,
        [string]$LeakNote = ''
    )
    $label = if ($Direction -eq 'outbound') { 'Outbound (microphone to call)' } else { 'Inbound (call to user)' }
    $blocks = @($Metrics | ForEach-Object { $_.$Direction })
    $sentences = @($blocks | ForEach-Object { $_.sentences })
    $heard = @($sentences | Where-Object { $null -ne $_.heard_start_ms })
    $startToFirst = Get-Summary @($heard | ForEach-Object { $_.start_to_first_ms })
    $endToLast = Get-Summary @($heard | ForEach-Object { $_.end_to_last_ms })
    $completeness = Get-Summary @($sentences | ForEach-Object { $_.completeness })
    $engine = Get-Summary @($blocks | ForEach-Object { $_.engine_latencies_ms })
    $sum = { param($name) [double](($blocks | Measure-Object -Property $name -Sum).Sum) }
    $detected = @($blocks | ForEach-Object { @($_.sentences).Count })
    $miscounted = @($detected | Where-Object { $_ -ne $Limits.ExpectedSentences }).Count
    $leakCompare = if ($LeakJudged) { 'max' } else { 'info' }
    $underrun = @($blocks | Where-Object { $null -ne $_.underrun_samples } | ForEach-Object { [double]$_.underrun_samples })
    $glitched = @($blocks | Where-Object { $null -ne $_.capture_glitched_samples } | ForEach-Object { [double]$_.capture_glitched_samples })
    $checks = @(
        New-BudgetCheck "$($label): speech start to first translated sound, median" $startToFirst.Median 'ms' 'max' 3000 $script:Plan.Criterion2 `
            "Includes the $($Limits.InjectedLatencyMs) ms injected by the fake server."
        New-BudgetCheck "$($label): speech start to first translated sound, p95" $startToFirst.P95 'ms' 'info'
        New-BudgetCheck "$($label): speech end to end of translated sound, median" $endToLast.Median 'ms' 'info'
        New-BudgetCheck "$($label): passages whose sentence count differs" $miscounted 'passages' 'max' 0 '' `
            "Expected $($Limits.ExpectedSentences) per passage; detected: $($detected -join ', ')."
        New-BudgetCheck "$($label): sentences with no translated sound" ($sentences.Count - $heard.Count) 'sentences' 'max' 0 $script:Plan.Truncation
        New-BudgetCheck "$($label): completeness, lowest" $completeness.Min 'ratio' 'min' $Limits.MinCompleteness $script:Plan.Truncation
        New-BudgetCheck "$($label): other direction's sentences heard on this output" (& $sum 'crossed_sentences') 'sentences' $leakCompare 0 $script:Plan.Echo $LeakNote
        New-BudgetCheck "$($label): sound heard before any sentence" (& $sum 'stray_heard_segments') 'segments' $leakCompare 0 $script:Plan.Holes $LeakNote
        New-BudgetCheck "$($label): translated blocks lost before playback" (& $sum 'dropped_translation') 'blocks' 'max' 0 $script:Plan.Holes
        New-BudgetCheck "$($label): captured chunks dropped before the service" (& $sum 'dropped_outgoing') 'chunks' 'max' 0 $script:Plan.Holes
        New-BudgetCheck "$($label): send refusals" (& $sum 'send_errors') 'blocks' 'info'
        New-BudgetCheck "$($label): engine-reported latency, median" $engine.Median 'ms' 'info' $null '' "Max $($engine.Max) ms."
    )
    if ($underrun.Count -gt 0) {
        $checks += New-BudgetCheck "$($label): output underrun" (($underrun | Measure-Object -Sum).Sum) 'samples' 'info' $null $script:Plan.Holes `
            'Silence the recording sink had to invent (start and end of each translated stretch included).'
    }
    if ($glitched.Count -gt 0) {
        $checks += New-BudgetCheck "$($label): capture samples lost" (($glitched | Measure-Object -Sum).Sum) 'samples' 'max' 0 $script:Plan.Holes
    }
    $checks
}

# The checks of one scenario.
function Get-CallChecks {
    param(
        [object[]]$Passages,
        [hashtable]$Limits
    )
    $metrics = @($Passages | Where-Object { $null -ne $_.Metrics } | ForEach-Object { $_.Metrics })
    $failed = @($Passages | Where-Object { $_.ExitCode -ne 0 -or $null -eq $_.Metrics }).Count
    $errorCodes = @($metrics | ForEach-Object { $_.errors } | Sort-Object -Unique)
    $sessions = Get-Summary @($metrics | ForEach-Object { $_.sessions })
    # Measured only when the call is a real application (null for a file call).
    $echoMeasured = @($metrics | Where-Object { $null -ne $_.echo_in_capture })
    $echo = if ($echoMeasured.Count -gt 0) { [double](($echoMeasured | Measure-Object -Property echo_in_capture -Sum).Sum) } else { $null }
    $opened = Get-Summary @($metrics | Where-Object { $null -ne $_.capture_opened } | ForEach-Object { $_.capture_opened })
    $cpuAvg = Get-Summary @($Passages | ForEach-Object { $_.CpuAveragePercent })
    $cpuPeak = Get-Summary @($Passages | ForEach-Object { $_.CpuPeakPercent })
    $wsPeak = Get-Summary @($Passages | ForEach-Object { $_.PeakWorkingSetMB })
    $checks = @(
        New-BudgetCheck 'Failed passages' $failed 'passages' 'max' 0 $script:Plan.Errors
        New-BudgetCheck 'Engine error codes' $errorCodes.Count 'codes' 'max' 0 $script:Plan.Errors ($errorCodes -join ', ')
        New-BudgetCheck 'Sessions per passage, highest' $sessions.Max 'sessions' 'max' $Limits.MaxSessions $script:Plan.Sessions `
            "Connections the fake server received over the passage (lowest $($sessions.Min)); no renewal can happen in a short run."
        New-BudgetCheck 'Sounds captured from the call while our translation played' $echo 'sounds' 'info' $null $script:Plan.Echo `
            'Not judged: structurally zero on this VM (the player never plays our translation back, the other party speaks after us), to be measured on a real PC with a real call application. Our voice or its translation found in what the engine captured from the call application; none (-) when the call is a file.'
    )
    if ($opened.Count -gt 0) {
        $checks += New-BudgetCheck 'Application capture opened, per passage (highest)' $opened.Max 'times' 'max' 1 '' `
            'More than once would mean the capture was lost and reopened during the call.'
    }
    $checks += Get-DirectionChecks -Metrics $metrics -Direction 'outbound' -Limits $Limits `
        -LeakJudged $Limits.OutboundLeakJudged -LeakNote $Limits.OutboundLeakNote
    $checks += Get-DirectionChecks -Metrics $metrics -Direction 'inbound' -Limits $Limits
    $checks += @(
        New-BudgetCheck 'CPU, average over a passage (worst passage)' $cpuAvg.Max '% of one core' 'max' $Limits.MaxCpuAveragePercent $script:Plan.Footprint `
            'Whole console process: engine, both directions, the in-process fake server and its clients.'
        New-BudgetCheck 'CPU, peak over 0.5 s' $cpuPeak.Max '% of one core' 'max' $Limits.MaxCpuPeakPercent $script:Plan.Footprint
        New-BudgetCheck 'Working set, peak' $wsPeak.Max 'MB' 'max' $Limits.MaxWorkingSetMB $script:Plan.Footprint `
            'Includes the test''s own buffers: both recordings and, with a real application, a copy of its capture, about 7.7 MB per 40 s each.'
    )
    $checks
}

Export-ModuleMember -Function Get-CallChecks
