<#
.SYNOPSIS
  Budgets of the Listen mode run and their verdicts (used by e2e-vm-listen.ps1).

.DESCRIPTION
  Turns the measurements of all passages of one scenario (`listen --metrics-json`)
  into checks: the listened application's level (lowered only while the translation
  plays, to the chosen depth, always given back its own level), the gain compensation,
  the translation (latency, sentences heard), sessions, errors and footprint.
  Limits keys: InjectedLatencyMs, ExpectStopWhileLowered, NotRestored, LevelTolerance,
  MinAtDepthRatio, DepthMargin, LoudnessToleranceDb, CutMarginMs, MaxSessions,
  MaxCpuAveragePercent, MaxCpuPeakPercent, MaxWorkingSetMB.
#>

Import-Module (Join-Path $PSScriptRoot 'E2eStats.psm1')
Import-Module (Join-Path $PSScriptRoot 'E2eBudgets.psm1')

$script:Plan = @{
    Criterion2 = 'PLAN, end-to-end criterion 2: translated voice < 3 s after the sentence starts (median; p95 recorded)'
    Errors     = 'PLAN, J0-3 / J1-15: no protocol or engine error'
    Lowering   = 'PLAN, J2-6: the listened application is lowered only while the translation plays'
    Restore    = 'PLAN, J2-6: the application always gets its own level back (stop, quit)'
    Gain       = 'PLAN, J2-6 / H31: the capture follows the application volume, the gain compensates it'
    Sessions   = 'PLAN, J2-2: at most 3 simultaneous sessions (quota shared)'
    Footprint  = 'Provisional: PLAN (lightness, J0-7) fixes no CPU or memory figure for the engine'
}

# Largest distance between a level and the application's own one, over the passages.
function Get-LevelGap([object[]]$Metrics, [string]$Field) {
    $gaps = @($Metrics | ForEach-Object {
            if ($null -eq $_.$Field -or $null -eq $_.own_level) { 1.0 } else { [math]::Abs([double]$_.$Field - [double]$_.own_level) }
        })
    if ($gaps.Count -eq 0) { return $null }
    ($gaps | Measure-Object -Maximum).Maximum
}

# The checks of one scenario.
function Get-ListenChecks {
    param(
        [object[]]$Passages,
        [hashtable]$Limits
    )
    $metrics = @($Passages | Where-Object { $null -ne $_.Metrics } | ForEach-Object { $_.Metrics })
    $failed = @($Passages | Where-Object { $_.ExitCode -ne 0 -or $null -eq $_.Metrics }).Count
    $errorCodes = @($metrics | ForEach-Object { $_.errors } | Sort-Object -Unique)
    $sessions = Get-Summary @($metrics | ForEach-Object { $_.sessions })
    $journal = [double](($metrics | Measure-Object -Property journal_after -Sum).Sum)
    $outside = [double](($metrics | Measure-Object -Property lowered_outside_translation -Sum).Sum)
    $atDepth = Get-Summary @($metrics | ForEach-Object { if ($null -eq $_.at_depth_ratio) { 0 } else { $_.at_depth_ratio } })
    # A passage without a level read leaves the value missing: the check fails.
    $unread = @($metrics | Where-Object { $null -eq $_.min_factor -or $null -eq $_.depth }).Count
    $overDepth = @($metrics | Where-Object { $null -ne $_.min_factor -and $null -ne $_.depth } |
            ForEach-Object { [double]$_.min_factor - [double]$_.depth })
    $deepest = if ($unread -eq 0 -and $overDepth.Count -gt 0) { ($overDepth | Measure-Object -Maximum).Maximum } else { $null }
    $ownGaps = @($metrics | ForEach-Object { if ($null -eq $_.own_level) { 1.0 } else { [math]::Abs(1.0 - [double]$_.own_level) } })
    $ownGap = if ($ownGaps.Count -gt 0) { ($ownGaps | Measure-Object -Maximum).Maximum } else { $null }
    $recovered = [double](($metrics | Where-Object { $null -ne $_.journal_recovered } | Measure-Object -Property journal_recovered -Sum).Sum)
    $neverLowered = @($metrics | Where-Object { $null -eq $_.min_factor -or [double]$_.min_factor -ge 1 - $Limits.LevelTolerance }).Count

    # Sentences: an unheard one the stop cut off (captured too close to it) is not judged.
    $judged = @($metrics | ForEach-Object {
            $stopMs = [double]$_.stop_at_s * 1000
            @($_.sentences) | Where-Object {
                $null -ne $_.heard_start_ms -or [double]$_.captured_end_ms + $Limits.CutMarginMs -le $stopMs
            }
        })
    $heard = @($judged | Where-Object { $null -ne $_.heard_start_ms })
    $startToFirst = Get-Summary @($heard | ForEach-Object { [double]$_.heard_start_ms - [double]$_.captured_start_ms })
    $engine = Get-Summary @($metrics | ForEach-Object { $_.engine_latencies_ms })
    $heardGap = @($metrics | ForEach-Object {
            $ref = $_.reference_db
            if ($null -ne $ref) {
                @($_.sentences) | Where-Object { $null -ne $_.heard_db } | ForEach-Object { [math]::Abs([double]$_.heard_db - [double]$ref) }
            }
        })
    $capturedDrop = @($metrics | ForEach-Object {
            $ref = $_.reference_db
            if ($null -ne $ref) {
                @($_.sentences) | Where-Object { $null -ne $_.captured_db } | ForEach-Object { [double]$ref - [double]$_.captured_db }
            }
        })
    $heardGapMax = if ($heardGap.Count -gt 0) { ($heardGap | Measure-Object -Maximum).Maximum } else { $null }
    $capturedDropMax = if ($capturedDrop.Count -gt 0) { ($capturedDrop | Measure-Object -Maximum).Maximum } else { $null }
    $glitched = [double](($metrics | Where-Object { $null -ne $_.capture_glitched_samples } | Measure-Object -Property capture_glitched_samples -Sum).Sum)
    $underrun = [double](($metrics | Where-Object { $null -ne $_.underrun_samples } | Measure-Object -Property underrun_samples -Sum).Sum)
    $opened = Get-Summary @($metrics | Where-Object { $null -ne $_.capture_opened } | ForEach-Object { $_.capture_opened })
    $cpuAvg = Get-Summary @($Passages | ForEach-Object { $_.CpuAveragePercent })
    $cpuPeak = Get-Summary @($Passages | ForEach-Object { $_.CpuPeakPercent })
    $wsPeak = Get-Summary @($Passages | ForEach-Object { $_.PeakWorkingSetMB })
    $tolerance = $Limits.LevelTolerance

    $checks = @(
        New-BudgetCheck 'Failed passages' $failed 'passages' 'max' 0 $script:Plan.Errors
        New-BudgetCheck 'Engine error codes' $errorCodes.Count 'codes' 'max' 0 $script:Plan.Errors ($errorCodes -join ', ')
        New-BudgetCheck 'Sessions per passage, highest' $sessions.Max 'sessions' 'max' $Limits.MaxSessions $script:Plan.Sessions `
            "One direction only in Listen mode (lowest $($sessions.Min))."
        New-BudgetCheck 'Own level at the start, farthest from full' $ownGap 'ratio' 'max' $Limits.LevelTolerance $script:Plan.Restore `
            'Each player is a fresh process at full level: a lower one would be a level an earlier run left lowered (Windows keeps it per executable).'
        New-BudgetCheck 'Levels a killed earlier run left, set back at the start' $recovered 'levels' 'info' $null $script:Plan.Restore `
            'Found in the journal file by listen before reading the own level.'
        New-BudgetCheck 'Passages after which a level could not be set back' $Limits.NotRestored 'passages' 'max' 0 $script:Plan.Restore `
            'restore-volumes, run after every passage while the player still plays, found a level it could not set back.'
        New-BudgetCheck 'Passages where the application was never lowered' $neverLowered 'passages' 'max' 0 $script:Plan.Lowering
        New-BudgetCheck 'Level readings lowered outside the translation' $outside 'readings' 'max' 0 $script:Plan.Lowering `
            'Level read every 50 ms; a reading below the own level more than 0.3 s before or 1.3 s after a translated sound.'
        New-BudgetCheck 'Share of the translation spent at the chosen depth, lowest' $atDepth.Min 'ratio' 'min' $Limits.MinAtDepthRatio $script:Plan.Lowering `
            'Readings at depth (within the margin) among those inside translated sounds, past the 0.3 s attack.'
        New-BudgetCheck 'Lowest level above the chosen depth, highest' $deepest 'ratio' 'max' $Limits.DepthMargin $script:Plan.Lowering `
            'Lowest factor read minus the depth: the depth is reached.'
        New-BudgetCheck 'Level after switching off, farthest from its own' (Get-LevelGap $metrics 'level_after_stop') 'ratio' 'max' $tolerance $script:Plan.Restore `
            'Read 0.5 s after the switch-off was confirmed.'
        New-BudgetCheck 'Level after quitting, farthest from its own' (Get-LevelGap $metrics 'level_after_quit') 'ratio' 'max' $tolerance $script:Plan.Restore `
            'Read once the engine is dropped (the console''s quit path).'
        New-BudgetCheck 'Restore journal entries left after quitting' $journal 'entries' 'max' 0 $script:Plan.Restore `
            'Entries in the journal file once listen quit. The script then runs restore-volumes, and the next listen recovers them before reading the own level.'
    )
    if ($Limits.ExpectStopWhileLowered) {
        $notStopped = @($metrics | Where-Object { -not $_.stopped_while_lowered -or -not $_.lowered_at_stop }).Count
        $checks += New-BudgetCheck 'Passages not switched off while lowered' $notStopped 'passages' 'max' 0 $script:Plan.Restore `
            'The switch-off must happen while the application is at depth, so its restore is what is measured.'
    }
    $checks += @(
        New-BudgetCheck 'Translated voice level against the played file, farthest' $heardGapMax 'dB' 'max' $Limits.LoudnessToleranceDb $script:Plan.Gain `
            'Per sentence, RMS of the translated voice (the fake server echoes the captured speech) against the played file''s.'
        New-BudgetCheck 'Captured level below the played file, largest' $capturedDropMax 'dB' 'info' $null $script:Plan.Gain `
            'H31 (hypothesis): positive when the capture follows the lowered volume; the compensation brings the translated voice back.'
        New-BudgetCheck 'Speech start to first translated sound, median' $startToFirst.Median 'ms' 'max' 3000 $script:Plan.Criterion2 `
            "Includes the $($Limits.InjectedLatencyMs) ms injected by the fake server."
        New-BudgetCheck 'Speech start to first translated sound, p95' $startToFirst.P95 'ms' 'info'
        New-BudgetCheck 'Sentences with no translated sound' ($judged.Count - $heard.Count) 'sentences' 'max' 0 '' `
            "Judged $($judged.Count); unheard sentences ending less than $($Limits.CutMarginMs) ms before the switch-off are left out."
        New-BudgetCheck 'Engine-reported latency, median' $engine.Median 'ms' 'info' $null '' "Max $($engine.Max) ms."
        New-BudgetCheck 'Capture samples lost' $glitched 'samples' 'max' 0 ''
        New-BudgetCheck 'Output underrun' $underrun 'samples' 'info' $null '' 'Silence the recording sink had to invent.'
    )
    if ($opened.Count -gt 0) {
        $checks += New-BudgetCheck 'Application capture opened, per passage (highest)' $opened.Max 'times' 'max' 1 '' `
            'More than once would mean the capture was lost and reopened.'
    }
    $checks += @(
        New-BudgetCheck 'CPU, average over a passage (worst passage)' $cpuAvg.Max '% of one core' 'max' $Limits.MaxCpuAveragePercent $script:Plan.Footprint `
            'Whole console process: engine, the in-process fake server and its client, the level probe.'
        New-BudgetCheck 'CPU, peak over 0.5 s' $cpuPeak.Max '% of one core' 'max' $Limits.MaxCpuPeakPercent $script:Plan.Footprint
        New-BudgetCheck 'Working set, peak' $wsPeak.Max 'MB' 'max' $Limits.MaxWorkingSetMB $script:Plan.Footprint
    )
    $checks
}

Export-ModuleMember -Function Get-ListenChecks
