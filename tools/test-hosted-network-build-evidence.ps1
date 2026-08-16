param(
    [string]$EvidenceDirectory,
    [string]$ExpectedSourceCommit,
    [switch]$SelfTest
)

$ErrorActionPreference = 'Stop'
$expectedImageDigest = 'sha256:af306cfa71d987911a781c37b59d7d67d934f49684058f96cf72079c3626bfe0'
$expectedKeys = @(
    'binary_sha256', 'build_explicit_input_count', 'build_explicit_input_trace_sha256',
    'build_tool_invocation_count', 'build_tool_trace_sha256',
    'build_tool_unique', 'build_tool_wrapper_mode', 'cargo_all_features', 'cargo_locked',
    'cargo_offline', 'exit_code',
    'elf_needed', 'image_digest', 'network_disabled', 'network_mode', 'runtime_health_passed',
    'generated_file_count', 'generated_total_bytes', 'generated_tree_sha256',
    'runtime_archive_sha256', 'runtime_ca_bundle_sha256', 'runtime_image_id',
    'runtime_network_disabled', 'runtime_non_root',
    'runtime_read_only', 'runtime_sigterm_exit_code',
    'schema_version', 'source_commit'
) | Sort-Object
$allowedElfNeeded = @(
    'ld-linux-x86-64.so.2', 'libc.so.6', 'libdl.so.2', 'libgcc_s.so.1', 'libm.so.6',
    'libpthread.so.0', 'librt.so.1'
)
$allowedBuildTools = @(
    'cc', 'gcc', 'clang', 'c++', 'g++', 'clang++', 'ar', 'llvm-ar', 'ranlib', 'nasm',
    'cmake', 'make', 'gmake', 'pkg-config', 'perl', 'python', 'python3', 'git', 'rustc'
)
$maximumEvidenceBytes = 1024L * 1024L

function Test-EvidenceJsonElementHasUniqueKeys {
    param(
        [Parameter(Mandatory)] [System.Text.Json.JsonElement]$Element,
        [int]$Depth = 0
    )

    if ($Depth -gt 32) { throw 'network-isolated build evidence JSON nesting exceeds the limit' }
    if ($Element.ValueKind -eq [System.Text.Json.JsonValueKind]::Object) {
        $names = [Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
        foreach ($property in $Element.EnumerateObject()) {
            if (-not $names.Add($property.Name)) {
                throw 'network-isolated build evidence JSON contains a duplicate object key'
            }
            Test-EvidenceJsonElementHasUniqueKeys -Element $property.Value -Depth ($Depth + 1)
        }
    } elseif ($Element.ValueKind -eq [System.Text.Json.JsonValueKind]::Array) {
        foreach ($item in $Element.EnumerateArray()) {
            Test-EvidenceJsonElementHasUniqueKeys -Element $item -Depth ($Depth + 1)
        }
    }
}

function Read-StrictEvidenceJson {
    param([Parameter(Mandatory)] [string]$Path)

    $info = Get-Item -LiteralPath $Path
    if ($info.Length -le 0 -or $info.Length -gt $maximumEvidenceBytes) {
        throw 'network-isolated build evidence size is invalid'
    }
    try {
        $bytes = [IO.File]::ReadAllBytes($Path)
        $strictUtf8 = [Text.UTF8Encoding]::new($false, $true)
        $text = $strictUtf8.GetString($bytes)
        $options = [System.Text.Json.JsonDocumentOptions]::new()
        $options.MaxDepth = 32
        $json = [System.Text.Json.JsonDocument]::Parse($text, $options)
        try {
            Test-EvidenceJsonElementHasUniqueKeys -Element $json.RootElement
        } finally {
            $json.Dispose()
        }
        $text
    } catch {
        if ($_.Exception.Message -like 'network-isolated build evidence*') { throw }
        throw 'network-isolated build evidence is not strict bounded JSON'
    }
}

function Test-NetworkBuildEvidence {
    param(
        [Parameter(Mandatory)] [string]$Directory,
        [string]$ExpectedCommit
    )

    if (-not (Test-Path -LiteralPath $Directory -PathType Container)) {
        throw 'network-isolated build evidence directory is missing'
    }
    $files = @(Get-ChildItem -LiteralPath $Directory -File)
    if ($files.Count -ne 1 -or $files[0].Name -ne 'network-isolated-build.json') {
        throw 'network-isolated build evidence must contain exactly one bounded summary'
    }
    $document = Read-StrictEvidenceJson -Path $files[0].FullName | ConvertFrom-Json
    $keys = @($document.PSObject.Properties.Name | Sort-Object)
    if (@(Compare-Object $expectedKeys $keys).Count -ne 0) {
        throw 'network-isolated build evidence keys are invalid'
    }
    if ($document.schema_version -isnot [long] -or $document.schema_version -ne 3 -or
        $document.image_digest -ne $expectedImageDigest -or
        $document.network_mode -ne 'none' -or
        $document.network_disabled -isnot [bool] -or -not $document.network_disabled -or
        $document.cargo_locked -isnot [bool] -or -not $document.cargo_locked -or
        $document.cargo_offline -isnot [bool] -or -not $document.cargo_offline -or
        $document.cargo_all_features -isnot [bool] -or -not $document.cargo_all_features -or
        $document.exit_code -isnot [long] -or $document.exit_code -ne 0 -or
        $document.source_commit -notmatch '^[a-f0-9]{40}$' -or
        $document.binary_sha256 -notmatch '^[a-f0-9]{64}$' -or
        $document.build_tool_wrapper_mode -ne 'common-tool-and-rustc' -or
        $document.build_tool_invocation_count -isnot [long] -or
        $document.build_tool_invocation_count -lt 1 -or
        $document.build_tool_invocation_count -gt 100000 -or
        $document.build_tool_trace_sha256 -notmatch '^[a-f0-9]{64}$' -or
        $document.build_explicit_input_count -isnot [long] -or
        $document.build_explicit_input_count -lt 1 -or
        $document.build_explicit_input_count -gt 100000000 -or
        $document.build_explicit_input_trace_sha256 -notmatch '^[a-f0-9]{64}$' -or
        $document.generated_file_count -isnot [long] -or
        $document.generated_file_count -lt 1 -or
        $document.generated_file_count -gt 10000 -or
        $document.generated_total_bytes -isnot [long] -or
        $document.generated_total_bytes -lt 0 -or
        $document.generated_total_bytes -gt 1073741824 -or
        $document.generated_tree_sha256 -notmatch '^[a-f0-9]{64}$' -or
        $document.runtime_archive_sha256 -notmatch '^[a-f0-9]{64}$' -or
        $document.runtime_ca_bundle_sha256 -notmatch '^[a-f0-9]{64}$' -or
        $document.runtime_image_id -notmatch '^sha256:[a-f0-9]{64}$' -or
        $document.runtime_non_root -isnot [bool] -or -not $document.runtime_non_root -or
        $document.runtime_network_disabled -isnot [bool] -or
        -not $document.runtime_network_disabled -or
        $document.runtime_read_only -isnot [bool] -or -not $document.runtime_read_only -or
        $document.runtime_health_passed -isnot [bool] -or -not $document.runtime_health_passed -or
        $document.runtime_sigterm_exit_code -isnot [long] -or
        $document.runtime_sigterm_exit_code -ne 0) {
        throw 'network-isolated build evidence contract failed'
    }
    $buildTools = @($document.build_tool_unique)
    if ($buildTools.Count -eq 0 -or $buildTools.Count -gt 32 -or
        $buildTools -notcontains 'rustc') {
        throw 'network-isolated build tool inventory is empty, unbounded, or missing rustc'
    }
    $uniqueBuildTools = @($buildTools | Sort-Object -Unique)
    if ($uniqueBuildTools.Count -ne $buildTools.Count) {
        throw 'network-isolated build tool inventory contains a duplicate'
    }
    foreach ($tool in $buildTools) {
        if ($tool -isnot [string] -or $tool -notin $allowedBuildTools) {
            throw 'network-isolated build tool is not allowed'
        }
    }
    $elfNeeded = @($document.elf_needed)
    if ($elfNeeded.Count -eq 0 -or $elfNeeded.Count -gt 16) {
        throw 'network-isolated build ELF dependency inventory is empty or unbounded'
    }
    $uniqueElfNeeded = @($elfNeeded | Sort-Object -Unique)
    if ($uniqueElfNeeded.Count -ne $elfNeeded.Count) {
        throw 'network-isolated build ELF dependency inventory contains a duplicate'
    }
    foreach ($library in $elfNeeded) {
        if ($library -isnot [string] -or
            $library -notmatch '^[a-zA-Z0-9_.+-]+\.so(?:\.[0-9]+)*$' -or
            $library -notin $allowedElfNeeded) {
            throw 'network-isolated build ELF dependency is not allowed'
        }
    }
    if (-not [string]::IsNullOrWhiteSpace($ExpectedCommit) -and
        $ExpectedCommit -notmatch '^[a-f0-9]{40}$') {
        throw 'expected source commit is invalid'
    }
    if (-not [string]::IsNullOrWhiteSpace($ExpectedCommit) -and
        $document.source_commit -ne $ExpectedCommit) {
        throw 'network-isolated build evidence belongs to another source commit'
    }
}

if ($SelfTest) {
    $temporaryRoot = Join-Path ([IO.Path]::GetTempPath()) (
        "geoserver-rs-network-build-evidence-$PID-$([guid]::NewGuid().ToString('N'))")
    try {
        New-Item -ItemType Directory -Path $temporaryRoot | Out-Null
        $summaryPath = Join-Path $temporaryRoot 'network-isolated-build.json'
        $valid = [ordered]@{
            schema_version = 3
            source_commit = '0123456789abcdef0123456789abcdef01234567'
            image_digest = $expectedImageDigest
            network_mode = 'none'
            network_disabled = $true
            cargo_locked = $true
            cargo_offline = $true
            cargo_all_features = $true
            exit_code = 0
            binary_sha256 = ('a' * 64)
            elf_needed = @('libc.so.6', 'libgcc_s.so.1', 'libm.so.6')
            build_tool_wrapper_mode = 'common-tool-and-rustc'
            build_tool_invocation_count = [long]42
            build_tool_unique = @('cc', 'ar', 'rustc')
            build_tool_trace_sha256 = ('d' * 64)
            build_explicit_input_count = [long]17
            build_explicit_input_trace_sha256 = ('f' * 64)
            generated_file_count = [long]7
            generated_total_bytes = [long]4096
            generated_tree_sha256 = ('e' * 64)
            runtime_image_id = 'sha256:' + ('b' * 64)
            runtime_archive_sha256 = ('c' * 64)
            runtime_ca_bundle_sha256 = ('1' * 64)
            runtime_non_root = $true
            runtime_network_disabled = $true
            runtime_read_only = $true
            runtime_health_passed = $true
            runtime_sigterm_exit_code = 0
        }
        $valid | ConvertTo-Json | Set-Content -LiteralPath $summaryPath -Encoding utf8NoBOM
        Test-NetworkBuildEvidence -Directory $temporaryRoot -ExpectedCommit $valid.source_commit

        $invalid = [ordered]@{} + $valid
        $invalid.elf_needed = @('libc.so.6', 'libunexpected.so.1')
        $invalid | ConvertTo-Json | Set-Content -LiteralPath $summaryPath -Encoding utf8NoBOM
        $rejected = $false
        try {
            Test-NetworkBuildEvidence -Directory $temporaryRoot
        } catch {
            $rejected = $true
        }
        if (-not $rejected) { throw 'network-isolated build evidence self-test accepted ELF mutation' }

        $invalid = [ordered]@{} + $valid
        $invalid.runtime_network_disabled = $false
        $invalid | ConvertTo-Json | Set-Content -LiteralPath $summaryPath -Encoding utf8NoBOM
        $rejected = $false
        try {
            Test-NetworkBuildEvidence -Directory $temporaryRoot
        } catch {
            $rejected = $true
        }
        if (-not $rejected) {
            throw 'network-isolated build evidence self-test accepted runtime network mutation'
        }

        $invalid = [ordered]@{} + $valid
        $invalid.runtime_archive_sha256 = 'invalid'
        $invalid | ConvertTo-Json | Set-Content -LiteralPath $summaryPath -Encoding utf8NoBOM
        $rejected = $false
        try {
            Test-NetworkBuildEvidence -Directory $temporaryRoot
        } catch {
            $rejected = $true
        }
        if (-not $rejected) {
            throw 'network-isolated build evidence self-test accepted runtime archive mutation'
        }

        $invalid = [ordered]@{} + $valid
        $invalid.runtime_ca_bundle_sha256 = 'invalid'
        $invalid | ConvertTo-Json | Set-Content -LiteralPath $summaryPath -Encoding utf8NoBOM
        $rejected = $false
        try {
            Test-NetworkBuildEvidence -Directory $temporaryRoot
        } catch {
            $rejected = $true
        }
        if (-not $rejected) {
            throw 'network-isolated build evidence self-test accepted CA bundle mutation'
        }

        $invalid = [ordered]@{} + $valid
        $invalid.build_tool_unique = @('cc', 'curl', 'rustc')
        $invalid | ConvertTo-Json | Set-Content -LiteralPath $summaryPath -Encoding utf8NoBOM
        $rejected = $false
        try {
            Test-NetworkBuildEvidence -Directory $temporaryRoot
        } catch {
            $rejected = $true
        }
        if (-not $rejected) {
            throw 'network-isolated build evidence self-test accepted build tool mutation'
        }

        $invalid = [ordered]@{} + $valid
        $invalid.generated_tree_sha256 = 'invalid'
        $invalid | ConvertTo-Json | Set-Content -LiteralPath $summaryPath -Encoding utf8NoBOM
        $rejected = $false
        try {
            Test-NetworkBuildEvidence -Directory $temporaryRoot
        } catch {
            $rejected = $true
        }
        if (-not $rejected) {
            throw 'network-isolated build evidence self-test accepted generated output mutation'
        }

        $invalid = [ordered]@{} + $valid
        $invalid.build_explicit_input_count = [long]0
        $invalid | ConvertTo-Json | Set-Content -LiteralPath $summaryPath -Encoding utf8NoBOM
        $rejected = $false
        try {
            Test-NetworkBuildEvidence -Directory $temporaryRoot
        } catch {
            $rejected = $true
        }
        if (-not $rejected) {
            throw 'network-isolated build evidence self-test accepted explicit input mutation'
        }

        $valid | ConvertTo-Json | Set-Content -LiteralPath $summaryPath -Encoding utf8NoBOM
        $validText = Get-Content -LiteralPath $summaryPath -Raw
        $duplicateText = $validText.Replace(
            '"schema_version": 3',
            '"schema_version": 3, "schema_version": 3')
        if ($duplicateText -eq $validText) {
            throw 'network-isolated build evidence self-test could not create duplicate JSON keys'
        }
        Set-Content -LiteralPath $summaryPath -Value $duplicateText -Encoding utf8NoBOM
        $rejected = $false
        try {
            Test-NetworkBuildEvidence -Directory $temporaryRoot
        } catch {
            $rejected = $true
        }
        if (-not $rejected) {
            throw 'network-isolated build evidence self-test accepted duplicate JSON keys'
        }

        $invalid = [ordered]@{} + $valid
        $invalid.schema_version = '3'
        $invalid | ConvertTo-Json | Set-Content -LiteralPath $summaryPath -Encoding utf8NoBOM
        $rejected = $false
        try {
            Test-NetworkBuildEvidence -Directory $temporaryRoot
        } catch {
            $rejected = $true
        }
        if (-not $rejected) {
            throw 'network-isolated build evidence self-test accepted numeric type drift'
        }
        Write-Output 'HOSTED_NETWORK_BUILD_EVIDENCE_SELF_TEST=PASS'
    } finally {
        if (Test-Path -LiteralPath $temporaryRoot -PathType Container) {
            Remove-Item -LiteralPath $temporaryRoot -Recurse -Force
        }
    }
    exit 0
}

if ([string]::IsNullOrWhiteSpace($EvidenceDirectory)) {
    throw 'EvidenceDirectory is required'
}
Test-NetworkBuildEvidence -Directory $EvidenceDirectory -ExpectedCommit $ExpectedSourceCommit
Write-Output 'HOSTED_NETWORK_BUILD_EVIDENCE_GATE=PASS'
