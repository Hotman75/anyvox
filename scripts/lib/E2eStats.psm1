<#
.SYNOPSIS
  Order statistics for e2e-vm.ps1.

.DESCRIPTION
  Percentiles use the nearest-rank rule, like the engine's latency tracker
  (crates/anyvox-core/src/metrics/latency.rs): the median of an even count is the
  lower middle value.
#>

# The given percentile (0-100) of a list of numbers, nearest rank; $null when empty.
function Get-Percentile([double[]]$Values, [int]$Percent) {
    if ($null -eq $Values -or $Values.Count -eq 0) { return $null }
    $sorted = @($Values | Sort-Object)
    $p = [math]::Min([math]::Max($Percent, 0), 100)
    $rank = [math]::Max([math]::Ceiling($p * $sorted.Count / 100.0), 1)
    return [double]$sorted[$rank - 1]
}

# Count, median, p95, min and max of a list of numbers, $null entries ignored (all
# $null when nothing is left).
function Get-Summary([object[]]$Values) {
    $list = @($Values | Where-Object { $null -ne $_ } | ForEach-Object { [double]$_ })
    [pscustomobject]@{
        Count  = $list.Count
        Median = Get-Percentile $list 50
        P95    = Get-Percentile $list 95
        Min    = if ($list.Count) { ($list | Measure-Object -Minimum).Minimum } else { $null }
        Max    = if ($list.Count) { ($list | Measure-Object -Maximum).Maximum } else { $null }
    }
}

Export-ModuleMember -Function Get-Percentile, Get-Summary
