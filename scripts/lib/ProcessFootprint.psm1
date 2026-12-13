<#
.SYNOPSIS
  Memory and CPU of a process tree (shared by measure-footprint.ps1 and e2e-vm.ps1).

.DESCRIPTION
  Every function works on a root process and all of its descendants (for example the
  WebView2 engine of the desktop app). Nothing here starts or stops a process.
#>

# The root process and all its descendants, by PID.
function Get-Descendants([int]$RootPid) {
    $all = Get-CimInstance Win32_Process -Property ProcessId, ParentProcessId -ErrorAction Stop
    $ids = New-Object System.Collections.Generic.HashSet[int]
    [void]$ids.Add($RootPid)
    $changed = $true
    while ($changed) {
        $changed = $false
        foreach ($p in $all) {
            if ($ids.Contains([int]$p.ParentProcessId) -and $ids.Add([int]$p.ProcessId)) { $changed = $true }
        }
    }
    return @($ids)
}

# Private working set and working set of the tree (performance counters: slow, ~1 s).
function Measure-Memory([int]$RootPid) {
    $ids = Get-Descendants $RootPid
    $perf = Get-CimInstance Win32_PerfFormattedData_PerfProc_Process -ErrorAction Stop |
        Where-Object { $ids -contains [int]$_.IDProcess }
    $names = @{}
    foreach ($p in (Get-Process -Id $ids -ErrorAction SilentlyContinue)) { $names[$p.Id] = $p.ProcessName }
    $private = ($perf | Measure-Object WorkingSetPrivate -Sum).Sum
    $ws = ($perf | Measure-Object WorkingSet -Sum).Sum
    [pscustomobject]@{
        ProcessCount        = @($perf).Count
        WebViewProcessCount = @($perf | Where-Object { $names[[int]$_.IDProcess] -like 'msedgewebview2*' }).Count
        PrivateWorkingSetMB = [math]::Round($private / 1MB, 1)
        WorkingSetMB        = [math]::Round($ws / 1MB, 1)
    }
}

# Cumulative CPU seconds of each process of the tree, by PID.
function Get-CpuSnapshot([int]$RootPid) {
    $h = @{}
    foreach ($p in (Get-Process -Id (Get-Descendants $RootPid) -ErrorAction SilentlyContinue)) {
        try { $h[$p.Id] = $p.TotalProcessorTime.TotalSeconds } catch { }
    }
    $h
}

# CPU seconds spent between two snapshots by the processes alive at the end.
function Get-CpuDelta([hashtable]$Before, [hashtable]$After) {
    $cpu = 0.0
    foreach ($id in $After.Keys) {
        $start = if ($Before.ContainsKey($id)) { $Before[$id] } else { 0.0 }
        $cpu += $After[$id] - $start
    }
    $cpu
}

# Average CPU over a window: delta of cumulative CPU time of the processes alive at both ends.
# Reported in percent of one logical core.
function Measure-Cpu([int]$RootPid, [int]$Seconds) {
    $t0 = Get-Date; $a = Get-CpuSnapshot $RootPid
    Start-Sleep -Seconds $Seconds
    $b = Get-CpuSnapshot $RootPid; $elapsed = ((Get-Date) - $t0).TotalSeconds
    [math]::Round(100.0 * (Get-CpuDelta $a $b) / $elapsed, 2)
}

# Fast sample of one process (no descendants, no performance counter): cumulative CPU
# seconds, working set and private bytes. $null once the process has exited.
function Get-ProcessSample([System.Diagnostics.Process]$Process) {
    try {
        $Process.Refresh()
        if ($Process.HasExited) { return $null }
        [pscustomobject]@{
            At            = [DateTime]::UtcNow
            CpuSeconds    = $Process.TotalProcessorTime.TotalSeconds
            WorkingSetMB  = [math]::Round($Process.WorkingSet64 / 1MB, 1)
            PrivateMB     = [math]::Round($Process.PrivateMemorySize64 / 1MB, 1)
        }
    }
    catch { $null }
}

Export-ModuleMember -Function Get-Descendants, Measure-Memory, Get-CpuSnapshot, Get-CpuDelta, Measure-Cpu, Get-ProcessSample
