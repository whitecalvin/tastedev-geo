param(
    [string]$OutputDirectory,
    [switch]$SelfTest
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

$rust = Split-Path -Parent $PSScriptRoot
$policyPath = Join-Path $rust 'docs\ogc-cite-toolchain-policy.json'

function Get-ToolchainPolicy {
    if (-not (Test-Path -LiteralPath $policyPath -PathType Leaf)) {
        throw 'OGC CITE toolchain policy is missing'
    }
    $item = Get-Item -LiteralPath $policyPath -Force
    if ($item.LinkType -or $item.Length -le 0 -or $item.Length -gt 1MB) {
        throw 'OGC CITE toolchain policy is invalid'
    }
    $policy = Get-Content -LiteralPath $item.FullName -Raw -Encoding UTF8 | ConvertFrom-Json
    if ([int]$policy.schema_version -ne 1 -or [int]$policy.java.minimum_major -ne 17 -or
        [string]$policy.maven.version -notmatch '^3\.9\.[0-9]+$' -or
        [string]$policy.maven.url -notmatch '^https://archive\.apache\.org/' -or
        [string]$policy.maven.sha512 -notmatch '^[0-9a-f]{128}$' -or
        [long]$policy.maven.maximum_archive_bytes -le 0 -or
        [int]$policy.maven.maximum_entries -le 0 -or
        [long]$policy.maven.maximum_expanded_bytes -le 0) {
        throw 'OGC CITE toolchain policy contract is invalid'
    }
    $policy
}

function Expand-SafeZip {
    param(
        [Parameter(Mandatory)] [string]$ArchivePath,
        [Parameter(Mandatory)] [string]$Destination,
        [Parameter(Mandatory)] [string]$ExpectedRoot,
        [Parameter(Mandatory)] [int]$MaximumEntries,
        [Parameter(Mandatory)] [long]$MaximumExpandedBytes
    )

    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $archive = [IO.Compression.ZipFile]::OpenRead($ArchivePath)
    try {
        if ($archive.Entries.Count -le 0 -or $archive.Entries.Count -gt $MaximumEntries) {
            throw 'OGC CITE Maven archive entry cardinality is invalid'
        }
        $seen = [Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
        [long]$expanded = 0
        foreach ($entry in $archive.Entries) {
            $name = $entry.FullName
            $unixType = (($entry.ExternalAttributes -shr 16) -band 0xF000)
            if ([string]::IsNullOrWhiteSpace($name) -or $name.Contains('\') -or
                $name.StartsWith('/') -or $name -notlike "$ExpectedRoot/*" -or
                $name -match '(^|/)\.\.(/|$)' -or $name -match '[\x00-\x1f\x7f]' -or
                [Text.Encoding]::UTF8.GetByteCount($name) -gt 4096 -or
                $unixType -eq 0xA000 -or -not $seen.Add($name)) {
                throw 'OGC CITE Maven archive contains an unsafe or duplicated entry'
            }
            if ([long]$entry.Length -gt $MaximumExpandedBytes -or
                $expanded -gt ($MaximumExpandedBytes - [long]$entry.Length)) {
                throw 'OGC CITE Maven archive expanded size exceeds the limit'
            }
            $expanded += [long]$entry.Length
        }
        $destinationRoot = [IO.Path]::GetFullPath($Destination)
        $prefix = $destinationRoot.TrimEnd([IO.Path]::DirectorySeparatorChar) +
            [IO.Path]::DirectorySeparatorChar
        foreach ($entry in $archive.Entries) {
            $relative = $entry.FullName.Replace('/', [IO.Path]::DirectorySeparatorChar)
            $target = [IO.Path]::GetFullPath((Join-Path $destinationRoot $relative))
            if (-not $target.StartsWith($prefix, [StringComparison]::OrdinalIgnoreCase)) {
                throw 'OGC CITE Maven archive extraction escaped its destination'
            }
            if ($entry.FullName.EndsWith('/')) {
                [IO.Directory]::CreateDirectory($target) | Out-Null
                continue
            }
            [IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($target)) | Out-Null
            $input = $entry.Open()
            try {
                $output = [IO.File]::Open($target, [IO.FileMode]::CreateNew,
                    [IO.FileAccess]::Write, [IO.FileShare]::None)
                try { $input.CopyTo($output); $output.Flush($true) } finally { $output.Dispose() }
            } finally { $input.Dispose() }
        }
    } finally { $archive.Dispose() }
}

function Remove-OwnedToolchainStaging {
    param([Parameter(Mandatory)] [string]$Path, [Parameter(Mandatory)] [string]$RuntimeRoot)
    $full = [IO.Path]::GetFullPath($Path)
    $runtime = [IO.Path]::GetFullPath($RuntimeRoot)
    if (-not [IO.Path]::GetDirectoryName($full).Equals($runtime,
            [StringComparison]::OrdinalIgnoreCase) -or
        [IO.Path]::GetFileName($full) -notmatch '^\.ogc-cite-toolchain-staging-[0-9a-f]{32}$') {
        throw 'Refusing to remove an unowned OGC CITE toolchain staging directory'
    }
    if (-not [IO.Directory]::Exists($full)) { return }
    $items = @(Get-ChildItem -LiteralPath $full -Force -Recurse)
    if (@($items | Where-Object {
                $_.LinkType -or ($_.Attributes -band [IO.FileAttributes]::ReparsePoint)
            }).Count -ne 0) {
        throw 'Refusing to remove linked OGC CITE toolchain staging'
    }
    foreach ($item in $items) {
        if (-not $item.PSIsContainer) { [IO.File]::SetAttributes($item.FullName, 'Normal') }
    }
    [IO.Directory]::Delete($full, $true)
}

function Invoke-SelfTest {
    $policy = Get-ToolchainPolicy
    $temporaryRoot = Join-Path ([IO.Path]::GetTempPath()) `
        ('tastegeo-ogc-toolchain-' + [Guid]::NewGuid().ToString('N'))
    [IO.Directory]::CreateDirectory($temporaryRoot) | Out-Null
    try {
        $safeZip = Join-Path $temporaryRoot 'safe.zip'
        $zip = [IO.Compression.ZipFile]::Open($safeZip, [IO.Compression.ZipArchiveMode]::Create)
        try {
            $entry = $zip.CreateEntry('apache-maven-test/bin/mvn.cmd')
            $writer = [IO.StreamWriter]::new($entry.Open())
            try { $writer.Write('test') } finally { $writer.Dispose() }
        } finally { $zip.Dispose() }
        $safeOutput = Join-Path $temporaryRoot 'safe-output'
        [IO.Directory]::CreateDirectory($safeOutput) | Out-Null
        Expand-SafeZip -ArchivePath $safeZip -Destination $safeOutput `
            -ExpectedRoot 'apache-maven-test' -MaximumEntries 2 -MaximumExpandedBytes 16
        if (-not (Test-Path -LiteralPath (Join-Path $safeOutput `
                        'apache-maven-test\bin\mvn.cmd') -PathType Leaf)) {
            throw 'OGC CITE toolchain safe extraction self-test failed'
        }
        if ([string]$policy.maven.sha512 -notmatch '^[0-9a-f]{128}$') {
            throw 'OGC CITE toolchain digest self-test failed'
        }
    } finally {
        if ([IO.Directory]::Exists($temporaryRoot)) { [IO.Directory]::Delete($temporaryRoot, $true) }
    }
    Write-Output 'OGC_CITE_TOOLCHAIN_PREPARER_SELF_TEST=PASS'
}

if ($SelfTest) { Invoke-SelfTest; exit 0 }
if ([string]::IsNullOrWhiteSpace($OutputDirectory)) { throw 'OutputDirectory is required' }
if (-not (Get-Command java -ErrorAction SilentlyContinue)) { throw 'Java is required' }

$policy = Get-ToolchainPolicy
$javaLine = (& java -version 2>&1 | Select-Object -First 1) -join ''
if ($javaLine -notmatch 'version "([0-9]+)(?:\.|\")' -or
    [int]$Matches[1] -lt [int]$policy.java.minimum_major) {
    throw 'Java does not satisfy the OGC CITE toolchain policy'
}
$runtimeRoot = [IO.Path]::GetFullPath((Join-Path $rust '.runtime'))
[IO.Directory]::CreateDirectory($runtimeRoot) | Out-Null
$output = [IO.Path]::GetFullPath($OutputDirectory)
$name = [IO.Path]::GetFileName($output)
if (-not [IO.Path]::GetDirectoryName($output).Equals($runtimeRoot,
        [StringComparison]::OrdinalIgnoreCase) -or
    $name -notmatch '^[A-Za-z0-9][A-Za-z0-9._-]{0,95}$' -or
    [IO.File]::Exists($output) -or [IO.Directory]::Exists($output)) {
    throw 'OGC CITE toolchain output must be a new safe child of Rust .runtime'
}
$staging = Join-Path $runtimeRoot `
    ('.ogc-cite-toolchain-staging-' + [Guid]::NewGuid().ToString('N'))
[IO.Directory]::CreateDirectory($staging) | Out-Null
try {
    $archivePath = Join-Path $staging 'maven.zip'
    Invoke-WebRequest -Uri ([string]$policy.maven.url) -OutFile $archivePath
    $archive = Get-Item -LiteralPath $archivePath -Force
    if ($archive.LinkType -or $archive.Length -le 0 -or
        $archive.Length -gt [long]$policy.maven.maximum_archive_bytes) {
        throw 'OGC CITE Maven archive size is invalid'
    }
    $digest = (Get-FileHash -LiteralPath $archivePath -Algorithm SHA512).Hash.ToLowerInvariant()
    if ($digest -cne [string]$policy.maven.sha512) {
        throw 'OGC CITE Maven archive digest mismatch'
    }
    $tools = Join-Path $staging 'tools'
    [IO.Directory]::CreateDirectory($tools) | Out-Null
    $distributionRoot = 'apache-maven-' + [string]$policy.maven.version
    Expand-SafeZip -ArchivePath $archivePath -Destination $tools -ExpectedRoot $distributionRoot `
        -MaximumEntries ([int]$policy.maven.maximum_entries) `
        -MaximumExpandedBytes ([long]$policy.maven.maximum_expanded_bytes)
    $maven = Join-Path $tools "$distributionRoot\bin\mvn.cmd"
    if (-not (Test-Path -LiteralPath $maven -PathType Leaf)) {
        throw 'OGC CITE Maven executable is missing after extraction'
    }
    & $maven --version *> $null
    if ($LASTEXITCODE -ne 0) { throw 'OGC CITE Maven executable validation failed' }
    $manifest = [ordered]@{
        schema_version = 1
        java_minimum_major = [int]$policy.java.minimum_major
        maven_version = [string]$policy.maven.version
        maven_archive_sha512 = [string]$policy.maven.sha512
        maven_archive_bytes = [long]$archive.Length
        distribution_root = $distributionRoot
    }
    $manifestPath = Join-Path $staging 'ogc-cite-toolchain-manifest.json'
    $json = (($manifest | ConvertTo-Json) -replace "`r", '') + "`n"
    $stream = [IO.File]::Open($manifestPath, [IO.FileMode]::CreateNew,
        [IO.FileAccess]::Write, [IO.FileShare]::None)
    try {
        $bytes = [Text.Encoding]::UTF8.GetBytes($json)
        $stream.Write($bytes, 0, $bytes.Length)
        $stream.Flush($true)
    } finally { $stream.Dispose() }
    [IO.Directory]::Move($staging, $output)
    $staging = $null
    Write-Output 'OGC_CITE_TOOLCHAIN_MAVEN_VERSION=3.9.11'
    Write-Output 'OGC_CITE_TOOLCHAIN_PREPARER_GATE=PASS'
} catch {
    $operationError = $_
    if ($null -ne $staging -and [IO.Directory]::Exists($staging)) {
        try { Remove-OwnedToolchainStaging -Path $staging -RuntimeRoot $runtimeRoot } catch {
            Write-Warning 'OGC CITE owned toolchain staging cleanup failed; original error is preserved'
        }
    }
    throw $operationError
}
