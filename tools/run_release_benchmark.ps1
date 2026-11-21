[CmdletBinding()]
param(
    [string]$ExePath = "F:\work\PersonalProject\PaceSpirit\dist\release\PaceSpirit.exe",
    [string]$ReportDir = "F:\work\PersonalProject\PaceSpirit\doc\reports",
    [string[]]$OnlyScenarios = @(),
    [int]$DurationOverride = 0,
    [int]$IntervalSeconds = 2
)

$ErrorActionPreference = "Stop"

if (-not (Test-Path $ExePath)) {
    throw "Release executable not found: $ExePath"
}

$measureScript = "F:\work\PersonalProject\PaceSpirit\tools\measure_process.ps1"
if (-not (Test-Path $measureScript)) {
    throw "Measurement script not found: $measureScript"
}

New-Item -ItemType Directory -Force -Path $ReportDir | Out-Null
$scratchDir = Join-Path (Split-Path -Parent $ExePath) "_bench_tmp"
New-Item -ItemType Directory -Force -Path $scratchDir | Out-Null

$scenarios = @(
    @{
        Label = "R0_rel_opengl3_static"
        Duration = 30
        SettleSec = 4
        Args = @("--", "--start-hidden", "--bench-mode=MANUAL", "--bench-paused")
    },
    @{
        Label = "R1_rel_opengl3_2fps"
        Duration = 120
        SettleSec = 4
        Args = @("--", "--start-hidden", "--bench-mode=MANUAL", "--bench-fps=2.0")
    },
    @{
        Label = "R2_rel_opengl3_after_ui"
        Duration = 30
        SettleSec = 7
        Args = @("--", "--auto-hide-after=4", "--bench-mode=MANUAL", "--bench-fps=2.0")
    },
    @{
        Label = "R3_rel_angle_2fps"
        Duration = 30
        SettleSec = 4
        Args = @("--rendering-driver", "opengl3_angle", "--", "--start-hidden", "--bench-mode=MANUAL", "--bench-fps=2.0")
    },
    @{
        Label = "R4_rel_dummy_2fps"
        Duration = 30
        SettleSec = 4
        Args = @("--rendering-driver", "dummy", "--", "--start-hidden", "--bench-mode=MANUAL", "--bench-fps=2.0")
    },
    @{
        Label = "R5_rel_opengl3_noloop_2fps"
        Duration = 30
        SettleSec = 4
        Args = @("--", "--start-hidden", "--pause-render-when-hidden", "--bench-mode=MANUAL", "--bench-fps=2.0")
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
Write-Host "PaceSpirit Release Binary: $ExePath ($exeBytes bytes / $exeMB MB)" -ForegroundColor Cyan

$gfxPattern = 'nvoglv64|opengl32|d3d11|d3d12|dxgi|libGLESv2|libEGL|vulkan-1|aticfx64|amdihk64|igd|igc|igxe|mesa|swrast|d3dcompiler'
$metaRecords = [System.Collections.Generic.List[PSCustomObject]]::new()

foreach ($sc in $scenarios) {
    $label = $sc.Label
    $dur = if ($DurationOverride -gt 0) { $DurationOverride } else { [int]$sc.Duration }
    $settle = [int]$sc.SettleSec
    $infoFile = Join-Path $scratchDir "${label}_info.json"
    if (Test-Path $infoFile) { Remove-Item $infoFile -Force }

    $argList = @($sc.Args) + @("--bench-info-out=$infoFile")
    $timestampStr = Get-Date -Format "yyyyMMdd_HHmmss"
    $csvPath = Join-Path $ReportDir "p3_${label}_${timestampStr}.csv"

    Write-Host ""
    Write-Host ">>> Starting Scenario: $label (Duration=${dur}s, Settle=${settle}s)" -ForegroundColor Green
    Write-Host "    Args: $($argList -join ' ')"

    $proc = $null
    try {
        $proc = Start-Process -FilePath $ExePath -ArgumentList $argList -WorkingDirectory $exeDir -PassThru

        $benchInfo = $null
        $pollStart = Get-Date
        $readySeenAt = $null
        $maxWaitSec = 25

        while (((Get-Date) - $pollStart).TotalSeconds -lt $maxWaitSec) {
            if ($proc.HasExited) {
                throw "Process exited prematurely during startup settle for $label (ExitCode=$($proc.ExitCode))"
            }
            if (Test-Path $infoFile) {
                try {
                    $rawJson = Get-Content -Path $infoFile -Raw -Encoding UTF8
                    if (-not [string]::IsNullOrWhiteSpace($rawJson)) {
                        $parsed = $rawJson | ConvertFrom-Json
                        $benchInfo = $parsed
                        if ($readySeenAt -eq $null) {
                            $readySeenAt = Get-Date
                        }
                        if ([int]$benchInfo.window_mode -eq 1) {
                            break
                        }
                        if (((Get-Date) - $readySeenAt).TotalSeconds -ge ($settle + 2)) {
                            break
                        }
                    }
                } catch {
                    # Retry if file is still being flushed
                }
            }
            Start-Sleep -Milliseconds 500
        }

        Start-Sleep -Seconds 2
        if ($proc.HasExited) {
            throw "Process exited prematurely during settle window for $label (ExitCode=$($proc.ExitCode))"
        }

        if ($benchInfo -ne $null) {
            Write-Host ("    BenchInfo: pack_id={0}, is_fallback={1}, mode={2}, fps={3}, paused={4}, visible={5}, window_mode={6}, render_loop={7}, adapter='{8}'" -f `
                $benchInfo.pack_id, $benchInfo.is_fallback, $benchInfo.mode, $benchInfo.fps, $benchInfo.paused, $benchInfo.window_visible, $benchInfo.window_mode, $benchInfo.render_loop_enabled, $benchInfo.video_adapter)
        } else {
            Write-Host "    [WARNING] BenchInfo file not created within ${maxWaitSec}s: $infoFile" -ForegroundColor Yellow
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
        Write-Host ("    Modules: total={0}, gfx=[{1}]" -f $modCount, ($gfxMods -join ", "))

        $global:LASTEXITCODE = 0
        & $measureScript -TargetPid $proc.Id -Label $label -DurationSeconds $dur -IntervalSeconds $IntervalSeconds -OutputCsv $csvPath
        if (($null -ne $LASTEXITCODE -and $LASTEXITCODE -ne 0) -or -not (Test-Path $csvPath)) {
            throw "measure_process.ps1 failed for $label (ExitCode=$LASTEXITCODE, CsvExists=$(Test-Path $csvPath))"
        }

        $metaRecords.Add([PSCustomObject]@{
            Label = $label
            DurationSeconds = $dur
            CsvPath = $csvPath
            ModuleCount = $modCount
            GraphicsDlls = $gfxMods
            BenchInfo = $benchInfo
        })
    } finally {
        if ($proc -ne $null) {
            try {
                if (-not $proc.HasExited) {
                    Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue
                    $proc.WaitForExit(3000) | Out-Null
                }
            } catch {
                # Ignore cleanup errors
            }
        }
        Start-Sleep -Seconds 2
    }
}

$metaOut = Join-Path $ReportDir "release_bench_meta.json"
$metaRecords | ConvertTo-Json -Depth 6 | Set-Content -Path $metaOut -Encoding UTF8
Write-Host ""
Write-Host "[DONE] Benchmark metadata written to: $metaOut" -ForegroundColor Cyan
