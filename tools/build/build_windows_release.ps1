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

    if (-not $SkipTests) {
        Write-Host "[1/5] Running Rust workspace unit tests (offline)..."
        & cargo test --workspace --offline
        if ($LASTEXITCODE -ne 0) { throw "cargo test failed with exit code $LASTEXITCODE" }

        Write-Host "[2/5] Running Studio unit tests..."
        & npm --prefix studio test
        if ($LASTEXITCODE -ne 0) { throw "npm test failed with exit code $LASTEXITCODE" }
    } else {
        Write-Host "[1-2/5] Skipping unit tests (-SkipTests)."
    }

    Write-Host "[3/5] Building Rust release binaries, Sensor Helper & Studio production bundle..."
    & cargo build --release --workspace --offline
    if ($LASTEXITCODE -ne 0) { throw "cargo build --release failed with exit code $LASTEXITCODE" }

    $helperProj = Join-Path $RepoRoot "tools\sensor-helper\PulseSpriteSensorHelper.csproj"
    if (Test-Path $helperProj) {
        & dotnet publish $helperProj -c Release -r win-x64
        if ($LASTEXITCODE -ne 0) { throw "dotnet publish PulseSpriteSensorHelper failed with exit code $LASTEXITCODE" }
    }

    & npm --prefix studio run build
    if ($LASTEXITCODE -ne 0) { throw "npm run build failed with exit code $LASTEXITCODE" }

    $exePath = Join-Path $RepoRoot "target\release\PulseSprite.exe"
    if (-not (Test-Path $exePath)) { throw "Missing release binary: $exePath" }

    $sigMode = "unsigned"
    if ($SignPfxPath -or $SignCertThumbprint -or $SelfSignedTest) {
        $signtool = Get-ChildItem "C:\Program Files (x86)\Windows Kits\10\bin" -Recurse -Filter signtool.exe -ErrorAction SilentlyContinue |
            Where-Object { $_.FullName -match '\\x64\\' } |
            Select-Object -First 1 -ExpandProperty FullName
        if (-not $signtool) {
            throw "Windows SDK x64 signtool.exe not found"
        }

        if ($SignPfxPath) {
            Write-Host "[4/5] Signing PulseSprite.exe with PFX certificate..."
            $signArgs = @("sign", "/f", $SignPfxPath, "/fd", "SHA256", "/d", "PulseSprite")
            if ($SignPfxPassword) { $signArgs += @("/p", $SignPfxPassword) }
            if ($TimestampUrl) { $signArgs += @("/tr", $TimestampUrl, "/td", "SHA256") }
            $signArgs += $exePath
            & $signtool @signArgs
            if ($LASTEXITCODE -ne 0) { throw "signtool PFX sign failed" }
            & $signtool verify /pa /v $exePath
            if ($LASTEXITCODE -ne 0) { throw "signtool verify failed" }
            $sigMode = "pfx_production"
        } elseif ($SignCertThumbprint) {
            Write-Host "[4/5] Signing PulseSprite.exe with store certificate $SignCertThumbprint..."
            $signArgs = @("sign", "/sha1", $SignCertThumbprint, "/fd", "SHA256", "/d", "PulseSprite")
            if ($TimestampUrl) { $signArgs += @("/tr", $TimestampUrl, "/td", "SHA256") }
            $signArgs += $exePath
            & $signtool @signArgs
            if ($LASTEXITCODE -ne 0) { throw "signtool store sign failed" }
            & $signtool verify /pa /v $exePath
            if ($LASTEXITCODE -ne 0) { throw "signtool verify failed" }
            $sigMode = "store_production"
        } elseif ($SelfSignedTest) {
            Write-Warning "Using temporary local self-signed test cert (-SelfSignedTest). NOT trusted by Smart App Control for public release."
            $cert = New-SelfSignedCertificate -Type CodeSigningCert -Subject "CN=PulseSprite Local Test" -CertStoreLocation "Cert:\CurrentUser\My"
            $tempCertThumbprint = $cert.Thumbprint
            & $signtool sign /sha1 $tempCertThumbprint /fd SHA256 /d "PulseSprite Dev Test" $exePath
            if ($LASTEXITCODE -ne 0) { throw "signtool self-signed test failed" }
            $sigMode = "self_signed_test"
        }
    } else {
        Write-Host "[4/5] No signing parameters provided; packaging unsigned binary (use -SignPfxPath or -SignCertThumbprint for release)."
    }

    Write-Host "[5/5] Staging decoupled Windows release packages in dist/windows/..."
    $distDir = Join-Path $RepoRoot "dist\windows"
    New-Item -ItemType Directory -Force -Path $distDir | Out-Null

    if (Test-Path $stageRoot) { Remove-Item $stageRoot -Recurse -Force }
    $clientStage = Join-Path $stageRoot "client"
    $studioStage = Join-Path $stageRoot "studio"
    New-Item -ItemType Directory -Force -Path (Join-Path $clientStage "packs") | Out-Null
    New-Item -ItemType Directory -Force -Path $studioStage | Out-Null

    # 1. Portable Client Package (strictly excludes Studio)
    Copy-Item $exePath (Join-Path $clientStage "PulseSprite.exe")
    $helperExePath = Join-Path $RepoRoot "tools\sensor-helper\bin\Release\net10.0-windows\win-x64\publish\PulseSpriteSensorHelper.exe"
    if (Test-Path $helperExePath) {
        Copy-Item $helperExePath (Join-Path $clientStage "PulseSpriteSensorHelper.exe")
    }
    Copy-Item (Join-Path $RepoRoot "assets\packs\sprite_aqua_star") (Join-Path $clientStage "packs\sprite_aqua_star") -Recurse

    $readmeClientRaw = @"
PulseSprite v$Version - Windows Portable Client
===========================================

1. Double-click PulseSprite.exe to run in the Windows system tray (portable, no installer required).
2. Right-click the tray icon to:
   - Open Settings (Simple Mode by default: live preview, 1-click presets, quick controls, .zip skin import; switch to Advanced Mode for custom rules & simulator)
   - Switch preset / toggle autostart (HKCU Run) / pause or resume / rescan packs / exit
3. Fan & CPU Temperature Monitoring:
   - Automatically detects running LibreHardwareMonitor (HTTP Web Server port 8085 / WMI) or HWiNFO64 (Shared Memory).
   - Optionally enable the built-in PulseSpriteSensorHelper.exe (co-located in this folder, uses LibreHardwareMonitorLib + PawnIO, elevated only when chosen by the user).
4. Custom Skin Packs (.zip):
   - Import directly in Settings -> "Import Skin Pack (.zip)" or drop packs into:
     %LOCALAPPDATA%\PulseSprite\packs
5. PulseSprite Studio is distributed separately in PulseSprite-Studio-v$Version-web.zip.

Third-Party Notices:
- Built-in optional PulseSpriteSensorHelper uses LibreHardwareMonitorLib (MPL-2.0) and PawnIO (GPLv2 driver binary by namazso, signed).
"@
    Set-Content -Path (Join-Path $clientStage "README_WINDOWS.txt") -Value $readmeClientRaw -Encoding UTF8

    $clientZip = Join-Path $distDir "PulseSprite-v$Version-win64-portable.zip"
    if (Test-Path $clientZip) { Remove-Item $clientZip -Force }
    [System.IO.Compression.ZipFile]::CreateFromDirectory($clientStage, $clientZip)

    # 2. Decoupled Web Studio Offline Package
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

    # 3. SHA256SUMS.txt
    $hExe = (Get-FileHash $exePath -Algorithm SHA256).Hash
    $hClient = (Get-FileHash $clientZip -Algorithm SHA256).Hash
    $hStudio = (Get-FileHash $studioZip -Algorithm SHA256).Hash

    $sums = @(
        "$hClient  PulseSprite-v$Version-win64-portable.zip",
        "$hStudio  PulseSprite-Studio-v$Version-web.zip",
        "$hExe  target/release/PulseSprite.exe"
    )
    Set-Content -Path (Join-Path $distDir "SHA256SUMS.txt") -Value ($sums -join "`r`n") -Encoding UTF8

    $summary = [ordered]@{
        version = $Version
        signing_mode = $sigMode
        exe_bytes = (Get-Item $exePath).Length
        client_zip = $clientZip
        client_zip_bytes = (Get-Item $clientZip).Length
        client_zip_sha256 = $hClient
        studio_zip = $studioZip
        studio_zip_bytes = (Get-Item $studioZip).Length
        studio_zip_sha256 = $hStudio
        exe_sha256 = $hExe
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
