param(
    [string]$PolicyPath = (Join-Path $PSScriptRoot '..\docs\known-differences-policy.json'),
    [string]$MatrixPath = (Join-Path $PSScriptRoot '..\docs\differential-compatibility-matrix.json'),
    [switch]$RequireReleaseEvidence,
    [switch]$SelfTest
)

$ErrorActionPreference = 'Stop'
$maximumBytes = 1MB

function Read-StrictJson {
    param([string]$Path, [string]$Label)
    $item = Get-Item -LiteralPath $Path -Force -ErrorAction Stop
    if ($item.PSIsContainer -or $null -ne $item.LinkType -or $item.Length -le 0 -or
        $item.Length -gt $maximumBytes) { throw "$Label is not a bounded regular file" }
    $bytes = [IO.File]::ReadAllBytes($item.FullName)
    $stream = [IO.MemoryStream]::new($bytes, $false)
    $document = $null
    try {
        $options = [System.Text.Json.JsonDocumentOptions]::new()
        $options.MaxDepth = 16
        $document = [System.Text.Json.JsonDocument]::Parse($stream, $options)
        $seen = [Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
        function Assert-UniqueKeys([System.Text.Json.JsonElement]$Element, [int]$Depth) {
            if ($Depth -gt 16) { throw "$Label exceeds the JSON depth policy" }
            if ($Element.ValueKind -eq [System.Text.Json.JsonValueKind]::Object) {
                $local = [Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
                foreach ($property in $Element.EnumerateObject()) {
                    if (-not $local.Add($property.Name)) { throw "$Label contains a duplicate key" }
                    Assert-UniqueKeys $property.Value ($Depth + 1)
                }
            } elseif ($Element.ValueKind -eq [System.Text.Json.JsonValueKind]::Array) {
                foreach ($entry in $Element.EnumerateArray()) { Assert-UniqueKeys $entry ($Depth + 1) }
            }
        }
        Assert-UniqueKeys $document.RootElement 0
        $text = [Text.UTF8Encoding]::new($false, $true).GetString($bytes)
        return $text | ConvertFrom-Json -Depth 16
    } catch {
        throw "$Label is not strict JSON"
    } finally {
        if ($null -ne $document) { $document.Dispose() }
        $stream.Dispose()
        [Array]::Clear($bytes, 0, $bytes.Length)
    }
}

function Assert-ExactProperties($Value, [string[]]$Expected, [string]$Label) {
    $actual = @($Value.PSObject.Properties.Name | Sort-Object)
    $wanted = @($Expected | Sort-Object)
    if (@(Compare-Object $actual $wanted -SyncWindow 0).Count -ne 0) {
        throw "$Label properties are invalid"
    }
}

function Test-Policy([string]$Policy, [string]$Matrix, [bool]$ReleaseRequired) {
    $document = Read-StrictJson $Policy 'known-differences policy'
    $matrixDocument = Read-StrictJson $Matrix 'differential matrix'
    Assert-ExactProperties $document @('schema_version', 'profile', 'approved', 'pending', 'resolved') `
        'known-differences policy'
    if ($document.schema_version -ne 1 -or [string]$document.profile -cne 'core-required') {
        throw 'known-differences policy identity is invalid'
    }
    $matrixCases = @{}
    foreach ($case in @($matrixDocument.cases)) { $matrixCases[[string]$case.id] = $case }
    $allIds = [Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
    foreach ($entry in @($document.approved)) {
        Assert-ExactProperties $entry @('id', 'owner', 'evidence', 'expires_on') 'approved difference'
        if ([string]$entry.id -notmatch '^DIFF-[0-9]{3}$' -or
            [string]::IsNullOrWhiteSpace([string]$entry.owner) -or
            [string]::IsNullOrWhiteSpace([string]$entry.evidence) -or
            [string]$entry.expires_on -notmatch '^20[0-9]{2}-[0-9]{2}-[0-9]{2}$' -or
            $null -eq $matrixCases[[string]$entry.id] -or
            -not $allIds.Add([string]$entry.id)) { throw 'approved difference is invalid' }
        $expiry = [datetime]::MinValue
        if (-not [datetime]::TryParseExact([string]$entry.expires_on, 'yyyy-MM-dd',
                [Globalization.CultureInfo]::InvariantCulture,
                [Globalization.DateTimeStyles]::None, [ref]$expiry) -or
            $expiry.Date -lt [datetime]::UtcNow.Date) { throw 'approved difference is expired' }
    }
    foreach ($entry in @($document.pending)) {
        Assert-ExactProperties $entry @('id', 'evidence') 'pending difference'
        if ([string]$entry.id -notmatch '^DIFF-[0-9]{3}$' -or
            [string]::IsNullOrWhiteSpace([string]$entry.evidence) -or
            $null -eq $matrixCases[[string]$entry.id] -or
            -not $allIds.Add([string]$entry.id)) { throw 'pending difference is invalid' }
    }
    foreach ($entry in @($document.resolved)) {
        Assert-ExactProperties $entry @('id', 'evidence_case') 'resolved difference'
        $id = [string]$entry.id
        $caseId = [string]$entry.evidence_case
        if ($id -notmatch '^DIFF-[0-9]{3}$' -or $caseId -cne $id -or
            -not $allIds.Add($id) -or $null -eq $matrixCases[$caseId] -or
            [string]$matrixCases[$caseId].status -cne 'automated-live') {
            throw 'resolved difference is not bound to a passing live matrix case'
        }
    }
    $approvedCount = @($document.approved).Count
    $pendingCount = @($document.pending).Count
    if ($ReleaseRequired -and $pendingCount -ne 0) {
        throw 'release evidence contains pending differences'
    }
    [pscustomobject]@{
        Approved = $approvedCount
        Pending = $pendingCount
        Resolved = @($document.resolved | ForEach-Object { [string]$_.id } | Sort-Object)
    }
}

if ($SelfTest) {
    $root = Join-Path ([IO.Path]::GetTempPath()) `
        ("tastegeo-known-difference-{0}-{1}" -f $PID, [guid]::NewGuid().ToString('N'))
    [IO.Directory]::CreateDirectory($root) | Out-Null
    try {
        $valid = Join-Path $root 'valid.json'
        Copy-Item -LiteralPath $PolicyPath -Destination $valid
        $result = Test-Policy $valid $MatrixPath $true
        if ($result.Approved -ne 0 -or $result.Pending -ne 0 -or $result.Resolved.Count -ne 2) {
            throw 'known-differences self-test valid result is incorrect'
        }
        $pending = Get-Content -LiteralPath $valid -Raw | ConvertFrom-Json -Depth 16
        $pending.pending = @([ordered]@{ id = 'DIFF-001'; evidence = 'operator decision pending' })
        $pendingPath = Join-Path $root 'pending.json'
        [IO.File]::WriteAllText($pendingPath, ($pending | ConvertTo-Json -Depth 16),
            [Text.UTF8Encoding]::new($false))
        $rejected = $false
        try { Test-Policy $pendingPath $MatrixPath $true | Out-Null } catch { $rejected = $true }
        if (-not $rejected) { throw 'known-differences self-test accepted pending release evidence' }
        $expired = Get-Content -LiteralPath $valid -Raw | ConvertFrom-Json -Depth 16
        $expired.approved = @([ordered]@{
                id = 'DIFF-001'; owner = 'test-owner'; evidence = 'test-evidence'
                expires_on = '2000-01-01'
            })
        $expiredPath = Join-Path $root 'expired.json'
        [IO.File]::WriteAllText($expiredPath, ($expired | ConvertTo-Json -Depth 16),
            [Text.UTF8Encoding]::new($false))
        $expiredRejected = $false
        try { Test-Policy $expiredPath $MatrixPath $true | Out-Null } catch { $expiredRejected = $true }
        if (-not $expiredRejected) { throw 'known-differences self-test accepted an expired approval' }
    } finally {
        if ([IO.Directory]::Exists($root)) { [IO.Directory]::Delete($root, $true) }
    }
    Write-Output 'KNOWN_DIFFERENCES_POLICY_SELF_TEST=PASS'
    exit 0
}

$result = Test-Policy $PolicyPath $MatrixPath $RequireReleaseEvidence.IsPresent
Write-Output "KNOWN_DIFFERENCES_APPROVED=$($result.Approved)"
Write-Output "KNOWN_DIFFERENCES_PENDING=$($result.Pending)"
Write-Output "KNOWN_DIFFERENCES_RESOLVED=$($result.Resolved.Count)"
if ($result.Pending -eq 0) {
    Write-Output 'KNOWN_DIFFERENCES_POLICY_GATE=PASS'
} else {
    Write-Output 'KNOWN_DIFFERENCES_POLICY_GATE=HOLD'
}
