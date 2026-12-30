<#
.SYNOPSIS
    Syncs SmoothWin with both upstreams (fursonek/smooth and HuhDept/WinRust) safely.

.DESCRIPTION
    Idempotently fetches and merges upstream Smooth (upstream/main), updates the
    vendor/winrust Git submodule without modifying its working tree, verifies that
    every patch in smoothwin/patches/winrust/*.patch applies cleanly with
    `git apply --check`, and optionally runs the full test suite across the root
    workspace, standalone installer workspace, and patched WinRust companions.
#>
[CmdletBinding()]
param(
    [switch]$SkipSmooth,
    [switch]$SkipWinRust,
    [switch]$NoFetch,
    [switch]$Test,
    [string]$SmoothRef = 'upstream/main',
    [string]$WinRustRef = 'origin/main'
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$RepoRoot = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path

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

Push-Location $RepoRoot
try {
    $rootDirty = & git status --porcelain
    if ($LASTEXITCODE -ne 0) {
        throw "git status failed with exit code $LASTEXITCODE"
    }
    if (-not $SkipSmooth -and -not [string]::IsNullOrWhiteSpace(($rootDirty -join ''))) {
        throw "Working tree has uncommitted changes. Commit or stash before merging $SmoothRef (or pass -SkipSmooth)."
    }

    if (-not $SkipSmooth) {
        Write-Host "==> Syncing Smooth upstream ($SmoothRef)..."
        $remotes = & git remote
        if ($LASTEXITCODE -ne 0) {
            throw "git remote failed with exit code $LASTEXITCODE"
        }
        if (-not ($remotes -contains 'upstream')) {
            Write-Host "    Adding remote 'upstream' -> https://github.com/fursonek/smooth.git"
            Invoke-Checked -FilePath 'git' -ArgumentList @('remote', 'add', 'upstream', 'https://github.com/fursonek/smooth.git') -Label 'git remote add upstream'
        }
        if (-not $NoFetch) {
            Invoke-Checked -FilePath 'git' -ArgumentList @('fetch', 'upstream', '--no-tags') -Label 'git fetch upstream'
        }
        Invoke-Checked -FilePath 'git' -ArgumentList @('merge', '--no-edit', $SmoothRef) -Label "git merge $SmoothRef"

        Write-Host "    Divergence from ${SmoothRef}:"
        & git diff --stat $SmoothRef
        if ($LASTEXITCODE -ne 0) {
            throw "git diff --stat $SmoothRef failed with exit code $LASTEXITCODE"
        }
    }

    $WinRustDir = Join-Path $RepoRoot 'vendor\winrust'
    $PatchDir = Join-Path $RepoRoot 'smoothwin\patches\winrust'

    if (-not $SkipWinRust) {
        Write-Host "==> Syncing WinRust submodule (vendor/winrust)..."
        Invoke-Checked -FilePath 'git' -ArgumentList @('submodule', 'update', '--init', 'vendor/winrust') -Label 'git submodule update --init'

        if (-not (Test-Path -LiteralPath $WinRustDir -PathType Container)) {
            throw "WinRust submodule directory missing: $WinRustDir"
        }

        $subDirty = & git -C $WinRustDir status --porcelain
        if ($LASTEXITCODE -ne 0) {
            throw "git -C vendor/winrust status failed with exit code $LASTEXITCODE"
        }
        if (-not [string]::IsNullOrWhiteSpace(($subDirty -join ''))) {
            throw "vendor/winrust has local modifications; keep the submodule clean and put SmoothWin changes in smoothwin/patches/winrust/."
        }

        if (-not $NoFetch) {
            Invoke-Checked -FilePath 'git' -ArgumentList @('-C', $WinRustDir, 'fetch', 'origin', '--tags') -Label 'git fetch winrust'
            $currentSha = (& git -C $WinRustDir rev-parse HEAD).Trim()
            $targetSha = (& git -C $WinRustDir rev-parse $WinRustRef).Trim()
            if ($LASTEXITCODE -eq 0 -and $currentSha -ne $targetSha) {
                Write-Host "    Advancing vendor/winrust: $currentSha -> $targetSha ($WinRustRef)"
                Invoke-Checked -FilePath 'git' -ArgumentList @('-C', $WinRustDir, 'checkout', '--detach', $targetSha) -Label 'git checkout winrust'
            } else {
                Write-Host "    vendor/winrust already at $currentSha"
            }
        }

        $patches = @()
        if (Test-Path -LiteralPath $PatchDir -PathType Container) {
            $patches = @(Get-ChildItem -LiteralPath $PatchDir -Filter '*.patch' -File | Sort-Object Name)
        }
        if ($patches.Count -eq 0) {
            Write-Host "    No WinRust patches found in $PatchDir"
        } else {
            Write-Host "    Checking $($patches.Count) patch(es) against vendor/winrust..."
            foreach ($patch in $patches) {
                Invoke-Checked -FilePath 'git' -ArgumentList @('-C', $WinRustDir, 'apply', '--check', $patch.FullName) -Label "git apply --check $($patch.Name)"
                Write-Host "      OK: $($patch.Name)"
            }
        }
    }

    if ($Test) {
        Write-Host "==> Running root Smooth workspace tests..."
        Invoke-Checked -FilePath 'cargo' -ArgumentList @('test', '--workspace', '--locked') -Label 'cargo test (root)'

        Write-Host "==> Running standalone installer workspace tests..."
        $installerManifest = Join-Path $RepoRoot 'smoothwin\installer\Cargo.toml'
        Invoke-Checked -FilePath 'cargo' -ArgumentList @('test', '--manifest-path', $installerManifest, '--locked') -Label 'cargo test (installer)'

        if (Test-Path -LiteralPath $WinRustDir -PathType Container) {
            Write-Host "==> Running patched WinRust companion tests in ephemeral worktree..."
            $buildRoot = Join-Path $RepoRoot '.smoothwin-build'
            $worktree = Join-Path $buildRoot 'winrust-sync-test'
            $winrustTarget = Join-Path $WinRustDir 'target'
            New-Item -ItemType Directory -Path $buildRoot -Force | Out-Null

            if (Test-Path -LiteralPath $worktree) {
                Invoke-Quiet -FilePath 'git' -ArgumentList @('-C', $WinRustDir, 'worktree', 'remove', '--force', $worktree)
                if (Test-Path -LiteralPath $worktree) {
                    Remove-Item -LiteralPath $worktree -Recurse -Force
                }
            }
            Invoke-Quiet -FilePath 'git' -ArgumentList @('-C', $WinRustDir, 'worktree', 'prune')

            $prevTargetDir = $env:CARGO_TARGET_DIR
            try {
                Invoke-Checked -FilePath 'git' -ArgumentList @('-C', $WinRustDir, 'worktree', 'add', '--detach', $worktree, 'HEAD') -Label 'git worktree add (winrust test)'
                if (Test-Path -LiteralPath $PatchDir -PathType Container) {
                    $patches = @(Get-ChildItem -LiteralPath $PatchDir -Filter '*.patch' -File | Sort-Object Name)
                    foreach ($patch in $patches) {
                        Invoke-Checked -FilePath 'git' -ArgumentList @('-C', $worktree, 'apply', $patch.FullName) -Label "git apply $($patch.Name)"
                    }
                }
                $env:CARGO_TARGET_DIR = $winrustTarget
                $manifest = Join-Path $worktree 'Cargo.toml'
                $hasMsvcTools = [bool](Get-Command cl.exe -ErrorAction SilentlyContinue) -and [bool](Get-Command rc.exe -ErrorAction SilentlyContinue)
                $embedPureDir = Join-Path $PatchDir 'embed-resource-pure'
                $winrustTestArgs = @('test', '--manifest-path', $manifest)
                if ($hasMsvcTools) {
                    $winrustTestArgs += '--locked'
                } elseif (Test-Path -LiteralPath (Join-Path $embedPureDir 'Cargo.toml') -PathType Leaf) {
                    $embedPureForward = $embedPureDir.Replace('\', '/')
                    Write-Host "    cl.exe/rc.exe not on PATH; using pure-Rust embed-resource shim for ephemeral worktree tests."
                    $winrustTestArgs += @('--config', "patch.crates-io.embed-resource.path='$embedPureForward'")
                } else {
                    $winrustTestArgs += '--locked'
                }
                $winrustTestArgs += @(
                    '-p', 'rust-explorer',
                    '-p', 'photoview',
                    '-p', 'wiztree',
                    '-p', 'rs-du',
                    '-p', 'rtaskmgr-win32',
                    '-p', 'wintools'
                )
                Invoke-Checked -FilePath 'cargo' -ArgumentList $winrustTestArgs -Label 'cargo test (winrust companions)'
            } finally {
                if ($null -eq $prevTargetDir) {
                    Remove-Item Env:CARGO_TARGET_DIR -ErrorAction SilentlyContinue
                } else {
                    $env:CARGO_TARGET_DIR = $prevTargetDir
                }
                Invoke-Quiet -FilePath 'git' -ArgumentList @('-C', $WinRustDir, 'worktree', 'remove', '--force', $worktree)
                if (Test-Path -LiteralPath $worktree) {
                    Remove-Item -LiteralPath $worktree -Recurse -Force -ErrorAction SilentlyContinue
                }
                Invoke-Quiet -FilePath 'git' -ArgumentList @('-C', $WinRustDir, 'worktree', 'prune')
                if ((Test-Path -LiteralPath $buildRoot) -and (@(Get-ChildItem -LiteralPath $buildRoot -Force).Count -eq 0)) {
                    Remove-Item -LiteralPath $buildRoot -Force -ErrorAction SilentlyContinue
                }
            }
        }
    }

    Write-Host ""
    Write-Host "Sync complete."
} finally {
    Pop-Location
}
