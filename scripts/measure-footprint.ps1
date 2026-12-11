<#
.SYNOPSIS
  Measures the footprint of a windowed tray application (executable size, memory, CPU).

.DESCRIPTION
  Starts the given executable and measures, over the whole process tree (including child
  processes such as the WebView2 engine):
    - the executable size on disk;
    - memory (private working set and working set) with the window open;
    - memory 30 s (configurable) after the window has been destroyed;
    - memory after N open/close cycles;
    - the average CPU use over a time window, with the window open and with it closed.

  Assumptions about the application under test:
    - closing the main window (WM_CLOSE) destroys it while the process keeps running;
    - starting the executable again (with -ReopenArguments) hands over to the running
      instance, which recreates its window (single-instance behaviour), then the new
      process exits.

  The script never kills anything but the process it started (and its children, by PID).

.PARAMETER ExePath
  Path to the executable to measure.

.PARAMETER ReopenArguments
  Arguments given to a second instance to make the running one reopen its window.

.PARAMETER WarmupSeconds
  Delay after the window appears before sampling (default 5).

.PARAMETER SettleSeconds
  Delay after destroying the window before sampling (default 30).

.PARAMETER Cycles
  Number of open/close cycles (default 10).

.PARAMETER CycleSettleSeconds
  Delay after the last cycle before sampling (default 10).

.PARAMETER CpuSeconds
  Length of the CPU measurement window (default 10).

.PARAMETER JsonPath
  Optional file receiving the JSON result (it is always printed on the output stream too).

.EXAMPLE
  .\measure-footprint.ps1 -ExePath .\target\release\app.exe -JsonPath run1.json
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)][string]$ExePath,
    [string[]]$ReopenArguments = @('--reopen'),
    [int]$WarmupSeconds = 5,
    [int]$SettleSeconds = 30,
    [int]$Cycles = 10,
    [int]$CycleSettleSeconds = 10,
    [int]$CpuSeconds = 10,
    [string]$JsonPath
)

$ErrorActionPreference = 'Stop'

if (-not (Test-Path -LiteralPath $ExePath -PathType Leaf)) { throw "Executable not found: $ExePath" }
$ExePath = (Resolve-Path -LiteralPath $ExePath).Path

Add-Type -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using System.Text;

public static class FootprintWin {
    delegate bool EnumProc(IntPtr hWnd, IntPtr lParam);
    [DllImport("user32.dll")] static extern bool EnumWindows(EnumProc cb, IntPtr lParam);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr hWnd);
    [DllImport("user32.dll")] static extern int GetWindowTextLength(IntPtr hWnd);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr hWnd, out uint pid);
    [DllImport("user32.dll", EntryPoint = "GetWindowLongW")] static extern int GetWindowLong(IntPtr hWnd, int index);
    [DllImport("user32.dll")] static extern bool PostMessage(IntPtr hWnd, uint msg, IntPtr w, IntPtr l);

    // Visible top-level windows with a title bar (excludes helper windows such as single-instance ones) owned by the given process.
    public static IntPtr[] WindowsOf(int pid) {
        var found = new List<IntPtr>();
        EnumWindows((h, l) => {
            uint p; GetWindowThreadProcessId(h, out p);
            if (p == (uint)pid && IsWindowVisible(h) && GetWindowTextLength(h) > 0 && (GetWindowLong(h, -16) & 0xC00000) == 0xC00000) found.Add(h);
            return true;
        }, IntPtr.Zero);
        return found.ToArray();
    }
    public static void Close(IntPtr h) { PostMessage(h, 0x0010, IntPtr.Zero, IntPtr.Zero); } // WM_CLOSE
}
'@

function Get-Descendants([int]$RootPid) {
    $all = Get-CimInstance Win32_Process -Property ProcessId, ParentProcessId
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

function Wait-Window([int]$RootPid, [bool]$Present, [int]$TimeoutSeconds = 30) {
    $deadline = (Get-Date).AddSeconds($TimeoutSeconds)
    while ((Get-Date) -lt $deadline) {
        $has = ([FootprintWin]::WindowsOf($RootPid).Count -gt 0)
        if ($has -eq $Present) { return }
        Start-Sleep -Milliseconds 200
    }
    throw "Timed out waiting for the window to be $(if ($Present) { 'present' } else { 'gone' })."
}

function Close-Window([int]$RootPid) {
    foreach ($h in [FootprintWin]::WindowsOf($RootPid)) { [FootprintWin]::Close($h) }
    Wait-Window $RootPid $false
}

function Open-Window([int]$RootPid) {
    $p = Start-Process -FilePath $ExePath -ArgumentList $ReopenArguments -PassThru
    [void]$p.WaitForExit(15000)
    Wait-Window $RootPid $true
}

function Measure-Memory([int]$RootPid) {
    $ids = Get-Descendants $RootPid
    $perf = Get-CimInstance Win32_PerfFormattedData_PerfProc_Process |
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

# Average CPU over a window: delta of cumulative CPU time of the processes alive at both ends.
# Reported in percent of one logical core.
function Measure-Cpu([int]$RootPid, [int]$Seconds) {
    $snap = {
        $h = @{}
        foreach ($p in (Get-Process -Id (Get-Descendants $RootPid) -ErrorAction SilentlyContinue)) {
            try { $h[$p.Id] = $p.TotalProcessorTime.TotalSeconds } catch { }
        }
        $h
    }
    $t0 = Get-Date; $a = & $snap
    Start-Sleep -Seconds $Seconds
    $b = & $snap; $elapsed = ((Get-Date) - $t0).TotalSeconds
    $cpu = 0.0
    foreach ($id in $b.Keys) {
        $before = if ($a.ContainsKey($id)) { $a[$id] } else { 0.0 }
        $cpu += $b[$id] - $before
    }
    [math]::Round(100.0 * $cpu / $elapsed, 2)
}

function Sample([string]$Phase, [int]$RootPid) {
    $m = Measure-Memory $RootPid
    $m | Add-Member -NotePropertyName Phase -NotePropertyValue $Phase -PassThru
}

$exe = Get-Item -LiteralPath $ExePath
$results = New-Object System.Collections.Generic.List[object]
$proc = Start-Process -FilePath $ExePath -PassThru
$rootPid = $proc.Id
try {
    Write-Host "Waiting for the first window..."
    Wait-Window $rootPid $true
    Start-Sleep -Seconds $WarmupSeconds

    $s = Sample 'window open' $rootPid
    $s | Add-Member -NotePropertyName CpuPercentOfOneCore -NotePropertyValue (Measure-Cpu $rootPid $CpuSeconds)
    $results.Add($s)

    Close-Window $rootPid
    Start-Sleep -Seconds $SettleSeconds
    $s = Sample "window destroyed +${SettleSeconds}s" $rootPid
    $s | Add-Member -NotePropertyName CpuPercentOfOneCore -NotePropertyValue (Measure-Cpu $rootPid $CpuSeconds)
    $results.Add($s)

    for ($i = 1; $i -le $Cycles; $i++) {
        Write-Host "Cycle $i of $Cycles"
        Open-Window $rootPid
        Start-Sleep -Seconds 2
        Close-Window $rootPid
        Start-Sleep -Seconds 3
    }
    Start-Sleep -Seconds $CycleSettleSeconds
    $s = Sample "after $Cycles cycles, closed +${CycleSettleSeconds}s" $rootPid
    $s | Add-Member -NotePropertyName CpuPercentOfOneCore -NotePropertyValue (Measure-Cpu $rootPid $CpuSeconds)
    $results.Add($s)

    # Process must have survived everything.
    $alive = -not $proc.HasExited
}
finally {
    # Stop only what we started, by PID (children first).
    $tree = @(Get-Descendants $rootPid)
    [array]::Reverse($tree)
    foreach ($id in $tree) { Stop-Process -Id $id -Force -ErrorAction SilentlyContinue }
}

$report = [pscustomobject]@{
    Executable          = $exe.Name
    ExeSizeBytes        = $exe.Length
    ExeSizeMB           = [math]::Round($exe.Length / 1MB, 2)
    LogicalCores        = [Environment]::ProcessorCount
    AppSurvivedAllSteps = $alive
    Cycles              = $Cycles
    Phases              = $results
}

$results | Format-Table Phase, ProcessCount, WebViewProcessCount, PrivateWorkingSetMB, WorkingSetMB, CpuPercentOfOneCore -AutoSize | Out-String | Write-Host
Write-Host ("Executable size: {0} MB ({1} bytes)" -f $report.ExeSizeMB, $report.ExeSizeBytes)
$json = $report | ConvertTo-Json -Depth 4
if ($JsonPath) { Set-Content -LiteralPath $JsonPath -Value $json -Encoding UTF8 }
$json
