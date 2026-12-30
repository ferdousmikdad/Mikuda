# Builds Mikuda and its installer: target\installer\Mikuda-Setup.exe.
# Needs NSIS 3 (https://nsis.sourceforge.io).
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
$nsis = @("$env:LOCALAPPDATA\Programs\NSIS", "${env:ProgramFiles(x86)}\NSIS", "$env:ProgramFiles\NSIS") |
    ForEach-Object { Join-Path $_ 'makensis.exe' } | Where-Object { Test-Path $_ } | Select-Object -First 1
if (-not $nsis) { throw 'NSIS is not installed. Get it from https://nsis.sourceforge.io' }

Push-Location $root
try {
    # The names of Mikuda's own Google project, when there is one. Never committed.
    if (Test-Path installer\google.json) {
        $google = (Get-Content installer\google.json -Raw | ConvertFrom-Json).installed
        $env:MIKUDA_GOOGLE_CLIENT = $google.client_id
        $env:MIKUDA_GOOGLE_SECRET = $google.client_secret
    }
    # Mikuda's name at Slack, when it is registered there: one line, no secret.
    if (Test-Path installer\slack.txt) {
        $env:MIKUDA_SLACK_CLIENT = (Get-Content installer\slack.txt -Raw).Trim()
    }
    cargo build --release
    if ($LASTEXITCODE) { throw 'The build failed.' }
    foreach ($file in 'mikuda.exe', 'WebView2Loader.dll') {
        if (-not (Test-Path "target\release\$file")) { throw "target\release\$file is missing." }
    }
    $version = (Select-String -Path Cargo.toml -Pattern '^version = "(.+)"' | Select-Object -First 1).Matches[0].Groups[1].Value
    $helper = (Select-String -Path src\web\*.rs -Pattern 'const HELPER: &str = "(.+)"' | Select-Object -First 1).Matches[0].Groups[1].Value
    New-Item -ItemType Directory -Force target\installer | Out-Null
    $out = Join-Path $root 'target\installer\Mikuda-Setup.exe'
    & $nsis /V2 /WX "/DVERSION=$version" "/DHELPER=$helper" "/DOUT=$out" installer\mikuda.nsi
    if ($LASTEXITCODE) { throw 'The installer could not be made.' }
    $hash = (Get-FileHash $out -Algorithm SHA256).Hash.ToLower()
    "$hash  Mikuda-Setup.exe" | Out-File -Encoding ascii "$out.sha256"

    # The same program as a zip, for people who want no installer: unpack, then open Start Mikuda.bat.
    $zip = Join-Path $root 'target\installer\Mikuda-Portable.zip'
    $stage = Join-Path $root 'target\installer\portable'
    Remove-Item -Recurse -Force $stage, $zip -ErrorAction SilentlyContinue
    New-Item -ItemType Directory -Force "$stage\Mikuda" | Out-Null
    foreach ($file in 'mikuda.exe', 'WebView2Loader.dll') { Copy-Item "target\release\$file" "$stage\Mikuda" }
    Copy-Item LICENSE, THIRD-PARTY-NOTICES.md "$stage\Mikuda"
    Copy-Item installer\portable\* "$stage\Mikuda"
    Compress-Archive -Path "$stage\Mikuda" -DestinationPath $zip
    Remove-Item -Recurse -Force $stage
    $zipHash = (Get-FileHash $zip -Algorithm SHA256).Hash.ToLower()
    "$zipHash  Mikuda-Portable.zip" | Out-File -Encoding ascii "$zip.sha256"

    "$out`n$((Get-Item $out).Length) bytes`n$hash`n$zip`n$((Get-Item $zip).Length) bytes`n$zipHash"
} finally { Pop-Location }
