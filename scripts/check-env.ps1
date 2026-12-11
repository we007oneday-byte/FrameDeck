# scripts/check-env.ps1
# FrameDeck 开发环境自检：只读取，不修改任何文件或配置。
# 用法：pwsh -File .\scripts\check-env.ps1

$ErrorActionPreference = "SilentlyContinue"
$fail = 0
$warn = 0

# 以系统注册表中的 PATH 为准重建当前会话 PATH，
# 避免从其他宿主（IDE、办公客户端、受限 shell）启动时继承了被污染的 PATH。
$machinePath = [Environment]::GetEnvironmentVariable("Path", "Machine")
$userPath = [Environment]::GetEnvironmentVariable("Path", "User")
$env:PATH = "$machinePath;$userPath"

function Write-Result {
    param([string]$Name, [string]$Status, [string]$Detail)
    $color = switch ($Status) {
        "PASS" { "Green" }
        "WARN" { "Yellow" }
        "FAIL" { "Red" }
        default { "Gray" }
    }
    Write-Host ("[{0}] {1,-22} {2}" -f $Status, $Name, $Detail) -ForegroundColor $color
}

Write-Host "`nFrameDeck 开发环境自检`n" -ForegroundColor Cyan

# ---------- 操作系统 ----------
$os = Get-CimInstance Win32_OperatingSystem
if ($os.BuildNumber -ge 22000) {
    Write-Result "操作系统" "PASS" "$($os.Caption) build $($os.BuildNumber)"
} else {
    Write-Result "操作系统" "FAIL" "需要 Windows 11（build >= 22000），当前 $($os.Caption) build $($os.BuildNumber)"
    $fail++
}

if ([Environment]::Is64BitOperatingSystem) {
    Write-Result "架构" "PASS" $env:PROCESSOR_ARCHITECTURE
} else {
    Write-Result "架构" "FAIL" "需要 x64"
    $fail++
}

# ---------- WebView2 ----------
$wvKey = "HKLM:\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}"
$wv = (Get-ItemProperty $wvKey).pv
if ($wv) {
    Write-Result "WebView2 运行时" "PASS" $wv
} else {
    Write-Result "WebView2 运行时" "FAIL" "未检测到 Evergreen 运行时，Tauri 窗口无法渲染"
    $fail++
}

# ---------- Rust ----------
if (Get-Command rustc -ErrorAction SilentlyContinue) {
    $rustcVersion = (& rustc --version) -join " "
    $hostLine = (& rustc -vV) | Where-Object { $_ -like "host:*" }
    if ($hostLine -match "msvc") {
        Write-Result "Rust 工具链" "PASS" "$rustcVersion / $hostLine"
    } else {
        Write-Result "Rust 工具链" "WARN" "$rustcVersion / $hostLine（Tauri 需要 *-pc-windows-msvc）"
        $warn++
    }
} else {
    Write-Result "Rust 工具链" "FAIL" "未安装 rustc"
    $fail++
}

# ---------- MSVC 链接器 ----------
$vswhere = "C:\Program Files (x86)\Microsoft Visual Studio\Installer\vswhere.exe"
$vcPath = $null
if (Test-Path $vswhere) {
    $vcPath = (& $vswhere -products * -latest -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath) -join ""
}
if ($vcPath) {
    Write-Result "MSVC 生成工具" "PASS" $vcPath
} else {
    Write-Result "MSVC 生成工具" "FAIL" "缺少 VC++ 生成工具（cargo 链接会失败）"
    $fail++
}

# ---------- Node / 包管理器 ----------
$nodeCmd = Get-Command node -ErrorAction SilentlyContinue
if ($nodeCmd) {
    $nodeVersion = (& node --version) -join ""
    $nodePath = $nodeCmd.Source
    if ($nodePath -match "sandbox_runtime|DoubaoWork") {
        Write-Result "Node.js" "WARN" "$nodeVersion（位于办公客户端内置目录，建议安装系统级 Node LTS）"
        $warn++
    } else {
        Write-Result "Node.js" "PASS" "$nodeVersion（$nodePath）"
    }
} else {
    Write-Result "Node.js" "FAIL" "未找到 node"
    $fail++
}

if (Get-Command pnpm -ErrorAction SilentlyContinue) {
    Write-Result "pnpm" "PASS" ((& pnpm --version) -join "")
} else {
    Write-Result "pnpm" "FAIL" "未安装 pnpm"
    $fail++
}

# ---------- 推理引擎与媒体工具 ----------
if (Get-Command tela -ErrorAction SilentlyContinue) {
    Write-Result "Tela 引擎" "PASS" ((Get-Command tela).Source)
} else {
    Write-Result "Tela 引擎" "WARN" "未安装（应用启动时会检测并给出安装引导；阻断 G3 验收，不阻断工程开发）"
    $warn++
}

foreach ($tool in "ffmpeg", "ffprobe") {
    $cmd = Get-Command $tool -ErrorAction SilentlyContinue
    if ($cmd) {
        $versionLine = (& $tool -version 2>&1 | Select-Object -First 1)
        Write-Result $tool "PASS" "$versionLine  [$($cmd.Source)]"
    } else {
        Write-Result $tool "WARN" "未检测到（阻断媒体导出 BE-WP11）"
        $warn++
    }
}

# ---------- GPU ----------
if (Get-Command nvidia-smi -ErrorAction SilentlyContinue) {
    $gpu = (& nvidia-smi --query-gpu=name,driver_version,memory.total --format=csv,noheader) -join ""
    Write-Result "NVIDIA GPU" "PASS" $gpu
} else {
    Write-Result "NVIDIA GPU" "WARN" "未检测到 nvidia-smi，GPU 能力需由 Tela doctor 判定"
    $warn++
}

# ---------- 磁盘 ----------
$disk = Get-PSDrive -PSProvider FileSystem | Where-Object { $_.Name -eq "D" }
if ($disk) {
    $freeGb = [math]::Round($disk.Free / 1GB, 1)
    if ($freeGb -ge 50) {
        Write-Result "D: 剩余空间" "PASS" "$freeGb GB"
    } else {
        Write-Result "D: 剩余空间" "WARN" "$freeGb GB（模型与 target 建议 >= 50 GB）"
        $warn++
    }
}

# ---------- 结论 ----------
Write-Host ""
if ($fail -gt 0) {
    Write-Host "结论：存在 $fail 项阻断问题，$warn 项警告。" -ForegroundColor Red
    exit 1
} elseif ($warn -gt 0) {
    Write-Host "结论：无阻断问题，$warn 项警告需关注。" -ForegroundColor Yellow
    exit 0
} else {
    Write-Host "结论：环境完备。" -ForegroundColor Green
    exit 0
}
