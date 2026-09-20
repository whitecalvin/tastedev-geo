[CmdletBinding()]
param(
    [Parameter(Mandatory)]
    [ValidatePattern('^[0-9a-f]{40}$')]
    [string]$ExpectedSourceCommit,
    [ValidatePattern('^[0-9a-f]{40}$')]
    [string]$ExpectedQualificationCommit,
    [switch]$Apply,
    [switch]$ResumePackaging,
    [switch]$RepairBinding,
    [switch]$SelfTest
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

$root = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..'))
$candidateRootRelative = '.runtime\ogc-final-seven-candidate-' + $ExpectedSourceCommit
$candidateRoot = Join-Path $root $candidateRootRelative
$target = Join-Path $candidateRoot 'build-target'
$binDirectory = Join-Path $candidateRoot 'bin'
$evidence = Join-Path $candidateRoot 'evidence'
$binary = Join-Path $binDirectory 'tastegeo-server.exe'
$marker = Join-Path $evidence 'optimized-build-invoked.marker'
$stdout = Join-Path $evidence 'cargo-build.stdout.log'
$stderr = Join-Path $evidence 'cargo-build.stderr.log'
$bindingPath = Join-Path $evidence 'source-bound-candidate-binding.json'
$rejectedBindingPath = Join-Path $evidence 'source-bound-candidate-binding.rejected.json'

function Write-NewUtf8([string]$Path, [string]$Text) {
    $bytes = [Text.UTF8Encoding]::new($false).GetBytes($Text)
    try {
        $stream = [IO.File]::Open($Path, [IO.FileMode]::CreateNew,
            [IO.FileAccess]::Write, [IO.FileShare]::None)
        try { $stream.Write($bytes, 0, $bytes.Length); $stream.Flush($true) }
        finally { $stream.Dispose() }
    } finally {
        [Array]::Clear($bytes, 0, $bytes.Length)
    }
}

function Get-CleanHead {
    $head = (& git -C $root rev-parse HEAD 2>$null | Out-String).Trim()
    if ($LASTEXITCODE -ne 0 -or $head -notmatch '^[0-9a-f]{40}$') {
        throw 'source revision is unavailable'
    }
    $status = (& git -C $root status --porcelain=v1 --untracked-files=all 2>$null |
            Out-String).Trim()
    if ($LASTEXITCODE -ne 0 -or -not [string]::IsNullOrEmpty($status)) {
        throw 'source worktree is not clean'
    }
    $head
}

function Get-RegularFile(
    [string]$Path,
    [long]$MaximumBytes,
    [string]$Label,
    [bool]$AllowHardLink = $false
) {
    $item = Get-Item -LiteralPath ([IO.Path]::GetFullPath($Path)) -Force
    $invalidLink = $item.LinkType -and -not (
        $AllowHardLink -and [string]$item.LinkType -ceq 'HardLink'
    )
    if ($item.PSIsContainer -or $invalidLink -or
        ($item.Attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0 -or
        $item.Length -le 0 -or $item.Length -gt $MaximumBytes) {
        throw "$Label is not a bounded regular file"
    }
    $item
}

if ($SelfTest) {
    [ordered]@{
        schema_version = 1
        profile = 'exact-v0.1.3-ogc-source-bound'
        candidate_root_relative = $candidateRootRelative.Replace('\', '/')
        output_is_zero_state = -not (Test-Path -LiteralPath $candidateRoot)
        build_count = 1
        cargo_build_jobs = 1
        official_suite_invocations = 0
    } | ConvertTo-Json -Depth 4
    exit 0
}
if (-not $Apply) { throw 'Explicitly authorize the optimized candidate build with -Apply' }
if ($ResumePackaging -and $RepairBinding) {
    throw 'packaging resume and binding repair are mutually exclusive'
}
$headBefore = Get-CleanHead
if ($ResumePackaging -or $RepairBinding) {
    if ([string]::IsNullOrWhiteSpace($ExpectedQualificationCommit) -or
        $headBefore -cne $ExpectedQualificationCommit) {
        throw 'qualification revision differs from the expected commit'
    }
    $sourceObject = (& git -C $root cat-file -t $ExpectedSourceCommit 2>$null |
            Out-String).Trim()
    if ($LASTEXITCODE -ne 0 -or $sourceObject -cne 'commit') {
        throw 'source revision is unavailable'
    }
    $allowedQualificationChanges = @(
        'tools/build-ogc-final-source-bound-candidate.ps1',
        'tools/test-ogc-final-source-bound-candidate.ps1'
    )
    $qualificationChanges = @(& git -C $root diff --name-only `
            $ExpectedSourceCommit $ExpectedQualificationCommit --)
    if ($LASTEXITCODE -ne 0 -or
        @($qualificationChanges | Where-Object { $_ -notin $allowedQualificationChanges }).Count -ne 0) {
        throw 'packaging-resume qualification revision changes build inputs'
    }
    foreach ($required in @($candidateRoot, $target, $binDirectory, $evidence,
            $marker, $stdout, $stderr)) {
        if (-not (Test-Path -LiteralPath $required)) {
            throw 'packaging-resume evidence is incomplete'
        }
    }
    if ($RepairBinding) {
        foreach ($required in @($binary, $bindingPath)) {
            if (-not (Test-Path -LiteralPath $required -PathType Leaf)) {
                throw 'binding-repair input is missing'
            }
        }
        if (Test-Path -LiteralPath $rejectedBindingPath) {
            throw 'binding-repair preservation output already exists'
        }
        $faultyBinding = Get-Content -LiteralPath $bindingPath -Raw -Encoding UTF8 |
            ConvertFrom-Json -Depth 16
        $faultyQualificationCommit = [string]$faultyBinding.source_commit
        $faultyQualificationObject = (& git -C $root cat-file -t `
                $faultyQualificationCommit 2>$null | Out-String).Trim()
        & git -C $root merge-base --is-ancestor `
            $ExpectedSourceCommit $faultyQualificationCommit
        $sourcePrecedesFaultyQualification = $LASTEXITCODE -eq 0
        & git -C $root merge-base --is-ancestor `
            $faultyQualificationCommit $ExpectedQualificationCommit
        $faultyQualificationPrecedesRepair = $LASTEXITCODE -eq 0
        $faultyQualificationChanges = @(& git -C $root diff --name-only `
                $ExpectedSourceCommit $faultyQualificationCommit --)
        $faultyQualificationChangesAreAllowed = $LASTEXITCODE -eq 0 -and
            @($faultyQualificationChanges | Where-Object {
                    $_ -notin $allowedQualificationChanges
                }).Count -eq 0
        $boundCandidate = Get-RegularFile $binary 1GB 'source-bound candidate binary'
        $boundDigest = (Get-FileHash -LiteralPath $boundCandidate.FullName -Algorithm SHA256).
            Hash.ToLowerInvariant()
        if ([int]$faultyBinding.schema_version -ne 1 -or
            [string]$faultyBinding.profile -cne 'exact-v0.1.3-ogc-source-bound' -or
            $faultyQualificationObject -cne 'commit' -or
            -not $sourcePrecedesFaultyQualification -or
            -not $faultyQualificationPrecedesRepair -or
            -not $faultyQualificationChangesAreAllowed -or
            [string]$faultyBinding.candidate_binary_sha256 -cne $boundDigest -or
            [int]$faultyBinding.build_count -ne 1 -or
            [int]$faultyBinding.official_suite_invocations -ne 0) {
            throw 'binding-repair input does not match the known qualification-only defect'
        }
        Move-Item -LiteralPath $bindingPath -Destination $rejectedBindingPath
    } else {
        foreach ($forbidden in @($binary, $bindingPath)) {
            if (Test-Path -LiteralPath $forbidden) {
                throw 'packaging-resume output is not zero-state'
            }
        }
    }
} else {
    if (-not [string]::IsNullOrWhiteSpace($ExpectedQualificationCommit)) {
        throw 'qualification revision is only valid for packaging resume'
    }
    if ($headBefore -cne $ExpectedSourceCommit) {
        throw 'source revision differs from the expected commit'
    }
    if (Test-Path -LiteralPath $candidateRoot) {
        throw 'final source-bound candidate output is not zero-state'
    }
}
$sourceTree = (& git -C $root rev-parse "$ExpectedSourceCommit`^{tree}" 2>$null |
        Out-String).Trim()
if ($LASTEXITCODE -ne 0 -or $sourceTree -notmatch '^[0-9a-f]{40,64}$') {
    throw 'source tree identity is unavailable'
}
& git -C $root diff --quiet $ExpectedSourceCommit $headBefore -- Cargo.lock
if ($LASTEXITCODE -ne 0) { throw 'Cargo.lock changed after the source build' }
$cargoLock = Get-RegularFile (Join-Path $root 'Cargo.lock') 10MB 'Cargo.lock'
$cargoLockDigest = (Get-FileHash -LiteralPath $cargoLock.FullName -Algorithm SHA256).
    Hash.ToLowerInvariant()

if (-not $ResumePackaging -and -not $RepairBinding) {
    [void][IO.Directory]::CreateDirectory($target)
    [void][IO.Directory]::CreateDirectory($binDirectory)
    [void][IO.Directory]::CreateDirectory($evidence)
    Write-NewUtf8 $marker (([DateTime]::UtcNow.ToString('O')) + "`n")

    $previousJobs = [Environment]::GetEnvironmentVariable('CARGO_BUILD_JOBS', 'Process')
    $previousTarget = [Environment]::GetEnvironmentVariable('CARGO_TARGET_DIR', 'Process')
    try {
        [Environment]::SetEnvironmentVariable('CARGO_BUILD_JOBS', '1', 'Process')
        [Environment]::SetEnvironmentVariable('CARGO_TARGET_DIR', $target, 'Process')
        Push-Location -LiteralPath $root
        try {
            & cargo build --locked --offline --release -p tastegeo-server --bin tastegeo-server `
                1> $stdout 2> $stderr
            $exitCode = $LASTEXITCODE
        } finally {
            Pop-Location
        }
    } finally {
        [Environment]::SetEnvironmentVariable('CARGO_BUILD_JOBS', $previousJobs, 'Process')
        [Environment]::SetEnvironmentVariable('CARGO_TARGET_DIR', $previousTarget, 'Process')
    }
    if ($exitCode -ne 0) { throw 'optimized candidate build failed' }
}

if (-not $RepairBinding) {
    $builtName = if ($IsWindows) { 'tastegeo-server.exe' } else { 'tastegeo-server' }
    $built = Get-RegularFile (Join-Path $target "release\$builtName") 1GB `
        'optimized candidate build output' $true
    Copy-Item -LiteralPath $built.FullName -Destination $binary
}
$candidate = Get-RegularFile $binary 1GB 'source-bound candidate binary'
$candidateDigest = (Get-FileHash -LiteralPath $candidate.FullName -Algorithm SHA256).
    Hash.ToLowerInvariant()

$redactedVariableNames = [Collections.Generic.HashSet[string]]::new(
    [StringComparer]::Ordinal
)
$environmentFile = Join-Path $root '.env'
if (Test-Path -LiteralPath $environmentFile -PathType Leaf) {
    foreach ($line in Get-Content -LiteralPath $environmentFile -Encoding UTF8) {
        if ($line -match '^\s*([A-Za-z_][A-Za-z0-9_]*)\s*=\s*(.*)$') {
            $variableName = $Matches[1]
            $variableValue = $Matches[2].Trim().Trim('"').Trim("'")
            if ($variableValue.Length -ge 8) {
                foreach ($logPath in @($stdout, $stderr)) {
                    $logText = [IO.File]::ReadAllText($logPath, [Text.Encoding]::UTF8)
                    if ($logText.Contains($variableValue, [StringComparison]::Ordinal)) {
                        $logText = $logText.Replace(
                            $variableValue,
                            "[REDACTED:$variableName]",
                            [StringComparison]::Ordinal
                        )
                        [IO.File]::WriteAllText(
                            $logPath,
                            $logText,
                            [Text.UTF8Encoding]::new($false)
                        )
                        [void]$redactedVariableNames.Add($variableName)
                    }
                }
            }
        }
    }
}
$stdoutDigest = (Get-FileHash -LiteralPath $stdout -Algorithm SHA256).Hash.ToLowerInvariant()
$stderrDigest = (Get-FileHash -LiteralPath $stderr -Algorithm SHA256).Hash.ToLowerInvariant()

$headAfter = Get-CleanHead
$sourceTreeAfter = (& git -C $root rev-parse "$ExpectedSourceCommit`^{tree}" 2>$null |
        Out-String).Trim()
if ($LASTEXITCODE -ne 0 -or $headAfter -cne $headBefore -or
    $sourceTreeAfter -cne $sourceTree) {
    throw 'source changed during optimized candidate build'
}

$binding = [ordered]@{
    schema_version = 1
    profile = 'exact-v0.1.3-ogc-source-bound'
    candidate_root_relative = $candidateRootRelative.Replace('\', '/')
    source_commit = $ExpectedSourceCommit
    source_tree_git_oid = $sourceTree
    cargo_lock_sha256 = $cargoLockDigest
    candidate_binary_sha256 = $candidateDigest
    candidate_binary_bytes = [long]$candidate.Length
    cargo_build_stdout_sha256 = $stdoutDigest
    cargo_build_stderr_sha256 = $stderrDigest
    redacted_environment_variable_names = @($redactedVariableNames | Sort-Object)
    build_configuration = 'release-locked-offline'
    cargo_build_jobs = 1
    build_count = 1
    source_unchanged_after_build = $true
    packaging_resumed_after_output_name_fix = [bool]($ResumePackaging -or $RepairBinding)
    binding_repaired_after_source_commit_field_fix = [bool]$RepairBinding
    official_suite_invocations = 0
    release_evidence = $false
}
Write-NewUtf8 $bindingPath ((($binding | ConvertTo-Json -Depth 6) -replace "`r", '') + "`n")

Write-Output 'OGC_FINAL_SOURCE_BOUND_BUILD=PASS'
Write-Output 'OGC_FINAL_SOURCE_BOUND_BUILD_INVOCATIONS=1'
Write-Output 'OGC_FINAL_OFFICIAL_SUITE_INVOCATIONS=0'
