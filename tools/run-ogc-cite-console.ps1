param(
    [ValidateSet('ets-wms11', 'ets-wms13', 'ets-wfs10', 'ets-wfs11',
        'ets-wfs20', 'ets-wmts10', 'ets-wcs10')]
    [string]$SuiteId,
    [ValidateSet('reference', 'candidate')]
    [string]$Target,
    [string]$CandidateBinary,
    [string]$CandidateBaseUri,
    [string]$SourcePreparationDirectory,
    [string]$OutputDirectory,
    [string]$EnvFile,
    [ValidateRange(5, 120)] [int]$StartupTimeoutSeconds = 30,
    [switch]$SelfTest
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

$rust = Split-Path -Parent $PSScriptRoot
$policyPath = Join-Path $rust 'docs\ogc-cite-console-execution-policy.json'
$suitePolicyPath = Join-Path $rust 'docs\ogc-cite-suite-policy.json'
$ownedEnvironmentPath = Join-Path $PSScriptRoot 'owned-candidate-environment.ps1'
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

function Get-ExternalCandidateBaseUri([string]$Value) {
    $uri = $null
    $address = $null
    if ([string]::IsNullOrWhiteSpace($Value) -or
        -not [Uri]::TryCreate($Value, [UriKind]::Absolute, [ref]$uri) -or
        [string]$uri.Scheme -cne 'http' -or
        -not [string]::IsNullOrEmpty($uri.UserInfo) -or
        -not [string]::IsNullOrEmpty($uri.Query) -or
        -not [string]::IsNullOrEmpty($uri.Fragment) -or
        [string]$uri.AbsolutePath -cne '/' -or
        -not [Net.IPAddress]::TryParse($uri.Host, [ref]$address) -or
        -not [Net.IPAddress]::IsLoopback($address)) {
        throw 'candidate base URI must be an absolute loopback HTTP endpoint'
    }
    return $uri.GetLeftPart([UriPartial]::Authority)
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

        $external = Get-ExternalCandidateBaseUri 'http://127.0.0.1:49123/'
        if ($external -cne 'http://127.0.0.1:49123') {
            throw 'OGC CITE external candidate canonicalization self-test failed'
        }
        foreach ($invalid in @(
                'https://127.0.0.1:49123/', 'http://localhost:49123/',
                'http://192.0.2.1:49123/', 'http://user@127.0.0.1:49123/',
                'http://127.0.0.1:49123/path', 'http://127.0.0.1:49123/?query=1',
                'http://127.0.0.1:49123/#fragment'
            )) {
            $accepted = $true
            try { Get-ExternalCandidateBaseUri $invalid | Out-Null } catch { $accepted = $false }
            if ($accepted) { throw 'OGC CITE external candidate boundary self-test failed' }
        }
        Write-Output 'OGC_CITE_CONSOLE_EXTERNAL_CANDIDATE_SELF_TEST=PASS'
    } finally {
        if ([IO.Directory]::Exists($temporary)) { [IO.Directory]::Delete($temporary, $true) }
    }
    Write-Output 'OGC_CITE_CONSOLE_RUNNER_SELF_TEST=PASS'
}

if ($SelfTest) { Invoke-SelfTest; exit 0 }
foreach ($value in @($SuiteId, $Target, $SourcePreparationDirectory, $OutputDirectory)) {
    if ([string]::IsNullOrWhiteSpace($value)) { throw 'OGC CITE console required input is missing' }
}
if ($Target -eq 'reference' -and -not [string]::IsNullOrWhiteSpace($CandidateBaseUri)) {
    throw 'candidate base URI is valid only for the candidate target'
}
$externalCandidate = $Target -eq 'candidate' -and
    -not [string]::IsNullOrWhiteSpace($CandidateBaseUri)
$candidateExecutionMode = if ($Target -eq 'reference') { 'reference' } elseif ($externalCandidate) {
    'external-loopback'
} else { 'owned-binary' }
if ($Target -eq 'candidate' -and
    ($externalCandidate -eq (-not [string]::IsNullOrWhiteSpace($CandidateBinary)))) {
    throw 'OGC CITE candidate requires exactly one owned binary or external base URI'
}
$explicitEnvFile = -not [string]::IsNullOrWhiteSpace($EnvFile)
if (-not $explicitEnvFile) { $EnvFile = Join-Path $project '.env' }
$values = Get-RequiredEnvironmentValues $EnvFile $explicitEnvFile `
    @('REFERENCE_URL', 'GEOSERVER_DATA_DIR', 'POSTGIS_URL')

$policy = Get-StrictJson $policyPath 'OGC CITE console execution policy'
$suitePolicy = Get-StrictJson $suitePolicyPath 'OGC CITE suite policy'
$contract = @($policy.suites | Where-Object { [string]$_.suite_id -ceq $SuiteId })
$pin = @($suitePolicy.reports | Where-Object { [string]$_.suite_id -ceq $SuiteId })
if ($contract.Count -ne 1 -or $pin.Count -ne 1 -or -not [bool]$contract[0].read_only -or
    [string]$contract[0].report_id -cne [string]$pin[0].report_id) {
    throw 'OGC CITE console suite contract is invalid'
}
$contract = $contract[0]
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
$runner = $null
$stdout = ''
$stderr = ''
$targetUrl = ''
$base = ''
$exitCode = -1
try {
    if ($Target -eq 'candidate' -and -not $externalCandidate) {
        $binary = [IO.Path]::GetFullPath($CandidateBinary)
        $binaryItem = Get-Item -LiteralPath $binary -Force
        if ($binaryItem.LinkType -or $binaryItem.Length -le 0 -or $binaryItem.Length -gt 256MB) {
            throw 'OGC CITE candidate binary is invalid'
        }
        $port = Get-FreeLoopbackPort
        $base = "http://127.0.0.1:$port"
        $start = [Diagnostics.ProcessStartInfo]::new()
        Reset-OwnedCandidateEnvironment $start
        $start.FileName = $binary
        $start.UseShellExecute = $false
        $start.CreateNoWindow = $true
        $start.RedirectStandardOutput = $true
        $start.RedirectStandardError = $true
        $start.Environment['GEOSERVER_RS_LISTEN_ADDRESS'] = "127.0.0.1:$port"
        $start.Environment['GEOSERVER_RS_ONLINE_RESOURCE'] = "$base/ows"
        $start.Environment['GEOSERVER_RS_ALLOW_ANONYMOUS_READ'] = 'true'
        $start.Environment['GEOSERVER_DATA_DIR'] = [string]$values.GEOSERVER_DATA_DIR
        $start.Environment['POSTGIS_URL'] = [string]$values.POSTGIS_URL
        $candidate = [Diagnostics.Process]::new()
        $candidate.StartInfo = $start
        if (-not $candidate.Start()) { throw 'OGC CITE candidate process start failed' }
        $candidateOut = $candidate.StandardOutput.ReadToEndAsync()
        $candidateErr = $candidate.StandardError.ReadToEndAsync()
    } elseif ($externalCandidate) {
        $base = Get-ExternalCandidateBaseUri $CandidateBaseUri
    } else { $base = ([string]$values.REFERENCE_URL).TrimEnd('/') }

    if ($Target -eq 'candidate') {
        $deadline = [DateTime]::UtcNow.AddSeconds($StartupTimeoutSeconds)
        $ready = $false
        while ([DateTime]::UtcNow -lt $deadline) {
            if ($candidate -and $candidate.HasExited) {
                throw 'OGC CITE candidate exited during startup'
            }
            try {
                $probe = Invoke-WebRequest -Uri "$base/health/ready" -TimeoutSec 2 `
                    -SkipHttpErrorCheck
                if ([int]$probe.StatusCode -eq 200) { $ready = $true; break }
            } catch { }
            Start-Sleep -Milliseconds 200
        }
        if (-not $ready) { throw 'OGC CITE candidate readiness timeout' }
    }

    $targetUrl = $base.TrimEnd('/') + [string]$contract.capabilities_path +
        '?SERVICE=' + [string]$contract.service + '&REQUEST=GetCapabilities&VERSION=' +
        [string]$contract.version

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

    $replacements = [Collections.Generic.List[object]]::new()
    $replacements.Add([pscustomobject]@{ Value = $targetUrl; Placeholder = '${CITE_TARGET_URL}' })
    $replacements.Add([pscustomobject]@{ Value = $base; Placeholder = '${CITE_TARGET_BASE}' })
    $replacements.Add([pscustomobject]@{ Value = $staging; Placeholder = '${CITE_STAGING}' })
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
        candidate_execution_mode = $candidateExecutionMode
        authentication_identity = 'anonymous-read-only'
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
    Write-CreateNewUtf8 (Join-Path $publication 'execution-manifest.json') `
        ((($manifest | ConvertTo-Json -Depth 8) -replace "`r", '') + "`n")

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
    if ($null -ne $staging -and [IO.Directory]::Exists($staging)) {
        try {
            $replacements = [Collections.Generic.List[object]]::new()
            foreach ($replacement in @(
                    [pscustomobject]@{ Value = $targetUrl; Placeholder = '${CITE_TARGET_URL}' },
                    [pscustomobject]@{ Value = $base; Placeholder = '${CITE_TARGET_BASE}' },
                    [pscustomobject]@{ Value = $staging; Placeholder = '${CITE_STAGING}' }
                )) { $replacements.Add($replacement) }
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
                candidate_execution_mode = $candidateExecutionMode
                authentication_identity = 'anonymous-read-only'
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
