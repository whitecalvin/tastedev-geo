param([switch]$SelfTest)

$ErrorActionPreference = 'Stop'
$tracePath = Join-Path $PSScriptRoot 'hosted-build-trace.sh'
if (-not (Test-Path -LiteralPath $tracePath -PathType Leaf)) {
    throw 'manual hosted build trace implementation is missing'
}
$trace = Get-Content -LiteralPath $tracePath -Raw -Encoding UTF8
$required = @(
    'readonly MAX_INVOCATIONS=100000',
    'readonly MAX_EXPLICIT_INPUTS_PER_INVOCATION=1000',
    'readonly MAX_GENERATED_FILES=10000',
    'readonly MAX_GENERATED_TOTAL_BYTES=$((1024 * 1024 * 1024))',
    'argv_sha=$(printf ''%s\0''',
    'export RUSTC_WRAPPER=%q',
    'find "$target_root/release/build" -type f -path ''*/out/*'' -print0',
    '"wrapper_mode":"common-tool-and-rustc"'
)
foreach ($needle in $required) {
    if (-not $trace.Contains($needle, [StringComparison]::Ordinal)) {
        throw 'manual hosted build trace policy drift detected'
    }
}
if ($trace -match '(?m)printf .*"\$@".*(?:stdout|stderr)' -or
    $trace -match '(?m)generated_records.*relative.*output') {
    throw 'manual hosted build trace may retain raw arguments or generated paths'
}
$guardOutput = (& (Join-Path $PSScriptRoot 'test-github-actions-disabled.ps1') 2>&1 | Out-String)
if ($guardOutput -notmatch 'GITHUB_ACTIONS_DISABLED_POLICY_GATE=PASS') {
    throw 'manual hosted build trace must not depend on GitHub Actions'
}

if ($SelfTest) {
    $mutated = $trace.Replace('readonly MAX_INVOCATIONS=100000', 'readonly MAX_INVOCATIONS=0')
    if ($mutated -ceq $trace -or $mutated.Contains(
            'readonly MAX_INVOCATIONS=100000', [StringComparison]::Ordinal)) {
        throw 'manual hosted build trace self-test mutation failed'
    }
    Write-Output 'HOSTED_BUILD_TRACE_POLICY_SELF_TEST=PASS'
    exit 0
}
Write-Output 'HOSTED_BUILD_TRACE_POLICY_GATE=PASS'
