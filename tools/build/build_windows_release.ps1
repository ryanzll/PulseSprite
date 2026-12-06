param(
    [string]$Version = "0.2.0",
    [switch]$SkipTests,
    [string]$SignPfxPath = "",
    [string]$SignPfxPassword = "",
    [string]$SignCertThumbprint = "",
    [string]$TimestampUrl = "http://timestamp.digicert.com",
    [switch]$SelfSignedTest
)

$ErrorActionPreference = "Stop"
$ProgressPreference = "SilentlyContinue"
Add-Type -AssemblyName System.IO.Compression.FileSystem
$RepoRoot = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
Push-Location $RepoRoot

$tempCertThumbprint = $null
$stageRoot = Join-Path $env:TEMP ("pulsesprite_release_stage_" + $PID)

try {
    $env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"
    if (Test-Path $stageRoot) { Remove-Item $stageRoot -Recurse -Force }

    if (-not $SkipTests) {
        Write-Host "[1/6] Running Rust workspace unit tests (offline)..."
        & cargo test --workspace --offline
        if ($LASTEXITCODE -ne 0) { throw "cargo test failed with exit code $LASTEXITCODE" }

        Write-Host "[2/6] Running Rust unit tests for the lite build (require-dotnet-runtime)..."
        & cargo test -p pulsesprite --features require-dotnet-runtime --offline
        if ($LASTEXITCODE -ne 0) { throw "lite cargo test failed with exit code $LASTEXITCODE" }

        Write-Host "[3/6] Running Studio unit tests..."
        & npm --prefix studio test
        if ($LASTEXITCODE -ne 0) { throw "npm test failed with exit code $LASTEXITCODE" }
    } else {
        Write-Host "[1-3/6] Skipping unit tests (-SkipTests)."
    }

    Write-Host "[4/6] Building full/lite clients, both Sensor Helper variants & Studio bundle..."
    # Bundled-runtime client: the helper carries .NET inside its exe, so the app has no
    # startup runtime check.
    & cargo build --release --workspace --offline
    if ($LASTEXITCODE -ne 0) { throw "cargo build (full) failed with exit code $LASTEXITCODE" }
    $fullExeBuild = Join-Path $RepoRoot "target\release\PulseSprite.exe"
    if (-not (Test-Path $fullExeBuild)) { throw "Missing release binary: $fullExeBuild" }
    $fullExeStage = Join-Path $stageRoot "exe-full"
    New-Item -ItemType Directory -Force -Path $fullExeStage | Out-Null
    Copy-Item $fullExeBuild (Join-Path $fullExeStage "PulseSprite.exe")

    # Lite client: the helper is framework-dependent, so the app requires .NET 10 at
    # startup (compiled in only for this feature).
    & cargo build --release -p pulsesprite --features require-dotnet-runtime --offline
    if ($LASTEXITCODE -ne 0) { throw "cargo build (lite) failed with exit code $LASTEXITCODE" }
    $liteExeBuild = Join-Path $RepoRoot "target\release\PulseSprite.exe"
    if (-not (Test-Path $liteExeBuild)) { throw "Missing lite release binary: $liteExeBuild" }
    $liteExeStage = Join-Path $stageRoot "exe-lite"
    New-Item -ItemType Directory -Force -Path $liteExeStage | Out-Null
    Copy-Item $liteExeBuild (Join-Path $liteExeStage "PulseSprite.exe")

    $helperProj = Join-Path $RepoRoot "tools\sensor-helper\PulseSpriteSensorHelper.csproj"
    if (Test-Path $helperProj) {
        Write-Host "  Publishing bundled-runtime Sensor Helper..."
        & dotnet publish $helperProj -c Release -r win-x64 -p:PublishSingleFile=true `
            -o (Join-Path $stageRoot "helper-full")
        if ($LASTEXITCODE -ne 0) { throw "dotnet publish (bundled helper) failed with exit code $LASTEXITCODE" }

        Write-Host "  Publishing framework-dependent Sensor Helper (requires .NET 10)..."
        & dotnet publish $helperProj -c Release -r win-x64 --self-contained false `
            -p:PublishSingleFile=true -p:EnableCompressionInSingleFile=false `
            -o (Join-Path $stageRoot "helper-lite")
        if ($LASTEXITCODE -ne 0) { throw "dotnet publish (framework-dependent helper) failed with exit code $LASTEXITCODE" }
    } else {
        Write-Warning "Sensor Helper project not found; client packages will omit PulseSpriteSensorHelper.exe."
    }

    & npm --prefix studio run build
    if ($LASTEXITCODE -ne 0) { throw "npm run build failed with exit code $LASTEXITCODE" }

    Write-Host "[5/6] Staging Windows release packages in dist/windows/..."
    $distDir = Join-Path $RepoRoot "dist\windows"
    New-Item -ItemType Directory -Force -Path $distDir | Out-Null

    $clientFullStage = Join-Path $stageRoot "client-full"
    $clientLiteStage = Join-Path $stageRoot "client-lite"
    $studioStage = Join-Path $stageRoot "studio"
    New-Item -ItemType Directory -Force -Path (Join-Path $clientFullStage "packs") | Out-Null
    New-Item -ItemType Directory -Force -Path (Join-Path $clientLiteStage "packs") | Out-Null
    New-Item -ItemType Directory -Force -Path $studioStage | Out-Null

    # 1. Full portable client (bundled sensor runtime, no .NET required)
    Copy-Item (Join-Path $fullExeStage "PulseSprite.exe") (Join-Path $clientFullStage "PulseSprite.exe")
    $helperFullExe = Join-Path $stageRoot "helper-full\PulseSpriteSensorHelper.exe"
    if (-not (Test-Path $helperFullExe)) { throw "Missing bundled helper: $helperFullExe" }
    Copy-Item $helperFullExe (Join-Path $clientFullStage "PulseSpriteSensorHelper.exe")
    Copy-Item (Join-Path $RepoRoot "assets\packs\sprite_aqua_star") (Join-Path $clientFullStage "packs\sprite_aqua_star") -Recurse

    $readmeFull = @"
PulseSprite v$Version - Windows Portable Client (with runtime)
============================================================

1. Double-click PulseSprite.exe to run in the Windows system tray (portable, no installer required).
2. Right-click the tray icon to:
   - Open Settings (Simple Mode by default: live preview, 1-click presets, quick controls, .zip skin import; switch to Advanced Mode for custom rules & simulator)
   - Switch preset / toggle autostart (HKCU Run) / pause or resume / rescan packs / exit
3. Fan & CPU Temperature Monitoring:
   - Bundled PulseSpriteSensorHelper.exe (co-located in this folder) includes the .NET runtime,
     so no separate .NET installation is required.
   - Also automatically detects a running LibreHardwareMonitor (HTTP Web Server port 8085 / WMI)
     or HWiNFO64 (Shared Memory).
4. Custom Skin Packs (.zip):
   - Import directly in Settings -> "Import Skin Pack (.zip)" or drop packs into:
     %LOCALAPPDATA%\PulseSprite\packs
5. PulseSprite Studio is distributed separately in PulseSprite-Studio-v$Version-web.zip.

Third-Party Notices:
- Built-in optional PulseSpriteSensorHelper uses LibreHardwareMonitorLib (MPL-2.0) and PawnIO (GPLv2 driver binary by namazso, signed).
"@
    Set-Content -Path (Join-Path $clientFullStage "README_WINDOWS.txt") -Value $readmeFull -Encoding UTF8

    # 2. Lite portable client (framework-dependent sensor runtime; requires .NET 10)
    Copy-Item (Join-Path $liteExeStage "PulseSprite.exe") (Join-Path $clientLiteStage "PulseSprite.exe")
    $helperLiteExe = Join-Path $stageRoot "helper-lite\PulseSpriteSensorHelper.exe"
    if (-not (Test-Path $helperLiteExe)) { throw "Missing framework-dependent helper: $helperLiteExe" }
    Copy-Item $helperLiteExe (Join-Path $clientLiteStage "PulseSpriteSensorHelper.exe")
    Copy-Item (Join-Path $RepoRoot "assets\packs\sprite_aqua_star") (Join-Path $clientLiteStage "packs\sprite_aqua_star") -Recurse

    $readmeLite = @"
PulseSprite v$Version - Windows Portable Client (without runtime; requires .NET 10)
=================================================================================

REQUIRED PREREQUISITE: .NET 10 Runtime (x64)
  https://dotnet.microsoft.com/download/dotnet/10.0
  Choose "Windows x64 -> .NET Runtime 10.0.x" and install it before launching.
  .NET 8/9 does not satisfy the requirement. PulseSprite checks once at startup and,
  when the runtime is missing, shows a dialog with the download page and exits.

1. Double-click PulseSprite.exe to run in the Windows system tray (portable, no installer required).
2. Right-click the tray icon to:
   - Open Settings (Simple Mode by default: live preview, 1-click presets, quick controls, .zip skin import; switch to Advanced Mode for custom rules & simulator)
   - Switch preset / toggle autostart (HKCU Run) / pause or resume / rescan packs / exit
3. Fan & CPU Temperature Monitoring:
   - Bundled PulseSpriteSensorHelper.exe (co-located in this folder) uses the installed .NET 10 runtime.
   - Also automatically detects a running LibreHardwareMonitor (HTTP Web Server port 8085 / WMI)
     or HWiNFO64 (Shared Memory).
4. Custom Skin Packs (.zip):
   - Import directly in Settings -> "Import Skin Pack (.zip)" or drop packs into:
     %LOCALAPPDATA%\PulseSprite\packs
5. PulseSprite Studio is distributed separately in PulseSprite-Studio-v$Version-web.zip.

Third-Party Notices:
- Built-in optional PulseSpriteSensorHelper uses LibreHardwareMonitorLib (MPL-2.0) and PawnIO (GPLv2 driver binary by namazso, signed).
"@
    Set-Content -Path (Join-Path $clientLiteStage "README_WINDOWS.txt") -Value $readmeLite -Encoding UTF8

    # 3. Decoupled Web Studio Offline Package
    Copy-Item (Join-Path $RepoRoot "studio\dist\*") $studioStage -Recurse
    $startStudioPs1 = @'
param(
    [int]$Port = 4173,
    [switch]$NoBrowser
)

$ErrorActionPreference = "Stop"
$RootDir = $PSScriptRoot

$MimeTypes = @{
    ".html" = "text/html; charset=utf-8"
    ".js"   = "application/javascript; charset=utf-8"
    ".css"  = "text/css; charset=utf-8"
    ".json" = "application/json; charset=utf-8"
    ".png"  = "image/png"
    ".svg"  = "image/svg+xml"
    ".ico"  = "image/x-icon"
}

$listener = $null
for ($tryPort = $Port; $tryPort -lt ($Port + 20); $tryPort++) {
    $candidate = New-Object System.Net.HttpListener
    $prefix = "http://127.0.0.1:$tryPort/"
    $candidate.Prefixes.Add($prefix)
    try {
        $candidate.Start()
        $listener = $candidate
        $Port = $tryPort
        break
    } catch {
        $candidate.Close()
    }
}

if (-not $listener) {
    throw "Unable to bind any local port starting from $Port"
}

$url = "http://127.0.0.1:$Port/"
Write-Host "PulseSprite Studio local server running at $url (Press Ctrl+C to stop)"
if (-not $NoBrowser) {
    Start-Process $url
}

try {
    while ($listener.IsListening) {
        $ctx = $listener.GetContext()
        $reqPath = $ctx.Request.Url.AbsolutePath.TrimStart('/')
        if ([string]::IsNullOrEmpty($reqPath)) { $reqPath = "index.html" }
        $safeRel = $reqPath -replace '\.\.', '' -replace '/', '\'
        $fullPath = Join-Path $RootDir $safeRel
        if (-not (Test-Path $fullPath -PathType Leaf)) {
            $ctx.Response.StatusCode = 404
            $msg = [System.Text.Encoding]::UTF8.GetBytes("404 Not Found")
            $ctx.Response.OutputStream.Write($msg, 0, $msg.Length)
            $ctx.Response.Close()
            continue
        }
        $ext = [System.IO.Path]::GetExtension($fullPath).ToLowerInvariant()
        $ctx.Response.ContentType = if ($MimeTypes.ContainsKey($ext)) { $MimeTypes[$ext] } else { "application/octet-stream" }
        $bytes = [System.IO.File]::ReadAllBytes($fullPath)
        $ctx.Response.ContentLength64 = $bytes.Length
        $ctx.Response.OutputStream.Write($bytes, 0, $bytes.Length)
        $ctx.Response.Close()
    }
} finally {
    $listener.Stop()
    $listener.Close()
}
'@
    Set-Content -Path (Join-Path $studioStage "start_studio.ps1") -Value $startStudioPs1 -Encoding UTF8

    $openBat = "@echo off`r`npowershell -NoProfile -ExecutionPolicy Bypass -File `"%~dp0start_studio.ps1`"`r`n"
    [System.IO.File]::WriteAllText((Join-Path $studioStage "Open_PulseSprite_Studio.bat"), $openBat, [System.Text.Encoding]::ASCII)

    $readmeStudio = @"
PulseSprite Studio v$Version - Offline Web Package
=================================================

1. Double-click Open_PulseSprite_Studio.bat (or run: powershell -ExecutionPolicy Bypass -File .\start_studio.ps1) to start a local static server and open your browser.
2. Drop an image / GIF / APNG / SpriteSheet to bake 16/24/32px tray frames, compare on dark/light taskbars, configure bindings, and export a .zip skin pack.
3. In PulseSprite client Settings -> "+ Import Skin Pack (.zip)", pick the exported .zip to hot-load immediately.
"@
    Set-Content -Path (Join-Path $studioStage "README_STUDIO.txt") -Value $readmeStudio -Encoding UTF8

    $studioZip = Join-Path $distDir "PulseSprite-Studio-v$Version-web.zip"
    if (Test-Path $studioZip) { Remove-Item $studioZip -Force }
    [System.IO.Compression.ZipFile]::CreateFromDirectory($studioStage, $studioZip)

    # 4. Optional Authenticode signing of all shipped executables
    $sigMode = "unsigned"
    $signTargets = @(
        (Join-Path $clientFullStage "PulseSprite.exe"),
        (Join-Path $clientLiteStage "PulseSprite.exe"),
        (Join-Path $clientFullStage "PulseSpriteSensorHelper.exe"),
        (Join-Path $clientLiteStage "PulseSpriteSensorHelper.exe")
    )
    if ($SignPfxPath -or $SignCertThumbprint -or $SelfSignedTest) {
        $signtool = Get-ChildItem "C:\Program Files (x86)\Windows Kits\10\bin" -Recurse -Filter signtool.exe -ErrorAction SilentlyContinue |
            Where-Object { $_.FullName -match '\\x64\\' } |
            Select-Object -First 1 -ExpandProperty FullName
        if (-not $signtool) { throw "Windows SDK x64 signtool.exe not found" }

        $signArgsBase = $null
        if ($SignPfxPath) {
            $signArgsBase = @("sign", "/f", $SignPfxPath, "/fd", "SHA256", "/d", "PulseSprite")
            if ($SignPfxPassword) { $signArgsBase += @("/p", $SignPfxPassword) }
            if ($TimestampUrl) { $signArgsBase += @("/tr", $TimestampUrl, "/td", "SHA256") }
            $sigMode = "pfx_production"
        } elseif ($SignCertThumbprint) {
            $signArgsBase = @("sign", "/sha1", $SignCertThumbprint, "/fd", "SHA256", "/d", "PulseSprite")
            if ($TimestampUrl) { $signArgsBase += @("/tr", $TimestampUrl, "/td", "SHA256") }
            $sigMode = "store_production"
        } elseif ($SelfSignedTest) {
            Write-Warning "Using temporary local self-signed test cert (-SelfSignedTest). NOT trusted by Smart App Control for public release."
            $cert = New-SelfSignedCertificate -Type CodeSigningCert -Subject "CN=PulseSprite Local Test" -CertStoreLocation "Cert:\CurrentUser\My"
            $tempCertThumbprint = $cert.Thumbprint
            $signArgsBase = @("sign", "/sha1", $tempCertThumbprint, "/fd", "SHA256", "/d", "PulseSprite Dev Test")
            $sigMode = "self_signed_test"
        }

        foreach ($target in $signTargets) {
            & $signtool @signArgsBase $target
            if ($LASTEXITCODE -ne 0) { throw "signtool sign failed for $target" }
            if ($sigMode -ne "self_signed_test") {
                & $signtool verify /pa /v $target
                if ($LASTEXITCODE -ne 0) { throw "signtool verify failed for $target" }
            }
        }
    } else {
        Write-Host "[6/6] No signing parameters provided; packaging unsigned binaries (use -SignPfxPath or -SignCertThumbprint for release)."
    }

    # Create the client archives after optional signing so they contain the final binaries.
    $clientFullZip = Join-Path $distDir "PulseSprite-v$Version-win64-portable-with-runtime.zip"
    if (Test-Path $clientFullZip) { Remove-Item $clientFullZip -Force }
    [System.IO.Compression.ZipFile]::CreateFromDirectory($clientFullStage, $clientFullZip)

    $clientLiteZip = Join-Path $distDir "PulseSprite-v$Version-win64-portable-without-runtime.zip"
    if (Test-Path $clientLiteZip) { Remove-Item $clientLiteZip -Force }
    [System.IO.Compression.ZipFile]::CreateFromDirectory($clientLiteStage, $clientLiteZip)

    # 5. SHA256SUMS.txt
    $hClientFull = (Get-FileHash $clientFullZip -Algorithm SHA256).Hash
    $hClientLite = (Get-FileHash $clientLiteZip -Algorithm SHA256).Hash
    $hStudio = (Get-FileHash $studioZip -Algorithm SHA256).Hash

    $sums = @(
        "$hClientFull  PulseSprite-v$Version-win64-portable-with-runtime.zip",
        "$hClientLite  PulseSprite-v$Version-win64-portable-without-runtime.zip",
        "$hStudio  PulseSprite-Studio-v$Version-web.zip"
    )
    Set-Content -Path (Join-Path $distDir "SHA256SUMS.txt") -Value ($sums -join "`r`n") -Encoding UTF8

    $summary = [ordered]@{
        version = $Version
        signing_mode = $sigMode
        full_client_zip = $clientFullZip
        full_client_zip_bytes = (Get-Item $clientFullZip).Length
        full_client_zip_sha256 = $hClientFull
        lite_client_zip = $clientLiteZip
        lite_client_zip_bytes = (Get-Item $clientLiteZip).Length
        lite_client_zip_sha256 = $hClientLite
        studio_zip = $studioZip
        studio_zip_bytes = (Get-Item $studioZip).Length
        studio_zip_sha256 = $hStudio
    }
    Write-Host ($summary | ConvertTo-Json -Depth 4)
} finally {
    if ($tempCertThumbprint) {
        Get-Item "Cert:\CurrentUser\My\$tempCertThumbprint" -ErrorAction SilentlyContinue | Remove-Item -Force -ErrorAction SilentlyContinue
    }
    if (Test-Path $stageRoot) {
        Remove-Item $stageRoot -Recurse -Force -ErrorAction SilentlyContinue
    }
    Pop-Location
}
