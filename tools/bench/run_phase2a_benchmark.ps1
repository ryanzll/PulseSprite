[CmdletBinding()]
param(
    [string]$ExePath = "F:\work\PersonalProject\PulseSprite\target\release\PulseSprite.exe",
    [string]$PackDir = "F:\work\PersonalProject\PulseSprite\assets\packs\sprite_aqua_star",
    [string]$ReportDir = "F:\work\PersonalProject\PulseSprite\doc\reports",
    [string[]]$OnlyScenarios = @(),
    [int]$IntervalSeconds = 2
)

$ErrorActionPreference = "Stop"

if (-not (Test-Path $ExePath)) {
    throw "Release executable not found: $ExePath"
}

$measureScript = Join-Path $PSScriptRoot "measure_process.ps1"
if (-not (Test-Path $measureScript)) {
    throw "Measurement script not found: $measureScript"
}

New-Item -ItemType Directory -Force -Path $ReportDir | Out-Null
$scratchDir = Join-Path (Split-Path -Parent $ExePath) "_phase2a_bench_tmp"
New-Item -ItemType Directory -Force -Path $scratchDir | Out-Null

$treeHelperCode = @'
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Runtime.InteropServices;

public static class Win32ProcTree {
    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Auto)]
    public struct PROCESSENTRY32 {
        public uint dwSize;
        public uint cntUsage;
        public uint th32ProcessID;
        public IntPtr th32DefaultHeapID;
        public uint th32ModuleID;
        public uint cntThreads;
        public uint th32ParentProcessID;
        public int pcPriClassBase;
        public uint dwFlags;
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 260)]
        public string szExeFile;
    }

    [DllImport("kernel32.dll", SetLastError = true)]
    public static extern IntPtr CreateToolhelp32Snapshot(uint dwFlags, uint th32ProcessID);

    [DllImport("kernel32.dll", SetLastError = true, CharSet = CharSet.Auto)]
    public static extern bool Process32First(IntPtr hSnapshot, ref PROCESSENTRY32 lppe);

    [DllImport("kernel32.dll", SetLastError = true, CharSet = CharSet.Auto)]
    public static extern bool Process32Next(IntPtr hSnapshot, ref PROCESSENTRY32 lppe);

    [DllImport("kernel32.dll", SetLastError = true)]
    public static extern bool CloseHandle(IntPtr hObject);

    [DllImport("user32.dll")]
    public static extern uint GetGuiResources(IntPtr hProcess, uint uiFlags);

    public static List<int> GetDescendantPids(int rootPid) {
        var children = new Dictionary<int, List<int>>();
        IntPtr snap = CreateToolhelp32Snapshot(0x00000002, 0);
        if (snap == IntPtr.Zero || snap == new IntPtr(-1)) {
            return new List<int>();
        }
        try {
            var pe = new PROCESSENTRY32();
            pe.dwSize = (uint)Marshal.SizeOf(typeof(PROCESSENTRY32));
            if (Process32First(snap, ref pe)) {
                do {
                    int pid = (int)pe.th32ProcessID;
                    int ppid = (int)pe.th32ParentProcessID;
                    if (!children.ContainsKey(ppid)) {
                        children[ppid] = new List<int>();
                    }
                    children[ppid].Add(pid);
                } while (Process32Next(snap, ref pe));
            }
        } finally {
            CloseHandle(snap);
        }

        var result = new List<int>();
        var queue = new Queue<int>();
        queue.Enqueue(rootPid);
        var seen = new HashSet<int> { rootPid };
        while (queue.Count > 0) {
            int cur = queue.Dequeue();
            List<int> list;
            if (children.TryGetValue(cur, out list)) {
                foreach (int child in list) {
                    if (seen.Add(child)) {
                        result.Add(child);
                        queue.Enqueue(child);
                    }
                }
            }
        }
        return result;
    }
}
'@

try {
    Add-Type -TypeDefinition $treeHelperCode -ErrorAction Stop
} catch {
    # Already loaded
}

$scenarios = @(
    @{
        Label = "T0_tauri_tray_static"
        Kind = "standard"
        Duration = 30
        Args = @("--pack-dir=$PackDir", "--bench-paused")
    },
    @{
        Label = "T1_tauri_tray_2fps_120s"
        Kind = "standard"
        Duration = 120
        Args = @("--pack-dir=$PackDir", "--bench-fps=2.0", "--bench-state=busy", "--bench-prop=mem")
    },
    @{
        Label = "T2_tauri_webview_reclaim"
        Kind = "reclaim"
        Duration = 60
        Args = @("--pack-dir=$PackDir", "--bench-fps=2.0", "--bench-state=busy", "--bench-prop=mem", "--bench-open-window-after=10", "--bench-close-window-after=22")
    }
)

if ($OnlyScenarios.Count -gt 0) {
    $scenarios = @($scenarios | Where-Object { $OnlyScenarios -contains $_.Label })
    if ($scenarios.Count -eq 0) {
        throw "No matching scenarios for OnlyScenarios: $($OnlyScenarios -join ', ')"
    }
}

$exeDir = Split-Path -Parent $ExePath
$exeBytes = (Get-Item $ExePath).Length
$exeMB = [Math]::Round($exeBytes / 1MB, 2)
Write-Host "PulseSprite Tauri Release Binary: $ExePath ($exeBytes bytes / $exeMB MiB)" -ForegroundColor Cyan

$gfxPattern = 'nvoglv64|opengl32|d3d11|d3d12|dxgi|libGLESv2|libEGL|vulkan-1|aticfx64|amdihk64|igd|igc|igxe|mesa|swrast|d3dcompiler|WebView2Loader|EmbeddedBrowserWebView'
$metaRecords = [System.Collections.Generic.List[PSCustomObject]]::new()

foreach ($sc in $scenarios) {
    $label = $sc.Label
    $dur = [int]$sc.Duration
    $infoFile = Join-Path $scratchDir "${label}_info.json"
    if (Test-Path $infoFile) { Remove-Item $infoFile -Force }

    $argList = @($sc.Args) + @("--bench-info-out=$infoFile")
    $timestampStr = Get-Date -Format "yyyyMMdd_HHmmss"
    $csvPath = Join-Path $ReportDir "p3_${label}_${timestampStr}.csv"

    Write-Host ""
    Write-Host ">>> Starting Scenario: $label (Duration=${dur}s)" -ForegroundColor Green
    Write-Host "    Args: $($argList -join ' ')"

    $proc = $null
    try {
        $proc = Start-Process -FilePath $ExePath -ArgumentList $argList -WorkingDirectory $exeDir -PassThru

        $benchInfo = $null
        $pollStart = Get-Date
        while (((Get-Date) - $pollStart).TotalSeconds -lt 15) {
            if ($proc.HasExited) {
                throw "Process exited prematurely during startup for $label (ExitCode=$($proc.ExitCode))"
            }
            if (Test-Path $infoFile) {
                try {
                    $rawJson = Get-Content -Path $infoFile -Raw -Encoding UTF8
                    if (-not [string]::IsNullOrWhiteSpace($rawJson)) {
                        $benchInfo = $rawJson | ConvertFrom-Json
                        break
                    }
                } catch {}
            }
            Start-Sleep -Milliseconds 300
        }

        Start-Sleep -Seconds 2
        if ($proc.HasExited) {
            throw "Process exited prematurely during settle window for $label (ExitCode=$($proc.ExitCode))"
        }

        if ($benchInfo -ne $null) {
            Write-Host ("    BenchInfo: pack_id={0}, is_fallback={1}, fps={2}, paused={3}, tray_px={4}, window_open={5}, telemetry='{6}'" -f `
                $benchInfo.pack_id, $benchInfo.is_fallback, $benchInfo.fps, $benchInfo.paused, $benchInfo.tray_px, $benchInfo.window_open, $benchInfo.telemetry_summary)
        } else {
            Write-Host "    [WARNING] BenchInfo file not created: $infoFile" -ForegroundColor Yellow
        }

        $modCount = 0
        $gfxMods = @()
        try {
            $proc.Refresh()
            $allMods = @($proc.Modules)
            $modCount = $allMods.Count
            $gfxMods = @($allMods | Where-Object { $_.ModuleName -match $gfxPattern } | Select-Object -ExpandProperty ModuleName | Sort-Object -Unique)
        } catch {
            Write-Host "    [WARNING] Could not inspect process modules: $($_.Exception.Message)" -ForegroundColor Yellow
        }
        Write-Host ("    Modules: total={0}, gfx/webview=[{1}]" -f $modCount, ($gfxMods -join ", "))

        if ($sc.Kind -eq "standard") {
            $global:LASTEXITCODE = 0
            & $measureScript -TargetPid $proc.Id -Label $label -DurationSeconds $dur -IntervalSeconds $IntervalSeconds -OutputCsv $csvPath
            if (($null -ne $LASTEXITCODE -and $LASTEXITCODE -ne 0) -or -not (Test-Path $csvPath)) {
                throw "measure_process.ps1 failed for $label"
            }
        } else {
            $rows = [System.Collections.Generic.List[PSCustomObject]]::new()
            $tStart = Get-Date
            $tEnd = $tStart.AddSeconds($dur)
            $prevT = Get-Date
            $prevCpu = $proc.TotalProcessorTime
            $cpuCount = [Environment]::ProcessorCount

            while ((Get-Date) -lt $tEnd) {
                Start-Sleep -Seconds $IntervalSeconds
                $proc.Refresh()
                if ($proc.HasExited) {
                    throw "Process exited unexpectedly during reclaim test (ExitCode=$($proc.ExitCode))"
                }
                $now = Get-Date
                $elapsedSec = [Math]::Round(($now - $tStart).TotalSeconds, 1)
                $dt = ($now - $prevT).TotalSeconds
                $curCpu = $proc.TotalProcessorTime
                $dCpu = ($curCpu - $prevCpu).TotalSeconds
                $cpuPct = if ($dt -gt 0) { [Math]::Round([Math]::Max(0.0, ($dCpu / ($dt * $cpuCount)) * 100.0), 2) } else { 0.0 }
                $prevT = $now
                $prevCpu = $curCpu

                $wsMB = [Math]::Round($proc.WorkingSet64 / 1MB, 2)
                $privMB = [Math]::Round($proc.PrivateMemorySize64 / 1MB, 2)
                $handles = $proc.HandleCount
                $gdi = [int][Win32ProcTree]::GetGuiResources($proc.Handle, 0)
                $userObj = [int][Win32ProcTree]::GetGuiResources($proc.Handle, 1)

                $descPids = [Win32ProcTree]::GetDescendantPids($proc.Id)
                $wvCount = 0
                $wvWsMB = 0.0
                $wvPrivMB = 0.0
                foreach ($dpid in $descPids) {
                    $cp = Get-Process -Id $dpid -ErrorAction SilentlyContinue
                    if ($cp -and $cp.ProcessName -like "msedgewebview2*") {
                        $wvCount++
                        $wvWsMB += ($cp.WorkingSet64 / 1MB)
                        $wvPrivMB += ($cp.PrivateMemorySize64 / 1MB)
                    }
                }
                $wvWsMB = [Math]::Round($wvWsMB, 2)
                $wvPrivMB = [Math]::Round($wvPrivMB, 2)

                $winOpen = $false
                if (Test-Path $infoFile) {
                    try {
                        $bi = (Get-Content -Path $infoFile -Raw -Encoding UTF8) | ConvertFrom-Json
                        $winOpen = [bool]$bi.window_open
                    } catch {}
                }

                $row = [PSCustomObject]@{
                    Timestamp = $now.ToString("yyyy-MM-ddTHH:mm:ss.fffZ")
                    ElapsedSec = $elapsedSec
                    CpuPercent = $cpuPct
                    HostWorkingSetMB = $wsMB
                    HostPrivateMemoryMB = $privMB
                    HostHandles = $handles
                    HostGdiObjects = $gdi
                    HostUserObjects = $userObj
                    WindowOpen = $winOpen
                    WebView2Count = $wvCount
                    WebView2WorkingSetMB = $wvWsMB
                    WebView2PrivateMemoryMB = $wvPrivMB
                }
                $rows.Add($row)
                Write-Host ("[{0,5}s] Win={1,-5} | Host WS={2,6} MB Priv={3,6} MB GDI={4,3} | WV2 x{5} WS={6,6} MB Priv={7,6} MB" -f `
                    $elapsedSec, $winOpen, $wsMB, $privMB, $gdi, $wvCount, $wvWsMB, $wvPrivMB)
            }

            $rows | Export-Csv -Path $csvPath -NoTypeInformation -Encoding UTF8
            Write-Host "[INFO] Reclaim CSV saved to: $csvPath" -ForegroundColor Green
        }

        $postMods = 0
        $postGfxMods = @()
        try {
            $proc.Refresh()
            $allPost = @($proc.Modules)
            $postMods = $allPost.Count
            $postGfxMods = @($allPost | Where-Object { $_.ModuleName -match $gfxPattern } | Select-Object -ExpandProperty ModuleName | Sort-Object -Unique)
        } catch {}

        $metaRecords.Add([PSCustomObject]@{
            Label = $label
            DurationSeconds = $dur
            ExeBytes = $exeBytes
            ExeMiB = $exeMB
            CsvPath = $csvPath
            StartModuleCount = $modCount
            StartGraphicsDlls = $gfxMods
            EndModuleCount = $postMods
            EndGraphicsDlls = $postGfxMods
            BenchInfo = $benchInfo
        })
    } finally {
        if ($proc -ne $null) {
            try {
                if (-not $proc.HasExited) {
                    Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue
                    $proc.WaitForExit(3000) | Out-Null
                }
            } catch {}
        }
        Start-Sleep -Seconds 2
    }
}

$metaOut = Join-Path $ReportDir "phase2a_bench_meta.json"
$metaRecords | ConvertTo-Json -Depth 6 | Set-Content -Path $metaOut -Encoding UTF8
Write-Host ""
Write-Host "[DONE] Phase 2A benchmark metadata written to: $metaOut" -ForegroundColor Cyan
