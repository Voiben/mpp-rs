#requires -Version 5.1
<#
  install-qa.ps1 — chuẩn bị máy QA cho bộ cài mpp-rs.

  Việc làm:
    1. Kiểm tra bin\mpp-rs.exe
    2. In phiên bản Windows / PowerShell / Python / Java
    3. Cài pymppwriter + olefile từ vendor\*.whl (offline), fallback Internet
    4. Nhận template .mpp (tùy chọn) để bật tính năng ghi .mpp
    5. In trạng thái bridge đọc/ghi .mpp

  Chạy:
    powershell -ExecutionPolicy Bypass -File scripts\install-qa.ps1
    powershell -ExecutionPolicy Bypass -File scripts\install-qa.ps1 -TemplatePath "D:\qa\blank.mpp"
    powershell -ExecutionPolicy Bypass -File scripts\install-qa.ps1 -SkipPip
#>
[CmdletBinding()]
param(
    [string]$TemplatePath = "",
    [string]$PythonExe = "python",
    [switch]$SkipPip,
    [switch]$RunSmoke
)

$ErrorActionPreference = "Continue"
try { [Console]::OutputEncoding = [System.Text.Encoding]::UTF8 } catch { }
$env:PYTHONIOENCODING = "utf-8"

$root = Split-Path -Parent $PSScriptRoot
$exe = Join-Path $root "bin\mpp-rs.exe"
if (-not (Test-Path $exe)) { $exe = Join-Path $root "target\release\mpp-rs.exe" }

function Write-Step($msg) { Write-Host "==> $msg" -ForegroundColor Cyan }
function Write-Ok($msg) { Write-Host "    OK  $msg" -ForegroundColor Green }
function Write-Warn($msg) { Write-Host "    !   $msg" -ForegroundColor Yellow }

Write-Host ""
Write-Host "mpp-rs — cài đặt cho QA" -ForegroundColor White
Write-Host "Thư mục: $root"
Write-Host ""

# --- 1. Binary -------------------------------------------------------------
Write-Step "Kiểm tra binary"
if (-not (Test-Path $exe)) {
    Write-Host "KHÔNG TÌM THẤY mpp-rs.exe (bin\ hoặc target\release\)." -ForegroundColor Red
    exit 1
}
Write-Ok $exe

# --- 2. Môi trường ---------------------------------------------------------
Write-Step "Môi trường"
Write-Host ("    Windows : " + [Environment]::OSVersion.VersionString)
Write-Host ("    PowerShell: " + $PSVersionTable.PSVersion.ToString())

$pythonOk = $false
try {
    $pyVer = & $PythonExe --version 2>&1 | Out-String
    if ($LASTEXITCODE -eq 0) {
        $pythonOk = $true
        Write-Host ("    Python  : " + $pyVer.Trim())
    }
} catch { }
if (-not $pythonOk) {
    Write-Warn "Không tìm thấy Python ($PythonExe). Ghi .mpp sẽ không dùng được."
}

$javaExe = $null
if (Get-Command java.exe -ErrorAction SilentlyContinue) {
    $javaExe = (Get-Command java.exe).Source
} else {
    $bases = @(
        "C:\Program Files\Eclipse Adoptium",
        "C:\Program Files\Microsoft",
        "C:\Program Files\Java",
        "C:\Program Files\Amazon Corretto",
        "C:\Program Files\Zulu"
    )
    foreach ($base in $bases) {
        if (-not (Test-Path $base)) { continue }
        foreach ($dir in (Get-ChildItem $base -Directory -ErrorAction SilentlyContinue)) {
            $candidate = Join-Path $dir.FullName "bin\java.exe"
            if (Test-Path $candidate) { $javaExe = $candidate; break }
        }
        if ($javaExe) { break }
    }
}
if ($javaExe) {
    $jv = & $javaExe -version 2>&1 | Out-String
    Write-Host ("    Java    : " + ($jv.Trim() -split "`r?`n")[0])
} else {
    Write-Warn "Không tìm thấy Java 17+. Đọc .mpp sẽ không dùng được."
}

# --- 3. pymppwriter --------------------------------------------------------
if (-not $SkipPip -and $pythonOk) {
    Write-Step "Cài pymppwriter (offline từ vendor\)"
    $vendor = Join-Path $root "vendor"
    $installed = $false

    if (Test-Path $vendor) {
        $global:LASTEXITCODE = 0
        & $PythonExe -m pip install --quiet --disable-pip-version-check `
            --no-index --find-links $vendor --upgrade pymppwriter olefile 2>&1 | Out-Null
        if ($LASTEXITCODE -eq 0) { $installed = $true }
    }

    if (-not $installed) {
        Write-Warn "Cài offline thất bại, thử Internet..."
        $global:LASTEXITCODE = 0
        & $PythonExe -m pip install --quiet --disable-pip-version-check --upgrade pymppwriter 2>&1 | Out-Null
        if ($LASTEXITCODE -eq 0) { $installed = $true }
    }

    if ($installed) {
        & $PythonExe -c "import pymppwriter; print('    OK  pymppwriter', getattr(pymppwriter,'__version__','?'))"
    } else {
        Write-Warn "Không cài được pymppwriter. Ghi .mpp sẽ không dùng được."
    }
} elseif ($SkipPip) {
    Write-Step "Bỏ qua pip (-SkipPip)"
}

# --- 4. Template -----------------------------------------------------------
Write-Step "Template .mpp"
$tplDir = Join-Path $root "templates"
New-Item -ItemType Directory -Force -Path $tplDir | Out-Null
$template = Join-Path $tplDir "template.mpp"

if ($TemplatePath) {
    if (-not (Test-Path $TemplatePath)) {
        Write-Warn "Không thấy -TemplatePath $TemplatePath"
    } else {
        Copy-Item $TemplatePath $template -Force
        Write-Ok "Đã copy template từ $TemplatePath"
        Write-Warn "Template là dữ liệu dự án. Chỉ dùng file .mpp trống do MS Project bản quyền tạo."
    }
} elseif (Test-Path $template) {
    Write-Ok "Đã có $template"
} else {
    Write-Warn "Chưa có template. Ghi .mpp sẽ bị bỏ qua (SKIP), JSON/XML vẫn chạy đầy đủ."
    Write-Warn "Tạo project trống bằng MS Project, Save As .mpp, rồi chạy lại với -TemplatePath."
}

# --- 5. Bridge -------------------------------------------------------------
Write-Step "Trạng thái bridge"
& $exe bridge

# --- 6. Smoke test ---------------------------------------------------------
if ($RunSmoke) {
    Write-Step "Chạy QA smoke test"
    & (Join-Path $PSScriptRoot "qa-smoke.ps1") -Root $root
}

Write-Host ""
Write-Host "Xong. Bước tiếp theo:" -ForegroundColor Green
Write-Host "  powershell -ExecutionPolicy Bypass -File scripts\qa-smoke.ps1"
Write-Host "  hoặc nháy đúp scripts\qa-smoke.cmd"
Write-Host ""
exit 0
