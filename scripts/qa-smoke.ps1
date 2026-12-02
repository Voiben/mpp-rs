#requires -Version 5.1
<#
  qa-smoke.ps1 — kiểm tra tự động bộ cài mpp-rs.

  Chạy:
    powershell -NoProfile -ExecutionPolicy Bypass -File scripts\qa-smoke.ps1

  Tùy chọn:
    -Root   <thư mục>  Thư mục gốc bộ cài (mặc định: thư mục cha của scripts\)
    -OutDir <thư mục>  Nơi ghi file kiểm thử (mặc định: <Root>\qa-out)

  Mã thoát: 0 = không có FAIL, 1 = có ít nhất một FAIL.
#>
[CmdletBinding()]
param(
    [string]$Root = "",
    [string]$OutDir = ""
)

$ErrorActionPreference = "Continue"
try { [Console]::OutputEncoding = [System.Text.Encoding]::UTF8 } catch { }
$env:PYTHONIOENCODING = "utf-8"

if (-not $Root) { $Root = Split-Path -Parent $PSScriptRoot }
if (-not $OutDir) { $OutDir = Join-Path $Root "qa-out" }

$exe = Join-Path $Root "bin\mpp-rs.exe"
if (-not (Test-Path $exe)) { $exe = Join-Path $Root "target\release\mpp-rs.exe" }
if (-not (Test-Path $exe)) {
    Write-Host "KHONG TIM THAY mpp-rs.exe trong bin\ hoac target\release\." -ForegroundColor Red
    exit 1
}

$samples = Join-Path $Root "samples"
if (-not (Test-Path $samples)) { $samples = Join-Path $Root "out" }

$script:results = New-Object System.Collections.ArrayList

function Add-Result {
    param([string]$Id, [string]$Name, [string]$Status, [string]$Detail = "")
    [void]$script:results.Add([pscustomobject]@{
        Id = $Id; Name = $Name; Status = $Status; Detail = $Detail
    })
    $color = switch ($Status) { "PASS" { "Green" } "FAIL" { "Red" } default { "Yellow" } }
    Write-Host ("[{0}] {1}  {2}" -f $Status, $Id, $Name) -ForegroundColor $color
    if ($Detail -and $Status -ne "PASS") {
        Write-Host ("        " + $Detail) -ForegroundColor $color
    }
}

function Check {
    param([string]$Id, [string]$Name, [bool]$Condition, [string]$Detail = "")
    if ($Condition) { Add-Result $Id $Name "PASS" } else { Add-Result $Id $Name "FAIL" $Detail }
}

function Skip {
    param([string]$Id, [string]$Name, [string]$Reason)
    Add-Result $Id $Name "SKIP" $Reason
}

function Invoke-Tool {
    param([string[]]$ToolArgs)
    $global:LASTEXITCODE = 0
    $text = & $exe @ToolArgs 2>&1 | Out-String
    [pscustomobject]@{ Text = $text; Code = $LASTEXITCODE }
}

function Test-Java {
    if (Get-Command java.exe -ErrorAction SilentlyContinue) { return $true }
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
            if (Test-Path (Join-Path $dir.FullName "bin\java.exe")) { return $true }
        }
    }
    return $false
}

function Test-Pymppwriter {
    $python = "python"
    if ($env:MPP_PYTHON) { $python = $env:MPP_PYTHON }
    try {
        & $python -c "import pymppwriter" 2>$null | Out-Null
        return ($LASTEXITCODE -eq 0)
    } catch {
        return $false
    }
}

Write-Host ""
Write-Host "== mpp-rs QA smoke test ==" -ForegroundColor Cyan
Write-Host ("Root : " + $Root)
Write-Host ("Exe  : " + $exe)
Write-Host ("Out  : " + $OutDir)
Write-Host ""

if (Test-Path $OutDir) { Remove-Item $OutDir -Recurse -Force -ErrorAction SilentlyContinue }
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null

# --- QA-01: help -----------------------------------------------------------
$r = Invoke-Tool @("help")
Check "QA-01" "help in tro giup, exit 0" ($r.Code -eq 0 -and $r.Text -match "CACH DUNG|CÁCH DÙNG") `
    ("exit=$($r.Code)")

# --- QA-02: demo -----------------------------------------------------------
$r = Invoke-Tool @("demo", "-o", $OutDir)
$demoJson = Join-Path $OutDir "demo.tiendo.json"
$demoXml = Join-Path $OutDir "demo.xml"
Check "QA-02" "demo tao demo.tiendo.json + demo.xml" `
    ($r.Code -eq 0 -and (Test-Path $demoJson) -and (Test-Path $demoXml)) `
    ("exit=$($r.Code); json=$(Test-Path $demoJson); xml=$(Test-Path $demoXml)")

# --- QA-03: info -----------------------------------------------------------
$r = Invoke-Tool @("info", $demoJson)
Check "QA-03" "info: 21 cong viec / 17 lien ket" `
    ($r.Code -eq 0 -and $r.Text -match "21 \(5 d" -and $r.Text -match "Li.n k.t\s*:\s*17") `
    ("exit=$($r.Code)")

# --- QA-04: validate -------------------------------------------------------
$r = Invoke-Tool @("validate", $demoJson)
Check "QA-04" "validate du an mau: 0 loi" `
    ($r.Code -eq 0 -and $r.Text -match "0 l.i") `
    ("exit=$($r.Code)")

# --- QA-05: schedule table -------------------------------------------------
$r = Invoke-Tool @("schedule", $demoJson)
Check "QA-05" "schedule: 44 ngay, duong gang 12 cong viec" `
    ($r.Code -eq 0 -and $r.Text -match "44 ng" -and $r.Text -match "12 c") `
    ("exit=$($r.Code)")

# --- QA-06: schedule --json ------------------------------------------------
$r = Invoke-Tool @("schedule", $demoJson, "--json")
$jsonOk = $false
$jsonDetail = "exit=$($r.Code)"
try {
    $j = $r.Text | ConvertFrom-Json
    $jsonOk = ($r.Code -eq 0 -and $j.tasks.Count -eq 21 -and
        $j.project_duration -eq 44 -and $j.project_finish -eq "2027-01-21" -and
        $j.critical_path.Count -eq 12 -and $j.has_cycle -eq $false)
    $jsonDetail = ("tasks={0}; duration={1}; finish={2}; critical={3}" -f `
        $j.tasks.Count, $j.project_duration, $j.project_finish, $j.critical_path.Count)
} catch {
    $jsonDetail = "JSON khong doc duoc: " + $_.Exception.Message
}
Check "QA-06" "schedule --json hop le" $jsonOk $jsonDetail

# --- QA-07: export XML -----------------------------------------------------
$xmlOut = Join-Path $OutDir "qa-export.xml"
$r = Invoke-Tool @("export", $demoJson, "--format", "xml", "-o", $xmlOut)
$xmlText = ""
if (Test-Path $xmlOut) { $xmlText = Get-Content $xmlOut -Raw -Encoding UTF8 }
$taskTags = ([regex]::Matches($xmlText, "<Task>")).Count
$hasFinish = $xmlText -match "<FinishDate>2027-01-21T"
Check "QA-07" "export MSPDI XML: 22 <Task> (goc + 21 viec), FinishDate dung" `
    ($r.Code -eq 0 -and $taskTags -eq 22 -and $hasFinish) `
    ("exit=$($r.Code); taskTags=$taskTags; finishDate=$hasFinish")

# --- QA-08: minimal + milestone cuoi --------------------------------------
$minimal = Join-Path $samples "minimal.json"
$r = Invoke-Tool @("schedule", $minimal)
Check "QA-08" "minimal: ket thuc 2026-12-09, 7 ngay (milestone cuoi)" `
    ($r.Code -eq 0 -and $r.Text -match "2026-12-09" -and $r.Text -match "7 ng") `
    ("exit=$($r.Code)")

# --- QA-09..11: du lieu xau ------------------------------------------------
$r = Invoke-Tool @("validate", (Join-Path $samples "bad-cycle.json"))
Check "QA-09" "vong lap bi tu choi (exit 2, link-cycle)" `
    ($r.Code -eq 2 -and $r.Text -match "link-cycle") `
    ("exit=$($r.Code)")

$r = Invoke-Tool @("validate", (Join-Path $samples "bad-missing-link.json"))
Check "QA-10" "lien ket thieu bi tu choi (exit 2, link-missing)" `
    ($r.Code -eq 2 -and $r.Text -match "link-missing") `
    ("exit=$($r.Code)")

$r = Invoke-Tool @("validate", (Join-Path $samples "bad-dup-id.json"))
Check "QA-11" "trung ID bi tu choi (exit 2, task-id-dup)" `
    ($r.Code -eq 2 -and $r.Text -match "task-id-dup") `
    ("exit=$($r.Code)")

# --- QA-12: dinh dang khong ho tro ---------------------------------------
$txt = Join-Path $OutDir "not-a-project.txt"
Set-Content -Path $txt -Value "not a project" -Encoding ASCII
$r = Invoke-Tool @("info", $txt)
Check "QA-12" "dinh dang .txt bi tu choi (exit 1)" `
    ($r.Code -eq 1 -and $r.Text -match "kh.ng h. tr.") `
    ("exit=$($r.Code)")

# --- QA-13: import MSPDI XML ----------------------------------------------
$fromXml = Join-Path $OutDir "qa-from-xml.json"
$r = Invoke-Tool @("import", $demoXml, "-o", $fromXml)
$fromXmlOk = $false
$fromXmlDetail = "exit=$($r.Code)"
if (Test-Path $fromXml) {
    try {
        $jx = Get-Content $fromXml -Raw -Encoding UTF8 | ConvertFrom-Json
        $lx = ($jx.tasks | ForEach-Object { $_.links.Count } | Measure-Object -Sum).Sum
        $fromXmlOk = ($r.Code -eq 0 -and $jx.tasks.Count -eq 21 -and $lx -eq 17)
        $fromXmlDetail = "tasks=$($jx.tasks.Count); links=$lx"
    } catch { $fromXmlDetail = "JSON loi: " + $_.Exception.Message }
}
Check "QA-13" "import XML -> JSON: 21 viec / 17 lien ket" $fromXmlOk $fromXmlDetail

# --- QA-14: export JSON ----------------------------------------------------
$jsonOut = Join-Path $OutDir "qa-export.json"
$r = Invoke-Tool @("export", $demoJson, "--format", "json", "-o", $jsonOut)
$jsonOutOk = $false
if (Test-Path $jsonOut) {
    try {
        $jj = Get-Content $jsonOut -Raw -Encoding UTF8 | ConvertFrom-Json
        $jsonOutOk = ($r.Code -eq 0 -and $jj.tasks.Count -eq 21 -and $jj.schemaVersion -eq 2)
    } catch { }
}
Check "QA-14" "export JSON: schema v2, 21 viec" $jsonOutOk ("exit=$($r.Code)")

# --- QA-15: bridge status --------------------------------------------------
$r = Invoke-Tool @("bridge")
$bridgeText = $r.Text
Check "QA-15" "bridge in trang thai hai chieu" `
    ($r.Code -eq 0 -and $bridgeText -match "MPXJ" -and $bridgeText -match "pymppwriter") `
    ("exit=$($r.Code)")

# --- QA-16: ghi .mpp -------------------------------------------------------
$template = $env:MPP_TEMPLATE
if (-not $template) { $template = Join-Path $Root "templates\template.mpp" }
$writerReady = (Test-Path $template) -and (Test-Pymppwriter)

if ($writerReady) {
    $mppOut = Join-Path $OutDir "qa-export.mpp"
    $r = Invoke-Tool @("export", $demoJson, "--format", "mpp", "-o", $mppOut)
    $magic = ""
    $size = 0
    if (Test-Path $mppOut) {
        $bytes = [System.IO.File]::ReadAllBytes($mppOut)
        $size = $bytes.Length
        if ($bytes.Length -ge 8) {
            $magic = (($bytes[0..7] | ForEach-Object { $_.ToString("X2") }) -join " ")
        }
    }
    Check "QA-16" "export .mpp: magic OLE2, > 100 KB" `
        ($r.Code -eq 0 -and $magic -eq "D0 CF 11 E0 A1 B1 1A E1" -and $size -gt 100000) `
        ("exit=$($r.Code); magic=$magic; size=$size")
} else {
    Skip "QA-16" "export .mpp" "Thieu templates\template.mpp hoac pymppwriter"
}

# --- QA-17: doc lai .mpp ---------------------------------------------------
$mppOut = Join-Path $OutDir "qa-export.mpp"
$readerReady = (Test-Path $mppOut) -and (Test-Java) -and
    (Test-Path (Join-Path $Root "java-bridge\target\mpp-bridge.jar"))

if ($readerReady) {
    $backJson = Join-Path $OutDir "qa-roundtrip.json"
    $r = Invoke-Tool @("import", $mppOut, "-o", $backJson)
    $rtOk = $false
    $rtDetail = "exit=$($r.Code)"
    if (Test-Path $backJson) {
        try {
            $jb = Get-Content $backJson -Raw -Encoding UTF8 | ConvertFrom-Json
            $lb = ($jb.tasks | ForEach-Object { $_.links.Count } | Measure-Object -Sum).Sum
            $rtOk = ($r.Code -eq 0 -and $jb.tasks.Count -eq 21 -and $lb -eq 17)
            $rtDetail = "tasks=$($jb.tasks.Count); links=$lb"
        } catch { $rtDetail = "JSON loi: " + $_.Exception.Message }
    }
    Check "QA-17" "doc lai .mpp: 21 viec / 17 lien ket" $rtOk $rtDetail
} else {
    Skip "QA-17" "doc lai .mpp" "Chua co .mpp hoac thieu Java/JDK 17+"
}

# --- QA-18: ten file tieng Viet -------------------------------------------
if ($writerReady) {
    $vnName = "Tiến độ MEP thử nghiệm"
    $vnJson = Join-Path $OutDir ($vnName + ".json")
    $vnMpp = Join-Path $OutDir ($vnName + ".mpp")
    Copy-Item $demoJson $vnJson -Force
    $r = Invoke-Tool @("export", $vnJson, "--format", "mpp", "-o", $vnMpp)
    Check "QA-18" "ghi .mpp voi ten file tieng Viet" `
        ($r.Code -eq 0 -and (Test-Path $vnMpp)) `
        ("exit=$($r.Code); exists=$(Test-Path $vnMpp)")
} else {
    Skip "QA-18" "ten file tieng Viet" "Thieu template hoac pymppwriter"
}

# --- Tong ket --------------------------------------------------------------
$pass = @($script:results | Where-Object { $_.Status -eq "PASS" }).Count
$fail = @($script:results | Where-Object { $_.Status -eq "FAIL" }).Count
$skip = @($script:results | Where-Object { $_.Status -eq "SKIP" }).Count

Write-Host ""
Write-Host ("TONG KET: {0} PASS, {1} FAIL, {2} SKIP" -f $pass, $fail, $skip) -ForegroundColor Cyan
if ($fail -gt 0) {
    Write-Host "Ket qua: KHONG DAT" -ForegroundColor Red
    exit 1
}
Write-Host "Ket qua: DAT" -ForegroundColor Green
exit 0
