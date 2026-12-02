#requires -Version 5.1
<#
  make-dist.ps1 — đóng gói bộ cài QA cho mpp-rs.

  Chạy:
    powershell -ExecutionPolicy Bypass -File scripts\make-dist.ps1

  Tùy chọn:
    -Version 0.1.0            Phiên bản đóng gói
    -OutDir  dist             Thư mục xuất
    -TemplatePath <file.mpp>  Kèm template trống (mặc định KHÔNG kèm)
    -SkipBuild                Dùng binary release đã build
    -NoZip                    Chỉ tạo thư mục, không nén ZIP

  Ghi chú bảo mật:
    - Không đóng gói templates\template.mpp, out\*.mpp, dữ liệu dự án thật.
    - Chỉ khi truyền -TemplatePath, template đó mới được copy vào bộ cài.
#>
[CmdletBinding()]
param(
    [string]$Version = "0.1.0",
    [string]$OutDir = "",
    [string]$TemplatePath = "",
    [switch]$SkipBuild,
    [switch]$NoZip
)

$ErrorActionPreference = "Stop"
try { [Console]::OutputEncoding = [System.Text.Encoding]::UTF8 } catch { }

$root = Split-Path -Parent $PSScriptRoot
if (-not $OutDir) { $OutDir = Join-Path $root "dist" }
$name = "mpp-rs-$Version-win64"
$staging = Join-Path $OutDir $name

function Write-Step($msg) { Write-Host "==> $msg" -ForegroundColor Cyan }

# --- Cargo -----------------------------------------------------------------
$cargo = $null
$cmd = Get-Command cargo.exe -ErrorAction SilentlyContinue
if ($cmd) { $cargo = $cmd.Source }
if (-not $cargo) {
    $candidate = Join-Path $env:USERPROFILE ".cargo\bin\cargo.exe"
    if (Test-Path $candidate) { $cargo = $candidate }
}

# --- Build -----------------------------------------------------------------
if (-not $SkipBuild) {
    if (-not $cargo) { throw "Không tìm thấy cargo. Cài Rust hoặc dùng -SkipBuild." }
    Write-Step "cargo build --release"
    Push-Location $root
    & $cargo build --release
    $code = $LASTEXITCODE
    Pop-Location
    if ($code -ne 0) { throw "cargo build --release thất bại (exit $code)" }
}

$exeSrc = Join-Path $root "target\release\mpp-rs.exe"
if (-not (Test-Path $exeSrc)) { throw "Không thấy $exeSrc" }

# --- Chuẩn bị thư mục ------------------------------------------------------
if (Test-Path $staging) { Remove-Item $staging -Recurse -Force }
New-Item -ItemType Directory -Force -Path $staging | Out-Null

function Copy-Dir($relative) {
    $src = Join-Path $root $relative
    if (-not (Test-Path $src)) { throw "Thiếu $relative" }
    $dst = Join-Path $staging $relative
    New-Item -ItemType Directory -Force -Path (Split-Path -Parent $dst) | Out-Null
    Copy-Item $src $dst -Recurse -Force
}

function Copy-File($relative) {
    $src = Join-Path $root $relative
    if (-not (Test-Path $src)) { throw "Thiếu $relative" }
    $dst = Join-Path $staging $relative
    New-Item -ItemType Directory -Force -Path (Split-Path -Parent $dst) | Out-Null
    Copy-Item $src $dst -Force
}

Write-Step "Sao chép binary và mã nguồn"
New-Item -ItemType Directory -Force -Path (Join-Path $staging "bin") | Out-Null
Copy-Item $exeSrc (Join-Path $staging "bin\mpp-rs.exe") -Force

Copy-Dir "crates"
foreach ($f in @("Cargo.toml", "Cargo.lock", "README.md", "THIRD-PARTY.md")) {
    Copy-File $f
}
Copy-File ".gitignore"

Write-Step "Sao chép bridge đọc .mpp (MPXJ)"
Copy-File "java-bridge\pom.xml"
Copy-Dir "java-bridge\src"
Copy-Dir "java-bridge\lib"
New-Item -ItemType Directory -Force -Path (Join-Path $staging "java-bridge\target") | Out-Null
Copy-File "java-bridge\target\mpp-bridge.jar"

Write-Step "Sao chép bridge ghi .mpp (pymppwriter)"
Copy-File "python-bridge\write_mpp.py"

Write-Step "Sao chép scripts"
foreach ($f in @("setup-bridge.ps1", "install-qa.ps1", "qa-smoke.ps1", "qa-smoke.cmd")) {
    Copy-File ("scripts\" + $f)
}

Write-Step "Sao chép tài liệu"
Copy-Dir "docs"
Copy-File "templates\README.md"

Write-Step "Sao chép wheel Python offline"
Copy-Dir "vendor"

Write-Step "Sao chép dữ liệu mẫu"
New-Item -ItemType Directory -Force -Path (Join-Path $staging "samples") | Out-Null
Get-ChildItem (Join-Path $root "samples") -Filter *.json -File | ForEach-Object {
    Copy-Item $_.FullName (Join-Path $staging "samples") -Force
}
foreach ($f in @("demo.tiendo.json", "demo.xml")) {
    $src = Join-Path $root ("out\" + $f)
    if (Test-Path $src) { Copy-Item $src (Join-Path $staging "samples") -Force }
}

# --- Template (tùy chọn) ---------------------------------------------------
$templateIncluded = $false
if ($TemplatePath) {
    if (-not (Test-Path $TemplatePath)) { throw "Không thấy -TemplatePath $TemplatePath" }
    Write-Step "Kèm template: $TemplatePath"
    New-Item -ItemType Directory -Force -Path (Join-Path $staging "templates") | Out-Null
    Copy-Item $TemplatePath (Join-Path $staging "templates\template.mpp") -Force
    $templateIncluded = $true
} else {
    Write-Step "Không kèm template .mpp (bảo vệ dữ liệu dự án)"
}

# --- VERSION ---------------------------------------------------------------
$cargoVersion = "unknown"
if ($cargo) {
    $cargoVersion = (& $cargo --version 2>&1 | Out-String).Trim()
}
$built = (Get-Date).ToString("yyyy-MM-dd HH:mm:ss")
$versionText = @"
mpp-rs $Version
Package : $name
Built   : $built
Rust    : $cargoVersion
Target  : x86_64-pc-windows-gnu
Template: $(if ($templateIncluded) { "included" } else { "not included" })
"@
$versionText | Set-Content -Path (Join-Path $staging "VERSION.txt") -Encoding UTF8

# --- SHA256 ----------------------------------------------------------------
Write-Step "Tính SHA256"
$files = Get-ChildItem $staging -Recurse -File |
    Where-Object { $_.Name -ne "SHA256SUMS.txt" } |
    Sort-Object FullName
$lines = foreach ($f in $files) {
    $hash = (Get-FileHash $f.FullName -Algorithm SHA256).Hash.ToLower()
    $rel = $f.FullName.Substring($staging.Length + 1).Replace("\", "/")
    "$hash  $rel"
}
[System.IO.File]::WriteAllLines(
    (Join-Path $staging "SHA256SUMS.txt"),
    $lines,
    (New-Object System.Text.UTF8Encoding($false))
)

# --- ZIP -------------------------------------------------------------------
$zipPath = Join-Path $OutDir ($name + ".zip")
if (-not $NoZip) {
    Write-Step "Nén ZIP"
    if (Test-Path $zipPath) { Remove-Item $zipPath -Force }
    Compress-Archive -Path $staging -DestinationPath $zipPath -CompressionLevel Optimal
}

# --- Tổng kết --------------------------------------------------------------
$folderSize = (Get-ChildItem $staging -Recurse -File | Measure-Object Length -Sum).Sum
Write-Host ""
Write-Host "Đóng gói xong:" -ForegroundColor Green
Write-Host ("  Thư mục : {0}  ({1:N1} MB)" -f $staging, ($folderSize / 1MB))
if (-not $NoZip) {
    $zipSize = (Get-Item $zipPath).Length
    $zipHash = (Get-FileHash $zipPath -Algorithm SHA256).Hash.ToLower()
    Write-Host ("  ZIP     : {0}  ({1:N1} MB)" -f $zipPath, ($zipSize / 1MB))
    Write-Host ("  SHA256  : {0}" -f $zipHash)
}
Write-Host ""
