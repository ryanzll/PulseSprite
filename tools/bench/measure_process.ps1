<#
.SYNOPSIS
    PulseSprite P3 Low-Power Resource Measurement Tool
.DESCRIPTION
    Samples CPU %, Private Memory, Working Set, Handle Count, and Win32 GDI/User Objects
    for a running Godot / PulseSprite process, writes a CSV, and prints a summary report.
.PARAMETER ProcessName
    Target process name (default: "Godot_v4.7.2-stable_win64_console")
.PARAMETER TargetPid
    Exact target PID (takes precedence over ProcessName)
.PARAMETER DurationSeconds
    Total measurement duration in seconds (default: 300)
.PARAMETER IntervalSeconds
    Sampling interval in seconds (default: 2)
.PARAMETER Label
    Scenario label, e.g. M0_static, M1_0.5fps, M3_2fps, M4_4fps
.PARAMETER OutputCsv
    Output CSV path (default: doc/reports/p3_<Label>_<timestamp>.csv)
#>

[CmdletBinding()]
param(
    [string]$ProcessName = "Godot_v4.7.2-stable_win64_console",
    [int]$TargetPid = 0,
    [int]$DurationSeconds = 300,
    [int]$IntervalSeconds = 2,
    [string]$Label = "run",
    [string]$OutputCsv = ""
)

if ([string]::IsNullOrEmpty($OutputCsv)) {
    $timestampStr = Get-Date -Format "yyyyMMdd_HHmmss"
    $OutputCsv = "doc/reports/p3_${Label}_${timestampStr}.csv"
}

$outputDir = Split-Path -Parent $OutputCsv
if (-not [string]::IsNullOrEmpty($outputDir) -and -not (Test-Path $outputDir)) {
    New-Item -ItemType Directory -Force -Path $outputDir | Out-Null
}

$pinvokeCode = @'
using System;
using System.Runtime.InteropServices;

public class Win32GuiInfo {
    [DllImport("user32.dll")]
    public static extern uint GetGuiResources(IntPtr hProcess, uint uiFlags);
}
'@

try {
    Add-Type -TypeDefinition $pinvokeCode -ErrorAction Stop
} catch {
    # Type already loaded in this PowerShell session
}

function Get-TargetProcess {
    if ($TargetPid -gt 0) {
        $p = Get-Process -Id $TargetPid -ErrorAction SilentlyContinue
        if ($p) { return $p }
    }

    $psList = @(Get-Process -Name $ProcessName -ErrorAction SilentlyContinue)
    if ($psList.Count -eq 0 -and $ProcessName -like "Godot*") {
        $psList = @(Get-Process -Name "Godot*" -ErrorAction SilentlyContinue)
    }
    if ($psList.Count -gt 0) {
        if ($psList.Count -gt 1) {
            $named = @($psList | Where-Object { $_.MainWindowTitle -like "*PulseSprite*" })
            if ($named.Count -gt 0) {
                Write-Host "[INFO] Matched PulseSprite window process: $($named[0].ProcessName) (PID: $($named[0].Id))" -ForegroundColor Yellow
                return $named[0]
            }
            Write-Host "[INFO] Found multiple Godot processes; using newest PID (likely running app):" -ForegroundColor Yellow
            foreach ($item in $psList) {
                Write-Host "       - $($item.ProcessName) (PID: $($item.Id), Title: '$($item.MainWindowTitle)')"
            }
            $newest = $psList | Sort-Object StartTime -Descending | Select-Object -First 1
            return $newest
        }
        return $psList[0]
    }
    return $null
}

$targetProc = Get-TargetProcess
if (-not $targetProc) {
    Write-Host "[ERROR] Process not found! (ProcessName: '$ProcessName', TargetPid: $TargetPid)" -ForegroundColor Red
    Write-Host "[TIP] Ensure PulseSprite / Godot is running, or pass -ProcessName / -TargetPid." -ForegroundColor Cyan
    exit 1
}

Write-Host "============================================================" -ForegroundColor Cyan
Write-Host " PulseSprite P3 Resource Measurement Tool" -ForegroundColor Cyan
Write-Host "============================================================" -ForegroundColor Cyan
Write-Host " Target Process : $($targetProc.ProcessName) (PID: $($targetProc.Id))"
Write-Host " Label          : $Label"
Write-Host " Duration       : $DurationSeconds s (Interval: $IntervalSeconds s)"
Write-Host " Output CSV     : $OutputCsv"
Write-Host "------------------------------------------------------------" -ForegroundColor Cyan

$csvData = [System.Collections.Generic.List[PSCustomObject]]::new()

$startTime = Get-Date
$endTime = $startTime.AddSeconds($DurationSeconds)

$prevTime = Get-Date
$prevCpuTime = $targetProc.TotalProcessorTime
$processorCount = [Environment]::ProcessorCount
$sampleCount = 0

while ((Get-Date) -lt $endTime) {
    Start-Sleep -Seconds $IntervalSeconds

    try {
        $targetProc.Refresh()
    } catch {
        Write-Host "[WARNING] Process $($targetProc.Id) exited or cannot be accessed." -ForegroundColor Yellow
        break
    }

    if ($targetProc.HasExited) {
        Write-Host "[INFO] Target process has exited." -ForegroundColor Yellow
        break
    }

    $now = Get-Date
    $elapsedSec = [Math]::Round(($now - $startTime).TotalSeconds, 1)
    $isoTimestamp = $now.ToString("yyyy-MM-ddTHH:mm:ss.fffZ")

    $currentTime = Get-Date
    $currentCpuTime = $targetProc.TotalProcessorTime
    $timeDiff = ($currentTime - $prevTime).TotalSeconds
    $cpuDiff = ($currentCpuTime - $prevCpuTime).TotalSeconds

    $cpuPercent = 0.0
    if ($timeDiff -gt 0) {
        $cpuPercent = ($cpuDiff / ($timeDiff * $processorCount)) * 100.0
        if ($cpuPercent -lt 0) { $cpuPercent = 0.0 }
    }
    $prevTime = $currentTime
    $prevCpuTime = $currentCpuTime

    $privMemMB = [Math]::Round($targetProc.PrivateMemorySize64 / 1MB, 2)
    $workingSetMB = [Math]::Round($targetProc.WorkingSet64 / 1MB, 2)
    $handleCount = $targetProc.HandleCount

    $gdiObjects = 0
    $userObjects = 0
    try {
        $hProcess = $targetProc.Handle
        $gdiObjects = [int][Win32GuiInfo]::GetGuiResources($hProcess, 0)
        $userObjects = [int][Win32GuiInfo]::GetGuiResources($hProcess, 1)
    } catch {
        # Ignore if process handle cannot be queried
    }

    $row = [PSCustomObject]@{
        Timestamp       = $isoTimestamp
        ElapsedSec      = $elapsedSec
        CpuPercent      = [Math]::Round($cpuPercent, 2)
        PrivateMemoryMB = $privMemMB
        WorkingSetMB    = $workingSetMB
        HandleCount     = $handleCount
        GdiObjects      = $gdiObjects
        UserObjects     = $userObjects
    }

    $csvData.Add($row)
    $sampleCount++

    Write-Host ("[{0,5}s] CPU: {1,5}% | PrivMem: {2,7} MB | WorkSet: {3,7} MB | Handles: {4,5} | GDI: {5,4} | User: {6,4}" -f `
        $elapsedSec, $row.CpuPercent, $row.PrivateMemoryMB, $row.WorkingSetMB, $row.HandleCount, $row.GdiObjects, $row.UserObjects)
}

if ($csvData.Count -gt 0) {
    $csvData | Export-Csv -Path $OutputCsv -NoTypeInformation -Encoding utf8
    Write-Host "[INFO] CSV saved to: $OutputCsv" -ForegroundColor Green
} else {
    Write-Host "[WARNING] No samples collected." -ForegroundColor Yellow
    exit 0
}

$cpuValues = @($csvData | Select-Object -ExpandProperty CpuPercent | Sort-Object)
$privMemValues = @($csvData | Select-Object -ExpandProperty PrivateMemoryMB)
$wsValues = @($csvData | Select-Object -ExpandProperty WorkingSetMB)
$handleValues = @($csvData | Select-Object -ExpandProperty HandleCount)
$gdiValues = @($csvData | Select-Object -ExpandProperty GdiObjects)
$userObjValues = @($csvData | Select-Object -ExpandProperty UserObjects)

function Get-Percentile {
    param($sortedArray, $percentile)
    if (-not $sortedArray -or $sortedArray.Count -eq 0) { return 0 }
    $index = [Math]::Ceiling(($percentile / 100.0) * $sortedArray.Count) - 1
    if ($index -lt 0) { $index = 0 }
    if ($index -ge $sortedArray.Count) { $index = $sortedArray.Count - 1 }
    return $sortedArray[$index]
}

$cpuMean = [Math]::Round(($cpuValues | Measure-Object -Average).Average, 2)
$cpuP95 = Get-Percentile $cpuValues 95
$cpuMax = $cpuValues[$cpuValues.Count - 1]

$memStart = $privMemValues[0]
$memMean = [Math]::Round(($privMemValues | Measure-Object -Average).Average, 2)
$memEnd = $privMemValues[$privMemValues.Count - 1]
$memDiff = [Math]::Round($memEnd - $memStart, 2)

$wsStart = $wsValues[0]
$wsMean = [Math]::Round(($wsValues | Measure-Object -Average).Average, 2)
$wsEnd = $wsValues[$wsValues.Count - 1]
$wsDiff = [Math]::Round($wsEnd - $wsStart, 2)

$handleStart = $handleValues[0]
$handleEnd = $handleValues[$handleValues.Count - 1]
$handleDiff = $handleEnd - $handleStart

$gdiStart = $gdiValues[0]
$gdiEnd = $gdiValues[$gdiValues.Count - 1]
$gdiDiff = $gdiEnd - $gdiStart

$userStart = $userObjValues[0]
$userEnd = $userObjValues[$userObjValues.Count - 1]
$userDiff = $userEnd - $userStart

Write-Host ""
Write-Host "============================================================" -ForegroundColor Cyan
Write-Host " P3 Measurement Summary Report ($Label)" -ForegroundColor Cyan
Write-Host "============================================================" -ForegroundColor Cyan
Write-Host " Total Samples            : $sampleCount"
Write-Host " CPU % (Mean / P95 / Max) : $cpuMean% / $cpuP95% / $cpuMax%"
Write-Host " Private Memory MB        : Start = ${memStart}MB, Mean = ${memMean}MB, End = ${memEnd}MB (Diff: ${memDiff}MB)"
Write-Host " Working Set MB           : Start = ${wsStart}MB, Mean = ${wsMean}MB, End = ${wsEnd}MB (Diff: ${wsDiff}MB)"
Write-Host " Handles                  : Start = $handleStart, End = $handleEnd (Diff: $handleDiff)"
Write-Host " GDI Objects              : Start = $gdiStart, End = $gdiEnd (Diff: $gdiDiff)"
Write-Host " User Objects             : Start = $userStart, End = $userEnd (Diff: $userDiff)"
Write-Host " Output CSV               : $OutputCsv"
Write-Host "------------------------------------------------------------" -ForegroundColor Cyan

if ($gdiDiff -gt 5) {
    Write-Host "[WARNING] GDI Objects increased by +$gdiDiff, check for HICON leak!" -ForegroundColor Red -BackgroundColor Black
} else {
    Write-Host "[OK] GDI Objects stable (no obvious HICON leak detected)." -ForegroundColor Green
}
Write-Host "============================================================" -ForegroundColor Cyan
