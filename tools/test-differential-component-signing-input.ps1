param(
    [Parameter(Mandatory)] [string]$ComponentDirectory,
    [Parameter(Mandatory)] [string]$ExpectedReportSha256,
    [Parameter(Mandatory)] [string]$ExpectedSourceRevision,
    [string]$ExpectedCandidateImageDigest,
    [string]$ExpectedCandidateBinaryDigest,
    [string]$PolicyRoot = (Split-Path -Parent $PSScriptRoot)
)

$ErrorActionPreference = 'Stop'
$maximumJsonBytes = 16MB
$requiredChecks = @(
    'same-identity', 'postgis-results', 'cancellation-timeout', 'core-services',
    'known-differences'
)
$zero40 = '0' * 40
$zero64 = '0' * 64

function Get-RegularFileSnapshot {
    param(
        [Parameter(Mandatory)] [string]$Path,
        [Parameter(Mandatory)] [long]$MaximumBytes,
        [Parameter(Mandatory)] [string]$Kind
    )

    if (-not (Test-Path -LiteralPath $Path -PathType Leaf)) { throw "$Kind is missing" }
    $item = Get-Item -LiteralPath $Path -Force
    if ($item.PSIsContainer -or
        ($item.Attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0 -or
        $item.Length -lt 2 -or $item.Length -gt $MaximumBytes) {
        throw "$Kind must be a bounded regular file"
    }
    [pscustomobject]@{
        Path = $item.FullName
        Length = [long]$item.Length
        Digest = (Get-FileHash -LiteralPath $item.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
    }
}

function Assert-SnapshotUnchanged {
    param([Parameter(Mandatory)] $Snapshot, [Parameter(Mandatory)] [string]$Kind)
    $current = Get-RegularFileSnapshot $Snapshot.Path $maximumJsonBytes $Kind
    if ($current.Length -ne $Snapshot.Length -or $current.Digest -cne $Snapshot.Digest) {
        throw "$Kind changed during signing-input validation"
    }
}

function Read-StrictJson {
    param([Parameter(Mandatory)] $Snapshot, [Parameter(Mandatory)] [string]$Kind)

    $bytes = [IO.File]::ReadAllBytes($Snapshot.Path)
    try {
        if ($bytes.Length -ge 3 -and $bytes[0] -eq 0xef -and $bytes[1] -eq 0xbb -and
            $bytes[2] -eq 0xbf) {
            throw "$Kind must be UTF-8 without a byte-order mark"
        }
        $text = [Text.UTF8Encoding]::new($false, $true).GetString($bytes)
        return [System.Text.Json.JsonDocument]::Parse($text)
    } finally {
        [Array]::Clear($bytes, 0, $bytes.Length)
    }
}

function Assert-NoDuplicateProperties {
    param(
        [Parameter(Mandatory)] [System.Text.Json.JsonElement]$Element,
        [Parameter(Mandatory)] [string]$Context,
        [int]$Depth = 0
    )

    if ($Depth -gt 32) { throw "$Context exceeds the JSON depth limit" }
    if ($Element.ValueKind -eq [System.Text.Json.JsonValueKind]::Object) {
        $seen = [Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
        foreach ($property in $Element.EnumerateObject()) {
            if (-not $seen.Add($property.Name)) { throw "$Context contains a duplicate property" }
            Assert-NoDuplicateProperties $property.Value "$Context.$($property.Name)" ($Depth + 1)
        }
    } elseif ($Element.ValueKind -eq [System.Text.Json.JsonValueKind]::Array) {
        $index = 0
        foreach ($item in $Element.EnumerateArray()) {
            Assert-NoDuplicateProperties $item "$Context[$index]" ($Depth + 1)
            $index++
        }
    }
}

function Assert-ExactProperties {
    param(
        [Parameter(Mandatory)] [System.Text.Json.JsonElement]$Element,
        [Parameter(Mandatory)] [string[]]$Expected,
        [Parameter(Mandatory)] [string]$Context
    )

    if ($Element.ValueKind -ne [System.Text.Json.JsonValueKind]::Object) {
        throw "$Context must be a JSON object"
    }
    $actual = @($Element.EnumerateObject() | ForEach-Object Name)
    if ($actual.Count -ne $Expected.Count) { throw "$Context property count is invalid" }
    foreach ($name in $Expected) {
        if ($actual -cnotcontains $name) { throw "$Context is missing property: $name" }
    }
}

function Get-RequiredString {
    param(
        [Parameter(Mandatory)] [System.Text.Json.JsonElement]$Element,
        [Parameter(Mandatory)] [string]$Name,
        [Parameter(Mandatory)] [string]$Pattern,
        [Parameter(Mandatory)] [string]$Context
    )

    $property = $Element.GetProperty($Name)
    if ($property.ValueKind -ne [System.Text.Json.JsonValueKind]::String) {
        throw "$Context.$Name must be a string"
    }
    $value = $property.GetString()
    if ($value -cnotmatch $Pattern) { throw "$Context.$Name has an invalid value" }
    return $value
}

function Get-RequiredInt {
    param(
        [Parameter(Mandatory)] [System.Text.Json.JsonElement]$Element,
        [Parameter(Mandatory)] [string]$Name,
        [Parameter(Mandatory)] [string]$Context
    )

    $property = $Element.GetProperty($Name)
    $value = 0
    if ($property.ValueKind -ne [System.Text.Json.JsonValueKind]::Number -or
        -not $property.TryGetInt32([ref]$value)) {
        throw "$Context.$Name must be an integer"
    }
    return $value
}

if ($ExpectedReportSha256 -cnotmatch '^[0-9a-f]{64}$') {
    throw 'ExpectedReportSha256 must be a lowercase SHA-256 value without a prefix'
}
if ($ExpectedSourceRevision -cnotmatch '^[0-9a-f]{40}$' -or
    $ExpectedSourceRevision -ceq $zero40) {
    throw 'ExpectedSourceRevision must be a non-placeholder lowercase commit ID'
}
$imageBindingPresent = -not [string]::IsNullOrWhiteSpace($ExpectedCandidateImageDigest)
$binaryBindingPresent = -not [string]::IsNullOrWhiteSpace($ExpectedCandidateBinaryDigest)
if ($imageBindingPresent -eq $binaryBindingPresent) {
    throw 'exactly one non-placeholder candidate SHA-256 digest is required'
}
$candidateField = if ([string]::IsNullOrWhiteSpace($ExpectedCandidateBinaryDigest)) {
    'candidate_image_digest'
} else {
    'candidate_binary_digest'
}
$expectedCandidateDigest = if ($imageBindingPresent) {
    $ExpectedCandidateImageDigest
} else {
    $ExpectedCandidateBinaryDigest
}
if ($expectedCandidateDigest -cnotmatch '^sha256:[0-9a-f]{64}$' -or
    $expectedCandidateDigest -ceq "sha256:$zero64") {
    throw 'exactly one non-placeholder candidate SHA-256 digest is required'
}

$component = Get-Item -LiteralPath $ComponentDirectory -Force
if (-not $component.PSIsContainer -or
    ($component.Attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0) {
    throw 'The differential component input must be a regular directory'
}
$componentRoot = $component.FullName.TrimEnd(
    [IO.Path]::DirectorySeparatorChar,
    [IO.Path]::AltDirectorySeparatorChar)
$expectedFiles = @(
    'differential-compatibility-input.json',
    'differential-compatibility-report.json'
) + @($requiredChecks | ForEach-Object { "artifacts/$_.json" })
$observedFiles = @()
foreach ($entry in @(Get-ChildItem -LiteralPath $componentRoot -Recurse -Force)) {
    if (($entry.Attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0) {
        throw 'The differential component input contains a linked entry'
    }
    if (-not $entry.PSIsContainer) {
        $relative = [IO.Path]::GetRelativePath($componentRoot, $entry.FullName).Replace('\', '/')
        if ($relative.StartsWith('../', [StringComparison]::Ordinal) -or
            $relative.Contains('/../', [StringComparison]::Ordinal)) {
            throw 'The differential component input escapes its root'
        }
        $observedFiles += $relative
    }
}
if (@(Compare-Object @($observedFiles | Sort-Object) @($expectedFiles | Sort-Object) `
            -SyncWindow 0).Count -ne 0) {
    throw 'The differential component input inventory is not exact'
}

$snapshots = @{}
foreach ($relative in $expectedFiles) {
    $nativeRelative = $relative.Replace('/', [IO.Path]::DirectorySeparatorChar)
    $snapshots[$relative] = Get-RegularFileSnapshot `
        (Join-Path $componentRoot $nativeRelative) $maximumJsonBytes `
        "differential component file $relative"
}
$reportSnapshot = $snapshots['differential-compatibility-report.json']
if ($reportSnapshot.Digest -cne $ExpectedReportSha256) {
    throw 'The differential component report digest does not match the approved digest'
}
$policySnapshot = Get-RegularFileSnapshot `
    (Join-Path $PolicyRoot 'docs\release-component-policy.json') 1MB `
    'release component policy'

$policyDocument = Read-StrictJson $policySnapshot 'release component policy'
$inputDocument = Read-StrictJson $snapshots['differential-compatibility-input.json'] `
    'differential component input'
$reportDocument = Read-StrictJson $reportSnapshot 'differential component report'
$artifactDocuments = @{}
try {
    $policyElement = $policyDocument.RootElement
    Assert-NoDuplicateProperties $policyElement 'policy'
    Assert-ExactProperties $policyElement @('schema_version', 'policy_revision', 'components') 'policy'
    if ((Get-RequiredInt $policyElement 'schema_version' 'policy') -ne 1 -or
        (Get-RequiredString $policyElement 'policy_revision' `
            '^core-release-components-v1$' 'policy') -cne 'core-release-components-v1') {
        throw 'The release component policy identity is invalid'
    }
    $components = $policyElement.GetProperty('components')
    if ($components.ValueKind -ne [System.Text.Json.JsonValueKind]::Array -or
        $components.GetArrayLength() -ne 9) {
        throw 'The release component policy component cardinality is invalid'
    }
    $differentialPolicy = $null
    $componentIds = [Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
    foreach ($policyComponent in $components.EnumerateArray()) {
        Assert-ExactProperties $policyComponent @('id', 'required_checks') 'policy.component'
        $id = Get-RequiredString $policyComponent 'id' '^[a-z0-9][a-z0-9-]{0,63}$' `
            'policy.component'
        if (-not $componentIds.Add($id)) { throw 'The release component policy contains a duplicate ID' }
        if ($id -ceq 'differential-compatibility') { $differentialPolicy = $policyComponent }
    }
    if ($null -eq $differentialPolicy) {
        throw 'The release component policy omits differential compatibility'
    }
    $policyChecks = $differentialPolicy.GetProperty('required_checks')
    $observedPolicyChecks = @($policyChecks.EnumerateArray() | ForEach-Object {
            if ($_.ValueKind -ne [System.Text.Json.JsonValueKind]::String) {
                throw 'The differential policy check ID must be a string'
            }
            $_.GetString()
        })
    if (@(Compare-Object $observedPolicyChecks $requiredChecks -SyncWindow 0).Count -ne 0) {
        throw 'The differential check policy differs from the fixed signer contract'
    }

    $inputRoot = $inputDocument.RootElement
    Assert-NoDuplicateProperties $inputRoot 'input'
    Assert-ExactProperties $inputRoot @(
        'schema_version', 'component_id', 'source_revision', $candidateField, 'checks'
    ) 'input'
    if ((Get-RequiredInt $inputRoot 'schema_version' 'input') -ne 1 -or
        (Get-RequiredString $inputRoot 'component_id' '^differential-compatibility$' 'input') `
            -cne 'differential-compatibility' -or
        (Get-RequiredString $inputRoot 'source_revision' '^[0-9a-f]{40}$' 'input') `
            -cne $ExpectedSourceRevision -or
        (Get-RequiredString $inputRoot $candidateField '^sha256:[0-9a-f]{64}$' 'input') `
            -cne $expectedCandidateDigest) {
        throw 'The differential component input identity is invalid'
    }

    $reportRoot = $reportDocument.RootElement
    Assert-NoDuplicateProperties $reportRoot 'report'
    Assert-ExactProperties $reportRoot @(
        'schema_version', 'component_id', 'decision', 'source_revision',
        $candidateField, 'policy_revision', 'policy_digest', 'check_count', 'checks'
    ) 'report'
    if ((Get-RequiredInt $reportRoot 'schema_version' 'report') -ne 1 -or
        (Get-RequiredString $reportRoot 'component_id' '^differential-compatibility$' 'report') `
            -cne 'differential-compatibility' -or
        (Get-RequiredString $reportRoot 'decision' '^pass$' 'report') -cne 'pass' -or
        (Get-RequiredString $reportRoot 'source_revision' '^[0-9a-f]{40}$' 'report') `
            -cne $ExpectedSourceRevision -or
        (Get-RequiredString $reportRoot $candidateField '^sha256:[0-9a-f]{64}$' `
            'report') -cne $expectedCandidateDigest -or
        (Get-RequiredString $reportRoot 'policy_revision' '^core-release-components-v1$' `
            'report') -cne 'core-release-components-v1' -or
        (Get-RequiredString $reportRoot 'policy_digest' '^sha256:[0-9a-f]{64}$' 'report') `
            -cne "sha256:$($policySnapshot.Digest)" -or
        (Get-RequiredInt $reportRoot 'check_count' 'report') -ne $requiredChecks.Count) {
        throw 'The differential component report identity or decision is invalid'
    }

    $inputChecks = $inputRoot.GetProperty('checks')
    $reportChecks = $reportRoot.GetProperty('checks')
    if ($inputChecks.ValueKind -ne [System.Text.Json.JsonValueKind]::Array -or
        $reportChecks.ValueKind -ne [System.Text.Json.JsonValueKind]::Array -or
        $inputChecks.GetArrayLength() -ne $requiredChecks.Count -or
        $reportChecks.GetArrayLength() -ne $requiredChecks.Count) {
        throw 'The differential component check cardinality is invalid'
    }
    $digests = [Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
    for ($index = 0; $index -lt $requiredChecks.Count; $index++) {
        $checkId = $requiredChecks[$index]
        $inputCheck = $inputChecks[$index]
        $reportCheck = $reportChecks[$index]
        Assert-ExactProperties $inputCheck @('id', 'decision', 'evidence_digest', 'relative_path') `
            "input.check[$index]"
        Assert-ExactProperties $reportCheck @('id', 'evidence_digest') "report.check[$index]"
        $inputId = Get-RequiredString $inputCheck 'id' '^[a-z0-9][a-z0-9-]{0,63}$' `
            "input.check[$index]"
        $reportId = Get-RequiredString $reportCheck 'id' '^[a-z0-9][a-z0-9-]{0,63}$' `
            "report.check[$index]"
        $inputDigest = Get-RequiredString $inputCheck 'evidence_digest' '^sha256:[0-9a-f]{64}$' `
            "input.check[$index]"
        $reportDigest = Get-RequiredString $reportCheck 'evidence_digest' '^sha256:[0-9a-f]{64}$' `
            "report.check[$index]"
        $relativePath = Get-RequiredString $inputCheck 'relative_path' `
            '^[a-z0-9][a-z0-9-]{0,63}\.json$' "input.check[$index]"
        if ($inputId -cne $checkId -or $reportId -cne $checkId -or
            (Get-RequiredString $inputCheck 'decision' '^pass$' "input.check[$index]") -cne 'pass' -or
            $relativePath -cne "$checkId.json" -or $inputDigest -cne $reportDigest -or
            -not $digests.Add($inputDigest) -or $inputDigest -ceq "sha256:$zero64") {
            throw 'The differential component check binding is invalid'
        }
        $artifactRelative = "artifacts/$checkId.json"
        if ($inputDigest -cne "sha256:$($snapshots[$artifactRelative].Digest)") {
            throw 'The differential component artifact digest is invalid'
        }
        $artifactDocument = Read-StrictJson $snapshots[$artifactRelative] `
            "differential component artifact $checkId"
        $artifactDocuments[$checkId] = $artifactDocument
        $artifactRoot = $artifactDocument.RootElement
        Assert-NoDuplicateProperties $artifactRoot "artifact.$checkId"
        if ((Get-RequiredInt $artifactRoot 'schema_version' "artifact.$checkId") -ne 1 -or
            (Get-RequiredString $artifactRoot 'check_id' '^[a-z0-9][a-z0-9-]{0,63}$' `
                "artifact.$checkId") -cne $checkId -or
            (Get-RequiredString $artifactRoot 'decision' '^pass$' "artifact.$checkId") -cne 'pass' -or
            (Get-RequiredString $artifactRoot 'source_revision' '^[0-9a-f]{40}$' `
                "artifact.$checkId") -cne $ExpectedSourceRevision -or
            (Get-RequiredString $artifactRoot $candidateField '^sha256:[0-9a-f]{64}$' `
                "artifact.$checkId") -cne $expectedCandidateDigest) {
            throw 'The differential component artifact identity is invalid'
        }
    }
} finally {
    foreach ($document in $artifactDocuments.Values) { $document.Dispose() }
    $reportDocument.Dispose()
    $inputDocument.Dispose()
    $policyDocument.Dispose()
}

foreach ($relative in $expectedFiles) {
    Assert-SnapshotUnchanged $snapshots[$relative] "differential component file $relative"
}
Assert-SnapshotUnchanged $policySnapshot 'release component policy'

Write-Output "DIFFERENTIAL_COMPONENT_SIGNING_INPUT_FILE_COUNT=$($expectedFiles.Count)"
Write-Output "DIFFERENTIAL_COMPONENT_SIGNING_INPUT_CHECK_COUNT=$($requiredChecks.Count)"
Write-Output 'DIFFERENTIAL_COMPONENT_SIGNING_INPUT_GATE=PASS'
