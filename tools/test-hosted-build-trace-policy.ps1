param([switch]$SelfTest)

$ErrorActionPreference = 'Stop'
$rust = Split-Path -Parent $PSScriptRoot
$workflowPath = Join-Path $rust '.github\workflows\ci.yml'
$tracePath = Join-Path $PSScriptRoot 'hosted-build-trace.sh'

function Test-HostedBuildTracePolicy {
    param([Parameter(Mandatory)] [string]$WorkflowContent)

    $jobMatch = [regex]::Match(
        $WorkflowContent,
        '(?ms)^  network-isolated-build:\r?\n(?<job>.*?)(?=^  [a-zA-Z0-9_-]+:\r?$)')
    if (-not $jobMatch.Success) { throw 'network-isolated build job is missing' }
    $job = $jobMatch.Groups['job'].Value
    $required = @(
        '(?m)^            --network none \\(?:\r)?$',
        '(?m)^            -v "\$PWD:/workspace:ro" \\(?:\r)?$',
        'bash /workspace/tools/hosted-build-trace\.sh prepare /build-target/build-trace;',
        'source /build-target/build-trace/env\.sh;',
        'cargo build --workspace --all-features --release --locked --offline;',
        'bash /workspace/tools/hosted-build-trace\.sh summarize /build-target/build-trace /build-target /build-target/build-trace-summary\.json',
        '(?m)^          test -f target/network-isolated-target/build-trace-summary\.json\r?$',
        '\{schema_version:3,source_commit:',
        'runtime_ca_bundle_sha256:\$runtime_ca_bundle_sha256',
        'build_tool_wrapper_mode:"common-tool-and-rustc"',
        'build_tool_invocation_count:\$tool_invocation_count',
        'build_tool_unique:\$tool_unique',
        'build_tool_trace_sha256:\$tool_trace_sha256',
        'build_explicit_input_count:\$explicit_input_count',
        'build_explicit_input_trace_sha256:\$explicit_input_trace_sha256',
        'generated_file_count:\$generated_file_count',
        'generated_total_bytes:\$generated_total_bytes',
        'generated_tree_sha256:\$generated_tree_sha256',
        'HOSTED_EVIDENCE_UNEXPECTED_ELF_NEEDED=%s',
        'ca_bundle_sha256=\$\(sha256sum target/oci-context/ca-certificates\.crt',
        'test "\$\(sha256sum target/oci-context/ca-certificates\.crt .*" = "\$RUNTIME_CA_BUNDLE_SHA256"'
    )
    foreach ($pattern in $required) {
        if ($job -notmatch $pattern) { throw 'hosted build trace workflow policy drift detected' }
    }
    if (@([regex]::Matches($job, 'hosted-build-trace\.sh prepare')).Count -ne 1 -or
        @([regex]::Matches($job, 'hosted-build-trace\.sh summarize')).Count -ne 1) {
        throw 'hosted build trace command cardinality changed'
    }
}

if (-not (Test-Path -LiteralPath $workflowPath -PathType Leaf) -or
    -not (Test-Path -LiteralPath $tracePath -PathType Leaf)) {
    throw 'hosted build trace policy input is missing'
}
$trace = Get-Content -LiteralPath $tracePath -Raw
$traceRequired = @(
    "readonly MAX_INVOCATIONS=100000",
    "readonly MAX_EXPLICIT_INPUTS_PER_INVOCATION=1000",
    "readonly MAX_EXPLICIT_INPUT_BYTES=`$((64 * 1024 * 1024))",
    "readonly MAX_GENERATED_FILES=10000",
    "readonly MAX_GENERATED_FILE_BYTES=`$((64 * 1024 * 1024))",
    "readonly MAX_GENERATED_TOTAL_BYTES=`$((1024 * 1024 * 1024))",
    'argv_sha=$(printf ''%s\0''',
    'printf ''#!/usr/bin/env bash\ntrace_root=%q\n'' "$trace_root" > "$trace_root/rustc-wrapper"',
    '<<''RUSTC_WRAPPER''',
    'if [[ "$real" != /* ]]; then',
    'export RUSTC_WRAPPER=%q',
    'real=$(command -v -- rustc)',
    'find "$target_root/release/build" -type f -path ''*/out/*'' -print0',
    '(( status <= 255 )) || fail',
    'chmod 0444 "$output"',
    '"wrapper_mode":"common-tool-and-rustc"'
)
foreach ($needle in $traceRequired) {
    if (-not $trace.Contains($needle, [StringComparison]::Ordinal)) {
        throw 'hosted build trace implementation policy drift detected'
    }
}
if ($trace.Contains('"$trace_root/wrappers/rustc"', [StringComparison]::Ordinal)) {
    throw 'hosted rustc wrapper must not shadow rustc on PATH'
}
if ($trace.Contains('\\"\\$real\\"', [StringComparison]::Ordinal)) {
    throw 'hosted rustc wrapper must not emit escaped quote characters'
}
if ($trace -match '(?m)printf .*"\$@".*(?:stdout|stderr)' -or
    $trace -match '(?m)generated_records.*relative.*output') {
    throw 'hosted build trace may retain raw arguments or generated paths'
}

$workflow = Get-Content -LiteralPath $workflowPath -Raw
Test-HostedBuildTracePolicy -WorkflowContent $workflow

if ($SelfTest) {
    $lfWorkflow = $workflow.Replace("`r`n", "`n")
    $crlfWorkflow = $lfWorkflow.Replace("`n", "`r`n")
    Test-HostedBuildTracePolicy -WorkflowContent $lfWorkflow
    Test-HostedBuildTracePolicy -WorkflowContent $crlfWorkflow

    $mutated = $workflow.Replace(
        'bash /workspace/tools/hosted-build-trace.sh summarize /build-target/build-trace /build-target /build-target/build-trace-summary.json',
        'true')
    $rejected = $false
    try {
        Test-HostedBuildTracePolicy -WorkflowContent $mutated
    } catch {
        $rejected = $true
    }
    if (-not $rejected) { throw 'hosted build trace policy self-test accepted trace removal' }

    $mutatedCaBinding = $workflow.Replace(
        'runtime_ca_bundle_sha256:$runtime_ca_bundle_sha256',
        'runtime_ca_bundle_sha256:"omitted"')
    $rejected = $false
    try {
        Test-HostedBuildTracePolicy -WorkflowContent $mutatedCaBinding
    } catch {
        $rejected = $true
    }
    if (-not $rejected) {
        throw 'hosted build trace policy self-test accepted CA evidence removal'
    }
    Write-Output 'HOSTED_BUILD_TRACE_POLICY_SELF_TEST=PASS'
    exit 0
}

Write-Output 'HOSTED_BUILD_TRACE_POLICY_GATE=PASS'
