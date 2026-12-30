Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$RepoRoot = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path

$CompanionCrates = @(
    'rust-explorer',
    'rtaskmgr-win32',
    'photoview',
    'wiztree',
    'rs-du',
    'wintools'
)

$CompanionExes = @(
    'rust-explorer.exe',
    'rtaskmgr-win32.exe',
    'photoview.exe',
    'wiztree.exe',
    'rs-du.exe',
    'wintools.exe'
)

function Invoke-Checked {
    param(
        [Parameter(Mandatory = $true)][string]$FilePath,
        [string[]]$ArgumentList = @(),
        [string]$Label = $FilePath
    )
    & $FilePath @ArgumentList
    if ($LASTEXITCODE -ne 0) {
        throw "$Label failed with exit code $LASTEXITCODE"
    }
}

function Invoke-Quiet {
    param(
        [Parameter(Mandatory = $true)][string]$FilePath,
        [string[]]$ArgumentList = @()
    )
    $prev = $ErrorActionPreference
    $ErrorActionPreference = 'Continue'
    try {
        & $FilePath @ArgumentList 2>&1 | Out-Null
    } finally {
        $ErrorActionPreference = $prev
    }
}

function Invoke-CaptureStdout {
    param(
        [Parameter(Mandatory = $true)][string]$FilePath,
        [string]$Arguments = ''
    )
    $psi = New-Object System.Diagnostics.ProcessStartInfo
    $psi.FileName = $FilePath
    $psi.Arguments = $Arguments
    $psi.UseShellExecute = $false
    $psi.RedirectStandardOutput = $true
    $psi.RedirectStandardError = $true
    $psi.CreateNoWindow = $true
    $proc = New-Object System.Diagnostics.Process
    $proc.StartInfo = $psi
    try {
        [void]$proc.Start()
        $stderrTask = $proc.StandardError.ReadToEndAsync()
        $stdout = $proc.StandardOutput.ReadToEnd()
        $stderr = $stderrTask.GetAwaiter().GetResult()
        $proc.WaitForExit()
        return [PSCustomObject]@{
            ExitCode = $proc.ExitCode
            Stdout   = $stdout
            Stderr   = $stderr
        }
    } finally {
        $proc.Dispose()
    }
}

function Assert-NoVcRuntimeImport {
    param(
        [Parameter(Mandatory = $true)][string]$BinaryPath
    )
    $bytes = [System.IO.File]::ReadAllBytes($BinaryPath)
    $ascii = [System.Text.Encoding]::ASCII.GetString($bytes)
    if ($ascii.IndexOf('vcruntime140', [System.StringComparison]::OrdinalIgnoreCase) -ge 0) {
        throw "Static CRT check failed: $BinaryPath references vcruntime140"
    }
}

function Parse-CargoVersion {
    param(
        [Parameter(Mandatory = $true)][string]$TomlPath,
        [Parameter(Mandatory = $true)][string]$SectionPattern
    )
    $text = Get-Content -LiteralPath $TomlPath -Raw
    $sec = [regex]::Match($text, "(?ms)^\[$SectionPattern\]\s*(.*?)(?=^\[|\z)")
    if (-not $sec.Success) {
        throw "Could not locate [$SectionPattern] in $TomlPath"
    }
    $ver = [regex]::Match($sec.Groups[1].Value, '(?m)^\s*version\s*=\s*"([^"]+)"')
    if (-not $ver.Success) {
        throw "Could not parse version from [$SectionPattern] in $TomlPath"
    }
    return $ver.Groups[1].Value.Trim()
}

Push-Location $RepoRoot
try {
    $rootCargoToml = Join-Path $RepoRoot 'Cargo.toml'
    $installerCargoToml = Join-Path $RepoRoot 'smoothwin\installer\Cargo.toml'
    $Version = Parse-CargoVersion -TomlPath $rootCargoToml -SectionPattern 'workspace\.package'
    $InstallerVersion = Parse-CargoVersion -TomlPath $installerCargoToml -SectionPattern 'package'
    if ($InstallerVersion -ne $Version) {
        throw "Version mismatch: root Cargo.toml is $Version, smoothwin/installer/Cargo.toml is $InstallerVersion"
    }

    Write-Host "Building SmoothWin $Version distributions..."

    $DistDir = Join-Path $RepoRoot 'dist'
    New-Item -ItemType Directory -Path $DistDir -Force | Out-Null

    $BuildRoot = Join-Path $RepoRoot '.smoothwin-build'
    $WorktreeDir = Join-Path $BuildRoot 'winrust-worktree'
    $PortableStageDir = Join-Path $BuildRoot "Smooth-$Version-portable"

    # 1. Build smooth.exe from root workspace with SMOOTH_REPO override
    Write-Host "==> Building smooth.exe (SMOOTH_REPO=sshihabb007/SmoothWin)..."
    $prevSmoothRepo = $env:SMOOTH_REPO
    try {
        $env:SMOOTH_REPO = 'sshihabb007/SmoothWin'
        Invoke-Checked -FilePath 'cargo' -ArgumentList @('build', '--release', '--locked', '-p', 'smooth-shell') -Label 'cargo build (smooth-shell)'
    } finally {
        if ($null -eq $prevSmoothRepo) {
            Remove-Item Env:SMOOTH_REPO -ErrorAction SilentlyContinue
        } else {
            $env:SMOOTH_REPO = $prevSmoothRepo
        }
    }

    $RootReleaseDir = (Resolve-Path (Join-Path $RepoRoot 'target\release')).Path
    $SmoothSrc = Join-Path $RootReleaseDir 'smooth.exe'
    if (-not (Test-Path -LiteralPath $SmoothSrc -PathType Leaf)) {
        throw "Expected release binary not found: $SmoothSrc"
    }
    $DistSmoothExe = Join-Path $DistDir 'smooth.exe'
    Copy-Item -LiteralPath $SmoothSrc -Destination $DistSmoothExe -Force

    Assert-NoVcRuntimeImport -BinaryPath $DistSmoothExe
    $smoothVerRes = Invoke-CaptureStdout -FilePath $DistSmoothExe -Arguments '--version'
    $smoothVerOut = $smoothVerRes.Stdout.Trim()
    if ($smoothVerRes.ExitCode -ne 0 -or $smoothVerOut -ne "Smooth $Version") {
        throw "Unexpected smooth.exe --version output (exit $($smoothVerRes.ExitCode)): '$smoothVerOut' (expected 'Smooth $Version')"
    }
    Write-Host "    Verified: $smoothVerOut (static CRT OK)"

    # 2. Build 6 WinRust companion binaries via ephemeral git worktree (leaving vendor/winrust 100% untouched)
    $WinRustDir = Join-Path $RepoRoot 'vendor\winrust'
    if (-not (Test-Path -LiteralPath (Join-Path $WinRustDir 'Cargo.toml') -PathType Leaf)) {
        throw "WinRust submodule not initialized at $WinRustDir. Run: git submodule update --init vendor/winrust"
    }
    $subDirty = & git -C $WinRustDir status --porcelain
    if ($LASTEXITCODE -ne 0) {
        throw "git status in vendor/winrust failed with exit code $LASTEXITCODE"
    }
    if (-not [string]::IsNullOrWhiteSpace(($subDirty -join ''))) {
        throw "vendor/winrust working tree is dirty; refusing to build until clean."
    }

    $PatchDir = Join-Path $RepoRoot 'smoothwin\patches\winrust'
    $WinRustTargetDir = Join-Path $WinRustDir 'target'
    New-Item -ItemType Directory -Path $BuildRoot -Force | Out-Null

    if (Test-Path -LiteralPath $WorktreeDir) {
        Invoke-Quiet -FilePath 'git' -ArgumentList @('-C', $WinRustDir, 'worktree', 'remove', '--force', $WorktreeDir)
        if (Test-Path -LiteralPath $WorktreeDir) {
            Remove-Item -LiteralPath $WorktreeDir -Recurse -Force
        }
    }
    Invoke-Quiet -FilePath 'git' -ArgumentList @('-C', $WinRustDir, 'worktree', 'prune')

    $prevTargetDir = $env:CARGO_TARGET_DIR
    $prevLto = $env:CARGO_PROFILE_RELEASE_LTO
    $prevCgu = $env:CARGO_PROFILE_RELEASE_CODEGEN_UNITS
    try {
        Write-Host "==> Preparing ephemeral WinRust worktree and applying SmoothWin patches..."
        Invoke-Checked -FilePath 'git' -ArgumentList @('-C', $WinRustDir, 'worktree', 'add', '--detach', $WorktreeDir, 'HEAD') -Label 'git worktree add (winrust)'

        if (Test-Path -LiteralPath $PatchDir -PathType Container) {
            $patches = @(Get-ChildItem -LiteralPath $PatchDir -Filter '*.patch' -File | Sort-Object Name)
            foreach ($patch in $patches) {
                Write-Host "    Applying patch: $($patch.Name)"
                Invoke-Checked -FilePath 'git' -ArgumentList @('-C', $WorktreeDir, 'apply', $patch.FullName) -Label "git apply $($patch.Name)"
            }
        }

        Write-Host "==> Building 6 WinRust companions ($($CompanionCrates -join ', '))..."
        $env:CARGO_TARGET_DIR = $WinRustTargetDir
        $env:CARGO_PROFILE_RELEASE_LTO = 'fat'
        $env:CARGO_PROFILE_RELEASE_CODEGEN_UNITS = '1'
        $winrustManifest = Join-Path $WorktreeDir 'Cargo.toml'
        $hasMsvcTools = [bool](Get-Command cl.exe -ErrorAction SilentlyContinue) -and [bool](Get-Command rc.exe -ErrorAction SilentlyContinue)
        $embedPureDir = Join-Path $PatchDir 'embed-resource-pure'
        $winrustArgs = @('build', '--release', '--manifest-path', $winrustManifest)
        if ($hasMsvcTools) {
            $winrustArgs += '--locked'
        } elseif (Test-Path -LiteralPath (Join-Path $embedPureDir 'Cargo.toml') -PathType Leaf) {
            $embedPureForward = $embedPureDir.Replace('\', '/')
            Write-Host "    cl.exe/rc.exe not on PATH; using pure-Rust embed-resource shim for ephemeral worktree build."
            $winrustArgs += @('--config', "patch.crates-io.embed-resource.path='$embedPureForward'")
        } else {
            $winrustArgs += '--locked'
        }
        foreach ($crate in $CompanionCrates) {
            $winrustArgs += @('-p', $crate)
        }
        Invoke-Checked -FilePath 'cargo' -ArgumentList $winrustArgs -Label 'cargo build (winrust companions)'

        $WinRustReleaseDir = Join-Path $WinRustTargetDir 'release'
        foreach ($exeName in $CompanionExes) {
            $src = Join-Path $WinRustReleaseDir $exeName
            if (-not (Test-Path -LiteralPath $src -PathType Leaf)) {
                throw "Expected WinRust companion binary not found: $src"
            }
            $dst = Join-Path $DistDir $exeName
            Copy-Item -LiteralPath $src -Destination $dst -Force
            Assert-NoVcRuntimeImport -BinaryPath $dst
        }
    } finally {
        if ($null -eq $prevTargetDir) {
            Remove-Item Env:CARGO_TARGET_DIR -ErrorAction SilentlyContinue
        } else {
            $env:CARGO_TARGET_DIR = $prevTargetDir
        }
        if ($null -eq $prevLto) {
            Remove-Item Env:CARGO_PROFILE_RELEASE_LTO -ErrorAction SilentlyContinue
        } else {
            $env:CARGO_PROFILE_RELEASE_LTO = $prevLto
        }
        if ($null -eq $prevCgu) {
            Remove-Item Env:CARGO_PROFILE_RELEASE_CODEGEN_UNITS -ErrorAction SilentlyContinue
        } else {
            $env:CARGO_PROFILE_RELEASE_CODEGEN_UNITS = $prevCgu
        }
        Invoke-Quiet -FilePath 'git' -ArgumentList @('-C', $WinRustDir, 'worktree', 'remove', '--force', $WorktreeDir)
        if (Test-Path -LiteralPath $WorktreeDir) {
            Remove-Item -LiteralPath $WorktreeDir -Recurse -Force -ErrorAction SilentlyContinue
        }
        Invoke-Quiet -FilePath 'git' -ArgumentList @('-C', $WinRustDir, 'worktree', 'prune')
    }

    $subDirtyAfter = & git -C $WinRustDir status --porcelain
    if (-not [string]::IsNullOrWhiteSpace(($subDirtyAfter -join ''))) {
        throw "vendor/winrust became dirty after build: $subDirtyAfter"
    }

    # 3. Package portable ZIP with smooth.exe, all 6 companions, portable marker, relative [tools] config, and README
    Write-Host "==> Packaging Smooth-$Version-portable-x64.zip..."
    $utf8NoBom = New-Object System.Text.UTF8Encoding($false)
    try {
        if (Test-Path -LiteralPath $PortableStageDir) {
            Remove-Item -LiteralPath $PortableStageDir -Recurse -Force
        }
        New-Item -ItemType Directory -Path $PortableStageDir -Force | Out-Null

        Copy-Item -LiteralPath $DistSmoothExe -Destination (Join-Path $PortableStageDir 'smooth.exe') -Force
        foreach ($exeName in $CompanionExes) {
            Copy-Item -LiteralPath (Join-Path $DistDir $exeName) -Destination (Join-Path $PortableStageDir $exeName) -Force
        }

        [System.IO.File]::WriteAllBytes((Join-Path $PortableStageDir 'smooth-portable.txt'), [byte[]]@())

        $portableDataDir = Join-Path $PortableStageDir 'data'
        New-Item -ItemType Directory -Path $portableDataDir -Force | Out-Null
        $portableConfig = "[tools]`nfile_manager = `"rust-explorer.exe`"`ntask_manager = `"rtaskmgr-win32.exe`"`n"
        [System.IO.File]::WriteAllText((Join-Path $portableDataDir 'config.toml'), $portableConfig, $utf8NoBom)

        $readmeLines = @(
            "SmoothWin $Version (Portable)",
            "=============================",
            "",
            "This folder contains a self-contained copy of SmoothWin for Windows 11 (x64):",
            "",
            "- smooth.exe            Smooth shell (floating glass bar, pill, Start, switcher, quick settings)",
            "- rust-explorer.exe     Smooth Explorer (Win+E, folders, Show in folder, Recycle Bin, hover media info)",
            "- rtaskmgr-win32.exe    Smooth Task Manager (Ctrl+Shift+Esc, standalone per-user monitor)",
            "- photoview.exe         Smooth PhotoView (fast native image viewer)",
            "- wiztree.exe           Smooth Disk Analyzer (instant NTFS disk space treemap)",
            "- rs-du.exe             Fast NTFS disk usage CLI",
            "- wintools.exe          Smooth Notepad (wintools.exe notepad), Calculator (calc), Media Player (player)",
            "- smooth-portable.txt   Empty marker file that keeps all data in .\data\",
            "- data\config.toml      Pre-wired relative [tools] entries for rust-explorer.exe and rtaskmgr-win32.exe",
            "",
            "Quick start",
            "-----------",
            "- Try safely alongside the Windows taskbar without taking any keys:",
            "    smooth.exe --try",
            "",
            "- Start Smooth normally:",
            "    smooth.exe",
            "",
            "- Open Smooth Explorer or WinTools accessories directly:",
            "    smooth.exe --explorer",
            "    wintools.exe notepad",
            "    wintools.exe calc",
            "    wintools.exe player",
            "",
            "- Bring the Windows taskbar back at any time:",
            "    smooth.exe --restore",
            "",
            "Portable data folder",
            "--------------------",
            "While smooth-portable.txt sits beside smooth.exe, Smooth stores settings, clipboard history,",
            "and lists in .\data\ instead of %LOCALAPPDATA%\Smooth. Relative [tools] entries resolve next",
            "to smooth.exe so you can move this folder anywhere. Setting SMOOTH_HOME overrides .\data\."
        )
        $readmeText = ($readmeLines -join "`r`n") + "`r`n"
        [System.IO.File]::WriteAllText((Join-Path $PortableStageDir 'README-PORTABLE.txt'), $readmeText, $utf8NoBom)

        $PortableZip = Join-Path $DistDir "Smooth-$Version-portable-x64.zip"
        if (Test-Path -LiteralPath $PortableZip) {
            Remove-Item -LiteralPath $PortableZip -Force
        }
        $portableItems = Get-ChildItem -LiteralPath $PortableStageDir | ForEach-Object { $_.FullName }
        Compress-Archive -LiteralPath $portableItems -DestinationPath $PortableZip -Force
        if (-not (Test-Path -LiteralPath $PortableZip -PathType Leaf)) {
            throw "Failed to create portable archive: $PortableZip"
        }
    } finally {
        if (Test-Path -LiteralPath $PortableStageDir) {
            Remove-Item -LiteralPath $PortableStageDir -Recurse -Force -ErrorAction SilentlyContinue
        }
        if ((Test-Path -LiteralPath $BuildRoot) -and (@(Get-ChildItem -LiteralPath $BuildRoot -Force).Count -eq 0)) {
            Remove-Item -LiteralPath $BuildRoot -Force -ErrorAction SilentlyContinue
        }
    }

    # 4. Build standalone installer embedding smooth.exe + all 6 companions (compressed level 9)
    Write-Host "==> Building Smooth-Setup-$Version-x64.exe (standalone installer workspace)..."
    $SetupExe = Join-Path $DistDir "Smooth-Setup-$Version-x64.exe"
    $prevPayloadDir = $env:SMOOTH_INSTALLER_PAYLOAD_DIR
    try {
        $env:SMOOTH_INSTALLER_PAYLOAD_DIR = $DistDir
        Invoke-Checked -FilePath 'cargo' -ArgumentList @('build', '--manifest-path', $installerCargoToml, '--release', '--locked') -Label 'cargo build (smooth-installer)'
    } finally {
        if ($null -eq $prevPayloadDir) {
            Remove-Item Env:SMOOTH_INSTALLER_PAYLOAD_DIR -ErrorAction SilentlyContinue
        } else {
            $env:SMOOTH_INSTALLER_PAYLOAD_DIR = $prevPayloadDir
        }
    }

    $InstallerBin = Join-Path $RepoRoot 'smoothwin\installer\target\release\smooth-installer.exe'
    if (-not (Test-Path -LiteralPath $InstallerBin -PathType Leaf)) {
        throw "Expected installer binary not found: $InstallerBin"
    }
    Copy-Item -LiteralPath $InstallerBin -Destination $SetupExe -Force
    Assert-NoVcRuntimeImport -BinaryPath $SetupExe
    $setupVerRes = Invoke-CaptureStdout -FilePath $SetupExe -Arguments '--version'
    $setupVerOut = $setupVerRes.Stdout.Trim()
    if ($setupVerRes.ExitCode -ne 0 -or $setupVerOut -ne "Smooth Setup $Version") {
        throw "Unexpected Smooth-Setup --version output (exit $($setupVerRes.ExitCode)): '$setupVerOut' (expected 'Smooth Setup $Version')"
    }
    Write-Host "    Verified: $setupVerOut (static CRT OK)"

    # 5. Generate dist/SHA256SUMS.txt
    $SumTargets = @(
        "Smooth-$Version-portable-x64.zip",
        "Smooth-Setup-$Version-x64.exe",
        'smooth.exe'
    ) + $CompanionExes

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
    if ((Test-Path -LiteralPath (Join-Path $RepoRoot '.smoothwin-build')) -and (@(Get-ChildItem -LiteralPath (Join-Path $RepoRoot '.smoothwin-build') -Force).Count -eq 0)) {
        Remove-Item -LiteralPath (Join-Path $RepoRoot '.smoothwin-build') -Force -ErrorAction SilentlyContinue
    }
    Pop-Location
}
