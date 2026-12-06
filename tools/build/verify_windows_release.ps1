param(
    [string]$Version = "0.2.0",
    [switch]$TestSelfSign,
    [switch]$KnownStudioExportBroken,
    [string]$ReportOut = ""
)

$ErrorActionPreference = "Stop"
Add-Type -AssemblyName System.IO.Compression.FileSystem

$RepoRoot = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$DistDir = Join-Path $RepoRoot "dist\windows"
$ClientZip = Join-Path $DistDir "PulseSprite-v$Version-win64-portable-with-runtime.zip"
$ClientLiteZip = Join-Path $DistDir "PulseSprite-v$Version-win64-portable-without-runtime.zip"
$StudioZip = Join-Path $DistDir "PulseSprite-Studio-v$Version-web.zip"
$SumsFile = Join-Path $DistDir "SHA256SUMS.txt"

$tmpRoot = Join-Path $env:TEMP ("pulsesprite_win_verify_" + $PID)
$tempCertThumbprint = $null
$proc1 = $null
$proc3 = $null
$procLite = $null
$procLiteMissing = $null

try {
    if (-not (Test-Path $ClientZip)) { throw "Missing full client zip: $ClientZip" }
    if (-not (Test-Path $ClientLiteZip)) { throw "Missing lite client zip: $ClientLiteZip" }
    if (-not (Test-Path $StudioZip)) { throw "Missing studio zip: $StudioZip" }
    if (-not (Test-Path $SumsFile)) { throw "Missing SHA256SUMS: $SumsFile" }

    # 0. Verify SHA256SUMS & binary/package decoupling
    $sumLines = Get-Content $SumsFile
    $expectedClient = ($sumLines | Where-Object { $_ -match "PulseSprite-v$Version-win64-portable-with-runtime\.zip$" } | Select-Object -First 1) -split '\s+' | Select-Object -First 1
    $expectedLite = ($sumLines | Where-Object { $_ -match "PulseSprite-v$Version-win64-portable-without-runtime\.zip$" } | Select-Object -First 1) -split '\s+' | Select-Object -First 1
    $expectedStudio = ($sumLines | Where-Object { $_ -match "PulseSprite-Studio-v$Version-web\.zip$" } | Select-Object -First 1) -split '\s+' | Select-Object -First 1
    $actualClient = (Get-FileHash $ClientZip -Algorithm SHA256).Hash
    $actualLite = (Get-FileHash $ClientLiteZip -Algorithm SHA256).Hash
    $actualStudio = (Get-FileHash $StudioZip -Algorithm SHA256).Hash
    if ($actualClient -ne $expectedClient) { throw "Full client zip SHA256 mismatch" }
    if ($actualLite -ne $expectedLite) { throw "Lite client zip SHA256 mismatch" }
    if ($actualStudio -ne $expectedStudio) { throw "Studio zip SHA256 mismatch" }

    foreach ($archivePath in @($ClientZip, $ClientLiteZip)) {
        $archive = [System.IO.Compression.ZipFile]::OpenRead($archivePath)
        try {
            $entryNames = $archive.Entries | ForEach-Object { $_.FullName -replace '\\', '/' }
            if (-not ($entryNames -contains "PulseSprite.exe")) { throw "Portable zip missing PulseSprite.exe: $archivePath" }
            if (-not ($entryNames -contains "PulseSpriteSensorHelper.exe")) { throw "Portable zip missing PulseSpriteSensorHelper.exe: $archivePath" }
            if (-not ($entryNames -contains "packs/sprite_aqua_star/manifest.json")) { throw "Portable zip missing sprite_aqua_star: $archivePath" }
            $forbidden = $entryNames | Where-Object { $_ -match '(^|/)studio/' -or $_ -match '\.(ts|tsx)$' -or $_ -match 'vite' }
            if ($forbidden) { throw "Portable zip must not contain Studio assets: $($forbidden -join ', ')" }
        } finally {
            $archive.Dispose()
        }
    }

    if (Test-Path $tmpRoot) { Remove-Item $tmpRoot -Recurse -Force }
    $clientDir = Join-Path $tmpRoot "client-full"
    $clientLiteDir = Join-Path $tmpRoot "client-lite"
    $studioDir = Join-Path $tmpRoot "studio"
    New-Item -ItemType Directory -Force -Path $clientDir | Out-Null
    New-Item -ItemType Directory -Force -Path $clientLiteDir | Out-Null
    New-Item -ItemType Directory -Force -Path $studioDir | Out-Null

    [System.IO.Compression.ZipFile]::ExtractToDirectory($ClientZip, $clientDir)
    [System.IO.Compression.ZipFile]::ExtractToDirectory($ClientLiteZip, $clientLiteDir)
    [System.IO.Compression.ZipFile]::ExtractToDirectory($StudioZip, $studioDir)

    $portableExe = Join-Path $clientDir "PulseSprite.exe"
    $portableLiteExe = Join-Path $clientLiteDir "PulseSprite.exe"
    $exeSizeBytes = (Get-Item $portableExe).Length
    if ($exeSizeBytes -gt 5 * 1024 * 1024) {
        throw "Full portable PulseSprite.exe exceeds 5 MiB limit: $exeSizeBytes bytes"
    }
    if ((Get-Item (Join-Path $clientDir "PulseSpriteSensorHelper.exe")).Length -gt (60 * 1024 * 1024)) {
        throw "Bundled-runtime helper is unexpectedly large"
    }
    $liteHelperBytes = (Get-Item (Join-Path $clientLiteDir "PulseSpriteSensorHelper.exe")).Length
    if ($liteHelperBytes -gt (15 * 1024 * 1024)) {
        throw "Lite helper is unexpectedly large ($liteHelperBytes bytes); expected a framework-dependent build"
    }

    # Ensure no existing PulseSprite instance blocks mutex test
    $preExisting = Get-Process -Name "PulseSprite" -ErrorAction SilentlyContinue
    if ($preExisting) {
        throw "An existing PulseSprite process is running (PID $($preExisting.Id -join ',')); stop it before running single-instance verification."
    }

    # 1. Clean portable startup (bundled packs/sprite_aqua_star + working set check)
    $info1 = Join-Path $tmpRoot "bench1.json"
    $proc1 = Start-Process -FilePath $portableExe -ArgumentList @("--bench-paused", "--disable-telemetry", "--bench-info-out=$info1") -PassThru
    $deadline1 = (Get-Date).AddSeconds(10)
    while (-not (Test-Path $info1) -and (Get-Date) -lt $deadline1) { Start-Sleep -Milliseconds 200 }
    if (-not (Test-Path $info1)) { throw "Test 1 failed: bench1.json not created" }
    $json1 = Get-Content $info1 -Raw | ConvertFrom-Json
    if ($json1.is_fallback -ne $false) { throw "Test 1 failed: is_fallback is true" }
    if ($json1.pack_id -ne "sprite_aqua_star") { throw "Test 1 failed: expected sprite_aqua_star, got $($json1.pack_id)" }
    if ($json1.loaded_raw_frames -le 0) { throw "Test 1 failed: loaded_raw_frames <= 0" }
    Start-Sleep -Milliseconds 500
    $proc1.Refresh()
    $wsMb = [Math]::Round($proc1.WorkingSet64 / 1MB, 2)
    if ($wsMb -ge 25.0) { throw "Test 1 failed: Working Set $wsMb MB >= 25 MB" }

    # 2. Single-instance mutex check while proc1 is alive
    $info2 = Join-Path $tmpRoot "bench2.json"
    $proc2 = Start-Process -FilePath $portableExe -ArgumentList @("--bench-paused", "--disable-telemetry", "--bench-info-out=$info2") -PassThru
    $exitedInTime = $proc2.WaitForExit(4000)
    if (-not $exitedInTime) {
        Stop-Process -Id $proc2.Id -Force -ErrorAction SilentlyContinue
        throw "Test 2 failed: second instance did not exit within 4s"
    }
    if ($proc2.ExitCode -ne 0) { throw "Test 2 failed: second instance exit code $($proc2.ExitCode)" }
    if (Test-Path $info2) { throw "Test 2 failed: second instance wrote bench2.json despite mutex" }

    Stop-Process -Id $proc1.Id -Force
    $proc1.WaitForExit(3000) | Out-Null
    $proc1 = $null

    # 1b. Lite client startup (this build machine has .NET 10 installed)
    $infoLite = Join-Path $tmpRoot "bench_lite.json"
    $procLite = Start-Process -FilePath $portableLiteExe -ArgumentList @("--bench-paused", "--disable-telemetry", "--bench-info-out=$infoLite") -PassThru
    $deadlineLite = (Get-Date).AddSeconds(10)
    while (-not (Test-Path $infoLite) -and (Get-Date) -lt $deadlineLite) { Start-Sleep -Milliseconds 200 }
    if (-not (Test-Path $infoLite)) { throw "Test 1b failed: lite bench json not created" }
    $jsonLite = Get-Content $infoLite -Raw | ConvertFrom-Json
    if ($jsonLite.pack_id -ne "sprite_aqua_star" -or $jsonLite.is_fallback -ne $false) {
        throw "Test 1b failed: lite pack did not load (pack_id=$($jsonLite.pack_id), is_fallback=$($jsonLite.is_fallback))"
    }
    Stop-Process -Id $procLite.Id -Force
    $procLite.WaitForExit(3000) | Out-Null
    $procLite = $null

    # 1c. Lite client must exit (code 2) without UI when .NET is missing
    $infoMissing = Join-Path $tmpRoot "bench_missing_runtime.json"
    $procLiteMissing = Start-Process -FilePath $portableLiteExe -ArgumentList @(
        "--allow-multiple", "--simulate-missing-dotnet", "--runtime-check-exit",
        "--bench-paused", "--disable-telemetry", "--bench-info-out=$infoMissing"
    ) -PassThru
    if (-not $procLiteMissing.WaitForExit(6000)) {
        Stop-Process -Id $procLiteMissing.Id -Force -ErrorAction SilentlyContinue
        throw "Test 1c failed: lite client did not exit when the runtime was missing"
    }
    if ($procLiteMissing.ExitCode -ne 2) {
        throw "Test 1c failed: expected exit code 2, got $($procLiteMissing.ExitCode)"
    }
    if (Test-Path $infoMissing) {
        throw "Test 1c failed: lite client wrote bench info despite the missing runtime"
    }
    $procLiteMissing = $null

    # 3. Studio Lv1 Single-Image Revival .zip -> Portable Client Hot-Load
    $genScript = Join-Path $tmpRoot "gen_studio_zip.ts"
    $studioZipOut = Join-Path $tmpRoot "win_e2e_revival.zip"
    $studioCoreUrl = ([System.Uri](Join-Path $RepoRoot "studio\src\core")).AbsoluteUri
    $genCode = @"
import fs from "node:fs";
import { createRgba, setPixel } from "$studioCoreUrl/builtinProps.ts";
import { DEFAULT_REVIVAL_OPTIONS, bakePixelSafeTrayStates, preprocessSingleImage } from "$studioCoreUrl/singleImageRevival.ts";
import { getPresetById } from "$studioCoreUrl/types.ts";
import { buildPackV2Zip } from "$studioCoreUrl/zipExporter.ts";

const outPath = process.argv[2];
const img = createRgba(128, 128);
for (let y = 0; y < 128; y++) {
  for (let x = 0; x < 128; x++) setPixel(img, x, y, [242, 246, 252, 255]);
}
for (let y = 20; y <= 112; y++) {
  for (let x = 24; x <= 104; x++) {
    const dx = (x - 64) / 40;
    const dy = (y - 66) / 46;
    if (dx * dx + dy * dy <= 1.0) {
      setPixel(img, x, y, dx * dx + dy * dy >= 0.78 ? [18, 22, 38, 255] : [48, 218, 208, 255]);
    }
  }
}
const rev = preprocessSingleImage(img, DEFAULT_REVIVAL_OPTIONS);
const baked = bakePixelSafeTrayStates(rev.base16);
const built = buildPackV2Zip(
  { id: "win_e2e_revival", name: "Win E2E Revival", author: "Verify Script", macosTemplate: false },
  baked,
  getPresetById("daily_balanced")
);
fs.writeFileSync(outPath, built.zipBytes);
"@
    Set-Content -Path $genScript -Value $genCode -Encoding UTF8
    & node $genScript $studioZipOut
    if ($LASTEXITCODE -ne 0) { throw "Test 3 failed: Studio zip generation error" }

    $info3 = Join-Path $tmpRoot "bench3.json"
    $proc3 = Start-Process -FilePath $portableExe -ArgumentList @("--pack-dir=$studioZipOut", "--bench-paused", "--disable-telemetry", "--bench-info-out=$info3") -PassThru
    $deadline3 = (Get-Date).AddSeconds(10)
    while (-not (Test-Path $info3) -and (Get-Date) -lt $deadline3) { Start-Sleep -Milliseconds 200 }
    if (-not (Test-Path $info3)) { throw "Test 3 failed: bench3.json not created" }
    Stop-Process -Id $proc3.Id -Force
    $proc3.WaitForExit(3000) | Out-Null
    $proc3 = $null

    $json3 = Get-Content $info3 -Raw | ConvertFrom-Json
    $studioTestStatus = "passed"
    $studioIssue = $null
    if ($json3.is_fallback -ne $false) {
        $studioIssue = "Studio zip fell back to embedded"
    } elseif ($json3.pack_id -ne "win_e2e_revival") {
        $studioIssue = "pack_id=$($json3.pack_id)"
    } elseif ($json3.loaded_raw_frames -ne 14) {
        $studioIssue = "expected 14 frames, got $($json3.loaded_raw_frames)"
    }
    if ($studioIssue) {
        if (-not $KnownStudioExportBroken) {
            throw "Test 3 failed: $studioIssue (pass -KnownStudioExportBroken to record it as a known issue)"
        }
        Write-Warning "Test 3 KNOWN ISSUE: $studioIssue. Studio still emits the legacy manifest; the current client only loads the new animations/tray.layers schema."
        $studioTestStatus = "known_failure: $studioIssue"
    }

    # 4. Unprivileged Telemetry Probe
    $probeExe = Join-Path $RepoRoot "target\release\telemetry_probe.exe"
    $probeJsonPath = Join-Path $tmpRoot "telemetry_probe.json"
    & $probeExe --samples 2 --interval-ms 500 --json-out $probeJsonPath | Out-Null
    if ($LASTEXITCODE -ne 0) { throw "Test 4 failed: telemetry_probe exited $LASTEXITCODE" }
    if (-not (Test-Path $probeJsonPath)) { throw "Test 4 failed: telemetry_probe JSON not written" }
    $probeJson = Get-Content $probeJsonPath -Raw | ConvertFrom-Json
    if ($probeJson.capabilities.elevated -ne $false) { throw "Test 4 failed: expected elevated=false" }
    $expectedKeys = @("cpu.usage", "gpu.usage", "mem.usage", "disk.usage", "net.speed", "temp.cpu", "temp.gpu", "fan.cpu", "fan.sys", "battery.level")
    foreach ($k in $expectedKeys) {
        if (-not ($probeJson.metrics.PSObject.Properties.Name -contains $k)) {
            throw "Test 4 failed: missing metric $k"
        }
    }

    # 5. Authenticode Self-Signed Pipeline Test (optional, on temporary copy)
    $signResult = "skipped"
    if ($TestSelfSign) {
        $signtool = Get-ChildItem "C:\Program Files (x86)\Windows Kits\10\bin" -Recurse -Filter signtool.exe -ErrorAction SilentlyContinue |
            Where-Object { $_.FullName -match '\\x64\\' } |
            Select-Object -First 1 -ExpandProperty FullName
        if (-not $signtool) { throw "Test 5 failed: x64 signtool.exe not found" }
        $signCopy = Join-Path $tmpRoot "PulseSprite_sign_check.exe"
        Copy-Item $portableExe $signCopy
        $cert = New-SelfSignedCertificate -Type CodeSigningCert -Subject "CN=PulseSprite Dev Test" -CertStoreLocation "Cert:\CurrentUser\My"
        $tempCertThumbprint = $cert.Thumbprint
        & $signtool sign /sha1 $tempCertThumbprint /fd SHA256 /d "PulseSprite Dev Test" $signCopy | Out-Null
        if ($LASTEXITCODE -ne 0) { throw "Test 5 failed: signtool sign failed" }
        $sigInfo = Get-AuthenticodeSignature -FilePath $signCopy
        if (-not $sigInfo.SignerCertificate -or $sigInfo.SignerCertificate.Thumbprint -ne $tempCertThumbprint) {
            throw "Test 5 failed: SignerCertificate mismatch"
        }
        if ($sigInfo.Status -eq "HashMismatch") {
            throw "Test 5 failed: HashMismatch"
        }
        $signResult = "passed ($($sigInfo.Status), thumbprint=$($tempCertThumbprint.Substring(0,8))...)"
    }

    # 6. Studio Offline Web Package Check
    $studioHtml = Join-Path $studioDir "index.html"
    $studioPs1 = Join-Path $studioDir "start_studio.ps1"
    $studioBat = Join-Path $studioDir "Open_PulseSprite_Studio.bat"
    $studioReadme = Join-Path $studioDir "README_STUDIO.txt"
    $studioJs = Get-ChildItem (Join-Path $studioDir "assets") -Filter "*.js" -ErrorAction SilentlyContinue
    $studioCss = Get-ChildItem (Join-Path $studioDir "assets") -Filter "*.css" -ErrorAction SilentlyContinue
    if (-not (Test-Path $studioHtml) -or -not (Test-Path $studioPs1) -or -not (Test-Path $studioBat) -or -not (Test-Path $studioReadme) -or -not $studioJs -or -not $studioCss) {
        throw "Test 6 failed: incomplete Studio web zip contents"
    }
    $parseErrors = $null
    $tokens = $null
    [System.Management.Automation.Language.Parser]::ParseFile($studioPs1, [ref]$tokens, [ref]$parseErrors) | Out-Null
    if ($parseErrors.Count -gt 0) {
        throw "Test 6 failed: start_studio.ps1 syntax error: $($parseErrors[0].Message)"
    }

    $report = [ordered]@{
        verified_at = (Get-Date).ToString("o")
        version = $Version
        exe_bytes = $exeSizeBytes
        full_client_zip_bytes = (Get-Item $ClientZip).Length
        full_client_zip_sha256 = $actualClient
        lite_client_zip_bytes = (Get-Item $ClientLiteZip).Length
        lite_client_zip_sha256 = $actualLite
        lite_helper_bytes = $liteHelperBytes
        studio_zip_bytes = (Get-Item $StudioZip).Length
        studio_zip_sha256 = $actualStudio
        test1_clean_portable = @{
            pack_id = $json1.pack_id
            is_fallback = $json1.is_fallback
            loaded_raw_frames = $json1.loaded_raw_frames
            tray_px = $json1.tray_px
            working_set_mb = $wsMb
        }
        test1b_lite_clean_portable = @{
            pack_id = $jsonLite.pack_id
            is_fallback = $jsonLite.is_fallback
            loaded_raw_frames = $jsonLite.loaded_raw_frames
            tray_px = $jsonLite.tray_px
        }
        test1c_lite_missing_runtime = "passed (exit code 2, no bench output)"
        test2_single_instance_mutex = "passed (2nd exited code 0, no bench2.json)"
        test3_studio_zip_hotload = @{
            status = $studioTestStatus
            pack_id = $json3.pack_id
            is_fallback = $json3.is_fallback
            loaded_raw_frames = $json3.loaded_raw_frames
            tray_px = $json3.tray_px
        }
        test4_telemetry_probe = @{
            elevated = $probeJson.capabilities.elevated
            metric_count = ($probeJson.metrics.PSObject.Properties | Measure-Object).Count
        }
        test5_authenticode_pipeline = $signResult
        test6_studio_offline_bundle = "passed (index.html + assets + valid start_studio.ps1)"
    }

    $jsonReport = $report | ConvertTo-Json -Depth 5
    if ($ReportOut) {
        $parent = Split-Path -Parent $ReportOut
        if ($parent) { New-Item -ItemType Directory -Force -Path $parent | Out-Null }
        Set-Content -Path $ReportOut -Value $jsonReport -Encoding UTF8
    }
    Write-Host $jsonReport
} finally {
    if ($proc1 -and -not $proc1.HasExited) { Stop-Process -Id $proc1.Id -Force -ErrorAction SilentlyContinue }
    if ($proc3 -and -not $proc3.HasExited) { Stop-Process -Id $proc3.Id -Force -ErrorAction SilentlyContinue }
    if ($procLite -and -not $procLite.HasExited) { Stop-Process -Id $procLite.Id -Force -ErrorAction SilentlyContinue }
    if ($procLiteMissing -and -not $procLiteMissing.HasExited) { Stop-Process -Id $procLiteMissing.Id -Force -ErrorAction SilentlyContinue }
    if ($tempCertThumbprint) {
        Get-Item "Cert:\CurrentUser\My\$tempCertThumbprint" -ErrorAction SilentlyContinue | Remove-Item -Force -ErrorAction SilentlyContinue
    }
    if (Test-Path $tmpRoot) {
        Remove-Item $tmpRoot -Recurse -Force -ErrorAction SilentlyContinue
    }
}
