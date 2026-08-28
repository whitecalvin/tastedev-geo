$ErrorActionPreference = 'Stop'

$writerPath = Join-Path $PSScriptRoot 'write-differential-compatibility-component-evidence.ps1'
$writer = Get-Content -LiteralPath $writerPath -Raw -Encoding UTF8
$commonPath = Join-Path $PSScriptRoot 'differential-runner-common.ps1'
$common = Get-Content -LiteralPath $commonPath -Raw -Encoding UTF8
$required = @(
    'function Assert-HostCompatibleCandidateBinary',
    'candidate binary is not a Windows PE executable',
    'candidate binary has an invalid Windows PE header offset',
    'candidate binary has an invalid Windows PE signature',
    'candidate binary is not a Linux ELF executable',
    'differential component evidence does not support this verifier host',
    'differential component self-test accepted a foreign-host candidate binary'
)
foreach ($pattern in $required) {
    if (-not $writer.Contains($pattern, [StringComparison]::Ordinal)) {
        throw "differential candidate host-format policy omits required contract: $pattern"
    }
}
foreach ($pattern in @(
        '--manifest-path (Join-Path $script:DifferentialRunnerRoot ''Cargo.toml'')',
        '--target-dir $targetDirectory',
        "if (`$IsWindows) { 'compat-tests.exe' } else { 'compat-tests' }"
    )) {
    if (-not $common.Contains($pattern, [StringComparison]::Ordinal)) {
        throw "differential comparator CWD/host policy omits required contract: $pattern"
    }
}

$snapshotIndex = $writer.IndexOf(
    '$candidateBinary = Get-RegularSnapshot', [StringComparison]::Ordinal)
$hostFormatIndex = $writer.IndexOf(
    'Assert-HostCompatibleCandidateBinary $candidateBinary.Path', [StringComparison]::Ordinal)
$environmentIndex = $writer.IndexOf(
    '$previousBinaryPath = [Environment]::GetEnvironmentVariable', [StringComparison]::Ordinal)
if ($snapshotIndex -lt 0 -or $hostFormatIndex -le $snapshotIndex -or
    $environmentIndex -le $hostFormatIndex) {
    throw 'candidate host-format validation does not precede live differential environment setup'
}

$output = (& $writerPath -SelfTest 2>&1 | Out-String)
if ($LASTEXITCODE -ne 0 -or
    $output -notmatch 'DIFFERENTIAL_COMPONENT_EVIDENCE_SELF_TEST=PASS') {
    throw 'differential candidate host-format behavior self-test failed'
}

Write-Output 'DIFFERENTIAL_CANDIDATE_HOST_FORMAT_POLICY_GATE=PASS'
