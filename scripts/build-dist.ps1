Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$RepoRoot = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path

Push-Location $RepoRoot
try {
    $cargoTomlPath = Join-Path $RepoRoot 'Cargo.toml'
    $cargoToml = Get-Content -Path $cargoTomlPath -Raw
    $pkgMatch = [regex]::Match($cargoToml, '(?ms)^\[workspace\.package\]\s*(.*?)(?=^\[|\z)')
    if (-not $pkgMatch.Success) {
        throw "Could not locate [workspace.package] in $cargoTomlPath"
    }
    $verMatch = [regex]::Match($pkgMatch.Groups[1].Value, '(?m)^\s*version\s*=\s*"([^"]+)"')
    if (-not $verMatch.Success) {
        throw "Could not parse workspace version from $cargoTomlPath"
    }
    $Version = $verMatch.Groups[1].Value.Trim()
    Write-Host "Building Smooth $Version distributions..."

    & cargo build --release --locked -p smooth-shell -p smooth-explorer
    if ($LASTEXITCODE -ne 0) {
        throw "cargo build (smooth-shell, smooth-explorer) failed with exit code $LASTEXITCODE"
    }

    $ReleaseDir = (Resolve-Path (Join-Path $RepoRoot 'target\release')).Path
    $SmoothExe = Join-Path $ReleaseDir 'smooth.exe'
    $ExplorerExe = Join-Path $ReleaseDir 'smooth-explorer.exe'
    foreach ($bin in @($SmoothExe, $ExplorerExe)) {
        if (-not (Test-Path -LiteralPath $bin -PathType Leaf)) {
            throw "Expected release binary not found: $bin"
        }
    }

    $DistDir = Join-Path $RepoRoot 'dist'
    New-Item -ItemType Directory -Path $DistDir -Force | Out-Null

    $PortableDir = Join-Path $DistDir "Smooth-$Version-portable"
    if (Test-Path -LiteralPath $PortableDir) {
        Remove-Item -LiteralPath $PortableDir -Recurse -Force
    }
    New-Item -ItemType Directory -Path $PortableDir -Force | Out-Null

    Copy-Item -LiteralPath $SmoothExe -Destination (Join-Path $PortableDir 'smooth.exe') -Force
    Copy-Item -LiteralPath $ExplorerExe -Destination (Join-Path $PortableDir 'smooth-explorer.exe') -Force
    Copy-Item -LiteralPath $SmoothExe -Destination (Join-Path $DistDir 'smooth.exe') -Force
    Copy-Item -LiteralPath $ExplorerExe -Destination (Join-Path $DistDir 'smooth-explorer.exe') -Force

    [System.IO.File]::WriteAllBytes((Join-Path $PortableDir 'smooth-portable.txt'), [byte[]]@())

    $utf8NoBom = New-Object System.Text.UTF8Encoding($false)
    $readmeLines = @(
        "Smooth $Version (Portable)",
        "=======================",
        "",
        "This folder contains a self-contained copy of Smooth for Windows 11 (x64):",
        "",
        "- smooth.exe            Smooth shell (floating glass bar, pill, Start, switcher, quick settings)",
        "- smooth-explorer.exe   Optional Smooth Explorer companion (Win+E, folders, Recycle Bin)",
        "- smooth-portable.txt   Empty marker file that keeps all data in .\data\",
        "",
        "Quick start",
        "-----------",
        "- Try safely alongside the Windows taskbar without taking any keys:",
        "    smooth.exe --try",
        "",
        "- Start Smooth normally:",
        "    smooth.exe",
        "",
        "- Open Smooth Explorer on its own:",
        "    smooth-explorer.exe",
        "    (or: smooth.exe --explorer)",
        "",
        "- Bring the Windows taskbar back at any time:",
        "    smooth.exe --restore",
        "",
        "Portable data folder",
        "--------------------",
        "While smooth-portable.txt sits beside smooth.exe and smooth-explorer.exe, both programs",
        "store settings, clipboard history, Explorer state, and explorer-theme.json in .\data\",
        "instead of %LOCALAPPDATA%\Smooth. Move or delete this folder to take or remove everything.",
        "Setting the SMOOTH_HOME environment variable overrides .\data\ when needed."
    )
    $readmeText = ($readmeLines -join "`r`n") + "`r`n"
    [System.IO.File]::WriteAllText((Join-Path $PortableDir 'README-PORTABLE.txt'), $readmeText, $utf8NoBom)

    $PortableZip = Join-Path $DistDir "Smooth-$Version-portable-x64.zip"
    if (Test-Path -LiteralPath $PortableZip) {
        Remove-Item -LiteralPath $PortableZip -Force
    }
    $portableItems = @(
        (Join-Path $PortableDir 'smooth.exe'),
        (Join-Path $PortableDir 'smooth-explorer.exe'),
        (Join-Path $PortableDir 'smooth-portable.txt'),
        (Join-Path $PortableDir 'README-PORTABLE.txt')
    )
    Compress-Archive -LiteralPath $portableItems -DestinationPath $PortableZip -Force
    if (-not (Test-Path -LiteralPath $PortableZip -PathType Leaf)) {
        throw "Failed to create portable archive: $PortableZip"
    }

    $SetupExe = Join-Path $DistDir "Smooth-Setup-$Version-x64.exe"
    try {
        $env:SMOOTH_INSTALLER_PAYLOAD_DIR = $ReleaseDir
        & cargo build --release --locked -p smooth-installer
        if ($LASTEXITCODE -ne 0) {
            throw "cargo build (smooth-installer) failed with exit code $LASTEXITCODE"
        }
    } finally {
        Remove-Item Env:SMOOTH_INSTALLER_PAYLOAD_DIR -ErrorAction SilentlyContinue
    }

    $InstallerBin = Join-Path $ReleaseDir 'smooth-installer.exe'
    if (-not (Test-Path -LiteralPath $InstallerBin -PathType Leaf)) {
        throw "Expected installer binary not found: $InstallerBin"
    }
    Copy-Item -LiteralPath $InstallerBin -Destination $SetupExe -Force

    $SumTargets = @(
        "Smooth-$Version-portable-x64.zip",
        "Smooth-Setup-$Version-x64.exe",
        'smooth.exe',
        'smooth-explorer.exe'
    )
    $sumLines = New-Object System.Collections.Generic.List[string]
    foreach ($name in $SumTargets) {
        $targetPath = Join-Path $DistDir $name
        if (-not (Test-Path -LiteralPath $targetPath -PathType Leaf)) {
            throw "Expected artifact missing for SHA256SUMS.txt: $targetPath"
        }
        $hash = (Get-FileHash -Algorithm SHA256 -LiteralPath $targetPath).Hash.ToLowerInvariant()
        $sumLines.Add("$hash  $name")
    }
    $SumsPath = Join-Path $DistDir 'SHA256SUMS.txt'
    [System.IO.File]::WriteAllText($SumsPath, (($sumLines -join "`n") + "`n"), $utf8NoBom)

    Write-Host ""
    Write-Host "Artifacts written to ${DistDir}:"
    foreach ($name in $SumTargets) {
        $info = Get-Item -LiteralPath (Join-Path $DistDir $name)
        Write-Host ("  {0,-36} {1,10:N0} bytes" -f $name, $info.Length)
    }
    Write-Host "  SHA256SUMS.txt"
} finally {
    Pop-Location
}
