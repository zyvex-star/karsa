# Installer Karsa Windows (PowerShell 5.1+)
$ErrorActionPreference = "Stop"
$Repo = if ($env:KARSA_REPO) { $env:KARSA_REPO } else { "zyvex-star/karsa" }
$Version = if ($env:KARSA_VERSION) { $env:KARSA_VERSION } else { "latest" }
$InstallDir = if ($env:KARSA_INSTALL_DIR) { $env:KARSA_INSTALL_DIR } else { Join-Path $env:LOCALAPPDATA "Programs\karsa" }
$base = if ($Version -eq "latest") { "https://github.com/$Repo/releases/latest/download" } else { "https://github.com/$Repo/releases/download/v$($Version.TrimStart('v'))" }
Write-Host ""
foreach ($line in @(
    ' _  __   _   ___  ___   _',
    '| |/ /  /_\ | _ \/ __| /_\',
    "| ' <  / _ \|   /\__ \/ _ \",
    '|_|\_\/_/ \_\_|_\|___/_/ \_\')) {
    Write-Host "  $line" -ForegroundColor Yellow
    Start-Sleep -Milliseconds 80
}
Write-Host "  AI coding agent di terminal`n" -ForegroundColor Cyan
$tmp = Join-Path ([IO.Path]::GetTempPath()) ("karsa-install-" + [Guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Force -Path $tmp | Out-Null
try {
    $zip = Join-Path $tmp "karsa-windows.zip"
    try {
        Invoke-WebRequest -UseBasicParsing -Uri "$base/karsa-x86_64-pc-windows-msvc.zip" -OutFile $zip
        try {
            $sums = (Invoke-WebRequest -UseBasicParsing -Uri "$base/SHA256SUMS").Content
            if ($sums -is [byte[]]) { $sums = [Text.Encoding]::UTF8.GetString($sums) }
            $line = ($sums -split "`n" | Where-Object { $_ -match "karsa-x86_64-pc-windows-msvc.zip\s*$" } | Select-Object -First 1)
            if ($line) {
                $want = ($line.Trim() -split "\s+")[0].ToLower()
                $got = (Get-FileHash -Algorithm SHA256 $zip).Hash.ToLower()
                if ($got -ne $want) { throw "Checksum SHA256 tidak cocok" }
                Write-Host "✓ Checksum SHA256 cocok"
            }
        } catch [System.Net.WebException] {}
        Expand-Archive -Force $zip $tmp
        New-Item -ItemType Directory -Force -Path $InstallDir | Out-Null
        Copy-Item -Force (Join-Path $tmp "karsa.exe") (Join-Path $InstallDir "karsa.exe")
    } catch {
        if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) { throw }
        $env:KARSA_DEFAULT_REPO = $Repo
        cargo install --locked --git "https://github.com/$Repo" karsa --root (Join-Path $tmp "cargo")
        Copy-Item -Force (Join-Path $tmp "cargo\bin\karsa.exe") (Join-Path $InstallDir "karsa.exe")
    }
} finally {
    Remove-Item -Recurse -Force $tmp -ErrorAction SilentlyContinue
}
$userPath = [Environment]::GetEnvironmentVariable("Path", "User")
if (($userPath -split ";") -notcontains $InstallDir) {
    [Environment]::SetEnvironmentVariable("Path", "$userPath;$InstallDir", "User")
    Write-Host "✓ Ditambahkan ke PATH pengguna. Buka terminal baru."
}
Write-Host "✓ Karsa terpasang: $InstallDir\karsa.exe"
