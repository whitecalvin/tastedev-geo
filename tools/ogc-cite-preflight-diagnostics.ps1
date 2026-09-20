Set-StrictMode -Version Latest

function Protect-OgcCiteDiagnosticText {
    param(
        [AllowEmptyString()] [string]$Text,
        [string[]]$Secrets = @()
    )

    $protected = if ($null -eq $Text) { '' } else { $Text }
    foreach ($secret in $Secrets) {
        if (-not [string]::IsNullOrEmpty($secret)) {
            $protected = $protected.Replace(
                $secret, '[REDACTED]', [StringComparison]::Ordinal
            )
        }
    }
    $protected = [Text.RegularExpressions.Regex]::Replace(
        $protected,
        '(?i)\b(postgres(?:ql)?://)[^\s/@:]+(?::[^\s/@]*)?@',
        '$1[REDACTED]@'
    )
    $protected = [Text.RegularExpressions.Regex]::Replace(
        $protected,
        '(?im)^(\s*authorization\s*[:=]\s*).+$',
        '$1[REDACTED]'
    )
    $protected = [Text.RegularExpressions.Regex]::Replace(
        $protected,
        '(?i)\bbearer\s+[A-Za-z0-9._~+/=-]+',
        'Bearer [REDACTED]'
    )
    $protected = [Text.RegularExpressions.Regex]::Replace(
        $protected,
        '(?im)(\bpassword\s*[:=]\s*)[^\s,;]+',
        '$1[REDACTED]'
    )
    $protected
}

function Write-OgcCiteProcessDiagnostics {
    param(
        [Parameter(Mandatory)] [string]$OutputDirectory,
        [AllowEmptyString()] [string]$StandardOutput,
        [AllowEmptyString()] [string]$StandardError,
        [Nullable[int]]$ExitCode,
        [Parameter(Mandatory)]
        [ValidateSet('preflight-complete', 'preflight-failed')]
        [string]$TerminationReason,
        [string[]]$Secrets = @()
    )

    $directory = Get-Item -LiteralPath ([IO.Path]::GetFullPath($OutputDirectory)) -Force
    if (-not $directory.PSIsContainer -or $directory.LinkType -or
        ($directory.Attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0) {
        throw 'preflight diagnostic output boundary is invalid'
    }

    $stdout = Protect-OgcCiteDiagnosticText $StandardOutput $Secrets
    $stderr = Protect-OgcCiteDiagnosticText $StandardError $Secrets
    foreach ($secret in $Secrets) {
        if (-not [string]::IsNullOrEmpty($secret) -and
            ($stdout.Contains($secret, [StringComparison]::Ordinal) -or
             $stderr.Contains($secret, [StringComparison]::Ordinal))) {
            throw 'preflight diagnostic redaction failed'
        }
    }

    $utf8 = [Text.UTF8Encoding]::new($false)
    $stdoutBytes = $utf8.GetBytes($stdout)
    $stderrBytes = $utf8.GetBytes($stderr)
    try {
        $metadata = [ordered]@{
            schema_version = 1
            process = 'candidate'
            exit_code = if ($null -eq $ExitCode) { $null } else { [int]$ExitCode }
            termination_reason = $TerminationReason
            stdout_bytes = $stdoutBytes.Length
            stderr_bytes = $stderrBytes.Length
            stdout_sha256 = 'sha256:' + [Convert]::ToHexString(
                [Security.Cryptography.SHA256]::HashData($stdoutBytes)
            ).ToLowerInvariant()
            stderr_sha256 = 'sha256:' + [Convert]::ToHexString(
                [Security.Cryptography.SHA256]::HashData($stderrBytes)
            ).ToLowerInvariant()
            redaction = 'applied'
        }
        $files = [ordered]@{
            'preflight-candidate.stdout.log' = $stdoutBytes
            'preflight-candidate.stderr.log' = $stderrBytes
            'preflight-candidate-exit.json' = $utf8.GetBytes(
                ((($metadata | ConvertTo-Json -Depth 4) -replace "`r", '') + "`n")
            )
        }
        foreach ($name in $files.Keys) {
            $path = Join-Path $directory.FullName $name
            $stream = [IO.File]::Open(
                $path, [IO.FileMode]::CreateNew, [IO.FileAccess]::Write, [IO.FileShare]::None
            )
            try {
                $bytes = $files[$name]
                $stream.Write($bytes, 0, $bytes.Length)
                $stream.Flush($true)
            } finally {
                $stream.Dispose()
            }
        }
    } finally {
        [Array]::Clear($stdoutBytes, 0, $stdoutBytes.Length)
        [Array]::Clear($stderrBytes, 0, $stderrBytes.Length)
        $stdout = $null
        $stderr = $null
    }
}

function Write-OgcCiteHttpObservation {
    param(
        [Parameter(Mandatory)] [string]$OutputDirectory,
        [Parameter(Mandatory)]
        [ValidatePattern('^[a-z0-9][a-z0-9._-]{0,63}$')] [string]$Label,
        [Parameter(Mandatory)] [int]$StatusCode,
        [AllowEmptyString()] [string]$Content
    )

    $directory = Get-Item -LiteralPath ([IO.Path]::GetFullPath($OutputDirectory)) -Force
    if (-not $directory.PSIsContainer -or $directory.LinkType -or
        ($directory.Attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0) {
        throw 'preflight HTTP observation output boundary is invalid'
    }
    $utf8 = [Text.UTF8Encoding]::new($false)
    $bodyBytes = $utf8.GetBytes($(if ($null -eq $Content) { '' } else { $Content }))
    try {
        $exceptionCode = $null
        if ($bodyBytes.Length -le 1MB -and $bodyBytes.Length -gt 0) {
            $settings = [Xml.XmlReaderSettings]::new()
            $settings.DtdProcessing = [Xml.DtdProcessing]::Prohibit
            $settings.XmlResolver = $null
            $settings.MaxCharactersInDocument = 1MB
            $stream = [IO.MemoryStream]::new($bodyBytes, $false)
            $reader = $null
            try {
                $reader = [Xml.XmlReader]::Create($stream, $settings)
                while ($reader.Read()) {
                    if ($reader.NodeType -eq [Xml.XmlNodeType]::Element -and
                        $reader.LocalName -eq 'Exception') {
                        $candidate = $reader.GetAttribute('exceptionCode')
                        if ($candidate -match '^[A-Za-z][A-Za-z0-9._-]{0,127}$') {
                            $exceptionCode = $candidate
                        }
                        break
                    }
                }
            } catch [Xml.XmlException] {
                $exceptionCode = $null
            } finally {
                if ($null -ne $reader) { $reader.Dispose() }
                $stream.Dispose()
            }
        }
        $observation = [ordered]@{
            schema_version = 1
            label = $Label
            status_code = $StatusCode
            body_bytes = $bodyBytes.Length
            body_sha256 = 'sha256:' + [Convert]::ToHexString(
                [Security.Cryptography.SHA256]::HashData($bodyBytes)
            ).ToLowerInvariant()
            exception_code = $exceptionCode
            body_persisted = $false
        }
        $payload = $utf8.GetBytes(
            ((($observation | ConvertTo-Json -Depth 4) -replace "`r", '') + "`n")
        )
        try {
            $path = Join-Path $directory.FullName "$Label-http-observation.json"
            $file = [IO.File]::Open(
                $path, [IO.FileMode]::CreateNew, [IO.FileAccess]::Write, [IO.FileShare]::None
            )
            try { $file.Write($payload, 0, $payload.Length); $file.Flush($true) }
            finally { $file.Dispose() }
        } finally {
            [Array]::Clear($payload, 0, $payload.Length)
        }
    } finally {
        [Array]::Clear($bodyBytes, 0, $bodyBytes.Length)
    }
}
