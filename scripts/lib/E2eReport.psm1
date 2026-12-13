<#
.SYNOPSIS
  Markdown report of the end-to-end run (used by e2e-vm.ps1).

.DESCRIPTION
  Renders the context, the checks of each target with their verdicts, and one line per
  passage. Counts, durations and error codes only: never audio, text or keys.
  A section may bring its own passage table (a Table property with Header and Rows, used
  by e2e-vm-call.ps1 and e2e-vm-listen.ps1); otherwise the run passages table is drawn.
#>

$script:Invariant = [System.Globalization.CultureInfo]::InvariantCulture

# A number with up to $Decimals decimals, invariant culture; '-' when missing.
function Format-Value($Value, [int]$Decimals = 0) {
    if ($null -eq $Value) { return '-' }
    if ($Value -is [string]) { return $Value }
    return ([double]$Value).ToString("F$Decimals", $script:Invariant)
}

function Format-Budget($Check) {
    switch ($Check.Compare) {
        'max' { "<= $(Format-Value $Check.Budget (Get-Decimals $Check.Unit)) $($Check.Unit)" }
        'min' { ">= $(Format-Value $Check.Budget (Get-Decimals $Check.Unit)) $($Check.Unit)" }
        default { '-' }
    }
}

function Get-Decimals([string]$Unit) {
    switch ($Unit) {
        'ratio' { 3 }
        's' { 2 }
        'MB' { 1 }
        'dB' { 1 }
        '% of one core' { 1 }
        default { 0 }
    }
}

# Escapes the table separator in free text.
function Format-Cell([string]$Text) { $Text -replace '\|', '\|' }

# The whole report as one string.
function New-E2eReport {
    param(
        [System.Collections.IDictionary]$Context,
        [object[]]$Sections,
        [string[]]$Notes,
        [string]$Title = 'Anyvox end-to-end report'
    )
    $lines = New-Object System.Collections.Generic.List[string]
    $lines.Add("# $Title ($($Context.Date))")
    $lines.Add('')
    $all = @($Sections | ForEach-Object { $_.Checks })
    $ko = @($all | Where-Object { $_.Verdict -eq 'KO' })
    $overall = if ($ko.Count -eq 0) { 'OK' } else { "KO ($($ko.Count) budget(s) exceeded)" }
    $lines.Add("**Overall verdict: $overall**")
    $lines.Add('')
    $lines.Add('## Context')
    $lines.Add('')
    foreach ($key in $Context.Keys) {
        if ($key -ne 'Date') { $lines.Add("- $($key): $($Context[$key])") }
    }
    $lines.Add('')
    foreach ($section in $Sections) {
        $lines.Add("## Target: $($section.Target)")
        $lines.Add('')
        $lines.Add('| Measure | Value | Budget | Verdict | Source / note |')
        $lines.Add('|---|---|---|---|---|')
        foreach ($c in $section.Checks) {
            $value = "$(Format-Value $c.Value (Get-Decimals $c.Unit)) $($c.Unit)"
            $source = (@($c.Source, $c.Note) | Where-Object { $_ }) -join ' — '
            $lines.Add("| $(Format-Cell $c.Name) | $value | $(Format-Budget $c) | $($c.Verdict) | $(Format-Cell $source) |")
        }
        $lines.Add('')
        if ($section.PSObject.Properties['Table'] -and $null -ne $section.Table) {
            $lines.Add('| ' + ($section.Table.Header -join ' | ') + ' |')
            $lines.Add('|' + ((@($section.Table.Header) | ForEach-Object { '---' }) -join '|') + '|')
            foreach ($row in $section.Table.Rows) {
                $lines.Add('| ' + ((@($row) | ForEach-Object { Format-Cell ([string]$_) }) -join ' | ') + ' |')
            }
            $lines.Add('')
            continue
        }
        $lines.Add('| Passage | Exit | Sessions | Sentences heard | Start to first (ms) | End to last (ms) | Completeness | CPU avg / peak (%) | Working set peak (MB) |')
        $lines.Add('|---|---|---|---|---|---|---|---|---|')
        foreach ($p in $section.Passages) {
            $m = $p.Metrics
            if ($null -eq $m) {
                $lines.Add("| $($p.Index) | $($p.ExitCode) | - | - | - | - | - | - | - |")
                continue
            }
            $s = @($m.sentences)
            $heard = @($s | Where-Object { $null -ne $_.heard_start_ms })
            $first = ($s | ForEach-Object { Format-Value $_.start_to_first_ms }) -join ', '
            $last = ($s | ForEach-Object { Format-Value $_.end_to_last_ms }) -join ', '
            $complete = ($s | ForEach-Object { Format-Value $_.completeness 2 }) -join ', '
            $cpu = "$(Format-Value $p.CpuAveragePercent 1) / $(Format-Value $p.CpuPeakPercent 1)"
            $lines.Add("| $($p.Index) | $($p.ExitCode) | $($m.sessions) | $($heard.Count) / $($s.Count) | $first | $last | $complete | $cpu | $(Format-Value $p.PeakWorkingSetMB 1) |")
        }
        $lines.Add('')
    }
    if ($Notes.Count -gt 0) {
        $lines.Add('## Notes and limits')
        $lines.Add('')
        foreach ($n in $Notes) { $lines.Add("- $n") }
        $lines.Add('')
    }
    $lines -join "`n"
}

Export-ModuleMember -Function New-E2eReport, Format-Value
