param(
    [Parameter(Mandatory)] [string]$OutputDirectory,
    [Parameter(Mandatory)] [ValidatePattern('^[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+$')] [string]$Repository,
    [Parameter(Mandatory)] [ValidateCount(1, 1024)] [string[]]$SubjectPath
)

$ErrorActionPreference = 'Stop'
$maximumSubjectBytes = 1GB
$expectedIssuer = 'https://token.actions.githubusercontent.com'

function Get-RegularSubject {
    param([Parameter(Mandatory)] [string]$Path)

    $fullPath = [IO.Path]::GetFullPath($Path)
    $workspace = [IO.Path]::GetFullPath((Get-Location).Path).TrimEnd(
        [IO.Path]::DirectorySeparatorChar,
        [IO.Path]::AltDirectorySeparatorChar) + [IO.Path]::DirectorySeparatorChar
    if (-not $fullPath.StartsWith($workspace, [StringComparison]::Ordinal)) {
        throw 'Sigstore subject is outside the workspace'
    }
    $item = Get-Item -LiteralPath $fullPath -Force
    if ($item.PSIsContainer -or
        ($null -ne $item.LinkType -and $item.LinkType -ne 'HardLink') -or
        $item.Length -le 0 -or $item.Length -gt $maximumSubjectBytes) {
        throw 'Sigstore subject is invalid'
    }
    $relative = [IO.Path]::GetRelativePath($workspace, $fullPath).Replace('\', '/')
    if ($relative.StartsWith('../', [StringComparison]::Ordinal) -or
        [string]::IsNullOrWhiteSpace($relative)) {
        throw 'Sigstore subject identity is invalid'
    }
    [pscustomobject]@{ Item = $item; Relative = $relative }
}

if ([Environment]::GetEnvironmentVariable('GITHUB_EVENT_NAME', 'Process') -ne 'workflow_dispatch' -or
    [Environment]::GetEnvironmentVariable('GITHUB_REF', 'Process') -ne 'refs/heads/main') {
    throw 'Sigstore signing is restricted to manual dispatches on main'
}
$sourceCommit = [Environment]::GetEnvironmentVariable('GITHUB_SHA', 'Process')
$workflowRef = [Environment]::GetEnvironmentVariable('GITHUB_WORKFLOW_REF', 'Process')
$expectedWorkflowRef = "$Repository/.github/workflows/ci.yml@refs/heads/main"
if ($sourceCommit -notmatch '^[0-9a-f]{40}$' -or $workflowRef -cne $expectedWorkflowRef) {
    throw 'Sigstore source identity is invalid'
}
$certificateIdentity = "https://github.com/$workflowRef"

$subjects = @($SubjectPath | ForEach-Object { Get-RegularSubject -Path $_ } |
        Sort-Object Relative)
if (@($subjects.Relative | Sort-Object -Unique).Count -ne $subjects.Count) {
    throw 'Sigstore subject identity is duplicated'
}
$output = [IO.Path]::GetFullPath($OutputDirectory)
if (Test-Path -LiteralPath $output) { throw 'Sigstore output already exists' }
[IO.Directory]::CreateDirectory($output) | Out-Null

try {
    $entries = @($subjects | ForEach-Object {
            [ordered]@{
                path   = $_.Relative
                sha256 = (Get-FileHash -LiteralPath $_.Item.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
                bytes  = [long]$_.Item.Length
            }
        })
    $manifestObject = [ordered]@{
        schema_version = 1
        source_commit  = $sourceCommit
        repository     = $Repository
        workflow_ref   = $workflowRef
        subjects       = $entries
    }
    $manifest = Join-Path $output 'subject-manifest.json'
    $bundle = Join-Path $output 'subject-manifest.sigstore.json'
    $manifestObject | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath $manifest -Encoding utf8NoBOM

    & cosign sign-blob --yes --bundle $bundle $manifest *> $null
    if ($LASTEXITCODE -ne 0 -or -not (Test-Path -LiteralPath $bundle -PathType Leaf)) {
        throw 'Sigstore bundle creation failed'
    }
    & cosign verify-blob `
        --bundle $bundle `
        --certificate-identity $certificateIdentity `
        --certificate-oidc-issuer $expectedIssuer `
        $manifest *> $null
    if ($LASTEXITCODE -ne 0) { throw 'Sigstore bundle verification failed' }
    for ($index = 0; $index -lt $subjects.Count; $index++) {
        $current = Get-RegularSubject -Path $subjects[$index].Item.FullName
        $currentDigest = (Get-FileHash -LiteralPath $current.Item.FullName -Algorithm SHA256).Hash
        if ($current.Item.Length -ne $entries[$index].bytes -or
            $currentDigest -cne $entries[$index].sha256.ToUpperInvariant()) {
            throw 'Sigstore subject changed during signing'
        }
    }

    Write-Output "SIGSTORE_SUBJECT_COUNT=$($subjects.Count)"
    Write-Output 'SIGSTORE_BUNDLE_COUNT=1'
    Write-Output 'SIGSTORE_BUNDLE_GATE=PASS'
} catch {
    if (Test-Path -LiteralPath $output) {
        Remove-Item -LiteralPath $output -Recurse -Force
    }
    throw
}
