#requires -Version 5.1
<#
  setup-bridge.ps1 — cài đủ hai bridge để đọc và ghi file .mpp

  Việc cần làm:
    1. Tìm JDK 17+ (đã có: Eclipse Adoptium JDK 21)
    2. Tải Apache Maven portable vào tools/
    3. Tải MPXJ + phụ thuộc vào java-bridge/lib  (đọc .mpp)
    4. Biên dịch MppBridge.java -> java-bridge/target/mpp-bridge.jar
    5. pip install pymppwriter                  (ghi .mpp)
    6. Tạo templates/template.mpp từ một file .mpp do
       Microsoft Project bản quyền của bạn tạo ra

  Chạy:
    powershell -ExecutionPolicy Bypass -File scripts\setup-bridge.ps1
    powershell -ExecutionPolicy Bypass -File scripts\setup-bridge.ps1 -TemplatePath "D:\du-an\blank.mpp"
#>
[CmdletBinding()]
param(
    [string]$MavenVersion = "3.9.9",
    [string]$JavaHome = "",
    [string]$TemplatePath = "",
    [string]$PythonExe = ""
)

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
$bridge = Join-Path $root "java-bridge"
$tools = Join-Path $root "tools"
$templates = Join-Path $root "templates"

function Write-Step($msg) { Write-Host "==> $msg" -ForegroundColor Cyan }

# --- 1. Java ---------------------------------------------------------------
if (-not $JavaHome) {
    $candidates = @(
        "C:\Program Files\Eclipse Adoptium",
        "C:\Program Files\Microsoft",
        "C:\Program Files\Java",
        "C:\Program Files\Amazon Corretto",
        "C:\Program Files\Zulu"
    )
    foreach ($base in $candidates) {
        if (-not (Test-Path $base)) { continue }
        $dir = Get-ChildItem $base -Directory -ErrorAction SilentlyContinue |
            Where-Object { Test-Path (Join-Path $_.FullName "bin\javac.exe") } |
            Sort-Object Name -Descending | Select-Object -First 1
        if ($dir) { $JavaHome = $dir.FullName; break }
    }
}
if (-not $JavaHome -or -not (Test-Path (Join-Path $JavaHome "bin\javac.exe"))) {
    throw "Không tìm thấy JDK 17+. Cài JDK hoặc truyền -JavaHome 'C:\path\to\jdk'."
}
$env:JAVA_HOME = $JavaHome
Write-Step "JAVA_HOME = $JavaHome"

# --- 2. Maven --------------------------------------------------------------
$mvnHome = Join-Path $tools "apache-maven-$MavenVersion"
$mvnCmd = Join-Path $mvnHome "bin\mvn.cmd"
if (-not (Test-Path $mvnCmd)) {
    Write-Step "Tải Apache Maven $MavenVersion"
    New-Item -ItemType Directory -Force -Path $tools | Out-Null
    $zip = Join-Path $env:TEMP "apache-maven-$MavenVersion-bin.zip"
    if (-not (Test-Path $zip)) {
        $url = "https://archive.apache.org/dist/maven/maven-3/$MavenVersion/binaries/apache-maven-$MavenVersion-bin.zip"
        Invoke-WebRequest -Uri $url -OutFile $zip -UseBasicParsing
    }
    Expand-Archive -Path $zip -DestinationPath $tools -Force
}
if (-not (Test-Path $mvnCmd)) { throw "Không cài được Maven ($mvnCmd)" }

# --- 3. MPXJ (đọc .mpp) ----------------------------------------------------
Write-Step "Tải MPXJ + phụ thuộc (Maven Central)"
$lib = Join-Path $bridge "lib"
New-Item -ItemType Directory -Force -Path $lib | Out-Null
& $mvnCmd -q -f (Join-Path $bridge "pom.xml") "dependency:copy-dependencies" "-DoutputDirectory=$lib" "-DincludeScope=runtime"
if ($LASTEXITCODE -ne 0) { throw "Maven dependency:copy-dependencies thất bại" }

$jars = @(Get-ChildItem $lib -Filter *.jar)
Write-Step "Đã có $($jars.Count) jar"
if ($jars.Count -lt 3) { throw "Thiếu jar trong $lib" }

# --- 4. Compile MppBridge --------------------------------------------------
Write-Step "Biên dịch MppBridge"
$classes = Join-Path $bridge "target\classes"
$jarOut = Join-Path $bridge "target\mpp-bridge.jar"
New-Item -ItemType Directory -Force -Path $classes | Out-Null
$javac = Join-Path $JavaHome "bin\javac.exe"
$jarTool = Join-Path $JavaHome "bin\jar.exe"

# PowerShell không mở rộng wildcard cho tham số native -> nối classpath thủ công.
$cp = ($jars | ForEach-Object { $_.FullName }) -join ";"
& $javac -encoding UTF-8 -cp $cp -d $classes (Join-Path $bridge "src\main\java\MppBridge.java")
if ($LASTEXITCODE -ne 0) { throw "javac thất bại" }

& $jarTool --create --file $jarOut --main-class MppBridge -C $classes .
if ($LASTEXITCODE -ne 0) { throw "jar thất bại" }
Write-Step "Đọc .mpp: $jarOut"

# --- 5. pymppwriter (ghi .mpp) ---------------------------------------------
Write-Step "Cài pymppwriter (Python, MIT)"
if (-not $PythonExe) { $PythonExe = "python" }
& $PythonExe -m pip install --quiet --disable-pip-version-check --upgrade pymppwriter
if ($LASTEXITCODE -ne 0) { throw "pip install pymppwriter thất bại" }
& $PythonExe -c "import pymppwriter; print('pymppwriter', getattr(pymppwriter,'__version__','?'))"

# --- 6. Template -----------------------------------------------------------
New-Item -ItemType Directory -Force -Path $templates | Out-Null
$template = Join-Path $templates "template.mpp"
if (Test-Path $template) {
    Write-Step "Template đã có: $template"
} elseif ($TemplatePath) {
    if (-not (Test-Path $TemplatePath)) { throw "Không thấy -TemplatePath $TemplatePath" }
    Copy-Item $TemplatePath $template -Force
    Write-Step "Đã tạo template từ $TemplatePath"
} else {
    # Tự tìm một .mpp nhỏ nhất do Project của bạn tạo, trong Documents/Downloads.
    $searchRoots = @(
        [Environment]::GetFolderPath("MyDocuments"),
        (Join-Path $env:USERPROFILE "Downloads")
    ) | Where-Object { $_ -and (Test-Path $_) }

    $found = $null
    foreach ($r in $searchRoots) {
        $found = Get-ChildItem $r -Recurse -Filter *.mpp -File -ErrorAction SilentlyContinue |
            Sort-Object Length | Select-Object -First 1
        if ($found) { break }
    }
    if ($found) {
        Copy-Item $found.FullName $template -Force
        Write-Step "Đã tạo template từ file nhỏ nhất tìm được: $($found.FullName)"
        Write-Warning "Template là dữ liệu dự án của bạn. Có thể thay bằng file .mpp trống bất kỳ do Project tạo."
    } else {
        Write-Warning "Chưa có templates\template.mpp. Hãy mở Microsoft Project bản quyền của bạn,"
        Write-Warning "tạo project trống, lưu thành .mpp rồi chạy lại script với -TemplatePath."
    }
}

Write-Step "Xong."
Write-Host "Kiểm tra: cargo run -p mpp-cli -- bridge" -ForegroundColor Green
