@echo off
setlocal
set "DIST_DIR=%~dp0..\studio\dist"
if not exist "%DIST_DIR%\index.html" (
  echo [PulseSprite Studio] Building studio\dist first...
  call npm --prefix "%~dp0..\studio" run build
  if errorlevel 1 exit /b 1
)
powershell -NoProfile -ExecutionPolicy Bypass -Command "$root = (Resolve-Path '%DIST_DIR%').Path; $mime = @{'.html'='text/html; charset=utf-8';'.js'='application/javascript; charset=utf-8';'.css'='text/css; charset=utf-8';'.json'='application/json; charset=utf-8';'.png'='image/png';'.svg'='image/svg+xml';'.ico'='image/x-icon'}; $listener = $null; $port = 4173; for ($p = 4173; $p -lt 4193; $p++) { $c = New-Object System.Net.HttpListener; $c.Prefixes.Add('http://127.0.0.1:' + $p + '/'); try { $c.Start(); $listener = $c; $port = $p; break } catch { $c.Close() } }; if (-not $listener) { throw 'Cannot bind local port 4173..4192' }; $url = 'http://127.0.0.1:' + $port + '/'; Write-Host ('PulseSprite Studio running at ' + $url + ' (Close this window or press Ctrl+C to stop)'); Start-Process $url; try { while ($listener.IsListening) { $ctx = $listener.GetContext(); $rel = $ctx.Request.Url.AbsolutePath.TrimStart('/'); if ([string]::IsNullOrEmpty($rel)) { $rel = 'index.html' }; $fp = Join-Path $root ($rel -replace '\.\.','' -replace '/','\'); if (-not (Test-Path $fp -PathType Leaf)) { $ctx.Response.StatusCode = 404; $ctx.Response.Close(); continue }; $ext = [System.IO.Path]::GetExtension($fp).ToLowerInvariant(); $ctx.Response.ContentType = if ($mime.ContainsKey($ext)) { $mime[$ext] } else { 'application/octet-stream' }; $b = [System.IO.File]::ReadAllBytes($fp); $ctx.Response.ContentLength64 = $b.Length; $ctx.Response.OutputStream.Write($b, 0, $b.Length); $ctx.Response.Close() } } finally { $listener.Stop(); $listener.Close() }"
