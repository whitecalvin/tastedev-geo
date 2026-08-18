param(
    [Parameter(Mandatory)] [string]$InputRoot,
    [Parameter(Mandatory)]
    [ValidatePattern('^[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+$')]
    [string]$Repository
)

$ErrorActionPreference = 'Stop'
$expectedIssuer = 'https://token.actions.githubusercontent.com'
$workflowRef = [Environment]::GetEnvironmentVariable('GITHUB_WORKFLOW_REF', 'Process')
$sourceCommit = [Environment]::GetEnvironmentVariable('GITHUB_SHA', 'Process')
if ([Environment]::GetEnvironmentVariable('GITHUB_EVENT_NAME', 'Process') -ne 'workflow_dispatch' -or
    [Environment]::GetEnvironmentVariable('GITHUB_REF', 'Process') -ne 'refs/heads/main' -or
    $workflowRef -cne "$Repository/.github/workflows/ci.yml@refs/heads/main" -or
    $sourceCommit -notmatch '^[0-9a-f]{40}$') {
    throw 'distributed signature verification identity is invalid'
}
$identity = "https://github.com/$workflowRef"
$manifests = @(Get-ChildItem -LiteralPath $InputRoot -Recurse -Filter 'subject-manifest.json' -File)
if ($manifests.Count -ne 2) { throw 'distributed node signature manifest cardinality is invalid' }
foreach ($manifest in $manifests) {
    $bundle = Join-Path $manifest.DirectoryName 'subject-manifest.sigstore.json'
    if (-not (Test-Path -LiteralPath $bundle -PathType Leaf)) {
        throw 'distributed node signature bundle is missing'
    }
    $document = Get-Content -LiteralPath $manifest.FullName -Raw | ConvertFrom-Json -Depth 16
    if ($document.schema_version -ne 1 -or $document.repository -cne $Repository -or
        $document.workflow_ref -cne $workflowRef -or $document.source_commit -cne $sourceCommit -or
        @($document.subjects).Count -ne 1) {
        throw 'distributed node signature manifest identity is invalid'
    }
    & cosign verify-blob --bundle $bundle --certificate-identity $identity `
        --certificate-oidc-issuer $expectedIssuer $manifest.FullName *> $null
    if ($LASTEXITCODE -ne 0) { throw 'distributed node signature verification failed' }
}
Write-Output "HOSTED_DISTRIBUTED_SIGNATURE_COUNT=$($manifests.Count)"
Write-Output 'HOSTED_DISTRIBUTED_SIGNATURE_GATE=PASS'
