<#
.SYNOPSIS
  Budgets of the end-to-end run and their verdicts (used by e2e-vm.ps1).

.DESCRIPTION
  Turns the measurements of all passages of one target (file or cable) into a list of
  checks. Each check carries its value, its budget, where the budget comes from and a
  verdict: OK, KO, or INFO when nothing sets a budget (the value is recorded only).
  Limits keys: InjectedLatencyMs, ExpectedSentences, MinCompleteness, TailSeconds,
  MaxCpuAveragePercent, MaxCpuPeakPercent, MaxWorkingSetMB.
#>

Import-Module (Join-Path $PSScriptRoot 'E2eStats.psm1')

# One check. $Compare is 'max' (value must stay at or under the budget), 'min' (at or
# above) or 'info' (no budget). A missing value fails a budgeted check.
function New-BudgetCheck {
    param(
        [string]$Name,
        $Value,
        [string]$Unit,
        [string]$Compare = 'info',
        $Budget = $null,
        [string]$Source = '',
        [string]$Note = ''
    )
    $verdict = switch ($Compare) {
        'max' { if ($null -ne $Value -and [double]$Value -le [double]$Budget) { 'OK' } else { 'KO' } }
        'min' { if ($null -ne $Value -and [double]$Value -ge [double]$Budget) { 'OK' } else { 'KO' } }
        default { 'INFO' }
    }
    [pscustomobject]@{
        Name    = $Name
        Value   = $Value
        Unit    = $Unit
        Compare = $Compare
        Budget  = $Budget
        Source  = $Source
        Note    = $Note
        Verdict = $verdict
    }
}

# Sources of the budgets, quoted in the report.
$script:Plan = @{
    Criterion2 = 'PLAN, end-to-end criterion 2: translated voice < 3 s after the sentence starts (median; p95 recorded)'
    OurShare   = 'PLAN, pitfalls, latency: our share at most 250 ms'
    Truncation = 'PLAN, pitfalls, truncated sentences; H33 (adaptive tail)'
    Errors     = 'PLAN, J0-3 / J1-15: no protocol or engine error'
    Holes      = 'PLAN, J1-6 / J1-8: no hole in the output'
    Sessions   = 'PLAN, state machine: one warm session, renewal only from 55 min'
    Footprint  = 'Provisional: PLAN (lightness, J0-7) fixes no CPU or memory figure for the engine'
}

# The checks of one target, from its passages (see e2e-vm.ps1 for their shape) and the
# script's limits.
function Get-TargetChecks {
    param(
        [object[]]$Passages,
        [hashtable]$Limits
    )
    $metrics = @($Passages | Where-Object { $null -ne $_.Metrics } | ForEach-Object { $_.Metrics })
    $sentences = @($metrics | ForEach-Object { $_.sentences })
    $heard = @($sentences | Where-Object { $null -ne $_.heard_start_ms })
    $startToFirst = Get-Summary @($heard | ForEach-Object { $_.start_to_first_ms })
    $endToFirst = Get-Summary @($heard | ForEach-Object { $_.end_to_first_ms })
    $endToLast = Get-Summary @($heard | ForEach-Object { $_.end_to_last_ms })
    $engine = Get-Summary @($metrics | ForEach-Object { $_.engine_latencies_ms })
    $completeness = Get-Summary @($sentences | ForEach-Object { $_.completeness })
    $injected = [double]$Limits.InjectedLatencyMs
    $ourShare = if ($null -ne $startToFirst.Median) { $startToFirst.Median - $injected } else { $null }
    $sum = { param($name) [double](($metrics | Measure-Object -Property $name -Sum).Sum) }
    $failed = @($Passages | Where-Object { $_.ExitCode -ne 0 -or $null -eq $_.Metrics }).Count
    $errorCodes = @($metrics | ForEach-Object { $_.errors } | Sort-Object -Unique)
    $sessions = @($metrics | ForEach-Object { [double]$_.sessions })
    $reconnections = ($sessions | ForEach-Object { [math]::Max($_ - 1, 0) } | Measure-Object -Sum).Sum
    $underrun = @($metrics | Where-Object { $null -ne $_.underrun_samples } | ForEach-Object { [double]$_.underrun_samples })
    $cpuAvg = Get-Summary @($Passages | ForEach-Object { $_.CpuAveragePercent })
    $cpuPeak = Get-Summary @($Passages | ForEach-Object { $_.CpuPeakPercent })
    $wsPeak = Get-Summary @($Passages | ForEach-Object { $_.PeakWorkingSetMB })
    $privatePeak = Get-Summary @($Passages | ForEach-Object { $_.PeakPrivateMB })
    $detected = @($metrics | ForEach-Object { @($_.sentences).Count })
    # A passage without metrics detected nothing.
    $miscounted = @($detected | Where-Object { $_ -ne $Limits.ExpectedSentences }).Count +
        @($Passages | Where-Object { $null -eq $_.Metrics }).Count
    $glitched = @($metrics | Where-Object { $null -ne $_.capture_glitched_samples } | ForEach-Object { [double]$_.capture_glitched_samples })
    $outputs = Get-Summary @($metrics | ForEach-Object { [double]$_.output_seconds - [double]$_.input_seconds })

    $checks = @(
        New-BudgetCheck 'Speech start to first translated sound, median' $startToFirst.Median 'ms' 'max' 3000 $script:Plan.Criterion2 `
            "Includes the $injected ms injected by the fake server; real service latency is 1.6-2.7 s (J0-3, J0-4)."
        New-BudgetCheck 'Speech start to first translated sound, p95' $startToFirst.P95 'ms' 'info' $null $script:Plan.Criterion2
        New-BudgetCheck 'Our share, upper bound (median above minus injected latency)' $ourShare 'ms' 'info' $null $script:Plan.OurShare `
            ('Not judged here: besides the engine, it holds the fake server''s own pacing (it answers a whole 250 ms input block at a time, ' +
            'so 0 to 250 ms depending on where speech falls in its blocks) and the 200 ms output buffer of the test sink or cable, neither of ' +
            'which can be told apart from the signal. The engine''s share proper is to be measured against the real service (J1-20).')
        New-BudgetCheck 'Speech end to first translated sound, median' $endToFirst.Median 'ms' 'info' $null '' `
            'Negative when the translation starts while the sentence is still spoken (the fake echoes at once).'
        New-BudgetCheck 'Speech end to first translated sound, p95' $endToFirst.P95 'ms' 'info'
        New-BudgetCheck 'Speech end to end of translated sound, median' $endToLast.Median 'ms' 'info'
        New-BudgetCheck 'Speech end to end of translated sound, p95' $endToLast.P95 'ms' 'info'
        New-BudgetCheck 'Passages whose sentence count differs from the speech file' $miscounted 'passages' 'max' 0 '' `
            "Expected $($Limits.ExpectedSentences) sentences per passage; detected: $($detected -join ', ')."
        New-BudgetCheck 'Sentences with no translated sound' ($sentences.Count - $heard.Count) 'sentences' 'max' 0 $script:Plan.Truncation
        New-BudgetCheck 'Completeness, lowest (heard length / spoken length)' $completeness.Min 'ratio' 'min' $Limits.MinCompleteness $script:Plan.Truncation `
            'The fake echoes the speech, so a cut end shows as a ratio under 1. Tolerance of the segmentation: 10 ms frames.'
        New-BudgetCheck 'Output length beyond the input, median' $outputs.Median 's' 'info' $null '' `
            "Expected near the tail kept after the input ($($Limits.TailSeconds) s)."
        New-BudgetCheck 'Failed passages' $failed 'passages' 'max' 0 $script:Plan.Errors
        New-BudgetCheck 'Engine error codes' $errorCodes.Count 'codes' 'max' 0 $script:Plan.Errors ($errorCodes -join ', ')
        New-BudgetCheck 'Translated blocks lost before playback' (& $sum 'dropped_translation') 'blocks' 'max' 0 $script:Plan.Holes
        New-BudgetCheck 'Captured chunks dropped before the service' (& $sum 'dropped_outgoing') 'chunks' 'max' 0 $script:Plan.Holes
        New-BudgetCheck 'Sound heard before any sentence' (& $sum 'stray_heard_segments') 'segments' 'max' 0 $script:Plan.Holes `
            'Anything heard before the first sentence (original voice or noise leaking into the call).'
        New-BudgetCheck 'Reconnections (sessions beyond one per passage)' $reconnections 'sessions' 'max' 0 $script:Plan.Sessions `
            'A 55-min renewal cannot happen in a short run: covered in fake time by the J1-8 tests.'
        New-BudgetCheck 'Send refusals (chunks queued and sent again)' (& $sum 'send_errors') 'blocks' 'info'
        New-BudgetCheck 'Engine-reported latency, median' $engine.Median 'ms' 'info' $null '' `
            "As shown in the app (onset to first block written, before the output device). Max $($engine.Max) ms."
        New-BudgetCheck 'CPU, average over a passage (worst passage)' $cpuAvg.Max '% of one core' 'max' $Limits.MaxCpuAveragePercent $script:Plan.Footprint `
            'Whole console process: engine plus the in-process fake server and its client.'
        New-BudgetCheck 'CPU, peak over 0.5 s' $cpuPeak.Max '% of one core' 'max' $Limits.MaxCpuPeakPercent $script:Plan.Footprint
        New-BudgetCheck 'Working set, peak' $wsPeak.Max 'MB' 'max' $Limits.MaxWorkingSetMB $script:Plan.Footprint
        New-BudgetCheck 'Private bytes, peak' $privatePeak.Max 'MB' 'info'
    )
    if ($underrun.Count -gt 0) {
        $checks += New-BudgetCheck 'Output underrun (silence the device had to invent)' (($underrun | Measure-Object -Sum).Sum) 'samples' 'max' 0 $script:Plan.Holes
    }
    if ($glitched.Count -gt 0) {
        $checks += New-BudgetCheck 'Cable capture: samples lost (read too late)' (($glitched | Measure-Object -Sum).Sum) 'samples' 'max' 0 $script:Plan.Holes `
            'A loss in the recorder would show as a hole or a cut sentence that the engine did not cause.'
    }
    $checks
}

Export-ModuleMember -Function New-BudgetCheck, Get-TargetChecks
