param(
    [ValidateSet('ets-wms11', 'ets-wms13', 'ets-wfs10', 'ets-wfs11',
        'ets-wfs20', 'ets-wmts10', 'ets-wcs10')]
    [string]$SuiteId,
    [ValidateSet('reference', 'candidate')]
    [string]$Target,
    [string]$CandidateBinary,
    [string]$SourcePreparationDirectory,
    [string]$OutputDirectory,
    [string]$EnvFile,
    [string]$CandidateAttemptDirectory,
    [string]$CandidateDataDirectory,
    [switch]$AuthenticatedForwarding,
    [string]$CandidateHistoryPath,
    [string]$CandidateTileCacheDirectory,
    [string]$CandidateStatePath,
    [ValidatePattern('^[A-Za-z_][A-Za-z0-9_]{0,62}$')]
    [string]$CandidateLockSchema = 'tastegeo_wfs_lock',
    [ValidatePattern('^[A-Za-z_][A-Za-z0-9_]{0,62}$')]
    [string]$CandidateLockPrefix = 'wfs',
    [switch]$Wfs202ExecutionProfile,
    [switch]$PrebuiltCandidate,
    [ValidateRange(5, 120)] [int]$StartupTimeoutSeconds = 30,
    [switch]$SelfTest
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

if ($Wfs202ExecutionProfile -and ($SuiteId -ne 'ets-wfs20' -or $Target -ne 'candidate')) {
    throw 'WFS 2.0.2 execution profile is restricted to the candidate WFS 2.0 suite'
}
if ($PrebuiltCandidate -and $Target -ne 'candidate') {
    throw 'prebuilt candidate mode is restricted to candidate execution'
}

$rust = Split-Path -Parent $PSScriptRoot
$project = Split-Path -Parent $rust
$policyPath = Join-Path $rust 'docs\ogc-cite-console-execution-policy.json'
$suitePolicyPath = Join-Path $rust 'docs\ogc-cite-suite-policy.json'
$ownedEnvironmentPath = Join-Path $PSScriptRoot 'owned-candidate-environment.ps1'
$forwarderPath = Join-Path $PSScriptRoot 'invoke-ogc-cite-auth-forwarder.ps1'
. $ownedEnvironmentPath

function Get-StrictJson([string]$Path, [string]$Kind) {
    if (-not (Test-Path -LiteralPath $Path -PathType Leaf)) { throw "$Kind is missing" }
    $item = Get-Item -LiteralPath $Path -Force
    if ($item.LinkType -or $item.Length -le 0 -or $item.Length -gt 1MB) {
        throw "$Kind is invalid"
    }
    Get-Content -LiteralPath $item.FullName -Raw -Encoding UTF8 |
        ConvertFrom-Json -Depth 16
}

function Get-EffectiveTargetVersion(
    [object]$Contract,
    [bool]$EnableWfs202,
    [string]$ResolvedSuiteId,
    [string]$ResolvedTarget
) {
    $contractVersion = [string]$Contract.version
    if (-not $EnableWfs202) { return $contractVersion }
    if ($ResolvedSuiteId -cne 'ets-wfs20' -or $ResolvedTarget -cne 'candidate' -or
        $contractVersion -cne '2.0.0') {
        throw 'WFS 2.0.2 target URL binding does not match the pinned WFS 2.0 candidate contract'
    }
    '2.0.2'
}

function Write-CreateNewUtf8([string]$Path, [string]$Text) {
    $bytes = [Text.Encoding]::UTF8.GetBytes($Text)
    try {
        $stream = [IO.File]::Open($Path, [IO.FileMode]::CreateNew,
            [IO.FileAccess]::Write, [IO.FileShare]::None)
        try {
            $stream.Write($bytes, 0, $bytes.Length)
            $stream.Flush($true)
        } finally { $stream.Dispose() }
    } finally { [Array]::Clear($bytes, 0, $bytes.Length) }
}

function ConvertTo-SafeText([string]$Text, [Collections.Generic.List[object]]$Replacements) {
    $safe = if ($null -eq $Text) { '' } else { $Text }
    foreach ($replacement in $Replacements) {
        $value = [string]$replacement.Value
        if ($value.Length -ge 8) {
            $representations = [Collections.Generic.HashSet[string]]::new(
                [StringComparer]::Ordinal)
            [void]$representations.Add($value)
            [void]$representations.Add([Security.SecurityElement]::Escape($value))
            [void]$representations.Add([Net.WebUtility]::HtmlEncode($value))
            [void]$representations.Add([Uri]::EscapeDataString($value))
            [void]$representations.Add([Net.WebUtility]::UrlEncode($value))
            foreach ($representation in @($representations |
                    Where-Object { -not [string]::IsNullOrEmpty($_) } |
                    Sort-Object Length -Descending)) {
                $safe = $safe.Replace($representation,
                    [string]$replacement.Placeholder,
                    [StringComparison]::Ordinal)
            }
        }
    }
    $safe
}

function Expand-SafeZip(
    [string]$Archive,
    [string]$Destination,
    [int]$MaximumEntries,
    [long]$MaximumBytes
) {
    $archiveItem = Get-Item -LiteralPath $Archive -Force
    if ($archiveItem.LinkType -or $archiveItem.Length -le 0 -or $archiveItem.Length -gt 256MB) {
        throw 'OGC CITE console archive is invalid'
    }
    [IO.Directory]::CreateDirectory($Destination) | Out-Null
    $destinationRoot = [IO.Path]::GetFullPath($Destination)
    $prefix = $destinationRoot.TrimEnd([IO.Path]::DirectorySeparatorChar) +
        [IO.Path]::DirectorySeparatorChar
    $seen = [Collections.Generic.HashSet[string]]::new(
        [StringComparer]::OrdinalIgnoreCase)
    $archiveObject = [IO.Compression.ZipFile]::OpenRead($archiveItem.FullName)
    try {
        if ($archiveObject.Entries.Count -le 0 -or
            $archiveObject.Entries.Count -gt $MaximumEntries) {
            throw 'OGC CITE console archive cardinality is invalid'
        }
        [long]$total = 0
        foreach ($entry in $archiveObject.Entries) {
            $name = $entry.FullName.Replace('\', '/')
            if ([string]::IsNullOrWhiteSpace($name) -or $name.StartsWith('/') -or
                $name -match '(^|/)\.\.(/|$)' -or $name -match '^[A-Za-z]:' -or
                -not $seen.Add($name)) {
                throw 'OGC CITE console archive path is unsafe or duplicated'
            }
            $mode = ($entry.ExternalAttributes -shr 16) -band 0xF000
            if ($mode -eq 0xA000) { throw 'OGC CITE console archive link is rejected' }
            if ($entry.Length -gt 64MB -or $total -gt ($MaximumBytes - $entry.Length)) {
                throw 'OGC CITE console archive exceeds the uncompressed limit'
            }
            $total += $entry.Length
            $target = [IO.Path]::GetFullPath((Join-Path $destinationRoot $name))
            if (-not $target.StartsWith($prefix, [StringComparison]::OrdinalIgnoreCase)) {
                throw 'OGC CITE console archive escaped its destination'
            }
            if ($name.EndsWith('/')) {
                [IO.Directory]::CreateDirectory($target) | Out-Null
                continue
            }
            [IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($target)) | Out-Null
            $input = $entry.Open()
            try {
                $output = [IO.File]::Open($target, [IO.FileMode]::CreateNew,
                    [IO.FileAccess]::Write, [IO.FileShare]::None)
                try { $input.CopyTo($output) } finally { $output.Dispose() }
            } finally { $input.Dispose() }
        }
    } finally { $archiveObject.Dispose() }
}

function Get-CtlCounts([string]$SessionDirectory, [long]$MaximumBytes) {
    $logs = @(Get-ChildItem -LiteralPath $SessionDirectory -Recurse -File -Filter 'log.xml')
    if ($logs.Count -le 0 -or $logs.Count -gt 25000) {
        throw 'OGC CITE CTL log cardinality is invalid'
    }
    [long]$totalBytes = 0
    $counts = @{ Pass = [uint64]0; NotTested = [uint64]0; Skipped = [uint64]0
        Warning = [uint64]0; InheritedFailure = [uint64]0; Fail = [uint64]0
        BestPractice = [uint64]0 }
    foreach ($file in $logs) {
        if ($file.LinkType -or $file.Length -le 0 -or
            $totalBytes -gt ($MaximumBytes - $file.Length)) {
            throw 'OGC CITE CTL log tree is invalid or exceeds the limit'
        }
        $totalBytes += $file.Length
        $document = Read-BoundedCtlDocument $file $file.Length
        $endTests = @($document.SelectNodes('//*[local-name()="endtest"]'))
        if ($endTests.Count -ne 1) { throw 'OGC CITE CTL log result cardinality is invalid' }
        switch ($endTests[0].GetAttribute('result')) {
            '0' { $counts.BestPractice++ }
            '1' { $counts.Pass++ }
            '2' { $counts.NotTested++ }
            '3' { $counts.Skipped++ }
            '4' { $counts.Warning++ }
            '5' { $counts.InheritedFailure++ }
            '6' { $counts.Fail++ }
            default { throw 'OGC CITE CTL result code is invalid' }
        }
    }
    [pscustomobject]@{
        Total = [uint64]$logs.Count
        Pass = $counts.Pass
        NotTested = $counts.NotTested
        Skipped = $counts.Skipped
        Warning = $counts.Warning
        InheritedFailure = $counts.InheritedFailure
        Fail = $counts.Fail
        BestPractice = $counts.BestPractice
        RawBytes = $totalBytes
    }
}

function ConvertTo-BoundedCtlDocument([string]$Text, [long]$MaximumCharacters) {
    $settings = [Xml.XmlReaderSettings]::new()
    $settings.DtdProcessing = [Xml.DtdProcessing]::Prohibit
    $settings.XmlResolver = $null
    $settings.MaxCharactersInDocument = [Math]::Max(1, $MaximumCharacters)
    $stringReader = [IO.StringReader]::new($Text)
    $reader = [Xml.XmlReader]::Create($stringReader, $settings)
    $document = [Xml.XmlDocument]::new()
    try { $document.Load($reader) } finally {
        $reader.Dispose()
        $stringReader.Dispose()
    }
    $document
}

function Protect-CtlResponseContent([string]$Text) {
    # TEAM Engine owns this wrapper around every parsed HTTP response. Binary payloads can
    # be decoded into the content text before log serialization, making an otherwise valid
    # CTL log malformed XML. Only replace complete generated wrappers; never repair arbitrary
    # markup or accept an endtest embedded in response bytes as structural evidence.
    $openingPattern = '(?s)<response(?:\s[^>]*)?>\s*<parser(?:\s[^>]*)?(?:/>|>.*?</parser>)\s*<content(?:\s[^>]*)?>'
    $closingPattern = '</content>\s*</response>'
    $openings = [Text.RegularExpressions.Regex]::Matches($Text, $openingPattern)
    if ($openings.Count -le 0 -or $openings.Count -gt 1024) {
        throw 'OGC CITE malformed log has no bounded response-content wrapper'
    }
    $spans = @()
    for ($index = 0; $index -lt $openings.Count; $index++) {
        $opening = $openings[$index]
        $contentStart = $opening.Index + $opening.Length
        $segmentEnd = if ($index + 1 -lt $openings.Count) {
            $openings[$index + 1].Index
        } else { $Text.Length }
        $segment = $Text.Substring($contentStart, $segmentEnd - $contentStart)
        $closings = [Text.RegularExpressions.Regex]::Matches($segment, $closingPattern)
        if ($closings.Count -le 0 -or $closings.Count -gt 1024) {
            throw 'OGC CITE malformed log response-content boundary is invalid'
        }
        # A decoded binary body can contain bytes spelling an apparent closing tag. The
        # generated wrapper closes at the final such boundary before the next response.
        $closing = $closings[$closings.Count - 1]
        $spans += [pscustomobject]@{
            Start = $contentStart
            Length = $closing.Index
        }
    }
    $builder = [Text.StringBuilder]::new($Text)
    for ($index = $spans.Count - 1; $index -ge 0; $index--) {
        $span = $spans[$index]
        [void]$builder.Remove($span.Start, $span.Length)
        [void]$builder.Insert(
            $span.Start, '[response-content-redacted-from-analysis-copy]')
    }
    $protected = $builder.ToString()
    # A binary response can also be propagated as a parameter value into a child CTL test.
    # Parameter payloads are diagnostic input copies, not result evidence. Use the final
    # closing boundary so an apparent tag decoded from the binary cannot truncate the block.
    $paramsPattern = '(?s)<params(?:\s[^>]*)?>.*</params>'
    $params = [Text.RegularExpressions.Regex]::Matches($protected, $paramsPattern)
    if ($params.Count -gt 1) {
        throw 'OGC CITE malformed log parameter cardinality is invalid'
    }
    if ($params.Count -eq 1) {
        $protected = [Text.RegularExpressions.Regex]::Replace(
            $protected, $paramsPattern,
            '<params data-redacted="binary-response-parameter-from-analysis-copy"/>')
    }
    $contextPattern = '(?s)<context(?:\s[^>]*)?>.*</context>'
    $contexts = [Text.RegularExpressions.Regex]::Matches($protected, $contextPattern)
    if ($contexts.Count -gt 1) {
        throw 'OGC CITE malformed log context cardinality is invalid'
    }
    if ($contexts.Count -eq 1) {
        $protected = [Text.RegularExpressions.Regex]::Replace(
            $protected, $contextPattern,
            '<context data-redacted="binary-response-context-from-analysis-copy"/>')
    }
    $protected
}

function ConvertTo-StructuralCtlDocument([string]$Text, [long]$MaximumCharacters) {
    if ($Text.Length -le 0 -or $Text.Length -gt $MaximumCharacters -or
        $Text -notmatch '(?s)^\s*<log(?:\s[^>]*)?>' -or
        $Text -notmatch '(?s)</log>\s*$') {
        throw 'OGC CITE malformed log root boundary is invalid'
    }
    $start = [Text.RegularExpressions.Regex]::Match(
        $Text, '(?s)^\s*<log(?:\s[^>]*)?>\s*<starttest\b([^>]*)>')
    if (-not $start.Success) {
        throw 'OGC CITE malformed log starttest boundary is invalid'
    }
    # Parse the generated attribute list independently before reusing it.
    [void](ConvertTo-BoundedCtlDocument `
            ('<root><starttest' + $start.Groups[1].Value + '/></root>') 64KB)
    $end = [Text.RegularExpressions.Regex]::Match(
        $Text, '(?s)<endtest\b[^>]*\bresult="([0-6])"[^>]*/>\s*(?:<conformanceClass\b([^>]*)/>\s*)?</log>\s*(?:</log>\s*)?$')
    if (-not $end.Success) {
        $tail = $Text.Substring([Math]::Max(0, $Text.Length - 4096))
        $tailTags = @([Text.RegularExpressions.Regex]::Matches(
                $tail, '<(/?)([A-Za-z_][A-Za-z0-9_.:-]*)\b') |
                ForEach-Object { $_.Groups[1].Value + $_.Groups[2].Value })
        $endCount = @([Text.RegularExpressions.Regex]::Matches(
                $Text, '<endtest\b[^>]*\bresult="[0-6]"[^>]*/>')).Count
        throw "OGC CITE malformed log final result boundary is invalid; endtest_count=$endCount; tail_tags=$($tailTags -join ',')"
    }
    $testCalls = [Text.RegularExpressions.Regex]::Matches(
        $Text, '<testcall\s+path="(session(?:/[A-Za-z0-9._-]+)+)"\s*/>')
    if ($testCalls.Count -gt 25000) {
        throw 'OGC CITE malformed log testcall cardinality is invalid'
    }
    $builder = [Text.StringBuilder]::new()
    [void]$builder.Append('<log><starttest')
    [void]$builder.Append($start.Groups[1].Value)
    [void]$builder.Append(' data-redacted="structural-malformed-log-copy">')
    [void]$builder.Append('<assertion>Dynamic payload omitted from malformed TEAM Engine log copy</assertion>')
    foreach ($testCall in $testCalls) {
        [void]$builder.Append('<testcall path="')
        [void]$builder.Append([Security.SecurityElement]::Escape($testCall.Groups[1].Value))
        [void]$builder.Append('"/>')
    }
    [void]$builder.Append('</starttest><endtest result="')
    [void]$builder.Append($end.Groups[1].Value)
    [void]$builder.Append('"/>')
    if ($end.Groups[2].Success) {
        [void](ConvertTo-BoundedCtlDocument `
                ('<root><conformanceClass' + $end.Groups[2].Value + '/></root>') 64KB)
        [void]$builder.Append('<conformanceClass')
        [void]$builder.Append($end.Groups[2].Value)
        [void]$builder.Append('/>')
    }
    [void]$builder.Append('</log>')
    $structuralText = $builder.ToString()
    if ($structuralText.Length -gt ($MaximumCharacters + 64KB)) {
        throw 'OGC CITE structural log copy exceeds its bounded overhead'
    }
    ConvertTo-BoundedCtlDocument $structuralText ($MaximumCharacters + 64KB)
}

function Read-BoundedCtlDocument([IO.FileInfo]$File, [long]$MaximumBytes) {
    if ($File.LinkType -or $File.Length -le 0 -or $File.Length -gt $MaximumBytes) {
        throw 'OGC CITE CTL log is not a bounded regular file'
    }
    $bytes = [IO.File]::ReadAllBytes($File.FullName)
    try {
        $utf8 = [Text.UTF8Encoding]::new($false, $true)
        $text = $utf8.GetString($bytes)
        # TEAM Engine may place decoded binary response controls in log text. Preserve the
        # original file and remove only characters forbidden by XML 1.0 in this analysis copy.
        $analysisText = [Text.RegularExpressions.Regex]::Replace(
            $text, '&#x0*(?:[0-8BCEF]|1[0-9A-F]);', '',
            [Text.RegularExpressions.RegexOptions]::IgnoreCase)
        $analysisText = [Text.RegularExpressions.Regex]::Replace(
            $analysisText, '&#0*(?:[0-8]|11|12|1[4-9]|2[0-9]|3[01]);', '')
        $analysisText = [Text.RegularExpressions.Regex]::Replace(
            $analysisText, '[\x00-\x08\x0B\x0C\x0E-\x1F]', '')
        try {
            ConvertTo-BoundedCtlDocument $analysisText $File.Length
        } catch [Xml.XmlException] {
            try {
                $protectedText = Protect-CtlResponseContent $analysisText
                ConvertTo-BoundedCtlDocument $protectedText $File.Length
            } catch {
                ConvertTo-StructuralCtlDocument $analysisText $File.Length
            }
        }
    } finally {
        [Array]::Clear($bytes, 0, $bytes.Length)
    }
}

function Write-MaterializedReportLogs(
    [string]$SessionDirectory,
    [long]$MaximumBytes
) {
    $sessionRoot = [IO.Path]::GetFullPath($SessionDirectory)
    $logs = @(Get-ChildItem -LiteralPath $sessionRoot -Recurse -File -Filter 'log.xml' |
            Sort-Object @{
                Expression = {
                    [IO.Path]::GetRelativePath($sessionRoot, $_.FullName).Split(
                        [IO.Path]::DirectorySeparatorChar).Count
                }
            }, @{ Expression = { $_.FullName } })
    if ($logs.Count -le 0 -or $logs.Count -gt 25000) {
        throw 'OGC CITE materialized log cardinality is invalid'
    }
    [long]$total = 0
    foreach ($file in $logs) {
        if ($file.LinkType -or $file.Length -le 0 -or
            $total -gt ($MaximumBytes - $file.Length)) {
            throw 'OGC CITE materialized log tree is invalid or exceeds the limit'
        }
        $total += $file.Length
    }
    $temporary = Join-Path $sessionRoot `
        ('.report-logs-' + [Guid]::NewGuid().ToString('N') + '.xml')
    $stream = [IO.File]::Open($temporary, [IO.FileMode]::CreateNew,
        [IO.FileAccess]::Write, [IO.FileShare]::None)
    try {
        $writerSettings = [Xml.XmlWriterSettings]::new()
        $writerSettings.Encoding = [Text.UTF8Encoding]::new($false)
        $writerSettings.Indent = $false
        $writerSettings.CloseOutput = $false
        $writer = [Xml.XmlWriter]::Create($stream, $writerSettings)
        try {
            $writer.WriteStartDocument()
            $writer.WriteStartElement('execution')
            foreach ($file in $logs) {
                $document = Read-BoundedCtlDocument $file $file.Length
                # Preserve the XInclude-equivalent xml:base used by TEAM Engine's reporter.
                $baseAttribute = $document.CreateAttribute('xml', 'base',
                    'http://www.w3.org/XML/1998/namespace')
                $baseAttribute.Value = $file.FullName
                [void]$document.DocumentElement.SetAttributeNode($baseAttribute)
                $document.DocumentElement.WriteTo($writer)
            }
            $writer.WriteEndElement()
            $writer.WriteEndDocument()
            $writer.Flush()
        } finally { $writer.Dispose() }
        $stream.Flush($true)
    } finally { $stream.Dispose() }
    $target = Join-Path $sessionRoot 'report_logs.xml'
    if ([IO.File]::Exists($target)) {
        $item = Get-Item -LiteralPath $target -Force
        if ($item.LinkType -or
            -not [IO.Path]::GetDirectoryName($item.FullName).Equals($sessionRoot,
                [StringComparison]::OrdinalIgnoreCase)) {
            throw 'OGC CITE existing report log is unsafe'
        }
        [IO.File]::Delete($item.FullName)
    }
    [IO.File]::Move($temporary, $target)
    $target
}

function Get-EarlCounts([string]$Path, [long]$MaximumBytes) {
    $item = Get-Item -LiteralPath $Path -Force
    if ($item.LinkType -or $item.Length -le 0 -or $item.Length -gt $MaximumBytes) {
        throw 'OGC CITE EARL report is not a bounded regular file'
    }
    $settings = [Xml.XmlReaderSettings]::new()
    $settings.DtdProcessing = [Xml.DtdProcessing]::Prohibit
    $settings.XmlResolver = $null
    $settings.MaxCharactersInDocument = $MaximumBytes
    $reader = [Xml.XmlReader]::Create($item.FullName, $settings)
    $document = [Xml.XmlDocument]::new()
    try { $document.Load($reader) } finally { $reader.Dispose() }
    if ($document.DocumentElement.LocalName -cne 'RDF') {
        throw 'OGC CITE EARL report root is invalid'
    }
    $values = @{}
    $testRuns = @($document.SelectNodes('//*[local-name()="TestRun"]'))
    if ($testRuns.Count -ne 1) { throw 'OGC CITE EARL TestRun cardinality is invalid' }
    foreach ($field in @('testsPassed', 'testsFailed', 'testsSkipped')) {
        $nodes = @($testRuns[0].SelectNodes("./*[local-name()='$field']"))
        [uint64]$value = 0
        if ($nodes.Count -ne 1 -or -not [uint64]::TryParse(
                $nodes[0].InnerText.Trim(), [Globalization.NumberStyles]::None,
                [Globalization.CultureInfo]::InvariantCulture, [ref]$value)) {
            throw "OGC CITE EARL $field cardinality or value is invalid"
        }
        $values[$field] = $value
    }
    [pscustomobject]@{
        Total = $values.testsPassed + $values.testsFailed + $values.testsSkipped
        Passed = $values.testsPassed
        Failed = $values.testsFailed
        Skipped = $values.testsSkipped
    }
}

function Get-CiteExecutionVerdict(
    [int]$ExitCode,
    [object]$CtlCounts,
    [object]$EarlCounts,
    [bool]$OfficialSuitePassed
) {
    [uint64]$ctlAccounted = $CtlCounts.Pass + $CtlCounts.NotTested +
        $CtlCounts.Skipped + $CtlCounts.Warning + $CtlCounts.InheritedFailure +
        $CtlCounts.Fail + $CtlCounts.BestPractice
    [uint64]$earlAccounted = $EarlCounts.Passed + $EarlCounts.Failed +
        $EarlCounts.Skipped
    if ($EarlCounts.Total -gt $CtlCounts.Total) { return 'fail' }
    [uint64]$ctlContainerCount = $CtlCounts.Total - $EarlCounts.Total
    if ($ExitCode -eq 0 -and $OfficialSuitePassed -and
        $CtlCounts.Total -eq $ctlAccounted -and
        $EarlCounts.Total -eq $earlAccounted -and
        $CtlCounts.Pass -gt 0 -and $CtlCounts.Fail -eq 0 -and
        $CtlCounts.InheritedFailure -eq 0 -and $CtlCounts.NotTested -eq 0 -and
        $CtlCounts.Warning -eq 0 -and $CtlCounts.BestPractice -eq 0 -and
        $EarlCounts.Failed -eq 0 -and
        $EarlCounts.Passed + $ctlContainerCount -eq $CtlCounts.Pass -and
        $EarlCounts.Skipped -eq $CtlCounts.Skipped) {
        return 'pass'
    }
    return 'fail'
}

function Test-OfficialSuitePassed([string]$Text, [string]$SuiteName) {
    if ([string]::IsNullOrWhiteSpace($SuiteName)) { return $false }
    [Text.RegularExpressions.Regex]::IsMatch(
        $Text,
        '(?m)^Suite ' + [Text.RegularExpressions.Regex]::Escape($SuiteName) +
            ' Passed\s*$')
}

function Get-FreeLoopbackPort {
    $listener = [Net.Sockets.TcpListener]::new([Net.IPAddress]::Loopback, 0)
    $listener.Start()
    try { ([Net.IPEndPoint]$listener.LocalEndpoint).Port } finally { $listener.Stop() }
}

function Get-SafeCandidatePath(
    [string]$Path,
    [bool]$Leaf,
    [bool]$MustExist,
    [string]$Kind
) {
    if ([string]::IsNullOrWhiteSpace($Path) -or
        -not [IO.Path]::IsPathFullyQualified($Path)) {
        throw "$Kind is invalid"
    }
    $full = [IO.Path]::GetFullPath($Path)
    $probe = if ($MustExist -or (Test-Path -LiteralPath $full)) {
        Get-Item -LiteralPath $full -Force
    } else {
        Get-Item -LiteralPath ([IO.Path]::GetDirectoryName($full)) -Force
    }
    if ($probe.LinkType -or
        ($probe.Attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0 -or
        ($MustExist -and -not $Leaf -and -not $probe.PSIsContainer)) {
        throw "$Kind is invalid"
    }
    if ($MustExist -and $Leaf -and $probe.PSIsContainer) { throw "$Kind is invalid" }
    if ($MustExist -and $Leaf -and $probe.Length -le 0) { throw "$Kind is invalid" }
    $full
}

function Test-PathWithinRoot([string]$Path, [string]$Root) {
    $full = [IO.Path]::GetFullPath($Path)
    $rootFull = [IO.Path]::GetFullPath($Root).TrimEnd(
        [IO.Path]::DirectorySeparatorChar, [IO.Path]::AltDirectorySeparatorChar)
    $prefix = $rootFull + [IO.Path]::DirectorySeparatorChar
    $full.StartsWith($prefix, [StringComparison]::OrdinalIgnoreCase)
}

function Assert-AttemptLocalEnvironmentBinding(
    [string]$AttemptDirectory,
    [string]$CandidateBinaryPath,
    [string]$EnvironmentFile,
    [hashtable]$Values,
    [string]$DataDirectory,
    [string[]]$RuntimePaths
) {
    $attempt = Get-SafeCandidatePath $AttemptDirectory $false $true `
        'candidate attempt directory'
    $boundBinary = Get-SafeCandidatePath $CandidateBinaryPath $true $true `
        'bound candidate binary'
    if (-not (Test-PathWithinRoot $boundBinary $attempt) -or
        -not (Test-PathWithinRoot $EnvironmentFile $attempt) -or
        -not (Test-PathWithinRoot $DataDirectory $attempt) -or
        @($RuntimePaths | Where-Object { -not (Test-PathWithinRoot $_ $attempt) }).Count -ne 0) {
        throw 'authenticated candidate inputs are not bound to one attempt-local root'
    }
    $boundData = Get-SafeCandidatePath ([string]$Values.GEOSERVER_DATA_DIR) $false $true `
        'bound candidate data directory'
    if (-not $boundData.Equals([IO.Path]::GetFullPath($DataDirectory),
            [StringComparison]::OrdinalIgnoreCase)) {
        throw 'authenticated candidate data directory does not match its environment binding'
    }
    $database = $null
    if (-not [Uri]::TryCreate([string]$Values.POSTGIS_URL, [UriKind]::Absolute,
            [ref]$database) -or $database.Scheme -cne 'postgresql' -or
        $database.Port -lt 1 -or
        $database.Host -notin @('127.0.0.1', 'localhost', '::1')) {
        throw 'authenticated candidate PostGIS binding is not attempt-local loopback'
    }
    $metadataPath = Join-Path $attempt 'fixture\runtime-metadata.json'
    $metadata = Get-StrictJson $metadataPath 'candidate attempt runtime metadata'
    $expectedPort = 0
    $metadataVersion = [int]$metadata.schema_version
    $publicationBoundaryInvalid = $metadataVersion -in @(2, 3) -and (
        [string]$metadata.requested_host_ip -cne '127.0.0.1' -or
        -not [bool]$metadata.runtime_port_binding_verified -or
        -not [bool]$metadata.host_tcp_verified -or
        -not [bool]$metadata.database_readiness_verified
    )
    $finalReadinessInvalid = $metadataVersion -eq 3 -and (
        -not [bool]$metadata.initialization_complete_verified -or
        -not [bool]$metadata.final_database_readiness_verified -or
        [int]$metadata.final_readiness_consecutive_probes -lt 3
    )
    if ($metadataVersion -notin @(1, 2, 3) -or [int]$metadata.attempt -lt 1 -or
        -not [bool]$metadata.fresh_project -or -not [bool]$metadata.fresh_volume -or
        [bool]$metadata.shared_postgis_used -or [bool]$metadata.shared_data_dir_used -or
        $publicationBoundaryInvalid -or $finalReadinessInvalid -or
        -not [int]::TryParse([string]$metadata.postgres_port, [ref]$expectedPort) -or
        $expectedPort -lt 1 -or $database.Port -ne $expectedPort) {
        throw 'authenticated candidate PostGIS binding does not match isolated runtime metadata'
    }
}

function Get-Utf8Sha256([string]$Value) {
    $bytes = [Text.Encoding]::UTF8.GetBytes($Value)
    try {
        [Convert]::ToHexString(
            [Security.Cryptography.SHA256]::HashData($bytes)).ToLowerInvariant()
    } finally { [Array]::Clear($bytes, 0, $bytes.Length) }
}

function Get-RequiredEnvironmentValues(
    [string]$Path,
    [bool]$ExplicitFile,
    [string[]]$RequiredNames
) {
    $values = @{}
    if (Test-Path -LiteralPath $Path -PathType Leaf) {
        $item = Get-Item -LiteralPath $Path -Force
        if ($item.LinkType -or $item.Length -le 0 -or $item.Length -gt 1MB) {
            throw 'OGC CITE environment file is not a bounded regular file'
        }
        foreach ($line in Get-Content -LiteralPath $item.FullName) {
            if ($line -match '^\s*([A-Za-z_][A-Za-z0-9_]*)\s*=(.*)$') {
                $name = $Matches[1]
                if ($values.ContainsKey($name)) {
                    throw "OGC CITE environment variable is duplicated: $name"
                }
                $values[$name] = $Matches[2].Trim().Trim('"').Trim("'")
            }
        }
    }
    foreach ($name in $RequiredNames) {
        if (-not $ExplicitFile) {
            $processValue = [Environment]::GetEnvironmentVariable($name, 'Process')
            if (-not [string]::IsNullOrWhiteSpace($processValue)) {
                $values[$name] = $processValue
            }
        }
        if (-not $values.ContainsKey($name) -or
            [string]::IsNullOrWhiteSpace([string]$values[$name])) {
            throw "$name is missing"
        }
    }
    $values
}

function Remove-OwnedStaging([string]$Path, [string]$RuntimeRoot) {
    $full = [IO.Path]::GetFullPath($Path)
    $runtime = [IO.Path]::GetFullPath($RuntimeRoot)
    if (-not [IO.Path]::GetDirectoryName($full).Equals($runtime,
            [StringComparison]::OrdinalIgnoreCase) -or
        [IO.Path]::GetFileName($full) -notmatch '^\.ogc-cite-console-staging-[0-9a-f]{32}$') {
        throw 'Refusing to remove an unowned OGC CITE console staging directory'
    }
    if (-not [IO.Directory]::Exists($full)) { return }
    $items = @(Get-ChildItem -LiteralPath $full -Force -Recurse)
    if (@($items | Where-Object {
                $_.LinkType -or ($_.Attributes -band [IO.FileAttributes]::ReparsePoint)
            }).Count -ne 0) {
        throw 'Refusing to remove linked OGC CITE console staging'
    }
    foreach ($item in $items) {
        if (-not $item.PSIsContainer) { [IO.File]::SetAttributes($item.FullName, 'Normal') }
    }
    [IO.Directory]::Delete($full, $true)
}

function Invoke-SelfTest {
    $temporary = Join-Path ([IO.Path]::GetTempPath()) `
        ('tastegeo-ogc-console-' + [Guid]::NewGuid().ToString('N'))
    [IO.Directory]::CreateDirectory($temporary) | Out-Null
    try {
        $versionContract = [pscustomobject]@{ version = '2.0.0' }
        if ((Get-EffectiveTargetVersion $versionContract $false 'ets-wfs20' 'candidate') `
                -cne '2.0.0' -or
            (Get-EffectiveTargetVersion $versionContract $true 'ets-wfs20' 'candidate') `
                -cne '2.0.2') {
            throw 'WFS 2.0.2 target URL version self-test failed'
        }
        $driftRejected = $false
        try {
            [void](Get-EffectiveTargetVersion `
                    ([pscustomobject]@{ version = '1.1.0' }) $true `
                    'ets-wfs20' 'candidate')
        } catch { $driftRejected = $true }
        if (-not $driftRejected) {
            throw 'WFS 2.0.2 target URL version drift was accepted'
        }
        $session = Join-Path $temporary 's0001\case'
        [IO.Directory]::CreateDirectory($session) | Out-Null
        Write-CreateNewUtf8 (Join-Path $session 'log.xml') `
            ('<log><params><param><value>copy & <endtest result="6"/>' +
                '</value></param></params><context><value>context & binary' +
                '</value></context><response><parser/><content>before' + [char]0x0f +
                'after&#x1; & binary <endtest result="6"/></content></response>' +
                'false-boundary & tail</content></response>' +
                '<endtest result="1"/></log>')
        $counts = Get-CtlCounts (Split-Path -Parent $session) 1MB
        if ($counts.Total -ne 1 -or $counts.Pass -ne 1 -or $counts.Fail -ne 0) {
            throw 'OGC CITE console count self-test failed'
        }
        $materialized = Write-MaterializedReportLogs `
            (Split-Path -Parent $session) 1MB
        $materializedText = Get-Content -LiteralPath $materialized -Raw
        if ($materializedText -notmatch 'response-content-redacted-from-analysis-copy' -or
            $materializedText -notmatch 'binary-response-parameter-from-analysis-copy' -or
            $materializedText -notmatch 'binary-response-context-from-analysis-copy' -or
            $materializedText -match 'binary <endtest' -or
            $materializedText -match 'copy &' -or
            $materializedText -match 'context &') {
            throw 'OGC CITE console response-content protection self-test failed'
        }
        $structuralSession = Join-Path $temporary 's0002\case'
        [IO.Directory]::CreateDirectory($structuralSession) | Out-Null
        Write-CreateNewUtf8 (Join-Path $structuralSession 'log.xml') `
            '<log><starttest local-name="structural" path="session/s0002"><assertion>safe</assertion></starttest><unknown>& malformed</unknown><endtest result="1"/></log></log>'
        $structural = Read-BoundedCtlDocument `
            (Get-Item -LiteralPath (Join-Path $structuralSession 'log.xml')) 1MB
        if ($structural.OuterXml -notmatch 'structural-malformed-log-copy' -or
            @($structural.SelectNodes('//*[local-name()="endtest"]')).Count -ne 1) {
            throw 'OGC CITE console structural log fallback self-test failed'
        }
        $earl = Join-Path $temporary 'earl-results.rdf'
        Write-CreateNewUtf8 $earl @'
<rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#" xmlns:cite="http://www.opengis.net/cite/terms/">
  <cite:TestRun><cite:testsPassed>3</cite:testsPassed><cite:testsFailed>0</cite:testsFailed><cite:testsSkipped>0</cite:testsSkipped></cite:TestRun>
  <rdf:Description><cite:testsPassed>1</cite:testsPassed></rdf:Description>
</rdf:RDF>
'@
        $earlCounts = Get-EarlCounts $earl 1MB
        if ($earlCounts.Total -ne 3 -or $earlCounts.Passed -ne 3 -or
            $earlCounts.Failed -ne 0 -or $earlCounts.Skipped -ne 0) {
            throw 'OGC CITE console EARL aggregate self-test failed'
        }
        $applicableCtl = [pscustomobject]@{
            Total = [uint64]3; Pass = [uint64]2; NotTested = [uint64]0
            Skipped = [uint64]1; Warning = [uint64]0; InheritedFailure = [uint64]0
            Fail = [uint64]0; BestPractice = [uint64]0
        }
        $applicableEarl = [pscustomobject]@{
            Total = [uint64]3; Passed = [uint64]2; Failed = [uint64]0
            Skipped = [uint64]1
        }
        if ((Get-CiteExecutionVerdict 0 $applicableCtl $applicableEarl $true) -cne 'pass' -or
            (Get-CiteExecutionVerdict 0 $applicableCtl $applicableEarl $false) -cne 'fail') {
            throw 'OGC CITE console applicable-skip verdict self-test failed'
        }
        $containerCtl = [pscustomobject]@{
            Total = [uint64]5; Pass = [uint64]4; NotTested = [uint64]0
            Skipped = [uint64]1; Warning = [uint64]0; InheritedFailure = [uint64]0
            Fail = [uint64]0; BestPractice = [uint64]0
        }
        if ((Get-CiteExecutionVerdict 0 $containerCtl $applicableEarl $true) -cne 'pass') {
            throw 'OGC CITE console CTL container cardinality self-test failed'
        }
        if (-not (Test-OfficialSuitePassed "Suite wmts:server.suite.base-auto Passed`r`n" `
                    'wmts:server.suite.base-auto') -or
            (Test-OfficialSuitePassed "Suite wmts:server.suite.base-auto Failed`r`n" `
                    'wmts:server.suite.base-auto') -or
            (Test-OfficialSuitePassed "Suite spoof Passed`r`n" `
                    'wmts:server.suite.base-auto')) {
            throw 'OGC CITE console official-suite marker self-test failed'
        }
        $unsafeArchive = Join-Path $temporary 'unsafe.zip'
        $archiveStream = [IO.File]::Open($unsafeArchive, [IO.FileMode]::CreateNew,
            [IO.FileAccess]::ReadWrite, [IO.FileShare]::None)
        try {
            $archive = [IO.Compression.ZipArchive]::new($archiveStream,
                [IO.Compression.ZipArchiveMode]::Create, $true)
            try {
                $entry = $archive.CreateEntry('../escape.txt')
                $entryStream = $entry.Open()
                try {
                    $payload = [Text.Encoding]::UTF8.GetBytes('rejected')
                    $entryStream.Write($payload, 0, $payload.Length)
                } finally { $entryStream.Dispose() }
            } finally { $archive.Dispose() }
        } finally { $archiveStream.Dispose() }
        $archiveRejected = $false
        try {
            Expand-SafeZip $unsafeArchive (Join-Path $temporary 'unsafe-output') 10 1MB
        } catch { $archiveRejected = $true }
        if (-not $archiveRejected -or
            [IO.File]::Exists((Join-Path $temporary 'escape.txt'))) {
            throw 'OGC CITE console unsafe archive self-test failed'
        }
        Write-Output 'OGC_CITE_CONSOLE_ARCHIVE_REJECTION_SELF_TEST=PASS'
        Write-Output 'OGC_CITE_CONSOLE_APPLICABLE_SKIP_SELF_TEST=PASS'

        $sensitive = 'https://private.invalid/service?a=1&b=two words'
        $replacements = [Collections.Generic.List[object]]::new()
        $replacements.Add([pscustomobject]@{
                Value = $sensitive; Placeholder = '${CITE_TARGET_URL}'
            })
        foreach ($encoded in @(
                $sensitive,
                [Security.SecurityElement]::Escape($sensitive),
                [Net.WebUtility]::HtmlEncode($sensitive),
                [Uri]::EscapeDataString($sensitive),
                [Net.WebUtility]::UrlEncode($sensitive)
            )) {
            $safe = ConvertTo-SafeText $encoded $replacements
            if ($safe -cne '${CITE_TARGET_URL}' -or $safe.Contains($sensitive,
                    [StringComparison]::Ordinal)) {
                throw 'OGC CITE console sanitization self-test failed'
            }
        }
        Write-Output 'OGC_CITE_CONSOLE_SANITIZATION_SELF_TEST=PASS'

        $environmentFile = Join-Path $temporary 'task.env'
        Write-CreateNewUtf8 $environmentFile `
            "REFERENCE_URL=file-reference`nGEOSERVER_DATA_DIR=file-data`nPOSTGIS_URL=file-store`n"
        $requiredEnvironment = @('REFERENCE_URL', 'GEOSERVER_DATA_DIR', 'POSTGIS_URL')
        $savedEnvironment = @{}
        try {
            foreach ($name in $requiredEnvironment) {
                $savedEnvironment[$name] = [Environment]::GetEnvironmentVariable($name, 'Process')
                [Environment]::SetEnvironmentVariable($name, "process-$name", 'Process')
            }
            $explicitValues = Get-RequiredEnvironmentValues $environmentFile $true $requiredEnvironment
            if ([string]$explicitValues.REFERENCE_URL -cne 'file-reference' -or
                [string]$explicitValues.GEOSERVER_DATA_DIR -cne 'file-data' -or
                [string]$explicitValues.POSTGIS_URL -cne 'file-store') {
                throw 'explicit OGC CITE environment file did not take precedence'
            }
            $defaultValues = Get-RequiredEnvironmentValues $environmentFile $false $requiredEnvironment
            if ([string]$defaultValues.REFERENCE_URL -cne 'process-REFERENCE_URL' -or
                [string]$defaultValues.GEOSERVER_DATA_DIR -cne 'process-GEOSERVER_DATA_DIR' -or
                [string]$defaultValues.POSTGIS_URL -cne 'process-POSTGIS_URL') {
                throw 'default OGC CITE environment precedence changed'
            }
        } finally {
            foreach ($name in $requiredEnvironment) {
                [Environment]::SetEnvironmentVariable($name, $savedEnvironment[$name], 'Process')
            }
        }
        Write-Output 'OGC_CITE_CONSOLE_EXPLICIT_ENV_PRECEDENCE_SELF_TEST=PASS'

        $attemptRoot = Join-Path $temporary 'attempt'
        $fixture = Join-Path $attemptRoot 'fixture'
        $run = Join-Path $attemptRoot 'official-wmts10'
        $candidateBinary = Join-Path $attemptRoot 'candidate\bin\server.exe'
        $data = Join-Path $run 'data_dir'
        $history = Join-Path $run 'history\feature-history.json'
        $cache = Join-Path $run 'cache'
        $state = Join-Path $run 'state\runtime-state.json'
        foreach ($directory in @($fixture, (Split-Path -Parent $candidateBinary), $data,
                (Split-Path -Parent $history), $cache,
                (Split-Path -Parent $state))) {
            [IO.Directory]::CreateDirectory($directory) | Out-Null
        }
        Write-CreateNewUtf8 $candidateBinary "candidate`n"
        Write-CreateNewUtf8 $history "{}`n"
        $attemptEnvironment = Join-Path $fixture 'attempt.env'
        Write-CreateNewUtf8 (Join-Path $fixture 'runtime-metadata.json') `
            '{"schema_version":3,"attempt":1,"postgres_port":15432,"requested_host_ip":"127.0.0.1","fresh_project":true,"fresh_volume":true,"shared_postgis_used":false,"shared_data_dir_used":false,"runtime_port_binding_verified":true,"host_tcp_verified":true,"database_readiness_verified":true,"initialization_complete_verified":true,"final_database_readiness_verified":true,"final_readiness_consecutive_probes":3}'
        Write-CreateNewUtf8 $attemptEnvironment `
            "REFERENCE_URL=http://127.0.0.1/`nGEOSERVER_DATA_DIR=$data`nPOSTGIS_URL=postgresql://local:local@127.0.0.1:15432/local`n"
        $attemptValues = Get-RequiredEnvironmentValues $attemptEnvironment $true `
            $requiredEnvironment
        Assert-AttemptLocalEnvironmentBinding $attemptRoot $candidateBinary $attemptEnvironment `
            $attemptValues $data @($history, $cache, $state)
        $metadataPath = Join-Path $fixture 'runtime-metadata.json'
        $metadata = Get-StrictJson $metadataPath 'self-test runtime metadata'
        $metadata.final_readiness_consecutive_probes = 2
        [IO.File]::WriteAllText(
            $metadataPath, (($metadata | ConvertTo-Json -Compress) + "`n"),
            [Text.UTF8Encoding]::new($false)
        )
        $unstableFinalReadinessRejected = $false
        try {
            Assert-AttemptLocalEnvironmentBinding $attemptRoot $candidateBinary `
                $attemptEnvironment $attemptValues $data @($history, $cache, $state)
        } catch { $unstableFinalReadinessRejected = $true }
        if (-not $unstableFinalReadinessRejected) {
            throw 'unstable final database readiness escaped attempt-local binding self-test'
        }
        $metadata.final_readiness_consecutive_probes = 3
        [IO.File]::WriteAllText(
            $metadataPath, (($metadata | ConvertTo-Json -Compress) + "`n"),
            [Text.UTF8Encoding]::new($false)
        )
        $outsideEnvironment = Join-Path $temporary 'shared.env'
        Write-CreateNewUtf8 $outsideEnvironment `
            "REFERENCE_URL=http://127.0.0.1/`nGEOSERVER_DATA_DIR=$data`nPOSTGIS_URL=postgresql://local:local@127.0.0.1:15432/local`n"
        $outsideRejected = $false
        try {
            Assert-AttemptLocalEnvironmentBinding $attemptRoot $candidateBinary $outsideEnvironment `
                $attemptValues $data @($history, $cache, $state)
        } catch { $outsideRejected = $true }
        if (-not $outsideRejected) {
            throw 'shared environment escaped attempt-local binding self-test'
        }
        $profileRootRejected = $false
        try {
            Assert-AttemptLocalEnvironmentBinding $run $candidateBinary $attemptEnvironment `
                $attemptValues $data @($history, $cache, $state)
        } catch { $profileRootRejected = $true }
        if (-not $profileRootRejected) {
            throw 'profile directory was accepted as the common candidate attempt root'
        }
        $outsideBinary = Join-Path $temporary 'shared-server.exe'
        Write-CreateNewUtf8 $outsideBinary "candidate`n"
        $outsideBinaryRejected = $false
        try {
            Assert-AttemptLocalEnvironmentBinding $attemptRoot $outsideBinary `
                $attemptEnvironment $attemptValues $data @($history, $cache, $state)
        } catch { $outsideBinaryRejected = $true }
        if (-not $outsideBinaryRejected) {
            throw 'candidate binary escaped attempt-local binding self-test'
        }
        Write-Output 'OGC_CITE_CONSOLE_ATTEMPT_LOCAL_BINDING_SELF_TEST=PASS'
    } finally {
        if ([IO.Directory]::Exists($temporary)) { [IO.Directory]::Delete($temporary, $true) }
    }
    Write-Output 'OGC_CITE_CONSOLE_RUNNER_SELF_TEST=PASS'
}

if ($SelfTest) { Invoke-SelfTest; exit 0 }
foreach ($value in @($SuiteId, $Target, $SourcePreparationDirectory, $OutputDirectory)) {
    if ([string]::IsNullOrWhiteSpace($value)) { throw 'OGC CITE console required input is missing' }
}
if ($Target -eq 'candidate' -and [string]::IsNullOrWhiteSpace($CandidateBinary)) {
    throw 'OGC CITE candidate binary is required'
}
$explicitEnvFile = -not [string]::IsNullOrWhiteSpace($EnvFile)
if (-not $explicitEnvFile) { $EnvFile = Join-Path $project '.env' }
$values = Get-RequiredEnvironmentValues $EnvFile $explicitEnvFile `
    @('REFERENCE_URL', 'GEOSERVER_DATA_DIR', 'POSTGIS_URL')
if (-not [string]::IsNullOrWhiteSpace($CandidateDataDirectory)) {
    if ($Target -ne 'candidate' -or
        -not [IO.Path]::IsPathFullyQualified($CandidateDataDirectory) -or
        -not (Test-Path -LiteralPath $CandidateDataDirectory -PathType Container)) {
        throw 'candidate data directory override is invalid'
    }
    $candidateData = Get-Item -LiteralPath $CandidateDataDirectory -Force
    if ($candidateData.LinkType -or
        ($candidateData.Attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0) {
        throw 'candidate data directory override is invalid'
    }
    # The explicit suite-scoped directory is the authoritative runtime input.
    # This must also override the attempt environment for authenticated WMTS,
    # whose combined fixture intentionally differs from the WFS 2.0 fixture.
    $values.GEOSERVER_DATA_DIR = $candidateData.FullName
}
if ($AuthenticatedForwarding) {
    if ($Target -cne 'candidate' -or $SuiteId -notin @('ets-wfs20', 'ets-wmts10')) {
        throw 'authenticated forwarding is restricted to candidate WFS 2.0 and WMTS'
    }
    if (-not (Test-Path -LiteralPath $forwarderPath -PathType Leaf)) {
        throw 'OGC CITE authenticated forwarder is missing'
    }
    $CandidateHistoryPath = Get-SafeCandidatePath $CandidateHistoryPath $true $true `
        'candidate feature history path'
    $CandidateTileCacheDirectory = Get-SafeCandidatePath `
        $CandidateTileCacheDirectory $false $true 'candidate tile cache directory'
    $CandidateStatePath = Get-SafeCandidatePath $CandidateStatePath $true $false `
        'candidate state path'
    if (-not $explicitEnvFile -or [string]::IsNullOrWhiteSpace($CandidateAttemptDirectory) -or
        [string]::IsNullOrWhiteSpace($CandidateDataDirectory)) {
        throw 'authenticated candidate requires an explicit attempt-local environment binding'
    }
    Assert-AttemptLocalEnvironmentBinding $CandidateAttemptDirectory $CandidateBinary $EnvFile $values `
        $CandidateDataDirectory @($CandidateHistoryPath, $CandidateTileCacheDirectory,
            $CandidateStatePath)
    if ($SuiteId -ceq 'ets-wmts10') {
        $attemptEvidence = Join-Path ([IO.Path]::GetFullPath($CandidateAttemptDirectory)) `
            'candidate/evidence'
        $candidateAdmissionMarker = if ($PrebuiltCandidate) {
            'prebuilt-candidate-admitted.marker'
        } else {
            'optimized-build-invoked.marker'
        }
        foreach ($marker in @(
                'wmts10-data-admission.pass.marker',
                $candidateAdmissionMarker,
                'wmts10-authenticated-preflight.pass.marker'
            )) {
            if (-not (Test-Path -LiteralPath (
                    Join-Path $attemptEvidence $marker
                ) -PathType Leaf)) {
                throw 'WMTS official execution admission marker is missing'
            }
        }
    }
}

$policy = Get-StrictJson $policyPath 'OGC CITE console execution policy'
$suitePolicy = Get-StrictJson $suitePolicyPath 'OGC CITE suite policy'
$contract = @($policy.suites | Where-Object { [string]$_.suite_id -ceq $SuiteId })
$pin = @($suitePolicy.reports | Where-Object { [string]$_.suite_id -ceq $SuiteId })
if ($contract.Count -ne 1 -or $pin.Count -ne 1 -or -not [bool]$contract[0].read_only -or
    [string]$contract[0].report_id -cne [string]$pin[0].report_id) {
    throw 'OGC CITE console suite contract is invalid'
}
$contract = $contract[0]
$targetProtocolVersion = Get-EffectiveTargetVersion $contract `
    ([bool]$Wfs202ExecutionProfile) $SuiteId $Target
$pin = $pin[0]

$sourceRoot = [IO.Path]::GetFullPath($SourcePreparationDirectory)
$sourceManifest = Get-StrictJson (Join-Path $sourceRoot 'ogc-cite-runner-source-manifest.json') `
    'OGC CITE source manifest'
$suiteRecord = @($sourceManifest.repositories | Where-Object {
        [string]$_.repository_id -ceq $SuiteId
    })
$teamRecord = @($sourceManifest.repositories | Where-Object {
        [string]$_.repository_id -ceq 'teamengine'
    })
if ($suiteRecord.Count -ne 1 -or $teamRecord.Count -ne 1 -or
    [string]$suiteRecord[0].commit -cne [string]$pin.suite_commit -or
    [string]$teamRecord[0].commit -cne [string]$suitePolicy.teamengine.commit) {
    throw 'OGC CITE console prepared source identity is invalid'
}

$suiteRepository = Join-Path $sourceRoot "sources\$SuiteId"
$teamRepository = Join-Path $sourceRoot 'sources\teamengine'
foreach ($record in @(
        [pscustomobject]@{ Path = $suiteRepository; Commit = [string]$pin.suite_commit },
        [pscustomobject]@{ Path = $teamRepository; Commit = [string]$suitePolicy.teamengine.commit }
    )) {
    $head = ((& git -C $record.Path rev-parse HEAD 2>$null) -join '').Trim()
    if ($LASTEXITCODE -ne 0 -or $head -cne $record.Commit) {
        throw 'OGC CITE console source checkout does not match the exact pin'
    }
}

$version = [string]$pin.suite_version
$ctlZip = Join-Path $suiteRepository "target\$SuiteId-$version-ctl.zip"
$depsZip = Join-Path $suiteRepository "target\$SuiteId-$version-deps.zip"
$consoleDirectory = Join-Path $teamRepository 'teamengine-console\target'
$binZip = Join-Path $consoleDirectory 'teamengine-console-6.0.0-bin.zip'
$baseZip = Join-Path $consoleDirectory 'teamengine-console-6.0.0-base.zip'
$commonLibsZip = Join-Path $teamRepository `
    'teamengine-web\target\teamengine-common-libs.zip'
foreach ($archive in @($ctlZip, $depsZip, $binZip, $baseZip, $commonLibsZip)) {
    if (-not (Test-Path -LiteralPath $archive -PathType Leaf)) {
        throw 'OGC CITE console built archive is missing'
    }
}

$runtimeRoot = [IO.Path]::GetFullPath((Join-Path $rust '.runtime'))
[IO.Directory]::CreateDirectory($runtimeRoot) | Out-Null
$output = [IO.Path]::GetFullPath($OutputDirectory)
if (-not [IO.Path]::GetDirectoryName($output).Equals($runtimeRoot,
        [StringComparison]::OrdinalIgnoreCase) -or
    [IO.Path]::GetFileName($output) -notmatch '^[A-Za-z0-9][A-Za-z0-9._-]{0,95}$' -or
    [IO.File]::Exists($output) -or [IO.Directory]::Exists($output)) {
    throw 'OGC CITE console output must be a new safe child of Rust .runtime'
}
$staging = Join-Path $runtimeRoot `
    ('.ogc-cite-console-staging-' + [Guid]::NewGuid().ToString('N'))
$work = Join-Path $staging 'work'
$publication = Join-Path $staging 'publication'
[IO.Directory]::CreateDirectory($work) | Out-Null
[IO.Directory]::CreateDirectory($publication) | Out-Null

$candidate = $null
$candidateOut = $null
$candidateErr = $null
$forwarder = $null
$forwarderOut = $null
$forwarderErr = $null
$readerToken = ''
$adminToken = ''
$authenticationIdentity = 'anonymous-read-only'
$candidateBinarySha256 = ''
$historySha256Before = ''
$postgisBindingSha256 = ''
$runner = $null
$stdout = ''
$stderr = ''
$targetUrl = ''
$base = ''
$exitCode = -1
try {
    if ($Target -eq 'candidate') {
        $binary = [IO.Path]::GetFullPath($CandidateBinary)
        $binaryItem = Get-Item -LiteralPath $binary -Force
        if ($binaryItem.LinkType -or $binaryItem.Length -le 0 -or $binaryItem.Length -gt 256MB) {
            throw 'OGC CITE candidate binary is invalid'
        }
        $candidateBinarySha256 = (Get-FileHash -LiteralPath $binary `
                -Algorithm SHA256).Hash.ToLowerInvariant()
        $backendPort = Get-FreeLoopbackPort
        $publicPort = if ($AuthenticatedForwarding) { Get-FreeLoopbackPort } else { $backendPort }
        while ($publicPort -eq $backendPort -and $AuthenticatedForwarding) {
            $publicPort = Get-FreeLoopbackPort
        }
        $backendBase = "http://127.0.0.1:$backendPort"
        $base = "http://127.0.0.1:$publicPort"
        $start = [Diagnostics.ProcessStartInfo]::new()
        Reset-OwnedCandidateEnvironment $start
        $start.FileName = $binary
        $start.UseShellExecute = $false
        $start.CreateNoWindow = $true
        $start.RedirectStandardOutput = $true
        $start.RedirectStandardError = $true
        $start.Environment['GEOSERVER_RS_LISTEN_ADDRESS'] = "127.0.0.1:$backendPort"
        $start.Environment['GEOSERVER_RS_ONLINE_RESOURCE'] = "$base/ows"
        if ($Wfs202ExecutionProfile) {
            $start.Environment['GEOSERVER_RS_WFS_202'] = 'true'
        }
        $start.Environment['GEOSERVER_DATA_DIR'] = [string]$values.GEOSERVER_DATA_DIR
        $start.Environment['POSTGIS_URL'] = [string]$values.POSTGIS_URL
        if ($AuthenticatedForwarding) {
            $authenticationIdentity = 'isolated-operation-scoped-forwarder'
            $readerToken = [Convert]::ToBase64String(
                [Security.Cryptography.RandomNumberGenerator]::GetBytes(32)
            ).TrimEnd('=').Replace('+', '-').Replace('/', '_')
            $adminToken = [Convert]::ToBase64String(
                [Security.Cryptography.RandomNumberGenerator]::GetBytes(32)
            ).TrimEnd('=').Replace('+', '-').Replace('/', '_')
            $historySha256Before = (Get-FileHash -LiteralPath $CandidateHistoryPath `
                    -Algorithm SHA256).Hash.ToLowerInvariant()
            $postgisBindingSha256 = Get-Utf8Sha256 ([string]$values.POSTGIS_URL)
            $start.Environment['GEOSERVER_RS_BEARER_TOKEN'] = $readerToken
            $start.Environment['GEOSERVER_RS_ADMIN_BEARER_TOKEN'] = $adminToken
            $start.Environment['GEOSERVER_RS_FEATURE_HISTORY_PATH'] = $CandidateHistoryPath
            $start.Environment['GEOSERVER_RS_TILE_CACHE_DIR'] = $CandidateTileCacheDirectory
            $start.Environment['GEOSERVER_RS_STATE_PATH'] = $CandidateStatePath
            $start.Environment['GEOSERVER_RS_LOCK_SCHEMA'] = $CandidateLockSchema
            $start.Environment['GEOSERVER_RS_LOCK_PREFIX'] = $CandidateLockPrefix
        } else {
            $start.Environment['GEOSERVER_RS_ALLOW_ANONYMOUS_READ'] = 'true'
        }
        $candidate = [Diagnostics.Process]::new()
        $candidate.StartInfo = $start
        if (-not $candidate.Start()) { throw 'OGC CITE candidate process start failed' }
        $candidateOut = $candidate.StandardOutput.ReadToEndAsync()
        $candidateErr = $candidate.StandardError.ReadToEndAsync()
        $deadline = [DateTime]::UtcNow.AddSeconds($StartupTimeoutSeconds)
        $ready = $false
        while ([DateTime]::UtcNow -lt $deadline) {
            if ($candidate.HasExited) { throw 'OGC CITE candidate exited during startup' }
            try {
                $probe = Invoke-WebRequest -Uri "$backendBase/health/ready" -TimeoutSec 2 `
                    -SkipHttpErrorCheck
                if ([int]$probe.StatusCode -eq 200) { $ready = $true; break }
            } catch { }
            Start-Sleep -Milliseconds 200
        }
        if (-not $ready) { throw 'OGC CITE candidate readiness timeout' }
        if ($AuthenticatedForwarding) {
            $proxyStart = [Diagnostics.ProcessStartInfo]::new()
            $proxyStart.FileName = (Get-Command pwsh -ErrorAction Stop).Source
            $proxyStart.UseShellExecute = $false
            $proxyStart.CreateNoWindow = $true
            $proxyStart.RedirectStandardOutput = $true
            $proxyStart.RedirectStandardError = $true
            $proxyStart.Environment['TASTEGEO_CITE_FORWARD_AUTHORIZATION'] =
                "Bearer $readerToken"
            $proxyStart.Environment['TASTEGEO_CITE_FORWARD_ADMIN_AUTHORIZATION'] =
                "Bearer $adminToken"
            foreach ($argument in @('-NoProfile', '-File', $forwarderPath, '-ListenPort',
                    [string]$publicPort, '-UpstreamBase', $backendBase)) {
                [void]$proxyStart.ArgumentList.Add($argument)
            }
            $forwarder = [Diagnostics.Process]::new()
            $forwarder.StartInfo = $proxyStart
            if (-not $forwarder.Start()) {
                throw 'OGC CITE authenticated forwarder failed to start'
            }
            $forwarderOut = $forwarder.StandardOutput.ReadToEndAsync()
            $forwarderErr = $forwarder.StandardError.ReadToEndAsync()
            $deadline = [DateTime]::UtcNow.AddSeconds($StartupTimeoutSeconds)
            $proxyReady = $false
            while ([DateTime]::UtcNow -lt $deadline) {
                if ($forwarder.HasExited) {
                    throw 'OGC CITE authenticated forwarder exited during startup'
                }
                try {
                    $probe = Invoke-WebRequest -Uri "$base/health/ready" -TimeoutSec 2 `
                        -SkipHttpErrorCheck
                    if ([int]$probe.StatusCode -eq 200) { $proxyReady = $true; break }
                } catch { }
                Start-Sleep -Milliseconds 200
            }
            if (-not $proxyReady) { throw 'OGC CITE authenticated forwarder readiness timeout' }
        }
    } else { $base = ([string]$values.REFERENCE_URL).TrimEnd('/') }

    $targetUrl = $base.TrimEnd('/') + [string]$contract.capabilities_path +
        '?SERVICE=' + [string]$contract.service + '&REQUEST=GetCapabilities&VERSION=' +
        $targetProtocolVersion

    $teHome = Join-Path $work 'te-home'
    $teBase = Join-Path $work 'te-base'
    $teCommonLib = Join-Path $work 'te-common-lib'
    $logs = Join-Path $teBase 'users\ogctest'
    Expand-SafeZip $binZip $teHome ([int]$policy.maximum_archive_entries) `
        ([long]$policy.maximum_archive_uncompressed_bytes)
    Expand-SafeZip $baseZip $teBase ([int]$policy.maximum_archive_entries) `
        ([long]$policy.maximum_archive_uncompressed_bytes)
    Expand-SafeZip $commonLibsZip $teCommonLib `
        ([int]$policy.maximum_archive_entries) `
        ([long]$policy.maximum_archive_uncompressed_bytes)
    Expand-SafeZip $ctlZip (Join-Path $teBase 'scripts') `
        ([int]$policy.maximum_archive_entries) ([long]$policy.maximum_archive_uncompressed_bytes)
    Expand-SafeZip $depsZip (Join-Path $teBase 'resources\lib') `
        ([int]$policy.maximum_archive_entries) ([long]$policy.maximum_archive_uncompressed_bytes)
    [IO.Directory]::CreateDirectory($logs) | Out-Null

    $classpath = [Collections.Generic.List[string]]::new()
    $classpath.Add((Join-Path $teHome 'resources'))
    Get-ChildItem -LiteralPath $teCommonLib -File -Filter '*.jar' |
        Sort-Object Name | ForEach-Object { $classpath.Add($_.FullName) }
    Get-ChildItem -LiteralPath (Join-Path $teHome 'lib') -File -Filter '*.jar' |
        Sort-Object Name | ForEach-Object { $classpath.Add($_.FullName) }
    $classpath.Add((Join-Path $teBase 'resources'))
    Get-ChildItem -LiteralPath (Join-Path $teBase 'resources') -Directory |
        Sort-Object Name | ForEach-Object {
            Get-ChildItem -LiteralPath $_.FullName -File -Filter '*.jar' |
                Sort-Object Name | ForEach-Object { $classpath.Add($_.FullName) }
        }

    $java = [Diagnostics.ProcessStartInfo]::new()
    $java.FileName = 'java'
    $java.UseShellExecute = $false
    $java.CreateNoWindow = $true
    $java.RedirectStandardOutput = $true
    $java.RedirectStandardError = $true
    $java.Environment['TE_BASE'] = $teBase
    [void]$java.ArgumentList.Add('-Djava.protocol.handler.pkgs=com.occamlab.te.util.protocols')
    [void]$java.ArgumentList.Add('-cp')
    [void]$java.ArgumentList.Add(($classpath -join [IO.Path]::PathSeparator))
    [void]$java.ArgumentList.Add('com.occamlab.te.Test')
    [void]$java.ArgumentList.Add('-mode=test')
    [void]$java.ArgumentList.Add("-source=$([string]$contract.source)")
    [void]$java.ArgumentList.Add("-suite=$([string]$contract.suite_name)")
    [void]$java.ArgumentList.Add("-logdir=$logs")
    [void]$java.ArgumentList.Add('-session=s0001')

    if ([string]$contract.input_mode -ceq 'parameters') {
        [void]$java.ArgumentList.Add("@$([string]$contract.target_key)=$targetUrl")
        foreach ($property in $contract.extra_values.PSObject.Properties) {
            if (-not [string]::IsNullOrEmpty([string]$property.Value)) {
                [void]$java.ArgumentList.Add("@$($property.Name)=$([string]$property.Value)")
            }
        }
    } else {
        $formPath = Join-Path $work 'form.xml'
        $builder = [Text.StringBuilder]::new()
        [void]$builder.AppendLine('<?xml version="1.0" encoding="UTF-8"?>')
        [void]$builder.AppendLine('<values>')
        [void]$builder.Append('  <value key="')
        [void]$builder.Append([Security.SecurityElement]::Escape([string]$contract.target_key))
        [void]$builder.Append('">')
        [void]$builder.Append([Security.SecurityElement]::Escape($targetUrl))
        [void]$builder.AppendLine('</value>')
        foreach ($property in $contract.extra_values.PSObject.Properties) {
            [void]$builder.Append('  <value key="')
            [void]$builder.Append([Security.SecurityElement]::Escape($property.Name))
            [void]$builder.Append('">')
            [void]$builder.Append([Security.SecurityElement]::Escape([string]$property.Value))
            [void]$builder.AppendLine('</value>')
        }
        [void]$builder.AppendLine('</values>')
        Write-CreateNewUtf8 $formPath $builder.ToString()
        [void]$java.ArgumentList.Add("-form=$formPath")
    }

    $runner = [Diagnostics.Process]::new()
    $runner.StartInfo = $java
    if (-not $runner.Start()) { throw 'OGC CITE console Java runner failed to start' }
    $stdoutTask = $runner.StandardOutput.ReadToEndAsync()
    $stderrTask = $runner.StandardError.ReadToEndAsync()
    if (-not $runner.WaitForExit([int]$policy.timeout_seconds * 1000)) {
        $runner.Kill($true)
        $runner.WaitForExit()
        throw 'OGC CITE console Java runner timeout'
    }
    $exitCode = $runner.ExitCode
    $stdout = $stdoutTask.GetAwaiter().GetResult()
    $stderr = $stderrTask.GetAwaiter().GetResult()
    $session = Join-Path $logs 's0001'
    $ctlCounts = Get-CtlCounts $session ([long]$policy.maximum_report_bytes)
    $counts = $ctlCounts
    $nativeEarl = $null
    if ($SuiteId -ceq 'ets-wfs20') {
        $nativeCandidates = @(Get-ChildItem -LiteralPath (Join-Path $session 'testng') `
                -Recurse -File -Filter 'earl-results.rdf' -ErrorAction SilentlyContinue)
        if ($nativeCandidates.Count -ne 1) {
            throw 'OGC CITE TestNG EARL report cardinality is invalid'
        }
        $nativeEarl = $nativeCandidates[0]
        $nativeCounts = Get-EarlCounts $nativeEarl.FullName `
            ([long]$policy.maximum_report_bytes)
        $counts = [pscustomobject]@{
            Total = $nativeCounts.Total
            Pass = $nativeCounts.Passed
            NotTested = [uint64]0
            Skipped = $nativeCounts.Skipped
            Warning = [uint64]0
            InheritedFailure = [uint64]0
            Fail = $nativeCounts.Failed
            BestPractice = [uint64]0
            RawBytes = $ctlCounts.RawBytes
        }
    }
    Write-MaterializedReportLogs $session ([long]$policy.maximum_report_bytes) | Out-Null
    $view = [Diagnostics.ProcessStartInfo]::new()
    $view.FileName = 'java'
    $view.UseShellExecute = $false
    $view.CreateNoWindow = $true
    $view.RedirectStandardOutput = $true
    $view.RedirectStandardError = $true
    $view.Environment['TE_BASE'] = $teBase
    [void]$view.ArgumentList.Add('-cp')
    [void]$view.ArgumentList.Add(($classpath -join [IO.Path]::PathSeparator))
    [void]$view.ArgumentList.Add('com.occamlab.te.ViewLog')
    [void]$view.ArgumentList.Add("-logdir=$logs")
    [void]$view.ArgumentList.Add('-session=s0001')
    [void]$view.ArgumentList.Add('-html')
    $runner = [Diagnostics.Process]::new()
    $runner.StartInfo = $view
    if (-not $runner.Start()) { throw 'OGC CITE EARL generator failed to start' }
    $viewOutTask = $runner.StandardOutput.ReadToEndAsync()
    $viewErrTask = $runner.StandardError.ReadToEndAsync()
    if (-not $runner.WaitForExit(120000)) {
        $runner.Kill($true)
        $runner.WaitForExit()
        throw 'OGC CITE EARL generator timeout'
    }
    $viewExitCode = $runner.ExitCode
    $stdout += "`n" + $viewOutTask.GetAwaiter().GetResult()
    $stderr += "`n" + $viewErrTask.GetAwaiter().GetResult()
    if ($viewExitCode -ne 0) { throw 'OGC CITE EARL generator failed' }
    if ([Text.Encoding]::UTF8.GetByteCount($stdout) +
        [Text.Encoding]::UTF8.GetByteCount($stderr) -gt [long]$policy.maximum_log_bytes) {
        throw 'OGC CITE console Java runner log exceeds the limit'
    }
    $earlCandidate = if ($nativeEarl) {
        $nativeEarl
    } else {
        $earlCandidates = @(Get-ChildItem -LiteralPath $session -Recurse -File `
                -Filter 'earl-results.rdf')
        if ($earlCandidates.Count -ne 1) {
            throw 'OGC CITE EARL report cardinality is invalid'
        }
        $earlCandidates[0]
    }
    $earlCounts = Get-EarlCounts $earlCandidate.FullName `
        ([long]$policy.maximum_report_bytes)
    $officialSuitePassed = Test-OfficialSuitePassed ($stdout + "`n" + $stderr) `
        ([string]$contract.suite_name)
    $verdict = Get-CiteExecutionVerdict $exitCode $counts $earlCounts `
        $officialSuitePassed

    $historySha256After = ''
    if ($Target -ceq 'candidate') {
        $candidateBinarySha256After = (Get-FileHash -LiteralPath $binary `
                -Algorithm SHA256).Hash.ToLowerInvariant()
        if ($candidateBinarySha256After -cne $candidateBinarySha256) {
            throw 'OGC CITE candidate binary changed during execution'
        }
        if ($AuthenticatedForwarding) {
            $historySha256After = (Get-FileHash -LiteralPath $CandidateHistoryPath `
                    -Algorithm SHA256).Hash.ToLowerInvariant()
            if ($SuiteId -ceq 'ets-wmts10' -and
                $historySha256After -cne $historySha256Before) {
                throw 'WMTS execution unexpectedly changed WFS feature history'
            }
        }
    }

    $replacements = [Collections.Generic.List[object]]::new()
    $replacements.Add([pscustomobject]@{ Value = $targetUrl; Placeholder = '${CITE_TARGET_URL}' })
    $replacements.Add([pscustomobject]@{ Value = $base; Placeholder = '${CITE_TARGET_BASE}' })
    $replacements.Add([pscustomobject]@{ Value = $staging; Placeholder = '${CITE_STAGING}' })
    foreach ($secretValue in @($readerToken, $adminToken, "Bearer $readerToken",
            "Bearer $adminToken")) {
        if (-not [string]::IsNullOrWhiteSpace($secretValue)) {
            $replacements.Add([pscustomobject]@{
                    Value = $secretValue; Placeholder = '${CITE_AUTHORIZATION}'
                })
        }
    }
    foreach ($name in @($values.Keys | Where-Object {
                $_ -notin @('TARGET_VERSION', 'RUST_LOG') -and
                ([string]$values[$_]).Length -ge 8
            } | Sort-Object { ([string]$values[$_]).Length } -Descending)) {
        $replacements.Add([pscustomobject]@{
                Value = [string]$values[$name]; Placeholder = "`${$name}"
            })
    }
    $safeLog = ConvertTo-SafeText ($stdout + "`n" + $stderr) $replacements
    Write-CreateNewUtf8 (Join-Path $publication 'runner.log.sanitized.txt') $safeLog
    $rawEarl = Get-Content -LiteralPath $earlCandidate.FullName -Raw -Encoding UTF8
    $safeEarl = ConvertTo-SafeText $rawEarl $replacements
    $earlPath = Join-Path $publication 'earl-results.rdf'
    Write-CreateNewUtf8 $earlPath $safeEarl
    $summary = @"
<?xml version="1.0" encoding="UTF-8"?>
<ctl-summary suite-id="$([Security.SecurityElement]::Escape($SuiteId))" target="$Target" total="$($counts.Total)" passed="$($counts.Pass)" failed="$($counts.Fail)" inherited-failure="$($counts.InheritedFailure)" not-tested="$($counts.NotTested)" skipped="$($counts.Skipped)" warning="$($counts.Warning)" best-practice="$($counts.BestPractice)" verdict="$verdict" />
"@
    $reportPath = Join-Path $publication 'ctl-summary.xml'
    Write-CreateNewUtf8 $reportPath $summary
    $manifest = [ordered]@{
        schema_version = 1
        suite_id = $SuiteId
        report_id = [string]$contract.report_id
        suite_version = [string]$pin.suite_version
        suite_commit = [string]$pin.suite_commit
        teamengine_version = [string]$policy.teamengine_version
        teamengine_commit = [string]$suitePolicy.teamengine.commit
        source_tree_sha1 = [string]$suiteRecord[0].tree_sha1
        target = $Target
        wfs_202_execution_profile = [bool]$Wfs202ExecutionProfile
        candidate_execution_mode = if ($PrebuiltCandidate) { 'prebuilt-release' } else { 'built-attempt' }
        target_protocol_version = $targetProtocolVersion
        authentication_identity = $authenticationIdentity
        target_url_materialized = $false
        exit_code = $exitCode
        official_suite_passed = $officialSuitePassed
        total = $counts.Total
        passed = $counts.Pass
        failed = $counts.Fail
        inherited_failure = $counts.InheritedFailure
        not_tested = $counts.NotTested
        skipped = $counts.Skipped
        warning = $counts.Warning
        best_practice = $counts.BestPractice
        raw_log_bytes = $counts.RawBytes
        earl_total = $earlCounts.Total
        earl_passed = $earlCounts.Passed
        earl_failed = $earlCounts.Failed
        earl_skipped = $earlCounts.Skipped
        verdict = $verdict
        release_eligible = $false
        console_bin_sha256 = (Get-FileHash -LiteralPath $binZip -Algorithm SHA256).Hash.ToLowerInvariant()
        console_base_sha256 = (Get-FileHash -LiteralPath $baseZip -Algorithm SHA256).Hash.ToLowerInvariant()
        teamengine_common_libs_sha256 = (Get-FileHash -LiteralPath $commonLibsZip -Algorithm SHA256).Hash.ToLowerInvariant()
        ctl_zip_sha256 = (Get-FileHash -LiteralPath $ctlZip -Algorithm SHA256).Hash.ToLowerInvariant()
        deps_zip_sha256 = (Get-FileHash -LiteralPath $depsZip -Algorithm SHA256).Hash.ToLowerInvariant()
        report_format = 'earl-rdfxml'
        report_sha256 = (Get-FileHash -LiteralPath $earlPath -Algorithm SHA256).Hash.ToLowerInvariant()
        report_bytes = (Get-Item -LiteralPath $earlPath).Length
        summary_sha256 = (Get-FileHash -LiteralPath $reportPath -Algorithm SHA256).Hash.ToLowerInvariant()
        summary_bytes = (Get-Item -LiteralPath $reportPath).Length
    }
    if ($Target -ceq 'candidate') {
        $manifest.candidate_binary_sha256 = $candidateBinarySha256
    }
    if ($AuthenticatedForwarding) {
        $manifest.authenticated_forwarding = $true
        $manifest.feature_history_sha256_before = $historySha256Before
        $manifest.feature_history_sha256_after = $historySha256After
        $manifest.postgis_binding_sha256 = $postgisBindingSha256
        $manifest.lock_schema = $CandidateLockSchema
        $manifest.lock_prefix = $CandidateLockPrefix
    }
    Write-CreateNewUtf8 (Join-Path $publication 'execution-manifest.json') `
        ((($manifest | ConvertTo-Json -Depth 8) -replace "`r", '') + "`n")

    if ($forwarder) {
        if (-not $forwarder.HasExited) { $forwarder.Kill($true) }
        $forwarder.WaitForExit(5000) | Out-Null
        $forwarderOut.GetAwaiter().GetResult() | Out-Null
        $forwarderErr.GetAwaiter().GetResult() | Out-Null
        $forwarder.Dispose()
        $forwarder = $null
    }
    if ($candidate) {
        if (-not $candidate.HasExited) { $candidate.Kill($true) }
        $candidate.WaitForExit(5000) | Out-Null
        $candidateOut.GetAwaiter().GetResult() | Out-Null
        $candidateErr.GetAwaiter().GetResult() | Out-Null
        $candidate.Dispose()
        $candidate = $null
    }
    if ([IO.Directory]::Exists($work)) { [IO.Directory]::Delete($work, $true) }
    [IO.Directory]::Move($publication, $output)
    [IO.Directory]::Delete($staging, $true)
    $staging = $null
    Write-Output "OGC_CITE_CONSOLE_SUITE=$SuiteId"
    Write-Output "OGC_CITE_CONSOLE_TARGET=$Target"
    Write-Output "OGC_CITE_CONSOLE_TOTAL=$($counts.Total)"
    Write-Output "OGC_CITE_CONSOLE_PASSED=$($counts.Pass)"
    Write-Output "OGC_CITE_CONSOLE_FAILED=$($counts.Fail)"
    Write-Output "OGC_CITE_CONSOLE_INHERITED_FAILURE=$($counts.InheritedFailure)"
    Write-Output "OGC_CITE_CONSOLE_EXECUTION_GATE=$($verdict.ToUpperInvariant())"
    if ($verdict -ne 'pass') { exit 2 }
} catch {
    $operationError = $_
    if ($runner -and -not $runner.HasExited) {
        try { $runner.Kill($true); $runner.WaitForExit() } catch { }
    }
    if ($candidate) {
        try {
            if (-not $candidate.HasExited) { $candidate.Kill($true) }
            $candidate.WaitForExit(5000) | Out-Null
            $candidate.Dispose()
        } catch { }
    }
    if ($forwarder) {
        try {
            if (-not $forwarder.HasExited) { $forwarder.Kill($true) }
            $forwarder.WaitForExit(5000) | Out-Null
            $forwarder.Dispose()
        } catch { }
    }
    if ($null -ne $staging -and [IO.Directory]::Exists($staging)) {
        try {
            $replacements = [Collections.Generic.List[object]]::new()
            foreach ($replacement in @(
                    [pscustomobject]@{ Value = $targetUrl; Placeholder = '${CITE_TARGET_URL}' },
                    [pscustomobject]@{ Value = $base; Placeholder = '${CITE_TARGET_BASE}' },
                    [pscustomobject]@{ Value = $staging; Placeholder = '${CITE_STAGING}' }
                )) { $replacements.Add($replacement) }
            foreach ($secretValue in @($readerToken, $adminToken, "Bearer $readerToken",
                    "Bearer $adminToken")) {
                if (-not [string]::IsNullOrWhiteSpace($secretValue)) {
                    $replacements.Add([pscustomobject]@{
                            Value = $secretValue; Placeholder = '${CITE_AUTHORIZATION}'
                        })
                }
            }
            foreach ($name in @($values.Keys | Where-Object {
                        ([string]$values[$_]).Length -ge 8
                    } | Sort-Object { ([string]$values[$_]).Length } -Descending)) {
                $replacements.Add([pscustomobject]@{
                        Value = [string]$values[$name]; Placeholder = "`${$name}"
                    })
            }
            $safe = ConvertTo-SafeText `
                ($stdout + "`n" + $stderr + "`n" + $operationError.Exception.Message) `
                $replacements
            if ($safe.Length -gt ([int]$policy.maximum_log_bytes / 2)) {
                $safe = $safe.Substring(0, [int]$policy.maximum_log_bytes / 2)
            }
            Write-CreateNewUtf8 (Join-Path $publication 'runner.log.sanitized.txt') $safe
            $diagnostic = [ordered]@{
                schema_version = 1; suite_id = $SuiteId; target = $Target
                authentication_identity = $authenticationIdentity
                target_url_materialized = $false; status = 'runner-error'
                exit_code = $exitCode; release_eligible = $false
            }
            Write-CreateNewUtf8 (Join-Path $publication 'execution-manifest.json') `
                ((($diagnostic | ConvertTo-Json) -replace "`r", '') + "`n")
            if ([IO.Directory]::Exists($work)) { [IO.Directory]::Delete($work, $true) }
            [IO.Directory]::Move($publication, $output)
            [IO.Directory]::Delete($staging, $true)
            $staging = $null
        } catch {
            try { Remove-OwnedStaging $staging $runtimeRoot } catch {
                Write-Warning 'OGC CITE console owned staging cleanup failed; original error is preserved'
            }
        }
    }
    throw $operationError
}
